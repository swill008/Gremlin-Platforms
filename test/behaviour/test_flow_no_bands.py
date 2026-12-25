# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""The Binding Flow Editor's chart with no mode bands, end to end (NOBANDS-E2E;
Spec: 16 S69, S74, S99, S100, S63, S191 as D-16-NO-BANDS rewrites them (SPEC-DRAFTS-T9
Part 1); the chart JSON of `nobands-json.md`; NOBANDS-CONTRACT sections 2, 3, 5, 7 and
the answers 13 a, 14 a, 17 a, 2a; the grid call, `Laid::next_row` / `snap_up`).

The program in test mode on a test copy, driven only through the control API and
the declared ids of `qml/flow_actions.js`. Nothing here imports the program's code.

How the chart is read. The chart JSON (NOT YET BUILT (box/flowread): `window.read` on
the Binding Flow Editor answers it as its `flowEditor` key, the user, question 35 a) is
read only through the one seam `chart()`, the same in the mode-filter test file. Places,
heights and `bounds` are the JSON's world points (`drawn()`, `at()`), so no zoom, window
pixel or plane origin is involved. Window items are used only for "is it drawn" checks
(no `flowLane` item).

Places and the grid. A first place with no drop point rounds UP to the grid
(`flow_layout::snap_up`), through `Laid::next_row(grid)` (a new binding, a picked
control with no binding) and `arrival_shift` (an import's block); a drop goes to the
NEAREST line. The tests choose the lowest item's place so that up and nearest differ.

Constants are the layout's (`flow_layout.rs`): LEFT 24, TOP 24, UNDER_ROW 52 (kept, as
NOBANDS-CONTRACT line 280 recommends; one named constant below).

