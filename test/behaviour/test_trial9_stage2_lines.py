# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""Trial 9's Stage 2 lines (G3, G5, G7, G8, G12, G17 of review/TRIAL9-WHAT-TO-CHECK.md)
that the control API can drive and no e2e test had yet (e2e3c, part 2).

The program in test mode on a test copy, driven only through the control API and the
declared ids (`flowEditor.*` of `qml/flow_actions.js` and `flow_insert_actions.js`,
`actionLibrary.*` of the Action Library window). Nothing here imports the program's
code. The chart is read through the one seam `chart()` (`window.read`'s `flowEditor`
key, merged at de823f331).

  G3  a central box has a world place of its own and is drawn at the same spot whether
      the chart shows everything or one control; `box.move` of a gate joined into a
      central box is refused with "That gate is part of a central box." (NOT YET
      MERGED).
  G5  a box shared by two bindings says "Shared with ..." in its settings.
  G7  the nine built-in flows are listed, read-only, with the four detail sections;
      each one inserts and one Undo takes the insert back.
  G8  asking for a built-in's file or editing it is refused with the two sentences the
      CORRECTED line gives ("Built-in items are read-only." / "A built-in flow is part
      of the program, so it has no file.").
  G12 inserting a second copy of a flow opens "Before you insert ..." (its output is in
      use), Cancel adds nothing, OK adds the boxes, and one Undo takes them all back.
  G17 profile.save refuses a profile with unfinished boxes and names them;
      `without_unfinished` saves without them; program.exit {save:true} asks first.

Needs:
- NOT YET MERGED (box/ctl-gatemove 2a33f8177, not in de823f331):
  `test_a_gate_joined_into_a_central_box_cannot_be_moved` (the refusal words are
  WORDS-T9b row 15). Everything else is on the base.
- The corrected lines: G7's name is "Axis curve (gentle center)" (not "Axis curve:
  gentle center"); G8's menu rows are per kind (Mine/Imported six rows, built-in two,
  the docked panel adds Use in Flow Editor) and the rows that cannot apply are LEFT OUT,
  not greyed: the menu is QML (not read here), the two sentences are the API's.

