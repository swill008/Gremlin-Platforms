# -*- coding: utf-8; -*-
# SPDX-License-Identifier: GPL-3.0-only
# Stand-in classes for the library under test: no annotations needed.
# ruff: noqa: ANN001, ANN002, ANN201, ANN202, ANN204, E501

"""Builds native/crates/os_win/src/osc_discovery/testdata/cases.json: what today's
`gremlin/osc_discovery.py` does over a stand-in zeroconf library (Rust port stage J1,
group I), read by native/crates/os_win/src/osc_discovery/tests.rs.

    python test/golden_files/make_osc_discovery_expected.py <repo root> <out dir>

Run it with a temporary USERPROFILE. A stand-in library throughout: nothing touches the
network. Three tables: `addresses` (`_addresses`), `lookups` (what a resolved service
becomes: `_lookup` and the handler), and `scenarios` (switches, browser events, quit: the
calls made on the library, the "found" signals and `found()` after every step)."""

from __future__ import annotations

import json
import os
import sys
import tempfile
import time
from pathlib import Path
from types import SimpleNamespace

ROOT = (
    Path(sys.argv[1]).resolve()
    if len(sys.argv) > 1
    else Path(__file__).resolve().parents[2]
)
OUT = (
    Path(sys.argv[2])
    if len(sys.argv) > 2
    else ROOT / ("native/crates/os_win/src/osc_discovery/testdata")
)
os.environ["USERPROFILE"] = tempfile.mkdtemp(prefix="osc_disc_")
sys.path.insert(0, str(ROOT))

import gremlin.windows_event_hook as _hooks  # noqa: E402

# No keyboard or mouse hook on this PC, whatever the modules start on import.
_hooks.enabled = False

from gremlin import osc as osc_mod  # noqa: E402
from gremlin import osc_device_file  # noqa: E402
from gremlin import osc_discovery as disc  # noqa: E402

PC = "TESTPC"
disc._pc_name = lambda: PC  # type: ignore[assignment]
TYPE = "_osc._udp.local."
LOG: list[list] = []


class FakeInfo:
    def __init__(
        self, type_, name, addresses=None, port=None, properties=None, server=None
    ):
        self.type = type_
        self.name = name
        self.addresses = addresses or []
        self.port = port
        self.server = server
        self._parsed = [".".join(str(b) for b in a) for a in self.addresses]

    def parsed_addresses(self):
        return list(self._parsed)


class FakeZeroconf:
    made: list = []

    def __init__(self):
        self.remote: dict = {}
        FakeZeroconf.made.append(self)
        LOG.append(["open"])

    def register_service(self, info, allow_name_change=False):
        LOG.append(["register", info.name, info.port])

    def unregister_service(self, info):
        LOG.append(["unregister", info.name, info.port])

    def get_service_info(self, type_, name, timeout=3000):
        return self.remote.get(name)

    def close(self):
        LOG.append(["close"])


class FakeBrowser:
    made: list = []

    def __init__(self, zc, type_, handlers=None):
        self.zc, self.type, self.handlers = zc, type_, handlers or []
        FakeBrowser.made.append(self)
        LOG.append(["browse", type_])

    def cancel(self):
        LOG.append(["cancel"])

    def fire(self, name, state):
        for h in self.handlers:
            h(
                zeroconf=self.zc,
                service_type=self.type,
                name=name,
                state_change=SimpleNamespace(name=state),
            )


def settle():
    deadline = time.monotonic() + 5
    while disc._worker is not None:
        assert time.monotonic() < deadline
        time.sleep(0.005)


def reset(local_ips=None):
    FakeZeroconf.made = []
    FakeBrowser.made = []
    LOG.clear()
    disc._lib = SimpleNamespace(
        Zeroconf=FakeZeroconf, ServiceBrowser=FakeBrowser, ServiceInfo=FakeInfo
    )
    disc._reset_for_tests()
    disc._emit = lambda: LOG.append(["emit"])  # type: ignore[assignment]
    osc_mod.local_ipv4_addresses = lambda: list(local_ips or ["192.168.1.5"])


