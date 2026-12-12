# ruff: noqa
# SPDX-License-Identifier: GPL-3.0-only
"""Computes the expected results for the Rust OSC Server backend tests (J2-W3A).

python test/golden_files/make_osc_server_backend_expected.py <repo root> test/golden_files/osc_server_backend_expected.json
(run with a temporary USERPROFILE; it sets one itself; only OSC's file in that profile
and stand-ins for discovery and the PC's addresses are used).

Each scenario starts OSC's file from some settings and runs the calls the Rust Server
section makes on `rust_install._OscServerBackend`: it records each call's answer, OSC's
file after it, the log lines and the Setup trace lines (the ones with a key) it left,
and what discovery was asked."""

import json
import logging
import os
import pathlib
import shutil
import sys
import tempfile
from unittest import mock

ROOT = pathlib.Path(sys.argv[1])
OUT = pathlib.Path(sys.argv[2])
sys.path.insert(0, str(ROOT))
os.chdir(ROOT)
tmp = pathlib.Path(tempfile.mkdtemp(prefix="osc-server-gen-"))
os.environ["USERPROFILE"] = str(tmp / "home")
os.environ["HOME"] = str(tmp / "home")
os.environ.setdefault("QT_QPA_PLATFORM", "offscreen")

import gremlin.windows_event_hook as _hooks  # noqa: E402

# No keyboard or mouse hook on this PC, whatever the modules start on import.
_hooks.enabled = False

from gremlin import osc_device_file as odf  # noqa: E402
from gremlin import trace  # noqa: E402
from gremlin.ui import osc_option, rust_install  # noqa: E402

counter = [0]


def fixed_id():
    counter[0] += 1
    return f"{counter[0]:032x}"


class Stub:
    """A stand-in for `gremlin.osc_discovery`."""

    def __init__(self, found, available=True, fail=False):
        self.calls = []
        self._found = found
        self._available = available
        self._fail = fail

    def available(self):
        return self._available

    def set_announce(self, on, port, host=""):
        if self._fail:
            raise RuntimeError("boom")
        self.calls.append(["set_announce", on, port])

    def set_find(self, on):
        if self._fail:
            raise RuntimeError("boom")
        self.calls.append(["set_find", on])

    def found(self):
        return self._found


class Capture(logging.Handler):
    def __init__(self):
        super().__init__()
        self.lines = []

    def emit(self, record):
        text = record.getMessage()
        if (
            "not written" in text
            or "discovery switch" in text
            or "found devices" in text
        ):
            self.lines.append(text)


SENDERS = [
    "192.168.1.5",
    " 192.168.1.5 ",
    "192.168.1.0/24",
    "10.0.0.0/8",
    "abc",
    "",
    "::1",
    "fe80::/10",
    "192.168.001.005",
    "192.168.1.5/32",
    "300.1.1.1",
    "1.2.3.4/33",
]
FOUND = [
    {"name": "Companion", "host": "192.168.1.9", "port": 12321},
    {"name": "", "host": "192.168.1.10", "port": 8000},
    {"name": "No host", "host": "", "port": 1},
    {"name": "Zero port", "host": "10.1.1.1", "port": 0},
    "junk",
]
PORT_TEXTS = ["8001", " 8001 ", "8_001", "abc", "", "8,001", "70000", "0"]

SCENARIOS = {
    "defaults": {"server": {}, "targets": None},
    "with_senders": {
        "server": {
            "allow_senders": ["192.168.1.5", "10.0.0.0/8"],
            "host": "10.0.0.2",
            "port": 9000,
            "announce": True,
        },
        "targets": [
            {"id": "a" * 32, "name": "Companion", "host": "127.0.0.1", "port": 12321}
        ],
    },
}


def snapshot():
    return {"server": odf.read_server(), "targets": odf.read_targets()}


