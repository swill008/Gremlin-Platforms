# SPDX-License-Identifier: GPL-3.0-only
# ruff: noqa: ANN001, ANN002, ANN003, ANN201, ANN202, ANN204, E501
"""Writes golden.json for binding_pages::keyboard_layout (H24 part 2).

Drives the frozen Python KeyboardLayoutModel (frozen_keyboard_layout.py here: the old
gremlin/ui/keyboard_layout.py) and its KeyboardLayoutStore over
fakes for the Keyboard module file's layout and names, the key table and the profile. Same
method as control_layout's generator (it reuses its fakes).

Run from the repo root with a temporary USERPROFILE, the venv python, this file.
"""

from __future__ import annotations

import copy
import json
import logging
import sys
from pathlib import Path

HERE = Path(__file__).resolve()
sys.path.insert(0, str(HERE.parents[7]))
sys.path.insert(0, str(HERE.parent))
sys.path.insert(0, str(HERE.parents[2] / "control_layout" / "testdata"))

import frozen_keyboard_layout as kl  # noqa: E402
import gen_golden as base  # noqa: E402

import gremlin.windows_event_hook as _hooks  # noqa: E402

# No keyboard or mouse hook on this PC, whatever the modules start on import.
_hooks.enabled = False

import gremlin.ui.live_follow as lf  # noqa: E402
from gremlin.types import InputType  # noqa: E402

LOG = base.LOG
STATE = {"on": True, "suspended": False, "runtime": False}
FILE: dict = {}
PENDING: dict = {}


class Code(tuple):
    """A key's profile code, printed as its key id in the fakes' call log."""

    def __str__(self) -> str:
        return str(kl.key_id(self[0], bool(self[1])))


class KInput(base.FakeInput):
    pass


class KProfile(base.FakeProfile):
    def __init__(self, sc: dict) -> None:
        self.modes = base.FakeModes(sc.get("modes", ["Default"]))
        self.library = base.FakeLibrary(self)
        self.inputs_list = []
        for d in sc.get("inputs", []):
            fi = KInput(
                str(kl.GUID),
                InputType.Keyboard,
                Code(d["code"]),
                d["mode"],
                d.get("sequences", []),
                d.get("scan"),
            )
            fi.library = self.library
            self.inputs_list.append(fi)

    @property
    def inputs(self):
        outer = self

        class _Inputs:
            def get(s, guid, default=None):
                LOG.append("profile.inputs")
                return outer.inputs_list if str(guid) == str(kl.GUID) else default

            def append(s, x):
                outer.inputs_list.append(x)

        return _Inputs()

    def find(self, guid, kind, input_id, mode):
        for i in self.inputs_list:
            if (str(i.device_id), i.input_type, tuple(i.input_id), i.mode) == (
                str(guid),
                kind,
                tuple(input_id),
                mode,
            ):
                return i
        return None

    def get_input_item(self, guid, kind, input_id, mode, create_if_missing=False):
        LOG.append(
            "profile.get_input_item("
            + base.fmt(
                guid,
                None,
                Code(input_id),
                mode,
                "create" if create_if_missing else "find",
            )
            + ")"
        )
        found = self.find(guid, kind, input_id, mode)
        if found is None and create_if_missing:
            found = KInput(str(guid), kind, Code(input_id), mode, [])
            found.library = self.library
            self.inputs_list.append(found)
        return found


class FakeKey:
    def __init__(self, d) -> None:
        self.name = d["name"]
        self.virtual_code = d["vk"]


class FakeKeyEvent:
    def __init__(self, d) -> None:
        ident = d.get("id")
        self.identifier = tuple(ident) if isinstance(ident, list) else ident
        self.is_pressed = d.get("pressed", False)
        self.synthetic = d.get("synthetic", False)


class KPage(kl.KeyboardLayoutModel):
    def __init__(self, sc: dict) -> None:
        self.sc = sc
        self.profile_ = KProfile(sc) if sc.get("profile", True) else None
        from gremlin import shared_state

        shared_state.current_profile = self.profile_
        super().__init__()

    def _profile(self):
        return self.profile_


