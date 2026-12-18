# SPDX-License-Identifier: GPL-3.0-only
# ruff: noqa: ANN001, ANN002, ANN003, ANN201, ANN202, ANN204, E501
"""Writes golden.json for binding_pages::osc_layout (OSC page model, fu20-osclayout).

Drives the frozen Python OscLayoutModel (frozen_osc_layout.py here) over fakes for OSC's rows,
its module file (feedback rows, targets), the live state, the OSC Monitor's seen addresses and
the profile; records after every scripted step the return value (or the exception), every
signal, notification, log line and backend write in order, the properties and the rows. The
Rust test replays the same steps over its own copy of the fakes (same setup JSON) and compares
all of it. Same method as control_layout's and hardware_layout's generators (it reuses the
first one's fakes).

Run from the repo root with a temporary USERPROFILE, the venv python, this file.
"""

from __future__ import annotations

import copy
import fnmatch
import json
import logging
import sys
import types
import uuid
from pathlib import Path

HERE = Path(__file__).resolve()
sys.path.insert(0, str(HERE.parents[7]))
sys.path.insert(0, str(HERE.parent))
sys.path.insert(0, str(HERE.parents[2] / "control_layout" / "testdata"))

import frozen_osc_layout as ol  # noqa: E402
import gen_golden as base  # noqa: E402
from PySide6 import QtCore  # noqa: E402

import gremlin.windows_event_hook as _hooks  # noqa: E402

# No keyboard or mouse hook on this PC, whatever the modules start on import.
_hooks.enabled = False

from gremlin import osc_device_file as real_odf  # noqa: E402
from gremlin.modules import store as real_store  # noqa: E402
from gremlin.types import InputType  # noqa: E402
from gremlin.ui import osc_device_model as real_odm  # noqa: E402
from gremlin.ui import osc_feedback_model as real_fb  # noqa: E402

LOG = base.LOG
S: dict = {}
OSC_UUID = "a7c3e91b-4d2f-4e18-9b06-2f8c1d5a6e70"


def js(value) -> str:
    return json.dumps(value, separators=(",", ":"), ensure_ascii=False, sort_keys=True)


class Row:
    def __init__(self, d: dict) -> None:
        self.d = d
        self.uid = d["uid"]
        self.input_type = (
            InputType.JoystickAxis if d["kind"] == "axis" else InputType.JoystickButton
        )
        self.input_id = d["id"]
        self.label = d["label"]
        self.mode = d["mode"]
        self.source = d["source"]
        self.range_min = d["range_min"]
        self.range_max = d["range_max"]
        self.enc_format = d["enc_format"]
        self.enc_output = d["enc_output"]
        self.enc_step = d["enc_step"]
        self.enc_accel = d["enc_accel"]
        self.delay_ms = d["delay_ms"]
        self.cmd_mode = d["cmd_mode"]
        self.data = list(d["data"])
        self.trigger = d["trigger"]
        self.invert = d["invert"]
        self.deadzone = tuple(d["deadzone"])
        self.is_pattern = d["is_pattern"]

    def __eq__(self, other) -> bool:
        return isinstance(other, Row) and self.uid == other.uid

    def to_dict(self) -> dict:
        d = dict(self.d)
        d.update(
            label=self.label,
            mode=self.mode,
            invert=self.invert,
            trigger=self.trigger,
            delay_ms=self.delay_ms,
            range_min=self.range_min,
            range_max=self.range_max,
            deadzone=list(self.deadzone),
        )
        return d


class Rows:
    def __init__(self, sc: dict) -> None:
        self.items = [Row(copy.deepcopy(d)) for d in sc["osc_inputs"]]
        self.layout = copy.deepcopy(sc["layout"])
        self.names = dict(sc["names"])

    def rows(self):
        return list(self.items)

    def by_uid(self, uid):
        for r in self.items:
            if r.uid == uid:
                return r
        return None

    def uid_of(self, kind, input_id):
        for r in self.items:
            if r.input_type == kind and r.input_id == input_id:
                return r.uid
        return None

    def set_layout(self, layout, names) -> None:
        LOG.append("set_layout(" + js(layout) + "," + js(names) + ")")
        self.layout = copy.deepcopy(layout)
        self.names = dict(names)

    def to_dict(self) -> dict:
        return {"inputs": [r.to_dict() for r in self.items]}

    def load_dict(self, data, keep_unreadable=False) -> None:
        LOG.append("load_rows(" + js(data["inputs"]) + ")")
        self.items = [Row(copy.deepcopy(d)) for d in data["inputs"]]

    def mark_dirty(self) -> None:
        LOG.append("mark_dirty")

    def delete(self, uid) -> None:
        LOG.append(f"delete_row({uid})")
        self.items = [r for r in self.items if r.uid != uid]


class Device:
    @property
    def rows(self):
        return S["rows"]


class Runtime(QtCore.QObject):
    liveChanged = QtCore.Signal(str)

    def live(self, uid):
        found = S["live"].get(uid)
        return copy.deepcopy(found) if found is not None else None

    def take_press(self, uid):
        return S["presses"].pop(uid, False)

    def send_test(self, uid, kind, value=None):
        LOG.append(f"send_test({uid},{kind},{'-' if value is None else value})")
        return S["send_ok"]


