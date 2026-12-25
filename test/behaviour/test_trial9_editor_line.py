# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""Trial 9's editor lines (B1-B8, C5, C6, C8, C10, D6 of review/TRIAL9-WHAT-TO-CHECK.md)
that the control API can drive and no e2e test had yet (e2e3c, part 2).

The program in test mode on a test copy, driven only through the control API and the
declared ids of `qml/flow_actions.js`; the chart is read through the one seam `chart()`
(`window.read`'s `flowEditor` key, merged at de823f331), the status bar and the Setup
list as named items (`flowStatus*`). Nothing here imports the program's code.

The chart's two shapes. At de823f331 the chart has bands (`lanes[].bindings`,
`lanes[].inherited`); the no-bands build (nbcore) has top-level `bindings`, `modes[]`.
`bindings_of()` and `chip_of()` read either, so these tests run on both.

  B1  a gate moves like any item, keeps its place after the editor is closed and
      opened again, and Tidy Everything and Align take gates in.
  B2  nothing moves by itself: a new binding or an edit leaves every other item put.
  B3  a control dropped on empty chart is a free control box that is kept in the
      profile and becomes a binding with its first connection.
  B4  an Action Library row dropped on a control's box, or on empty chart, inserts it.
  B5  the status bar names the newest press or release of a running profile.
  B8  View > Fade Highlights is a declared on/off row that reads back.
  C5  every place is a world point; a move stores the drawn point (a gate's is
      measured from its control box).
  C6  a press of a control whose paths lie far apart zooms out and stays; paths that
      fit change no zoom.
  C8  the inherited chip reads "<controls> · inherited from <mode>" (the CORRECTED
      line: not "inherits from") and is one movable item.
  C10 the canvas reaches every item (`bounds` holds them all).
  D6  moving a guide works while the Run is going, and writes no History line.

Not drivable (a person or QML, with the reason, in coverage.md): B6 (a lit Setup row is
a colour), B7 (the axis Significance rule is QML, and its "nothing" half needs a wait),
B9-B11 (wheel and menus at the pointer, sharpness), C1 (pan with the hand pointer).

Needs: nothing NOT YET MERGED; every id used is on de823f331. C8's "first among that
mode's rows" and the mode tag are NOT YET BUILT (nbcore) and are not asserted here.
"""

from __future__ import annotations

import json
import re
import time
from collections.abc import Iterator
from pathlib import Path
from typing import Any

import pytest
from parity_ui.harness import POLL_S, WAIT_S, Item, Ui, exit_program, need

from .harness import STICK_ID, AnotherCopyOpen, Program

EDITOR = "Binding Flow Editor"
RUNNING = "The profile is running."
GATE_AWAY = (230, 20)  # a gate's saved place: from its control box (13 S125)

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


# -- fixtures -----------------------------------------------------------------


@pytest.fixture(scope="module")
def program(tmp_path_factory: pytest.TempPathFactory) -> Iterator[Program]:
    started = Program(tmp_path_factory.mktemp("trial9-editor-line-home"))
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


@pytest.fixture
def base(program: Program, tmp_path: Path) -> Path:
    path = tmp_path / "Trial9 Editor.xml"
    path.write_text(BASE, encoding="utf-8")
    need(program, "run.stop")
    if need(program, "state").get("unsaved"):
        need(program, "profile.save")
    need(program, "profile.load", path=str(path))
    return path


def add_binding(
    program: Program, number: int, out: int, action: str = "map-to-vjoy"
) -> str:
    """A binding of the Test Stick's button `number` -> vJoy 1 button `out`; the
    box's id. A control's later bindings go after its first."""
    made = need(
        program,
        "bindings.add",
        device=STICK_ID,
        input={"type": "button", "id": number},
        mode=str(need(program, "state")["mode"]),
        action={
            "type": action,
            "settings": {"vjoy-device-id": 1, "vjoy-input-id": out},
        },
    )
    return str(made["box"])


def starts_of(program: Program, number: int) -> list[str]:
    rows = need(
        program,
        "bindings.list",
        device=STICK_ID,
        input={"type": "button", "id": number},
    )["bindings"]
    return [str(r["id"]) for r in rows]


# -- reading ------------------------------------------------------------------


def editor_title(ui: Ui) -> str:
    deadline = time.monotonic() + WAIT_S
    while True:
        found = [t for t in ui.shown_titles() if EDITOR in t]
        if found:
            return found[0]
        assert time.monotonic() < deadline, f"no shown window titled '{EDITOR}'"
        time.sleep(POLL_S)


def open_editor(ui: Ui, number: int = 1) -> str:
    """The editor on the stick's button `number`, then Show Everything."""
    ui.call(
        "window.open",
        id="tools.bindingFlowEditor",
        args={"device": STICK_ID, "control": f"button {number}", "mode": "Default"},
    )
    title = editor_title(ui)
    ui.act(title, "flowEditor.show.everything")
    return title


