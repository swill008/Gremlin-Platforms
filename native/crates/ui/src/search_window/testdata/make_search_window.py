# SPDX-License-Identifier: GPL-3.0-only
# ruff: noqa: ANN401
"""Computes the expected Search window states for the Rust search_window tests (H10).

    <Poetry venv python> make_search_window.py <repo root>

Runs the frozen Python `SearchModel` (frozen_search_model.py here: the old
gremlin/ui/search_model.py) over a stand-in index
(rows and status from the scenario, as test_search_model.py does) and fakes for what the
program supplies (plugged in, device names, the open profile's modes, the binding edits,
the settings store, the clipboard). For each scenario it applies the operations in order
and writes the model's whole visible state after each one. A temporary USERPROFILE is
used; nothing real is touched. Writes expected.json next to this file."""

import json
import os
import pathlib
import sys
import tempfile
import types

ROOT = pathlib.Path(sys.argv[1]).resolve()
HERE = ROOT / "native/crates/ui/src/search_window/testdata"
HOME = tempfile.mkdtemp(prefix="h10_home_")
os.environ["USERPROFILE"] = HOME
os.environ["APPDATA"] = HOME
os.environ["LOCALAPPDATA"] = HOME
os.environ["QT_QPA_PLATFORM"] = "offscreen"
sys.path.insert(0, str(ROOT))
sys.path.insert(0, str(HERE))

import frozen_search_model as search_model  # noqa: E402
from PySide6 import QtGui  # noqa: E402

import gremlin.windows_event_hook as _hooks  # noqa: E402

# No keyboard or mouse hook on this PC, whatever the modules start on import.
_hooks.enabled = False

from gremlin import binding_edit, shared_state  # noqa: E402
from gremlin.search_index import SearchRow  # noqa: E402

app = QtGui.QGuiApplication.instance() or QtGui.QGuiApplication([])

STICK = "61111111-2222-3333-4444-555555555555"
STICK2 = "62222222-2222-3333-4444-555555555555"
KEYS = "6f1d2b61-d5a0-11cf-bfc7-444553540000"
OSC = "00000000-0000-0000-0000-0000000000a1"


def row(**fields: object) -> dict:
    base: dict = {
        "source": "profile",
        "source_name": "DCS",
        "source_path": "C:/p/DCS.xml",
        "device_guid": STICK,
        "device_name": "T.16000M",
        "mode": "Default",
        "input_type": 3,
        "input_id": 3,
        "input_label": "Button 3",
        "custom_name": "",
        "action_tag": "map-to-vjoy",
        "action_name": "Map to vJoy",
        "text": "vJoy 1 Button 3",
        "targets": ["vJoy 1 Button 3"],
        "target_keys": [["vjoy", 1, 3, 3]],
        "role": "reads-input",
        "binding_index": 0,
        "path": [],
        "kinds": ["action", "vjoy"],
        "notes": [],
        "inherited_from": "",
    }
    base.update(fields)
    return base


