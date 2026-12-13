# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""Sensitivity for a whole controller (to-do 159; 05 S155-S157; D-NF2-UNDO): source
pins for the QML side. The rules (kept edits per axis, Save of every changed axis) are
held by the Rust tests in native/crates/ui/src/sensitivity_window/tests.rs and
backends/sensitivity/tests.rs; these read source files only, no Qt.

Each test fails on the old code: sensitivity_open.js did not exist, the window had no
axis list, no deviceWide open and no window-owned page model, and the row opened the
window by itself.
"""

from __future__ import annotations

import pathlib

_ROOT = pathlib.Path(__file__).resolve().parents[2]


def _read(relative: str) -> str:
    return (_ROOT / relative).read_text(encoding="utf-8")


def test_sensitivity_open_offers_for_device_and_for_axis() -> None:
    """The shared open (contract name 1): a library script with forDevice(guid, name)."""
    text = _read("qml/sensitivity_open.js")
    assert ".pragma library" in text
    assert "function forDevice(deviceGuid, deviceName)" in text
    assert "function forAxis(props)" in text
    # The whole-device open asks for the axis list.
    assert "deviceWide: true" in text
    # D-NF2-UNDO: the Device Bindings page's model when it shows the device.
    assert "deviceBindingsPane()" in text


def test_the_row_menu_opens_one_axis_through_the_shared_open() -> None:
    """The axis row's Sensitivity… (S126) keeps one axis, through sensitivity_open.js."""
    text = _read("qml/DeviceBindingsPage.qml")
    assert 'import "sensitivity_open.js" as SensitivityOpen' in text
    assert "SensitivityOpen.forAxis({" in text
    assert 'Helpers.createComponent("SensitivityWindow.qml"' not in text


def test_the_window_has_the_axis_list_for_a_whole_device() -> None:
    """The axis list on the left, a dot on axes with sensitivity, a click shows the axis."""
    text = _read("qml/SensitivityWindow.qml")
    assert 'objectName: "sensitivityAxisList"' in text
    assert "visible: _root.deviceWide" in text
    assert "model: _model.axes" in text
    assert "visible: !!modelData.has" in text
    assert "onClicked: _root._pickAxis(modelData.key)" in text
    assert "_model.selectAxis(key)" in text
    assert "_model.openDevice(inputKey)" in text
    # The title names the device only.
    assert '? "Sensitivity — " + deviceName' in text
    # Reopening asks when any axis has unsaved edits.
    assert "if (!_model.unsaved)" in text


def test_the_window_makes_its_own_page_model_when_none_is_given() -> None:
    """D-NF2-UNDO: no Device Bindings page on the device, the window's own model."""
    text = _read("qml/SensitivityWindow.qml")
    assert "HardwareLayoutModel {}" in text
    assert "_model.layout = _layoutFor()" in text


def test_help_explains_the_card_open() -> None:
    """Help for Sensitivity says how the card opens it, in full sentences."""
    text = _read("qml/help/device_bindings_actions.js")
    assert "<h4>Every axis of a controller</h4>" in text
    assert "right-click its input module card on Home" in text


def test_the_axis_list_marks_unsaved_axes() -> None:
    """D-NF2-UNSAVED-MARK: the name in italics and the word "edited", with a key line."""
    text = _read("qml/SensitivityWindow.qml")
    assert "font.italic: !!modelData.edited" in text
    assert "visible: !!modelData.edited" in text
    assert 'text: "edited"' in text
    # The key under the list (D-SENS-FLOW): "edited  not saved yet".
    assert 'text: "not saved yet"' in text


# D-SENS-FLOW (the mock-ups in claude/plans/sensitivity-window-flow/). Each test below fails
# on the old code: the window had the "Apply to other axes on <device>" tick row, no header,
# no numbered steps, no folds, a red "Remove" button and no Copy to other axes….


def test_the_header_has_the_axis_name_summary_and_copy_button() -> None:
    """Header: axis name, a one-line summary, "Copy to other axes… ▾"."""
    text = _read("qml/SensitivityWindow.qml")
    assert 'objectName: "sensitivityAxisName"' in text
    assert 'objectName: "sensitivitySummary"' in text
    assert '"Center stick"' in text
    assert '"Basic curve"' in text
    assert '"Precision off"' in text
    assert 'text: "Copy to other axes…  ▾"' in text
    # One axis only: grey, with the reason as its tooltip.
    assert 'ToolTip.text: "no other axes"' in text


def test_copy_to_other_axes_lists_the_other_axes_and_copies_into_kept_edits() -> None:
    """The tick list, its notes, and the model call (nothing written until Save)."""
    text = _read("qml/SensitivityWindow.qml")
    assert '"\'s settings to:"' in text
    assert 'text: "● its own settings are replaced"' in text
    assert "visible: !!modelData.has" in text
    assert 'ToolTip.text: "Copied axes become edited until Save."' in text
    assert "_model.copyToAxes(keys)" in text
    model = _read("native/crates/ui/src/sensitivity_model.rs")
    assert "fn copy_to_axes(self: Pin<&mut SensitivityWindowModel>, keys: &QStringList);" in model
    rules = _read("native/crates/ui/src/sensitivity_window.rs")
    assert "pub fn copy_to(&mut self, target: Option<Parked>) -> Parked" in rules


