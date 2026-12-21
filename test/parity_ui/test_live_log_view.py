# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""The Live Log Reader's Debug view draws its lines without a click: after a
long log, a short one used to sit in the right place but blank (Qt's text
edit didn't draw the lines now in view) until the view was clicked. Checked
through the program's own window calls by the pixels drawn in a screenshot
of the window (D-RUST-J-WINDOW-TESTS). The same checks as
test/unit/test_live_log_view.py, which drives PySide6 inside the process.

What differs: the view's scroll position (`contentY <= 0.5`) is a QML
property no window call reads; a short log drawn in the top left part of the
view, where it sits when it is scrolled to its start, is what is checked. The
Show and Log boxes are chosen by clicking them and their entries (no call
sets a box that has no objectName).
"""

from __future__ import annotations

import pathlib
import time

from behaviour.harness import Program  # pyright: ignore[reportMissingImports]
from PySide6 import QtGui

from . import wtools
from .harness import WAIT_S, Item, Ui, has_text, named

TITLE = "Live Log Reader"
SIZE = (1200, 800)
LONG = 400
SHORT = 4


def _write_logs(program: Program) -> None:
    """A long log and a short one (the program's own system.log is kept)."""
    logs = program.home / "Gremlin Platforms" / "logs"
    logs.mkdir(parents=True, exist_ok=True)
    (logs / "event.log").write_text(
        "".join(
            f"2026-10-04 10:{i // 60:02d}:{i % 60:02d} Button {i} pressed\n"
            for i in range(LONG)
        ),
        encoding="utf-8",
    )
    (logs / "qt.log").write_text(
        "".join(f"2026-10-04 11:00:0{i} qt line {i}\n" for i in range(SHORT)),
        encoding="utf-8",
    )


def _open_debug(program: Program, ui: Ui) -> list[Item]:
    """The Debug tab on the System log, showing All (the window keeps the
    last choices between tests)."""
    _write_logs(program)
    ui.open("debug.liveLog", TITLE)
    wtools.resize(ui, TITLE, *SIZE)
    items = _show_debug(ui)
    for which, wanted in ((LOG_BOX, "System"), (SHOW_BOX, "All")):
        if _box(items, which)["text"] != wanted:
            _choose(ui, which, wanted)
            items = wtools.read(ui, TITLE)
    return items


def _show_debug(ui: Ui) -> list[Item]:
    ui.act(TITLE, "liveLog.tab", value="Debug")
    return wtools.wait(ui, TITLE, lambda i: has_text(i, "Clear Log"), "the Debug tab")


def _entries(items: list[Item]) -> int | None:
    for item in items:
        text = str(item.get("text", ""))
        if text.endswith(" entries") and text.split()[0].isdigit():
            return int(text.split()[0])
    return None


LOG_BOX, SHOW_BOX = 0, 1


def _box(items: list[Item], which: int) -> Item:
    """The Log box (0) or the Show box (1): the two unnamed boxes of the
    Debug tab's top row, left to right."""
    boxes = [
        i
        for i in items
        if i["kind"] == "field" and not i["name"] and i["y"] < 100 and i["width"] < 120
    ]
    return sorted(boxes, key=lambda i: i["x"])[which]


def _choose(ui: Ui, which: int, entry: str) -> None:
    """Opens the Log or Show box and picks `entry`."""
    items = wtools.read(ui, TITLE)
    # real click: the Log and Show boxes have no action
    wtools.click(ui, TITLE, wtools.centre(_box(items, which)))
    menu = wtools.wait(
        ui,
        TITLE,
        lambda i: any(r.get("popup") and r["text"] == entry for r in i),
        f"the entry '{entry}'",
    )
    row = next(
        r
        for r in menu
        if r.get("popup") and r["text"] == entry and r["kind"] == "button"
    )
    # real click: the menu entry has no action
    wtools.click(ui, TITLE, wtools.centre(row))
    wtools.wait(
        ui,
        TITLE,
        lambda i: not any(r.get("popup") for r in i),
        f"'{entry}' chosen",
    )


def _view(items: list[Item], window_width: int) -> tuple[int, int, int, int]:
    """The Debug view's frame (x, y, width, height in window pixels): from
    under the "N entries" line to above the Diagnostic logs row. (The rich
    text item itself is the scrolled content, taller than the view.)"""
    top = next(i for i in items if _entries([i]) is not None)
    bottom = next(i for i in items if i["text"] == "Diagnostic logs")
    y = top["y"] + top["height"] + 10
    return 14, y, window_width - 28, bottom["y"] - 10 - y


def _lit_once(ui: Ui, tmp: pathlib.Path) -> int:
    """Light pixels drawn in the upper left quarter of the Debug view (its
    text), from a screenshot of the window."""
    width = wtools.geometry(ui, TITLE)["width"]
    x, y, w, h = _view(wtools.read(ui, TITLE), width)
    shot = tmp / "live-log.png"
    ui.screenshot(TITLE, str(shot))
    image = QtGui.QImage(str(shot))
    assert not image.isNull(), "no screenshot"
    ratio = image.width() / width
    part = image.copy(
        round(x * ratio),
        round(y * ratio),
        round(w * ratio * 0.5),
        round(h * ratio * 0.5),
    )
    count = 0
    for y in range(0, part.height(), 2):
        for x in range(0, part.width(), 2):
            if part.pixelColor(x, y).lightness() > 120:
                count += 1
    return count


def _lit(ui: Ui, tmp: pathlib.Path) -> int:
    """`_lit_once`, repeated for up to WAIT_S: the lines are drawn a moment
    after the model has them (the old test waited a fixed second); a view that
    stays blank until it is clicked stays at 0."""
    deadline = time.monotonic() + WAIT_S
    while True:
        lit = _lit_once(ui, tmp)
        if lit > 0 or time.monotonic() >= deadline:
            return lit
        ui.wait_for(TITLE, stable=True)


def test_a_short_log_after_a_long_one_is_drawn(
    program: Program, ui: Ui, tmp_path: pathlib.Path
) -> None:
    _open_debug(program, ui)
    _choose(ui, LOG_BOX, "Events")
    long_log = wtools.wait(
        ui, TITLE, lambda i: _entries(i) == LONG, f"{LONG} entries of the event log"
    )
    assert _entries(long_log) == LONG
    assert _lit(ui, tmp_path) > 0
    # No click: only the choice of another log.
    _choose(ui, LOG_BOX, "Qt")
    short = wtools.wait(
        ui, TITLE, lambda i: _entries(i) == SHORT, f"{SHORT} entries of the Qt log"
    )
    assert _entries(short) == SHORT
    assert _lit(ui, tmp_path) > 0


def test_the_window_opens_on_the_last_choices(program: Program, ui: Ui) -> None:
    _open_debug(program, ui)
    _choose(ui, LOG_BOX, "Qt")
    _choose(ui, SHOW_BOX, "Warning")
    items = wtools.read(ui, TITLE)
    assert _box(items, LOG_BOX)["text"] == "Qt"
    ui.type(TITLE, "searchField", "line")
    ui.act(TITLE, "liveLog.tab", value="Input Monitor")
    wtools.wait(
        ui,
        TITLE,
        lambda i: any(r["text"] == "Input Monitor" and r.get("selected") for r in i),
        "the Input Monitor tab",
    )
    ui.close(TITLE)
    ui.open("debug.liveLog", TITLE)
    again = wtools.wait(
        ui,
        TITLE,
        lambda i: any(r["text"] == "Input Monitor" and r.get("selected") for r in i),
        "the window on its last tab",
    )
    assert [r["text"] for r in again if r["kind"] == "check" and r.get("selected")] == [
        "Input Monitor"
    ]
    debug = _show_debug(ui)
    assert _box(debug, LOG_BOX)["text"] == "Qt"
    assert _box(debug, SHOW_BOX)["text"] == "Warning"
    # Find starts empty and Live off.
    assert named(debug, "searchField")["text"] == ""  # type: ignore[index]
    assert has_text(debug, "\u25cb Live")


def test_lines_set_while_the_tab_was_hidden_are_drawn(
    program: Program, ui: Ui, tmp_path: pathlib.Path
) -> None:
    _open_debug(program, ui)
    _choose(ui, LOG_BOX, "Qt")
    ui.act(TITLE, "liveLog.tab", value="Config")
    ui.close(TITLE)
    # Opens on the Config tab, with the Qt log already chosen: its lines are
    # set while the Debug tab is hidden.
    ui.open("debug.liveLog", TITLE)
    wtools.resize(ui, TITLE, *SIZE)
    _show_debug(ui)
    shown = wtools.wait(
        ui, TITLE, lambda i: _entries(i) == SHORT, f"{SHORT} entries drawn"
    )
    assert _entries(shown) == SHORT
    assert _lit(ui, tmp_path) > 0
