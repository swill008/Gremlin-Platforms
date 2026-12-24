# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""The Binding Flow Editor's docked Action Library panel, stage 2 parts, end to
end (LIBPANEL; Spec: 16 S154, S155, S157, S158, S161, S171, S201 and 13 S176).

The program in test mode on a test copy, driven only through the control API and
the declared actions (13 S119-S124): the editor is opened with `window.open {id:
tools.bindingFlowEditor}`, its panel is read with `window.read` and worked with
`action.run` of the `flowEditor.library.*` ids. Nothing here imports the
program's code.

Every test fails on a build from before this stage: the panel had one group
(Plain actions, open), no Open Library, no Show or Level and no
`flowEditor.library.open`, `.duplicateToMine`, `.rename`, `.describe`, `.delete`
or `.showInFolder` (`act` of an id the window doesn't declare is `not_found`),
and `flowEditor.library.filter` took no `show` or `level`. The Open Library
checks need the Action Library window too (`tools.actionLibrary`, groups LIBWIN
and LIBWAYS): the tests run at the Stage 2 batch build, after B is merged.

The Library of this test home has no files of Mine or Imported, so the counts of
those groups are 0. The built-in count is read, not pinned: the starter set
comes with a later group (E).
"""

from __future__ import annotations

import shutil
import time
from collections.abc import Iterator
from pathlib import Path
from typing import Any

import mcp_ctl_client as ctl  # pyright: ignore[reportMissingImports]
import pytest
from parity_ui.harness import POLL_S, WAIT_S, Ui, exit_program, has_text, need, texts

from .harness import PROFILES, STICK_ID, AnotherCopyOpen, Program

EDITOR = "Binding Flow Editor"
LIBRARY = "Action Library"
FOOT_LINE = (
    "Drag a row onto the chart or onto a control's box. "
    "(i): more in the Action Library."
)
FIRST_FREE_BUTTON = 20


def wait_title(ui: Ui, part: str) -> str:
    """The title of the shown window that holds `part`, waiting (bounded)."""
    deadline = time.monotonic() + WAIT_S
    while True:
        found = [t for t in ui.shown_titles() if part in t]
        if found:
            return found[0]
        assert time.monotonic() < deadline, f"no shown window titled '{part}'"
        time.sleep(POLL_S)


@pytest.fixture(scope="module")
def program(tmp_path_factory: pytest.TempPathFactory) -> Iterator[Program]:
    started = Program(tmp_path_factory.mktemp("library-panel-home"))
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
def editor(ui: Ui, program: Program, tmp_path: Path) -> str:
    """The editor open on a free button of a test profile; its title."""
    path = tmp_path / "Library Panel.xml"
    shutil.copy(PROFILES / "amore_load_profile.xml", path)
    need(program, "run.stop")
    if need(program, "state").get("unsaved"):
        need(program, "profile.save")
    need(program, "profile.load", path=str(path))
    rows = need(program, "bindings.list", device=STICK_ID)["bindings"]
    used = {int(r["input"]["id"]) for r in rows if r["input"]["type"] == "button"}
    number = FIRST_FREE_BUTTON
    while number in used:
        number += 1
    ui.call(
        "window.open",
        id="tools.bindingFlowEditor",
        args={
            "device": STICK_ID,
            "control": f"button {number}",
            "mode": str(need(program, "state")["mode"]),
        },
    )
    return wait_title(ui, EDITOR)


def group_lines(ui: Ui, title: str) -> list[str]:
    """The panel's group headings as shown, e.g. "Plain actions (23)"."""
    heads = ("Plain actions (", "Built-in flows (", "Mine (", "Imported (")
    shown = [t.lstrip("\u25b8\u25be ").strip() for t in texts(ui.read(title))]
    return [t for t in shown if t.startswith(heads)]


def names(heads: list[str]) -> list[str]:
    """The group names without their counts."""
    return [h.split(" (")[0] for h in heads]


def test_the_panel_has_four_groups_and_the_new_rows(ui: Ui, editor: str) -> None:
    """16 S157: Open Library, Show, Level, the four groups in order, the foot
    line with its (i) words. Fails on the old build: one group and no such rows."""
    items = ui.read(editor)
    words = ("Open Library", "Show:", "Level:", "All", "Actions", "Flows", "Any")
    for word in (*words, "Simple", "Advanced"):
        assert has_text(items, word), f"{word!r} is not shown: {texts(items)}"
    heads = group_lines(ui, editor)
    assert names(heads) == ["Plain actions", "Built-in flows", "Mine", "Imported"]
    assert "Mine (0)" in heads and "Imported (0)" in heads, heads
    assert has_text(items, FOOT_LINE), texts(items)


def test_plain_actions_start_closed_and_a_select_opens_them(
    ui: Ui, editor: str
) -> None:
    """16 S154, S157 (risk 9 b): Plain actions are closed at first, so none of
    its rows is listed until one is selected; the others start open. Fails on
    the old build: the group was open."""
    assert not has_text(ui.read(editor), "Map to vJoy")
    answer = ui.act(editor, "flowEditor.library.select", row="Map to vJoy")
    assert isinstance(answer, dict) and answer.get("ran") is True, answer
    assert has_text(ui.read(editor), "Map to vJoy")


def test_show_and_level_narrow_the_list_and_are_not_remembered(
    ui: Ui, program: Program, editor: str
) -> None:
    """16 S152, S158: Show Flows leaves the Plain actions group out; a word that
    is not a choice is bad_args; closing and opening the editor starts at All and
    Any again. Fails on the old build: `flowEditor.library.filter` had no `show`
    or `level`."""
    flows_only = ["Built-in flows", "Mine", "Imported"]
    answer = ui.act(editor, "flowEditor.library.filter", show="flows", level="advanced")
    assert isinstance(answer, dict) and answer.get("ran") is True, answer
    assert names(group_lines(ui, editor)) == flows_only

    with pytest.raises(ctl.CallError) as info:
        ui.act(editor, "flowEditor.library.filter", level="expert")
    assert info.value.code == "bad_args", info.value.code
    assert names(group_lines(ui, editor)) == flows_only

    ui.close(editor)
    ui.wait_for(editor, gone=True)
    ui.call("window.open", id="tools.bindingFlowEditor", args={})
    again = wait_title(ui, EDITOR)
    assert names(group_lines(ui, again)) == ["Plain actions", *flows_only], need(
        program, "window.list"
    )


def test_the_panel_ids_are_declared(ui: Ui, editor: str) -> None:
    """13 S176, B-Q6 a: the six stage 2 ids are in the editor's action list,
    `delete` is destructive, the others are not. Fails on the old build: none of
    them was declared."""
    declared = {a["id"]: a for a in ui.actions(editor)}
    ids = ("open", "duplicateToMine", "rename", "describe", "delete", "showInFolder")
    for name in ids:
        assert f"flowEditor.library.{name}" in declared, sorted(declared)
    assert declared["flowEditor.library.delete"].get("destructive") is True
    assert not declared["flowEditor.library.rename"].get("destructive")


def test_open_library_and_the_i_button_open_the_window_on_a_row(
    ui: Ui, editor: str
) -> None:
    """16 S161: Open Library opens the Action Library window; `library.open
    {row}` opens it on that row (the (i) button runs the same id). Needs the
    window (LIBWIN, LIBWAYS)."""
    answer = ui.act(editor, "flowEditor.library.open")
    assert isinstance(answer, dict) and answer.get("ran") is True, answer
    window = wait_title(ui, LIBRARY)
    ui.close(window)
    ui.wait_for(window, gone=True)

    answer = ui.act(editor, "flowEditor.library.open", row="Map to vJoy")
    assert isinstance(answer, dict) and answer.get("ran") is True, answer
    wait_title(ui, LIBRARY)


def test_a_plain_action_cannot_be_changed_from_the_panel(ui: Ui, editor: str) -> None:
    """16 S171, S172, S174 (the user's words): Duplicate to Mine, Rename, Edit
    Description, Delete and Show in Folder of a Plain action are refused with the
    program's sentences, and nothing opens. Fails on the old build: the ids were
    not declared."""
    duplicate = ui.act(editor, "flowEditor.library.duplicateToMine", row="Map to vJoy")
    assert duplicate == {
        "ran": False,
        "reason": "A Plain action can't be duplicated.",
    }, duplicate
    sentence = "A Plain action is part of the program, so it can't be changed."
    for name, args in (
        ("rename", {"name": "Other"}),
        ("describe", {"description": "Other"}),
        ("showInFolder", {}),
    ):
        answer: Any = ui.act(
            editor, f"flowEditor.library.{name}", row="Map to vJoy", **args
        )
        assert answer == {"ran": False, "reason": sentence}, (name, answer)
    # Delete asks first for a flow; for a Plain action there is nothing to ask.
    answer = ui.act(editor, "flowEditor.library.delete", row="Map to vJoy")
    assert answer == {"ran": False, "reason": sentence}, answer


def test_a_row_nothing_is_called_by_is_not_found(ui: Ui, editor: str) -> None:
    """13 S124, 16 S210: a row nothing is called by is not_found."""
    with pytest.raises(ctl.CallError) as info:
        ui.act(editor, "flowEditor.library.select", row="No such row anywhere")
    assert info.value.code == "not_found", info.value.code
