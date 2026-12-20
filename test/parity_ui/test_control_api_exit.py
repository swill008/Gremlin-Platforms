# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""program.exit and program.restart end to end (CONTRACT-1, C1). They live
apart from test_control_api.py because they end the program: this module
starts its own copy (the program refuses a second one) and no module-wide
`program` fixture is open beside it."""

from __future__ import annotations

import time
from pathlib import Path

import mcp_ctl_client as ctl  # pyright: ignore[reportMissingImports]
import pytest
from behaviour.harness import (  # pyright: ignore[reportMissingImports]
    AnotherCopyOpen,
    Program,
)

from .harness import need

ENDS_S = 20.0


def _started(home: Path) -> Program:
    program = Program(home)
    try:
        program.start()
    except AnotherCopyOpen as e:
        pytest.skip(str(e))
    return program


def test_program_exit_answers_and_then_ends_the_program(tmp_path: Path) -> None:
    """program.exit answers `exiting` first and then the process ends by
    itself, not by being killed. Fails on the old build: no program.exit
    call (unknown_call), and the program would stay open."""
    program = _started(tmp_path / "home")
    try:
        answer = need(program, "program.exit", discard=True)
        assert answer.get("exiting") is True, answer
        process = program._tree.process  # noqa: SLF001 - the harness's own handle
        deadline = time.monotonic() + ENDS_S
        while process.poll() is None and time.monotonic() < deadline:
            time.sleep(0.2)
        assert process.poll() is not None, "the program did not end after exit"
    finally:
        program.client = None
        program.stop()


def test_program_restart_is_refused_in_test_mode(tmp_path: Path) -> None:
    """program.restart in test mode answers `refused` and the program stays
    (the harness restarts itself; batch answer 6a). Fails on the old build:
    unknown_call, not `refused`."""
    program = _started(tmp_path / "home")
    try:
        with pytest.raises(ctl.CallError) as info:
            program.call("program.restart")
        assert info.value.code == "refused", info.value.code
        assert program.call("state") is not None
    finally:
        program.stop()