Needs:
- NOT YET BUILT (nobands): the whole of box/nobands-core (`Laid::next_row`, `TOP`,
  `modes`/`tag` in the chart JSON, `arrival_shift`, Tidy's one empty row between modes)
  and the QML (`FlowItems.qml` instead of `FlowLane.qml`).
- NOT YET BUILT (box/flowread): `window.read` answering the chart JSON as its
  `flowEditor` key (the seam `chart()`).
- NOT YET MERGED (grid, box/grid): `flowEditor.snap.grid {on?}`,
  `flowEditor.grid.size {size}` (13 S169). Their defaults are on and 8 (answer 21), so
  every test sets them itself.
- `flowEditor.box.move`, `flowEditor.binding.add`,
  `flowEditor.box.add`, `flowEditor.show.control`, `flowEditor.show.everything` and
  `flowEditor.tidy.everything` are on 2d460a1f1.

Every test fails on a build with bands, the way its docstring says.
"""

from __future__ import annotations

import re
import time
from collections.abc import Iterator
from contextlib import contextmanager
from pathlib import Path
from typing import Any

import pytest
from parity_ui.harness import POLL_S, WAIT_S, Item, Ui, exit_program, need

from .harness import STICK_ID, AnotherCopyOpen, Program

EDITOR = "Binding Flow Editor"
LEFT = 24  # flow_layout::LEFT
TOP = 24  # flow_layout::TOP (NOT YET BUILT (nobands))
# flow_layout::UNDER_ROW; NOBANDS-CONTRACT lead detail 3 (line 280) recommends leaving
# the constants, so 52 stays unless the lead changes it (then also flow_cull.js).
UNDER_ROW = 52

PROFILE = """<?xml version="1.0" ?>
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
</profile>
"""

# (name, mode, button): Default's two, then Combat's two (profile order = mode order).
BINDINGS = [
    ("d1", "Default", 1),
    ("d2", "Default", 2),
    ("c1", "Combat", 3),
    ("c2", "Combat", 4),
]


# -- fixtures -----------------------------------------------------------------


@pytest.fixture(scope="module")
def program(tmp_path_factory: pytest.TempPathFactory) -> Iterator[Program]:
    started = Program(tmp_path_factory.mktemp("no-bands-home"))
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
    """The loaded profile: the start of each binding by name (d1, d2, c1, c2)."""

    def __init__(self, path: Path, starts: dict[str, str], tmp: Path) -> None:
        self.path = path
        self.starts = starts
        self.tmp = tmp


def _add(program: Program, mode: str, number: int, out: int) -> str:
    need(
        program,
        "bindings.add",
        device=STICK_ID,
        input={"type": "button", "id": number},
        mode=mode,
        action={
            "type": "map-to-vjoy",
            "settings": {"vjoy-device-id": 1, "vjoy-input-id": out},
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


def _load(program: Program, path: Path, text: str) -> None:
    path.write_text(text, encoding="utf-8")
    need(program, "run.stop")
    if need(program, "state").get("unsaved"):
        need(program, "profile.save")
    need(program, "profile.load", path=str(path))


@pytest.fixture
def rig(program: Program, tmp_path: Path) -> Iterator[Rig]:
    """Two modes, Combat with no parent (so no inherited chip), two bindings in each."""
    _load(program, tmp_path / "No Bands.xml", PROFILE)
    need(program, "modes.add", name="Combat")
    need(program, "modes.switch", mode="Default", wait=True)
    starts = {n: _add(program, m, b, b) for n, m, b in BINDINGS}
    need(program, "profile.save")
    try:
        yield Rig(tmp_path / "No Bands.xml", starts, tmp_path)
    finally:
        need(program, "run.stop")
        need(program, "modes.switch", mode="Default", wait=True)


@pytest.fixture
def one_mode(program: Program, tmp_path: Path) -> Iterator[Rig]:
    """One mode, one binding: no mode tag anywhere."""
    _load(program, tmp_path / "One Mode.xml", PROFILE)
    starts = {"d1": _add(program, "Default", 1, 1)}
    need(program, "profile.save")
    yield Rig(tmp_path / "One Mode.xml", starts, tmp_path)


# -- reading the chart --------------------------------------------------------


def open_editor(ui: Ui) -> str:
    """The editor opened on the stick's Button 1, then Show Everything."""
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


def items(ui: Ui, title: str) -> list[Item]:
    return list(ui.call("window.read", window=title, details=True)["items"])


def chart(ui: Ui, title: str) -> dict[str, Any]:
    """The chart JSON. NOT YET BUILT (box/flowread): `window.read` on the Binding
    Flow Editor answers one `flowEditor` key with it (the user, question 35 a); the
    one seam, the same in the mode-filter test file."""
    answer = ui.call("window.read", window=title)
    assert "flowEditor" in answer, f"no flowEditor chart in the read: {list(answer)}"
    return answer["flowEditor"]


Rect = tuple[int, int, int, int]  # world x, y, width, height


def drawn(ui: Ui, title: str) -> dict[str, Rect]:
    """Every drawn control box, box, gate and central gate, from the chart JSON
    (NOT YET BUILT (box/flowread, nobands); nobands-json.md): `bindings[].place`
    with `control.h`, `gate_places` (a gate is a layout box), `boxes[].place` with
    `h`, `central[].place` with `size`. A binding is keyed by its start; the others
    by "<kind>:<id>". World points, no window pixels and no zoom involved."""
    c = chart(ui, title)
    box_w, box_h = c["layout"]["box"]["w"], c["layout"]["box"]["h"]
    out: dict[str, Rect] = {}
    for b in c["bindings"]:
        key = b["start"] or str(b.get("free", "pending"))
        out[key] = (b["place"]["x"], b["place"]["y"], box_w, b["control"]["h"])
        for gate, p in (b.get("gate_places") or {}).items():
            out[f"gate:{b['start']}/{gate}"] = (p["x"], p["y"], box_w, box_h)
    for box in c.get("boxes", []):
        out[f"box:{box['id']}"] = (
            box["place"]["x"],
            box["place"]["y"],
            box_w,
            box["h"],
        )
    for g in c["central"]:
        out[f"central:{g['id']}"] = (
            g["place"]["x"],
            g["place"]["y"],
            g["size"]["w"],
            g["size"]["h"],
        )
    return out


def at(ui: Ui, title: str, start: str) -> tuple[int, int]:
    """A binding's control box's place, from the chart JSON."""
    placed = drawn(ui, title).get(start)
    assert placed is not None, f"no binding {start} in the chart"
    return placed[0], placed[1]


def lowest_bottom(ui: Ui, title: str, leave: set[str] | None = None) -> int:
    """The bottom of the lowest drawn item, leaving out the named keys."""
    return max(
        y + h
        for key, (x, y, w, h) in drawn(ui, title).items()
        if key not in (leave or set())
    )


def snap_up(value: int, grid: int) -> int:
    return value if grid <= 0 else -(-value // grid) * grid


@contextmanager
def snapped(ui: Ui, title: str, *, on: bool, size: int = 8) -> Iterator[None]:
    """Snap to Grid on or off with a grid size, then back to the default (on, 8)."""
    ui.act(title, "flowEditor.snap.grid", on=on)  # NOT YET MERGED: box/grid
    ui.act(title, "flowEditor.grid.size", size=str(size))  # NOT YET MERGED: box/grid
    try:
        yield
    finally:
        ui.act(title, "flowEditor.snap.grid", on=True)
        ui.act(title, "flowEditor.grid.size", size="8")


def move_to(ui: Ui, title: str, start: str, x: int, y: int) -> None:
    moved = ui.act(title, "flowEditor.box.move", box=start, x=x, y=y)
    assert moved["ran"] is True, moved


def wait_for(ui: Ui, title: str, name: str) -> None:
    deadline = time.monotonic() + WAIT_S
    while name not in drawn(ui, title):
        assert time.monotonic() < deadline, f"{name} is not in the chart"
        time.sleep(POLL_S)


# -- the tests ----------------------------------------------------------------


def test_the_chart_has_no_band_and_starts_at_the_top_left(ui: Ui, rig: Rig) -> None:
    """16 S69, S104; contract 3 (D-16-NO-BANDS): no band anywhere. Items: no
    `flowLane...` item and no "Mode <name>" title row. JSON: no `lanes`, a `modes`
    list whose entries have no `title`, `rect`, `active`, `bindings` or `central`,
    the bindings and the central list at the top level, `boxes[].mode` (not
    `lane`), and a `bounds` whose origin is (0, 0). The first control box is drawn
    at (LEFT, TOP). Fails on a build with bands: `lanes` with `rect` and `title`
    exist, `flowLane:<mode>` items are drawn, the first box sits below a title row."""
    title = open_editor(ui)
    names = [str(i.get("name", "")) for i in items(ui, title)]
    assert not [n for n in names if n.startswith("flowLane")], names
    assert at(ui, title, rig.starts["d1"]) == (LEFT, TOP)

    c = chart(ui, title)  # NOT YET BUILT (nobands)
    assert "lanes" not in c, "the chart still has `lanes`"
    assert [m["mode"] for m in c["modes"]] == ["Default", "Combat"]
    for m in c["modes"]:
        for gone in ("title", "rect", "active", "bindings", "central"):
            assert gone not in m, (gone, m)
        assert "parent" in m, m
    assert len(c["bindings"]) == 4 and isinstance(c["central"], list)
    for b in c["bindings"]:
        assert isinstance(b["mode"], int) and "tag" in b, b
    for box in c.get("boxes", []):
        assert "lane" not in box and isinstance(box["mode"], int), box
    assert c["bounds"]["x"] == 0 and c["bounds"]["y"] == 0, c["bounds"]
    first = c["bindings"][0]
    assert first["place"] == {"x": LEFT, "y": TOP}, first


def test_every_control_box_has_its_modes_tag_with_two_modes(ui: Ui, rig: Rig) -> None:
    """16 S69 (answer 3): with 2 or more modes each control box's `tag` is its
    mode's name. Fails on a build without tags: no `tag` key."""
    c = chart(ui, open_editor(ui))  # NOT YET BUILT (box/flowread, nobands)
    modes = [m["mode"] for m in c["modes"]]
    assert modes == ["Default", "Combat"]
    assert [b["tag"] for b in c["bindings"]] == [
        modes[b["mode"]] for b in c["bindings"]
    ]
    assert {b["tag"] for b in c["bindings"]} == {"Default", "Combat"}


def test_there_is_no_mode_tag_with_one_mode(ui: Ui, one_mode: Rig) -> None:
    """16 S69 (answer 3): with one mode every `tag` is "" (QML draws a tag only when
    it is not ""). Fails on a build that tags always: `tag` is "Default"."""
    c = chart(ui, open_editor(ui))  # NOT YET BUILT (box/flowread, nobands)
    assert [m["mode"] for m in c["modes"]] == ["Default"]
    assert [b["tag"] for b in c["bindings"]] == [""], c["bindings"]


def _lowest_for_new_row(ui: Ui, title: str, rig: Rig, grid: int) -> int:
    """Moves d2 far down so the lowest item is a placed one, with its place chosen
    so the next row is not already on the grid: (bottom + UNDER_ROW) is 4 past a
    multiple of `grid` (up and nearest then differ). Answers that lowest bottom."""
    move_to(ui, title, rig.starts["d2"], 600, 500)
    bottom = lowest_bottom(ui, title)
    shift = (4 - (bottom + UNDER_ROW)) % max(grid, 1)
    move_to(ui, title, rig.starts["d2"], 600, 500 + shift)
    return lowest_bottom(ui, title)


def test_a_new_binding_goes_on_the_next_free_row_at_the_left_edge(
    ui: Ui, program: Program, rig: Rig
) -> None:
    """16 S99 (D-16-NO-BANDS), contract 7 new test 1: with a placed box far down
    (Default's d2, moved), a new Default binding's control box goes at (LEFT, lowest
    drawn bottom + UNDER_ROW): below the lowest item, from the left edge, Snap to
    Grid off. Fails on a build with bands: it lands on Default's band's first free
    row, high up, not below the moved box."""
    title = open_editor(ui)
    with snapped(ui, title, on=False):
        bottom = _lowest_for_new_row(ui, title, rig, 32)
        made = ui.act(
            title,
            "flowEditor.binding.add",
            device=STICK_ID,
            control="button 9",
            mode="Default",
        )
        assert made["ran"] is True, made
        new = str(made["result"]["binding"])
        wait_for(ui, title, new)
        assert at(ui, title, new) == (LEFT, bottom + UNDER_ROW)


def test_a_new_binding_rounds_up_to_the_grid_not_to_the_nearest_line(
    ui: Ui, program: Program, rig: Rig
) -> None:
    """16 S99 (a point on the grid when Snap to Grid is on), the grid call (a first
    place rounds UP, `snap_up`): grid 32, lowest bottom chosen so the next row is 4
    past a line, so up (the next line) and nearest (the line before) differ. The
    new control box is at (snap_up(LEFT), snap_up(bottom + UNDER_ROW)) = (32, ...).
    Fails on a build that rounds to the nearest line (y a line short) or does not
    round at all (x stays 24)."""
    title = open_editor(ui)
    with snapped(ui, title, on=True, size=32):
        bottom = _lowest_for_new_row(ui, title, rig, 32)
        row = bottom + UNDER_ROW
        assert row % 32 == 4, (bottom, row)
        made = ui.act(
            title,
            "flowEditor.binding.add",
            device=STICK_ID,
            control="button 9",
            mode="Default",
        )
        assert made["ran"] is True, made
        new = str(made["result"]["binding"])
        wait_for(ui, title, new)
        assert at(ui, title, new) == (snap_up(LEFT, 32), snap_up(row, 32))
        assert snap_up(row, 32) - row == 28  # up, not the nearest line (row - 4)


def test_a_picked_control_with_no_binding_is_on_the_next_free_row(
    ui: Ui, program: Program, rig: Rig
) -> None:
    """16 S63, S99, contract 3 (a pending entry's `place` = `Laid::next_row`): Show
    Only the Picked Control on a control with no binding draws its pending control
    box on the next free row, at the left edge, below the lowest item. Fails on a
    build with bands: its place is Default's `rest_top`, a row in the band."""
    title = open_editor(ui)
    with snapped(ui, title, on=False):
        bottom = _lowest_for_new_row(ui, title, rig, 32)
        shown = ui.act(
            title,
            "flowEditor.show.control",
            device=STICK_ID,
            control="button 9",
            mode="Default",
        )
        assert shown is None or shown.get("ran", True), shown
        deadline = time.monotonic() + WAIT_S
        while True:
            pending = [
                b
                for b in chart(ui, title)["bindings"]  # NOT YET BUILT (box/flowread)
                if b.get("pending") and not b.get("free")
            ]
            if pending:
                break
            assert time.monotonic() < deadline, "no pending control box in the chart"
            time.sleep(POLL_S)
        assert pending[0]["place"] == {"x": LEFT, "y": bottom + UNDER_ROW}, pending
        assert pending[0]["placed"] is False, pending


def test_a_drop_on_empty_map_joins_the_status_bars_mode(
    ui: Ui, program: Program, rig: Rig
) -> None:
    """16 S63, S191, answer 13 a: a box dropped on empty map (`flowEditor.box.add`
    with a point and no `after`) belongs to the mode the status bar shows (the
    current mode, Combat here) and to no binding until it is connected: the saved
    profile has `<lane mode="Combat">` with no binding. The point is inside where
    Default's old band was (the top left), so a build with bands gives Default.
    Fails on a build with bands: `<lane mode="Default" ...>` with the band's binding."""
    title = open_editor(ui)
    need(program, "modes.switch", mode="Combat", wait=True)
    dropped = ui.act(title, "flowEditor.box.add", kind="map-to-vjoy", x=40, y=40)
    assert dropped["ran"] is True, dropped
    got = need(program, "profile.get", part="xml")
    # The key is assumed: 13 S68 says "the text a Save would write", no key named. The
    # <lane> count also assumes profile.get gives the unsaved model text (unconfirmed).
    text = str(got.get("xml", got)) if isinstance(got, dict) else str(got)
    lanes = re.findall(r"<lane\b[^>]*>", text)
    assert len(lanes) == 1, lanes
    assert 'mode="Combat"' in lanes[0], lanes
    assert not re.search(r'binding="[^"]+"', lanes[0]), lanes


def test_tidy_leaves_one_empty_row_between_modes(
    ui: Ui, program: Program, rig: Rig
) -> None:
    """16 S100, answer 17 a, contract 7 new test 5: after a scramble, Tidy Everything
    lays the paths out from (LEFT, TOP) in mode order then binding order, one row
    after another, and leaves one EMPTY row between Default's last row and Combat's
    first: the step from d2 to c1 is twice the step between rows, every other step
    is one. Snap off. Fails on a build with bands: Combat's block starts at its own
    band top, not one row after Default's."""
    title = open_editor(ui)
    with snapped(ui, title, on=False):
        scramble = {
            "d1": (700, 500),
            "d2": (60, 300),
            "c1": (400, 40),
            "c2": (900, 200),
        }
        for name, (x, y) in scramble.items():
            move_to(ui, title, rig.starts[name], x, y)
        tidied = ui.act(title, "flowEditor.tidy.everything")
        assert tidied is None or tidied.get("ran", True), tidied
        places = {n: at(ui, title, s) for n, s in rig.starts.items()}
    assert {x for x, _ in places.values()} == {LEFT}, places
    assert places["d1"][1] == TOP, places
    step = places["d2"][1] - places["d1"][1]
    assert step >= 56 + UNDER_ROW - 1, places
    assert places["c1"][1] - places["d2"][1] == 2 * step, places
    assert places["c2"][1] - places["c1"][1] == step, places


def test_items_from_another_profile_land_as_one_block_below_everything(
    ui: Ui, program: Program, rig: Rig
) -> None:
    """16 S99 / 08 S148, answer 2a, contract 5 and 7 new test 7: an import brings
    one Default and one Combat binding with places (offset 160, 160 apart); they
    land as ONE block that keeps that shape: its top is the next free row below
    everything that was there (lowest drawn bottom + UNDER_ROW), its left LEFT
    (Snap to Grid off). Fails on a build with bands (pf9/world2): each mode's block
    moves into its own band, so the two lose their offsets and the top is not below
    everything."""
    source = rig.tmp / "Source.xml"
    _load(program, source, PROFILE)
    need(program, "modes.add", name="Combat")
    need(program, "modes.switch", mode="Default", wait=True)
    a = _add(program, "Default", 11, 11)
    b = _add(program, "Combat", 12, 12)
    title = open_editor(ui)
    with snapped(ui, title, on=False):
        move_to(ui, title, a, 300, 100)
        move_to(ui, title, b, 460, 260)
    need(program, "profile.save")
    exported = rig.tmp / "Export.xml"
    need(program, "profile.export", path=str(exported))
    ui.close_all()

    need(program, "profile.load", path=str(rig.path))
    title = open_editor(ui)
    with snapped(ui, title, on=False):
        below = lowest_bottom(ui, title)
        there = set(drawn(ui, title))
        done = need(program, "profile.import", path=str(exported))
        assert not done["left_out"], done
        arrived = {
            name: str(
                need(
                    program,
                    "bindings.list",
                    device=STICK_ID,
                    input={"type": "button", "id": number},
                )["bindings"][0]["id"]
            )
            for name, number in (("a", 11), ("b", 12))
        }
        ui.act(title, "flowEditor.show.everything")
        wait_for(ui, title, arrived["b"])
        ax, ay = at(ui, title, arrived["a"])
        bx, by = at(ui, title, arrived["b"])
        # The block's top is its topmost ITEM: a control box sits below-left of its
        # box, so the box of `a` can be above `a` itself (16 S99).
        new = [r for key, r in drawn(ui, title).items() if key not in there]
        left_top = (min(r[0] for r in new), min(r[1] for r in new))
    assert (bx - ax, by - ay) == (160, 160), ((ax, ay), (bx, by))
    assert left_top == (LEFT, below + UNDER_ROW), (left_top, below)
