# SPDX-License-Identifier: GPL-3.0-only

"""Labelled frames in the Binding Flow Editor, end to end (FRAMES-E2E; Spec: 16
S60, S92, S336-S340; D-16-FRAMES; the lead's list: draw, a carried drag moves
exactly the boxes fully inside, Ctrl moves it alone, rename, delete keeps the
boxes, save and load keeps it, History skips it, Insert > Frame works while
running (answer 31 a)).

The program in test mode on a test copy, driven only through the control API
(`action.run` of the editor's declared ids, `window.read`, `window.click`,
`window.drag`, `bindings.get`, `profile.save`, `history.list`, `profile.diff`).
Nothing here imports the program's code.

Needs (everything of the frames is NOT YET MERGED: branch pf9/frames, commit
918c1ba89, not in 2d460a1f1; the tests run against the deploy that carries it):
  - NOT YET MERGED (pf9/frames 918c1ba89): the editor actions
    `flowEditor.frame.add {x, y, width, height, label?}` (answers `{frame}`),
    `flowEditor.frame.select {frame, add?}`, `flowEditor.frame.move {frame, x, y,
    alone?}`, `flowEditor.frame.resize {frame, x, y, width, height}`,
    `flowEditor.frame.rename {frame, label}`, `flowEditor.frame.delete {frame}`
    (qml/flow_frames.js, put in the one list by qml/flow_actions.js).
  - NOT YET MERGED (pf9/frames 918c1ba89): the QML objectNames `flowFrame`,
    `flowFrameLabel` (its text is the label), `flowFrameTab`, `flowMenuInsertFrame`
    (the Insert menu's Frame row; its menu is `flowMenuInsert`); `flowCanvas`
    (the chart item the drag draws in) is on the branch too.
  - NOT YET MERGED (pf9/frames 918c1ba89): the profile file's section
    `<frames><frame id x y width height>label</frame></frames>` after `<modes>`,
    written only when there is a frame (core/flow/frames.rs).
  - NOT YET MERGED (pf9/frames 918c1ba89): the refusals "A frame needs a label."
    and "No frame is named <id>." (words list WORDS-T9 B 15, 16).
  - NOT YET BUILT (box/flowread; the user approved it, question 35 a; it closes
    FRAMES-API-READ): `window.read` of the editor answers a `flowEditor` key, the
    chart JSON (the seam `chart(ui, title)`); the live frames are read from its
    `frames` (`{id, label, rect {x, y, w, h}, inside}`). The tests about the saved
    file (save and load, History, delete) read the file.
  - Assumes the world core is merged with the frames (FRAMES-MERGE; trial 9's
    deploy has it, main 2026-12-24):
    `flowEditor.box.move` and a frame's x, y are the same world points, and a
    frame's drag carries every item fully inside it on that plane.

"Labelled frame" is the glossary's word (a rectangle on the chart with its label
on a tab; the red debug frame is another thing).

Every test fails on a build without the frames: the id `flowEditor.frame.add` is
declared by no window there (`action.run` answers `unknown_action`/`not_found`),
no `flowFrameLabel` object is drawn, the file has no `<frames>`.
"""

from __future__ import annotations

import re
import shutil
import time
from collections.abc import Iterator
from pathlib import Path
from typing import Any

import pytest
from parity_ui.harness import POLL_S, WAIT_S, Ui, exit_program, need
from parity_ui.wtools import first, geometry

from .harness import STICK_ID, AnotherCopyOpen, Program

EDITOR = "Binding Flow Editor"
RUNNING = "The profile is running."
BLANK = "A frame needs a label."  # NOT YET MERGED (pf9/frames 918c1ba89)
BOX_W, BOX_H = 160, 56  # a box's size: a frame is never smaller (16 S336)
LABEL_ITEM = "flowFrameLabel"  # NOT YET MERGED (pf9/frames 918c1ba89)

# The frame round the first box (A, fully inside) whose right edge cuts the
# second (B, partly inside); the third (C) is far outside.
FRAME = (350, 250, 500, 200)  # x, y, width, height (world points)
PLACES = {"a": (400, 300), "b": (780, 300), "c": (1400, 300)}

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
    started = Program(tmp_path_factory.mktemp("frames-home"))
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
    """The loaded profile: its file, the binding's start and its three boxes."""

    def __init__(self, path: Path, start: str, boxes: dict[str, str]) -> None:
        self.path = path
        self.start = start
        self.boxes = boxes  # "a", "b", "c" -> box id


