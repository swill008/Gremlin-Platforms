# -*- coding: utf-8; -*-
# SPDX-License-Identifier: GPL-3.0-only

"""J1-B: the real program joins `gremlin.signal` to the Rust notice hub at
start-up and closes the hub at quit (notice_hub_app_smoke.py, off-screen)."""

from __future__ import annotations

import json
import os
import sys
from pathlib import Path

_HERE = Path(__file__).resolve().parent
_ROOT = _HERE.parents[1]


def _run(tmp_path: Path) -> dict:
    import proc_tree  # pyright: ignore[reportMissingImports]  (test/)
    import smoke_report  # pyright: ignore[reportMissingImports]  (test/)

    proc = proc_tree.run(
        [sys.executable, str(_HERE / "notice_hub_app_smoke.py")],
        cwd=str(_ROOT),
        text=True,
        encoding="utf-8",
        timeout=180,
        env={
            **os.environ,
            "QT_QPA_PLATFORM": "offscreen",
            "PYTHONIOENCODING": "utf-8",
            "USERPROFILE": str(tmp_path),
        },
    )
    lines = proc.stdout.splitlines()
    found = [line for line in lines if line.startswith("RESULT ")]
    assert found, smoke_report.explain(proc)
    assert proc.returncode == 0, smoke_report.explain(proc)
    return json.loads(found[-1][len("RESULT ") :])


def test_the_program_joins_the_hub_and_quit_closes_it(tmp_path: Path) -> None:
    r = _run(tmp_path)
    assert "error" not in r, r
    assert r["attached"] is True
    assert r["python_to_rust"] == [["rust", "oscDevicesFound", [], True]]
    assert r["rust_to_python"] == [
        ["T", "main", "MainThread"],
        ["T", "worker", "MainThread"],
    ]
    assert r["exec"] == 0
    assert r["before_quit"] == [["queued", "uiScaleChanged", [], True]]
    assert r["detached"] is True
    assert r["after_close_queued"] == []
    # After close only Python's own emit is heard.
    assert r["after_close_python"] == [["P", "after", "MainThread"]]
