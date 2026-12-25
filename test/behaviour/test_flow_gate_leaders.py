# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""Gate leaders in the Binding Flow Editor, end to end (GATES-E2E; Spec: 16 S68, S70-S72,
S77, S82, S93, S97, S109, S366-S368, S375-S378; 04 S111; 06 S196; 13 S161; the contract
`review/gates/2026-12-25-gates-contract.md`, sections 2.5-2.7 and 3).

The leader from a control into its Mode gate (`<start>/into-mode`) and from the Mode gate
into its Claim gate (`<start>/into-claim`) is a leader like any other, and a binding whose gate
leader isn't whole is cut: the Run follows nothing from it. The program in test mode on a test
copy, driven only through the control API: the editor's declared ids (`flowEditor.leader.*`),
`window.read`'s `flowEditor` chart (its `leaders`), `bindings.get` (`gate_leaders`),
`binding.explain`, `health.list`, `history.list` and `profile.get {part: "xml"}`. Nothing here
imports the program's code.

The fixtures and helpers are those of `test_flow_leaders.py` (one read through each helper, so a
change of the contract is a one-line change there). The seams this file assumes:
- A gate leader's id is `<start>/into-mode` or `<start>/into-claim` (contract 2.1); the
  control's end is its output end, the gate's end its input end.
- `flowEditor.leader.reconnect` takes the end's own spot as `box` (the control `<start>` or the
  gate `<start>/mode`; for the input end its own gate), else the refusal sentences of 2.6.
- A cut is read from the chart's leader (`cut`, `loose`), from `bindings.get` (`gate_leaders`)
  and from the Run (a press, then `test.read_outputs`).

Every test fails on a build before the gates pass: no gate leader is in the chart, the ids refuse
`<start>/into-mode` and a detached gate does not stop the press.
"""

from __future__ import annotations

import json
import xml.etree.ElementTree as ET
from dataclasses import dataclass
from typing import Any

import pytest
from parity_ui.harness import Ui, need

from .harness import STICK_ID, Program
from .test_flow_leaders import (  # noqa: F401  (the fixtures of the leaders file)
    Rig,
    _box,
    act,
    csv,
    editor_title,
    history_count,
    leader,
    leaders,
    ok,
    program,
    refused,
    rig,
    ui,
    xml_root,
)

# `binding.explain` gives the cut as the reason `{"kind": "gate_detached", "gate": ...}` (contract 2.7);
# its words are Health's line and the chart's "stopped here" (lower-case: Health is read lower-cased).
MODE_WHY = {"kind": "gate_detached", "gate": "mode"}
CLAIM_WHY = {"kind": "gate_detached", "gate": "claim"}
CLAIM_WORDS = "the leader into its claim gate is detached"
RUNNING = "The profile is running."
SKIP = "A path goes through its Mode and Claim gates."
OWN_MODE = "A control's leader goes into its own Mode gate."
OWN_CLAIM = "A Mode gate's leader goes into its own Claim gate."
HAS_LEADER = "That gate already has its leader."
NO_CLAIM = "This path has no Claim gate."
BUTTON = 4
VJOY_BUTTON = 7


@dataclass
class Plain:
    """Button 4 bound in Default to vJoy 1 button 7: `start` and its one box."""

    start: str
    box: str

    @property
    def mode(self) -> str:
        return f"{self.start}/into-mode"

    @property
    def claim(self) -> str:
        return f"{self.start}/into-claim"

    @property
    def mode_gate(self) -> str:
        return f"{self.start}/mode"

    @property
    def claim_gate(self) -> str:
        return f"{self.start}/claim"


def _bind(program: Program, ui: Ui, number: int, vjoy: int, mode: str = "Default") -> tuple[str, str]:
    row = need(
        program,
        "bindings.add",
        device=STICK_ID,
        input={"type": "button", "id": number},
        mode=mode,
        action={
            "type": "map-to-vjoy",
            "settings": {"vjoy-device-id": 1, "vjoy-input-id": vjoy},
        },
    )
    rows = need(
        program, "bindings.list", device=STICK_ID, input={"type": "button", "id": number}
    )["bindings"]
    ui.act(editor_title(ui), "flowEditor.show.everything")
    return str(rows[-1]["id"]), str(row["box"])


@pytest.fixture
def plain(program: Program, ui: Ui, rig: Rig) -> Plain:  # noqa: ARG001
    start, box = _bind(program, ui, BUTTON, VJOY_BUTTON)
    return Plain(start, box)


def held(program: Program) -> set[int]:
    outputs = need(program, "test.read_outputs")["vjoy"]
    return {int(b) for b in outputs.get("1", {}).get("buttons", [])}


def pressed(program: Program, number: int = BUTTON) -> set[int]:
    """The vJoy 1 buttons held while `number` is held on the stick, with the profile running."""
    need(program, "run.start")
    program.send("button", number, True)
    seen = held(program)
    program.send("button", number, False)
    need(program, "run.stop")
    return seen


def explained(program: Program, number: int = BUTTON) -> dict[str, Any]:
    """The reason `binding.explain` gives of a press: the one binding's `why`."""
    need(program, "run.start")
    try:
        answer = need(
            program, "binding.explain", device=STICK_ID, control=f"button {number}", value=1
        )
    finally:
        need(program, "run.stop")
    (row,) = answer["bindings"]
    return dict(row["why"]) if "why" in row else {}


