# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""01 S134 (D-01-LEAVE-TEXT) through the program's own window calls: a text
box is left by Esc or a click on a blank spot and what was typed is kept and
saved (the Device Library description); an inline Rename's Esc still cancels;
Module Setup keeps Esc doing nothing (03 S50) and a click away still leaves
the box. The same checks as the Device Library and Module Setup cases of
test/unit/test_leave_text_windows.py (its two Options cases are in
test_options_window.py); the keys and clicks are the window calls
`window.key` and `window.click`, the box with the keyboard focus is read from
`window.read` details, so the test runs on the hybrid program today and on
the Rust program after J3 (D-RUST-J-WINDOW-TESTS, family H).

Not moved: "the program ran without errors" (the old script's ERROR lines
are about its own harness), and what the old test read from the Python
objects ("saved" through a patched describe(), the claims' dirty flag): here
the saved description shows after the window is opened again, and the changed
claims show as the enabled Undo of the module window.
"""

from __future__ import annotations

from behaviour.harness import Program  # pyright: ignore[reportMissingImports]

from . import window_tools as wt
from .harness import Item, Ui, named

LIBRARY = "Device Library"
MODULE = "Input Module Setup"
STICK_ROW = "libraryRow_dev-54aeb869"  # the Test Stick's row
BLANK_IN_LIBRARY = [560, 600]  # below the details' buttons
BLANK_IN_MODULE = [200, 60]  # the explaining text under the title
# The first row's "Friendly name" field, right of the Device Image box (03 S52).
FRIENDLY_BOX = [632, 102]
# Its name (13 S129: a value box has an objectName).
FRIENDLY_NAME = "moduleFriendlyName_0"


def field(ui: Ui, title: str, name: str) -> Item:
    found = named(wt.rows(ui, title), name)
    assert found is not None, name
    return found


def open_library(ui: Ui) -> None:
    ui.open("tools.deviceLibrary", LIBRARY)
    ui.act(LIBRARY, "library.select", row=STICK_ROW.removeprefix("libraryRow_"))
    ui.wait(
        LIBRARY,
        lambda items: named(items, "libraryDescription") is not None,
        "the Test Stick's details",
    )


def focus_description(ui: Ui) -> None:
    # real click: the click gives the box the keyboard focus
    wt.click(ui, LIBRARY, "libraryDescription")
    assert wt.focused(ui, LIBRARY) == "libraryDescription"
    # Type at the end of what is there.
    wt.key(ui, LIBRARY, "Ctrl+End")


def test_library_description_click_away_leaves_and_saves(
    program: Program, ui: Ui
) -> None:
    open_library(ui)
    focus_description(ui)
    wt.typed(ui, LIBRARY, "click")
    # real click: the click on a blank spot is what is tested
    wt.click(ui, LIBRARY, BLANK_IN_LIBRARY)
    assert wt.focused(ui, LIBRARY) != "libraryDescription"
    text = str(field(ui, LIBRARY, "libraryDescription")["text"])
    assert text.endswith("click")
    assert LIBRARY in ui.titles()
    # Saved: the Library opened again shows it.
    ui.close(LIBRARY)
    open_library(ui)
    assert field(ui, LIBRARY, "libraryDescription")["text"] == text


def test_library_description_esc_leaves_saves_and_keeps_window(
    program: Program, ui: Ui
) -> None:
    open_library(ui)
    before = str(field(ui, LIBRARY, "libraryDescription")["text"])
    focus_description(ui)
    wt.typed(ui, LIBRARY, " esc")
    wt.key(ui, LIBRARY, "Esc")
    assert wt.focused(ui, LIBRARY) != "libraryDescription"
    text = str(field(ui, LIBRARY, "libraryDescription")["text"])
    # The Library keeps a description trimmed (naming.rs describe_now), so with an
    # empty description the typed leading space is not kept.
    assert text == (before + " esc").strip()
    assert LIBRARY in ui.titles()
    ui.close(LIBRARY)
    open_library(ui)
    assert field(ui, LIBRARY, "libraryDescription")["text"] == text


def test_library_rename_esc_still_cancels(program: Program, ui: Ui) -> None:
    open_library(ui)
    before = field(ui, LIBRARY, "libraryName")["text"]
    # F2 starts the inline Rename: the name box has the keyboard.
    answer = wt.key(ui, LIBRARY, "F2", item=STICK_ROW)
    assert answer["focused"] == "libraryNameField"
    wt.typed(ui, LIBRARY, "zzz")
    wt.key(ui, LIBRARY, "Esc")
    after = wt.rows(ui, LIBRARY)
    assert named(after, "libraryNameField") is None  # not renaming
    assert field(ui, LIBRARY, "libraryName")["text"] == before
    assert LIBRARY in ui.titles()


def open_module(ui: Ui) -> None:
    ui.open("tools.configureInput", MODULE)
    ui.wait(
        MODULE,
        lambda items: any(i["kind"] == "field" for i in items),
        "the friendly-name boxes",
    )


def focus_friendly(ui: Ui) -> None:
    # real click: the click gives the box the keyboard focus
    wt.click(ui, MODULE, FRIENDLY_BOX)
    assert wt.focused(ui, MODULE) == FRIENDLY_NAME


def undo_enabled(ui: Ui) -> bool:
    return bool(field(ui, MODULE, "undoBarUndo")["enabled"])


def first_friendly(ui: Ui) -> str:
    items = [i for i in wt.rows(ui, MODULE) if i["kind"] == "field"]
    return str(items[0]["text"])


def test_module_setup_esc_does_nothing(program: Program, ui: Ui) -> None:
    open_module(ui)
    assert undo_enabled(ui) is False  # nothing changed at open
    focus_friendly(ui)
    wt.typed(ui, MODULE, "Trigger")
    wt.key(ui, MODULE, "Esc")
    assert wt.focused(ui, MODULE) == FRIENDLY_NAME
    assert first_friendly(ui) == "Trigger"
    assert MODULE in ui.titles()


def test_module_setup_click_away_leaves_and_saves(program: Program, ui: Ui) -> None:
    open_module(ui)
    focus_friendly(ui)
    wt.typed(ui, MODULE, "Trigger")
    # real click: the click on a blank spot is what is tested
    wt.click(ui, MODULE, BLANK_IN_MODULE)
    assert wt.focused(ui, MODULE) != FRIENDLY_NAME
    assert first_friendly(ui) == "Trigger"
    assert MODULE in ui.titles()
    # The box's editing finished: the claims changed (an Undo step).
    assert undo_enabled(ui) is True
    # Close the window as a user would: its Cancel asks, Discard leaves; the
    # window may not stay open at the end (`window.close_all`).
    ui.act(MODULE, "moduleSetup.cancel")
    ui.wait_for(MODULE, item="Discard")
    ui.act(MODULE, "message.discard")
    ui.wait_for(MODULE, gone=True)
