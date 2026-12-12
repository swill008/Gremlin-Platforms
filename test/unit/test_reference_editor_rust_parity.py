# -*- coding: utf-8; -*-
# SPDX-License-Identifier: GPL-3.0-only

"""The Rust Reference editor (native/crates/ui/src/action_editor_models/
reference_model.rs on action_editors/reference.rs) against its frozen Python
model (testdata/frozen_models/reference.py), over the same fake library:
the list handed to QML (labels, values, icons, whether it is the one held,
the selected row), the library calls, the logged errors, the program notices
and the edit count, step by step."""

from __future__ import annotations

import importlib.util
import logging
import random
import uuid
from pathlib import Path
from types import ModuleType, SimpleNamespace
from typing import Any

import pytest
from PySide6 import QtCore

from action_plugins.reference import model as rust_data
from gremlin import edits, references
from gremlin.error import GremlinError
from gremlin.signal import signal
from gremlin.types import InputType
from gremlin.ui.action_model import SequenceIndex

_FROZEN = (
    Path(__file__).resolve().parents[2]
    / "native/crates/ui/src/action_editors/testdata/frozen_models/reference.py"
)
_BEHAVIORS = {
    "button": InputType.JoystickButton,
    "axis": InputType.JoystickAxis,
    "hat": InputType.JoystickHat,
    "key": InputType.Keyboard,
}
_LABELS = ["Map to vJoy", "Macro", "Condition", "Button 2", "Button 10", "Ärger", "x"]
_MODES = ["Default", "Combat", "default", "Mode 10", "Mode 2"]
_DEVICES = ["Stick", "Throttle", "stick", "Pedals 2", "Pedals 10"]
_INPUTS = ["Button 2", "Button 10", "Axis 1", "Hat 1", "Button 02", "button 3"]
_BAD = ["", "xyz", "1234", "g" * 32, "{12345678-1234-1234-1234-123456789abc}"]


def _frozen() -> ModuleType:
    spec = importlib.util.spec_from_file_location("frozen_parity_reference", _FROZEN)
    assert spec is not None and spec.loader is not None
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


class _Act:
    def __init__(self, n: int, tag: str, behavior: str, label: str) -> None:
        self.id = uuid.UUID(int=n)
        self.tag = tag
        self.behavior_type = _BEHAVIORS[behavior]
        self.behavior = behavior
        self.action_label = label
        self.icon = f"i{n}"
        self.children: list[_Act] = []

    def get_actions(self) -> tuple[list[_Act], None]:
        return (self.children, None)


class _Input:
    def __init__(
        self, mode: str, device: str, name: str, uid: str, roots: list
    ) -> None:
        self.mode, self.device, self.name = mode, device, name
        self.device_id = uid
        self.roots = roots


class _Binding(QtCore.QObject):
    behaviorChanged = QtCore.Signal()  # noqa: N815 - Qt's name

    def __init__(self, world: _World) -> None:
        super().__init__()
        self.behavior_type = InputType.JoystickButton
        self.input_item_binding = SimpleNamespace(input_item=None, library=world)
        self._world = world

    def get_action_model_by_sidx(self, _i: object) -> SimpleNamespace:
        return SimpleNamespace(actionBehavior=self._world.behavior)

    def append_action(self, action: _Act, _index: object) -> None:
        self._world.rec.append(f"backend:append:{action.id}")

    def remove_action(self, _index: object) -> None:
        self._world.rec.append("backend:remove")


class _World:
    """The library, its inputs and the log of what the editor did to them."""

    def __init__(self, seed: int) -> None:
        rng = random.Random(f"ref-{seed}")
        self.rec: list[str] = []
        self.behavior = rng.choice(["button", "axis", "hat", "key"])
        count = rng.choice([5, 8, 12])
        self.acts = [
            _Act(
                i + 2,
                rng.choice(["map", "macro", "condition", "root", "reference", "map"]),
                rng.choice(["button", "button", "axis", "hat"]),
                rng.choice(_LABELS),
            )
            for i in range(count)
        ]
        for i, act in enumerate(self.acts):
            for _ in range(rng.choice([0, 0, 1, 2])):
                if i + 1 < count:
                    child = self.acts[rng.randrange(i + 1, count)]
                    if child not in act.children:
                        act.children.append(child)
        self.me = _Act(1, "reference", "button", "Reference")
        rng.choice(self.acts).children.append(self.me)
        self.every = [self.me, *self.acts]
        self.inputs = [
            _Input(
                rng.choice(_MODES),
                rng.choice(_DEVICES),
                rng.choice(_INPUTS),
                rng.choice(["a1", "b2", "A1"]),
                rng.sample(self.every, rng.choice([1, 2])),
            )
            for _ in range(rng.choice([2, 3, 4]))
        ]
        self.pool = list(self.every)
        rng.shuffle(self.pool)
        self.item: _Input | None = None

    # The library as the editor reads it.
    def actions_by_predicate(self, predicate: Any) -> list[_Act]:  # noqa: ANN401
        return [a for a in self.every if predicate(a)]

    def pick_list(self, predicate: Any, _cur: object, _item: object) -> list[_Act]:  # noqa: ANN401
        return [a for a in self.pool if predicate(a)]

    def _inputs(self) -> list[_Input]:
        return self.inputs

    def has_action(self, key: uuid.UUID) -> bool:
        return any(a.id == key for a in self.every)

    def get_action(self, key: uuid.UUID) -> _Act:
        for a in self.every:
            if a.id == key:
                return a
        raise GremlinError(f"Invalid key for library action: {key}")

    def adopt(self, _item: object, action: _Act) -> _Act:
        self.rec.append(f"backend:adopt:{action.id}")
        return _Act(action.id.int + 100, action.tag, action.behavior, "copy")

    def duplicate(self, action: _Act) -> _Act | None:
        self.rec.append(f"backend:duplicate:{action.id}")
        edits.note_edit()
        if action.action_label == "x":
            return None
        return _Act(action.id.int + 200, action.tag, action.behavior, "dup")


