# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""The user's words, round 2: exact-word guards for the Binding Flow Editor
(WORDS2-E2E; review/WORDS-T9b.md, the user's questions 38 a - 42 a and 43 a).

Each test makes the state that shows one approved sentence and asserts the
sentence EXACTLY (a changed letter fails it). The program runs in test mode on a
test copy and is driven only through the control API: `action.list` (an
action's `text`, `enabled`, `reason`), `action.run` (a refusal's `reason`),
`menu.read` (the Edit menu's Undo row, by its objectName `flowMenuEdit`) and
`window.read` (the status bar's `flowStatusShown` text with `details`; the
top-level `flowEditor` key, the chart JSON, for the mode tag and the chip's
`sub`). Nothing here imports the program's code and no source file is read.

The rows and the questions (WORDS-T9b.md):
  - row 18 (38 a): the mode tag is the mode's name ("Combat"); nothing with one mode.
  - row 27 (39 a): the status bar adds " · <mode> only, other modes dimmed".
  - row 5: Delete's greyed reason "Select a box, a connection or a frame to delete.".
  - row 25 (40 a): "The profile has one mode." (Show Only a Mode's reason).
  - row 10 (the copy rule, questions 20-22 a): "There are no guides.".
  - row 8 (41 a): the grid actions' names "Tell the Grid Settings", "Add a Guide",
    "Move a Guide", "Delete a Guide" and "Grid Size".
  - row 7 (42 a): the Undo step "Clear Guides".
  - row 18/19 (43 a, the user 2026-12-24 17:46 PC clock): the inherited chip's sub is
    "they run Default's paths" (not "... paths above").

Needs (the base is pf9/t9g de823f331: the grid and box/flowread are in it, the
frames, no-bands and mode filter are not):
  - NOT YET BUILT (mode-filter Rust: the contract review/MODEFILTER-CONTRACT.md): the
    ids `flowEditor.show.mode {mode}` and `flowEditor.show.allModes`, the status bar
    clause of 39 a, and the reason of 40 a. Tests `test_status_bar_adds_the_mode_only_clause`
    and `test_one_mode_greys_show_only_a_mode`.
  - NOT YET MERGED (pf9/t9c nbqml b135cea7a, the no-bands chart): `bindings[].tag`
    and `modes[].inherited` in the chart JSON. At de823f331 the chart has `lanes`
    and no `tag`. Tests `test_mode_tag_is_the_modes_name` and the chip test.
  - NOT YET MERGED (nbcore's fix round, 43 a): the chip's `sub` without "above"
    (de823f331 writes "they run Default's paths above"). Test
    `test_the_inherited_chip_says_they_run_the_parents_paths`.
  - NOT YET MERGED (pf9/frames 918c1ba89): Delete's reason with "or a frame" (de823f331
    says "Select a box or a connection to delete."). Test
    `test_delete_is_greyed_with_its_reason`.
  - Merged already at de823f331: the grid action names, "There are no guides." and
    the Undo step "Clear Guides".

Every test fails on a build without its item, the way its docstring says.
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
SHOW_MODE = "flowEditor.show.mode"  # NOT YET BUILT (mode-filter Rust)
SHOW_ALL = "flowEditor.show.allModes"  # NOT YET BUILT (mode-filter Rust)
STATUS_SHOWN = "flowStatusShown"  # the status bar's "what is shown" part

DELETE_REASON = "Select a box, a connection or a frame to delete."  # NOT YET MERGED (frames)
ONE_MODE = "The profile has one mode."  # NOT YET BUILT (mode filter)
NO_GUIDES = "There are no guides."
CLEAR_GUIDES = "Clear Guides"
ONLY_CLAUSE = " · Combat only, other modes dimmed"  # NOT YET BUILT (39 a)
CHIP_SUB = "they run Default's paths"  # NOT YET MERGED (nbcore, 43 a)

# 41 a: the grid actions' names, as the action list gives them.
GRID_NAMES = {
    "flowEditor.grid.snap": "Tell the Grid Settings",
    "flowEditor.guide.add": "Add a Guide",
    "flowEditor.guide.move": "Move a Guide",
    "flowEditor.guide.remove": "Delete a Guide",
    "flowEditor.grid.size": "Grid Size",
}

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


# -- fixtures -----------------------------------------------------------------


@pytest.fixture(scope="module")
def program(tmp_path_factory: pytest.TempPathFactory) -> Iterator[Program]:
    started = Program(tmp_path_factory.mktemp("words2-home"))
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
        # The mode choice is kept program-wide (NOT YET BUILT): end on All Modes.
        for found in [t for t in view.shown_titles() if EDITOR in t]:
            view.act(found, SHOW_ALL)
        need(program, "run.stop")
    finally:
        view.close_all()


def _bind(program: Program, mode: str, button: int) -> None:
    need(
        program,
        "bindings.add",
        device=STICK_ID,
        input={"type": "button", "id": button},
        mode=mode,
        action={
            "type": "map-to-vjoy",
            "settings": {"vjoy-device-id": 1, "vjoy-input-id": button},
        },
    )


def _load(program: Program, path: Path) -> None:
    path.write_text(BASE, encoding="utf-8")
    need(program, "run.stop")
    if need(program, "state").get("unsaved"):
        need(program, "profile.save")
    need(program, "profile.load", path=str(path))


@pytest.fixture
def one_mode(program: Program, tmp_path: Path) -> None:
    """One mode (Default), Button 1 bound."""
    _load(program, tmp_path / "One Mode.xml")
    _bind(program, "Default", 1)
    need(program, "profile.save")


@pytest.fixture
def two_modes(program: Program, tmp_path: Path) -> None:
    """Default (Button 1 and 2) and Combat, a child of Default (Button 3)."""
    _load(program, tmp_path / "Two Modes.xml")
    need(program, "modes.add", name="Combat", parent="Default")
    need(program, "modes.switch", mode="Default", wait=True)
    _bind(program, "Default", 1)
    _bind(program, "Default", 2)
    _bind(program, "Combat", 3)
    need(program, "profile.save")


# -- small helpers ------------------------------------------------------------


def open_editor(ui: Ui) -> str:
    """The editor opened on the stick's Button 1, then Show Everything; its title."""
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
    ui.act(title, "flowEditor.show.everything")
    return title


def chart(ui: Ui, title: str) -> dict[str, Any]:
    """The chart JSON, the `flowEditor` key of window.read (question 35 a, merged)."""
    return dict(ui.call("window.read", window=title)["flowEditor"])


def declared(ui: Ui, title: str) -> dict[str, dict[str, Any]]:
    return {a["id"]: a for a in ui.actions(title)}


def undo_text(program: Program, title: str) -> str:
    """The Edit menu's Undo row ("Undo Clear Guides"; "Undo" with no step)."""
    menus = need(program, "menu.read", window=title, menu="flowMenuEdit")["menus"]
    assert menus, f"no menu flowMenuEdit in {title}"
    return str(menus[0]["items"][0]["text"])


def wait_undo(program: Program, title: str, want: str) -> None:
    deadline = time.monotonic() + WAIT_S
    while True:
        got = undo_text(program, title)
        if got == want:
            return
        assert time.monotonic() < deadline, f"Edit > Undo reads {got!r}, not {want!r}"
        time.sleep(POLL_S)


def status_shown(ui: Ui, title: str) -> str:
    items = ui.call("window.read", window=title, details=True)["items"]
    found = [str(i.get("text", "")) for i in items if i.get("name") == STATUS_SHOWN]
    assert found, f"no {STATUS_SHOWN} item in the status bar"
    return found[0]


def wait_status(ui: Ui, title: str, ok: Any) -> str:  # noqa: ANN401
    deadline = time.monotonic() + WAIT_S
    while True:
        got = status_shown(ui, title)
        if ok(got):
            return got
        assert time.monotonic() < deadline, f"the status bar shows {got!r}"
        time.sleep(POLL_S)


# -- the tests ----------------------------------------------------------------


def test_mode_tag_is_the_modes_name(ui: Ui, two_modes: None) -> None:
    """Row 18, question 38 a: with 2 or more modes every control box's `tag` is
    exactly its mode's name ("Default", "Combat"), not "Mode Combat" and not
    "Mode Combat · inherits from Default"; with one mode it is "". Fails on a
    build with the lane title: no `tag` key (NOT YET MERGED, nbqml b135cea7a),
    or a longer tag text."""
    title = open_editor(ui)
    c = chart(ui, title)
    names = [m["mode"] for m in c["modes"]]
    assert names == ["Default", "Combat"], names
    tags = [(names[b["mode"]], b["tag"]) for b in c["bindings"]]
    assert tags, c["bindings"]
    for mode, tag in tags:
        assert tag == mode, (mode, tag)
    assert {tag for _, tag in tags} == {"Default", "Combat"}, tags


def test_the_mode_tag_is_empty_with_one_mode(ui: Ui, one_mode: None) -> None:
    """Row 18, question 38 a: "nothing with one mode": every `tag` is "". Fails
    on a build that tags always ("Default") or has no `tag` (NOT YET MERGED)."""
    c = chart(ui, open_editor(ui))
    assert c["bindings"], c
    assert [b["tag"] for b in c["bindings"]] == [""] * len(c["bindings"])


def test_the_inherited_chip_says_they_run_the_parents_paths(
    ui: Ui, two_modes: None
) -> None:
    """Row 18/19, question 43 a (the user, 2026-12-24 17:46 PC clock): Combat
    inherits Default's two bindings, so its chip's sub is exactly "they run
    Default's paths", and the chip carries the tag "Combat" (the mode's name).
    Fails on a build that still writes "they run Default's paths above"
    (de823f331; NOT YET MERGED, nbcore's fix round)."""
    c = chart(ui, open_editor(ui))
    combat = [m for m in c["modes"] if m["mode"] == "Combat"]
    assert len(combat) == 1, c["modes"]
    chip = combat[0].get("inherited")
    assert chip is not None, combat[0]
    assert chip["sub"] == CHIP_SUB, chip
    assert chip["tag"] == "Combat", chip


def test_status_bar_adds_the_mode_only_clause(ui: Ui, two_modes: None) -> None:
    """Row 27, question 39 a (NOT YET BUILT, mode-filter Rust): with Combat
    picked in Show Only a Mode the status bar's shown text ends with exactly
    " · Combat only, other modes dimmed"; All Modes takes it away again. Fails
    on a build without the filter: `flowEditor.show.mode` is not declared, so
    the act is refused and the clause never shows."""
    title = open_editor(ui)
    wait_status(ui, title, lambda s: s.startswith("Showing:") and "dimmed" not in s)
    answer = ui.act(title, SHOW_MODE, mode="Combat")
    assert answer.get("ran") is True, answer
    got = wait_status(ui, title, lambda s: s.endswith(ONLY_CLAUSE))
    assert got.count(ONLY_CLAUSE) == 1, got
    answer = ui.act(title, SHOW_ALL)
    assert answer.get("ran") is True, answer
    wait_status(ui, title, lambda s: "only" not in s and "dimmed" not in s)


def test_one_mode_greys_show_only_a_mode(ui: Ui, one_mode: None) -> None:
    """Row 25, question 40 a (NOT YET BUILT, mode filter): with one mode both
    `flowEditor.show.mode` and `flowEditor.show.allModes` are greyed and refuse
    with exactly "The profile has one mode.". Fails on a build without the
    filter: neither id is declared."""
    title = open_editor(ui)
    actions = declared(ui, title)
    for action in (SHOW_MODE, SHOW_ALL):
        entry = actions.get(action)
        assert entry is not None, f"{action} is not declared"
        assert entry.get("enabled") is False, entry
        assert entry.get("reason") == ONE_MODE, entry
    args = {"mode": "Default"}
    refused = ui.act(title, SHOW_MODE, **args)
    assert refused == {"ran": False, "reason": ONE_MODE}, refused


def test_delete_is_greyed_with_its_reason(ui: Ui, one_mode: None) -> None:
    """Row 5: with nothing selected Delete is greyed and refuses with exactly
    "Select a box, a connection or a frame to delete.". Fails on a build without
    frames (NOT YET MERGED, pf9/frames 918c1ba89): the reason is "Select a box or
    a connection to delete.", the sentence of de823f331."""
    title = open_editor(ui)
    entry = declared(ui, title)["flowEditor.delete"]
    assert entry.get("enabled") is False, entry
    assert entry.get("reason") == DELETE_REASON, entry
    refused = ui.act(title, "flowEditor.delete")
    assert refused.get("ran") is False, refused
    assert refused.get("reason") == DELETE_REASON, refused


def test_no_guides_is_the_reason_for_clear_guides(ui: Ui, one_mode: None) -> None:
    """Row 10 (the copy rule, questions 20-22 a): with no guide Clear Guides is
    greyed and refuses with exactly "There are no guides."; after one Add a
    Guide it is enabled with no reason. Fails on a build without the grid: the
    ids `guides.clear` and `guide.add` are not declared."""
    title = open_editor(ui)
    entry = declared(ui, title)["flowEditor.guides.clear"]
    assert entry.get("enabled") is False, entry
    assert entry.get("reason") == NO_GUIDES, entry
    refused = ui.act(title, "flowEditor.guides.clear")
    assert refused.get("ran") is False and refused.get("reason") == NO_GUIDES, refused
    added = ui.act(title, "flowEditor.guide.add", axis="x", at=400)
    assert added.get("ran") is True, added
    deadline = time.monotonic() + WAIT_S
    while declared(ui, title)["flowEditor.guides.clear"].get("enabled") is not True:
        assert time.monotonic() < deadline, "Clear Guides stays greyed with a guide"
        time.sleep(POLL_S)
    ui.act(title, "flowEditor.guides.clear")  # leave the profile as it was


def test_the_grid_actions_have_the_approved_names(ui: Ui, one_mode: None) -> None:
    """Row 8, question 41 a: the action list names the five grid actions exactly
    "Tell the Grid Settings", "Add a Guide", "Move a Guide", "Delete a Guide" and
    "Grid Size" (not "Snap to Grid's grid", not "... a Ruler Guide"). Fails on a
    build with the old texts: `text` differs."""
    title = open_editor(ui)
    actions = declared(ui, title)
    got = {}
    for action in GRID_NAMES:
        assert action in actions, f"{action} is not declared"
        got[action] = actions[action].get("text")
    assert got == GRID_NAMES, got


def test_clear_guides_is_one_undo_step_by_that_name(
    ui: Ui, program: Program, one_mode: None
) -> None:
    """Row 7, question 42 a: Clear Guides is one Undo step and the Edit menu's
    Undo row reads exactly "Undo Clear Guides"; one Undo puts all three guides
    back and the row then reads "Undo Add Guide" (the step before). Fails on a
    build without the step name: the row reads "Undo" or another text."""
    title = open_editor(ui)
    for axis, at in (("x", 120), ("x", 320), ("y", 200)):
        added = ui.act(title, "flowEditor.guide.add", axis=axis, at=at)
        assert added.get("ran") is True, added
    cleared = ui.act(title, "flowEditor.guides.clear")
    assert cleared.get("ran") is True, cleared
    wait_undo(program, title, "Undo " + CLEAR_GUIDES)
    undone = ui.act(title, "flowEditor.undo")
    assert undone.get("ran") is True, undone
    wait_undo(program, title, "Undo Add Guide")
    c = chart(ui, title)
    assert len(c["guides"]["xs"]) + len(c["guides"]["ys"]) == 3, c["guides"]