def addresses_table() -> list[dict]:
    rows = []
    cases = [
        ("", ["192.168.1.5", "127.0.0.1", "0.0.0.0"]),
        ("0.0.0.0", ["192.168.1.5", "10.0.0.2", "127.0.0.1", "0.0.0.0"]),
        ("", ["127.0.0.1", "0.0.0.0"]),
        ("", []),
        ("10.1.2.3", ["192.168.1.5"]),
        ("127.0.0.1", ["192.168.1.5"]),
        ("pc-name", ["192.168.1.5"]),
        ("01.2.3.4", ["192.168.1.5"]),
        (" 10.0.0.1", ["192.168.1.5"]),
        ("10.0.0.1 ", ["192.168.1.5"]),
        ("::1", ["192.168.1.5"]),
        ("999.1.1.1", ["192.168.1.5"]),
        ("", ["not an ip", "172.16.0.9"]),
    ]
    for host, local in cases:
        osc_mod.local_ipv4_addresses = lambda local=local: list(local)
        out = [".".join(str(b) for b in a) for a in disc._addresses(host)]
        rows.append({"host": host, "local": local, "addresses": out})
    return rows


def remote(name, port, addrs):
    return {"name": name, "port": port, "addresses": addrs}


def run_scenario(ops: list[dict], local_ips=None) -> dict:
    reset(local_ips)
    steps = []
    for op in ops:
        before = len(LOG)
        kind = op["op"]
        if kind == "announce":
            disc.set_announce(op["on"], op["port"], op.get("host", ""))
            settle()
        elif kind == "find":
            disc.set_find(op["on"])
            settle()
        elif kind == "settings":
            osc_device_file.read_server = lambda server=op["server"]: dict(server)
            disc.apply_settings()
            settle()
        elif kind == "fire":
            zc = FakeZeroconf.made[0]
            for r in op.get("remote", []):
                zc.remote[r["name"]] = FakeInfo(
                    TYPE,
                    r["name"],
                    addresses=[
                        bytes(int(p) for p in a.split("."))
                        for a in r["addresses"]
                        if ":" not in a
                    ],
                    port=r["port"],
                )
                # IPv6 text addresses ride along as parsed text.
                zc.remote[r["name"]]._parsed = list(r["addresses"])
            FakeBrowser.made[-1].fire(op["name"], op["state"])
        elif kind == "shutdown":
            disc.shutdown()
        else:
            raise ValueError(kind)
        steps.append(
            {
                "op": op,
                "log": [list(x) for x in LOG[before:]],
                "found": disc.found(),
            }
        )
    disc._reset_for_tests()
    return {"ops": ops, "steps": steps}


