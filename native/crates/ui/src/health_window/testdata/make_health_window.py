# SPDX-License-Identifier: GPL-3.0-only
# ruff: noqa: ANN401, E501
"""Computes the expected Health window states for the Rust health_window tests (H11).

    <Poetry venv python> make_health_window.py <repo root>

Runs the frozen Python `HealthModel` (frozen_health_model.py here: the old
gremlin/ui/health_model.py, deleted when the Rust model replaced it) over a
stand-in index (rows from the scenario), a stand-in `gremlin.health` (findings from the
scenario's rows, the real checks and labels) and fakes for what the program supplies (the
binding edits, the profile, the clipboard). For each scenario it applies the operations in
order and writes the model's whole visible state after each one, with the signals it
emitted. A temporary USERPROFILE is used; nothing real is touched. Writes expected.json
next to this file."""

import json
import os
import pathlib
import sys
import tempfile

ROOT = pathlib.Path(sys.argv[1]).resolve()
HERE = ROOT / "native/crates/ui/src/health_window/testdata"
HOME = tempfile.mkdtemp(prefix="h11_home_")
os.environ["USERPROFILE"] = HOME
os.environ["APPDATA"] = HOME
os.environ["LOCALAPPDATA"] = HOME
os.environ["QT_QPA_PLATFORM"] = "offscreen"
sys.path.insert(0, str(ROOT))
sys.path.insert(0, str(HERE))

import frozen_health_model as health_model  # noqa: E402
from PySide6 import QtCore, QtGui  # noqa: E402

import gremlin.windows_event_hook as _hooks  # noqa: E402

# No keyboard or mouse hook on this PC, whatever the modules start on import.
_hooks.enabled = False

from gremlin import binding_edit, health, shared_state  # noqa: E402
from gremlin.search_index import SearchRow  # noqa: E402

app = QtGui.QGuiApplication.instance() or QtGui.QGuiApplication([])

STICK = "61111111-2222-3333-4444-555555555555"
GONE = "71111111-2222-3333-4444-555555555555"
KEYS = "6f1d2b61-d5a0-11cf-bfc7-444553540000"

NF = "Change the target to a vJoy you have, remove the binding, or set up the vJoy in Tools › Drivers."
TWICE = "Change the target of one of the bindings, or remove the one you don't need."
NB = "Add an action to this input, or leave it if you don't need it."
NP = "Plug the device in. See Tools › Device Library & <more> for setups."


def row(**fields: object) -> dict:
    base: dict = {
        "source": "open",
        "source_name": "Elite",
        "source_path": "C:/p/Elite.xml",
        "device_guid": STICK,
        "device_name": "T.16000M",
        "mode": "Default",
        "input_type": 3,
        "input_id": 1,
        "input_label": "Button 1",
        "custom_name": "",
        "action_tag": "map-to-vjoy",
        "action_name": "Map to vJoy",
        "text": "vJoy 3 Button 1",
        "targets": ["vJoy 3 Button 1"],
        "target_keys": [["vjoy", 3, 3, 1]],
        "role": "reads-input",
        "binding_index": 0,
        "path": [],
        "kinds": ["action", "vjoy"],
        "notes": [],
        "inherited_from": "",
        "_findings": [],
    }
    base.update(fields)
    return base


def nf(why: str = "vJoy 3 isn't there.") -> list:
    return ["notFound", why, NF]


