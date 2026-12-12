# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""The Export / Import Device window, off-screen (b2_win_smoke.py;
D-FIXLIST-B2, 08 S49-S114): its title, .gmap only in both file choosers,
openFor() on each tab with the device chosen or suggested, and the
As a new device / Onto an existing device choice when a file is opened."""

from __future__ import annotations

# TEMP (TMP-61): removed at J3 (the switch). Kept: the Export / Import Device
# cases the window tools cannot reach yet (family D notes in
# claude/plans/rust-port-window-tests.md). The cases that moved are in
# test/parity_ui/test_device_pack_window.py.
import json
import os
import pathlib
import sys
from urllib.parse import unquote

import proc_tree  # pyright: ignore[reportMissingImports]  (test/)
import pytest
import smoke_report  # pyright: ignore[reportMissingImports]  (test/)

_ROOT = pathlib.Path(__file__).parents[2]


@pytest.fixture(scope="module")
def run(tmp_path_factory: pytest.TempPathFactory) -> dict:
    home = tmp_path_factory.mktemp("home")
    (home / "Gremlin Platforms").mkdir()
    env = dict(
        os.environ,
        USERPROFILE=str(home),
        QT_QPA_PLATFORM="offscreen",
        HTTPS_PROXY="http://127.0.0.1:9",
    )
    result = proc_tree.run(
        [sys.executable, "test/unit/b2_win_smoke.py"],
        cwd=_ROOT,
        env=env,
        text=True,
        timeout=120,
    )
    lines = [ln for ln in result.stdout.splitlines() if ln.startswith("RESULT ")]
    assert lines, smoke_report.explain(result)
    return json.loads(lines[0][len("RESULT ") :])


def _key(guid: object) -> str:
    return str(guid or "").strip("{}").lower()


def test_only_gmap_files(run: dict) -> None:
    assert run["save-filters"] == ["Device files (*.gmap)"]
    assert run["save-suffix"] == "gmap"
    assert run["open-filters"] == ["Device files (*.gmap)"]
    # The default name is "<device>.gmap".
    assert unquote(str(run["hint"])).endswith("/pJoy Pro.gmap"), run["hint"]
