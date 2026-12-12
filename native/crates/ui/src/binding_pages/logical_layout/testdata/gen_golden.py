# SPDX-License-Identifier: GPL-3.0-only
# ruff: noqa: ANN001, ANN002, ANN003, ANN201, ANN202, ANN204, E501
"""Writes golden.json for binding_pages::logical_layout (H24 part 2).

Drives frozen_logical_layout.LogicalLayoutModel (the Python model as it was, frozen) (its hooks, writer rows, Assign
Hardware list, links, axis settings and live tint) over fakes for what it reads from the
program: the Logical Device file, the profile and its actions, devices, claims, the keyboard
table and OSC. Same method as control_layout's generator (it reuses its fakes).

Run from the repo root with a temporary USERPROFILE, the venv python, this file.
"""

from __future__ import annotations

import json
import sys
import uuid
from pathlib import Path

HERE = Path(__file__).resolve()
sys.path.insert(0, str(HERE.parents[7]))
sys.path.insert(0, str(HERE.parents[2] / "control_layout" / "testdata"))
sys.path.append(str(HERE.parent))

import frozen_logical_layout as ll  # noqa: E402
import gen_golden as base  # noqa: E402
from PySide6 import QtCore  # noqa: E402

import gremlin.windows_event_hook as _hooks  # noqa: E402

# No keyboard or mouse hook on this PC, whatever the modules start on import.
_hooks.enabled = False

import gremlin.ui.live_follow as lf  # noqa: E402
from gremlin.types import AxisMode, InputType  # noqa: E402

LOG = base.LOG
LOGICAL = "aaaaaaaa-0000-0000-0000-000000000001"
STICK_A = "11111111-1111-1111-1111-111111111111"
VJOY_B = "22222222-2222-2222-2222-222222222222"
KB = "6f1d2b61-d5a0-11cf-bfc7-444553540000"
OSC = ll.OSC_GUID
KINDS = {
    "button": InputType.JoystickButton,
    "axis": InputType.JoystickAxis,
    "hat": InputType.JoystickHat,
    "key": InputType.Keyboard,
}
NAME_OF = {v: k for k, v in KINDS.items()}
STATE = {"on": True, "suspended": False, "runtime": False}


def canon(value):
    if isinstance(value, InputType):
        return value.value
    if isinstance(value, AxisMode):
        return AxisMode.to_string(value)
    if isinstance(value, tuple):
        return [canon(v) for v in value]
    if isinstance(value, list):
        return [canon(v) for v in value]
    if isinstance(value, dict):
        return {k: canon(v) for k, v in value.items()}
    return value


def cjson(record) -> str:
    return json.dumps(
        canon(record), sort_keys=True, separators=(",", ":"), ensure_ascii=False
    )


class FakeAction:
    def __init__(self, link: dict) -> None:
        self.link = link
        self.id = link["action_id"]

    @property
    def axis_mode(self):
        return AxisMode.to_enum(self.link["axis_mode"])

    @axis_mode.setter
    def axis_mode(self, value):
        LOG.append("action.axis_mode=" + AxisMode.to_string(value))
        self.link["axis_mode"] = AxisMode.to_string(value)

    @property
    def axis_scaling(self):
        return self.link["scale"]

    @axis_scaling.setter
    def axis_scaling(self, value):
        LOG.append(f"action.axis_scaling={value!r}")
        self.link["scale"] = value

    @property
    def button_inverted(self):
        return self.link["invert"]

    @button_inverted.setter
    def button_inverted(self, value):
        LOG.append(f"action.button_inverted={value}")
        self.link["invert"] = value


class FakeSource:
    def __init__(self, link: dict) -> None:
        self.device_id = uuid.UUID(link["device_id"])
        self.input_type = KINDS[link["kind"]]
        self.input_id = (
            tuple(link["id"]) if isinstance(link["id"], list) else link["id"]
        )
        self.mode = link["mode"]


