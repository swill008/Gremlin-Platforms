# -*- coding: utf-8; -*-
# SPDX-License-Identifier: GPL-3.0-only

"""Switched on (02 S41a, 05 S161) and the Condition's branch trace (05 S160).

Every stick button and key keeps an on/off in the input cache: it flips on
each press (not the release) while Run is on, is off at Run start, and an
unclaimed input reads off. A Condition's stick-button and key tests offer
Pressed or Switched on; Switched on picks the branch from the on/off, so an
axis keeps its branch across presses while the button is let go. An axis
binding's Condition writes one trace line per branch change.

The cache is the real one (JoystickWrapper buttons, the Keyboard singleton);
the stick is a wrapper made without the driver. The full binding runs on the
fake vJoy driver behind the output module (test/journeys/_harness.py).

Spec: 02-devices-input S41a; 05-actions-editors S160, S161.
"""

from __future__ import annotations

import importlib.util
import json
import os
import pathlib
import sys
import uuid
from collections.abc import Iterator
from typing import Any
from xml.etree import ElementTree

import pytest
import qt_app  # pyright: ignore[reportMissingImports]  (test/)
from PySide6 import QtCore

_ROOT = pathlib.Path(__file__).resolve().parents[2]
_STICK = uuid.UUID("0000005a-0000-0000-0000-000000000000")
_BUTTON = 5


@pytest.fixture(scope="module", autouse=True)
def _app() -> Iterator[QtCore.QCoreApplication]:
    yield qt_app.app()


@pytest.fixture(autouse=True)
def _clean_run() -> Iterator[None]:
    from gremlin import run_scope

    yield
    if run_scope.running():
        run_scope.stop()
    run_scope._reset_for_tests()


def _harness() -> Any:  # noqa: ANN401
    spec = importlib.util.spec_from_file_location(
        "_switched_harness", _ROOT / "test" / "journeys" / "_harness.py"
    )
    assert spec is not None and spec.loader is not None
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


@pytest.fixture
def stick(monkeypatch: pytest.MonkeyPatch) -> Any:  # noqa: ANN401
    """A real JoystickWrapper with 8 buttons in the cache, made without the
    driver; plugged in and every input claimed."""
    from gremlin import input_cache
    from gremlin.modules import hardware, inputs

    wrapper = object.__new__(input_cache.JoystickWrapper)
    wrapper._device_guid = _STICK
    wrapper._buttons = [None] + [
        input_cache.JoystickWrapper.Button(_STICK, i + 1) for i in range(8)
    ]
    monkeypatch.setitem(input_cache.Joystick.devices, _STICK, wrapper)
    monkeypatch.setattr(inputs, "_allows", lambda *_a: True)
    monkeypatch.setattr(hardware, "device_connected", lambda _d: True)
    return wrapper


@pytest.fixture
def keys(monkeypatch: pytest.MonkeyPatch) -> Any:  # noqa: ANN401
    """The Keyboard cache, emptied for the test."""
    from gremlin import input_cache

    kb = input_cache.Keyboard()
    monkeypatch.setattr(kb, "_keyboard_state", {})
    monkeypatch.setattr(kb, "_switched_on", set())
    return kb


def _press(button: Any) -> None:  # noqa: ANN401
    button.update(True)
    button.update(False)


# --- the input cache (02 S41a) ------------------------------------------------


def test_s41a_a_press_flips_the_button_the_release_does_not(stick: Any) -> None:  # noqa: ANN401
    from gremlin import run_scope

    run_scope.begin()
    button = stick.button(_BUTTON)
    assert button.is_switched_on is False
    button.update(True)
    assert button.is_switched_on is True
    button.update(True)  # a repeated press without a release is not a new one
    assert button.is_switched_on is True
    button.update(False)
    assert button.is_switched_on is True
    _press(button)
    assert button.is_switched_on is False