Not drivable (a person or QML, with the reason, in coverage.md): G6 menu path, G8's menu
rows, G13/G14 drags and the panel's looks, G15 Help chapter.
"""

from __future__ import annotations

import json
import re
import time
from collections.abc import Iterator
from pathlib import Path
from typing import Any

import mcp_ctl_client as ctl  # pyright: ignore[reportMissingImports]
import pytest
from parity_ui.harness import POLL_S, WAIT_S, Item, Ui, exit_program, need

from .harness import STICK_ID, AnotherCopyOpen, Program

EDITOR = "Binding Flow Editor"
LIBRARY = "Action Library"

BUILT_IN_FLOWS = [  # core/src/action_library/starter/*.gflow `<name>`, G7 (corrected)
    "Toggle on press",
    "Short / long press",
    "Double tap for a second button",
    "Hold to repeat a key",
    "Mode shift",
    "Cycle through modes",
    "Axis curve (gentle center)",
    "Throttle detents",
    "Two-stage trigger",
]
SECTIONS = [  # ui/src/action_library_window/details.rs
    "What it does",
    "Where to use it",
    "How it flows",
    "Settings you'll want to change",
]
READ_ONLY = "Built-in items are read-only."  # runs.rs READ_ONLY
NO_FILE = "A built-in flow is part of the program, so it has no file."  # runs.rs
JOINED_GATE = "That gate is part of a central box."  # WORDS-T9b row 15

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

JOINED = BASE.replace(
    "</profile>",
    '<flow-layout><central-box id="j-mode" mode="Default" gate="mode"/>'
    "</flow-layout></profile>",
)


# -- fixtures -----------------------------------------------------------------


@pytest.fixture(scope="module")
def program(tmp_path_factory: pytest.TempPathFactory) -> Iterator[Program]:
    started = Program(tmp_path_factory.mktemp("trial9-stage2-lines-home"))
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


def load_text(program: Program, path: Path, text: str) -> Path:
    path.write_text(text, encoding="utf-8")
    need(program, "run.stop")
    if need(program, "state").get("unsaved"):
        try:
            need(program, "profile.save")
        except ctl.CallError:
            # A test left an unfinished box (G17): save without it, as discarding.
            need(program, "profile.save", without_unfinished=True)
    need(program, "profile.load", path=str(path))
    return path


@pytest.fixture
def base(program: Program, tmp_path: Path) -> Path:
    return load_text(program, tmp_path / "Trial9 Stage2.xml", BASE)


def add_binding(
    program: Program, number: int, out: int, action: str = "map-to-vjoy"
) -> str:
    """A binding of the stick's button `number` -> vJoy 1 button `out`; the box's id.
    The outputs used here are 20 and up: the built-in flows send vJoy 1 Buttons 1-2."""
    made = need(
        program,
        "bindings.add",
        device=STICK_ID,
        input={"type": "button", "id": number},
        mode="Default",
        action={
            "type": action,
            "settings": {"vjoy-device-id": 1, "vjoy-input-id": out},
        },
    )
    return str(made["box"])


def starts_of(program: Program, number: int) -> list[str]:
    rows = need(
        program,
        "bindings.list",
        device=STICK_ID,
        input={"type": "button", "id": number},
    )["bindings"]
    return [str(r["id"]) for r in rows]


# -- reading ------------------------------------------------------------------


def editor_title(ui: Ui) -> str:
    deadline = time.monotonic() + WAIT_S
    while True:
        found = [t for t in ui.shown_titles() if EDITOR in t]
        if found:
            return found[0]
        assert time.monotonic() < deadline, f"no shown window titled '{EDITOR}'"
        time.sleep(POLL_S)


def open_editor(ui: Ui, number: int = 1) -> str:
    ui.call(
        "window.open",
        id="tools.bindingFlowEditor",
        args={"device": STICK_ID, "control": f"button {number}", "mode": "Default"},
    )
    title = editor_title(ui)
    ui.act(title, "flowEditor.show.everything")
    return title


def chart(ui: Ui, title: str) -> dict[str, Any]:
    data = ui.call("window.read", window=title)["flowEditor"]
    return dict(json.loads(data) if isinstance(data, str) else data)


def central_of(c: dict[str, Any]) -> list[dict[str, Any]]:
    """The central boxes: top level (no bands) or in the lanes (bands)."""
    if "central" in c:
        return list(c["central"])
    return [g for lane in c["lanes"] for g in lane.get("central", [])]


def bindings_of(c: dict[str, Any]) -> list[dict[str, Any]]:
    if "bindings" in c:
        return list(c["bindings"])
    return [b for lane in c["lanes"] for b in lane["bindings"]]


def texts_of(ui: Ui, title: str) -> list[str]:
    rows: list[Item] = ui.call("window.read", window=title)["items"]
    return [str(r.get("text", "")) for r in rows]


def wait_text(ui: Ui, title: str, pattern: str) -> str:
    """The first shown text matching the regex `pattern` (bounded wait)."""
    deadline = time.monotonic() + WAIT_S
    while True:
        for text in texts_of(ui, title):
            if re.search(pattern, text):
                return text
        assert time.monotonic() < deadline, f"{title} never showed /{pattern}/"
        time.sleep(POLL_S)


def ran(ui: Ui, title: str, action: str, **args: Any) -> dict[str, Any]:  # noqa: ANN401
    answer = dict(ui.act(title, action, **args))
    assert answer.get("ran") is True, (action, args, answer)
    return answer


def asked_of(answer: dict[str, Any]) -> str:
    """The question a flow.insert answers when the box Before you insert opens
    (`{ran: true, asked: 'Before you insert "<name>"'}`, flow_insert_open.js)."""
    asked = answer.get("asked") or (answer.get("result") or {}).get("asked") or ""
    return str(asked)


def box_open(ui: Ui, answer: dict[str, Any]) -> bool:
    """The box Before you insert is open: the run's `asked`, else its popup (a QML
    Popup, FlowInsertBefore.qml, read as the other tests read popups)."""
    return asked_of(answer).startswith("Before you insert") or any(
        t.startswith("Before you insert") for t in ui.popup_texts()
    )


def library_title(ui: Ui) -> str:
    ui.call("window.open", id="tools.actionLibrary")
    deadline = time.monotonic() + WAIT_S
    while True:
        found = [t for t in ui.shown_titles() if LIBRARY in t]
        if found:
            return found[0]
        assert time.monotonic() < deadline, f"no shown window titled '{LIBRARY}'"
        time.sleep(POLL_S)


# -- G3 -----------------------------------------------------------------------


def test_g3_a_central_box_keeps_its_own_world_place_in_every_view(
    ui: Ui, program: Program, tmp_path: Path
) -> None:
    """G3 (16 S70; the code: central_json.rs, joined.rs "the same in every view"): two
    bindings of Button 1 joined into one Mode central box; `central.move` puts it at
    (704, 304) and the chart draws it at exactly that point with Show Everything and
    again with Show Only the Picked Control (Button 1), and again after back. Fails on
    a build where the central box is placed per view: the point read back differs."""
    load_text(program, tmp_path / "Central View.xml", JOINED)
    add_binding(program, 1, 21)
    add_binding(program, 1, 22)
    title = open_editor(ui)
    central = central_of(chart(ui, title))
    assert len(central) == 1, f"two paths, one Mode central box: {central}"
    box_id = str(central[0]["id"])
    ran(ui, title, "flowEditor.central.move", central=box_id, x=704, y=304)

    def place() -> tuple[int, int]:
        got = [g for g in central_of(chart(ui, title)) if g["id"] == box_id]
        assert got, f"the central box {box_id} is not drawn"
        return int(got[0]["place"]["x"]), int(got[0]["place"]["y"])

    assert place() == (704, 304)
    ran(
        ui,
        title,
        "flowEditor.show.control",
        device=STICK_ID,
        control="button 1",
        mode="Default",
    )
    assert place() == (704, 304), "one control's view moved the central box"
    ran(ui, title, "flowEditor.show.everything")
    assert place() == (704, 304), "back to everything moved it"


def test_a_gate_joined_into_a_central_box_cannot_be_moved(
    ui: Ui, program: Program, tmp_path: Path
) -> None:
    """G3, the gate-move fix (NOT YET MERGED: box/ctl-gatemove 2a33f8177; WORDS-T9b
    row 15, the code: edits.rs): `box.move` of a path's Mode gate that is joined into
    a central box is refused with "That gate is part of a central box." and nothing
    moves; the central box itself moves with `central.move`. Fails on a build without
    the fix: the move runs (`ran: true`) or the id is `not_found`."""
    load_text(program, tmp_path / "Central Gate.xml", JOINED)
    add_binding(program, 1, 21)
    add_binding(program, 1, 22)
    start = starts_of(program, 1)[0]
    title = open_editor(ui)
    before = json.dumps(central_of(chart(ui, title)), sort_keys=True)
    refused = ui.act(title, "flowEditor.box.move", box=f"{start}/mode", x=100, y=100)
    assert refused == {"ran": False, "reason": JOINED_GATE}, refused
    assert json.dumps(central_of(chart(ui, title)), sort_keys=True) == before


# -- G5 -----------------------------------------------------------------------


def test_g5_a_box_shared_by_two_bindings_says_shared_with_in_its_settings(
    ui: Ui, program: Program, base: Path
) -> None:
    """G5 (05 S62; the code: edits.rs `shared_note`, which leaves out the control the
    box is titled by, unit test tests.rs:731): Button 2's start connected to Button 1's
    Map to vJoy box makes it a shared box; its settings (`box.edit`, titled by Button
    1) say "Shared with <device> Button 2 (Default). OK changes it for every input
    that uses it." (Button 1 is absent) and one edit of it (`bindings.set`) is read
    back by both bindings (one box, reached by both starts). Fails on a build without
    the line: no text matches."""
    shared = add_binding(program, 1, 21)
    add_binding(program, 2, 22)
    one, two = starts_of(program, 1)[0], starts_of(program, 2)[0]
    need(program, "bindings.connect", **{"from": two, "to": shared})
    title = open_editor(ui)
    ran(ui, title, "flowEditor.box.edit", box=shared)
    line = wait_text(ui, title, r"^Shared with .*\. OK changes it for every input")
    assert re.fullmatch(
        r"Shared with .*Button 2 \(Default\)\. "
        r"OK changes it for every input that uses it\.",
        line,
    ), line
    assert "Button 1" not in line, line
    ran(ui, title, "flowEditor.box.cancel")
    need(program, "bindings.set", id=shared, settings={"vjoy-input-id": 23})
    for start in (one, two):
        boxes = need(program, "bindings.get", id=start)["boxes"]
        assert shared in [b["id"] for b in boxes], f"{start} does not reach {shared}"
    c = chart(ui, title)
    assert [b["id"] for b in c["boxes"]].count(shared) == 1, "drawn once, shared"
    assert len(starts_of(program, 1)) == 1 and len(starts_of(program, 2)) == 1
    assert one != two


# -- G7 -----------------------------------------------------------------------


def test_g7_the_nine_built_in_flows_are_listed_read_only_with_four_sections(
    ui: Ui, program: Program, base: Path
) -> None:
    """G7 (E; the CORRECTED name: "Axis curve (gentle center)"; the code: details.rs
    `facts_line`, the four section titles): the Action Library window lists the nine
    built-in names; selecting each shows a facts line that starts "Built-in" and ends
    "read-only", and the four sections What it does, Where to use it, How it flows,
    Settings you'll want to change. Fails on a build before E: a name is missing or a
    section is left out."""
    title = library_title(ui)
    shown = " | ".join(texts_of(ui, title))
    assert re.search(r"Built-in flows \(9\)", shown), shown
    for name in BUILT_IN_FLOWS:
        ran(ui, title, "actionLibrary.select", row=name)
        # The details are of THIS flow: its name is shown beside the facts line (the
        # row's own text is in the list too, so the name must appear twice).
        deadline = time.monotonic() + WAIT_S
        while sum(name == t.strip() for t in texts_of(ui, title)) < 2:
            assert time.monotonic() < deadline, f"the details never named {name}"
            time.sleep(POLL_S)
        facts = wait_text(ui, title, r"^Built-in · .* · read-only$")
        assert facts.startswith("Built-in · ") and facts.endswith(" · read-only"), facts
        deadline = time.monotonic() + WAIT_S
        while True:
            shown_now = texts_of(ui, title)
            missing = [s for s in SECTIONS if not any(s in t for t in shown_now)]
            if not missing:
                break
            assert time.monotonic() < deadline, f"{name}: sections missing: {missing}"
            time.sleep(POLL_S)


def test_g7_each_built_in_flow_inserts_and_one_undo_takes_it_back(
    ui: Ui, program: Program, base: Path
) -> None:
    """G7 / G12 (the code: edits.rs `insert_library_item`, 16 S198): each of the nine
    built-in flows dropped on empty chart makes its boxes (answering the "Before you
    insert" box with OK when a vJoy output is already in use, the flows share vJoy 1's
    first buttons) and ONE Undo takes the whole insert back. Fails on a build before E
    or before D: the name is `not_found`, or the Undo leaves boxes."""
    add_binding(program, 1, 21)
    title = open_editor(ui)
    for index, name in enumerate(BUILT_IN_FLOWS):
        before = len(chart(ui, title)["boxes"])
        answer = ui.act(
            title, "flowEditor.flow.insert", item=name, x=1600 + 8 * index, y=480
        )
        assert answer.get("ran") is True, (name, answer)
        if box_open(ui, answer):
            ran(ui, title, "flowEditor.insert.ok")
        deadline = time.monotonic() + WAIT_S
        while len(chart(ui, title)["boxes"]) == before:
            assert time.monotonic() < deadline, f"{name} added no box"
            time.sleep(POLL_S)
        assert len(chart(ui, title)["boxes"]) > before, name
        ran(ui, title, "flowEditor.undo")
        assert len(chart(ui, title)["boxes"]) == before, f"{name}: one Undo left boxes"


# -- G8 -----------------------------------------------------------------------


def test_g8_a_built_in_cannot_be_renamed_described_deleted_or_shown_in_a_folder(
    ui: Ui, program: Program, base: Path
) -> None:
    """G8 (the CORRECTED line; the code: action_library_window/runs.rs): the API
    answers a built-in flow's Rename, Edit Description and Delete with {ran: false,
    reason: "Built-in items are read-only."} and Show in Folder with "A built-in flow
    is part of the program, so it has no file."; nothing is asked or changed. The
    menu rows themselves (QML) are not read. Fails on a build before E: the built-in
    is renamed or the sentences differ."""
    title = library_title(ui)
    row = "Toggle on press"
    for action, args in (
        ("actionLibrary.rename", {"name": "Other"}),
        ("actionLibrary.describe", {"description": "x"}),
        ("actionLibrary.delete", {}),
    ):
        refused = ui.act(title, action, row=row, **args)
        assert refused == {"ran": False, "reason": READ_ONLY}, (action, refused)
    refused = ui.act(title, "actionLibrary.showInFolder", row=row)
    assert refused == {"ran": False, "reason": NO_FILE}, refused
    assert row in " | ".join(texts_of(ui, title)), "the built-in is still listed"


# -- G12 ----------------------------------------------------------------------


def test_g12_an_output_in_use_asks_before_inserting_and_cancel_adds_nothing(
    ui: Ui, program: Program, base: Path
) -> None:
    """G12 (D; 16 S194; the code: plan.rs `needs_choice`, `title`, `closing`): insert
    "Short / long press" onto Button 1's control box, then again onto Button 2's: the
    second finds vJoy 1 Button 1 and 2 in use, so the box `Before you insert "Short /
    long press"` opens; Cancel adds nothing; the same insert answered with OK adds the
    boxes connected to Button 2 and the box says "One Undo takes the whole insert
    back."; one Undo takes them all back. Fails on a build before D: no box opens or
    Cancel leaves boxes."""
    add_binding(program, 1, 21)
    add_binding(program, 2, 22)
    one, two = starts_of(program, 1)[0], starts_of(program, 2)[0]
    title = open_editor(ui)
    flow = "Short / long press"
    start_boxes = len(chart(ui, title)["boxes"])
    first = ui.act(title, "flowEditor.flow.insert", item=flow, onto=one)
    assert first.get("ran") is True, first
    if box_open(ui, first):
        ran(ui, title, "flowEditor.insert.ok")
    deadline = time.monotonic() + WAIT_S
    while len(chart(ui, title)["boxes"]) == start_boxes:
        assert time.monotonic() < deadline, "the first insert added nothing"
        time.sleep(POLL_S)
    old = {b["id"] for b in chart(ui, title)["boxes"]}
    boxes = len(old)

    asked = ran(ui, title, "flowEditor.flow.insert", item=flow, onto=two)
    assert asked_of(asked) == 'Before you insert "Short / long press"', asked
    deadline = time.monotonic() + WAIT_S
    while True:  # the box's last line, in its popup (or the window's texts)
        shown = [*ui.popup_texts(), *texts_of(ui, title)]
        tail = "One Undo takes the whole insert back."
        closing = [t for t in shown if t.endswith(tail)]
        if closing:
            break
        assert time.monotonic() < deadline, "the box never said One Undo takes it back"
        time.sleep(POLL_S)
    assert closing[0].startswith("Inserting only adds:"), closing
    ran(ui, title, "flowEditor.insert.cancel")
    assert len(chart(ui, title)["boxes"]) == boxes, "Cancel added boxes"

    again = ran(ui, title, "flowEditor.flow.insert", item=flow, onto=two)
    assert asked_of(again) == 'Before you insert "Short / long press"', again
    ran(ui, title, "flowEditor.insert.ok")
    c = chart(ui, title)
    assert len(c["boxes"]) > boxes
    new = [b for b in c["boxes"] if b["id"] not in old]
    tempos = [b["id"] for b in new if b["kind"] == "tempo"]
    assert len(tempos) == 1, "the flow's Tempo box was inserted once"
    assert any(x["from"] == two and x["to"] == tempos[0] for x in c["connections"]), (
        "the inserted Tempo is connected from Button 2"
    )
    ran(ui, title, "flowEditor.undo")
    assert len(chart(ui, title)["boxes"]) == boxes, "one Undo takes the insert back"


# -- G17 ----------------------------------------------------------------------


def unfinished_box(ui: Ui, program: Program) -> None:
    """A Map to Keyboard with no keys on Button 2, made in the editor
    (`binding.add {kind}`): the program keeps it but calls it unfinished (13 S20).
    `bindings.add` can't make one: it refuses an incomplete box when it is made."""
    title = open_editor(ui)
    made = ui.act(
        title,
        "flowEditor.binding.add",
        device=STICK_ID,
        control="button 2",
        mode="Default",
        kind="map-to-keyboard",
    )
    assert made.get("ran") is True, made


