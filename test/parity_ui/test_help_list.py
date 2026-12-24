# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""01 S138 (D-01-HELP-LIST): the Help window's topic list, through the
program's own window calls (D-RUST-J-WINDOW-TESTS). The same checks as
test/unit/test_help_list.py, which drives PySide6 inside the process; these
see what `window.read` shows and act with `window.drag`, `window.click`,
`window.key` and `window.press`, so they run on the hybrid program today and
on the Rust program after J3.

A handle beside the list resizes it (180 px to half the window), the width is
kept the next time Help opens and a double click puts the default back;
topics are single spaced; chapters fold (only the open topic's chapter
unfolded in the whole book, a heading click toggles, Expand all / Collapse
all in the whole book only, opening a topic unfolds its chapter, a search
shows matches in folded chapters and clearing it restores the folds). Opening
Help and searching log no "Overwriting binding".

What could not be checked the same way (the call to read it doesn't exist):
- "the list's width property equals the pane's": the QML property isn't a
  window row; the pane's drawn width is what is checked.
- "the expanded list has as many topics as the book": the book's length is a
  QML property; the expanded list is checked against the chapters instead.
"""

from __future__ import annotations

import os
from collections.abc import Iterator

import pytest
from behaviour.harness import (  # pyright: ignore[reportMissingImports]
    AnotherCopyOpen,
    Program,
)

from . import help_view as hv
from . import wtools
from .harness import Item, Ui

DEFAULT_LIST = 290  # Style.dp(290) at the test mode's UI scale of 100 %
LEAST_LIST = 180  # Style.dp(180)
TOPIC_ROW_MAX = 26  # Style.dp(26)


@pytest.fixture(scope="module")
def program(tmp_path_factory: pytest.TempPathFactory) -> Iterator[Program]:
    """The program with Qt's binding-removal notes on (they are what the
    "Overwriting binding" check reads from qt.log)."""
    started = Program(tmp_path_factory.mktemp("parity-ui-help"))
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


def _handle_to(ui: Ui, x: float) -> None:
    """Drags the list's handle sideways to `x` (the window's pixels)."""
    handle = wtools.first(hv.current(ui), "helpListHandle")
    cx, cy = wtools.centre(handle)
    wtools.drag(ui, hv.TITLE, [cx, cy], [x, cy])


def _pane_is(ui: Ui, wanted: int, what: str, within: int = 0) -> list[Item]:
    return wtools.wait(
        ui,
        hv.TITLE,
        lambda items: abs(hv.pane_width(items) - wanted) <= within,
        what,
    )


def _default_width(ui: Ui) -> None:
    """The list at its default width (the kept width of an earlier test is
    put back by the double click, as a person would)."""
    if hv.pane_width(hv.current(ui)) != DEFAULT_LIST:
        ui.act(hv.TITLE, "help.listWidth.reset")
        _pane_is(ui, DEFAULT_LIST, "the default list width")


def _open(ui: Ui, size: tuple[int, int] = hv.WIDE) -> list[Item]:
    hv.open_help(ui, size)
    _default_width(ui)
    return hv.current(ui)


def _collapse_all(ui: Ui) -> list[Item]:
    ui.act(hv.TITLE, "help.collapseAll")
    return wtools.wait(
        ui,
        hv.TITLE,
        lambda items: (
            bool(hv.chapters(items)) and all(folded for _, folded in hv.chapters(items))
        ),
        "every chapter folded",
    )


def _search_for(ui: Ui, text: str) -> list[Item]:
    wtools.key(ui, hv.TITLE, "Ctrl+F")
    wtools.key(ui, hv.TITLE, " ".join(text))
    return wtools.wait(
        ui,
        hv.TITLE,
        lambda items: (hv.search_count(items) or 0) > 0,
        f"the matches of '{text}'",
    )


def _clear_search(ui: Ui) -> list[Item]:
    wtools.key(ui, hv.TITLE, "Ctrl+A")
    wtools.key(ui, hv.TITLE, "Backspace")
    return wtools.wait(
        ui,
        hv.TITLE,
        lambda items: hv.search_count(items) is None,
        "the search cleared",
    )


def test_handle_drag_resizes_the_list_within_limits(ui: Ui) -> None:
    items = _open(ui)
    assert wtools.named_all(items, "helpListHandle"), "no helpListHandle"
    start = hv.pane_width(items)
    assert start == DEFAULT_LIST
    _handle_to(ui, wtools.centre(wtools.first(items, "helpListHandle"))[0] + 100)
    _pane_is(ui, start + 100, "the list 100 px wider", within=3)
    wide = wtools.geometry(ui, hv.TITLE)["width"]
    # Far to the right: half the window; far to the left: the least width.
    _handle_to(ui, wide - 2)
    _pane_is(ui, wide // 2, "the list at half the window")
    _handle_to(ui, 2)
    _pane_is(ui, LEAST_LIST, "the list at its least width")


def test_width_is_kept_on_reopen_and_double_click_resets(ui: Ui) -> None:
    _open(ui)
    _handle_to(ui, 2)
    least = _pane_is(ui, LEAST_LIST, "the list at its least width")
    _handle_to(ui, wtools.centre(wtools.first(least, "helpListHandle"))[0] + 140)
    kept = hv.pane_width(
        wtools.wait(
            ui,
            hv.TITLE,
            lambda items: hv.pane_width(items) > LEAST_LIST + 100,
            "the list wider",
        )
    )
    assert kept != DEFAULT_LIST
    ui.close(hv.TITLE)
    ui.open("help.guide", hv.TITLE)
    wtools.resize(ui, hv.TITLE, *hv.WIDE)
    _pane_is(ui, kept, "the kept list width after Help opened again")
    # real click: the double click on the handle is what is tested
    wtools.click(ui, hv.TITLE, "helpListHandle", count=2)
    _pane_is(ui, DEFAULT_LIST, "the default list width after a double click")


def test_topic_rows_are_single_spaced(ui: Ui) -> None:
    items = _open(ui)
    heights = [i["height"] for i in wtools.named_all(items, "helpTopicRow")]
    assert heights, "no helpTopicRow"
    assert max(heights) <= TOPIC_ROW_MAX, heights


def test_whole_book_opens_with_only_the_open_topics_chapter_unfolded(ui: Ui) -> None:
    items = _open(ui, hv.TALL)
    _, place = hv.open_topic(items)
    assert place
    assert len(hv.chapters(items)) == hv.chapter_count()
    assert hv.unfolded(items) == {place}
    assert hv.shown_chapters(items) == {place}


def test_expand_all_and_collapse_all(ui: Ui) -> None:
    items = _open(ui, hv.TALL)
    assert wtools.named_all(items, "expandAll"), "no Expand all"
    assert wtools.named_all(items, "collapseAll"), "no Collapse all"
    ui.act(hv.TITLE, "help.expandAll")
    expanded = wtools.wait(
        ui,
        hv.TITLE,
        lambda i: (
            bool(hv.chapters(i)) and not any(folded for _, folded in hv.chapters(i))
        ),
        "every chapter unfolded",
    )
    # The list draws only the rows in view, and the unfolded book is taller than any
    # window: the chapter rows drawn are the first ones, never more than the book's.
    assert 0 < len(hv.chapters(expanded)) <= hv.chapter_count()
    # Every chapter's topics are listed: more than the open chapter had.
    assert len(hv.topics(expanded)) > len(hv.topics(items))
    assert hv.shown_chapters(expanded) == {t for t, _ in hv.chapters(expanded)}
    collapsed = _collapse_all(ui)
    assert hv.topics(collapsed) == []
    assert len(hv.chapters(collapsed)) == hv.chapter_count()
    # An area's chapter has neither button.
    ui.open("tools.deviceLibrary", "Device Library")
    wtools.key(ui, "Device Library", "F1")
    area = "Help \u2014 Device Library"
    seen = wtools.wait(
        ui, area, lambda i: bool(hv.chapters(i)), "the Device Library's Help"
    )
    assert wtools.named_all(seen, "expandAll") == []
    assert wtools.named_all(seen, "collapseAll") == []


def test_clicking_a_chapter_heading_toggles_it(ui: Ui) -> None:
    _open(ui, hv.TALL)
    collapsed = _collapse_all(ui)
    heads = wtools.named_all(collapsed, "helpChapterRow")
    assert len(heads) == hv.chapter_count()
    chapter = hv.chapters(collapsed)[1][0]
    at = wtools.centre(heads[1])
    # real click: a heading click is what is tested
    wtools.click(ui, hv.TITLE, at)
    opened = wtools.wait(
        ui,
        hv.TITLE,
        lambda i: hv.folds(i).get(chapter) is False,
        f"'{chapter}' unfolded by a click",
    )
    assert hv.shown_chapters(opened) == {chapter}
    wtools.click(ui, hv.TITLE, at)
    shut = wtools.wait(
        ui,
        hv.TITLE,
        lambda i: hv.folds(i).get(chapter) is True,
        f"'{chapter}' folded by a click",
    )
    assert hv.topics(shut) == []


def test_opening_a_topic_unfolds_its_chapter(ui: Ui) -> None:
    _open(ui, hv.TALL)
    collapsed = _collapse_all(ui)
    # A Related topics link of the open topic is a topic of another chapter.
    link = next(
        i for i in wtools.named_all(collapsed, "relatedLink") if "Logical" in i["text"]
    )
    target = str(link["text"])
    ui.act(hv.TITLE, "help.topic.show", row=target)
    shown = wtools.wait(
        ui,
        hv.TITLE,
        lambda i: hv.open_topic(i)[0] == target,
        f"the topic '{target}' open",
    )
    _, place = hv.open_topic(shown)
    assert hv.folds(shown)[place] is False
    assert (target, place) in hv.topics(shown)


def test_search_shows_matches_in_folded_chapters_and_clearing_restores(
    ui: Ui,
) -> None:
    _open(ui, hv.TALL)
    before = hv.folds(_collapse_all(ui))
    assert all(folded for folded in before.values())
    during = _search_for(ui, "device")
    count = hv.search_count(during)
    matched = {chapter for _, chapter in hv.topics(during)}
    assert len(matched) > 1, hv.topics(during)
    # Every match is listed, though its chapter was folded.
    assert len(hv.topics(during)) == count
    after = _clear_search(ui)
    _, current = hv.open_topic(after)
    # Back to the folds before the search (the open topic's chapter may
    # have been unfolded by opening it).
    for chapter, folded in before.items():
        if chapter != current:
            assert hv.folds(after)[chapter] == folded, chapter
    assert hv.shown_chapters(after) <= {current}


def test_a_pasted_search_lists_its_matches(program: Program, ui: Ui) -> None:
    """The whole search arriving in one change (a paste into the empty box)
    lists the matching topics (the list came up empty)."""
    items = _open(ui, hv.TALL)
    assert wtools.first(items, "searchField")["text"] == ""
    program.call("test.clipboard", text="memory")
    wtools.key(ui, hv.TITLE, "Ctrl+F")
    wtools.key(ui, hv.TITLE, "Ctrl+V")
    found = wtools.wait(
        ui,
        hv.TITLE,
        lambda i: (hv.search_count(i) or 0) > 0,
        "the matches of the pasted search",
    )
    assert wtools.first(found, "searchField")["text"] == "memory"
    assert len(hv.topics(found)) == hv.search_count(found)
    _clear_search(ui)


def test_no_overwriting_binding_on_opening_and_searching(
    program: Program, ui: Ui
) -> None:
    _open(ui, hv.TALL)
    _search_for(ui, "device")
    _clear_search(ui)
    ui.close(hv.TITLE)
    log = program.home / "Gremlin Platforms" / "logs" / "qt.log"
    text = log.read_text("utf-8", "replace") if log.is_file() else ""
    assert "Overwriting binding" not in text, text[-2000:]
    bad = [
        line
        for line in text.splitlines()
        if "Help" in line
        and any(k in line for k in ("Error", "is not a function", "is not defined"))
    ]
    assert bad == [], bad[:5]
