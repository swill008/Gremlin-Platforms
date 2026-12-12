# -*- coding: utf-8; -*-
# SPDX-License-Identifier: GPL-3.0-only

"""The Sensitivity window's model (SensitivityWindowModel) on the Device
Bindings page's real model: read-back of its own shapes, Save writes the
right action tree as one Undo step per axis with the outputs kept in order,
hand-added actions kept and named, Remove, Also use for shares the same
actions, Start from picks, Press… hears claimed buttons and keys only, Save refused
while running and without a button,
graph values and the Stick at table.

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
import qt_app  # pyright: ignore[reportMissingImports]  (test/)
import shiboken6
from PySide6 import QtCore
from rust_response_curve import editor as _ed  # pyright: ignore[reportMissingImports]
from rust_sensitivity import (  # pyright: ignore[reportMissingImports]  (test/)
    SensitivityWindowModel,
)

from gremlin import history_modules, plugin_manager, run_scope, shared_state
from gremlin.axis_shaping import CURVATURE_MAX, CURVATURE_MIN, sensitivity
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
    app = qt_app.app()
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
    from gremlin.modules import hardware
    from gremlin.ui import rust_install
    from test.unit.hardware_page_helper import HardwarePage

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
    monkeypatch.setattr(hardware, "device_info", lambda guid: _device())
    monkeypatch.setattr(
        rust_install._HardwareBackend, "mapping_name", lambda self, g, k, h: None
    )
    monkeypatch.setattr(
        history_modules, "note_write", lambda path, text, old=None: None
    )
    monkeypatch.setattr(run_scope, "running", lambda: False)
    store.discard_pending()
    saved = shared_state.current_profile
    profile = Profile()
    shared_state.current_profile = profile
    model = HardwarePage()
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
    window = SensitivityWindowModel()
    _WINDOWS.append(window)
    window.layout = layout.model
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
    assert layout.lastChange.startswith("Last change: Sensitivity of ")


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


# --- Outputs and hand-added actions kept --------------------------------------


def test_outputs_and_hand_added_actions_keep_their_order_and_are_named(
    page: Page,
) -> None:
    layout, profile = page
    out = _vjoy(profile, 1, 1)
    extra = _hand_added(profile, 1)
    window = _window(layout)
    assert window.save()
    # Save again with Precision on: the same outputs, in order, once.
    window.setPrecisionOn(True)
    _capture(window, _press(1))
    assert window.save()
    root = _root(profile, 1)
    assert [a.id for a in root.children[1:]] == [out.id, extra.id]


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


# --- Start from picks, graph, Stick at table ---------------------------------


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
    assert (window.normalCurvature, window.normalOutput) == (CURVATURE_MAX, 10)
    window.setPrecisionCurvature(-500)
    assert window.precisionCurvature == CURVATURE_MIN
    # Gripe 9: the range is MATH's, both ways the same (-100..+100).
    assert (CURVATURE_MIN, CURVATURE_MAX) == (-100, 100)
    window.setNormalCurvature(-100)
    assert window.normalCurvature == -100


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


def test_stick_at_table_center(page: Page) -> None:
    """S155: output % at 25/50/75/100 % of the stick; the Precision row only
    with Precision mode on (replaces the half-way readout)."""
    layout, _profile = page
    window = _window(layout)
    # Round 7: the Precision row is always there (QML greys it when off).
    assert window.stickTable == [
        {"name": "Normal", "curve": "normal", "values": [25, 50, 75, 100]},
        {"name": "Precision", "curve": "precision", "values": [25, 50, 75, 100]},
    ]
    assert not window.precisionOn
    window.setNormalCurvature(40)  # 0.6*0.5 + 0.4*0.125 = 0.35
    window.setPrecisionOn(True)
    window.setPrecisionOutput(50)
    rows = window.stickTable
    assert [r["name"] for r in rows] == ["Normal", "Precision"]
    assert rows[0]["values"][1] == 35
    assert rows[1] == {
        "name": "Precision",
        "curve": "precision",
        "values": [13, 25, 38, 50],
    }
    assert not hasattr(window, "halfwayText")


def test_stick_at_table_one_end_counts_from_the_rest_end(page: Page) -> None:
    layout, _profile = page
    window = _window(layout)
    window.setShape("one-end")
    assert window.stickTable[0]["values"] == [25, 50, 75, 100]
    window.setNormalOutput(50)
    assert window.stickTable[0]["values"] == [13, 25, 38, 50]
    window.setNormalOutput(100)
    window.setNormalCurvature(80)
    # x = -1 + 2p; output (y + 1) / 2 from the rest end.
    want = [
        int(
            round(
                (
                    sensitivity(
                        -1 + 2 * p, curvature=80, output_range=100, shape="one-end"
                    )
                    + 1
                )
                / 2
                * 100
            )
        )
        for p in (0.25, 0.5, 0.75, 1.0)
    ]
    assert window.stickTable[0]["values"] == want


def test_the_matching_quick_pick_is_named(page: Page) -> None:
    layout, _profile = page
    window = _window(layout)
    assert window.normalPick == "Linear"
    assert window.precisionPick == "Linear"
    window.quickPick("normal", "Very gentle")
    window.quickPick("precision", "Half speed")
    assert window.normalPick == "Very gentle"
    assert window.precisionPick == "Half speed"
    window.setNormalCurvature(81)
    assert window.normalPick == ""
    window.quickPick("normal", "Gentle")
    assert window.normalPick == "Gentle"


def test_no_writes_sentence_and_no_other_actions(page: Page) -> None:
    """Gripe 6: no "Save writes" and no "Also on this axis" (S155)."""
    layout, profile = page
    _vjoy(profile, 1, 1)
    window = _window(layout)
    assert not hasattr(window, "writesSentence")
    assert not hasattr(window, "otherActions")


def test_precision_tip_names_the_button_and_how_it_works(page: Page) -> None:
    """Gripe 10: the button and Hold/Toggle are the Output now tooltip."""
    layout, _profile = page
    window = _window(layout)
    assert window.precisionTip == ""
    window.setPrecisionOn(True)
    assert window.precisionTip == ""
    _capture(window, _press(5))
    button = window.buttonText
    assert button
    assert window.precisionTip == f"Precision button: {button} (hold)"
    window.setWorks("switched")
    assert window.precisionTip == f"Precision button: {button} (toggle)"
    window.setPrecisionOn(False)
    assert window.precisionTip == ""


def test_remove_is_one_undo_step_named_for_the_axis(page: Page) -> None:
    """Gripe 14: History / Undo reads "Remove sensitivity of <axis>"."""
    layout, _profile = page
    window = _window(layout)
    assert window.save()
    name = window._item(X).choice_label
    assert name
    assert window.remove()
    assert layout.lastChange == f"Last change: Remove sensitivity of {name}"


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


def test_output_tip_text_follows_the_live_value(page: Page) -> None:
    layout, profile = page
    _other(profile, 1, "Description")
    window = _window(layout)
    ticks: list[int] = []
    window.liveChanged.connect(lambda: ticks.append(1))
    assert window.outputTip == ""  # no live value
    window._on_event(Event(InputType.JoystickAxis, 1, STICK, "Default", value=0.25))
    window._flush_live()
    assert ticks
    pct = round(window.outputNow * 100)
    # No Precision button set: no Precision part; nothing left out.
    assert window.outputTip == f"Output {pct} %"
    window.setPrecisionOn(True)
    window.setWorks("switched")
    _capture(window, _press(5))
    window._flush_live()
    assert window.precisionLive == "off"
    pct = round(window.outputNow * 100)
    assert window.outputTip == f"Output {pct} %  ·  Precision off"


def test_output_tip_names_what_is_left_out(page: Page) -> None:
    layout, profile = page
    _other(profile, 1, "Description")
    _hand_added(profile, 1, "Response Curve")
    window = _window(layout)
    assert window.leftOut == ["Response Curve"]
    window._on_event(Event(InputType.JoystickAxis, 1, STICK, "Default", value=0.25))
    window._flush_live()
    pct = round(window.outputNow * 100)
    assert window.outputTip == f"Output {pct} %  ·  before Response Curve"


def test_precision_live_reads_the_button_while_running(
    page: Page, monkeypatch: pytest.MonkeyPatch
) -> None:
    from gremlin.modules import inputs

    layout, _profile = page
    window = _window(layout)
    window.setPrecisionOn(True)
    window.setWorks("switched")
    _capture(window, _press(5))
    # Run off: the window's own preview (off at first).
    assert window.precisionLive == "off"
    assert window.previewing
    real = {"on": True}
    monkeypatch.setattr(inputs, "button_switched_on", lambda guid, n: real["on"])
    monkeypatch.setattr(run_scope, "running", lambda: True)
    window.refresh()
    assert window.precisionLive == "on"
    assert not window.previewing
    real["on"] = False
    window._poll_precision()
    assert window.precisionLive == "off"
    monkeypatch.setattr(run_scope, "running", lambda: False)
    real["on"] = True
    window.refresh()
    # Back to the preview: the real state is not read.
    assert window.precisionLive == "off"
    assert window.previewing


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
    # Run off, While held: the preview reads the button on (S160).
    assert window.precisionLive == "on"
    assert window.previewing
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


# --- Preview with Run off (S160) ------------------------------------------------


def _release(button: int) -> list[Event]:
    return [Event(InputType.JoystickButton, button, STICK, "Default", is_pressed=False)]


def test_preview_held_reads_the_button_with_run_off(
    page: Page, monkeypatch: pytest.MonkeyPatch
) -> None:
    from gremlin.modules import inputs

    layout, _profile = page
    window = _window(layout)
    assert window.precisionLive == "" and not window.previewing
    window.setPrecisionOn(True)
    assert window.precisionLive == ""  # no button yet
    pressed = {"on": False}
    monkeypatch.setattr(inputs, "button_pressed", lambda guid, n: pressed["on"])
    assert _capture(window, _press(5))
    assert window.precisionLive == "off"
    assert window.previewing
    assert window._poll.isActive()
    pressed["on"] = True
    window._poll_precision()
    assert window.precisionLive == "on"
    pressed["on"] = False
    window._poll_precision()
    assert window.precisionLive == "off"
    window.setPrecisionOn(False)
    assert window.precisionLive == "" and not window.previewing


def test_preview_held_reads_a_key_with_run_off(
    page: Page, monkeypatch: pytest.MonkeyPatch
) -> None:
    from gremlin.modules import inputs

    layout, _profile = page
    window = _window(layout)
    window.setPrecisionOn(True)
    monkeypatch.setattr(inputs, "key_pressed", lambda key: True)
    assert _capture(window, _key("f"))
    assert window.precisionLive == "on"


def test_preview_press_on_press_off_flips_on_each_press(
    page: Page, monkeypatch: pytest.MonkeyPatch
) -> None:
    from gremlin.modules import inputs

    asked: list[object] = []
    monkeypatch.setattr(
        inputs, "button_switched_on", lambda *a: asked.append(a) or True
    )
    layout, _profile = page
    window = _window(layout)
    window.setPrecisionOn(True)
    window.setWorks("switched")
    assert _capture(window, _press(5))
    # The capturing press is never a flip.
    assert window.precisionLive == "off"
    _feed(_press(5))
    assert window.precisionLive == "on"
    _feed(_release(5))
    assert window.precisionLive == "on"
    _feed(_press(2))  # another claimed button: no flip
    assert window.precisionLive == "on"
    _feed(_press(5))
    assert window.precisionLive == "off"
    _feed(_press(5))
    assert window.precisionLive == "on"
    # Works changed: the preview goes off.
    window.setWorks("held")
    window.setWorks("switched")
    assert window.precisionLive == "off"
    _feed(_press(5))
    assert window.precisionLive == "on"
    # Opened again: off; the real switched-on state is never read.
    window.open(X)
    window.setPrecisionOn(True)
    window.setWorks("switched")
    _capture(window, _press(5))
    assert window.precisionLive == "off"
    assert asked == []


def test_preview_press_on_press_off_with_a_key(page: Page) -> None:
    layout, _profile = page
    window = _window(layout)
    window.setPrecisionOn(True)
    window.setWorks("switched")
    assert _capture(window, _key("f"))
    assert window.precisionLive == "off"
    _feed(_key("g"))
    assert window.precisionLive == "off"
    _feed(_key("f"))
    assert window.precisionLive == "on"
    # A new button: off again.
    assert _capture(window, _press(5))
    assert window.precisionLive == "off"


def test_no_flip_while_running(page: Page, monkeypatch: pytest.MonkeyPatch) -> None:
    from gremlin.modules import inputs

    layout, _profile = page
    window = _window(layout)
    window.setPrecisionOn(True)
    window.setWorks("switched")
    _capture(window, _press(5))
    monkeypatch.setattr(inputs, "button_switched_on", lambda *a: False)
    monkeypatch.setattr(run_scope, "running", lambda: True)
    window.refresh()
    _feed(_press(5))
    assert window.precisionLive == "off"
    monkeypatch.setattr(run_scope, "running", lambda: False)
    window.refresh()
    assert window.precisionLive == "off"


# --- Output now and the actions left out ----------------------------------------


def _live(window: Any, value: float) -> None:  # noqa: ANN401
    window._on_event(Event(InputType.JoystickAxis, 1, STICK, "Default", value=value))
    window._flush_live()


def test_output_now_follows_the_curve_in_use(page: Page) -> None:
    layout, _profile = page
    window = _window(layout)
    assert math.isnan(window.outputNow)
    window.setNormalCurvature(40)
    window.setNormalOutput(80)
    _live(window, 0.5)
    assert window.outputNow == pytest.approx(
        sensitivity(0.5, curvature=40, output_range=80)
    )
    window.setPrecisionOn(True)
    window.setPrecisionOutput(30)
    window.setWorks("switched")
    _capture(window, _press(5))
    seen: list[float] = []
    window.liveChanged.connect(lambda: seen.append(window.outputNow))
    _feed(_press(5))
    assert window.precisionLive == "on"
    assert window.outputNow == pytest.approx(
        sensitivity(0.5, curvature=0, output_range=30)
    )
    assert seen and seen[-1] == pytest.approx(0.15)
    # Unsaved edits count at once.
    window.setPrecisionOutput(60)
    assert window.outputNow == pytest.approx(0.3)


def _other(profile: Profile, axis: int, tag: str) -> Any:  # noqa: ANN401
    action = plugin_manager.PluginManager().create_instance(tag, InputType.JoystickAxis)
    profile.library.add_action(action)
    _item(profile, axis).add_item_binding().root_action.insert_action(
        action, "children"
    )
    return action


def test_left_out_names_other_actions_that_change_the_value(page: Page) -> None:
    from gremlin.types import AxisMode

    layout, profile = page
    out = _vjoy(profile, 1, 1)
    _other(profile, 1, "Description")
    window = _window(layout)
    assert window.leftOut == []
    # After the output (a lone first Response Curve would be the window's).
    _hand_added(profile, 1, "Response Curve")
    window = _window(layout)
    assert window.leftOut == ["Response Curve"]
    out.axis_mode = AxisMode.Relative
    window = _window(layout)
    assert window.leftOut == ["Map to vJoy", "Response Curve"]
    # The window's own pieces are never named.
    assert window.save()
    window = _window(layout)
    assert window.hasSensitivity
    assert window.leftOut == ["Map to vJoy", "Response Curve"]


# --- Basic / Advanced (Response Curve) curves (05 S155-S157, section F) ---------


@pytest.fixture
def shape(monkeypatch: pytest.MonkeyPatch) -> None:
    """The Response Curve slot in recognise(), stubbed here only while it has
    not landed."""
    from gremlin import sensitivity_shape

    probe = SimpleNamespace(
        children=[SimpleNamespace(tag="response-curve")], tag="root"
    )
    if sensitivity_shape.recognise(probe) is None:
        real_tag = sensitivity_shape._tag

        def tag(action: object) -> str:
            found = real_tag(action)
            return "axis-sensitivity" if found == "response-curve" else found

        monkeypatch.setattr(sensitivity_shape, "_tag", tag)


def _profile_xml(profile: Profile) -> str:
    from xml.etree import ElementTree

    item = _item(profile, 1)
    return "".join(
        ElementTree.tostring(seq.root_action.to_xml(keep_invalid=True), "unicode")
        for seq in item.action_sequences
    )


def test_kind_switch_converts_through_points(page: Page, shape: None) -> None:
    from action_plugins.response_curve import response_value

    layout, _profile = page
    window = _window(layout)
    assert (window.normalKind, window.precisionKind) == ("basic", "basic")
    assert _ed(window.normalCurveEditor) is None
    window.setNormalCurvature(40)
    window.setNormalOutput(80)
    assert window.setKind("normal", "advanced")
    assert window.normalKind == "advanced"
    assert window.dirty
    editor = _ed(window.normalCurveEditor)
    assert editor is not None
    assert editor.curveType == "Cubic Bezier Spline"
    data = window._advanced["normal"]
    assert [round(p.center.x, 6) for p in data.curve.control_points()] == [
        -1.0,
        0.0,
        1.0,
    ]
    assert data.deadzone == [-1.0, 0.0, 0.0, 1.0]
    # Through the points: the graph follows the Basic curve closely.
    for i in (0, 20, 50, 80, 100):
        x = -1 + i / 50
        assert window.graphNormal[i] == pytest.approx(
            sensitivity(x, curvature=40, output_range=80), abs=0.005
        )
        assert window.graphNormal[i] == pytest.approx(response_value(data, x))
    assert window.normalPick == ""
    assert not window.setKind("normal", "sideways")
    # Back to Basic: the copy is kept (hidden), the Basic values are shown.
    assert window.setKind("normal", "basic")
    assert _ed(window.normalCurveEditor) is None
    assert window._advanced["normal"] is data
    assert (window.normalCurvature, window.normalOutput) == (40, 80)
    assert window.normalPick == ""
    assert window.graphNormal[75] == pytest.approx(
        sensitivity(0.5, curvature=40, output_range=80)
    )


def test_editing_the_advanced_curve_refreshes_the_window(
    page: Page, shape: None
) -> None:
    layout, profile = page
    _vjoy(profile, 1, 1)
    window = _window(layout)
    before = _profile_xml(profile)
    window.setKind("normal", "advanced")
    editor = _ed(window.normalCurveEditor)
    _live(window, 0.5)
    seen: list[str] = []
    window.changed.connect(lambda: seen.append("changed"))
    window.liveChanged.connect(lambda: seen.append("live"))
    # The middle point (x = 0) moved to 0.2; the curve at 0.5 follows it.
    editor.setControlPoint(0.0, 0.2, 1, False)
    assert window.dirty
    assert "changed" in seen and "live" in seen
    from action_plugins.response_curve import response_value

    now = response_value(window._advanced["normal"], 0.5)
    assert now != pytest.approx(0.5, abs=0.01)
    assert window.outputNow == pytest.approx(now)
    assert window.graphNormal[75] == pytest.approx(now)
    assert window.stickTable[0]["values"][1] == round(now * 100)
    editor.deadzone.centerHigh = 0.6
    # 0.5 is inside the center deadzone now: the curve at 0 (the moved
    # middle point).
    assert window.outputNow == pytest.approx(0.2, abs=1e-6)
    # Only the private copy changed: the profile is as it was (Cancel).
    assert _profile_xml(profile) == before
    seen.clear()
    # The editor's size is no edit: the window hears nothing (it was dirty
    # before; the model has no way to clear it, so what is checked is that no
    # change is announced).
    editor.setWidgetSize(300)
    assert "changed" not in seen


def test_save_writes_a_response_curve_and_reopen_reads_it_back(
    page: Page, shape: None
) -> None:
    from action_plugins.response_curve import response_value

    layout, profile = page
    out = _vjoy(profile, 1, 1)
    window = _window(layout)
    window.setKind("normal", "advanced")
    _ed(window.normalCurveEditor).setControlPoint(0.0, 0.2, 1, False)
    private = window._advanced["normal"]
    steps = len(layout._undo)
    assert window.save()
    assert len(layout._undo) == steps + 1
    root = _root(profile, 1)
    assert [a.tag for a in root.children] == ["response-curve", "map-to-vjoy"]
    assert root.children[1] is out
    written = root.children[0]
    assert written is not private
    assert written.action_label == "Normal"
    assert response_value(written, 0.0) == pytest.approx(0.2)
    # Read back: Advanced, on a copy, not the profile's action.
    assert window.normalKind == "advanced"
    assert window._advanced["normal"] is not written
    _ed(window.normalCurveEditor).setControlPoint(0.0, 0.7, 1, False)
    assert response_value(written, 0.0) == pytest.approx(0.2)
    assert "Response Curve" not in window.leftOut
    layout.undo()
    assert [a.tag for a in _root(profile, 1).children] == ["map-to-vjoy"]


def test_precision_advanced_in_the_condition(page: Page, shape: None) -> None:
    layout, profile = page
    _vjoy(profile, 1, 1)
    window = _window(layout)
    window.setPrecisionOn(True)
    _capture(window, _press(5))
    window.setPrecisionOutput(50)
    assert window.setKind("precision", "advanced")
    assert _ed(window.precisionCurveEditor) is not None
    assert _ed(window.normalCurveEditor) is None
    assert window.precisionPick == ""
    assert window.save()
    found = recognise(_root(profile, 1))
    assert found is not None
    assert found["precision"].tag == "response-curve"
    assert found["normal"].tag == "axis-sensitivity"
    assert window.precisionKind == "advanced" and window.normalKind == "basic"
    # The Precision curve in use gives Output now.
    window.setWorks("switched")
    _live(window, 1.0)
    _feed(_press(5))
    assert window.precisionLive == "on"
    assert window.outputNow == pytest.approx(0.5, abs=0.01)


def test_open_drops_an_unsaved_advanced_curve(page: Page, shape: None) -> None:
    layout, profile = page
    window = _window(layout)
    window.setKind("normal", "advanced")
    window.open(X)
    assert window.normalKind == "basic"
    assert _ed(window.normalCurveEditor) is None
    assert not _item(profile, 1).action_sequences


# --- Advanced editors: live dot, colours, the other curve (Round 3 L) ----------

NORMAL_HEX = "#3e65ff"
PRECISION_HEX = "#ff7f0e"


def test_advanced_editor_gets_the_live_value_and_its_colour(
    page: Page, shape: None
) -> None:
    from action_plugins.response_curve import response_value

    layout, _profile = page
    window = _window(layout)
    window.setKind("normal", "advanced")
    editor = _ed(window.normalCurveEditor)
    assert editor.curveColor == NORMAL_HEX
    assert editor.showUnchanged
    assert editor.extraCurves == []  # Precision mode off: no other curve
    assert editor.liveInUse
    assert math.isnan(editor.liveValue)
    _live(window, 0.5)
    assert editor.liveValue == pytest.approx(0.5)
    data = window._advanced["normal"]
    assert editor.liveOutput == pytest.approx(response_value(data, 0.5))
    _live(window, -0.25)
    assert editor.liveValue == pytest.approx(-0.25)


def test_precision_editor_in_use_follows_precision_live(
    page: Page, shape: None, monkeypatch: pytest.MonkeyPatch
) -> None:
    from gremlin.modules import inputs

    layout, _profile = page
    window = _window(layout)
    window.setPrecisionOn(True)
    pressed = {"on": False}
    monkeypatch.setattr(inputs, "button_pressed", lambda guid, n: pressed["on"])
    assert _capture(window, _press(5))
    window.setKind("normal", "advanced")
    window.setKind("precision", "advanced")
    normal, precision = _ed(window.normalCurveEditor), _ed(window.precisionCurveEditor)
    assert precision.curveColor == PRECISION_HEX
    assert normal.curveColor == NORMAL_HEX
    assert window.precisionLive == "off"
    assert normal.liveInUse and not precision.liveInUse
    pressed["on"] = True
    window._poll_precision()
    assert window.precisionLive == "on"
    assert precision.liveInUse and not normal.liveInUse
    _live(window, 0.75)
    # Both editors show the stick; the filled dot is on the one in use.
    assert normal.liveValue == pytest.approx(0.75)
    assert precision.liveValue == pytest.approx(0.75)


def test_extra_curve_is_the_other_curves_graph(page: Page, shape: None) -> None:
    layout, _profile = page
    window = _window(layout)
    window.setKind("normal", "advanced")
    editor = _ed(window.normalCurveEditor)
    window.setPrecisionOn(True)
    window.setPrecisionOutput(50)
    extra = editor.extraCurves
    assert len(extra) == 1
    assert extra[0]["color"] == PRECISION_HEX
    points = extra[0]["points"]
    assert len(points) == 101
    assert points[0][0] == pytest.approx(-1.0)
    assert points[100][0] == pytest.approx(1.0)
    assert [p[1] for p in points] == pytest.approx(window.graphPrecision)
    # The other curve follows edits in the window.
    window.setPrecisionOutput(30)
    assert [p[1] for p in editor.extraCurves[0]["points"]] == pytest.approx(
        window.graphPrecision
    )
    # And the Precision editor shows the Normal curve.
    window.setKind("precision", "advanced")
    other = _ed(window.precisionCurveEditor).extraCurves
    assert other[0]["color"] == NORMAL_HEX
    assert [p[1] for p in other[0]["points"]] == pytest.approx(window.graphNormal)
    window.setPrecisionOn(False)
    assert editor.extraCurves == []


# --- Gripe 1: the live value is there at open (input cache) -------------------


class _CachedAxis:
    def __init__(self, value: float, seen: bool) -> None:
        self.value = value
        self.seen = seen


class _CachedStick:
    def __init__(self, axes: dict[int, _CachedAxis]) -> None:
        self._axes = axes

    def axis(self, index: int) -> _CachedAxis:
        return self._axes[index]


@pytest.fixture
def cache(monkeypatch: pytest.MonkeyPatch) -> dict[int, _CachedAxis]:
    from gremlin import input_cache

    axes: dict[int, _CachedAxis] = {}
    monkeypatch.setitem(input_cache.Joystick.devices, STICK, _CachedStick(axes))
    return axes


def test_live_value_is_seeded_at_open_from_the_cache(
    page: Page, cache: dict[int, _CachedAxis]
) -> None:
    layout, _profile = page
    cache[1] = _CachedAxis(0.4, True)
    window = _window(layout)
    assert window.liveValue == pytest.approx(0.4)
    assert window.outputNow == pytest.approx(0.4)


def test_an_axis_never_seen_opens_without_a_live_value(
    page: Page, cache: dict[int, _CachedAxis]
) -> None:
    layout, _profile = page
    cache[1] = _CachedAxis(0.0, False)
    window = _window(layout)
    assert math.isnan(window.liveValue)
    assert math.isnan(window.outputNow)


def test_no_cached_device_opens_without_a_live_value(page: Page) -> None:
    from gremlin import input_cache

    layout, _profile = page
    assert STICK not in input_cache.Joystick.devices
    window = _window(layout)
    assert math.isnan(window.liveValue)


def test_an_unclaimed_axis_is_not_seeded(
    page: Page, cache: dict[int, _CachedAxis], monkeypatch: pytest.MonkeyPatch
) -> None:
    from gremlin.modules.ids import guid_key

    layout, _profile = page
    runtime: Any = InputModuleRuntime()
    claims = {guid_key(STICK): {"buttons": [1, 2, 5], "axes": [2, 3]}}
    monkeypatch.setattr(runtime, "_gate", (claims, set(), set()))
    cache[1] = _CachedAxis(0.4, True)
    window = _window(layout)
    assert math.isnan(window.liveValue)


def test_live_value_is_seeded_again_when_run_starts_or_stops(
    page: Page, cache: dict[int, _CachedAxis], monkeypatch: pytest.MonkeyPatch
) -> None:
    from gremlin import binding_summary

    layout, _profile = page
    cache[1] = _CachedAxis(0.0, False)
    window = _window(layout)
    assert math.isnan(window.liveValue)
    cache[1] = _CachedAxis(-0.6, True)
    monkeypatch.setattr(binding_summary, "editing_locked", lambda: True)
    window.refresh()
    assert window.liveValue == pytest.approx(-0.6)


# --- Round 5 V: window Undo/Redo of unsaved edits and the menu actions ---------


def _points(window: Any, curve: str = "normal") -> list[tuple[float, float]]:  # noqa: ANN401
    data = window._advanced[curve]
    return [
        (round(p.center.x, 6), round(p.center.y, 6))
        for p in data.curve.control_points()
    ]


def test_no_steps_at_open_and_a_commit_without_a_change_is_none(page: Page) -> None:
    layout, _profile = page
    window = _window(layout)
    assert not window.canUndo and not window.canRedo
    window.commitStep()
    assert not window.canUndo
    window.undo()
    window.redo()
    assert window.normalCurvature == 0


def test_a_drag_is_one_step_and_undo_redo_follow(page: Page) -> None:
    layout, profile = page
    window = _window(layout)
    before = _profile_xml(profile)
    heard: list[bool] = []
    window.historyChanged.connect(lambda: heard.append(True))
    for value in range(1, 41):
        window.setNormalCurvature(value)
    assert not window.canUndo
    window.commitStep()
    assert window.canUndo and not window.canRedo
    assert heard
    window.setNormalOutput(70)
    window.commitStep()
    window.undo()
    assert (window.normalCurvature, window.normalOutput) == (40, 100)
    assert window.dirty
    window.undo()
    assert (window.normalCurvature, window.normalOutput) == (0, 100)
    assert not window.dirty
    assert not window.canUndo and window.canRedo
    assert window.graphNormal[75] == pytest.approx(0.5)
    window.redo()
    window.redo()
    assert (window.normalCurvature, window.normalOutput) == (40, 70)
    assert window.dirty and not window.canRedo
    # Nothing reaches the profile before Save.
    assert _profile_xml(profile) == before


def test_undo_takes_an_uncommitted_change_first(page: Page) -> None:
    layout, _profile = page
    window = _window(layout)
    window.setNormalCurvature(30)
    window.undo()
    assert window.normalCurvature == 0
    window.redo()
    assert window.normalCurvature == 30


def test_a_new_step_clears_redo(page: Page) -> None:
    layout, _profile = page
    window = _window(layout)
    window.setNormalCurvature(30)
    window.commitStep()
    window.undo()
    assert window.canRedo
    window.setNormalOutput(60)
    window.commitStep()
    assert not window.canRedo


def test_at_most_50_steps(page: Page) -> None:
    layout, _profile = page
    window = _window(layout)
    for value in range(1, 61):
        window.setNormalCurvature(value)
        window.commitStep()
    for _ in range(60):
        window.undo()
    assert window.normalCurvature == 10


def test_discrete_setters_are_each_their_own_step(page: Page) -> None:
    layout, _profile = page
    _vjoy(layout.backend._profile(), 1, 1)
    window = _window(layout)
    # An uncommitted slider change stays its own step before a choice.
    window.setNormalCurvature(20)
    window.setShape("one-end")
    assert window.canUndo
    window.setGentleEnd("end")
    window.setPrecisionOn(True)
    window.setWorks("switched")
    assert _capture(window, _press(5))
    window.setAlsoAxis(Y, True)
    window.quickPick("precision", "Half speed")
    window.setKind("normal", "advanced")
    window.undo()
    assert window.normalKind == "basic"
    window.undo()
    assert (window.precisionCurvature, window.precisionOutput) == (0, 100)
    window.undo()
    assert not window.alsoAxes[0]["ticked"]
    window.undo()
    assert window.buttonText == ""
    window.undo()
    assert window.works == "held"
    window.undo()
    assert not window.precisionOn
    window.undo()
    assert window.gentleEnd == "start"
    window.undo()
    assert window.shape == "center"
    assert window.normalCurvature == 20
    window.undo()
    assert window.normalCurvature == 0
    assert not window.canUndo
    for _ in range(9):
        window.redo()
    assert window.normalKind == "advanced"
    assert window.buttonText != "" and window.works == "switched"
    assert window.alsoAxes[0]["ticked"]


def test_undo_of_an_advanced_point_edit_restores_the_copy(
    page: Page, shape: None
) -> None:
    layout, profile = page
    window = _window(layout)
    before = _profile_xml(profile)
    window.setKind("normal", "advanced")
    start = _points(window)
    editor = _ed(window.normalCurveEditor)
    for y in (0.3, 0.25, 0.2):
        editor.setControlPoint(0.0, y, 1, False)
    window.commitStep()
    window.undo()
    assert _points(window) == start
    assert window.graphNormal[50] == pytest.approx(start[1][1])
    # The editor shows the restored copy, and edits it.
    shown = _ed(window.normalCurveEditor)
    assert shown.action_data is window._advanced["normal"]
    assert [round(p.center.y, 6) for p in shown.action_data.curve.control_points()][
        1
    ] == start[1][1]
    window.redo()
    assert _points(window)[1] == (0.0, 0.2)
    _ed(window.normalCurveEditor).setControlPoint(0.0, 0.6, 1, False)
    assert window.graphNormal[50] == pytest.approx(0.6)
    # Undo to Basic hides the editor; redo brings the curve back.
    window.undo()
    window.undo()
    window.undo()
    assert window.normalKind == "basic" and _ed(window.normalCurveEditor) is None
    window.redo()
    assert window.normalKind == "advanced"
    assert _points(window) == start
    assert _profile_xml(profile) == before


def test_undo_of_advanced_to_basic_brings_the_edited_curve_back(
    page: Page, shape: None
) -> None:
    layout, _profile = page
    window = _window(layout)
    window.setKind("normal", "advanced")
    _ed(window.normalCurveEditor).setControlPoint(0.0, 0.2, 1, False)
    window.commitStep()
    edited = _points(window)
    window.setKind("normal", "basic")
    window.undo()
    assert window.normalKind == "advanced"
    assert _points(window) == edited
    assert _ed(window.normalCurveEditor) is not None


def test_an_unchanged_advanced_editor_is_kept_on_undo(page: Page, shape: None) -> None:
    layout, _profile = page
    window = _window(layout)
    window.setKind("normal", "advanced")
    editor = _ed(window.normalCurveEditor)
    window.setShape("one-end")
    window.undo()
    assert _ed(window.normalCurveEditor) is editor


def test_copy_normal_to_precision_and_back(page: Page, shape: None) -> None:
    layout, _profile = page
    window = _window(layout)
    window.setPrecisionOn(True)
    window.setNormalCurvature(40)
    window.setNormalOutput(80)
    window.commitStep()
    window.copyCurve("normal", "precision")
    assert (window.precisionCurvature, window.precisionOutput) == (40, 80)
    assert window.precisionKind == "basic"
    window.undo()
    assert (window.precisionCurvature, window.precisionOutput) == (0, 100)
    # Advanced: the copy is its own, with its own editor.
    window.setKind("normal", "advanced")
    _ed(window.normalCurveEditor).setControlPoint(0.0, 0.2, 1, False)
    window.commitStep()
    window.copyCurve("normal", "precision")
    assert window.precisionKind == "advanced"
    assert window._advanced["precision"] is not window._advanced["normal"]
    assert _points(window, "precision") == _points(window, "normal")
    assert _ed(window.precisionCurveEditor) is not None
    assert _ed(window.precisionCurveEditor) is not _ed(window.normalCurveEditor)
    _ed(window.precisionCurveEditor).setControlPoint(0.0, 0.9, 1, False)
    assert _points(window, "normal")[1] == (0.0, 0.2)
    window.commitStep()
    # Precision to Normal: a Basic Precision makes Normal Basic.
    window.undo()
    window.undo()
    assert window.precisionKind == "basic"
    window.setPrecisionOutput(50)
    window.commitStep()
    window.copyCurve("precision", "normal")
    assert window.normalKind == "basic"
    assert (window.normalCurvature, window.normalOutput) == (0, 50)
    steps = len(window._undo)
    window.copyCurve("normal", "normal")
    window.copyCurve("normal", "sideways")
    assert len(window._undo) == steps


def test_reset_to_linear(page: Page, shape: None) -> None:
    layout, _profile = page
    window = _window(layout)
    window.setPrecisionCurvature(60)
    window.setPrecisionOutput(40)
    window.commitStep()
    window.resetToLinear("precision")
    assert (window.precisionCurvature, window.precisionOutput) == (0, 100)
    window.undo()
    assert (window.precisionCurvature, window.precisionOutput) == (60, 40)
    # Advanced: the straight line and the default deadzone, still Advanced.
    window.setKind("normal", "advanced")
    _ed(window.normalCurveEditor).setControlPoint(0.0, 0.2, 1, False)
    _ed(window.normalCurveEditor).deadzone.centerHigh = 0.3
    window.commitStep()
    window.resetToLinear("normal")
    assert window.normalKind == "advanced"
    assert _points(window) == [(-1.0, -1.0), (1.0, 1.0)]
    assert window._advanced["normal"].deadzone == [-1.0, 0.0, 0.0, 1.0]
    assert window.graphNormal[75] == pytest.approx(0.5)
    assert _ed(window.normalCurveEditor).action_data is window._advanced["normal"]
    window.undo()
    assert _points(window)[1] == (0.0, 0.2)
    assert window._advanced["normal"].deadzone[2] == pytest.approx(0.3)


def test_revert_to_saved_is_one_undoable_step(page: Page) -> None:
    layout, profile = page
    _vjoy(profile, 1, 1)
    window = _window(layout)
    window.setNormalCurvature(40)
    assert window.save()
    saved = _profile_xml(profile)
    window.setNormalCurvature(70)
    window.setShape("one-end")
    window.setAlsoAxis(Y, True)
    window.revertToSaved()
    assert (window.normalCurvature, window.shape) == (40, "center")
    assert not window.alsoAxes[0]["ticked"]
    assert not window.dirty
    window.undo()
    assert (window.normalCurvature, window.shape) == (70, "one-end")
    assert window.alsoAxes[0]["ticked"]
    assert window.dirty
    window.redo()
    assert window.normalCurvature == 40
    assert _profile_xml(profile) == saved


def test_open_save_and_remove_clear_the_steps(page: Page) -> None:
    layout, profile = page
    _vjoy(profile, 1, 1)
    window = _window(layout)
    window.setNormalCurvature(40)
    window.commitStep()
    window.open(X)
    assert not window.canUndo and not window.canRedo
    window.setNormalCurvature(40)
    window.commitStep()
    window.undo()
    window.redo()
    assert window.save()
    assert not window.canUndo and not window.canRedo
    window.setNormalCurvature(50)
    window.commitStep()
    assert window.remove()
    assert not window.canUndo and not window.canRedo


# --- Gentle at (round 7, AD) -------------------------------------------------


def test_gentle_defaults_to_none_and_none_zeroes_both_curves(page: Page) -> None:
    layout, _profile = page
    window = _window(layout)
    assert window.gentle == "none"
    window.setGentle("center")
    window.setNormalCurvature(40)
    window.setPrecisionOn(True)
    window.setPrecisionCurvature(60)
    assert window.gentle == "center"
    window.commitStep()
    window.setGentle("none")
    assert window.gentle == "none"
    assert (window.normalCurvature, window.precisionCurvature) == (0, 0)
    assert (window.normalOutput, window.precisionOutput) == (100, 100)
    window.undo()  # one step
    assert window.gentle == "center"
    assert (window.normalCurvature, window.precisionCurvature) == (40, 60)
    window.redo()
    assert window.gentle == "none"
    assert window.precisionCurvature == 0


def test_gentle_choices_follow_the_control_style(page: Page) -> None:
    layout, _profile = page
    window = _window(layout)
    window.setGentle("center")
    window.setGentle("start")  # not a Center-style choice
    assert window.gentle == "center"
    window.setShape("one-end")  # Center -> Start
    assert window.gentle == "start"
    window.setGentle("end")
    assert (window.gentle, window.gentleEnd) == ("end", "end")
    window.setGentle("center")  # not a One end choice
    assert window.gentle == "end"
    window.setShape("center")  # start/end -> Center
    assert window.gentle == "center"
    window.setShape("one-end")
    window.setGentle("none")
    window.setShape("center")  # none stays none
    assert window.gentle == "none"
    window.setShape("one-end")
    assert window.gentle == "none"


def test_curvature_set_with_gentle_none_turns_gentle_on_by_control_style(
    page: Page,
) -> None:
    """Round 6 (2026-12-06): Curvature is always lit; moving it off 0 while
    Gentle at is None turns Gentle at on: Center for sticks, Start for
    throttles. One Undo step."""
    layout, _profile = page
    window = _window(layout)
    assert window.gentle == "none"
    window.setNormalCurvature(30)
    window.commitStep()
    assert (window.gentle, window.normalCurvature) == ("center", 30)
    window.undo()
    assert (window.gentle, window.normalCurvature) == ("none", 0)
    window.setShape("one-end")
    assert window.gentle == "none"
    window.setNormalCurvature(30)
    window.commitStep()
    assert (window.gentle, window.normalCurvature) == ("start", 30)
    window.setGentle("none")  # still sets both Basic Curvatures to 0
    assert window.normalCurvature == 0


def test_gentle_set_is_one_undo_step(page: Page) -> None:
    layout, _profile = page
    window = _window(layout)
    window.setShape("one-end")
    window.setGentle("center")  # ignored for One end
    window.setGentle("end")
    window.undo()
    assert window.gentle == "none"
    assert window.shape == "one-end"
    window.undo()
    assert window.shape == "center"


def test_gentle_reads_back_none_only_when_both_basic_curves_are_flat(
    page: Page,
) -> None:
    layout, _profile = page
    window = _window(layout)
    window.setGentle("center")
    window.setNormalCurvature(40)
    window.setPrecisionOn(True)
    window.setPrecisionCurvature(0)
    _capture(window, _press(5))
    assert window.save()
    assert _window(layout).gentle == "center"
    window.setNormalCurvature(0)
    assert window.save()
    assert _window(layout).gentle == "none"
    window.setGentle("center")  # kept values, still saved flat
    assert window.save()
    again = _window(layout)
    assert again.gentle == "none"
    assert (again.normalCurvature, again.precisionCurvature) == (0, 0)


def test_gentle_one_end_saved_end_reads_back(page: Page) -> None:
    layout, _profile = page
    window = _window(layout)
    window.setShape("one-end")
    window.setGentle("end")
    window.setNormalCurvature(30)
    assert window.save()
    again = _window(layout)
    assert (again.shape, again.gentle) == ("one-end", "end")


def test_quick_pick_with_curvature_ends_none_but_flat_picks_keep_it(
    page: Page,
) -> None:
    layout, _profile = page
    window = _window(layout)
    window.quickPick("normal", "Half speed")
    assert window.gentle == "none"
    window.quickPick("normal", "Gentle")
    assert window.gentle == "center"
    window.quickPick("normal", "Linear")
    assert window.gentle == "center"  # left as it is until read back


def test_precision_curvature_ignored_while_precision_mode_is_off(
    page: Page,
) -> None:
    layout, _profile = page
    window = _window(layout)
    window.setPrecisionCurvature(50)
    assert window.gentle == "none"
    window.setPrecisionOn(True)
    assert window.gentle == "center"


def test_placeholder_editor_is_a_constant_straight_line_outside_undo_and_dirty(
    page: Page,
) -> None:
    layout, _profile = page
    window = _window(layout)
    editor = _ed(window.placeholderEditor)
    assert editor is not None
    meta = window.m.metaObject()
    prop = meta.property(meta.indexOfProperty("placeholderEditor"))
    assert prop.isConstant()
    data = editor.action_data
    assert data.deadzone == [-1.0, 0.0, 0.0, 1.0]
    assert [(p.x, p.y) for p in data.curve.control_points()] == [
        (-1.0, -1.0),
        (1.0, 1.0),
    ]
    # Same object after a Basic <-> Advanced switch and a reopen.
    assert window.setKind("normal", "advanced")
    assert _ed(window.placeholderEditor) is editor
    assert window.setKind("normal", "basic")
    window.open(Y)
    assert _ed(window.placeholderEditor) is editor
    # Not dirty, no undo step of its own, never one of the window's curves.
    window.open(X)
    assert not window.dirty
    assert not window.canUndo
    assert editor is not _ed(window.normalCurveEditor)
    assert editor is not _ed(window.precisionCurveEditor)
    # Not fed (no other curve drawn on it) when Precision mode is on.
    window.setPrecisionOn(True)
    assert editor.extraCurves == []


@pytest.mark.parametrize(
    "k,s,count,tol",
    [(0, 100, 3, 1e-6), (40, 100, 3, 0.005), (-60, 100, 5, 0.012), (0, 50, 3, 1e-6)],
)
def test_basic_to_advanced_is_a_smooth_bezier_of_the_basic_curve(
    page: Page, shape: None, k: int, s: int, count: int, tol: float
) -> None:
    from action_plugins.response_curve import response_value
    from gremlin import spline

    layout, _profile = page
    window = _window(layout)
    window.setNormalCurvature(k)
    window.setNormalOutput(s)
    assert window.setKind("normal", "advanced")
    data = window._advanced["normal"]
    assert isinstance(data.curve, spline.CubicBezierSpline)
    assert len(data.curve.control_points()) == count
    for i in range(101):
        x = -1 + i / 50
        assert response_value(data, x) == pytest.approx(
            sensitivity(x, curvature=k, output_range=s), abs=tol
        )


def test_reset_to_linear_on_a_bezier_is_a_straight_smooth_bezier(
    page: Page, shape: None
) -> None:
    from action_plugins.response_curve import response_value
    from gremlin import spline

    layout, _profile = page
    window = _window(layout)
    window.setNormalCurvature(60)
    window.setKind("normal", "advanced")
    window.resetToLinear("normal")
    data = window._advanced["normal"]
    assert isinstance(data.curve, spline.CubicBezierSpline)
    for i in range(101):
        x = -1 + i / 50
        assert response_value(data, x) == pytest.approx(x, abs=1e-6)


def test_reset_basic_to_default(page: Page, shape: None) -> None:
    from gremlin import trace

    trace._reset_for_tests()
    trace.set_window(True)
    trace.set_enabled(True)
    try:
        layout, _profile = page
        window = _window(layout)
        window.setShape("one-end")
        window.setPrecisionOn(True)
        window.setNormalCurvature(60)
        window.setNormalOutput(40)
        window.setPrecisionCurvature(30)
        window.setPrecisionOutput(70)
        window.commitStep()
        steps = len(window._undo)
        window.resetBasicToDefault("normal")
        assert (window.normalCurvature, window.normalOutput) == (0, 100)
        # The other curve is untouched; Control style stays.
        assert (window.precisionCurvature, window.precisionOutput) == (30, 70)
        assert window.shape == "one-end"
        assert len(window._undo) == steps + 1
        # Gentle at is one setting: the other curve's 30 keeps it off None.
        assert window.gentle != "none"
        window.resetBasicToDefault("precision")
        # Both Basic curves are 0 now: Gentle at reads None.
        assert (window.precisionCurvature, window.precisionOutput) == (0, 100)
        assert window.gentle == "none"
        assert window.shape == "one-end"
        window.undo()
        assert (window.precisionCurvature, window.precisionOutput) == (30, 70)
        assert window.gentle != "none"
        assert len(window._undo) == steps + 1
        text = " | ".join(ln[3] for ln in trace.lines() if ln[2] == "WINDOW")
        assert "normal Basic reset to default" in text, text
        assert "precision Basic reset to default" in text, text
    finally:
        trace.set_window(False)
        trace._reset_for_tests()


def test_reset_basic_to_default_ignores_advanced_and_bad_names(
    page: Page, shape: None
) -> None:
    layout, _profile = page
    window = _window(layout)
    window.setKind("normal", "advanced")
    window.commitStep()
    steps = len(window._undo)
    window.resetBasicToDefault("normal")
    window.resetBasicToDefault("sideways")
    assert window.normalKind == "advanced"
    assert len(window._undo) == steps


def test_the_window_traces_its_choices_when_window_tracing_is_on(
    page: Page, shape: None
) -> None:
    from gremlin import trace

    trace._reset_for_tests()
    trace.set_window(True)
    trace.set_enabled(True)
    try:
        layout, _profile = page
        window = _window(layout)
        window.setShape("one-end")
        window.setKind("normal", "advanced")
        window.setPrecisionOn(True)
        window.undo()
        window.redo()
        window.resetToLinear("normal")
        window.traceCancel()
        text = [ln[3] for ln in trace.lines() if ln[2] == "WINDOW"]
        joined = " | ".join(text)
        for want in (
            "opened",
            "Control style: one-end",
            "normal curve: Advanced",
            "Precision mode: on",
            "Undo",
            "Redo",
            "Reset to Linear: normal",
            "Cancel",
        ):
            assert want in joined, (want, joined)
        before = len(trace.lines())
        window.setNormalCurvature(10)
        assert len(trace.lines()) == before
    finally:
        trace.set_window(False)
        trace._reset_for_tests()


def test_no_trace_lines_while_window_tracing_is_off(page: Page, shape: None) -> None:
    from gremlin import trace

    trace._reset_for_tests()
    # The Window row is a saved setting: a test earlier in the run may have
    # saved it ticked, and window_on() reads it back. Untick it here.
    trace.set_window(False)
    trace.set_enabled(True)
    try:
        layout, _profile = page
        window = _window(layout)
        window.setShape("one-end")
        assert not [ln for ln in trace.lines() if ln[2] == "WINDOW"]
    finally:
        trace._reset_for_tests()


# --- Round 5 item 2: Basic <-> Advanced keeps both sides per curve ------------
# [test: test_sensitivity_window_model.py::test_round5_*]


def test_round5_basic_and_back_keeps_the_advanced_edit(page: Page, shape: None) -> None:
    layout, _profile = page
    window = _window(layout)
    window.setNormalOutput(80)
    window.setKind("normal", "advanced")
    editor = _ed(window.normalCurveEditor)
    editor.setControlPoint(0.0, 0.2, 1, False)
    edited = _points(window)
    assert window.setKind("normal", "basic")
    # Basic is shown and used: kind, editor, pick, graph, table, Output now.
    assert window.normalKind == "basic"
    assert _ed(window.normalCurveEditor) is None
    assert window.graphNormal[50] == pytest.approx(0.0)
    assert window.graphNormal[100] == pytest.approx(0.8)
    assert window.stickTable[0]["values"][-1] == 80
    _live(window, 1.0)
    assert window.outputNow == pytest.approx(0.8)
    # The Advanced side is kept alive, hidden.
    assert window._editors["normal"] is editor
    assert shiboken6.isValid(editor)
    assert window.setKind("normal", "advanced")
    assert _ed(window.normalCurveEditor) is editor
    assert _points(window) == edited
    assert window.graphNormal[50] == pytest.approx(0.2)
    assert window.outputNow == pytest.approx(response_value_of(window, 1.0))


def response_value_of(window: Any, x: float) -> float:  # noqa: ANN401
    from action_plugins.response_curve import response_value

    return response_value(window._advanced["normal"], x)


def test_round5_save_while_basic_writes_axis_sensitivity_only(
    page: Page, shape: None
) -> None:
    layout, profile = page
    _vjoy(profile, 1, 1)
    window = _window(layout)
    window.setKind("normal", "advanced")
    _ed(window.normalCurveEditor).setControlPoint(0.0, 0.2, 1, False)
    window.setKind("normal", "basic")
    window.setNormalOutput(60)
    assert window._advanced["normal"] is not None  # kept until Save
    assert window.save()
    tags = [a.tag for a in _root(profile, 1).children]
    assert tags == ["axis-sensitivity", "map-to-vjoy"]
    assert _root(profile, 1).children[0].output_range == 60
    # Save reads back: the never-saved Advanced side is gone.
    assert window.normalKind == "basic"
    assert window._advanced["normal"] is None
    assert window._editors["normal"] is None


def test_round5_save_while_advanced_writes_the_kept_curve(
    page: Page, shape: None
) -> None:
    from action_plugins.response_curve import response_value

    layout, profile = page
    _vjoy(profile, 1, 1)
    window = _window(layout)
    window.setKind("normal", "advanced")
    _ed(window.normalCurveEditor).setControlPoint(0.0, 0.2, 1, False)
    window.setKind("normal", "basic")
    window.setNormalOutput(60)
    window.setKind("normal", "advanced")
    assert window.save()
    root = _root(profile, 1)
    assert [a.tag for a in root.children] == ["response-curve", "map-to-vjoy"]
    assert response_value(root.children[0], 0.0) == pytest.approx(0.2)


def test_round5_cancel_and_revert_drop_the_kept_side(page: Page, shape: None) -> None:
    layout, profile = page
    _vjoy(profile, 1, 1)
    window = _window(layout)
    window.setKind("normal", "advanced")
    _ed(window.normalCurveEditor).setControlPoint(0.0, 0.2, 1, False)
    window.setKind("normal", "basic")
    # Revert to Saved: read again, kept edits gone.
    window.revertToSaved()
    assert window._advanced["normal"] is None
    window.setKind("normal", "advanced")
    assert _points(window)[1] != (0.0, 0.2)
    _ed(window.normalCurveEditor).setControlPoint(0.0, 0.2, 1, False)
    window.setKind("normal", "basic")
    # Cancel / close then open again: nothing kept, profile untouched.
    window.open(X)
    assert window.normalKind == "basic"
    assert window._advanced["normal"] is None
    assert window._editors["normal"] is None
    assert not _item(profile, 1).action_sequences or [
        a.tag for a in _root(profile, 1).children
    ] == ["map-to-vjoy"]


def test_round5_undo_across_basic_and_advanced(page: Page, shape: None) -> None:
    layout, _profile = page
    window = _window(layout)
    window.setKind("normal", "advanced")
    _ed(window.normalCurveEditor).setControlPoint(0.0, 0.2, 1, False)
    window.commitStep()
    edited = _points(window)
    window.setKind("normal", "basic")
    window.setKind("normal", "advanced")
    window.setKind("normal", "basic")
    window.undo()
    assert window.normalKind == "advanced"
    assert _points(window) == edited
    window.undo()
    assert window.normalKind == "basic"
    assert window._advanced["normal"] is not None
    window.undo()
    assert window.normalKind == "advanced" and _points(window) == edited
    window.redo()
    window.redo()
    window.redo()
    assert window.normalKind == "basic"
    window.setKind("normal", "advanced")
    assert _points(window) == edited


def test_round5_undo_restores_the_editors_kept_curve_types(
    page: Page, shape: None
) -> None:
    layout, _profile = page
    window = _window(layout)
    window.setKind("normal", "advanced")
    _ed(window.normalCurveEditor).setControlPoint(0.0, 0.2, 1, False)
    window.commitStep()
    shaped = _shape_of(window)
    _ed(window.normalCurveEditor).curveType = "Cubic Spline"
    window.commitStep()
    assert _shape_of(window) != shaped
    window.undo()
    assert _ed(window.normalCurveEditor).curveType == "Cubic Bezier Spline"
    assert _shape_of(window) == shaped
    window.redo()
    assert _ed(window.normalCurveEditor).curveType == "Cubic Spline"
    # The redone editor still keeps the shaped Bezier for its type.
    kept = _ed(window.normalCurveEditor).keptCurves()
    assert "Cubic Bezier Spline" in kept
    _ed(window.normalCurveEditor).curveType = "Cubic Bezier Spline"
    assert _shape_of(window) == shaped


def _shape_of(window: Any) -> bytes:  # noqa: ANN401 - any Curve type
    from xml.etree import ElementTree

    node = window._advanced["normal"]._to_xml()
    # The data's own id is not part of its shape (a restore makes a new copy).
    node.attrib.pop("id", None)
    return ElementTree.tostring(node)


def test_round5_each_curve_keeps_its_own_sides(page: Page, shape: None) -> None:
    layout, _profile = page
    window = _window(layout)
    window.setPrecisionOn(True)
    window.setKind("normal", "advanced")
    window.setKind("precision", "advanced")
    _ed(window.normalCurveEditor).setControlPoint(0.0, 0.2, 1, False)
    _ed(window.precisionCurveEditor).setControlPoint(0.0, -0.3, 1, False)
    normal, precision = _points(window), _points(window, "precision")
    window.setKind("normal", "basic")
    assert window.precisionKind == "advanced"
    assert _ed(window.precisionCurveEditor) is not None
    assert _points(window, "precision") == precision
    assert window.graphPrecision[50] == pytest.approx(-0.3)
    assert window.graphNormal[50] == pytest.approx(0.0)
    window.setKind("precision", "basic")
    window.setKind("normal", "advanced")
    assert window.precisionKind == "basic"
    assert _points(window) == normal
    window.setKind("precision", "advanced")
    assert _points(window, "precision") == precision


def test_round5_basic_reset_and_copy_keep_the_advanced_side(
    page: Page, shape: None
) -> None:
    layout, _profile = page
    window = _window(layout)
    window.setPrecisionOn(True)
    window.setKind("normal", "advanced")
    _ed(window.normalCurveEditor).setControlPoint(0.0, 0.2, 1, False)
    edited = _points(window)
    window.setKind("normal", "basic")
    window.setNormalCurvature(40)
    window.setNormalOutput(70)
    # Reset to Default: only the shown Basic values.
    window.resetBasicToDefault("normal")
    assert (window.normalCurvature, window.normalOutput) == (0, 100)
    assert _points(window) == edited
    # Copy from a Basic Precision: Normal becomes Basic, its Advanced kept.
    window.setPrecisionOutput(50)
    window.copyCurve("precision", "normal")
    assert window.normalKind == "basic"
    assert window.normalOutput == 50
    window.setKind("normal", "advanced")
    assert _points(window) == edited
    # Copy from Advanced Normal: Precision gets the selected Advanced curve.
    window.copyCurve("normal", "precision")
    assert window.precisionKind == "advanced"
    assert _points(window, "precision") == edited


# --- Races (deterministic: each one is made to happen at a fixed point) ---------


def test_race_a_page_notice_reaches_the_window_while_it_applies(
    page: Page, monkeypatch: pytest.MonkeyPatch
) -> None:
    """The page's own step runs inside Save: a notice that reaches the window
    then (the pane closing, Run state read again, the properties QML reads)
    is answered from what the window read before the step; nothing breaks, the
    write is one Undo step and the window reads it back."""
    from gremlin.ui import rust_install

    layout, profile = page
    _vjoy(profile, 1, 1)
    window = _window(layout)
    window.setNormalCurvature(30)
    heard: list[tuple[str, bool, bool, str]] = []
    original = rust_install._HardwareBackend.run_edit

    def run_edit(self: Any) -> None:  # noqa: ANN401
        original(self)
        # The page's step is running: the page's own slots can't be asked.
        window._on_pane_changed()
        window.refresh()
        heard.append((window.saveProblem, window.canSave, window.running, window.title))

    monkeypatch.setattr(rust_install._HardwareBackend, "run_edit", run_edit)
    steps = len(layout._undo)
    assert window.save()
    assert len(heard) == 1
    problem, can_save, running, title = heard[0]
    assert (problem, can_save, running) == ("", True, False)
    assert title.startswith("Sensitivity")
    assert len(layout._undo) == steps + 1
    found = recognise(_root(profile, 1))
    assert found is not None and found["normal"].curvature == 30
    assert window.hasSensitivity and not window.dirty


def test_race_window_deleted_with_a_curve_edit_pending(
    page: Page, shape: None, caplog: pytest.LogCaptureFixture
) -> None:
    """The editor's edit, then the window goes before the event loop runs:
    nothing is heard afterwards, nothing is logged."""
    import logging

    layout, _profile = page
    window = _window(layout)
    window.setKind("normal", "advanced")
    editor = _ed(window.normalCurveEditor)
    assert editor is not None
    with caplog.at_level(logging.WARNING):
        editor.setControlPoint(0.0, 0.2, 1, False)
        _WINDOWS.remove(window)
        window.cancelCapture()
        shiboken6.delete(window)
        QtCore.QCoreApplication.processEvents()
        QtCore.QCoreApplication.sendPostedEvents(
            None, QtCore.QEvent.Type.DeferredDelete
        )
        QtCore.QCoreApplication.processEvents()
    assert [r for r in caplog.records if r.levelno >= logging.WARNING] == []


def test_race_profile_replaced_while_the_window_is_open(page: Page) -> None:
    """The open profile changes under an open window: Save writes to the
    profile that is open now and never touches the old one."""
    layout, profile = page
    _vjoy(profile, 1, 1)
    window = _window(layout)
    window.setNormalCurvature(30)
    before = _profile_xml(profile)
    other = Profile()
    shared_state.current_profile = other
    assert window.canSave
    assert window.save()
    assert _profile_xml(profile) == before
    found = recognise(_root(other, 1))
    assert found is not None and found["normal"].curvature == 30
