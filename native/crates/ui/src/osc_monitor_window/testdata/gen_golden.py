# -*- coding: utf-8; -*-
# SPDX-License-Identifier: GPL-3.0-only
# ruff: noqa: E501, ANN001, ANN201, ANN202, ANN204, ANN401, PLR0915, C901

"""Makes golden.json for osc_monitor_window/tests.rs: what the Python OSC Monitor
model, Home OSC card line and Add window text (frozen copies in this folder:
frozen_osc_monitor_model.py, frozen_osc_card_status.py, frozen_osc_settings_info.py)
say for the same inputs, over fakes.

Run from the repo root with the Poetry interpreter (`poetry env info -e`) and a
temporary USERPROFILE:

    python native/crates/ui/src/osc_monitor_window/testdata/gen_golden.py
"""

from __future__ import annotations

import importlib.util
import json
import pathlib
import sys
import time
import types

HERE = pathlib.Path(__file__).resolve().parent
ROOT = HERE.parents[5]
sys.path.insert(0, str(ROOT))

from PySide6 import QtCore  # noqa: E402

import gremlin.windows_event_hook as _hooks  # noqa: E402

# No keyboard or mouse hook on this PC, whatever the modules start on import.
_hooks.enabled = False

from gremlin import clock  # noqa: E402
from gremlin.ui import rust_install  # noqa: E402


def load(name: str) -> types.ModuleType:
    spec = importlib.util.spec_from_file_location(f"frozen_{name}", HERE / f"frozen_{name}.py")
    assert spec is not None and spec.loader is not None
    module = importlib.util.module_from_spec(spec)
    sys.modules[spec.name] = module
    spec.loader.exec_module(module)
    return module


APP = QtCore.QCoreApplication.instance() or QtCore.QCoreApplication([])
MM = load("osc_monitor_model")
CS = load("osc_card_status")
SI = load("osc_settings_info")

VALUES: list[object] = [
    True, False, 0, 1, -1, 5, 2**70, -(2**63), 2**63 - 1, 0.25, -0.5, 0.0, -0.0, 1.0,
    1e-5, 123456789.0, 1234567.0, 0.1 + 0.2, 1e16, float("inf"), float("-inf"),
    float("nan"), "text", "", "\u00e9", "Stra\u00dfe", b"ab", b"0.5", b"", b"nan",
    bytearray(b"12"), (1, 2), None, [1], {"a": 1},
]

STAMPS = [0.0, 1.5, 86399.9996, 1700000000.123456, 1700000000.9999, 1765432100.0004]


def wire(entry: dict) -> dict:
    return json.loads(rust_install.osc_entry_json(entry))


def entry(seq: int, direction: str, address: str, args: list, peer: str,
          matched: list, stamp: float = 1700000000.5) -> dict:
    return {"seq": seq, "time": stamp, "direction": direction, "address": address,
            "args": args, "peer": peer, "matched": matched}


