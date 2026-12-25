# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""A library row dropped on empty map is inserted there, end to end (LG11, the user's
"all approved" to 66 a, 2026-12-25; Spec: 16 S189, S198, S200).

The canvas's drop on empty map runs the declared `flowEditor.flow.insert` with
`onto: ""` and the drop point (qml/flow_drag.js `finishDrop`). The program in test
mode on a test copy, driven only through the control API (`action.run` of the
editor's declared ids with the drop's own arguments, `window.read`); nothing here
imports the program's code.

  1. "Map to vJoy" dropped on empty map with `onto: ""` makes one box at the point,
     connected to nothing.
  2. The built-in flow "Short / long press" dropped the same way in the one-control
     view (Button 1 shown) makes its three boxes, and all three are drawn there.

Both fail on the code before 66 a: `onto: ""` was looked up as a box name
(qml/flow_insert_actions.js), the lookup answered not_found and nothing was inserted.
"""

from __future__ import annotations

import time
from collections.abc import Iterator
from pathlib import Path
from typing import Any

import pytest
from parity_ui.harness import POLL_S, WAIT_S, Ui, exit_program, need

from .harness import STICK_ID, AnotherCopyOpen, Program

EDITOR = "Binding Flow Editor"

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


@pytest.fixture(scope="module")
def program(tmp_path_factory: pytest.TempPathFactory) -> Iterator[Program]:
    started = Program(tmp_path_factory.mktemp("drop-empty-map-home"))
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
def ui(program: Program, tmp_path: Path) -> Iterator[Ui]:
    """The stick's Button 1 bound to vJoy 1 Button 1 in a fresh profile."""
    path = tmp_path / "Drop Empty Map.xml"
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
    view = Ui(program)
    yield view
    try:
        need(program, "run.stop")
    finally:
        view.close_all()


def open_editor(ui: Ui) -> str:
    """The editor opened on the stick's Button 1 (the one-control view), 1600 x 1000."""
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
    ui.call("window.resize", window=title, width=1600, height=1000)
    return title


def chart(ui: Ui, title: str) -> dict[str, Any]:
    """The chart JSON (window.read's `flowEditor` key); its `boxes` are those drawn."""
    return dict(ui.call("window.read", window=title)["flowEditor"])


def ran(ui: Ui, title: str, action: str, **args: Any) -> dict[str, Any]:  # noqa: ANN401
    answer = dict(ui.act(title, "flowEditor." + action, **args))
    assert answer.get("ran") is True, (action, args, answer)
    result = answer.get("result")
    assert not (isinstance(result, dict) and "error" in result), (action, args, answer)
    return answer


def new_boxes(ui: Ui, title: str, before: set[str], count: int) -> list[dict[str, Any]]:
    """The boxes drawn now that were not in `before`, once there are `count` of them."""
    deadline = time.monotonic() + WAIT_S
    while True:
        made = [b for b in chart(ui, title)["boxes"] if str(b["id"]) not in before]
        if len(made) >= count:
            return made
        assert time.monotonic() < deadline, f"{len(made)} new boxes drawn, not {count}"
        time.sleep(POLL_S)


def test_a_plain_action_dropped_on_empty_map_is_inserted_there(ui: Ui) -> None:
    """66 a: the drop's call (`onto: ""`, x, y) makes one "Map to vJoy" box at the drop
    point with no connection to it. Fails on the old code: nothing was inserted."""
    title = open_editor(ui)
    before = {str(b["id"]) for b in chart(ui, title)["boxes"]}
    ran(ui, title, "flow.insert", item="Map to vJoy", x=1600, y=480, onto="")
    made = new_boxes(ui, title, before, 1)
    assert len(made) == 1, made
    assert made[0]["kind"] == "map-to-vjoy", made
    assert (int(made[0]["place"]["x"]), int(made[0]["place"]["y"])) == (1600, 480), made
    leaders = chart(ui, title)["leaders"]
    into = [x for x in leaders if x["to"].get("box") == made[0]["id"]]
    assert not into, "dropped unconnected"


def test_short_long_press_dropped_on_empty_map_shows_all_its_boxes(ui: Ui) -> None:
    """66 a (LG11): "Short / long press" dropped on empty map in the one-control view
    makes its Tempo box and its two Map to vJoy boxes, and all three are drawn in that
    view, the Tempo box at the drop point. Fails on the old code: no box was made."""
    title = open_editor(ui)
    before = {str(b["id"]) for b in chart(ui, title)["boxes"]}
    ran(ui, title, "flow.insert", item="Short / long press", x=1600, y=480, onto="")
    made = new_boxes(ui, title, before, 3)
    kinds = sorted(str(b["kind"]) for b in made)
    assert kinds == ["map-to-vjoy", "map-to-vjoy", "tempo"], made
    tempo = next(b for b in made if b["kind"] == "tempo")
    assert (int(tempo["place"]["x"]), int(tempo["place"]["y"])) == (1600, 480), tempo
