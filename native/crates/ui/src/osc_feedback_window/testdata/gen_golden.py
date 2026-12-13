# -*- coding: utf-8; -*-
# SPDX-License-Identifier: GPL-3.0-only
# ruff: noqa: E501, ANN001, ANN201, ANN202, ANN204, ANN401, PLR0915, C901

"""Makes golden.json for osc_feedback_window/tests.rs: what the Python OscFeedbackModel (frozen
copy frozen_osc_feedback_model.py) says and asks of OSC's file and its other owners for the
same steps, over in-memory fakes. Every call across the model's boundary is recorded with the
fake's answer; the Rust test replays the answers and checks the calls come in the same order
with the same arguments.

Run from the repo root with the Poetry interpreter and a temporary USERPROFILE:

    python native/crates/ui/src/osc_feedback_window/testdata/gen_golden.py
"""

from __future__ import annotations

import copy
import importlib.util
import json
import pathlib
import sys
import types

HERE = pathlib.Path(__file__).resolve().parent
ROOT = HERE.parents[5]
sys.path.insert(0, str(ROOT))

from PySide6 import QtCore  # noqa: E402

APP = QtCore.QCoreApplication.instance() or QtCore.QCoreApplication([])

import gremlin.windows_event_hook as _hooks  # noqa: E402

# No keyboard or mouse hook on this PC, whatever the modules start on import.
_hooks.enabled = False

from gremlin import action_state, osc_pattern  # noqa: E402
from gremlin import osc_device_file as odf  # noqa: E402


def load(name: str):
    spec = importlib.util.spec_from_file_location(f"frozen_{name}", HERE / f"frozen_{name}.py")
    module = importlib.util.module_from_spec(spec)
    sys.modules[spec.name] = module
    spec.loader.exec_module(module)
    return module


FB = load("osc_feedback_model")
REAL_CHECK = osc_pattern.check
REAL_CLEAN = odf.clean_feedback
REAL_FIND = odf.find_companion_target
REAL_NEW_ROW = FB.new_row

NUMBERS = [
    "1", " 2.5 ", "1,5", "1e3", "-0", "+7", "1_000", "_1", "1_", "1__0", "inf", "-Infinity", "nan", "", "abc",
    "0x10", "1.", ".5", "99999999999999999999", "-99999999999999999999", "1e30", "9223372036854775808", "e5", "1e", "\u0661\u0662", "1 2", "12345678901234567890", "1e22", "0.1", "100.0",
]


def number_cases() -> list[dict]:
    out = []
    for text in NUMBERS:
        n = FB._number(text)
        try:
            w = FB._whole(text)
        except (OverflowError, ValueError) as exc:
            w = {"raises": [type(exc).__name__, str(exc)]}
        out.append({
            "in": text,
            "number": None if n is None else ("nan" if n != n else repr(n)),
            "whole": w,
            "show": None if n is None else FB._show(n),
            "off_on": FB._off_on(text),
        })
    return out


