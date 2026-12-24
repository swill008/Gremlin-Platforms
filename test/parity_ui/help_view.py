# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""What the Help window shows, read from `window.read` rows (01 S128, S137,
S138): the chapters and their folds, the topic rows under each chapter, the
open topic, and the window sizes the tests set first. Shared by the Help
tests of the window parity suite; nothing here imports the program's code."""

from __future__ import annotations

import re
from pathlib import Path

from . import wtools
from .harness import Item, Ui

TITLE = "Help"
_INDEX = Path(__file__).resolve().parents[2] / "qml" / "help" / "index.js"
_FOLDED = {"\u25b8": True, "\u25be": False}  # right and down triangles

# The window's size when a test needs room: wide enough for the list handle's
# whole range, tall enough that the list shows every row (the list draws
# only the rows in view).
WIDE = (1200, 700)
MID = (1000, 1400)  # every chapter row of a book with one chapter unfolded
TALL = (1000, 10000)


def chapter_count() -> int:
    """How many chapters the book has: the `.import` lines of qml/help/index.js, the
    list test/unit/test_help_topics_script.py loads (01 S128)."""
    return len(re.findall(r'^\.import "[^"]+\.js" as \w+', _INDEX.read_text("utf-8"), re.M))


def open_help(ui: Ui, size: tuple[int, int] = WIDE) -> list[Item]:
    """Help (F1, the whole book) at a known size (windows remember theirs)."""
    ui.open("help.guide", TITLE)
    wtools.resize(ui, TITLE, *size)
    return wtools.wait(
        ui,
        TITLE,
        lambda items: bool(wtools.named_all(items, "helpChapterRow")),
        "Help's list of chapters",
    )


def current(ui: Ui, title: str = TITLE) -> list[Item]:
    return wtools.read(ui, title)


def chapters(items: list[Item]) -> list[tuple[str, bool | None]]:
    """(chapter title, folded) in list order; folded is None while a search
    shows the chapters as plain headings."""
    out: list[tuple[str, bool | None]] = []
    for at, item in enumerate(items):
        if item.get("name") != "helpChapterRow":
            continue
        sign = str(item.get("text", ""))
        if sign in _FOLDED:
            out.append((str(items[at + 2].get("text", "")), _FOLDED[sign]))
        elif sign:
            out.append((sign, None))
    return out


def folds(items: list[Item]) -> dict[str, bool | None]:
    return dict(chapters(items))


def unfolded(items: list[Item]) -> set[str]:
    return {title for title, folded in chapters(items) if folded is False}


def topics(items: list[Item]) -> list[tuple[str, str]]:
    """(topic, its chapter's title) for every topic row shown."""
    out: list[tuple[str, str]] = []
    chapter = ""
    for at, item in enumerate(items):
        name = item.get("name")
        if name == "helpChapterRow":
            sign = str(item.get("text", ""))
            chapter = str(items[at + 2].get("text", "")) if sign in _FOLDED else sign
        elif name == "helpTopicRow":
            out.append((str(item.get("text", "")), chapter))
    return out


def shown_chapters(items: list[Item]) -> set[str]:
    return {chapter for _, chapter in topics(items)}


def open_topic(items: list[Item]) -> tuple[str, str]:
    """(the open topic's title, its chapter) as the topic pane shows them."""
    title = wtools.first(items, "topicTitle")["text"]
    place = wtools.first(items, "topicPlace")["text"]
    return str(title), str(place)


def pane_width(items: list[Item]) -> int:
    return int(wtools.first(items, "helpListPane")["width"])


def search_count(items: list[Item]) -> int | None:
    """N of the "N topics match" line, None when it isn't shown."""
    found = wtools.named_all(items, "helpSearchSummary")
    if not found:
        return None
    return int(str(found[0]["text"]).split()[0])


def help_titles(ui: Ui) -> list[str]:
    """The titles of the open Help windows ("Help" or "Help — chapter")."""
    return [t for t in ui.titles() if t == TITLE or t.startswith(TITLE + " \u2014 ")]
