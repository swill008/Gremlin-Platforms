# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""The central gate box, end to end (GATES-E2E; Spec: 16 S70-S73, S75, S102,
S107, S109).

The program in test mode on a test copy, driven only through the control API:
the Binding Flow Editor is opened with `window.open {id: tools.bindingFlowEditor,
args}` and read with `window.read` (the QML objectNames of contract 3.4:
`flowCentralGate:<mode>:<kind>:<device>`, `flowCentralTitle`, `flowCentralState`,
`flowCentralCount`, `flowCentralNumber:<start>:<kind>:left|right`,
`flowCentralPoint:<start>:<kind>:left|right`, `flowCentralWords:<start>:<kind>`,
and `flowGate:<start>/<gate>` for a gate of one path). Nothing here imports the
program's code.

The profile (built here with `bindings.add`): in Default, seven bindings of the
Test Stick (Buttons 1-7; Button 7 ends only at an Xbox pad) and one of a second
test device (its Button 1); a mode Combat with no parent and no bindings, so
while Combat is current no Default binding runs (16 S73: nothing is inherited).
Drawn order: the stick's paths 1-7, then the second device's path 8. A central
box is drawn only for a gate the person made one of (16 S70; the user,
2026-12-24: "make a central box only when I choose it"), so the file joins
Default's Mode gate and the stick's Claim gate (`<flow-layout>`, placed by the
rules); `test_split_into_gates_and_make_a_central_box_again` drives the choice.

Reads are of the window's named items in tree order (`window.read` with
details): a gate's own items follow its `flowCentralGate:` item up to the next
gate's. Texts that change with the Run (the live words, the state line) are
waited for, bounded (`WAIT_S`).

Every test fails on a build from before the central box (Stage 2 group
GATES, T2): no `flowCentralGate` object exists there, the Mode, Claim and
Pause gates are drawn once per path as `flowGate:<start>/<gate>`.
"""

from __future__ import annotations

import json
import shutil
import time
import xml.etree.ElementTree as ElementTree
from collections.abc import Iterator
from pathlib import Path
from typing import Any

import pytest
from parity_ui.harness import POLL_S, WAIT_S, Item, Ui, exit_program, need, texts

from .harness import STICK_ID, AnotherCopyOpen, Program

EDITOR = "Binding Flow Editor"
MODULE_SETUP = "Module Setup"
SECOND_NAME = "Second Gate Stick"
GATE_PREFIX = "flowCentralGate:"
MODE_GATE = "flowCentralGate:0:mode:"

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
    <flow-layout>
        <central-box id="j-mode" mode="Default" gate="mode"/>
        <central-box id="j-claim" mode="Default" gate="claim" device="STICK"/>
    </flow-layout>
</profile>
""".replace("STICK", STICK_ID)

STICK_BUTTONS = [1, 2, 3, 4, 5, 6, 7]  # Button 7 ends at an Xbox pad only


# -- fixtures -----------------------------------------------------------------


@pytest.fixture(scope="module")
def program(tmp_path_factory: pytest.TempPathFactory) -> Iterator[Program]:
    started = Program(tmp_path_factory.mktemp("central-gates-home"))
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
    """The loaded profile: the starts of the paths, in drawn order, and the
    second device's id."""

    def __init__(self, path: Path, starts: list[str], second: str) -> None:
        self.path = path
        self.starts = starts  # paths 1-8 in drawn order
        self.second = second

    def stick(self, n: int) -> str:
        """The start of the stick's Button n (n = its path number 1-7)."""
        return self.starts[n - 1]

    @property
    def other(self) -> str:
        """The start of the second device's path (path 8)."""
        return self.starts[7]