def test_s41a_a_key_press_flips_the_key_the_release_does_not(keys: Any) -> None:  # noqa: ANN401
    from gremlin import keyboard, run_scope

    run_scope.begin()
    key = keyboard.key_from_name("a")
    keys.update(key, True)
    assert keys.is_switched_on(key) is True
    keys.update(key, False)
    assert keys.is_switched_on("a") is True
    keys.update(key, True)
    keys.update(key, False)
    assert keys.is_switched_on(key) is False


def test_s41a_presses_while_run_is_off_change_nothing(stick: Any, keys: Any) -> None:  # noqa: ANN401
    from gremlin import keyboard, run_scope

    assert not run_scope.running()
    button = stick.button(_BUTTON)
    _press(button)
    keys.update(keyboard.key_from_name("a"), True)
    assert button.is_switched_on is False
    assert keys.is_switched_on("a") is False
    assert button.is_pressed is False  # held state still kept as before


def test_s41a_run_start_switches_everything_off(stick: Any, keys: Any) -> None:  # noqa: ANN401
    """reset_switched() clears both; CodeRunner.start calls it right after
    run_scope.begin()."""
    import inspect

    from gremlin import code_runner, input_cache, keyboard, run_scope

    run_scope.begin()
    stick.button(_BUTTON).update(True)
    keys.update(keyboard.key_from_name("a"), True)
    input_cache.reset_switched()
    assert stick.button(_BUTTON).is_switched_on is False
    assert keys.is_switched_on("a") is False

    source = inspect.getsource(code_runner.CodeRunner.start)
    begin = source.index("run_scope.begin()")
    reset = source.index("input_cache.reset_switched()")
    assert begin < reset < source.index("action_state.clear()")


def test_s41a_s43_unclaimed_reads_off(
    stick: Any,  # noqa: ANN401
    keys: Any,  # noqa: ANN401
    monkeypatch: pytest.MonkeyPatch,
) -> None:
    from gremlin import keyboard, run_scope
    from gremlin.modules import inputs

    run_scope.begin()
    stick.button(_BUTTON).update(True)
    keys.update(keyboard.key_from_name("a"), True)
    assert inputs.button_switched_on(_STICK, _BUTTON) is True
    assert inputs.key_switched_on("a") is True

    monkeypatch.setattr(inputs, "_allows", lambda *_a: False)
    assert inputs.button_switched_on(_STICK, _BUTTON) is False
    assert inputs.key_switched_on("a") is False


# --- the comparator and its XML (05 S161) -----------------------------------


def test_s161_pressed_comparator_xml_round_trip() -> None:
    from action_plugins.condition.comparator import PressedComparator

    comp = PressedComparator(True, "switched")
    node = comp.to_xml()
    back = PressedComparator()
    back.from_xml(node)
    assert back.test == "switched"
    assert back.is_pressed is True

    comp = PressedComparator(False)
    back = PressedComparator()
    back.from_xml(comp.to_xml())
    assert (back.test, back.is_pressed) == ("pressed", False)


def test_s161_old_xml_without_the_test_reads_pressed() -> None:
    from action_plugins.condition.comparator import PressedComparator

    node = ElementTree.fromstring(
        '<comparator><property type="string"><name>comparator-type</name>'
        "<value>pressed</value></property>"
        '<property type="bool"><name>is-pressed</name><value>False</value>'
        "</property></comparator>"
    )
    comp = PressedComparator()
    comp.from_xml(node)
    assert (comp.test, comp.is_pressed) == ("pressed", False)


def test_s161_keyboard_condition_xml_keeps_switched_on() -> None:
    from action_plugins.condition import condition as ca
    from action_plugins.condition.comparator import PressedComparator
    from action_plugins.condition.model import condition_model

    cond = ca.KeyboardCondition()
    cond._comparator = PressedComparator(True, "switched")
    cond._states = [ca.KeyboardCondition.State(0x1E, False)]
    back = ca.KeyboardCondition()
    back.from_xml(cond.to_xml())
    assert isinstance(back._comparator, PressedComparator)
    assert back._comparator.test == "switched"
    assert condition_model(back).comparator.test == "switched"


