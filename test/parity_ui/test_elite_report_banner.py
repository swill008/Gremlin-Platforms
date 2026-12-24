# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""Elite window, the load-report banner can be dismissed (15 S52).

When Elite has written BindingLoadingErrors.log the banner at the top reads "Elite reported
problems loading your keybinds on <date>." in yellow with Details... and Dismiss. Dismiss turns
the line grey and quiet, "Elite's last load report: <date> (seen).", still with Details...; it
stays grey when the window is opened again, and turns yellow again when Elite writes a new report
(a later file time or other contents). Dismiss is also the action `report.dismiss`.

Failed on the old build: no Dismiss button, no `report.dismiss` action, no grey line."""

from __future__ import annotations

import os
import re
import tempfile
from pathlib import Path

from . import wtools
from .harness import has_text, named, texts
from .test_plugins_window import (  # noqa: F401  (rig is the module fixture)
    ELITE_WINDOW,
    Rig,
    elite_ready,
    rig,
    use_folder_with_log,
)

ACTION = "plugin.eliteDangerous.report.dismiss"
SHOT = Path(tempfile.gettempdir()) / "banner-shot.png"
YELLOW = re.compile(
    r"^Elite reported problems loading your keybinds on \d{1,2} \S+ \d{4}\.$"
)
GREY = re.compile(r"^Elite's last load report: \d{1,2} \S+ \d{4} \(seen\)\.$")


def report_text(items: list) -> str:
    return str((named(items, "eliteReportText") or {}).get("text", ""))


def yellow(items: list) -> bool:
    return (
        bool(YELLOW.match(report_text(items)))
        and named(items, "eliteReportDismiss") is not None
    )


def grey(items: list) -> bool:
    return (
        bool(GREY.match(report_text(items)))
        and named(items, "eliteReportDismiss") is None
    )


def fresh(rig: Rig, device: str) -> Path:
    """A new Elite folder whose report names `device`, and the window showing its banner.

    Each test passes its own device id: the plugin remembers a dismissed report by its time and
    contents, and tests in one rig share the one Elite folder, so identical reports written in the
    same second would look like the same report."""
    elite_ready(rig)
    folder = use_folder_with_log(rig, f"Missing devices: {device}\n")
    rig.wait(
        ELITE_WINDOW,
        lambda i: named(i, "eliteReportText") is not None,
        "the report line",
    )
    # The window still shows the previous folder's report until the new folder's read is done;
    # a Dismiss then would remember THAT report and the new one would turn yellow right after.
    rig.wait(ELITE_WINDOW, lambda i: not has_text(i, "Working…"), "the new folder read")
    return folder / "BindingLoadingErrors.log"


def test_the_report_is_yellow_with_details_and_dismiss(rig: Rig) -> None:
    """S52: a report shows yellow with the date, Details... and Dismiss."""
    fresh(rig, "231D0101")
    items = rig.wait(ELITE_WINDOW, yellow, "the yellow report line")
    assert named(items, "eliteReportDetails") is not None, texts(items)
    assert named(items, "eliteReportNew") is not None, texts(items)


def test_dismiss_turns_it_grey_and_details_still_opens(rig: Rig) -> None:
    """S52: Dismiss makes the line grey with "(seen)", Details... only; Details opens the box;
    reopening the window keeps it grey. A picture of the grey line is kept."""
    fresh(rig, "231D0102")
    rig.wait(ELITE_WINDOW, yellow, "the yellow report line")
    rig.ui.press(ELITE_WINDOW, "eliteReportDismiss")  # real click
    items = rig.wait(ELITE_WINDOW, grey, "the grey report line")
    assert named(items, "eliteReportSeen") is not None, texts(items)
    assert named(items, "eliteReportDetails") is not None, texts(items)
    SHOT.parent.mkdir(parents=True, exist_ok=True)
    rig.ui.screenshot(ELITE_WINDOW, str(SHOT))
    rig.ui.press(ELITE_WINDOW, "eliteReportDetails")
    items = rig.wait(
        ELITE_WINDOW, lambda i: has_text(i, "Why this matters"), "the Details box"
    )
    assert has_text(items, "Elite's last load report"), texts(items)
    wtools.key(rig.ui, ELITE_WINDOW, "Escape")
    reopen_same(rig)
    rig.wait(ELITE_WINDOW, grey, "still grey after reopening")


def reopen_same(rig: Rig) -> None:
    """Close and open the Elite window; it keeps the folder, so the same report is read."""
    from .test_plugins_window import wait_until

    rig.ui.close(ELITE_WINDOW)
    wait_until("the window to close", lambda: ELITE_WINDOW not in rig.ui.titles())
    elite_ready(rig)
    rig.wait(
        ELITE_WINDOW,
        lambda i: named(i, "eliteReportText") is not None,
        "the report line",
    )


def test_a_newer_report_is_yellow_again_and_the_action_dismisses(rig: Rig) -> None:
    """S52: after Dismiss, a later file time (Elite wrote again) makes it yellow again, and the
    action `report.dismiss` does what the button does; other contents are a new report too."""
    log = fresh(rig, "231D0103")
    rig.wait(ELITE_WINDOW, yellow, "the yellow report line")
    rig.ui.act(ELITE_WINDOW, ACTION)
    rig.wait(ELITE_WINDOW, grey, "grey after the action")
    # Elite writes the report again: a later time.
    later = log.stat().st_mtime + 120
    os.utime(log, (later, later))
    reopen_same(rig)
    rig.wait(ELITE_WINDOW, yellow, "yellow again for the newer report")
    rig.ui.act(ELITE_WINDOW, ACTION)
    rig.wait(ELITE_WINDOW, grey, "grey again")
    # New contents (same time) are a new report as well.
    log.write_text(
        "Missing devices: 231D0103\nMissing devices: 231D0200\n", encoding="utf-8"
    )
    os.utime(log, (later, later))
    reopen_same(rig)
    rig.wait(ELITE_WINDOW, yellow, "yellow again for other contents")


def test_switching_the_folder_shows_the_new_folders_report(rig: Rig) -> None:
    """S43/S52: with the window open, "Use This Folder" on a folder with another report makes
    the banner and the Details box show THAT folder's report, never the previous one."""
    elite_ready(rig)
    use_folder_with_log(rig, "Missing devices: 231D0200\n")
    rig.wait(ELITE_WINDOW, yellow, "folder A's report")
    rig.ui.press(ELITE_WINDOW, "eliteReportDetails")
    items = rig.wait(
        ELITE_WINDOW, lambda i: has_text(i, "Why this matters"), "A's Details box"
    )
    assert any("231D0200" in t for t in texts(items)), texts(items)
    wtools.key(rig.ui, ELITE_WINDOW, "Escape")
    use_folder_with_log(rig, "Missing devices: 231D0300\n")
    rig.wait(ELITE_WINDOW, lambda i: not has_text(i, "Working…"), "the new folder read")
    rig.ui.press(ELITE_WINDOW, "eliteReportDetails")
    items = rig.wait(
        ELITE_WINDOW, lambda i: has_text(i, "Why this matters"), "B's Details box"
    )
    assert any("231D0300" in t for t in texts(items)), [
        t for t in texts(items) if "Elite:" in t or "load report" in t
    ]
    assert not any("231D0200" in t for t in texts(items)), texts(items)
    wtools.key(rig.ui, ELITE_WINDOW, "Escape")
