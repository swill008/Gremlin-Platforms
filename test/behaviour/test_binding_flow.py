# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""Binding Flow, stage 1, end to end (BINDING-FLOW E2E; Spec: 16 S1-S99 and
13 S161-S188, S186).

The program in test mode on a test copy, driven only through the control API
and the declared actions of the spec (13 S119-S124): the Binding Flow Editor
is opened with `window.open {id: tools.bindingFlowEditor, args}`, a Tempo with
two boxes is built with `flowEditor.box.add` and `flowEditor.leader.draw`,
and so on. Nothing here imports the program's code.

Every test fails on a build from before stage 1: none of the ids or call
shapes it uses exist there (`need` turns `unknown_call` into a failure that
names the call; `act` of an id the window doesn't declare is `not_found`, and
`tools.bindingFlowEditor` is not an open id). The docstrings say which.

Names as the wave 2 code has them (synced against the 16 branches):
`action.run` answers `{ran: true, result}`, so a box-making action gives its
new box as `result.box` and `flowEditor.binding.add` the start as
`result.binding`; a refusal is `{ran: false, reason}`; the editor's window
title is "Binding Flow Editor - <profile file>" (16 S54), so it
is found by the part "Binding Flow Editor"; a row of a page is named by the
control's shown name (`input.name` of `bindings.list`), on the Device
Bindings page opened with `window.open {id: page.deviceBindings, args}`;
`flowEditor.box.move` takes the saved place `bindings.get` gives (question
16 a)). Run just runs (question 7 a): nothing here tests a gate on it.
"""

from __future__ import annotations

import shutil
import time
import zipfile
from collections.abc import Iterator
from pathlib import Path
from typing import Any

import mcp_ctl_client as ctl  # pyright: ignore[reportMissingImports]
import pytest
from parity_ui.harness import POLL_S, WAIT_S, Ui, exit_program, idle, need

from .harness import (
    PROFILES,
    STICK_ID,
    AnotherCopyOpen,
    Program,
)

EDITOR = "Binding Flow Editor"
UPDATE_TITLE = "Update your files for the Binding Flow Editor"
RUNNING = "The profile is running."
LOOP_REFUSED = "Not connected: that would make a loop without a Wait box."
OLD_FILE_REFUSED = "This file uses the old layout. Update it to open it."
FIRST_FREE_BUTTON = 20

Answer = dict[str, Any]


def shown_title(ui: Ui, part: str) -> str | None:
    """The title of the shown window that holds `part`, if there is one."""
    found = [t for t in ui.shown_titles() if part in t]
    return found[0] if found else None


def wait_title(ui: Ui, part: str) -> str:
    """The full title of the shown window that holds `part`, waiting (bounded)
    for it: the editor's title carries the program and the profile file."""
    deadline = time.monotonic() + WAIT_S
    while True:
        title = shown_title(ui, part)
        if title is not None:
            return title
        assert time.monotonic() < deadline, f"no shown window titled '{part}'"
        time.sleep(POLL_S)


def editor_title(ui: Ui) -> str:
    return wait_title(ui, EDITOR)


# -- fixtures -----------------------------------------------------------------


@pytest.fixture(scope="module")
def program(tmp_path_factory: pytest.TempPathFactory) -> Iterator[Program]:
    """One program in test mode for this module, over a home with no files in
    the old layout (13 S186: it never shows the update window)."""
    started = Program(tmp_path_factory.mktemp("binding-flow-home"))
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
def profile(program: Program, tmp_path: Path) -> Path:
    """A test profile loaded from a copy; its changes are never saved."""
    path = tmp_path / "Binding Flow.xml"
    shutil.copy(PROFILES / "amore_load_profile.xml", path)
    need(program, "run.stop")
    if need(program, "state").get("unsaved"):
        # The last test's changes (to its own copy in its own folder) are saved so the
        # next profile can open: `profile.load` refuses over unsaved changes.
        need(program, "profile.save")
    need(program, "profile.load", path=str(path))
    return path


