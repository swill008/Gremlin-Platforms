# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""The central box laid out by the concept, and the chips' words, end to end (GATES-CENTRAL-E2E;
Spec: 16 S70, S75, S102, S368; the contract `review/gates/2026-12-25-gates-contract.md`,
sections 2.4, 2.5 and 2.8; the user's question 29 a and 47 a; the picture G1).

The program in test mode on a test copy, driven only through the declared ids
(`flowEditor.gate.joinCentral`, `flowEditor.box.resize`, `flowEditor.undo`) and
`window.read`'s `flowEditor` chart: each central box's `place`, `size {w, h, saved}`, `trunk
{left, right}` and its rows' `left`/`right` points, each box's and start's `chip`, and each
leader's `elbow_x`. The pixels (trunks drawn, handles) are `tst_flow_resize.qml` and
`tst_flow_chips.qml`; here are the numbers the layout gives. Nothing here imports the program's
code.

The fixtures are those of `test_flow_leaders.py` (the rig: Button 1) and `test_flow_gate_leaders.py`
(`_bind`: more buttons bound to vJoy), so the mode holds four paths. The numbers are the
contract's: points `POINT_GAP` (20) apart, height `head + 20 * n + 8` (`FOOT`), a claim box at the
mode box's right edge plus two `TRUNK_GAP` (40), the first point `head + 10` below the top.

Every test fails on a build before the gates pass: Make a Central Box gave a box as tall as its
paths are far apart, no `trunk`, no `chip`.
"""

from __future__ import annotations

from typing import Any

from parity_ui.harness import Ui

from .harness import Program
from .test_flow_gate_leaders import _bind  # noqa: F401
from .test_flow_gate_leaders import plain  # noqa: F401  (the fixture)
from .test_flow_grid import wait_undo
from .test_flow_leaders import (  # noqa: F401  (the fixtures of the leaders file)
    Rig,
    act,
    chart,
    editor_title,
    leaders,
    ok,
    program,
    rig,
    ui,
)

POINT_GAP = 20
FOOT = 8
TRUNK_GAP = 40
BUTTONS = (4, 5, 6)


def paths(program: Program, ui: Ui, rig: Rig) -> list[str]:
    """The starts of the mode's four paths: the rig's Button 1 and Buttons 4-6."""
    starts = [rig.start]
    for n in BUTTONS:
        start, _box = _bind(program, ui, n, 10 + n)
        starts.append(start)
    return starts


def joined(ui: Ui, starts: list[str], gate: str = "mode") -> None:
    ok(act(ui, "gate.joinCentral", start=starts[0], gate=gate))


def centrals(ui: Ui) -> list[dict[str, Any]]:
    return [dict(g) for g in chart(ui)["central"]]


def central_of(ui: Ui, kind: str = "mode") -> dict[str, Any]:
    found = [g for g in centrals(ui) if g["kind"] == kind]
    assert len(found) == 1, centrals(ui)
    return found[0]


def item_id(central: dict[str, Any]) -> str:
    ident = str(central["id"])
    return ident if ident.startswith("central/") else f"central/{ident}"


def head_of(central: dict[str, Any]) -> int:
    """The head's height: the first point is `head + POINT_GAP / 2` below the top."""
    first = min(central["rows"], key=lambda r: r["number"])
    return int(first["left"]["y"]) - int(central["place"]["y"]) - POINT_GAP // 2


# -- compact, trunks, even points (29 a) -------------------------------------------------------


def test_make_a_central_box_draws_trunks_and_even_points(
    ui: Ui, program: Program, rig: Rig
) -> None:
    """S70 (29 a, G1): the box is compact (its points `POINT_GAP` apart, one per path, its
    height `head + 20 * n + 8`, not the paths' spread), a trunk on its left (where the paths'
    lines gather on one line, left of the box); and with the Claim box beside it, each path's
    own leader leaves the last central box at its right trunk: `elbow_x` (contract 2.5; the lines
    into a central box are its rows' points, not leaders, so they carry no `elbow_x`)."""
    starts = paths(program, ui, rig)
    joined(ui, starts)
    box = central_of(ui)
    rows = sorted(box["rows"], key=lambda r: r["number"])
    assert len(rows) == len(starts), rows
    ys = [int(r["left"]["y"]) for r in rows]
    assert {b - a for a, b in zip(ys, ys[1:])} == {POINT_GAP}, ys
    assert box["size"]["h"] == head_of(box) + POINT_GAP * len(rows) + FOOT, box["size"]
    assert box["size"]["saved"] is False, box["size"]
    left = box["trunk"]["left"]
    assert left is not None and left < box["place"]["x"], box["trunk"]
    right = box["trunk"]["right"]
    assert right is None or right > box["place"]["x"] + box["size"]["w"], box["trunk"]
    joined(ui, starts, gate="claim")
    last = central_of(ui, "claim")
    trunk = last["trunk"]["right"]
    assert trunk is not None and trunk > last["place"]["x"] + last["size"]["w"], last["trunk"]
    gathered = [x for x in leaders(ui).values() if x.get("elbow_x") == trunk]
    assert len(gathered) >= len(rows), (trunk, [x.get("elbow_x") for x in leaders(ui).values()])