ROWS = [
    row(_findings=[nf()]),
    row(
        input_id=2,
        input_label="Button 2",
        custom_name="Gear",
        _findings=[
            nf("vJoy 3 Button 2 is gone."),
            ["usedTwice", "Also used by Button 5.", TWICE],
        ],
    ),
    row(input_id=3, input_label="Button 3"),
    row(
        input_id=4,
        input_label="Button 4",
        action_tag="",
        action_name="",
        text="",
        targets=[],
        target_keys=[],
        _findings=[["noBindings", "Nothing is bound.", NB]],
    ),
    row(
        input_id=5,
        input_label="Button 5",
        device_guid=GONE,
        device_name="HID Remapper 2DGG",
        _findings=[["notPlugged", "The device isn't plugged in.", NP], nf()],
    ),
    row(
        input_type=1,
        input_id=[63, False],
        input_label="Key A",
        device_guid=KEYS,
        device_name="Keyboard",
        action_tag="map-to-keyboard",
        action_name="Map to Keyboard",
        text="Key B",
        targets=["Key B"],
        target_keys=[["keyboard", 48, False]],
        _findings=[["usedTwice", "Also used by Key C.", TWICE]],
    ),
    row(
        input_id=9,
        input_label="Button 9",
        mode="Combat",
        binding_index=1,
        path=["a", "b"],
        inherited_from="Default",
        notes=["a note"],
        _findings=[nf()],
    ),
    row(
        input_id=9,
        input_label="Button 9",
        mode="Combat",
        binding_index=1,
        path=["a", "a"],
        _findings=[nf()],
    ),
    row(
        input_id=9,
        input_label="Button 9",
        mode="Combat",
        binding_index=0,
        path=[],
        target_keys=[["vjoy", 3, 9, 1]],
        _findings=[nf()],
    ),
    row(
        input_id=10,
        input_label="Button 10",
        mode="Combat",
        binding_index=1,
        path=["z"],
        target_keys=[["vjoy", 3, 2, 4]],
        _findings=[nf()],
    ),
    row(
        input_id=11,
        input_label="Button 11",
        mode="Combat",
        binding_index=1,
        path=["a"],
        target_keys=[["osc", "x"], ["vjoy", 5, 4, 2]],
        _findings=[nf()],
    ),
    # Other profiles.
    row(
        source="profile",
        source_name="DCS",
        source_path="C:/p/DCS.xml",
        input_id=1,
        _findings=[nf()],
    ),
    row(
        source="profile",
        source_name="DCS",
        source_path="C:/p/DCS.xml",
        device_guid=GONE,
        device_name="a Remapper",
        input_id=2,
        input_label="Button 2",
        _findings=[["notPlugged", "The device isn't plugged in.", NP]],
    ),
    row(
        source="profile",
        source_name="stra\u00dfe",
        source_path="C:/p/b.xml",
        input_id=1,
        _findings=[nf()],
    ),
    row(
        source="profile",
        source_name="STRASSE",
        source_path="C:/p/a.xml",
        input_id=1,
        _findings=[nf()],
    ),
    row(
        source="profile",
        source_name="\u00c4rger",
        source_path="C:/p/c.xml",
        input_id=1,
        _findings=[nf()],
    ),
    # The open profile's saved file stands for it (left out in All profiles).
    row(
        source="profile",
        source_name="Elite",
        source_path="C:/p/Elite.xml",
        input_id=1,
        _findings=[nf()],
    ),
    row(
        source="library",
        source_name="Warthog setup",
        source_path="pack.zip",
        device_guid=GONE,
        device_name="Warthog",
        input_id=7,
        input_label="Button 7",
        _findings=[["notPlugged", "The device isn't plugged in.", NP]],
    ),
]

SMALL = [ROWS[0], ROWS[1], ROWS[2], ROWS[3], ROWS[4]]


def fkey(r: dict) -> str:
    return "|".join(
        [
            r["source"],
            r["source_path"],
            r["device_guid"],
            r["mode"],
            r["input_label"],
            str(r["binding_index"]),
            "/".join(r["path"]),
        ]
    )