RUNTIME = None


def runtime():
    global RUNTIME
    if RUNTIME is None:
        RUNTIME = Runtime()
    return RUNTIME


FEEDBACK_LOG = "write_feedback("


def odf() -> types.SimpleNamespace:
    ns = types.SimpleNamespace(
        REPLY=real_odf.REPLY,
        SOURCE_KINDS=real_odf.SOURCE_KINDS,
        VALUE_TYPES=real_odf.VALUE_TYPES,
        FEEDBACK_KEY="feedback",
    )
    ns.path = lambda: "osc.json"
    ns.read_feedback = lambda: copy.deepcopy(S["feedback"])
    ns.read_targets = lambda: copy.deepcopy(S["targets"])
    ns.read_server = lambda: {"autorelease_delay_ms": S["delay"]}
    ns.clean_feedback = lambda rows: copy.deepcopy(rows)

    def new_id():
        S["ids"] += 1
        return f"new{S['ids']}"

    ns.new_id = new_id

    def write_feedback(rows, who=""):
        if S.get("write_fails"):
            raise OSError("disk full")
        LOG.append(f"write_feedback({who},{js(rows)})")
        S["feedback"] = copy.deepcopy(rows)
        return True

    ns.write_feedback = write_feedback

    def find_companion_target(targets=None):
        for t in S["targets"] if targets is None else targets:
            if t.get("companion"):
                return copy.deepcopy(t)
        return None

    ns.find_companion_target = find_companion_target

    def ensure_companion_target(who=""):
        if S.get("companion_fails"):
            raise OSError("no companion")
        LOG.append(f"ensure_companion_target({who})")
        t = {
            "id": "companion",
            "name": "Companion",
            "host": "127.0.0.1",
            "port": 12321,
            "companion": True,
        }
        S["targets"].append(t)
        return copy.deepcopy(t)

    ns.ensure_companion_target = ensure_companion_target
    return ns


def match_seen(address, seen=None):
    text = str(address or "").strip()
    if not text or "!" in text:
        return []
    seen = list(S["seen"]) if seen is None else seen
    if any(c in text for c in "*?"):
        return [a for a in seen if fnmatch.fnmatchcase(a, text)]
    return [a for a in seen if a.casefold() == text.casefold()]


def odm() -> types.SimpleNamespace:
    ns = types.SimpleNamespace(
        **{k: getattr(real_odm, k) for k in dir(real_odm) if not k.startswith("__")}
    )
    ns.seen_addresses = lambda: list(S["seen"])
    ns.seen_matching = match_seen
    ns.last_edit = lambda: (S["serial"], S["label"])

    def emit_modified():
        LOG.append("emit_modified")

    ns._emit_modified = emit_modified

    def update_settings(uid, src):
        LOG.append(f"update_settings({uid},{js(src)})")
        why = S["update_errors"].get(uid, "")
        if why:
            return why
        row = S["rows"].by_uid(uid)
        if row is None:
            return "That input isn't there anymore."
        for key, value in src.items():
            if key == "address":
                row.label = str(value)
            elif key == "deadzone_low":
                row.deadzone = (value, row.deadzone[1])
            elif key == "deadzone_high":
                row.deadzone = (row.deadzone[0], value)
            elif key in (
                "invert",
                "mode",
                "trigger",
                "delay_ms",
                "range_min",
                "range_max",
            ):
                setattr(row, key, value)
        if S.get("nested"):
            # Python's signal runs the model's handler inside the call.
            S["model"]._on_external()
        return ""

    ns.update_settings = update_settings
    ns.has_actions = lambda row: row.uid in S["has_actions"]
    ns.companion_text = lambda row: f"companion for {row.label}"

    def copy_text(text):
        LOG.append(f"copy_text({text})")
        return True

    ns.copy_text = copy_text
    return ns


def fb() -> types.SimpleNamespace:
    ns = types.SimpleNamespace(
        **{k: getattr(real_fb, k) for k in dir(real_fb) if not k.startswith("__")}
    )

    def rows_for_page(rows=None, profile=None):
        actions = copy.deepcopy(S["action_inputs"]) if profile is not None else {}
        out = []
        for row in rows:
            entry = real_fb._entry(row)
            entry["placement"] = real_fb.placement(row, actions)
            out.append(entry)
        return out

    ns.rows_for_page = rows_for_page
    ns.new_row = lambda: copy.deepcopy(S["new_row"])

    def template_row(kind, params, target_id):
        found = S["templates"][kind]
        if isinstance(found, str):
            return found
        row = copy.deepcopy(found)
        row["target"] = target_id
        return row

    ns.template_row = template_row

    def check_address(text):
        address = str(text).strip()
        if not address.startswith("/") or " " in address:
            return "An OSC address starts with / and has no spaces, for example /fire."
        return pattern_check(address, False)

    ns.check_address = check_address
    ns._vjoy_ids = lambda: list(S["vjoy_ids"])
    ns.logical_choices = lambda: [
        {"value": v, "text": t} for v, t in S["logical"].items()
    ]

    class Choices:
        def __init__(self, parent=None) -> None:
            for name in (
                "kindChoices",
                "targetChoices",
                "typeChoices",
                "vjoyChoices",
                "logicalChoices",
                "oscChoices",
                "actionChoices",
            ):
                setattr(self, name, [])

    ns.OscFeedbackModel = Choices
    return ns


