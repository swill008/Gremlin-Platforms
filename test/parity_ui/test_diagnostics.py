# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""Help > Save Diagnostics... and the Debug tab's button (01 S132), through
the program's own window calls (D-RUST-J-WINDOW-TESTS). The same checks as
test/unit/test_diagnostics_ui.py, which drives PySide6 inside the process:
both open the Save Diagnostics window, whose tick list (01 S212, picture 20)
holds the open profile as a part and whose Save... button writes the zip to
the file the (test mode) dialog is answered with (`test.answer_dialog`, 13 S48).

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
from .harness import Item, Ui, has_text, log_mark

TITLE = "Save Diagnostics"
LOG = "Live Log Reader"
SAVED = "Diagnostics saved to "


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
    ui.act(TITLE, "diagnostics.save")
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


def test_the_debug_tab_has_the_button(ui: Ui) -> None:
    ui.open("debug.liveLog", LOG)
    ui.act(LOG, "liveLog.tab", value="Debug")
    items = wtools.wait(
        ui,
        LOG,
        lambda i: has_text(i, "Save Diagnostics\u2026"),
        "the Debug tab's Save Diagnostics button",
    )
    assert any(
        i["kind"] == "button" and i["text"] == "Save Diagnostics\u2026" for i in items
    )


# Picture 20 (claude/audits/2026-12-20-vjoy-viewer-complaint/mockups/
# 20-save-diagnostics.png) and save-diagnostics-future.png
# (claude/plans/2026-12-22-future-pictures/): the tick list in order, with its
# default ticks; Windows errors last, unticked (01 S239).
PARTS = [
    ("Logs (with the trace when there is one)", True),
    ("Settings", True),
    ("Devices", True),
    ("Module files", True),
    ("Device exports (.gmap, all modes)", True),
    ("History", True),
    ("vJoy driver report", True),
    ("Window screenshots (every open window)", False),
    ("The open profile", False),
    ("Windows errors", False),
]
INTRO = (
    "This saves one zip to send with a problem report. Tick what goes in it. "
    "Your user name and computer name are replaced by <user name> and <computer name>, "
    "and your user, data and Device Library folders by <user folder>, <data folder> "
    "and <Device Library folder>."
)
TRACE_NOTE = (
    "Traces the devices ticked on the Trace tab, or every device when none is "
    "ticked. Do the steps while it counts down."
)


def test_help_command_opens_the_window_like_picture_20(
    program: Program, ui: Ui
) -> None:
    ui.open("help.diagnostics", TITLE)
    items = wtools.read(ui, TITLE)
    for label, ticked in PARTS:
        box = next(i for i in items if i["text"] == label)
        assert box["kind"] == "check", label
        assert box["checked"] is ticked, label
    assert has_text(items, INTRO)
    assert has_text(items, TRACE_NOTE)
    # The trace tick and the two buttons; the old profile box is gone.
    assert any(i["kind"] == "check" and i["text"] == "Trace for" for i in items)
    assert any(i["kind"] == "button" and i["text"] == "Save\u2026" for i in items)
    assert any(i["kind"] == "button" and i["text"] == "Close" for i in items)
    assert not has_text(items, "Include the open profile")
    assert not has_text(items, "does not exist")
    # The total counts the ticked parts only.
    assert any(str(i.get("text", "")).startswith("About ") for i in items)


def test_the_files_and_the_privacy_check_show_before_saving(ui: Ui) -> None:
    """01 S240 (picture save-diagnostics-future): "Files in the zip (N)" with
    README.txt first and each file's size, then the privacy check's box with
    the count of each kind. Fails on the old code: the dialog listed no files
    and ran no check."""
    ui.open("help.diagnostics", TITLE)
    items = wtools.wait(
        ui,
        TITLE,
        lambda i: any(
            str(x.get("text", "")).startswith("Privacy check: ") for x in i
        ),
        "the privacy check's result",
    )
    titles = [
        str(i.get("text", ""))
        for i in items
        if str(i.get("text", "")).startswith("Files in the zip (")
    ]
    assert titles and titles[0] != "Files in the zip (...)", titles
    assert has_text(items, "README.txt")
    for kind in (
        "User name",
        "Computer name",
        "Email address",
        "Network address",
        "Serial number",
        "Full path",
    ):
        assert has_text(items, kind), kind


def _named(items: list[Item], name: str) -> Item:
    return next(i for i in items if i.get("name") == name)


