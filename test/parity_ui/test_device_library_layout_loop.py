# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""The Device Library never freezes while its window is made narrower (10 S78,
gap G-LIB-LAYOUT-LOOP).

The installed program froze at 100% of one core with the Library open: a
layout loop in the Overview's cards (LibraryCard). A card's Column of rows is
as wide as its widest row and every row is as wide as the Column, so the
Column's preferred width was its own width; when the window got narrower the
cards' grid never settled and the window thread re-laid them out without end.

Driven on the real program: the Library at 150% UI scale on the Overview,
the window made narrower a few pixels at a time. On the old LibraryCard.qml
the window thread hangs at about 1741 px wide (the next call never answers and
the test's stall watch fails it within 10 s; the program's own Log When Not
Responding writes the layout stack). Fixed, every step answers and the log has
no "Not responding" line."""

# ruff: noqa: F811 - the fixtures come from test_share_devices.py

from __future__ import annotations

from collections.abc import Callable

from . import wtools
from .harness import log_mark, log_since, need
from .library_helpers import LIBRARY
from .test_library_configurations import start_library
from .test_share_devices import (  # noqa: F401 - the fixtures are used by name
    PC,
    make_pc,
    sender_module,
)


def test_library_window_made_narrower_never_freezes(make_pc: Callable[..., PC]) -> None:
    """10 S78 (the details' Overview cards); the window stays responsive."""
    pc, _dev = start_library(make_pc, "layout-loop")
    # The program's own freeze report, so a hang leaves its stack in the log.
    need(pc.p, "option.set", key="global/general/log-when-not-responding", value=True)
    need(pc.p, "option.set", key="ui/general/ui-scale", value=150)
    wtools.click(pc.ui, LIBRARY, "libraryTab_overview")
    mark = log_mark(pc.p, "layout loop: narrowing")
    for width in range(1900, 1500, -3):
        # A hang shows as this call never answering (the stall watch fails the test).
        wtools.resize(pc.ui, LIBRARY, width, 1409)
    for width in range(1500, 1900, 5):
        wtools.resize(pc.ui, LIBRARY, width, 1409)
    frozen = log_since(pc.p, mark, "Not responding")
    assert not frozen, frozen
