# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""To-do 219 (13 S119-S123, S129): the buttons that were Qt's stock OK and
Cancel are the program's own, with declared actions. Each test runs the
action and checks what the click gives (the box closes; the value is kept or
not). Each fails on a build without the actions (not_found).

The Merge Axis and Dual Axis Deadzone Rename box tests are gone (16 S52, S128
and 13 S166: the two forms keep only First axis and Second axis, the eight
`editor.mergeAxis.rename.*`, `editor.dualAxisDeadzone.rename.*` and `.add.*`
ids are removed, and the pane they ran in, `bindings.action.open` and
`editor.pane.close`, no longer exists)."""

from __future__ import annotations

import time
from pathlib import Path

from behaviour.harness import Program  # pyright: ignore[reportMissingImports]

from . import pack_helpers as ph
from .harness import POLL_S, WAIT_S, Ui

OPTIONS = "Options"
PROCESS = "C:\\Games\\Test Game\\game.exe"  # the test rig's one running program


def _enabled(ui: Ui, title: str, action: str) -> bool:
    """Whether the window's action is enabled; waits (bounded) until the
    window lists it, as a page is built a moment after it is picked."""
    deadline = time.monotonic() + WAIT_S
    while True:
        found = [a for a in ui.actions(title) if a["id"] == action]
        if found:
            return bool(found[0]["enabled"])
        assert time.monotonic() < deadline, f"{title} lists no {action}"
        time.sleep(POLL_S)


def _wait_enabled(ui: Ui, title: str, action: str, want: bool) -> None:
    deadline = time.monotonic() + WAIT_S
    while _enabled(ui, title, action) is not want:
        assert time.monotonic() < deadline, f"{action} never became enabled={want}"
        time.sleep(POLL_S)


def _program_of(ui: Ui, entry: str) -> str:
    """The Program box of entry `#n` (the n-th box in the window)."""
    boxes = [i for i in ui.read(OPTIONS) if i["name"] == "autoLoadProgramField"]
    return str(boxes[int(entry[1:]) - 1].get("text", ""))


# --- the auto-load process picker (options.autoLoad.processOk / processCancel)


def _picker_open(ui: Ui) -> str:
    """Options > Profiles with a new entry and its running programs list
    open; returns the entry's `#n`."""
    ui.open("tools.options", OPTIONS)
    ui.act(OPTIONS, "options.showSection", section="Profiles")
    _wait_enabled(ui, OPTIONS, "options.autoLoad.new", True)
    ui.act(OPTIONS, "options.autoLoad.new")
    entry = next(
        a for a in ui.actions(OPTIONS) if a["id"] == "options.autoLoad.enable"
    )["args"][0]["choices"][-1]
    # The entry's box is empty: the program path is typed by nobody.
    ui.act(OPTIONS, "options.autoLoad.runningPrograms", row=entry)
    _wait_enabled(ui, OPTIONS, "options.autoLoad.processOk", True)
    return str(entry)


def test_process_ok_keeps_the_picked_program_and_closes_the_list(
    program: Program, ui: Ui
) -> None:
    entry = _picker_open(ui)
    assert _enabled(ui, OPTIONS, "options.autoLoad.processCancel")
    ui.act(OPTIONS, "options.autoLoad.pickProcess", row=PROCESS)
    ui.act(OPTIONS, "options.autoLoad.processOk")
    _wait_enabled(ui, OPTIONS, "options.autoLoad.processOk", False)
    assert not _enabled(ui, OPTIONS, "options.autoLoad.processCancel")
    ui.wait_for(OPTIONS, text="Choose Program", gone=True)
    assert _program_of(ui, entry) == PROCESS


def test_process_cancel_closes_the_list_and_keeps_the_old_program(
    program: Program, ui: Ui
) -> None:
    entry = _picker_open(ui)
    before = _program_of(ui, entry)
    ui.act(OPTIONS, "options.autoLoad.pickProcess", row=PROCESS)
    ui.act(OPTIONS, "options.autoLoad.processCancel")
    _wait_enabled(ui, OPTIONS, "options.autoLoad.processCancel", False)
    assert not _enabled(ui, OPTIONS, "options.autoLoad.processOk")
    assert _program_of(ui, entry) == before == ""
    # Nothing to answer once it is closed.
    refused = ui.call("action.run", window=OPTIONS, action="options.autoLoad.processOk")
    assert refused["ran"] is False


# --- Device Pack: the Import Ignored notice (message.ok) ----------------------

from .test_device_pack_window import exported, pack  # noqa: E402, F401, F811 - fixture


def test_import_ignored_notice_closes_by_message_ok(
    program: Program, ui: Ui, pack: Path
) -> None:
    stick = exported(ui, program)
    ph.open_window(ui)
    ph.open_file(ui, program, stick)
    ui.act(ph.TITLE, "devicePack.import")
    ui.act(ph.TITLE, "devicePack.warn.confirm")
    ph.wait_message(ui, "the import", lambda m: "Replaced" in m["text"])
    # The same file again changes nothing: the notice, with its own OK.
    ui.act(ph.TITLE, "devicePack.import")
    ui.wait_for(ph.TITLE, text="Import Ignored")
    assert any(
        "there's nothing to import." in str(i.get("text")) for i in ui.read(ph.TITLE)
    )
    assert _enabled(ui, ph.TITLE, "message.ok")
    ui.act(ph.TITLE, "message.ok")
    ui.wait_for(ph.TITLE, text="Import Ignored", gone=True)
    # The notice's action is gone with it.
    deadline = time.monotonic() + WAIT_S
    while "message.ok" in [a["id"] for a in ui.actions(ph.TITLE) if a["enabled"]]:
        assert time.monotonic() < deadline, "message.ok stayed enabled"
        time.sleep(POLL_S)
    # The earlier Restore Import stays (08 S84c).
    assert _enabled(ui, ph.TITLE, "devicePack.restoreImport")