def test_the_files_and_the_privacy_check_sit_as_the_picture(
    program: Program, ui: Ui
) -> None:
    """01 S240 (picture save-diagnostics-future, at UI scale 100): "Files in
    the zip (N)" sits the column's 6 px under the last part; in the privacy
    check the found lines start 7 px under the counts and are 18 px apart, the
    hint is 13 px under the last of them and the box ends 11 px under the
    hint; the heading of a check that found lines is amber (#FBBF24, the
    warning colour). Fails on the old code: the title had 4 px more above it,
    the lines started 10 px under the counts 16 px apart, the hint was 14 px
    under them, the box ended 12 px under it and the heading was gold
    (#FFD21E)."""
    # Three lines the check finds (an email address each) in the Logs part.
    for n in range(3):
        log_mark(program, f"Privacy check layout {n}: someone{n}@example.com")
    ui.open("help.diagnostics", TITLE)
    wtools.resize(ui, TITLE, 600, 1091)
    items = wtools.wait(
        ui,
        TITLE,
        lambda i: any(
            str(x.get("text", "")).startswith("Privacy check: ")
            and not str(x.get("text", "")).startswith("Privacy check: 0 ")
            for x in i
        ),
        "a privacy check that found lines",
    )
    last_part = _named(items, "diagPart_windows-errors")
    files_title = _named(items, "diagFilesTitle")
    assert files_title["y"] - (last_part["y"] + last_part["height"]) == 6

    heading = _named(items, "diagPrivacyTitle")
    assert str(heading["color"]).lower() == "#fbbf24", heading
    box = _named(items, "diagPrivacy")
    hint = _named(items, "diagPrivacyHint")
    at = items.index(_named(items, "diagPrivacyLines"))
    found = [i for i in items[at + 1 : items.index(hint)] if i["kind"] == "text"]
    rows = sorted({int(i["y"]) for i in found})
    assert len(rows) >= 2, found
    assert [b - a for a, b in zip(rows, rows[1:])] == [18] * (len(rows) - 1), rows
    counts = [i for i in items[items.index(heading) + 1 : at] if i["kind"] == "text"]
    counts_bottom = max(i["y"] + i["height"] for i in counts)
    assert rows[0] - counts_bottom == 7, (counts_bottom, rows)
    lines_bottom = max(i["y"] + i["height"] for i in found)
    assert hint["y"] - lines_bottom == 13, (lines_bottom, hint)
    assert box["y"] + box["height"] - (hint["y"] + hint["height"]) == 11, (box, hint)


def test_close_is_whole_in_a_short_window(ui: Ui) -> None:
    """To-do 236: at 600x600 only Close's top 5 px showed. Everything but
    Close now scrolls, so Close is whole at any height. Fails on the old
    code: Close was below the window's bottom edge."""
    ui.open("help.diagnostics", TITLE)
    wtools.resize(ui, TITLE, 600, 600)
    items = wtools.wait(
        ui,
        TITLE,
        lambda i: any(
            x["kind"] == "button"
            and x["text"] == "Close"
            and x["y"] + x["height"] <= 600
            for x in i
        ),
        "Close whole inside the 600 px window",
    )
    assert items


def test_ticking_a_part_changes_the_total(ui: Ui) -> None:
    ui.open("help.diagnostics", TITLE)
    before = next(
        str(i["text"])
        for i in wtools.read(ui, TITLE)
        if str(i.get("text", "")).startswith("About ")
    )
    ui.act(
        TITLE,
        "diagnostics.part",
        row="Logs (with the trace when there is one)",
        checked=False,
    )
    after = wtools.wait(
        ui,
        TITLE,
        lambda i: any(
            str(x.get("text", "")).startswith(("About ", "Nothing"))
            and x["text"] != before
            for x in i
        ),
        "a new total",
    )
    assert after


def test_debug_button_opens_it_and_saves_the_zip(
    program: Program, ui: Ui, tmp_path: pathlib.Path
) -> None:
    ui.open("debug.liveLog", LOG)
    ui.act(LOG, "liveLog.tab", value="Debug")
    wtools.wait(
        ui, LOG, lambda i: has_text(i, "Save Diagnostics\u2026"), "the Debug tab"
    )
    ui.act(LOG, "liveLog.debug.saveDiagnostics")
    wtools.wait(ui, TITLE, lambda i: has_text(i, "The open profile"), "it")
    ui.act(TITLE, "diagnostics.part", row="The open profile", checked=True)
    dest = tmp_path / "diag.zip"
    shown = _save_to(program, ui, dest)
    assert shown == f"{SAVED}{dest}."
    with zipfile.ZipFile(dest) as zf:
        files = sorted(zf.namelist())
    assert {"README.txt", "versions.json", "devices.json"} <= set(files)
    assert [f for f in files if f.startswith("logs/")]
    assert [f for f in files if f.startswith("profile/")]


def test_a_failure_is_shown_with_file_folder_and_reason(
    program: Program, ui: Ui, tmp_path: pathlib.Path
) -> None:
    ui.open("help.diagnostics", TITLE)
    gone = tmp_path / "gone"
    shown = _save_to(program, ui, gone / "x.zip")
    assert shown == (
        f"Diagnostics not saved. x.zip couldn't be written to {gone}: "
        "the folder doesn't exist."
    )
