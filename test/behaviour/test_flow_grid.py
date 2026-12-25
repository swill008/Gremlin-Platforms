# SPDX-License-Identifier: GPL-3.0-only

"""The Binding Flow Editor's grid, snap and ruler guides, end to end (GRID-E2E;
Spec: 16 S59, S339, S340; 13 S169, S171).

The program in test mode on a test copy, driven only through the control API:
the Binding Flow Editor is opened with `window.open {id: tools.bindingFlowEditor,
args}`, its View and Edit menus are read with `menu.read {window, menu}` by the
menus' objectNames (`flowMenuView`, `flowMenuGrid`, `flowMenuGridSize`,
`flowMenuEdit`: a row's `text`, `checked`, `enabled`), the rows are run as the
declared ids with `action.run`, and the profile is read with `profile.get
{part: "xml"}` and `profile.state`. A box is moved by a real drag
(`window.drag`) over the canvas. Nothing here imports the program's code.

Needs (NOT YET BUILT, box/flowread: `window.read`'s `flowEditor` chart key, read
for the chart's guides and a box's place;
all the rest NOT YET MERGED: the box's `box/grid` branch, refs/remotes/box/grid,
still in progress, not in 2d460a1f1; the ids and rows are read from its
qml/flow_actions.js, qml/FlowMenuBar.qml, qml/flow_snap.js,
native/crates/ui/src/flow_editor_window/grid.rs):
  - the ids `flowEditor.grid.show {on?}`, `grid.size {size}`, `snap.grid {on?}`,
    `snap.entities {on?}`, `guides.show {on?}`, `guides.clear`, `guide.add
    {axis, at}`, `guide.move {axis, index, at}`, `guide.remove {axis, index}`
    and `grid.snap {on, size}`;
  - the View menu rows Show Guides, Clear Guides, Snap to Grid and Snap to
    Entities, and the submenus `flowMenuGrid` (Show Grid, Size) and
    `flowMenuGridSize` (1 2 4 8 12 16 24 32 48 64 200 400);
  - the Undo step names "Add Guide", "Move Guide", "Delete Guide" and "Clear
    Guides" (read from the Edit menu's Undo row, `flowMenuEdit`);
  - the guides in the saved file: `<place guide="x" x="400"/>` and
    `<place guide="y" y="160"/>` (profile_model/guides.rs, flow/grid.rs).
Also assumed, from the control API's contract (13 S81) and not from the branch:
`menu.read` answers `{"menus": [{"items": [{text, enabled, checked}]}]}` for a
QML menu read by objectName, closed or open; a window pixel is one chart unit at
zoom 100 (the offscreen Qt platform has a device ratio of 1).

The settings are program-wide and kept with the editor's view, so these tests
leave them as the first test finds them (the `ui` fixture puts the defaults
back); `test_the_defaults_...` must run on the program's fresh home, which it
does as the first test of this module's own program.
"""

from __future__ import annotations

import json
import re
import time
import xml.etree.ElementTree as ElementTree
from collections.abc import Iterator
from pathlib import Path
from typing import Any

import pytest
from parity_ui import wtools
from parity_ui.harness import POLL_S, WAIT_S, Ui, exit_program, need

from .harness import STICK_ID, AnotherCopyOpen, Program

EDITOR = "Binding Flow Editor"
SIZES = ["1", "2", "4", "8", "12", "16", "24", "32", "48", "64", "200", "400"]

# NOT YET MERGED (box/grid): every id below.
GRID_IDS = {
    "grid.show": ["on"],
    "grid.size": ["size"],
    "snap.grid": ["on"],
    "snap.entities": ["on"],
    "guides.show": ["on"],
    "guides.clear": [],
    "guide.add": ["axis", "at"],
    "guide.move": ["axis", "index", "at"],
    "guide.remove": ["axis", "index"],
    "grid.snap": ["on", "size"],
}
NO_GUIDES = "There are no guides."  # NOT YET MERGED (box/grid): clear's reason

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

GUIDE = re.compile(r'<place guide="(x|y)" (?:x|y)="(-?\d+)"/>')


# -- fixtures -----------------------------------------------------------------


@pytest.fixture(scope="module")
def program(tmp_path_factory: pytest.TempPathFactory) -> Iterator[Program]:
    started = Program(tmp_path_factory.mktemp("grid-home"))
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
        # The settings outlive the test (program-wide): back to the defaults.
        title = open_editor(view)
        set_defaults(view, title)
    finally:
        view.close_all()


