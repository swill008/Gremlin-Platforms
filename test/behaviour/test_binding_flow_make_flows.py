# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""Binding Flow, stage 2, making flows end to end (group C-UI; Spec: 16 S177-S187 and 13 S178).

The program in test mode on a test copy, driven only through the control API: the Binding Flow
Editor is opened as in `test_binding_flow.py`, a Tempo with two boxes is built, and Save as Flow,
Import Flow and Export Flow are run as `flowEditor.flow.save`, `.import` and `.export`. The Action
Library folder is read from `test.paths` (`actionLibrary`). Nothing here imports the program's code.

Every test fails on a build from before stage 2: `flowEditor.flow.*` is declared by no window, so
`act` answers `not_found` (as `test_binding_flow.py` says of its own ids).

Not here yet, by the contract (C 5.3): the export of a built-in (it needs group E's starter set,
so it is written at E's merge, not skipped), and the panel's parts (the new row selected, the
Mine heading menu, the drop on Mine), which need group B's panel and group D's drag.
"""

from __future__ import annotations

import re
import xml.etree.ElementTree as ET
from pathlib import Path
from typing import Any

import mcp_ctl_client as ctl  # pyright: ignore[reportMissingImports]
import pytest
from parity_ui.harness import Ui, need

from .harness import PROFILES, STICK_ID, Program
from .test_binding_flow import (  # noqa: F401  (the fixtures of the stage 1 file)
    RUNNING,
    build_tempo,
    control,
    editor_title,
    graph,
    profile,
    program,
    start,
    ui,
)

SELECT_FIRST = "Select boxes first."
RUN_UNDER_HOME = r"tools\x.exe"  # a program in the user's folder (the test home), 16 S182


def library_folder(program: Program) -> Path:
    """The Action Library folder of the test home (`test.paths`, A 4)."""
    paths = need(program, "test.paths")
    assert "actionLibrary" in paths, f"test.paths has no actionLibrary: {sorted(paths)}"
    return Path(paths["actionLibrary"])


def flow_names(folder: Path) -> list[str]:
    """The names inside the folder's `.gflow` files, in file name order."""
    names: list[str] = []
    for file in sorted(folder.glob("*.gflow")):
        found = re.search(r"<name>([^<]*)</name>", file.read_text(encoding="utf-8"))
        assert found, f"{file.name} has no name"
        names.append(found.group(1))
    return names


def select(ui: Ui, boxes: list[str]) -> None:
    for index, box in enumerate(boxes):
        answer = ui.act(editor_title(ui), "flowEditor.select.box", box=box, add=index > 0)
        assert answer.get("ran") is True, answer


def save_action(ui: Ui) -> dict[str, Any]:
    listed = [a for a in ui.actions(editor_title(ui)) if a["id"] == "flowEditor.flow.save"]
    assert listed, "flowEditor.flow.save is not declared"
    return listed[0]


def three_boxes(ui: Ui, program: Program, start: str) -> list[str]:
    tempo, short, long = build_tempo(ui, program, start)
    boxes = [tempo, short, long]
    select(ui, boxes)
    return boxes


def history_count(program: Program) -> int:
    return len(need(program, "history.list", area="profile")["entries"])


def test_save_as_flow_puts_the_selected_boxes_in_mine_and_changes_nothing(
    ui: Ui, program: Program, start: str
) -> None:
    """16 S178-S180, 13 S178: `flowEditor.flow.save {name}` saves the selected boxes at once, with
    no box; one new `.gflow` file; the binding, the changed mark and History are as they were.
    Fails before stage 2: `act` of `flowEditor.flow.save` is `not_found`."""
    three_boxes(ui, program, start)
    folder = library_folder(program)
    names_before = flow_names(folder)
    graph_before = graph(program, start)
    unsaved = need(program, "state")["unsaved"]
    history = history_count(program)

    answer = ui.act(editor_title(ui), "flowEditor.flow.save", name="Short long")
    assert answer["ran"] is True, answer
    assert answer["result"]["item"]["name"] == "Short long", answer
    assert len(flow_names(folder)) == len(names_before) + 1
    assert "Short long" in flow_names(folder)
    assert graph(program, start) == graph_before
    assert need(program, "state")["unsaved"] == unsaved
    assert history_count(program) == history


def test_save_as_flow_works_while_the_profile_runs(
    ui: Ui, program: Program, start: str
) -> None:
    """16 S177, 13 S175: Save as Flow changes nothing in the profile, so it works while the
    profile runs, and `flowEditor.box.add` is refused meanwhile. Fails before stage 2: no id."""
    three_boxes(ui, program, start)
    need(program, "run.start")
    refused = ui.act(editor_title(ui), "flowEditor.box.add", kind="map-to-vjoy")
    assert refused == {"ran": False, "reason": RUNNING}, refused
    folder = library_folder(program)
    before = len(flow_names(folder))
    answer = ui.act(editor_title(ui), "flowEditor.flow.save", name="Saved while running")
    assert answer["ran"] is True, answer
    assert len(flow_names(folder)) == before + 1
    need(program, "run.stop")


def test_save_as_flow_is_greyed_with_select_boxes_first(
    ui: Ui, program: Program, start: str
) -> None:
    """16 S177, 13 S121: with only the control selected `action.list` gives Save as Flow
    `enabled: false` and the reason; with a box selected it is enabled. Fails before stage 2:
    the id is not in the list."""
    select(ui, [start])
    action = save_action(ui)
    assert action["enabled"] is False, action
    assert action.get("reason") == SELECT_FIRST, action
    boxes = three_boxes(ui, program, start)
    assert boxes
    assert save_action(ui)["enabled"] is True
    refused = ui.act(editor_title(ui), "flowEditor.select.none")
    assert refused["ran"] is True
    answer = ui.act(editor_title(ui), "flowEditor.flow.save", name="Nothing selected")
    assert answer == {"ran": False, "reason": SELECT_FIRST}, answer


def test_without_a_name_the_box_opens_and_its_save_saves(
    ui: Ui, program: Program, start: str
) -> None:
    """16 S178, 13 S117, S178: `flowEditor.flow.save {}` opens the Save as Flow box, which
    declares `message.save` and `message.cancel`; `message.save {name}` saves; an empty name is
    `bad_args` with the sentence. Fails before stage 2: the id is `not_found`."""
    three_boxes(ui, program, start)
    folder = library_folder(program)
    before = len(flow_names(folder))
    assert ui.act(editor_title(ui), "flowEditor.flow.save")["ran"] is True
    ids = {a["id"] for a in ui.actions(editor_title(ui))}
    assert {"message.save", "message.cancel"} <= ids, ids
    # Contract C 3.8: the box's message.save is `bad_args` "A flow needs a name." when Name ends
    # empty (a call error, not {ran: false}); the box stays open.
    with pytest.raises(ctl.CallError) as blank:
        ui.act(editor_title(ui), "message.save", name="  ")
    assert blank.value.code == "bad_args", blank.value.code
    assert "A flow needs a name." in str(blank.value), str(blank.value)
    answer = ui.act(editor_title(ui), "message.save", name="Mine one", level="simple")
    assert answer["ran"] is True, answer
    assert len(flow_names(folder)) == before + 1
    assert "Mine one" in flow_names(folder)
    ids = {a["id"] for a in ui.actions(editor_title(ui))}
    assert "message.save" not in ids, "the box closed"


def test_a_taken_name_asks_and_keep_both_and_replace_answer_it(
    ui: Ui, program: Program, start: str
) -> None:
    """16 S183: a name Mine holds answers `asked`; `message.discard` (Keep Both) saves
    "<name> (2)"; the same again with `message.yes` (Replace) keeps one file. Fails before stage 2:
    the id is `not_found`."""
    three_boxes(ui, program, start)
    folder = library_folder(program)
    assert ui.act(editor_title(ui), "flowEditor.flow.save", name="Taken")["ran"] is True
    count = len(flow_names(folder))
    asked = ui.act(editor_title(ui), "flowEditor.flow.save", name="Taken")
    assert asked.get("asked") == "A flow called Taken is already in Mine.", asked
    assert len(flow_names(folder)) == count, "asking saves nothing"
    assert ui.act(editor_title(ui), "message.discard")["ran"] is True
    # The box's answer runs once the question has closed (DismissibleDialog's Qt.callLater), after
    # message.discard has answered: the saved row showing in the panel is the sign it ran.
    ui.wait_for(editor_title(ui), text="Taken (2)")
    assert "Taken (2)" in flow_names(folder)
    assert len(flow_names(folder)) == count + 1
    asked = ui.act(editor_title(ui), "flowEditor.flow.save", name="Taken")
    assert asked.get("asked") == "A flow called Taken is already in Mine.", asked
    assert ui.act(editor_title(ui), "message.yes")["ran"] is True
    assert len(flow_names(folder)) == count + 1, "Replace adds no file"
    asked = ui.act(editor_title(ui), "flowEditor.flow.save", name="Taken")
    assert asked.get("asked"), asked
    assert ui.act(editor_title(ui), "message.cancel")["ran"] is True
    # Cancel is back to the box (C-Q7 a): it declares message.save again.
    ids = {a["id"] for a in ui.actions(editor_title(ui))}
    assert "message.save" in ids, ids
    assert ui.act(editor_title(ui), "message.cancel")["ran"] is True
    assert len(flow_names(folder)) == count + 1


def test_export_then_import_brings_the_flow_into_imported(
    ui: Ui, program: Program, start: str, tmp_path: Path
) -> None:
    """16 S184, S185: `flowEditor.flow.export {item, path}` writes the flow with no `<origin>`;
    `flowEditor.flow.import {path}` brings it back as an Imported item; the name Mine holds gets
    "(2)". Fails before stage 2: the ids are `not_found`."""
    three_boxes(ui, program, start)
    folder = library_folder(program)
    assert ui.act(editor_title(ui), "flowEditor.flow.save", name="Round trip")["ran"] is True
    target = tmp_path / "Round trip.gflow"
    exported = ui.act(
        editor_title(ui), "flowEditor.flow.export", item="Round trip", path=str(target)
    )
    assert exported["ran"] is True, exported
    assert Path(exported["result"]["path"]) == target
    assert "<origin" not in target.read_text(encoding="utf-8")
    before = len(flow_names(folder))
    imported = ui.act(editor_title(ui), "flowEditor.flow.import", path=str(target))
    assert imported["ran"] is True, imported
    assert imported["result"]["added"] == ["Round trip (2)"], imported
    assert len(flow_names(folder)) == before + 1


def test_a_damaged_file_and_a_zip_are_named_and_nothing_is_added(
    ui: Ui, program: Program, start: str, tmp_path: Path
) -> None:
    """16 S186, S187: a damaged `.gflow` and a `.zip` each answer their sentence and add nothing;
    the message that opens is closed with `message.ok`. Fails before stage 2: `not_found`."""
    folder = library_folder(program)
    before = flow_names(folder)
    broken = tmp_path / "broken.gflow"
    broken.write_text("this is not a flow", encoding="utf-8")
    zipped = tmp_path / "x.zip"
    zipped.write_bytes(b"PK")
    answer = ui.act(editor_title(ui), "flowEditor.flow.import", path=str(broken))
    assert answer["ran"] is False, answer
    assert answer["reason"].startswith("broken.gflow can't be imported: "), answer
    assert ui.act(editor_title(ui), "message.ok")["ran"] is True
    answer = ui.act(editor_title(ui), "flowEditor.flow.import", path=str(zipped))
    assert answer == {"ran": False, "reason": "x.zip: Only .gflow files can be added here."}, answer
    assert ui.act(editor_title(ui), "message.ok")["ran"] is True
    assert flow_names(folder) == before


def run_path(program: Program) -> str:
    """The Run Command's program: a file in the user's folder, which is the test home here (the
    folder a flow must not name, contract A 3.3 step 4)."""
    return str(Path(need(program, "test.paths")["home"]) / RUN_UNDER_HOME)


@pytest.fixture
def run_profile(program: Program, tmp_path: Path) -> Path:
    """The test profile with a Run Command box on Button 2's binding (its path is a program on
    the user's PC, which a flow must keep unlinked, 16 S182)."""
    text = (PROFILES / "amore_load_profile.xml").read_text(encoding="utf-8")
    text = text.replace(
        '<connect id="212a33f4-90eb-89d3-9afe-06a7137497f3" to="43ada960-c951-50c4-ba4c-7ce5cf2baa70"/>',
        '<connect id="212a33f4-90eb-89d3-9afe-06a7137497f3" to="43ada960-c951-50c4-ba4c-7ce5cf2baa70"/>'
        '<connect id="c-run" to="rc1"/>',
    )
    text = text.replace(
        "</library>",
        '<action id="rc1" type="run-command"><property type="string"><name>executable</name>'
        f"<value>{run_path(program)}</value></property></action></library>",
    )
    path = tmp_path / "Run Command.xml"
    path.write_text(text, encoding="utf-8")
    need(program, "run.stop")
    if need(program, "state").get("unsaved"):
        need(program, "profile.save")
    need(program, "profile.load", path=str(path))
    return path


def test_a_run_command_flow_is_saved_unlinked(
    ui: Ui, program: Program, run_profile: Path
) -> None:
    """16 S182: the saved file's Run Command path waits to be linked (`<unlinked>`, written
    escaped in the XML) and loses the user's folder (`<user>`, contract A 3.3 step 4): never a
    link to a program. Fails before stage 2: `flowEditor.flow.save` is `not_found`."""
    ui.call(
        "window.open",
        id="tools.bindingFlowEditor",
        args={"device": STICK_ID, "control": "button 2", "mode": str(need(program, "state")["mode"])},
    )
    folder = library_folder(program)
    select(ui, ["rc1"])
    answer = ui.act(editor_title(ui), "flowEditor.flow.save", name="Run it")
    assert answer["ran"] is True, answer
    kept = next(f for f in folder.glob("*.gflow") if "<name>Run it</name>" in f.read_text("utf-8"))
    text = kept.read_text(encoding="utf-8")
    values = [
        p.findtext("value")
        for p in ET.fromstring(text).iter("property")
        if p.findtext("name") == "executable"
    ]
    assert values == ["<unlinked><user>\\" + RUN_UNDER_HOME], text
    assert run_path(program) not in text, text