class World:
    def __init__(self) -> None:
        self.ids = 0
        self.server = {k: copy.deepcopy(v) for k, v in odf.SERVER_DEFAULTS.items()}
        self.targets = [{"id": "t0", "name": "Default", "host": "127.0.0.1", "port": 8000}]
        self.rows: list[dict] = []
        self.calls: list[dict] = []
        self.nested = False
        self.muted = False
        self.fail_write = False
        self.fail_ensure = False
        # Python's own signal handlers: what the file says after a write, inside the write.
        self.emit_signals = False
        self.deferred: list[str] = []
        self.model = None
        self.vjoy = [1, 2, 3]
        self.choices = {
            "logical": [{"value": "u1", "text": "Fire"}],
            "osc": [{"value": "o1", "text": "Pad 1"}],
            "action": [{"value": "a1", "text": "Smart Toggle"}],
        }

    def record(self, rec):
        if not self.nested and not self.muted:
            self.calls.append(rec)

    def notices(self):
        """The record of what Python's handlers did inside the call just made."""
        rec = {"m": "take_notices", "a": [], "r": []}
        self.record(rec)
        return rec

    def emitted(self, rec):
        """The write went through: the model's own handler runs inside the write (or,
        inside the Companion target's making, at its end)."""
        if not self.emit_signals:
            return
        if self.nested:
            self.deferred.append("reload")
            return
        rec["r"] = ["reload"]
        self.model.reload()

    def new_id(self):
        self.ids += 1
        return f"id{self.ids}"

    def read_server(self):
        out = copy.deepcopy(self.server)
        self.record({"m": "read_server", "a": [], "r": out})
        return out

    def read_feedback(self):
        out = copy.deepcopy(self.rows)
        self.record({"m": "read_feedback", "a": [], "r": out})
        return out

    def read_targets(self):
        out = copy.deepcopy(self.targets)
        self.record({"m": "read_targets", "a": [], "r": out})
        return out

    def read_inputs(self):
        return [{"uid": "o1", "label": "Pad 1"}]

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

    def write_feedback(self, rows, who=""):
        rec = {"m": "write_feedback", "a": [copy.deepcopy(rows)], "r": True}
        self.record(rec)
        nrec = self.notices()
        if self.fail_write:
            rec["r"] = False
            raise OSError("disk full")
        self.rows = REAL_CLEAN(copy.deepcopy(rows))
        self.emitted(nrec)
        return True

    def clean_feedback(self, raw):
        return REAL_CLEAN(raw)

    def ensure_companion_target(self, who=""):
        if self.fail_ensure:
            raise OSError("disk full")
        target = {"id": self.new_id(), "name": "Companion", "host": "127.0.0.1", "port": 12321}
        self.targets = self.targets + [target]
        # Writing the targets says the file changed.
        if self.emit_signals:
            self.deferred.append("reload")
        return target


def ns_of(world: World):
    ns = types.SimpleNamespace()
    for name in ("read_server", "read_feedback", "read_targets", "read_inputs", "write_server",
                 "write_feedback", "clean_feedback", "ensure_companion_target"):
        setattr(ns, name, getattr(world, name))
    ns.find_companion_target = REAL_FIND
    ns.SERVER_DEFAULTS = odf.SERVER_DEFAULTS
    ns.REPLY = odf.REPLY
    ns.TEMPLATES = odf.TEMPLATES
    ns.SOURCE_KINDS = odf.SOURCE_KINDS
    ns.VALUE_TYPES = odf.VALUE_TYPES
    return ns


def state(m, world) -> dict:
    world.muted = True
    out = {
        "feedbackEnabled": m.feedbackEnabled, "resendRun": m.resendRun, "resendMode": m.resendMode,
        "resendProfile": m.resendProfile, "syncEnabled": m.syncEnabled, "syncAddress": m.syncAddress,
        "feedbackRate": m.feedbackRate, "message": m.message, "kindChoices": m.kindChoices,
        "typeChoices": m.typeChoices, "targetChoices": m.targetChoices, "rows": m.rows,
        "vjoyChoices": m.vjoyChoices, "logicalChoices": m.logicalChoices, "oscChoices": m.oscChoices,
        "actionChoices": m.actionChoices,
    }
    world.muted = False
    return json.loads(json.dumps(out))


