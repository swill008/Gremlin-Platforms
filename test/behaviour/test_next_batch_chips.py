# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""Chips below 60% and a gesture that says why it failed, end to end (NEXT-BATCH-CHIPS; the user
2026-12-25, answers 67 a, 68 a, 71 a; contract 2.6; Spec: 16 S102, S80).

Below 60% an item is drawn as a chip. 67 a: the user meant "can't" multi-select and move when
zoomed out. 68 a: a press anywhere on a chip selects or moves it; connection points are drawn and
grabbable only at 60% and above. 71 a: a failed gesture says why in the status bar.

The program in test mode on a test copy, driven by real pointer events (`window.click`,
`window.drag`) on the items `window.read` gives (`flowBox:<id>`, `flowPoint:<name>`), plus the
declared ids. The chip is the drawn item: a press is placed relative to its rectangle, so zoom
and pan are not involved. Selected means `flowEditor.delete` (one box) and `flowEditor.align`
(two or more) are enabled.

Needs (NOT YET BUILT, the next batch): N-HIT's hit owner (`flow_cull.js hitAt` with `chips`,
`flow_leaders.js hitOver`). Tests 1-5 fail on the base; test 6 passes on it when Rust already
refuses with the sentence, and is the end-to-end pin for the QML `say` (the QML case in
`tst_flow_drop_message.qml` is the fail-first proof).
"""

from __future__ import annotations

import json
import time
from collections.abc import Iterator
from dataclasses import dataclass
from pathlib import Path
from typing import Any

import pytest
from parity_ui import wtools
from parity_ui.harness import POLL_S, WAIT_S, Ui, exit_program, need

from .harness import STICK_ID, AnotherCopyOpen, Program

EDITOR = "Binding Flow Editor"
Answer = dict[str, Any]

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


@dataclass
class Rig:
    """Default: Button 1 (start) -> Tempo a, b on a's short, c on a's long, and a free
    Map to vJoy box d no leader reaches (an unbound item). Combat: Button 2 -> one box."""

    path: Path
    start: str
    other: str
    a: str
    b: str
    c: str
    d: str


@pytest.fixture(scope="module")
def program(tmp_path_factory: pytest.TempPathFactory) -> Iterator[Program]:
    started = Program(tmp_path_factory.mktemp("next-batch-home"))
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


def title_of(ui: Ui) -> str:
    deadline = time.monotonic() + WAIT_S
    while True:
        found = [t for t in ui.shown_titles() if EDITOR in t]
        if found:
            return found[0]
        assert time.monotonic() < deadline, f"no shown window titled '{EDITOR}'"
        time.sleep(POLL_S)


def act(ui: Ui, name: str, /, **args: Any) -> Answer:  # noqa: ANN401
    return dict(ui.act(title_of(ui), f"flowEditor.{name}", **args))


def ok(answer: Answer) -> Answer:
    assert answer.get("ran") is True, answer
    return answer


def refused(answer: Answer, sentence: str) -> None:
    assert answer == {"ran": False, "reason": sentence}, answer


def _box(ui: Ui, kind: str, **args: Any) -> str:  # noqa: ANN401
    made = ok(act(ui, "box.add", kind=kind, **args))
    return str(made["result"]["box"])


@pytest.fixture
def rig(program: Program, ui: Ui, tmp_path: Path) -> Rig:
    path = tmp_path / "Next Batch.xml"
    path.write_text(BASE, encoding="utf-8")
    need(program, "run.stop")
    if need(program, "state").get("unsaved"):
        need(program, "profile.save")
    need(program, "profile.load", path=str(path))
    need(program, "modes.add", name="Combat")
    need(program, "modes.switch", mode="Default", wait=True)
    ui.call(
        "window.open",
        id="tools.bindingFlowEditor",
        args={"device": STICK_ID, "control": "button 1", "mode": "Default"},
    )
    added = ok(act(ui, "binding.add", device=STICK_ID, control="button 1", mode="Default"))
    start = str(added["result"]["binding"])
    a = _box(ui, "tempo")
    b = _box(ui, "map-to-vjoy", after={"box": a, "point": "short"})
    c = _box(ui, "map-to-vjoy", after={"box": a, "point": "long"})
    d = str(ok(act(ui, "flow.insert", item="Map to vJoy", x=1400, y=700))["result"]["box"])
    other = str(
        ok(act(ui, "binding.add", device=STICK_ID, control="button 2", mode="Combat"))["result"]["binding"]
    )
    act(ui, "show.everything")
    need(program, "profile.save")
    return Rig(path, start, other, a, b, c, d)


# -- the chart ------------------------------------------------------------------


def chart(ui: Ui) -> dict[str, Any]:
    answer = ui.call("window.read", window=title_of(ui))
    assert "flowEditor" in answer, f"no flowEditor chart in the read: {list(answer)}"
    data = answer["flowEditor"]
    return dict(json.loads(data) if isinstance(data, str) else data)


def places(ui: Ui) -> dict[str, tuple[int, int]]:
    """Every drawn control box (by its start) and box (by its id): the world place."""
    c = chart(ui)
    out = {str(b["start"]): (b["place"]["x"], b["place"]["y"]) for b in c["bindings"] if b.get("start")}
    out.update({str(x["id"]): (x["place"]["x"], x["place"]["y"]) for x in c.get("boxes", [])})
    return out


def wait_places(ui: Ui, ready: Any) -> dict[str, tuple[int, int]]:  # noqa: ANN401
    deadline = time.monotonic() + WAIT_S
    while True:
        got = places(ui)
        if ready(got):
            return got
        assert time.monotonic() < deadline, f"the chart did not settle: {got}"
        time.sleep(POLL_S)


def menu_rows(program: Program, ui: Ui, menu: str) -> list[dict[str, Any]]:
    menus = need(program, "menu.read", window=title_of(ui), menu=menu)["menus"]
    assert menus, f"no menu {menu}"
    return list(menus[0]["items"])


def undo_text(program: Program, ui: Ui) -> str:
    return str(menu_rows(program, ui, "flowMenuEdit")[0]["text"])


def status_now(ui: Ui) -> str:
    items = wtools.read(ui, title_of(ui))
    found = [str(i.get("text", "")) for i in items if i.get("name") == "flowStatusNow"]
    assert found, "no flowStatusNow item in the status bar"
    return found[0]


def wait_status(ui: Ui, want: str) -> None:
    deadline = time.monotonic() + WAIT_S
    while True:
        got = status_now(ui)
        if got == want:
            return
        assert time.monotonic() < deadline, f"the status bar says {got!r}, not {want!r}"
        time.sleep(POLL_S)


def declared(ui: Ui, action_id: str) -> dict[str, Any]:
    found = [a for a in ui.actions(title_of(ui)) if a["id"] == action_id]
    assert found, f"{action_id} is not a declared action"
    return dict(found[0])

LOOP_REFUSED = "Not connected: that would make a loop without a Wait box."


def zoom(ui: Ui, percent: int, focus: tuple[str, ...] = ()) -> None:
    """Zoom to `percent` with the boxes `focus` in view: zoom is about the view's middle, so after a
    Zoom to Fit the top-left boxes can sit outside the view (the rig puts a box far off at
    1400, 700); Zoom to Selection on them first puts the middle there."""
    ok(act(ui, "zoom", percent=percent))
    ok(act(ui, "zoomFit"))  # brings everything in view; the percent is then read back
    if focus:
        ok(act(ui, "select.none"))
        for index, box in enumerate(focus):
            ok(act(ui, "select.box", box=box, add=index > 0))
        ok(act(ui, "zoomToSelection"))
        ok(act(ui, "select.none"))
    ok(act(ui, "zoom", percent=percent))


def item(ui: Ui, name: str) -> dict[str, Any]:
    deadline = time.monotonic() + WAIT_S
    while True:
        found = [i for i in wtools.read(ui, title_of(ui)) if i.get("name") == name]
        if found:
            return dict(found[0])
        assert time.monotonic() < deadline, f"no item {name}"
        time.sleep(POLL_S)


def enabled(ui: Ui, action_id: str) -> bool:
    return declared(ui, action_id).get("enabled") is True


def points_in(ui: Ui, box: dict[str, Any]) -> list[dict[str, Any]]:
    inside = []
    for i in wtools.read(ui, title_of(ui)):
        if str(i.get("name", "")).startswith("flowPoint:") and i.get("visible", True):
            cx, cy = i["x"] + i["width"] // 2, i["y"] + i["height"] // 2
            if box["x"] <= cx <= box["x"] + box["width"] and box["y"] <= cy <= box["y"] + box["height"]:
                inside.append(dict(i))
    return inside


def drawn_chip(ui: Ui, box: str) -> dict[str, Any]:
    """The chip as drawn (`flowBoxBody`): the box's item is as wide as the box at this zoom, the chip
    only as wide as its words (a box's chip keeps its left edge, 47 a)."""
    delegate = item(ui, f"flowBox:{box}")
    for i in wtools.read(ui, title_of(ui)):
        if i.get("name") == "flowBoxBody" and i["x"] == delegate["x"] and i["y"] == delegate["y"]:
            return dict(i)
    raise AssertionError(f"no drawn chip for {box}")


def test_a_press_on_the_edge_of_a_chip_selects_it(ui: Ui, rig: Rig) -> None:
    """68 a: at 40% every part of the drawn chip takes the press: near each corner as well as the
    middle. Fails on the base: the hit rectangle is not the drawn one, so an edge press lands on
    empty map or a connection point."""
    zoom(ui, 40, (rig.a, rig.b, rig.c))
    chip = drawn_chip(ui, rig.a)
    for dx, dy in ((3, 3), (chip["width"] - 4, chip["height"] - 4), (chip["width"] // 2, chip["height"] // 2)):
        ok(act(ui, "select.none"))
        assert not enabled(ui, "flowEditor.delete")
        wtools.click(ui, title_of(ui), [chip["x"] + dx, chip["y"] + dy])
        deadline = time.monotonic() + WAIT_S
        while not enabled(ui, "flowEditor.delete"):
            assert time.monotonic() < deadline, f"a press at ({dx}, {dy}) on the chip selected nothing"
            time.sleep(POLL_S)


def test_a_drag_from_a_chip_moves_it(ui: Ui, rig: Rig) -> None:
    """68 a: a press and drag on a chip moves the box. Fails on the base when the press lands on
    a point or leader instead."""
    zoom(ui, 40, (rig.a, rig.b, rig.c))
    before = places(ui)[rig.a]
    chip = drawn_chip(ui, rig.a)
    start = [chip["x"] + chip["width"] - 4, chip["y"] + chip["height"] // 2]
    wtools.drag(ui, title_of(ui), start, [start[0] + 60, start[1] + 40])
    after = wait_places(ui, lambda got: got[rig.a] != before)[rig.a]
    assert after[0] > before[0] and after[1] > before[1], (before, after)


def test_a_press_on_a_chip_under_a_leader_selects_the_box_not_the_leader(ui: Ui, rig: Rig) -> None:
    """Contract 2.6 `hitOver`: no end handle, spine handle or line takes a press over a chip."""
    zoom(ui, 40, (rig.a, rig.b, rig.c))
    ok(act(ui, "select.none"))
    chip = item(ui, f"flowBox:{rig.b}")
    wtools.click(ui, title_of(ui), wtools.centre(chip))
    deadline = time.monotonic() + WAIT_S
    while not enabled(ui, "flowEditor.delete"):
        assert time.monotonic() < deadline, "the chip was not selected"
        time.sleep(POLL_S)
    leaders = [
        i for i in wtools.read(ui, title_of(ui))
        if str(i.get("name", "")).startswith("flowLeader:") and i.get("selected") is True
    ]
    assert leaders == [], leaders


def test_a_band_around_chips_selects_them_and_they_move_together(ui: Ui, rig: Rig) -> None:
    """67 a: below 60% one can multi-select (a band over empty map) and move the selection."""
    zoom(ui, 40, (rig.a, rig.b, rig.c))
    ok(act(ui, "select.none"))
    b, c = item(ui, f"flowBox:{rig.b}"), item(ui, f"flowBox:{rig.c}")
    x0 = min(b["x"], c["x"]) - 6
    y0 = min(b["y"], c["y"]) - 6
    x1 = max(b["x"] + b["width"], c["x"] + c["width"]) + 6
    y1 = max(b["y"] + b["height"], c["y"] + c["height"]) + 6
    wtools.drag(ui, title_of(ui), [x0, y0], [x1, y1])
    deadline = time.monotonic() + WAIT_S
    while not enabled(ui, "flowEditor.align"):
        assert time.monotonic() < deadline, "the band selected fewer than two boxes"
        time.sleep(POLL_S)
    before = places(ui)
    mid = wtools.centre(b)
    wtools.drag(ui, title_of(ui), mid, [mid[0] + 50, mid[1]])
    after = wait_places(ui, lambda got: got[rig.b] != before[rig.b])
    assert after[rig.b][0] > before[rig.b][0] and after[rig.c][0] > before[rig.c][0], (before, after)


def test_connection_points_are_drawn_only_at_60_percent_and_above(ui: Ui, rig: Rig) -> None:
    """68 a: at 100% a Tempo box shows its points; at 40% it shows none."""
    zoom(ui, 100)
    assert points_in(ui, item(ui, f"flowBox:{rig.a}")), "no point drawn at 100%"
    zoom(ui, 40, (rig.a, rig.b, rig.c))
    assert points_in(ui, item(ui, f"flowBox:{rig.a}")) == [], "a point is drawn at 40%"
    zoom(ui, 60)
    assert points_in(ui, item(ui, f"flowBox:{rig.a}")), "no point drawn at 60%"


def test_a_failed_gesture_says_why_on_the_status_bar(ui: Ui, rig: Rig) -> None:
    """71 a: a leader dragged from a box's point to a box that would make a loop is refused with
    today's sentence, and the status bar says it. (The QML half is tst_flow_drop_message.qml.)"""
    zoom(ui, 100)
    t2 = _box(ui, "tempo", after={"box": rig.a, "point": "short"})
    zoom(ui, 100, (rig.a, t2))
    box = item(ui, f"flowBox:{t2}")
    point = points_in(ui, box)
    assert point, "no output point on the second Tempo"
    target = item(ui, f"flowBox:{rig.a}")
    wtools.drag(ui, title_of(ui), wtools.centre(point[0]), wtools.centre(target))
    wait_status(ui, LOOP_REFUSED)


def test_a_disabled_action_says_nothing(ui: Ui, rig: Rig) -> None:
    """71 a: a disabled action (Delete with nothing selected) tells nothing: the status bar is
    as it was."""
    ok(act(ui, "select.none"))
    before = status_now(ui)
    ui.call("window.key", window=title_of(ui), keys="Delete")
    time.sleep(1)
    assert status_now(ui) == before
