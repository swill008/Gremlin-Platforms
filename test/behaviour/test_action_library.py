# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""The Action Library window, end to end (Stage 2, group B, LIBWAYS; Spec: 16 S143, S144, S151-S155, S161,
S162, S168, S170-S175, S201, S210; 01 S258, S262; 13 S162, S179).

The program in test mode on a test copy, driven only through the control API and the declared actions of the
spec (13 S119-S124): the window is opened with `window.open {id: tools.actionLibrary}`, rows are made as
`.gflow` files put in the Action Library folder by hand (`test.paths` names the folder), and every change
goes through the window's declared actions. Nothing here imports the program's code.

WAITING FOR LIBWIN: the window itself (`qml/WindowActionLibrary.qml`) and its ids are written by LIBWIN and are
not on this branch. Every test that needs the window skips until that file exists, and the skip names LIBWIN
(`waiting_for_libwin`); the tests that need LIBPANEL's panel ids name LIBPANEL. The two ways-in tests
(Tools > Mapping and the palette) need no window and run now. Built-in rows join at E's merge (the E2E
cross-check `test_the_builtins_show_read_only` is E's), and Use in Flow Editor, Enter and double-click join at
D2 (contract 2.3), so nothing here expects them.

Every test fails on a build from before this batch: `tools.actionLibrary` is no command, so `window.open`
refuses it (`unknown id`), and the declared ids are `not_found`. The docstrings say which. This file was written
without a built program that has the window, so the names LIBWIN gives its controls are not used: rows and
facts are read as shown texts (`window.read`), never by a control name.
"""

from __future__ import annotations

import time
from collections.abc import Iterator
from pathlib import Path
from typing import Any

import mcp_ctl_client as ctl  # pyright: ignore[reportMissingImports]
import pytest
from parity_ui import wtools
from parity_ui.harness import POLL_S, WAIT_S, Ui, exit_program, need

from .harness import ROOT, STICK_ID, AnotherCopyOpen, Program

LIBRARY = "Action Library"
EDITOR = "Binding Flow Editor"
RUNNING = "The profile is running."
SAVED = 1_766_577_600

# TEMP (TMP-1250): removed at B1 merge (LIBWIN and LIBPANEL land with this group, so these two skips are dead)
waiting_for_libwin = pytest.mark.skipif(
    not (ROOT / "qml" / "WindowActionLibrary.qml").is_file(),
    reason="waiting for LIBWIN: qml/WindowActionLibrary.qml is not on this branch yet",
)
waiting_for_libpanel = pytest.mark.skipif(
    not (ROOT / "qml" / "flow_library_actions.js").is_file()
    or not (ROOT / "qml" / "WindowActionLibrary.qml").is_file(),
    reason="waiting for LIBPANEL and LIBWIN: the panel's ids and the window are not on this branch yet",
)


# -- fixtures -----------------------------------------------------------------


@pytest.fixture(scope="module")
def program(tmp_path_factory: pytest.TempPathFactory) -> Iterator[Program]:
    started = Program(tmp_path_factory.mktemp("action-library-home"))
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
def folder(program: Program) -> Path:
    """The Action Library folder of the test home, emptied of the last test's files."""
    paths = need(program, "test.paths")
    assert "actionLibrary" in paths, f"test.paths names no actionLibrary folder: {sorted(paths)}"
    path = Path(paths["actionLibrary"])
    path.mkdir(parents=True, exist_ok=True)
    for old in path.glob("*.gflow"):
        old.unlink()
    return path


# -- small helpers --------------------------------------------------------------


def flow_file(folder: Path, name: str, *, origin: str = "imported", level: str = "simple",
              description: str = "", saved: int = SAVED) -> Path:
    """A flow of one Tempo box with one open end, as the folder keeps it (A's `.gflow`)."""
    text = (
        '<?xml version="1.0" ?><gremlin-flow format="1" program="2.0.7">'
        f"<name>{name}</name><description>{description}</description><level>{level}</level>"
        f"<origin>{origin}</origin><saved>{saved}</saved>"
        '<open-end n="1" to="b1"/><boxes>'
        '<action id="b1" type="tempo"><property type="float"><name>threshold</name><value>0.5</value></property>'
        '<property type="string"><name>activate-on</name><value>release</value></property></action>'
        "</boxes></gremlin-flow>"
    )
    path = folder / f"{name}.gflow"
    path.write_text(text, encoding="utf-8")
    return path


