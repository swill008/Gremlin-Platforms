# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""The Auto Mapping Tool's Undo this run button (08 S97), through the program's own
window calls. A run needs vJoy output modules and a plugged-in stick, which this
off-screen test program does not have; so this checks what can be seen without a run:
the result row has the button, named, and it is greyed out until a run has been made.
The restore itself (every input, the claims, greying after use, an input edited
later getting its own entry at the save) is checked in Rust: core
`history_profile/tests.rs` (`undo_this_run_puts_back_every_input_once`,
`an_input_edited_after_the_run_gets_its_own_entry_at_save`)."""

from __future__ import annotations

from behaviour.harness import Program  # pyright: ignore[reportMissingImports]

from .harness import Ui, named

TITLE = "Auto Mapping Tool"


def test_undo_this_run_is_in_the_result_row_and_off_before_a_run(
    program: Program, ui: Ui
) -> None:
    items = ui.open("tools.autoMappingTool", TITLE)
    button = named(items, "undoRunButton")
    assert button is not None, "the result row has an Undo this run button"
    assert "Undo this run" in str(button.get("text", ""))
    assert not button["enabled"], "nothing to undo before a run"
