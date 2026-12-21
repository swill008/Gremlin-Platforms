# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""The "Save changes?" box's Discard button is an action (13 S123, to-do 216):
`message.discard`, declared by the one shared box (DismissibleDialog.qml) in
the window the box shows in, next to message.save / message.cancel. The click
and `action.run` share one path, so the same result follows. Fails on a build
whose box has no message.discard: the action is not listed and not_found."""

from __future__ import annotations

import time
from collections.abc import Iterator
from pathlib import Path

import pytest
from behaviour.harness import (  # pyright: ignore[reportMissingImports]
    AnotherCopyOpen,
    Program,
)

from . import card_helpers as ch
from . import window_tools as wt
from .harness import POLL_S, WAIT_S, Ui
from .test_leave_text import (
    BLANK_IN_MODULE,
    MODULE,
    first_friendly,
    focus_friendly,
    open_module,
    undo_enabled,
)


@pytest.fixture
def ui(tmp_path: Path) -> Iterator[Ui]:
    program = Program(tmp_path / "home")
    try:
        try:
            program.start()
        except AnotherCopyOpen as e:
            pytest.skip(str(e))
        yield Ui(program)
    finally:
        program.stop()


def message_open(ui: Ui) -> bool:
    return "message" in [p.get("popupKind") for p in ui.popups()]


def wait_message(ui: Ui, open_: bool) -> None:
    deadline = time.monotonic() + WAIT_S
    while time.monotonic() < deadline:
        if message_open(ui) == open_:
            return
        time.sleep(POLL_S)
    raise AssertionError(f"the question did not {'open' if open_ else 'close'}")


def listed(ui: Ui, window: str) -> set[str]:
    return {str(a["id"]) for a in ui.call("action.list", window=window)["actions"]}


def test_main_window_close_question_answers_discard(ui: Ui) -> None:
    main = ch.main_title(ui.program)
    ui.open("tools.manageModes", "Manage Modes")
    added = ui.call(
        "action.run",
        window="Manage Modes",
        action="modes.add",
        args={"name": "Discard Test Mode"},
    )
    assert added["ran"] is True
    ui.close("Manage Modes")
    # New profile with an edit pending asks Save / Discard / Cancel.
    asked = ui.call("action.run", window=main, action="file.new")
    assert asked["ran"] is True, asked
    wait_message(ui, True)
    ids = listed(ui, main)
    assert {"message.save", "message.discard", "message.cancel"} <= ids, ids
    done = ui.call("action.run", window=main, action="message.discard")
    assert done["ran"] is True, done
    wait_message(ui, False)
    # Discard went on to the new profile: the edit is gone.
    ui.open("tools.manageModes", "Manage Modes")
    gone = ui.call(
        "action.run",
        window="Manage Modes",
        action="modes.delete",
        args={"row": "Discard Test Mode"},
    )
    assert gone["ran"] is False, gone
    ui.close("Manage Modes")


def test_module_setup_leave_question_answers_discard(ui: Ui) -> None:
    open_module(ui)
    focus_friendly(ui)
    wt.typed(ui, MODULE, "Trigger")
    wt.click(ui, MODULE, BLANK_IN_MODULE)
    assert first_friendly(ui) == "Trigger"
    assert undo_enabled(ui) is True
    ui.press(MODULE, "Cancel")
    ui.wait_for(MODULE, item="Discard")
    assert "message.discard" in listed(ui, MODULE)
    done = ui.call("action.run", window=MODULE, action="message.discard")
    assert done["ran"] is True, done
    ui.wait_for(MODULE, gone=True)
