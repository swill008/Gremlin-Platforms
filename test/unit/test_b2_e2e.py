# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""Export / Import Device end to end (D-FIXLIST-B2, 08 S49-S114), off-screen
through the real main window and DialogDevicePack.qml (b2_e2e_smoke.py):
Tools › Export / Import Device and the Home card's Export Device… /
Import Device… open the one window on the right tab and device; Export
writes a .gmap carrying Made by, Note, the chosen modes and the output
modules' pictures; Import As a new device makes a "(2)" folder that Undo
Import removes; Import Onto an existing device merges after the warning
and Undo Import puts it back; no .zip anywhere."""

from __future__ import annotations

# TEMP (TMP-61): removed at J3 (the switch). Kept: the Export / Import Device
# cases the window tools cannot reach yet (family D notes in
# claude/plans/rust-port-window-tests.md). The cases that moved are in
# test/parity_ui/test_device_pack_window.py.
import json
import os
import pathlib
import sys

import proc_tree  # pyright: ignore[reportMissingImports]  (test/)
import pytest
import smoke_report  # pyright: ignore[reportMissingImports]  (test/)

_ROOT = pathlib.Path(__file__).parents[2]
NAME = "pJoy Pro"
TITLE = "Export / Import Device"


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
        [sys.executable, "test/unit/b2_e2e_smoke.py"],
        cwd=_ROOT,
        env=env,
        text=True,
        timeout=150,
    )
    lines = [ln for ln in result.stdout.splitlines() if ln.startswith("RESULT ")]
    assert lines, smoke_report.explain(result)
    return json.loads(lines[0][len("RESULT ") :])


def _ok(run: dict, step: str) -> None:
    assert step not in run["errors"], run["errors"][step]


# --- entry points ---------------------------------------------------------------


def test_the_old_window_is_gone() -> None:
    assert not (_ROOT / "qml" / "DialogDeviceExport.qml").exists()
    assert not (_ROOT / "gremlin" / "ui" / "device_export.py").exists()
    for path in (_ROOT / "qml" / "StatusPage.qml", _ROOT / "joystick_gremlin.py"):
        text = path.read_text(encoding="utf-8")
        assert "DialogDeviceExport" not in text and "device_export" not in text, path


# --- no .zip anywhere -------------------------------------------------------------


def test_choosers_and_default_name_are_gmap_only(run: dict) -> None:
    _ok(run, "tools")
    assert run["save-filters"] == ["Device files (*.gmap)"]
    assert run["save-suffix"] == "gmap"
    assert run["pick-filters"] and all(".zip" not in f for f in run["pick-filters"])
    assert any(".gmap" in f for f in run["pick-filters"])
    assert run["default-url"].endswith(".gmap")


def test_no_zip_writer_remains() -> None:
    for rel in ("gremlin/device_pack.py", "gremlin/ui/hardware_profile.py"):
        text = (_ROOT / rel).read_text(encoding="utf-8")
        assert '".zip"' not in text and "'.zip'" not in text, rel
    qml = (_ROOT / "qml" / "DialogDevicePack.qml").read_text(encoding="utf-8")
    assert "*.zip" not in qml and "Choose Zip" not in qml


# --- export -----------------------------------------------------------------------


# --- import As a new device -------------------------------------------------------


# --- import Onto an existing device ------------------------------------------------
