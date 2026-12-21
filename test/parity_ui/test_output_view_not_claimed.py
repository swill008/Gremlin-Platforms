# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""03 S115, S116, S158 (D-03-OUTPUT-NOT-CLAIMED) and S160 (D-03-OUTPUT-BUTTON-STYLE)
through the program's own window calls: the vJoy Output View shows the greyed "Bound
but not claimed, so not sent (n)" section with one Claim button when a binding sends
to an output the output module doesn't claim, and its Appearance has no Button style
choice (every view uses Tile).

The way into the Output View is the vJoy 1 Home card's own "Output View" link, as a
person opens it (a single click on the card only picks it, 03 S79).
"""

from __future__ import annotations

import json
import time
from collections.abc import Iterator

import pytest
from behaviour.harness import Program  # pyright: ignore[reportMissingImports]

from . import card_helpers as ch
from . import pack_helpers as ph
from . import window_tools as wt
from .harness import POLL_S, Ui, named

SECTION = "notClaimedSection"
TITLE = "notClaimedTitle"
CLAIM = "claimNotClaimed"


@pytest.fixture
def base(program: Program, ui: Ui) -> Iterator[None]:
    before = set(ph.folders(program))
    ph.restore_seed(program, before)
    yield
    ui.close_all()
    ph.restore_seed(program, before)


def open_output_view(ui: Ui, program: Program) -> str:
    main = ch.main_title(program)
    # An Output View left open by the test before replaces Home: go back to it.
    if ui.find(main, "outputAppearanceButton"):
        ui.call("command.run", id="view.home")
        ui.wait_for(main, item="statusCard")
    ch.wait_card(ui, program, "vJoy 1")
    ui.act(main, "home.card.outputView", row="vJoy 1")
    ui.wait_for(main, item=SECTION)
    return main


def unclaim_button_five(program: Program, ui: Ui) -> None:
    """vJoy 1's module claims no button, then a binding sends to button 5."""
    path = ph.modules(program) / "vJoy 1" / "module.json"
    doc = json.loads(path.read_text(encoding="utf-8"))
    doc["claim"] = {"buttons": [], "axes": [], "hats": []}
    path.write_text(json.dumps(doc, indent=2), encoding="utf-8")
    ph.load_profile(program, [(1, "Default", "vjoy", 5)])
    # The load says "Test Stick: 1 binding output not found." (an unclaimed output can't
    # be sent, 03 S78a; 01 S195) in a box over the main window: answer it, or the box
    # takes the next click. Found by its words: the Claim button's tooltip is a popup
    # too.
    main = ch.main_title(program)
    deadline = time.monotonic() + 3.0
    while time.monotonic() < deadline:
        if any(
            i.get("popup")
            and i.get("popupKind") == "message"
            and i.get("text") == "Test Stick: 1 binding output not found."
            for i in program.call("window.read", window=main, details=True)["items"]
        ):
            ui.act(main, "message.ok")
            break
        time.sleep(POLL_S)


def test_the_not_claimed_section_names_the_count_and_has_one_claim_button(
    program: Program, ui: Ui, base: None
) -> None:
    # Fails on the old code: the Output View had no such section, so the item never
    # appears.
    unclaim_button_five(program, ui)
    main = open_output_view(ui, program)
    rows = wt.rows(ui, main)
    title = named(rows, TITLE)
    assert title is not None
    assert "Bound but not claimed, so not sent (1)" in str(title["text"])
    assert named(rows, CLAIM) is not None


def test_claim_makes_the_section_go_away(program: Program, ui: Ui, base: None) -> None:
    # Fails on the old code: no Claim button to press.
    unclaim_button_five(program, ui)
    main = open_output_view(ui, program)
    ui.act(main, "outputView.claim")
    ui.wait_for(main, item=SECTION, gone=True)
    doc = json.loads(
        (ph.modules(program) / "vJoy 1" / "module.json").read_text(encoding="utf-8")
    )
    assert 5 in doc["claim"]["buttons"]


def test_the_appearance_has_no_button_style_choice(
    program: Program, ui: Ui, base: None
) -> None:
    # Fails on the old code: the Buttons fold had the Tile / LED + number / Compact
    # choice.
    unclaim_button_five(program, ui)
    main = open_output_view(ui, program)
    # The panel may be closed (the choice is remembered per device): open it, and see it
    # open, so the absence below is read from the open Appearance panel, not a closed
    # one.
    if not ui.find(main, "Output View \u2014 Appearance"):
        ui.act(main, "main.outputAppearance.toggle")
    ui.wait_for(main, text="Output View \u2014 Appearance")
    texts = [str(i.get("text", "")) for i in wt.rows(ui, main)]
    for word in ("LED + number", "Compact"):
        assert word not in texts


def test_claim_works_while_the_profile_runs(
    program: Program, ui: Ui, base: None
) -> None:
    # 03 S158 (user 2026-12-20: "Claim should work during a Run"). Fails on the old
    # code: the Claim button was disabled while the profile ran, so the click did
    # nothing and the section stayed.
    unclaim_button_five(program, ui)
    main = open_output_view(ui, program)
    program.call("run.start")
    try:
        ui.act(main, "outputView.claim")
        ui.wait_for(main, item=SECTION, gone=True)
    finally:
        program.call("run.stop")
    doc = json.loads(
        (ph.modules(program) / "vJoy 1" / "module.json").read_text(encoding="utf-8")
    )
    assert 5 in doc["claim"]["buttons"]


def test_the_section_sits_under_the_claimed_buttons_with_a_red_title(
    program: Program, ui: Ui, base: None
) -> None:
    """03 S158 (D-03-NOT-CLAIMED-LOOK, picture 11): right under the claimed buttons,
    the title in the warning red."""
    # Fails on the old code: the section was a grey box docked at the pane's bottom,
    # far below the four claimed buttons, with a muted grey title.
    path = ph.modules(program) / "vJoy 1" / "module.json"
    doc = json.loads(path.read_text(encoding="utf-8"))
    doc["claim"] = {"buttons": [1, 2, 3, 4], "axes": [], "hats": []}
    path.write_text(json.dumps(doc, indent=2), encoding="utf-8")
    # The binding sends to button 5, which isn't claimed.
    ph.load_profile(program, [(1, "Default", "vjoy", 5)])
    main = ch.main_title(program)
    deadline = time.monotonic() + 3.0
    while time.monotonic() < deadline:
        if any(
            i.get("popup") and i.get("popupKind") == "message"
            for i in program.call("window.read", window=main, details=True)["items"]
        ):
            ui.act(main, "message.ok")
            break
        time.sleep(POLL_S)
    main = open_output_view(ui, program)
    rows = wt.rows(ui, main)
    grid = named(rows, "claimedButtons")
    section = named(rows, SECTION)
    title = named(rows, TITLE)
    assert grid is not None and section is not None and title is not None
    grid_bottom = grid["y"] + grid["height"]
    assert grid["height"] > 0
    assert grid_bottom <= section["y"] <= grid_bottom + 40, (grid, section)
    assert str(title["color"]).lower() in {"#f87171", "#991b1b"}, title["color"]
