# -*- coding: utf-8; -*-
# SPDX-License-Identifier: GPL-3.0-only

"""The Sensitivity window's model (SensitivityWindowModel) on the Device
Bindings page's real model: read-back of its own shapes, Save writes the
right action tree as one Undo step per axis with the outputs kept in order,
hand-added actions kept and named, Remove, Also use for shares the same
actions, Quick picks, Press… hears claimed buttons and keys only, Save refused
while running and without a button,
graph and half-way values.

Spec: 05 S126, S127, S155-S159.
"""

from __future__ import annotations

import math
import uuid
from collections.abc import Iterator
from pathlib import Path
from types import SimpleNamespace
from typing import Any

import pytest
import shiboken6
from PySide6 import QtCore

from gremlin import history_modules, plugin_manager, run_scope, shared_state
from gremlin.axis_shaping import sensitivity
from gremlin.keyboard import key_from_name
from gremlin.modules import store
from gremlin.modules.runtime import InputModuleRuntime
from gremlin.profile import Profile
from gremlin.sensitivity_shape import recognise
from gremlin.types import Event, InputType
from test.unit._device_folders import put_module

STICK = uuid.UUID("11111111-2222-3333-4444-555555555555")
GUID = "{11111111-2222-3333-4444-555555555555}"
NAME = "Test Stick"
X = "parent:axis:1"
Y = "parent:axis:2"
Z = "parent:axis:3"

# The page fixture: (HardwareLayoutModel, Profile).
Page = tuple

_APPS: list[QtCore.QCoreApplication] = []
_WINDOWS: list[Any] = []


@pytest.fixture(scope="module", autouse=True)
def _app() -> Iterator[QtCore.QCoreApplication]:
    app = QtCore.QCoreApplication.instance() or QtCore.QCoreApplication([])
    _APPS.append(app)
    yield app


def _device() -> SimpleNamespace:
    return SimpleNamespace(
        name=NAME,
        axis_count=3,
        button_count=8,
        hat_count=0,
        axis_map=[SimpleNamespace(axis_index=i) for i in (1, 2, 3)],
        device_guid=SimpleNamespace(uuid=STICK),
    )


@pytest.fixture
def gate(monkeypatch: pytest.MonkeyPatch) -> Any:  # noqa: ANN401
    """The input modules' gate: the stick claims buttons 1, 2 and 5 (not
    7); the keyboard passes every key (no keys saved)."""
    from gremlin.modules.ids import guid_key

    runtime: Any = InputModuleRuntime()
    claims = {guid_key(STICK): {"buttons": [1, 2, 5], "axes": [1, 2, 3]}}
    monkeypatch.setattr(runtime, "_gate", (claims, set(), set()))
    return runtime


@pytest.fixture
def page(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch, gate: object
) -> Iterator[tuple[Any, Profile]]:
    from gremlin.ui import hardware_layout
    from gremlin.ui.hardware_layout import HardwareLayoutModel

    folder = tmp_path / "modules"
    folder.mkdir()
    monkeypatch.setattr(store, "folder", lambda: folder)
    put_module(
        folder,
        NAME,
        {
            "kind": "control.hardware",
            "device": NAME,
            "direction": "source",
            "claim": {"buttons": [1, 2, 5], "axes": [1, 2, 3], "friendly": {}},
            "nodes": [],
        },
        GUID,
    )
    monkeypatch.setattr(hardware_layout.hardware, "device_info", lambda guid: _device())
    monkeypatch.setattr(hardware_layout, "_mapping_for", lambda device: None)
    monkeypatch.setattr(
        history_modules, "note_write", lambda path, text, old=None: None
    )
    monkeypatch.setattr(run_scope, "running", lambda: False)
    store.discard_pending()
    saved = shared_state.current_profile
    profile = Profile()
    shared_state.current_profile = profile
    model = HardwareLayoutModel()
    model.setDevice(GUID, NAME)
    yield model, profile
    # Windows go with the test: their signal connections go with them.
    while _WINDOWS:
        window = _WINDOWS.pop()
        window.cancelCapture()
        shiboken6.delete(window)
    model.endPane()
    shared_state.current_profile = saved
    store.discard_pending()


def _window(layout: Any, key: str = X) -> Any:  # noqa: ANN401
    from gremlin.ui.sensitivity_window import SensitivityWindowModel

    window = SensitivityWindowModel()
    _WINDOWS.append(window)
    window.layout = layout
    window.open(key)
    return window