def resize(ui: Ui, title: str) -> None:
    """The window at 1600 x 1000 after it is open, so a path fits at 100% and a press
    that finds a control zooms only when its paths really do not fit."""
    ui.call("window.resize", window=title, width=1600, height=1000)


def checked_of(ui: Ui, title: str, action: str) -> bool:
    rows = [a for a in ui.actions(title) if a["id"] == action]
    assert rows, f"no {action}"
    return bool(rows[0].get("checked"))


def settled_view(ui: Ui, title: str) -> str:
    """The status bar's view text once two reads, a poll apart, agree (a zoom runs
    after the press is shown); bounded."""
    deadline = time.monotonic() + WAIT_S
    last = named_text(ui, title, "flowStatusView")
    while True:
        time.sleep(POLL_S)
        now = named_text(ui, title, "flowStatusView")
        if now == last:
            return now
        assert time.monotonic() < deadline, f"the view never settled: {last!r}, {now!r}"
        last = now


def chart(ui: Ui, title: str) -> dict[str, Any]:
    data = ui.call("window.read", window=title)["flowEditor"]
    return dict(json.loads(data) if isinstance(data, str) else data)


def bindings_of(c: dict[str, Any]) -> list[dict[str, Any]]:
    if "bindings" in c:
        return list(c["bindings"])
    return [b for lane in c["lanes"] for b in lane["bindings"]]


def binding(c: dict[str, Any], start: str) -> dict[str, Any]:
    found = [b for b in bindings_of(c) if b["start"] == start]
    assert found, f"no binding {start}: {[b['start'] for b in bindings_of(c)]}"
    return found[0]


def box(c: dict[str, Any], box_id: str) -> dict[str, Any]:
    found = [b for b in c["boxes"] if b["id"] == box_id]
    assert found, f"no box {box_id}: {[b['id'] for b in c['boxes']]}"
    return found[0]


def pt(p: dict[str, Any]) -> tuple[int, int]:
    return int(p["x"]), int(p["y"])


def chip_of(c: dict[str, Any], mode: str) -> dict[str, Any] | None:
    """The inherited chip of `mode`: `modes[]` (no bands) or `lanes[]` (bands)."""
    for entry in c.get("modes") or c.get("lanes") or []:
        if entry.get("mode") == mode:
            return entry.get("inherited")
    return None


def all_places(c: dict[str, Any]) -> dict[str, tuple[int, int]]:
    """Every drawn place of the chart by item: control boxes by start, gates as
    "<start>/<gate>", boxes by id."""
    out: dict[str, tuple[int, int]] = {}
    for b in bindings_of(c):
        key = b["start"] or str(b.get("free", "pending"))
        out[key] = pt(b["place"])
        for gate, p in (b.get("gate_places") or {}).items():
            out[f"{b['start']}/{gate}"] = pt(p)
    for x in c["boxes"]:
        if x.get("place"):
            out[x["id"]] = pt(x["place"])
    return out


def ran(ui: Ui, title: str, action: str, **args: Any) -> dict[str, Any]:  # noqa: ANN401
    answer = dict(ui.act(title, "flowEditor." + action, **args))
    assert answer.get("ran") is True, (action, args, answer)
    return answer


