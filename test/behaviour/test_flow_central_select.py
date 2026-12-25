# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""A central box is selectable like any box, end to end (CSEL-E2E; Spec: 16 S72
as changed by question 37 a; the design review/central-select-design.md).

The user, 2026-12-24 ~17:07: "approved as recommended" (question 37 a): a central
box is "selectable like any box. A click selects it, it joins area select and
Align, Delete splits it back into gates (as Split into Gates does), and 16 S72
changes." The item id is `central/<joined id>` (`<central-box id>`, a uuid in a
real file, "j-mode" and "j-claim" here).

The program in test mode on a test copy, driven only through the control API.
The profile: the Test Stick's Buttons 1-4 bound in Default, and a file that joins
Default's Mode gate (`j-mode`) and the stick's Claim gate (`j-claim`) into central
boxes (`<flow-layout>`, as test_flow_central_gates.py). Nothing here imports the
program's code.

Reads: ONE seam, `chart(ui, title)`, the chart JSON in `window.read`'s
`flowEditor` key (NOT YET BUILT, box/flowread; the same seam as the other e2e
files). The central entries are `chart["central"][]` with `id`, `place {x, y}`,
`size {w, h}` (nobands-json.md; the lane's entries already carry `id`).

Needs:
- NOT YET BUILT (37 a, on top of the no-bands core): the item `central/<joined
  id>` accepted by `flowEditor.select.box {box}` and `flowEditor.box.move {box}`
  (design rows 6, 7, 10), taken by `flowEditor.select.area` and
  `flowEditor.select.all` (row 6), lined up by `flowEditor.align` (row 7), and
  split by `flowEditor.delete` in one Undo step (row 8).
- NOT YET BUILT (37 a, design row 11): the central box's `selected` in
  `window.read` details (FlowCentralGate `property bool selected`; a box's is
  there already, 13 S42). The selection is read by the one seam
  `selected(ui, title)` (the objectNames of the rows with `selected` true);
  `picked()` maps it to item ids.
- NOT YET BUILT (box/flowread): the `flowEditor` key of `window.read`.
- NOT YET MERGED: `flowEditor.central.split {central}` (declared at pf9/t9
  qml/flow_actions.js:309, arg `central`: the central box's id; used by test 6;
  not on 2d460a1f1).
- Not here, the QML test's (a click and a drag cannot be sent through the control
  API): the press that runs `select.box`, the accent outline of a selected central
  box, a Pause box that takes no press.

Every test fails on a build without 37 a: `select.box {box: "central/j-mode"}`
answers `not_found` (no such box), so `ran` is not true and the selection never
holds the id.
"""

from __future__ import annotations

import time
from collections.abc import Iterator
from pathlib import Path
from typing import Any

import pytest
from parity_ui.harness import POLL_S, WAIT_S, Ui, exit_program, need

from .harness import STICK_ID, AnotherCopyOpen, Program

EDITOR = "Binding Flow Editor"
MODE_BOX = "central/j-mode"  # NOT YET BUILT: an item id (37 a)
CLAIM_BOX = "central/j-claim"  # NOT YET BUILT: an item id (37 a)
SPLIT = "flowEditor.central.split"  # NOT YET MERGED: pf9/t9 flow_actions.js:309

BASE = """<?xml version="1.0" ?>
<profile version="17">
    <inputs/>
    <settings>
        <startup-mode>Default</startup-mode>
        <macro-default-delay>0.05</macro-default-delay>
    </settings>
    <library/>
    <modes>
        <mode>Default</mode>
    </modes>
    <scripts/>
    <devices/>
    <flow-layout>
        <central-box id="j-mode" mode="Default" gate="mode"/>
        <central-box id="j-claim" mode="Default" gate="claim" device="STICK"/>
    </flow-layout>
</profile>
""".replace("STICK", STICK_ID)

BUTTONS = [1, 2, 3, 4]

Rect = tuple[int, int, int, int]  # world x, y, width, height


# -- fixtures -----------------------------------------------------------------


@pytest.fixture(scope="module")
def program(tmp_path_factory: pytest.TempPathFactory) -> Iterator[Program]:
    started = Program(tmp_path_factory.mktemp("central-select-home"))
    try:
        try:
            started.start()
        except AnotherCopyOpen as e:
            pytest.skip(str(e))
        yield started
    finally:
        if started.client is not None:
            exit_program(started)
        started.stop()


@pytest.fixture
def ui(program: Program) -> Iterator[Ui]:
    view = Ui(program)
    yield view
    try:
        need(program, "run.stop")
    finally:
        view.close_all()


class Rig:
    """The loaded profile: the start ids of the stick's paths 1-4."""

    def __init__(self, path: Path, starts: list[str]) -> None:
        self.path = path
        self.starts = starts