def _item(profile: Profile, axis: int) -> Any:  # noqa: ANN401
    return profile.get_input_item(
        STICK, InputType.JoystickAxis, axis, "Default", create_if_missing=True
    )


def _vjoy(profile: Profile, axis: int, out: int) -> Any:  # noqa: ANN401
    """Map to vJoy on its own binding of the axis."""
    action = plugin_manager.PluginManager().create_instance(
        "Map to vJoy", InputType.JoystickAxis
    )
    action.vjoy_device_id = 1
    action.vjoy_input_id = out
    action.vjoy_input_type = InputType.JoystickAxis
    profile.library.add_action(action)
    _item(profile, axis).add_item_binding().root_action.insert_action(
        action, "children"
    )
    return action


def _hand_added(profile: Profile, axis: int, tag: str = "Description") -> Any:  # noqa: ANN401
    action = plugin_manager.PluginManager().create_instance(tag, InputType.JoystickAxis)
    profile.library.add_action(action)
    item = _item(profile, axis)
    item.action_sequences[0].root_action.insert_action(action, "children")
    return action


def _root(profile: Profile, axis: int, index: int = 0) -> Any:  # noqa: ANN401
    return _item(profile, axis).action_sequences[index].root_action


def _press(button: int) -> list[Event]:
    return [Event(InputType.JoystickButton, button, STICK, "Default", is_pressed=True)]


def _key(name: str) -> list[Event]:
    key = key_from_name(name)
    return [
        Event(
            InputType.Keyboard,
            (key.scan_code, key.is_extended),
            uuid.UUID(int=0),
            "Default",
            is_pressed=True,
        )
    ]


def _feed(events: list[Event]) -> None:
    """Events into the input modules' gate, as the input thread sends them."""
    runtime: Any = InputModuleRuntime()
    for event in events:
        if event.event_type == InputType.Keyboard:
            runtime._on_key(event)
        else:
            runtime._on_hid(event)
    QtCore.QCoreApplication.processEvents()


def _capture(window: Any, events: list[Event]) -> bool:  # noqa: ANN401
    """Press…, then the presses: True when one was taken."""
    done: list[bool] = []
    window.captureDone.connect(done.append)
    window.startCapture()
    assert window.capturing
    _feed(events)
    window.captureDone.disconnect(done.append)
    return done == [True]


# --- Save writes the right tree -----------------------------------------------


def test_precision_off_writes_sensitivity_then_the_outputs(page: Page) -> None:
    layout, profile = page
    out = _vjoy(profile, 1, 1)
    window = _window(layout)
    assert window.title == f"Sensitivity — {NAME} · X Axis" or window.title.startswith(
        f"Sensitivity — {NAME} · "
    )
    window.setNormalCurvature(40)
    window.setNormalOutput(80)
    steps = len(layout._undo)
    assert window.save()
    root = _root(profile, 1)
    assert [a.tag for a in root.children] == ["axis-sensitivity", "map-to-vjoy"]
    assert root.children[1] is out
    normal = root.children[0]
    assert (normal.curvature, normal.output_range) == (40, 80)
    assert normal.action_label == "Normal"
    assert len(_item(profile, 1).action_sequences) == 1
    # One Undo step, on the page's Undo (S127).
    assert len(layout._undo) == steps + 1
    assert layout._undo[-1]["label"].startswith("Sensitivity of ")


def test_precision_held_writes_a_pressed_condition(page: Page) -> None:
    layout, profile = page
    out = _vjoy(profile, 1, 1)
    window = _window(layout)
    window.setPrecisionOn(True)
    window.setPrecisionCurvature(60)
    window.setPrecisionOutput(30)
    assert _capture(window, _press(5))
    assert window.canSave
    assert window.save()
    root = _root(profile, 1)
    assert [a.tag for a in root.children] == ["condition", "map-to-vjoy"]
    assert root.children[1] is out
    cond = root.children[0]
    assert cond.action_label == "Precision"
    found = recognise(root)
    assert found is not None
    assert found["test"] == "pressed"
    assert found["condition_input"]["input_id"] == 5
    assert found["condition_input"]["device_uuid"] == STICK
    assert (found["precision"].curvature, found["precision"].output_range) == (60, 30)
    assert (found["normal"].curvature, found["normal"].output_range) == (0, 100)
    assert found["precision"].action_label == "Precision"


