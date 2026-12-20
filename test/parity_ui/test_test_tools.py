# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""Test mode's window-side tools on the program's own windows (13 S45, S46,
S48, S49, D-RUST-J-WINDOW-TOOLS), through the control API only: the tray
made without its Windows icon reads as shown; the main window's QML Timers
fire on request; a file dialog with no answer waiting is cancelled and
logged, and one with an answer takes it (Load Profile opens the profile);
the clipboard is the program's own. The Rust program gets these with its
windows (13 gap RUST-WINDOW-TOOLS)."""

from __future__ import annotations

import pathlib
import shutil
import time

import mcp_ctl_client as ctl  # pyright: ignore[reportMissingImports]  (tools/gremlin_mcp/)
import pytest
from behaviour.harness import Program  # pyright: ignore[reportMissingImports]

from .harness import WAIT_S, Ui, need

_PROFILES = pathlib.Path(__file__).resolve().parents[1] / "behaviour" / "profiles"
_NO_ANSWER = "Test mode: a file dialog was cancelled; no answer was waiting."


def _main(program: Program) -> str:
    return program.call("window.list")[0]["title"]


def _log_has(program: Program, text: str) -> bool:
    lines = program.call("log", which="system", lines=200)["lines"]
    return any(text in str(line) for line in lines)


def test_the_tray_reads_as_shown_with_its_tool_tip(program: Program) -> None:
    tray = program.call("test.read_tray")
    assert tray["shown"] is True, tray
    assert tray["trayed"] is False
    assert "Gremlin-Platforms" in tray["tooltip"], tray
    assert isinstance(tray["menu"], list)


def test_timers_fire_on_request(program: Program) -> None:
    fired = program.call("test.fire_timers", window=_main(program))
    assert isinstance(fired["fired"], int) and fired["fired"] >= 0
    with pytest.raises(ctl.CallError) as info:
        program.call("test.fire_timers", window=_main(program), timer="noSuchTimer")
    assert info.value.code == "not_found"


def test_a_file_dialog_takes_the_queued_answer_or_is_cancelled(
    program: Program, ui: Ui, tmp_path: pathlib.Path
) -> None:
    # `ui` closes any window left open afterwards.
    # The dialog scanner answers on its next tick (100 ms), which `wait: true`
    # does not wait for: poll the log for the line, bounded.
    need(program, "command.run", id="file.load", wait=True)
    deadline = time.monotonic() + WAIT_S
    while not _log_has(program, _NO_ANSWER):
        assert time.monotonic() < deadline, "no cancelled-dialog line"
        time.sleep(0.1)
    profile = tmp_path / "Answered.xml"
    shutil.copy(_PROFILES / "amore_load_profile.xml", profile)
    assert program.call("test.answer_dialog", path=str(profile)) == {
        "answer": str(profile)
    }
    need(program, "command.run", id="file.load", wait=True)
    need(program, "wait.until", what="state", field="profile", not_equals="")
    assert "Answered" in str(program.call("state").get("profile")), program.call(
        "state"
    )


def test_answer_dialog_refuses_a_short_path_or_both(program: Program) -> None:
    for args in ({"path": "short.xml"}, {"path": "C:/x.xml", "cancel": True}, {}):
        with pytest.raises(ctl.CallError) as info:
            program.call("test.answer_dialog", **args)
        assert info.value.code == "bad_args", args


def test_the_clipboard_is_the_programs_own(program: Program) -> None:
    assert program.call("test.clipboard", text="from the test") == {
        "text": "from the test"
    }
    assert program.call("test.clipboard") == {"text": "from the test"}