class Rig:
    """The loaded profile: the Test Stick's Button 1 bound to one Map to vJoy
    box."""

    def __init__(self, path: Path, start: str) -> None:
        self.path = path
        self.start = start

    def box(self, program: Program) -> dict[str, Any]:
        return dict(need(program, "bindings.get", id=self.start)["boxes"][0])


@pytest.fixture
def rig(program: Program, tmp_path: Path) -> Iterator[Rig]:
    path = tmp_path / "Grid.xml"
    path.write_text(BASE, encoding="utf-8")
    need(program, "run.stop")
    if need(program, "state").get("unsaved"):
        need(program, "profile.save")
    need(program, "profile.load", path=str(path))
    need(
        program,
        "bindings.add",
        device=STICK_ID,
        input={"type": "button", "id": 1},
        mode="Default",
        action={
            "type": "map-to-vjoy",
            "settings": {"vjoy-device-id": 1, "vjoy-input-id": 1},
        },
    )
    rows = need(
        program, "bindings.list", device=STICK_ID, input={"type": "button", "id": 1}
    )["bindings"]
    assert len(rows) == 1, rows
    need(program, "profile.save")
    try:
        yield Rig(path, str(rows[0]["id"]))
    finally:
        need(program, "run.stop")


# -- small helpers ------------------------------------------------------------


def editor_title(ui: Ui) -> str:
    deadline = time.monotonic() + WAIT_S
    while True:
        found = [t for t in ui.shown_titles() if EDITOR in t]
        if found:
            return found[0]
        assert time.monotonic() < deadline, f"no shown window titled '{EDITOR}'"
        time.sleep(POLL_S)


def open_editor(ui: Ui) -> str:
    """The editor, opened on the stick's Button 1 as `window.open` does, then Show
    Everything (opened on one control it shows only that control's path); its
    title."""
    ui.call(
        "window.open",
        id="tools.bindingFlowEditor",
        args={"device": STICK_ID, "control": "button 1", "mode": "Default"},
    )
    title = editor_title(ui)
    ui.act(title, "flowEditor.show.everything")
    return title


def run(ui: Ui, title: str, action: str, **args: Any) -> dict[str, Any]:  # noqa: ANN401
    """One declared id of the editor (`flowEditor.<action>`), its answer."""
    return dict(ui.act(title, "flowEditor." + action, **args))


def ran(ui: Ui, title: str, action: str, **args: Any) -> dict[str, Any]:  # noqa: ANN401
    answer = run(ui, title, action, **args)
    assert answer.get("ran") is True, (action, args, answer)
    return answer


def set_defaults(ui: Ui, title: str) -> None:
    for action in ("grid.show", "snap.grid", "snap.entities", "guides.show"):
        ran(ui, title, action, on=True)
    ran(ui, title, "grid.size", size="8")


def menu_rows(program: Program, title: str, menu: str) -> list[dict[str, Any]]:
    """The rows of one QML menu of the editor, by its objectName."""
    menus = need(program, "menu.read", window=title, menu=menu)["menus"]
    assert menus, f"no menu {menu} in {title}"
    return list(menus[0]["items"])


def row(rows: list[dict[str, Any]], text: str) -> dict[str, Any]:
    found = [r for r in rows if r.get("text") == text]
    assert found, f"no row '{text}' among {[r.get('text') for r in rows]}"
    return found[0]


def prefs(program: Program, title: str) -> dict[str, Any]:
    """The five settings as the menus show them."""
    view = menu_rows(program, title, "flowMenuView")
    grid = menu_rows(program, title, "flowMenuGrid")
    size = menu_rows(program, title, "flowMenuGridSize")
    return {
        "show_grid": bool(row(grid, "Show Grid")["checked"]),
        "size": [r["text"] for r in size if r.get("checked")],
        "snap_grid": bool(row(view, "Snap to Grid")["checked"]),
        "snap_entities": bool(row(view, "Snap to Entities")["checked"]),
        "show_guides": bool(row(view, "Show Guides")["checked"]),
    }


def wait_prefs(program: Program, title: str, want: dict[str, Any]) -> None:
    deadline = time.monotonic() + WAIT_S
    while True:
        got = prefs(program, title)
        if got == want:
            return
        assert time.monotonic() < deadline, f"the menus read {got}, not {want}"
        time.sleep(POLL_S)