def test_precision_switched_writes_a_switched_on_test_that_survives_xml(
    page: Page,
) -> None:
    layout, profile = page
    _vjoy(profile, 1, 1)
    window = _window(layout)
    window.setPrecisionOn(True)
    _capture(window, _press(2))
    window.setWorks("switched")
    assert window.save()
    found = recognise(_root(profile, 1))
    assert found is not None and found["test"] == "switched"
    # Undo then Redo plays the XML copies: the test is kept.
    layout.undo()
    assert recognise(_root(profile, 1)) is None
    layout.redo()
    again = recognise(_root(profile, 1))
    assert again is not None and again["test"] == "switched"


def test_a_key_as_the_precision_button(page: Page) -> None:
    layout, profile = page
    window = _window(layout)
    window.setPrecisionOn(True)
    assert _capture(window, _key("f"))
    assert window.buttonText
    assert window.save()
    found = recognise(_root(profile, 1))
    assert found is not None and found["condition_input"]["kind"] == "key"


def test_save_is_one_undo_step_and_undo_puts_the_axis_back(page: Page) -> None:
    layout, profile = page
    out = _vjoy(profile, 1, 1)
    window = _window(layout)
    window.setPrecisionOn(True)
    _capture(window, _press(5))
    assert window.save()
    layout.undo()
    root = _root(profile, 1)
    assert [a.tag for a in root.children] == ["map-to-vjoy"]
    assert root.children[0].id == out.id


# --- Read-back (S157) ---------------------------------------------------------


@pytest.mark.parametrize("works", ["held", "switched"])
def test_reopen_reads_each_shape_back(page: Page, works: str) -> None:
    layout, profile = page
    _vjoy(profile, 1, 1)
    window = _window(layout)
    window.setShape("one-end")
    window.setGentleEnd("end")
    window.setNormalCurvature(20)
    window.setNormalOutput(90)
    window.setPrecisionOn(True)
    window.setPrecisionCurvature(70)
    window.setPrecisionOutput(40)
    _capture(window, _press(5))
    window.setWorks(works)
    assert window.save()
    again = _window(layout)
    assert again.hasSensitivity
    assert (again.shape, again.gentleEnd) == ("one-end", "end")
    assert (again.normalCurvature, again.normalOutput) == (20, 90)
    assert again.precisionOn
    assert (again.precisionCurvature, again.precisionOutput) == (70, 40)
    assert again.works == works
    assert again.buttonText == window.buttonText
    assert not again.dirty


def test_reopen_precision_off_shape(page: Page) -> None:
    layout, profile = page
    window = _window(layout)
    window.quickPick("normal", "Gentle")
    assert window.save()
    again = _window(layout)
    assert again.hasSensitivity and not again.precisionOn
    assert (again.normalCurvature, again.normalOutput) == (40, 100)


def test_an_axis_without_pieces_opens_with_the_defaults(page: Page) -> None:
    layout, profile = page
    _vjoy(profile, 1, 1)
    window = _window(layout)
    assert not window.hasSensitivity
    assert (window.shape, window.normalCurvature, window.normalOutput) == (
        "center",
        0,
        100,
    )
    assert not window.precisionOn
    assert window.otherActions and window.otherActions[0].startswith("Map to vJoy")


# --- Outputs and hand-added actions kept --------------------------------------


def test_outputs_and_hand_added_actions_keep_their_order_and_are_named(
    page: Page,
) -> None:
    layout, profile = page
    out = _vjoy(profile, 1, 1)
    extra = _hand_added(profile, 1)
    window = _window(layout)
    assert len(window.otherActions) == 2
    assert window.save()
    # Save again with Precision on: the same outputs, in order, once.
    window.setPrecisionOn(True)
    _capture(window, _press(1))
    assert window.save()
    root = _root(profile, 1)
    assert [a.id for a in root.children[1:]] == [out.id, extra.id]
    assert len(window.otherActions) == 2
    lines = window.writesLines
    assert lines[0].startswith("Condition: ")
    assert lines[-2:] == window.otherActions