def wait_chart(ui: Ui, title: str, ready: Any, what: str) -> dict[str, Any]:  # noqa: ANN401
    deadline = time.monotonic() + WAIT_S
    while True:
        c = chart(ui, title)
        if ready(c):
            return c
        assert time.monotonic() < deadline, f"the chart never showed {what}"
        time.sleep(POLL_S)


def named_text(ui: Ui, title: str, name: str) -> str:
    """The shown text of the window's item with this objectName ("" if absent)."""
    rows: list[Item] = ui.call("window.read", window=title, details=True)["items"]
    for row in rows:
        if row.get("name") == name:
            return str(row.get("text", ""))
    return ""


def wait_named(ui: Ui, title: str, name: str, ready: Any, what: str) -> str:  # noqa: ANN401
    deadline = time.monotonic() + WAIT_S
    while True:
        shown = named_text(ui, title, name)
        if ready(shown):
            return shown
        assert time.monotonic() < deadline, f"{name} reads {shown!r}, not {what}"
        time.sleep(POLL_S)


def press(program: Program, number: int, *, down: bool) -> None:
    need(
        program,
        "input.simulate",
        device=STICK_ID,
        kind="button",
        id=number,
        value=down,
    )


# -- B1, C5 -------------------------------------------------------------------


def test_b1_a_gate_moves_like_any_item_and_keeps_its_place_after_reopening(
    ui: Ui, program: Program, base: Path
) -> None:
    """B1 (43; 16 S72, S96; the code: tests_items.rs, flow_actions.js box.move): the
    Mode gate of a binding is an item named "<start>/mode": `box.move` of it stores
    its place from its control box, so the chart draws it at the control box's place
    plus the offset (C5: a gate's place is measured from its control box); the place
    is kept after the editor is closed and opened again. Fails on a build before the
    movable gates: the id is `not_found`."""
    add_binding(program, 1, 1)
    start = starts_of(program, 1)[0]
    title = open_editor(ui)
    ran(ui, title, "box.move", box=f"{start}/mode", x=GATE_AWAY[0], y=GATE_AWAY[1])
    c = chart(ui, title)
    home = pt(binding(c, start)["place"])
    want = (home[0] + GATE_AWAY[0], home[1] + GATE_AWAY[1])
    assert pt(binding(c, start)["gate_places"]["mode"]) == want
    ui.close(title)
    ui.wait_for(title, gone=True)
    title = open_editor(ui)
    assert pt(binding(chart(ui, title), start)["gate_places"]["mode"]) == want, (
        "the gate's place is not kept"
    )


def test_b1_tidy_everything_brings_a_moved_gate_home_and_align_takes_gates_in(
    ui: Ui, program: Program, base: Path
) -> None:
    """B1: Tidy Everything includes gates (a moved gate goes back to its home, one
    Undo puts it back); Align takes two gates of different bindings (`select.box`
    with `add`, then `align top`) to one top. Fails on a build where gates are not
    items: the moves and the select are `not_found`."""
    add_binding(program, 1, 1)
    add_binding(program, 2, 2)
    one, two = starts_of(program, 1)[0], starts_of(program, 2)[0]
    title = open_editor(ui)
    c = chart(ui, title)
    homes = all_places(c)
    ran(ui, title, "box.move", box=f"{one}/mode", x=GATE_AWAY[0], y=GATE_AWAY[1])
    moved = all_places(chart(ui, title))[f"{one}/mode"]
    assert moved != homes[f"{one}/mode"]
    ran(ui, title, "tidy.everything")
    assert all_places(chart(ui, title))[f"{one}/mode"] == homes[f"{one}/mode"], (
        "Tidy Everything leaves the moved gate away"
    )
    ran(ui, title, "undo")
    assert all_places(chart(ui, title))[f"{one}/mode"] == moved

    ran(ui, title, "select.box", box=f"{one}/mode")
    ran(ui, title, "select.box", box=f"{two}/mode", add=True)
    before = all_places(chart(ui, title))
    assert before[f"{one}/mode"][1] != before[f"{two}/mode"][1], "tops already equal"
    ran(ui, title, "align", how="top")
    after = all_places(chart(ui, title))
    assert after[f"{one}/mode"][1] == after[f"{two}/mode"][1], "Align left a gate"


