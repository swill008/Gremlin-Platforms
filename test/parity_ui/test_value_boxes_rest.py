# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""Value boxes in the shared pages and widgets are reachable by name (to-do 216;
13-control-api S129: a control that holds a value is covered when it has an
objectName unique in its window, so window.set and window.type reach it without
a click). A sample of the boxes named in the main window, Options (the
configuration entries, the UI scale slider) and the Live Log Reader's Trace tab:
a combo box set by index and by text, a spin box set and typed into, a slider
set, a text box typed into. Each fails on a build where the box has no name
("No item ..." from window.set / window.type)."""

from __future__ import annotations

import pytest
from behaviour.harness import Program  # pyright: ignore[reportMissingImports]
from mcp_ctl_client import CallError  # pyright: ignore[reportMissingImports]

from . import wtools
from .harness import Item, Ui
from .test_options_window import TITLE, open_page

LOG = "Live Log Reader"


def _field_text(ui: Ui, name: str) -> str:
    rows = [i for i in wtools.read(ui, TITLE) if i["kind"] == "field" and i["name"] == name]
    assert rows, name
    return str(rows[0].get("text", ""))


def _reread(ui: Ui) -> list[Item]:
    return wtools.read(ui, TITLE)


def test_main_window_mode_box_is_set_by_name(program: Program, ui: Ui) -> None:
    # Main.qml's mode drop-down (a combo box), by index.
    main = ui.titles()[0]
    got = wtools.set_value(ui, main, "modeSelector", 0)
    assert isinstance(got, str) and got, got


def test_options_combo_box_by_index_and_text(program: Program, ui: Ui) -> None:
    # ConfigGroup's drop-down entry (a combo box), by index, then by its own text.
    open_page(ui, "General")
    box = "configEntry_Devices_Devicechangebehavior"
    first = wtools.set_value(ui, TITLE, box, 0)
    second = wtools.set_value(ui, TITLE, box, 1)
    assert first and second and first != second, (first, second)
    assert wtools.set_value(ui, TITLE, box, first) == first


def test_options_spin_box_is_set_and_typed(program: Program, ui: Ui) -> None:
    # ConfigGroup's whole-number box (JGSpinBox): set, then typed into.
    open_page(ui, "General")
    days = "configEntry_History_Daystokeepchanges"
    assert int(wtools.set_value(ui, TITLE, days, 45)) == 45
    ui.type(TITLE, days, "60")
    assert _field_text(ui, days) == "60"


def test_options_decimal_box_is_set_and_typed(program: Program, ui: Ui) -> None:
    # ConfigGroup's decimal box (FloatSpinBox): the inner box takes the outer
    # name plus "Field", so each use is reachable.
    open_page(ui, "Actions")
    box = "configEntry_DoubleTap_DurationField"
    ui.type(TITLE, box, "0.35")
    assert _field_text(ui, box) in ("0.35", "0.350")
    # window.set takes and gives a decimal box's decimal value (S44, to-do 223).
    assert float(wtools.set_value(ui, TITLE, box, 0.25)) == 0.25


def test_options_slider_is_found_by_name(program: Program, ui: Ui) -> None:
    # OptionUiScale's slider. It is turned off here (the program's own rule: it
    # follows the Windows scaling it runs under), so the call is refused for
    # that, not for a missing name ("No item 'uiScale'").
    open_page(ui, "Interface")
    with pytest.raises(CallError) as refused:
        wtools.set_value(ui, TITLE, "uiScale", 100)
    assert "turned off" in str(refused.value), str(refused.value)
    assert "No item" not in str(refused.value)


def test_trace_tab_show_box_is_set_by_text(program: Program, ui: Ui) -> None:
    # LiveLogTrace's "Show" drop-down (a combo box), by text, then back.
    ui.open("debug.liveLog", LOG)
    ui.press(LOG, "Trace")
    wtools.wait(ui, LOG, lambda i: bool(wtools.named_all(i, "traceTree")), "the Trace tab")
    assert wtools.set_value(ui, LOG, "traceShow", "Warnings") == "Warnings"
    assert wtools.set_value(ui, LOG, "traceShow", "All") == "All"
