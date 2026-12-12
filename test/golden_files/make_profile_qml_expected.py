# -*- coding: utf-8; -*-
# SPDX-License-Identifier: GPL-3.0-only

"""Builds test/golden_files/profile_qml_expected.json: what today's Python QML
models of `Gremlin.Profile` (`gremlin/ui/profile.py`) answer and send, step by
step, over the golden profiles in test/golden_files/profile/. The Rust rules
(native/crates/ui/src/profile_qml/) replay the same steps over the Rust profile
model and must answer and send the same (`profile_qml::tests`).

Each step records, in order, the global signals sent (`signal.<name>(args)`),
the model's own signals, row events, and the calls Python makes to the running
mode stack (`ModeManager.rename_mode` / `drop_mode`) and the main window follow.

Update the file ONLY when the behaviour changes on purpose (spec change):

    poetry run python test/golden_files/make_profile_qml_expected.py

Run it with a temporary USERPROFILE (set here); it never loads real vJoy.
"""

from __future__ import annotations

import importlib.util
import json
import os
import sys
import tempfile
import uuid
from pathlib import Path
from typing import Any

ROOT = Path(__file__).resolve().parents[2]
os.environ["USERPROFILE"] = tempfile.mkdtemp(prefix="profile_qml_")
sys.path.insert(0, str(ROOT))
os.chdir(ROOT)
_spec = importlib.util.spec_from_file_location("fh", ROOT / "test" / "fake_hardware.py")
assert _spec is not None and _spec.loader is not None
_fh = importlib.util.module_from_spec(_spec)
_spec.loader.exec_module(_fh)
_fh.install(vjoy_ids=(1,))
# isort: split
import gremlin.windows_event_hook  # noqa: E402

# No keyboard or mouse hook, ever (as test/conftest.py).
gremlin.windows_event_hook.enabled = False
# isort: split
import shiboken6  # noqa: E402

import joystick_gremlin  # noqa: E402, F401

# isort: split
from gremlin import (  # noqa: E402
    event_handler,
    mode_delete,
    mode_manager,
    plugin_manager,
    shared_state,
)
from gremlin.modules import output  # noqa: E402
from gremlin.profile import Profile, options_macro_delay  # noqa: E402
from gremlin.signal import signal  # noqa: E402
from gremlin.types import InputType  # noqa: E402
from gremlin.ui import profile as ui  # noqa: E402

plugin_manager.PluginManager()

OUT = ROOT / "test" / "golden_files" / "profile_qml_expected.json"
G = ROOT / "test" / "golden_files" / "profile"
STICK = uuid.UUID("11111111-1111-4111-8111-111111111111")

_n = [0]


def fake_uuid4() -> uuid.UUID:
    _n[0] += 1
    return uuid.UUID(f"00000000-0000-4000-8000-{_n[0]:012d}")


uuid.uuid4 = fake_uuid4

LOG: list[str] = []


def _args(args: tuple[Any, ...]) -> str:
    return json.dumps(list(args), separators=(",", ":"), ensure_ascii=False)


for _name in (
    "reloadCurrentInputItem",
    "inputItemChanged",
    "modesChanged",
    "modeRenamed",
    "modeDeleted",
    "profileChanged",
    "showNotification",
    "configChanged",
    "actionsChanged",
):

    def _rec(*args: Any, _n: str = _name) -> None:  # noqa: ANN401
        LOG.append(f"notice:{_n}" + (_args(args) if args else ""))

    getattr(signal, _name).connect(_rec)


class _RunningModes:
    """The running mode stack's calls (`ModeManager().rename_mode` / `drop_mode`)."""

    def rename_mode(self, old: str, new: str) -> None:
        LOG.append(f"running_rename:{old}>{new}")

    def drop_mode(self, name: str) -> None:
        LOG.append(f"running_drop:{name}")


mode_manager.ModeManager = _RunningModes  # type: ignore[misc, assignment]


def _follow(old: str, new: str) -> None:
    LOG.append(f"follow:{old}>{new}")


ui._follow_editor = _follow  # type: ignore[assignment]
mode_delete.set_follow_hook(_follow)


class _Listener:
    gremlin_active = False


event_handler.EventListener.instance = _Listener()  # type: ignore[assignment]
VJOY = {1: [1, 2, 3], 2: [1, 2], 3: [4]}
output.vjoy_axes = lambda: dict(VJOY)  # type: ignore[assignment]


def load(name: str) -> Profile:
    _n[0] = 0
    p = Profile()
    shared_state.current_profile = p
    p.from_xml(G / name)
    return p


def watch(model: Any, *names: str) -> None:  # noqa: ANN401
    for n in names:
        getattr(model, n).connect(lambda *a, _n=n: LOG.append(f"signal:{_n}"))


