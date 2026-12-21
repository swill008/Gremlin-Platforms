# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""Every Device Library tab shows its whole label (Overview was cut to \"Overvi...\").

At 150% UI scale with the Compare tab shown, a narrower window made the tabs
shrink (elided labels); now a tab is never narrower than its bold label."""

# ruff: noqa: F811 - the fixtures come from test_share_devices.py

from __future__ import annotations

from collections.abc import Callable

from . import library_helpers as lh
from . import wtools
from .harness import Ui, need
from .library_helpers import LIBRARY
from .test_library_configurations import NAME, save_two
from .test_share_devices import (  # noqa: F401 - the fixtures are used by name
    PC,
    make_pc,
    sender_module,
)


def test_library_tabs_show_whole_labels_at_150_percent(
    make_pc: Callable[..., PC],
) -> None:
    pc = make_pc("tab-labels")
    need(pc.p, "option.set", key="ui/general/ui-scale", value=150)
    pc.p.stop()  # the quit writes the setting; the next start reads it
    pc.p.start()
    pc.ui = Ui(pc.p)
    pc.replug()
    lh.open_library(pc.ui)
    dev = lh.select_device(pc.ui, NAME)
    one, _two = save_two(pc, dev)
    lh.select_setup(pc.ui, dev, one)
    pc.ui.act(LIBRARY, "library.tab.overview")
    names = ("overview", "bindings", "map", "compare")

    def widths() -> list[int]:
        items = wtools.read(pc.ui, LIBRARY)
        return [int(wtools.first(items, "libraryTab_" + n)["width"]) for n in names]

    wtools.resize(pc.ui, LIBRARY, 1900, 900)
    whole = widths()
    # A narrower window never shortens a tab: its label would be cut ("Overvi...").
    for w in (1300, 1100, 900):
        wtools.resize(pc.ui, LIBRARY, w, 900)
        assert widths() == whole, f"tabs shrank at window width {w}"
    # Choosing another tab (bold moves to it) changes no width either.
    # real click: choosing a tab with the mouse is what moves the bold label
    wtools.click(pc.ui, LIBRARY, "libraryTab_map")
    assert widths() == whole, "choosing a tab changed the tab widths"
    pc.ui.screenshot(LIBRARY, "E:/RustBuild/tmp/tab-labels-fixed.png")
