# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""View > Show Only a Mode, end to end (MODEFILTER-E2E; Spec: 16 S59, S63, S66,
S100, S106, S337 and the new S-next of D-16-MODE-DIM; 13 S169; the contract
review/MODEFILTER-CONTRACT.md; row 28 of WORDS-T9.md).

NOT YET BUILT: nothing of the mode filter exists anywhere (no `dim`, no
`modeFocus`, no `flowEditor.show.mode`). Every test is written from the contract.
The user: ~16:01 "approved as recommended" (question 24 a: the other modes are
dimmed, not hidden); ~16:31 "approved as recommended" to question 32 a, so the
off choice is the menu row "All Modes" (View > Show Only a Mode > All Modes).
The questions of contract 3 are taken as recommended (a): the choice is kept like
Follow Presses (question 1 a), the control API may act on a dim box (2 a), Tidy
Everything tidies dim items too (3 a), a frame drag carries only the normal boxes
fully inside (4 a). If the user answers one differently, its test changes.

The program in test mode on a test copy, driven only through the control API.
The profile: two modes, Default (the Test Stick's Button 1 and Button 2) and
Combat (no parent; the stick's Button 3, bound in Combat), each binding a vJoy
button. With Combat chosen, Default's items are dim and Combat's are not.
Nothing here imports the program's code.

Reading what is dim: contract 1 says Rust writes `"dim": true` on the chart
entries and `modeFocus` in the chart JSON, read through `window.read`. The
contract names no object or key for it, so ONE seam, `chart()`, reads it (assumed
a top-level `flowEditor` key of the `window.read` answer holding the chart JSON;
question 35 a, approved). Frames are read from `chart["frames"]` entries
`{id, rect {x, y, w, h}, inside [item ids]}` (pf9/frames 918c1ba89
flow_frames.js).

Needs:
- NOT YET BUILT: ids `flowEditor.show.mode {mode}` and `flowEditor.show.allModes {}`
  (qml/flow_actions.js, contract 4); chart JSON `modeFocus` and `dim` on bindings,
  boxes, central entries and connections (contract 1, 3); the kept `modeFocus` in the
  `binding-flow-editor` tool-row state (contract 3).
- NOT YET MERGED: `flowEditor.frame.add {x, y, width, height, label}` and
  `flowEditor.frame.move {frame, x, y, alone}` (pf9/frames 918c1ba89);
  `chart["frames"]` (assumed shape above).
- NOT YET BUILT (box/flowread; question 35 a, approved): the `flowEditor` key of
  `window.read`, read by the seam `chart()`.
- Not here, the QML tests' (a click cannot be sent through the control API): a faint
  box cannot be clicked, selected or dragged; area select and Select All take no
  dim item (contract 7, test 6).

Every test fails on a build without the feature: `flowEditor.show.mode` is not
declared (the act is refused), and the chart has no `modeFocus` or `dim`.
"""

from __future__ import annotations

import time
from collections.abc import Iterator
from pathlib import Path
from typing import Any

import mcp_ctl_client as ctl  # pyright: ignore[reportMissingImports]
import pytest
from parity_ui.harness import POLL_S, WAIT_S, Ui, exit_program, need

from .harness import STICK_ID, AnotherCopyOpen, Program

EDITOR = "Binding Flow Editor"
SHOW_MODE = "flowEditor.show.mode"  # NOT YET BUILT
SHOW_ALL = "flowEditor.show.allModes"  # NOT YET BUILT
FRAME_ADD = "flowEditor.frame.add"  # NOT YET MERGED: pf9/frames 918c1ba89
FRAME_MOVE = "flowEditor.frame.move"  # NOT YET MERGED: pf9/frames 918c1ba89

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

# (button, mode): Default has Buttons 1 and 2, Combat has Button 3.
BINDINGS = [(1, "Default"), (2, "Default"), (3, "Combat")]


# -- fixtures -----------------------------------------------------------------


@pytest.fixture(scope="module")
def program(tmp_path_factory: pytest.TempPathFactory) -> Iterator[Program]:
    started = Program(tmp_path_factory.mktemp("mode-filter-home"))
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
        # The choice is kept program-wide (question 1 a) and nothing else resets
        # it: every test ends on All Modes so a rerun in one program starts clean.
        for found in [t for t in view.shown_titles() if EDITOR in t]:
            view.act(found, SHOW_ALL)
        need(program, "run.stop")
    finally:
        view.close_all()


class Rig:
    """The loaded profile: the start id of each binding, by button number."""

    def __init__(self, path: Path, starts: dict[int, str]) -> None:
        self.path = path
        self.starts = starts


@pytest.fixture
def rig(program: Program, tmp_path: Path) -> Iterator[Rig]:
    path = tmp_path / "Mode Filter.xml"
    path.write_text(BASE, encoding="utf-8")
    need(program, "run.stop")
    if need(program, "state").get("unsaved"):
        need(program, "profile.save")
    need(program, "profile.load", path=str(path))
    need(program, "modes.add", name="Combat")
    starts: dict[int, str] = {}
    for button, mode in BINDINGS:
        need(
            program,
            "bindings.add",
            device=STICK_ID,
            input={"type": "button", "id": button},
            mode=mode,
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
    need(program, "modes.switch", mode="Default", wait=True)
    need(program, "profile.save")
    try:
        yield Rig(path, starts)
    finally:
        need(program, "run.stop")


# -- small helpers ------------------------------------------------------------


def open_editor(ui: Ui, *, reset: bool = True) -> str:
    """The editor, opened on Button 1 as `window.open` does, then Show Everything
    (opened on one control it shows only that control's path, 16 S63); its title."""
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
    if reset:
        # Start from All Modes: a mode kept by an earlier test (or run) is cleared
        # first, and the reset itself is checked.
        ui.act(title, SHOW_ALL)
        wait_for(ui, title, "")
    return title


def chart(ui: Ui, title: str) -> dict[str, Any]:
    """The chart JSON. THE ONE SEAM (the user, ~17:03 PC clock, "approved as
    recommended" to question 35 a): `window.read` on the Binding Flow Editor answers
    one `flowEditor` key with the chart data (read-only, 13 S42). NOT YET BUILT
    (box/flowread); `modeFocus` and `dim` are NOT YET BUILT too."""
    return dict(ui.call("window.read", window=title)["flowEditor"])


def mode_name(c: dict[str, Any], entry: dict[str, Any]) -> str:
    return str(c["modes"][int(entry["mode"])]["mode"])


def boxes_by_mode(c: dict[str, Any]) -> dict[str, list[dict[str, Any]]]:
    out: dict[str, list[dict[str, Any]]] = {}
    for box in c["boxes"]:
        out.setdefault(mode_name(c, box), []).append(box)
    return out


def wait_for(ui: Ui, title: str, focus: str) -> dict[str, Any]:
    """Waits (bounded) until the chart's `modeFocus` reads `focus`."""
    deadline = time.monotonic() + WAIT_S
    while True:
        c = chart(ui, title)
        if c.get("modeFocus") == focus:
            return c
        assert time.monotonic() < deadline, (
            f"modeFocus reads {c.get('modeFocus')!r}, not {focus!r}"
        )
        time.sleep(POLL_S)


def assert_dim(c: dict[str, Any], dim_mode: str | None) -> None:
    """Every binding, box and connection of `dim_mode` is dim, all the others are
    not; None: nothing is dim. A leader is dim when its end box is."""
    for entry in [*c["bindings"], *c["boxes"]]:
        want = dim_mode is not None and mode_name(c, entry) == dim_mode
        assert bool(entry.get("dim", False)) is want, (dim_mode, entry)
    by_id = {str(b["id"]): b for b in c["boxes"]}
    compared = 0
    # `connections` became `leaders` (to-do 272, contract 2.4): `to` is {"box"} on a box, or
    # {"x", "y"} on a free end, which has no end box and is left out of the comparison.
    for line in c["leaders"]:
        end = by_id.get(str(line["to"].get("box")))
        if end is not None:
            compared += 1
            assert bool(line.get("dim", False)) is bool(end.get("dim", False)), line
    assert compared >= 1, "no connection was compared: the profile draws none"
    # A central gate is dim by its mode (contract 1); none is drawn unless chosen.
    for gate in c.get("central", []):
        want = dim_mode is not None and mode_name(c, gate) == dim_mode
        assert bool(gate.get("dim", False)) is want, (dim_mode, gate)
    # The inherited chip is dim by its child mode (Combat has no parent here, so
    # none is drawn; a profile that gives one is checked the same way).
    for index, entry in enumerate(c["modes"]):
        if "inherited" in entry:
            want = dim_mode is not None and str(entry["mode"]) == dim_mode
            assert bool(entry["inherited"].get("dim", False)) is want, (index, entry)


def box_of(c: dict[str, Any], box_id: object) -> dict[str, Any]:
    return next(b for b in c["boxes"] if b["id"] == box_id)


def place(entry: dict[str, Any]) -> tuple[int, int]:
    return int(entry["place"]["x"]), int(entry["place"]["y"])


# -- the tests ----------------------------------------------------------------


def test_show_only_a_mode_dims_the_other_modes(ui: Ui, rig: Rig) -> None:
    """16 S-next, contract 1 and 7 test 1: choosing Combat dims Default's control
    boxes, boxes and connections, and only those; Combat's stay normal; nothing is
    hidden (all three paths are still in the chart) and places are those of All
    Modes. Fails on a build without it: `flowEditor.show.mode` is not declared, and
    the chart has no `modeFocus` or `dim`."""
    title = open_editor(ui)
    before = chart(ui, title)
    assert before.get("modeFocus", "") == ""
    assert_dim(before, None)
    ui.act(title, SHOW_MODE, mode="Combat")
    c = wait_for(ui, title, "Combat")
    assert_dim(c, "Default")
    assert any(b.get("dim") for b in c["bindings"]), (
        "no dim entry: the filter is absent"
    )
    assert len(c["bindings"]) == len(before["bindings"]), "dim must not hide"
    assert [place(b) for b in c["bindings"]] == [place(b) for b in before["bindings"]]
    assert c["bounds"] == before["bounds"]


def test_all_modes_clears_the_dim(ui: Ui, rig: Rig) -> None:
    """Row 28 (the off choice, question 32 a "approved as recommended"): View >
    Show Only a Mode > All Modes. Choosing it after a mode leaves `modeFocus` ""
    and nothing dim. Fails on a build without it: `flowEditor.show.allModes` is not
    declared."""
    title = open_editor(ui)
    ui.act(title, SHOW_MODE, mode="Combat")
    assert_dim(wait_for(ui, title, "Combat"), "Default")
    ui.act(title, SHOW_ALL)
    assert_dim(wait_for(ui, title, ""), None)
    # Choosing the other mode dims the first: the choice is one mode at a time.
    ui.act(title, SHOW_MODE, mode="Default")
    assert_dim(wait_for(ui, title, "Default"), "Combat")


def test_the_choice_is_kept_program_wide(ui: Ui, rig: Rig) -> None:
    """Contract 3, question 1 a (kept like Follow Presses; the `binding-flow-editor`
    state has `modeFocus`): after the editor is closed and opened again, Combat
    is still the chosen mode; and Show Everything leaves it alone. Fails on a
    build without it: no `modeFocus` is kept or restored, the reopened chart has
    none."""
    title = open_editor(ui)
    ui.act(title, SHOW_MODE, mode="Combat")
    wait_for(ui, title, "Combat")
    ui.act(title, "flowEditor.show.everything")
    assert_dim(wait_for(ui, title, "Combat"), "Default")
    ui.close_all()
    # Not reset: the point is what the reopened editor restored.
    reopened = open_editor(ui, reset=False)
    assert_dim(wait_for(ui, reopened, "Combat"), "Default")


def test_the_api_can_still_act_on_a_dimmed_box(ui: Ui, rig: Rig) -> None:
    """Contract 3, question 2 a: the API is not a click; `flowEditor.box.move` on a
    dim box works, and the box stays dim. Fails on a build without it: nothing is
    dim (the assertion on `dim` first), so the move proves nothing there."""
    title = open_editor(ui)
    ui.act(title, SHOW_MODE, mode="Combat")
    c = wait_for(ui, title, "Combat")
    dim_box = boxes_by_mode(c)["Default"][0]
    assert dim_box.get("dim") is True, dim_box
    x, y = place(dim_box)
    answer = ui.act(title, "flowEditor.box.move", box=dim_box["id"], x=x + 480, y=y)
    assert answer.get("ran") is True, answer
    moved = box_of(chart(ui, title), dim_box["id"])
    assert place(moved) == (x + 480, y), moved
    assert moved.get("dim") is True


def test_tidy_everything_includes_dimmed_items(ui: Ui, rig: Rig) -> None:
    """Contract 1, question 3 a, 16 S100: with Combat chosen, a dim Default box that
    was moved far away is brought back by Tidy Everything with the rest. Fails on
    a build without it: nothing is dim, so the first assertion fails; a build that
    tidies only the chosen mode leaves the dim box where it was moved."""
    title = open_editor(ui)
    ui.act(title, SHOW_MODE, mode="Combat")
    c = wait_for(ui, title, "Combat")
    dim_box = boxes_by_mode(c)["Default"][0]
    assert dim_box.get("dim") is True, dim_box
    x, y = place(dim_box)
    far = (x + 1600, y + 900)
    moved = ui.act(title, "flowEditor.box.move", box=dim_box["id"], x=far[0], y=far[1])
    assert moved.get("ran") is True, moved
    # The move must have worked BEFORE Tidy, or "left in place" proves nothing.
    assert place(box_of(chart(ui, title), dim_box["id"])) == far
    ui.act(title, "flowEditor.tidy.everything")
    deadline = time.monotonic() + WAIT_S
    while True:
        tidy = box_of(chart(ui, title), dim_box["id"])
        if place(tidy) != far:
            break
        assert time.monotonic() < deadline, (
            "Tidy Everything left the dim box where it was"
        )
        time.sleep(POLL_S)
    assert tidy.get("dim") is True


def test_a_frame_drag_carries_only_the_normal_boxes(ui: Ui, rig: Rig) -> None:
    """Contract 1, question 4 a (pf9/frames 12 a: boxes fully inside move with the
    frame): a frame around a Default (dim) box and a Combat (normal) box, dragged
    by (+0, +300), carries the Combat box and leaves the dim one. Fails on a build
    without it: no `dim` (first assertion), and one without the rule moves both."""
    title = open_editor(ui)
    ui.act(title, SHOW_MODE, mode="Combat")
    c = wait_for(ui, title, "Combat")
    by_mode = boxes_by_mode(c)
    dim_box, normal_box = by_mode["Default"][0], by_mode["Combat"][0]
    assert dim_box.get("dim") is True and not normal_box.get("dim"), c["boxes"]
    w, h = int(c["layout"]["box"]["w"]), int(c["layout"]["box"]["h"])
    xs = [place(dim_box)[0], place(normal_box)[0]]
    ys = [place(dim_box)[1], place(normal_box)[1]]
    left, top = min(xs) - 20, min(ys) - 40
    ui.act(
        title,
        FRAME_ADD,
        x=left,
        y=top,
        width=max(xs) + w + 20 - left,
        height=max(ys) + h + 20 - top,
        label="Both modes",
    )
    frames = chart(ui, title)["frames"]
    assert len(frames) == 1, frames
    inside = {str(i) for i in frames[0]["inside"]}
    # The normal box is carried, so it is inside. The dim box is geometrically
    # inside the frame too, but `inside` may leave it out (question 4 a): it is not
    # required here, and its place is what is checked below.
    assert str(normal_box["id"]) in inside, frames
    rect = frames[0]["rect"]
    dx, dy = place(dim_box)
    assert rect["x"] <= dx and dx + w <= rect["x"] + rect["w"], (rect, dim_box)
    assert rect["y"] <= dy and dy + h <= rect["y"] + rect["h"], (rect, dim_box)
    moved = ui.act(title, FRAME_MOVE, frame=frames[0]["id"], x=left, y=top + 300)
    assert moved.get("ran") is True, moved
    after = chart(ui, title)
    new = {str(b["id"]): b for b in after["boxes"]}
    assert place(new[str(normal_box["id"])]) == (
        place(normal_box)[0],
        place(normal_box)[1] + 300,
    ), "the normal box was not carried"
    assert place(new[str(dim_box["id"])]) == place(dim_box), "the dim box was carried"
    assert all(not f.get("dim") for f in after["frames"]), "a frame is never dim"


def test_the_choice_writes_nothing(ui: Ui, program: Program, rig: Rig) -> None:
    """16 S-next: dim is a view state: no change to the saved profile, no Undo step,
    no History entry. Fails on a build without it: the first chart assertion (no
    `modeFocus` after the choice)."""
    # Opening the editor lays the boxes out and the first save writes their places
    # (and its History lines): open and save once first, then take the baseline.
    title = open_editor(ui)
    ui.act(title, SHOW_ALL)
    wait_for(ui, title, "")
    need(program, "profile.save")
    before = rig.path.read_bytes()
    entries = len(need(program, "history.list", limit=500)["entries"])
    ui.act(title, SHOW_MODE, mode="Combat")
    wait_for(ui, title, "Combat")
    ui.act(title, SHOW_ALL)
    wait_for(ui, title, "")
    need(program, "profile.save")
    assert rig.path.read_bytes() == before, "the mode choice changed the profile"
    assert len(need(program, "history.list", limit=500)["entries"]) == entries
    assert need(program, "state").get("unsaved") is not True


def test_a_mode_the_profile_lacks_is_not_found_and_changes_nothing(
    ui: Ui, rig: Rig
) -> None:
    """Contract 3 (`set_mode_focus`: an unknown mode is `{"error": "No mode <name>.",
    "code": "not_found"}`; flow_actions.js gives that JSON as the run's `result`): a
    run whose result carries a string `error` and `code` is answered as a call error
    with that code (commands.js), so the call raises `not_found` "No mode Nope.", and
    the chart keeps the mode chosen before (and nothing is dim from the bad name).
    Fails on a build without it: the id `flowEditor.show.mode` is not declared."""
    title = open_editor(ui)
    ui.act(title, SHOW_MODE, mode="Combat")
    wait_for(ui, title, "Combat")
    with pytest.raises(ctl.CallError) as refused:
        ui.act(title, SHOW_MODE, mode="Nope")
    assert refused.value.code == "not_found", refused.value
    assert "No mode Nope." in str(refused.value), refused.value
    assert_dim(chart(ui, title), "Default")
    assert chart(ui, title)["modeFocus"] == "Combat"
