# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""What the Rust program does not do yet, as strict xfail marks (run on the
Rust program 2026-12-12, FAM-RUN). Each one turns green by itself when J3
wires the call, and strict mode then fails the test until its mark is
removed. Nothing here imports the program's code."""

from __future__ import annotations

import pytest


def _pending(reason: str) -> pytest.MarkDecorator:
    return pytest.mark.xfail(reason=f"J3: {reason}", strict=True)


# Used by test_options_window.py, test_leave_text.py, test_one_help_window.py and
# test_trace_tab.py; goes with them once their marks are removed (2026-12-17: the
# window calls are built, TMP-81 is closed; the marks are outdated).
WINDOW_CALLS = _pending(
    "window.open / window.close / window.press / window.type / "
    "window.screenshot are not built (TMP-81)"
)
# main_window.rs: Home's status cards need `ModulesBackend` (TMP-83).
HOME_CARDS = _pending(
    "Home's status cards are not filled (ModulesBackend, TMP-83): the Home "
    "page lists no device cards"
)
TEST_TOOLS = _pending(
    "test.read_tray, command.run and test.answer_dialog are not built"
)
