# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""The mode badge (04 S102, 07 S165, D-04-MODE-NOTICE) through the program's
own window calls: the main window's Mode box and the Device Mapping Editor in
Follow the Program show the mode the same way. No profile runs in these
tests, so both read "Not running" (greyed, no pill). The words with a mode
name ("Mode: Default", "(held)", the pill) need a running profile and a
mode change: Rust tests of `mode_notice` and `mode_notice_model` pin them."""

from __future__ import annotations

from behaviour.harness import Program  # pyright: ignore[reportMissingImports]

from . import card_helpers as ch
from .harness import Ui

NOT_RUNNING = "Not running"


def test_the_main_window_mode_box_has_the_badge(program: Program, ui: Ui) -> None:
    main = ch.main_title(program)
    ui.wait_for(main, stable=True)
    # Old code: no badge, so no "Not running" anywhere in the main window.
    texts = [str(i.get("text", "")) for i in ui.read(main)]
    assert NOT_RUNNING in texts, texts
    assert not any(t.startswith("Mode: ") for t in texts), texts


def test_the_device_mapping_editor_has_the_badge(program: Program, ui: Ui) -> None:
    ui.call("window.open", id="tools.deviceMappingEditor")
    ui.idle()
    found = [t for t in ui.titles() if t.startswith("Device Mapping Editor")]
    assert found, ui.titles()
    title = found[0]
    texts = [str(i.get("text", "")) for i in ui.read(title)]
    assert NOT_RUNNING in texts, texts
    ui.close(title)
    ui.wait_for(title, gone=True)