class FakeKey:
    def __init__(self, d: dict) -> None:
        self.scan_code = d["scan"]
        self.is_extended = d["ext"]
        self.name = d["name"]


class FakeOsc:
    def __init__(self, rows) -> None:
        self._rows = rows

    def rows(self):
        return [
            type(
                "R",
                (),
                {
                    "input_type": KINDS[r["kind"]],
                    "input_id": r["id"],
                    "label": r["label"],
                },
            )()
            for r in self._rows
        ]

    def uid_of(self, kind, ident):
        return f"uid-{NAME_OF[kind]}-{ident}"


class FakeTimer:
    def __init__(self) -> None:
        self.active = False

    def isActive(self):
        return self.active

    def start(self):
        LOG.append("timer:start")
        self.active = True

    def stop(self):
        self.active = False


class FakeEvent:
    def __init__(self, d: dict) -> None:
        self.device_guid = d["guid"]
        self.event_type = KINDS[d["type"]]
        self.identifier = d["id"]
        self.is_pressed = d.get("pressed", False)
        self.synthetic = d.get("synthetic", False)
        v = d.get("value")
        if d["type"] == "hat":
            self.value = {
                "none": None,
                "center": (0, 0),
                "north": (0, 1),
                "east": (1, 0),
            }[d.get("hat", "center")]
        else:
            self.value = v


class LPage(ll.LogicalLayoutModel):
    roles = ll.LogicalLayoutModel.roles

    def __init__(self, sc: dict) -> None:
        self.sc = sc
        self.store_ = base.FakeStore(sc)
        self.store_.device_guid = LOGICAL
        self.profile_ = base.FakeProfile(sc) if sc.get("profile", True) else None
        self.links_ = [dict(x) for x in sc.get("links", [])]
        self.next_action = 100
        super().__init__()
        self._axis_timer = FakeTimer()

    def _make_store(self):
        self._logical = self.store_
        return self.store_

    def _identifier(self, kind, input_id):
        return f"{base.WORD.get(kind, 'button')}-{input_id}"

    def _emit_store_changed(self):
        LOG.append("emit_store_changed")

    def _profile(self):
        return self.profile_

    def _action_by_id(self, action_id):
        if self._profile() is None or not action_id:
            return None
        for link in self.links_:
            if link["action_id"] == action_id:
                return FakeAction(link)
        return None

    def _links_for(self, kind, input_id):
        return [
            (FakeSource(link), None, FakeAction(link))
            for link in self.links_
            if KINDS[link["for_kind"]] == kind and link["for_id"] == input_id
        ]

    def _link_record(self, item, action, op, binding=None):
        link = action.link
        return {
            "op": op,
            "guid": str(item.device_id),
            "src_type": item.input_type,
            "src_id": list(item.input_id)
            if isinstance(item.input_id, tuple)
            else item.input_id,
            "mode": item.mode,
            "logical_type": KINDS[link["for_kind"]],
            "logical_id": link["for_id"],
            "axis_mode": AxisMode.to_enum(link["axis_mode"]),
            "scale": float(link["scale"] or 1.0),
            "invert": bool(link["invert"]),
        }

    def _add_link(self, record):
        LOG.append("add_link(" + cjson(record) + ")")
        if str(record["guid"]) in self.sc.get("add_fails", []):
            return None
        self.next_action += 1
        src_id = record["src_id"]
        self.links_.append(
            {
                "for_kind": NAME_OF[record["logical_type"]],
                "for_id": record["logical_id"],
                "device_id": str(uuid.UUID(str(record["guid"]))),
                "kind": NAME_OF[record["src_type"]],
                "id": src_id,
                "mode": record["mode"],
                "action_id": f"new-{self.next_action}",
                "axis_mode": AxisMode.to_string(
                    record.get("axis_mode", AxisMode.Absolute)
                ),
                "scale": record.get("scale", 1.0),
                "invert": record.get("invert", False),
            }
        )
        return FakeAction(self.links_[-1])

    def _match(self, link, record):
        return (
            link["device_id"] == str(uuid.UUID(str(record["guid"])))
            and KINDS[link["kind"]] == record["src_type"]
            and link["id"] == record["src_id"]
            and link["mode"] == record["mode"]
            and KINDS[link["for_kind"]] == record["logical_type"]
            and link["for_id"] == record["logical_id"]
        )

    def _remove_link(self, record):
        LOG.append("remove_link(" + cjson(record) + ")")
        for link in self.links_:
            if self._match(link, record):
                self.links_.remove(link)
                return True
        return False

    def _detach_links(self, kind, input_id):
        LOG.append("detach_links(" + base.fmt(base.WORD.get(kind), input_id) + ")")
        records = []
        for source, binding, action in self._links_for(kind, input_id):
            records.append(self._link_record(source, action, "remove", binding))
            self.links_.remove(action.link)
        return records