def gate_state(program: Program, start: str) -> dict[str, Any]:
    return dict(need(program, "bindings.get", id=start)["gate_leaders"])


def cut_claim(ui: Ui, plain: Plain) -> None:
    ok(act(ui, "leader.detach", id=plain.claim, end="input"))


# -- the chart and bindings.get list them (2.5, 2.6) -----------------------------------------


def test_the_chart_lists_the_gate_leaders(ui: Ui, rig: Rig, plain: Plain) -> None:  # noqa: ARG001
    """S368 / contract 2.5: both gate leaders are in `leaders` with their `gate`, `start`, ends,
    `cut` null and `loose` false, and every leader has an `elbow_x`; a Claim leader is not listed
    for a path with no Claim gate."""
    into_mode = leader(ui, plain.mode)
    assert into_mode["gate"] == "mode" and into_mode["start"] == plain.start, into_mode
    assert into_mode["from"] == {"box": plain.start, "point": "out"}, into_mode
    assert into_mode["to"] == {"box": plain.mode_gate}, into_mode
    assert into_mode["loose"] is False and into_mode["cut"] is None, into_mode
    into_claim = leader(ui, plain.claim)
    assert into_claim["gate"] == "claim", into_claim
    assert into_claim["from"] == {"box": plain.mode_gate, "point": "out"}, into_claim
    assert into_claim["to"] == {"box": plain.claim_gate}, into_claim
    assert all("elbow_x" in x for x in leaders(ui).values()), "every leader has an elbow_x"
    cut_claim(ui, plain)
    cut = leader(ui, plain.claim)
    assert cut["cut"] == "input" and cut["loose"] is True, cut
    assert "x" in cut["to"] and "y" in cut["to"], cut


def test_bindings_get_says_whether_a_gate_leader_is_detached(
    ui: Ui, program: Program, rig: Rig, plain: Plain  # noqa: ARG001
) -> None:
    """13 S161, 16 S368: `bindings.get` has `gate_leaders` {mode, claim}, "whole" or
    "detached"."""
    assert gate_state(program, plain.start) == {"mode": "whole", "claim": "whole"}
    cut_claim(ui, plain)
    assert gate_state(program, plain.start) == {"mode": "whole", "claim": "detached"}
    ok(act(ui, "leader.detach", id=plain.mode, end="output"))
    assert gate_state(program, plain.start) == {"mode": "detached", "claim": "detached"}


# -- the cut stops the Run (S376, S109, S378) ---------------------------------------------------


def test_a_whole_path_runs_as_before(program: Program, rig: Rig, plain: Plain) -> None:  # noqa: ARG001
    """S378 (43 a): with both gate leaders whole a press reaches the output as it always did."""
    assert VJOY_BUTTON in pressed(program)


def test_a_cut_gate_leader_stops_the_press_and_says_why(
    ui: Ui, program: Program, rig: Rig, plain: Plain  # noqa: ARG001
) -> None:
    """S376, S109, 06 S196 (38 a, 43 a): detached from its Claim gate, a press of Button 4 holds
    no vJoy button and `binding.explain` says "the leader into its Claim gate is detached"; from
    the Mode gate the words name the Mode gate."""
    cut_claim(ui, plain)
    assert VJOY_BUTTON not in pressed(program)
    assert explained(program) == CLAIM_WHY
    ok(act(ui, "leader.reconnect", id=plain.claim, end="input", box=plain.claim_gate))
    ok(act(ui, "leader.detach", id=plain.mode, end="output"))
    assert VJOY_BUTTON not in pressed(program)
    assert explained(program) == MODE_WHY


def test_rejoining_a_cut_gate_leader_runs_the_path_again(
    ui: Ui, program: Program, rig: Rig, plain: Plain  # noqa: ARG001
) -> None:
    """S376 (35 a): reconnect the free end on its own gate and the path runs; the leader is
    whole again (not loose, `cut` null)."""
    cut_claim(ui, plain)
    assert VJOY_BUTTON not in pressed(program)
    ok(act(ui, "leader.reconnect", id=plain.claim, end="input", box=plain.claim_gate))
    back = leader(ui, plain.claim)
    assert back["loose"] is False and back["cut"] is None, back
    assert VJOY_BUTTON in pressed(program)
    assert gate_state(program, plain.start) == {"mode": "whole", "claim": "whole"}