def undo_text(program: Program, title: str) -> str:
    """The Edit menu's Undo row ("Undo Add Guide"; "Undo" with no step)."""
    return str(menu_rows(program, title, "flowMenuEdit")[0]["text"])


def wait_undo(program: Program, title: str, want: str) -> None:
    deadline = time.monotonic() + WAIT_S
    while True:
        got = undo_text(program, title)
        if got == want:
            return
        assert time.monotonic() < deadline, f"Edit > Undo reads {got!r}, not {want!r}"
        time.sleep(POLL_S)


def xml(program: Program) -> str:
    return str(need(program, "profile.get", part="xml")["xml"])


def guides(program: Program) -> dict[str, list[int]]:
    """The profile's ruler guides as saved in its layout, each axis in order."""
    found: dict[str, list[int]] = {"x": [], "y": []}
    for axis, at in GUIDE.findall(xml(program)):
        found[axis].append(int(at))
    return found


# NOT YET BUILT (box/flowread): `window.read` on the Binding Flow Editor answers a
# `flowEditor` key with the editor's chart JSON (the user's answer, question 35 a).
def chart(ui: Ui, title: str) -> dict[str, Any]:
    data = ui.call("window.read", window=title)["flowEditor"]
    return dict(json.loads(data) if isinstance(data, str) else data)


def chart_guides(ui: Ui, title: str) -> dict[str, list[int]]:
    got = chart(ui, title)["guides"]
    return {"x": [int(v) for v in got["xs"]], "y": [int(v) for v in got["ys"]]}


def box_place(ui: Ui, title: str, box: str) -> dict[str, int] | None:
    for b in chart(ui, title)["boxes"]:
        if b["id"] == box:
            return dict(b["place"]) if b.get("place") else None
    raise AssertionError(f"no box {box} in the chart")


def unsaved(program: Program) -> bool:
    return bool(need(program, "profile.state")["unsaved"])


def without_places(data: bytes) -> bytes:
    """The profile text with every `<place>` removed, at any depth, in a compact form
    with no layout white space: the program's own rule for comparing profiles
    with places left out (core `flow::places::strip_places` /
    `strip_places_text`; History, diff and Compare skip places, 16 S97, S98), and the
    profile's `<views>` section, which the rule leaves out too: the editor's views are
    written at the next Save and are no part of the profile (16 S391, D-16-VIEWS; the
    row way in this test opens a control view, so the file then holds one). The
    world plane writes each item's first layout place at the next save ("laid out
    once, it stays there", 16 S99), which is not a grid setting."""
    root = ElementTree.fromstring(data)

    def strip(element: ElementTree.Element) -> None:
        for child in list(element):
            if child.tag == "place" or (element is root and child.tag == "views"):
                element.remove(child)
            else:
                strip(child)
        for node in element.iter():
            if node.text is not None and not node.text.strip():
                node.text = None
            if node.tail is not None and not node.tail.strip():
                node.tail = None

    strip(root)
    return ElementTree.tostring(root)


def history_count(program: Program) -> int:
    return len(need(program, "history.list", limit=500)["entries"])


def nearest(value: int, size: int) -> int:
    """`value` rounded to the nearest line of the grid, as JS Math.round does
    (a half goes up): flow_snap.js `snapWorld`."""
    return (2 * value + size) // (2 * size) * size


# -- the tests ----------------------------------------------------------------


def test_the_defaults_are_all_on_with_size_8(
    ui: Ui, program: Program, rig: Rig
) -> None:
    """16 S59: on a program that has never kept the settings, Show Grid, Snap to
    Grid, Snap to Entities and Show Guides are checked and Size 8 is the one
    picked of the twelve sizes; Show Grid and Size are in a Grid submenu, Snap to
    Grid and Snap to Entities are View rows of their own. Fails on a build
    without the feature: no `flowMenuGrid` menu and no such View rows to read."""
    title = open_editor(ui)
    wait_prefs(
        program,
        title,
        {
            "show_grid": True,
            "size": ["8"],
            "snap_grid": True,
            "snap_entities": True,
            "show_guides": True,
        },
    )
    view = [r.get("text") for r in menu_rows(program, title, "flowMenuView")]
    assert "Grid" in view and "Snap to Grid" in view and "Snap to Entities" in view
    assert "Show Grid" not in view, "Show Grid belongs in the Grid submenu"
    sizes = [r["text"] for r in menu_rows(program, title, "flowMenuGridSize")]
    assert sizes == SIZES, sizes


