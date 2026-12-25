# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""Where a cut and a size travel, end to end (GATES-CARRY-E2E; Spec: 16 S96, S97, S366, S377;
the contract `review/gates/2026-12-25-gates-contract.md`, section 2.2 "Travel").

A binding whose gate leader is cut keeps the cut wherever the binding travels (41 a): the profile
file and a load, History (Restore), the Library's Swap backup (Make Active of it), a Swap itself
and a Device Pack; a size rides on the item's own `<place>` and travels where the place travels.
A saved flow carries no control, so it carries no gate and no cut. The program in test mode on a
test copy, driven only through the control API and the declared ids; the files the program
writes (the profile, the .gmap, the .gflow) are read from disk. The fixtures and helpers are
those of `test_flow_gate_leaders.py`, `test_flow_leaders_carry.py` and
`test_library_swap_backup_places.py`. Nothing here imports the program's code.

Every test fails on a build before the gates pass: there is no gate leader to cut and no
`<gate-leader>` in any file.
"""

from __future__ import annotations

import json
import re
import xml.etree.ElementTree as ET
import zipfile
from pathlib import Path

from parity_ui import library_helpers as lh
from parity_ui.harness import Ui, need

from .harness import STICK_ID, Program
from .test_flow_gate_leaders import (  # noqa: F401  (the fixtures of the gate leaders file)
    Plain,
    cut_claim,
    gate_state,
    plain,
    pressed,
    refused,
)
from .test_flow_leaders import (  # noqa: F401  (the fixtures of the leaders file)
    Rig,
    act,
    chart,
    csv,
    editor_title,
    leader,
    leaders,
    ok,
    program,
    rig,
    ui,
    xml_root,
)
from .test_flow_leaders_carry import (  # noqa: F401  (the Device Pack fixtures)
    exported,
    flow_text,
    seeded,
    walk_strings,
)
from .test_library_swap_backup_places import (
    OTHER as SWAP_OTHER,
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
    open_editor as swap_open_editor,
)

SIZE = {"w": 260, "h": 70}


def gate_leaders_of(program: Program) -> list[ET.Element]:
    """Every `<gate-leader>` child of a `<binding>` in the open profile's file."""
    found: list[ET.Element] = []
    for binding in xml_root(program).iter("binding"):
        found.extend(binding.findall("gate-leader"))
    return found


def size_box(ui: Ui, box: str) -> dict[str, int]:
    """Resize `box` to `SIZE` through the declared id and answer its drawn place."""
    at = next(b for b in chart(ui)["boxes"] if b["id"] == box)["place"]
    ok(act(ui, "box.resize", id=box, x=at["x"], y=at["y"], w=SIZE["w"], h=SIZE["h"]))
    return dict(at)


# -- the profile file and a load ----------------------------------------------------------------


def test_a_cut_is_saved_in_the_binding_and_comes_back_on_load(
    ui: Ui, program: Program, rig: Rig, plain: Plain  # noqa: ARG001
) -> None:
    """S366, 2.2: a whole gate leader with the default look writes nothing; a cut one is a
    `<gate-leader into="claim" cut="input">` child of its `<binding>` with its free end as
    `in-x`/`in-y`; a look alone writes the element without `cut`; after a save and a load the cut
    is still there."""
    need(program, "profile.save")
    assert gate_leaders_of(program) == [], "a whole gate leader wrote something"
    ok(act(ui, "leader.style", ids=csv(plain.mode), weight=30))
    need(program, "profile.save")
    looked = gate_leaders_of(program)
    assert len(looked) == 1 and looked[0].get("into") == "mode", looked
    assert looked[0].get("cut") is None and looked[0].find("look") is not None
    cut_claim(ui, plain)
    need(program, "profile.save")
    mine = [g for g in gate_leaders_of(program) if g.get("into") == "claim"]
    assert len(mine) == 1 and mine[0].get("cut") == "input", mine
    assert mine[0].get("in-x") is not None and mine[0].get("in-y") is not None, mine[0].attrib

    ui.close(editor_title(ui))
    need(program, "profile.load", path=str(rig.path))
    assert gate_state(program, plain.start) == {"mode": "whole", "claim": "detached"}
    assert 7 not in pressed(program)