def test_a_deleted_gate_leader_stays_cut_until_it_is_drawn_again(
    ui: Ui, program: Program, rig: Rig, plain: Plain  # noqa: ARG001
) -> None:
    """S82, S367 (35 a): Delete on a gate leader leaves the path broken (the leader is no
    longer listed); drawing it again from the Mode gate to the Claim gate mends it; drawing a
    leader that exists is refused."""
    ok(act(ui, "leader.delete", ids=csv(plain.claim)))
    assert plain.claim not in leaders(ui)
    assert VJOY_BUTTON not in pressed(program)
    assert gate_state(program, plain.start)["claim"] == "detached"
    ok(act(ui, "leader.draw", from_box=plain.mode_gate, from_point="out", to_box=plain.claim_gate))
    assert plain.claim in leaders(ui) and leader(ui, plain.claim)["loose"] is False
    assert VJOY_BUTTON in pressed(program)
    refused(
        act(ui, "leader.draw", from_box=plain.mode_gate, from_point="out", to_box=plain.claim_gate),
        HAS_LEADER,
    )


# -- where a gate leader may go (S376, S375) ----------------------------------------------------


def test_a_control_cannot_be_led_past_its_gates(
    ui: Ui, program: Program, rig: Rig, plain: Plain  # noqa: ARG001
) -> None:
    """S376 (37 a): a leader from the control, or from its Mode gate, to a box past a gate is
    refused with the sentence, and nothing is drawn."""
    before = set(leaders(ui))
    refused(act(ui, "leader.draw", from_box=plain.start, from_point="out", to_box=rig.d), SKIP)
    refused(act(ui, "leader.draw", from_box=plain.mode_gate, from_point="out", to_box=rig.d), SKIP)
    assert set(leaders(ui)) == before


def test_a_gate_leader_goes_only_to_its_own_gate(
    ui: Ui, program: Program, rig: Rig, plain: Plain  # noqa: ARG001
) -> None:
    """S376, 2.6: a detached end put on any spot but its own is refused with the sentence for
    that end, and with x and y the end is left free there."""
    ok(act(ui, "leader.detach", id=plain.mode, end="input"))
    refused(
        act(ui, "leader.reconnect", id=plain.mode, end="input", box=plain.claim_gate), OWN_MODE
    )
    cut_claim(ui, plain)
    refused(
        act(ui, "leader.reconnect", id=plain.claim, end="input", box=plain.mode_gate), OWN_CLAIM
    )
    # The refusal is answered and, with x and y, the end is left free there (contract 2.6).
    refused(
        act(ui, "leader.reconnect", id=plain.claim, end="input", box=plain.mode_gate, x=700, y=900),
        OWN_CLAIM,
    )
    free = leader(ui, plain.claim)
    assert free["loose"] is True and free["to"] == {"x": 700, "y": 900}, free


def test_a_press_on_the_out_point_takes_the_mode_leader(
    ui: Ui, program: Program, rig: Rig, plain: Plain  # noqa: ARG001
) -> None:
    """S375 (36 a): while the Mode leader is whole, `leader.moveEnd` on its output end (what a
    press and drag on the control's out point sends) detaches it there: its free end is where
    it was dropped and the path is cut."""
    ok(act(ui, "leader.moveEnd", id=plain.mode, end="output", x=300, y=800))
    took = leader(ui, plain.mode)
    assert took["from"] == {"x": 300, "y": 800} and took["cut"] == "output", took
    assert VJOY_BUTTON not in pressed(program)


# -- History, the compare and Undo (S97, S77) ----------------------------------------------------


def test_a_cut_is_a_history_entry_and_a_look_or_a_free_end_is_not(
    ui: Ui, program: Program, rig: Rig, plain: Plain  # noqa: ARG001
) -> None:
    """S97 (41 a): a look, a spine or a free end's move on a gate leader is layout (no History
    entry); a cut and a rejoin change the binding, so each makes one."""
    need(program, "profile.save")
    entries = history_count(program)
    ok(act(ui, "leader.style", ids=csv(plain.claim), weight=30, color="#112233"))
    need(program, "profile.save")
    assert history_count(program) == entries, "a gate leader's look wrote History"
    cut_claim(ui, plain)
    need(program, "profile.save")
    cut_entries = history_count(program)
    assert cut_entries > entries, "a cut is wiring"
    ok(act(ui, "leader.moveEnd", id=plain.claim, end="input", x=900, y=900))
    need(program, "profile.save")
    assert history_count(program) == cut_entries, "a free end's move wrote History"
    ok(act(ui, "leader.reconnect", id=plain.claim, end="input", box=plain.claim_gate))
    need(program, "profile.save")
    assert history_count(program) > cut_entries, "a rejoin is wiring"