def install(sc: dict) -> None:
    ll.keyboard_guid = lambda: uuid.UUID(sc["keyboard_guid"])
    ll._assign_input_modules = lambda: sc["modules"]
    ll.claim_ids = lambda claim, kind: sorted(claim.get("ids", {}).get(kind, []))
    ll.claim_friendly = lambda claim, kind, hid: claim.get("friendly", {}).get(
        f"{kind}:{hid}", ""
    )
    ll.keyboard.g_name_to_key = {k["name"]: FakeKey(k) for k in sc.get("keys", [])}
    keys = {(k["scan"], k["ext"]): k for k in sc.get("keys", [])}

    def key_from_code(scan, ext):
        return FakeKey(keys[(scan, ext)])

    ll.keyboard.key_from_code = key_from_code
    devices = sc.get("devices", {})

    def device_for_uuid(guid):
        return type("D", (), {"name": devices[str(guid)]})()

    ll.device_initialization.device_for_uuid = device_for_uuid
    import gremlin.osc_persist as op

    op.osc_rows = lambda: FakeOsc(sc.get("osc", []))
    import gremlin.modules.runtime as rt

    rt.InputModuleRuntime = lambda: type(
        "R", (), {"event": type("E", (), {"connect": lambda self, *a: None})()}
    )()


def props(m: LPage) -> dict:
    out = base.props(m)
    out["stamp"] = m.stamp
    out["live"] = [
        [m.kindAt(i), m.valueAt(i)] for i in range(-1, len(m._live._keys) + 1)
    ]
    out["timer"] = m._axis_timer.active
    return out


def run_op(m: LPage, op: dict):
    name = op["op"]
    if name == "event":
        m._on_input(FakeEvent(op["event"]))
        return None
    if name == "reentrant":
        # An input event reaches the page inside its own write (the program's
        # logicalDeviceModified is emitted there): the Python model handles it at once.
        event = FakeEvent(op["event"])
        fired: list[int] = []

        def emit() -> None:
            LOG.append("emit_store_changed")
            if not fired:
                fired.append(1)
                m._on_input(event)

        m._emit_store_changed = emit
        try:
            return run_op(m, op["then"])
        finally:
            del m._emit_store_changed
    if name == "timer_fired":
        m._axis_timer.stop()
        m._bump()
        return None
    if name == "set_follow":
        STATE.update(op["state"])
        return None
    if name == "add_link_source":
        m.links_.append(dict(op["link"]))
        return None
    return base.run_op(m, op)


def run_scenario(sc: dict) -> dict:
    base.STATE.clear()
    STATE.update(on=True, suspended=False, runtime=False)
    LOG.clear()
    setup = sc["setup"]
    install(setup)
    base.GUID = LOGICAL
    m = LPage(setup)
    base.connect(m)
    m.stampChanged.connect(lambda: LOG.append("stampChanged"))
    m.followInput.connect(lambda k: LOG.append(f"followInput|{k}"))
    LOG.clear()
    out = {"name": sc["name"], "setup": setup, "steps": []}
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