def test_a_condition_that_is_not_the_windows_is_kept_as_another_action(
    page: Page,
) -> None:
    layout, profile = page
    _vjoy(profile, 1, 1)
    window = _window(layout)
    window.setPrecisionOn(True)
    _capture(window, _press(5))
    assert window.save()
    # A hand-added second action in TRUE: no longer the window's shape.
    root = _root(profile, 1)
    cond = root.children[0]
    other = plugin_manager.PluginManager().create_instance(
        "Description", InputType.JoystickAxis
    )
    profile.library.add_action(other)
    cond.insert_action(other, "true")
    again = _window(layout)
    assert not again.hasSensitivity
    assert again.save()
    root = _root(profile, 1)
    assert [a.tag for a in root.children] == [
        "axis-sensitivity",
        "condition",
        "map-to-vjoy",
    ]


def test_the_precision_buttons_own_binding_is_never_touched(page: Page) -> None:
    layout, profile = page
    button = profile.get_input_item(
        STICK, InputType.JoystickButton, 5, "Default", create_if_missing=True
    )
    action = plugin_manager.PluginManager().create_instance(
        "Description", InputType.JoystickButton
    )
    profile.library.add_action(action)
    button.add_item_binding().root_action.insert_action(action, "children")
    before = profile.library.snapshot(button)
    window = _window(layout)
    window.setPrecisionOn(True)
    _capture(window, _press(5))
    assert window.save()
    assert profile.library.snapshot(button) == before


# --- Remove (S159) ------------------------------------------------------------


def test_remove_takes_out_the_pieces_and_keeps_the_rest(page: Page) -> None:
    layout, profile = page
    out = _vjoy(profile, 1, 1)
    window = _window(layout)
    window.setPrecisionOn(True)
    _capture(window, _press(5))
    assert window.save()
    steps = len(layout._undo)
    assert window.remove()
    root = _root(profile, 1)
    assert [a.id for a in root.children] == [out.id]
    assert len(layout._undo) == steps + 1
    assert not window.hasSensitivity
    # The pieces left the library.
    assert all(
        a.tag not in ("axis-sensitivity", "condition")
        for a in profile.library._actions.values()
    )
    layout.undo()
    assert recognise(_root(profile, 1)) is not None


def test_remove_on_an_axis_with_only_the_pieces_drops_the_binding(
    page: Page,
) -> None:
    layout, profile = page
    window = _window(layout)
    assert window.save()
    assert window.remove()
    assert _item(profile, 1).action_sequences == []


# --- Also use for (S156) ------------------------------------------------------


def test_also_use_for_shares_the_same_actions_one_step_per_axis(page: Page) -> None:
    layout, profile = page
    _vjoy(profile, 1, 1)
    _vjoy(profile, 2, 2)
    window = _window(layout)
    keys = [row["key"] for row in window.alsoAxes]
    assert keys == [Y, Z]
    assert not any(row["ticked"] for row in window.alsoAxes)
    window.setAlsoAxis(Y, True)
    window.setPrecisionOn(True)
    _capture(window, _press(5))
    steps = len(layout._undo)
    assert window.save()
    assert len(layout._undo) == steps + 2
    x, y = recognise(_root(profile, 1)), recognise(_root(profile, 2))
    assert x is not None and y is not None
    assert x["normal"] is y["normal"]
    assert x["precision"] is y["precision"]
    # Each axis keeps its own output.
    assert x["others"][0].vjoy_input_id == 1
    assert y["others"][0].vjoy_input_id == 2
    # Read back: Y is ticked, Z isn't.
    again = _window(layout)
    ticks = {row["key"]: row["ticked"] for row in again.alsoAxes}
    assert ticks == {Y: True, Z: False}


# --- Quick picks, graph, half-way ---------------------------------------------


@pytest.mark.parametrize(
    ("name", "values"),
    [
        ("Linear", (0, 100)),
        ("Gentle", (40, 100)),
        ("Very gentle", (80, 100)),
        ("Half speed", (0, 50)),
    ],
)
def test_quick_picks_fill_the_curve_they_sit_by(
    page: Page, name: str, values: tuple[int, int]
) -> None:
    layout, _profile = page
    window = _window(layout)
    window.setNormalCurvature(10)
    window.setNormalOutput(70)
    window.setPrecisionCurvature(10)
    window.setPrecisionOutput(70)
    window.quickPick("precision", name)
    assert (window.precisionCurvature, window.precisionOutput) == values
    assert (window.normalCurvature, window.normalOutput) == (10, 70)
    window.quickPick("normal", name)
    assert (window.normalCurvature, window.normalOutput) == values