def install(sc: dict) -> None:
    keys = {(k["scan"], k["ext"]): k for k in sc["keys"]}

    def key_from_code(scan, ext):
        return FakeKey(keys[(scan, bool(ext))])

    kl.keyboard.key_from_code = key_from_code
    FILE.clear()
    FILE.update(copy.deepcopy(sc["layout"]))
    PENDING.clear()
    PENDING["layout"] = None
    PENDING["names"] = None

    def layout_for(guid, name=""):
        return copy.deepcopy(PENDING["layout"] or FILE)

    def friendly_for(guid, key, name=""):
        names = PENDING["names"] if PENDING["names"] is not None else sc["names"]
        return names.get(key, "")

    def friendly(guid, key, name=""):
        return sc["names"].get(key, "")

    def set_pending(guid, layout, names, name=""):
        PENDING["layout"] = copy.deepcopy(layout)
        PENDING["names"] = dict(names)
        doc = {
            "groups": layout["groups"],
            "order": layout["order"],
            "group_of": [[k, v] for k, v in layout["group_of"].items()],
            "names": [[k, v] for k, v in names.items()],
        }
        LOG.append(
            "set_pending("
            + json.dumps(doc, separators=(",", ":"), ensure_ascii=False)
            + ")"
        )

    kl.store.layout_for = layout_for
    kl.store.friendly_name_for = friendly_for
    kl.store.friendly_name = friendly
    kl.store.set_pending_layout = set_pending
    kl.store.add_pending_listener = lambda cb: None
    kl.store.remove_pending_listener = lambda cb: None
    kl.item_note = lambda real: (
        ""
        if real is None
        else ", ".join(
            dict.fromkeys(
                b.data["note"] for b in real.action_sequences if b.data.get("note")
            )
        )
    )
    kl.sequences_for_item = base.cl.sequences_for_item
    import gremlin.modules.runtime as rt

    rt.InputModuleRuntime = lambda: type(
        "R", (), {"key_event": type("E", (), {"connect": lambda self, *a: None})()}
    )()
    kl._STORE.load()


def props(m) -> dict:
    out = base.props(m)
    out["stamp"] = m.stamp
    out["live"] = [
        [m.kindAt(i), m.valueAt(i)] for i in range(-1, len(m._live._keys) + 1)
    ]
    return out


def run_op(m, op: dict):
    name = op["op"]
    if name == "key":
        m._on_key(FakeKeyEvent(op["event"]))
        return None
    if name == "set_follow":
        STATE.update(op["state"])
        return None
    if name == "store_load":
        kl._STORE.load()
        m._rebuild()
        return None
    if name == "addKey":
        return m.addKey([tuple(op["args"][0])] if op["args"][0] else [], op["args"][1])
    return base.run_op(m, op)


def run_scenario(sc: dict) -> dict:
    base.STATE.clear()
    STATE.update(on=True, suspended=False, runtime=False)
    LOG.clear()
    setup = sc["setup"]
    install(setup)
    base.GUID = str(kl.GUID)
    m = KPage(setup)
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


def seq(label, dest, note=""):
    d = base.b(label, dest)
    if note:
        d["note"] = note
    return d


def setup_keys() -> dict:
    return {
        "guid": str(kl.GUID),
        "modes": ["Alt", "Default", "Third"],
        "keys": [
            {"scan": 30, "ext": False, "name": "A", "vk": 65},
            {"scan": 1, "ext": False, "name": "Esc", "vk": 27},
            {"scan": 57, "ext": False, "name": "Space", "vk": 32},
            {"scan": 28, "ext": True, "name": "Numpad Enter", "vk": 13},
            {"scan": 28, "ext": False, "name": "Enter", "vk": 13},
            {"scan": 59, "ext": False, "name": "F1", "vk": 112},
            {"scan": 60, "ext": False, "name": "F2", "vk": 113},
            {"scan": 68, "ext": False, "name": "F10", "vk": 121},
            {"scan": 31, "ext": False, "name": "Ünï", "vk": 83},
        ],
        "layout": {
            "groups": ["Fn", "Misc"],
            "order": ["key:30", "key:1", "key:200", "key:bad", "x:3", "key: 31 "],
            "group_of": {
                "key:30": "Fn",
                "key:1": "Misc",
                "key:57": "Nope",
                "key:59": "Fn",
            },
        },
        "names": {"key:30": "Fire", "key:1": ""},
        "inputs": [
            {
                "code": [30, False],
                "mode": "Default",
                "sequences": [
                    seq("Map to vJoy", "vJoy 1 Button 3", "Shoot"),
                    seq("Map to Keyboard", "B"),
                ],
                "scan": {
                    "cant": {"0": "No vJoy 1"},
                    "not_found": 1,
                    "devices": ["vJoy 1"],
                },
            },
            {
                "code": [30, False],
                "mode": "Alt",
                "sequences": [seq("Macro", "Macro", "Shoot")],
            },
            {"code": [57, False], "mode": "Default", "sequences": []},
            {
                "code": [28, True],
                "mode": "Third",
                "sequences": [seq("Change Mode", "Alt")],
            },
            {
                "code": [59, False],
                "mode": "Alt",
                "sequences": [seq("Map to vJoy", "vJoy 1 Button 9")],
            },
            {"code": [60, False], "mode": "Default", "sequences": []},
        ],
    }