ROWS = [
    row(),
    row(
        input_id=4,
        input_label="Button 4",
        custom_name="Gear Toggle",
        kinds=["action", "name", "vjoy"],
        target_keys=[["vjoy", 1, 3, 9]],
        targets=["vJoy 1 Button 9"],
        text="vJoy 1 Button 9",
    ),
    row(
        input_id=5,
        input_label="Button 5",
        target_keys=[["vjoy", 1, 3, 9]],
        targets=["vJoy 1 Button 9"],
        text="vJoy 1 Button 9",
        mode="Combat",
    ),
    row(
        input_type=2,
        input_id=1,
        input_label="X Axis",
        custom_name="Pitch",
        kinds=["action", "name", "vjoy"],
        target_keys=[["vjoy", 2, 2, 1]],
        targets=["vJoy 2 X Axis"],
        text="vJoy 2 X Axis",
        notes=["curve for the Hornet", "check deadzone"],
    ),
    row(
        input_type=4,
        input_id=1,
        input_label="Hat 1",
        action_tag="map-to-xbox",
        action_name="Map to Xbox 360",
        text="Xbox 1 D-pad Up",
        targets=["Xbox 1 D-pad Up"],
        target_keys=[["xbox", 1, "dpad_up"]],
        kinds=["action", "xbox"],
    ),
    row(
        source="open",
        source_name="Elite",
        source_path="C:/p/Elite.xml",
        device_guid=KEYS,
        device_name="Keyboard",
        input_type=1,
        input_id=[63, False],
        input_label="F5",
        action_tag="",
        action_name="",
        text="",
        targets=[],
        target_keys=[],
        kinds=["action", "key"],
    ),
    row(
        source="open",
        source_name="Elite",
        source_path="C:/p/Elite.xml",
        device_guid=KEYS,
        device_name="Keyboard",
        input_type=1,
        input_id=[64, False],
        input_label="F6",
        custom_name="Boost",
        action_tag="map-to-keyboard",
        action_name="Map to Keyboard",
        text="Hold Left Shift",
        targets=[],
        target_keys=[],
        kinds=["action", "key", "name"],
    ),
    row(
        source="open",
        source_name="Elite",
        source_path="C:/p/Elite.xml",
        device_guid=STICK2,
        device_name="Warthog Throttle",
        mode="Landing",
        input_id=7,
        input_label="Button 7",
        text="vJoy 3 Button 12",
        targets=["vJoy 3 Button 12"],
        target_keys=[["vjoy", 3, 3, 12]],
    ),
    row(
        source="open",
        source_name="Elite",
        source_path="C:/p/Elite.xml",
        device_guid=STICK2,
        device_name="Warthog Throttle",
        mode="Combat",
        input_id=8,
        input_label="Button 8",
        action_tag="change-mode",
        action_name="Change Mode",
        text="Switch to Combat",
        targets=["Combat"],
        target_keys=[["mode", "Combat"]],
        kinds=["action", "mode"],
        inherited_from="Default",
    ),
    # The open profile's own file: hidden by the open profile in All profiles.
    row(source_name="Elite", source_path="C:/p/Elite.xml", input_label="Button 1"),
    row(
        source_name="zeta stick",
        source_path="C:/p/zeta.xml",
        device_name="Zeta Stick",
        device_guid=STICK2,
        input_id=1,
        input_label="Button 1",
        mode="alpha",
    ),
    row(
        source_name="Alpha \u00c9lite",
        source_path="C:/p/alpha.xml",
        device_name="\u00c9clair Pad",
        device_guid=OSC,
        input_type=3,
        input_id=2,
        input_label="Button 2",
        action_tag="osc-out",
        action_name="Send OSC",
        text="OSC /fader1",
        targets=["/fader1"],
        target_keys=[["osc-out", "osc1", "/fader1"]],
        kinds=["action", "osc"],
        mode="Beta",
    ),
    row(
        source="library",
        source_name="Warthog setup",
        source_path="pack.zip",
        device_name="Warthog Stick",
        input_label="Button 7",
        input_id=7,
        text="vJoy 1 Button 7",
        targets=["vJoy 1 Button 7"],
        target_keys=[["vjoy", 1, 3, 7]],
    ),
    row(
        source="library",
        source_name="Warthog setup",
        source_path="pack.zip",
        device_name="Warthog Stick",
        input_label="Button 8",
        input_id=8,
        action_tag="map-to-mouse",
        action_name="Map to Mouse",
        text="Mouse Left",
        targets=["Mouse Left"],
        target_keys=[["mouse", "Left"]],
        kinds=["action", "mouse"],
    ),
]

READY = {"state": "ready", "done": 4, "total": 4, "unreadable": []}