def test_undo_takes_back_a_cut_a_rejoin_and_a_delete(
    ui: Ui, program: Program, rig: Rig, plain: Plain  # noqa: ARG001
) -> None:
    """S77: each is one named wiring step; Undo of the delete, the rejoin and the cut puts the
    gate leader back as it was."""
    cut_claim(ui, plain)
    ok(act(ui, "leader.reconnect", id=plain.claim, end="input", box=plain.claim_gate))
    ok(act(ui, "leader.delete", ids=csv(plain.claim)))
    assert plain.claim not in leaders(ui)
    ok(act(ui, "undo"))  # the delete
    assert leader(ui, plain.claim)["cut"] is None
    ok(act(ui, "undo"))  # the rejoin
    assert leader(ui, plain.claim)["cut"] == "input"
    ok(act(ui, "undo"))  # the cut
    assert leader(ui, plain.claim)["cut"] is None and leader(ui, plain.claim)["loose"] is False
    assert VJOY_BUTTON in pressed(program)


def test_while_the_profile_runs_a_gate_leaders_look_works_and_a_cut_is_refused(
    ui: Ui, program: Program, rig: Rig, plain: Plain  # noqa: ARG001
) -> None:
    """S93: detaching, rejoining, drawing and deleting a gate leader is wiring and answers "The
    profile is running."; its look is layout and works (and so does a free end's move)."""
    need(program, "run.start")
    try:
        refused(act(ui, "leader.detach", id=plain.claim, end="input"), RUNNING)
        refused(act(ui, "leader.delete", ids=csv(plain.claim)), RUNNING)
        ok(act(ui, "leader.style", ids=csv(plain.claim), weight=25))
    finally:
        need(program, "run.stop")
    assert leader(ui, plain.claim)["style"]["weight"] == 25


# -- the Xbox rule, child modes and Health (S71, S377, 04 S111) ---------------------------------


def test_an_xbox_only_path_does_not_use_its_claim_cut(
    ui: Ui, program: Program, rig: Rig, plain: Plain  # noqa: ARG001
) -> None:
    """S71 (40 a): a Claim cut on a path that then ends only at an Xbox pad is kept in the file
    but not used: the Claim gate is gone, so `bindings.get` says null and the Run's reason
    doesn't name it; with a vJoy output back, the cut counts again."""
    xbox = _box(ui, "map-to-xbox", after={"box": plain.start})
    cut_claim(ui, plain)
    ok(act(ui, "box.delete", box=plain.box))
    assert gate_state(program, plain.start)["claim"] is None
    assert explained(program).get("kind") != "gate_detached"
    need(program, "profile.save")
    saved = [g for g in xml_root(program).iter("gate-leader") if g.get("into") == "claim"]
    assert saved and saved[0].get("cut") == "input", ET.tostring(xml_root(program))[:400]
    ok(act(ui, "undo"))  # the vJoy box is back
    assert xbox
    assert gate_state(program, plain.start)["claim"] == "detached"


def test_a_cut_child_mode_binding_keeps_the_parent_out(
    ui: Ui, program: Program, rig: Rig, plain: Plain  # noqa: ARG001
) -> None:
    """S377 (38 a): Combat (child of Default) has its own binding for Button 4; with its Claim
    leader cut and Combat current, Button 4 runs nothing: neither Combat's own vJoy button 9 nor
    the parent's 7."""
    need(program, "modes.add", name="Combat", parent="Default")
    child_start, _ = _bind(program, ui, BUTTON, 9, mode="Combat")
    assert child_start != plain.start
    ok(act(ui, "leader.detach", id=f"{child_start}/into-claim", end="input"))
    need(program, "modes.switch", mode="Combat", wait=True)
    try:
        assert pressed(program) == set(), "a cut child binding ran something"
    finally:
        need(program, "modes.switch", mode="Default", wait=True)


def test_health_names_a_cut_binding(
    ui: Ui, program: Program, rig: Rig, plain: Plain  # noqa: ARG001
) -> None:
    """04 S111 (44 a): Health's unfinished and loose parts names a cut binding in its own words;
    with none cut there is no such line."""
    quiet = json.dumps(need(program, "health.list")).lower()
    cut_claim(ui, plain)
    named = json.dumps(need(program, "health.list")).lower()
    assert CLAIM_WORDS in named and CLAIM_WORDS not in quiet, (quiet, named)
    ok(act(ui, "leader.reconnect", id=plain.claim, end="input", box=plain.claim_gate))
    assert CLAIM_WORDS not in json.dumps(need(program, "health.list")).lower()