@pytest.fixture
def control(program: Program, profile: Path) -> int:
    """The number of a Test Stick button that has no binding in the profile."""
    rows = need(program, "bindings.list", device=STICK_ID)["bindings"]
    used = {int(r["input"]["id"]) for r in rows if r["input"]["type"] == "button"}
    number = FIRST_FREE_BUTTON
    while number in used:
        number += 1
    return number


# -- small helpers over the control API ---------------------------------------


def mode_of(program: Program) -> str:
    return str(need(program, "state")["mode"])


def open_editor(ui: Ui, program: Program, number: int) -> None:
    """The editor, opened on the control as `window.open` does (13 S162)."""
    ui.call(
        "window.open",
        id="tools.bindingFlowEditor",
        args={
            "device": STICK_ID,
            "control": f"button {number}",
            "mode": mode_of(program),
        },
    )
    wait_title(ui, EDITOR)


def close_editor(ui: Ui) -> None:
    title = editor_title(ui)
    ui.close(title)
    ui.wait_for(title, gone=True)


def open_page(ui: Ui, program: Program) -> str:
    """The Test Stick's Device Bindings page in the main window, as `window.open`
    with the open id `page.deviceBindings` shows it; the main window's title."""
    ui.call("window.open", id="page.deviceBindings", args={"device": STICK_ID})
    return str(need(program, "window.list")[0]["title"])


def row_of(program: Program, number: int) -> dict[str, Any]:
    # Filtered by the stick's guid and the input: the profile's device names are empty
    # until a save (13 S71).
    rows = need(
        program,
        "bindings.list",
        device=STICK_ID,
        input={"type": "button", "id": number},
    )["bindings"]
    assert len(rows) == 1, f"expected one binding on button {number}: {rows}"
    return rows[0]


def graph(program: Program, start: str) -> dict[str, Any]:
    """`bindings.get` of a binding's start (13 S71)."""
    return dict(need(program, "bindings.get", id=start))


def kinds(g: dict[str, Any]) -> list[str]:
    return sorted(b["kind"] for b in g["boxes"])


def connections_at(g: dict[str, Any], box: str, point: str) -> list[dict[str, Any]]:
    """The connections leaving `box` from `point`, in their order."""
    found = [
        c
        for c in g["connections"]
        if c["from"]["box"] == box and c["from"].get("point", "out") == point
    ]
    return sorted(found, key=lambda c: c["order"])


def new_box(ui: Ui, kind: str, **args: Any) -> str:  # noqa: ANN401
    """`flowEditor.box.add`, and the new box's id from the answer."""
    answer = ui.act(editor_title(ui), "flowEditor.box.add", kind=kind, **args)
    assert isinstance(answer, dict) and answer.get("ran") is True, answer
    result = answer.get("result")
    assert isinstance(result, dict) and result.get("box"), (
        f"flowEditor.box.add answered no result.box: {answer}"
    )
    return str(result["box"])


def connect(ui: Ui, source: str, to: str, point: str | None = None) -> dict[str, Any]:
    # A leader with both ends on boxes is a connection (to-do 272, contract 2.5): the
    # same call draws it (`leader.draw`; it replaced `connection.add`).
    args: dict[str, Any] = {"from_box": source, "to_box": to}
    if point is not None:
        args["from_point"] = point
    return dict(ui.act(editor_title(ui), "flowEditor.leader.draw", **args))


@pytest.fixture
def start(ui: Ui, program: Program, control: int) -> str:
    """The editor open on a free button, and a binding on it made with
    `flowEditor.binding.add` (13 S172); the binding's id is its start's."""
    open_editor(ui, program, control)
    answer = ui.act(
        editor_title(ui),
        "flowEditor.binding.add",
        device=STICK_ID,
        control=f"button {control}",
        mode=mode_of(program),
    )
    assert isinstance(answer, dict) and answer.get("ran") is True, answer
    start = str(row_of(program, control)["id"])
    assert answer["result"]["binding"] == start, answer
    return start