@pytest.fixture
def rig(program: Program, tmp_path: Path) -> Iterator[Rig]:
    path = tmp_path / "Central Select.xml"
    path.write_text(BASE, encoding="utf-8")
    need(program, "run.stop")
    if need(program, "state").get("unsaved"):
        need(program, "profile.save")
    need(program, "profile.load", path=str(path))
    starts = [_add(program, n) for n in BUTTONS]
    need(program, "modes.switch", mode="Default", wait=True)
    need(program, "profile.save")
    yield Rig(path, starts)


def _add(program: Program, number: int) -> str:
    need(
        program,
        "bindings.add",
        device=STICK_ID,
        input={"type": "button", "id": number},
        mode="Default",
        action={
            "type": "map-to-vjoy",
            "settings": {"vjoy-device-id": 1, "vjoy-input-id": number},
        },
    )
    rows = need(
        program,
        "bindings.list",
        device=STICK_ID,
        input={"type": "button", "id": number},
    )["bindings"]
    assert len(rows) == 1, rows
    return str(rows[0]["id"])


# -- small helpers ------------------------------------------------------------


def open_editor(ui: Ui) -> str:
    """The editor on the stick's Button 1, then Show Everything (a central box is
    drawn only while two or more of its paths are drawn, 16 S70); its title."""
    ui.call(
        "window.open",
        id="tools.bindingFlowEditor",
        args={"device": STICK_ID, "control": "button 1", "mode": "Default"},
    )
    deadline = time.monotonic() + WAIT_S
    while True:
        found = [t for t in ui.shown_titles() if EDITOR in t]
        if found:
            title = found[0]
            break
        assert time.monotonic() < deadline, f"no shown window titled '{EDITOR}'"
        time.sleep(POLL_S)
    ui.act(title, "flowEditor.show.everything")
    return title


def chart(ui: Ui, title: str) -> dict[str, Any]:
    """The editor's chart JSON: `window.read` answers a `flowEditor` key. NOT YET
    BUILT (box/flowread, question 35 a); the same seam as the other e2e files."""
    answer = ui.call("window.read", window=title)
    assert "flowEditor" in answer, f"no flowEditor chart in the read: {list(answer)}"
    return dict(answer["flowEditor"])


def central_rects(ui: Ui, title: str) -> dict[str, Rect]:
    """Every drawn central box by its joined id, `central[]` with `place` and
    `size` (nobands-json.md). The id may come with or without the `central/`."""
    out: dict[str, Rect] = {}
    for g in chart(ui, title).get("central", []):
        key = str(g["id"]).removeprefix("central/")
        out[key] = (g["place"]["x"], g["place"]["y"], g["size"]["w"], g["size"]["h"])
    return out


def action_boxes(ui: Ui, title: str) -> list[str]:
    """The ids of the drawn action boxes (`boxes[].id`), in drawn order."""
    return [str(b["id"]) for b in chart(ui, title).get("boxes", [])]


def box_place(ui: Ui, title: str, box: str) -> tuple[int, int]:
    """An action box's drawn place, from `boxes[]`."""
    for b in chart(ui, title).get("boxes", []):
        if str(b["id"]) == box:
            return int(b["place"]["x"]), int(b["place"]["y"])
    raise AssertionError(f"no box {box} in the chart")


def selected(ui: Ui, title: str) -> set[str]:
    """The objectNames of the selected items: `window.read` with details gives
    each row `selected` (13 S42). A box is `flowBox:<id>`; a central box is
    `flowCentralGate:<n>:<kind>:<device>`, whose `selected` is NOT YET BUILT
    (37 a, design row 11: FlowCentralGate gets `property bool selected`).
    The one seam of this file for the selection."""
    items = ui.call("window.read", window=title, details=True)["items"]
    return {str(i.get("name", "")) for i in items if i.get("selected") is True}


def picked(ui: Ui, title: str) -> set[str]:
    """`selected()` as item ids: `flowBox:<id>` is `<id>`; the Mode and the Claim
    central box (one each in this fixture) are `central/j-mode` and
    `central/j-claim`."""
    out: set[str] = set()
    for name in selected(ui, title):
        if name.startswith("flowCentralGate:"):
            out.add(MODE_BOX if ":mode:" in name else CLAIM_BOX)
        elif name.startswith("flowBox:"):
            out.add(name.removeprefix("flowBox:"))
    return out