def test_g17_profile_save_refuses_unfinished_boxes_and_names_them(
    ui: Ui, program: Program, base: Path
) -> None:
    """G17 (33 a; the code: profile_model/unfinished_ask.rs, 13 S20, S61): a Map to
    Keyboard with no keys is an unfinished box (the program has no way to make a
    Play Sound with no file through `bindings.add`: it refuses it);
    `profile.save` refuses with "1 box isn't
    finished and would be left out: Map to Keyboard in ... Finish it first, or give
    without_unfinished: true to save without it" and writes nothing; with
    `without_unfinished: true` it saves. Fails on a build without 33 a: the save runs
    and the box is dropped without a word."""
    add_binding(program, 1, 21)
    unfinished_box(ui, program)
    before = base.read_bytes()
    try:
        with pytest.raises(ctl.CallError) as refused:
            need(program, "profile.save")
        text = str(refused.value)
        assert "1 box isn't finished and would be left out" in text, text
        assert "Map to Keyboard in Button 2 (Default)" in text, text
        assert "give without_unfinished: true to save without it" in text, text
        assert base.read_bytes() == before, "a refused save wrote the file"
    finally:  # never leave the unfinished box unsaved for the next test
        need(program, "profile.save", without_unfinished=True)
    assert base.read_bytes() != before, "the save without the box wrote nothing"


def test_g17_program_exit_with_save_asks_first_and_the_program_stays(
    ui: Ui, program: Program, base: Path
) -> None:
    """G17: `program.exit {save: true}` with an unfinished box is refused with the same
    question (naming the box) and the program keeps running. Last in the file: on a
    build without 33 a the call would end the program. Fails there. One finished
    box is added first: an unfinished box alone leaves the profile saved, so the
    exit would have nothing to ask about (04 S11/S12)."""
    add_binding(program, 1, 21)
    unfinished_box(ui, program)
    try:
        with pytest.raises(ctl.CallError) as refused:
            need(program, "program.exit", save=True)
        assert "isn't finished and would be left out" in str(refused.value), (
            refused.value
        )
        assert need(program, "state")["mode"], "the program stopped answering"
    finally:
        need(program, "profile.save", without_unfinished=True)