def to_search_row(data: dict) -> SearchRow:
    fields = {k: v for k, v in data.items() if not k.startswith("_")}
    return SearchRow(
        **{
            **fields,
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
    def __init__(self, rows: list[dict]) -> None:
        self.rows_data = rows
        self.rebuilt = 0

    def rebuild_open(self, profile: object) -> None:
        self.rebuilt += 1

    def rows(self) -> tuple:
        out = []
        for data in self.rows_data:
            made = to_search_row(data)
            FINDINGS[fkey(data)] = data.get("_findings", [])
            if data.get("_raise"):
                RAISING.add(fkey(data))
            out.append(made)
        return tuple(out)


FINDINGS: dict = {}
RAISING: set = set()


class Config:
    def __init__(self) -> None:
        self.counts_fail = False
        self.device_names: dict = {}
        self.refuse_on = -1  # refuse the n-th remove (0-based over every edit call)
        self.refuse_generic = False
        self.refuse_undo = ""
        self.refuse_undo_at = -1
        self.unsaved = True
        self.edits: list = []
        self.undo_calls = 0


CFG = Config()
CLIP: list = []
SIGNALS: list = []
UNFOLLOW: list = []


class FakeHealth:
    CHECKS = health.CHECKS
    LABELS = health.LABELS

    def findings(self, r: SearchRow) -> tuple:
        key = fkey(
            {
                "source": r.source,
                "source_path": r.source_path,
                "device_guid": r.device_guid,
                "mode": r.mode,
                "input_label": r.input_label,
                "binding_index": r.binding_index,
                "path": list(r.path),
            }
        )
        if key in RAISING:
            raise RuntimeError("no findings")
        return tuple(health.Finding(c, w, f) for c, w, f in FINDINGS.get(key, []))

    def counts(self, rows: list) -> dict:
        if CFG.counts_fail:
            raise RuntimeError("no counts")
        total = dict.fromkeys(health.CHECKS, 0)
        for r in rows:
            for found in self.findings(r):
                total[found.check] += 1
        return total

    def on_changed(self, callback: object) -> None:
        pass

    def remove_listener(self, callback: object) -> None:
        UNFOLLOW.append(1)

    def watch_devices(self) -> None:
        pass


class Record:
    def __init__(self, name: str) -> None:
        self.name = name
        self.done = False


class Profile:
    def has_unsaved_changes(self) -> bool:
        return CFG.unsaved


def fake_describe(r: object) -> str:
    return f"{r.action_tag}/{r.input_label}/{r.mode}"  # type: ignore[attr-defined]


def fake_remove(r: object) -> Record:
    nth = len([c for c in CFG.edits if c[0] != "undo"])
    if nth == CFG.refuse_on:
        if CFG.refuse_generic:
            raise RuntimeError("boom")
        raise binding_edit.EditError(f"{r.input_label} is no longer in the profile.")  # type: ignore[attr-defined]
    CFG.edits.append(["remove", r.input_label, r.binding_index, list(r.path)])  # type: ignore[attr-defined]
    return Record(f"remove {r.input_label}")  # type: ignore[attr-defined]


def fake_change(r: object, vjoy: int, kind: str, control: int) -> Record:
    CFG.edits.append(["change", r.input_label, vjoy, kind, control])  # type: ignore[attr-defined]
    return Record(f"change {r.input_label}")  # type: ignore[attr-defined]


def fake_undo(record: Record) -> None:
    attempt = CFG.undo_calls
    CFG.undo_calls += 1
    if attempt == CFG.refuse_undo_at or (CFG.refuse_undo and CFG.refuse_undo_at < 0):
        if CFG.refuse_undo == "generic":
            raise RuntimeError("boom")
        raise binding_edit.EditError(CFG.refuse_undo)
    record.done = True
    CFG.edits.append(["undo", record.name])


def fake_device_name(guid: str) -> str:
    return CFG.device_names.get(str(guid), "")


binding_edit.describe = fake_describe
binding_edit.remove_binding = fake_remove
binding_edit.change_vjoy_target = fake_change
binding_edit.undo = fake_undo
binding_edit.device_name = fake_device_name
health_model._watching = True
health_model._set_clipboard = CLIP.append
PROFILE = Profile()
shared_state.current_profile = PROFILE


def jsonable(value: object) -> object:
    return json.loads(json.dumps(value))


def snapshot(model: health_model.HealthModel) -> dict:
    return jsonable(
        {
            "rows": [
                {k: v for k, v in item.items() if not k.startswith("_")}
                for item in model._rows
            ],
            "lookIn": model.lookIn,
            "checks": model.checks,
            "problemCount": model.problemCount,
            "profileCount": model.profileCount,
            "statusText": model.statusText,
            "selectedRows": model.selectedRows,
            "selectedCount": model.selectedCount,
            "canUndo": model.canUndo,
            "clip": list(CLIP),
            "edits": list(CFG.edits),
            "rebuilt": INDEX.rebuilt,
            "undoDepth": len(model._undo),
            "unfollow": len(UNFOLLOW),
        }
    )


INDEX: Index


def run_op(model: health_model.HealthModel, op: dict) -> object:
    global PROFILE
    name = op["op"]
    arg = op.get("arg")
    row_ = op.get("row", -1)
    if name == "look_in":
        model.lookIn = arg
    elif name == "set_check":
        model.setCheck(op["name"], arg)
    elif name == "toggle_fold":
        model.toggleFold(row_)
    elif name == "select":
        model.select(row_, op.get("ctrl", False), op.get("shift", False))
    elif name == "clear_selection":
        model.clearSelection()
    elif name == "get":
        return jsonable(model.get(row_))
    elif name == "why":
        return jsonable(model.why(row_))
    elif name == "copy_text":
        return model.copyText()
    elif name == "open_message":
        return model.openMessage(row_)
    elif name == "fixes":
        return jsonable(model.fixes())
    elif name == "remove_question":
        return model.removeQuestion()
    elif name == "remove_selected":
        return model.removeSelected()
    elif name == "change_target_start":
        return jsonable(model.changeTargetStart())
    elif name == "change_target":
        return model.changeTarget(op["vjoy"], op["kind"], op["control"])
    elif name == "undo":
        return model.undo()
    elif name == "health_changed":
        model._on_health_changed()
    elif name == "close":
        model.close()
    elif name == "new_profile":
        PROFILE = Profile()
        shared_state.current_profile = PROFILE
    elif name == "config":
        if "rows" in op:
            INDEX.rows_data = op["rows"]
        for key in (
            "counts_fail",
            "device_names",
            "refuse_on",
            "refuse_generic",
            "refuse_undo",
            "refuse_undo_at",
            "unsaved",
        ):
            if key in op:
                setattr(CFG, key, op[key])
    else:
        raise ValueError(name)
    return None


def run_scenario(spec: dict) -> dict:
    global INDEX
    CLIP.clear()
    UNFOLLOW.clear()
    SIGNALS.clear()
    FINDINGS.clear()
    RAISING.clear()
    CFG.__init__()
    for key, value in spec.get("config", {}).items():
        setattr(CFG, key, value)
    INDEX = Index(spec.get("rows", ROWS))
    model = health_model.HealthModel(index=INDEX, health=FakeHealth())
    for sig, tag in (
        (model.lookInChanged, "LookIn"),
        (model.checksChanged, "Checks"),
        (model.resultsChanged, "Results"),
        (model.selectionChanged, "Selection"),
        (model.undoChanged, "Undo"),
        (model.modelReset, "Reset"),
    ):
        sig.connect(lambda *_a, tag=tag: SIGNALS.append([tag]))
    model.editRefused.connect(lambda t, w: SIGNALS.append(["Refused", t, w]))
    model.dataChanged.connect(lambda *_a: SIGNALS.append(["SelectedData"]))
    out: dict = {
        "name": spec["name"],
        "rows": spec.get("rows", ROWS),
        "config": spec.get("config", {}),
        "initial": snapshot(model),
        "steps": [],
    }
    for op in spec["ops"]:
        SIGNALS.clear()
        ret = run_op(model, op)
        step = {
            "op": op,
            "ret": ret,
            "signals": list(SIGNALS),
            "after": snapshot(model),
        }
        out["steps"].append(step)
    model.close()
    model.deleteLater()
    return out


def sel(row_: int, ctrl: bool = False, shift: bool = False) -> dict:
    return {"op": "select", "row": row_, "ctrl": ctrl, "shift": shift}


def all_rows(count: int) -> list[dict]:
    ops: list[dict] = []
    for i in range(count):
        ops += [
            {"op": "get", "row": i},
            {"op": "why", "row": i},
            {"op": "open_message", "row": i},
        ]
    return ops


SCENARIOS: list[dict] = [
    {
        "name": "this profile, every row",
        "ops": [
            *all_rows(12),
            {"op": "get", "row": -1},
            {"op": "why", "row": 99},
            {"op": "fixes"},
            {"op": "copy_text"},
            {"op": "remove_question"},
        ],
    },
    {
        "name": "look in all profiles: scope, sort, titles",
        "ops": [
            {"op": "look_in", "arg": "all"},
            {"op": "look_in", "arg": "all"},
            {"op": "look_in", "arg": "nonsense"},
            *all_rows(24),
            {"op": "look_in", "arg": "this"},
        ],
    },
    {
        "name": "checks and counts",
        "ops": [
            {"op": "set_check", "name": "notFound", "arg": False},
            {"op": "set_check", "name": "notFound", "arg": False},
            {"op": "set_check", "name": "usedTwice", "arg": False},
            {"op": "set_check", "name": "nonsense", "arg": False},
            {"op": "set_check", "name": "noBindings", "arg": False},
            {"op": "set_check", "name": "notPlugged", "arg": False},
            {"op": "set_check", "name": "notFound", "arg": True},
            {"op": "look_in", "arg": "all"},
            {"op": "set_check", "name": "notPlugged", "arg": True},
            {"op": "config", "counts_fail": True},
            {"op": "set_check", "name": "usedTwice", "arg": True},
            {"op": "config", "counts_fail": False},
            {"op": "health_changed"},
        ],
    },
    {
        "name": "folding",
        "config": {},
        "ops": [
            {"op": "look_in", "arg": "all"},
            {"op": "toggle_fold", "row": 0},
            {"op": "toggle_fold", "row": 1},
            {"op": "toggle_fold", "row": 99},
            {"op": "toggle_fold", "row": 0},
            {"op": "toggle_fold", "row": 2},
            {"op": "toggle_fold", "row": 3},
            {"op": "select", "row": 4},
            {"op": "toggle_fold", "row": 2},
            {"op": "toggle_fold", "row": 2},
            {"op": "set_check", "name": "notFound", "arg": False},
        ],
    },
    {
        "name": "picking lines",
        "ops": [
            sel(0),
            sel(2),
            sel(3),
            sel(3, ctrl=True),
            sel(3, ctrl=True),
            sel(4, ctrl=True),
            sel(6, shift=True),
            sel(2, shift=True),
            sel(9, ctrl=True, shift=True),
            sel(1, ctrl=True, shift=True),
            sel(2, shift=True),
            sel(1),
            sel(5, shift=True),
            sel(99),
            {"op": "copy_text"},
            {"op": "clear_selection"},
            {"op": "copy_text"},
            sel(3),
            {"op": "toggle_fold", "row": 1},
            {"op": "set_check", "name": "usedTwice", "arg": False},
            {"op": "look_in", "arg": "all"},
            {"op": "clear_selection"},
        ],
    },
    {
        "name": "picking after the rows change",
        "ops": [
            sel(2),
            sel(3, ctrl=True),
            {"op": "config", "rows": SMALL[:3]},
            {"op": "health_changed"},
            {"op": "config", "rows": [{**ROWS[0], "_findings": []}, ROWS[1]]},
            {"op": "health_changed"},
            {"op": "fixes"},
            {"op": "config", "rows": []},
            {"op": "health_changed"},
            sel(0),
            {"op": "clear_selection"},
            {"op": "get", "row": 0},
        ],
    },
    {
        "name": "fixes offered and the question",
        "config": {"device_names": {GONE: "HID Remapper 2DGG"}},
        "ops": [
            {"op": "fixes"},
            sel(1),
            {"op": "fixes"},
            {"op": "remove_question"},
            {"op": "change_target_start"},
            sel(2),
            {"op": "change_target_start"},
            sel(3),
            {"op": "fixes"},
            {"op": "remove_question"},
            sel(4),
            {"op": "fixes"},
            {"op": "open_message", "row": 4},
            {"op": "open_message", "row": 5},
            {"op": "open_message", "row": 99},
            sel(2),
            sel(3, ctrl=True),
            {"op": "fixes"},
            {"op": "remove_question"},
            {"op": "change_target_start"},
            {"op": "look_in", "arg": "all"},
            sel(1),
            sel(2, ctrl=True),
            {"op": "fixes"},
            {"op": "remove_question"},
            {"op": "remove_selected"},
            {"op": "change_target", "vjoy": 1, "kind": "button", "control": 2},
        ],
    },
    {
        "name": "change target and its start for each kind",
        "ops": [
            sel(2),
            {"op": "change_target_start"},
            sel(10),
            {"op": "change_target_start"},
            sel(11),
            {"op": "change_target_start"},
            sel(12),
            {"op": "change_target_start"},
            {"op": "change_target", "vjoy": 0, "kind": "button", "control": 2},
            {"op": "change_target", "vjoy": -1, "kind": "button", "control": 2},
            {"op": "change_target", "vjoy": 2, "kind": "axis", "control": 4},
            {"op": "undo"},
            {"op": "undo"},
        ],
    },
    {
        "name": "remove several lines, one Undo",
        "ops": [
            sel(2),
            sel(3, ctrl=True),
            sel(4, ctrl=True),
            sel(8, ctrl=True),
            sel(9, ctrl=True),
            sel(10, ctrl=True),
            sel(11, ctrl=True),
            {"op": "fixes"},
            {"op": "remove_question"},
            {"op": "remove_selected"},
            {"op": "fixes"},
            {"op": "undo"},
            {"op": "undo"},
        ],
    },
    {
        "name": "remove refused half way",
        "config": {"refuse_on": 2},
        "ops": [
            sel(2),
            sel(3, ctrl=True),
            sel(4, ctrl=True),
            sel(5, ctrl=True),
            {"op": "remove_selected"},
            {"op": "undo"},
            {"op": "undo"},
        ],
    },
    {
        "name": "remove refused first, and without a reason",
        "config": {"refuse_on": 0},
        "ops": [
            sel(2),
            {"op": "remove_selected"},
            {"op": "config", "refuse_generic": True},
            sel(3),
            {"op": "remove_selected"},
            {"op": "config", "refuse_on": 1, "refuse_generic": True},
            sel(3),
            sel(4, ctrl=True),
            {"op": "remove_selected"},
            {"op": "undo"},
        ],
    },
    {
        "name": "undo refused, then allowed",
        "config": {"refuse_undo": "Stop the profile first."},
        "ops": [
            sel(2),
            sel(3, ctrl=True),
            {"op": "remove_selected"},
            {"op": "undo"},
            {"op": "undo"},
            {"op": "config", "refuse_undo": "generic"},
            {"op": "undo"},
            {"op": "config", "refuse_undo": ""},
            {"op": "undo"},
            {"op": "undo"},
        ],
    },
    {
        "name": "undo refused after one line was put back",
        "config": {"refuse_undo_at": 1, "refuse_undo": "No more."},
        "ops": [
            sel(2),
            sel(3, ctrl=True),
            sel(4, ctrl=True),
            {"op": "remove_selected"},
            {"op": "undo"},
            {"op": "config", "refuse_undo_at": -1, "refuse_undo": ""},
            {"op": "undo"},
            {"op": "undo"},
        ],
    },
    {
        "name": "undo ends when the profile is saved or another opens",
        "ops": [
            sel(2),
            {"op": "remove_selected"},
            {"op": "config", "unsaved": False},
            {"op": "undo"},
            {"op": "undo"},
            {"op": "config", "unsaved": True},
            sel(3),
            {"op": "remove_selected"},
            {"op": "new_profile"},
            {"op": "undo"},
            sel(3),
            {"op": "change_target", "vjoy": 1, "kind": "button", "control": 1},
            {"op": "new_profile"},
            sel(3),
            {"op": "change_target", "vjoy": 1, "kind": "button", "control": 1},
            {"op": "undo"},
        ],
    },
    {
        "name": "closed",
        "ops": [
            {"op": "health_changed"},
            {"op": "close"},
            {"op": "close"},
            {"op": "health_changed"},
            {"op": "look_in", "arg": "all"},
        ],
    },
    {
        "name": "findings that can't be read and no rows",
        "rows": [
            {**ROWS[0], "_raise": True},
            ROWS[1],
        ],
        "ops": [
            {"op": "look_in", "arg": "all"},
            {"op": "look_in", "arg": "this"},
            {"op": "config", "rows": []},
            {"op": "health_changed"},
            {"op": "config", "rows": ROWS},
            {"op": "health_changed"},
        ],
    },
    {
        "name": "only sources a profile row",
        "rows": [r for r in ROWS if r["source"] != "open"],
        "ops": [
            {"op": "look_in", "arg": "all"},
            {"op": "toggle_fold", "row": 0},
            {"op": "look_in", "arg": "this"},
        ],
    },
]


def main() -> None:
    out = {
        "checks": list(health.CHECKS),
        "labels": dict(health.LABELS),
        "fix_links": health_model.FIX_LINKS,
        "role_names": list(health_model.ROLE_NAMES),
        "scenarios": [run_scenario(s) for s in SCENARIOS],
    }
    text = json.dumps(out, ensure_ascii=False, sort_keys=True, separators=(",", ":"))
    (HERE / "expected.json").write_text(text + "\n", encoding="utf-8")
    steps = sum(len(s["steps"]) for s in out["scenarios"])
    print(f"wrote {len(out['scenarios'])} scenarios, {steps} steps")
    # Qt keeps a reference; make sure the app ends cleanly.
    QtCore.QCoreApplication.processEvents()


main()
