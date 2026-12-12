# -*- coding: utf-8; -*-
# SPDX-License-Identifier: GPL-3.0-only

"""The Macro editor's parity tests and a QML chart test run in one pytest
process, which then ends cleanly (exit code 0).

Two native crashes, found 2026-12-12:
- importing the golden generator (gen_macro.py) made a bare QCoreApplication
  at collection; it became the app of every later test, and the Device
  Axis Series chart (QtCharts needs a QApplication) ended the process in an
  access violation;
- a test deleted the Rust editor with shiboken6.delete; its wrapper had a
  Python-side parent (rust_ui.wrap), and freeing that parent's wrapper at the
  process's exit used the freed editor (exit code 139 after every test passed).
Both happen only in a process of their own, so the run is a child pytest."""

from __future__ import annotations

import os
import subprocess
import sys
from pathlib import Path

_ROOT = Path(__file__).resolve().parents[2]


def test_the_parity_tests_and_a_chart_end_with_exit_code_0(tmp_path: Path) -> None:
    env = dict(os.environ)
    env["GREMLIN_VALIDATE_REPORT"] = str(tmp_path / "validate.txt")
    env["PYTHONFAULTHANDLER"] = "1"
    done = subprocess.run(
        [
            sys.executable,
            "-m",
            "pytest",
            "-q",
            "-p",
            "no:cacheprovider",
            "test/unit/test_macro_rust_parity.py",
            "test/unit/test_device_axis_series_rust.py",
        ],
        cwd=_ROOT,
        env=env,
        capture_output=True,
        text=True,
        timeout=240,
    )
    out = done.stdout + done.stderr
    assert done.returncode == 0, out[-4000:]
    assert "13 passed" in out, out[-4000:]
