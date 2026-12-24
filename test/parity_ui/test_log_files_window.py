# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""Debug > Log Files... through the program's own window calls (01 S250, S248,
S140; tour T20, T28; D-RUST-J-WINDOW-TESTS). The older tests of this window,
test/unit/test_debug_menu_log_files.py, only read the QML text for the words
"Confirm.ask(" and the action ids. These open the real window, select, empty
and ask to clear files as a person does, and read what the window shows.

What is deliberately not driven: Clear with "yes" (the files go to the real
Recycle Bin, which a test must not fill) and Show (File Explorer); the questions
are asked and answered "no". The tests fail on today's code only if the
window's own action is broken, so their value is end-to-end coverage.
"""

from __future__ import annotations

import re

from behaviour.harness import Program  # pyright: ignore[reportMissingImports]

from .harness import Item, Ui, named, texts

TITLE = "Log Files"
OTHER = "zz-gap9-other.log"
SEEDED = 2048
QT_OLD = "seeded qt line, to be emptied"


def _logs(program: Program):  # noqa: ANN202
    folder = program.home / "Gremlin Platforms" / "logs"
    folder.mkdir(parents=True, exist_ok=True)
    return folder


def _seed(program: Program) -> None:
    """One log of the program's own that is in use (qt.log is only appended
    to, so a test may fill it first) and one other log, before the window lists."""
    logs = _logs(program)
    (logs / OTHER).write_text("x" * SEEDED, encoding="utf-8")
    (logs / "qt.log").write_text((QT_OLD + "\n") * 40, encoding="utf-8")


def _open(program: Program, ui: Ui) -> list[Item]:
    _seed(program)
    ui.open("debug.logFiles", TITLE)
    # The files are listed on a worker: the window shows the seeded log when done.
    ui.wait_for(TITLE, text=OTHER)
    ui.wait_for(TITLE, stable=True)
    return ui.read(TITLE)


def _action(ui: Ui, action: str) -> dict[str, object]:
    rows = {str(r["id"]): r for r in ui.actions(TITLE)}
    assert action in rows, (action, sorted(rows))
    return rows[action]


def _summary(ui: Ui) -> str:
    item = named(ui.read(TITLE), "logFilesSummary")
    assert item is not None
    return str(item["text"])


def test_the_window_opens_with_its_words_and_cancel_closes_it(
    program: Program, ui: Ui
) -> None:
    items = _open(program, ui)
    heading = named(items, "logFilesHeading")
    assert heading is not None
    assert re.fullmatch(r"Log files \(\d+, [\d.]+ (bytes|KB|MB)\)", heading["text"]), (
        heading
    )
    shown = texts(items)
    for word in ("Name", "Type", "Date", "Size", "Action", "Suggested", "All", "None"):
        assert word in shown, (word, shown)
    assert "Open Logs Folder" in shown and "Cancel" in shown
    assert any(t.startswith("The program's log files") for t in shown)
    ui.act(TITLE, "logFiles.cancel")
    ui.wait_for(TITLE, gone=True)


def test_select_none_all_and_suggested_change_the_summary_and_buttons(
    program: Program, ui: Ui
) -> None:
    _open(program, ui)
    ui.act(TITLE, "logFiles.none")
    assert _summary(ui).startswith("0 selected"), _summary(ui)
    assert _action(ui, "logFiles.clear")["enabled"] is False
    # One file by its name: the count and the Clear button follow.
    ui.act(TITLE, "logFiles.select", row=OTHER, checked=True)
    summary = _summary(ui)
    assert summary.startswith("1 selected, 2 KB"), summary
    assert _action(ui, "logFiles.clear")["enabled"] is True
    assert _action(ui, "logFiles.suggested").get("checked") is False
    # All selects every file that can be cleared (not the logs in use).
    ui.act(TITLE, "logFiles.all")
    every = _summary(ui)
    assert not every.startswith("0 selected") and not every.startswith("1 selected")
    # Suggested is the older copies only: the other log is not in it.
    ui.act(TITLE, "logFiles.suggested")
    assert _action(ui, "logFiles.suggested").get("checked") is True
    assert not _summary(ui).startswith("1 selected, 2 KB"), _summary(ui)


def test_clear_asks_the_shared_question_and_no_leaves_the_file(
    program: Program, ui: Ui
) -> None:
    _open(program, ui)
    ui.act(TITLE, "logFiles.none")
    ui.act(TITLE, "logFiles.select", row=OTHER, checked=True)
    # confirm=False answers the question "no": nothing is moved.
    ui.act(TITLE, "logFiles.clear", confirm=False)
    assert (_logs(program) / OTHER).is_file()
    assert _summary(ui).startswith("1 selected"), _summary(ui)
    ui.act(TITLE, "logFiles.clearAll", confirm=False)
    assert (_logs(program) / OTHER).is_file()


def test_empty_asks_first_then_empties_the_log_in_use_in_place(
    program: Program, ui: Ui
) -> None:
    _open(program, ui)
    qt_log = _logs(program) / "qt.log"
    assert QT_OLD in qt_log.read_text(encoding="utf-8")
    ui.act(TITLE, "logFiles.empty", row="qt.log", confirm=False)
    assert QT_OLD in qt_log.read_text(encoding="utf-8")
    ui.act(TITLE, "logFiles.empty", row="qt.log", confirm=True)
    ui.idle()
    # The log stays and the program may write to it again; the old lines are gone.
    assert qt_log.is_file()
    assert QT_OLD not in qt_log.read_text(encoding="utf-8")
