# SPDX-License-Identifier: GPL-3.0-only
# ruff: noqa: ANN001, ANN002, ANN003, ANN201, ANN202, ANN204, E501
"""Writes golden.json for binding_pages::hardware_layout (H24 part 2).

Drives the frozen Python HardwareLayoutModel (frozen_hardware_layout.py here) and its store over fakes for the
device, its module file (claim, layout, names), the device database and the profile. Same method
as control_layout's generator (it reuses its fakes).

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

import frozen_hardware_layout as hl  # noqa: E402
import gen_golden as base  # noqa: E402

import gremlin.windows_event_hook as _hooks  # noqa: E402

# No keyboard or mouse hook on this PC, whatever the modules start on import.
_hooks.enabled = False

from gremlin.signal import signal  # noqa: E402
from gremlin.types import InputType  # noqa: E402

LOG = base.LOG
DEV = "11111111-1111-1111-1111-111111111111"
DEV2 = "22222222-2222-2222-2222-222222222222"
PENDING: dict = {}
FILE: dict = {}
TYPE_NAMES = [
    "All types",
    "Map to vJoy",
    "Map to Keyboard",
    "Map to Mouse",
    "Map to Xbox",
    "Macro",
    "Change Mode",
    "Other",
]


class Info:
    def __init__(self, d) -> None:
        self.axis_map = [type("A", (), {"axis_index": i})() for i in d["axes"]]
        self.axis_count = d["axis_count"]
        self.button_count = d["button_count"]
        self.hat_count = d["hat_count"]


class FakePath:
    def is_file(self):
        return True


class HProfile(base.FakeProfile):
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


class HPage(hl.HardwareLayoutModel):
    def __init__(self, sc: dict) -> None:
        self.sc = sc
        self.profile_ = HProfile(sc) if sc.get("profile", True) else None
        super().__init__()

    def _profile(self):
        return self.profile_


def install(sc: dict) -> None:
    PENDING.clear()
    PENDING.update(layout=None, names=None)
    FILE.clear()
    FILE.update(copy.deepcopy(sc["layout"]))
    devices = sc["devices"]

    def device_info(guid):
        if guid not in devices:
            raise ValueError("not connected")
        return Info(devices[guid])

    hl.hardware.device_info = device_info
    hl.store.module_file = lambda name, guid: FakePath()
    hl.store.read_path = lambda path: sc["doc"]
    hl.read_claim = lambda doc: doc
    hl.claim_ids = lambda claim, kind: sorted(claim.get("ids", {}).get(kind, []))
    hl.claim_friendly = lambda claim, kind, hid: claim.get("friendly", {}).get(
        f"{kind}:{hid}", ""
    )

    class Mapping:
        def input_name(self, key):
            return sc["mapping"][f"{base.WORD[key[0]]}:{key[1]}"]

    hl._mapping_for = lambda device: (
        Mapping() if sc.get("mapping") is not None else None
    )
    hl.common.input_to_ui_string = lambda t, n: f"{base.WORD[t].capitalize()} {n}"

    def layout_for(guid, name=""):
        return hl.store.normalize_layout(copy.deepcopy(PENDING["layout"] or FILE))

    def pending_layout(guid):
        if PENDING["names"] is None:
            return None
        return {"layout": PENDING["layout"], "names": dict(PENDING["names"])}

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
            f"set_pending({guid},{name},"
            + json.dumps(doc, separators=(",", ":"), ensure_ascii=False)
            + ")"
        )

    hl.store.layout_for = layout_for
    hl.store.pending_layout = pending_layout
    hl.store.set_pending_layout = set_pending
    hl.store.add_pending_listener = lambda cb: None
    hl.store.remove_pending_listener = lambda cb: None
    hl.collect_leaves = lambda root: [tuple(x) for x in root["leaves"]]
    hl.sequences_for_item = base.cl.sequences_for_item
    hl.item_note = lambda real, indices=None: (
        ""
        if real is None
        else ", ".join(
            dict.fromkeys(
                b.data["note"]
                for i, b in enumerate(real.action_sequences)
                if (indices is None or i in indices) and b.data.get("note")
            )
        )
    )
    hl.sequence_is_simple = lambda real, i: (
        True
        if real is None or not (0 <= i < len(real.action_sequences))
        else real.action_sequences[i].data.get("simple", True)
    )
    hl.type_filter_names = lambda: list(TYPE_NAMES)
    import gremlin.event_handler as eh

    eh.EventListener = lambda: type(
        "L",
        (),
        {"device_change_event": type("E", (), {"connect": lambda self, *a: None})()},
    )()


def props(m) -> dict:
    out = base.props(m)
    out.update(
        actionType=m.actionType,
        destChoices=list(m.destChoices),
        typeFilterKeys=list(m.typeFilterKeys),
        typeFilterNames=list(m.typeFilterNames),
        guid=m.guid,
        deviceName=m.deviceName,
        paneKey=m.paneKey,
    )
    return out


def run_op(m, op: dict):
    name = op["op"]
    args = op.get("args", [])
    if name == "pending":
        m._on_pending(*args)
        return None
    if name == "pending_external":
        PENDING["layout"] = op["layout"]
        PENDING["names"] = op["names"]
        m._on_pending("replaced", args[0])
        return None
    if name == "devices_changed":
        m._on_devices_changed()
        return None
    if name == "input_changed":
        m._on_input_changed(args[0])
        return None
    if name == "writing_pending":
        m._store.writing = True
        m._on_pending("replaced", "")
        m._store.writing = False
        return None
    return base.run_op(m, op)


def run_scenario(sc: dict) -> dict:
    base.STATE.clear()
    LOG.clear()
    setup = sc["setup"]
    install(setup)
    base.GUID = DEV
    m = HPage(setup)
    base.connect(m)
    m.paneChanged.connect(lambda: LOG.append("paneChanged"))
    m.filtersChanged.connect(lambda: LOG.append("filtersChanged"))
    m.deviceChanged.connect(lambda: LOG.append("deviceChanged"))
    LOG.clear()
    out = {"name": sc["name"], "setup": setup, "steps": []}
    last_rows = [dict(r) for r in m._rows]
    try:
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
    finally:
        signal.inputItemChanged.disconnect(m._on_input_changed)
        signal.configChanged.disconnect(m.reload)
    return out


def seq(label, dest, tag="map-to-vjoy", note="", simple=True, extra=None):
    d = {
        "label": label,
        "dest": dest,
        "leaves": [[tag, label, dest]] + (extra or []),
        "simple": simple,
    }
    if note:
        d["note"] = note
    return d


def setup_hw() -> dict:
    return {
        "devices": {
            DEV: {"axes": [1, 2, 4], "axis_count": 3, "button_count": 6, "hat_count": 1}
        },
        "doc": {
            "ids": {"axis": [4, 1, 2, 3], "button": [3, 1, 2, 9], "hat": [1, 2]},
            "friendly": {"button:2": "Trigger", "axis:1": " Roll ", "button:3": "   "},
        },
        "layout": {
            "groups": ["Left", "Right"],
            "order": ["button:3", "axis:1", "button:99", "junk", "hat:1", "button:3"],
            "group_of": {"button:3": "Left", "axis:4": "Right", "hat:1": "Gone"},
        },
        "mapping": {"axis:1": "X Axis", "button:1": "Fire"},
        "modes": ["Alt", "Default", "Third"],
        "inputs": [
            {
                "kind": "button",
                "id": 1,
                "mode": "Default",
                "sequences": [
                    seq("Map to vJoy", "vJoy 1 Button 3", note="Shoot"),
                    seq(
                        "Map to Keyboard",
                        "B",
                        "map-to-keyboard",
                        simple=False,
                        extra=[["macro", "Macro", "Macro"]],
                    ),
                ],
                "scan": {"cant": {"0": "No vJoy 1"}, "not_found": 1},
            },
            {
                "kind": "button",
                "id": 1,
                "mode": "Alt",
                "sequences": [seq("Macro", "Macro", "macro")],
            },
            {
                "kind": "button",
                "id": 2,
                "mode": "Default",
                "sequences": [
                    seq("Speech", "Hello", "text-to-speech"),
                    seq("Change Mode", "Alt", "change-mode", note="Mode"),
                ],
            },
            {
                "kind": "axis",
                "id": 1,
                "mode": "Default",
                "sequences": [seq("Map to vJoy", "vJoy 1 Axis 1")],
            },
            {
                "kind": "axis",
                "id": 2,
                "mode": "Third",
                "sequences": [seq("Map to Mouse", "Motion", "map-to-mouse")],
            },
            {"kind": "hat", "id": 1, "mode": "Default", "sequences": []},
        ],
    }


def scenarios() -> list[dict]:
    s = setup_hw()
    sd = {"op": "setDevice", "args": [DEV, "Stick A"]}
    rows = {
        "name": "rows_filters_and_device",
        "setup": s,
        "steps": [
            {"op": "setFilter", "args": ["x", "all", False, False, False]},
            sd,
            sd,
            {"op": "setDevice", "args": [DEV, ""]},
            sd,
            {"op": "setFilter", "args": ["roll", "all", False, False, False]},
            {"op": "setFilter", "args": ["", "button", False, False, False]},
            {"op": "setFilter", "args": ["", "all", True, False, False]},
            {"op": "setFilter", "args": ["", "all", False, True, True]},
            {"op": "setFilter", "args": ["", "all", False, False, False]},
            {"op": "setActionFilters", "args": ["vjoy", "all"]},
            {"op": "setActionFilters", "args": ["keyboard", "All devices"]},
            {"op": "setActionFilters", "args": ["macro", ""]},
            {"op": "setActionFilters", "args": ["other", "all"]},
            {"op": "setActionFilters", "args": ["mode", "all"]},
            {"op": "setActionFilters", "args": ["mouse", "Motion"]},
            {"op": "setActionFilters", "args": ["all", "vJoy 1 Button 3"]},
            {"op": "setActionFilters", "args": ["bogus", "all"]},
            {"op": "setActionFilters", "args": ["", ""]},
            {"op": "setMode", "args": ["Alt"]},
            {"op": "setMode", "args": ["Third"]},
            {"op": "setMode", "args": ["Default"]},
            {"op": "setSelection", "args": [["parent:button:1", "parent:axis:1"]]},
            {"op": "setDevice", "args": [DEV2, "Pad"]},
            {"op": "devices_changed"},
            {"op": "setDevice", "args": ["", ""]},
            {"op": "devices_changed"},
            {"op": "setDevice", "args": ["unknown", "X"]},
            sd,
            {"op": "keyForDeviceIndex", "args": [0]},
            {"op": "keyForDeviceIndex", "args": [3]},
            {"op": "keyForDeviceIndex", "args": [99]},
            {"op": "keyForDeviceIndex", "args": [8]},
            {"op": "findQuery", "args": ["parent:button:1"]},
            {"op": "reload"},
            {"op": "input_changed", "args": [3]},
            {"op": "cant_send"},
        ],
    }
    edits = {
        "name": "edits_and_undo",
        "setup": s,
        "steps": [
            sd,
            {"op": "addGroup", "args": ["  New   Group "]},
            {"op": "addGroup", "args": ["left"]},
            {"op": "renameGroup", "args": ["New Group", "Mine"]},
            {"op": "renameGroup", "args": ["Nope", "x"]},
            {"op": "renameGroup", "args": ["Mine", "  "]},
            {"op": "renameGroup", "args": ["Mine", "RIGHT"]},
            {"op": "removeGroup", "args": ["Mine"]},
            {"op": "setUserName", "args": ["parent:button:1", "Trigger Two"]},
            {"op": "setUserName", "args": ["parent:button:1", "Fire"]},
            {"op": "setUserName", "args": ["parent:button:1", ""]},
            {"op": "setUserName", "args": ["parent:button:77", "x"]},
            {"op": "setRowLabel", "args": ["parent:axis:1", "Roll Axis", True]},
            {"op": "setSelection", "args": [["parent:button:1", "parent:hat:1"]]},
            {"op": "moveSelected", "args": ["Right"]},
            {"op": "moveSelected", "args": ["Fresh"]},
            {"op": "moveRow", "args": ["group:Right", "group:Left"]},
            {"op": "moveRow", "args": ["parent:axis:1", "parent:button:2"]},
            {"op": "moveParent", "args": ["parent:button:2", "parent:axis:4", "after"]},
            {
                "op": "moveParent",
                "args": ["parent:axis:2", "parent:button:1", "before"],
            },
            {"op": "moveParent", "args": ["parent:axis:2", "group:Left", "before"]},
            {"op": "sortBySystem"},
            {"op": "sortByName"},
            {"op": "sortGroupNames"},
            {"op": "moveGroupUp", "args": ["Right"]},
            {"op": "moveGroupDown", "args": ["Left"]},
            {"op": "deleteParents", "args": [["parent:button:1"]]},
        ]
        + [{"op": "undo"} for _ in range(12)]
        + [{"op": "redo"} for _ in range(8)]
        + [
            {"op": "pending", "args": ["held", DEV]},
            {"op": "pending", "args": ["held", DEV2]},
            {"op": "pending", "args": ["discarded", ""]},
            {"op": "writing_pending"},
            {
                "op": "pending_external",
                "args": [DEV],
                "layout": {
                    "groups": ["Ext"],
                    "order": ["axis:2"],
                    "group_of": {"axis:2": "Ext"},
                },
                "names": {"button:1": "Ext Fire", "axis:1": ""},
            },
            {"op": "undo"},
        ],
    }
    actions = {
        "name": "delete_actions_pane_and_announce",
        "setup": s,
        "steps": [
            sd,
            {"op": "canDelete", "args": ["parent:button:1"]},
            {"op": "deleteAction", "args": ["parent:button:1", 1]},
            {"op": "deleteAction", "args": ["parent:button:1", 9]},
            {"op": "deleteActions", "args": ["parent:button:2"]},
            {"op": "deleteActions", "args": ["parent:hat:1"]},
            {"op": "deleteActions", "args": ["parent:button:77"]},
            {"op": "undo"},
            {"op": "undo"},
            {"op": "redo"},
            {"op": "beginPane", "args": ["parent:button:1", 0]},
            {"op": "canDelete", "args": ["parent:button:1"]},
            {"op": "canDelete", "args": ["parent:button:2"]},
            {"op": "canDelete", "args": ["parent:nope:2"]},
            {"op": "deleteAction", "args": ["parent:button:1", 0]},
            {"op": "deleteAction", "args": ["parent:button:2", 0]},
            {"op": "deleteActions", "args": ["parent:button:1"]},
            {"op": "undo"},
            {"op": "redo"},
            {"op": "draft_append", "seq": seq("Extra", "x", note="N")},
            {"op": "commitPane"},
            {"op": "endPane"},
            {"op": "beginNewAction", "args": ["parent:axis:1"]},
            {"op": "setMode", "args": ["Alt"]},
            {"op": "canDelete", "args": ["parent:axis:1"]},
            {"op": "draft_append", "seq": seq("Typed", "T")},
            {"op": "commitPane"},
            {"op": "mode_deleted", "args": ["Default"]},
            {"op": "set_state", "state": {"locked": True}},
            {"op": "deleteActions", "args": ["parent:button:1"]},
            {"op": "set_state", "state": {"locked": False}},
            {"op": "undo"},
            {"op": "undo"},
        ],
    }
    noprofile = {
        "name": "no_profile",
        "setup": {**s, "profile": False},
        "steps": [
            sd,
            {"op": "setActionFilters", "args": ["vjoy", "all"]},
            {"op": "deleteActions", "args": ["parent:button:1"]},
            {"op": "beginPane", "args": ["parent:button:1", 0]},
            {"op": "canDelete", "args": ["parent:button:1"]},
        ],
    }
    return [rows, edits, actions, noprofile]


def main() -> None:
    base.patch()
    base.signal.showNotification.connect(lambda t, x: LOG.append(f"notify|{t}|{x}"))
    base.signal.actionsChanged.connect(lambda: LOG.append("actionsChanged"))
    signal.inputItemChanged.connect(lambda i: LOG.append(f"inputItemChanged|{i}"))
    log = logging.getLogger("system")
    log.setLevel(logging.DEBUG)
    log.addHandler(base.Handler())
    log.propagate = False
    assert InputType
    out = {"scenarios": [run_scenario(sc) for sc in scenarios()]}
    target = HERE.with_name("golden.json")
    target.write_text(
        json.dumps(out, separators=(",", ":"), ensure_ascii=False) + "\n",
        encoding="utf-8",
    )
    print("wrote", target, sum(len(s["steps"]) for s in out["scenarios"]), "steps")


if __name__ == "__main__":
    main()
