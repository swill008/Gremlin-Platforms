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


TEST_TOOLS = _pending(
    "test.read_tray, command.run and test.answer_dialog are not built"
)
