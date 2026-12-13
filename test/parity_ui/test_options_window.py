# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""Tools > Options through the program's own window calls (01 Options; S134
leave text, S141 search box; D-RUST-J-WINDOW-TESTS, family H). The same
checks as test/unit/test_option_models.py (the four setting rows),
test_options_search_model.py (Options search finds the sections the pages
show) and the two Options cases of test_leave_text_windows.py, which drive
PySide6 and the Rust models inside the process; these see only what a person
sees (window.read, details: focus and checked) and do only what a person
does (window.press, window.key, window.click, window.type), so they run on
the hybrid program today and on the Rust program after J3.

What moved and what could not (the control API has no call for it yet) is
listed in claude/plans/rust-port-window-tests.md, family H.
"""

from __future__ import annotations

import time

from behaviour.harness import Program  # pyright: ignore[reportMissingImports]

from . import window_tools as wt
from .harness import POLL_S, WAIT_S, Item, Ui, named, texts
from .j3_pending import WINDOW_CALLS

TITLE = "Options"
SCALE_KEY = "ui/general/disable-windows-scaling"


pytestmark = WINDOW_CALLS


def open_page(ui: Ui, page: str) -> list[Item]:
    """Opens Options on `page` and returns its rows once the page has been
    built (two reads, a moment apart, show the same texts under its heading)."""
    ui.open("tools.options", TITLE)
    ui.press(TITLE, page)
    deadline = time.monotonic() + WAIT_S
    last: list[str] = []
    while True:
        items = wt.rows(ui, TITLE, record=False)
        now = texts(items)
        headed = any(
            i["kind"] == "text" and i["x"] >= 200 and i["y"] < 40 and i["text"] == page
            for i in items
        )
        if headed and now == last:
            return read_details(ui)
        last = now
        assert time.monotonic() < deadline, (page, now[:20])
        time.sleep(0.3)


def reopen(ui: Ui, page: str) -> list[Item]:
    """Closes Options and opens it again on `page`: what was saved shows."""
    ui.close(TITLE)
    return open_page(ui, page)


def check(items: list[Item], text: str) -> Item:
    found = [i for i in items if i["kind"] == "check" and i.get("text") == text]
    assert found, (text, texts(items))
    return found[0]


def checked(ui: Ui, *names: str) -> list[bool]:
    """The checked state of the named checks, once the page shows them."""
    deadline = time.monotonic() + WAIT_S
    while True:
        items = wt.rows(ui, TITLE, record=False)
        shown = [i.get("text") for i in items if i["kind"] == "check"]
        if all(n in shown for n in names):
            items = read_details(ui)
            return [bool(check(items, n)["checked"]) for n in names]
        assert time.monotonic() < deadline, (names, texts(items))
        time.sleep(POLL_S)


def read_details(ui: Ui) -> list[Item]:
    return wt.rows(ui, TITLE)


# --- the four setting rows (test_option_models.py) ---------------------------


def test_windows_scaling_check_is_saved_at_once(program: Program, ui: Ui) -> None:
    # Saved at once, runs from the next start: 'winStart' False, set True,
    # the box shows it, back to False.
    open_page(ui, "Interface")
    name = "Ignore Windows display scaling"
    assert program.call("option.get", key=SCALE_KEY)["value"] is False
    assert checked(ui, name) == [False]
    ui.press(TITLE, name)
    assert program.call("option.get", key=SCALE_KEY)["value"] is True
    assert checked(ui, name) == [True]
    ui.press(TITLE, name)
    assert program.call("option.get", key=SCALE_KEY)["value"] is False
    assert checked(ui, name) == [False]


def test_highlight_speed_starts_slow_and_a_pick_is_kept(
    program: Program, ui: Ui
) -> None:
    open_page(ui, "Interface")
    assert checked(ui, "Slow", "Medium", "Fast") == [True, False, False]
    ui.press(TITLE, "Fast")
    assert checked(ui, "Slow", "Medium", "Fast") == [False, False, True]
    # Saved: the window opened again shows it.
    reopen(ui, "Interface")
    assert checked(ui, "Slow", "Medium", "Fast") == [False, False, True]


def test_log_level_starts_warning_and_is_one_setting(program: Program, ui: Ui) -> None:
    levels = ("Off", "ALL", "Info", "Warning", "Error")
    open_page(ui, "General")
    assert checked(ui, *levels) == [False, False, False, True, False]
    ui.press(TITLE, "Error")
    assert checked(ui, *levels) == [False, False, False, False, True]
    reopen(ui, "General")
    assert checked(ui, *levels) == [False, False, False, False, True]


def test_ui_scale_row_shows_the_saved_scale(program: Program, ui: Ui) -> None:
    # 'scaleStart' 100 and a saved 150 is shown; the program's own setting
    # clamps to 70-200 like the row (the slider itself can't be picked: it has
    # no name in window.read).
    open_page(ui, "Interface")
    assert "100%" in texts(read_details(ui))
    program.call("option.set", key="ui/general/ui-scale", value=150)
    reopen(ui, "Interface")
    assert "150%" in texts(read_details(ui))
    program.call("option.set", key="ui/general/ui-scale", value=100)


def test_the_option_rows_are_on_their_pages(program: Program, ui: Ui) -> None:
    # The four row pages load and bind: each shows its title and controls.
    interface = open_page(ui, "Interface")
    assert {"UI scale", "Ignore Windows display scaling", "Input highlighting"} <= set(
        texts(interface)
    )
    checked(ui, "Ignore Windows display scaling")
    checked(ui, "Slow", "Medium", "Fast")
    general = open_page(ui, "General")
    assert "Diagnostic logs" in texts(general)
    checked(ui, "Off", "ALL", "Info", "Warning", "Error")


# --- OSC (test_osc_options.py) -----------------------------------------------


def test_options_no_longer_edits_osc(program: Program, ui: Ui) -> None:
    # One line on an untitled card (not under "Other"): see Module Setup; no
    # setting of OSC's is edited here.
    items = open_page(ui, "OSC")
    body = [i for i in items if i["x"] >= 200 and i["y"] >= 40]
    # (the line is shown twice: the row's description and its text)
    shown = list(dict.fromkeys(i["text"] for i in body if i["kind"] == "text"))
    assert shown == [
        "Module setup",
        "OSC settings are in OSC › Module Setup.",
    ]
    assert [i["text"] for i in body if i["kind"] == "button"] == [
        "Open OSC Module Setup"
    ]
    assert not [i for i in body if i["kind"] in ("check", "field")]


# --- Options search (test_options_search_model.py) ---------------------------


def search(ui: Ui, text: str) -> list[Item]:
    ui.type(TITLE, "searchField", text)
    if not text.strip():
        return ui.wait(
            TITLE,
            lambda i: named(i, "searchCount") is None and "Search" not in texts(i),
            "the page back",
        )
    return ui.wait(
        TITLE, lambda i: named(i, "searchCount") is not None, "the search count"
    )


def test_blank_text_matches_nothing_and_shows_every_page(
    program: Program, ui: Ui
) -> None:
    ui.open("tools.options", TITLE)
    for blank in ("", "  ", "\t\n"):
        items = search(ui, blank)
        assert named(items, "searchCount") is None
    nothing = search(ui, "zzqxj-nothing")
    count = named(nothing, "searchCount")
    assert count is not None and count["text"] == "Nothing matches"
    # The "Other" heading itself never counts; a folder word finds sections.
    found = named(search(ui, "folder"), "searchCount")
    assert found is not None and found["text"].endswith(" found")
    search(ui, "")


def page_words(ui: Ui, page: str) -> list[str]:
    """Words a person would search for on a page: its group headings, the
    names of its settings (a text with its description right under it) and
    the middle words of each description."""
    open_page(ui, page)
    texts_ = [
        i
        for i in read_details(ui)
        if i["kind"] == "text" and i["x"] >= 200 and i["y"] >= 40
    ]
    words: list[str] = []
    for n, item in enumerate(texts_):
        text = str(item["text"])
        # Not a name: an icon glyph, a shown value, count or path.
        if not text.strip() or any(
            c.isdigit() or c == "\\" or "" <= c <= "" for c in text
        ):
            continue
        if item["x"] == 220:
            words.append(text)
            continue
        under = texts_[n + 1] if n + 1 < len(texts_) else None
        if (
            under is not None
            and under["x"] == item["x"] == 234
            and under["y"] - item["y"] <= 22
        ):
            words.append(text)
            parts = str(under["text"]).split()
            words.append(" ".join(parts[len(parts) // 2 : len(parts) // 2 + 2]))
    return [w for i, w in enumerate(words) if w and w not in words[:i]]


def test_search_finds_the_page_of_every_shown_setting(program: Program, ui: Ui) -> None:
    # Words from each group title, setting name and description of every page
    # give a result, and the word is among the texts shown (the page's own
    # matching; the old test compared the model's with the page's).
    pages = ("General", "Interface", "Actions", "Profiles", "Home", "OSC", "Folders")
    asked = 0
    for page in pages:
        words = page_words(ui, page)
        for word in words:
            items = search(ui, word)
            count = named(items, "searchCount")
            assert count is not None and count["text"] != "Nothing matches", (
                page,
                word,
            )
            assert any(word in t for t in texts(items)), (page, word)
            asked += 1
        search(ui, "")
    assert asked > 50


# --- leave text (test_leave_text_windows.py, the Options cases) --------------


def _focus_search(ui: Ui) -> None:
    wt.click(ui, TITLE, "searchField")
    assert wt.focused(ui, TITLE) == "searchField"


def _type(ui: Ui, word: str) -> None:
    wt.typed(ui, TITLE, word)


def test_options_click_away_leaves_search(program: Program, ui: Ui) -> None:
    ui.open("tools.options", TITLE)
    _focus_search(ui)
    _type(ui, "scale")
    # A click on a blank spot (the page heading's text).
    wt.click(ui, TITLE, [300, 28])
    assert wt.focused(ui, TITLE) != "searchField"
    field = named(read_details(ui), "searchField")
    assert field is not None and field["text"] == "scale"
    assert TITLE in ui.titles()


def test_options_first_esc_leaves_box_second_closes(program: Program, ui: Ui) -> None:
    ui.open("tools.options", TITLE)
    _focus_search(ui)
    _type(ui, "x")
    wt.key(ui, TITLE, "Esc")
    # First Esc: out of the box, window still open; the shared search box
    # clears too (01 S141).
    assert wt.focused(ui, TITLE) != "searchField"
    field = named(read_details(ui), "searchField")
    assert field is not None and field["text"] == ""
    assert TITLE in ui.titles()
    # Second Esc: the window closes.
    wt.key(ui, TITLE, "Esc")
    deadline = time.monotonic() + WAIT_S
    while TITLE in ui.titles():
        assert time.monotonic() < deadline, "the second Esc did not close Options"
        time.sleep(POLL_S)
