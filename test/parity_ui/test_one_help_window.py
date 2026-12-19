# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""01 S128, 10 S42 (D-01-ONE-HELP): one Help window, through the program's
own window calls (D-RUST-J-WINDOW-TESTS). The same checks as
test/unit/test_one_help_window.py, which drives PySide6 inside the process.

The main window's Help (F1) shows the whole book; the Device Library's and
the Device Mapping Editor's show only their chapter, with View Full Help
widening to the whole book and a way back. Related topics open topics. Each
menu bar has one Help item.

Not moved (a tool is missing; the case stays in the old test file):
- a link inside a topic's text opens that topic (no click on a link of
  rich text: W2);
- the shortcut hints beside the Help menu items ("F1", "Ctrl+K") are not in
  `window.read` (W6); F1 itself is tested by pressing it.
"""

from __future__ import annotations

import time

from behaviour.harness import Program  # pyright: ignore[reportMissingImports]

from . import help_view as hv
from . import wtools
from .harness import WAIT_S, Item, Ui

LIBRARY = "Device Library"
LIBRARY_HELP = "Help \u2014 Device Library"
EDITOR_HELP = "Help \u2014 Device Mapping Editor"


def _one_help(ui: Ui, title: str, what: str) -> list[Item]:
    """Waits for exactly one Help window, titled `title`, with its list."""
    deadline = time.monotonic() + WAIT_S
    while hv.help_titles(ui) != [title]:
        assert time.monotonic() < deadline, f"{what}: {hv.help_titles(ui)}"
        time.sleep(0.1)
    return wtools.wait(ui, title, lambda i: bool(hv.chapters(i)), f"the list of {what}")


def _whole_book(ui: Ui) -> list[Item]:
    """One window titled Help showing every chapter."""
    _one_help(ui, hv.TITLE, "the whole book")
    # High enough that the open chapter leaves room for the rows after it.
    wtools.resize(ui, hv.TITLE, 1000, 3000)
    items = wtools.wait(
        ui,
        hv.TITLE,
        lambda i: len(hv.chapters(i)) == 11,
        "all eleven chapters (Plugins added, 15 S12)",
    )
    return items


def _only(ui: Ui, chapter: str) -> list[Item]:
    """One window titled "Help — chapter" showing only that chapter."""
    _one_help(ui, f"Help — {chapter}", f"{chapter}'s Help")
    # (Rows are drawn again as the window settles: wait for the one chapter.)
    items = wtools.wait(
        ui,
        f"Help — {chapter}",
        lambda i: [t for t, _ in hv.chapters(i)] == [chapter] and bool(hv.topics(i)),
        f"only the chapter '{chapter}' listed",
    )
    # It shows a topic of that chapter.
    place = hv.open_topic(items)[1]
    assert place.startswith(chapter), "shows a topic of another chapter"
    return items


def _open_editor(program: Program, ui: Ui) -> str:
    program.call("window.open", id="tools.deviceMappingEditor")
    deadline = time.monotonic() + WAIT_S
    while True:
        found = [t for t in ui.titles() if t.startswith("Device Mapping Editor")]
        if found:
            return found[0]
        assert time.monotonic() < deadline, ui.titles()
        time.sleep(0.1)


def _close_in_order(ui: Ui, *titles: str) -> None:
    """Closes the windows one at a time, the Help window first, and waits
    for each to be gone. (Closing everything at once at the end of a test
    gave a native "access violation" crash of the hybrid program about one
    run in two when several of these tests ran in one program; reported, not
    fixed here: this group changes no program code.)"""
    for title in titles:
        if title not in ui.titles():
            continue
        ui.close(title)
        deadline = time.monotonic() + WAIT_S
        while title in ui.titles():
            assert time.monotonic() < deadline, f"'{title}' did not close"
            time.sleep(0.1)


def _help_menu(ui: Ui, window: str) -> list[str]:
    """The texts of the window's Help menu, opened and read."""
    ui.press(window, "Help")
    items = wtools.wait(
        ui,
        window,
        lambda i: bool(wtools.popup_texts(i)),
        f"the Help menu of '{window}'",
    )
    shown = wtools.popup_texts(items)
    wtools.key(ui, window, "Esc")
    return shown