def scenarios() -> list[dict]:
    own = f"Gremlin-Platforms on {PC}.{TYPE}"
    ipad = "TouchOSC on iPad._osc._udp.local."
    out = []

    def add(name, ops, local=None):
        out.append({"name": name, **run_scenario(ops, local)})

    add(
        "both off",
        [
            {"op": "announce", "on": False, "port": 8001},
            {"op": "find", "on": False},
            {"op": "shutdown"},
        ],
    )
    add(
        "announce follows the port",
        [
            {"op": "announce", "on": True, "port": 8001},
            {"op": "announce", "on": True, "port": 9000},
            {"op": "announce", "on": True, "port": 9000, "host": "10.0.0.9"},
            {"op": "announce", "on": True, "port": 9000, "host": "10.0.0.9"},
            {"op": "announce", "on": False, "port": 9000},
        ],
    )
    add(
        "port zero is not announced",
        [
            {"op": "announce", "on": True, "port": 0},
            {"op": "announce", "on": True, "port": 5},
        ],
    )
    add(
        "find lists devices",
        [
            {"op": "find", "on": True},
            {
                "op": "fire",
                "name": ipad,
                "state": "Added",
                "remote": [remote(ipad, 9000, ["10.0.0.7"])],
            },
            {"op": "fire", "name": ipad, "state": "Updated"},
            {
                "op": "fire",
                "name": ipad,
                "state": "Updated",
                "remote": [remote(ipad, 9001, ["10.0.0.7"])],
            },
            {"op": "fire", "name": ipad, "state": "Removed"},
            {"op": "fire", "name": ipad, "state": "Removed"},
            {"op": "fire", "name": ipad, "state": "Added"},
            {
                "op": "fire",
                "name": ipad,
                "state": "Added",
                "remote": [remote(ipad, 9000, ["10.0.0.7"])],
            },
            {"op": "find", "on": False},
            {"op": "fire", "name": ipad, "state": "Added"},
        ],
    )
    add(
        "rows are sorted by name and need a port and an IPv4 address",
        [
            {"op": "find", "on": True},
            {
                "op": "fire",
                "name": "b pad._osc._udp.local.",
                "state": "Added",
                "remote": [remote("b pad._osc._udp.local.", 2, ["10.0.0.2"])],
            },
            {
                "op": "fire",
                "name": "A pad._osc._udp.local.",
                "state": "Added",
                "remote": [remote("A pad._osc._udp.local.", 1, ["10.0.0.1"])],
            },
            {
                "op": "fire",
                "name": "Zed._osc._udp.local.",
                "state": "Added",
                "remote": [
                    remote(
                        "Zed._osc._udp.local.", 3, ["fe80::1", "10.0.0.3", "10.0.0.4"]
                    )
                ],
            },
            {
                "op": "fire",
                "name": "NoPort._osc._udp.local.",
                "state": "Added",
                "remote": [remote("NoPort._osc._udp.local.", 0, ["10.0.0.5"])],
            },
            {
                "op": "fire",
                "name": "OnlyV6._osc._udp.local.",
                "state": "Added",
                "remote": [remote("OnlyV6._osc._udp.local.", 4, ["fe80::2"])],
            },
            {
                "op": "fire",
                "name": "Other.local.",
                "state": "Added",
                "remote": [remote("Other.local.", 5, ["10.0.0.6"])],
            },
            {
                "op": "fire",
                "name": "ß._osc._udp.local.",
                "state": "Added",
                "remote": [remote("ß._osc._udp.local.", 6, ["10.0.0.8"])],
            },
        ],
    )
    add(
        "own announcement is not listed",
        [
            {"op": "announce", "on": True, "port": 8001},
            {"op": "find", "on": True},
            {
                "op": "fire",
                "name": own,
                "state": "Added",
                "remote": [remote(own, 8001, ["192.168.1.5"])],
            },
            {
                "op": "fire",
                "name": ipad,
                "state": "Added",
                "remote": [remote(ipad, 9000, ["10.0.0.7"])],
            },
            {"op": "announce", "on": False, "port": 8001},
            {"op": "fire", "name": own, "state": "Added"},
        ],
    )
    add(
        "settings from the file",
        [
            {
                "op": "settings",
                "server": {
                    "announce": True,
                    "find_devices": True,
                    "port": 8123,
                    "host": "",
                },
            },
            {
                "op": "settings",
                "server": {
                    "announce": False,
                    "find_devices": False,
                    "port": 8123,
                    "host": "",
                },
            },
            {
                "op": "settings",
                "server": {
                    "announce": True,
                    "find_devices": False,
                    "port": 8124,
                    "host": "0.0.0.0",
                },
            },
        ],
    )
    add(
        "shutdown unregisters, closes and stays off",
        [
            {"op": "announce", "on": True, "port": 8001},
            {"op": "find", "on": True},
            {
                "op": "fire",
                "name": ipad,
                "state": "Added",
                "remote": [remote(ipad, 9000, ["10.0.0.7"])],
            },
            {"op": "shutdown"},
            {"op": "announce", "on": True, "port": 8001},
            {"op": "find", "on": True},
            {"op": "shutdown"},
        ],
    )
    add(
        "announce only then find only",
        [
            {"op": "announce", "on": True, "port": 8001},
            {"op": "find", "on": True},
            {"op": "announce", "on": False, "port": 8001},
            {"op": "find", "on": False},
        ],
    )
    return out


def lookups_table() -> list[dict]:
    rows = []
    cases = [
        ("TouchOSC._osc._udp.local.", 9000, ["10.0.0.7"]),
        ("TouchOSC._osc._udp.local.", 9000, ["fe80::1", "10.0.0.7", "10.0.0.3"]),
        ("TouchOSC._osc._udp.local.", 0, ["10.0.0.7"]),
        ("TouchOSC._osc._udp.local.", 9000, ["fe80::1"]),
        ("TouchOSC._osc._udp.local.", 9000, []),
        ("a.b._osc._udp.local.", 9000, ["10.0.0.7"]),
        ("plain.local.", 9000, ["10.0.0.7"]),
        ("._osc._udp.local.", 9000, ["10.0.0.7"]),
        ("X (2)._osc._udp.local.", 65535, ["10.0.0.7"]),
    ]
    for name, port, addrs in cases:
        reset()
        zc = FakeZeroconf()
        info = FakeInfo(TYPE, name, port=port)
        info._parsed = list(addrs)
        zc.remote[name] = info
        rows.append(
            {
                "name": name,
                "port": port,
                "addresses": addrs,
                "row": disc._lookup(zc, TYPE, name),
            }
        )
    return rows


def main() -> None:
    doc = {
        "pc": PC,
        "addresses": addresses_table(),
        "lookups": lookups_table(),
        "scenarios": scenarios(),
    }
    OUT.mkdir(parents=True, exist_ok=True)
    (OUT / "cases.json").write_text(
        json.dumps(doc, ensure_ascii=False, indent=1) + "\n", encoding="utf-8"
    )
    print(len(doc["scenarios"]), "scenarios")


main()
