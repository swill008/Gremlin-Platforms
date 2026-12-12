# -*- coding: utf-8; -*-
# SPDX-License-Identifier: GPL-3.0-only

"""A value changed inside a Condition's TRUE or FALSE list is what the
actions after the Condition in the same list see (05 S80a); Split Axis's
change stays inside its lists (05 Q10, test_batch2_B5b.py
test_split_axis_does_not_change_the_value_for_later_actions).

Real functors built from real action data: an axis binding's root list
[Condition(stick button 3 pressed) TRUE: Response Curve A, FALSE: Response
Curve B] then Map to vJoy, on the fake vJoy driver behind the output module
(test/journeys/_harness.py FakeVJoy). The button is read through the input
module (gremlin.modules.inputs) from a stand-in device cache. Also: Map to
vJoy Relative takes its speed from the shaped value (05 S153 question).
"""

from __future__ import annotations

import importlib.util
import uuid
from collections.abc import Iterator
from pathlib import Path
from typing import Any

import pytest
import qt_app  # pyright: ignore[reportMissingImports]  (test/)
from PySide6 import QtCore

_ROOT = Path(__file__).resolve().parents[2]
_STICK = uuid.UUID("0000000b-0000-0000-0000-000000000000")
_BUTTON = 3


@pytest.fixture(scope="module", autouse=True)
def _app() -> Iterator[QtCore.QCoreApplication]:
    yield qt_app.app()


def _harness() -> Any:  # noqa: ANN401
    spec = importlib.util.spec_from_file_location(
        "_s80a_harness", _ROOT / "test" / "journeys" / "_harness.py"
    )
    assert spec is not None and spec.loader is not None
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


@pytest.fixture(autouse=True)
def _in_a_run() -> Iterator[None]:
    """Writes are sent only during a Run (06 S4, Q19)."""
    from gremlin import run_scope

    run_scope.begin()
    yield
    run_scope.stop()
    run_scope._reset_for_tests()


@pytest.fixture
def fake_vjoy(monkeypatch: pytest.MonkeyPatch) -> Iterator[Any]:
    from gremlin.modules import output

    proxy = _harness().FakeVJoy
    proxy.vjoy_devices = {}
    proxy.opened = {}
    monkeypatch.setattr(output, "_vjoy_proxy", lambda: proxy)
    monkeypatch.setattr(output, "vjoy_allows", lambda *_a: True)
    monkeypatch.setattr(output, "_keep_alive", {})
    output.clear_blocked_log()
    yield proxy
    proxy.vjoy_devices = {}
    proxy.opened = {}


@pytest.fixture
def held(monkeypatch: pytest.MonkeyPatch) -> list[bool]:
    """Stick button 3's state, read by the Condition through the input
    module; the stick is plugged in and its button claimed."""
    from action_plugins.condition import condition as cond_module
    from gremlin import input_cache
    from gremlin.modules import hardware, inputs

    state = [False]

    class Button:
        @property
        def is_pressed(self) -> bool:
            return state[0]

    class Stick:
        name = "Test Stick"

        def button(self, _ident: int) -> Button:
            return Button()

    class Sticks:
        def __getitem__(self, _device: uuid.UUID) -> Stick:
            return Stick()

    monkeypatch.setattr(cond_module, "Joystick", Sticks)
    monkeypatch.setattr(input_cache, "Joystick", Sticks)
    monkeypatch.setattr(inputs, "_allows", lambda *_a: True)
    monkeypatch.setattr(hardware, "device_connected", lambda _d: True)
    return state


def _curve(points: list[tuple[float, float]]) -> Any:  # noqa: ANN401
    from action_plugins.response_curve import ResponseCurveData
    from gremlin import spline
    from gremlin.types import InputType

    data = ResponseCurveData(InputType.JoystickAxis)
    data.curve = spline.PiecewiseLinear(points)
    return data


def _binding(relative: bool = False) -> tuple[Any, Any]:  # noqa: ANN401
    """Root [Condition(button 3 pressed) TRUE: half, FALSE: inverted;
    Map to vJoy 1 X]; returns the root functor and the Map to vJoy functor."""
    from action_plugins.condition import ConditionData
    from action_plugins.condition import condition as cond_module
    from action_plugins.condition.comparator import PressedComparator
    from action_plugins.map_to_vjoy import MapToVjoyData
    from action_plugins.root import RootData, RootFunctor
    from gremlin.types import AxisMode, InputType

    check = cond_module.JoystickCondition()
    check._states = [
        cond_module.JoystickCondition.State(_STICK, InputType.JoystickButton, _BUTTON)
    ]
    check._comparator = PressedComparator(True)

    condition = ConditionData(InputType.JoystickAxis)
    condition.conditions.append(check)
    condition.insert_action(_curve([(-1.0, -0.5), (1.0, 0.5)]), "true")  # A: half
    condition.insert_action(_curve([(-1.0, 1.0), (1.0, -1.0)]), "false")  # B: inverted

    vjoy = MapToVjoyData(InputType.JoystickAxis)
    vjoy.vjoy_device_id = 1
    vjoy.vjoy_input_id = 1
    vjoy.axis_mode = AxisMode.Relative if relative else AxisMode.Absolute
    vjoy.axis_scaling = 1.0

    root = RootData(InputType.JoystickAxis)
    root.insert_action(condition, "children")
    root.insert_action(vjoy, "children")
    functor = RootFunctor(root)
    assert len(functor.functors["children"]) == 2
    return functor, functor.functors["children"][1]


def _move(root: Any, x: float) -> None:  # noqa: ANN401
    from gremlin.base_classes import Value
    from gremlin.types import Event, InputType

    root(Event(InputType.JoystickAxis, 1, _STICK, "Default", value=x), Value(x))


def test_s80a_the_condition_list_shapes_what_map_to_vjoy_writes(
    fake_vjoy: Any,  # noqa: ANN401
    held: list[bool],
) -> None:
    from gremlin.modules import output

    root, _ = _binding()

    held[0] = True  # TRUE list: Response Curve A (half)
    _move(root, 0.8)
    assert output.vjoy_value(1, "axis", 1) == pytest.approx(0.4, abs=0.01)

    held[0] = False  # FALSE list: Response Curve B (inverted)
    _move(root, 0.8)
    assert output.vjoy_value(1, "axis", 1) == pytest.approx(-0.8, abs=0.01)

    held[0] = True  # and back, on the next movement
    _move(root, 0.6)
    assert output.vjoy_value(1, "axis", 1) == pytest.approx(0.3, abs=0.01)


def test_s153_map_to_vjoy_relative_takes_its_speed_from_the_shaped_value(
    fake_vjoy: Any,  # noqa: ANN401
    held: list[bool],
    monkeypatch: pytest.MonkeyPatch,  # noqa: ANN401
) -> None:
    """Relative mode's step is value.current (shaped); only its stop check
    (centre) reads the raw event value (action_plugins/common.py
    _relative_input)."""
    from gremlin import run_scope

    monkeypatch.setattr(run_scope, "loop", lambda *_a, **_k: None)  # no thread
    root, vjoy = _binding(relative=True)
    step = 1.0 * vjoy.SCALING_MULTIPLIER

    held[0] = True
    _move(root, 0.8)
    assert vjoy.axis_delta_value == pytest.approx(0.4 * step, abs=0.01 * step)
    assert vjoy.should_stop_thread is False

    held[0] = False
    _move(root, 0.8)
    assert vjoy.axis_delta_value == pytest.approx(-0.8 * step, abs=0.01 * step)