def test_each_menu_bar_has_one_help_item(program: Program, ui: Ui) -> None:
    main = ui.titles()[0]
    mains = _help_menu(ui, main)
    assert mains.count("Help") == 1, mains
    assert not [t for t in mains if "Guide" in t], mains
    ui.open("tools.deviceLibrary", LIBRARY)
    library = _help_menu(ui, LIBRARY)
    assert library == ["Help"], library
    editor_window = _open_editor(program, ui)
    editor = _help_menu(ui, editor_window)
    # The Device Mapping Editor's Help menu also lists its keys (07 S135).
    assert editor == ["Help", "Keyboard Shortcuts\u2026"], editor
    for texts in (mains, library, editor):
        assert not [t for t in texts if "Guide" in t], texts


def test_main_f1_opens_the_whole_book(ui: Ui) -> None:
    wtools.key(ui, ui.titles()[0], "F1")
    items = _whole_book(ui)
    assert wtools.named_all(items, "expandAll"), "not the whole book"
    assert wtools.named_all(items, "viewChapterOnly") == []


def test_related_topics_open_topics(ui: Ui) -> None:
    items = hv.open_help(ui)
    links = wtools.named_all(items, "relatedLink")
    assert links, "no Related topics link shown"
    target = str(links[0]["text"])
    wtools.click(ui, hv.TITLE, wtools.centre(links[0]))
    wtools.wait(
        ui,
        hv.TITLE,
        lambda i: hv.open_topic(i)[0] == target,
        f"the related topic '{target}' open",
    )


def test_library_f1_shows_its_chapter_and_view_full_help_widens(ui: Ui) -> None:
    ui.open("tools.deviceLibrary", LIBRARY)
    wtools.key(ui, LIBRARY, "F1")
    items = _only(ui, LIBRARY)
    wtools.resize(ui, LIBRARY_HELP, *hv.MID)
    items = wtools.wait(
        ui,
        LIBRARY_HELP,
        lambda i: wtools.first(i, "viewFullHelp") is not None,
        "View Full Help",
    )
    chapter_topics = len(hv.topics(items))
    # S128: on the scope row, below the search box, before Search all of Help.
    full = wtools.first(items, "viewFullHelp")
    field = wtools.first(items, "searchField")
    every = wtools.first(items, "helpSearchAll")
    assert full["y"] >= field["y"] + field["height"]
    assert full["x"] + full["width"] <= every["x"]
    assert (
        abs((full["y"] + full["height"] / 2) - (every["y"] + every["height"] / 2)) < 12
    )
    ui.press(LIBRARY_HELP, "viewFullHelp")
    whole = _whole_book(ui)
    # The chapter alone is fewer topics than the whole book unfolded.
    wtools.resize(ui, hv.TITLE, 1000, 3000)
    ui.press(hv.TITLE, "expandAll")
    expanded = wtools.wait(
        ui,
        hv.TITLE,
        lambda i: not any(folded for _, folded in hv.chapters(i)),
        "every chapter unfolded",
    )
    assert 0 < chapter_topics < len(hv.topics(expanded))
    assert len(hv.topics(whole)) < len(hv.topics(expanded))
    ui.press(hv.TITLE, "viewChapterOnly")
    _only(ui, LIBRARY)
    _close_in_order(ui, LIBRARY_HELP, LIBRARY)


def test_device_mapping_editor_f1_shows_its_chapter(program: Program, ui: Ui) -> None:
    window = _open_editor(program, ui)
    wtools.key(ui, window, "F1")
    _only(ui, "Device Mapping Editor")
    _close_in_order(ui, EDITOR_HELP, window)


def test_main_f1_after_an_area_shows_the_whole_book(ui: Ui) -> None:
    ui.open("tools.deviceLibrary", LIBRARY)
    wtools.key(ui, LIBRARY, "F1")
    _only(ui, LIBRARY)
    wtools.key(ui, ui.titles()[0], "F1")
    _whole_book(ui)
    _close_in_order(ui, hv.TITLE, LIBRARY)
