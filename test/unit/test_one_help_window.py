# -*- coding: utf-8; -*-
# SPDX-License-Identifier: GPL-3.0-only

# TEMP (TMP-50): removed at J3 (the switch); what is left of the old one-Help-
# window test: the shortcut hints beside the Help menu items ("F1", "Ctrl+K")
# and a link inside a topic's text, which the control API's window tools can't
# read or click yet (rich text). The rest is in
# test/parity_ui/test_one_help_window.py.
"""01 S128, 10 S42 (D-01-ONE-HELP): one Help window. The shortcut hints beside
the Help menu items and a link inside a topic's text opening that topic. Runs
the program off-screen in its own process.
"""

from __future__ import annotations

import json
import os
import pathlib
import sys

import proc_tree  # pyright: ignore[reportMissingImports]  (test/)
import pytest
import smoke_report  # pyright: ignore[reportMissingImports]  (test/)

_ROOT = pathlib.Path(__file__).resolve().parents[2]
_SMOKE = _ROOT / "test" / "unit" / "one_help_window_smoke.py"


@pytest.fixture(scope="module")
def run(tmp_path_factory: pytest.TempPathFactory) -> dict:
    home = tmp_path_factory.mktemp("home")
    env = dict(
        os.environ, USERPROFILE=str(home), QT_QPA_PLATFORM="offscreen",
        GREMLIN_OFFLINE="1", PYTHONIOENCODING="utf-8",
    )
    result = proc_tree.run(
        [sys.executable, str(_SMOKE)], cwd=_ROOT, env=env,
        text=True, encoding="utf-8", errors="replace",
        timeout=150,
    )
    lines = [ln for ln in result.stdout.splitlines() if ln.startswith("RESULT ")]
    assert lines, smoke_report.explain(result)
    out = json.loads(lines[-1][len("RESULT "):])
    assert not out["errors"], out["errors"]
    return out


def test_each_menu_bar_has_one_help_item_with_its_shortcut_hint(run: dict) -> None:
    for key in ("main_items", "library_items", "editor_items"):
        helps = [i for i in run[key] if i["text"] == "Help"]
        assert len(helps) == 1, (key, run[key])
    library = run["library_items"]
    assert library == [{"text": "Help", "hint": "F1"}], library
    # The Device Mapping Editor's Help menu also lists its keys (07 S135).
    assert run["editor_items"] == [
        {"text": "Help", "hint": "F1"},
        {"text": "Keyboard Shortcuts…", "hint": "Ctrl+K"},
    ], run["editor_items"]


def test_a_link_in_a_topics_text_opens_that_topic(run: dict) -> None:
    assert run["link_opened"]