def pattern_check(text, allow_pattern=True) -> str:
    if "!" in text:
        return "bad pattern"
    if not allow_pattern and any(c in text for c in "*?"):
        return "no patterns here"
    return ""


class FakeStore:
    normalize_layout = staticmethod(real_store.normalize_layout)

    @staticmethod
    def read_path(path) -> dict:
        return (
            {"feedback": copy.deepcopy(S["stored_feedback"])}
            if S.get("stored_feedback") is not None
            else {"feedback": copy.deepcopy(S["feedback"])}
        )


class OProfile(base.FakeProfile):
    @property
    def inputs(self):
        outer = self

        class _Inputs:
            def get(s, guid, default=None):
                LOG.append("profile.inputs")
                return outer.inputs_list if str(guid) == str(base.GUID) else default

            def append(s, x):
                outer.inputs_list.append(x)

        return _Inputs()


class OPage(ol.OscLayoutModel):
    def __init__(self, sc: dict) -> None:
        self.sc = sc
        self.profile_ = OProfile(sc) if sc.get("profile", True) else None
        super().__init__()

    def _profile(self):
        return self.profile_


def install(sc: dict) -> None:
    S.clear()
    S.update(
        rows=Rows(sc),
        feedback=copy.deepcopy(sc["feedback"]),
        targets=copy.deepcopy(sc["targets"]),
        live=copy.deepcopy(sc["live"]),
        presses={},
        send_ok=sc.get("send_ok", True),
        now=sc["now"],
        seen=list(sc["seen"]),
        serial=0,
        label="",
        delay=sc["delay"],
        ids=0,
        update_errors=dict(sc.get("update_errors", {})),
        has_actions=list(sc.get("has_actions", [])),
        action_inputs=dict(sc.get("action_inputs", {})),
        actions=dict(sc.get("actions", {})),
        logical=dict(sc.get("logical", {})),
        vjoy_ids=list(sc.get("vjoy_ids", [1])),
        new_row=copy.deepcopy(sc["new_row"]),
        templates=copy.deepcopy(sc["templates"]),
        highlight=sc.get("highlight", True),
        suspend=False,
        running=False,
    )
    ol.OscDevice = lambda: Device()
    ol.OscRuntime = runtime
    ol.osc_device_file = odf()
    ol.osc_device_model = odm()
    ol.osc_feedback_model = fb()
    ol.store = FakeStore
    ol.osc_pattern = types.SimpleNamespace(
        check=lambda text, allow_pattern=True: pattern_check(text, allow_pattern)
    )
    ol.clock = types.SimpleNamespace(now=lambda: S["now"])
    ol.Configuration = lambda: types.SimpleNamespace(value=lambda *a: S["highlight"])
    ol.shared_state = types.SimpleNamespace(
        suspend_input_highlighting=lambda: S["suspend"],
        runtime_active=lambda: S["running"],
        current_profile=None,
    )
    ol.stateful_labels = lambda profile: {} if profile is None else dict(S["actions"])
    ol._logical_names = lambda: {
        c["value"]: c["text"] for c in ol.osc_feedback_model.logical_choices()
    }

    def single_shot(ms, fn):
        LOG.append(f"schedule_release({max(1, int(ms))})")

    QtCore.QTimer.singleShot = staticmethod(single_shot)


def strip_choices(value):
    if isinstance(value, dict) and "choices" in value:
        value = dict(value)
        del value["choices"]
    return value


def props(m) -> dict:
    out = base.props(m)
    out.update(
        feedbackMessage=m.feedbackMessage,
        feedbackEditor=strip_choices(m.feedbackEditor),
        stamp=m.stamp,
        feedbackDirty=m.feedbackDirty(),
        kinds=[m.kindAt(i) for i in range(-1, len(m._live_uids) + 1)],
        values=[m.valueAt(i) for i in range(-1, len(m._live_uids) + 1)],
    )
    return out