def test_s161_switched_on_is_offered_for_stick_buttons_and_keys_only() -> None:
    from action_plugins.condition import condition as ca
    from action_plugins.condition.model import condition_model
    from gremlin.modules import ids
    from gremlin.types import InputType

    def joystick(kind: InputType, device: uuid.UUID = _STICK) -> bool:
        cond = ca.JoystickCondition()
        cond._states = [ca.JoystickCondition.State(device, kind, 1)]
        return condition_model(cond).canSwitch

    assert joystick(InputType.JoystickButton) is True
    assert joystick(InputType.JoystickAxis) is False
    assert joystick(InputType.JoystickHat) is False
    assert joystick(InputType.JoystickButton, ids.OSC) is False
    assert condition_model(ca.KeyboardCondition()).canSwitch is True
    assert condition_model(ca.CurrentInputCondition()).canSwitch is False


def test_s161_switched_on_reads_the_on_off_not_the_held_state(stick: Any) -> None:  # noqa: ANN401
    from action_plugins.condition import condition as ca
    from action_plugins.condition.comparator import PressedComparator
    from gremlin import run_scope
    from gremlin.base_classes import Value
    from gremlin.types import InputType

    run_scope.begin()
    cond = ca.JoystickCondition()
    cond._states = [
        ca.JoystickCondition.State(_STICK, InputType.JoystickButton, _BUTTON)
    ]
    cond._comparator = PressedComparator(True, "switched")
    button = stick.button(_BUTTON)

    assert cond(Value(0.0)) is False
    button.update(True)
    assert cond(Value(0.0)) is True
    button.update(False)  # let go: still on
    assert cond(Value(0.0)) is True

    cond._comparator.test = "pressed"  # Pressed reads the held state
    assert cond(Value(0.0)) is False


# --- the whole binding: Switched on picks the branch ------------------------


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


def _curve(points: list[tuple[float, float]]) -> Any:  # noqa: ANN401
    from action_plugins.response_curve import ResponseCurveData
    from gremlin import spline
    from gremlin.types import InputType

    data = ResponseCurveData(InputType.JoystickAxis)
    data.curve = spline.PiecewiseLinear(points)
    return data


def _binding(label: str = "Precision") -> Any:  # noqa: ANN401
    """Axis root [Condition(stick button 5 Switched on) TRUE: half, FALSE:
    as is; Map to vJoy 1 X]."""
    from action_plugins.condition import ConditionData
    from action_plugins.condition import condition as ca
    from action_plugins.condition.comparator import PressedComparator
    from action_plugins.map_to_vjoy import MapToVjoyData
    from action_plugins.root import RootData, RootFunctor
    from gremlin.types import AxisMode, InputType

    check = ca.JoystickCondition()
    check._states = [
        ca.JoystickCondition.State(_STICK, InputType.JoystickButton, _BUTTON)
    ]
    check._comparator = PressedComparator(True, "switched")

    condition = ConditionData(InputType.JoystickAxis)
    condition.action_label = label
    condition.conditions.append(check)
    condition.insert_action(_curve([(-1.0, -0.5), (1.0, 0.5)]), "true")
    condition.insert_action(_curve([(-1.0, -1.0), (1.0, 1.0)]), "false")

    vjoy = MapToVjoyData(InputType.JoystickAxis)
    vjoy.vjoy_device_id = 1
    vjoy.vjoy_input_id = 1
    vjoy.axis_mode = AxisMode.Absolute
    vjoy.axis_scaling = 1.0

    root = RootData(InputType.JoystickAxis)
    root.insert_action(condition, "children")
    root.insert_action(vjoy, "children")
    return RootFunctor(root)


def _move(root: Any, x: float) -> None:  # noqa: ANN401
    from gremlin.base_classes import Value
    from gremlin.types import Event, InputType

    root(Event(InputType.JoystickAxis, 1, _STICK, "Default", value=x), Value(x))


