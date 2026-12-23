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


def _window() -> str:
    """The Sensitivity window's source: its shell and the pieces split out of it
    (to-do 224), read as one text, since the pins below are about the window."""
    names = sorted(
        path.name
        for path in (_ROOT / "qml").glob("Sensitivity*.qml")
        if path.name != "SensitivityWindowGraph.qml"
    )
    names.remove("SensitivityWindow.qml")
    return "\n".join(_read("qml/" + name) for name in ["SensitivityWindow.qml", *names])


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
    text = _window()
    assert 'objectName: "sensitivityAxisList"' in text
    assert "visible: _root.deviceWide" in text
    assert "model: _model.axes" in text
    assert "visible: !!modelData.has" in text
    assert 'onClicked: win.act("axis.pick", { row: modelData.key })' in text
    assert "_root._pickAxis(row.key)" in text
    assert "_model.selectAxis(key)" in text
    assert "_model.openDevice(inputKey)" in text
    # The title names the device only.
    assert '? "Sensitivity — " + deviceName' in text
    # Reopening asks when any axis has unsaved edits.
    assert "if (!_model.unsaved)" in text


def test_the_window_makes_its_own_page_model_when_none_is_given() -> None:
    """D-NF2-UNDO: no Device Bindings page on the device, the window's own model."""
    text = _window()
    assert "HardwareLayoutModel {}" in text
    assert "_model.layout = _layoutFor()" in text


def test_help_explains_the_card_open() -> None:
    """Help for Sensitivity says how the card opens it, in full sentences."""
    text = _read("qml/help/device_bindings_actions.js")
    assert "<h4>Every axis of a controller</h4>" in text
    assert "right-click its input module card on Home" in text


def test_the_axis_list_marks_unsaved_axes() -> None:
    """D-NF2-UNSAVED-MARK: the name in italics and the word "edited", with a key line."""
    text = _window()
    assert "font.italic: !!modelData.edited" in text
    assert "visible: !!modelData.edited" in text
    assert 'text: "edited"' in text
    # The key under the list (D-SENS-FLOW): "edited  not saved yet".
    assert 'text: "Not saved yet"' in text


# D-SENS-FLOW (the mock-ups in claude/plans/sensitivity-window-flow/). Each test below fails
# on the old code: the window had the "Apply to other axes on <device>" tick row, no header,
# no numbered steps, no folds, a red "Remove" button and no Copy to other axes….


def test_the_header_has_the_axis_name_summary_and_copy_button() -> None:
    """Header: axis name, a one-line summary that always matches the window (both curve
    kinds named when they differ), "Copy to other axes… ▾" (D-SENS-CLEANUP 4a)."""
    text = _window()
    assert 'objectName: "sensitivityAxisName"' in text
    assert 'objectName: "sensitivitySummary"' in text
    assert '"Center stick"' in text
    assert '"One end (throttle)"' in text
    assert 'kindName(_kindNow) + " curve"' in text
    assert '"Normal: " + kindName(_model.normalKind)' in text
    assert '" · Precision: " + kindName(_model.precisionKind)' in text
    assert '"Precision off"' in text
    assert '"Precision on (hold)"' in text
    assert 'text: "Copy to other axes…  ▾"' in text
    # One axis only: grey, with the reason as its tooltip.
    assert 'ToolTip.text: "No other axes"' in text


def test_copy_to_other_axes_lists_the_other_axes_and_copies_into_kept_edits() -> None:
    """The tick list, its notes, and the model call (nothing written until Save)."""
    text = _window()
    assert '"\'s settings to:"' in text
    assert 'text: "● Its own settings will be replaced"' in text
    assert "visible: !!modelData.has" in text
    assert 'ToolTip.text: "Axes you copy to count as edited until you choose Save."' in text
    assert "_model.copyToAxes(keys)" in text
    model = _read("native/crates/ui/src/sensitivity_model.rs")
    assert "fn copy_to_axes(self: Pin<&mut SensitivityWindowModel>, keys: &QStringList);" in model
    rules = _read("native/crates/ui/src/sensitivity_window/history.rs")
    assert "pub fn copy_to(&mut self, target: Option<Parked>) -> Parked" in rules


def test_the_apply_to_other_axes_row_is_gone() -> None:
    """Copy to other axes… replaces the Apply to other axes ticks, in QML and in Rust."""
    text = _window()
    assert "Apply to other axes" not in text
    assert "alsoAxes" not in text
    assert "setAlsoAxis" not in text
    for path in (
        "native/crates/ui/src/sensitivity_model.rs",
        "native/crates/ui/src/sensitivity_model/slots.rs",
        "native/crates/ui/src/sensitivity_window.rs",
        "native/crates/ui/src/sensitivity_window/history.rs",
        "native/crates/ui/src/sensitivity_window/setters.rs",
        "native/crates/ui/src/backends/sensitivity/read.rs",
    ):
        source = _read(path)
        assert "also_axes" not in source, path
        assert "AlsoRow" not in source, path


