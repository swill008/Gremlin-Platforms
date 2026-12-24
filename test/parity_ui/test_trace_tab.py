# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""Live Log Reader > Trace (D-01-TRACE), through the program's own window
calls (D-RUST-J-WINDOW-TESTS). The same checks as test/unit/test_trace_tab.py,
which drives PySide6 and the trace module inside the process.

The Trace tab opens by a click, a device is selected by a click, Tracing is
turned on by a click; then tracing is on, red debug mode shows, Debug >
Tracing is checked, and it all stays on when the window closes. Trace lines
show in the tab, and Save Diagnostics puts trace.log in its zip. No QML
warnings from the new files.

What differs: the trace module's own state (`trace.ticked(...)`,
`trace.osc_ticked()`) is read from what the window shows instead (the
checkbox's colour, the "k of 5" count, the status line "1 device"). The probe
line the old test wrote with `trace.event` is replaced by lines the program
writes itself when tracing starts ("Tracing on" and the State block, which the
tab shows folded, "State (N lines) ▸", 01 S185 (1)).

The feature tour (2026-12-23, D-TOUR-2026-12-23): a row is named by its key or
its name (a stick's Out-of-step check "<device> / Out-of-step check"), the
headings show short names, the status bar counts "N plugged in · M not plugged
in", Points shows a count at one size, and the Trace options panel points to
Options › Logs with a Clear Log button; Show Trace File and Open Logs Folder are
Log Files….
"""

from __future__ import annotations

import collections
import os
import pathlib
import time
import zipfile
from collections.abc import Callable, Iterator

import pytest
from behaviour.harness import (  # pyright: ignore[reportMissingImports]
    AnotherCopyOpen,
    Program,
)

from . import wtools
from .harness import POLL_S, WAIT_S, Item, Ui, has_text

LOG = "Live Log Reader"
LOG_FILES = "Log Files"
OPTIONS = "Options"
# The Options › Logs row the Trace tab's "Log file settings" points to (01 S248).
TRACE_SIZE_ROW = "Trace file (trace.log) up to (MB)"
SIZE = (1200, 4000)  # tall: the list draws only the rows in view
OSC_AREAS = ("Receive", "Inputs", "Output", "Feedback", "Setup and files")
MEMORY_PARTS = ("Process", "Windows", "Breakdown", "QML objects")
QT_CATEGORIES = ("Memory", "Speed")
# A row's object name carries its shown short name (01 S146 (4): the note in
# "Live Log (read and draw)" moved into the tool tip, so the row reads "Live Log").
# 01 S225 (trace-tab-future-rows.png): the two new Response Times checkboxes after Live Log,
# and the seven rows after the Qt categories row, by their names only.
NEW_RESPONSE_PARTS = ("Calls per window open", "Startup")
NEW_ROWS = (
    "API",
    "Redraws",
    "Path",
    "User actions",
    "System",
    "Plugin activity",
    "Files",
)
OSC_TEST_STATUS = (
    "OSC test mode: listening on 127.0.0.1:{port} only. Your OSC settings are paused "
    "until you switch it off."
)
STARTED = "Tracing on"


def _folded_state(items: list[Item]) -> Item | None:
    """The State block's folded line, "State (N lines) ▸"."""
    return next(
        (
            i
            for i in items
            if str(i["text"]).startswith("State (")
            and str(i["text"]).endswith(" lines) \u25b8")
        ),
        None,
    )


@pytest.fixture(scope="module")
def program(tmp_path_factory: pytest.TempPathFactory) -> Iterator[Program]:
    """The program with Qt's binding-removal notes on (the QML warnings the
    last test looks for are read from qt.log)."""
    started = Program(tmp_path_factory.mktemp("parity-ui-trace"))
    old = os.environ.get("QT_LOGGING_RULES")
    os.environ["QT_LOGGING_RULES"] = "qt.qml.binding.removal.info=true"
    try:
        try:
            started.start()
        except AnotherCopyOpen as e:
            pytest.skip(str(e))
        yield started
    finally:
        started.stop()
        if old is None:
            os.environ.pop("QT_LOGGING_RULES", None)
        else:
            os.environ["QT_LOGGING_RULES"] = old


@pytest.fixture(autouse=True)
def tracing_off_after(program: Program) -> Iterator[None]:
    """Tracing is the program's own state: each test leaves it off."""
    yield
    if program.call("state")["tracing"]:
        program.call("command.run", id="debug.tracing")


def _main(ui: Ui) -> str:
    return ui.titles()[0]


def _open_trace(ui: Ui) -> list[Item]:
    ui.open("debug.liveLog", LOG)
    wtools.resize(ui, LOG, *SIZE)
    ui.act(LOG, "liveLog.tab", value="Trace")
    return wtools.wait(
        ui,
        LOG,
        lambda i: bool(wtools.named_all(i, "traceTree")),
        "the Trace tab's list",
    )


def _tick(items: list[Item], prefix: str) -> Item:
    """The first checkbox whose name starts with `prefix`."""
    return next(i for i in items if str(i["name"]).startswith(prefix))


def _api_tick(ui: Ui, prefix: str, checked: bool) -> None:
    """Selects or clears the row whose checkbox starts with `prefix`, by its action."""
    name = str(_tick(wtools.read(ui, LOG), prefix)["name"])
    ui.act(LOG, "liveLog.trace.select", row=name.split("_", 2)[2], checked=checked)


def _click_tick(ui: Ui, prefix: str) -> list[Item]:
    name = str(_tick(wtools.read(ui, LOG), prefix)["name"])
    before = wtools.first(wtools.read(ui, LOG), name)["color"]
    # real click: the checkbox's click and what it shows is what is tested
    wtools.click(ui, LOG, name)
    return wtools.wait(
        ui,
        LOG,
        lambda i: (
            wtools.first(i, name)["color"] != before
            or wtools.first(i, name)["text"] != ""
        ),
        f"'{name}' changed by a click",
    )


def _count_of_five(items: list[Item]) -> str:
    return next(str(i["text"]) for i in items if str(i["text"]).endswith(" of 5"))


def _debug_menu_tracing_checked(ui: Ui) -> bool:
    """Opens the main window's Debug menu and reads the Tracing check."""
    # real click: what the Debug menu shows
    ui.press(_main(ui), "Debug")
    items = wtools.wait(
        ui,
        _main(ui),
        lambda i: any(r.get("popup") and r["text"] == "Tracing" for r in i),
        "the Debug menu",
    )
    checked = next(r for r in items if r.get("popup") and r["text"] == "Tracing").get(
        "checked"
    )
    wtools.key(ui, _main(ui), "Esc")
    return bool(checked)


def _frame_shown(ui: Ui, title: str) -> bool:
    return bool(wtools.named_all(wtools.read(ui, title), "gremlinDebugFrame"))


def _tracing_on(program: Program, ui: Ui) -> None:
    ui.act(LOG, "liveLog.trace.switch", checked=True)
    assert program.call("state")["tracing"] is True


def test_tracing_is_off_at_start(program: Program) -> None:
    assert program.call("state")["tracing"] is False


def test_trace_tab_opens_and_a_device_is_ticked_by_a_click(ui: Ui) -> None:
    items = _open_trace(ui)
    device = str(_tick(items, "traceTick_device_")["name"])
    unticked = wtools.first(items, device)["color"]
    # The device opens to its controls by a click on its name.
    if not wtools.named_all(items, "traceTick_control_X Axis"):
        ui.act(LOG, "liveLog.trace.toggleOpen", row=device.split("_", 2)[2])
    items = wtools.wait(
        ui,
        LOG,
        lambda i: bool(wtools.named_all(i, "traceTick_control_X Axis")),
        "the device's controls",
    )
    control_unticked = wtools.first(items, "traceTick_control_X Axis")["color"]
    ticked = _click_tick(ui, device)
    assert wtools.first(ticked, device)["color"] != unticked
    assert wtools.first(ticked, "traceTick_control_X Axis")["color"] != control_unticked
    status = wtools.first(ticked, "traceStatusTicked")["text"]
    assert str(status).startswith("<b>1</b> plugged in · <b>0</b> not plugged in"), (
        status
    )
    _click_tick(ui, device)  # leave it cleared


def test_osc_row_and_areas_tick_by_click(ui: Ui) -> None:
    items = _open_trace(ui)
    assert all(wtools.named_all(items, f"traceRow_osc-area_{n}") for n in OSC_AREAS), (
        "the OSC row's five areas"
    )
    assert wtools.named_all(items, "traceTick_osc_OSC")
    none = wtools.first(items, "traceTick_osc_OSC")["color"]
    assert _count_of_five(items) == "0 of 5"
    area = wtools.first(items, "traceTick_osc-area_Receive")["color"]
    # One area: the row is partly selected, "1 of 5"; only that area is selected.
    one = _click_tick(ui, "traceTick_osc-area_Receive")
    assert _count_of_five(one) == "1 of 5"
    assert wtools.first(one, "traceTick_osc_OSC")["text"] == "\u2013"
    assert wtools.first(one, "traceTick_osc-area_Receive")["color"] != area
    for other in OSC_AREAS[1:]:
        assert wtools.first(one, f"traceTick_osc-area_{other}")["color"] == area
    # The row: all five; again: none.
    everything = _click_tick(ui, "traceTick_osc_OSC")
    assert _count_of_five(everything) == "5 of 5"
    assert wtools.first(everything, "traceTick_osc_OSC")["color"] != none
    nothing = _click_tick(ui, "traceTick_osc_OSC")
    assert _count_of_five(nothing) == "0 of 5"
    assert wtools.first(nothing, "traceTick_osc_OSC")["color"] == none
    # The Points filter has an OSC choice.
    # real click: what the Points menu shows
    ui.press(LOG, "Points: All \u25be")
    ui.wait_for(LOG, stable=True)
    assert "OSC" in ui.popup_texts()
    wtools.key(ui, LOG, "Esc")


def _count_of(items: list[Item], parent: str, total: int) -> str:
    """The "k of N" shown on the row `parent` (traceRow_<kind>_<text>)."""
    row = wtools.first(items, parent)
    return next(
        str(i["text"])
        for i in items
        if str(i["text"]).endswith(f" of {total}")
        and 0 <= int(i["y"]) - int(row["y"]) < int(row["height"])
    )


def test_memory_and_qt_categories_rows_are_as_the_picture(ui: Ui) -> None:
    """trace-tab-memory-and-qt-rows.png: both rows after Response Times, nothing
    selected."""
    items = _open_trace(ui)
    names = [str(i["name"]) for i in items if str(i["name"]).startswith("traceRow_")]
    after = names.index("traceRow_response-part_Startup")
    assert names[after + 1 : after + 1 + 1 + 4 + 1 + 2] == [
        "traceRow_memory_Memory",
        *(f"traceRow_memory-part_{n}" for n in MEMORY_PARTS),
        "traceRow_qt-categories_Qt categories",
        *(f"traceRow_qt-category_{n}" for n in QT_CATEGORIES),
    ]
    assert _count_of(items, "traceRow_memory_Memory", 4) == "0 of 4"
    assert _count_of(items, "traceRow_qt-categories_Qt categories", 2) == "0 of 2"


def test_the_seven_rows_and_two_ticks_are_as_the_picture(ui: Ui) -> None:
    """01 S225, trace-tab-future-rows.png: Calls per window open and Startup after
    Live Log ("0 of 9"); API to Files last, after the Qt categories row; nothing
    selected."""
    items = _open_trace(ui)
    names = [str(i["name"]) for i in items if str(i["name"]).startswith("traceRow_")]
    live_log = names.index("traceRow_response-part_Live Log")
    assert names[live_log + 1 : live_log + 3] == [
        f"traceRow_response-part_{n}" for n in NEW_RESPONSE_PARTS
    ]
    assert _count_of(items, "traceRow_response_Response Times", 9) == "0 of 9"
    speed = names.index("traceRow_qt-category_Speed")
    assert names[speed + 1 :] == [f"traceRow_trace-row_{n}" for n in NEW_ROWS]
    timing = "traceTick_timing_Timing"
    off = wtools.first(items, timing)["color"]
    for n in NEW_ROWS:
        assert wtools.first(items, f"traceTick_trace-row_{n}")["color"] == off, n
    for n in NEW_RESPONSE_PARTS:
        assert wtools.first(items, f"traceTick_response-part_{n}")["color"] == off, n


def test_a_new_row_and_a_new_tick_tick_by_click(ui: Ui) -> None:
    items = _open_trace(ui)
    off = wtools.first(items, "traceTick_trace-row_User actions")["color"]
    on = _click_tick(ui, "traceTick_trace-row_User actions")
    assert wtools.first(on, "traceTick_trace-row_User actions")["color"] != off
    for other in NEW_ROWS:
        if other != "User actions":
            tick = f"traceTick_trace-row_{other}"
            assert wtools.first(on, tick)["color"] == off, other
    back = _click_tick(ui, "traceTick_trace-row_User actions")
    assert wtools.first(back, "traceTick_trace-row_User actions")["color"] == off
    # A new Response Times checkbox: "1 of 9", the row partly selected; again: "0 of 9".
    one = _click_tick(ui, "traceTick_response-part_Startup")
    assert _count_of(one, "traceRow_response_Response Times", 9) == "1 of 9"
    assert wtools.first(one, "traceTick_response_Response Times")["text"] == "\u2013"
    none = _click_tick(ui, "traceTick_response-part_Startup")
    assert _count_of(none, "traceRow_response_Response Times", 9) == "0 of 9"


def test_a_new_row_is_ticked_by_its_action_name(ui: Ui) -> None:
    items = _open_trace(ui)
    tick = "traceTick_trace-row_Plugin activity"
    off = wtools.first(items, tick)["color"]
    ui.act(LOG, "liveLog.trace.select", row="Plugin activity", checked=True)
    items = wtools.wait(
        ui,
        LOG,
        lambda i: wtools.first(i, tick)["color"] != off,
        "the Plugin activity row ticked by its action name",
    )
    assert wtools.first(items, "traceTick_trace-row_Files")["color"] == off
    ui.act(LOG, "liveLog.trace.select", row="Plugin activity", checked=False)


def test_the_points_menu_names_the_seven_rows_after_memory(ui: Ui) -> None:
    """trace-tab-future-rows.png: each new point by its row's name, after Memory and
    before Out of step."""
    _open_trace(ui)
    # real click: what the Points menu shows
    ui.press(LOG, "Points: All \u25be")
    ui.wait_for(LOG, stable=True)
    popup = ui.popup_texts()
    at = popup.index("Memory")
    assert popup[at + 1 : at + 1 + len(NEW_ROWS) + 1] == [*NEW_ROWS, "Out of step"]
    wtools.key(ui, LOG, "Esc")


def test_memory_and_qt_categories_rows_tick_by_click(ui: Ui) -> None:
    items = _open_trace(ui)
    off = wtools.first(items, "traceTick_memory-part_Windows")["color"]
    one = _click_tick(ui, "traceTick_memory-part_Windows")
    assert wtools.first(one, "traceTick_memory-part_Windows")["color"] != off
    assert wtools.first(one, "traceTick_memory_Memory")["text"] == "\u2013"
    assert _count_of(one, "traceRow_memory_Memory", 4) == "1 of 4"
    for other in ("Process", "Breakdown", "QML objects"):
        assert wtools.first(one, f"traceTick_memory-part_{other}")["color"] == off
    # The row: all four; again: none.
    everything = _click_tick(ui, "traceTick_memory_Memory")
    assert _count_of(everything, "traceRow_memory_Memory", 4) == "4 of 4"
    nothing = _click_tick(ui, "traceTick_memory_Memory")
    assert _count_of(nothing, "traceRow_memory_Memory", 4) == "0 of 4"
    # Qt categories: one by click, then the row.
    category = _click_tick(ui, "traceTick_qt-category_Speed")
    assert _count_of(category, "traceRow_qt-categories_Qt categories", 2) == "1 of 2"
    assert wtools.first(category, "traceTick_qt-category_Memory")["color"] == off
    both = _click_tick(ui, "traceTick_qt-categories_Qt categories")
    assert _count_of(both, "traceRow_qt-categories_Qt categories", 2) == "2 of 2"
    none = _click_tick(ui, "traceTick_qt-categories_Qt categories")
    assert _count_of(none, "traceRow_qt-categories_Qt categories", 2) == "0 of 2"
    # Memory has its own Points choice, after Response Times.
    # real click: what the Points menu shows
    ui.press(LOG, "Points: All \u25be")
    ui.wait_for(LOG, stable=True)
    popup = ui.popup_texts()
    assert popup.index("Memory") == popup.index("Response Times") + 1
    wtools.key(ui, LOG, "Esc")


def test_the_qt_category_is_ticked_by_its_action_name(ui: Ui) -> None:
    """ "Memory" alone is the Memory row; the Qt category is "Qt categories /
    Memory"."""
    items = _open_trace(ui)
    off = wtools.first(items, "traceTick_qt-category_Memory")["color"]
    ui.act(LOG, "liveLog.trace.select", row="Qt categories / Memory", checked=True)
    items = wtools.wait(
        ui,
        LOG,
        lambda i: wtools.first(i, "traceTick_qt-category_Memory")["color"] != off,
        "the Qt category ticked by its action name",
    )
    assert wtools.first(items, "traceTick_memory-part_Process")["color"] == off
    ui.act(LOG, "liveLog.trace.select", row="Qt categories / Memory", checked=False)


def test_screen_saver_mode_row_ticks_by_click(ui: Ui) -> None:
    items = _open_trace(ui)
    name = str(_tick(items, "traceTick_screen-saver_")["name"])
    off = wtools.first(items, name)["color"]
    on = _click_tick(ui, "traceTick_screen-saver_")
    assert wtools.first(on, name)["color"] != off
    back = _click_tick(ui, "traceTick_screen-saver_")
    assert wtools.first(back, name)["color"] == off


def test_switch_turns_on_tracing_red_debug_mode_and_menu_check(
    program: Program, ui: Ui
) -> None:
    _open_trace(ui)
    assert not _frame_shown(ui, LOG)
    assert not _frame_shown(ui, _main(ui))
    assert not _debug_menu_tracing_checked(ui)
    _tracing_on(program, ui)
    items = wtools.wait(
        ui,
        LOG,
        lambda i: bool(wtools.named_all(i, "gremlinDebugFrame")),
        "the red debug frame",
    )
    assert _frame_shown(ui, _main(ui))
    assert _debug_menu_tracing_checked(ui)
    since = wtools.first(items, "traceSince")["text"]
    assert str(since).startswith("since "), since


def test_tracing_keeps_running_when_the_window_closes(program: Program, ui: Ui) -> None:
    _open_trace(ui)
    _tracing_on(program, ui)
    ui.close(LOG)
    assert program.call("state")["tracing"] is True
    assert _debug_menu_tracing_checked(ui)
    assert _frame_shown(ui, _main(ui))


def test_trace_lines_show_in_the_tab(program: Program, ui: Ui) -> None:
    _open_trace(ui)
    _api_tick(ui, "traceTick_device_", True)
    _tracing_on(program, ui)
    items = wtools.wait(
        ui,
        LOG,
        lambda i: has_text(i, STARTED) and _folded_state(i) is not None,
        "the lines tracing writes when it starts, the State block folded",
    )
    assert "lines" in str(wtools.first(items, "traceStatusLines")["text"])
    _api_tick(ui, "traceTick_device_", False)


def test_save_diagnostics_has_trace_log(
    program: Program, ui: Ui, tmp_path: pathlib.Path
) -> None:
    _open_trace(ui)
    _api_tick(ui, "traceTick_device_", True)
    _tracing_on(program, ui)
    wtools.wait(ui, LOG, lambda i: has_text(i, STARTED), "trace lines")
    _api_tick(ui, "traceTick_device_", False)
    ui.open("help.diagnostics", "Save Diagnostics")
    wtools.wait_save_enabled(ui)  # Save stays off until the file list is complete
    dest = tmp_path / "diag.zip"
    program.call("test.answer_dialog", path=str(dest))
    pressed = ui.act("Save Diagnostics", "diagnostics.save")
    assert pressed["ran"] is True, pressed
    wtools.wait(
        ui,
        "Save Diagnostics",
        lambda i: any(str(r["text"]).startswith("Diagnostics saved") for r in i),
        "the saved zip",
    )
    with zipfile.ZipFile(dest) as zf:
        names = sorted(zf.namelist())
        trace = next((n for n in names if n.endswith("trace.log")), None)
        assert "logs/trace.log" in names, names
        assert trace is not None
        text = zf.read(trace).decode("utf-8")
    assert "Tracing on" in text


def test_debug_menu_tracing_turns_it_off(program: Program, ui: Ui) -> None:
    _open_trace(ui)
    _tracing_on(program, ui)
    # real click: what the Debug menu shows
    ui.press(_main(ui), "Debug")
    wtools.wait(
        ui,
        _main(ui),
        lambda i: any(r.get("popup") and r["text"] == "Tracing" for r in i),
        "the Debug menu",
    )
    # real click: the menu row is what is tested (no action call for it)
    ui.press(_main(ui), "Tracing")
    wtools.wait(ui, LOG, lambda i: has_text(i, "Tracing off"), "the switch off")
    assert program.call("state")["tracing"] is False


def test_no_qml_warnings_from_the_trace_tab(program: Program, ui: Ui) -> None:
    _open_trace(ui)
    _tracing_on(program, ui)
    ui.close(LOG)
    log = program.home / "Gremlin Platforms" / "logs" / "qt.log"
    text = log.read_text("utf-8", "replace") if log.is_file() else ""
    seen = text + program.output(100000)
    bad = [
        line
        for line in seen.splitlines()
        if "LiveLogTrace.qml" in line
        or "DialogLiveLog.qml" in line
        or "main_commands.js" in line
        or "trace_model" in line
    ]
    assert bad == [], "\n".join(bad)


def test_osc_test_mode_switch_status_and_send_test_message(ui: Ui) -> None:
    """09 S178-S180 (OSC-SWITCH): the OSC area's switch is off at start; on, it
    shows the status line and Send test message, whose message comes back
    through the real receive path; off, both go again. Off-screen like every
    window here (the harness runs the program on the test desktop)."""
    items = _open_trace(ui)
    assert wtools.named_all(items, "traceOscTestMode"), "the switch is in the OSC area"
    assert not wtools.named_all(items, "traceOscSendTest"), "no button while off"
    assert not wtools.named_all(items, "traceOscTestStatus"), "no status line while off"
    ui.act(LOG, "liveLog.trace.oscTestMode", checked=True)
    on = wtools.wait(
        ui,
        LOG,
        lambda i: bool(wtools.named_all(i, "traceOscTestStatus")),
        "the status line while OSC test mode is on",
    )
    status = str(wtools.first(on, "traceOscTestStatus")["text"])
    assert status.startswith("OSC test mode: listening on 127.0.0.1:"), status
    port = status.split("127.0.0.1:")[1].split(" ")[0]
    assert status == OSC_TEST_STATUS.format(port=port)
    assert wtools.named_all(on, "traceOscSendTest"), "the button shows while on"
    ui.act(LOG, "liveLog.trace.oscSendTest")
    done = wtools.wait(
        ui,
        LOG,
        lambda i: bool(wtools.named_all(i, "traceOscTestResult")),
        "the test message's result",
    )
    result = str(wtools.first(done, "traceOscTestResult")["text"])
    assert result.startswith("Test message received in ") and result.endswith(" ms."), (
        result
    )
    ui.act(LOG, "liveLog.trace.oscTestMode", checked=False)
    off = wtools.wait(
        ui,
        LOG,
        lambda i: not wtools.named_all(i, "traceOscTestStatus"),
        "the status line gone after the switch is turned off",
    )
    assert not wtools.named_all(off, "traceOscSendTest")


def test_a_sticks_out_of_step_check_is_named_after_it_and_found_by_its_key(
    ui: Ui,
) -> None:
    """T7 (01 S146 (1), 13 S124): to an action the row is "<device> / Out-of-step
    check", so each stick's is its own."""
    items = _open_trace(ui)
    device = str(_tick(items, "traceTick_device_")["name"]).split("_", 2)[2]
    oos = "traceTick_oos_Out-of-step check"
    off = wtools.first(items, oos)["color"]
    ui.act(
        LOG, "liveLog.trace.select", row=f"{device} / Out-of-step check", checked=True
    )
    wtools.wait(
        ui,
        LOG,
        lambda i: wtools.first(i, oos)["color"] != off,
        "the stick's own Out-of-step check selected by its name",
    )
    ui.act(
        LOG, "liveLog.trace.select", row=f"{device} / Out-of-step check", checked=False
    )
    wtools.wait(
        ui, LOG, lambda i: wtools.first(i, oos)["color"] == off, "and cleared again"
    )


def test_points_shows_a_count_and_keeps_its_size(ui: Ui) -> None:
    """T25 (01 S149 (1), 09 S196): clearing a point made the button list the rest and
    the window grow; now it reads "18 of 19" at one size."""
    items = _open_trace(ui)
    before = wtools.first(items, "tracePoints")
    ui.act(LOG, "liveLog.trace.point", row="Raw", checked=False)
    after = wtools.wait(
        ui,
        LOG,
        lambda i: str(wtools.first(i, "tracePoints")["text"]) != before["text"],
        "the Points count",
    )
    points = wtools.first(after, "tracePoints")
    assert points["text"] == "Points: 18 of 19 \u25be", points["text"]
    assert points["width"] == before["width"]
    ui.act(LOG, "liveLog.trace.point", row="Raw", checked=True)


def test_the_log_files_buttons_and_the_options_panel(ui: Ui) -> None:
    """T28 (01 S149 (3)-(5), S250; pictures 3, 5 and 6): Log Files… on the Trace and
    Debug tabs; the options panel points to Options › Logs and has Clear Log, and no
    Max size."""
    items = _open_trace(ui)
    assert wtools.first(items, "traceLogFiles")["text"] == "Log Files\u2026"
    assert not any(
        has_text(items, t) for t in ("Show Trace File", "(one older copy kept)")
    )
    # real click: what the options panel shows
    ui.press(LOG, "Options \u25be")
    panel = wtools.wait(
        ui,
        LOG,
        lambda i: bool(wtools.named_all(i, "traceLogSettings")),
        "the Trace options panel",
    )
    assert "Log file settings: see Options" in str(
        wtools.first(panel, "traceLogSettings")["text"]
    )
    assert wtools.first(panel, "traceClearLog")["text"] == "Clear Log"
    assert not wtools.named_all(panel, "traceMaxSize")
    wtools.key(ui, LOG, "Esc")
    ui.act(LOG, "liveLog.tab", value="Debug")
    debug = wtools.wait(
        ui,
        LOG,
        lambda i: bool(wtools.named_all(i, "liveLogLogFiles")),
        "the Debug tab's Log Files… button",
    )
    assert not has_text(debug, "Open Logs Folder")


def test_the_log_files_and_log_settings_actions_open_what_they_name(ui: Ui) -> None:
    """T28 (01 S149 (3), (4), S248, S250): each tab's Log Files… opens the Log Files
    window, and "Log file settings" opens Options at its Logs section with the trace
    size row. TRACE-UI's link opened Options showing nothing, and a test that only read
    the buttons' texts passed."""
    _open_trace(ui)
    for action in ("liveLog.trace.logFiles", "liveLog.debug.logFiles"):
        ui.act(LOG, action)
        ui.wait_for(LOG_FILES)
        assert LOG_FILES in ui.shown_titles(), (action, ui.shown_titles())
        ui.close(LOG_FILES)
        ui.wait_for(LOG_FILES, gone=True)
    ui.act(LOG, "liveLog.trace.logSettings")
    # The Logs section is the one page with the trace size row.
    ui.wait_for(OPTIONS, text=TRACE_SIZE_ROW, stable=True)
    assert has_text(wtools.read(ui, OPTIONS), TRACE_SIZE_ROW)
    ui.close(OPTIONS)
    ui.wait_for(OPTIONS, gone=True)


def test_the_list_folds_to_a_tab_and_opens_again(ui: Ui) -> None:
    """T10 (01 S146 (4), trace-list-tab.png): folded, the list leaves a tab on the trace
    view's edge; the tab opens it again."""
    _open_trace(ui)
    ui.act(LOG, "liveLog.trace.foldList", checked=True)
    folded = wtools.wait(
        ui,
        LOG,
        lambda i: bool(wtools.named_all(i, "traceListTab")),
        "the folded list's tab",
    )
    assert not wtools.named_all(folded, "traceTree")
    ui.act(LOG, "liveLog.trace.foldList", checked=False)
    wtools.wait(
        ui,
        LOG,
        lambda i: (
            bool(wtools.named_all(i, "traceTree"))
            and not wtools.named_all(i, "traceListTab")
        ),
        "the list open again",
    )


# A second stick for the row-name check (test mode's `test.plug`; unplugged at the end).
SECOND_STICK = "Trace Second Stick"


def _row_names(ui: Ui) -> list[str]:
    """The names an action can give a Trace row: `liveLog.trace.select`'s choices, every
    row of the list with a key, as the view declares them (13 S124)."""
    select = next(a for a in ui.actions(LOG) if a["id"] == "liveLog.trace.select")
    return [str(n) for n in select["args"][0]["choices"]]


def _shared_names(names: list[str]) -> list[str]:
    """The names more than one row has, compared as the one shared row lookup compares
    them (qml/row_lookup.js: trimmed, without case)."""
    counts = collections.Counter(n.strip().lower() for n in names)
    return sorted(n for n, k in counts.items() if k > 1)


def _has_controls(names: list[str], device: str) -> bool:
    """The device is open: its controls are rows ("<device> / X Axis"), besides its
    Out-of-step check, which shows while it is closed too."""
    oos = f"{device} / Out-of-step check"
    return any(n.startswith(f"{device} / ") and n != oos for n in names)


def _names_when(ui: Ui, ready: Callable[[list[str]], bool], what: str) -> list[str]:
    """The row names once `ready` says so (bounded, `WAIT_S`)."""
    deadline = time.monotonic() + WAIT_S
    while True:
        names = _row_names(ui)
        if ready(names):
            return names
        if time.monotonic() >= deadline:
            raise AssertionError(f"Waited {WAIT_S:.0f} s for {what}; the rows: {names}")
        time.sleep(POLL_S)


def test_no_two_trace_rows_share_a_name(program: Program, ui: Ui) -> None:
    """ROWLOOKUP-LIVE (13 S124: two rows in one tree never share a name; 01 S146 (1)):
    on the live Trace tab, with two sticks plugged in and both open, every row an
    action can name has a name of its own. TRACE-OOS-SAME-NAME came from a live run
    with several sticks, every stick's Out-of-step row under one name; the only
    whole-tree check was over a fake. A tripwire, not a bug fix: it passes on today's
    program and fails when a row is added whose name another row already has."""
    # The check itself finds a name two rows share, without case.
    assert _shared_names(["A / Out-of-step check", " a / out-of-step check", "B"]) == [
        "a / out-of-step check"
    ]
    _open_trace(ui)
    plugged = program.call(
        "test.plug", name=SECOND_STICK, axes=2, buttons=2, hats=1, settle=True
    )
    opened: list[str] = []
    try:
        # The rows are read from the view's own row names (every row of the tree,
        # also those below the window's bottom edge: the list shows only the rows
        # in view, so a Tick lookup misses a stick listed under an open one).
        oos = " / Out-of-step check"
        names = _names_when(
            ui,
            lambda n: f"{SECOND_STICK}{oos}" in n,
            "the second stick's row",
        )
        devices = [n[: -len(oos)] for n in names if n.endswith(oos)]
        assert len(devices) >= 2, devices
        for device in devices:
            if not _has_controls(_row_names(ui), device):
                ui.act(LOG, "liveLog.trace.toggleOpen", row=device)
                opened.append(device)
                _names_when(
                    ui,
                    lambda n, d=device: _has_controls(n, d),
                    f"the controls of '{device}'",
                )
        names = _row_names(ui)
        assert all(_has_controls(names, d) for d in devices), names
        assert _shared_names(names) == [], names
    finally:
        for device in opened:
            ui.act(LOG, "liveLog.trace.toggleOpen", row=device)
        program.call("test.unplug", device=plugged["device"], settle=True)