def test_the_apply_to_other_axes_row_is_gone() -> None:
    """Copy to other axes… replaces the Apply to other axes ticks, in QML and in Rust."""
    text = _read("qml/SensitivityWindow.qml")
    assert "Apply to other axes" not in text
    assert "alsoAxes" not in text
    assert "setAlsoAxis" not in text
    for path in (
        "native/crates/ui/src/sensitivity_model.rs",
        "native/crates/ui/src/sensitivity_window.rs",
        "native/crates/ui/src/backends/sensitivity/read.rs",
    ):
        source = _read(path)
        assert "also_axes" not in source, path
        assert "AlsoRow" not in source, path


def test_the_steps_are_numbered_and_advanced_and_precision_fold() -> None:
    """1 Control style, 2 Curve, 3 Precision mode; Advanced curve and Precision mode fold;
    Precision opens by itself when it is on for the axis."""
    text = _read("qml/SensitivityWindow.qml")
    for number in ('number: "1"', 'number: "2"', 'number: "3"'):
        assert number in text
    assert 'text: "Control style"' in text
    assert 'text: "Precision mode"' in text
    assert 'label: "Advanced curve"' in text
    assert 'tip: "Response Curve, points and deadzone"' in text
    assert 'tip: "A button switches to a slower curve while you hold it."' in text
    assert "visible: _root._advancedOpen" in text
    assert "visible: _root._precisionOpen" in text
    assert "_precisionOpen = _model.precisionOn" in text
    # The table beside the chart, headed "Stick Position" (D-SENS-SPACE: it replaces
    # "What the stick gives"), its first row "Stick" (was "Stick at"); the colour key
    # kept under it.
    assert "What the stick gives" not in text
    assert 'text: "Stick Position"' in text
    assert 'Label { text: "Stick"; color: Style.fgMuted }' in text
    assert '"Stick at"' not in text
    assert 'objectName: "sensitivityGraphKey"' in text
    # No grey rows: the Gentle at choices of the other style are hidden, not grey.
    assert "visible: modelData.style === \"\" || modelData.style === _model.shape" in text


def test_the_bottom_bar_texts() -> None:
    """Save writes every edited axis; Remove from <axis> (neutral, not red); Cancel; Save."""
    text = _read("qml/SensitivityWindow.qml")
    assert ': "Save writes every edited axis."' in text
    assert 'text: "Remove from " + ' in text
    assert "DangerButton" not in text
    assert 'text: "Cancel"' in text
    assert 'text: "Save"' in text


def test_the_response_curve_editor_defaults_to_the_full_editor() -> None:
    """The Sensitivity window shows the editor in one-part instances (partsShown "type",
    "grid", "values"); the default "all" is the full editor the action pane shows.
    D-RC-EDITOR-FIT: the chosen point's boxes sit under the grid, the grid at most 360 dp.
    The part is set as the editor is made, and the reserve above the chart reads the
    type row's own height (a cleared Loader keeps its last size: the chart moved down).
    Fails on the old code: controlsShown / gridRoomShown and clipped copies, the boxes
    beside the grid (pointBoxesLeft), the reserve from the Loader's implicitHeight."""
    text = _read("action_plugins/response_curve/ResponseCurveAction.qml")
    assert 'property string partsShown: "all"' in text
    assert "controlsShown" not in text
    assert "gridRoomShown" not in text
    assert "pointBoxesLeft" not in text
    assert 'objectName: "responseCurvePointBoxes"' in text
    assert "Style.dp(360)" in text
    window = _read("qml/SensitivityWindow.qml")
    for part in ("type", "grid", "values"):
        assert f'parts: "{part}"' in window
    assert "{ action: editor, partsShown: parts }" in window
    assert "_typePart.item ? _typePart.item.implicitHeight : 0" in window
    assert "_typePart.implicitHeight" not in window
    assert "controlsShown" not in window
    assert "gridRoomShown" not in window
    assert "EditorPart" not in window


def test_the_chart_fits_the_height_and_the_steps_scroll_with_a_bar() -> None:
    """D-SENS-SPACE: the chart shrinks with the window's height (never below 200 dp); a
    scrollbar always shows while the steps don't fit; the window fits its content only
    the first time (no saved size) and keeps the size the user leaves it at. Fails on the
    old code: the chart followed the width only, the bar showed only on hover, and every
    open fitted the window to its content."""
    text = _read("qml/SensitivityWindow.qml")
    assert "_scroll.availableHeight - _aroundChart" in text
    assert "Math.max(Style.dp(200), Math.min(Style.dp(470)," in text
    assert "ScrollBar.vertical.policy: _content.implicitHeight > _scroll.availableHeight" in text
    assert "? ScrollBar.AlwaysOn : ScrollBar.AlwaysOff" in text
    assert "if (_memory.hasSaved())" in text
    memory = _read("qml/ToolWindowMemory.qml")
    assert "_place.hasTool(name)" in memory
    placement = _read("native/crates/ui/src/window_placement.rs")
    assert "pub fn has_tool(store: &dyn Store, name: &str) -> bool" in placement


def test_the_helper_notes_are_tooltips() -> None:
    """D-SENS-TOOLTIPS: the small grey helper lines are tooltips on what they explain,
    not lines in the window. Fails on the old code: they were Labels in the layout."""
    text = _read("qml/SensitivityWindow.qml")
    assert 'objectName: "sensitivityLiveHint"' not in text
    assert 'objectName: "sensitivitySaveNote"' not in text
    assert "note:" not in text
    # The chart's tooltip says what the dot is.
    assert 'objectName: "sensitivityChartTip"' in text
    assert '"Move the stick: the gold dot shows where it is on the curve right now."' in text
    # Save: why it is off, else what it does.
    assert "property string tip: _root._saveTip.length ? _root._saveTip" in text
    # The warning about a choice stays visible.
    assert 'text: "● its own settings are replaced"' in text