def run(name, sc):
    odf.write_server(sc["server"], "gen")
    if sc["targets"] is not None:
        odf.write_targets(sc["targets"], "gen")
    out = {"input": sc, "before": snapshot(), "ops": []}
    cap = Capture()
    logging.getLogger("system").addHandler(cap)
    traces = []
    real_trace = trace.osc

    def spy(area, text, *a, **kw):
        if kw.get("key"):
            traces.append([area, text, bool(kw.get("warning")), kw.get("key")])
        return real_trace(area, text, *a, **kw)

    stub = Stub(FOUND)
    be = rust_install._OscServerBackend()

    state = {
        "fail_discovery": False,
        "available": True,
        "write_fails": False,
        "write_text": "disk full",
    }

    def record(op, args, result):
        state["fail_discovery"] = stub._fail
        state["available"] = stub._available
        out["ops"].append(
            {
                "op": op,
                "args": args,
                "result": result,
                "state": dict(state),
                "after": snapshot(),
                "logs": list(cap.lines),
                "traces": list(traces),
                "discovery": list(stub.calls),
            }
        )
        cap.lines.clear()
        traces.clear()
        stub.calls.clear()

    with (
        mock.patch.object(odf, "new_id", fixed_id),
        mock.patch.object(trace, "osc", spy),
        mock.patch.object(
            rust_install._OscServerBackend, "_discovery", staticmethod(lambda: stub)
        ),
    ):
        for text in SENDERS:
            record("add_sender", [text], json.loads(be.add_sender(text)))
        for text in SENDERS + ["192.168.1.5"]:
            record("remove_sender", [text], json.loads(be.remove_sender(text)))
        for key in ("announce", "port", "find_devices", "host", "enabled"):
            for port in PORT_TEXTS:
                for flag in (False, True):
                    record(
                        "apply_discovery",
                        [key, port, flag, not flag],
                        be.apply_discovery(key, port, flag, not flag),
                    )
        record("found", [], json.loads(be.found()))
        record("discovery_available", [], be.discovery_available())
        stub._available = False
        record("discovery_available", [], be.discovery_available())
        stub._available = True
        stub._fail = True
        record(
            "apply_discovery",
            ["announce", "8001", True, False],
            be.apply_discovery("announce", "8001", True, False),
        )
        record(
            "apply_discovery",
            ["find_devices", "8001", True, False],
            be.apply_discovery("find_devices", "8001", True, False),
        )
        stub._fail = False
        # The file can't be written.
        state["write_fails"] = True
        with mock.patch.object(
            odf, "write_server", mock.Mock(side_effect=OSError("disk full"))
        ):
            record(
                "write_server", [{"port": 9}], be.write_server(json.dumps({"port": 9}))
            )
            record(
                "add_sender", ["192.168.9.9"], json.loads(be.add_sender("192.168.9.9"))
            )
            if sc["server"].get("allow_senders"):
                record(
                    "remove_sender",
                    ["192.168.1.5"],
                    json.loads(be.remove_sender("192.168.1.5")),
                )
        state["write_fails"] = True
        with mock.patch.object(
            odf, "write_targets", mock.Mock(side_effect=OSError("disk full"))
        ):
            record("write_targets", [[]], be.write_targets(json.dumps([])))
        # A real OSError: the text Python printed is "[Errno 13] ...: 'path'" (the store's
        # error, not a second text after it).
        denied = OSError(13, "Permission denied", "C:/x/OSC/module.json.ab12cd34.tmp")
        state["write_fails"] = True
        state["write_text"] = str(denied)
        with mock.patch.object(odf, "write_server", mock.Mock(side_effect=denied)):
            record(
                "write_server", [{"port": 10}], be.write_server(json.dumps({"port": 10}))
            )
            record(
                "add_sender", ["192.168.9.8"], json.loads(be.add_sender("192.168.9.8"))
            )
        with mock.patch.object(odf, "write_targets", mock.Mock(side_effect=denied)):
            record("write_targets", [[]], be.write_targets(json.dumps([])))
        state["write_text"] = "disk full"
        state["write_fails"] = False
        record(
            "write_server",
            [{"port": 9123, "host": "10.1.1.1"}],
            be.write_server(json.dumps({"port": 9123, "host": "10.1.1.1"})),
        )
        record(
            "write_targets",
            [[{"id": "b" * 32, "name": "X", "host": "1.2.3.4", "port": 9}]],
            be.write_targets(
                json.dumps(
                    [{"id": "b" * 32, "name": "X", "host": "1.2.3.4", "port": 9}]
                )
            ),
        )
        for ips in (
            ["192.168.1.7", "127.0.0.1", "0.0.0.0"],
            ["127.0.0.1", "0.0.0.0"],
            [],
            ["10.0.0.5", "192.168.1.7"],
        ):
            with mock.patch.object(
                osc_option, "local_ipv4_addresses", lambda ips=ips: ips
            ):
                record("pc_addresses", [ips], json.loads(be.pc_addresses()))
    # Discovery missing altogether.
    with mock.patch.object(
        rust_install._OscServerBackend, "_discovery", staticmethod(lambda: None)
    ):
        out["no_discovery"] = {
            "available": be.discovery_available(),
            "found": json.loads(be.found()),
            "apply": be.apply_discovery("announce", "8001", True, False),
        }
    logging.getLogger("system").removeHandler(cap)
    return out


def main():
    result = {}
    for name, sc in SCENARIOS.items():
        result[name] = run(name, sc)
    OUT.write_text(json.dumps(result, indent=1, sort_keys=True), encoding="utf-8")
    shutil.rmtree(tmp, ignore_errors=True)


main()