@pytest.fixture
def rig(program: Program, tmp_path: Path) -> Iterator[Rig]:
    path = tmp_path / "Central Gates.xml"
    path.write_text(BASE, encoding="utf-8")
    need(program, "run.stop")
    if need(program, "state").get("unsaved"):
        need(program, "profile.save")
    need(program, "profile.load", path=str(path))
    plugged = need(
        program, "test.plug", name=SECOND_NAME, axes=1, buttons=4, hats=0, settle=True
    )
    second = str(plugged["device"])
    starts: list[str] = []
    for n in STICK_BUTTONS:
        starts.append(_add(program, STICK_ID, n, _action(n)))
    starts.append(_add(program, second, 1, _action(8)))
    # Combat: a top mode (no parent), no bindings (16 S73).
    need(program, "modes.add", name="Combat")
    need(program, "modes.switch", mode="Default", wait=True)
    need(program, "profile.save")
    try:
        yield Rig(path, starts, second)
    finally:
        try:
            need(program, "run.stop")
            need(program, "modes.switch", mode="Default", wait=True)
        finally:
            need(program, "test.unplug", device=second)


def _action(n: int) -> dict[str, Any]:
    if n == 7:
        return {"type": "map-to-xbox"}
    return {
        "type": "map-to-vjoy",
        "settings": {"vjoy-device-id": 1, "vjoy-input-id": n},
    }


def _add(program: Program, device: str, number: int, action: dict[str, Any]) -> str:
    made = need(
        program,
        "bindings.add",
        device=device,
        input={"type": "button", "id": number},
        mode="Default",
        action=action,
    )
    rows = need(
        program, "bindings.list", device=device, input={"type": "button", "id": number}
    )["bindings"]
    assert len(rows) == 1, (made, rows)
    return str(rows[0]["id"])


# -- small helpers ------------------------------------------------------------


def open_editor(ui: Ui) -> str:
    """The editor, opened on the stick's Button 1 as `window.open` does, then Show
    Everything; its title. Opened on one control the editor shows only that
    control's one path (16 S63), and a central box is drawn only while two or more
    of its paths are drawn (16 S70), so every test here needs the whole lane.
    The window is made 1600 x 1000 first: a press finds its control, and when the
    found paths don't fit the view the zoom goes down to fit them (16 S105,
    D-16-WORLD-CANVAS); in the program's first size (778 x 744 here, the side
    panels docked) Button 3's path took it to 55%, where a central box shows only
    its title (16 S102). The program's zoom is left alone."""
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
    size = ui.call("window.resize", window=title, width=1600, height=1000)
    assert (size["width"], size["height"]) == (1600, 1000), size
    ui.act(title, "flowEditor.show.everything")
    return title


def read(ui: Ui, title: str) -> list[Item]:
    """Every named item of the window, in tree order (`window.read` with
    details): a gate's own box (`flowCentralGate:...`, `flowGate:<start>/<gate>`)
    is an item without text, which the plain read leaves out."""
    return list(ui.call("window.read", window=title, details=True)["items"])


def gate_items(items: list[Item], gate: str) -> list[Item] | None:
    """The items of one central gate: its own, up to the next gate's. None
    when the gate is not drawn."""
    names = [str(i.get("name", "")) for i in items]
    if gate not in names:
        return None
    first = names.index(gate)
    last = len(items)
    for k in range(first + 1, len(items)):
        if names[k].startswith(GATE_PREFIX):
            last = k
            break
    return items[first:last]


def text_of(items: list[Item] | None, name: str) -> str | None:
    """The shown text of the item with this objectName, None if absent."""
    if items is None:
        return None
    for i in items:
        if i.get("name") == name:
            return str(i.get("text", ""))
    return None


def names_of(items: list[Item] | None) -> list[str]:
    return [str(i.get("name", "")) for i in items or []]


def wait_for_text(
    ui: Ui, title: str, gate: str, name: str, expected: str, *, drop: bool = False
) -> None:
    """Waits (bounded) until the gate's item `name` reads `expected`; `drop`
    means: until the text is empty or the item is gone."""
    deadline = time.monotonic() + WAIT_S
    shown: str | None = None
    while True:
        shown = text_of(gate_items(read(ui, title), gate), name)
        if (shown or "") == "" if drop else shown == expected:
            return
        assert time.monotonic() < deadline, (
            f"{name} in {gate} reads {shown!r}, not {expected!r}"
        )
        time.sleep(POLL_S)


