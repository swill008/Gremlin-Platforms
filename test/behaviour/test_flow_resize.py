# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""Resizing boxes in the Binding Flow Editor, end to end (GATES-RESIZE-E2E; Spec: 16 S57, S61,
S77, S93, S96, S97, S99-S101, S324, S364, S372-S374; the contract
`review/gates/2026-12-25-gates-contract.md`, sections 2.2, 2.3, 2.5 and 2.6; the user's
questions 31 a and 33 a).

The program in test mode on a test copy, driven only through the declared ids
`flowEditor.box.resize {id, x, y, w?, h?}`, `flowEditor.box.resetSize {ids?}` and
`flowEditor.size.resetAll`, `window.read`'s `flowEditor` chart (each box's, start's and central
box's `size {w, h, saved}`, a binding's `gate_sizes`), `menu.read`, `profile.get {part: "xml"}`,
`history.list` and `profile.diff`. The drag of a handle (pixels, Esc) is the QML test
`tst_flow_resize.qml`; here is what the one call at its release does. Nothing here imports the
program's code.

The fixtures are those of `test_flow_leaders.py` (the rig: Button 1 with a Tempo A and two Map to
vJoy boxes B and C) and `test_flow_gate_leaders.py` (`plain`: Button 4).

Every test fails on a build before the gates pass: `flowEditor.box.resize` is declared by no
window and the chart has no `size`.
"""

from __future__ import annotations

import json
import time
from typing import Any

from parity_ui.harness import Ui, need

from .harness import STICK_ID, Program
from .test_flow_gate_leaders import (  # noqa: F401  (the fixtures of the gate leaders file)
    Plain,
    _bind,
    plain,
)
from .test_flow_grid import menu_rows, row, wait_undo
from .test_flow_leaders import (  # noqa: F401  (the fixtures of the leaders file)
    Answer,
    Rig,
    act,
    chart,
    editor_title,
    history_count,
    ok,
    program,
    rig,
    ui,
    xml_root,
)

NORMAL_ONE = "That box already has its normal size."
NORMAL_ALL = "Every box already has its normal size."
MIN_W, MIN_H = 40, 24


def says(answer: Answer, sentence: str) -> None:
    """The call was refused (or declined) in these words."""
    assert answer.get("ran") is False and sentence in json.dumps(answer), answer


def item(ui: Ui, box: str) -> dict[str, Any]:
    found = [b for b in chart(ui)["boxes"] if b["id"] == box]
    assert found, f"no box {box}"
    return dict(found[0])


def drawn(ui: Ui, box: str) -> tuple[int, int]:
    place = item(ui, box)["place"]
    return int(place["x"]), int(place["y"])


def resize(ui: Ui, box: str, **sides: int) -> Answer:
    x, y = drawn(ui, box)
    return act(ui, "box.resize", id=box, x=x, y=y, **sides)


def saved(ui: Ui, box: str) -> bool:
    return bool(item(ui, box)["size"]["saved"])


def binding_entry(ui: Ui, start: str) -> dict[str, Any]:
    c = chart(ui)
    entries = c["bindings"] if "bindings" in c else [b for m in c["lanes"] for b in m["bindings"]]
    return dict(next(b for b in entries if b["start"] == start))


def arrange_rows(program: Program, ui: Ui) -> list[dict[str, Any]]:
    return menu_rows(program, editor_title(ui), "flowMenuArrange")


# -- the call and its Undo step (S372, S77) ------------------------------------------------------


def test_a_resize_is_one_undo_step_named_for_the_box(
    ui: Ui, program: Program, rig: Rig
) -> None:
    """S372 (31 a): one `box.resize` is one layout step named for the box ("Resize Map to
    vJoy"); the chart then says the size and that the person gave it; one Undo takes it away."""
    assert saved(ui, rig.b) is False
    ok(resize(ui, rig.b, w=240, h=80))
    got = item(ui, rig.b)["size"]
    assert got == {"w": 240, "h": 80, "saved": True}, got
    wait_undo(program, editor_title(ui), "Undo Resize Map to vJoy")
    ok(act(ui, "undo"))
    assert saved(ui, rig.b) is False, "one Undo did not take the whole resize back"


def test_a_resize_saves_its_place_and_only_the_sides_given(
    ui: Ui, program: Program, rig: Rig
) -> None:
    """S96, 2.2 (31 a): a width alone is saved as `w` on the box's `<place>` (the place is
    saved in the same step) and the height stays automatic: no `h`; the box keeps wrapping."""
    ok(resize(ui, rig.b, w=300))
    need(program, "profile.save")
    sized = [p for p in xml_root(program).iter("place") if p.get("w") == "300"]
    assert len(sized) == 1, [p.attrib for p in xml_root(program).iter("place")]
    assert sized[0].get("h") is None and sized[0].get("x") is not None, sized[0].attrib
    assert item(ui, rig.b)["size"]["saved"] is True


def test_a_side_is_clamped_to_the_minimum(ui: Ui, rig: Rig) -> None:
    """S372, 2.3: a side below Rust's floor (40 by 24) is clamped to it."""
    ok(resize(ui, rig.b, w=5, h=5))
    got = item(ui, rig.b)["size"]
    assert (got["w"], got["h"]) == (MIN_W, MIN_H), got


def test_a_gate_and_a_central_box_resize_too(ui: Ui, program: Program, rig: Rig, plain: Plain) -> None:  # noqa: ARG001
    """S72, S324 (31 a): a gate (`<start>/mode`) is sized and its `gate_sizes` say so, which
    unfolds the zoomed-out chip; a central box (`central/<id>`) is sized and its chart `size`
    says so."""
    at = binding_entry(ui, plain.start)["gate_places"]["mode"]
    ok(act(ui, "box.resize", id=plain.mode_gate, x=at["x"], y=at["y"], w=220))
    entry = binding_entry(ui, plain.start)
    assert entry["gate_sizes"]["mode"]["saved"] is True, entry["gate_sizes"]
    assert entry["gate_sizes"]["mode"]["w"] == 220, entry["gate_sizes"]
    assert entry["gates_fold"] is False, "a sized gate stays its own chip"

    other, _ = _bind(program, ui, 5, 8)
    ok(act(ui, "gate.joinCentral", start=other, gate="mode"))
    boxes = chart(ui)["central"]
    assert boxes, "Make a Central Box made none"
    central = str(boxes[0]["id"])
    central = central if central.startswith("central/") else f"central/{central}"
    place = boxes[0]["place"]
    ok(act(ui, "box.resize", id=central, x=place["x"], y=place["y"], w=300, h=360))
    got = chart(ui)["central"][0]["size"]
    assert got == {"w": 300, "h": 360, "saved": True}, got


# -- layout, not wiring (S97, S93) --------------------------------------------------------------


def test_a_size_is_no_history_entry_and_no_diff(
    ui: Ui, program: Program, rig: Rig, tmp_path: Any
) -> None:
    """S97: a size is layout like a place: saving makes no History entry and `profile.diff`
    against the file saved before names no difference."""
    before_file = tmp_path / "before.xml"
    need(program, "profile.save")
    before_file.write_bytes(rig.path.read_bytes())
    entries = history_count(program)
    ok(resize(ui, rig.b, w=260, h=90))
    need(program, "profile.save")
    assert rig.path.read_bytes() != before_file.read_bytes(), "the size is in the file"
    assert need(program, "profile.diff", a=str(before_file), b="open")["differences"] == []
    assert history_count(program) == entries, "a size wrote History"


def test_resizing_works_while_the_profile_runs(ui: Ui, program: Program, rig: Rig) -> None:
    """S93: a resize and its Undo work while the profile is running (layout, like a move)."""
    need(program, "run.start")
    try:
        ok(resize(ui, rig.b, w=250))
        assert saved(ui, rig.b) is True
        ok(act(ui, "undo"))
        assert saved(ui, rig.b) is False
    finally:
        need(program, "run.stop")


def test_a_size_comes_back_when_the_profile_is_loaded(
    ui: Ui, program: Program, rig: Rig
) -> None:
    """S96: the size is saved with the place and is still the box's after a save and a load."""
    ok(resize(ui, rig.b, w=270, h=75))
    need(program, "profile.save")
    ui.close(editor_title(ui))
    need(program, "profile.load", path=str(rig.path))
    mode = str(need(program, "state")["mode"])
    ui.call(
        "window.open",
        id="tools.bindingFlowEditor",
        args={"device": STICK_ID, "control": "button 1", "mode": mode},
    )
    ui.act(editor_title(ui), "flowEditor.show.everything")
    assert item(ui, rig.b)["size"] == {"w": 270, "h": 75, "saved": True}


# -- Tidy keeps sizes (S99-S101, 33 a) ---------------------------------------------------------


def test_tidy_keeps_every_size(ui: Ui, rig: Rig) -> None:
    """S100 (33 a): Tidy Everything and Tidy Selection keep each size the person gave (the box
    is laid out by its drawn size, so its place may change)."""
    ok(resize(ui, rig.b, w=260, h=90))
    ok(resize(ui, rig.c, w=210))
    ok(act(ui, "tidy.everything"))
    assert item(ui, rig.b)["size"] == {"w": 260, "h": 90, "saved": True}
    assert item(ui, rig.c)["size"]["w"] == 210 and saved(ui, rig.c)
    ok(act(ui, "select.box", box=rig.b))
    ok(act(ui, "tidy.selection"))
    assert item(ui, rig.b)["size"] == {"w": 260, "h": 90, "saved": True}


# -- Reset Size and Reset All Sizes (S373, S374) -------------------------------------------------


def test_reset_size_puts_one_box_back_and_says_so_when_it_has_its_normal_size(
    ui: Ui, program: Program, rig: Rig
) -> None:
    """S373 (31 a): `box.resetSize` on a sized box puts both sides back to automatic and keeps
    its place, one step "Reset Size"; on a box that has its normal size it says "That box already
    has its normal size."; with no ids it acts on the selection ("Reset 2 Sizes")."""
    ok(resize(ui, rig.b, w=240, h=80))
    place = drawn(ui, rig.b)
    ok(act(ui, "box.resetSize", ids=rig.b))
    assert saved(ui, rig.b) is False and drawn(ui, rig.b) == place
    wait_undo(program, editor_title(ui), "Undo Reset Size")
    says(act(ui, "box.resetSize", ids=rig.b), NORMAL_ONE)
    ok(resize(ui, rig.b, w=240))
    ok(resize(ui, rig.c, h=70))
    ok(act(ui, "select.box", box=rig.b))
    ok(act(ui, "select.box", box=rig.c, add=True))
    ok(act(ui, "box.resetSize"))
    assert saved(ui, rig.b) is False and saved(ui, rig.c) is False
    wait_undo(program, editor_title(ui), "Undo Reset 2 Sizes")


def test_reset_all_sizes_clears_every_size(ui: Ui, program: Program, rig: Rig) -> None:
    """S374 (33 a): Arrange › Reset All Sizes comes after Tidy Selection (the next batch put Reset
    Layout and Layout between them, 62 a, 63 a: the divider, Reset Layout, Layout, then this row),
    greyed while no item has a size; the call puts every item back in one step "Reset All Sizes" and, called
    again, says "Every box already has its normal size."."""
    rows = [r["text"] for r in arrange_rows(program, ui)]
    assert rows.index("Tidy Selection") < rows.index("Layout") < rows.index("Reset All Sizes"), rows
    assert rows[rows.index("Layout") + 1] == "Reset All Sizes", rows
    assert row(arrange_rows(program, ui), "Reset All Sizes")["enabled"] is False
    ok(resize(ui, rig.b, w=240))
    ok(resize(ui, rig.c, h=70))
    assert row(arrange_rows(program, ui), "Reset All Sizes")["enabled"] is True
    ok(act(ui, "size.resetAll"))
    assert saved(ui, rig.b) is False and saved(ui, rig.c) is False
    wait_undo(program, editor_title(ui), "Undo Reset All Sizes")
    deadline = time.monotonic() + 5
    while row(arrange_rows(program, ui), "Reset All Sizes")["enabled"] is not False:
        assert time.monotonic() < deadline, "Reset All Sizes stays enabled with no size"
        time.sleep(0.2)
    says(act(ui, "size.resetAll"), NORMAL_ALL)


def test_the_three_size_ids_are_declared(ui: Ui, rig: Rig) -> None:  # noqa: ARG001
    """S61, S367, 13 S161: the editor's action list has the three ids with the arguments of
    2.6 (`box.resize`: id, x, y, w?, h?, and invert? for Alt held during a drag, D-16-LG8-AUTO-ADJUST
    59 a; `box.resetSize`: ids?; `size.resetAll`: none)."""
    declared = {a["id"]: a for a in ui.actions(editor_title(ui))}
    names = {
        "flowEditor.box.resize": ["id", "x", "y", "w", "h", "invert"],
        "flowEditor.box.resetSize": ["ids"],
        "flowEditor.size.resetAll": [],
    }
    for ident, want in names.items():
        assert ident in declared, f"{ident} is not declared"
        got = [a["name"] for a in declared[ident].get("args", [])]
        assert got == want, (ident, got)