def entry_cases() -> list[dict]:
    specs = []
    n = 0
    for value in VALUES:
        n += 1
        specs.append(entry(n, "in", f"/v/{n}", [value], "10.0.0.5:8000", []))
    specs += [
        entry(100, "in", "/a", [], "10.0.0.5:8000", ["OSC Button 1", "OSC Axis 2"]),
        entry(101, "in", "/b", [0.25, "x"], "[::1]:8000", [MM.BLOCKED]),
        entry(102, "in", "/c", ["one", 2, "three"], "hostonly", ["blocked", "x"]),
        entry(103, "out", "/d", [1.0], "10.0.0.5:9000", []),
        entry(104, "out", "/e", [], "", []),
        entry(105, "out", "/f", ["s"], "", ["ignored"]),
        entry(106, "in", "/g", [-0.5], "1.2.3.4:5", []),
        entry(107, "in", "/h", [2.5], "1.2.3.4:5", []),
        entry(108, "in", "/i", [True], "1.2.3.4:5", []),
        entry(109, "in", "/j", [b"0.5"], "1.2.3.4:5", []),
        entry(110, "in", "/k", [(1, 2)], "1.2.3.4:5", []),
        entry(111, "in", "/l", [-1.0], "1.2.3.4:5", []),
        entry(112, "in", "/m", [float("nan")], "1.2.3.4:5", []),
        entry(113, "in", "/n", [float("inf")], "1.2.3.4:5", []),
        entry(114, "in", "/o", [bytearray(b"-0.25")], "1.2.3.4:5", []),
        entry(115, "in", "/p", [0], "1.2.3.4:5", []),
        entry(116, "in", "/q", [-3], "1.2.3.4:5", []),
        entry(117, "in", "/r", [0.0, "later"], "1.2.3.4:5", []),
    ]
    for i, stamp in enumerate(STAMPS):
        specs.append(entry(200 + i, "in", f"/t/{i}", [1], "h:1", [], stamp))
    out = []
    for e in specs:
        roles = {name: MM.OscMonitorModel._role(e, name) for name in MM._ROLES}
        out.append({
            "wire": wire(e),
            "roles": roles,
            "hover": MM.hover_text(e),
            "blocked": MM.is_blocked(e),
            "peer_host": MM.peer_host(e),
            "add_settings": MM.add_settings(e),
        })
    return out


class Traffic:
    LIMIT = MM.osc_traffic.LIMIT

    def __init__(self) -> None:
        self.recent_list: list[dict] = []
        self.calls: list[str] = []

    def recent(self) -> list[dict]:
        return list(self.recent_list)

    def add_listener(self, fn: object) -> None:
        self.calls.append("listen")

    def remove_listener(self, fn: object) -> None:
        self.calls.append("unlisten")

    def clear(self) -> None:
        self.calls.append("clear")


class Runtime:
    def __init__(self, calls: list[str]) -> None:
        self.calls = calls

    def hold_open(self, token: str) -> None:
        self.calls.append("hold")

    def release_open(self, token: str) -> None:
        self.calls.append("release")


class Trace:
    def __init__(self, calls: list[str]) -> None:
        self.calls = calls

    def osc(self, area: str, text: str, **kw: object) -> None:
        prefix, suffix = "Monitor paused: ", " not shown"
        assert text.startswith(prefix) and text.endswith(suffix), text
        self.calls.append("paused:" + text[len(prefix):-len(suffix)])


