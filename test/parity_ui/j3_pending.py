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


# window_calls.rs: `not_built` (TMP-81).
WINDOW_CALLS = _pending(
    "window.open / window.close / window.press / window.type / "
    "window.screenshot are not built (TMP-81)"
)
# Option calls and the main window's command list have no owner in Rust yet.
OPTION_CALLS = _pending(
    "option.get / option.set and window.open are not built (TMP-81)"
)
COMMAND_CALLS = _pending("window.open is not built (TMP-81)")
# main_window.rs: Home's status cards need `ModulesBackend` (TMP-83).
HOME_CARDS = _pending(
    "Home's status cards are not filled (ModulesBackend, TMP-83): the Home "
    "page lists no device cards"
)
PACK_WINDOW = _pending(
    "window.open, the 'commands' call and Home's device cards are not "
    "built (TMP-81, TMP-83)"
)
TEST_TOOLS = _pending(
    "the tray icon is not built (test.read_tray answers no tray, TMP-450) and "
    "`state` is the engine's: it does not follow the main window's profile"
)