def to_search_row(data: dict) -> SearchRow:
    return SearchRow(
        **{
            **data,
            "input_id": tuple(data["input_id"])
            if isinstance(data["input_id"], list)
            else data["input_id"],
            "targets": tuple(data["targets"]),
            "target_keys": tuple(tuple(k) for k in data["target_keys"]),
            "path": tuple(data["path"]),
            "kinds": frozenset(data["kinds"]),
            "notes": tuple(data["notes"]),
        }
    )


class Index:
    def __init__(self, rows: list[dict], status: dict) -> None:
        self.rows_data = rows
        self.state = status
        self.rebuilt = 0

    def set_on_change(self, callback: object) -> None:
        pass

    def clear_on_change(self, callback: object) -> None:
        pass

    def rebuild_open(self, profile: object) -> None:
        self.rebuilt += 1

    def rows(self) -> tuple:
        return tuple(to_search_row(r) for r in self.rows_data)

    def status(self) -> dict:
        return dict(self.state)


class Node:
    def __init__(self, value: str | None, parent: "Node | None") -> None:
        self.value = value
        self.parent = parent


class Config:
    """What the program supplies; the scenario sets it, an op may change it."""

    def __init__(self) -> None:
        self.plugged: dict = {}
        self.device_names: dict = {}
        self.parents: dict = {}
        self.edit = "ok"  # "ok" | "error:<text>" | "generic"
        self.edits: list = []


CFG = Config()
CLIP: list = []
REFUSED: list = []
SAVED: dict = {}


def fake_plugged(row_: object) -> bool:
    return CFG.plugged.get(str(row_.device_guid), True)  # type: ignore[attr-defined]


def fake_device_name(guid: str) -> str:
    return CFG.device_names.get(str(guid), "")


def fake_describe(row_: object) -> str:
    return f"{row_.action_tag}/{row_.input_label}/{row_.mode}"  # type: ignore[attr-defined]


def fake_edit(*args: object) -> object:
    CFG.edits.append([str(a) for a in args[1:]] if len(args) > 1 else [])
    if CFG.edit == "ok":
        return types.SimpleNamespace(done=True)
    if CFG.edit == "generic":
        raise RuntimeError("boom")
    raise binding_edit.EditError(CFG.edit.split(":", 1)[1])


class Modes:
    def find_mode(self, name: str) -> Node:
        chain = CFG.parents.get(name)
        if chain is None:
            raise KeyError(name)
        node = Node(None, None)  # the hidden root
        for parent in reversed(chain):
            node = Node(parent, node)
        return Node(name, node)


search_model._plugged = fake_plugged
search_model._set_clipboard = CLIP.append
search_model._settings_load = lambda: dict(SAVED_INITIAL)
search_model._settings_save = lambda state: SAVED.update(state)
binding_edit.device_name = fake_device_name
binding_edit.describe = fake_describe
binding_edit.remove_binding = lambda row_: fake_edit(row_)
binding_edit.change_vjoy_target = lambda row_, v, k, c: fake_edit(row_, v, k, c)
shared_state.current_profile = types.SimpleNamespace(modes=Modes())
SAVED_INITIAL: dict = {}


def jsonable(value: object) -> object:
    return json.loads(json.dumps(value))


def snapshot(model: search_model.SearchModel) -> dict:
    return jsonable(
        {
            "rows": [model._plain(i) for i in range(model.rowCount())],
            "resultCount": model.resultCount,
            "profileCount": model.profileCount,
            "didYouMean": model.didYouMean,
            "hints": model.nothingFoundHints,
            "nothingText": model.nothingFoundText,
            "queryError": model.queryError,
            "statusText": model.statusText,
            "unreadable": model.unreadable,
            "filters": model.filters,
            "recent": model.recent,
            "suggestions": model.suggestions,
            "text": model.text,
            "matchCase": model.matchCase,
            "wholeWord": model.wholeWord,
            "regex": model.regex,
            "suggestionsOn": model.suggestionsOn,
            "lookIn": model.lookIn,
            "detailOpen": model.detailOpen,
            "listening": model.listening,
            "heardText": model.heardText,
            "listenError": model.listenError,
            "saved": dict(SAVED),
            "clip": list(CLIP),
            "refused": list(REFUSED),
        }
    )


