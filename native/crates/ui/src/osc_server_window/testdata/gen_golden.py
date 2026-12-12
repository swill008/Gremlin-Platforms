# -*- coding: utf-8; -*-
# SPDX-License-Identifier: GPL-3.0-only
# ruff: noqa: E501, ANN001, ANN201, ANN202, ANN204, ANN401, PLR0915, C901

"""Makes golden.json for osc_server_window/tests.rs: what the Python OscServerModel (frozen
copy frozen_osc_option.py) says and asks of OSC's file, discovery and the PC for the same
steps, over in-memory fakes. Every call the model makes across its boundary is recorded with
the fake's answer; the Rust test replays the answers and checks the calls come in the same
order with the same arguments.

Run from the repo root with the Poetry interpreter and a temporary USERPROFILE:

    python native/crates/ui/src/osc_server_window/testdata/gen_golden.py
"""

from __future__ import annotations

import copy
import importlib.util
import json
import pathlib
import sys

HERE = pathlib.Path(__file__).resolve().parent
ROOT = HERE.parents[5]
sys.path.insert(0, str(ROOT))

from PySide6 import QtCore  # noqa: E402

APP = QtCore.QCoreApplication.instance() or QtCore.QCoreApplication([])

import gremlin.windows_event_hook as _hooks  # noqa: E402

# No keyboard or mouse hook on this PC, whatever the modules start on import.
_hooks.enabled = False

from gremlin import osc_device_file as odf  # noqa: E402


def load(name: str):
    spec = importlib.util.spec_from_file_location(f"frozen_{name}", HERE / f"frozen_{name}.py")
    module = importlib.util.module_from_spec(spec)
    sys.modules[spec.name] = module
    spec.loader.exec_module(module)
    return module


OPT = load("osc_option")

HOSTS = [
    "", "  ", "localhost", "my-pc", "my_pc", "a.b.c", "192.168.1.5", "192.168.001.5", "256.1.1.1",
    "1.2.3", "1.2.3.4.5", "123", "1.2.3.4.", "host.example.com.", "-a", "a-", "a-b", "a b",
    "::1", "fe80::1%eth0", "fe80::1%", "fe80::1%a%b", "1.2.3.4%x", "::ffff:1.2.3.4", "1::", "1:2:3:4:5:6:7:8",
    "1:2:3:4:5:6:7:8:9", ":::", "a" * 63, "a" * 64, ".".join(["a" * 60] * 5), "caf\u00e9", "x\ny", "x\n", "a\n.b",
    "a-\n.b", " lead", "trail ", "10.0.0.256", "0.0.0.0", "999", "1.2.3.a", "http://x", "a/b", "[::1]", "1e3",
]
NUMBERS = [
    "9000", " 9000 ", "9,000", "+9000", "-1", "0", "1", "65535", "65536", "1_000", "_1", "1_", "1__0", "0x10", "99999999999999999999", "-99999999999999999999", "9223372036854775807", "9223372036854775808",
    "9000.0", "", "abc", "\u0669\u0660\u0660\u0660", "\u0661\u0662", "10000", "10001", "-0",
    "1 000", "\u00bd", "\u2460", "\t12\n",
]


def check_cases() -> dict:
    return {
        "hosts": [{"in": h, "out": OPT.check_host(h)} for h in HOSTS],
        "numbers": [
            {"in": n,
             "port": OPT._check_port(n)[1] or OPT._check_port(n)[0],
             "delay": OPT._check_delay(n)[1] or OPT._check_delay(n)[0],
             "rate": OPT._check_rate(n)[1] or OPT._check_rate(n)[0]}
            for n in NUMBERS
        ],
    }


