# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""Home cards through the program's own window calls (03 Home card,
D-05-CANT-SEND, 08 S111; D-RUST-J-WINDOW-TESTS, family C): the red line on
the source device's card for bindings the program can't send, and the card
menu's Export Device… / Import Device…. The same checks as the window cases
of test/unit/test_card_cant_send.py (the line's words) and
test_device_folders_setup_ui.py (the menu items); what read the card model,
the card's outline colour or a folder's files stays in those files
(claude/plans/rust-port-window-tests.md, family C)."""

from __future__ import annotations

import time
from collections.abc import Iterator

import pytest
from behaviour.harness import (  # pyright: ignore[reportMissingImports]
    STICK,
    Program,
)

from . import card_helpers as ch
from . import pack_helpers as ph
from . import wtools
from .harness import POLL_S, WAIT_S, Ui
from .j3_pending import HOME_CARDS

pytestmark = HOME_CARDS


@pytest.fixture
def base(program: Program, ui: Ui) -> Iterator[None]:
    before = set(ph.folders(program))
    ph.restore_seed(program, before)
    yield
    ui.close_all()
    ph.restore_seed(program, before)


def line_of(ui: Ui, program: Program) -> str:
    """The card's red line, '' when it shows none."""
    main = ch.main_title(program)
    card = ch.wait_card(ui, program, STICK)
    for i in wtools.read(ui, main):
        if (
            "binding output" in str(i.get("text", ""))
            and card["x"] <= i["x"] < card["x"] + card["width"]
            and card["y"] <= i["y"] < card["y"] + card["height"]
        ):
            return str(i["text"])
    return ""


def wait_line(ui: Ui, program: Program, want: str) -> None:
    deadline = time.monotonic() + WAIT_S
    while line_of(ui, program) != want:
        assert time.monotonic() < deadline, f"card line {line_of(ui, program)!r}"
        time.sleep(POLL_S)


def test_the_source_card_counts_bindings_it_cant_send_in_words(
    program: Program, ui: Ui, base: None
) -> None:
    # vJoy 1 has 128 buttons: 200 and 201 are not found.
    ph.load_profile(program, [(1, "Default", "vjoy", 200)])
    wait_line(ui, program, "⚠ 1 binding output not found")
    ph.load_profile(program, [(1, "Default", "vjoy", 200), (2, "Default", "vjoy", 201)])
    wait_line(ui, program, "⚠ 2 binding outputs not found")
    # Bindings that can be sent show nothing; the other cards never show one.
    ph.load_profile(program, [(1, "Default", "vjoy", 5)])
    wait_line(ui, program, "")
    for name in ("Keyboard", "OSC", "Logical Device"):
        assert name in ch.cards(ui, program)


def test_the_card_menu_has_export_and_import_device(
    program: Program, ui: Ui, base: None
) -> None:
    ch.open_menu(ui, program, STICK)
    ch.open_submenu(ui, program, "Device")
    saved = [str(i["text"]) for i in ch.popup(ui, program)]
    assert "Export Device…" in saved and "Import Device…" in saved
    wtools.key(ui, ch.main_title(program), "Esc")
    # No module file yet: nothing to export, an item that can't be used
    # isn't shown.
    deadline = time.monotonic() + WAIT_S
    while ch.popup(ui, program):
        assert time.monotonic() < deadline, "menu stays open"
        time.sleep(POLL_S)
    ch.open_menu(ui, program, "Keyboard")
    ch.open_submenu(ui, program, "Device")
    unsaved = [str(i["text"]) for i in ch.popup(ui, program)]
    assert not any(t.startswith("Export Device") for t in unsaved), unsaved
    assert "Import Device…" in unsaved
    wtools.key(ui, ch.main_title(program), "Esc")
