# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""Save Profile in the Binding Flow Editor, and its close question, end to end (Spec: 16 S394,
S395; 05 S26; the user, 2026-12-25: "when I hit save on the bindign flow editor I expect the
renames to be saved then as well." and "use the programs exisitng buttons for the save or you
have unsaved data. 1a").

The program in test mode on a test copy, driven only through the control API and the declared
actions (13 S119-S124): a control is renamed on its Device Bindings page
(`bindings.row.rename`, held in the open profile until a save), the editor is opened with
`window.open {id: tools.bindingFlowEditor}`, and `flowEditor.profile.save` (File > Save
Profile, Ctrl+S) is run. The editor's close question is the program's own Save / Discard /
Cancel one (DismissibleDialog): its buttons are the window's `message.save`,
`message.discard` and `message.cancel` while it is open.

Every test fails on bf14f5904: the editor declares no `flowEditor.profile.save` (`act` of an id
the window doesn't declare is `not_found`) and closes at once over unsaved work.
"""

from __future__ import annotations

import json
import shutil
from collections.abc import Iterator
from pathlib import Path
from typing import Any

import mcp_ctl_client as ctl  # pyright: ignore[reportMissingImports]
import pytest
from parity_ui.harness import Ui, exit_program, need

from .harness import PROFILES, STICK_ID, AnotherCopyOpen, Program
from .osc_support import wait_until
from .test_binding_flow import EDITOR, editor_title, open_editor, open_page

STICK_MODULE = ("Gremlin Platforms", "modules", "Test Stick", "module.json")


@pytest.fixture(scope="module")
def program(tmp_path_factory: pytest.TempPathFactory) -> Iterator[Program]:
    started = Program(tmp_path_factory.mktemp("flow-editor-save-home"))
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
    """A profile loaded from a copy, saved and with nothing changed since."""
    path = tmp_path / "Editor Save.xml"
    shutil.copy(PROFILES / "amore_load_profile.xml", path)
    need(program, "run.stop")
    if need(program, "state").get("unsaved"):
        need(program, "profile.save")
    need(program, "profile.load", path=str(path))
    return path


def first_row(program: Program) -> dict[str, Any]:
    rows = need(program, "bindings.list", device=STICK_ID)["bindings"]
    assert rows, "the profile has a binding on the Test Stick"
    return dict(rows[0])


def control_of(row: dict[str, Any]) -> int:
    assert row["input"]["type"] == "button", row
    return int(row["input"]["id"])


def friendly_names(program: Program) -> list[str]:
    """The names the Test Stick's module file holds for its controls, as it is on disk now."""
    file = program.home.joinpath(*STICK_MODULE)
    doc = json.loads(file.read_text(encoding="utf-8"))
    claim = doc.get("claim", doc)
    friendly = claim.get("friendly", doc.get("friendly", {}))
    return [str(v) for v in friendly.values()]


def rename_on_the_page(ui: Ui, program: Program, row: dict[str, Any], new_name: str) -> None:
    """A rename on the Device Bindings page: held in the open profile, not on disk."""
    page = open_page(ui, program)
    answer = ui.act(page, "bindings.row.rename", row=str(row["input"]["name"]), name=new_name)
    assert isinstance(answer, dict) and answer.get("ran") is True, answer
    assert new_name not in friendly_names(program), "a rename waits for a save"


def message_ids(ui: Ui, title: str) -> set[str]:
    return {str(a["id"]) for a in ui.actions(title) if str(a["id"]).startswith("message.")}


def close_asks(ui: Ui, title: str) -> None:
    """Asks the window to close; the program says it stayed open (it asks about unsaved changes)."""
    with pytest.raises(ctl.CallError, match="stayed open"):
        ui.close(title)


def editor_is_open(ui: Ui) -> bool:
    return any(EDITOR in t for t in ui.shown_titles())


def test_save_profile_in_the_editor_writes_the_renames_to_the_module_file(
    ui: Ui, program: Program, profile: Path
) -> None:
    """16 S394: File > Save Profile of the editor (`flowEditor.profile.save`) is the main
    window's own save, so a rename held from the Device Bindings page reaches the module file
    and the profile counts as saved. Fails on bf14f5904: `flowEditor.profile.save` is not
    declared by the editor (`not_found`), so there is no save in the editor."""
    row = first_row(program)
    new_name = "Fire Alpha"
    rename_on_the_page(ui, program, row, new_name)
    assert need(program, "state").get("unsaved") is True
    open_editor(ui, program, control_of(row))
    answer = ui.act(editor_title(ui), "flowEditor.profile.save")
    assert isinstance(answer, dict) and answer.get("ran") is True, answer
    assert wait_until(lambda: new_name in friendly_names(program)), friendly_names(program)
    assert need(program, "state").get("unsaved") is False


def test_the_close_question_appears_only_with_unsaved_work(
    ui: Ui, program: Program, profile: Path
) -> None:
    """16 S395, 05 S26: with nothing unsaved the editor closes at once and asks nothing; with
    a rename held it shows the program's Save / Discard / Cancel question and stays open;
    Cancel keeps it open; the middle button ("Don't Save") closes it and the rename stays in
    the open profile (closing never loses changes); Save writes the file, then closes. Fails on
    bf14f5904: the editor closes at once over unsaved work, so no `message.save` is declared."""
    row = first_row(program)
    control = control_of(row)

    open_editor(ui, program, control)
    title = editor_title(ui)
    ui.close(title)
    ui.wait_for(title, gone=True)
    assert not editor_is_open(ui), "nothing unsaved: it closed with no question"

    new_name = "Fire Beta"
    rename_on_the_page(ui, program, row, new_name)
    open_editor(ui, program, control)
    title = editor_title(ui)
    close_asks(ui, title)
    assert wait_until(lambda: {"message.save", "message.discard", "message.cancel"} <= message_ids(ui, title))
    assert editor_is_open(ui), "the question holds the window open"

    ui.act(title, "message.cancel")
    assert wait_until(lambda: not message_ids(ui, title))
    assert editor_is_open(ui), "Cancel stays in the editor"

    close_asks(ui, title)
    assert wait_until(lambda: "message.discard" in message_ids(ui, title))
    ui.act(title, "message.discard")
    ui.wait_for(title, gone=True)
    assert need(program, "state").get("unsaved") is True, "closing kept the rename in the profile"
    assert new_name not in friendly_names(program)

    open_editor(ui, program, control)
    title = editor_title(ui)
    close_asks(ui, title)
    assert wait_until(lambda: "message.save" in message_ids(ui, title))
    ui.act(title, "message.save")
    ui.wait_for(title, gone=True)
    assert wait_until(lambda: new_name in friendly_names(program)), friendly_names(program)
    assert need(program, "state").get("unsaved") is False