def scenarios() -> list[dict]:
    from gremlin.ui import osc_option

    def e(seq: int, direction: str = "in", matched: list | None = None,
          args: list | None = None) -> dict:
        return entry(seq, direction, f"/n/{seq}", args if args is not None else [seq],
                     "10.0.0.5:8000", matched or [], 1700000000.0 + seq / 8)

    flood = [e(i, "out" if i % 5 == 0 else "in") for i in range(1, 260)]
    plans: dict[str, list[dict]] = {
        "basic": [
            {"op": "activate", "on": True, "recent": [e(1, matched=["OSC Button 1"])]},
            {"op": "note", "entry": e(2)},
            {"op": "note", "entry": e(3, "out")},
            {"op": "show_out", "on": False},
            {"op": "show_out", "on": False},
            {"op": "show_out", "on": True},
            {"op": "filter", "text": "N/2"},
            {"op": "filter", "text": "N/2"},
            {"op": "filter", "text": "  OSC button  "},
            {"op": "filter", "text": ""},
            {"op": "paused", "on": True},
            {"op": "paused", "on": True},
            {"op": "note", "entry": e(4)},
            {"op": "paused", "on": False},
            {"op": "note", "entry": e(5)},
            {"op": "add_settings", "row": 1},
            {"op": "add_settings", "row": 0},
            {"op": "add_settings", "row": 99},
            {"op": "add_settings", "row": -1},
            {"op": "clear"},
            {"op": "activate", "on": False},
            {"op": "activate", "on": False},
            {"op": "note", "entry": e(6)},
        ],
        "flood": (
            [{"op": "activate", "on": True, "recent": flood[:195]}]
            + [{"op": "note", "entry": x} for x in flood[195:]]
        ),
        "flood_filtered": (
            [{"op": "filter", "text": "/n/1"},
             {"op": "activate", "on": True, "recent": flood[:200]}]
            + [{"op": "note", "entry": x} for x in flood[200:230]]
        ),
        "flood_no_out": (
            [{"op": "show_out", "on": False},
             {"op": "activate", "on": True, "recent": flood[:200]}]
            + [{"op": "note", "entry": x} for x in flood[200:215]]
        ),
        "allow": [
            {"op": "allow", "host": "good"},
            {"op": "allow", "host": "bad"},
            {"op": "allow", "host": "oserr"},
        ],
    }
    out = []
    for name, ops in plans.items():
        traffic = Traffic()
        calls: list[str] = traffic.calls
        MM.osc_traffic = traffic
        MM._runtime = lambda calls=calls: Runtime(calls)
        MM.trace = Trace(calls)

        def add_sender(host: str) -> tuple[bool, str]:
            if host == "oserr":
                raise OSError("disk")
            return (host == "good", "" if host == "good" else "Not an address.")

        real_add = osc_option.add_sender
        osc_option.add_sender = add_sender
        try:
            model = MM.OscMonitorModel()
            events: list[str] = []
            model.modelReset.connect(lambda: events.append("reset"))
            model.rowsInserted.connect(lambda p, f, last: events.append(f"insert {f} {last}"))
            model.rowsRemoved.connect(lambda p, f, last: events.append(f"remove {f} {last}"))
            for sig, label in (
                (model.countChanged, "count"), (model.pausedChanged, "paused"),
                (model.filterTextChanged, "filter"), (model.showOutgoingChanged, "showOut"),
                (model.activeChanged, "active"),
            ):
                sig.connect(lambda label=label: events.append(label))
            results = []
            for op in ops:
                events.clear()
                calls.clear()
                ret = None
                kind = op["op"]
                if kind == "activate":
                    traffic.recent_list = list(op.get("recent", []))
                    model.active = op["on"]
                elif kind == "note":
                    # The traffic listener is added on activation and removed on release:
                    # an inactive model hears nothing.
                    if model.active:
                        model._on_note(op["entry"])
                elif kind == "filter":
                    model.filterText = op["text"]
                elif kind == "show_out":
                    model.showOutgoing = op["on"]
                elif kind == "paused":
                    model.paused = op["on"]
                elif kind == "clear":
                    model.clear()
                elif kind == "add_settings":
                    ret = model.addSettings(op["row"])
                elif kind == "allow":
                    ret = model.allowSender(op["host"])
                results.append({
                    "events": list(events),
                    "calls": list(calls),
                    "rows": [
                        model.data(model.index(i, 0), int(QtCore.Qt.ItemDataRole.UserRole) + 3)
                        for i in range(model.rowCount())
                    ],
                    "count": model.count,
                    "ret": ret,
                })
        finally:
            osc_option.add_sender = real_add
        out.append({
            "name": name,
            "ops": [dict(o, entry=wire(o["entry"])) if "entry" in o else
                    (dict(o, recent=[wire(x) for x in o["recent"]]) if "recent" in o else o)
                    for o in ops],
            "results": results,
        })
    return out