def gates_of(ui: Ui, title: str) -> dict[str, list[str]]:
    """Each path's own gates (`bindings[].gate_places` keys: mode, claim, pause),
    by start."""
    return {
        str(b["start"]): sorted((b.get("gate_places") or {}).keys())
        for b in chart(ui, title)["bindings"]
    }


def run(ui: Ui, title: str, action: str, **args: Any) -> dict[str, Any]:  # noqa: ANN401
    """One declared action; the act ran (not refused, not an error object)."""
    answer = ui.act(title, f"flowEditor.{action}", **args)
    assert isinstance(answer, dict), answer
    assert answer.get("ran") is True, (action, args, answer)
    assert "error" not in answer and "code" not in answer, (action, args, answer)
    return answer


def wait_for(what: str, ok: Any) -> None:  # noqa: ANN401
    """Waits (bounded) until `ok()` is true."""
    deadline = time.monotonic() + WAIT_S
    while not ok():
        assert time.monotonic() < deadline, what
        time.sleep(POLL_S)


def mode_box_drawn(ui: Ui, title: str) -> Rect:
    rects = central_rects(ui, title)
    assert "j-mode" in rects, f"no Mode central box among {list(rects)}"
    return rects["j-mode"]


# -- the tests ----------------------------------------------------------------


def test_a_click_selects_the_central_box(ui: Ui, rig: Rig) -> None:
    """16 S72 (37 a: "a click selects it"): `select.box` on `central/j-mode`
    selects that box alone, and with `add` it joins a path's box (Ctrl+click).
    Fails on a build without 37 a: `select.box` answers not_found for the id
    (`box_named` knows no `central/` item), so `run` fails on `ran`."""
    title = open_editor(ui)
    mode_box_drawn(ui, title)
    run(ui, title, "select.none")
    run(ui, title, "select.box", box=MODE_BOX)
    assert picked(ui, title) == {MODE_BOX}
    box = action_boxes(ui, title)[1]
    run(ui, title, "select.box", box=box, add=True)
    assert picked(ui, title) == {MODE_BOX, box}
    # Another box, without add, takes the selection from it (as for any box).
    run(ui, title, "select.box", box=CLAIM_BOX)
    assert picked(ui, title) == {CLAIM_BOX}


def test_area_select_takes_the_central_box(ui: Ui, rig: Rig) -> None:
    """16 S72 (37 a: "it joins area select"): an area over the Mode box's rectangle
    selects it. The rectangle is read from `central[]` and widened by 2 so it
    surrounds the box. Fails on a build without 37 a: the box is no item, so the
    selection after `select.area` holds no `central/j-mode`."""
    title = open_editor(ui)
    x, y, w, h = mode_box_drawn(ui, title)
    run(ui, title, "select.none")
    run(ui, title, "select.area", x=x - 2, y=y - 2, width=w + 4, height=h + 4)
    assert MODE_BOX in picked(ui, title)
    # An area away from it leaves it out (the area reads the real rectangle).
    run(ui, title, "select.none")
    run(ui, title, "select.area", x=x + w + 4000, y=y, width=10, height=10)
    assert MODE_BOX not in picked(ui, title)


def test_select_all_holds_both_central_boxes(ui: Ui, rig: Rig) -> None:
    """16 S72 (37 a: "a band or Select All takes it"): Select All holds the Mode and
    the Claim box and every path's box. Fails on a build without 37 a: the
    selection holds only the boxes, no `central/` id."""
    title = open_editor(ui)
    rects = central_rects(ui, title)
    assert {"j-mode", "j-claim"} <= set(rects), list(rects)
    run(ui, title, "select.none")
    run(ui, title, "select.all")
    held = picked(ui, title)
    assert MODE_BOX in held and CLAIM_BOX in held, held
    for box in action_boxes(ui, title):
        assert box in held, (box, held)


