# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""Where the Binding Flow Editor keeps items on its world plane, end to end
(WORLD-PLACES-E2E; Spec: 16 S99, S104, S338; D-16-WORLD-CANVAS, D-16-NO-BANDS).

Two tests, the program in test mode on a test copy, driven only through the
control API (`action.run` of the editor's declared ids, `window.read`,
`window.click`, `profile.get`, `profile.save`, `bindings.get`). Nothing here imports the
program's code.

  1. WORLD-ABOVE-ORIGIN (box/gaps aea679ede, the map fragment; 16 S104, S338):
     a box moved to a negative world point is in the chart, its item is drawn inside
     the canvas and can be clicked, and it can be moved back.
  2. Question 51 a (the user, 2026-12-24 ~18:38, "lets leave the current program as
     it is and update the spec to match it", box/nobands-core a7e14ab94, 16 S99): an
     item gets its first place when any view first lays it out, shown or not. With
     one control shown, a binding added there moves none of the hidden items.

Needs (the base is pf9/t9g de823f331: the grid and `window.read`'s `flowEditor`
key are merged, the no-bands chart is not):
  - NOT YET MERGED (box/gaps aea679ede, QML only): the canvas drawing an item left of
    and above the origin inside its scroll content, so that it is drawn and can be hit
    (test 1, step 2; the chart steps pass without it).
  - NOT YET MERGED (box/nobands-core a7e14ab94): the chart without `lanes`
    (top-level `bindings`, `boxes`, `bounds`) and the first places of the items a
    view leaves out (both tests read the chart in that shape; test 2).

Every test fails on a build without its item, the way its docstring says.
"""

from __future__ import annotations

import re
import xml.etree.ElementTree as ET
import time
from collections.abc import Iterator
from pathlib import Path
from typing import Any

import pytest
from parity_ui import wtools
from parity_ui.harness import POLL_S, WAIT_S, Ui, exit_program, need

from .harness import STICK_ID, AnotherCopyOpen, Program

EDITOR = "Binding Flow Editor"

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
</profile>
"""

PLACE = re.compile(r"<place\b[^>]*/?>")
ATTR = re.compile(r'(\w+)="([^"]*)"')


# -- fixtures -----------------------------------------------------------------


@pytest.fixture(scope="module")
def program(tmp_path_factory: pytest.TempPathFactory) -> Iterator[Program]:
    started = Program(tmp_path_factory.mktemp("world-places-home"))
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
    """The loaded profile: the start id of the stick's Button 1 and Button 2."""

    def __init__(self, starts: dict[int, str]) -> None:
        self.starts = starts


@pytest.fixture
def rig(program: Program, tmp_path: Path) -> Iterator[Rig]:
    path = tmp_path / "World Places.xml"
    path.write_text(BASE, encoding="utf-8")
    need(program, "run.stop")
    if need(program, "state").get("unsaved"):
        need(program, "profile.save")
    need(program, "profile.load", path=str(path))
    starts: dict[int, str] = {}
    for button in (1, 2):
        need(
            program,
            "bindings.add",
            device=STICK_ID,
            input={"type": "button", "id": button},
            mode="Default",
            action={
                "type": "map-to-vjoy",
                "settings": {"vjoy-device-id": 1, "vjoy-input-id": button},
            },
        )
        rows = need(
            program,
            "bindings.list",
            device=STICK_ID,
            input={"type": "button", "id": button},
        )["bindings"]
        assert len(rows) == 1, rows
        starts[button] = str(rows[0]["id"])
    need(program, "profile.save")
    try:
        yield Rig(starts)
    finally:
        need(program, "run.stop")


# -- helpers ------------------------------------------------------------------


def open_editor(ui: Ui, everything: bool) -> str:
    """The editor opened on the stick's Button 1 in a 1600 x 1000 window; with
    `everything` then Show Everything, else it shows only Button 1. Its title."""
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
    ui.call("window.resize", window=title, width=1600, height=1000)
    if everything:
        ui.act(title, "flowEditor.show.everything")
    return title


def chart(ui: Ui, title: str) -> dict[str, Any]:
    """The chart JSON, the `flowEditor` key of window.read (merged)."""
    return dict(ui.call("window.read", window=title)["flowEditor"])


def ran(ui: Ui, title: str, action: str, **args: Any) -> dict[str, Any]:  # noqa: ANN401
    answer = dict(ui.act(title, "flowEditor." + action, **args))
    assert answer.get("ran") is True, (action, args, answer)
    return answer


def box_place(ui: Ui, title: str, box: str) -> tuple[int, int]:
    for b in chart(ui, title)["boxes"]:
        if b["id"] == box:
            return int(b["place"]["x"]), int(b["place"]["y"])
    raise AssertionError(f"no box {box} in the chart")


def wait_place(ui: Ui, title: str, box: str, want: tuple[int, int]) -> dict[str, Any]:
    deadline = time.monotonic() + WAIT_S
    while True:
        got = box_place(ui, title, box)
        if got == want:
            return chart(ui, title)
        assert time.monotonic() < deadline, f"box {box} is at {got}, not {want}"
        time.sleep(POLL_S)


def places_in(xml: str) -> list[dict[str, str]]:
    """Every `<place .../>` element of the profile text, as its attributes."""
    return [dict(ATTR.findall(tag)) for tag in PLACE.findall(xml)]


def xml(program: Program) -> str:
    return str(need(program, "profile.get", part="xml")["xml"])


# -- the tests ----------------------------------------------------------------


def _item(ui: Ui, title: str, name: str) -> dict[str, Any] | None:
    found = [i for i in wtools.read(ui, title) if i.get("name") == name]
    return dict(found[0]) if found else None


def test_a_box_moved_above_and_left_of_the_origin_is_drawn_and_can_be_hit(
    ui: Ui, rig: Rig
) -> None:
    """WORLD-ABOVE-ORIGIN (box/gaps aea679ede, QML only: flow_world.js `origin`,
    `toWorld`, `toContent`; 16 S104, S338). Step 1, the chart (it passes without
    gaps: the Rust side keeps a negative place): `box.move` to the world point
    (-300, -200) shows the box there and the chart's `bounds` reach it. Step 2,
    the canvas (what gaps changes): after Zoom to Fit the box's own item
    `flowBox:<id>` is drawn inside the `flowCanvas` item's rectangle, and a real
    click (`window.click` at the item's centre) selects it: Delete, greyed with
    nothing selected, is then enabled. Step 3: moved back, the chart shows the
    old place and `bounds` start at (0, 0) again. Fails on a build without gaps:
    the item lies outside the scroll content, so it is not drawn inside the canvas
    (or the click lands on the empty map and nothing is selected). Needs the
    no-bands chart's `bounds` (NOT YET MERGED, box/nobands-core) and gaps (NOT YET
    MERGED, box/gaps aea679ede)."""
    title = open_editor(ui, everything=True)
    c = chart(ui, title)
    assert c["boxes"], "the binding has an action box"
    box = str(c["boxes"][0]["id"])
    old = (int(c["boxes"][0]["place"]["x"]), int(c["boxes"][0]["place"]["y"]))
    assert old[0] >= 0 and old[1] >= 0, old
    assert (c["bounds"]["x"], c["bounds"]["y"]) == (0, 0), c["bounds"]

    ran(ui, title, "box.move", box=box, x=-300, y=-200)
    moved = wait_place(ui, title, box, (-300, -200))
    assert moved["bounds"]["x"] <= -300 and moved["bounds"]["y"] <= -200, moved["bounds"]

    # The canvas: bring everything into view, then the box's item is inside it.
    ran(ui, title, "zoomFit")
    ran(ui, title, "select.none")
    assert declared_enabled(ui, title, "flowEditor.delete") is False
    name = f"flowBox:{box}"
    deadline = time.monotonic() + WAIT_S
    while True:
        item, canvas = _item(ui, title, name), _item(ui, title, "flowCanvas")
        if item and canvas and _inside(item, canvas):
            break
        assert time.monotonic() < deadline, (
            f"{name} is not drawn inside flowCanvas: item {item}, canvas {canvas}"
        )
        time.sleep(POLL_S)
    wtools.click(ui, title, wtools.centre(item))
    deadline = time.monotonic() + WAIT_S
    while declared_enabled(ui, title, "flowEditor.delete") is not True:
        assert time.monotonic() < deadline, "the click did not select the box"
        time.sleep(POLL_S)

    ran(ui, title, "box.move", box=box, x=old[0], y=old[1])
    back = wait_place(ui, title, box, old)
    assert (back["bounds"]["x"], back["bounds"]["y"]) == (0, 0), back["bounds"]


def _inside(item: dict[str, Any], canvas: dict[str, Any]) -> bool:
    return bool(
        canvas["x"] <= item["x"]
        and canvas["y"] <= item["y"]
        and item["x"] + item["width"] <= canvas["x"] + canvas["width"]
        and item["y"] + item["height"] <= canvas["y"] + canvas["height"]
    )


def declared_enabled(ui: Ui, title: str, action: str) -> bool | None:
    found = [a for a in ui.actions(title) if a["id"] == action]
    assert found, f"{action} is not declared"
    return found[0].get("enabled")


def test_a_binding_added_in_a_one_control_view_moves_none_of_the_hidden_items(
    ui: Ui, program: Program, rig: Rig
) -> None:
    """Question 51 a (16 S99, box/nobands-core a7e14ab94): with only Button 1 shown,
    the items it leaves out (Button 2's control box and its action) already have
    their first places, the profile text holds them, and adding a binding in that
    view changes none of them: every `<place>` of the text before is still in the
    text after the save, and Show Everything then draws Button 2's control box at
    a place the text had before. Fails on a build that gives the hidden items no
    first place until a view of everything: the added binding takes their rows
    and they are laid out again lower (NOT YET MERGED, box/nobands-core)."""
    title = open_editor(ui, everything=False)
    ran(ui, title, "show.control", device=STICK_ID, control="button 1")
    chart(ui, title)  # the chart is built: any view lays out the whole chart
    before = places_in(xml(program))
    hidden = {rig.starts[2]} | {
        str(b["id"]) for b in need(program, "bindings.get", id=rig.starts[2])["boxes"]
    }
    # Assumed: a `<place>` child of the element that carries the item's `id`.
    held = {e.get("id") for e in ET.fromstring(xml(program)).iter() if e.find("place") is not None}
    assert hidden <= held, f"no first place in the text for {sorted(hidden - held)}"

    made = ran(
        ui, title, "binding.add", device=STICK_ID, control="button 9", mode="Default"
    )
    assert made.get("result"), made
    need(program, "profile.save")
    after = places_in(xml(program))
    for place in before:
        assert place in after, f"{place} moved or went; the text now has {after}"

    ran(ui, title, "show.everything")
    c = chart(ui, title)
    start = rig.starts[2]
    hidden = [b for b in c["bindings"] if b.get("start") == start]
    assert len(hidden) == 1, f"no binding {start} in the chart"
    shown = (str(hidden[0]["place"]["x"]), str(hidden[0]["place"]["y"]))
    assert any((p.get("x"), p.get("y")) == shown for p in before), (shown, before)