def build_tempo(ui: Ui, program: Program, start: str) -> tuple[str, str, str]:
    """A Tempo behind the start with a Map to vJoy box on its short and on its
    long point. With the editor on a control, `flowEditor.box.add {kind}` already
    connects the new box after the shown control's first binding (answer to
    question 12 a), and `after` connects it to a given point, so no separate
    `leader.draw` is needed (and a second one would repeat a connection)."""
    tempo = new_box(ui, "tempo")
    short = new_box(ui, "map-to-vjoy", after={"box": tempo, "point": "short"})
    long = new_box(ui, "map-to-vjoy", after={"box": tempo, "point": "long"})
    return tempo, short, long


# -- the editor ---------------------------------------------------------------


def test_a_tempo_with_two_boxes_is_built_in_the_editor(
    ui: Ui, program: Program, start: str, control: int
) -> None:
    """16 S1-S23, 13 S172, S174: the boxes and the connections are in the
    binding afterwards, each on its own point and in its order. Fails today:
    `tools.bindingFlowEditor` is not a window the program opens and
    `flowEditor.*` is declared by no window."""
    tempo, short, long = build_tempo(ui, program, start)
    g = graph(program, start)
    assert kinds(g) == ["map-to-vjoy", "map-to-vjoy", "tempo"], g
    assert [c["to"]["box"] for c in connections_at(g, start, "out")] == [tempo]
    assert [c["to"]["box"] for c in connections_at(g, tempo, "short")] == [short]
    assert [c["to"]["box"] for c in connections_at(g, tempo, "long")] == [long]
    # `actions` names every box the binding reaches, in connection order.
    actions = row_of(program, control)["actions"]
    assert actions[0] == "Tempo" and len(actions) == 3, actions


def test_a_loop_without_a_wait_box_is_refused_and_with_one_is_made(
    ui: Ui, program: Program, start: str
) -> None:
    """16 S24, S79: a connection that closes a loop with no Wait box is
    refused with the sentence and changes nothing; the same loop through a
    Wait box is made (13 S173). Fails today: no Wait kind, no loop rule, no
    `flowEditor.leader.draw`."""
    first = new_box(ui, "tempo")  # connected after the start by the editor
    second = new_box(ui, "tempo", after={"box": first, "point": "short"})
    assert [
        c["to"]["box"] for c in connections_at(graph(program, start), start, "out")
    ] == [first]
    before = graph(program, start)

    answer = connect(ui, second, first, point="short")
    assert answer == {"ran": False, "reason": LOOP_REFUSED}, answer
    assert graph(program, start)["connections"] == before["connections"]

    wait = new_box(ui, "wait", after={"box": first, "point": "long"})
    assert connect(ui, wait, first)["ran"] is True
    assert connect(ui, second, wait, point="short")["ran"] is True
    g = graph(program, start)
    assert "wait" in kinds(g), g
    assert len(g["connections"]) == len(before["connections"]) + 3, g


def test_undo_and_redo_take_back_and_put_back_a_connection(
    ui: Ui, program: Program, start: str
) -> None:
    """16 S88, 13 S168: `flowEditor.undo` and `flowEditor.redo` step the
    person's own list; the API's `undo` does not reach it. Fails today: the
    ids do not exist."""
    tempo, short, _long = build_tempo(ui, program, start)
    before = graph(program, start)
    count = len(before["connections"])

    assert ui.act(editor_title(ui), "flowEditor.undo")["ran"] is True
    after_undo = graph(program, start)
    assert len(after_undo["connections"]) == count - 1, after_undo
    assert connections_at(after_undo, tempo, "long") == []

    assert ui.act(editor_title(ui), "flowEditor.redo")["ran"] is True
    after_redo = graph(program, start)
    assert after_redo["connections"] == before["connections"]

    # Undoing again, then the API's own Undo, leaves the editor's list alone:
    # the API's journal is empty, so its Undo is refused and changes nothing.
    assert ui.act(editor_title(ui), "flowEditor.undo")["ran"] is True
    undone = graph(program, start)["connections"]
    with pytest.raises(ctl.CallError) as nothing:
        need(program, "undo")
    assert nothing.value.code == "refused", nothing.value.code
    # (Under --random-order an older profile's steps can answer OTHER_PROFILE
    # instead; the code is "refused" either way, and nothing changes.)
    assert graph(program, start)["connections"] == undone
    assert ui.act(editor_title(ui), "flowEditor.redo")["ran"] is True
    assert len(graph(program, start)["connections"]) == count
    assert (
        connections_at(graph(program, start), tempo, "short")[0]["to"]["box"] == short
    )