def test_the_steps_are_numbered_with_a_visible_basic_advanced_switch_and_no_folds() -> None:
    """D-SENS-CLEANUP 1a: 1 Control style, 2 Curve ([Basic][Advanced] always visible,
    "Editing [Normal][Precision]", Gentle at under the picks), 3 Precision mode (one
    switch on the step line). No Advanced curve fold, no Precision fold, no second switch."""
    text = _window()
    for number in ('number: "1"', 'number: "2"', 'number: "3"'):
        assert number in text
    assert 'text: "Control style"' in text
    assert 'text: "Precision mode"' in text
    # The visible switch and the choice of which curve is edited.
    assert 'objectName: "sensitivityCurveKind"' in text
    assert 'objectName: "sensitivityKindBasic"' in text
    assert 'objectName: "sensitivityKindAdvanced"' in text
    assert 'text: "Editing"' in text
    assert 'objectName: "sensitivityEditNormal"' in text
    assert 'objectName: "sensitivityEditPrecision"' in text
    assert 'text: "Gentle at"' in text
    assert 'objectName: "sensitivityPrecisionSwitch"' in text
    # The folds and their header rows are gone.
    for gone in (
        "sensitivityAdvancedFold",
        "sensitivityAdvancedFoldHeader",
        "sensitivityAdvancedBody",
        "sensitivityPrecisionFoldHeader",
        "_advancedOpen",
        "_precisionOpen",
        'label: "Advanced curve"',
        "Curve shown",
    ):
        assert gone not in text, gone
    # Precision mode's button row is the Bind Button (D-SENS-BIND), never "Press…".
    assert 'objectName: "sensitivityPressButton"' in text
    assert 'text: "Bind Button"' in text
    assert 'text: "Needed to save"' in text
    assert "Press…" not in text
    assert "Press\u2026" not in text
    # The table beside the chart, headed "Stick Position", its first row "Stick"; the
    # colour key kept under it.
    assert "What the stick gives" not in text
    assert 'text: "Stick Position"' in text
    assert 'Label { text: "Stick"; color: Style.fgMuted }' in text or 'text: "Stick"' in text
    assert '"Stick at"' not in text
    assert 'objectName: "sensitivityGraphKey"' in text
    # No grey rows: the Gentle at choices of the other style are hidden, not grey.
    assert "visible: modelData.style === \"\" || modelData.style === _model.shape" in text


def test_the_bottom_bar_texts() -> None:
    """Save writes every edited axis; Remove from <axis> (neutral, not red); Cancel; Save."""
    text = _window()
    assert ": \"Save saves every axis you've edited.\"" in text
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
    window = _window()
    for part in ("type", "grid", "values"):
        assert f'parts: "{part}"' in window
    assert "{ action: editor, partsShown: parts }" in window
    assert "_typePart.item ? _typePart.item.implicitHeight : 0" in window
    assert "_typePart.implicitHeight" not in window
    assert "controlsShown" not in window
    assert "gridRoomShown" not in window
    assert "EditorPart" not in window


def test_the_chart_is_one_fixed_size_and_the_window_never_resizes_itself_after_its_first_fit() -> None:
    """D-SENS-CLEANUP 1a: the chart is one size in every state (never follows the window's
    height), a scrollbar shows while the steps don't fit, and the window fits its content
    only the first time (no saved size) and keeps the size the user leaves it at."""
    text = _window()
    assert "readonly property real _chartSize: Style.dp(360)" in text
    assert "_scroll.availableHeight - _aroundChart" not in text
    assert "_aroundChart" not in text
    # The bar is the style's (shown while the steps don't fit, 09 S195): no policy of
    # its own for the vertical bar.
    assert "ScrollBar.vertical.policy" not in text
    assert "? ScrollBar.AlwaysOn : ScrollBar.AlwaysOff" not in text
    assert "if (_memory.hasSaved())" in text
    memory = _read("qml/ToolWindowMemory.qml")
    assert "_place.hasTool(name)" in memory
    placement = _read("native/crates/ui/src/window_placement.rs")
    assert "pub fn has_tool(store: &dyn Store, name: &str) -> bool" in placement


def test_the_helper_notes_are_tooltips_and_the_save_reason_is_in_the_bottom_bar() -> None:
    """D-SENS-TOOLTIPS for the helper lines; D-SENS-CLEANUP 2a replaces D-SENS-GRIPES-2's
    tooltip-only Save reason: why Save is grey shows in the bottom bar (the model's
    saveProblem, naming the axis), amber, two lines of room so the bar keeps its height."""
    text = _window()
    assert 'objectName: "sensitivityLiveHint"' not in text
    assert "note:" not in text
    # The chart's tooltip says what the dot is.
    assert 'objectName: "sensitivityChartTip"' in text
    assert '"Move the stick and the gold dot shows where it is on the curve."' in text
    # Save's reason is the model's sentence, shown in the bar; else what Save does.
    assert 'objectName: "sensitivitySaveNote"' in text
    assert "readonly property string _saveNote: _model.saveProblem" in text
    assert "maximumLineCount: 2" in text
    assert "text: win._saveNote.length ? win._saveNote : \"Save saves every axis you've edited.\"" in text
    assert "color: win._saveNote.length ? Style.warn : Style.fgMuted" in text
    # The warning about a choice stays visible.
    assert 'text: "● Its own settings will be replaced"' in text