def run_op(m, op: dict):
    name = op["op"]
    args = op.get("args", [])
    if name == "feedback_changed":
        m._on_feedback_changed()
        return None
    if name == "logical_changed":
        m._on_logical_changed()
        return None
    if name == "osc_modified":
        m._on_external()
        return None
    if name == "file_read":
        m._on_file_read()
        return None
    if name == "live":
        S["live"][args[0]] = copy.deepcopy(op["state"])
        if op.get("press"):
            S["presses"][args[0]] = True
        m._on_live(args[0])
        return None
    if name == "set_osc":
        S.update(op["osc"])
        return None
    if name == "edit_note":
        S["serial"] += 1
        S["label"] = op["label"]
        return None
    if name == "poke_row":
        S["rows"].by_uid(args[0]).d.update(op["fields"])
        for k, v in op["fields"].items():
            setattr(S["rows"].by_uid(args[0]), k, v)
        return None
    if name == "poke_feedback":
        S["feedback"] = copy.deepcopy(op["rows"])
        return None
    if name == "set_state":
        base.STATE.update(op["state"])
        return None
    if name == "undo":
        m.undo()
        return None
    if name == "redo":
        m.redo()
        return None
    if name == "beginFeedback":
        return strip_choices(m.beginFeedback(*args))
    if name == "editSettingsFor":
        return m.editSettingsFor(*args)
    return base.run_op(m, op)


def run_scenario(sc: dict) -> dict:
    base.STATE.clear()
    LOG.clear()
    install(sc["setup"])
    base.GUID = OSC_UUID
    m = OPage(sc["setup"])
    S["model"] = m
    base.connect(m)
    m.feedbackMessageChanged.connect(lambda: LOG.append("feedbackMessageChanged"))
    m.feedbackEditorChanged.connect(lambda: LOG.append("feedbackEditorChanged"))
    m.stampChanged.connect(lambda: LOG.append("stampChanged"))
    m.followInput.connect(lambda k: LOG.append(f"followInput|{k}"))
    m.dataChanged.disconnect()
    names = {int(k): bytes(v.data()).decode() for k, v in m.roleNames().items()}

    def changed(a, b, roles=None) -> None:
        shown = ",".join(names[int(r)] for r in roles or [])
        LOG.append(f"dataChanged({a.row()},{b.row()})" + (f"[{shown}]" if shown else ""))

    m.dataChanged.connect(changed)
    LOG.clear()
    out = {"name": sc["name"], "setup": sc["setup"], "steps": []}
    last_rows = [dict(r) for r in m._rows]
    for op in sc["steps"]:
        LOG.clear()
        rec = {"op": op}
        try:
            rec["ret"] = run_op(m, op)
        except Exception as exc:  # noqa: BLE001
            rec["raised"] = f"{type(exc).__name__}: {exc}"
        rec["events"] = list(LOG)
        LOG.clear()
        rec["props"] = props(m)
        rows = [dict(r) for r in m._rows]
        rec["rows"] = "same" if rows == last_rows else rows
        last_rows = rows
        LOG.clear()
        out["steps"].append(rec)
    return out


def btn(uid, i, label, **kw) -> dict:
    d = {
        "uid": uid,
        "kind": "button",
        "id": i,
        "label": label,
        "mode": "button",
        "source": 0,
        "range_min": 0.0,
        "range_max": 1.0,
        "enc_format": "auto",
        "enc_output": "axis",
        "enc_step": 0.05,
        "enc_accel": "off",
        "delay_ms": None,
        "cmd_mode": "message",
        "data": [],
        "trigger": False,
        "invert": False,
        "deadzone": [0.0, 0.0],
        "is_pattern": False,
    }
    d.update(kw)
    return d


def fbrow(rid, kind="mode", target="reply", address="/gremlin/mode", **kw) -> dict:
    d = {
        "id": rid,
        "enabled": True,
        "source": {"kind": kind, "device": None, "input": None},
        "target": target,
        "address": address,
        "min": 0.0,
        "max": 1.0,
        "type": "auto",
    }
    d.update(kw)
    return d


def seq(label, dest, tag="map-to-vjoy"):
    return {"label": label, "dest": dest, "leaves": [[tag, label, dest]]}