def test_a_box_moves_while_the_profile_runs_and_a_connection_does_not(
    ui: Ui, program: Program, start: str
) -> None:
    """04 S49, 16 S92-S96, 13 S171, S175: moving works while the profile is
    running (and its Undo), adding a connection or a box answers "The profile
    is running." and changes nothing. Fails today: no editor actions."""
    tempo, short, long = build_tempo(ui, program, start)
    need(program, "run.start")

    # Question 16 a): the numbers are a saved place, as `bindings.get` gives it.
    moved = ui.act(editor_title(ui), "flowEditor.box.move", box=tempo, x=300, y=140)
    assert moved["ran"] is True, moved
    place = next(b for b in graph(program, start)["boxes"] if b["id"] == tempo)
    assert place["place"] == {"x": 300, "y": 140}, place

    count = len(graph(program, start)["connections"])
    refused = connect(ui, short, long)
    assert refused == {"ran": False, "reason": RUNNING}, refused
    added = ui.act(editor_title(ui), "flowEditor.box.add", kind="map-to-vjoy")
    assert added == {"ran": False, "reason": RUNNING}, added
    assert len(graph(program, start)["connections"]) == count

    # The newest step is a move, so Undo is allowed (13 S168).
    assert ui.act(editor_title(ui), "flowEditor.undo")["ran"] is True
    place = next(b for b in graph(program, start)["boxes"] if b["id"] == tempo)
    assert place.get("place") != {"x": 300, "y": 140}, place
    need(program, "run.stop")


# -- the rows -----------------------------------------------------------------


def test_edit_in_flow_editor_opens_the_editor_at_the_row(
    ui: Ui, program: Program, start: str, control: int
) -> None:
    """13 S163, 16 S92: `bindings.row.editInFlow {row}` opens the editor on
    that row's control, also while the profile is running. Fails today: the
    row has `bindings.action.open` and no `editInFlow`."""
    row = row_of(program, control)
    close_editor(ui)
    main = open_page(ui, program)
    ui.wait_for(main, text=row["input"]["name"])
    need(program, "run.start")
    answer = ui.act(main, "bindings.row.editInFlow", row=row["input"]["name"])
    assert answer["ran"] is True, answer
    title = wait_title(ui, EDITOR)
    shown = " ".join(str(i.get("text", "")) for i in ui.read(title))
    assert row["input"]["name"] in shown, shown


def test_insert_from_a_row_adds_one_box_without_the_editor(
    ui: Ui, program: Program, start: str, control: int
) -> None:
    """13 S164, 16 S134: `bindings.row.insertItem {row, item}` adds one box of
    that kind to the control's binding as one step; while the profile runs it
    is refused with "The profile is running.". Fails today: no such id."""
    g0 = graph(program, start)
    row = row_of(program, control)
    close_editor(ui)
    main = open_page(ui, program)
    ui.wait_for(main, text=row["input"]["name"])

    answer = ui.act(
        main, "bindings.row.insertItem", row=row["input"]["name"], item="map-to-vjoy"
    )
    assert answer["ran"] is True, answer
    g1 = graph(program, start)
    assert len(g1["boxes"]) == len(g0["boxes"]) + 1, g1
    assert len(g1["connections"]) == len(g0["connections"]) + 1, g1
    assert shown_title(ui, EDITOR) is None, ui.shown_titles()

    need(program, "run.start")
    answer = ui.act(
        main, "bindings.row.insertItem", row=row["input"]["name"], item="map-to-vjoy"
    )
    assert answer == {"ran": False, "reason": RUNNING}, answer
    assert len(graph(program, start)["boxes"]) == len(g1["boxes"])


# -- the control API ----------------------------------------------------------