class World:
    """The fake file, discovery and PC, and the record of what the model asked."""

    def __init__(self) -> None:
        self.server = {k: copy.deepcopy(v) for k, v in odf.SERVER_DEFAULTS.items()}
        self.targets = [{"id": "t0", "name": "Default", "host": "127.0.0.1", "port": 8000}]
        self.found = []
        self.addresses = ["10.0.0.5", "127.0.0.1", "0.0.0.0", "192.168.1.9"]
        self.fail_write = False
        self.find_available = True
        self.calls: list[dict] = []
        self.ids = 0
        self.nested = False
        # Python's own signal handlers: what the file says after a write, inside the write.
        self.emit_signals = False
        self.found_signal = False
        self.deferred: list[str] = []
        self.model = None
        self.apply_nrec = None

    def record(self, rec):
        if not self.nested:
            self.calls.append(rec)

    def notices(self):
        """The record of what Python's handlers did inside the call just made."""
        rec = {"m": "take_notices", "a": [], "r": []}
        self.record(rec)
        return rec

    def emitted(self, rec):
        """The write went through: Python says the file changed and the model's own handler
        runs inside the write (or, inside an allow-list edit, at its end)."""
        if not self.emit_signals:
            return
        if self.nested:
            self.deferred.append("reload")
            return
        rec["r"] = ["reload"]
        self.model.reload()

    def settle(self, rec):
        """An allow-list edit ended: its inner write's handler runs."""
        if self.deferred:
            self.deferred.clear()
            rec["r"] = ["reload"]
            self.model.reload()

    # -- the file (module functions of osc_device_file) --------------------

    def read_server(self):
        out = copy.deepcopy(self.server)
        self.record({"m": "read_server", "a": [], "r": out})
        return out

    def read_targets(self):
        out = copy.deepcopy(self.targets)
        self.record({"m": "read_targets", "a": [], "r": out})
        return out

    def write_server(self, settings, who=""):
        rec = {"m": "write_server", "a": [copy.deepcopy(settings)], "r": True}
        self.record(rec)
        nrec = self.notices()
        if self.fail_write:
            rec["r"] = False
            raise OSError("disk full")
        merged = {k: copy.deepcopy(v) for k, v in odf.SERVER_DEFAULTS.items()}
        merged.update(copy.deepcopy(settings))
        self.server = merged
        self.emitted(nrec)
        return True

    def write_targets(self, targets, who=""):
        rec = {"m": "write_targets", "a": [copy.deepcopy(targets)], "r": True}
        self.record(rec)
        nrec = self.notices()
        if self.fail_write:
            rec["r"] = False
            raise OSError("disk full")
        self.targets = copy.deepcopy(targets)
        self.emitted(nrec)
        return True

    def new_id(self):
        self.ids += 1
        out = f"id{self.ids}"
        self.record({"m": "new_id", "a": [], "r": out})
        return out

    # -- osc_option.add_sender / remove_sender (the allow-list edits) ------

    def add_sender(self, text):
        rec = {"m": "add_sender", "a": [text], "r": None}
        self.record(rec)
        nrec = self.notices()
        self.nested = True
        try:
            ok, why = REAL_ADD(text)
        except OSError:
            self.nested = False
            self.deferred.clear()
            rec["r"] = {"ok": False, "why": "", "error": True}
            raise
        self.nested = False
        rec["r"] = {"ok": ok, "why": why, "error": False}
        self.settle(nrec)
        return ok, why

    def remove_sender(self, entry):
        rec = {"m": "remove_sender", "a": [entry], "r": None}
        self.record(rec)
        nrec = self.notices()
        self.nested = True
        try:
            done = REAL_REMOVE(entry)
        except OSError:
            self.nested = False
            self.deferred.clear()
            rec["r"] = {"ok": False, "why": "", "error": True}
            raise
        self.nested = False
        rec["r"] = {"ok": done, "why": "", "error": False}
        self.settle(nrec)
        return done

    # -- discovery ---------------------------------------------------------

    def discovery(self):
        world = self

        class Discovery:
            def found(self):
                world.record({"m": "found", "a": [], "r": None})
                return list(world.found)

            def available(self):
                return world.find_available

            def set_announce(self, on, port):
                world.discovery_calls.append(("announce", on, port))

            def set_find(self, on):
                world.discovery_calls.append(("find", on))
                if world.found_signal and world.apply_nrec is not None:
                    # Discovery says the list changed: the model's handler runs inside.
                    world.apply_nrec["r"] = ["found"]
                    world.model.refreshFound()

        return Discovery()

    discovery_calls: list = []