def setup_osc() -> dict:
    return {
        "osc_inputs": [
            btn("u1", 1, "/fire", delay_ms=40),
            btn(
                "u2",
                2,
                "/btn/*",
                is_pattern=True,
                mode="button",
                trigger=True,
                delay_ms=80,
            ),
            btn("u3", 3, "/data", cmd_mode="data", data=["a", "b"]),
            btn(
                "u4",
                4,
                "/enc",
                mode="encoder",
                enc_format="signed",
                enc_output="pulse_cw",
                delay_ms=25,
                enc_accel="medium",
            ),
            btn(
                "u5",
                5,
                "/enc2",
                mode="encoder",
                enc_output="axis",
                enc_step=0.1,
                invert=True,
                deadzone=[0.1, 0.2],
            ),
            {
                **btn(
                    "a1",
                    1,
                    "/fader1",
                    mode="axis",
                    range_min=-1.0,
                    range_max=1.0,
                    source=2,
                ),
                "kind": "axis",
            },
            {
                **btn(
                    "a2", 2, "/fader2", mode="axis", invert=True, deadzone=[0.0, 0.5]
                ),
                "kind": "axis",
            },
        ],
        "layout": {
            "groups": ["Left", "Right"],
            "order": ["osc:u3", "osc:a1", "osc:gone", "osc:u1"],
            "group_of": {"osc:u3": "Left", "osc:a1": "Right", "osc:u4": "Missing"},
        },
        "names": {"osc:u1": "Fire", "osc:u3": "   ", "osc:a1": "Throttle"},
        "feedback": [
            fbrow(
                "f1",
                "osc_input",
                "reply",
                "/fire",
                source={"kind": "osc_input", "device": None, "input": "u1"},
            ),
            fbrow(
                "f2",
                "vjoy_button",
                "t1",
                "/vj",
                source={"kind": "vjoy_button", "device": 1, "input": 3},
                on_value="ON",
            ),
            fbrow("f3", "mode"),
            fbrow(
                "f4",
                "action_state",
                "reply",
                "/act",
                source={
                    "kind": "action_state",
                    "device": None,
                    "input": None,
                    "action": "act-1",
                },
            ),
            fbrow(
                "f5",
                "action_state",
                "gone",
                "/act2",
                source={
                    "kind": "action_state",
                    "device": None,
                    "input": None,
                    "action": "act-9",
                },
            ),
            fbrow(
                "f6",
                "logical",
                "t1",
                "/logic",
                source={"kind": "logical", "device": None, "input": "lg1"},
            ),
            fbrow(
                "f7",
                "osc_input",
                "reply",
                "/other",
                source={"kind": "osc_input", "device": None, "input": "a1"},
                input="u2",
            ),
            fbrow("f8", "paused", "t1", "/paused"),
            fbrow(
                "f9",
                "vjoy_axis",
                "t1",
                "/vja",
                source={"kind": "vjoy_axis", "device": 2, "input": 1},
                min=0.5,
                max=2.5,
            ),
        ],
        "targets": [
            {"id": "t1", "name": "", "host": "10.0.0.5", "port": 9000},
            {"id": "t2", "name": "Console", "host": "10.0.0.6", "port": 9001},
        ],
        "live": {
            "u1": {"pressed": True, "last_seen": 995.0, "synthetic": False},
            "a1": {"axis": 0.456, "last_seen": 100.0},
            "u4": {"value": 3, "last_seen": 10.0},
            "u2": {"pressed": False, "last_seen": 940.0, "synthetic": True},
        },
        "now": 1000.0,
        "seen": ["/btn/1", "/btn/2", "/fire", "/other"],
        "delay": 120,
        "modes": ["Default", "Alt"],
        "action_inputs": {"act-1": "u3"},
        "actions": {"act-1": "Smart Toggle One"},
        "logical": {"lg1": "Logical Button 1"},
        "has_actions": ["u1"],
        "new_row": fbrow("", "mode", "reply", "/gremlin/mode"),
        "templates": {
            "companion_text": fbrow(
                "", "mode", "reply", "/location/1/0/0/style/text", type="text"
            ),
            "companion_color": "Type a color as #rrggbb, for example #2a7a46.",
        },
        "update_errors": {"u5": "Address clash"},
        "vjoy_ids": [1, 2],
    }


