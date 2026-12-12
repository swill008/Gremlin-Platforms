# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""Holding Esc to stop "Listen for input" keeps what was recorded before.

Page 02: Esc held 1 s ends listening with no inputs (`_abort_listening`
emits an empty list). Every recorder fed by it must treat that as "cancel":
Map to Mouse and Script crashed with IndexError; Map to Keyboard, Macro
steps and Conditions wiped what was set.
"""

from __future__ import annotations

import uuid
from collections.abc import Iterator
from types import SimpleNamespace
from typing import Any, cast

import pytest
import qt_app  # pyright: ignore[reportMissingImports]  (test/)
from PySide6 import QtCore

from gremlin import keyboard
from gremlin.types import Event, InputType, MouseButton

_KEEP: list[object] = []


@pytest.fixture(scope="module", autouse=True)
def _app() -> Iterator[QtCore.QCoreApplication]:
    app = qt_app.app()
    yield app


class _Binding(QtCore.QObject):
    behaviorChanged = QtCore.Signal()


def _esc_held(slot: Any) -> None:  # noqa: ANN401
    """Starts the real listener feeding `slot`, then aborts it as Esc does."""
    from gremlin.ui.util import InputListenerModel

    listener = InputListenerModel()
    _KEEP.append(listener)
    listener.listeningTerminated.connect(slot)
    listener._abort_listening()


def _action(model_cls: Any, data: Any) -> Any:  # noqa: ANN401
    binding = _Binding()
    _KEEP.append(binding)
    model = model_cls(data, cast(Any, binding), cast(Any, None),
                      cast(Any, None), cast(Any, None))
    _KEEP.append(model)
    return model


def test_map_to_mouse_keeps_button_on_esc() -> None:
    from action_plugins.map_to_mouse import MapToMouseData
    from gremlin.ui import action_models
    from gremlin.ui.action_model import SequenceIndex

    data = MapToMouseData(InputType.JoystickButton)
    data.button = MouseButton.Right
    binding = _Binding()
    owner = QtCore.QObject()
    index = SequenceIndex(None, None, 0)
    model = action_models.model_for(data)(
        data, cast(Any, binding), index, index, owner
    )
    _KEEP.extend([binding, owner, model])
    _esc_held_plain(model.qobject, "updateInputs")
    assert data.button == MouseButton.Right


def test_map_to_mouse_keeps_the_first_recorded_button() -> None:
    """The listener's plain events (a mouse button as its number) reach the
    Rust editor as the button's name; only the first is kept."""
    from action_plugins.map_to_mouse import MapToMouseData
    from gremlin.ui import action_models
    from gremlin.ui.action_model import SequenceIndex
    from gremlin.ui.util import InputListenerModel

    data = MapToMouseData(InputType.JoystickButton)
    binding = _Binding()
    owner = QtCore.QObject()
    index = SequenceIndex(None, None, 0)
    model = action_models.model_for(data)(
        data, cast(Any, binding), index, index, owner
    )
    listener = InputListenerModel()
    _KEEP.extend([binding, owner, model, listener])
    events = [
        Event(InputType.Mouse, MouseButton.WheelUp, uuid.uuid4(), "Default"),
        Event(InputType.Mouse, MouseButton.Left, uuid.uuid4(), "Default"),
    ]
    model.updateInputs(listener.plain(events))
    assert data.button == MouseButton.WheelUp
    assert model.button == "Wheel Up"


def test_map_to_keyboard_keeps_keys_on_esc() -> None:
    from action_plugins.map_to_keyboard import MapToKeyboardData
    from action_plugins.map_to_keyboard.model import model as make_model
    from gremlin.ui.util import InputListenerModel

    data = MapToKeyboardData(InputType.JoystickButton)
    keys = [keyboard.key_from_name("leftshift"), keyboard.key_from_name("a")]
    data.keys = list(keys)
    editor = _action(make_model, data)
    plain = InputListenerModel()
    _KEEP.append(plain)
    # As InputListener.qml's plainEvents hands the editor.
    _esc_held(lambda inputs: editor.updateInputs(plain.plain(inputs)))
    assert data.keys == keys


