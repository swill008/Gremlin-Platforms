# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""Trial 9's Stage 1 fix lines (A4-A11, A15 of review/TRIAL9-WHAT-TO-CHECK.md) that
the control API can drive and no e2e test had yet (e2e3c, part 2).

The program in test mode on a test copy, driven only through the control API and the
declared ids of `qml/flow_actions.js`. Nothing here imports the program's code. The
chart is read through the one seam `chart()` (`window.read`'s `flowEditor` key, merged
at de823f331). Every line is named in its test with the words the CODE has; where the
list's words were wrong (trial9-check-list-review.md) the test says which line it
corrected.

  A4  the Undo's held reason, the editor's side (the page's tool tip is QML).
  A5  Move Earlier / Move Later at the ends, a control box's and a connection's.
  A7  a box of an unknown kind carries the error mark, with the program's words.
  A8  a Change Mode naming a missing mode: the warning mark and the settings' words.
  A9  health.list's loop sentences, and "vJoy 9 is not Found." with its capital F.
  A11 outputs.held lists the vJoy buttons the Run holds.
  A15 Pause, Resume and a mode switch show on the open chart at once, with no press.

Needs:
- NOT YET MERGED (s2/central-optin d530e523d + b50d7af6d, not in de823f331): A15
  (`test_pause_and_resume_show_on_the_open_chart_without_a_press`,
  `test_a_mode_switch_shows_on_the_open_chart_without_a_press`). On a build without
  the fix these two fail (the chart waits for the next press); everything else is on
  the base.
- A5, A9, A11 are on the base (f8b a0da759b7, 3b8f5ad0d, 6ea580ff2: ancestors of
  de823f331), though the check list's own text still marks A5 and A9 "pending".

Corrected list lines: A5's connection rows read "It is already the first connection."
/ "...last connection." (the control box's read "binding"); A9's "the Why panel" half
is a window (Health) and is not read here, only the API's words (`health.list`).
"""

from __future__ import annotations

import json
import time
from collections.abc import Iterator
from pathlib import Path
from typing import Any

import mcp_ctl_client as ctl  # pyright: ignore[reportMissingImports]
import pytest
from parity_ui.harness import POLL_S, WAIT_S, Item, Ui, exit_program, need

from .harness import PROFILES, STICK_ID, AnotherCopyOpen, Program, _edited

EDITOR = "Binding Flow Editor"

# The words, from the code (quoted where each test uses them).
UNDO_HELD = "Close the box's settings to undo."  # qml/Style.qml closeSettingsToUndo
FIRST_BINDING = "It is already the first binding."  # edits.rs binding_move_reason
LAST_BINDING = "It is already the last binding."
FIRST_CONNECTION = "It is already the first connection."  # edits.rs, connections
LAST_CONNECTION = "It is already the last connection."
UNKNOWN_MARK = (  # actions/src/action_feedback.rs unknown_note
    "This program has no 'not-a-real-kind' action. It is kept as it is and saved "
    "with the profile, but does nothing."
)
MISSING_MODE = (  # core/src/health/boxes.rs missing_modes_text(["Ghost"])
    "Mode 'Ghost' isn't in this profile. Make it in Manage Modes or pick another mode."
)
LOOP_LABEL = "Loop without a Wait box"  # core/src/health/loops.rs LABEL
LOOP_WHY = "These boxes loop without a Wait box, so the profile leaves them out."
LOOP_FIX = (  # loops.rs FIX: the Why panel's two sentences, word for word
    "These boxes make a loop with no Wait box in it, so the profile doesn't run them. "
    "Open the Binding Flow Editor and send one connection of the loop through a Wait "
    "box, or remove it."
)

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

UNKNOWN_PROFILE = (
    '<?xml version="1.0" ?><profile version="17"><inputs><input><device-id>'
    + STICK_ID
    + "</device-id><input-type>button</input-type><mode>Default</mode><input-id>1"
    '</input-id><binding id="s1"><behavior>button</behavior><connect id="s1-u1" '
    'to="u1"/></binding></input></inputs><settings><startup-mode>Default'
    "</startup-mode><macro-default-delay>0.05</macro-default-delay>"
    "<macro-delay-source>options</macro-delay-source></settings>"
    '<library><action id="u1" type="not-a-real-kind"/></library><modes><mode>'
    "Default</mode></modes><scripts/><devices/></profile>"
)


def _change_mode_profile(target: str) -> str:
    """Button 1 -> a Change Mode (id `cm`) that switches to `target`."""

    def prop(name: str, value: str) -> str:
        return (
            f'<property type="string"><name>{name}</name>'
            f"<value>{value}</value></property>"
        )

    action = (
        f'<action id="cm" type="change-mode">{prop("change-type", "switch")}'
        f"<target-mode>{prop('name', target)}</target-mode>"
        f'{prop("activation-mode", "both")}</action>'
    )
    return (
        UNKNOWN_PROFILE.replace(
            '<library><action id="u1" type="not-a-real-kind"/></library>',
            f"<library>{action}</library>",
        )
        .replace('to="u1"', 'to="cm"')
        .replace("s1-u1", "s1-cm")
    )


def _loop_profile() -> str:
    """Button 1 enters a loop w1 -> w2 -> w1 of two Smart Toggles pointing at each
    other: a loop with no Wait box in it (loops.rs)."""

    def toggle(me: str, to: str) -> str:
        return (
            f'<action id="{me}" type="smart-toggle">'
            '<property type="float"><name>delay</name><value>0.5</value></property>'
            f'<connect id="{me}-{to}" point="out" to="{to}"/></action>'
        )

    return (
        UNKNOWN_PROFILE.replace(
            '<library><action id="u1" type="not-a-real-kind"/></library>',
            f"<library>{toggle('w1', 'w2')}{toggle('w2', 'w1')}</library>",
        )
        .replace('to="u1"', 'to="w1"')
        .replace("s1-u1", "s1-w1")
    )


# -- fixtures -----------------------------------------------------------------


@pytest.fixture(scope="module")
def program(tmp_path_factory: pytest.TempPathFactory) -> Iterator[Program]:
    started = Program(tmp_path_factory.mktemp("trial9-stage1-fixes-home"))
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


def load_text(program: Program, path: Path, text: str) -> None:
    path.write_text(text, encoding="utf-8")
    need(program, "run.stop")
    if need(program, "state").get("unsaved"):
        need(program, "profile.save")
    need(program, "profile.load", path=str(path))


def add_binding(
    program: Program, number: int, out: int, action: str = "map-to-vjoy"
) -> str:
    """A binding of the Test Stick's button `number` -> vJoy 1 button `out`; the
    box's id. The new binding goes after the control's others. Only a vJoy action
    has the vJoy settings: any other action is sent by its type alone (Tempo has no
    `vjoy-device-id`)."""
    action_arg: dict[str, Any] = {"type": action}
    if action == "map-to-vjoy":
        action_arg["settings"] = {"vjoy-device-id": 1, "vjoy-input-id": out}
    made = need(
        program,
        "bindings.add",
        device=STICK_ID,
        input={"type": "button", "id": number},
        mode=str(need(program, "state")["mode"]),
        action=action_arg,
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


@pytest.fixture
def base(program: Program, tmp_path: Path) -> Path:
    """An empty profile, loaded."""
    path = tmp_path / "Trial9 Stage1.xml"
    load_text(program, path, BASE)
    return path


# -- small helpers ------------------------------------------------------------


def editor_title(ui: Ui) -> str:
    deadline = time.monotonic() + WAIT_S
    while True:
        found = [t for t in ui.shown_titles() if EDITOR in t]
        if found:
            return found[0]
        assert time.monotonic() < deadline, f"no shown window titled '{EDITOR}'"
        time.sleep(POLL_S)


def open_editor(ui: Ui, number: int = 1) -> str:
    """The editor opened on the stick's button `number`, then Show Everything."""
    ui.call(
        "window.open",
        id="tools.bindingFlowEditor",
        args={"device": STICK_ID, "control": f"button {number}", "mode": "Default"},
    )
    title = editor_title(ui)
    ui.act(title, "flowEditor.show.everything")
    return title


def chart(ui: Ui, title: str) -> dict[str, Any]:
    """The chart JSON: `window.read`'s `flowEditor` key (box/flowread, merged)."""
    answer = ui.call("window.read", window=title)
    assert "flowEditor" in answer, f"no flowEditor chart in the read: {list(answer)}"
    data = answer["flowEditor"]
    return dict(json.loads(data) if isinstance(data, str) else data)


def bindings_of(c: dict[str, Any]) -> list[dict[str, Any]]:
    """Every binding entry: top level with no bands (nobands), else in the lanes."""
    if "bindings" in c:
        return list(c["bindings"])
    return [b for lane in c["lanes"] for b in lane["bindings"]]


def box_of(c: dict[str, Any], box: str) -> dict[str, Any]:
    found = [b for b in c["boxes"] if b["id"] == box]
    assert found, f"no box {box} in the chart: {[b['id'] for b in c['boxes']]}"
    return dict(found[0])


def items(ui: Ui, title: str) -> list[Item]:
    return list(ui.call("window.read", window=title, details=True)["items"])


def action_row(ui: Ui, title: str, action: str) -> dict[str, Any]:
    rows = [a for a in ui.actions(title) if a.get("id") == action]
    assert rows, f"{title} declares no {action}"
    return dict(rows[0])


def wait_chart(ui: Ui, title: str, ready: Any, what: str) -> dict[str, Any]:  # noqa: ANN401
    """The chart once `ready(chart)` is true (bounded), else the failure says what."""
    deadline = time.monotonic() + WAIT_S
    while True:
        c = chart(ui, title)
        if ready(c):
            return c
        assert time.monotonic() < deadline, f"the chart never showed {what}"
        time.sleep(POLL_S)


# -- A4 -----------------------------------------------------------------------


def test_a4_undo_waits_with_the_close_the_settings_words_while_a_boxs_settings_are_open(
    ui: Ui, program: Program, base: Path
) -> None:
    """A4 (8b 20, FL 64; the code: `WindowBindingFlowEditor.undoWhy`, `Style.
    closeSettingsToUndo`): with a box's settings open the editor's Undo is greyed and
    says "Close the box's settings to undo.", not an "Undo <step>" tip. The page's
    Undo bar tool tip (UndoBar.qml, the other half of the list line) is QML and is
    the QML test's. Fails on a build without 64: the editor's undo reason is "There is
    nothing to undo." or empty while the dialog is open."""
    box = add_binding(program, 1, 1)
    title = open_editor(ui)
    ui.act(title, "flowEditor.box.edit", box=box)
    deadline = time.monotonic() + WAIT_S
    # Undo is greyed on a fresh editor too: wait for the HELD reason, not for greyed.
    while action_row(ui, title, "flowEditor.undo").get("reason") != UNDO_HELD:
        assert time.monotonic() < deadline, "Undo never gave the settings-open reason"
        time.sleep(POLL_S)
    assert action_row(ui, title, "flowEditor.undo").get("enabled") is False
    refused = ui.act(title, "flowEditor.undo")
    assert refused == {"ran": False, "reason": UNDO_HELD}, refused
    assert action_row(ui, title, "flowEditor.redo").get("reason") == (
        "Close the box's settings to redo."
    )
    ui.act(title, "flowEditor.box.cancel")
    assert action_row(ui, title, "flowEditor.undo").get("reason") != UNDO_HELD


# -- A5 -----------------------------------------------------------------------


def test_a5_a_control_box_at_the_end_of_its_controls_bindings_refuses_with_the_reason(
    ui: Ui, program: Program, base: Path
) -> None:
    """A5 (8b 24, FL 59; the code: `edits.rs` binding_move_reason, `flow_actions.js`
    bindingMoveWhy): two bindings on one control in one mode; the first refuses Move
    Earlier with "It is already the first binding.", the last Move Later with "It is
    already the last binding."; the refusal is `{ran: false, reason}`, it is greyed
    in the action list with the same reason and makes no Undo step; the middle move
    works. Fails on a build before FL 59: the binding rows are not greyed and the
    move answers ran true or a different sentence."""
    add_binding(program, 1, 1)
    add_binding(program, 1, 2)
    first, second = starts_of(program, 1)
    title = open_editor(ui)
    c = chart(ui, title)
    assert [b["start"] for b in bindings_of(c) if b["start"] in (first, second)] == [
        first,
        second,
    ], "the chart draws the two bindings in their order"

    refused = ui.act(title, "flowEditor.binding.moveEarlier", binding=first)
    assert refused == {"ran": False, "reason": FIRST_BINDING}, refused
    refused = ui.act(title, "flowEditor.binding.moveLater", binding=second)
    assert refused == {"ran": False, "reason": LAST_BINDING}, refused
    assert starts_of(program, 1) == [first, second], "a refusal moves nothing"

    moved = ui.act(title, "flowEditor.binding.moveLater", binding=first)
    assert moved.get("ran") is True, moved
    assert starts_of(program, 1) == [second, first]
    # `first` is now the last one: the same words from the other end.
    again = ui.act(title, "flowEditor.binding.moveLater", binding=first)
    assert again == {"ran": False, "reason": LAST_BINDING}, again
    ui.act(title, "flowEditor.undo")
    assert starts_of(program, 1) == [first, second], "one Undo takes the move back"


def test_a5_a_connection_at_the_end_of_its_point_refuses_with_the_connection_words(
    ui: Ui, program: Program, base: Path
) -> None:
    """A5, connection rows (answer 18 a: they stay in the menu, greyed; the CORRECTED
    line: the sentences say "connection", not "binding"): two connections leave one
    Tempo point; Move Earlier of the first answers "It is already the first
    connection.", Move Later of the last "It is already the last connection.", as
    `{ran: false, reason}`, and the order is unchanged. Fails before FL 59 (no
    reason, or `ran: true` with a no-op)."""
    tempo = add_binding(program, 1, 1, action="tempo")
    title = open_editor(ui)
    for _ in range(2):
        made = ui.act(
            title,
            "flowEditor.box.add",
            kind="map-to-vjoy",
            after={"box": tempo, "point": "short"},
        )
        assert made.get("ran") is True, made
    c = chart(ui, title)
    ours = sorted(
        (
            x
            for x in c["leaders"]
            if x["from"].get("box") == tempo and x["from"].get("point") == "short"
        ),
        key=lambda x: x["order"],
    )
    assert len(ours) == 2, c["leaders"]
    first, last = ours[0]["id"], ours[1]["id"]
    refused = ui.act(title, "flowEditor.connection.moveEarlier", connection=first)
    assert refused == {"ran": False, "reason": FIRST_CONNECTION}, refused
    refused = ui.act(title, "flowEditor.connection.moveLater", connection=last)
    assert refused == {"ran": False, "reason": LAST_CONNECTION}, refused
    moved = ui.act(title, "flowEditor.connection.moveLater", connection=first)
    assert moved.get("ran") is True, moved
    after = {x["id"]: x["order"] for x in chart(ui, title)["leaders"]}
    assert after[first] > after[last], "the move swapped the two"


# -- A7, A8 -------------------------------------------------------------------


def test_a7_a_box_of_an_unknown_kind_carries_the_error_mark_in_the_programs_words(
    ui: Ui, program: Program, tmp_path: Path
) -> None:
    """A7 (8b 26, FL 60; the code: chart.rs box_json, `unknown_note`): the chart's box
    of a kind this program doesn't have has `mark {kind: "error", text}` with the
    sentence "This program has no '<kind>' action. It is kept as it is and saved with
    the profile, but does nothing.", and its gate stays on the line (the binding still
    has gates). Fails on a build before FL 60: the box has no mark."""
    load_text(program, tmp_path / "Unknown.xml", UNKNOWN_PROFILE)
    title = open_editor(ui)
    c = chart(ui, title)
    assert box_of(c, "u1").get("mark") == {"kind": "error", "text": UNKNOWN_MARK}
    entry = next(b for b in bindings_of(c) if b["start"] == "s1")
    assert "mode" in entry["gate_places"], "its gate sits on its line as before"


def test_a8_a_change_mode_naming_a_missing_mode_says_so_in_words(
    ui: Ui, program: Program, tmp_path: Path
) -> None:
    """A8 (8b 34, FL 63; the code: chart.rs `missing_modes_text`, ChangeModeAction.qml,
    e5f6541b5): a Change Mode switching to a mode the profile lacks has the warning
    mark "Mode 'Ghost' isn't in this profile. Make it in Manage Modes or pick another
    mode."; its settings show those words too (not a blank Switch to mode box); one
    naming a mode that exists has no mark. Fails before FL 63: no mark and a blank
    settings box."""
    load_text(program, tmp_path / "Ghost.xml", _change_mode_profile("Ghost"))
    title = open_editor(ui)
    assert box_of(chart(ui, title), "cm").get("mark") == {
        "kind": "warning",
        "text": MISSING_MODE,
    }
    ui.act(title, "flowEditor.box.edit", box="cm")
    deadline = time.monotonic() + WAIT_S
    while not any(MISSING_MODE in str(i.get("text", "")) for i in items(ui, title)):
        assert time.monotonic() < deadline, "the settings never named the mode"
        time.sleep(POLL_S)
    ui.act(title, "flowEditor.box.cancel")
    ui.close(title)

    load_text(program, tmp_path / "Present.xml", _change_mode_profile("Default"))
    title = open_editor(ui)
    assert "mark" not in box_of(chart(ui, title), "cm")


# -- A9 -----------------------------------------------------------------------


def health_rows(program: Program, check: str) -> list[dict[str, Any]]:
    """`health.list {check}`'s findings, once Health has read the profile (a bounded
    wait: it answers not_ready while its search reads)."""
    deadline = time.monotonic() + WAIT_S
    while True:
        try:
            got = need(program, "health.list", check=check)
        except ctl.CallError as e:
            assert e.code == "not_ready", e
            got = {"count": 0, "rows": []}
        found = [c for row in got["rows"] for c in row["checks"]]
        if found:
            return found
        assert time.monotonic() < deadline, f"health.list {check} found nothing: {got}"
        time.sleep(POLL_S)


def test_a9_health_lists_the_loop_with_the_why_panels_two_sentences(
    program: Program, tmp_path: Path
) -> None:
    """A9 (8b 35, FL 61; the code: core/src/health/loops.rs): a loop with no Wait box
    is a `loop` finding labelled "Loop without a Wait box" whose `detail` is the hover
    reason and whose `fix` is the Why panel's two sentences word for word (the same
    constant feeds both, 2026-12-24). The Why PANEL itself is the Health window (not
    read here). Fails before FL 61: the fix is the old one-sentence words."""
    load_text(program, tmp_path / "Loop.xml", _loop_profile())
    found = health_rows(program, "loop")
    assert found[0]["label"] == LOOP_LABEL
    assert found[0]["detail"] == LOOP_WHY
    assert found[0]["fix"] == LOOP_FIX


def test_a9_a_vjoy_that_is_not_there_keeps_the_capital_f_of_the_glossary(
    program: Program, tmp_path: Path
) -> None:
    """A9, answer 5 a ("vJoy 9 is not Found." keeps its capital F: the glossary's
    words, not a fault; the code: health.rs `vjoy_cant_send_words`): Button 1's Map to
    vJoy sent to vJoy 9 is a `notFound` finding whose detail names vJoy 9 and says
    "not Found" with the capital F. Fails if a fix turns it into "not found"."""
    changes = {"00000000-0000-0000-0000-000000a71019": {"vjoy-device-id": "9"}}
    path = _edited(PROFILES / "avjoy_map_to_vjoy.xml", tmp_path, changes)
    need(program, "run.stop")
    if need(program, "state").get("unsaved"):
        need(program, "profile.save")
    need(program, "profile.load", path=str(path))
    found = health_rows(program, "notFound")
    details = [str(c["detail"]) for c in found]
    assert any(
        d.startswith("vJoy 9") and "not Found" in d and "not found" not in d
        for d in details
    ), details


# -- A11 ----------------------------------------------------------------------


def wait_held(program: Program, want: dict[str, list[int]]) -> dict[str, Any]:
    deadline = time.monotonic() + WAIT_S
    while True:
        held = need(program, "outputs.held")
        if held.get("vjoy") == want:
            return dict(held)
        assert time.monotonic() < deadline, f"outputs.held reads {held}, not {want}"
        time.sleep(POLL_S)


def test_a11_outputs_held_lists_the_vjoy_buttons_the_run_holds(
    program: Program, base: Path
) -> None:
    """A11 (FL 66; the code: test_mode/live.rs `live_held`, 13 S77): Button 1 -> vJoy
    1 Button 5 held by the Run is listed as `vjoy: {"1": [5]}` beside `keys` and
    `mouse`; letting go empties it; with no Run nothing is held. Fails before FL 66:
    the answer has only `keys` and `mouse`."""
    add_binding(program, 1, 5)
    assert need(program, "outputs.held").get("vjoy") == {}, "no Run, nothing held"
    need(program, "run.start")
    try:
        need(
            program,
            "input.simulate",
            device=STICK_ID,
            kind="button",
            id=1,
            value=True,
        )
        held = wait_held(program, {"1": [5]})
        assert "keys" in held and "mouse" in held, held
        need(
            program,
            "input.simulate",
            device=STICK_ID,
            kind="button",
            id=1,
            value=False,
        )
        wait_held(program, {})
    finally:
        need(program, "run.stop")


# -- A15 ----------------------------------------------------------------------


def two_bindings(program: Program) -> None:
    add_binding(program, 1, 1)
    add_binding(program, 2, 2)


def test_pause_and_resume_show_on_the_open_chart_without_a_press(
    ui: Ui, program: Program, base: Path
) -> None:
    """A15 (Pause/Resume at once; NOT YET MERGED: s2/central-optin d530e523d +
    b50d7af6d; the code: `FlowEditor::live`): with the editor open and the Run going,
    Pause draws each path's Pause gate (`gate_places.pause`, `gates.pause`) and Resume
    takes it away, with NO control pressed first (the old tests pressed one). Fails on
    a build without the fix: the chart keeps its old gates until the next press, so
    the bounded wait ends."""
    two_bindings(program)
    title = open_editor(ui)
    need(program, "run.start")
    need(program, "run.pause")
    wait_chart(
        ui,
        title,
        lambda c: all("pause" in b["gate_places"] for b in bindings_of(c)),
        "the Pause gates after Pause",
    )
    need(program, "run.resume")
    wait_chart(
        ui,
        title,
        lambda c: all("pause" not in b["gate_places"] for b in bindings_of(c)),
        "the Pause gates gone after Resume",
    )


def test_a_mode_switch_shows_on_the_open_chart_without_a_press(
    ui: Ui, program: Program, base: Path
) -> None:
    """A15, "or switching mode" (NOT YET MERGED, as above): with Combat (a mode with
    no parent) current the paths' Mode gates read "not active" on the open chart at
    once, and "active" again after the switch back. Fails on a build without the fix:
    the gates keep their old state until a press."""
    two_bindings(program)
    need(program, "modes.add", name="Combat")
    need(program, "modes.switch", mode="Default", wait=True)
    title = open_editor(ui)
    need(program, "run.start")
    try:
        need(program, "modes.switch", mode="Combat", wait=True)
        wait_chart(
            ui,
            title,
            lambda c: all(
                b["gates"]["mode"]["state"] == "not active" for b in bindings_of(c)
            ),
            "the Mode gates not active in Combat",
        )
        need(program, "modes.switch", mode="Default", wait=True)
        wait_chart(
            ui,
            title,
            lambda c: all(
                b["gates"]["mode"]["state"] == "active" for b in bindings_of(c)
            ),
            "the Mode gates active again in Default",
        )
    finally:
        need(program, "run.stop")
        need(program, "modes.switch", mode="Default", wait=True)


# -- GATES: a cut shows at once (16 S109, S376) ---------------------------------------------------


def test_a_cut_gate_leader_shows_on_the_open_chart_without_a_press(
    ui: Ui, program: Program, base: Path
) -> None:
    """GATES (16 S376, 13 S161; as A15): with the editor open, detaching a path's Claim leader
    lists it on the chart as loose with `cut` "input", unfolds that path's gates (`gates_fold`)
    and makes `bindings.get` say "detached", all with NO control pressed; the rejoin takes it all
    back. Fails on a build before the gates pass: the leader is refused, no gate leader is listed."""
    two_bindings(program)
    start = starts_of(program, 1)[0]
    title = open_editor(ui)
    answer = ui.act(title, "flowEditor.leader.detach", id=f"{start}/into-claim", end="input")
    assert answer["ran"] is True, answer
    wait_chart(
        ui,
        title,
        lambda c: any(
            x["id"] == f"{start}/into-claim" and x["cut"] == "input" and x["loose"]
            for x in c["leaders"]
        )
        and not box_of_start(c, start)["gates_fold"],
        "the cut Claim leader on the open chart",
    )
    assert need(program, "bindings.get", id=start)["gate_leaders"]["claim"] == "detached"
    answer = ui.act(
        title, "flowEditor.leader.reconnect", id=f"{start}/into-claim", end="input",
        box=f"{start}/claim",
    )
    assert answer["ran"] is True, answer
    wait_chart(
        ui,
        title,
        lambda c: box_of_start(c, start)["gates_fold"],
        "the gates folded again after the rejoin",
    )


def box_of_start(c: dict[str, Any], start: str) -> dict[str, Any]:
    return next(b for b in bindings_of(c) if b["start"] == start)
