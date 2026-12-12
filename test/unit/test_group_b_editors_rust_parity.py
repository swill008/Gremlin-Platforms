# -*- coding: utf-8; -*-
# SPDX-License-Identifier: GPL-3.0-only

"""The group B Rust editors (Map to Keyboard, Send OSC, Axis Pair) against their
frozen Python models (native/crates/ui/src/action_editors/testdata/frozen_models/
<folder>.py), on the profile's data: the same values, the data each signal
handler sees, the same signal order, program notices and counted edits."""

from __future__ import annotations

import importlib
import importlib.util
import logging
import random
from pathlib import Path
from types import ModuleType, SimpleNamespace
from typing import Any

import pytest
import shiboken6
from PySide6 import QtCore, QtGui

from gremlin import edits, keyboard
from gremlin.signal import signal
from gremlin.types import InputType
from gremlin.ui.action_model import SequenceIndex
from gremlin.ui.rust_action_editors import RustEditor

_FROZEN = (
    Path(__file__).resolve().parents[2]
    / "native/crates/ui/src/action_editors/testdata/frozen_models"
)


@pytest.fixture(scope="module", autouse=True)
def _app() -> Any:  # noqa: ANN401
    return QtGui.QGuiApplication.instance() or QtGui.QGuiApplication([])


class _Binding(QtCore.QObject):
    """The binding model as an editor reads it (not the root)."""

    behaviorChanged = QtCore.Signal()  # noqa: N815 - Qt's name

    def __init__(self, it: InputType) -> None:
        super().__init__()
        self.behavior_type = it
        self.root_action = None
        self.input_item_binding = SimpleNamespace(input_item=None, library=None)

    def get_action_model_by_sidx(self, _i: int) -> Any:  # noqa: ANN401
        return SimpleNamespace(actionBehavior="button")


def _frozen(folder: str) -> ModuleType:
    path = _FROZEN / f"{folder}.py"
    spec = importlib.util.spec_from_file_location(f"frozen_group_b_{folder}", path)
    assert spec is not None and spec.loader is not None
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


def _own_signals(model: Any) -> list[str]:  # noqa: ANN401
    """The signals of the model's own class (not ActionModel's), by name."""
    qobject = model.qobject if isinstance(model, RustEditor) else model
    meta = qobject.metaObject()
    names = []
    for i in range(meta.methodOffset(), meta.methodCount()):
        m = meta.method(i)
        if m.methodType() == QtCore.QMetaMethod.MethodType.Signal:
            names.append(bytes(m.name().data()).decode())
    # The base class's signal (a Rust model repeats it as its own).
    if "actionChanged" not in names:
        names.append("actionChanged")
    return names


class _Run:
    """One model on its own data with every signal and program notice recorded
    together with what the data holds when the handler runs."""

    def __init__(
        self,
        make: Any,  # noqa: ANN401
        data: Any,  # noqa: ANN401
        it: InputType,
        snapshot: Any,  # noqa: ANN401
        owner: QtCore.QObject,
    ) -> None:
        index = SequenceIndex(None, None, 0)
        self.data = data
        self.model = make(data, _Binding(it), index, index, owner)
        self.seen: list[Any] = []
        self._snap = snapshot
        for name in _own_signals(self.model):
            getattr(self.model, name).connect(
                lambda *_a, n=name: self.seen.append(
                    (f"sig:{n}", self._snap(self.data))
                )
            )
        self._told = lambda *_a: self.seen.append(
            ("actionsChanged", self._snap(self.data))
        )
        signal.actionsChanged.connect(self._told)
        self.start = edits.edit_count()

    def finish(self) -> int:
        signal.actionsChanged.disconnect(self._told)
        count = edits.edit_count() - self.start
        self.model.dispose()
        return count


# ---- Map to Keyboard ----

_CODES = [
    (0x2A, False),
    (0x1D, False),
    (0x38, False),
    (0x1E, False),
    (0x30, False),
    (0x48, True),
    (0x36, False),
]