def shown_title(ui: Ui, part: str) -> str | None:
    found = [t for t in ui.shown_titles() if part in t]
    return found[0] if found else None


def open_library(ui: Ui) -> str:
    """`window.open {id: tools.actionLibrary}` and the shown title (13 S162: no arguments)."""
    ui.call("window.open", id="tools.actionLibrary")
    deadline = time.monotonic() + WAIT_S
    while True:
        title = shown_title(ui, LIBRARY)
        if title is not None:
            return title
        assert time.monotonic() < deadline, "no shown Action Library window"
        time.sleep(POLL_S)


def shows(ui: Ui, title: str, text: str) -> None:
    ui.wait_for(title, text=text)


def gone(ui: Ui, title: str, text: str) -> None:
    ui.wait(title, lambda items: not any(text in str(i.get("text", "")) for i in items), f"'{text}' to leave the list")


def errors_of(call: Any, *args: Any, **kw: Any) -> ctl.CallError:  # noqa: ANN401
    with pytest.raises(ctl.CallError) as caught:
        call(*args, **kw)
    return caught.value


# -- the ways in (no window needed) ----------------------------------------------


def test_the_action_library_is_a_menu_command_after_the_flow_editor(program: Program) -> None:
    """16 S143; 01 S258; 13 S162: Tools > Mapping lists Action Library right after Binding Flow Editor, with no
    "..." and no arguments. Fails on a build before this batch: the command does not exist."""
    commands = [c for c in need(program, "commands")["commands"] if c.get("group", "").endswith("Mapping")]
    ids = [c["id"] for c in commands]
    assert "tools.actionLibrary" in ids, ids
    assert ids.index("tools.actionLibrary") == ids.index("tools.bindingFlowEditor") + 1, ids
    row = next(c for c in commands if c["id"] == "tools.actionLibrary")
    assert row["text"] == "Action Library" and row.get("window") is True
    assert not row.get("optional"), row


@pytest.mark.parametrize("word", ["library", "flow", "connection"])
def test_the_palette_finds_the_action_library_by_its_words(program: Program, ui: Ui, word: str) -> None:
    """16 S144: the Command Palette finds Action Library by name and by "flow", "connection" and "library".
    Fails on a build before this batch: no such command to find."""
    main = str(need(program, "window.list")[0]["title"])
    need(program, "command.run", id="view.palette")
    ui.wait_for(main, stable=True)
    wtools.key(ui, main, " ".join(word))
    ui.wait_for(main, stable=True)
    rows = ui.popup_texts()
    wtools.key(ui, main, "Escape")
    assert any("Action Library" in r for r in rows), (word, rows)


# -- the window ------------------------------------------------------------------


@waiting_for_libwin
def test_one_window_opens_again_and_raises_it(ui: Ui, folder: Path) -> None:
    """16 S151: Tools > Mapping and window.open show one window, and opening it again shows the same one.
    Fails on a build before this batch: window.open refuses tools.actionLibrary."""
    title = open_library(ui)
    again = open_library(ui)
    assert again == title
    assert len([t for t in ui.shown_titles() if LIBRARY in t]) == 1


@waiting_for_libwin
def test_a_file_put_there_by_hand_shows_after_focus(ui: Ui, folder: Path) -> None:
    """16 S170: the window reads the folder again when it gets focus (here: opened again). Fails before this
    batch: no window."""
    title = open_library(ui)
    flow_file(folder, "Hand placed")
    open_library(ui)
    shows(ui, title, "Hand placed")