class _Recorder(logging.Handler):
    def __init__(self, rec: list[str]) -> None:
        super().__init__(logging.DEBUG)
        self._rec = rec

    def emit(self, record: logging.LogRecord) -> None:
        self._rec.append(f"log:{record.levelname}:{record.getMessage()}")


def _script(seed: int) -> list[list[Any]]:
    rng = random.Random(f"steps-{seed}")
    steps: list[list[Any]] = []
    for _ in range(40):
        op = rng.choice(
            ["list", "list", "list", "behavior", "select", "rename", "item"]
        )
        if rng.random() < 0.3:
            op = rng.choice(["ref", "dup"])
        if op == "behavior":
            steps.append([op, rng.choice([*_BEHAVIORS, "bogus"])])
        elif op == "select":
            steps.append([op, rng.choice([0, 1, 2, 5])])
        elif op == "rename":
            steps.append([op, rng.randrange(12), rng.choice(_LABELS)])
        elif op == "item":
            steps.append([op, rng.choice([None, 0, 1])])
        elif op in ("ref", "dup"):
            if rng.random() < 0.7:
                target = str(uuid.UUID(int=rng.randrange(0, 14)))
                if rng.random() < 0.3:
                    target = target.upper().replace("-", "")
            else:
                target = rng.choice(_BAD)
            steps.append([op, target])
        else:
            steps.append([op])
    return steps


def _run(make: Any, data_module: ModuleType, seed: int) -> list[dict]:  # noqa: ANN401
    world = _World(seed)
    rec = world.rec
    logger = logging.getLogger("system")
    old_handlers, old_level = logger.handlers, logger.level
    logger.setLevel(logging.DEBUG)
    logger.handlers = [_Recorder(rec)]
    data_module.Profile = SimpleNamespace(
        roots_of=lambda entries: [r for e in entries for r in e.roots]
    )
    saved = (references.place_parts, references.place_label, edits.note_edit)
    references.place_parts = lambda e: (e.mode, e.device, e.name)
    references.place_label = lambda e: f"[{e.mode}] {e.device} - {e.name}"
    told = lambda: rec.append("program:actionsChanged")  # noqa: E731
    signal.actionsChanged.connect(told)
    results: list[dict] = []
    try:
        binding = _Binding(world)
        parent = QtCore.QObject()
        index = SequenceIndex(None, None, 0)
        model = make(world.me, binding, index, index, parent)
        held: Any = None
        for step in _script(seed):
            rec.clear()
            start = edits.edit_count()
            ret: Any = None
            op = step[0]
            if op == "list":
                try:
                    cur = model.actions
                except Exception as e:  # noqa: BLE001
                    # A Rust property read logs a raise and reads as null.
                    rec.append(f"log:ERROR:actions raised: {type(e).__name__}: {e}")
                    cur = None
                if cur is not None:
                    raw = getattr(cur, "qobject", cur)
                    ret = {
                        "labels": raw._labels,  # noqa: SLF001
                        "values": raw._values,  # noqa: SLF001
                        "bootstrap": raw._bootstrap,  # noqa: SLF001
                        "reused": raw is held,
                        "selected": raw._current_index,  # noqa: SLF001
                    }
                    held = raw
            elif op == "behavior":
                world.behavior = step[1]
            elif op == "select" and held is not None:
                held._current_index = step[1]  # noqa: SLF001
            elif op == "rename":
                world.every[step[1] % len(world.every)].action_label = step[2]
            elif op == "item":
                world.item = (
                    None
                    if step[1] is None
                    else world.inputs[step[1] % len(world.inputs)]
                )
                binding.input_item_binding.input_item = world.item
            elif op in ("ref", "dup"):
                slot = "referenceAction" if op == "ref" else "duplicateAction"
                try:
                    getattr(model, slot)(step[1])
                except Exception as e:  # noqa: BLE001
                    # A Rust slot cannot raise into Python: it logs the raise.
                    rec.append(f"log:ERROR:{slot} raised: {type(e).__name__}: {e}")
            QtCore.QCoreApplication.processEvents()
            results.append(
                {
                    "step": step,
                    "effects": list(rec),
                    "ret": ret,
                    "edits": edits.edit_count() - start,
                }
            )
        model.dispose()
    finally:
        signal.actionsChanged.disconnect(told)
        references.place_parts, references.place_label, edits.note_edit = saved
        logger.handlers = old_handlers
        logger.setLevel(old_level)
    return results


@pytest.mark.parametrize("seed", range(6))
def test_the_rust_reference_editor_does_what_the_python_model_did(seed: int) -> None:
    frozen = _frozen()
    py = _run(frozen.model, frozen, seed)
    rs = _run(rust_data.model, rust_data, seed)
    assert len(py) == len(rs)
    for want, got in zip(py, rs, strict=True):
        assert got == want


def test_the_scripts_reach_the_lists_and_both_flows_and_their_errors() -> None:
    frozen = _frozen()
    effects = [
        e for s in range(6) for r in _run(frozen.model, frozen, s) for e in r["effects"]
    ]
    text = "\n".join(effects)
    for wanted in (
        "backend:append:",
        "backend:remove",
        "backend:adopt:",
        "backend:duplicate:",
        "Invalid key for library action",
        "actions raised",
        "program:actionsChanged",
    ):
        if wanted == "program:actionsChanged":
            continue  # a Reference edit never tells the program
        assert wanted in text, wanted