def watch_rows(model: Any) -> None:  # noqa: ANN401
    model.modelReset.connect(lambda: LOG.append("reset"))
    model.rowsRemoved.connect(lambda _p, a, b: LOG.append(f"rowsRemoved:{a},{b}"))
    model.rowsMoved.connect(lambda _p, s, _e, _d, d: LOG.append(f"rowsMoved:{s},{d}"))


def take() -> list[str]:
    out = list(LOG)
    LOG.clear()
    return out


def rows(model: Any, roles: list[str]) -> list[list[Any]]:  # noqa: ANN401
    names = {bytes(v.data()).decode(): k for k, v in model.roleNames().items()}
    out = []
    for r in range(model.rowCount()):
        idx = model.index(r, 0)
        out.append([model.data(idx, names[role]) for role in roles])
    return out


result: dict[str, Any] = {"options_delay": options_macro_delay(), "vjoy": VJOY}

# ---- modes ------------------------------------------------------------------
p = load("actions_all.xml")
modes = ui.ModeListModel()
watch_rows(modes)
hier = ui.ModeHierarchyModel()
watch(hier, "modesChanged")
MR = ["name", "parentName", "depth"]
steps: list[dict[str, Any]] = []


def mstep(call: str, value: Any) -> None:  # noqa: ANN401
    steps.append(
        {
            "call": call,
            "answer": value,
            "log": take(),
            "rows": rows(modes, MR),
            "can_undo": hier.canUndoDelete,
            "undo_name": hier.undoDeleteName,
        }
    )


mstep("start", None)
mstep("nameTaken|default|", hier.nameTaken("default", ""))
mstep("nameTaken|  COMBAT |Combat", hier.nameTaken("  COMBAT ", "Combat"))
mstep("nameTaken|   |", hier.nameTaken("   ", ""))
mstep("nameTaken|Zulu|", hier.nameTaken("Zulu", ""))
mstep("newMode|  zulu   Mode ", hier.newMode("  zulu   Mode "))
mstep("newMode|DEFAULT", hier.newMode("DEFAULT"))
mstep("renameMode|Combat|Fight", hier.renameMode("Combat", "Fight"))
mstep("renameMode|Fight|Fight", hier.renameMode("Fight", " Fight "))
mstep("renameMode|Fight|default", hier.renameMode("Fight", "default"))
mstep("bindingCount|Default", hier.bindingCount("Default"))
mstep("bindingCount|Nope", hier.bindingCount("Nope"))
mstep("validParents|Fight", hier.validParents("Fight"))
mstep("setParent|zulu Mode|Landing", hier.setParent("zulu Mode", "Landing"))
mstep("setParent|zulu Mode|Landing", hier.setParent("zulu Mode", "Landing"))
mstep("setParent|Landing|", hier.setParent("Landing", ""))
mstep("deleteMode|Fight", hier.deleteMode("Fight"))
mstep("renameMode|Default|Base", hier.renameMode("Default", "Base"))
mstep("undoDelete", hier.undoDelete())
mstep("deleteMode|Landing", hier.deleteMode("Landing"))
mstep("newMode|Landing", hier.newMode("Landing"))
mstep("undoDelete", hier.undoDelete())
mstep("undoDelete", hier.undoDelete())
signal.profileChanged.emit()
mstep("profileChanged", None)
result["modes"] = {"steps": steps, "xml": p._xml_text()}
# Gone now (no event loop runs deleteLater), so they stop following the signals.
shiboken6.delete(modes)
shiboken6.delete(hier)

# ---- settings ---------------------------------------------------------------
p = load("actions_all.xml")
startup = ui.StartupModeModel()
watch_rows(startup)
watch(startup, "selectionChanged")
settings = ui.ProfileSettingsModel()
watch(settings, "settingsChanged")
vmodes = ui.VJoyInputOrOutputModel()
watch_rows(vmodes)
outs = ui.OutputVJoyListModel()
watch_rows(outs)
steps = []


def initial() -> list[list[Any]]:
    out = []
    for r in range(outs.rowCount()):
        vid = outs.data(outs.index(r, 0), 0x0100 + 1)
        sub = outs.data(outs.index(r, 0), 0x0100 + 2)
        out.append([vid, rows(sub, ["label", "value"])])
    return out


def sstep(call: str, value: Any) -> None:  # noqa: ANN401
    steps.append(
        {
            "call": call,
            "answer": value,
            "log": take(),
            "startup_rows": rows(startup, ["label", "value"]),
            "startup_index": startup.currentSelectionIndex,
            "delay": settings.macroDefaultDelay,
            "from_options": settings.macroDelayFromOptions,
            "vjoy_rows": rows(vmodes, ["vid", "isInput"]),
            "outputs": initial(),
        }
    )