@pytest.fixture
def rig(program: Program, ui: Ui, tmp_path: Path) -> Rig:
    """A profile with one binding (Test Stick Button 1) and three boxes behind
    it, placed at PLACES: a Tempo (A), and a Map to vJoy on its short (B) and on
    its long point (C). The editor is open on Show Everything."""
    path = tmp_path / "Frames.xml"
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
    boxes = {"a": a, "b": b, "c": c}
    for key in ("c", "b", "a"):  # one at a time, the last moved is the first checked
        x, y = PLACES[key]
        moved = ui.act(title, "flowEditor.box.move", box=boxes[key], x=x, y=y)
        assert moved["ran"] is True, moved
    ui.act(title, "flowEditor.show.everything")
    need(program, "profile.save")
    result = Rig(path, start, boxes)
    assert places(program, result) == PLACES, places(program, result)
    return result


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


def places(program: Program, rig: Rig) -> dict[str, tuple[int, int]]:
    """The saved places of the three boxes, as `bindings.get` gives them."""
    got = need(program, "bindings.get", id=rig.start)["boxes"]
    by_id = {str(b["id"]): b for b in got}
    out: dict[str, tuple[int, int]] = {}
    for key, box in rig.boxes.items():
        place = by_id[box].get("place")
        assert place is not None, f"box {key} has no saved place: {by_id[box]}"
        out[key] = (int(place["x"]), int(place["y"]))
    return out


def add_frame(ui: Ui, label: str | None = None, rect: tuple[int, ...] = FRAME) -> str:
    """`flowEditor.frame.add` (NOT YET MERGED, pf9/frames 918c1ba89); the new
    frame's id from the answer `{frame}`."""
    args: dict[str, Any] = {
        "x": rect[0],
        "y": rect[1],
        "width": rect[2],
        "height": rect[3],
    }
    if label is not None:
        args["label"] = label
    answer = ui.act(editor_title(ui), "flowEditor.frame.add", **args)
    assert answer["ran"] is True, answer
    return str(answer["result"]["frame"])


def labels(ui: Ui) -> list[str]:
    """The labels of the frames drawn now, in tree order (`flowFrameLabel`)."""
    items = ui.call("window.read", window=editor_title(ui), details=True)["items"]
    return [str(i.get("text", "")) for i in items if i.get("name") == LABEL_ITEM]


def wait_labels(ui: Ui, expected: list[str]) -> None:
    deadline = time.monotonic() + WAIT_S
    while True:
        shown = labels(ui)
        if sorted(shown) == sorted(expected):
            return
        assert time.monotonic() < deadline, f"frames drawn: {shown}, not {expected}"
        time.sleep(POLL_S)


def chart(ui: Ui, title: str) -> dict[str, Any]:
    """The editor's chart JSON: `window.read` of the Binding Flow Editor answers
    a `flowEditor` key (boxes, connections, central boxes, frames, mode shown,
    dim). NOT YET BUILT (box/flowread; the user approved it, question 35 a; it
    closes FRAMES-API-READ). The same seam as in the other e2e files."""
    answer = ui.call("window.read", window=title)
    assert "flowEditor" in answer, f"no flowEditor chart in the read: {list(answer)}"
    return dict(answer["flowEditor"])


def live_frames(ui: Ui) -> dict[str, dict[str, Any]]:
    """The frames the editor holds now, by id, from `chart["frames"]` (pf9/frames'
    shape `{id, label, rect {x, y, w, h}, inside}`; NOT YET MERGED, 918c1ba89):
    `rect` as (x, y, w, h), `label`, and `inside` (what a drag carries now)."""
    found: dict[str, dict[str, Any]] = {}
    for f in chart(ui, editor_title(ui)).get("frames", []):
        r = f["rect"]
        found[str(f["id"])] = {
            "rect": (int(r["x"]), int(r["y"]), int(r["w"]), int(r["h"])),
            "label": str(f["label"]),
            "inside": [str(i) for i in f.get("inside", [])],
        }
    return found