def test_bindings_connect_and_disconnect_are_one_api_step_each(
    ui: Ui, program: Program, control: int
) -> None:
    """13 S187, S188, 16 S82: `bindings.connect` draws a connection (with a
    new box, or to a box that is there), refuses a loop with no Wait box with
    code `refused`, and `bindings.disconnect` removes only the connection: the
    box stays (a later connect to it works), and `undo` takes each step back.
    Fails today: neither call is registered."""
    made = need(
        program,
        "bindings.add",
        device=STICK_ID,
        input={"type": "button", "id": control},
        action={"type": "tempo"},
    )
    start = str(row_of(program, control)["id"])
    tempo = str(made["box"])

    # The new box is a Smart Toggle: it has one point, out (16 S48), so the loop
    # below can be drawn from it. A Map to vJoy box has no point at all, and a
    # connection from it is refused for that first ("has no point out", 13 S187).
    joined = need(
        program,
        "bindings.connect",
        **{"from": tempo, "point": "short", "action": {"type": "smart-toggle"}},
    )
    box = str(joined["box"])
    assert joined["undo"] is True, joined
    assert joined["changed"] == ["connection", "box"], joined
    g = graph(program, start)
    assert [c["to"]["box"] for c in connections_at(g, tempo, "short")] == [box]

    # A loop with no Wait box: refused, the sentence, no step.
    with pytest.raises(ctl.CallError) as info:
        need(program, "bindings.connect", **{"from": box, "to": tempo})
    assert info.value.code == "refused", info.value.code
    assert LOOP_REFUSED in str(info.value)
    assert len(graph(program, start)["connections"]) == len(g["connections"])

    need(program, "bindings.disconnect", id=joined["id"])
    after = graph(program, start)
    assert connections_at(after, tempo, "short") == []

    # Undo takes the disconnect back, and again the connect.
    need(program, "undo")
    assert len(graph(program, start)["connections"]) == len(g["connections"])
    need(program, "undo")
    assert connections_at(graph(program, start), tempo, "short") == []
    need(program, "redo")
    need(program, "redo")
    assert connections_at(graph(program, start), tempo, "short") == []

    # The box nothing reaches stayed: it can be connected to again.
    again = need(
        program,
        "bindings.connect",
        **{"from": tempo, "point": "long", "to": box},
    )
    assert again["id"]
    need(program, "run.start")
    with pytest.raises(ctl.CallError) as running:
        need(
            program, "bindings.connect", **{"from": tempo, "point": "short", "to": box}
        )
    assert RUNNING in str(running.value)
    need(program, "run.stop")
    idle(program)


# -- the update window: old-layout files (13 S186, 16 S277-S299) --------------

# ONE-TIME (OT-8): the update-window part of this file (everything below) goes
# with the converter, when the user says so (claude/todo.md, OT-8).

# ruff: noqa: E501  (the XML below is one old-layout file as it was written)
# A profile in the old layout (version 16): one button of the Test Stick, a
# root action, and one Map to vJoy that presses vJoy 1 button 1.
OLD_PROFILE = f"""<?xml version='1.0' encoding='utf-8'?>
<profile version="16">
    <inputs>
        <input>
            <device-id>{STICK_ID}</device-id>
            <input-type>button</input-type>
            <mode>Default</mode>
            <input-id>1</input-id>
            <action-configuration>
                <root-action>0a7d0b1e-1111-4a4a-8a8a-000000000002</root-action>
                <behavior>button</behavior>
            </action-configuration>
        </input>
    </inputs>
    <settings>
        <startup-mode>Default</startup-mode>
        <macro-default-delay>0.05</macro-default-delay>
    </settings>
    <library>
        <action id="0a7d0b1e-1111-4a4a-8a8a-000000000001" type="map-to-vjoy">
            <property type="int"><name>vjoy-device-id</name><value>1</value></property>
            <property type="int"><name>vjoy-input-id</name><value>1</value></property>
            <property type="input_type"><name>vjoy-input-type</name><value>button</value></property>
            <property type="bool"><name>button-inverted</name><value>False</value></property>
            <property type="string"><name>action-label</name><value>Map to vJoy</value></property>
            <property type="activation-mode"><name>activation-mode</name><value>both</value></property>
        </action>
        <action id="0a7d0b1e-1111-4a4a-8a8a-000000000002" type="root">
            <actions>
                <action-id>0a7d0b1e-1111-4a4a-8a8a-000000000001</action-id>
            </actions>
            <property type="string"><name>action-label</name><value>Root</value></property>
            <property type="activation-mode"><name>activation-mode</name><value>disallowed</value></property>
        </action>
    </library>
    <modes>
        <mode>Default</mode>
    </modes>
    <scripts />
    <devices />
</profile>
"""