def run_op(model: search_model.SearchModel, op: dict, index: Index) -> object:
    name = op["op"]
    arg = op.get("arg")
    row_ = op.get("row", -1)
    if name == "type":
        model.text = arg
        model.search()
    elif name == "set_text":
        model.text = arg
    elif name == "search":
        model.search()
    elif name == "add_recent":
        model._add_recent()
    elif name == "clear_recent":
        model.clearRecent()
    elif name in ("matchCase", "wholeWord", "regex", "suggestionsOn", "detailOpen"):
        setattr(model, name, arg)
    elif name == "lookIn":
        model.lookIn = arg
    elif name == "filter":
        model.setFilter(op["name"], arg)
    elif name == "clear_filters":
        model.clearFilters()
    elif name == "sort":
        model.setSort(op["column"], op["order"])
    elif name == "toggle_fold":
        model.toggleFold(row_)
    elif name == "fold_all":
        model.foldAll(arg)
    elif name == "apply_hint":
        model.applyHint(arg)
    elif name == "search_for":
        model.searchFor(arg)
    elif name == "search_for_target":
        model.searchForTarget(row_)
    elif name == "detail":
        return jsonable(model.detail(row_))
    elif name == "get":
        return jsonable(model.get(row_))
    elif name == "copy_text":
        return model.copyText(row_)
    elif name == "fixes":
        return jsonable(model.fixes(row_))
    elif name == "remove_question":
        return model.removeQuestion(row_)
    elif name == "remove_binding":
        return model.removeBinding(row_)
    elif name == "change_target_of":
        return jsonable(model.changeTargetOf(row_))
    elif name == "change_target":
        return model.changeTarget(row_, op["vjoy"], op["kind"], op["control"])
    elif name == "open_message":
        return model.openMessage(row_)
    elif name == "prefixes":
        return jsonable(model.prefixes)
    elif name == "index_changed":
        model._on_index_changed()
    elif name == "config":
        if "rows" in op:
            index.rows_data = op["rows"]
        if "status" in op:
            index.state = op["status"]
        for key in ("plugged", "device_names", "parents", "edit"):
            if key in op:
                setattr(CFG, key, op[key])
    elif name == "listen":
        raise ValueError("listen goes through listen_*")
    elif name == "heard":
        # What _on_listened does with the first input; the labels are the program's.
        from gremlin import common, pairing
        from gremlin.types import InputType

        kind = InputType.Keyboard if op["key"] else InputType.JoystickButton
        event = types.SimpleNamespace(
            event_type=kind, identifier=None, device_guid=STICK
        )
        common.input_to_ui_string = lambda _k, _i: op["label"]
        pairing.device_label = lambda _g: op["device"]
        model._listening = True
        model._osc_hooked = False
        model._on_listened([event])
    elif name == "heard_empty":
        model._listening = True
        model._on_listened([])
    elif name == "osc":
        model._listening = True
        model._on_osc(arg)
    elif name == "listen_off":
        model._listening = False
    elif name == "listen_start":
        # listen() with a stand-in listener and OSC runtime.
        model._listener = types.SimpleNamespace(enabled=False)

        class Runtime:
            incoming = types.SimpleNamespace(
                connect=lambda f: None, disconnect=lambda f: None
            )

            def listenInfo(self) -> dict:
                return {"state": "listening" if arg else "off"}

        model._osc_runtime = lambda: Runtime()
        model.listen()
    elif name == "listen_stop":
        model.stopListen()
    else:
        raise ValueError(name)
    return None


