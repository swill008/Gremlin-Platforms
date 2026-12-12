# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""User scripts: the profile's <script> is loaded with its saved variables
at Run, its decorated callbacks answer the inputs they are bound to, its
periodic callbacks run on the clock, and what it asks (vJoy writes, a mode
switch) happens. The script is test/behaviour/scripts/follow_and_tick.py."""

from __future__ import annotations

import pathlib
import time

from .harness import PROFILES, Gremlin

SCRIPT = pathlib.Path(__file__).resolve().parent / "scripts" / "follow_and_tick.py"


def _run_script_profile(gremlin: Gremlin) -> None:
    """The profile with the script's path filled in, opened and Run."""
    text = (PROFILES / "script_callbacks.xml").read_text(encoding="utf-8")
    path = gremlin.folder / "script_callbacks.xml"
    path.write_text(text.replace("SCRIPT_PATH", str(SCRIPT)), encoding="utf-8")
    gremlin.program.call("run.stop")
    gremlin.program.call("profile.load", path=str(path))
    gremlin.program.call("test.reset")
    assert gremlin.program.call("run.start") == {"run": "running"}


def _eventually(check, what: str) -> None:  # noqa: ANN001
    """Real time, bounded: the callbacks of a script run on the program's threads."""
    deadline = time.monotonic() + 5
    while not check():
        assert time.monotonic() < deadline, what
        time.sleep(0.02)


def test_a_script_button_callback_drives_vjoy(gremlin: Gremlin) -> None:
    _run_script_profile(gremlin)

    gremlin.press(1)
    assert gremlin.button(7)
    gremlin.release(1)
    assert not gremlin.button(7)


def test_a_script_callback_switches_the_mode(gremlin: Gremlin) -> None:
    _run_script_profile(gremlin)
    assert gremlin.mode() == "Default"

    gremlin.tap(2)
    _eventually(lambda: gremlin.mode() == "Second", "the mode did not change")


def test_a_periodic_callback_runs_on_the_clock(gremlin: Gremlin) -> None:
    _run_script_profile(gremlin)
    assert not gremlin.button(8)

    # A callback runs only once its deadline is strictly past: at exactly one interval
    # (500 ms) nothing has run yet.
    gremlin.step(500)
    time.sleep(0.5)
    assert not gremlin.button(8), "ran at exactly one interval"
    gremlin.step(100)
    _eventually(lambda: gremlin.button(8), "the first tick did not come")
    gremlin.step(600)
    _eventually(lambda: not gremlin.button(8), "the second tick did not come")
