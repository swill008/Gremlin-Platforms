# -*- coding: utf-8; -*-
# SPDX-License-Identifier: GPL-3.0-only

"""Tests never hook the keyboard and mouse of the PC they run on.

A module that installs a Rust page at import (TMP-6: hardware_profile's
install_viewer) makes the first EventListener, which starts the hooks. The
test set-up (test/conftest.py) must switch them off before any such import:
a real hook thread in the test process sends the user's keys and mouse moves
into the tests, and killed a test part with an access violation."""

from __future__ import annotations

import sys
import threading
from pathlib import Path

import child_env  # pyright: ignore[reportMissingImports]  (test/)
import proc_tree  # pyright: ignore[reportMissingImports]  (test/)

import gremlin.windows_event_hook as hooks
from gremlin import threads

_ROOT = Path(__file__).resolve().parents[2]
_HOOK_THREADS = {threads.PREFIX + "keyboard hook", threads.PREFIX + "mouse hook"}


def _hook_threads() -> list[str]:
    return [t.name for t in threading.enumerate() if t.name in _HOOK_THREADS]


def test_no_hook_thread_runs_in_the_test_process() -> None:
    assert hooks.enabled is False
    assert _hook_threads() == []
    assert not hooks.KeyboardHook()._running
    assert not hooks.MouseHook()._running


def test_the_test_setup_starts_no_hook() -> None:
    """A fresh process: only the test set-up and a module that makes the
    EventListener at import, nothing earlier in this process to hide it."""
    code = (
        "import os, sys, threading\n"
        "sys.argv = ['pytest']\n"
        "import vjoy_guard\n"
        "vjoy_guard.install()\n"
        # Even where the hook thread starts (the old code), no real hook.
        "import gremlin.windows_event_hook as h\n"
        "h._Hook._install = lambda self: 0\n"
        "import conftest\n"
        "import gremlin.ui.hardware_profile\n"
        "import gremlin.event_handler as eh\n"
        "eh.EventListener()\n"
        "names = sorted(t.name for t in threading.enumerate())\n"
        "print('HOOKS', h.KeyboardHook()._running, h.MouseHook()._running, names)\n"
        "sys.stdout.flush()\n"
        "os._exit(0)\n"
    )
    done = proc_tree.run(
        [sys.executable, "-c", code],
        cwd=_ROOT,
        env=child_env.child_env(_ROOT / "test", _ROOT),
        text=True,
        timeout=120,
    )
    out = done.stdout + done.stderr
    line = next((x for x in done.stdout.splitlines() if x.startswith("HOOKS ")), "")
    assert line.startswith("HOOKS False False"), out[-3000:]
    for name in _HOOK_THREADS:
        assert repr(name) not in line, out[-3000:]