def run_scenarios() -> list[dict]:
    row_a = {"id": "r1", "enabled": True, "source": {"kind": "mode", "device": None, "input": None},
             "target": "reply", "address": "/gremlin/mode", "min": 0.0, "max": 1.0, "type": "auto"}
    row_b = {"id": "r2", "enabled": False, "source": {"kind": "vjoy_button", "device": 2, "input": 5},
             "target": "t0", "address": "/btn", "min": 0.0, "max": 1.0, "type": "bool",
             "off_value": "#333333", "on_value": 1, "template": "companion_color", "input": "o1"}
    row_c = {"id": "r3", "enabled": True, "source": {"kind": "action_state", "device": None, "input": None, "action": "a1"},
             "target": "reply", "address": "/act", "min": 1.5, "max": 2.0, "type": "text"}
    plans = {
        "settings": [
            {"op": "setting", "key": "feedback_enabled", "value": False},
            {"op": "setting", "key": "feedback_enabled", "value": False},
            {"op": "setting", "key": "resend_run", "value": True},
            {"op": "setting", "key": "sync_address", "value": "bad"},
            {"op": "setting", "key": "sync_address", "value": "/with space"},
            {"op": "setting", "key": "sync_address", "value": "/x/*"},
            {"op": "setting", "key": "sync_address", "value": " /sync "},
            {"op": "setting", "key": "feedback_rate", "value": "0"},
            {"op": "setting", "key": "feedback_rate", "value": "2.5"},
            {"op": "setting", "key": "feedback_rate", "value": "20"},
            {"op": "setting", "key": "feedback_rate", "value": 30},
            {"op": "setting", "key": "port", "value": "9"},
            {"op": "fail_write", "on": True},
            {"op": "setting", "key": "sync_enabled", "value": False},
            {"op": "fail_write", "on": False},
            {"op": "setting", "key": "sync_enabled", "value": False},
        ],
        "rows": [
            {"op": "add_row"},
            {"op": "add_row"},
            {"op": "remove_row", "index": 5},
            {"op": "remove_row", "index": -1},
            {"op": "remove_row", "index": 1},
            {"op": "fail_write", "on": True},
            {"op": "add_row"},
            {"op": "remove_row", "index": 0},
            {"op": "fail_write", "on": False},
        ],
        "row_values": [
            {"op": "set_rows", "rows": [row_a, row_b, row_c]},
            {"op": "row", "index": 0, "key": "enabled", "value": False},
            {"op": "row", "index": 0, "key": "enabled", "value": False},
            {"op": "row", "index": 0, "key": "kind", "value": "vjoy_axis"},
            {"op": "row", "index": 0, "key": "kind", "value": "vjoy_axis"},
            {"op": "row", "index": 0, "key": "kind", "value": "nope"},
            {"op": "row", "index": 0, "key": "device", "value": "17"},
            {"op": "row", "index": 0, "key": "device", "value": "3"},
            {"op": "row", "index": 0, "key": "input", "value": "x"},
            {"op": "row", "index": 0, "key": "input", "value": "4"},
            {"op": "row", "index": 0, "key": "kind", "value": "logical"},
            {"op": "row", "index": 0, "key": "input", "value": "u1"},
            {"op": "row", "index": 0, "key": "input", "value": ""},
            {"op": "row", "index": 2, "key": "action", "value": " a2 "},
            {"op": "row", "index": 2, "key": "action", "value": ""},
            {"op": "row", "index": 0, "key": "showUnder", "value": "o1"},
            {"op": "row", "index": 0, "key": "show_under", "value": ""},
            {"op": "row", "index": 0, "key": "target", "value": "t0"},
            {"op": "row", "index": 0, "key": "target", "value": ""},
            {"op": "row", "index": 0, "key": "address", "value": "nope"},
            {"op": "row", "index": 0, "key": "address", "value": "/a b"},
            {"op": "row", "index": 0, "key": "address", "value": " /fire "},
            {"op": "row", "index": 0, "key": "min", "value": "x"},
            {"op": "row", "index": 0, "key": "min", "value": "1,5"},
            {"op": "row", "index": 0, "key": "max", "value": 3},
            {"op": "row", "index": 1, "key": "off_value", "value": "#abcdef"},
            {"op": "row", "index": 1, "key": "off_value", "value": ""},
            {"op": "row", "index": 1, "key": "on_value", "value": "2.5"},
            {"op": "row", "index": 1, "key": "on_value", "value": "7"},
            {"op": "row", "index": 1, "key": "on_value", "value": None},
            {"op": "row", "index": 1, "key": "type", "value": "float"},
            {"op": "row", "index": 1, "key": "type", "value": "other"},
            {"op": "row", "index": 1, "key": "bogus", "value": 1},
            {"op": "row", "index": 9, "key": "enabled", "value": True},
            {"op": "fail_write", "on": True},
            {"op": "row", "index": 1, "key": "type", "value": "int"},
        ],
        "raises_and_wide": [
            {"op": "set_rows", "rows": [row_a, row_b, row_c]},
            {"op": "setting", "key": "feedback_rate", "value": "inf"},
            {"op": "setting", "key": "feedback_rate", "value": "-Infinity"},
            {"op": "setting", "key": "feedback_rate", "value": "nan"},
            {"op": "setting", "key": "feedback_rate", "value": "99999999999999999999"},
            {"op": "setting", "key": "feedback_rate", "value": "1e30"},
            {"op": "setting", "key": "feedback_rate", "value": "1e30"},
            {"op": "setting", "key": "feedback_rate", "value": "-99999999999999999999"},
            {"op": "row", "index": 0, "key": "device", "value": "inf"},
            {"op": "row", "index": 0, "key": "device", "value": "99999999999999999999"},
            {"op": "row", "index": 0, "key": "kind", "value": "vjoy_axis"},
            {"op": "row", "index": 0, "key": "input", "value": "nan"},
            {"op": "row", "index": 0, "key": "input", "value": "99999999999999999999"},
            {"op": "row", "index": 0, "key": "min", "value": "inf"},
            {"op": "row", "index": 0, "key": "max", "value": "-inf"},
            {"op": "row", "index": 0, "key": "max", "value": "nan"},
            {"op": "row", "index": 1, "key": "on_value", "value": "inf"},
            {"op": "row", "index": 1, "key": "off_value", "value": "1e30"},
            {"op": "row", "index": 1, "key": "on_value", "value": "nan"},
            {"op": "template", "kind": "companion_text", "params": {"page": "inf", "row": "1", "column": "1"}},
            {"op": "template", "kind": "companion_text", "params": {"page": "1", "row": "nan", "column": "inf"}},
            {"op": "template", "kind": "companion_text", "params": {"page": "1", "row": "1", "column": "-inf"}},
            {"op": "template", "kind": "companion_text", "params": {"page": "1e30", "row": "99999999999999999999", "column": "0"}},
            {"op": "template", "kind": "companion_text", "params": {"page": None, "row": "1", "column": "1"}},
            {"op": "template", "kind": "companion_variable", "params": {"name": None}},
            {"op": "template", "kind": "companion_color", "params": {"page": "1", "off": 0, "on": None}},
        ],
        "nested": [
            {"op": "signals", "on": True},
            {"op": "set_rows", "rows": [row_a]},
            {"op": "setting", "key": "resend_run", "value": False},
            {"op": "setting", "key": "feedback_rate", "value": "30"},
            {"op": "add_row"},
            {"op": "remove_row", "index": 0},
            {"op": "row", "index": 0, "key": "address", "value": "/x"},
            {"op": "template", "kind": "companion_text", "params": {"page": "1", "row": "0", "column": "0"}},
            {"op": "template", "kind": "companion_variable", "params": {"name": "m"}},
            {"op": "fail_write", "on": True},
            {"op": "add_row"},
            {"op": "setting", "key": "resend_run", "value": True},
            {"op": "fail_write", "on": False},
            {"op": "fail_ensure", "on": True},
            {"op": "template", "kind": "companion_color", "params": {}},
        ],
        "templates": [
            {"op": "template", "kind": "blank", "params": {}},
            {"op": "template", "kind": "nope", "params": {}},
            {"op": "template", "kind": "companion_variable", "params": {"name": ""}},
            {"op": "template", "kind": "companion_variable", "params": {"name": "a b"}},
            {"op": "template", "kind": "companion_variable", "params": {"name": "gremlin_mode"}},
            {"op": "template", "kind": "companion_text", "params": {"page": "0", "row": "1", "column": "1"}},
            {"op": "template", "kind": "companion_text", "params": {"page": 1, "row": -1, "column": 1}},
            {"op": "template", "kind": "companion_text", "params": {"page": "2", "row": "3", "column": "4"}},
            {"op": "template", "kind": "companion_color", "params": {"page": "1", "row": "0", "column": "0", "off": "zzz"}},
            {"op": "template", "kind": "companion_color", "params": {"page": "1", "row": "0", "column": "0", "off": "ABCDEF", "on": "#00ff00"}},
            {"op": "template", "kind": "companion_color", "params": {}},
            {"op": "fail_ensure", "on": True},
            {"op": "template", "kind": "companion_text", "params": {"page": "1", "row": "0", "column": "0"}},
            {"op": "fail_ensure", "on": False},
            {"op": "fail_write", "on": True},
            {"op": "template", "kind": "blank", "params": {}},
            {"op": "template", "kind": "companion_variable", "params": {"name": "m"}},
        ],
    }
    out = []
    for name, ops in plans.items():
        world = World()
        FB.osc_device_file = ns_of(world)
        odf.new_id = world.new_id
        FB.trace = types.SimpleNamespace(osc=lambda *a, **k: None)

        def check(address, allow_pattern=True, w=world):
            r = REAL_CHECK(address, allow_pattern=allow_pattern)
            w.record({"m": "check_pattern", "a": [address], "r": r})
            return r

        osc_pattern.check = check

        def vjoy(w=world):
            ids = list(w.vjoy)
            w.record({"m": "vjoy_ids", "a": [], "r": ids})
            return ids

        FB._vjoy_ids = vjoy
        FB.logical_choices = lambda w=world: copy.deepcopy(w.choices["logical"])
        FB._current_profile = lambda: object()
        action_state.stateful_actions = lambda p, w=world: [(c["value"], c["text"]) for c in w.choices["action"]]

        real_new_row = REAL_NEW_ROW

        def new_row(w=world):
            w.nested = True
            try:
                row = real_new_row()
            finally:
                w.nested = False
            w.record({"m": "new_row", "a": [], "r": copy.deepcopy(row)})
            return row

        FB.new_row = new_row
        model = FB.OscFeedbackModel()
        world.model = model
        real_companion = model._companion_target

        def companion(w=world, real=real_companion, model=model):
            targets = copy.deepcopy(model._targets)
            rec = {"m": "companion_target", "a": [targets], "r": None}
            w.record(rec)
            nrec = w.notices()
            w.nested = True
            try:
                try:
                    rec["r"] = real()
                except OSError:
                    rec["r"] = None
                    w.deferred.clear()
                    raise
            finally:
                w.nested = False
            if w.deferred:
                w.deferred.clear()
                nrec["r"] = ["reload"]
                model.reload()
            return rec["r"]

        model._companion_target = companion
        events: list[str] = []
        model.changed.connect(lambda: events.append("Changed"))
        model.messageChanged.connect(lambda: events.append("Message"))
        init_calls = list(world.calls)
        results = []
        for op in ops:
            world.calls.clear()
            events.clear()
            ret = None
            raised = None
            try:
                ret = apply_op(model, world, op, events)
            except (OverflowError, ValueError) as exc:
                raised = [type(exc).__name__, str(exc)]
            results.append({"events": list(events), "calls": list(world.calls), "ret": ret, "raises": raised, "state": state(model, world)})
        out.append({"name": name, "init_calls": init_calls, "ops": ops, "results": results,
                    "choices": copy.deepcopy(world.choices), "vjoy": world.vjoy})
    return out


def apply_op(model, world, op, events):
    ret = None
    kind = op["op"]
    if True:
        if True:
            if kind == "setting":
                ret = model.setSetting(op["key"], op["value"])
            elif kind == "add_row":
                ret = model.addRow()
            elif kind == "remove_row":
                ret = model.removeRow(op["index"])
            elif kind == "row":
                ret = model.setRowValue(op["index"], op["key"], op["value"])
            elif kind == "template":
                ret = model.addTemplateRow(op["kind"], op["params"])
            elif kind == "set_rows":
                world.rows = REAL_CLEAN(copy.deepcopy(op["rows"]))
                model.reload()
            elif kind == "fail_write":
                world.fail_write = op["on"]
            elif kind == "fail_ensure":
                world.fail_ensure = op["on"]
            elif kind == "signals":
                world.emit_signals = op["on"]
    return ret


def main() -> None:
    golden = {"numbers": number_cases(), "scenarios": run_scenarios()}
    (HERE / "golden.json").write_text(json.dumps(golden, indent=1, allow_nan=True), encoding="utf-8")
    print("golden.json:", len(golden["scenarios"]), "scenarios")


if __name__ == "__main__":
    main()
