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

import json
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
from .harness import POLL_S, Ui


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
    main = ch.main_title(program)
    if want:
        ui.wait_for(main, text=want)
    else:
        ui.idle()  # no line to wait for: the program's work is over, then read
    assert line_of(ui, program) == want, f"card line {line_of(ui, program)!r}"


def test_the_source_card_counts_bindings_it_cant_send_in_words(
    program: Program, ui: Ui, base: None
) -> None:
    # vJoy 1 has 128 buttons: 200 and 201 are not found.
    ph.load_profile(program, [(1, "Default", "vjoy", 200)])
    wait_line(ui, program, "⚠ 1 binding output couldn't be found")
    ph.load_profile(program, [(1, "Default", "vjoy", 200), (2, "Default", "vjoy", 201)])
    wait_line(ui, program, "⚠ 2 binding outputs couldn't be found")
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
    # real key: Esc closing the menu is what is tested
    wtools.key(ui, ch.main_title(program), "Esc")
    # No module file yet: nothing to export, an item that can't be used
    # isn't shown.
    ui.wait_for(ch.main_title(program), stable=True)
    assert not ch.popup(ui, program), "menu stays open"
    ch.open_menu(ui, program, "Keyboard")
    ch.open_submenu(ui, program, "Device")
    unsaved = [str(i["text"]) for i in ch.popup(ui, program)]
    assert not any(t.startswith("Export Device") for t in unsaved), unsaved
    assert "Import Device…" in unsaved
    # real key: Esc closing the menu is what is tested
    wtools.key(ui, ch.main_title(program), "Esc")


def vjoy_texts(ui: Ui, program: Program) -> list[str]:
    return ch.card_texts(ui, program, "vJoy 1")


def write_vjoy_claim(program: Program, without_buttons: list[int]) -> None:
    """vJoy 1's module file with these buttons not claimed."""
    path = ph.modules(program) / "vJoy 1" / "module.json"
    doc = ch.doc(path)
    doc["claim"]["buttons"] = [
        b for b in doc["claim"]["buttons"] if b not in without_buttons
    ]
    path.write_text(json.dumps(doc), encoding="utf-8")


def answer_load_notice(program: Program) -> None:
    """The load says "Test Stick: 1 binding output not found." (an unclaimed
    output can't be sent, S78a; 01 S195) in a box over the main window: answer
    it, or the box takes the next click. Found by its words: a tooltip is a
    popup too."""
    main = ch.main_title(program)
    deadline = time.monotonic() + 3.0
    while time.monotonic() < deadline:
        if any(
            i.get("popup")
            and i.get("popupKind") == "message"
            and i.get("text") == "Test Stick: 1 binding output not found."
            for i in program.call("window.read", window=main, details=True)["items"]
        ):
            program.call("window.press", window=main, button="OK")
            return
        time.sleep(POLL_S)


def test_the_vjoy_card_counts_outputs_used_but_not_claimed(
    program: Program, ui: Ui, base: None
) -> None:
    # 03 S159: button 5 is sent but its module doesn't claim it. Fails on the old
    # program: the vJoy card shows no line and no Claim link.
    write_vjoy_claim(program, [5])
    ph.load_profile(program, [(1, "Default", "vjoy", 5)])
    ui.wait_for(ch.main_title(program), text="⚠ 1 output used but not claimed")
    texts = vjoy_texts(ui, program)
    assert "· Claim" in texts, texts


def test_the_vjoy_card_says_when_it_has_no_module_and_bindings_send_to_it(
    program: Program, ui: Ui, base: None
) -> None:
    # 03 S159: red "No output module, not sent" with Set up. Fails on the old program.
    (ph.modules(program) / "vJoy 1" / "module.json").unlink()
    ph.load_profile(program, [(1, "Default", "vjoy", 5)])
    ui.wait_for(ch.main_title(program), text="⚠ No output module, not sent")
    assert "· Set up" in vjoy_texts(ui, program)


def test_the_vjoy_card_with_no_module_and_nothing_sent_is_grey_no_module_yet(
    program: Program, ui: Ui, base: None
) -> None:
    # 03 S159: grey "No output module yet", no link. Fails on the old program.
    (ph.modules(program) / "vJoy 1" / "module.json").unlink()
    ph.load_profile(program, [(5, "Default", "logical", 9)])
    ui.wait_for(ch.main_title(program), text="No output module yet")
    texts = vjoy_texts(ui, program)
    assert not any(t.startswith("·") for t in texts), texts


def test_the_vjoy_cards_claim_link_claims_the_used_outputs(
    program: Program, ui: Ui, base: None
) -> None:
    # 03 S159: Claim on the card runs the Output View's claim step. Fails on the old
    # program: the link's signal had no handler, so nothing was written.
    write_vjoy_claim(program, [5])
    ph.load_profile(program, [(1, "Default", "vjoy", 5)])
    answer_load_notice(program)
    main = ch.main_title(program)
    ui.wait_for(main, text="⚠ 1 output used but not claimed")
    ui.act(main, "home.card.claim", row="vJoy 1")
    ui.wait_for(main, text="⚠ 1 output used but not claimed", gone=True)
    doc = ch.doc(ph.modules(program) / "vJoy 1" / "module.json")
    assert 5 in doc["claim"]["buttons"]