def test_the_grid_ids_are_declared_with_their_arguments(ui: Ui, rig: Rig) -> None:
    """13 S169, S171: the ten ids are in the editor's action list with their
    arguments; `grid.size`'s choices are the twelve sizes; `grid.snap`'s `on` and
    `size` are required and have no menu row; `guides.clear` is declared with
    no argument. Fails on a build without the feature: none is declared."""
    title = open_editor(ui)
    declared = {a["id"]: a for a in ui.actions(title)}
    for name, wanted in GRID_IDS.items():
        action = declared.get(f"flowEditor.{name}")
        assert action is not None, f"flowEditor.{name} is not declared"
        got = [a["name"] for a in action.get("args", [])]
        assert got == wanted, (name, got)
    size = {a["name"]: a for a in declared["flowEditor.grid.size"]["args"]}["size"]
    assert [str(c) for c in size["choices"]] == SIZES, size
    for a in declared["flowEditor.grid.snap"]["args"]:
        assert a.get("required") is True, a
    answer = run(ui, title, "grid.snap", on=True, size=8)
    assert answer.get("ran") is True, answer


def test_each_row_sets_and_flips_and_size_is_a_pick(
    ui: Ui, program: Program, rig: Rig
) -> None:
    """16 S59, 13 S169: `on` sets a row, a row run with `on` left out flips it,
    and `grid.size {size}` moves the one tick of the Size list. Fails on a build
    without the feature: none of the ids exists."""
    title = open_editor(ui)
    start = {
        "show_grid": True,
        "size": ["8"],
        "snap_grid": True,
        "snap_entities": True,
        "show_guides": True,
    }
    rows = {
        "grid.show": "show_grid",
        "snap.grid": "snap_grid",
        "snap.entities": "snap_entities",
        "guides.show": "show_guides",
    }
    for action, key in rows.items():
        ran(ui, title, action, on=False)
        wait_prefs(program, title, {**start, key: False})
        ran(ui, title, action)  # left out: it flips
        wait_prefs(program, title, start)
    ran(ui, title, "grid.size", size="24")
    wait_prefs(program, title, {**start, "size": ["24"]})
    ran(ui, title, "grid.size", size="400")
    wait_prefs(program, title, {**start, "size": ["400"]})


def test_the_settings_are_program_wide_and_leave_the_profile_unchanged(
    ui: Ui, program: Program, rig: Rig, tmp_path: Path
) -> None:
    """16 S59 ("the same for every profile, kept with the editor's view"), 13
    S169 ("none changes the profile"): setting all five rows does not mark the
    profile changed and does not touch its text, and its saved file is the same
    once places are left out (the next save writes the first layout places, 16
    S99); another profile opened in a closed and reopened editor shows the same
    settings. Fails on a build without the feature: no row to set."""
    title = open_editor(ui)
    before = xml(program)
    file_before = rig.path.read_bytes()
    entries = history_count(program)
    ran(ui, title, "grid.show", on=False)
    ran(ui, title, "snap.grid", on=False)
    ran(ui, title, "snap.entities", on=False)
    ran(ui, title, "guides.show", on=False)
    ran(ui, title, "grid.size", size="24")
    want = {
        "show_grid": False,
        "size": ["24"],
        "snap_grid": False,
        "snap_entities": False,
        "show_guides": False,
    }
    wait_prefs(program, title, want)
    assert unsaved(program) is False, "a grid setting marked the profile changed"
    assert xml(program) == before, "a grid setting changed the profile's text"
    need(program, "profile.save")
    # Places left out: the save writes the world plane's first layout places (16 S99),
    # here the binding's `<place x="24" y="40"/>` (the PC's red at byte 387, pf9/t9g).
    saved = rig.path.read_bytes()
    assert without_places(saved) == without_places(file_before), (
        "saving wrote a grid setting"
    )
    assert not re.search(rb"grid|snap", saved, re.IGNORECASE), "a grid word in the file"
    assert history_count(program) == entries

    # Another profile, the editor closed and opened again: the same settings.
    other = tmp_path / "Other Grid.xml"
    other.write_text(BASE, encoding="utf-8")
    ui.close(title)
    need(program, "profile.load", path=str(other))
    title = open_editor(ui)
    wait_prefs(program, title, want)