@waiting_for_libwin
def test_find_show_level_and_fits_narrow_the_list(ui: Ui, folder: Path) -> None:
    """16 S152, S153, S168: Find over the name and the description, Level over flows, Fits over the kind of
    control a flow starts from (the Tempo flow is a button flow; the `fits` values "any", "button", "axis" are
    not yet declared by LIBWIN: check them at the merge). Fails before this batch."""
    flow_file(folder, "Quiet toggle", level="simple", description="Switches a light")
    flow_file(folder, "Busy repeater", level="advanced", description="Repeats a key")
    title = open_library(ui)
    shows(ui, title, "Quiet toggle")
    ui.act(LIBRARY, "actionLibrary.filter", find="repeats")
    shows(ui, title, "Busy repeater")
    gone(ui, title, "Quiet toggle")
    ui.act(LIBRARY, "actionLibrary.filter", find="")
    ui.act(LIBRARY, "actionLibrary.filter", level="simple")
    gone(ui, title, "Busy repeater")
    shows(ui, title, "Quiet toggle")
    ui.act(LIBRARY, "actionLibrary.filter", level="any", fits="axis")
    gone(ui, title, "Quiet toggle")  # a button flow does not fit an axis
    ui.act(LIBRARY, "actionLibrary.filter", fits="button")
    shows(ui, title, "Quiet toggle")
    ui.act(LIBRARY, "actionLibrary.filter", fits="any")


@waiting_for_libwin
def test_show_and_level_are_kept_and_find_is_not(ui: Ui, folder: Path) -> None:
    """01 S262, 16 S155: Show and Level come back at the next opening, Find is empty. Fails before this batch."""
    flow_file(folder, "Quiet toggle", level="simple")
    flow_file(folder, "Busy repeater", level="advanced")
    flow_file(folder, "Plain repeater", level="simple")  # no "toggle": only an empty Find shows it
    title = open_library(ui)
    ui.act(LIBRARY, "actionLibrary.filter", show="flows", level="simple", find="toggle")
    shows(ui, title, "Quiet toggle")  # a positive wait: the list is read, so the two gone checks mean something
    gone(ui, title, "Busy repeater")
    gone(ui, title, "Plain repeater")
    ui.close(title)
    ui.wait_for(title, gone=True)
    title = open_library(ui)
    shows(ui, title, "Quiet toggle")
    gone(ui, title, "Busy repeater")  # Level Simple was kept
    gone(ui, title, "Plain actions")  # Show Flows was kept
    shows(ui, title, "Plain repeater")  # Find came back empty
    ui.act(LIBRARY, "actionLibrary.filter", show="all", level="any")  # leave the memory as it was


@waiting_for_libwin
def test_fits_starts_as_the_editors_shown_control_and_is_not_kept(ui: Ui, folder: Path) -> None:
    """16 S155: Fits starts as the kind of the one control the Binding Flow Editor shows, else as any control,
    and is not kept. Fails before this batch. The control name "axis 1" and the editor's title are guesses to
    check against the built program at the merge."""
    flow_file(folder, "Quiet toggle", level="simple")  # a button flow
    ui.call("window.open", id="tools.bindingFlowEditor", args={"device": STICK_ID, "control": "axis 1"})
    ui.wait_for(EDITOR, stable=True)
    title = open_library(ui)
    # A positive wait first, so the gone check below can't pass on a list not yet read: Plain actions has
    # rows that fit an axis (a guess to check against the built program at the merge, like the names above).
    shows(ui, title, "Plain actions")
    gone(ui, title, "Quiet toggle")  # Fits started as an axis
    ui.close(title)
    ui.wait_for(title, gone=True)
    ui.close(shown_title(ui, EDITOR) or EDITOR)
    title = open_library(ui)
    shows(ui, title, "Quiet toggle")  # no editor shown: any control, and the axis was not kept


@waiting_for_libwin
def test_select_shows_the_facts_line(ui: Ui, folder: Path) -> None:
    """16 S162: the details open with the facts line. Fails before this batch."""
    flow_file(folder, "Quiet toggle", origin="imported", description="Switches a light")
    title = open_library(ui)
    ui.act(LIBRARY, "actionLibrary.select", row="Quiet toggle")
    shows(ui, title, "Imported \u00b7 Simple")
    shows(ui, title, "a flow of 1 box with 1 open end")
    shows(ui, title, "Switches a light")