def run_scenario(spec: dict) -> dict:
    global SAVED_INITIAL
    SAVED.clear()
    CLIP.clear()
    REFUSED.clear()
    CFG.__init__()
    for key in ("plugged", "device_names", "parents", "edit"):
        if key in spec.get("config", {}):
            setattr(CFG, key, spec["config"][key])
    SAVED_INITIAL = spec.get("state", {})
    index = Index(spec.get("rows", ROWS), spec.get("status", READY))
    model = search_model.SearchModel(index=index)
    model.editRefused.connect(lambda title, text: REFUSED.append([title, text]))
    out: dict = {
        "name": spec["name"],
        "rows": spec.get("rows", ROWS),
        "status": spec.get("status", READY),
        "config": spec.get("config", {}),
        "state": spec.get("state", {}),
        "initial": snapshot(model),
        "steps": [],
    }
    for op in spec["ops"]:
        ret = run_op(model, op, index)
        step = {"op": op, "ret": ret, "after": snapshot(model)}
        out["steps"].append(step)
    model.close()
    model.deleteLater()
    return out


def typed(*texts: str) -> list[dict]:
    return [{"op": "type", "arg": t} for t in texts]


def all_rows_ops(first: int, last: int) -> list[dict]:
    ops = []
    for i in range(first, last):
        for name in (
            "detail",
            "copy_text",
            "fixes",
            "remove_question",
            "change_target_of",
            "open_message",
            "get",
        ):
            ops.append({"op": name, "row": i})
    return ops