def scenarios() -> list[dict]:
    s = setup_osc()
    # The profile has actions on OSC's button 1 (Default) and axis 1 (Alt).
    s["inputs"] = [
        {
            "kind": "button",
            "id": 1,
            "mode": "Default",
            "sequences": [seq("Map to vJoy", "vJoy 1 Button 1")],
        },
        {
            "kind": "axis",
            "id": 1,
            "mode": "Alt",
            "sequences": [seq("Map to vJoy", "vJoy 1 Axis 1")],
        },
    ]
    rows = {
        "name": "rows_filters_and_live",
        "setup": s,
        "steps": [
            {"op": "setFilter", "args": ["fire", "all", False, False, False]},
            {"op": "setFilter", "args": ["", "button", False, False, False]},
            {"op": "setFilter", "args": ["", "axis", False, False, False]},
            {"op": "setFilter", "args": ["feedback", "all", False, False, False]},
            {"op": "setFilter", "args": ["", "all", True, False, False]},
            {"op": "setFilter", "args": ["", "all", False, True, False]},
            {"op": "setFilter", "args": ["", "all", False, False, True]},
            {"op": "setFilter", "args": ["", "all", False, False, False]},
            {"op": "setPatternsOnly", "args": [True]},
            {"op": "setPatternsOnly", "args": [False]},
            {"op": "setMode", "args": ["Alt"]},
            {"op": "setMode", "args": ["Default"]},
            {"op": "lastSeenText", "args": [0.0]},
            {"op": "lastSeenText", "args": [950.0]},
            {"op": "lastSeenText", "args": [100.0]},
            {"op": "lastSeenText", "args": [-10000.0]},
            {"op": "keyOfUid", "args": ["u1"]},
            {"op": "keyOfUid", "args": ["nope"]},
            {"op": "addressOf", "args": ["parent:button:1"]},
            {"op": "addressOf", "args": ["parent:button:77"]},
            {"op": "kindOf", "args": ["parent:axis:1"]},
            {"op": "kindOf", "args": ["parent:button:1"]},
            {"op": "kindOf", "args": ["junk"]},
            {"op": "kindOf", "args": ["parent:bogus:1"]},
            {"op": "matchesSeen", "args": ["/btn/*"]},
            {"op": "matchesSeen", "args": ["/FIRE"]},
            {"op": "matchesSeen", "args": ["bad!"]},
            {"op": "addressError", "args": ["/ok"]},
            {"op": "addressError", "args": ["  /x!  "]},
            {"op": "isFeedbackKey", "args": ["feedback:f1"]},
            {"op": "isFeedbackKey", "args": ["parent:button:1"]},
            {
                "op": "live",
                "args": ["u1"],
                "state": {"pressed": False, "last_seen": 999.0},
            },
            {
                "op": "live",
                "args": ["u1"],
                "state": {"pressed": True, "last_seen": 1000.0},
            },
            {
                "op": "live",
                "args": ["u1"],
                "state": {"pressed": True, "last_seen": 1000.0},
                "press": True,
            },
            {"op": "set_osc", "osc": {"suspend": True}},
            {
                "op": "live",
                "args": ["u1"],
                "state": {"pressed": False, "last_seen": 1000.0},
            },
            {
                "op": "live",
                "args": ["u1"],
                "state": {"pressed": True, "last_seen": 1000.0},
            },
            {"op": "set_osc", "osc": {"suspend": False, "highlight": False}},
            {
                "op": "live",
                "args": ["u1"],
                "state": {"pressed": False, "last_seen": 1000.0},
            },
            {
                "op": "live",
                "args": ["u1"],
                "state": {"pressed": True, "last_seen": 1001.0},
            },
            {"op": "set_osc", "osc": {"highlight": True, "now": 1100.0}},
            {
                "op": "live",
                "args": ["a1"],
                "state": {"axis": -0.5, "last_seen": 1090.0},
            },
            {"op": "live", "args": ["u4"], "state": {"value": "x", "last_seen": 1.0}},
            {
                "op": "live",
                "args": ["u2"],
                "state": {"pressed": True, "last_seen": 1099.0},
            },
            {
                "op": "set_osc",
                "osc": {"seen": ["/btn/1", "/btn/2", "/btn/3", "/btn/4"]},
            },
            {
                "op": "live",
                "args": ["u2"],
                "state": {"pressed": False, "last_seen": 1099.0},
            },
            {"op": "live", "args": ["u5"], "state": {"value": None}},
            {"op": "live", "args": ["zzz"], "state": {"value": 1}},
            {"op": "set_osc", "osc": {"running": True}},
            {
                "op": "live",
                "args": ["u1"],
                "state": {"pressed": False, "last_seen": 1100.0},
            },
            {
                "op": "live",
                "args": ["u1"],
                "state": {"pressed": True, "last_seen": 1100.0},
            },
            {"op": "poke_row", "args": ["u1"], "fields": {"mode": "encoder"}},
            {"op": "osc_modified"},
            {"op": "file_read"},
            {"op": "feedback_changed"},
            {"op": "logical_changed"},
            {"op": "profile_changed"},
            {"op": "cant_send"},
        ],
    }
    edits = {
        "name": "layout_edits_and_undo",
        "setup": s,
        "steps": [
            {"op": "addGroup", "args": ["  New   Group "]},
            {"op": "addGroup", "args": ["left"]},
            {"op": "renameGroup", "args": ["New Group", "Mine"]},
            {"op": "renameGroup", "args": ["Nope", "x"]},
            {"op": "renameGroup", "args": ["Mine", "  "]},
            {"op": "renameGroup", "args": ["Mine", "RIGHT"]},
            {"op": "removeGroup", "args": ["Mine"]},
            {"op": "setUserName", "args": ["parent:button:1", "Trigger Two"]},
            {"op": "setUserName", "args": ["parent:button:1", "/fire"]},
            {"op": "setUserName", "args": ["parent:button:1", ""]},
            {"op": "setUserName", "args": ["parent:button:77", "x"]},
            {"op": "setSelection", "args": [["parent:button:1", "parent:button:2"]]},
            {"op": "moveSelected", "args": ["Right"]},
            {"op": "moveSelected", "args": ["Fresh"]},
            {"op": "moveRow", "args": ["group:Right", "group:Left"]},
            {"op": "moveRow", "args": ["parent:axis:1", "parent:button:2"]},
            {"op": "moveParent", "args": ["parent:button:2", "parent:axis:2", "after"]},
            {
                "op": "moveParent",
                "args": ["parent:axis:2", "parent:button:1", "before"],
            },
            {"op": "sortBySystem"},
            {"op": "sortByName"},
            {"op": "sortGroupNames"},
            {"op": "moveGroupUp", "args": ["Right"]},
            {"op": "moveGroupDown", "args": ["Left"]},
            {"op": "deleteParents", "args": [["parent:button:2"]]},
            {"op": "clearAll"},
        ]
        + [{"op": "undo"} for _ in range(9)]
        + [{"op": "redo"} for _ in range(5)]
        + [
            {"op": "edit_note", "label": "Add Input"},
            {"op": "poke_row", "args": ["u3"], "fields": {"label": "/changed"}},
            {"op": "osc_modified"},
            {"op": "osc_modified"},
            {"op": "undo"},
            {"op": "set_state", "state": {"locked": True}},
            {"op": "addGroup", "args": ["Locked"]},
            {"op": "clearAll"},
            {"op": "undo"},
            {"op": "set_state", "state": {"locked": False}},
        ],
    }
    settings = {
        "name": "settings_send_test_companion",
        "setup": s,
        "steps": [
            {"op": "sendTest", "args": ["parent:button:1", "press", 0.0]},
            {"op": "sendTest", "args": ["parent:button:2", "press", 0.0]},
            {"op": "sendTest", "args": ["parent:button:1", "release", 0.0]},
            {"op": "sendTest", "args": ["parent:axis:1", "value", 0.25]},
            {"op": "sendTest", "args": ["parent:axis:1", "bogus", 0.25]},
            {"op": "sendTest", "args": ["parent:button:77", "press", 0.0]},
            {"op": "set_osc", "osc": {"send_ok": False}},
            {"op": "sendTest", "args": ["parent:button:3", "press", 0.0]},
            {"op": "changeAddress", "args": ["parent:button:1", "/new"]},
            {"op": "changeAddress", "args": ["parent:button:5", "/clash"]},
            {"op": "changeAddress", "args": ["parent:button:77", "/x"]},
            {"op": "editSettingsFor", "args": [["parent:button:1"]]},
            {
                "op": "editSettingsFor",
                "args": [["parent:button:1", "parent:button:2", "parent:button:1"]],
            },
            {
                "op": "editSettingsFor",
                "args": [["parent:axis:1", "parent:axis:2", "parent:button:5"]],
            },
            {"op": "editSettingsFor", "args": [["parent:axis:1", "parent:axis:2"]]},
            {"op": "editSettingsFor", "args": [[]]},
            {
                "op": "applySettings",
                "args": [
                    ["parent:button:1", "parent:button:2"],
                    {"address": "/x", "trigger": True},
                ],
            },
            {
                "op": "applySettings",
                "args": [["parent:button:1"], {"address": "/solo"}],
            },
            {
                "op": "applySettings",
                "args": [["parent:button:5", "parent:button:1"], {"mode": "axis"}],
            },
            {"op": "applySettings", "args": [["parent:button:77"], {}]},
            {"op": "setInverted", "args": ["parent:axis:1", True]},
            {"op": "setInverted", "args": ["parent:axis:2", True]},
            {"op": "setInverted", "args": ["parent:button:1", True]},
            {"op": "setInverted", "args": ["parent:button:5", False]},
            {"op": "setInverted", "args": ["parent:button:77", True]},
            {"op": "copyForCompanion", "args": ["parent:button:1"]},
            {"op": "copyForCompanion", "args": ["parent:button:77"]},
            {"op": "set_osc", "osc": {"nested": True}},
            {"op": "edit_note", "label": "From a window"},
            {"op": "changeAddress", "args": ["parent:button:1", "/nested"]},
            {"op": "applySettings", "args": [["parent:button:1", "parent:button:2"], {"trigger": False}]},
            {"op": "setInverted", "args": ["parent:axis:1", True]},
            {"op": "undo"},
            {"op": "set_osc", "osc": {"nested": False}},
            {"op": "set_state", "state": {"locked": True}},
            {"op": "changeAddress", "args": ["parent:button:1", "/blocked"]},
            {
                "op": "applySettings",
                "args": [["parent:button:1"], {"address": "/blocked"}],
            },
            {"op": "setInverted", "args": ["parent:axis:1", False]},
            {"op": "undo"},
        ],
    }
    feedback = {
        "name": "feedback_rows_and_editor",
        "setup": s,
        "steps": [
            {"op": "addFeedback", "args": ["parent:button:1"]},
            {"op": "addFeedback", "args": ["parent:button:2"]},
            {"op": "addFeedback", "args": ["parent:button:77"]},
            {"op": "addCompanionFeedback", "args": ["parent:button:1", "text"]},
            {"op": "addCompanionFeedback", "args": ["parent:button:1", "color"]},
            {"op": "addCompanionFeedback", "args": ["parent:button:1", "bogus"]},
            {"op": "addCompanionFeedback", "args": ["parent:button:77", "text"]},
            {"op": "setFeedbackEnabled", "args": ["feedback:f1", False]},
            {"op": "setFeedbackEnabled", "args": ["feedback:f1", False]},
            {"op": "setFeedbackEnabled", "args": ["feedback:f1", True]},
            {"op": "setFeedbackEnabled", "args": ["feedback:nope", True]},
            {"op": "duplicateFeedback", "args": ["feedback:f2"]},
            {"op": "duplicateFeedback", "args": ["feedback:nope"]},
            {"op": "deleteFeedback", "args": ["feedback:f3"]},
            {"op": "deleteFeedback", "args": ["feedback:nope"]},
            {"op": "undo"},
            {"op": "undo"},
            {"op": "redo"},
            {"op": "set_state", "state": {"locked": True}},
            {"op": "setFeedbackEnabled", "args": ["feedback:f1", False]},
            {"op": "undo"},
            {"op": "redo"},
            {"op": "addGroup", "args": ["Blocked"]},
            {"op": "set_state", "state": {"locked": False}},
            {"op": "beginFeedback", "args": ["feedback:f2"]},
            {"op": "beginFeedback", "args": ["feedback:nope"]},
            {"op": "beginFeedback", "args": ["feedback:f4"]},
            {"op": "setFeedbackField", "args": ["address", "/changed"]},
            {"op": "setFeedbackField", "args": ["address", "nope"]},
            {"op": "setFeedbackField", "args": ["address", "/has space"]},
            {"op": "setFeedbackField", "args": ["address", "/pat*"]},
            {"op": "setFeedbackField", "args": ["address", "/bang!"]},
            {"op": "setFeedbackField", "args": ["kind", "vjoy_button"]},
            {"op": "setFeedbackField", "args": ["kind", "bogus"]},
            {"op": "setFeedbackField", "args": ["device", "3"]},
            {"op": "setFeedbackField", "args": ["device", "17"]},
            {"op": "setFeedbackField", "args": ["device", "x"]},
            {"op": "setFeedbackField", "args": ["input", "5"]},
            {"op": "setFeedbackField", "args": ["input", "0"]},
            {"op": "setFeedbackField", "args": ["input", "2.5"]},
            {"op": "setFeedbackField", "args": ["kind", "osc_input"]},
            {"op": "setFeedbackField", "args": ["input", "a1"]},
            {"op": "setFeedbackField", "args": ["input", ""]},
            {"op": "setFeedbackField", "args": ["kind", "action_state"]},
            {"op": "setFeedbackField", "args": ["action", "  act-1 "]},
            {"op": "setFeedbackField", "args": ["action", ""]},
            {"op": "setFeedbackField", "args": ["showUnder", " u3 "]},
            {"op": "setFeedbackField", "args": ["showUnder", ""]},
            {"op": "setFeedbackField", "args": ["target", "t2"]},
            {"op": "setFeedbackField", "args": ["target", ""]},
            {"op": "setFeedbackField", "args": ["min", "1,5"]},
            {"op": "setFeedbackField", "args": ["max", "zz"]},
            {"op": "setFeedbackField", "args": ["offValue", "7"]},
            {"op": "setFeedbackField", "args": ["onValue", "#ff0000"]},
            {"op": "setFeedbackField", "args": ["onValue", ""]},
            {"op": "setFeedbackField", "args": ["type", "text"]},
            {"op": "setFeedbackField", "args": ["type", "bogus"]},
            {"op": "setFeedbackField", "args": ["enabled", False]},
            {"op": "setFeedbackField", "args": ["nonsense", "x"]},
            {"op": "feedbackDirty"},
            {"op": "discardFeedback"},
            {"op": "feedbackDirty"},
            {"op": "setFeedbackField", "args": ["address", "/saved"]},
            {"op": "commitFeedback"},
            {"op": "commitFeedback"},
            {"op": "setFeedbackField", "args": ["address", "/pat*"]},
            {"op": "commitFeedback"},
            {"op": "setFeedbackField", "args": ["address", "/again"]},
            {"op": "poke_feedback", "rows": []},
            {"op": "commitFeedback"},
            {"op": "beginFeedback", "args": ["feedback:f1"]},
            {"op": "poke_feedback", "rows": [fbrow("f1", "mode", "reply", "/outside")]},
            {"op": "feedback_changed"},
            {"op": "poke_feedback", "rows": []},
            {"op": "feedback_changed"},
            {"op": "beginFeedback", "args": ["feedback:f1"]},
            {"op": "endFeedback"},
            {"op": "endFeedback"},
            {"op": "set_osc", "osc": {"write_fails": True}},
            {"op": "setFeedbackEnabled", "args": ["feedback:f3", False]},
            {"op": "addFeedback", "args": ["parent:button:1"]},
            {"op": "set_osc", "osc": {"write_fails": False, "companion_fails": True}},
            {"op": "addCompanionFeedback", "args": ["parent:button:1", "text"]},
            {"op": "set_osc", "osc": {"companion_fails": False}},
            {"op": "logical_changed"},
        ],
    }
    return [rows, edits, settings, feedback]


def main() -> None:
    base.patch()
    base.signal.showNotification.connect(lambda t, x: LOG.append(f"notify|{t}|{x}"))
    base.signal.actionsChanged.connect(lambda: LOG.append("actionsChanged"))
    log = logging.getLogger("system")
    log.setLevel(logging.DEBUG)
    log.addHandler(base.Handler())
    log.propagate = False
    assert uuid.UUID(OSC_UUID)
    out = {"scenarios": [run_scenario(sc) for sc in scenarios()]}
    target = HERE.with_name("golden.json")
    target.write_text(
        json.dumps(out, separators=(",", ":"), ensure_ascii=False) + "\n",
        encoding="utf-8",
    )
    print("wrote", target, sum(len(s["steps"]) for s in out["scenarios"]), "steps")


if __name__ == "__main__":
    main()