def card_cases() -> dict:
    listen_infos = [
        {"state": "listening", "host": "0.0.0.0", "port": 9000, "reason": ""},
        {"state": "listening", "host": "", "port": 9000, "reason": ""},
        {"state": "listening", "host": "192.168.1.5", "port": 8001, "reason": ""},
        {"state": "failed", "host": "0.0.0.0", "port": 9000, "reason": "Address in use"},
        {"state": "failed", "host": "0.0.0.0", "port": 9000, "reason": ""},
        {"state": "closed", "host": "0.0.0.0", "port": 9000, "reason": "off"},
        {"state": "closed", "host": "0.0.0.0", "port": 9000, "reason": ""},
        {"state": "other", "host": "x", "port": 1, "reason": "off"},
    ]
    listen = [{"info": json.loads(rust_install.osc_listen_json(i)),
               "text": CS.listen_text(i)[0], "warn": CS.listen_text(i)[1]}
              for i in listen_infos]
    payloads = [(), [], (1,), (0.25,), (True,), ("hello",), (b"abc",), (bytearray(2),),
                (1.5e-7,), (-0.0,), (float("nan"),), ("x" * 41,), ("x" * 40,),
                ("y" * 39 + "\u00e9" * 5,), (None,), (3, 4), (1e16,), ("  ",), ("tail ",), ("",)]
    peers = [("10.0.0.5", 8000), ["h", 1], (), None, "str", ("::1", 9)]
    messages = []
    for p in payloads:
        for peer in peers[:2]:
            messages.append((p, peer))
    messages += [((1,), x) for x in peers[2:]]
    msg_cases = []
    for payload, peer in messages:
        sender = str(peer[0]) if isinstance(peer, (tuple, list)) and peer else None
        msg_cases.append({
            "address": "/fader/1",
            "first": rust_install.osc_first_value_json(payload),
            "sender": sender,
            "text": CS.message_text("/fader/1", payload, peer),
        })

    # The stepped scenarios.
    scenarios_out = []
    plans = {
        "flow": [
            {"op": "listen", "info": listen_infos[0]},
            {"op": "msg", "t": 0.0, "payload": (1.0,), "peer": ("1.1.1.1", 1)},
            {"op": "msg", "t": 0.05, "payload": (2.0,), "peer": ("1.1.1.1", 1)},
            {"op": "msg", "t": 0.10, "payload": (3.0,), "peer": ("1.1.1.1", 1)},
            {"op": "throttle_fire", "t": 0.2},
            {"op": "msg", "t": 0.5, "payload": (4.0,), "peer": ("1.1.1.2", 1)},
            {"op": "listen", "info": listen_infos[0]},
            {"op": "listen", "info": listen_infos[3]},
            {"op": "msg", "t": 0.6, "payload": (5.0,), "peer": ("1.1.1.2", 1)},
            {"op": "back_fire", "t": 3.7},
            {"op": "listen", "info": listen_infos[5]},
            {"op": "msg", "t": 4.0, "payload": (), "peer": None},
            {"op": "msg", "t": 4.01, "payload": ("a",), "peer": ()},
            {"op": "msg", "t": 4.02, "payload": ("b",), "peer": ("9.9.9.9", 1)},
            {"op": "back_fire", "t": 7.1},
            {"op": "throttle_fire", "t": 7.2},
        ],
        "exact_throttle": [
            {"op": "msg", "t": 10.0, "payload": (1,), "peer": ("a", 1)},
            {"op": "msg", "t": 10.25, "payload": (2,), "peer": ("a", 1)},
            {"op": "msg", "t": 10.3, "payload": (3,), "peer": ("a", 1)},
            {"op": "msg", "t": 10.4999, "payload": (4,), "peer": ("a", 1)},
            {"op": "throttle_fire", "t": 10.5},
            {"op": "msg", "t": 10.5, "payload": (5,), "peer": ("a", 1)},
            {"op": "msg", "t": 10.75, "payload": (6,), "peer": ("a", 1)},
        ],
    }
    for name, ops in plans.items():
        t = [100.0]
        clock.monotonic = lambda t=t: t[0]  # type: ignore[assignment]

        class Runtime2(QtCore.QObject):
            incoming = QtCore.Signal(str, object, object)
            listenChanged = QtCore.Signal()

            def __init__(self) -> None:
                super().__init__()
                self.info = listen_infos[0]

            def listenInfo(self) -> dict:  # noqa: N802
                return dict(self.info)

        runtime = Runtime2()
        status = CS.OscCardStatus(None, runtime)
        changes: list[int] = [0]
        status.changed.connect(lambda: changes.__setitem__(0, changes[0] + 1))
        results = [{"text": status.text, "warn": status.warn,
                    "back": status._back.isActive(), "throttle": status._throttle.isActive(),
                    "throttle_ms": status._throttle.interval() if status._throttle.isActive() else 0,
                    "changes": 0}]
        for op in ops:
            if "t" in op:
                t[0] = 100.0 + op["t"]
            kind = op["op"]
            if kind == "listen":
                runtime.info = op["info"]
                status._on_listen()
            elif kind == "msg":
                status._on_message("/fader/1", op["payload"], op["peer"])
            elif kind == "throttle_fire":
                if status._throttle.isActive():
                    status._throttle.stop()
                    status._flush()
            elif kind == "back_fire":
                if status._back.isActive():
                    status._back_to_listening()
            results.append({
                "text": status.text, "warn": status.warn,
                "back": status._back.isActive(), "throttle": status._throttle.isActive(),
                "throttle_ms": status._throttle.interval() if status._throttle.isActive() else 0,
                "changes": changes[0],
            })
        scenarios_out.append({
            "name": name,
            "initial": rust_install.osc_listen_json(listen_infos[0]),
            "ops": [
                dict(o, info=json.loads(rust_install.osc_listen_json(o["info"])))
                if "info" in o else
                ({**{k: v for k, v in o.items() if k not in ("payload", "peer")},
                  "first": rust_install.osc_first_value_json(o["payload"]),
                  "sender": (str(o["peer"][0]) if isinstance(o["peer"], (tuple, list))
                             and o["peer"] else None)}
                 if o["op"] == "msg" else o)
                for o in ops],
            "results": results,
        })
    return {"listen": listen, "messages": msg_cases, "scenarios": scenarios_out}