@waiting_for_libwin
def test_rename_describe_duplicate_and_delete(ui: Ui, folder: Path) -> None:
    """16 S172-S174: rename an Imported item, describe it, duplicate it (the copy is selected), delete it
    after the question. Fails before this batch."""
    path = flow_file(folder, "Quiet toggle", origin="imported")
    title = open_library(ui)
    ui.act(LIBRARY, "actionLibrary.rename", row="Quiet toggle", name="Calm toggle")
    shows(ui, title, "Calm toggle")
    gone(ui, title, "Quiet toggle")
    assert not path.exists(), "the store renames the file"
    ui.act(LIBRARY, "actionLibrary.describe", row="Calm toggle", description="Does nothing loud")
    ui.act(LIBRARY, "actionLibrary.select", row="Calm toggle")
    shows(ui, title, "Does nothing loud")
    copy = ui.act(LIBRARY, "actionLibrary.duplicateToMine", row="Calm toggle")
    assert "Calm toggle (copy)" in str(copy), copy
    shows(ui, title, "Calm toggle (copy)")
    asked = ui.act(LIBRARY, "actionLibrary.delete", row="Calm toggle (copy)")
    assert asked.get("ran") is True and "Delete Calm toggle (copy)?" in str(asked.get("asked")), asked
    assert len(list(folder.glob("*.gflow"))) == 2, "nothing is deleted before the answer"
    ui.act(LIBRARY, "actionLibrary.delete", row="Calm toggle (copy)", confirm=True)
    gone(ui, title, "Calm toggle (copy)")
    assert len(list(folder.glob("*.gflow"))) == 1


@waiting_for_libwin
def test_a_name_in_mine_and_imported_is_bad_args_naming_both_keys(ui: Ui, folder: Path) -> None:
    """16 S210, 13 S124: a shown name two rows share is refused with bad_args that lists their keys. Fails
    before this batch: select is not_found."""
    mine = flow_file(folder, "Twin", origin="mine")
    mine.rename(folder / "Twin mine.gflow")
    flow_file(folder, "Twin", origin="imported")
    open_library(ui)
    error = errors_of(ui.act, LIBRARY, "actionLibrary.select", row="Twin")
    assert error.code == "bad_args", error
    assert str(error).count("file:") >= 2, error


@waiting_for_libwin
def test_the_work_goes_on_while_the_profile_runs(program: Program, ui: Ui, folder: Path) -> None:
    """16 S175: nothing in the window is greyed by a running profile (Use in Flow Editor is D2's). Fails
    before this batch."""
    flow_file(folder, "Quiet toggle", origin="imported")
    open_library(ui)
    need(program, "run.start")
    done = ui.act(LIBRARY, "actionLibrary.rename", row="Quiet toggle", name="Calm toggle")
    assert done.get("ran") is True, done
    assert RUNNING not in str(done)
    ui.act(LIBRARY, "actionLibrary.filter", find="Calm")


@waiting_for_libwin
def test_the_item_menu_opens_with_the_menu_key_and_shift_f10_and_delete_asks(ui: Ui, folder: Path) -> None:
    """16 S171, S201: the Menu key and Shift+F10 open the item menu, Delete asks. Fails before this batch."""
    flow_file(folder, "Quiet toggle", origin="imported")
    title = open_library(ui)
    ui.act(LIBRARY, "actionLibrary.select", row="Quiet toggle")
    for keys in ("Menu", "Shift+F10"):
        wtools.key(ui, title, keys)
        ui.wait_for(title, stable=True)
        rows = ui.popup_texts()
        flat = [r.replace("\u2026", "...") for r in rows]
        assert "Duplicate to Mine" in flat and "Export Flow..." in flat, rows
        wtools.key(ui, title, "Escape")
    wtools.key(ui, title, "Delete")
    ui.wait_for(title, stable=True)
    assert any("Delete Quiet toggle?" in str(p) for p in ui.popups()) or any(
        "Delete Quiet toggle?" in t for t in ui.popup_texts()
    )
    assert len(list(folder.glob("*.gflow"))) == 1, "the question comes first"


@waiting_for_libpanel
def test_i_on_a_panel_row_opens_the_window_on_that_row(program: Program, ui: Ui, folder: Path) -> None:
    """16 S161: flowEditor.library.open {row} opens the window with that row selected. Fails before this
    batch: the id does not exist."""
    flow_file(folder, "Quiet toggle", origin="imported", description="Switches a light")
    ui.call("window.open", id="tools.bindingFlowEditor", args={"device": STICK_ID, "control": "button 1"})
    ui.act("flowEditor", "flowEditor.library.open", row="Quiet toggle")
    title = shown_title(ui, LIBRARY)
    assert title is not None
    shows(ui, title, "Switches a light")