def test_a_dragged_box_ends_on_the_nearest_grid_line(
    ui: Ui, program: Program, rig: Rig
) -> None:
    """16 S340, S59: with Snap to Grid on (and Snap to Entities off, so only the
    grid pulls) a box dragged by the mouse ends with its top left on the NEAREST
    line of the grid: the drag is chosen to end 5 past a line of 8 in x (the
    line above is nearer) and 2 past one in y (the line below is nearer), then
    9 and 6 past a line of 16 with Size 16; with Snap to Grid off it ends where
    it was let go. Fails on a build without the feature: the box ends where the
    pointer let go (no `snap.grid` id; and a rounding that floors or ceils fails
    one of the two axes)."""
    title = open_editor(ui)
    wtools.resize(ui, title, 1280, 860)
    ran(ui, title, "zoom", percent=100)
    ran(ui, title, "snap.entities", on=False)
    ran(ui, title, "snap.grid", on=True)
    ran(ui, title, "grid.size", size="8")
    box = rig.box(program)
    ran(ui, title, "box.move", box=box["id"], x=203, y=107)
    placed = box_place(ui, title, str(box["id"]))
    assert placed is not None, "box.move left the box unplaced"

    def drag_by(dx: int, dy: int) -> dict[str, int]:
        item = wtools.wait(
            ui,
            title,
            lambda found: any(i.get("name") == f"flowBox:{box['id']}" for i in found),
            "the box",
        )
        items = wtools.read(ui, title)
        item = wtools.first(item, f"flowBox:{box['id']}")
        view = wtools.first(items, "flowCanvasView")
        shown = min(item["x"] + item["width"], view["x"] + view["width"])
        # Grab the box by its title, not its middle: the middle is its value line, and a
        # press on a value opens it in place (16 S83), which then covers the next press
        # (the PC's red on pf9/t9g, "Editing: Map to vJoy · Output": the third drag
        # never reached the box).
        heads = [
            i
            for i in items
            if i.get("name") == "flowBoxTitle"
            and item["x"] <= i["x"] < item["x"] + item["width"]
            and item["y"] <= i["y"] < item["y"] + item["height"]
        ]
        assert heads, "the box's title"
        grab = [(item["x"] + shown) // 2, heads[0]["y"] + heads[0]["height"] // 2]
        end = [grab[0] + dx, grab[1] + dy]
        assert view["x"] < end[0] < view["x"] + view["width"] - 20, (end, view)
        assert view["y"] < end[1] < view["y"] + view["height"] - 20, (end, view)
        wtools.drag(ui, title, grab, end)
        got = box_place(ui, title, str(box["id"]))
        assert got is not None
        now = [
            i.get("text")
            for i in wtools.read(ui, title)
            if i.get("name") == "flowStatusNow"
        ]
        assert now, "no flowStatusNow in the read, so a value left open can't be seen"
        assert not any(str(t).startswith("Editing:") for t in now), (
            "a value opened",
            now,
        )
        return {"x": int(got["x"]), "y": int(got["y"])}

    def delta(at: int, past: int, size: int) -> int:
        """A drag of one to two sizes that ends `past` beyond a grid line."""
        return size + (past - at) % size

    px, py = int(placed["x"]), int(placed["y"])
    dx, dy = delta(px, 5, 8), delta(py, 2, 8)
    raw = {"x": px + dx, "y": py + dy}
    assert raw["x"] % 8 == 5 and raw["y"] % 8 == 2
    got = drag_by(dx, dy)
    assert got == {"x": nearest(raw["x"], 8), "y": nearest(raw["y"], 8)}, (got, raw)
    assert got["x"] == raw["x"] + 3 and got["y"] == raw["y"] - 2, "not the nearest"

    ran(ui, title, "grid.size", size="16")
    px, py = got["x"], got["y"]
    dx, dy = delta(px, 9, 16), delta(py, 6, 16)
    raw = {"x": px + dx, "y": py + dy}
    got = drag_by(dx, dy)
    assert got == {"x": nearest(raw["x"], 16), "y": nearest(raw["y"], 16)}, (got, raw)
    assert got["x"] % 16 == 0 and got["y"] % 16 == 0

    ran(ui, title, "snap.grid", on=False)
    px, py = got["x"], got["y"]
    got = drag_by(21, 13)
    assert got == {"x": px + 21, "y": py + 13}, (
        "with Snap to Grid off it moved on a grid"
    )


def test_add_move_and_delete_guide_are_named_undo_steps(
    ui: Ui, program: Program, rig: Rig
) -> None:
    """16 S339: `guide.add` (x 400, y 160), `guide.move` (x index 0 to 480) and
    `guide.remove` (y index 0) each make one Undo step named "Add Guide", "Move
    Guide", "Delete Guide" (the Edit menu's Undo row); the guides are saved in
    the profile's layout in the order made; a guide marks the profile changed
    but is no History entry and no `profile.diff` difference; each Undo puts the
    step back. Fails on a build without the feature: no `guide.*` id, no
    `<place guide>` in the file."""
    title = open_editor(ui)
    wait_undo(program, title, "Undo")
    assert guides(program) == {"x": [], "y": []}
    saved = tmp_copy(rig)
    entries = history_count(program)

    ran(ui, title, "guide.add", axis="x", at=400)
    wait_undo(program, title, "Undo Add Guide")
    ran(ui, title, "guide.add", axis="y", at=160)
    assert guides(program) == {"x": [400], "y": [160]}
    ran(ui, title, "guide.move", axis="x", index=0, at=480)
    wait_undo(program, title, "Undo Move Guide")
    assert guides(program) == {"x": [480], "y": [160]}
    ran(ui, title, "guide.remove", axis="y", index=0)
    wait_undo(program, title, "Undo Delete Guide")
    assert guides(program) == {"x": [480], "y": []}
    assert chart_guides(ui, title) == guides(program), "the chart and the file differ"
    assert unsaved(program) is True, "a guide change is a change of the layout"

    need(program, "profile.save")
    assert history_count(program) == entries, "a guide change wrote History"
    diff = need(program, "profile.diff", a=str(saved), b="open")
    assert diff["differences"] == [], diff

    ran(ui, title, "undo")
    assert guides(program) == {"x": [480], "y": [160]}
    wait_undo(program, title, "Undo Move Guide")
    ran(ui, title, "undo")
    assert guides(program) == {"x": [400], "y": [160]}
    wait_undo(program, title, "Undo Add Guide")


def test_show_guides_hides_and_clear_guides_is_one_undo_step(
    ui: Ui, program: Program, rig: Rig
) -> None:
    """16 S339: with no guide Clear Guides is greyed with "There are no guides."
    and refuses; Show Guides off hides the guides but keeps them in the profile;
    Clear Guides removes all three guides as ONE step named "Clear Guides" and
    one Undo puts all three back. Fails on a build without the feature: no
    `guides.show`, `guides.clear` or `guide.add` id."""
    title = open_editor(ui)
    clear = {a["id"]: a for a in ui.actions(title)}["flowEditor.guides.clear"]
    assert clear.get("enabled") is False and clear.get("reason") == NO_GUIDES, clear
    refused = run(ui, title, "guides.clear")
    assert refused.get("ran") is False and refused.get("reason") == NO_GUIDES, refused
    wait_undo(program, title, "Undo")

    ran(ui, title, "guide.add", axis="x", at=120)
    ran(ui, title, "guide.add", axis="x", at=320)
    ran(ui, title, "guide.add", axis="y", at=200)
    clear = {a["id"]: a for a in ui.actions(title)}["flowEditor.guides.clear"]
    assert clear.get("enabled") is True, clear

    ran(ui, title, "guides.show", on=False)
    wait_prefs(program, title, {**prefs(program, title), "show_guides": False})
    assert guides(program) == {"x": [120, 320], "y": [200]}, "hiding removed guides"
    ran(ui, title, "guides.show", on=True)

    ran(ui, title, "guides.clear")
    wait_undo(program, title, "Undo Clear Guides")
    assert guides(program) == {"x": [], "y": []}
    ran(ui, title, "undo")
    assert guides(program) == {"x": [120, 320], "y": [200]}, (
        "one Undo is the whole step"
    )
    wait_undo(program, title, "Undo Add Guide")


def tmp_copy(rig: Rig) -> Path:
    """A copy of the saved file as it is now, for `profile.diff`."""
    copy = rig.path.with_name("Grid before.xml")
    copy.write_bytes(rig.path.read_bytes())
    return copy
