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
    assert 'text: "<i>edited</i>: changes not saved yet"' in text