def set_role(model: Any, row: int, role: str, value: Any) -> bool:  # noqa: ANN401
    names = {bytes(v.data()).decode(): k for k, v in model.roleNames().items()}
    return bool(model.setData(model.index(row, 0), value, names[role]))


sstep("start", None)
startup.currentSelectionIndex = 2
sstep("startup=2", None)
startup.currentSelectionIndex = 2
sstep("startup=2", None)
startup.currentSelectionIndex = 0
sstep("startup=0", None)
settings.macroDefaultDelay = 0.25
sstep("delay=0.25", None)
settings.macroDefaultDelay = 0.25
sstep("delay=0.25", None)
settings.macroDefaultDelay = -1.0
sstep("delay=-1", None)
settings.macroDelayFromOptions = True
sstep("from_options=true", None)
settings.macroDelayFromOptions = True
sstep("from_options=true", None)
settings.macroDelayFromOptions = False
sstep("from_options=false", None)
sstep("vjoy[1].isInput=true", set_role(vmodes, 1, "isInput", True))
_Listener.gremlin_active = True
sstep("vjoy[0].isInput=false", set_role(vmodes, 0, "isInput", False))
_Listener.gremlin_active = False
sub0 = outs.data(outs.index(0, 0), 0x0100 + 2)
sstep("initial[0][1]=0.5", set_role(sub0, 1, "value", 0.5))
sub0 = outs.data(outs.index(0, 0), 0x0100 + 2)
sstep("initial[0][0]=-2", set_role(sub0, 0, "value", -2.0))
# Switched on again, vJoy 1 keeps its first place in the saved list (Python's dict).
sstep("vjoy[0].isInput=true", set_role(vmodes, 0, "isInput", True))
p.modes.add_mode("Alpha")
signal.modesChanged.emit()
sstep("modesChanged", None)
signal.configChanged.emit()
sstep("configChanged", None)
result["settings"] = {"steps": steps, "xml": p._xml_text()}

# ---- label/value lists ------------------------------------------------------
sel = ui.LabelValueSelectionModel(
    ["One", "Two", "Three"], ["1", "2", "3"], bootstrap=["a", "b"], icons=["i"]
)
watch(sel, "selectionChanged")
lsteps: list[dict[str, Any]] = []


def lstep(call: str) -> None:
    lsteps.append(
        {
            "call": call,
            "log": take(),
            "rows": rows(sel, ["label", "value", "bootstrap", "imageIcon"]),
            "value": sel.currentValue,
            "index": sel.currentSelectionIndex,
        }
    )


lstep("start")
sel.currentValue = "3"
lstep("value=3")
sel.currentValue = "3"
lstep("value=3")
sel.currentValue = "9"
lstep("value=9")
parent = ui.QtCore.QObject()
same = ui.reuse_or_replace_selection_model(
    sel, ["One", "Two", "Three"], ["1", "2", "3"], parent, bootstrap=["a", "b"]
)
new = ui.reuse_or_replace_selection_model(
    sel, ["Three", "Four"], ["3", "4"], parent, bootstrap=[]
)
gone = ui.reuse_or_replace_selection_model(None, ["X"], ["x"], parent)
result["selection"] = {
    "steps": lsteps,
    "reuse_same": same is sel,
    "replaced": [new._labels, new._values, new._bootstrap, new._current_index],
    "fresh": [gone._labels, gone._values, gone._bootstrap, gone._current_index],
}

# ---- bindings and virtual buttons -------------------------------------------
p = load("actions_all.xml")
item = p.get_input_item(STICK, InputType.JoystickButton, 9, "Default", True)
item.add_item_binding()
item.add_item_binding()
item.add_item_binding()
model = ui.InputItemModel(item, 7)
watch_rows(model)
bsteps: list[dict[str, Any]] = []


def roots() -> list[str]:
    return [str(b.root_action.id) for b in item.action_sequences]


def bstep(call: str, value: Any = None) -> None:  # noqa: ANN401
    bsteps.append({"call": call, "answer": value, "log": take(), "roots": roots()})


r = roots()
bstep("start", model.rowCount())
model.dropAction(r[2], r[0], "before")
bstep(f"drop|{r[2]}|{r[0]}|before")
r = roots()
model.dropAction(r[0], r[2], "after")
bstep(f"drop|{r[0]}|{r[2]}|after")
r = roots()
model.dropAction(r[0], r[1], "before")
bstep(f"drop|{r[0]}|{r[1]}|before")
model.dropAction(r[1], "nonsense", "after")
bstep(f"drop|{r[1]}|nonsense|after")
model.dropAction(r[1].upper().replace("-", ""), "{" + r[0] + "}", "before")
bstep(f"drop|{r[1].upper().replace('-', '')}|{{{r[0]}}}|before")
r = roots()
binding_model = model.data(model.index(1, 0))
model.deleteActionSequnce(binding_model)
bstep(f"delete|{r[1]}")

