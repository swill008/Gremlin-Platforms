# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""Reset Layout and the four layouts, end to end (NEXT-BATCH-LAYOUT; the user 2026-12-25, answers
62 a, 63 a, 65 a; contract 2.2-2.4; Spec: 16 S100 (Reset Layout, Layout, Tidy follows Default
Layout), S93 (works while the profile runs), S80 (a refusal says why)).

The program in test mode on a test copy, driven only through the control API and the declared ids
(`flowEditor.layout.apply {preset, scope?}`, `flowEditor.layout.reset {scope?}`,
`flowEditor.option.defaultLayout {preset}`). Nothing here imports the program's code.
Questions 1 a and 2 a of the contract are built as recommended: a Bands layout makes ordinary
frames marked `band`; a later layout or Reset Layout of the same scope replaces them; Tidy follows
the Default Layout.

Needs (NOT YET BUILT, the next batch): `flow_layout_actions.js`, `layouts.rs`, `presets.rs`,
the chart's `frames[].band`. Every test fails on the base: the ids are not declared.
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

KEYS = ["left-to-right", "top-to-bottom", "bands-by-mode", "bands-by-device"]
NOTHING = "There's nothing to lay out here."


def bands(ui: Ui) -> list[dict[str, Any]]:
    return [f for f in chart(ui).get("frames", []) if f.get("band")]


def apply(ui: Ui, preset: str, **args: Any) -> Answer:  # noqa: ANN401
    return ok(act(ui, "layout.apply", preset=preset, **args))


def test_the_layout_ids_are_declared_with_the_contracts_words(ui: Ui, rig: Rig) -> None:
    """Contract 2.4: `layout.apply` (Layout; preset required, scope optional), `layout.reset`
    (Reset Layout; scope optional), `option.defaultLayout` (Default Layout; preset required)."""
    layout = declared(ui, "flowEditor.layout.apply")
    assert layout["text"] == "Layout", layout
    names = {a["name"]: a for a in layout["args"]}
    assert names["preset"]["required"] is True and not names["scope"].get("required"), names
    reset = declared(ui, "flowEditor.layout.reset")
    assert reset["text"] == "Reset Layout", reset
    assert declared(ui, "flowEditor.option.defaultLayout")["text"] == "Default Layout"


def test_top_to_bottom_puts_the_control_on_top_and_depth_going_down(ui: Ui, rig: Rig) -> None:
    """63 a: Top to Bottom: the control on top, depth going down, each way out a new column. Fails
    on the base: no `layout.apply`."""
    apply(ui, "top-to-bottom", scope='{"all":true}')
    p = wait_places(ui, lambda got: got[rig.a][0] == got[rig.start][0])
    assert p[rig.start][1] < p[rig.a][1] < p[rig.b][1] and p[rig.a][1] < p[rig.c][1], p
    assert p[rig.b][0] != p[rig.c][0], "each way out is a new column"


def test_left_to_right_is_today_s_shape(ui: Ui, rig: Rig) -> None:
    """63 a: Left to Right is today's layout: depth going right. Top to Bottom first, then back."""
    apply(ui, "top-to-bottom", scope='{"all":true}')
    apply(ui, "left-to-right", scope='{"all":true}')
    p = wait_places(ui, lambda got: got[rig.a][0] > got[rig.start][0])
    assert p[rig.start][0] < p[rig.a][0] < p[rig.b][0], p
    assert p[rig.b][1] != p[rig.c][1], "each way out is a new row"


def test_bands_by_mode_makes_one_marked_frame_per_mode_and_a_second_run_replaces_them(
    ui: Ui, rig: Rig
) -> None:
    """63 a, question 1 a: one labelled frame per mode, marked `band: "mode"`, each holding its
    mode's boxes; a manual frame stays; applying again replaces the marked frames (no growth)."""
    manual = ok(act(ui, "frame.add", x=2000, y=2000, width=200, height=120, label="Mine"))
    apply(ui, "bands-by-mode", scope='{"all":true}')
    deadline = time.monotonic() + WAIT_S
    while len(bands(ui)) != 2:
        assert time.monotonic() < deadline, bands(ui)
        time.sleep(POLL_S)
    assert {f["band"] for f in bands(ui)} == {"mode"}
    labels = " ".join(str(f.get("label", "")) for f in bands(ui))
    assert "Default" in labels and "Combat" in labels, labels
    p = places(ui)
    first = next(f for f in bands(ui) if "Default" in str(f.get("label", "")))
    x, y, w, h = (int(first["rect"][side]) for side in ("x", "y", "w", "h"))
    for key in (rig.start, rig.a, rig.b, rig.c):
        assert x <= p[key][0] <= x + w and y <= p[key][1] <= y + h, (key, p[key], first["rect"])
    apply(ui, "bands-by-mode", scope='{"all":true}')
    assert len(bands(ui)) == 2
    assert str(manual["result"]["frame"]) in {f["id"] for f in chart(ui)["frames"]}


def test_bands_by_device_makes_a_device_frame(ui: Ui, rig: Rig) -> None:
    """63 a: Bands by Device: one frame per device (one stick here), marked `band: "device"`."""
    apply(ui, "bands-by-device", scope='{"all":true}')
    deadline = time.monotonic() + WAIT_S
    while not bands(ui):
        assert time.monotonic() < deadline, "no band frame"
        time.sleep(POLL_S)
    assert {f["band"] for f in bands(ui)} == {"device"} and len(bands(ui)) == 1, bands(ui)