SCENARIOS = [
    {
        "name": "typing_and_scope",
        "ops": [
            *typed(
                "button",
                "",
                "t",
                "F5",
                "gear",
                "pitch",
                "\u00e9lite",
                "zeta",
                'vjoy:"vJoy 1 Button 9"',
                "xbox:dpad",
                "osc:/fader1",
                "mouse:left",
                "mode:combat",
                "profile:warthog",
                'device:"Warthog Throttle"',
                'action:"Map to vJoy"',
                "key:F6",
                "  button  ",
                "hornet",
                "shift",
                "vjoy: button",
                "nonsense",
                "gaer",
                "gear toogle",
                "buton",
            ),
            {"op": "type", "arg": "button"},
            {"op": "lookIn", "arg": "this"},
            {"op": "lookIn", "arg": "library"},
            {"op": "lookIn", "arg": "bogus"},
            {"op": "lookIn", "arg": "all"},
            {"op": "lookIn", "arg": "this"},
            {"op": "type", "arg": "tuggle"},
            {"op": "apply_hint", "arg": "lookIn:all"},
        ],
    },
    {
        "name": "toggles_and_hints",
        "ops": [
            {"op": "type", "arg": "Button"},
            {"op": "matchCase", "arg": True},
            {"op": "matchCase", "arg": True},
            {"op": "type", "arg": "button"},
            {"op": "wholeWord", "arg": True},
            {"op": "type", "arg": "Button 3"},
            {"op": "wholeWord", "arg": False},
            {"op": "regex", "arg": True},
            {"op": "type", "arg": "Button \\d"},
            {"op": "type", "arg": "(button"},
            {"op": "type", "arg": "x[a-"},
            {"op": "type", "arg": "^F\\d$"},
            {"op": "regex", "arg": False},
            {"op": "matchCase", "arg": False},
            {"op": "wholeWord", "arg": True},
            {"op": "type", "arg": "but"},
            {"op": "apply_hint", "arg": "off:_word"},
            {"op": "matchCase", "arg": True},
            {"op": "wholeWord", "arg": True},
            {"op": "regex", "arg": True},
            {"op": "type", "arg": "zzz"},
            {"op": "lookIn", "arg": "library"},
            {"op": "filter", "name": "key", "arg": True},
            {"op": "apply_hint", "arg": "off:_case"},
            {"op": "apply_hint", "arg": "off:_regex"},
            {"op": "apply_hint", "arg": "off:_bogus"},
            {"op": "apply_hint", "arg": "filters:clear"},
            {"op": "apply_hint", "arg": "lookIn:all"},
            {"op": "apply_hint", "arg": "lookIn:nowhere"},
            {"op": "apply_hint", "arg": "text:button 3"},
            {"op": "apply_hint", "arg": "other:x"},
            {"op": "apply_hint", "arg": "text"},
            {"op": "matchCase", "arg": False},
            {"op": "wholeWord", "arg": False},
            {"op": "regex", "arg": False},
            {"op": "type", "arg": "butn"},
            {"op": "type", "arg": "Gear Togle pitc"},
            {"op": "type", "arg": "xyzzy"},
        ],
    },
    {
        "name": "filters_sort_folds",
        "ops": [
            {"op": "type", "arg": "button"},
            {"op": "filter", "name": "name", "arg": True},
            {"op": "filter", "name": "name", "arg": True},
            {"op": "filter", "name": "bogus", "arg": True},
            {"op": "filter", "name": "key", "arg": True},
            {"op": "clear_filters"},
            {"op": "clear_filters"},
            {"op": "type", "arg": ""},
            {"op": "filter", "name": "xbox", "arg": True},
            {"op": "filter", "name": "xbox", "arg": False},
            {"op": "filter", "name": "vjoy", "arg": True},
            {"op": "filter", "name": "osc", "arg": True},
            {"op": "clear_filters"},
            {"op": "type", "arg": "t"},
            {"op": "sort", "column": "input", "order": 0},
            {"op": "sort", "column": "input", "order": 1},
            {"op": "sort", "column": "input", "order": "desc"},
            {"op": "sort", "column": "mode", "order": 0},
            {"op": "sort", "column": "mode", "order": "descending"},
            {"op": "sort", "column": "action", "order": 0},
            {"op": "sort", "column": "action", "order": 1},
            {"op": "sort", "column": "bogus", "order": 1},
            {"op": "sort", "column": "", "order": 0},
            {"op": "toggle_fold", "row": 0},
            {"op": "toggle_fold", "row": 0},
            {"op": "toggle_fold", "row": 1},
            {"op": "toggle_fold", "row": 2},
            {"op": "toggle_fold", "row": 99},
            {"op": "toggle_fold", "row": -1},
            {"op": "fold_all", "arg": True},
            {"op": "toggle_fold", "row": 1},
            {"op": "fold_all", "arg": False},
            {"op": "toggle_fold", "row": 1},
            {"op": "type", "arg": "button"},
            {"op": "fold_all", "arg": True},
            {"op": "type", "arg": "f"},
        ],
    },
    {
        "name": "row_facts_and_fixes",
        "config": {
            "plugged": {STICK: False, STICK2: True},
            "device_names": {STICK: "Saved T.16000M"},
            "parents": {"Combat": ["Default"], "Landing": ["Combat", "Default"]},
        },
        "ops": [
            {"op": "type", "arg": "t"},
            *all_rows_ops(0, 24),
            {"op": "prefixes"},
            {"op": "search_for_target", "row": 2},
            {"op": "search_for_target", "row": 3},
            {"op": "search_for_target", "row": 0},
            {"op": "type", "arg": "t"},
            {"op": "search_for_target", "row": 4},
            {"op": "search_for_target", "row": 5},
            {"op": "search_for_target", "row": 6},
            {"op": "search_for_target", "row": 7},
            {"op": "search_for_target", "row": 8},
            {"op": "search_for_target", "row": 9},
            {"op": "search_for_target", "row": 10},
            {"op": "search_for_target", "row": 11},
            {"op": "search_for_target", "row": 12},
            {"op": "search_for_target", "row": 13},
            {"op": "search_for_target", "row": 14},
            {"op": "search_for_target", "row": 15},
        ],
    },
    {
        "name": "edits",
        "config": {"edit": "ok"},
        "ops": [
            {"op": "type", "arg": "t"},
            {"op": "lookIn", "arg": "this"},
            {"op": "remove_binding", "row": 0},
            {"op": "remove_binding", "row": 1},
            {"op": "remove_binding", "row": 2},
            {"op": "remove_binding", "row": 3},
            {"op": "remove_binding", "row": 4},
            {
                "op": "change_target",
                "row": 4,
                "vjoy": 2,
                "kind": "button",
                "control": 5,
            },
            {
                "op": "change_target",
                "row": 4,
                "vjoy": 0,
                "kind": "button",
                "control": 5,
            },
            {
                "op": "change_target",
                "row": 4,
                "vjoy": -1,
                "kind": "button",
                "control": 5,
            },
            {
                "op": "change_target",
                "row": 1,
                "vjoy": 1,
                "kind": "button",
                "control": 5,
            },
            {
                "op": "change_target",
                "row": 99,
                "vjoy": 1,
                "kind": "button",
                "control": 5,
            },
            {"op": "config", "edit": "error:The action is not there any more."},
            {"op": "remove_binding", "row": 4},
            {"op": "change_target", "row": 4, "vjoy": 2, "kind": "axis", "control": 1},
            {"op": "config", "edit": "error:"},
            {"op": "remove_binding", "row": 4},
            {"op": "config", "edit": "generic"},
            {"op": "remove_binding", "row": 4},
            {"op": "change_target", "row": 4, "vjoy": 2, "kind": "axis", "control": 1},
            {"op": "index_changed"},
        ],
    },
    {
        "name": "status_and_index",
        "status": {"state": "building", "done": 1, "total": 5, "unreadable": []},
        "ops": [
            {"op": "type", "arg": "button"},
            {
                "op": "config",
                "status": {
                    "state": "ready",
                    "done": 5,
                    "total": 5,
                    "unreadable": [["C:/p/bad.xml", "not well-formed"]],
                },
            },
            {"op": "search"},
            {
                "op": "config",
                "status": {
                    "state": "ready",
                    "done": 5,
                    "total": 5,
                    "unreadable": [
                        ["C:/p/bad.xml", "not well-formed"],
                        ["C:/p/b2.xml", "empty"],
                    ],
                },
            },
            {"op": "search"},
            {"op": "type", "arg": "f5"},
            {"op": "type", "arg": "elite"},
            {
                "op": "config",
                "status": {
                    "state": "building",
                    "done": 2,
                    "total": 9,
                    "unreadable": [["x", "y"]],
                },
            },
            {"op": "index_changed"},
            {"op": "config", "rows": [], "status": READY},
            {"op": "index_changed"},
            {"op": "type", "arg": "button"},
            {"op": "filter", "name": "key", "arg": True},
            {"op": "config", "rows": ROWS[:3]},
            {"op": "index_changed"},
            {"op": "clear_filters"},
            {"op": "type", "arg": ""},
            {"op": "filter", "name": "vjoy", "arg": True},
        ],
    },
    {
        "name": "recent_and_suggestions",
        "ops": [
            {"op": "suggestionsOn", "arg": True},
            {"op": "set_text", "arg": "bu"},
            {"op": "set_text", "arg": "but"},
            {"op": "add_recent"},
            {"op": "set_text", "arg": "button 3"},
            {"op": "add_recent"},
            {"op": "set_text", "arg": "gear"},
            {"op": "add_recent"},
            {"op": "set_text", "arg": "ge"},
            {"op": "set_text", "arg": "vj"},
            {"op": "set_text", "arg": 'vjoy:"vJoy 1'},
            {"op": "set_text", "arg": "device:warth"},
            {"op": "set_text", "arg": "x y wa"},
            {"op": "set_text", "arg": "   "},
            {"op": "set_text", "arg": ""},
            {"op": "add_recent"},
            {"op": "suggestionsOn", "arg": False},
            {"op": "set_text", "arg": "gea"},
            {"op": "suggestionsOn", "arg": True},
            {"op": "search_for", "arg": "pitch"},
            {"op": "search_for", "arg": "pitch"},
            {"op": "search_for", "arg": "pitch black"},
            {"op": "search_for", "arg": "pitch"},
            {"op": "search_for", "arg": "  boost  "},
            {"op": "search_for", "arg": "f"},
            {"op": "search_for", "arg": "f5"},
            {"op": "search_for", "arg": "a"},
            {"op": "search_for", "arg": "b"},
            {"op": "search_for", "arg": "c"},
            {"op": "search_for", "arg": "d"},
            {"op": "search_for", "arg": "e"},
            {"op": "search_for", "arg": "g"},
            {"op": "search_for", "arg": "h"},
            {"op": "search_for", "arg": "i"},
            {"op": "search_for", "arg": "j"},
            {"op": "search_for", "arg": "k"},
            {"op": "clear_recent"},
            {"op": "detailOpen", "arg": False},
            {"op": "detailOpen", "arg": False},
            {"op": "detailOpen", "arg": True},
            {"op": "regex", "arg": True},
            {"op": "search_for", "arg": "zzzz"},
        ],
    },
    {
        "name": "listen",
        "ops": [
            {"op": "listen_start", "arg": False},
            {"op": "listen_start", "arg": True},
            {"op": "listen_stop"},
            {"op": "listen_start", "arg": True},
            {"op": "heard", "key": False, "label": "Button 3", "device": "T.16000M"},
            {"op": "listen_start", "arg": True},
            {"op": "heard_empty"},
            {"op": "listen_start", "arg": True},
            {"op": "osc", "arg": "/fader1"},
            {"op": "listen_start", "arg": True},
            {"op": "osc", "arg": ""},
            {"op": "listen_stop"},
            {"op": "listen_stop"},
            {"op": "osc", "arg": "/nowhere"},
            {"op": "listen_off"},
            {"op": "heard", "key": True, "label": "F5", "device": "Keyboard"},
            {"op": "heard", "key": True, "label": 'Say "hi"', "device": "Keyboard"},
        ],
    },
    {
        "name": "remembered_state",
        "state": {
            "text": "button",
            "matchCase": True,
            "wholeWord": 0,
            "regex": "",
            "lookIn": "this",
            "filters": ["vjoy", "bogus", "name"],
            "suggestionsOn": True,
            "detailOpen": False,
            "recent": ["a", "", "b", "c", "d", "e", "f", "g", "h", "i", "j", "k", "l"],
        },
        "ops": [{"op": "type", "arg": "Button"}, {"op": "lookIn", "arg": "all"}],
    },
    {
        "name": "remembered_state_garbage",
        "state": {
            "lookIn": "nowhere",
            "filters": ["key"],
            "text": None,
            "detailOpen": 0,
        },
        "ops": [{"op": "type", "arg": "f"}],
    },
]


def main() -> None:
    data = {
        "scenarios": [run_scenario(s) for s in SCENARIOS],
        "constants": {
            "debounce_ms": search_model.DEBOUNCE_MS,
            "rebuild_ms": search_model.REBUILD_MS,
            "recent_ms": search_model.RECENT_MS,
            "recent_max": search_model.RECENT_MAX,
            "state_name": search_model.STATE_NAME,
            "look_in": list(search_model.LOOK_IN),
            "look_in_labels": search_model.LOOK_IN_LABELS,
            "kind_filters": search_model.KIND_FILTERS,
            "roles": list(search_model.ROLE_NAMES),
            "row_fields": [list(p) for p in search_model.ROW_FIELDS],
            "refused_title": search_model.REFUSED_TITLE,
            "vjoy_tag": search_model.VJOY_TAG,
        },
    }
    from gremlin import search_query

    data["constants"]["prefixes"] = [
        [name, description] for name, (_, description) in search_query.PREFIXES.items()
    ]
    text = json.dumps(data, ensure_ascii=False, indent=1, sort_keys=True)
    (HERE / "expected.json").write_text(text + "\n", encoding="utf-8")
    print(f"wrote {len(data['scenarios'])} scenarios")


main()