def press(program: Program, rig: Rig, number: int) -> None:
    for value in (True, False):
        need(
            program,
            "input.simulate",
            device=STICK_ID,
            kind="button",
            id=number,
            value=value,
        )


def without_places(data: bytes) -> bytes:
    """The profile text with every `<place>` removed, at any depth, in a compact form
    with no layout white space: the program's own rule for comparing profiles
    with places left out (core `flow::places::strip_places` /
    `strip_places_text`; History, diff and Compare skip places, 16 S97, S98), and the
    profile's `<views>` section, which the rule leaves out too: the editor's views are
    written at the next Save and are no part of the profile (16 S391, D-16-VIEWS; the
    row way in this test opens a control view, so the file then holds one)."""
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


def central_boxes(data: bytes) -> list[dict[str, str]]:
    """The file's `<flow-layout>` `<central-box>` entries, as their attributes."""
    root = ElementTree.fromstring(data)
    return [dict(box.attrib) for box in root.iter("central-box")]


def history_count(program: Program) -> int:
    return len(need(program, "history.list", limit=500)["entries"])


# -- the tests ----------------------------------------------------------------


def test_the_mode_gate_and_one_claim_gate_are_drawn_once(ui: Ui, rig: Rig) -> None:
    """16 S70, S71, S75: the Mode gate is one box (title, state, count and
    numbers 1-8 down both sides); the stick's Claim gate is one box with points
    1-6 and no point for Button 7 (its output is an Xbox pad); the second
    device's path has its own gate of one path. Fails on the old build: no
    `flowCentralGate` object exists, each path draws its own `flowGate`."""
    title = open_editor(ui)
    items = read(ui, title)
    mode = gate_items(items, MODE_GATE)
    assert mode is not None, f"no {MODE_GATE} among {names_of(items)[:40]}"
    assert text_of(mode, "flowCentralTitle") == "Mode: Default"
    assert text_of(mode, "flowCentralState") == "active"
    assert text_of(mode, "flowCentralCount") == "8 paths"
    for n, start in enumerate(rig.starts, start=1):
        for side in ("left", "right"):
            assert text_of(mode, f"flowCentralNumber:{start}:mode:{side}") == str(n), (
                n,
                side,
            )

    claim = gate_items(items, f"flowCentralGate:0:claim:{STICK_ID}")
    assert claim is not None, "no Claim gate for the stick"
    claim_names = names_of(claim)
    for n in range(1, 7):
        assert f"flowCentralPoint:{rig.stick(n)}:claim:left" in claim_names, n
    assert f"flowCentralPoint:{rig.stick(7)}:claim:left" not in claim_names
    # One box for six paths: no per-path Claim gate of those paths.
    all_names = names_of(items)
    for n in range(1, 7):
        assert f"flowGate:{rig.stick(n)}/claim" not in all_names, n
    # The second device's path is its own gate of one path.
    assert f"flowGate:{rig.other}/claim" in all_names, all_names


def test_a_press_in_this_mode_shows_no_reason(
    ui: Ui, program: Program, rig: Rig
) -> None:
    """16 S107, S109: a path that runs has no words. Fails on the old build: no
    `flowCentralWords` object (nothing to read) and no central Mode gate."""
    title = open_editor(ui)
    assert gate_items(read(ui, title), MODE_GATE) is not None
    need(program, "run.start")
    press(program, rig, 3)
    time.sleep(POLL_S)
    mode = gate_items(read(ui, title), MODE_GATE)
    assert mode is not None
    assert (text_of(mode, f"flowCentralWords:{rig.stick(3)}:mode") or "") == ""
    assert all("not run" not in t for t in texts(mode)), texts(mode)


