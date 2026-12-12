# -*- coding: utf-8; -*-
# SPDX-License-Identifier: GPL-3.0-only

"""Test helper: the Macro editor on Rust (native/crates/ui/src/
action_editor_models/macro_editor.rs) as tests reach it. `editor(steps)`
makes one over a macro with those steps (a RustEditor: Qt properties, slots
and signals by name); `step_model(action)` gives the step model of one step
(an ObjectView: its properties, `changed` and its update slots, which take
the InputListener's plain events: `plain(events)`)."""

from __future__ import annotations

from types import SimpleNamespace
from typing import Any

import shiboken6
from PySide6 import QtCore

import action_plugins.macro as macro_mod
from action_plugins.macro import model as macro_model
from gremlin.types import InputType
from gremlin.ui import rust_action_editors as rae
from gremlin.ui.action_model import SequenceIndex
from gremlin.ui.rust_action_editors import ObjectView, RustEditor

# What the editors and their owners must outlive.
_KEEP: list[object] = []


class Binding(QtCore.QObject):
    """The binding model as the Macro editor reads it (not the root)."""

    behaviorChanged = QtCore.Signal()  # noqa: N815 - Qt's name

    def __init__(self) -> None:
        super().__init__()
        self.behavior_type = InputType.JoystickButton
        self.root_action = None
        self.input_item_binding = SimpleNamespace(input_item=None, library=None)


def editor(steps: list[Any] | None = None, data: Any = None) -> RustEditor:  # noqa: ANN401
    """A Macro editor over `data` (a new macro with `steps` by default)."""
    if data is None:
        data = macro_mod.create(InputType.JoystickButton)
        data.actions = list(steps or [])
    owner = QtCore.QObject()
    binding = Binding()
    index = SequenceIndex(None, None, 0)
    view = macro_model.model(data, binding, index, index, owner)
    _KEEP.extend([owner, binding, view])
    return view


def list_model(view: RustEditor) -> QtCore.QAbstractListModel:
    """The editor's step list (its `actions`) as a list model."""
    lm = view.qobject.property("actions")
    return shiboken6.wrapInstance(
        shiboken6.getCppPointer(lm)[0], QtCore.QAbstractListModel
    )


def steps(view: RustEditor) -> list[ObjectView]:
    """The step models, in row order."""
    lm = list_model(view)
    role = int(QtCore.Qt.ItemDataRole.UserRole) + 1
    return [ObjectView(lm.data(lm.index(r, 0), role)) for r in range(lm.rowCount())]


def step_model(action: Any) -> ObjectView:  # noqa: ANN401
    """The step model of `action`, in a macro of its own."""
    return steps(editor([action]))[0]


def plain(events: list[Any]) -> list[dict]:
    """Recorded events as the InputListener hands them to the step models."""
    from gremlin.ui.util import InputListenerModel

    return InputListenerModel.plain(None, events)  # type: ignore[arg-type]


def recorder(view: RustEditor) -> Any:  # noqa: ANN401
    """What the listeners call while the editor records (its `_queue_*`)."""
    return rae._records[view.handle].extra["recorder"]  # noqa: SLF001


_RECORD_PROPS = {
    InputType.Keyboard: "recordKeyboard",
    InputType.Mouse: "recordMouse",
    InputType.JoystickButton: "recordJoystickButton",
    InputType.JoystickAxis: "recordJoystickAxis",
    InputType.JoystickHat: "recordJoystickHat",
}


class Recorder:
    """Recording through a Macro editor, used as MacroRecorder was:
    `start(types, timings)`, `stop()`, `is_recording`; `append` gets each
    step the recording adds."""

    def __init__(self, append: Any = None) -> None:  # noqa: ANN401
        self.view = editor()
        self._append = append
        self._list = list_model(self.view)
        if append is not None:
            self._list.rowsInserted.connect(self._inserted)

    def _inserted(self, _parent: object, first: int, _last: int) -> None:
        self._append(self.view.action_data.actions[first])

    @property
    def is_recording(self) -> bool:
        return bool(self.view.isRecording)

    def start(self, types: list[InputType], timings: bool) -> None:
        for t, name in _RECORD_PROPS.items():
            setattr(self.view, name, t in types)
        self.view.recordTimings = timings
        self.view.startRecording()

    def stop(self) -> None:
        self.view.stopRecording()

    def record(self, event: Any) -> None:  # noqa: ANN401
        """The queued call for `event` (what the zero-delay timer runs)."""
        recorder(self.view)._record_event(event)
