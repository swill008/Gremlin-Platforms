# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""Tools > History's Clear History... through the program's own window calls
(08 S12b, D-08-CLEAR-HISTORY; 01 S140, S141). The same checks as
test/unit/test_history_clear_ui.py, which drives PySide6 inside the process;
these see only what a person sees (window.read) and do only what a person
does (window.press, window.type), so they run on the hybrid program today
and on the Rust program after J3 (D-RUST-J-WINDOW-TESTS).

The History comes from Options changes made through the API (option.set;
spec 13 S7 puts each in History), so no file of the program is touched.

What moved and what could not (the control API has no call for it yet) is
listed in claude/plans/rust-port-window-tests.md, family E:
- not moved: the red colour of the Clear History button and of the cleared
  row's title, the button sharing Refresh's row (geometry), Enter answering
  the default Cancel and Esc clearing the search (keys), Ctrl+F focusing the
  search (keys, focus), picking the cleared row to see its note and the
  missing Restore buttons (list rows can't be pressed or read by name).
"""

from __future__ import annotations

import re

from behaviour.harness import Program  # pyright: ignore[reportMissingImports]

from .harness import Item, Ui, has_text, named, texts

TITLE = "History"
OPTION = "global/general/check-for-updates"
_TIME_LINE = re.compile(r"^\d{2}:\d{2} · ")
_PICK = "Pick a change to see what restoring it does."



def make_changes(program: Program, count: int) -> None:
    """`count` changes in History: the option flips each time."""
    now = program.call("option.get", key=OPTION)["value"]
    for step in range(1, count + 1):
        program.call(
            "option.set", key=OPTION, value=(now if step % 2 == 0 else not now)
        )


def history_rows(items: list[Item]) -> list[str]:
    """The titles of the changes listed: the texts between the Clear History
    button and the details hint, without the day headings and the 'time ·
    kind' lines."""
    names = [str(i.get("name")) for i in items]
    start = names.index("historyClear") + 1
    rows = []
    for item in items[start:]:
        text = str(item.get("text", ""))
        if text == _PICK:
            break
        name = str(item.get("name", ""))
        if name.startswith("historyDay:") or name == "emptyStateText":
            continue
        if _TIME_LINE.match(text):
            continue
        rows.append(text)
    return rows


def open_with_changes(program: Program, ui: Ui, count: int = 2) -> list[Item]:
    make_changes(program, count)
    ui.open("tools.history", TITLE)
    return ui.wait(
        TITLE,
        lambda items: any(r.startswith("Changed ") for r in history_rows(items)),
        "the changes in History",
    )


def ask(ui: Ui) -> list[Item]:
    ui.press(TITLE, "historyClear")
    return ui.wait(
        TITLE,
        lambda items: named(items, "confirmTitle") is not None,
        "the Clear History question",
    )


def test_the_clear_history_button_comes_after_refresh(program: Program, ui: Ui) -> None:
    items = open_with_changes(program, ui)
    button = named(items, "historyClear")
    assert button is not None
    assert button["text"] == "Clear History…"
    assert button["enabled"] is True
    names = [i.get("name") for i in items]
    assert names.index("historyRefresh") < names.index("historyClear")


def test_it_asks_first_naming_the_count_and_size(program: Program, ui: Ui) -> None:
    open_with_changes(program, ui)
    items = ask(ui)
    title = named(items, "confirmTitle")
    text = named(items, "confirmText")
    last = named(items, "confirmLastLine")
    go = named(items, "confirmAction")
    assert title and text and last and go
    question = f"{text['text']} {last['text']}"
    counted = re.match(r"All (\d+) changes in History are deleted", question)
    assert counted, question
    assert int(counted.group(1)) >= 2
    assert " MB of kept copies used to restore them." in question
    assert "including the Device Library's Undo for this session" in question
    assert (
        "Your profiles, module files and Device Library stay as they are." in question
    )
    assert question.endswith("This can't be undone.")
    # 01 S140: the shared question, its button named for the action.
    assert title["text"] == "Clear History?"
    assert go["text"] == "Clear History"
    assert named(items, "confirmCancel") is not None


def test_cancel_changes_nothing(program: Program, ui: Ui) -> None:
    before = open_with_changes(program, ui)
    rows_before = history_rows(before)
    assert any(r.startswith("Changed ") for r in rows_before), rows_before
    ask(ui)
    ui.press(TITLE, "confirmCancel")
    after = ui.wait(
        TITLE, lambda items: named(items, "confirmTitle") is None, "the question closed"
    )
    assert history_rows(after) == rows_before
    assert not has_text(after, "History cleared.")


def test_clearing_leaves_one_history_cleared_row(program: Program, ui: Ui) -> None:
    open_with_changes(program, ui)
    value = program.call("option.get", key=OPTION)["value"]
    ask(ui)
    ui.press(TITLE, "confirmAction")
    after = ui.wait(
        TITLE,
        lambda items: (
            named(items, "confirmTitle") is None
            and history_rows(items) == ["History cleared"]
        ),
        "the one History cleared row",
    )
    assert history_rows(after) == ["History cleared"]
    message = named(after, "historyMessage")
    assert message is not None and message["text"] == "History cleared."
    # The thing itself stays: the setting keeps the value it had.
    assert program.call("option.get", key=OPTION)["value"] == value


def test_the_search_box_is_the_shared_one(program: Program, ui: Ui) -> None:
    # 01 S141: the shared box, "Nothing matches" under it, clearing it brings
    # the rows back (the Esc key itself can't be sent).
    items = open_with_changes(program, ui)
    field = named(items, "searchField")
    assert field is not None and field["kind"] == "field"
    ui.type(TITLE, "searchField", "zzz no such change")
    nothing = ui.wait(
        TITLE,
        lambda i: named(i, "searchCount") is not None,
        "the 'Nothing matches' line",
    )
    count = named(nothing, "searchCount")
    assert count is not None and count["text"] == "Nothing matches"
    assert history_rows(nothing) == [], texts(nothing)
    assert has_text(
        nothing,
        "No saved changes yet. They appear here after you save a profile, "
        "a module file or a setting.",
    )
    ui.type(TITLE, "searchField", "")
    back = ui.wait(
        TITLE,
        lambda i: any(r.startswith("Changed ") for r in history_rows(i)),
        "the rows back",
    )
    assert named(back, "searchField")["text"] == ""  # type: ignore[index]