def update_window_title(program: Program) -> str | None:
    """The shown window whose title holds the update window's name (13 S161)."""
    for w in need(program, "window.list"):
        if UPDATE_TITLE in str(w["title"]) and w.get("visible"):
            return str(w["title"])
    return None


def test_a_home_with_no_old_files_never_shows_the_update_window(
    program: Program,
) -> None:
    """13 S186: over a home with files in the new layout only (here none) the
    update window is never shown. Pins behaviour that is also true today (no
    such window exists); the test below is the one that fails today."""
    assert update_window_title(program) is None


def test_the_update_window_converts_an_old_layout_home_and_the_profile_opens(
    tmp_path: Path,
) -> None:
    """13 S184-S186, S185, 16 S277-S299: a test copy over a home with an
    old-layout profile shows the update window at its start; `profile.load`
    of the old file is refused with the sentence and opens no window; the
    window is answered with `convert.chooseZip`, `convert.saveZipAndConvert`
    and `convert.keepThem`; the zip holds the original; the profile then
    opens with the same control, the same action and the same output. Fails
    today: no update window, no `convert.*`, and an old-layout file opens."""
    home = tmp_path / "old-layout-home"
    profiles = home / "Gremlin Platforms" / "profiles"
    profiles.mkdir(parents=True)
    old_file = profiles / "Old Layout.xml"
    old_file.write_bytes(OLD_PROFILE.encode("utf-8"))  # bytes: no CRLF on Windows
    zip_path = home / "originals.zip"  # a test copy refuses a zip outside its home

    started = Program(home)
    try:
        try:
            started.start()
        except AnotherCopyOpen as e:
            pytest.skip(str(e))
        title = update_window_title(started)
        assert title is not None, "no update window at the start"
        view = Ui(started)

        with pytest.raises(ctl.CallError) as info:
            need(started, "profile.load", path=str(old_file))
        assert info.value.code == "failed", info.value.code
        assert OLD_FILE_REFUSED in str(info.value)

        view.act(title, "convert.chooseZip", path=str(zip_path))
        view.act(title, "convert.saveZipAndConvert")
        view.wait_for(title, text="converted and checked", timeout_s=60.0)
        shown = " ".join(str(i.get("text", "")) for i in view.read(title))
        # One file: "The file was converted and checked."; several: "All N ...".
        assert "converted and checked" in shown, shown
        assert "failed" not in shown.lower(), shown
        view.act(title, "convert.keepThem")
        view.wait_for(title, gone=True)

        # The zip holds the original, with its place under the data folder.
        with zipfile.ZipFile(zip_path) as z:
            names = [n for n in z.namelist() if n.endswith("Old Layout.xml")]
            assert names, z.namelist()
            assert z.read(names[0]).decode("utf-8") == OLD_PROFILE

        # The profile opens, with the same control, action and output.
        need(started, "profile.load", path=str(old_file))
        rows = need(started, "bindings.list")["bindings"]
        assert [(r["input"]["type"], int(r["input"]["id"])) for r in rows] == [
            ("button", 1)
        ], rows
        assert rows[0]["actions"] == ["Map to vJoy"], rows
        g = need(started, "bindings.get", id=rows[0]["id"])
        assert kinds(g) == ["map-to-vjoy"], g
        need(started, "run.start")
        started.send("button", 1, True)
        outputs = need(started, "test.read_outputs")["vjoy"]["1"]
        assert 1 in outputs["buttons"], outputs
        started.send("button", 1, False)
        need(started, "run.stop")
    finally:
        if started.client is not None:
            exit_program(started)
        started.stop()