def test_c5_a_move_stores_the_drawn_point_of_a_box_and_of_a_control_box(
    ui: Ui, program: Program, base: Path
) -> None:
    """C5 (3 a; the code: chart.rs, `box.move`): every place in the chart's data is a
    world point and a move stores the drawn point: a box moved to (x, y) is read back
    at exactly (x, y) and `placed`, and so is a control box. Fails on a build where a
    move is stored by band: the point read back is shifted."""
    box_id = add_binding(program, 1, 1)
    start = starts_of(program, 1)[0]
    title = open_editor(ui)
    ran(ui, title, "box.move", box=box_id, x=1208, y=432)
    ran(ui, title, "box.move", box=start, x=1000, y=640)
    c = chart(ui, title)
    assert pt(box(c, box_id)["place"]) == (1208, 432)
    assert box(c, box_id)["placed"] is True
    assert pt(binding(c, start)["place"]) == (1000, 640)
    assert binding(c, start)["placed"] is True


# -- B2 -----------------------------------------------------------------------


def test_b2_a_new_binding_or_an_edit_leaves_every_other_item_where_it_is(
    ui: Ui, program: Program, base: Path
) -> None:
    """B2 (43; 16 S99): nothing moves by itself. With three bindings laid out, a new
    binding on another control (`binding.add`) and an edit (`box.add` after a box)
    leave every item that was there at its place; Tidy happens only on Tidy
    Everything. Fails on a build that re-tidies on an edit: an old item's place
    differs."""
    for number in (1, 2, 3):
        add_binding(program, number, number)
    first = starts_of(program, 1)[0]
    title = open_editor(ui)
    before = all_places(chart(ui, title))
    made = ran(
        ui,
        title,
        "binding.add",
        device=STICK_ID,
        control="button 4",
        mode="Default",
        kind="map-to-vjoy",
    )
    assert made["result"]["binding"]
    ran(ui, title, "box.add", kind="tempo", after={"box": first})
    after = all_places(chart(ui, title))
    moved = {k: (v, after.get(k)) for k, v in before.items() if after.get(k) != v}
    assert not moved, f"items moved by themselves: {moved}"


# -- B3 -----------------------------------------------------------------------


def test_b3_a_control_dropped_on_empty_chart_is_a_free_box_that_is_kept_and_then_bound(
    ui: Ui, program: Program, base: Path
) -> None:
    """B3 (47; 16 S63, D-16-FREE-CONTROL; the code: tests_items.rs): `control.place`
    puts Button 3's free control box (`pending`, `free`, no start) at the point; it is
    saved with the profile, comes back at the same place after `profile.save` and
    `profile.load` with no binding on the control, and `binding.add` (its first box)
    makes the binding where the box was and takes the free box away. Fails on a build
    without 47: `control.place` is `not_found`."""
    add_binding(program, 1, 1)
    title = open_editor(ui)
    at = (1504, 400)
    ran(
        ui,
        title,
        "control.place",
        device=STICK_ID,
        control="button 3",
        x=at[0],
        y=at[1],
    )

    def free_of(c: dict[str, Any]) -> list[dict[str, Any]]:
        return [b for b in bindings_of(c) if b.get("free")]

    free = free_of(chart(ui, title))
    assert len(free) == 1 and free[0]["start"] == "", free
    assert pt(free[0]["place"]) == at
    assert starts_of(program, 3) == [], "a free control box is no binding"

    need(program, "profile.save")
    ui.close(title)
    ui.wait_for(title, gone=True)
    need(program, "profile.load", path=str(base))
    title = open_editor(ui)
    again = free_of(chart(ui, title))
    assert len(again) == 1 and pt(again[0]["place"]) == at, again
    assert starts_of(program, 3) == []

    made = ran(
        ui,
        title,
        "binding.add",
        device=STICK_ID,
        control="button 3",
        mode="Default",
        kind="map-to-vjoy",
    )
    start = str(made["result"]["binding"])
    c = chart(ui, title)
    assert free_of(c) == [], "the free box stays after its first connection"
    assert pt(binding(c, start)["place"]) == at, "the binding is where the box was"


