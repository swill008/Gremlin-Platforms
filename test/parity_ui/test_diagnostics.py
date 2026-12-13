# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""Help > Save Diagnostics... and the Debug tab's button (01 S132), through
the program's own window calls (D-RUST-J-WINDOW-TESTS). The same checks as
test/unit/test_diagnostics_ui.py, which drives PySide6 inside the process:
both open the Save Diagnostics window, whose box adds the open profile and
whose Save... button writes the zip to the file the (test mode) dialog is
answered with (`test.answer_dialog`, 13 S48).

Not moved (the old test file keeps them):
- the Save dialog starts on the Desktop (a dialog's start folder is not
  readable through the window calls; W8 only answers a dialog);
- the Help guide and the glossary name Help > Save Diagnostics... (a check
  of two documents, not of a window).
"""

from __future__ import annotations

import pathlib
import zipfile

from behaviour.harness import Program  # pyright: ignore[reportMissingImports]

from . import wtools
from .harness import Item, Ui, has_text, named
from .j3_pending import COMMAND_CALLS

TITLE = "Save Diagnostics"
LOG = "Live Log Reader"
SAVED = "Diagnostics saved to "


pytestmark = COMMAND_CALLS


def _commands(program: Program) -> list[dict[str, object]]:
    answer = program.call("commands")
    return list(answer if isinstance(answer, list) else answer["commands"])


def _result_text(items: list[Item]) -> str:
    """The result line under the Save button, "" before there is one."""
    for item in items:
        text = str(item.get("text", ""))
        if text.startswith(("Diagnostics saved", "Diagnostics not saved")):
            return text
    return ""


def _save_to(program: Program, ui: Ui, path: pathlib.Path) -> str:
    """Answers the next file dialog with `path`, presses Save... and returns
    the result line the window shows."""
    program.call("test.answer_dialog", path=str(path))
    ui.press(TITLE, "Save\u2026")
    items = wtools.wait(
        ui, TITLE, lambda i: bool(_result_text(i)), "the Save Diagnostics result"
    )
    return _result_text(items)


def test_the_command_is_in_the_help_menu_list(program: Program) -> None:
    commands = _commands(program)
    ids = [c["id"] for c in commands]
    one = next(c for c in commands if c["id"] == "help.diagnostics")
    assert one["group"] == "Help" and one["text"] == "Save Diagnostics\u2026"
    # Between Check for Updates and About.
    assert (
        ids.index("help.updates")
        < ids.index("help.diagnostics")
        < ids.index("help.about")
    )


@COMMAND_CALLS
def test_the_debug_tab_has_the_button(ui: Ui) -> None:
    ui.open("debug.liveLog", LOG)
    ui.press(LOG, "Debug")
    items = wtools.wait(
        ui,
        LOG,
        lambda i: has_text(i, "Save Diagnostics\u2026"),
        "the Debug tab's Save Diagnostics button",
    )
    assert any(
        i["kind"] == "button" and i["text"] == "Save Diagnostics\u2026" for i in items
    )


@COMMAND_CALLS
def test_help_command_opens_the_window_with_the_profile_box_off(
    program: Program, ui: Ui
) -> None:
    ui.open("help.diagnostics", TITLE)
    items = wtools.read(ui, TITLE)
    box = next(i for i in items if i["text"] == "Include the open profile")
    assert box["kind"] == "check"
    assert box["selected"] is False
    assert named(items, "does not exist") is None


@COMMAND_CALLS
def test_debug_button_opens_it_and_saves_the_zip(
    program: Program, ui: Ui, tmp_path: pathlib.Path
) -> None:
    ui.open("debug.liveLog", LOG)
    ui.press(LOG, "Debug")
    wtools.wait(
        ui, LOG, lambda i: has_text(i, "Save Diagnostics\u2026"), "the Debug tab"
    )
    ui.press(LOG, "Save Diagnostics\u2026")
    wtools.wait(ui, TITLE, lambda i: has_text(i, "Include the open profile"), "it")
    ui.press(TITLE, "Include the open profile")
    dest = tmp_path / "diag.zip"
    shown = _save_to(program, ui, dest)
    assert shown == f"{SAVED}{dest}."
    with zipfile.ZipFile(dest) as zf:
        files = sorted(zf.namelist())
    assert {"README.txt", "versions.json", "devices.json"} <= set(files)
    assert [f for f in files if f.startswith("logs/")]
    assert [f for f in files if f.startswith("profile/")]


@COMMAND_CALLS
def test_a_failure_is_shown_with_file_folder_and_reason(
    program: Program, ui: Ui, tmp_path: pathlib.Path
) -> None:
    ui.open("help.diagnostics", TITLE)
    gone = tmp_path / "gone"
    shown = _save_to(program, ui, gone / "x.zip")
    assert shown == (
        f"Diagnostics not saved. x.zip could not be written to {gone}: "
        "the folder does not exist."
    )