@pytest.mark.parametrize("variant", range(4))
def test_map_to_keyboard_updates_inputs_as_the_python_model(variant: int) -> None:
    package = importlib.import_module("action_plugins.map_to_keyboard")
    rust_make = importlib.import_module("action_plugins.map_to_keyboard.model").model
    owner = QtCore.QObject()
    rng = random.Random(f"kb-parity-{variant}")
    steps = [
        [rng.choice(_CODES) for _ in range(rng.choice([0, 1, 2, 3]))] for _ in range(20)
    ]
    runs = []
    for make, plain in ((_frozen("map_to_keyboard").model, False), (rust_make, True)):
        data = package.create(InputType.JoystickButton)
        if variant % 2:
            data.keys = [keyboard.key_from_code(0x1E, False)]
        run = _Run(
            make,
            data,
            InputType.JoystickButton,
            lambda d: [k.name for k in d.keys],
            owner,
        )
        results = []
        for step in steps:
            run.seen.clear()
            if plain:
                run.model.updateInputs([{"identifier": [s, int(e)]} for s, e in step])
            else:
                run.model.updateInputs([SimpleNamespace(identifier=c) for c in step])
            results.append(
                (list(run.seen), run.model.keyCombination, [k.name for k in data.keys])
            )
        runs.append((results, run.finish()))
    (py_results, py_edits), (rs_results, rs_edits) = runs
    for i, (py, rs) in enumerate(zip(py_results, rs_results)):
        assert rs == py, f"step {i}: {steps[i]}"
    assert rs_edits == py_edits


# ---- Send OSC ----

TARGETS = [
    [],
    [{"id": "t1", "name": "Mixer", "host": "127.0.0.1", "port": 9000}],
    [
        {"id": "t1", "name": "Mixer", "host": "127.0.0.1", "port": 9000},
        {"id": "t2", "name": "", "host": "localhost", "port": 9001},
    ],
]
ADDRESSES = ["", "/a/b", "/a/*", "bad", "/x y", " /ok ", "/a//b", "/{a,b}", "/ok/path"]
TEXTS = ["", "1", "0.5", "input", "fixed", "float", "int", "bool", "text", "auto", "x"]


class _Log(logging.Handler):
    def __init__(self, out: list[str]) -> None:
        super().__init__(logging.DEBUG)
        self._out = out

    def emit(self, record: logging.LogRecord) -> None:
        self._out.append(f"log:{record.levelname}:{record.getMessage()}")


def _ops(rng: random.Random) -> list[list[Any]]:
    steps: list[list[Any]] = []
    for _ in range(45):
        op = rng.choice(
            ["target", "address", "min", "max", "add", "remove", "field", "choices"]
        )
        if op == "target":
            steps.append([op, rng.choice(["reply", "t1", "t2", "gone", ""])])
        elif op == "address":
            steps.append([op, rng.choice(ADDRESSES)])
        elif op in ("min", "max"):
            steps.append([op, rng.choice([0.0, 1.0, -1.0, 0.5, 100.0])])
        elif op == "remove":
            steps.append([op, rng.choice([-1, 0, 1, 2, 5])])
        elif op == "field":
            steps.append(
                [
                    op,
                    rng.choice([-1, 0, 1, 2, 5]),
                    rng.choice(["source", "value", "type", "other"]),
                    rng.choice(TEXTS),
                ]
            )
        else:
            steps.append([op])
    return steps


def _apply(model: Any, step: list[Any]) -> Any:  # noqa: ANN401
    op = step[0]
    if op == "target":
        model.target = step[1]
    elif op == "address":
        model.address = step[1]
    elif op == "min":
        model.inputMin = step[1]
    elif op == "max":
        model.inputMax = step[1]
    elif op == "add":
        model.addValue()
    elif op == "remove":
        model.removeValue(step[1])
    elif op == "field":
        model.setValueField(step[1], step[2], step[3])
    elif op == "choices":
        return model.targetChoices
    return None


def _snapshot(data: Any) -> tuple:  # noqa: ANN401
    return (
        data.target,
        data.target_name,
        data.address,
        [dict(v) for v in data.values],
        data.input_min,
        data.input_max,
    )


