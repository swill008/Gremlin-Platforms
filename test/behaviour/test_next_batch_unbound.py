# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""Unbound items, end to end (NEXT-BATCH-UNBOUND; the user 2026-12-25, answers 64 a, 69 a, 70 a;
contract 2.1, 2.2, 2.4, 2.5; Spec: 16 S62 (the Setup Unbound group), S106 (Show Unbound Items), S63).

An unbound item is an item no binding reaches: a box or flow joined to no control, a loop with no
way in, a control box with no binding yet. The program in test mode on a test copy, driven only
through the control API and the declared ids (`flowEditor.option.showUnbound {on?}`,
`flowEditor.unbound.show {id}`). The Setup tree is read from `window.read`'s rows (the texts
"Unbound (N)" and "<mode> (N)"). Questions 3 a, 4 a and 5 a of the contract are built as
recommended: a dropped flow's group is one row named by its first box and its box count; clicking a
row the view does not draw switches to Show Everything; a drop with the option off in the one-control
view says `Added as an unbound item; Options › Show Unbound Items shows it.` on the status bar.

Needs (NOT YET BUILT, the next batch): `unbound.rs`, `flow_unbound_actions.js`, the Setup group.
Every test fails on the base: the ids are not declared.
"""

from __future__ import annotations

import json
import re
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

ADDED = "Added as an unbound item; Options › Show Unbound Items shows it."


def boxes_drawn(ui: Ui) -> set[str]:
    return {str(b["id"]) for b in chart(ui).get("boxes", [])}


def show_unbound(program: Program, ui: Ui) -> bool:
    row = next(r for r in menu_rows(program, ui, "flowMenuOptions") if r.get("text") == "Show Unbound Items")
    return bool(row["checked"])


def set_unbound(ui: Ui, on: bool) -> None:
    ok(act(ui, "option.showUnbound", on=on))


def one_control(ui: Ui) -> None:
    ok(act(ui, "show.control", device=STICK_ID, control="button 1", mode="Default"))


def texts(ui: Ui) -> list[str]:
    return [str(i.get("text", "")) for i in wtools.read(ui, title_of(ui)) if i.get("text")]


def wait_texts(ui: Ui, ready: Any) -> list[str]:  # noqa: ANN401
    deadline = time.monotonic() + WAIT_S
    while True:
        got = texts(ui)
        if ready(got):
            return got
        assert time.monotonic() < deadline, f"the window shows {got}"
        time.sleep(POLL_S)


@pytest.fixture(autouse=True)
def _option_back(program: Program, ui: Ui) -> Iterator[None]:
    yield
    try:
        if title_of(ui) and not show_unbound(program, ui):
            set_unbound(ui, True)
    except AssertionError:
        pass


def test_the_option_is_declared_and_on_by_default(program: Program, ui: Ui, rig: Rig) -> None:
    """69 a, 70 a: `option.showUnbound` is Show Unbound Items (`on` optional) and is checked in
    the Options menu by default."""
    action = declared(ui, "flowEditor.option.showUnbound")
    assert action["text"] == "Show Unbound Items", action
    assert show_unbound(program, ui) is True
    assert declared(ui, "flowEditor.unbound.show")["text"] == "Show on Map"


def test_the_option_turns_off_on_and_toggles_when_on_is_left_out(
    program: Program, ui: Ui, rig: Rig
) -> None:
    set_unbound(ui, False)
    assert show_unbound(program, ui) is False
    ok(act(ui, "option.showUnbound"))
    assert show_unbound(program, ui) is True


def test_the_view_of_one_control_shows_every_unbound_item_by_default(ui: Ui, rig: Rig) -> None:
    """69 a: Show Unbound Items on (the default): the view of one control also draws the box
    no binding reaches. Fails on the base: it is drawn only under Show Everything."""
    one_control(ui)
    deadline = time.monotonic() + WAIT_S
    while rig.d not in boxes_drawn(ui):
        assert time.monotonic() < deadline, f"unbound {rig.d} is not drawn: {boxes_drawn(ui)}"
        time.sleep(POLL_S)
    assert {rig.a, rig.b, rig.c} <= boxes_drawn(ui)


def test_with_the_option_off_the_view_of_one_control_keeps_only_its_own_paths(
    ui: Ui, rig: Rig
) -> None:
    """69 a: off, nothing is added but the control's paths: the unbound box goes."""
    one_control(ui)
    set_unbound(ui, False)
    deadline = time.monotonic() + WAIT_S
    while rig.d in boxes_drawn(ui):
        assert time.monotonic() < deadline, f"{rig.d} is still drawn"
        time.sleep(POLL_S)
    assert {rig.a, rig.b, rig.c} <= boxes_drawn(ui)
    assert rig.other not in {str(b.get("start")) for b in chart(ui)["bindings"]}


def test_show_everything_shows_the_unbound_item_with_the_option_off(ui: Ui, rig: Rig) -> None:
    set_unbound(ui, False)
    ok(act(ui, "show.everything"))
    deadline = time.monotonic() + WAIT_S
    while rig.d not in boxes_drawn(ui):
        assert time.monotonic() < deadline, "Show Everything lost the unbound box"
        time.sleep(POLL_S)


def setup_short(ui: Ui) -> None:
    """The Setup tree lists every control of the stick (Buttons (64) open) before the Unbound group,
    which is drawn last (64 a): the Bound filter keeps the rows to the bound controls, so the group
    is among the rows the window draws; the window is wide enough to show the Setup panel at all
    (a narrow one folds it away)."""
    wtools.resize(ui, title_of(ui), 1500, 1100)
    ok(act(ui, "setup.filter", filter="bound"))