def saved_frames(program: Program, rig: Rig) -> dict[str, dict[str, Any]]:
    """The frames in the saved file (`<frame id x y width height>label</frame>`),
    by id. Saves first: the file is the one place the rectangle is readable
    (FRAMES-API-READ)."""
    need(program, "profile.save")
    text = rig.path.read_text(encoding="utf-8")
    found: dict[str, dict[str, Any]] = {}
    pattern = re.compile(
        r'<frame id="([^"]+)" x="(-?\d+)" y="(-?\d+)" '
        r'width="(\d+)" height="(\d+)"\s*(?:/>|>(.*?)</frame>)',
        re.DOTALL,
    )
    for m in pattern.finditer(text):
        found[m.group(1)] = {
            "rect": (
                int(m.group(2)),
                int(m.group(3)),
                int(m.group(4)),
                int(m.group(5)),
            ),
            "label": (m.group(6) or "").strip(),
        }
    return found


def refused(answer: Answer, sentence: str) -> None:
    assert answer == {"ran": False, "reason": sentence}, answer


def history_count(program: Program) -> int:
    return len(need(program, "history.list", limit=500)["entries"])


# -- the tests ----------------------------------------------------------------


def test_a_frame_is_drawn_labelled_and_numbered_when_the_label_is_taken(
    ui: Ui, program: Program, rig: Rig
) -> None:
    """16 S336, S340: `flowEditor.frame.add` draws a frame at the given world
    rectangle, labelled "Frame"; the next with no label is "Frame 2", then "Frame
    3"; a rectangle smaller than a box is a box's size; a given label is kept.
    Fails on a build without frames: `flowEditor.frame.add` is declared by no
    window (the act answers not ran / unknown action) and no `flowFrameLabel`
    item is drawn."""
    assert labels(ui) == [], "a profile with no frame draws none"
    one = add_frame(ui)
    two = add_frame(ui, rect=(1000, 600, 0, 0))  # a click: a box's size
    three = add_frame(ui, rect=(1200, 600, 300, 200))
    named = add_frame(ui, label="Throttle", rect=(1600, 600, 300, 200))
    assert len({one, two, three, named}) == 4
    wait_labels(ui, ["Frame", "Frame 2", "Frame 3", "Throttle"])
    saved = live_frames(ui)
    assert saved[one]["rect"] == FRAME
    assert saved[two]["rect"][2] >= BOX_W and saved[two]["rect"][3] >= BOX_H, saved[two]
    assert saved[named]["label"] == "Throttle"


def test_a_carried_drag_moves_exactly_the_boxes_fully_inside_as_one_undo_step(
    ui: Ui, program: Program, rig: Rig
) -> None:
    """16 S337 (answer 12 a: "boxes fully inside a frame at drag start move with
    it"): `flowEditor.frame.move` without `alone` moves the frame and box A
    (fully inside), by the same offset; box B (its edge cut by the frame's) and
    box C (outside) stay; one Undo puts all of it back, the next takes the
    frame away. Fails on a build without frames: no `flowEditor.frame.add` to
    make the frame."""
    frame = add_frame(ui)
    title = editor_title(ui)
    before = places(program, rig)
    assert before == PLACES
    dx, dy = 300, 500
    inside = live_frames(ui)[frame]["inside"]
    assert rig.boxes["a"] in inside, inside
    assert rig.boxes["b"] not in inside and rig.boxes["c"] not in inside, inside
    moved = ui.act(
        title, "flowEditor.frame.move", frame=frame, x=FRAME[0] + dx, y=FRAME[1] + dy
    )
    assert moved["ran"] is True, moved
    after = places(program, rig)
    assert after["a"] == (PLACES["a"][0] + dx, PLACES["a"][1] + dy), after
    assert after["b"] == PLACES["b"], "a box the frame's edge cuts is not carried"
    assert after["c"] == PLACES["c"], "a box outside is not carried"
    assert live_frames(ui)[frame]["rect"] == (
        FRAME[0] + dx,
        FRAME[1] + dy,
        FRAME[2],
        FRAME[3],
    )
    assert ui.act(title, "flowEditor.undo")["ran"] is True
    assert places(program, rig) == PLACES, "one Undo puts every box back"
    assert live_frames(ui)[frame]["rect"] == FRAME, "and the frame"
    assert ui.act(title, "flowEditor.undo")["ran"] is True  # the Insert Frame step
    wait_labels(ui, [])


