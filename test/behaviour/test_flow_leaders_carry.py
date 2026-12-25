# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""Where a leader's look and spines travel, end to end (LEADERS-CARRY-E2E; Spec: 16
S97, S180, S181, S96; to-do 272; the contract `review/leaders/2026-12-25-leaders-
contract.md`, section 2.2 "What travels").

A leader that is a connection keeps its look (shape, weight, colour, outline,
arrowheads) and its spines wherever its `<connect>` travels: Device Pack export and
import (and Restore Import), Save as Flow (and inserting that flow again, where the
spines shift with the boxes), the Library's Swap backup (Make Active of it), and
History (Restore). A loose (free-ended) leader travels only with the whole profile
(file, History snapshot, Restore) and NOT in a Device Pack, a saved flow or the Swap
backup, like frames; a Swap moves it with its binding (D-16-LEADERS-SWAP-BACKUP).

The program in test mode on a test copy, driven only through the control API and the
declared ids; the files the program writes (the .gmap, the .gflow, the profile) are
read from disk. The fixtures and the helpers are those of `test_flow_leaders.py`,
`test_library_swap_backup_places.py` and the Device Pack helpers of `parity_ui`.
Nothing here imports the program's code.

Every test fails on a build before leaders (no `flowEditor.leader.*`, no `leaders` in
the chart). The seams (comma-separated `ids`, the chart's `leaders`) are those of
`test_flow_leaders.py`.
"""

from __future__ import annotations

import json
import re
import xml.etree.ElementTree as ET
import zipfile
from collections.abc import Iterator
from pathlib import Path
from typing import Any

import pytest
from parity_ui import library_helpers as lh
from parity_ui import pack_helpers as ph
from parity_ui.harness import Ui, need

from .harness import STICK, STICK_ID, Program
from .test_flow_leaders import (  # noqa: F401  (the fixtures of the leaders file)
    Rig,
    _box,
    act,
    between,
    chart,
    csv,
    drawn,
    editor_title,
    leader,
    leaders,
    loose_beside,
    ok,
    program,
    rig,
    ui,
)
from .test_library_swap_backup_places import (
    PROFILE as SWAP_PROFILE,
)
from .test_library_swap_backup_places import (
    _add,
    _buttons_of,
    _load,
    known_autosaves,
    make_active_autosave,
    snapped_off,
    swap_backup_key,
    swap_with_other,
)
from .test_library_swap_backup_places import (
    OTHER as SWAP_OTHER,
)
from .test_library_swap_backup_places import (
    open_editor as swap_open_editor,
)

T = ph.TITLE
SPINE = (640, 420)  # a spine put on the leader under test
LOOK = {
    "weight": 25,
    "color": "#ffa500",
    "outline": "dashed",
    "head_start": "none",
    "head_end": "solid",
}


def give_look(ui: Ui, line: str) -> dict[str, Any]:
    """A spine and a full look on `line`; the leader as the chart then has it, for
    comparing after a trip (its id and ends are the same on both sides)."""
    ok(
        act(
            ui,
            "leader.spine.add",
            id=line,
            segment=0,
            shape="curved",
            x=SPINE[0],
            y=SPINE[1],
        )
    )
    ok(act(ui, "leader.style", ids=csv(line), **LOOK))
    made = leader(ui, line)
    assert made["style"] == LOOK and made["first"] == "curved", made
    assert made["spines"] == [{"x": SPINE[0], "y": SPINE[1], "shape": "curved"}], made
    return made


def looks_of(made: dict[str, Any]) -> tuple[Any, ...]:
    return (made["first"], made["spines"], made["style"])


def looks_from_box(ui: Ui, made: dict[str, Any]) -> tuple[Any, ...]:
    """`looks_of` with each spine measured from the leader's output box: a Device Pack
    import moves the incoming boxes as one block below everything (16 S97, 08 S148)
    and their spines by the same offset (contract 2.2)."""
    box = next(b for b in chart(ui)["boxes"] if b["id"] == made["from"]["box"])
    x, y = box["place"]["x"], box["place"]["y"]
    spines = [{**s, "x": s["x"] - x, "y": s["y"] - y} for s in made["spines"]]
    return (made["first"], spines, made["style"])


def walk_strings(value: Any) -> Iterator[str]:  # noqa: ANN401
    if isinstance(value, str):
        yield value
    elif isinstance(value, dict):
        for item in value.values():
            yield from walk_strings(item)
    elif isinstance(value, list):
        for item in value:
            yield from walk_strings(item)


def xml_pieces(text: str) -> list[ET.Element]:
    """Every `<connect>` of the xml strings of a document: a .gmap's wires hold the
    inputs as xml text."""
    found: list[ET.Element] = []
    for piece in walk_strings(json.loads(text)):
        if "<connect" in piece:
            found.extend(ET.fromstring(f"<r>{piece}</r>").iter("connect"))
    return found


# -- Device Pack ----------------------------------------------------------------


@pytest.fixture
def seeded(program: Program, ui: Ui) -> Iterator[None]:
    """The Test Stick's module as the Device Pack tests start it."""
    before = set(ph.folders(program))
    ph.restore_seed(program, before)
    yield
    ui.close_all()
    ph.restore_seed(program, before)


def exported(ui: Ui, program: Program) -> Path:
    ph.open_window(ui)
    ph.choose_device(ui, STICK)
    folder = program.home / "leaders-files"
    folder.mkdir(exist_ok=True)
    target = folder / "leaders.gmap"
    ph.export_to(ui, program, target)
    assert target.is_file()
    ui.close(T)
    return target


def test_a_device_pack_keeps_the_look_and_spines_of_a_connection_and_no_loose_leader(
    ui: Ui, program: Program, rig: Rig, seeded: None  # noqa: ARG001
) -> None:
    """16 S181 / contract 2.2: the Device Pack copies `<connect>` whole, so the
    file holds the look and the spine of the leader; a loose leader is not in it
    (like frames). Checked by reading the .gmap's wires."""
    line = between(ui, rig.a, rig.b, "short")
    give_look(ui, line)
    loose_beside(ui, rig)
    need(program, "profile.save")
    target = exported(ui, program)
    with zipfile.ZipFile(target) as archive:
        text = archive.read("bindings/wires.json").decode("utf-8")
    looks = [c.find("look") for c in xml_pieces(text) if c.get("id") == line]
    assert len(looks) == 1 and looks[0] is not None, text[:400]
    assert looks[0].get("weight") == "25" and looks[0].get("shape") == "curved"
    spine = looks[0].find("spine")
    assert spine is not None and spine.get("x") == str(SPINE[0]), ET.tostring(looks[0])
    assert "<leaders" not in text and "in-x" not in text, "a loose leader travelled"


def test_importing_a_device_pack_brings_the_look_back_and_restore_import_undoes_it(
    ui: Ui, program: Program, rig: Rig, seeded: None  # noqa: ARG001
) -> None:
    """16 S181: export with the look, then change the profile (a new box, the look
    changed), import the file onto the device: the leader has the exported look
    and spines again (moved with its boxes, which land as one block); Restore Import
    puts the device back as it was just before."""
    line = between(ui, rig.a, rig.b, "short")
    wanted = looks_from_box(ui, give_look(ui, line))
    need(program, "profile.save")
    target = exported(ui, program)

    _box(ui, "map-to-vjoy", after={"box": rig.a, "point": "short"})
    ok(act(ui, "leader.spine.clear", ids=csv(line)))
    ok(act(ui, "leader.style", ids=csv(line), weight=40, color="#112233"))
    changed = looks_from_box(ui, leader(ui, line))
    assert changed != wanted
    need(program, "profile.save")

    ph.open_window(ui)
    ph.open_file(ui, program, target)
    ph.press_import(ui)
    ui.act(T, "devicePack.warn.confirm")
    ph.wait_message(ui, "the import", lambda m: "Replaced" in m["text"])
    assert looks_from_box(ui, leader(ui, line)) == wanted

    # Restore Import is offered until the window is closed or another file opened.
    ui.act(T, "devicePack.restoreImport")
    ph.wait_message(ui, "the restore", lambda m: m["text"].startswith("Restored"))
    ui.close(T)
    ui.close(T)
    assert looks_from_box(ui, leader(ui, line)) == changed


# -- Save as Flow --------------------------------------------------------------


def flow_text(program: Program, name: str) -> str:
    paths = need(program, "test.paths")
    for file in sorted(Path(paths["actionLibrary"]).glob("*.gflow")):
        text = file.read_text(encoding="utf-8")
        if re.search(rf"<name>{re.escape(name)}</name>", text):
            return text
    raise AssertionError(f"no .gflow named {name}")


def test_save_as_flow_keeps_a_leaders_look_and_leaves_loose_leaders_out(
    ui: Ui, program: Program, rig: Rig
) -> None:
    """16 S180, S181: the flow's file has the leader's look and spine (its `<connect>`
    is copied whole; the flow measures its places from its own corner, the spine moved
    with the boxes); a loose leader (one free end) is not saved in the flow."""
    line = between(ui, rig.a, rig.b, "short")
    give_look(ui, line)
    a_place = next(b for b in chart(ui)["boxes"] if b["id"] == rig.a)["place"]
    loose_beside(ui, rig)
    for index, box in enumerate((rig.a, rig.b, rig.c)):
        ok(act(ui, "select.box", box=box, add=index > 0))
    saved = ok(act(ui, "flow.save", name="Leader look"))
    assert saved["result"]["item"]["name"] == "Leader look", saved
    text = flow_text(program, "Leader look")
    root = ET.fromstring(text)
    tempo = next(e for e in root.iter("action") if e.get("type") == "tempo")
    looks = [e for e in ET.fromstring(text).iter("look")]
    assert len(looks) == 1, text
    assert looks[0].get("weight") == "25" and looks[0].get("head-end") == "solid"
    place = tempo.find("place")
    assert place is not None, text
    spines = [
        (
            int(str(s.get("x"))) - int(str(place.get("x"))),
            int(str(s.get("y"))) - int(str(place.get("y"))),
        )
        for s in looks[0].iter("spine")
    ]
    assert spines == [(SPINE[0] - a_place["x"], SPINE[1] - a_place["y"])], text
    assert "<leaders" not in text and "in-x" not in text, "a loose leader was saved"


def test_inserting_the_saved_flow_gives_the_copy_the_look_and_moved_spines(
    ui: Ui, program: Program, rig: Rig
) -> None:
    """16 S181, contract 2.2 (arrival, paste, Insert flow): the inserted copy of the
    leader has the same look, and its spine is shifted by the same offset as the
    boxes were."""
    line = between(ui, rig.a, rig.b, "short")
    give_look(ui, line)
    for index, box in enumerate((rig.a, rig.b, rig.c)):
        ok(act(ui, "select.box", box=box, add=index > 0))
    ok(act(ui, "flow.save", name="Leader copy"))
    old_boxes = {b["id"]: b for b in chart(ui)["boxes"]}
    old_a = old_boxes[rig.a]["place"]
    # `create` answers the insert's question up front (flow_insert_actions.js: no dialog).
    ok(act(ui, "flow.insert", item="Leader copy", x=1600, y=900, create=True))
    new_boxes = [b for b in chart(ui)["boxes"] if b["id"] not in old_boxes]
    new_tempo = next(b for b in new_boxes if b["kind"] == "tempo")
    new_ids = {b["id"] for b in new_boxes}
    copies = [
        x
        for x in leaders(ui).values()
        if x["from"].get("box") == new_tempo["id"]
        and x["to"].get("box") in new_ids
        and x["spines"]
    ]
    assert len(copies) == 1, leaders(ui)
    dx = new_tempo["place"]["x"] - old_a["x"]
    dy = new_tempo["place"]["y"] - old_a["y"]
    copy = copies[0]
    assert copy["style"] == LOOK and copy["first"] == "curved", copy
    assert copy["spines"] == [
        {"x": SPINE[0] + dx, "y": SPINE[1] + dy, "shape": "curved"}
    ], (copy, dx, dy)


# -- History and Restore ---------------------------------------------------------


def test_history_restore_brings_back_the_look_spines_and_loose_leader_of_that_save(
    ui: Ui, program: Program, rig: Rig
) -> None:
    """16 S97, contract 2.2: the input's entry of a save goes back into the open
    profile with the look and spines of its connections; the save's own entry is the
    whole profile, and its Restore writes it as a file beside the profile, the loose
    leader in it. (A look alone makes no entry: each save here also changes the
    wiring.)"""
    line = between(ui, rig.a, rig.b, "short")
    give_look(ui, line)
    free = loose_beside(ui, rig)
    extra = _box(ui, "map-to-vjoy", after={"box": rig.a, "point": "short"})
    want_line = looks_of(leader(ui, line))
    need(program, "profile.save")
    entries = need(program, "history.list", area="profile", limit=50)["entries"]
    saved, change = entries[:2]
    assert saved["kind"] == "profile" and change["kind"] == "input", (saved, change)
    assert saved["can_restore_after"] is True and change["can_restore_after"] is True

    ok(act(ui, "leader.spine.clear", ids=csv(line)))
    ok(act(ui, "leader.style", ids=csv(line), weight=40, color="#112233"))
    ok(act(ui, "leader.delete", ids=csv(free)))
    ok(act(ui, "select.box", box=extra))
    ok(act(ui, "delete"))
    need(program, "profile.save")
    assert free not in leaders(ui)

    need(program, "history.restore", id=change["id"], which="after", discard=True)
    ui.act(editor_title(ui), "flowEditor.show.everything")
    assert looks_of(leader(ui, line)) == want_line
    assert free not in leaders(ui), "a loose leader travels only with the whole profile"

    answer = need(
        program, "history.restore", id=saved["id"], which="after", discard=True
    )
    found = re.search(r"Written as (.+?\.xml)\. ", str(answer.get("message", "")))
    assert answer.get("ok") is True and found, answer
    root = ET.parse(found.group(1)).getroot()
    connect = next(c for c in root.iter("connect") if c.get("id") == line)
    look = connect.find("look")
    assert look is not None, ET.tostring(connect)
    assert look.get("weight") == str(LOOK["weight"]), ET.tostring(connect)
    assert [(s.get("x"), s.get("y")) for s in look.iter("spine")] == [
        (str(SPINE[0]), str(SPINE[1]))
    ], ET.tostring(connect)
    section = root.find("leaders")
    assert section is not None and [x.get("id") for x in section] == [free]
    assert section[0].get("in-x") == "1000", ET.tostring(section)


# -- the Swap backup -------------------------------------------------------------


def test_make_active_of_the_swap_backup_keeps_the_look_and_spines(
    ui: Ui, program: Program, tmp_path: Path
) -> None:
    """16 S97, S181: after a Swap, Make Active of the stick's automatic backup puts
    the stick's boxes back (at their places) and each leader keeps its look and
    its spines, at the same world points."""
    path = tmp_path / "Swap Leaders.xml"
    _load(program, path, SWAP_PROFILE)
    plugged = need(
        program, "test.plug", name=SWAP_OTHER, axes=1, buttons=4, hats=0, settle=True
    )
    other = str(plugged["device"])
    try:
        starts = {
            "a1": _add(program, STICK_ID, 1, 1),
            "a2": _add(program, STICK_ID, 2, 2),
            "b1": _add(program, other, 1, 3),
        }
        need(program, "profile.save")
        title = swap_open_editor(ui)
        with snapped_off(ui, title):
            for name, (x, y) in {"a1": (600, 300), "a2": (600, 500), "b1": (300, 900)}.items():
                ok(act(ui, "box.move", box=starts[name], x=x, y=y))
            line = next(
                i
                for i, x in leaders(ui).items()
                if x["from"].get("box") == starts["a1"] and "gate" not in x
            )
            want = looks_of(give_look(ui, line))
            need(program, "profile.save")

            known = known_autosaves(program)
            swap_with_other(ui, program)
            backup = swap_backup_key(program, known)
            lh.wait_until("the Swap", lambda: _buttons_of(program) == [1])
            make_active_autosave(ui, program, backup)
            lh.wait_until("the backup", lambda: _buttons_of(program) == [1, 2])
            ui.act(title, "flowEditor.show.everything")
            kept = [
                x
                for x in leaders(ui).values()
                if x["from"].get("box") == starts["a1"] and "gate" not in x
            ]
            assert len(kept) == 1, leaders(ui)
            assert looks_of(kept[0]) == want, kept[0]
    finally:
        need(program, "run.stop")
        need(program, "test.unplug", device=other)


def test_a_swap_keeps_a_loose_leader_on_its_binding_and_the_swap_backup_brings_none_back(
    ui: Ui, program: Program, tmp_path: Path
) -> None:
    """16 S366, D-16-LEADERS-SWAP-BACKUP (user, 2026-12-25, question 32 a: "the loose
    leader moves with X Axis to the new stick, still attached. The Swap backup saves
    only the real setup"): after a Swap the loose leader drawn from a binding is still
    attached to it, on the other stick; Make Active of the Swap backup brings the
    stick's bindings back and no loose leader with them."""
    path = tmp_path / "Swap Loose.xml"
    _load(program, path, SWAP_PROFILE)
    plugged = need(
        program, "test.plug", name=SWAP_OTHER, axes=1, buttons=4, hats=0, settle=True
    )
    other = str(plugged["device"])
    try:
        starts = {
            "a1": _add(program, STICK_ID, 1, 1),
            "a2": _add(program, STICK_ID, 2, 2),
            "b1": _add(program, other, 1, 3),
        }
        need(program, "profile.save")
        title = swap_open_editor(ui)
        with snapped_off(ui, title):
            ok(act(ui, "box.move", box=starts["a1"], x=600, y=300))
            answer, free = drawn(ui, from_box=starts["a1"], to_x=1000, to_y=700)
            ok(answer)
            assert free is not None
            want = looks_of(leader(ui, free)), leader(ui, free)["to"]
            need(program, "profile.save")
            known = known_autosaves(program)
            swap_with_other(ui, program)
            backup = swap_backup_key(program, known)
            lh.wait_until("the Swap", lambda: _buttons_of(program) == [1])
            ui.act(title, "flowEditor.show.everything")
            assert starts["a1"] in _start_ids(program, other)
            got = leader(ui, free)
            assert got["loose"] is True and got["from"].get("box") == starts["a1"], got
            assert (looks_of(got), got["to"]) == want

            make_active_autosave(ui, program, backup)
            lh.wait_until("the backup", lambda: _buttons_of(program) == [1, 2])
            ui.act(title, "flowEditor.show.everything")
            mine = set(_start_ids(program, STICK_ID))
            on_stick = [
                x
                for x in leaders(ui).values()
                if x.get("loose") and x["from"].get("box") in mine
            ]
            assert on_stick == [], on_stick
    finally:
        need(program, "run.stop")
        need(program, "test.unplug", device=other)


def _start_ids(program: Program, device: str) -> list[str]:
    """The ids of a device's bindings (its starts, 16 S70)."""
    rows = need(program, "bindings.list", device=device)["bindings"]
    return [str(r["id"]) for r in rows]