def test_the_setup_tree_lists_unbound_items_last_with_a_count(ui: Ui, rig: Rig) -> None:
    """64 a: an `Unbound (N)` group after Outputs, a `<mode> (N)` row and the item's row. One
    unbound box (d) so N is 1; the mode is the one the item belongs to."""
    setup_short(ui)
    # The group is drawn folded until a row in it is picked (as Modes and Outputs are): Show on Map
    # picks the item's row.
    ok(act(ui, "unbound.show", id=rig.d))
    got = wait_texts(ui, lambda t: "Unbound (1)" in t)
    assert got.index("Unbound (1)") > max(
        (i for i, t in enumerate(got) if t.startswith("Outputs")), default=-1
    ), got
    assert any(re.fullmatch(r"\w+ \(1\)", t) for t in got[got.index("Unbound (1)") + 1 :]), got


def test_a_dropped_flow_is_one_group_row_named_by_its_first_box_and_count(
    ui: Ui, rig: Rig
) -> None:
    """Question 3 a, 64 a: dropping the built-in flow Short / long press on the map makes one row
    for its connected boxes, `<first box's name> (N boxes)`; the count is the group's."""
    setup_short(ui)
    already = boxes_drawn(ui)
    ok(act(ui, "flow.insert", item="Short / long press", x=1400, y=1000))
    deadline = time.monotonic() + WAIT_S
    while not boxes_drawn(ui) - already:
        assert time.monotonic() < deadline, "the dropped flow is not drawn"
        time.sleep(POLL_S)
    ok(act(ui, "unbound.show", id=sorted(boxes_drawn(ui) - already)[0]))  # picks its row: the group opens
    got = wait_texts(ui, lambda t: any(re.search(r"\(\d+ boxes\)$", x) for x in t))
    row = next(t for t in got if re.search(r"\(\d+ boxes\)$", t))
    n = int(re.search(r"\((\d+) boxes\)", row).group(1))  # type: ignore[union-attr]
    # The header counts rows (the flow's one row and the unbound box d). Rows rather than boxes is
    # N-UNBOUND's own call where the contract is silent, reported to the lead and still open for
    # the user.
    assert n >= 2 and "Unbound (2)" in got, (row, got)


def test_the_group_goes_when_nothing_is_unbound(ui: Ui, rig: Rig) -> None:
    """64 a: left out when nothing is unbound."""
    setup_short(ui)
    wait_texts(ui, lambda t: "Unbound (1)" in t)
    ok(act(ui, "box.delete", box=rig.d))
    wait_texts(ui, lambda t: not any(x.startswith("Unbound (") for x in t))


def test_show_on_map_draws_a_hidden_unbound_item_and_switches_to_everything(
    ui: Ui, rig: Rig
) -> None:
    """Question 4 a: with Show Unbound Items off in the view of one control, `unbound.show {id}`
    switches to Show Everything and draws the item."""
    one_control(ui)
    set_unbound(ui, False)
    ok(act(ui, "unbound.show", id=rig.d))
    deadline = time.monotonic() + WAIT_S
    while rig.d not in boxes_drawn(ui):
        assert time.monotonic() < deadline, "Show on Map did not draw the item"
        time.sleep(POLL_S)


def test_a_setup_row_id_is_taken_like_a_box_id(ui: Ui, rig: Rig) -> None:
    """Contract 2.4: `unbound/<head box id>` is a Setup row id."""
    ok(act(ui, "unbound.show", id=f"unbound/{rig.d}"))


def test_an_unknown_item_is_named_in_the_refusal(ui: Ui, rig: Rig) -> None:
    refused(act(ui, "unbound.show", id="b9999"), "No unbound item is called b9999.")


def test_a_bound_box_is_not_an_unbound_item(ui: Ui, rig: Rig) -> None:
    """The one definition: Show on Map takes unbound items only (a is reached by Button 1)."""
    refused(act(ui, "unbound.show", id=rig.a), f"No unbound item is called {rig.a}.")


def test_the_rows_delete_is_one_undo_step(program: Program, ui: Ui, rig: Rig) -> None:
    """Contract 2.4: the row's Delete runs `unbound.show` then `delete`: one Undo step brings the
    box back."""
    one_control(ui)
    set_unbound(ui, False)
    ok(act(ui, "unbound.show", id=rig.d))
    ok(act(ui, "select.box", box=rig.d))
    ok(act(ui, "delete"))
    deadline = time.monotonic() + WAIT_S
    while rig.d in boxes_drawn(ui):
        assert time.monotonic() < deadline, "the box is still there"
        time.sleep(POLL_S)
    ok(act(ui, "undo"))
    deadline = time.monotonic() + WAIT_S
    while rig.d not in boxes_drawn(ui):
        assert time.monotonic() < deadline, "one Undo did not bring the box back"
        time.sleep(POLL_S)


def test_a_drop_with_the_option_off_in_the_one_control_view_says_so(ui: Ui, rig: Rig) -> None:
    """Question 5 a: the box is made but not drawn; the status bar says why."""
    one_control(ui)
    set_unbound(ui, False)
    made = ok(act(ui, "flow.insert", item="Map to vJoy", x=1500, y=300))
    assert str(made["result"]["box"]) not in boxes_drawn(ui)
    wait_status(ui, ADDED)