def test_a_saved_height_spreads_the_points_evenly(ui: Ui, program: Program, rig: Rig) -> None:
    """2.4 (29 a): a height the person gave spreads the points evenly,
    `y_i = top + head + (h - head - FOOT) * (2i + 1) / (2n)` (a rounding apart)."""
    starts = paths(program, ui, rig)
    joined(ui, starts)
    box = central_of(ui)
    head, n = head_of(box), len(box["rows"])
    place = box["place"]
    height = 400
    ok(act(ui, "box.resize", id=item_id(box), x=place["x"], y=place["y"], h=height))
    after = central_of(ui)
    assert after["size"]["h"] == height and after["size"]["saved"] is True, after["size"]
    top = int(after["place"]["y"])
    for i, r in enumerate(sorted(after["rows"], key=lambda r: r["number"])):
        want = top + head + (height - head - FOOT) * (2 * i + 1) / (2 * n)
        assert abs(int(r["left"]["y"]) - want) <= 1, (i, r["left"], want)


# -- side by side, nothing in the way -----------------------------------------------------------


def test_a_claim_box_stands_beside_the_mode_box(ui: Ui, program: Program, rig: Rig) -> None:
    """S70 (29 a): a Claim box of the same paths stands at the Mode box's right edge plus two
    trunk gaps, level with its top (straight parallel lines, no trunk between)."""
    starts = paths(program, ui, rig)
    joined(ui, starts)
    joined(ui, starts, gate="claim")
    mode, claim = central_of(ui, "mode"), central_of(ui, "claim")
    right_edge = int(mode["place"]["x"]) + int(mode["size"]["w"])
    assert int(claim["place"]["x"]) >= right_edge + 2 * TRUNK_GAP, (mode["place"], claim["place"])
    assert int(claim["place"]["y"]) == int(mode["place"]["y"]), (mode["place"], claim["place"])


def test_no_box_stands_in_the_central_boxes_region(ui: Ui, program: Program, rig: Rig) -> None:
    """S70 (29 a): everything the central box would cover moves right: no action box's
    rectangle meets the region from the left trunk to the box's right edge, top to bottom."""
    starts = paths(program, ui, rig)
    joined(ui, starts)
    box = central_of(ui)
    x0 = int(box["trunk"]["left"])
    x1 = int(box["place"]["x"]) + int(box["size"]["w"])
    y0, y1 = int(box["place"]["y"]), int(box["place"]["y"]) + int(box["size"]["h"])
    for b in chart(ui)["boxes"]:
        bx, by = int(b["place"]["x"]), int(b["place"]["y"])
        bw, bh = int(b["size"]["w"]), int(b["size"]["h"])
        inside = bx < x1 and bx + bw > x0 and by < y1 and by + bh > y0
        assert not inside, f"box {b['id']} stands in the central box's region: {b['place']}"


def test_make_a_central_box_is_one_undo_step(ui: Ui, program: Program, rig: Rig) -> None:
    """S70: joining and moving everything clear is one step "Make a Central Box"; its Undo
    splits the box back and puts every box where it was."""
    starts = paths(program, ui, rig)
    before = {str(b["id"]): dict(b["place"]) for b in chart(ui)["boxes"]}
    joined(ui, starts)
    wait_undo(program, editor_title(ui), "Undo Make a Central Box")
    ok(act(ui, "undo"))
    assert centrals(ui) == [], "Undo left the central box"
    after = {str(b["id"]): dict(b["place"]) for b in chart(ui)["boxes"]}
    assert after == before, "Undo did not put every box back"


# -- the chips say the full name (47 a) ---------------------------------------------------------


def test_a_box_and_a_start_have_chip_text_with_the_full_name(
    ui: Ui, program: Program, rig: Rig, plain: Any  # noqa: ARG001
) -> None:
    """S102, S368 (47 a): a start's `chip` is the control's full name as its row shows it
    ("Button 4"), a box's its short kind and key detail ("Map · vJoy 1 B7"); never cut."""
    c = chart(ui)
    entries = c["bindings"] if "bindings" in c else [b for m in c["lanes"] for b in m["bindings"]]
    start = next(b for b in entries if b["start"] == plain.start)
    assert start["chip"] == "Button 4", start["chip"]
    box = next(b for b in c["boxes"] if b["id"] == plain.box)
    assert box["chip"] == "Map · vJoy 1 B7", box["chip"]
    assert "…" not in start["chip"] and "…" not in box["chip"]