def _info_settings() -> str:
    """The Python backend this golden came from (`rust_install._OscInfoBackend.settings`,
    before J2-W2A moved it to Rust), kept here as the reference."""
    from gremlin import osc_device_file

    server = osc_device_file.read_server()
    return json.dumps(
        {
            "host": str(server.get("host") or ""),
            "enabled": bool(server.get("enabled")),
            "port": str(server.get("port")),
            "output_enabled": bool(server.get("output_enabled")),
            "targets": [
                f"{t['name']} {t['host']}:{t['port']}"
                for t in osc_device_file.read_targets()
            ],
        }
    )


def summary_cases() -> list[dict]:
    from gremlin import osc_device_file

    servers = [
        {"host": "", "enabled": True, "port": 9000, "output_enabled": True},
        {"host": "  192.168.1.5 ", "enabled": False, "port": 8000, "output_enabled": False},
        {"host": None, "enabled": 0, "port": None, "output_enabled": 1},
        {"host": "0.0.0.0", "enabled": True, "port": "9001"},
    ]
    targets = [[], [{"name": "TouchOSC", "host": "10.0.0.2", "port": 9001}],
               [{"name": "A", "host": "h1", "port": 1}, {"name": "B b", "host": "h2", "port": 2}]]
    out = []
    for server in servers:
        for tgt in targets:
            osc_device_file.read_server = lambda server=server: dict(server)
            osc_device_file.read_targets = lambda tgt=tgt: list(tgt)
            settings = json.loads(_info_settings())
            out.append({"settings": settings, "text": SI.OscSettingsInfo().summary()})
    return out


def time_cases() -> list[dict]:
    return [
        {"stamp": s, "offset": int(time.localtime(s).tm_gmtoff or 0),
         "text": MM.time_text(s)}
        for s in STAMPS + [0.9996, 59.9995, 3599.999, 1e9 + 0.001]
    ]


def main() -> None:
    golden = {
        "time_text": time_cases(),
        "entries": entry_cases(),
        "scenarios": scenarios(),
        "card": card_cases(),
        "summary": summary_cases(),
    }
    (HERE / "golden.json").write_text(
        json.dumps(golden, indent=1, ensure_ascii=True, allow_nan=False), encoding="utf-8"
    )
    print("golden.json:", {k: len(v) for k, v in golden.items() if hasattr(v, "__len__")})


if __name__ == "__main__":
    main()