def setup_logical() -> dict:
    sc = base.setup_main()
    for key in ("writers", "claimed", "after", "end"):
        sc.pop(key)
    sc.update(
        {
            "guid": LOGICAL,
            "keyboard_guid": KB,
            "osc_guid": OSC,
            "devices": {STICK_A: "Stick A", VJOY_B: ""},
            "keys": [
                {"scan": 30, "ext": False, "name": "A"},
                {"scan": 57, "ext": False, "name": "Space"},
                {"scan": 28, "ext": True, "name": "Numpad Enter"},
                {"scan": 28, "ext": False, "name": "Enter"},
                {"scan": 1, "ext": False, "name": "Esc"},
            ],
            "osc": [
                {"kind": "button", "id": 2, "label": "Gear"},
                {"kind": "button", "id": 1, "label": "Flaps"},
                {"kind": "axis", "id": 1, "label": "Dial"},
            ],
            "modules": [
                {
                    "name": "Stick A",
                    "guid": STICK_A,
                    "bus": "hid",
                    "claim": {
                        "ids": {"button": [1, 2, 3], "axis": [1, 2], "hat": [1]},
                        "friendly": {"button:2": "Trigger"},
                    },
                },
                {
                    "name": "Keyboard",
                    "guid": KB,
                    "bus": "keyboard",
                    "claim": {
                        "ids": {"key": [30, 57, 65564, 1]},
                        "friendly": {"key:65564": "Enter (pad)"},
                    },
                },
                {"name": "OSC", "guid": OSC, "bus": "osc", "claim": {}},
                {
                    "name": "vJoy 1",
                    "guid": VJOY_B.upper(),
                    "bus": "vjoy-input",
                    "claim": {"ids": {"button": [5], "axis": [3]}, "friendly": {}},
                },
                {
                    "name": "Empty Pad",
                    "guid": "33333333-3333-3333-3333-333333333333",
                    "bus": "hid",
                    "claim": {"ids": {}, "friendly": {}},
                },
            ],
            "links": [
                {
                    "for_kind": "button",
                    "for_id": 1,
                    "device_id": STICK_A,
                    "kind": "button",
                    "id": 3,
                    "mode": "Default",
                    "action_id": "w-1",
                    "axis_mode": "absolute",
                    "scale": 1.0,
                    "invert": False,
                },
                {
                    "for_kind": "button",
                    "for_id": 1,
                    "device_id": KB,
                    "kind": "key",
                    "id": [30, False],
                    "mode": "Alt",
                    "action_id": "w-2",
                    "axis_mode": "absolute",
                    "scale": 0.0,
                    "invert": True,
                },
                {
                    "for_kind": "button",
                    "for_id": 1,
                    "device_id": VJOY_B,
                    "kind": "button",
                    "id": 5,
                    "mode": "Default",
                    "action_id": "w-3",
                    "axis_mode": "absolute",
                    "scale": 1.0,
                    "invert": False,
                },
                {
                    "for_kind": "axis",
                    "for_id": 1,
                    "device_id": STICK_A,
                    "kind": "axis",
                    "id": 2,
                    "mode": "Default",
                    "action_id": "w-4",
                    "axis_mode": "relative",
                    "scale": 0.5,
                    "invert": False,
                },
                {
                    "for_kind": "button",
                    "for_id": 2,
                    "device_id": "44444444-4444-4444-4444-444444444444",
                    "kind": "key",
                    "id": [99, True],
                    "mode": "Default",
                    "action_id": "w-5",
                    "axis_mode": "absolute",
                    "scale": 1.0,
                    "invert": False,
                },
                {
                    "for_kind": "hat",
                    "for_id": 1,
                    "device_id": OSC,
                    "kind": "hat",
                    "id": 1,
                    "mode": "Third",
                    "action_id": "w-6",
                    "axis_mode": "absolute",
                    "scale": 1.0,
                    "invert": False,
                },
            ],
            "add_fails": ["33333333-3333-3333-3333-333333333333"],
        }
    )
    return sc