@pytest.mark.parametrize("variant", range(6))
def test_send_osc_edits_as_the_python_model(
    variant: int, monkeypatch: pytest.MonkeyPatch
) -> None:
    package = importlib.import_module("action_plugins.send_osc")
    rust_module = importlib.import_module("action_plugins.send_osc.model")
    frozen = _frozen("send_osc")
    targets = list(TARGETS[variant % 3])
    reads = [0]

    def read_targets() -> list:
        # Every read of the device file, by whichever side makes it.
        reads[0] += 1
        return targets

    for owner in (package, rust_module, frozen):
        monkeypatch.setattr(owner, "_targets", read_targets)
    rng = random.Random(f"osc-parity-{variant}")
    initial = (
        rng.choice(["reply", "t1", "t2", "gone"]),
        rng.choice(["", "Old name"]),
        rng.choice(ADDRESSES),
    )
    steps = _ops(rng)
    owner = QtCore.QObject()
    index = SequenceIndex(None, None, 0)
    runs = []
    for make in (frozen.model, rust_module.model):
        data = package.create(InputType.JoystickButton)
        data.target = initial[0]
        data.target_name = initial[1]
        data.address = initial[2]
        data.values = package.clean_values(
            [{"source": "input", "value": "2", "type": "int"}] if variant % 2 else []
        )
        model = make(data, _Binding(InputType.JoystickButton), index, index, owner)
        seen: list[Any] = []
        for name in _own_signals(model):
            getattr(model, name).connect(
                lambda *_a, n=name, d=data: seen.append((f"sig:{n}", _snapshot(d)))
            )
        told = lambda *_a, d=data: seen.append(("actionsChanged", _snapshot(d)))  # noqa: E731
        signal.actionsChanged.connect(told)
        logs: list[str] = []
        handler = _Log(logs)
        logger = logging.getLogger("system")
        logger.addHandler(handler)
        results = [
            (
                model.address,
                model.addressError,
                model.target,
                model.values,
                model.inputMin,
                model.inputMax,
            )
        ]
        start = edits.edit_count()
        for step in steps:
            seen.clear()
            logs.clear()
            reads_before = reads[0]
            returned = _apply(model, step)
            results.append(
                (
                    step,
                    list(seen),
                    returned,
                    list(logs),
                    _snapshot(data),
                    model.addressError,
                    model.values,
                    edits.edit_count() - start,
                    reads[0] - reads_before,
                )
            )
        logger.removeHandler(handler)
        signal.actionsChanged.disconnect(told)
        model.dispose()
        runs.append(results)
    py, rs = runs
    for i, (a, b) in enumerate(zip(py, rs)):
        assert b == a, f"step {i}"


def test_a_target_renamed_in_osc_setup_reaches_the_open_editor(
    monkeypatch: pytest.MonkeyPatch,
) -> None:
    package = importlib.import_module("action_plugins.send_osc")
    rust_module = importlib.import_module("action_plugins.send_osc.model")
    frozen = _frozen("send_osc")
    targets = [{"id": "t1", "name": "Mixer", "host": "h", "port": 1}]
    for owner in (package, rust_module, frozen):
        monkeypatch.setattr(owner, "_targets", lambda: targets)
    owner_obj = QtCore.QObject()
    index = SequenceIndex(None, None, 0)
    runs = []
    for make in (frozen.model, rust_module.model):
        data = package.create(InputType.JoystickButton)
        data.target = "t1"
        model = make(data, _Binding(InputType.JoystickButton), index, index, owner_obj)
        seen: list[Any] = []
        getattr(model, "targetChanged").connect(
            lambda d=data, s=seen: s.append(("sig:targetChanged", d.target_name))
        )
        targets[0]["name"] = "Desk"
        signal.oscServerSettingsChanged.emit()
        targets[0]["name"] = "Mixer"
        signal.cantSendChanged.emit()
        runs.append((list(seen), data.target_name))
        model.dispose()
        if not isinstance(model, RustEditor):
            # A Python model stays connected to the program's signals until freed.
            shiboken6.delete(model)
    assert runs[1] == runs[0]
    assert runs[0][0] == [("sig:targetChanged", "Desk")]