def test_move_alone_is_ctrl_drag_and_moves_the_frame_and_nothing_else(
    ui: Ui, program: Program, rig: Rig
) -> None:
    """16 S337 (answer 12 a: "Ctrl+drag moves the frame alone"): the drag's Ctrl
    is the argument `alone: true` of `flowEditor.frame.move` (the QML test covers
    the key; this the run it makes); no box moves, not even the one fully inside.
    A resize moves nothing else either. Fails on a build without frames: no
    `flowEditor.frame.move`."""
    frame = add_frame(ui)
    title = editor_title(ui)
    moved = ui.act(
        title,
        "flowEditor.frame.move",
        frame=frame,
        x=FRAME[0] + 200,
        y=FRAME[1] + 200,
        alone=True,
    )
    assert moved["ran"] is True, moved
    assert places(program, rig) == PLACES
    assert live_frames(ui)[frame]["rect"][:2] == (
        FRAME[0] + 200,
        FRAME[1] + 200,
    )
    resized = ui.act(
        title,
        "flowEditor.frame.resize",
        frame=frame,
        x=FRAME[0],
        y=FRAME[1],
        width=FRAME[2] + 400,
        height=FRAME[3] + 400,
    )
    assert resized["ran"] is True, resized
    assert places(program, rig) == PLACES
    assert live_frames(ui)[frame]["rect"] == (
        FRAME[0],
        FRAME[1],
        FRAME[2] + 400,
        FRAME[3] + 400,
    )


def test_rename_shows_the_new_label_and_a_blank_one_is_refused(
    ui: Ui, program: Program, rig: Rig
) -> None:
    """16 S337, S340 (words: "A frame needs a label.", "No frame is named <id>."):
    `flowEditor.frame.rename` changes the label on the tab and in the file; a
    blank label is refused with that sentence and changes nothing; a wrong id is
    refused. Fails on a build without frames: no `flowEditor.frame.rename`."""
    frame = add_frame(ui)
    title = editor_title(ui)
    done = ui.act(title, "flowEditor.frame.rename", frame=frame, label="Throttle")
    assert done["ran"] is True, done
    wait_labels(ui, ["Throttle"])
    assert live_frames(ui)[frame]["label"] == "Throttle"
    refused(ui.act(title, "flowEditor.frame.rename", frame=frame, label="  "), BLANK)
    assert labels(ui) == ["Throttle"]
    refused(
        ui.act(title, "flowEditor.frame.rename", frame="nope", label="X"),
        "No frame is named nope.",
    )


def test_delete_takes_the_frame_and_keeps_every_box(
    ui: Ui, program: Program, rig: Rig
) -> None:
    """16 S337: `flowEditor.frame.delete` removes the frame only; the boxes
    inside (A) and outside stay at their places, the file has no `<frames>` again;
    Undo brings the frame back with its label. Fails on a build without frames:
    no `flowEditor.frame.delete`."""
    frame = add_frame(ui, label="Throttle")
    title = editor_title(ui)
    assert ui.act(title, "flowEditor.frame.delete", frame=frame)["ran"] is True
    wait_labels(ui, [])
    assert places(program, rig) == PLACES, "nothing inside went"
    assert len(need(program, "bindings.get", id=rig.start)["boxes"]) == 3
    need(program, "profile.save")
    assert "<frames" not in rig.path.read_text(encoding="utf-8")
    assert ui.act(title, "flowEditor.undo")["ran"] is True
    wait_labels(ui, ["Throttle"])
    assert places(program, rig) == PLACES


def test_a_saved_frame_comes_back_when_the_profile_is_loaded(
    ui: Ui, program: Program, rig: Rig
) -> None:
    """16 S338: a frame is saved in the profile's `<frames>` section (only when
    there is one) and `profile.load` brings it back with its label and rectangle,
    drawn again in the editor. Fails on a build without frames: no
    `<frames>` section is written, so the frame is gone after the load."""
    need(program, "profile.save")
    assert "<frames" not in rig.path.read_text(encoding="utf-8"), "no frame, no section"
    frame = add_frame(ui, label="Throttle")
    saved = saved_frames(program, rig)
    assert saved[frame] == {"rect": FRAME, "label": "Throttle"}, saved
    text = rig.path.read_text(encoding="utf-8")
    assert text.index("</modes>") < text.index("<frames"), "after <modes>"

    ui.close(editor_title(ui))
    need(program, "profile.load", path=str(rig.path))
    mode = str(need(program, "state")["mode"])
    ui.call(
        "window.open",
        id="tools.bindingFlowEditor",
        args={"device": STICK_ID, "control": "button 1", "mode": mode},
    )
    ui.act(editor_title(ui), "flowEditor.show.everything")
    wait_labels(ui, ["Throttle"])
    assert saved_frames(program, rig) == saved
    assert places(program, rig) == PLACES


