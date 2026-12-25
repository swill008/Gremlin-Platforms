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

The Library of this test home holds flow files written before the program
starts, one set per test that changes something, so the tests do not depend on
their order (the runner shuffles them): Mine has "Panel Rename A", "Panel Rename
B", "Panel Describe" and "Panel Delete"; Imported has "Panel Imported" (copied
by the duplicate test). The counts in the group headings are compared with the
files on disk per origin, never pinned. The built-in count is read, not pinned:
the starter set comes with a later group (E).

Show in Folder of a flow is not run: it opens Explorer on the PC, and whether it
is quiet in test mode is not checked here (only its Plain refusal is run).
"""

from __future__ import annotations

import re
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
FLOW_FILE = (
    '<?xml version="1.0" ?><gremlin-flow format="1" program="2.0.7">'
    "<name>{name}</name><description/><level>advanced</level>"
    "<origin>{origin}</origin>"
    '<open-end n="1" to="b1"/>'
    '<boxes><action id="b1" type="tempo"/></boxes></gremlin-flow>'
)
FLOWS = (
    ("Panel Rename A", "mine"),
    ("Panel Rename B", "mine"),
    ("Panel Describe", "mine"),
    ("Panel Delete", "mine"),
    ("Panel Imported", "imported"),
)


def flow_folder(home: Path) -> Path:
    """The Action Library folder of a test home (`<data folder>/action library`)."""
    return home / ctl.USER_DATA_FOLDER / "action library"


def files_of(home: Path, origin: str) -> list[str]:
    """The names of the flow files on disk whose origin is `origin`."""
    tag = f"<origin>{origin}</origin>"
    return sorted(
        p.name
        for p in flow_folder(home).glob("*.gflow")
        if tag in p.read_text(encoding="utf-8")
    )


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
    folder = flow_folder(started.home)
    folder.mkdir(parents=True)
    for name, origin in FLOWS:
        (folder / f"{name}.gflow").write_text(
            FLOW_FILE.format(name=name, origin=origin), encoding="utf-8"
        )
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


def test_the_panel_has_four_groups_and_the_new_rows(
    ui: Ui, program: Program, editor: str
) -> None:
    """16 S157: Open Library, Show, Level, the four groups in order, the foot
    line with its (i) words. Fails on the old build: one group and no such rows."""
    items = ui.read(editor)
    words = ("Open Library", "Show:", "Level:", "All", "Actions", "Flows", "Any")
    for word in (*words, "Simple", "Advanced"):
        assert has_text(items, word), f"{word!r} is not shown: {texts(items)}"
    heads = group_lines(ui, editor)
    assert names(heads) == ["Plain actions", "Built-in flows", "Mine", "Imported"]
    mine, imported = (len(files_of(program.home, o)) for o in ("mine", "imported"))
    assert f"Mine ({mine})" in heads, (mine, heads)
    assert f"Imported ({imported})" in heads, (imported, heads)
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


def count_of(ui: Ui, title: str, group: str) -> int:
    """The number in a group's heading, e.g. 2 for "Mine (2)"."""
    for line in group_lines(ui, title):
        if line.startswith(f"{group} ("):
            return int(line.split("(")[1].rstrip(")"))
    raise AssertionError(f"no group {group!r}: {group_lines(ui, title)}")


