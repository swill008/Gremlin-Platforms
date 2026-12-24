# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""Debug > Log Files... through the program's own window calls (01 S250, S248,
S140; tour T20, T28; D-RUST-J-WINDOW-TESTS). The older tests of this window,
test/unit/test_debug_menu_log_files.py, only read the QML text for the words
"Confirm.ask(" and the action ids. These open the real window, select, empty
and ask to clear files as a person does, and read what the window shows.

What is deliberately not driven: Clear with "yes" (the files go to the real
Recycle Bin, which a test must not fill) and Show (File Explorer). A question is
answered "no" the way a person does: `action.run` without `confirm` leaves the
question open and reports it (`asked`, 13 S123; `confirm: false` is the same as
no `confirm`), then the box's own `message.cancel` answers No.
"""

from __future__ import annotations

import re
import time
from typing import Any

from behaviour.harness import Program  # pyright: ignore[reportMissingImports]

from .harness import POLL_S, WAIT_S, Item, Ui, named, texts

TITLE = "Log Files"
OTHER = "zz-gap9-other.log"
SECOND = "zz-gap9-second.log"
SEEDED = 2048
QT_OLD = "seeded qt line, to be emptied"


def _logs(program: Program):  # noqa: ANN202
    folder = program.home / "Gremlin Platforms" / "logs"
    folder.mkdir(parents=True, exist_ok=True)
    return folder


def _seed(program: Program) -> None:
    """One log of the program's own that is in use (qt.log is only appended
    to, so a test may fill it first) and two other logs (both in "Other logs",
    neither an older copy), before the window lists."""
    logs = _logs(program)
    (logs / OTHER).write_text("x" * SEEDED, encoding="utf-8")
    (logs / SECOND).write_text("y" * 1024, encoding="utf-8")
    (logs / "qt.log").write_text((QT_OLD + "\n") * 40, encoding="utf-8")


def _open(program: Program, ui: Ui) -> list[Item]:
    _seed(program)
    ui.open("debug.logFiles", TITLE)
    _wait_listed(ui)
    ui.wait_for(TITLE, stable=True)
    return ui.read(TITLE)


def _wait_listed(ui: Ui) -> None:
    """The files are listed on a worker. The list shows only the rows in view
    (the group "Other logs" starts folded and the window is short), so the
    seeded files are looked for in the window's own list data: the row choices
    of its `logFiles.select` action (01 S250, 13 S124), which name every file."""
    deadline = time.monotonic() + WAIT_S
    names: list[str] = []
    while True:
        choices = _action(ui, "logFiles.select")["args"][0]["choices"]
        names = [str(c) for c in choices]
        if OTHER in names and SECOND in names:
            return
        assert time.monotonic() < deadline, f"the seeded logs were never listed: {names}"
        time.sleep(POLL_S)


def _selected(ui: Ui) -> int:
    """The window's own count of selected files ("3 selected, 5 KB")."""
    found = re.match(r"(\d+) selected", _summary(ui))
    assert found, _summary(ui)
    return int(found.group(1))


def _ask_then_no(ui: Ui, action: str, **args: object) -> str:
    """Runs a destructive action without `confirm`: the shared question is
    asked (`asked` names it) and stays open; the box's own No (`message.cancel`)
    answers it and the box is gone. Returns the question's title."""
    answer = ui.act(TITLE, action, **args)
    assert answer["ran"] is True and answer.get("asked"), answer
    deadline = time.monotonic() + WAIT_S
    while "message" not in [p.get("popupKind") for p in ui.popups()]:
        assert time.monotonic() < deadline, "the question never opened"
        time.sleep(POLL_S)
    no = ui.act(TITLE, "message.cancel")
    assert no["ran"] is True, no
    assert "message" not in [p.get("popupKind") for p in ui.popups()]
    return str(answer["asked"])


def _action(ui: Ui, action: str) -> dict[str, Any]:
    rows = {str(r["id"]): r for r in ui.actions(TITLE)}
    assert action in rows, (action, sorted(rows))
    return rows[action]


def _summary(ui: Ui) -> str:
    item = named(ui.read(TITLE), "logFilesSummary")
    assert item is not None
    return str(item["text"])


def _wait_message(ui: Ui, text: str) -> None:
    """Waits until the window shows `text` as the result of its last Clear or
    Empty (`logFilesMessage`). Those run as jobs on a worker and the window
    applies their result when they end, so the window's message is the real
    "done"."""

    def shown(items: list[Item]) -> bool:
        item = named(items, "logFilesMessage")
        return item is not None and str(item.get("text", "")) == text

    ui.wait(TITLE, shown, f"the window to say '{text}'")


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
        # The list is sorted by Size, largest first, until a heading is clicked
        # (picture 7-log-files-window-after.png), so that heading reads "Size ▾".
        assert word in shown or f"{word} \u25be" in shown or f"{word} \u25b4" in shown, (
            word,
            shown,
        )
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
    # All selects every file that can be cleared (not the logs in use): at least
    # the two seeded ones, whatever else the home holds.
    ui.act(TITLE, "logFiles.all")
    every = _selected(ui)
    assert every >= 2, _summary(ui)
    # Suggested is the older copies only: neither seeded log is in it, so it
    # selects at least two fewer than All (any home).
    ui.act(TITLE, "logFiles.suggested")
    assert _action(ui, "logFiles.suggested").get("checked") is True
    assert _selected(ui) <= every - 2, (_summary(ui), every)


def test_clear_asks_the_shared_question_and_no_leaves_the_file(
    program: Program, ui: Ui
) -> None:
    _open(program, ui)
    ui.act(TITLE, "logFiles.none")
    ui.act(TITLE, "logFiles.select", row=OTHER, checked=True)
    # The question is asked, the box's No answers it: nothing is moved.
    title = _ask_then_no(ui, "logFiles.clear")
    assert title.startswith("Clear ") and title.endswith("?"), title
    assert (_logs(program) / OTHER).is_file()
    assert _summary(ui).startswith("1 selected"), _summary(ui)
    assert _ask_then_no(ui, "logFiles.clearAll") == "Clear all logs?"
    assert (_logs(program) / OTHER).is_file()
    assert (_logs(program) / SECOND).is_file()


def test_empty_asks_first_then_empties_the_log_in_use_in_place(
    program: Program, ui: Ui
) -> None:
    _open(program, ui)
    qt_log = _logs(program) / "qt.log"
    assert QT_OLD in qt_log.read_text(encoding="utf-8")
    _ask_then_no(ui, "logFiles.empty", row="qt.log")
    assert QT_OLD in qt_log.read_text(encoding="utf-8")
    done = ui.act(TITLE, "logFiles.empty", row="qt.log", confirm=True)
    assert done["ran"] is True and not done.get("asked"), done
    # Empty runs as a job on a worker (01 S250), which `wait.idle` does not cover:
    # the window says "qt.log emptied." when the job is done (S250).
    _wait_message(ui, "qt.log emptied.")
    # The log stays and the program may write to it again; the old lines are gone.
    assert qt_log.is_file()
    assert QT_OLD not in qt_log.read_text(encoding="utf-8")