def test_a_frame_makes_no_history_entry_and_no_difference(
    ui: Ui, program: Program, rig: Rig, tmp_path: Path
) -> None:
    """16 S338: History, `profile.diff` and the fingerprint skip frames as they
    skip places: drawing, moving, renaming and deleting a frame, then saving,
    adds no History entry and `profile.diff` against the file saved before names
    no difference (although the file itself differs while the frame exists).
    Fails on a build without frames: the first `flowEditor.frame.add` is not
    declared; and on a build that counts frames the diff or History is not
    empty."""
    before_file = tmp_path / "before.xml"
    need(program, "profile.save")
    shutil.copyfile(rig.path, before_file)
    entries = history_count(program)

    frame = add_frame(ui)
    title = editor_title(ui)
    ui.act(
        title,
        "flowEditor.frame.move",
        frame=frame,
        x=FRAME[0] + 50,
        y=FRAME[1],
        alone=True,
    )
    ui.act(title, "flowEditor.frame.rename", frame=frame, label="Throttle")
    need(program, "profile.save")
    assert rig.path.read_bytes() != before_file.read_bytes(), "the frame is in the file"
    diff = need(program, "profile.diff", a=str(before_file), b="open")
    assert diff["differences"] == [], diff
    assert history_count(program) == entries, "a frame wrote History"

    ui.act(title, "flowEditor.frame.delete", frame=frame)
    need(program, "profile.save")
    assert history_count(program) == entries
    assert rig.path.read_bytes() == before_file.read_bytes(), "saved as it was"


def test_insert_frame_works_while_the_profile_runs(
    ui: Ui, program: Program, rig: Rig
) -> None:
    """16 S60, S92, S338 (answer 31 a: Insert > Frame works while running; the
    rest of Insert stays greyed): with the profile running, `flowEditor.frame.add`
    is listed enabled and runs, its Undo works, an edit that is not layout
    (`flowEditor.box.add`) answers "The profile is running."; and the menu row
    Insert > Frame, then a drag on the chart, draws a frame (the user's gesture).
    Fails on a build without frames: no `flowEditor.frame.add` in the action list
    and no `flowMenuInsertFrame` row."""
    title = editor_title(ui)
    need(program, "run.start")
    rows = {str(r["id"]): r for r in ui.actions(title)}
    assert rows["flowEditor.frame.add"]["enabled"] is True, rows.get(
        "flowEditor.frame.add"
    )
    assert rows["flowEditor.box.add"]["enabled"] is False, "Insert > Action is greyed"
    frame = add_frame(ui, label="While running")
    wait_labels(ui, ["While running"])
    refused(ui.act(title, "flowEditor.box.add", kind="tempo"), RUNNING)
    assert places(program, rig) == PLACES

    # The menu row and the drag: Insert, Frame, then drag on the chart. The point
    # (70% across and down the canvas) is ASSUMED to be empty chart: it is not
    # checked against the boxes or the frame, because the chart gives world
    # points, not screen ones. What is checked: one frame before the drag.
    assert list(live_frames(ui)) == [frame]
    ui.wait_for(title, text="Insert")
    _click(ui, title, "Insert")
    ui.wait_for(title, item="flowMenuInsertFrame")
    _click(ui, title, "flowMenuInsertFrame")
    canvas = first(
        ui.call("window.read", window=title, details=True)["items"], "flowCanvas"
    )
    x0 = int(canvas["x"] + canvas["width"] * 0.7)
    y0 = int(canvas["y"] + canvas["height"] * 0.7)
    ui.call(
        "window.drag", window=title, **{"from": [x0, y0], "to": [x0 + 160, y0 + 100]}
    )
    deadline = time.monotonic() + WAIT_S
    # The editor's own frame list, not the drawn labels: the new frame's label is in
    # rename (16 S341), so no flowFrameLabel shows for it yet.
    while len(live_frames(ui)) < 2:
        assert time.monotonic() < deadline, f"no frame drawn by the drag: {live_frames(ui)}"
        time.sleep(POLL_S)
    assert geometry(ui, title)["width"] > 0  # the window is still there
    assert ui.act(title, "flowEditor.undo")["ran"] is True  # frames undo while running
    assert set(live_frames(ui)) == {frame}, "the drag-drawn frame is undone"
    assert labels(ui) == ["While running"]


def _click(ui: Ui, title: str, name: str) -> None:
    answer = ui.call("window.click", window=title, at=name)
    assert answer is not None