def test_values_are_set_to_their_nearest_end(page: Page) -> None:
    layout, _profile = page
    window = _window(layout)
    window.setNormalCurvature(500)
    window.setNormalOutput(1)
    assert (window.normalCurvature, window.normalOutput) == (90, 10)


def test_graph_lines_are_101_samples_of_the_formula(page: Page) -> None:
    layout, _profile = page
    window = _window(layout)
    window.setNormalCurvature(40)
    window.setNormalOutput(80)
    window.setPrecisionCurvature(60)
    window.setPrecisionOutput(30)
    normal, precision = window.graphNormal, window.graphPrecision
    assert len(normal) == len(precision) == 101
    for i in (0, 25, 50, 75, 100):
        x = -1.0 + 2.0 * i / 100

        def f(t: float, k: float) -> float:
            return (1 - k) * t + k * t**3

        assert normal[i] == pytest.approx(0.8 * f(x, 0.4))
        assert precision[i] == pytest.approx(0.3 * f(x, 0.6))
    assert normal[i] == pytest.approx(sensitivity(1.0, curvature=40, output_range=80))


def test_halfway_readout(page: Page) -> None:
    layout, _profile = page
    window = _window(layout)
    assert window.halfwayText == "Half-way gives 50 % output (Normal)"
    window.setNormalCurvature(40)  # 0.6*0.5 + 0.4*0.125 = 0.35
    window.setPrecisionOn(True)
    window.setPrecisionOutput(50)  # 0.25
    assert window.halfwayText == (
        "Half-way gives 35 % output (Normal) · 25 % (Precision)"
    )


# --- Refused saves --------------------------------------------------------------


def test_save_is_refused_while_running(
    page: Page, monkeypatch: pytest.MonkeyPatch
) -> None:
    layout, profile = page
    _vjoy(profile, 1, 1)
    window = _window(layout)
    monkeypatch.setattr(run_scope, "running", lambda: True)
    window.refresh()
    assert window.running
    assert not window.canSave
    assert window.saveProblem == "Profile running: stop it to edit"
    steps = len(layout._undo)
    assert not window.save()
    assert not window.remove()
    assert [a.tag for a in _root(profile, 1).children] == ["map-to-vjoy"]
    assert len(layout._undo) == steps


def test_save_needs_a_button_when_precision_is_on(page: Page) -> None:
    layout, profile = page
    window = _window(layout)
    window.setPrecisionOn(True)
    assert not window.canSave
    assert window.saveProblem == "Press… to set the precision button."
    assert not window.save()
    assert not _item(profile, 1).action_sequences


def test_an_unclaimed_button_is_not_heard_a_claimed_one_is(page: Page) -> None:
    """S158: Press… listens to the input modules' feed only."""
    layout, _profile = page
    window = _window(layout)
    window.setPrecisionOn(True)
    window.startCapture()
    _feed(_press(7))
    assert window.capturing
    assert window.buttonText == ""
    assert window.saveProblem == "Press… to set the precision button."
    # A release, an axis and a hat are not taken either.
    _feed(
        [
            Event(InputType.JoystickButton, 5, STICK, "Default", is_pressed=False),
            Event(InputType.JoystickAxis, 1, STICK, "Default", value=0.5),
        ]
    )
    assert window.capturing
    done: list[bool] = []
    window.captureDone.connect(done.append)
    _feed(_press(5))
    assert done == [True]
    assert not window.capturing
    assert window.buttonText
    assert window.canSave
    assert window.save()


def test_a_key_is_taken(page: Page) -> None:
    layout, _profile = page
    window = _window(layout)
    assert _capture(window, _key("f"))
    assert window.buttonText == key_from_name("f").name


def test_esc_is_never_taken_and_cancel_keeps_the_button(page: Page) -> None:
    """Esc held is caught by the window (its UI tests); here: an Esc press
    on the feed is not taken, and cancelCapture keeps the old button."""
    layout, _profile = page
    window = _window(layout)
    assert _capture(window, _press(5))
    text = window.buttonText
    done: list[bool] = []
    window.captureDone.connect(done.append)
    window.startCapture()
    _feed(_key("esc"))
    assert window.capturing and done == []
    window.cancelCapture()
    assert not window.capturing
    assert done == [False]
    assert window.buttonText == text