def test_s161_switched_on_keeps_the_branch_across_presses(
    fake_vjoy: Any,  # noqa: ANN401
    stick: Any,  # noqa: ANN401
) -> None:
    from gremlin import input_cache, run_scope
    from gremlin.modules import output

    run_scope.begin()
    input_cache.reset_switched()
    root = _binding()
    button = stick.button(_BUTTON)

    _move(root, 0.8)  # off: FALSE, as is
    assert output.vjoy_value(1, "axis", 1) == pytest.approx(0.8, abs=0.01)

    _press(button)  # press, release, then move: TRUE (half)
    _move(root, 0.8)
    assert output.vjoy_value(1, "axis", 1) == pytest.approx(0.4, abs=0.01)
    _move(root, 0.6)  # still TRUE with the button let go
    assert output.vjoy_value(1, "axis", 1) == pytest.approx(0.3, abs=0.01)

    button.update(True)  # press again (held), move: FALSE
    _move(root, 0.8)
    assert output.vjoy_value(1, "axis", 1) == pytest.approx(0.8, abs=0.01)
    button.update(False)
    _move(root, 0.6)
    assert output.vjoy_value(1, "axis", 1) == pytest.approx(0.6, abs=0.01)


# --- the trace line (05 S160) --------------------------------------------------


def test_s160_one_trace_line_per_branch_change(
    fake_vjoy: Any,  # noqa: ANN401
    stick: Any,  # noqa: ANN401
    monkeypatch: pytest.MonkeyPatch,
) -> None:
    from gremlin import input_cache, run_scope, trace

    lines: list[str] = []
    monkeypatch.setattr(trace, "enabled", lambda: True)
    monkeypatch.setattr(trace, "action", lines.append)
    run_scope.begin()
    input_cache.reset_switched()
    root = _binding("Precision")
    button = stick.button(_BUTTON)

    _move(root, 0.1)
    _move(root, 0.2)
    _move(root, 0.3)
    assert lines == ["Precision off (X Axis, Button 5)"]
    _press(button)
    _move(root, 0.4)
    _move(root, 0.5)
    assert lines[1:] == ["Precision on (X Axis, Button 5)"]
    _press(button)
    _move(root, 0.6)
    assert lines[2:] == ["Precision off (X Axis, Button 5)"]
    assert len(lines) == 3


def test_s160_no_trace_work_while_tracing_is_off(
    fake_vjoy: Any,  # noqa: ANN401
    stick: Any,  # noqa: ANN401
    monkeypatch: pytest.MonkeyPatch,
) -> None:
    from gremlin import run_scope, trace

    lines: list[str] = []
    monkeypatch.setattr(trace, "enabled", lambda: False)
    monkeypatch.setattr(trace, "action", lines.append)
    run_scope.begin()
    root = _binding()
    _move(root, 0.1)
    assert lines == []


def test_s160_trace_action_writes_for_the_ticked_current_input(
    monkeypatch: pytest.MonkeyPatch,
) -> None:
    from gremlin import trace

    added: list[tuple[Any, ...]] = []
    monkeypatch.setattr(trace, "_enabled", True)
    monkeypatch.setattr(trace, "_input_add", lambda *a: added.append(a))
    monkeypatch.setattr(trace, "current_input", lambda: None)
    trace.action("Precision on (X Axis, Button 5)")
    assert added == []
    cur = (_STICK, "axis", 1)
    monkeypatch.setattr(trace, "current_input", lambda: cur)
    trace.action("Precision on (X Axis, Button 5)")
    assert added == [(cur, trace.OUTPUT, "action", "Precision on (X Axis, Button 5)")]


# --- the editor (05 S161) ------------------------------------------------------