def test_another_mode_makes_the_paths_not_run_and_says_why(
    ui: Ui, program: Program, rig: Rig
) -> None:
    """16 S73, S107: with Combat current (a mode with no parent: nothing is
    inherited) the Mode gate reads "not active", still "8 paths", and a press
    of Button 3 puts "3 · not run: another mode" at its path. Fails on the old
    build: no central Mode gate to read state, count or words from."""
    title = open_editor(ui)
    need(program, "run.start")
    need(program, "modes.switch", mode="Combat", wait=True)
    wait_for_text(ui, title, MODE_GATE, "flowCentralState", "not active")
    assert (
        text_of(gate_items(read(ui, title), MODE_GATE), "flowCentralCount") == "8 paths"
    )
    press(program, rig, 3)
    wait_for_text(
        ui,
        title,
        MODE_GATE,
        f"flowCentralWords:{rig.stick(3)}:mode",
        "3 · not run: another mode",
    )


def test_pause_draws_one_pause_gate_after_the_claim_gate(
    ui: Ui, program: Program, rig: Rig
) -> None:
    """16 S75, S107, S109: while the Run is paused the stick's Claim box gets a
    Pause box right after it for the same paths (state "paused", points 1-6; the
    user, 2026-12-24: "yes, add the Pause central box after the Claim box"); the
    Xbox path (in no Claim box) and the second device's path have their own
    `flowGate:<start>/pause`, a press of Button 3 says "3 · not run: paused",
    and Resume takes the gates away, each at once, with no press (the lead: the
    chart shows Pause and Resume during a Run at once; `LiveNews::RunChanged`).
    Before the Pause no Pause gate is drawn. Fails on the old build: no
    `flowCentralGate:0:pause:` object."""
    title = open_editor(ui)
    need(program, "run.start")
    need(program, "modes.switch", mode="Default", wait=True)
    pause = f"flowCentralGate:0:pause:{STICK_ID}"
    before = names_of(read(ui, title))
    assert pause not in before, "a Pause gate before the Pause"
    assert not [n for n in before if n.startswith("flowGate:") and n.endswith("/pause")], before
    need(program, "run.pause")
    deadline = time.monotonic() + WAIT_S
    while gate_items(read(ui, title), pause) is None:
        gates = ("flowCentralGate", "flowGate:")
        shown = [n for n in names_of(read(ui, title)) if n.startswith(gates)]
        assert time.monotonic() < deadline, f"no Pause gate while paused: {shown}"
        time.sleep(POLL_S)
    items = read(ui, title)
    names = names_of(items)
    assert names.index(pause) > names.index(f"flowCentralGate:0:claim:{STICK_ID}")
    gate = gate_items(items, pause)
    assert text_of(gate, "flowCentralState") == "paused"
    for n in range(1, 7):
        assert f"flowCentralPoint:{rig.stick(n)}:pause:left" in names_of(gate), n
    assert f"flowCentralPoint:{rig.stick(7)}:pause:left" not in names_of(gate)
    assert f"flowGate:{rig.stick(7)}/pause" in names
    assert f"flowGate:{rig.other}/pause" in names

    press(program, rig, 3)
    wait_for_text(
        ui,
        title,
        pause,
        f"flowCentralWords:{rig.stick(3)}:pause",
        "3 · not run: paused",
    )

    need(program, "run.resume")
    deadline = time.monotonic() + WAIT_S
    while True:
        names = names_of(read(ui, title))
        own = [f"flowGate:{rig.other}/pause", f"flowGate:{rig.stick(7)}/pause"]
        if pause not in names and not any(n in names for n in own):
            break
        assert time.monotonic() < deadline, "the Pause gate stays after Resume"
        time.sleep(POLL_S)