def test_cancel_capture_ends_it(page: Page) -> None:
    layout, _profile = page
    window = _window(layout)
    done: list[bool] = []
    window.captureDone.connect(done.append)
    window.startCapture()
    window.cancelCapture()
    assert not window.capturing and done == [False]
    _feed(_press(5))
    assert window.buttonText == ""


def test_an_open_pane_without_changes_is_closed_before_save(page: Page) -> None:
    layout, profile = page
    _vjoy(profile, 1, 1)
    layout.beginPane(X, 0)
    window = _window(layout)
    # No changes in the pane: it is closed and the save goes ahead.
    assert window.save()
    assert layout.paneModel is None


# --- Live -----------------------------------------------------------------------


def test_live_dot_follows_this_axis_only(page: Page) -> None:
    layout, _profile = page
    window = _window(layout)
    assert math.isnan(window.liveValue)
    window._on_event(Event(InputType.JoystickAxis, 2, STICK, "Default", value=0.9))
    window._on_event(Event(InputType.JoystickAxis, 1, STICK, "Default", value=0.25))
    window._flush_live()
    assert window.liveValue == pytest.approx(0.25)


def test_precision_live_reads_the_button_while_running(
    page: Page, monkeypatch: pytest.MonkeyPatch
) -> None:
    from gremlin.modules import inputs

    layout, _profile = page
    window = _window(layout)
    window.setPrecisionOn(True)
    _capture(window, _press(5))
    assert window.precisionLive == ""
    pressed = {"on": True}
    monkeypatch.setattr(inputs, "button_pressed", lambda guid, n: pressed["on"])
    monkeypatch.setattr(run_scope, "running", lambda: True)
    window.refresh()
    assert window.precisionLive == "on"
    pressed["on"] = False
    window._poll_precision()
    assert window.precisionLive == "off"
    monkeypatch.setattr(run_scope, "running", lambda: False)
    window.refresh()
    assert window.precisionLive == ""


def test_running_follows_run_start_and_stop_live(
    page: Page, monkeypatch: pytest.MonkeyPatch
) -> None:
    """No refresh() call: the Run signals alone switch Save off and on and
    start the Precision on/off reading (S155, S160)."""
    from gremlin import code_runner
    from gremlin.modules import inputs

    layout, _profile = page
    window = _window(layout)
    window.setPrecisionOn(True)
    _capture(window, _press(5))
    monkeypatch.setattr(inputs, "button_pressed", lambda guid, n: True)
    seen: list[bool] = []
    window.runningChanged.connect(lambda: seen.append(window.running))
    control = code_runner.run_control()

    monkeypatch.setattr(run_scope, "running", lambda: True)
    control.runStarted.emit(True, "")
    QtCore.QCoreApplication.processEvents()
    assert window.running and not window.canSave
    assert window.saveProblem == "Profile running: stop it to edit"
    assert window.precisionLive == "on"
    assert window._poll.isActive()

    monkeypatch.setattr(run_scope, "running", lambda: False)
    control.runStopped.emit()
    QtCore.QCoreApplication.processEvents()
    assert not window.running and window.canSave
    assert window.precisionLive == ""
    assert not window._poll.isActive()
    assert seen == [True, False]


def test_a_pane_with_changes_refuses_and_says_so_until_it_closes(
    page: Page,
) -> None:
    """Save and Remove wait for an action editor with unsaved changes on
    the axis; saveProblem says so and clears when the pane closes (6a)."""
    layout, profile = page
    _vjoy(profile, 1, 1)
    window = _window(layout)
    assert window.save()
    layout.beginPane(X, 0)
    shadow = layout._pane_shadow
    shadow.action_sequences[0].root_action.children[-1].vjoy_input_id = 4
    assert layout.paneDirty()
    steps = len(layout._undo)
    window.setNormalCurvature(30)
    assert window.saveProblem == ""
    assert not window.save()
    assert window.saveProblem == "Close the action editor on this axis first."
    assert not window.canSave
    assert not window.remove()
    assert window.saveProblem == "Close the action editor on this axis first."
    assert len(layout._undo) == steps
    assert layout.paneModel is not None
    seen: list[str] = []
    window.changed.connect(lambda: seen.append(window.saveProblem))
    layout.endPane()
    assert window.saveProblem == ""
    assert window.canSave
    assert seen and seen[-1] == ""
    assert window.save()
    found = recognise(_root(profile, 1))
    assert found is not None and found["normal"].curvature == 30