_QML_CODE = """
import json, os, sys
sys.path.insert(0, '.')
sys.path.insert(0, 'test')
import importlib.util
spec = importlib.util.spec_from_file_location('fake_hardware', 'test/fake_hardware.py')
fake_hardware = importlib.util.module_from_spec(spec)
spec.loader.exec_module(fake_hardware)
fake_hardware.install()
import gremlin.ui.update_model as um
um.startup = lambda *a, **k: None
import joystick_gremlin
from PySide6 import QtCore, QtQml, QtQuick, QtTest
app = joystick_gremlin.JoystickGremlinApp([sys.argv[0]])
engine = app.engine
from action_plugins.condition.comparator import (
    PressedComparator, RangeComparator,
)
from action_plugins.condition.model import comparator_model

url = QtCore.QUrl.fromLocalFile(
    os.path.join(sys.argv[1], 'action_plugins', 'condition', 'Comparator.qml'))
out = {}
keep = []
for name, comp, can in [
    ('button', PressedComparator(True), True),
    ('vjoy-button', PressedComparator(True), False),
    ('switched', PressedComparator(True, 'switched'), True),
    ('axis', RangeComparator(), True),
]:
    view = comparator_model(comp)
    keep.append(view)  # the editor goes when its view does
    model = view.qobject
    keep.append(model)
    component = QtQml.QQmlComponent(engine, url)
    obj = component.createWithInitialProperties(
        {'comparator': model, 'canSwitch': can})
    if obj is None:
        out[name] = 'ERROR ' + component.errorString()
        continue
    keep.append(obj)
    QtTest.QTest.qWait(50)
    combos = [i for i in obj.findChildren(QtQuick.QQuickItem)
              if i.inherits('QQuickComboBox') and i.isVisible()]
    out[name] = [
        {'name': c.objectName(),
         'items': [str(x) for x in (c.property('model') or [])],
         'index': c.property('currentIndex')}
        for c in combos
    ]
    if name == 'button':
        model.setProperty('test', 'switched')
        QtTest.QTest.qWait(20)
        sel = [c for c in combos if c.objectName() == 'comparatorTestSelector']
        out['button-after'] = sel[0].property('currentIndex') if sel else None
print('RESULT ' + json.dumps(out), flush=True)
os._exit(0)
"""


@pytest.fixture(scope="module")
def editor(tmp_path_factory: pytest.TempPathFactory) -> dict[str, Any]:
    import proc_tree  # pyright: ignore[reportMissingImports]  (test/)
    import smoke_report  # pyright: ignore[reportMissingImports]  (test/)

    home = tmp_path_factory.mktemp("home")
    (home / "Gremlin Platforms").mkdir()
    script = home / "switched_editor.py"
    script.write_text(_QML_CODE, encoding="utf-8")
    env = dict(os.environ, USERPROFILE=str(home), QT_QPA_PLATFORM="offscreen")
    result = proc_tree.run(
        [sys.executable, str(script), str(_ROOT)],
        cwd=_ROOT,
        env=env,
        text=True,
        timeout=120,
    )
    lines = [ln for ln in result.stdout.splitlines() if ln.startswith("RESULT ")]
    assert lines, smoke_report.explain(result)
    return json.loads(lines[0][len("RESULT ") :])


def test_s161_editor_offers_switched_on_for_buttons_and_keys(
    editor: dict[str, Any],
) -> None:
    shown = editor["button"]
    assert len(shown) == 1, shown
    assert shown[0]["name"] == "comparatorTestSelector"
    assert shown[0]["items"] == ["Press", "Release", "Toggled on"]
    assert shown[0]["index"] == 0
    assert editor["button-after"] == 2
    assert editor["switched"][0]["index"] == 2


def test_s161_editor_keeps_press_release_where_switched_on_is_not_offered(
    editor: dict[str, Any],
) -> None:
    shown = editor["vjoy-button"]
    assert len(shown) == 1, shown
    assert shown[0]["name"] != "comparatorTestSelector"
    assert shown[0]["items"] == ["Press", "Release"]
    assert editor["axis"] == []  # an axis test has no Press / Switched on