# -- B4 -----------------------------------------------------------------------


def test_b4_a_library_row_dropped_on_a_control_box_is_inserted_and_connected(
    ui: Ui, program: Program, base: Path
) -> None:
    """B4 (53; the code: edits.rs insert_item/insert_plain, 16 S189): the drop of the
    Plain action "Map to vJoy" onto a control's box adds one box of that kind
    connected after the control, as ONE Undo step; while the Run is going it is
    refused with "The profile is running.". Fails on a build before 53: `flow.insert`
    is `not_found` (the way was Insert from the out point's right-click)."""
    add_binding(program, 1, 1)
    start = starts_of(program, 1)[0]
    title = open_editor(ui)
    before = chart(ui, title)
    made = ran(ui, title, "flow.insert", item="Map to vJoy", onto=start)
    new = str(made["result"]["box"])
    c = chart(ui, title)
    assert box(c, new)["kind"] == "map-to-vjoy"
    assert len(c["boxes"]) == len(before["boxes"]) + 1
    assert any(
        x["from"].get("box") == start and x["to"].get("box") == new for x in c["leaders"]
    )
    ran(ui, title, "undo")
    assert len(chart(ui, title)["boxes"]) == len(before["boxes"]), "one Undo"

    need(program, "run.start")
    refused = ui.act(
        title, "flowEditor.flow.insert", item="Map to vJoy", onto=start
    )
    assert refused == {"ran": False, "reason": RUNNING}, refused


def test_b4_a_library_row_dropped_on_empty_chart_lands_there_unconnected(
    ui: Ui, program: Program, base: Path
) -> None:
    """B4: the drop on empty chart at (x, y) (multiples of the grid's 8) makes a
    box of that kind at the point with no connection to it. Fails on a build before
    53: `flow.insert` is `not_found`."""
    add_binding(program, 1, 1)
    title = open_editor(ui)
    made = ran(ui, title, "flow.insert", item="Map to vJoy", x=1600, y=480)
    new = str(made["result"]["box"])
    c = chart(ui, title)
    assert box(c, new)["kind"] == "map-to-vjoy"
    assert pt(box(c, new)["place"]) == (1600, 480)
    assert not [x for x in c["leaders"] if x["to"].get("box") == new], "dropped unconnected"


# -- B5 -----------------------------------------------------------------------


def test_b5_the_status_bar_names_the_newest_press_and_release(
    ui: Ui, program: Program, base: Path
) -> None:
    """B5 (46; 16 S112; the code: lights.rs `status_line`): with the Run going, a
    press of Button 1 reads "Last press: Button 1 → vJoy 1 Button 5 in <time> end to
    end" in the status bar's changing line (`flowStatusNow`), and the newest event
    replaces it: Button 2's tap reads "Last press and release: Button 2 → vJoy 1
    Button 6 in <time> end to end" (a release inside half a second joins its press;
    "Last release" is the slower one). Fails on a build before 46: the line keeps
    "Last change: ..." while running."""
    add_binding(program, 1, 5)
    add_binding(program, 2, 6)
    title = open_editor(ui)
    resize(ui, title)
    need(program, "run.start")
    press(program, 1, down=True)
    wait_named(
        ui,
        title,
        "flowStatusNow",
        lambda t: re.fullmatch(
            r"Last press: Button 1 → vJoy 1 Button 5 in .+ end to end", t
        ),
        "the press of Button 1",
    )
    press(program, 1, down=False)
    press(program, 2, down=True)
    press(program, 2, down=False)
    wait_named(
        ui,
        title,
        "flowStatusNow",
        lambda t: re.fullmatch(
            r"Last (press and )?release: Button 2 → vJoy 1 Button 6 in .+ end to end", t
        ),
        "the tap of Button 2",
    )


# -- B8 -----------------------------------------------------------------------


