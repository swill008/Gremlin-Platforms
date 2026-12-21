# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""The search window's "?" is the program's HelpMark and opens its list on a click."""

from __future__ import annotations

from . import wtools
from .harness import Program, Ui

TITLE = "Search"


def test_search_question_mark_opens_the_how_to_search_list(
    program: Program, ui: Ui
) -> None:
    ui.open("tools.search", TITLE)
    # real click: the "?" HelpMark has no action
    wtools.click(ui, TITLE, "searchHelp")
    wtools.wait(
        ui,
        TITLE,
        lambda r: any("Look for one thing only" in str(i.get("text", "")) for i in r),
        "the how-to-search list",
    )
    # real click: the "?" HelpMark has no action
    wtools.click(ui, TITLE, "searchHelp")
    wtools.wait(
        ui,
        TITLE,
        lambda r: (
            not any("Look for one thing only" in str(i.get("text", "")) for i in r)
        ),
        "the list closed",
    )
