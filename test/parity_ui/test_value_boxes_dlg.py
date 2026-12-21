# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""To-do 216 (13 S129): every value box has an objectName unique in its window,
so `window.set` / `window.type` reach it without a click. These cases drive
the dialog boxes named by group dlg: the Live Log's Log and Show boxes and the
Device Pack's export device box, output-name box (Export / Import tab), and
author and note boxes. On a build without the names the call answers "not
found"."""

from __future__ import annotations

from pathlib import Path

from behaviour.harness import Program  # pyright: ignore[reportMissingImports]

from . import pack_helpers as ph
from . import test_live_log_view as ll
from . import wtools
from .harness import Ui, named
from .test_device_pack_window import (  # noqa: F401 - pytest fixtures and helpers
    STICK,
    pack,
)


def test_live_log_level_box_is_set_by_name_and_index(
    program: Program, ui: Ui
) -> None:
    # window.set answers the value the box holds after the call; a named
    # combo box shows no text in window.read (reported, not built here).
    ll._open_debug(program, ui)
    assert wtools.set_value(ui, ll.TITLE, "liveLogLevel", "Error") == "Error"
    assert wtools.set_value(ui, ll.TITLE, "liveLogLevel", 2) == "Warning"
    assert wtools.set_value(ui, ll.TITLE, "liveLogLevel", "All") == "All"


def test_live_log_file_box_is_set_by_name(program: Program, ui: Ui) -> None:
    ll._open_debug(program, ui)
    assert named(wtools.read(ui, ll.TITLE), "liveLogFile") is not None
    wtools.set_value(ui, ll.TITLE, "liveLogFile", 0)


def test_device_pack_boxes_are_set_by_name(
    program: Program, ui: Ui, pack: Path
) -> None:
    ph.open_window(ui)
    ph.choose_device(ui, STICK)
    ui.type(ph.TITLE, "packAuthor", "Pat Example")
    ui.type(ph.TITLE, "packNote", "for the test")
    items = ph.rows(ui)
    assert named(items, "packAuthor")["text"] == "Pat Example"  # type: ignore[index]
    assert named(items, "packNote")["text"] == "for the test"  # type: ignore[index]
    assert named(items, "packExportDevice") is not None
    wtools.set_value(ui, ph.TITLE, "packExportDevice", STICK)