def test_double_click_gesture_opens_the_sticks_module_setup(ui: Ui, rig: Rig) -> None:
    """16 S72: `flowEditor.gate.open` with the stick's Claim gate's first path
    opens the stick's Module Setup (the double-click that runs it is the QML
    test's). Fails on the old build: the id exists, but the one Claim gate of
    six paths is not drawn, so there is no gate to open it from; the QML test
    covers the gesture, this the open."""
    title = open_editor(ui)
    assert gate_items(read(ui, title), f"flowCentralGate:0:claim:{STICK_ID}") is not None
    answer = ui.act(title, "flowEditor.gate.open", start=rig.stick(1), gate="claim")
    assert isinstance(answer, dict) and answer.get("ran") is True, answer
    deadline = time.monotonic() + WAIT_S
    while not [t for t in ui.shown_titles() if MODULE_SETUP in t]:
        assert time.monotonic() < deadline, "no Module Setup window opened"
        time.sleep(POLL_S)


def test_split_into_gates_and_make_a_central_box_again(
    ui: Ui, program: Program, rig: Rig
) -> None:
    """16 S70, S72 (the user, 2026-12-24): `flowEditor.central.split` on the Mode
    box puts each path's own Mode gate back and saves the choice;
    `flowEditor.gate.joinCentral` on a path's Mode gate makes the box again,
    for all eight paths. Fails on the old build: neither id exists."""
    title = open_editor(ui)
    assert gate_items(read(ui, title), MODE_GATE) is not None
    ui.act(title, "flowEditor.central.split", central="j-mode")
    deadline = time.monotonic() + WAIT_S
    while gate_items(read(ui, title), MODE_GATE) is not None:
        assert time.monotonic() < deadline, "the Mode box stays after Split into Gates"
        time.sleep(POLL_S)
    names = names_of(read(ui, title))
    for start in rig.starts:
        assert f"flowGate:{start}/mode" in names, start
    need(program, "profile.save")
    assert 'id="j-mode"' not in rig.path.read_text(encoding="utf-8")

    ui.act(title, "flowEditor.gate.joinCentral", start=rig.stick(2), gate="mode")
    deadline = time.monotonic() + WAIT_S
    while gate_items(read(ui, title), MODE_GATE) is None:
        assert time.monotonic() < deadline, "no Mode box after Make a Central Box"
        time.sleep(POLL_S)
    gate = gate_items(read(ui, title), MODE_GATE)
    for start in rig.starts:
        assert f"flowCentralPoint:{start}:mode:left" in names_of(gate), start
    need(program, "profile.save")
    assert 'gate="mode"' in rig.path.read_text(encoding="utf-8")


def test_nothing_of_the_box_is_saved_diffed_or_put_in_history(
    ui: Ui, program: Program, rig: Rig, tmp_path: Path
) -> None:
    """16 S72, S97, S102: opening the editor, running, pausing and switching
    modes draws and lights the box but writes none of it: the file saved after
    equals the one saved before the editor opened once places are left out (the
    world plane saves each item's first layout place at the next save, "laid
    out once, it stays there"; History, diff and Compare skip places, 16 S97,
    S98), its `<central-box>` entries are the ones it had (none written, none
    moved), `profile.diff` against it is empty and History gets no entry. Fails
    on the old build: the first assertion of the box itself (the central Mode
    gate) is absent, so the run proves nothing there."""
    before_file = tmp_path / "before.xml"
    shutil.copyfile(rig.path, before_file)
    before = rig.path.read_bytes()
    entries = history_count(program)

    title = open_editor(ui)
    assert gate_items(read(ui, title), MODE_GATE) is not None, "the box is not drawn"
    need(program, "run.start")
    need(program, "modes.switch", mode="Combat", wait=True)
    press(program, rig, 3)
    need(program, "modes.switch", mode="Default", wait=True)
    need(program, "run.pause")
    press(program, rig, 3)
    need(program, "run.resume")
    need(program, "run.stop")
    assert gate_items(read(ui, title), MODE_GATE) is not None

    need(program, "profile.save")
    after = rig.path.read_bytes()
    assert without_places(after) == without_places(before), (
        "saving wrote something the box drew"
    )
    assert central_boxes(after) == central_boxes(before), "a central box was written"
    diff = need(program, "profile.diff", a=str(before_file), b="open")
    assert diff["differences"] == [], diff
    assert history_count(program) == entries, (
        "opening, pausing or switching wrote History"
    )