def test_align_lines_the_central_box_up_with_a_box(ui: Ui, rig: Rig) -> None:
    """16 S72 (37 a: "it joins ... Align"): with the Mode box and a path's action box
    selected `align left` gives both the same left, and one Undo puts both back.
    Fails on a build without 37 a: the central box cannot be selected, so
    `select.box` is refused (`run` fails), and no align would move it."""
    title = open_editor(ui)
    mx, my, _, _ = mode_box_drawn(ui, title)
    # A box whose left differs from the Mode box's, so Align left is a real change.
    others = [b for b in action_boxes(ui, title) if box_place(ui, title, b)[0] != mx]
    assert others, "every action box has the Mode box's left: Align changes nothing"
    start = others[0]
    bx, by = box_place(ui, title, start)
    run(ui, title, "select.none")
    run(ui, title, "select.box", box=MODE_BOX)
    run(ui, title, "select.box", box=start, add=True)
    run(ui, title, "align", how="left")
    ax = mode_box_drawn(ui, title)[0]
    assert ax == box_place(ui, title, start)[0], "left edges differ after Align"
    assert ax == min(mx, bx), "Align left goes to the leftmost of the selection"
    # One Undo step takes the whole Align back, the central box included.
    run(ui, title, "undo")
    assert mode_box_drawn(ui, title)[:2] == (mx, my)
    assert box_place(ui, title, start) == (bx, by)


def test_a_move_of_the_central_box_carries_the_selection(ui: Ui, rig: Rig) -> None:
    """16 S72 (37 a: "a move of the selection moves it"; design row 7, 10):
    `box.move` of `central/j-mode` with a path's box selected moves that box by the
    same offset, in one Undo step. Fails on a build without 37 a: `box.move` on
    `central/j-mode` answers not_found, so `run` fails."""
    title = open_editor(ui)
    mx, my, _, _ = mode_box_drawn(ui, title)
    start = action_boxes(ui, title)[0]
    bx, by = box_place(ui, title, start)
    run(ui, title, "select.none")
    run(ui, title, "select.box", box=MODE_BOX)
    run(ui, title, "select.box", box=start, add=True)
    run(ui, title, "box.move", box=MODE_BOX, x=mx + 60, y=my + 40)
    nx, ny, _, _ = mode_box_drawn(ui, title)
    assert (nx - mx, ny - my) == (60, 40), (mx, my, nx, ny)
    assert box_place(ui, title, start) == (bx + 60, by + 40)
    run(ui, title, "undo")
    assert mode_box_drawn(ui, title)[:2] == (mx, my)
    assert box_place(ui, title, start) == (bx, by)


def test_delete_splits_the_central_box_as_split_into_gates_does(
    ui: Ui, program: Program, rig: Rig
) -> None:
    """16 S72 (37 a: "Delete splits it back into gates (as Split into Gates
    does)"): with only the Mode box selected `flowEditor.delete` takes the box
    away and puts each path's own Mode gate back; the result is the same as
    `flowEditor.central.split` of that box (after an Undo). Fails on a build
    without 37 a: the box cannot be selected (`run` fails), and Delete with
    nothing selected is refused."""
    title = open_editor(ui)
    mode_box_drawn(ui, title)
    before_gates = gates_of(ui, title)
    run(ui, title, "select.none")
    run(ui, title, "select.box", box=MODE_BOX)
    run(ui, title, "delete")
    wait_for(
        "the Mode box stays after Delete",
        lambda: "j-mode" not in central_rects(ui, title),
    )
    assert "j-claim" in central_rects(ui, title), "Delete took the Claim box too"
    by_delete_gates = gates_of(ui, title)
    by_delete_central = sorted(central_rects(ui, title))
    assert by_delete_gates, "no path in the chart"
    assert set(by_delete_gates) == set(before_gates)
    for start in by_delete_gates:
        assert "mode" in by_delete_gates[start], (start, by_delete_gates[start])
        # `gate_places` leaves out a gate joined into a central gate
        # (nobands-json.md), so before Delete no path has a "mode" key.
        assert "mode" not in before_gates[start], "the box was already split"

    need(program, "profile.save")
    assert 'id="j-mode"' not in rig.path.read_text(encoding="utf-8")

    # Undo, then Split into Gates: the same chart.
    run(ui, title, "undo")
    wait_for(
        "Undo did not bring the box back", lambda: "j-mode" in central_rects(ui, title)
    )
    run(ui, title, "central.split", central="j-mode")
    wait_for(
        "the Mode box stays after Split into Gates",
        lambda: "j-mode" not in central_rects(ui, title),
    )
    assert gates_of(ui, title) == by_delete_gates
    assert sorted(central_rects(ui, title)) == by_delete_central