REAL_ADD = OPT.add_sender
REAL_REMOVE = OPT.remove_sender
REAL_READ_PC = OPT.OscServerModel._read_pc_addresses


def run_scenarios() -> list[dict]:
    plans = {
        "settings": [
            {"op": "set", "key": "host", "text": "bad host!"},
            {"op": "set", "key": "host", "text": " studio-pc "},
            {"op": "set", "key": "host", "text": "studio-pc"},
            {"op": "set", "key": "host", "text": ""},
            {"op": "set", "key": "port", "text": "9,123"},
            {"op": "set", "key": "port", "text": "0"},
            {"op": "set", "key": "port", "text": "8001"},
            {"op": "set", "key": "autorelease_delay_ms", "text": "400"},
            {"op": "set", "key": "autorelease_delay_ms", "text": "10001"},
            {"op": "set", "key": "feedback_rate", "text": "0"},
            {"op": "set", "key": "feedback_rate", "text": "25"},
            {"op": "set", "key": "sync_address", "text": "gremlin/sync"},
            {"op": "set", "key": "sync_address", "text": " /sync "},
            {"op": "set", "key": "enabled", "flag": False},
            {"op": "set", "key": "enabled", "flag": False},
            {"op": "set", "key": "pad_args", "flag": True},
            {"op": "set", "key": "nonsense", "flag": True},
            {"op": "set", "key": "allow_senders", "flag": True},
            {"op": "set", "key": "announce", "flag": True},
            {"op": "set", "key": "port", "text": "9000"},
            {"op": "set", "key": "find_devices", "flag": True},
            {"op": "set", "key": "find_devices", "flag": False},
            {"op": "fail_write", "on": True},
            {"op": "set", "key": "pad_args", "flag": False},
            {"op": "fail_write", "on": False},
            {"op": "set", "key": "pad_args", "flag": False},
        ],
        "senders": [
            {"op": "add_sender", "text": "nope"},
            {"op": "add_sender", "text": "192.168.1.5"},
            {"op": "add_sender", "text": "192.168.1.5"},
            {"op": "add_sender", "text": "10.0.0.7/24"},
            {"op": "remove_sender", "entry": "10.0.0.0/24"},
            {"op": "remove_sender", "entry": "10.9.9.9"},
            {"op": "fail_write", "on": True},
            {"op": "add_sender", "text": "172.16.0.1"},
            {"op": "remove_sender", "entry": "192.168.1.5"},
        ],
        "targets": [
            {"op": "add_target", "name": "", "host": "h", "port": "1"},
            {"op": "add_target", "name": "default", "host": "h", "port": "1"},
            {"op": "add_target", "name": "Lights", "host": "", "port": "1"},
            {"op": "add_target", "name": "Lights", "host": "bad host", "port": "1"},
            {"op": "add_target", "name": "Lights", "host": "10.0.0.2", "port": "x"},
            {"op": "add_target", "name": " Lights ", "host": " 10.0.0.2 ", "port": "9,001"},
            {"op": "edit_target", "id": "t0", "name": "LIGHTS", "host": "h", "port": "2"},
            {"op": "edit_target", "id": "t0", "name": "Default", "host": "10.0.0.3", "port": "2"},
            {"op": "edit_target", "id": "nope", "name": "x", "host": "h", "port": "2"},
            {"op": "remove_target", "id": "id1"},
            {"op": "remove_target", "id": "id1"},
            {"op": "fail_write", "on": True},
            {"op": "add_target", "name": "Z", "host": "h", "port": "3"},
            {"op": "remove_target", "id": "t0"},
        ],
        "companion": [
            {"op": "companion"},
            {"op": "companion"},
            {"op": "edit_target", "id": "id1", "name": "Companion", "host": "10.0.0.1", "port": "5"},
            {"op": "companion"},
            {"op": "fail_write", "on": True},
            {"op": "remove_target", "id": "id1"},
            {"op": "fail_write", "on": False},
            {"op": "remove_target", "id": "id1"},
            {"op": "fail_write", "on": True},
            {"op": "companion"},
        ],
        "nested": [
            {"op": "signals", "on": True},
            {"op": "set", "key": "pad_args", "flag": True},
            {"op": "set", "key": "port", "text": "9000"},
            {"op": "add_target", "name": "Lights", "host": "10.0.0.2", "port": "9001"},
            {"op": "edit_target", "id": "id1", "name": "Lights", "host": "10.0.0.3", "port": "9001"},
            {"op": "remove_target", "id": "id1"},
            {"op": "companion"},
            {"op": "add_sender", "text": "192.168.1.5"},
            {"op": "add_sender", "text": "192.168.1.5"},
            {"op": "add_sender", "text": "nope"},
            {"op": "remove_sender", "entry": "192.168.1.5"},
            {"op": "fail_write", "on": True},
            {"op": "set", "key": "pad_args", "flag": False},
            {"op": "add_sender", "text": "10.0.0.9"},
            {"op": "fail_write", "on": False},
            {"op": "found_signal", "on": True},
            {"op": "found", "list": [{"name": "TouchOSC", "host": "10.0.0.8", "port": 8000}]},
            {"op": "set", "key": "find_devices", "flag": True},
            {"op": "set", "key": "announce", "flag": True},
        ],
        "wide_rate_is_not_a_server_setting": [
            {"op": "set", "key": "feedback_rate", "text": "99999999999999999999"},
            {"op": "set", "key": "feedback_rate", "text": "-99999999999999999999"},
            {"op": "set", "key": "feedback_rate", "text": "1_000_000_000_000_000_000_000"},
            {"op": "set", "key": "feedback_rate", "text": "1e30"},
            {"op": "set", "key": "port", "text": "99999999999999999999"},
            {"op": "set", "key": "autorelease_delay_ms", "text": "99999999999999999999"},
        ],
        "found_and_pc": [
            {"op": "refresh_found"},
            {"op": "found", "list": [{"name": "TouchOSC", "host": "10.0.0.8", "port": 8000}]},
            {"op": "refresh_found"},
            {"op": "refresh_found"},
            {"op": "add_found", "name": "Default", "host": "10.0.0.8", "port": "8000"},
            {"op": "add_found", "name": "Default", "host": "10.0.0.9", "port": "8000"},
            {"op": "add_found", "name": "", "host": "10.0.0.10", "port": "8000"},
            {"op": "add_found", "name": " ", "host": "10.0.0.11", "port": "8000"},
            {"op": "pc"},
            {"op": "addresses", "list": ["192.168.1.9"]},
            {"op": "pc"},
            {"op": "pc"},
            {"op": "addresses", "list": ["127.0.0.1", "0.0.0.0"]},
            {"op": "pc"},
            {"op": "copy", "text": "10.0.0.5"},
        ],
    }
    out = []
    for name, ops in plans.items():
        world = World()
        world.discovery_calls = []
        OPT._discovery = world.discovery
        OPT.osc_device_file = types_ns(world)
        def local_addresses(w=world):
            return list(w.addresses)

        OPT.local_ipv4_addresses = local_addresses
        real_read_pc = REAL_READ_PC

        def read_pc():
            out = real_read_pc()
            world.record({"m": "pc_addresses", "a": [], "r": out})
            return out

        OPT.OscServerModel._read_pc_addresses = staticmethod(read_pc)
        OPT.add_sender = world.add_sender
        OPT.remove_sender = world.remove_sender
        OPT.trace = type("T", (), {"osc": staticmethod(lambda *a, **k: None)})()
        model = OPT.OscServerModel()
        world.model = model
        fill_found(world, model)
        real_apply = model._apply_discovery

        def apply(key, model=model, world=world, real_apply=real_apply):
            before = len(world.discovery_calls)
            rec = {"m": "apply_discovery", "a": [key, str(model._get("port")), bool(model._get("announce")), bool(model._get("find_devices"))], "r": False}
            world.record(rec)
            world.apply_nrec = world.notices()
            real_apply(key)
            rec["r"] = any(d[0] == "find" for d in world.discovery_calls[before:])

        model._apply_discovery = apply
        events: list[str] = []
        for sig, label in (("changed", "Changed"), ("messageChanged", "Message"), ("foundChanged", "Found"), ("pcAddressesChanged", "PcAddresses")):
            getattr(model, sig).connect(lambda label=label: events.append(label))
        # What the constructor asked.
        fill_found(world, model)
        init_calls = list(world.calls)
        results = []
        for op in ops:
            world.calls.clear()
            events.clear()
            world.discovery_calls.clear()
            ret = None
            kind = op["op"]
            if kind == "set":
                value = op["flag"] if "flag" in op else op["text"]
                ret = model.setValue(op["key"], value)
            elif kind == "add_sender":
                ret = model.addSender(op["text"])
            elif kind == "remove_sender":
                ret = model.removeSender(op["entry"])
            elif kind == "add_target":
                ret = model.addTarget(op["name"], op["host"], op["port"])
            elif kind == "edit_target":
                ret = model.editTarget(op["id"], op["name"], op["host"], op["port"])
            elif kind == "remove_target":
                ret = model.removeTarget(op["id"])
            elif kind == "companion":
                ret = model.addCompanionTarget()
            elif kind == "refresh_found":
                model.refreshFound()
            elif kind == "found":
                world.found = op["list"]
            elif kind == "add_found":
                ret = model.addFoundTarget(op["name"], op["host"], op["port"])
            elif kind == "pc":
                model.refreshPcAddresses()
            elif kind == "addresses":
                world.addresses = op["list"]
            elif kind == "copy":
                ret = model.copyText(op["text"])
            elif kind == "fail_write":
                world.fail_write = op["on"]
            elif kind == "signals":
                world.emit_signals = op["on"]
            elif kind == "found_signal":
                world.found_signal = op["on"]
            if kind == "copy":
                world.calls.append({"m": "copy_text", "a": [op["text"]], "r": False})
            fill_found(world, model)
            calls = [c for c in world.calls]
            disc = [list(d) for d in world.discovery_calls]
            results.append({
                "events": list(events),
                "calls": calls,
                "discovery": disc,
                "ret": ret,
                "state": state(model),
            })
        out.append({"name": name, "init_calls": init_calls, "init_state": None, "ops": ops, "results": results})
    return out


