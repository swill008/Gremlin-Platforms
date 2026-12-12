# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

# TEMP (TMP-51): removed at J3 (the switch); what is left of the old Save
# Diagnostics window test, for two checks the control API's window tools can't
# make yet (the Save dialog's start folder; two documents' text). Everything
# else moved to test/parity_ui/test_diagnostics.py.
"""Help → Save Diagnostics…: the Save dialog starts on the Desktop (01 S132,
S143) and the guide and glossary name the command. Checked in the running
program off-screen (handson_D11_diagnostics_smoke.py, its own process and a
made-up user). The rest of this file's checks run through the control API in
test/parity_ui/test_diagnostics.py."""

from __future__ import annotations

import json
import os
import pathlib
import re
import sys

import proc_tree  # pyright: ignore[reportMissingImports]  (test/)
import pytest
import smoke_report  # pyright: ignore[reportMissingImports]  (test/)
from PySide6 import QtCore

from test.unit import help_book

_ROOT = pathlib.Path(__file__).parents[2]
_GLOSSARY = (_ROOT / "claude" / "glossary.md").read_text(encoding="utf-8")


def test_the_guide_and_glossary_name_it(qapp: QtCore.QCoreApplication) -> None:
    assert re.search(r"Help [→›] Save Diagnostics…", help_book.book_text())
    assert "**Save Diagnostics…**" in _GLOSSARY


@pytest.fixture(scope="module")
def run(tmp_path_factory: pytest.TempPathFactory) -> dict:
    home = tmp_path_factory.mktemp("Users") / "Pat Tester"
    (home / "Gremlin Platforms").mkdir(parents=True)
    env = dict(
        os.environ, USERPROFILE=str(home), USERNAME="Pat Tester",
        QT_QPA_PLATFORM="offscreen", HTTPS_PROXY="http://127.0.0.1:9",
    )
    fonts = os.path.join(os.environ.get("WINDIR", "C:/Windows"), "Fonts")
    env.setdefault("QT_QPA_FONTDIR", fonts)
    done = proc_tree.run(
        [
            sys.executable,
            str(_ROOT / "test" / "unit" / "handson_D11_diagnostics_smoke.py"),
        ],
        cwd=_ROOT, env=env, text=True, timeout=120,
    )
    lines = [ln for ln in done.stdout.splitlines() if ln.startswith("RESULT ")]
    assert lines, smoke_report.explain(done)
    return json.loads(lines[0][len("RESULT "):])


def test_the_save_dialog_starts_on_the_desktop(run: dict) -> None:
    assert run["fromMenu"] is True
    assert run["startFolder"] == run["desktop"]
    assert str(run["desktop"]).endswith("/Desktop")