def test_delete_with_a_box_splits_and_deletes_in_one_undo_step(
    ui: Ui, program: Program, rig: Rig
) -> None:
    """16 S72 (37 a), design row 8: Delete of a selection of the Mode box and one
    plain box (a path's action box) deletes the box and splits the central box in
    ONE step, and one Undo brings both back (the central box, its paths' Mode
    gates gone again, and the box). Fails on a build without 37 a: the central
    box cannot be selected (`run` fails)."""
    title = open_editor(ui)
    mode_box_drawn(ui, title)
    boxes = [str(b["id"]) for b in chart(ui, title).get("boxes", [])]
    assert boxes, "the fixture's paths draw no action box"
    box = boxes[0]
    gates = gates_of(ui, title)
    assert gates, "no path in the chart"
    run(ui, title, "select.none")
    run(ui, title, "select.box", box=MODE_BOX)
    run(ui, title, "select.box", box=box, add=True)
    run(ui, title, "delete")
    wait_for(
        "the Mode box stays after Delete",
        lambda: "j-mode" not in central_rects(ui, title),
    )
    left = [str(b["id"]) for b in chart(ui, title).get("boxes", [])]
    assert box not in left, "Delete kept the selected box"
    after = gates_of(ui, title)
    assert after, "no path in the chart"
    assert all("mode" in g for g in after.values()), after
    run(ui, title, "undo")
    wait_for(
        "Undo did not bring the Mode box back",
        lambda: "j-mode" in central_rects(ui, title),
    )
    back = [str(b["id"]) for b in chart(ui, title).get("boxes", [])]
    assert box in back, "one Undo did not bring the box back with the Mode box"
    assert gates_of(ui, title) == gates
    need(program, "run.stop")


def test_undo_brings_the_central_box_back_and_redo_splits_again(
    ui: Ui, program: Program, rig: Rig
) -> None:
    """16 S72 (37 a, design row 8: Undo brings it back): after Delete of the Mode
    box alone one Undo draws it again at the same place with the same paths, Redo
    splits it again (the saved file loses `<central-box id="j-mode">`), and a
    second Undo puts it in the file again. Fails on a build without 37 a: the box cannot be
    selected (`run` fails)."""
    title = open_editor(ui)
    where = mode_box_drawn(ui, title)
    gates = gates_of(ui, title)
    assert gates, "no path in the chart"
    run(ui, title, "select.none")
    run(ui, title, "select.box", box=MODE_BOX)
    run(ui, title, "delete")
    wait_for("no split after Delete", lambda: "j-mode" not in central_rects(ui, title))
    run(ui, title, "undo")
    wait_for("no box after Undo", lambda: "j-mode" in central_rects(ui, title))
    assert mode_box_drawn(ui, title) == where, "the box came back elsewhere"
    assert gates_of(ui, title) == gates
    run(ui, title, "redo")
    wait_for("no split after Redo", lambda: "j-mode" not in central_rects(ui, title))
    need(program, "profile.save")
    assert 'id="j-mode"' not in rig.path.read_text(encoding="utf-8")
    run(ui, title, "undo")
    wait_for(
        "no box after the second Undo", lambda: "j-mode" in central_rects(ui, title)
    )
    need(program, "profile.save")
    assert 'id="j-mode"' in rig.path.read_text(encoding="utf-8")


def test_a_resized_central_box_keeps_its_place_and_selection_and_reset_size_puts_it_back(
    ui: Ui, rig: Rig
) -> None:
    """GATES (16 S72, S372 (31 a)): `box.resize` on `central/j-mode` gives it the new width at
    its place, it stays selectable (a click selects it alone), and `box.resetSize` puts its
    drawn size back, one step each. Fails on a build before the gates pass: no `box.resize`."""
    title = open_editor(ui)
    x, y, w, h = mode_box_drawn(ui, title)
    run(ui, title, "box.resize", id=MODE_BOX, x=x, y=y, w=w + 60)
    wait_for("the wider box", lambda: central_rects(ui, title).get("j-mode", (0, 0, 0, 0))[2] == w + 60)
    assert mode_box_drawn(ui, title)[:2] == (x, y), "a resize moved the box"
    run(ui, title, "select.none")
    run(ui, title, "select.box", box=MODE_BOX)
    assert picked(ui, title) == {MODE_BOX}
    run(ui, title, "box.resetSize", ids=MODE_BOX)
    wait_for("the box back", lambda: mode_box_drawn(ui, title) == (x, y, w, h))