def test_a_layout_is_one_undo_step_with_its_label(program: Program, ui: Ui, rig: Rig) -> None:
    """63 a, contract 2.3: one Undo step, `Layout: Bands by Mode`; Undo puts every item and the
    frames back."""
    before = places(ui)
    apply(ui, "bands-by-mode", scope='{"all":true}')
    deadline = time.monotonic() + WAIT_S
    while undo_text(program, ui) != "Undo Layout: Bands by Mode":
        assert time.monotonic() < deadline, undo_text(program, ui)
        time.sleep(POLL_S)
    ok(act(ui, "undo"))
    after = wait_places(ui, lambda got: got == before)
    assert after == before and bands(ui) == []


def test_a_scope_of_ids_moves_only_those_boxes(ui: Ui, rig: Rig) -> None:
    """Contract 2.3: `{"ids":[...]}` is exactly those boxes; the others stay put. The scope is the
    whole path (control and its boxes): Top to Bottom turns a block only when none of its boxes
    has a place left (63 a), so b and c alone, under a control that stays, keep their shape."""
    before = places(ui)
    apply(ui, "top-to-bottom", scope=json.dumps({"ids": [rig.start, rig.a, rig.b, rig.c]}))
    after = wait_places(ui, lambda got: got[rig.b] != before[rig.b] or got[rig.c] != before[rig.c])
    for key in (rig.other, rig.d):
        assert after[key] == before[key], key


def test_reset_layout_forgets_places_and_bands_and_is_one_undo_step(
    program: Program, ui: Ui, rig: Rig
) -> None:
    """62 a: Reset Layout lays everything out as first created (the Default Layout), drops the
    band frames; Undo Reset Layout restores the scramble."""
    original = places(ui)
    apply(ui, "bands-by-mode", scope='{"all":true}')
    ok(act(ui, "box.move", box=rig.b, x=1234, y=567))
    scrambled = wait_places(ui, lambda got: got[rig.b] == (1234, 567))
    ok(act(ui, "layout.reset", scope='{"all":true}'))
    after = wait_places(ui, lambda got: got[rig.b] != (1234, 567))
    assert bands(ui) == [], "Reset Layout removes the band frames"
    assert after[rig.b] == original[rig.b], (after[rig.b], original[rig.b])
    assert undo_text(program, ui) == "Undo Reset Layout"
    ok(act(ui, "undo"))
    assert wait_places(ui, lambda got: got[rig.b] == scrambled[rig.b])[rig.b] == (1234, 567)


def test_reset_layout_follows_the_default_layout(ui: Ui, rig: Rig) -> None:
    """63 a: Default Layout is what Reset Layout returns to. With Top to Bottom the control is
    above its first box."""
    ok(act(ui, "option.defaultLayout", preset="top-to-bottom"))
    try:
        ok(act(ui, "layout.reset", scope='{"all":true}'))
        p = wait_places(ui, lambda got: got[rig.a][0] == got[rig.start][0])
        assert p[rig.start][1] < p[rig.a][1], p
    finally:
        ok(act(ui, "option.defaultLayout", preset="left-to-right"))


def test_tidy_follows_the_default_layout(ui: Ui, rig: Rig) -> None:
    """Question 2 a: Tidy Everything lays out in the Default Layout's shape."""
    ok(act(ui, "option.defaultLayout", preset="top-to-bottom"))
    try:
        ok(act(ui, "box.move", box=rig.a, x=900, y=900))
        ok(act(ui, "tidy.everything"))
        p = wait_places(ui, lambda got: got[rig.a][1] != 900)
        assert p[rig.start][1] < p[rig.a][1] and p[rig.a][0] == p[rig.start][0], p
    finally:
        ok(act(ui, "option.defaultLayout", preset="left-to-right"))


def test_a_layout_works_while_the_profile_runs(program: Program, ui: Ui, rig: Rig) -> None:
    """16 S93: Move steps are allowed while the profile runs."""
    need(program, "run.start")
    try:
        ok(act(ui, "layout.apply", preset="top-to-bottom", scope='{"all":true}'))
        ok(act(ui, "layout.reset", scope='{"all":true}'))
    finally:
        need(program, "run.stop")


def test_a_layout_with_nothing_to_lay_out_says_so(ui: Ui, rig: Rig) -> None:
    """Contract 'New on-screen words': a scope with no items answers the sentence."""
    refused(act(ui, "layout.apply", preset="top-to-bottom", scope='{"ids":[]}'), NOTHING)
    refused(act(ui, "layout.reset", scope='{"ids":[]}'), NOTHING)


def test_an_unknown_layout_is_named_in_the_refusal(ui: Ui, rig: Rig) -> None:
    refused(act(ui, "layout.apply", preset="sideways"), "There's no layout called sideways.")


def test_the_menus_carry_layout_rows(program: Program, ui: Ui, rig: Rig) -> None:
    """Contract 2.5: Arrange has Layout and Reset Layout; Options has Default Layout."""
    arrange = [str(r.get("text", "")) for r in menu_rows(program, ui, "flowMenuArrange")]
    assert any(t.startswith("Layout") for t in arrange) and "Reset Layout" in arrange, arrange
    options = [str(r.get("text", "")) for r in menu_rows(program, ui, "flowMenuOptions")]
    assert any(t.startswith("Default Layout") for t in options), options
