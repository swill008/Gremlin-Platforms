# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""Leaders in the Binding Flow Editor, end to end (LEADERS-E2E; Spec: 16 S1, S2,
S8, S9, S20, S61, S68, S77-S82, S89, S93, S96, S97, S100; to-do 272 L1-L15 and
271 L6-L8; the contract `review/leaders/2026-12-25-leaders-contract.md`, sections
2.3 to 2.7 and Addendum A).

The program in test mode on a test copy, driven only through the control API:
the editor's declared ids (`flowEditor.leader.*`, `flowEditor.select.leader`,
`flowEditor.option.*`), `window.read`'s `flowEditor` chart (its `leaders` list,
contract 2.4), `bindings.get`, `profile.get {part: "xml"}`, `history.list`,
`profile.diff` and `settings.get`. Nothing here imports the program's code.

Each test is named for what the person sees; the decision it pins (L1-L15 of
todo-272.txt, the contract's words) is in its docstring.

Seams this file assumes (each one is read through ONE helper, so a change of
the contract is a one-line change here):
- `ids` arguments are a comma-separated string ("c1,c2"): `csv()` (Addendum A 1).
- The new leader's id is read by comparing the chart before and after the call
  (`drawn()`), because 2.5 gives no result field for `leader.draw`.
- The selected leaders are read from `window.read` with details: each
  `flowLeader:<id>` row gives its `selected` (13 S42; `selectionJson` of 2.4 is
  the editor's own property, not part of the chart): `selected_leaders()`.
- Gestures that need a pixel (snapping to the grid and to entities, L12; hover,
  L15) have no control API id: the ids take the numbers the drag would have
  snapped to. Their behaviour is pinned by `tst_flow_leaders.qml`, not here.
- The menu (L10, L11, L14) is MENUS' own QML test; here only the ids it calls
  are checked to be declared, and the effect of the calls it makes.

Every test fails on a build before leaders: `flowEditor.leader.draw` is declared
by no window and the chart has no `leaders`.
"""

from __future__ import annotations

import json
import time
import xml.etree.ElementTree as ET
from collections.abc import Iterator
from pathlib import Path
from typing import Any

import pytest
from parity_ui.harness import POLL_S, WAIT_S, Ui, exit_program, need

from .harness import STICK_ID, AnotherCopyOpen, Program

EDITOR = "Binding Flow Editor"
RUNNING = "The profile is running."
LOOP_REFUSED = "Not connected: that would make a loop without a Wait box."
TO_ITSELF = "Not connected: a box can't connect to itself."
ALREADY_FREE = "That end is already free."
NO_FORMAT = "Copy a leader's format first."
NO_OUTPUT = "End boxes have no output point."
DEFAULT_STYLE = {
    "weight": 15,
    "color": "",
    "outline": "solid",
    "head_start": "none",
    "head_end": "none",
}
KEY_PREFIX = "global/internal/flow-editor-leader-"

# A (the Tempo) left, B (short) and C (long) to its right, D (free box) far right.
PLACES = {"a": (400, 300), "b": (900, 200), "c": (900, 500), "d": (1400, 300)}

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

Answer = dict[str, Any]


# -- fixtures -----------------------------------------------------------------


@pytest.fixture(scope="module")
def program(tmp_path_factory: pytest.TempPathFactory) -> Iterator[Program]:
    started = Program(tmp_path_factory.mktemp("leaders-home"))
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
        # The Options defaults are program settings and outlive a test.
        for title in view.shown_titles():
            if EDITOR in title:
                view.act(title, "flowEditor.option.resetLeaderDefaults")
    finally:
        view.close_all()


class Rig:
    """The loaded profile: its file, the binding's start and the boxes by name."""

    def __init__(self, path: Path, start: str, boxes: dict[str, str]) -> None:
        self.path = path
        self.start = start
        self.boxes = boxes  # "a" Tempo, "b" on short, "c" on long, "d" free

    @property
    def a(self) -> str:
        return self.boxes["a"]

    @property
    def b(self) -> str:
        return self.boxes["b"]

    @property
    def c(self) -> str:
        return self.boxes["c"]

    @property
    def d(self) -> str:
        return self.boxes["d"]


@pytest.fixture
def rig(program: Program, ui: Ui, tmp_path: Path) -> Rig:
    """A profile with one binding (Test Stick Button 1): start -> Tempo A, B on
    A's short, C on A's long, and a free Map to vJoy box D no leader reaches."""
    path = tmp_path / "Leaders.xml"
    path.write_text(BASE, encoding="utf-8")
    need(program, "run.stop")
    if need(program, "state").get("unsaved"):
        need(program, "profile.save")
    need(program, "profile.load", path=str(path))
    mode = str(need(program, "state")["mode"])
    ui.call(
        "window.open",
        id="tools.bindingFlowEditor",
        args={"device": STICK_ID, "control": "button 1", "mode": mode},
    )
    title = editor_title(ui)
    added = ui.act(
        title, "flowEditor.binding.add", device=STICK_ID, control="button 1", mode=mode
    )
    assert added["ran"] is True, added
    start = str(added["result"]["binding"])
    a = _box(ui, "tempo")
    b = _box(ui, "map-to-vjoy", after={"box": a, "point": "short"})
    c = _box(ui, "map-to-vjoy", after={"box": a, "point": "long"})
    dropped = ui.act(title, "flowEditor.flow.insert", item="Map to vJoy", x=1400, y=300)
    assert dropped["ran"] is True, dropped
    d = str(dropped["result"]["box"])
    boxes = {"a": a, "b": b, "c": c, "d": d}
    for key in ("d", "c", "b", "a"):
        x, y = PLACES[key]
        moved = ui.act(title, "flowEditor.box.move", box=boxes[key], x=x, y=y)
        assert moved["ran"] is True, moved
    ui.act(title, "flowEditor.show.everything")
    need(program, "profile.save")
    return Rig(path, start, boxes)


# -- small helpers ------------------------------------------------------------


def editor_title(ui: Ui) -> str:
    deadline = time.monotonic() + WAIT_S
    while True:
        found = [t for t in ui.shown_titles() if EDITOR in t]
        if found:
            return found[0]
        assert time.monotonic() < deadline, f"no shown window titled '{EDITOR}'"
        time.sleep(POLL_S)


def _box(ui: Ui, kind: str, **args: Any) -> str:  # noqa: ANN401
    answer = ui.act(editor_title(ui), "flowEditor.box.add", kind=kind, **args)
    assert answer["ran"] is True and answer["result"].get("box"), answer
    return str(answer["result"]["box"])


def csv(*leader_ids: str) -> str:
    """An `ids` argument (Addendum A 1): one string, comma-separated."""
    return ",".join(leader_ids)


def act(ui: Ui, name: str, /, **args: Any) -> Answer:  # noqa: ANN401
    return dict(ui.act(editor_title(ui), f"flowEditor.{name}", **args))


def ok(answer: Answer) -> Answer:
    assert answer.get("ran") is True, answer
    return answer


def refused(answer: Answer, sentence: str | None = None) -> None:
    assert answer.get("ran") is False, answer
    if sentence is not None:
        assert answer == {"ran": False, "reason": sentence}, answer


def chart(ui: Ui) -> dict[str, Any]:
    answer = ui.call("window.read", window=editor_title(ui))
    assert "flowEditor" in answer, f"no flowEditor chart in the read: {list(answer)}"
    data = answer["flowEditor"]
    return dict(json.loads(data) if isinstance(data, str) else data)


def leaders(ui: Ui) -> dict[str, dict[str, Any]]:
    """The chart's leaders by id (contract 2.4)."""
    return {str(x["id"]): x for x in chart(ui)["leaders"]}


def leader(ui: Ui, leader_id: str) -> dict[str, Any]:
    found = leaders(ui)
    assert leader_id in found, f"no leader {leader_id} in {sorted(found)}"
    return found[leader_id]


def selected_leaders(ui: Ui) -> set[str]:
    """The ids of the selected leaders: the `flowLeader:<id>` rows of `window.read`
    with details whose `selected` is true (13 S42)."""
    items = ui.call("window.read", window=editor_title(ui), details=True)["items"]
    prefix = "flowLeader:"
    return {
        str(i["name"])[len(prefix):]
        for i in items
        if str(i.get("name", "")).startswith(prefix) and i.get("selected") is True
    }


def between(ui: Ui, box_from: str, box_to: str, point: str | None = None) -> str:
    """The id of the one leader from `box_from` (at `point`) to `box_to`."""
    found = [
        i
        for i, x in leaders(ui).items()
        if x["from"].get("box") == box_from
        and x["to"].get("box") == box_to
        and (point is None or x["from"].get("point") == point)
    ]
    assert len(found) == 1, (box_from, box_to, point, leaders(ui))
    return found[0]


def drawn(ui: Ui, **args: Any) -> tuple[Answer, str | None]:  # noqa: ANN401
    """`leader.draw`, and the id of the leader it made (None if none)."""
    before = set(leaders(ui))
    answer = act(ui, "leader.draw", **args)
    new = set(leaders(ui)) - before
    assert len(new) <= 1, new
    return answer, (next(iter(new)) if new else None)


def connections(program: Program, rig: Rig) -> list[dict[str, Any]]:
    """The model's connections (`bindings.get`): loose leaders are never in it."""
    return list(need(program, "bindings.get", id=rig.start)["connections"])


def style_of(ui: Ui, leader_id: str) -> dict[str, Any]:
    return dict(leader(ui, leader_id)["style"])


def history_count(program: Program) -> int:
    return len(need(program, "history.list", limit=500)["entries"])


def xml_root(program: Program) -> ET.Element:
    return ET.fromstring(str(need(program, "profile.get", part="xml")["xml"]))


def saved_connect(program: Program, leader_id: str) -> ET.Element:
    for element in xml_root(program).iter("connect"):
        if element.get("id") == leader_id:
            return element
    raise AssertionError(f"no <connect id={leader_id}> in the profile")


def loose_beside(ui: Ui, rig: Rig) -> str:
    """A loose leader from A's long point to empty map at (1000, 700)."""
    answer, new = drawn(
        ui, from_box=rig.a, from_point="long", to_x=1000, to_y=700
    )
    ok(answer)
    assert new is not None
    return new


# -- L5: draw by dragging from a point ----------------------------------------


def test_drawing_from_an_output_point_to_a_box_makes_a_connection(
    ui: Ui, program: Program, rig: Rig
) -> None:
    """L5 a (86): the drag from a point, let go on a box, makes a leader that IS a
    connection (same id, the Run follows it, next in the point's order); one Undo
    takes it away. A leader with both ends on points is a connection (contract,
    Words)."""
    before = len(connections(program, rig))
    answer, new = drawn(ui, from_box=rig.a, from_point="short", to_box=rig.d)
    ok(answer)
    assert new is not None
    made = leader(ui, new)
    assert made["from"] == {"box": rig.a, "point": "short"}, made
    assert made["to"] == {"box": rig.d}, made
    assert made["loose"] is False and made["order"] == 2, made
    assert len(connections(program, rig)) == before + 1
    ok(act(ui, "undo"))
    assert new not in leaders(ui)
    assert len(connections(program, rig)) == before


def test_letting_go_on_empty_map_draws_a_loose_leader_with_a_free_end(
    ui: Ui, program: Program, rig: Rig
) -> None:
    """L2 a, L5 a: let go on empty map and the end stays free where it was let go,
    drawn loose; it is layout only, so the model has no new connection (L6)."""
    before = connections(program, rig)
    answer, new = drawn(ui, from_box=rig.a, from_point="long", to_x=1000, to_y=700)
    ok(answer)
    assert new is not None
    made = leader(ui, new)
    assert made["from"] == {"box": rig.a, "point": "long"}, made
    assert made["to"] == {"x": 1000, "y": 700}, made
    assert made["loose"] is True and made["order"] is None, made
    assert connections(program, rig) == before


def test_a_leader_can_start_on_empty_map_and_end_on_a_box(
    ui: Ui, program: Program, rig: Rig
) -> None:
    """L2, L5: "freely draw on the map": a free output end with its input end on a
    box (one box end at least) is a loose leader."""
    before = connections(program, rig)
    answer, new = drawn(ui, from_x=100, from_y=700, to_box=rig.d)
    ok(answer)
    assert new is not None
    made = leader(ui, new)
    assert made["from"] == {"x": 100, "y": 700}, made
    assert made["to"] == {"box": rig.d} and made["loose"] is True, made
    assert connections(program, rig) == before


def test_a_leader_with_no_box_at_either_end_is_refused(
    ui: Ui, program: Program, rig: Rig
) -> None:
    """Contract 2.5: `leader.draw` needs one box end at least; nothing is made."""
    before = leaders(ui)
    refused(act(ui, "leader.draw", from_x=100, from_y=700, to_x=300, to_y=700))
    assert leaders(ui) == before


def test_an_end_box_has_no_output_point_to_draw_from(
    ui: Ui, program: Program, rig: Rig
) -> None:
    """L5, answer 87 a: an end box sends to a device and draws no output point;
    the status bar sentence is "End boxes have no output point."."""
    before = leaders(ui)
    refused(act(ui, "leader.draw", from_box=rig.b, to_box=rig.d), NO_OUTPUT)
    assert leaders(ui) == before


def test_a_refused_drop_leaves_the_end_free_where_it_was_let_go(
    ui: Ui, program: Program, rig: Rig
) -> None:
    """L5 / answer 88 a, 16 S80: dropping on a point that does not fit is refused
    with today's sentence, the leader is still made and its end stays free at the
    drop place; the model gets no connection."""
    second = _box(ui, "tempo", after={"box": rig.a, "point": "short"})
    before = connections(program, rig)
    answer, new = drawn(
        ui, from_box=second, from_point="short", to_box=rig.a, to_x=300, to_y=900
    )
    refused(answer, LOOP_REFUSED)
    assert new is not None
    made = leader(ui, new)
    assert made["to"] == {"x": 300, "y": 900} and made["loose"] is True, made
    assert connections(program, rig) == before


# -- L2 / L3: detach, reattach, move an end ------------------------------------


def test_detaching_an_end_makes_the_connection_a_loose_leader_and_undo_puts_it_back(
    ui: Ui, program: Program, rig: Rig
) -> None:
    """L2 a, L3 a: "Detach Input End" (an end dragged off a point) turns the
    connection into a loose leader: the box stays, the model loses the
    connection, the free end lands off its point; one Undo reattaches it."""
    line = between(ui, rig.a, rig.c, "long")
    before = len(connections(program, rig))
    ok(act(ui, "leader.detach", id=line, end="input"))
    after = leader(ui, line)
    assert after["loose"] is True and after["from"]["box"] == rig.a, after
    assert set(after["to"]) == {"x", "y"}, after
    assert len(connections(program, rig)) == before - 1
    ok(act(ui, "undo"))
    assert leader(ui, line)["loose"] is False
    assert len(connections(program, rig)) == before


def test_detaching_the_output_end_leaves_the_input_end_on_its_box(
    ui: Ui, program: Program, rig: Rig
) -> None:
    """L3 a, L10: "Detach Output End" frees the output end only."""
    line = between(ui, rig.a, rig.b, "short")
    ok(act(ui, "leader.detach", id=line, end="output"))
    after = leader(ui, line)
    assert set(after["from"]) == {"x", "y"} and after["to"] == {"box": rig.b}, after


def test_detaching_a_free_end_or_an_unknown_leader_says_why(
    ui: Ui, program: Program, rig: Rig
) -> None:
    """Contract 2.5, status bar words: "That end is already free." and "No leader
    is named c9999.". Nothing changes."""
    line = loose_beside(ui, rig)
    before = leaders(ui)
    refused(act(ui, "leader.detach", id=line, end="input"), ALREADY_FREE)
    refused(
        act(ui, "leader.detach", id="c9999", end="input"), "No leader is named c9999."
    )
    assert leaders(ui) == before


def test_reconnecting_a_free_end_to_a_box_connects_it_again(
    ui: Ui, program: Program, rig: Rig
) -> None:
    """L2, L14: dragging a free end onto a box (or the menu's reconnect) attaches
    it when it fits; the connection is back in the model."""
    line = between(ui, rig.a, rig.c, "long")
    before = len(connections(program, rig))
    ok(act(ui, "leader.detach", id=line, end="input"))
    ok(act(ui, "leader.reconnect", id=line, end="input", box=rig.c))
    assert leader(ui, line)["loose"] is False
    assert leader(ui, line)["to"] == {"box": rig.c}
    assert len(connections(program, rig)) == before


def test_reconnect_that_does_not_fit_leaves_the_end_where_it_was(
    ui: Ui, program: Program, rig: Rig
) -> None:
    """Contract 2.3 `attach_end`: a refused menu row leaves the end as it was (no
    `x, y`); a refused drag (with `x, y`) leaves it free there. Both answer the
    sentence."""
    second = _box(ui, "tempo", after={"box": rig.a, "point": "short"})
    line = between(ui, rig.a, second, "short")
    ok(act(ui, "leader.detach", id=line, end="output"))
    # Output end: reattaching it to `second`, the box its input end is on, is refused
    # with today's check_connection sentence (contract 2.5, 16 S80).
    other = leader(ui, line)
    refused(
        act(ui, "leader.reconnect", id=line, end="output", box=second, point="short"),
        TO_ITSELF,
    )
    assert leader(ui, line)["from"] == other["from"]
    refused(
        act(
            ui,
            "leader.reconnect",
            id=line,
            end="output",
            box=second,
            point="short",
            x=222,
            y=640,
        ),
        TO_ITSELF,
    )
    assert leader(ui, line)["from"] == {"x": 222, "y": 640}
    assert leader(ui, line)["loose"] is True


def test_reconnecting_an_output_end_with_no_point_picks_the_first_point_that_fits(
    ui: Ui, program: Program, rig: Rig
) -> None:
    """L14 a, contract 2.3 (`fitting_point`): "Reconnect to This Box" on a leader
    whose output end is free attaches it to the box's first point that fits.
    A Tempo's first point is short. An end box has no output point."""
    answer, new = drawn(ui, from_x=100, from_y=700, to_box=rig.d)
    ok(answer)
    assert new is not None
    refused(act(ui, "leader.reconnect", id=new, end="output", box=rig.b), NO_OUTPUT)
    ok(act(ui, "leader.reconnect", id=new, end="output", box=rig.a))
    made = leader(ui, new)
    assert made["from"] == {"box": rig.a, "point": "short"}, made
    assert made["loose"] is False, made


def test_moving_a_free_end_moves_it_and_dragging_an_attached_end_off_detaches_it(
    ui: Ui, program: Program, rig: Rig
) -> None:
    """L2 a: a free end moves where it is let go (one Move step); an attached end
    let go on empty map is detached there (a Wiring step, the model loses the
    connection)."""
    free = loose_beside(ui, rig)
    ok(act(ui, "leader.moveEnd", id=free, end="input", x=1100, y=760))
    assert leader(ui, free)["to"] == {"x": 1100, "y": 760}
    line = between(ui, rig.a, rig.c, "long")
    before = len(connections(program, rig))
    ok(act(ui, "leader.moveEnd", id=line, end="input", x=1200, y=620))
    after = leader(ui, line)
    assert after["to"] == {"x": 1200, "y": 620} and after["loose"] is True, after
    assert len(connections(program, rig)) == before - 1


# -- L3: boxes move, leaders follow; L1: boxes sit where put -------------------


def test_moving_a_box_keeps_its_leaders_attached_and_its_spines_where_they_are(
    ui: Ui, program: Program, rig: Rig
) -> None:
    """L3 a: a moved box's leaders follow it and nothing disconnects; a spine is a
    place on the map, so it stays where the person put it."""
    line = between(ui, rig.a, rig.b, "short")
    ok(act(ui, "leader.spine.add", id=line, segment=0, shape="straight", x=640, y=420))
    before = connections(program, rig)
    ok(act(ui, "box.move", box=rig.b, x=1000, y=260))
    after = leader(ui, line)
    assert after["loose"] is False and after["to"] == {"box": rig.b}, after
    assert after["spines"] == [{"x": 640, "y": 420, "shape": "straight"}], after
    assert connections(program, rig) == before


def test_tidy_moves_boxes_only_and_leaves_spines_and_free_ends_alone(
    ui: Ui, program: Program, rig: Rig
) -> None:
    """L1 a (S100, decided in the contract): Tidy Everything is the on-demand
    arrange and moves boxes only; spines and free ends stay where put."""
    line = between(ui, rig.a, rig.b, "short")
    ok(act(ui, "leader.spine.add", id=line, segment=0, shape="curved", x=640, y=420))
    free = loose_beside(ui, rig)
    spines = leader(ui, line)["spines"]
    end = leader(ui, free)["to"]
    ok(act(ui, "tidy.everything"))
    assert leader(ui, line)["spines"] == spines
    assert leader(ui, free)["to"] == end


def test_a_leader_gesture_saves_the_places_of_its_end_boxes(
    ui: Ui, program: Program, rig: Rig
) -> None:
    """L1 a, 16 S96 (contract 2.5): a leader gesture saves the drawn place of the
    end boxes that have none, in the same step, so they never reflow under the
    leader's spines."""
    ok(act(ui, "leader.spine.add", id=between(ui, rig.a, rig.c, "long"), segment=0,
           shape="straight", x=700, y=640))
    placed = {
        str(b["id"]): b.get("place")
        for b in need(program, "bindings.get", id=rig.start)["boxes"]
    }
    assert placed[rig.a] is not None and placed[rig.c] is not None, placed


# -- L4: spines and per-leader style --------------------------------------------


def test_add_straight_spine_splits_the_segment_and_both_halves_are_straight(
    ui: Ui, program: Program, rig: Rig
) -> None:
    """L4, L10: "Add Straight Spine" puts a spine at the chosen place and both
    halves of the split segment get the shape (decided in the contract)."""
    line = between(ui, rig.a, rig.b, "short")
    assert leader(ui, line)["first"] == "right-angle", "right-angle is the default"
    ok(act(ui, "leader.spine.add", id=line, segment=0, shape="straight", x=640, y=420))
    made = leader(ui, line)
    assert made["first"] == "straight", made
    assert made["spines"] == [{"x": 640, "y": 420, "shape": "straight"}], made


def test_add_curved_spine_on_a_later_segment_curves_only_that_segment(
    ui: Ui, program: Program, rig: Rig
) -> None:
    """L4, L10: a second spine added on segment 1 curves both halves of that
    segment (the first spine's and the new one's), and the first segment stays."""
    line = between(ui, rig.a, rig.b, "short")
    ok(act(ui, "leader.spine.add", id=line, segment=0, shape="straight", x=640, y=420))
    ok(act(ui, "leader.spine.add", id=line, segment=1, shape="curved", x=780, y=300))
    made = leader(ui, line)
    assert made["first"] == "straight", made
    assert [s["shape"] for s in made["spines"]] == ["curved", "curved"], made
    assert [(s["x"], s["y"]) for s in made["spines"]] == [(640, 420), (780, 300)]


def test_a_spine_moves_and_deletes_and_a_missing_one_says_so(
    ui: Ui, program: Program, rig: Rig
) -> None:
    """L4, L10: Move Spine (one Move step), Delete Spine, and "That leader has no
    spine 3." for an index it doesn't have."""
    line = between(ui, rig.a, rig.b, "short")
    ok(act(ui, "leader.spine.add", id=line, segment=0, shape="straight", x=640, y=420))
    ok(act(ui, "leader.spine.move", id=line, index=0, x=660, y=440))
    assert leader(ui, line)["spines"][0]["x"] == 660
    refused(
        act(ui, "leader.spine.delete", id=line, index=3), "That leader has no spine 3."
    )
    ok(act(ui, "leader.spine.delete", id=line, index=0))
    assert leader(ui, line)["spines"] == []


def test_clear_all_spines_clears_the_named_leaders_and_the_selected_one(
    ui: Ui, program: Program, rig: Rig
) -> None:
    """L10 "Clear All Spines": `ids` is a comma-separated string (Addendum A 1);
    left out it is the selected leaders."""
    one = between(ui, rig.a, rig.b, "short")
    two = between(ui, rig.a, rig.c, "long")
    for line, y in ((one, 420), (two, 600)):
        ok(act(ui, "leader.spine.add", id=line, segment=0, shape="straight", x=640, y=y))
    ok(act(ui, "leader.spine.clear", ids=csv(one)))
    assert leader(ui, one)["spines"] == []
    assert len(leader(ui, two)["spines"]) == 1
    ok(act(ui, "select.leader", id=two))
    ok(act(ui, "leader.spine.clear"))
    assert leader(ui, two)["spines"] == []


def test_this_segment_and_all_segments_change_the_shape(
    ui: Ui, program: Program, rig: Rig
) -> None:
    """L10 "This Segment" / "All Segments" > Curved / Straight / Right-Angle:
    `segment` is the index, -1 is all."""
    line = between(ui, rig.a, rig.b, "short")
    ok(act(ui, "leader.spine.add", id=line, segment=0, shape="straight", x=640, y=420))
    ok(act(ui, "leader.segment", id=line, segment=1, shape="curved"))
    made = leader(ui, line)
    assert made["first"] == "straight" and made["spines"][0]["shape"] == "curved", made
    ok(act(ui, "leader.segment", id=line, segment=-1, shape="right-angle"))
    made = leader(ui, line)
    assert made["first"] == "right-angle", made
    assert made["spines"][0]["shape"] == "right-angle", made


def test_color_weight_outline_and_arrowheads_are_per_leader(
    ui: Ui, program: Program, rig: Rig
) -> None:
    """L4 a (77 a): style is per leader, set by right-click; the other leaders keep
    theirs. One call is one Undo step and Undo puts the old style back."""
    line = between(ui, rig.a, rig.b, "short")
    other = between(ui, rig.a, rig.c, "long")
    assert style_of(ui, line) == DEFAULT_STYLE
    ok(
        act(
            ui,
            "leader.style",
            ids=csv(line),
            weight=25,
            color="#ffa500",
            outline="dashed",
            head_start="hollow",
            head_end="solid",
        )
    )
    assert style_of(ui, line) == {
        "weight": 25,
        "color": "#ffa500",
        "outline": "dashed",
        "head_start": "hollow",
        "head_end": "solid",
    }
    assert style_of(ui, other) == DEFAULT_STYLE
    ok(act(ui, "undo"))
    assert style_of(ui, line) == DEFAULT_STYLE


def test_style_goes_to_every_named_leader_and_swap_heads_swaps_each(
    ui: Ui, program: Program, rig: Rig
) -> None:
    """L10 (Arrowheads > Swap Heads): `ids` "c1,c2" styles both; Swap Heads swaps
    start and end on each."""
    one = between(ui, rig.a, rig.b, "short")
    two = between(ui, rig.a, rig.c, "long")
    ok(act(ui, "leader.style", ids=csv(one, two), head_end="solid", weight=30))
    for line in (one, two):
        assert style_of(ui, line)["head_end"] == "solid"
        assert style_of(ui, line)["weight"] == 30
    ok(act(ui, "leader.swapHeads", ids=csv(one, two)))
    for line in (one, two):
        now = style_of(ui, line)
        assert (now["head_start"], now["head_end"]) == ("solid", "none"), now


def test_style_with_no_ids_goes_to_the_selected_leader(
    ui: Ui, program: Program, rig: Rig
) -> None:
    """Contract 2.5: `ids?` defaults to the selected leaders; a leader click selects
    it (L15), shown in the selection."""
    line = between(ui, rig.a, rig.b, "short")
    other = between(ui, rig.a, rig.c, "long")
    ok(act(ui, "select.leader", id=line))
    assert selected_leaders(ui) == {line}, selected_leaders(ui)
    ok(act(ui, "leader.style", outline="dotted"))
    assert style_of(ui, line)["outline"] == "dotted"
    assert style_of(ui, other)["outline"] == "solid"


# -- L13: copy and paste format -------------------------------------------------


def test_paste_format_before_copy_says_copy_one_first(
    ui: Ui, program: Program, rig: Rig
) -> None:
    """L13 a (Ctrl+Alt+V): with no format held the answer is "Copy a leader's
    format first." and nothing changes."""
    line = between(ui, rig.a, rig.b, "short")
    refused(act(ui, "leader.pasteFormat", ids=csv(line)), NO_FORMAT)
    assert style_of(ui, line) == DEFAULT_STYLE


def test_copy_format_and_paste_format_carry_the_look_but_not_the_spines(
    ui: Ui, program: Program, rig: Rig
) -> None:
    """L13 a (Ctrl+Alt+C / Ctrl+Alt+V): weight, color, outline, arrowheads and the
    first segment's shape are copied; the target's spines are not touched."""
    source = between(ui, rig.a, rig.b, "short")
    target = between(ui, rig.a, rig.c, "long")
    ok(act(ui, "leader.spine.add", id=source, segment=0, shape="curved", x=640, y=420))
    ok(
        act(ui, "leader.spine.add", id=target, segment=0, shape="straight", x=640, y=600)
    )
    ok(act(ui, "leader.style", ids=csv(source), weight=20, color="#00ff00",
           outline="dotted", head_end="hollow"))
    ok(act(ui, "leader.copyFormat", id=source))
    ok(act(ui, "leader.pasteFormat", ids=csv(target)))
    got = leader(ui, target)
    assert got["style"] == style_of(ui, source), got
    assert got["first"] == "curved", got
    assert got["spines"] == [{"x": 640, "y": 600, "shape": "straight"}], got
    ok(act(ui, "undo"))
    assert style_of(ui, target) == DEFAULT_STYLE


# -- Options defaults ----------------------------------------------------------


def setting(program: Program, name: str) -> Any:  # noqa: ANN401
    return need(program, "settings.get", key=KEY_PREFIX + name)["value"]


def test_options_leader_defaults_are_stamped_into_new_leaders_only(
    ui: Ui, program: Program, rig: Rig
) -> None:
    """L4 a (defaults in Options): Options > Leader Defaults sets the program's
    defaults; a leader made after has them, the leaders already there keep theirs;
    Reset Leader Defaults puts back right-angle, weight 15, theme colour, solid,
    no arrowheads (contract 2.6). No Undo step, nothing in the profile."""
    assert setting(program, "shape") == "right-angle"
    assert setting(program, "weight") == 15
    old = between(ui, rig.a, rig.b, "short")
    ok(act(ui, "option.leaderDefault", key="flow-editor-leader-weight", value=25))
    ok(act(ui, "option.leaderDefault", key="flow-editor-leader-shape", value="straight"))
    ok(act(ui, "option.leaderDefault", key="flow-editor-leader-head-end", value="solid"))
    assert setting(program, "weight") == 25
    answer, new = drawn(ui, from_box=rig.a, from_point="short", to_box=rig.d)
    ok(answer)
    assert new is not None
    assert leader(ui, new)["style"]["weight"] == 25
    assert leader(ui, new)["style"]["head_end"] == "solid"
    assert leader(ui, new)["first"] == "straight"
    assert style_of(ui, old) == DEFAULT_STYLE
    ok(act(ui, "option.resetLeaderDefaults"))
    assert setting(program, "weight") == 15
    assert setting(program, "shape") == "right-angle"
    assert setting(program, "head-end") == "none"


# -- L15: select, Delete -------------------------------------------------------


def test_delete_removes_the_selected_spine_first_then_the_leader(
    ui: Ui, program: Program, rig: Rig
) -> None:
    """L15 a (16 S82): with a spine selected Delete deletes the spine only; with the
    leader selected it deletes the leader (an attached one is disconnected: the
    box stays)."""
    line = between(ui, rig.a, rig.b, "short")
    before = len(connections(program, rig))
    ok(act(ui, "leader.spine.add", id=line, segment=0, shape="straight", x=640, y=420))
    ok(act(ui, "select.leader", id=line, spine=0))
    assert selected_leaders(ui) == {line}, selected_leaders(ui)
    ok(act(ui, "delete"))
    assert leader(ui, line)["spines"] == []
    assert line in leaders(ui), "Delete with a spine selected keeps the leader"
    ok(act(ui, "select.leader", id=line, spine=-1))
    assert selected_leaders(ui) == {line}, selected_leaders(ui)
    ok(act(ui, "delete"))
    assert line not in leaders(ui)
    assert len(connections(program, rig)) == before - 1
    assert any(b["id"] == rig.b for b in chart(ui)["boxes"]), "the box stays"


def test_delete_leader_takes_a_loose_leader_and_several_at_once(
    ui: Ui, program: Program, rig: Rig
) -> None:
    """S8, L10 "Delete Leader": `ids` "c1,c2" deletes both in one Undo step (a loose
    one is removed, an attached one is disconnected); Undo brings both back."""
    free = loose_beside(ui, rig)
    line = between(ui, rig.a, rig.c, "long")
    ok(act(ui, "leader.delete", ids=csv(free, line)))
    assert free not in leaders(ui) and line not in leaders(ui)
    ok(act(ui, "undo"))
    assert free in leaders(ui) and line in leaders(ui)


def test_deleting_a_box_takes_the_loose_leaders_attached_to_it(
    ui: Ui, program: Program, rig: Rig
) -> None:
    """S9 (contract 1, `delete_boxes`): a box's delete also deletes the leaders
    attached to it, a loose one too, in the same step."""
    answer, new = drawn(ui, from_x=100, from_y=700, to_box=rig.d)
    ok(answer)
    assert new is not None
    ok(act(ui, "select.box", box=rig.d))
    ok(act(ui, "delete"))
    assert new not in leaders(ui)
    ok(act(ui, "undo"))
    assert new in leaders(ui)


# -- L6, L7: a loose leader does nothing; Health names it ------------------------


def test_the_run_ignores_a_loose_leader_and_follows_it_once_attached(
    ui: Ui, program: Program, rig: Rig
) -> None:
    """L6 a, L7 a: a free-ended leader carries nothing: with the start's leader
    detached a press does nothing; reattached, it presses vJoy button 7 again."""
    row = need(
        program,
        "bindings.add",
        device=STICK_ID,
        input={"type": "button", "id": 4},
        mode="Default",
        action={
            "type": "map-to-vjoy",
            "settings": {"vjoy-device-id": 1, "vjoy-input-id": 7},
        },
    )
    box = str(row["box"])
    start = str(
        need(
            program,
            "bindings.list",
            device=STICK_ID,
            input={"type": "button", "id": 4},
        )["bindings"][0]["id"]
    )
    ui.act(editor_title(ui), "flowEditor.show.everything")
    line = between(ui, start, box)
    ok(act(ui, "leader.detach", id=line, end="input"))
    need(program, "run.start")
    program.send("button", 4, True)
    held = need(program, "test.read_outputs")["vjoy"]["1"]["buttons"]
    assert 7 not in held, held
    program.send("button", 4, False)
    need(program, "run.stop")
    ok(act(ui, "leader.reconnect", id=line, end="input", box=box))
    need(program, "run.start")
    program.send("button", 4, True)
    assert 7 in need(program, "test.read_outputs")["vjoy"]["1"]["buttons"]
    program.send("button", 4, False)


def test_health_names_each_loose_leader(
    ui: Ui, program: Program, rig: Rig
) -> None:
    """L7 a (contract 1, `doctor_profile`): Health has a line per loose leader; with
    none there is no such line. Save just saves (L7)."""
    quiet = json.dumps(need(program, "health.list")).lower()
    loose_beside(ui, rig)
    named = json.dumps(need(program, "health.list")).lower()
    assert "leader" in named and "leader" not in quiet, (quiet, named)
    need(program, "profile.save")


# -- the saved form, History and the compare (S97) -------------------------------


def test_a_look_is_saved_in_the_connect_with_only_what_differs(
    ui: Ui, program: Program, rig: Rig
) -> None:
    """Contract 2.2: a default look writes no `<look>`; a changed one writes only
    the attributes that differ and its `<spine>` children; a loose leader is in
    the profile's `<leaders>` section with its free end as `in-x`/`in-y`."""
    line = between(ui, rig.a, rig.b, "short")
    need(program, "profile.save")
    assert saved_connect(program, line).find("look") is None
    ok(act(ui, "leader.spine.add", id=line, segment=0, shape="straight", x=640, y=420))
    ok(act(ui, "leader.style", ids=csv(line), weight=20, color="#ffa500",
           outline="dashed", head_end="solid"))
    need(program, "profile.save")
    look = saved_connect(program, line).find("look")
    assert look is not None
    assert look.attrib == {
        "shape": "straight",
        "weight": "20",
        "color": "#ffa500",
        "outline": "dashed",
        "head-end": "solid",
    }, look.attrib
    spine = look.find("spine")
    assert spine is not None
    assert spine.attrib == {"x": "640", "y": "420", "shape": "straight"}
    free = loose_beside(ui, rig)
    need(program, "profile.save")
    section = xml_root(program).find("leaders")
    assert section is not None
    mine = [x for x in section if x.get("id") == free]
    assert len(mine) == 1 and mine[0].attrib["in-x"] == "1000", ET.tostring(section)
    assert mine[0].attrib["from"] == rig.a and mine[0].attrib["point"] == "long"


def test_looks_spines_and_loose_leaders_make_no_history_entry_and_no_difference(
    ui: Ui, program: Program, rig: Rig, tmp_path: Path
) -> None:
    """S97 (contract 2.2): a look, a spine or a loose leader is layout: saving adds
    no History entry and `profile.diff` against the file saved before names no
    difference. Attaching or detaching a leader changes a `<connect>`, so it does
    (checked last: History gets an entry)."""
    before_file = tmp_path / "before.xml"
    need(program, "profile.save")
    before_file.write_bytes(rig.path.read_bytes())
    entries = history_count(program)
    line = between(ui, rig.a, rig.b, "short")
    ok(act(ui, "leader.spine.add", id=line, segment=0, shape="curved", x=640, y=420))
    ok(act(ui, "leader.style", ids=csv(line), weight=30, color="#112233"))
    loose_beside(ui, rig)
    need(program, "profile.save")
    assert rig.path.read_bytes() != before_file.read_bytes(), "the look is in the file"
    diff = need(program, "profile.diff", a=str(before_file), b="open")
    assert diff["differences"] == [], diff
    assert history_count(program) == entries, "a look wrote History"
    ok(act(ui, "leader.detach", id=between(ui, rig.a, rig.c, "long"), end="input"))
    need(program, "profile.save")
    # A save that changes an input writes that input's entry and the save's own one.
    assert history_count(program) > entries, "a detach is wiring"


def test_a_saved_look_and_loose_leader_come_back_when_the_profile_is_loaded(
    ui: Ui, program: Program, rig: Rig
) -> None:
    """Contract 2.2 (a loose leader travels with the whole profile: file, load):
    save, load again, reopen the editor: the same leaders with the same look."""
    line = between(ui, rig.a, rig.b, "short")
    ok(act(ui, "leader.spine.add", id=line, segment=0, shape="straight", x=640, y=420))
    ok(act(ui, "leader.style", ids=csv(line), weight=25, outline="dotted"))
    free = loose_beside(ui, rig)
    want = {k: v for k, v in leaders(ui).items() if k in (line, free)}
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
    got = {k: v for k, v in leaders(ui).items() if k in (line, free)}
    assert got == want


# -- running (S92, S93) ---------------------------------------------------------


def test_while_the_profile_runs_looks_and_loose_leaders_work_and_wiring_is_refused(
    ui: Ui, program: Program, rig: Rig
) -> None:
    """S93 (contract 2.3): anything that adds or removes a `<connect>` answers "The
    profile is running." and changes nothing; looks, spines and loose-only changes
    work."""
    line = between(ui, rig.a, rig.b, "short")
    free = loose_beside(ui, rig)
    need(program, "run.start")
    before = len(connections(program, rig))
    refused(act(ui, "leader.draw", from_box=rig.a, from_point="short", to_box=rig.d), RUNNING)
    refused(act(ui, "leader.detach", id=line, end="input"), RUNNING)
    refused(act(ui, "leader.reconnect", id=free, end="input", box=rig.c), RUNNING)
    assert len(connections(program, rig)) == before
    ok(act(ui, "leader.style", ids=csv(line), weight=40))
    ok(act(ui, "leader.spine.add", id=line, segment=0, shape="straight", x=640, y=420))
    ok(act(ui, "leader.moveEnd", id=free, end="input", x=1100, y=760))
    ok(act(ui, "leader.delete", ids=csv(free)))
    need(program, "run.stop")


# -- the declared ids ------------------------------------------------------------

DECLARED = (
    "leader.draw leader.detach leader.reconnect leader.moveEnd leader.spine.add "
    "leader.spine.move leader.spine.delete leader.spine.clear leader.segment "
    "leader.style leader.swapHeads leader.delete select.leader leader.copyFormat "
    "leader.pasteFormat option.leaderDefault option.resetLeaderDefaults "
    "connection.moveEarlier connection.moveLater connection.fromSetup"
).split()
REPLACED = ["connection.add", "connection.delete", "select.connection"]


def test_the_editor_declares_the_leader_ids_and_not_the_replaced_ones(
    ui: Ui, program: Program, rig: Rig
) -> None:
    """Contract 2.5: the leader ids are declared; `connection.add`,
    `connection.delete` and `select.connection` are replaced by `leader.draw`,
    `leader.delete` and `select.leader`; Move Earlier / Later / From Setup stay."""
    declared = {a["id"] for a in ui.actions(editor_title(ui))}
    missing = [i for i in DECLARED if f"flowEditor.{i}" not in declared]
    assert not missing, missing
    gone = [i for i in REPLACED if f"flowEditor.{i}" in declared]
    assert not gone, gone


def test_an_unknown_leader_is_named_in_the_refusal(
    ui: Ui, program: Program, rig: Rig
) -> None:
    """Contract 2.5 status bar words: "No leader is named c9999."."""
    refused(act(ui, "select.leader", id="c9999"))
    refused(act(ui, "leader.delete", ids="c9999"), "No leader is named c9999.")