def ev(ident, **kw):
    return {"op": "key", "event": {"id": ident, **kw}}


def scenarios() -> list[dict]:
    s = setup_keys()
    rows = {
        "name": "rows_filters_and_hooks",
        "setup": s,
        "steps": [
            {"op": "setFilter", "args": ["fire", "all", False, False, False]},
            {"op": "setFilter", "args": ["ENTER", "axis", False, False, False]},
            {"op": "setFilter", "args": ["", "all", True, False, False]},
            {"op": "setFilter", "args": ["", "all", False, False, True]},
            {"op": "setFilter", "args": ["", "all", False, False, False]},
            {"op": "setCantSendOnly", "args": [True]},
            {"op": "setCantSendOnly", "args": [False]},
            {"op": "setMode", "args": ["Alt"]},
            {"op": "setMode", "args": ["Third"]},
            {"op": "setMode", "args": ["Default"]},
            {"op": "setSelection", "args": [["parent:button:30", "parent:button:1"]]},
            {"op": "setSelection", "args": [["parent:button:30"]]},
            {"op": "setSelection", "args": [["parent:button:99999"]]},
            {"op": "findQuery", "args": ["parent:button:30"]},
            {"op": "hidesSystem", "args": ["parent:button:30"]},
            {"op": "canDelete", "args": ["parent:button:30"]},
            {"op": "canDelete", "args": ["parent:button:57"]},
            {"op": "canDelete", "args": ["parent:button:65564"]},
            {"op": "canDelete", "args": ["parent:button:200"]},
            {"op": "canDelete", "args": ["parent:button:59"]},
            {"op": "canDelete", "args": ["parent:button:999"]},
            {"op": "store_load"},
        ],
    }
    edits = {
        "name": "edits_and_undo",
        "setup": s,
        "steps": [
            {"op": "addGroup", "args": ["  Fn  "]},
            {"op": "addGroup", "args": ["fn"]},
            {"op": "addGroup", "args": ["  New   Group "]},
            {"op": "addGroup", "args": ["   "]},
            {"op": "renameGroup", "args": ["New Group", "Renamed  One"]},
            {"op": "renameGroup", "args": ["Missing", "Other"]},
            {"op": "renameGroup", "args": ["  ", "Other"]},
            {"op": "renameGroup", "args": ["Fn", "   "]},
            {"op": "renameGroup", "args": ["Fn", "misc"]},
            {"op": "renameGroup", "args": ["Misc", "MISC"]},
            {"op": "removeGroup", "args": ["Renamed One"]},
            {"op": "removeGroup", "args": ["Nope"]},
            {"op": "setUserName", "args": ["parent:button:30", "Trigger"]},
            {"op": "setUserName", "args": ["parent:button:30", "A"]},
            {"op": "setUserName", "args": ["parent:button:57", "  Jump  "]},
            {"op": "setUserName", "args": ["parent:button:200", ""]},
            {"op": "setSelection", "args": [["parent:button:30", "parent:button:57"]]},
            {"op": "moveSelected", "args": ["Misc"]},
            {"op": "moveSelected", "args": ["Brand New"]},
            {"op": "moveSelected", "args": [""]},
            {"op": "moveRow", "args": ["group:Misc", "group:Fn"]},
            {"op": "moveRow", "args": ["parent:button:57", "parent:button:1"]},
            {"op": "moveRow", "args": ["parent:button:57", "group:Misc"]},
            {
                "op": "moveParent",
                "args": ["parent:button:1", "parent:button:57", "after"],
            },
            {
                "op": "moveParent",
                "args": ["parent:button:1", "parent:button:57", "before"],
            },
            {
                "op": "moveParent",
                "args": ["parent:button:59", "parent:button:60", "after"],
            },
            {"op": "moveParent", "args": ["parent:button:60", "group:Fn", "before"]},
            {"op": "sortBySystem"},
            {"op": "sortByName"},
            {"op": "sortGroupNames"},
            {"op": "moveGroupUp", "args": ["Misc"]},
            {"op": "moveGroupDown", "args": ["Misc"]},
            {"op": "moveGroupUp", "args": ["Nope"]},
        ]
        + [{"op": "undo"} for _ in range(10)]
        + [{"op": "redo"} for _ in range(6)],
    }
    deletes = {
        "name": "delete_and_add_key",
        "setup": s,
        "steps": [
            {"op": "deleteParents", "args": [["parent:button:30"]]},
            {"op": "deleteParents", "args": [["parent:button:65564"]]},
            {"op": "deleteParents", "args": [["parent:button:57"]]},
            {"op": "deleteParents", "args": [["parent:button:200"]]},
            {"op": "deleteParents", "args": [["parent:button:60", "parent:button:59"]]},
            {"op": "undo"},
            {"op": "undo"},
            {"op": "undo"},
            {"op": "redo"},
            {"op": "addKey", "args": [[31, False], "Default"]},
            {"op": "addKey", "args": [[31, False], "Default"]},
            {"op": "addKey", "args": [[30, False], "Third"]},
            {"op": "addKey", "args": [[30, False], ""]},
            {"op": "addKey", "args": [[28, False], "Alt"]},
            {"op": "addKey", "args": [[5], "Default"]},
            {"op": "addKey", "args": [[], "Default"]},
            {"op": "undo"},
            {"op": "undo"},
            {"op": "redo"},
            {"op": "mode_renamed", "args": ["Default", "Main"]},
            {"op": "undo"},
            {"op": "undo"},
            {"op": "undo"},
            {"op": "set_state", "state": {"locked": True}},
            {"op": "addKey", "args": [[99, False], "Default"]},
            {"op": "deleteParents", "args": [["parent:button:60"]]},
            {"op": "set_state", "state": {"locked": False}},
        ],
    }
    pane = {
        "name": "pane_and_live",
        "setup": s,
        "steps": [
            {"op": "beginPane", "args": ["parent:button:30", 0]},
            {"op": "draft_append", "seq": seq("Extra", "x")},
            {"op": "commitPane"},
            {"op": "beginNewAction", "args": ["parent:button:1"]},
            {"op": "draft_append", "seq": seq("Typed", "T")},
            {"op": "commitPane"},
            {"op": "endPane"},
            ev([30, False], pressed=True),
            ev([30, False], pressed=True),
            ev([30, False], pressed=False),
            ev([30, False], pressed=True, synthetic=True),
            ev(65564, pressed=True),
            ev(65564, pressed=False),
            ev(1, pressed=True),
            ev(None, pressed=True),
            ev([999, True], pressed=True),
            ev("x", pressed=True),
            {"op": "set_follow", "state": {"on": False}},
            ev([30, False], pressed=False),
            ev([30, False], pressed=True),
            {"op": "set_follow", "state": {"on": True, "runtime": True}},
            ev([30, False], pressed=False),
            ev([30, False], pressed=True),
        ],
    }
    noprofile = {
        "name": "no_profile",
        "setup": {**s, "profile": False},
        "steps": [
            {"op": "setMode", "args": ["Alt"]},
            {"op": "canDelete", "args": ["parent:button:30"]},
            {"op": "deleteParents", "args": [["parent:button:30"]]},
            {"op": "addKey", "args": [[31, False], "Default"]},
            {"op": "beginPane", "args": ["parent:button:30", 0]},
            {"op": "undo"},
        ],
    }
    empty = {
        "name": "empty_layout",
        "setup": {
            **s,
            "layout": {"groups": [], "order": [], "group_of": {}},
            "inputs": [],
        },
        "steps": [
            {"op": "addGroup", "args": ["Only"]},
            {"op": "addKey", "args": [[30, False], "Default"]},
            {"op": "undo"},
            {"op": "undo"},
        ],
    }
    return [rows, edits, deletes, pane, noprofile, empty]


def main() -> None:
    base.patch()
    base.signal.showNotification.connect(lambda t, x: LOG.append(f"notify|{t}|{x}"))
    base.signal.actionsChanged.connect(lambda: LOG.append("actionsChanged"))
    log = logging.getLogger("system")
    log.setLevel(logging.DEBUG)
    log.addHandler(base.Handler())
    log.propagate = False
    lf.Configuration = type("C", (), {"value": lambda self, *p: STATE["on"]})
    lf.shared_state.suspend_input_highlighting = lambda: STATE["suspended"]
    lf.shared_state.runtime_active = lambda: STATE["runtime"]
    out = {"scenarios": [run_scenario(sc) for sc in scenarios()]}
    target = HERE.with_name("golden.json")
    target.write_text(
        json.dumps(out, separators=(",", ":"), ensure_ascii=False) + "\n",
        encoding="utf-8",
    )
    print("wrote", target, sum(len(s["steps"]) for s in out["scenarios"]), "steps")


if __name__ == "__main__":
    main()