def fill_found(world: World, model) -> None:
    """A `found` record's answer is the list the model made of it."""
    for rec in world.calls:
        if rec["m"] == "found" and rec["r"] is None:
            rec["r"] = copy.deepcopy(model._found)


def types_ns(world: World):
    import types

    ns = types.SimpleNamespace()
    ns.read_server = world.read_server
    ns.read_targets = world.read_targets
    ns.write_server = world.write_server
    ns.write_targets = world.write_targets
    ns.new_id = world.new_id
    ns.SERVER_DEFAULTS = odf.SERVER_DEFAULTS
    ns.sender_entry = odf.sender_entry
    return ns


def state(m) -> dict:
    return {
        "enabled": m.enabled, "host": m.host, "port": m.port,
        "autoreleaseNoArg": m.autoreleaseNoArg, "autoreleaseDelay": m.autoreleaseDelay,
        "padArgs": m.padArgs, "outputEnabled": m.outputEnabled, "replyToSender": m.replyToSender,
        "announce": m.announce, "findDevices": m.findDevices, "message": m.message,
        "messageFailed": m.messageFailed, "allowSenders": m.allowSenders, "targets": m.targets,
        "foundDevices": m.foundDevices, "pcAddresses": m.pcAddresses,
        "discoveryAvailable": m.discoveryAvailable,
    }


def main() -> None:
    golden = {"checks": check_cases(), "scenarios": run_scenarios()}
    (HERE / "golden.json").write_text(json.dumps(golden, indent=1, allow_nan=True), encoding="utf-8")
    print("golden.json:", len(golden["scenarios"]), "scenarios")


if __name__ == "__main__":
    main()