def test_b8_fade_highlights_is_an_on_off_row_that_reads_back(
    ui: Ui, program: Program, base: Path
) -> None:
    """B8 (View > Fade Highlights; the code: flow_actions.js `fadeHighlights`,
    `checked`): `on: false` clears the row's check, `on: true` sets it, and with no
    `on` it flips; the action list reads the check back each time. Fails on a build
    without the row: the id is `not_found`."""
    add_binding(program, 1, 1)
    title = open_editor(ui)

    def checked() -> bool:
        rows = [a for a in ui.actions(title) if a["id"] == "flowEditor.fadeHighlights"]
        assert rows, "no flowEditor.fadeHighlights"
        return bool(rows[0].get("checked"))

    was = checked()  # program-wide: put back as found
    try:
        ran(ui, title, "fadeHighlights", on=True)
        assert checked() is True
        ran(ui, title, "fadeHighlights", on=False)
        assert checked() is False
        ran(ui, title, "fadeHighlights")
        assert checked() is True, "left out, it flips"
    finally:
        ran(ui, title, "fadeHighlights", on=was)


# -- C6 -----------------------------------------------------------------------


def test_c6_a_press_whose_paths_lie_far_apart_zooms_out_and_stays(
    ui: Ui, program: Program, base: Path
) -> None:
    """C6 (S105 follow-up "a"; 9fcebd70d; the code: FlowCanvas `_showFound`): with
    Switch the Map to the Control You Move on, a press of a control whose two paths sit next to each other
    changes no zoom (the status bar's "View 100%" stays once the press is shown); after
    one of its paths is moved far away (6000 units) the next press brings the view
    down just enough to show both and it stays there after the release. Fails on a
    build without the follow-zoom: the view stays 100%."""
    add_binding(program, 1, 1)
    add_binding(program, 1, 2)
    second = starts_of(program, 1)[1]
    title = open_editor(ui)
    resize(ui, title)
    follow_was = checked_of(ui, title, "flowEditor.option.followSwitch")  # program-wide
    try:
        ran(ui, title, "option.followSwitch", on=True)
        ran(ui, title, "zoom", percent=100)
        wait_named(ui, title, "flowStatusView", lambda t: t == "View 100%", "100%")
        need(program, "run.start")
        press(program, 1, down=True)
        wait_named(
            ui, title, "flowStatusNow", lambda t: t.startswith("Last press"), "a press"
        )
        assert settled_view(ui, title) == "View 100%", "paths that fit changed it"
        press(program, 1, down=False)

        ran(ui, title, "box.move", box=second, x=6000, y=24)
        press(program, 1, down=True)
        wait_named(
            ui,
            title,
            "flowStatusView",
            lambda t: bool(re.fullmatch(r"View \d+%", t)) and t != "View 100%",
            "a zoom below 100%",
        )
        shown = settled_view(ui, title)
        percent = int(shown.removeprefix("View ").removesuffix("%"))
        assert percent < 100, shown
        press(program, 1, down=False)
        assert settled_view(ui, title) == shown, "the zoom stays"
    finally:
        ran(ui, title, "option.followSwitch", on=follow_was)


# -- C8 -----------------------------------------------------------------------


def test_c8_the_inherited_chip_reads_inherited_from_and_moves_as_one_item(
    ui: Ui, program: Program, base: Path
) -> None:
    """C8 (14 a; the CORRECTED line: the chip reads "<controls> · inherited from
    <mode>", never "inherits from", which is only the old lane title; the code:
    chart.rs inherited_json): Combat is a child of Default and has no binding of its
    own for Button 1, so it shows the dashed chip "Button 1 · inherited from Default"
    with the item id "inherited/Combat"; `box.move` of that id puts it at the point
    read back. The mode tag and "first among that mode's rows" are NOT YET BUILT
    (nbcore) and are not asserted. Fails on a build without the chip item: no `id`
    and the move is `not_found`."""
    add_binding(program, 1, 1)
    need(program, "modes.add", name="Combat", parent="Default")
    need(program, "modes.switch", mode="Default", wait=True)
    title = open_editor(ui)
    chip = chip_of(chart(ui, title), "Combat")
    assert chip is not None, "Combat shows no inherited chip"
    assert chip["text"] == "Button 1 · inherited from Default", chip
    assert chip["id"] == "inherited/Combat", chip
    ran(ui, title, "box.move", box="inherited/Combat", x=1032, y=600)
    moved = chip_of(chart(ui, title), "Combat")
    assert moved is not None and pt(moved["place"]) == (1032, 600), moved