# -- History ---------------------------------------------------------------------------------


def test_history_restore_brings_the_cut_back(
    ui: Ui, program: Program, rig: Rig, plain: Plain  # noqa: ARG001
) -> None:
    """S97, 2.2: the input's entry of the save that made the cut goes back into the open profile
    with the binding cut again, after the leader was rejoined and saved."""
    cut_claim(ui, plain)
    need(program, "profile.save")
    entries = need(program, "history.list", area="profile", limit=50)["entries"]
    change = entries[1]
    assert change["kind"] == "input" and change["can_restore_after"] is True, entries[:2]
    ok(act(ui, "leader.reconnect", id=plain.claim, end="input", box=plain.claim_gate))
    need(program, "profile.save")
    assert gate_state(program, plain.start)["claim"] == "whole"
    need(program, "history.restore", id=change["id"], which="after", discard=True)
    ui.act(editor_title(ui), "flowEditor.show.everything")
    assert gate_state(program, plain.start)["claim"] == "detached"
    assert leader(ui, plain.claim)["cut"] == "input"


# -- the Swap and its backup -----------------------------------------------------------------


def test_the_swap_backup_carries_the_cut(ui: Ui, program: Program, tmp_path: Path) -> None:
    """S377, 41 a, 2.2: a Swap moves a cut binding to the other stick with its cut, and Make
    Active of the stick's automatic backup brings the binding back still cut."""
    path = tmp_path / "Swap Cut.xml"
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
            ok(act(ui, "leader.detach", id=f"{starts['a1']}/into-claim", end="input"))
            need(program, "profile.save")
            known = known_autosaves(program)
            swap_with_other(ui, program)
            backup = swap_backup_key(program, known)
            lh.wait_until("the Swap", lambda: _buttons_of(program) == [1])
            assert gate_state(program, starts["a1"])["claim"] == "detached"
            make_active_autosave(ui, program, backup)
            lh.wait_until("the backup", lambda: _buttons_of(program) == [1, 2])
            assert gate_state(program, starts["a1"])["claim"] == "detached"
            assert gate_state(program, starts["a2"])["claim"] == "whole"
    finally:
        need(program, "run.stop")
        need(program, "test.unplug", device=other)


# -- Device Pack and saved flows ----------------------------------------------------------------


def test_a_device_pack_carries_the_cut_and_the_sizes(
    ui: Ui, program: Program, rig: Rig, plain: Plain, seeded: None  # noqa: ARG001
) -> None:
    """S96, S97, 2.2: the .gmap's wires hold the binding's `<gate-leader>` (cut) and the
    size on its box's `<place>` (`w`, `h`): both are on the `<binding>`, which the pack copies
    whole."""
    cut_claim(ui, plain)
    size_box(ui, plain.box)
    need(program, "profile.save")
    target = exported(ui, program)
    with zipfile.ZipFile(target) as archive:
        text = archive.read("bindings/wires.json").decode("utf-8")
    xml = "\n".join(s for s in walk_strings(json.loads(text)) if "<" in s)
    assert re.search(r'<gate-leader[^>]*into="claim"[^>]*cut="input"', xml), xml[:600]
    assert f'w="{SIZE["w"]}"' in xml and f'h="{SIZE["h"]}"' in xml, xml[:600]


def test_a_saved_flow_carries_no_gates_and_no_cut(
    ui: Ui, program: Program, rig: Rig, plain: Plain  # noqa: ARG001
) -> None:
    """S97, 2.2: Save as Flow carries no control, so no gates and no cut, though a size on a box
    goes with its place."""
    cut_claim(ui, plain)
    size_box(ui, plain.box)
    ok(act(ui, "select.box", box=plain.box))
    saved = ok(act(ui, "flow.save", name="Cut and sized"))
    assert saved["result"]["item"]["name"] == "Cut and sized", saved
    text = flow_text(program, "Cut and sized")
    assert "gate-leader" not in text and 'gate="' not in text, text[:600]
    place = next(ET.fromstring(text).iter("place"), None)
    assert place is not None and place.get("w") == str(SIZE["w"]), text[:600]
