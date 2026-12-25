# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""Three "match the current program" lines, end to end (e2e4c; brief e2e4-brief.md, C).

The program in test mode on a test copy, driven only through the control API and the
declared ids. Nothing here imports the program's code.

  1. apifix: `flowEditor.box.value.check` of a key the box lacks answers the
     program's `{error, code}` (`bad_args`, "<name> has no value <key>. Its values are
     ...", values.rs value_named), not `{ok: true}`.
  2. 49 b / 47 ("lets match the current program"): the Action Library WINDOW offers no
     "Use in Flow Editor", neither as a button of its details nor as a row of its item
     menu (the docked panel's menu has it).
  3. 49 b / 47: the box Before you insert warns about a vJoy output by the program's
     rule (flow_insert/plan.rs `outputs_of`, `needs_choice`): it asks when the profile
     already sends to the SAME vJoy control (vJoy, type and number) the flow sends to,
     in any mode, or when the flow's vJoy is not on this PC; the same vJoy with another
     button does not ask. "Short / long press" sends vJoy 1 Button 1 and Button 2.

Needs:
- NOT YET MERGED (box/apifix 0c8bba7ec, in the 1af73c9d3 line): test 1 (before it the
  action read any JSON object as no refusal and answered `{ok: true}`).
- Items 2 and 3 are on de823f331.
"""

from __future__ import annotations

import json
import time
from collections.abc import Iterator
from pathlib import Path
from typing import Any

import mcp_ctl_client as ctl  # pyright: ignore[reportMissingImports]
import pytest
from parity_ui import wtools
from parity_ui.harness import POLL_S, WAIT_S, Ui, exit_program, need

from .harness import STICK_ID, AnotherCopyOpen, Program

EDITOR = "Binding Flow Editor"
LIBRARY = "Action Library"
USE = "Use in Flow Editor"
FLOW = "Short / long press"  # sends vJoy 1 Button 1 and Button 2 (starter 02)
ASKED = 'Before you insert "Short / long press"'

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
    started = Program(tmp_path_factory.mktemp("trial9-matched-home"))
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
    path = tmp_path / "Trial9 Matched.xml"
    path.write_text(BASE, encoding="utf-8")
    need(program, "run.stop")
    if need(program, "state").get("unsaved"):
        need(program, "profile.save")
    need(program, "profile.load", path=str(path))
    return path


def add_binding(program: Program, number: int, out: int) -> str:
    """Stick button `number` -> vJoy 1 button `out`; the binding's start id."""
    need(
        program,
        "bindings.add",
        device=STICK_ID,
        input={"type": "button", "id": number},
        mode="Default",
        action={
            "type": "map-to-vjoy",
            "settings": {"vjoy-device-id": 1, "vjoy-input-id": out},
        },
    )
    rows = need(
        program,
        "bindings.list",
        device=STICK_ID,
        input={"type": "button", "id": number},
    )["bindings"]
    return str(rows[0]["id"])


def wait_title(ui: Ui, part: str) -> str:
    deadline = time.monotonic() + WAIT_S
    while True:
        found = [t for t in ui.shown_titles() if part in t]
        if found:
            return found[0]
        assert time.monotonic() < deadline, f"no shown window titled '{part}'"
        time.sleep(POLL_S)


def open_editor(ui: Ui) -> str:
    ui.call(
        "window.open",
        id="tools.bindingFlowEditor",
        args={"device": STICK_ID, "control": "button 1", "mode": "Default"},
    )
    title = wait_title(ui, EDITOR)
    ui.act(title, "flowEditor.show.everything")
    return title


def asked_of(answer: dict[str, Any]) -> str:
    """What `flow.insert` asks when the box Before you insert opens (`asked`)."""
    asked = answer.get("asked") or (answer.get("result") or {}).get("asked") or ""
    return str(asked)


def box_count(ui: Ui, title: str) -> int:
    data = ui.call("window.read", window=title)["flowEditor"]
    chart = data if isinstance(data, dict) else json.loads(data)
    return len(chart["boxes"])


# -- 1. apifix ----------------------------------------------------------------


def test_a_value_check_of_an_unknown_key_answers_the_programs_error_not_ok(
    ui: Ui, program: Program, base: Path
) -> None:
    """apifix (NOT YET MERGED: box/apifix 0c8bba7ec; its QML test
    `test_a_value_check_of_a_key_the_box_lacks_answers_the_programs_error`): checking
    a value `nope` the Map to vJoy box does not have is the program's own error as
    the call's error: code `bad_args`, text "<box name> has no value nope. Its values
    are ...", never `{ran: true, result: {ok: true}}`. Fails on a build without the
    fix: the call answers ok."""
    add_binding(program, 1, 21)
    start = str(
        need(program, "bindings.list", device=STICK_ID)["bindings"][0]["id"]
    )
    box = str(need(program, "bindings.get", id=start)["boxes"][0]["id"])
    title = open_editor(ui)
    with pytest.raises(ctl.CallError) as error:
        ui.act(title, "flowEditor.box.value.check", box=box, value="nope", text="2")
    assert error.value.code == "bad_args", error.value
    assert "has no value nope. Its values are " in str(error.value), error.value


# -- 2. the window has no Use in Flow Editor ------------------------------------


def test_the_action_library_window_offers_no_use_in_flow_editor(
    ui: Ui, program: Program, base: Path
) -> None:
    """49 b / 47 ("match the current program"; the code: action_library_window/
    menu.rs `menu_rows`: only the docked panel's menu has the row; details.rs
    buttons: Duplicate to Mine and Export Flow...): with a built-in flow selected the
    window's texts hold no "Use in Flow Editor", its declared actions hold none, and
    its item menu (opened with Shift+F10) lists Duplicate to Mine and Export Flow...
    but no Use in Flow Editor. Fails on a build that adds the row to the window."""
    ui.call("window.open", id="tools.actionLibrary")
    title = wait_title(ui, LIBRARY)
    ui.act(title, "actionLibrary.select", row="Toggle on press")
    ui.wait_for(title, text="Duplicate to Mine")
    texts = [str(i.get("text", "")) for i in ui.read(title)]
    assert not [t for t in texts if USE in t], texts
    actions = ui.actions(title)
    assert not [a for a in actions if USE in str(a.get("text", ""))], actions
    assert not [a for a in actions if "useInFlowEditor" in str(a.get("id", ""))]
    wtools.key(ui, title, "Shift+F10")
    ui.wait_for(title, stable=True)
    rows = [r.replace("\u2026", "...") for r in ui.popup_texts()]
    assert "Duplicate to Mine" in rows and "Export Flow..." in rows, rows
    assert USE not in rows, rows
    wtools.key(ui, title, "Escape")


# -- 3. Before you insert's vJoy warning ----------------------------------------


def test_a_flow_sending_to_a_vjoy_control_the_profile_already_sends_to_asks(
    ui: Ui, program: Program, base: Path
) -> None:
    """49 b / 47 (plan.rs `outputs_of`: `in_use` counts the profile's sends to the
    same (vJoy, type, number) as the flow's, any mode; `needs_choice` is `in_use > 0`):
    Button 1 sends to vJoy 1 Button 1, and "Short / long press" also sends there, so
    inserting it onto Button 2 answers asked 'Before you insert "Short / long press"';
    Cancel adds no box. Fails if the warning is dropped: the insert runs at once."""
    add_binding(program, 1, 1)
    two = add_binding(program, 2, 22)
    title = open_editor(ui)
    boxes = box_count(ui, title)
    answer = ui.act(title, "flowEditor.flow.insert", item=FLOW, onto=two)
    assert answer.get("ran") is True, answer
    assert asked_of(answer) == ASKED, answer
    ui.act(title, "flowEditor.insert.cancel")
    assert box_count(ui, title) == boxes, "Cancel added boxes"


def test_a_flow_sending_to_other_controls_of_the_same_vjoy_does_not_ask(
    ui: Ui, program: Program, base: Path
) -> None:
    """49 b / 47, the other side of the rule: the profile sends to vJoy 1 Button 21
    and 22 (the same vJoy, other buttons than the flow's 1 and 2) and vJoy 1 is on this
    PC, so inserting "Short / long press" onto Button 2 asks nothing: the answer has
    no `asked`, no Before you insert popup opens, and the boxes are there at once.
    Fails if the rule widens to "same vJoy": a box opens."""
    add_binding(program, 1, 21)
    two = add_binding(program, 2, 22)
    title = open_editor(ui)
    boxes = box_count(ui, title)
    answer = ui.act(title, "flowEditor.flow.insert", item=FLOW, onto=two)
    assert answer.get("ran") is True, answer
    assert asked_of(answer) == "", answer
    assert not [t for t in ui.popup_texts() if t.startswith("Before you insert")]
    deadline = time.monotonic() + WAIT_S
    while box_count(ui, title) == boxes:
        assert time.monotonic() < deadline, "the insert added no box"
        time.sleep(POLL_S)