# -- C10 ----------------------------------------------------------------------


def test_c10_the_canvas_reaches_every_item_however_many_bindings(
    ui: Ui, program: Program, base: Path
) -> None:
    """C10 (S104 removed; D-16-WORLD-CANVAS): a profile with 14 bindings is never cut
    off by a scrolling lane: the chart's `bounds` holds the whole of every control box
    and box, so the one plane reaches all of them. Fails on a build that clips a
    long lane: an item lies outside `bounds`. (`bounds` is built from every item, so
    this holds by construction; it only catches a clipping bug.)"""
    for number in range(1, 15):
        add_binding(program, number, number)
    title = open_editor(ui)
    c = chart(ui, title)
    bounds = c["bounds"]
    right, bottom = bounds["x"] + bounds["w"], bounds["y"] + bounds["h"]
    width = c["layout"]["box"]["w"]
    outside: list[str] = []
    for key, (x, y) in all_places(c).items():
        if x < bounds["x"] or y < bounds["y"] or x + width > right or y > bottom:
            outside.append(key)
    assert not outside, f"outside bounds {bounds}: {outside}"


# -- D6 -----------------------------------------------------------------------


def test_d6_a_guide_moves_while_the_run_is_going_and_writes_no_history_line(
    ui: Ui, program: Program, base: Path
) -> None:
    """D6 (16; the code: grid.rs "each is one Move step ... skipped by History"):
    with the Run going `guide.add` and `guide.move` still run (they are layout, not
    edits: no "The profile is running."), each is one Undo step, and History lists
    nothing for them. Fails on a build that treats a guide as a profile edit: the id
    answers "The profile is running." or History grows."""
    add_binding(program, 1, 1)
    title = open_editor(ui)
    # The first save writes its own History lines: save once, then take the baseline.
    need(program, "profile.save")
    entries = len(need(program, "history.list", limit=500)["entries"])
    need(program, "run.start")
    ran(ui, title, "guide.add", axis="x", at=400)
    ran(ui, title, "guide.move", axis="x", index=0, at=480)
    guides = chart(ui, title)["guides"]
    assert [int(v) for v in guides["xs"]] == [480], guides
    ran(ui, title, "undo")
    assert [int(v) for v in chart(ui, title)["guides"]["xs"]] == [400]
    need(program, "run.stop")
    need(program, "profile.save")
    assert len(need(program, "history.list", limit=500)["entries"]) == entries


# -- GATES: sizes and chips in the chart (16 S102, S368, S372) ------------------------------------


def test_c11_every_box_and_start_has_a_size_and_a_chip_and_the_gates_have_no_leg(
    ui: Ui, program: Program, base: Path
) -> None:
    """GATES (16 S368 (47 a), S68): each box and each start gives `size {w, h, saved}` (not
    saved until a resize) and a `chip` with the full name ("Button 1", "Map · vJoy 1 B1"); a
    binding gives `gate_sizes`, `gate_rows` and `gates_fold` (true at home, unsized, whole); the
    gate leaders are in `leaders` (the gates draw no leg). Fails on a build before the gates pass:
    none of these keys exists."""
    start_box = add_binding(program, 1, 1)
    title = open_editor(ui)
    c = chart(ui, title)
    entry = bindings_of(c)[0]
    assert entry["chip"] == "Button 1", entry.get("chip")
    assert entry["size"]["saved"] is False and entry["gates_fold"] is True, entry
    assert set(entry["gate_sizes"]) >= {"mode"} and "gate_rows" in entry, entry
    found = box(c, start_box)
    assert found["chip"] == "Map · vJoy 1 B1" and found["size"]["saved"] is False, found
    ids = {str(x["id"]) for x in c["leaders"]}
    assert {f"{entry['start']}/into-mode", f"{entry['start']}/into-claim"} <= ids, ids