def _esc_held_plain(model: Any, slot: str) -> None:  # noqa: ANN401
    """As ScriptConfiguration.qml: the listener's events as plain maps (what
    InputListener.qml's plainEvents hands the callback) to a Rust model's slot."""
    import rust_scripts  # pyright: ignore[reportMissingImports]  (test/)

    from gremlin.ui.util import InputListenerModel

    listener = InputListenerModel()
    _KEEP.append(listener)
    listener.listeningTerminated.connect(
        lambda inputs: rust_scripts.call(model, slot, listener.plain(inputs))
    )
    listener._abort_listening()


def test_script_keyboard_keeps_key_on_esc() -> None:
    import rust_scripts  # pyright: ignore[reportMissingImports]  (test/)

    key = keyboard.key_from_name("a")
    variable = SimpleNamespace(value=key)
    model, owner = rust_scripts.variable_model(variable, kind=3)
    _KEEP.extend([model, owner])
    _esc_held_plain(model, "updateKeyboard")
    assert variable.value == key


def test_script_joystick_keeps_input_on_esc() -> None:
    import rust_scripts  # pyright: ignore[reportMissingImports]  (test/)

    chosen = (uuid.uuid4(), InputType.JoystickButton, 3)
    variable = SimpleNamespace(value=chosen)
    model, owner = rust_scripts.variable_model(variable, kind=9)
    _KEEP.extend([model, owner])
    _esc_held_plain(model, "updateJoystick")
    assert variable.value == chosen


def test_macro_joystick_step_keeps_input_on_esc() -> None:
    import rust_macro  # pyright: ignore[reportMissingImports]  (test/)

    from gremlin.macro import JoystickAction

    guid = uuid.uuid4()
    action = JoystickAction(guid, InputType.JoystickButton, 7, True)
    model = rust_macro.step_model(action)
    _KEEP.append(model)
    _esc_held(model.updateJoystick)
    assert (action.device_guid, action.input_type, action.input_id) == (
        guid, InputType.JoystickButton, 7
    )
    assert action.value is True


def test_macro_key_step_keeps_key_on_esc() -> None:
    import rust_macro  # pyright: ignore[reportMissingImports]  (test/)

    from gremlin.macro import KeyAction

    key = keyboard.key_from_name("a")
    action = KeyAction(key, True)
    model = rust_macro.step_model(action)
    _KEEP.append(model)
    _esc_held(model.updateKey)
    assert action.key == key


def test_macro_mouse_step_keeps_button_on_esc() -> None:
    import rust_macro  # pyright: ignore[reportMissingImports]  (test/)

    from gremlin.macro import MouseButtonAction

    action = MouseButtonAction(MouseButton.Middle, True)
    model = rust_macro.step_model(action)
    _KEEP.append(model)
    _esc_held(model.updateButton)
    assert action.button == MouseButton.Middle


def _event(kind: InputType, identifier: Any, guid: uuid.UUID) -> Any:  # noqa: ANN401

    return Event(kind, identifier, guid, "Default", is_pressed=True)


def test_joystick_condition_keeps_input_on_esc() -> None:
    import rust_condition  # pyright: ignore[reportMissingImports]  (test/)

    from action_plugins.condition import condition as cond_mod
    from action_plugins.condition.model import condition_model

    cond = cond_mod.JoystickCondition()
    editor = condition_model(cond)
    _KEEP.append(editor)
    guid = uuid.uuid4()
    editor.updateFromUserInput(
        rust_condition.plain([_event(InputType.JoystickButton, 4, guid)])
    )
    states, comparator = list(cond._states), cond._comparator
    assert comparator is not None
    _esc_held(lambda inputs: editor.updateFromUserInput(rust_condition.plain(inputs)))
    assert cond._states == states
    assert cond._comparator is comparator


def test_keyboard_condition_keeps_keys_on_esc() -> None:
    import rust_condition  # pyright: ignore[reportMissingImports]  (test/)

    import dill
    from action_plugins.condition import condition as cond_mod
    from action_plugins.condition.model import condition_model

    cond = cond_mod.KeyboardCondition()
    editor = condition_model(cond)
    _KEEP.append(editor)
    key = keyboard.key_from_name("a")
    code = (key.scan_code, key.is_extended)
    editor.updateFromUserInput(
        rust_condition.plain([_event(InputType.Keyboard, code, dill.UUID_Keyboard)])
    )
    states, comparator = list(cond._states), cond._comparator
    assert comparator is not None
    _esc_held(lambda inputs: editor.updateFromUserInput(rust_condition.plain(inputs)))
    assert cond._states == states
    assert cond._comparator is comparator