def ev(kind, ident, **kw):
    return {"op": "event", "event": {"guid": LOGICAL, "type": kind, "id": ident, **kw}}


def scenarios() -> list[dict]:
    main = setup_logical()
    rows = {
        "name": "writers_and_axis_settings",
        "setup": main,
        "steps": [
            {"op": "setMode", "args": ["Alt"]},
            {"op": "setMode", "args": ["Third"]},
            {"op": "setMode", "args": ["Default"]},
            {"op": "setAxisMode", "args": ["w-4", "absolute"]},
            {"op": "setAxisMode", "args": ["w-4", "Relative"]},
            {"op": "setAxisMode", "args": ["w-4", "bogus"]},
            {"op": "setAxisMode", "args": ["nope", "absolute"]},
            {"op": "setAxisMode", "args": ["", "absolute"]},
            {"op": "setAxisScale", "args": ["w-4", 2.5]},
            {"op": "setAxisScale", "args": ["w-4", 0.0]},
            {"op": "setAxisScale", "args": ["nope", 1.0]},
            {"op": "setInverted", "args": ["w-1", True]},
            {"op": "setInverted", "args": ["w-2", False]},
            {"op": "setFilter", "args": ["", "all", False, True, False]},
            {"op": "setFilter", "args": ["", "all", False, False, False]},
            {"op": "set_state", "state": {"locked": True}},
            {"op": "setAxisMode", "args": ["w-4", "absolute"]},
            {"op": "setAxisScale", "args": ["w-4", 3.0]},
            {"op": "setInverted", "args": ["w-1", False]},
            {"op": "addMany", "args": ["button", 1, "", ""]},
            {"op": "set_state", "state": {"locked": False}},
            {"op": "addMany", "args": ["button", 1, "", ""]},
            {"op": "addMany", "args": ["Axis", 3, "Right", "Slider"]},
            {"op": "addMany", "args": ["hat", 2, "New", ""]},
            {"op": "addMany", "args": ["hat", 1, "", ""]},
            {"op": "addMany", "args": ["KEY", 4, "", ""]},
            {"op": "addMany", "args": ["virtual-button", 1, "", ""]},
            {"op": "addMany", "args": ["nonsense", 2, "", ""]},
            {"op": "addMany", "args": ["button", 99, "", ""]},
            {"op": "undo"},
            {"op": "undo"},
            {"op": "redo"},
        ],
    }
    delete = {
        "name": "delete_parent_and_undo_links",
        "setup": main,
        "steps": [
            {"op": "deleteParents", "args": [["parent:button:1"]]},
            {"op": "undo"},
            {"op": "redo"},
            {"op": "mode_renamed", "args": ["Default", "Main"]},
            {"op": "undo"},
            {"op": "redo"},
            {"op": "profile_changed"},
            {"op": "deleteParents", "args": [["parent:axis:1", "parent:hat:1"]]},
            {"op": "undo"},
            {"op": "undo"},
        ],
    }
    hardware = {
        "name": "hardware_list",
        "setup": main,
        "steps": [
            {"op": "hardware", "args": ["parent:button:1", ""]},
            {"op": "hardware", "args": ["parent:button:2", "  "]},
            {"op": "hardware", "args": ["parent:button:1", "TRIG"]},
            {"op": "hardware", "args": ["parent:button:1", "enter"]},
            {"op": "hardware", "args": ["parent:button:1", "stick"]},
            {"op": "hardware", "args": ["parent:button:1", "gear"]},
            {"op": "hardware", "args": ["parent:button:1", "keyboard"]},
            {"op": "hardware", "args": ["parent:button:1", "zzz"]},
            {"op": "hardware", "args": ["parent:axis:1", ""]},
            {"op": "hardware", "args": ["parent:hat:1", ""]},
            {"op": "hardware", "args": ["parent:hat:1", "osc"]},
            {"op": "hardware", "args": ["parent:bogus:1", ""]},
            {"op": "hardware", "args": ["nothing", ""]},
            {"op": "setMode", "args": ["Alt"]},
            {"op": "hardware", "args": ["parent:button:1", ""]},
            {"op": "setMode", "args": ["Third"]},
            {"op": "hardware", "args": ["parent:hat:1", ""]},
        ],
    }
    k = lambda guid, kind, i, ext=0: f"{guid}|{kind}|{i}|{ext}"  # noqa: E731
    links = {
        "name": "set_links",
        "setup": main,
        "steps": [
            {
                "op": "setLinks",
                "args": ["parent:button:3", [k(STICK_A, "button", 1)], True],
            },
            {
                "op": "setLinks",
                "args": ["parent:button:3", [k(STICK_A, "button", 1)], True],
            },
            {
                "op": "setLinks",
                "args": [
                    "parent:button:3",
                    [k(STICK_A, "button", 1), k(STICK_A, "button", 2)],
                    False,
                ],
            },
            {
                "op": "setLinks",
                "args": [
                    "parent:button:3",
                    [k(KB, "key", 57, 0), k(KB, "key", 28, 1)],
                    True,
                ],
            },
            {
                "op": "setLinks",
                "args": ["parent:button:3", [k(KB, "key", 57, 0)], False],
            },
            {
                "op": "setLinks",
                "args": ["parent:button:3", [k(OSC, "button", 2)], True],
            },
            {
                "op": "setLinks",
                "args": [
                    "parent:axis:2",
                    [k(STICK_A, "axis", 1), k(VJOY_B, "axis", 3)],
                    True,
                ],
            },
            {
                "op": "setLinks",
                "args": ["parent:axis:1", [k(STICK_A, "axis", 2)], False],
            },
            {
                "op": "setLinks",
                "args": ["parent:button:1", [k(STICK_A, "button", 3)], False],
            },
            {
                "op": "setLinks",
                "args": [
                    "parent:button:3",
                    [
                        "bad",
                        "a|b|c",
                        k(STICK_A, "nonsense", 1),
                        k(STICK_A, "button", "x"),
                    ],
                    True,
                ],
            },
            {
                "op": "setLinks",
                "args": [
                    "parent:button:3",
                    [k("33333333-3333-3333-3333-333333333333", "button", 1)],
                    True,
                ],
            },
            {
                "op": "setLinks",
                "args": ["parent:button:3", [k("not-a-uuid", "button", 1)], True],
            },
            {
                "op": "setLinks",
                "args": ["parent:button:77", [k(STICK_A, "button", 1)], True],
            },
            {
                "op": "setLinks",
                "args": ["parent:nope:3", [k(STICK_A, "button", 1)], True],
            },
            {"op": "set_state", "state": {"locked": True}},
            {
                "op": "setLinks",
                "args": ["parent:button:3", [k(STICK_A, "button", 3)], True],
            },
            {"op": "set_state", "state": {"locked": False}},
            {"op": "undo"},
            {"op": "undo"},
            {"op": "undo"},
            {"op": "redo"},
            {"op": "redo"},
            {"op": "mode_renamed", "args": ["Default", "Main"]},
            {"op": "undo"},
        ],
    }
    live = {
        "name": "live_tint_and_follow",
        "setup": main,
        "steps": [
            ev("button", 1, pressed=True),
            ev("button", 1, pressed=True),
            ev("button", 1, pressed=False),
            ev("button", 1, pressed=True, synthetic=True),
            ev("button", 1, pressed=False),
            ev("button", 9, pressed=True),
            ev("axis", 1, value=0.5),
            ev("axis", 1, value=2.5),
            {"op": "timer_fired"},
            ev("axis", 1, value=-7),
            ev("axis", 1, value="bad"),
            ev("axis", 1, value=None),
            {"op": "timer_fired"},
            ev("hat", 1, hat="north"),
            ev("hat", 1, hat="east"),
            ev("hat", 1, hat="center"),
            ev("hat", 1, hat="none"),
            ev("hat", 1, hat="north", synthetic=True),
            {
                "op": "event",
                "event": {
                    "guid": "bbbbbbbb-0000-0000-0000-000000000002",
                    "type": "button",
                    "id": 1,
                    "pressed": True,
                },
            },
            {
                "op": "event",
                "event": {
                    "guid": "{" + LOGICAL.upper() + "}",
                    "type": "button",
                    "id": 2,
                    "pressed": True,
                },
            },
            ev("key", 4, pressed=True),
            {"op": "set_follow", "state": {"on": False}},
            ev("button", 3, pressed=True),
            {"op": "set_follow", "state": {"on": True, "suspended": True}},
            ev("button", 3, pressed=False),
            ev("button", 3, pressed=True),
            {"op": "set_follow", "state": {"suspended": False, "runtime": True}},
            ev("button", 3, pressed=False),
            ev("button", 3, pressed=True),
            {"op": "set_follow", "state": {"runtime": False}},
            ev("button", 3, pressed=False),
            ev("button", 3, pressed=True),
        ],
    }
    empty = {
        "name": "empty_and_no_profile",
        "setup": {**main, "items": [], "groups": [], "profile": False},
        "steps": [
            {"op": "addMany", "args": ["button", 2, "", ""]},
            {"op": "hardware", "args": ["parent:button:1", ""]},
            {"op": "setAxisScale", "args": ["w-4", 1.0]},
            {
                "op": "setLinks",
                "args": ["parent:button:1", [k(STICK_A, "button", 1)], True],
            },
        ],
    }
    during = {
        "name": "input_during_a_write",
        "setup": main,
        "steps": [
            {
                "op": "reentrant",
                "event": ev("button", 1, pressed=True)["event"],
                "then": {"op": "setUserName", "args": ["parent:button:1", "Trigger"]},
            },
            {
                "op": "reentrant",
                "event": ev("button", 3, pressed=True)["event"],
                "then": {"op": "addGroup", "args": ["Fresh"]},
            },
            {
                "op": "reentrant",
                "event": ev("axis", 1, value=0.25)["event"],
                "then": {"op": "undo"},
            },
            {"op": "timer_fired"},
            {
                "op": "reentrant",
                "event": ev("button", 1, pressed=False)["event"],
                "then": {"op": "undo"},
            },
        ],
    }
    return [rows, delete, hardware, links, live, empty, during]


def main() -> None:
    base.patch()
    base.signal.showNotification.connect(lambda t, x: LOG.append(f"notify|{t}|{x}"))
    base.signal.actionsChanged.connect(lambda: LOG.append("actionsChanged"))
    import logging

    log = logging.getLogger("system")
    log.setLevel(logging.DEBUG)
    log.addHandler(base.Handler())
    log.propagate = False
    lf.Configuration = type("C", (), {"value": lambda self, *p: STATE["on"]})
    lf.shared_state.suspend_input_highlighting = lambda: STATE["suspended"]
    lf.shared_state.runtime_active = lambda: STATE["runtime"]
    assert QtCore.QCoreApplication.instance() is not None
    out = {"scenarios": [run_scenario(sc) for sc in scenarios()]}
    target = HERE.with_name("golden.json")
    target.write_text(
        json.dumps(out, separators=(",", ":"), ensure_ascii=False) + "\n",
        encoding="utf-8",
    )
    print("wrote", target, sum(len(s["steps"]) for s in out["scenarios"]), "steps")


if __name__ == "__main__":
    main()