def test_duplicate_to_mine_copies_an_imported_flow(
    ui: Ui, program: Program, editor: str
) -> None:
    """16 S171, S172, B-Q6 a: Duplicate to Mine of an Imported flow adds one
    file to Mine, the copy is selected, and the Imported one stays. Fails on the
    old build: the id was not declared."""
    folder = flow_folder(program.home)
    before = sorted(p.name for p in folder.glob("*.gflow"))
    mine = len(files_of(program.home, "mine"))
    imported = len(files_of(program.home, "imported"))
    answer = ui.act(editor, "flowEditor.library.duplicateToMine", row="Panel Imported")
    assert isinstance(answer, dict) and answer.get("ran") is True, answer
    after = sorted(p.name for p in folder.glob("*.gflow"))
    assert len(after) == len(before) + 1, (before, after)
    assert len(files_of(program.home, "mine")) == mine + 1
    assert len(files_of(program.home, "imported")) == imported
    assert count_of(ui, editor, "Mine") == mine + 1
    assert count_of(ui, editor, "Imported") == imported
    # The copy is the selected row: the panel's row label (libraryItemName) reports `selected`, a
    # state field that only `window.read {details: true}` gives (13 S15, S116; the plain rows have
    # none). Its row item (libraryItemRow) reports it too, so the label is picked by its name.
    (copy,) = sorted(set(after) - set(before))
    shown = re.search(r"<name>(.*?)</name>", (folder / copy).read_text("utf-8"))
    assert shown, copy
    rows = ui.call("window.read", window=editor, details=True)["items"]
    picked = [
        i
        for i in rows
        if i.get("name") == "libraryItemName"
        and i.get("text") == shown.group(1)
        and i.get("selected") is True
    ]
    assert len(picked) == 1, [(i.get("text"), i.get("selected")) for i in rows if "selected" in i]


def test_rename_changes_a_mine_flow_and_refuses_a_name_in_use(
    ui: Ui, editor: str
) -> None:
    """16 S172, B-Q6 a: Rename of a Mine flow with a name shows the new name in
    the panel; a second flow of Mine already called that is refused with the
    program's sentence and nothing changes. Fails on the old build: no id."""
    answer = ui.act(
        editor, "flowEditor.library.rename", row="Panel Rename A", name="Panel Renamed"
    )
    assert isinstance(answer, dict) and answer.get("ran") is True, answer
    items = ui.read(editor)
    assert has_text(items, "Panel Renamed"), texts(items)
    assert not has_text(items, "Panel Rename A"), texts(items)
    clash = ui.act(
        editor, "flowEditor.library.rename", row="Panel Rename B", name="Panel Renamed"
    )
    assert isinstance(clash, dict) and clash.get("ran") is False, clash
    assert has_text(ui.read(editor), "Panel Rename B")


def test_describe_sets_the_description_of_a_mine_flow(
    ui: Ui, program: Program, editor: str
) -> None:
    """16 S172, B-Q6 a: Edit Description with a description writes it to the
    flow's file. Without one it opens the Action Library window on the row (the
    LIBWIN part, not run here). Fails on the old build: no id."""
    answer = ui.act(
        editor,
        "flowEditor.library.describe",
        row="Panel Describe",
        description="Written from the panel.",
    )
    assert isinstance(answer, dict) and answer.get("ran") is True, answer
    text = (flow_folder(program.home) / "Panel Describe.gflow").read_text(
        encoding="utf-8"
    )
    assert "Written from the panel." in text, text


def test_delete_asks_first_and_then_removes_the_file(
    ui: Ui, program: Program, editor: str
) -> None:
    """16 S174, 13 S123, B-Q6 a: Delete of a Mine flow asks first and nothing is
    removed; the question is answered No (`message.cancel`), then run again and
    answered yes (`confirm`): the file and the row are gone. Fails on the old
    build: no id."""
    path = flow_folder(program.home) / "Panel Delete.gflow"
    asked = ui.act(editor, "flowEditor.library.delete", row="Panel Delete")
    assert isinstance(asked, dict) and asked.get("asked"), asked
    assert path.is_file(), asked
    assert has_text(ui.read(editor), "Panel Delete")
    ui.act(editor, "message.cancel")
    assert path.is_file()
    done = ui.act(editor, "flowEditor.library.delete", row="Panel Delete", confirm=True)
    assert isinstance(done, dict) and "asked" not in done, done
    deadline = time.monotonic() + WAIT_S
    while path.exists():
        assert time.monotonic() < deadline, f"{path.name} was not removed: {done}"
        time.sleep(POLL_S)
    assert not has_text(ui.read(editor), "Panel Delete")