axis = p.get_input_item(STICK, InputType.JoystickAxis, 1, "Default")
abm = ui.InputItemBindingModel(axis.action_sequences[0])
watch(abm, "behaviorChanged", "rootActionChanged", "virtualButtonChanged")
bstep("axis.inputType", abm.inputType)
bstep("axis.behavior", abm.behavior)
bstep("axis.actionCount", abm.actionCount())
abm.behavior = "axis"
bstep("axis.behavior=axis")
abm.behavior = "button"
bstep("axis.behavior=button", abm.actionCount())
vb = abm.virtualButton
watch(vb, "lowerLimitChanged", "upperLimitChanged", "directionChanged")
bstep("vb.read", [vb.lowerLimit, vb.upperLimit, vb.direction])
vb.lowerLimit = 0.25
bstep("vb.lower=0.25", vb.lowerLimit)
vb.lowerLimit = 0.25
bstep("vb.lower=0.25", vb.lowerLimit)
vb.upperLimit = 2.0
bstep("vb.upper=2", vb.upperLimit)
vb.direction = "Below"
bstep("vb.direction=Below", vb.direction)
vb.direction = "below"
bstep("vb.direction=below", vb.direction)

hat = p.get_input_item(STICK, InputType.JoystickHat, 1, "Default")
hbm = ui.InputItemBindingModel(hat.action_sequences[0])
bstep("hat.behavior", hbm.behavior)
hbm.behavior = "button"
take()
hv = hbm.virtualButton
watch(hv, "hatDirectionChanged")
hv.hatNorth = True
bstep("hat.north=true", [hv.hatNorth, hv.hatEast])
hv.hatEast = True
bstep("hat.east=true", [hv.hatNorth, hv.hatEast])
hv.hatNorth = True
bstep("hat.north=true", [hv.hatNorth, hv.hatEast])
hv.hatNorth = False
bstep("hat.north=false", [hv.hatNorth, hv.hatEast])

hd = ui.HatDirectionModel([])
watch(hd, "directionsChanged")
hd.hatSouthWest = True
bstep("hd.southwest=true", [hd.hatSouthWest, [d.name for d in hd.directions]])
hd.hatSouthWest = True
bstep("hd.southwest=true", [hd.hatSouthWest, [d.name for d in hd.directions]])
result["bindings"] = {"steps": bsteps, "xml": p._xml_text()}

# ---- a pane's copy (draft) ----------------------------------------------------
p = load("actions_all.xml")
item = p.get_input_item(STICK, InputType.JoystickButton, 9, "Default", True)
item.add_item_binding()
item.add_item_binding()
item.add_item_binding()
draft = p.library.draft(item)
pane = ui.InputItemModel(draft.item, 0)
watch_rows(pane)
dsteps: list[dict[str, Any]] = []


def droots() -> list[str]:
    return [str(b.root_action.id) for b in draft.item.action_sequences]


def dstep(call: str, value: Any = None) -> None:  # noqa: ANN401
    dsteps.append({"call": call, "answer": value, "log": take(), "roots": droots()})


r = droots()
dstep("start", pane.rowCount())
pane.dropAction(r[2], r[0], "before")
dstep(f"drop|{r[2]}|{r[0]}|before")
r = droots()
pane.dropAction(r[0], r[2], "after")
dstep(f"drop|{r[0]}|{r[2]}|after")
axis = p.get_input_item(STICK, InputType.JoystickAxis, 1, "Default")
adraft = p.library.draft(axis)
abm = ui.InputItemBindingModel(adraft.item.action_sequences[0])
abm.behavior = "button"
take()
avb = abm.virtualButton
watch(avb, "lowerLimitChanged", "upperLimitChanged", "directionChanged")
avb.lowerLimit = 0.5
dstep("axis.lower=0.5", avb.lowerLimit)
avb.direction = "above"
dstep("axis.direction=above", avb.direction)
hat = p.get_input_item(STICK, InputType.JoystickHat, 1, "Default")
hdraft = p.library.draft(hat)
hbm = ui.InputItemBindingModel(hdraft.item.action_sequences[0])
hbm.behavior = "button"
take()
hvb = hbm.virtualButton
watch(hvb, "hatDirectionChanged")
hvb.hatWest = True
dstep("hat.west=true", hvb.hatWest)
p.library.commit(draft, item)
p.library.commit(adraft, axis)
p.library.commit(hdraft, hat)
dstep("commit")
result["drafts"] = {"steps": dsteps, "xml": p._xml_text()}

OUT.write_text(
    json.dumps(result, indent=1, ensure_ascii=False) + "\n", encoding="utf-8"
)
print(f"wrote {OUT}")
sys.stdout.flush()
# The program's own threads (the event listener) would keep the process alive.
os._exit(0)