# -- gate leaders and the chip (GATES: 16 S102, S109, S376) -----------------------------------


def _chart(ui: Ui, title: str) -> dict[str, Any]:
    data = ui.call("window.read", window=title)["flowEditor"]
    return dict(json.loads(data) if isinstance(data, str) else data)


def test_the_gates_fold_into_one_chip_only_while_both_leaders_are_whole(
    ui: Ui, rig: Rig
) -> None:
    """16 S102 (47 a, 39 a): a path's gates fold into the one "Mode · Claim" chip only while both
    are at home, unsized, not joined and both gate leaders whole: after Split into Gates the
    chart says `gates_fold` for every path; a cut Claim leader unfolds that path alone, and
    the rejoin folds it again. Fails on the old build: no `gates_fold` in the chart."""
    title = open_editor(ui)
    for central in _chart(ui, title)["central"]:
        ui.act(title, "flowEditor.central.split", central=str(central["id"]))
    deadline = time.monotonic() + WAIT_S
    while _chart(ui, title)["central"]:
        assert time.monotonic() < deadline, "the central boxes stay after Split into Gates"
        time.sleep(POLL_S)

    def folds() -> dict[str, bool]:
        c = _chart(ui, title)
        entries = c["bindings"] if "bindings" in c else [b for m in c["lanes"] for b in m["bindings"]]
        return {str(b["start"]): bool(b["gates_fold"]) for b in entries}

    # A path with no Claim gate (Button 7 ends only at an Xbox pad, S71) has no "Mode · Claim" chip
    # to fold: only it stays unfolded.
    xbox = rig.stick(7)

    def folded_as_wanted() -> bool:
        return all(v is (s != xbox) for s, v in folds().items())

    assert folded_as_wanted(), folds()
    cut = rig.stick(2)
    answer = ui.act(title, "flowEditor.leader.detach", id=f"{cut}/into-claim", end="input")
    assert answer["ran"] is True, answer
    now = folds()
    assert now[cut] is False and all(v for s, v in now.items() if s not in (cut, xbox)), now
    answer = ui.act(
        title, "flowEditor.leader.reconnect", id=f"{cut}/into-claim", end="input",
        box=f"{cut}/claim",
    )
    assert answer["ran"] is True, answer
    assert folded_as_wanted(), folds()


def test_a_cut_path_reads_not_connected_in_the_central_box(ui: Ui, rig: Rig) -> None:
    """16 S70, S72 (38 a, 43 a): a path whose Mode leader is detached reads "3 · not connected"
    on the Mode box (its row's `cut` says "mode"), and no other row does; the rejoin takes the
    words away. Fails on the old build: a gate's leader can't be detached."""
    title = open_editor(ui)
    cut = rig.stick(3)
    answer = ui.act(title, "flowEditor.leader.detach", id=f"{cut}/into-mode", end="input")
    assert answer["ran"] is True, answer

    def rows() -> dict[str, dict[str, Any]]:
        box = next(g for g in _chart(ui, title)["central"] if g["kind"] == "mode")
        return {str(r["start"]): dict(r) for r in box["rows"]}

    got = rows()
    assert got[cut]["cut"] == "mode" and got[cut]["label"] == "3 · not connected", got[cut]
    assert all(r["cut"] is None for s, r in got.items() if s != cut), got
    answer = ui.act(
        title, "flowEditor.leader.reconnect", id=f"{cut}/into-mode", end="input",
        box=f"{cut}/mode",
    )
    assert answer["ran"] is True, answer
    assert rows()[cut]["cut"] is None
