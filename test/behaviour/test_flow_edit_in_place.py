# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""Editing each box's values right on the chart, end to end (EDIT-E2E; Spec: 16 S83-S92,
S324-S328; 13 S119, S170, S175; the edit-on-the-chart contract 4, 5.6).

The program in test mode on a temporary home (OSC's module file written before the start with
a "Mixer" target at 192.168.1.20:9000 and a second one), driven only through the control API and
the declared actions of contract section 4: `flowEditor.box.value.edit / choices / check / set /
cancel`, `flowEditor.boxes.edit / set` and the existing `box.ok`, `undo`, `redo`. A value is read
back the way a click would meet it: `box.value.edit` answers `{value, editor, text}` and
`box.value.cancel` closes it again (nothing changes). Nothing here imports the program's code.

Every test fails on a build from before this batch: none of the `flowEditor.box.value.*` ids
exists (`act` of an id the window doesn't declare is `not_found`), and a box shows no value
lines. The docstrings say which statement each covers.

Contract questions taken as the lead's a) under the overnight authority are marked "question N
a" where a test depends on one.
"""

from __future__ import annotations

import json
import shutil
import time
from collections.abc import Iterator
from pathlib import Path
from typing import Any

import mcp_ctl_client as ctl  # pyright: ignore[reportMissingImports]
import pytest
from parity_ui.harness import POLL_S, WAIT_S, Ui, exit_program, need, texts

from .harness import PROFILES, STICK_ID, AnotherCopyOpen, Program
from .osc_support import OSC_ID, module_doc, wait_until

EDITOR = "Binding Flow Editor"
RUNNING = "The profile is running."
NAME_TAKEN = "That name is taken."
TREAT_AS_ASKS = "Changing how this input is treated removes"  # 05 S46 (InputBehavior.qml:39-40)
FIRST_FREE_BUTTON = 20
MIXER = "t-mixer"
STAGE = "t-stage"
MIXER_HOST, MIXER_PORT = "192.168.1.20", 9000

Answer = dict[str, Any]


# -- fixtures -----------------------------------------------------------------


def _write_osc_module(home: Path) -> Path:
    """OSC's module file with two named targets, written before the start (as `OscRig` does)."""
    folder = home / ctl.USER_DATA_FOLDER / "modules" / "OSC"
    folder.mkdir(parents=True)
    (folder / "device.json").write_text(
        json.dumps({"format": 1, "id": OSC_ID, "name": "OSC"}), encoding="utf-8"
    )
    doc = module_doc(9)
    doc["targets"] = [
        {"id": MIXER, "name": "Mixer", "host": MIXER_HOST, "port": MIXER_PORT},
        {"id": STAGE, "name": "Stage", "host": "192.168.1.40", "port": 7000},
    ]
    path = folder / "module.json"
    path.write_text(json.dumps(doc, indent=2), encoding="utf-8")
    return path


@pytest.fixture(scope="module")
def program(tmp_path_factory: pytest.TempPathFactory) -> Iterator[Program]:
    """One program in test mode for this module, over a temporary home (`test.paths`)."""
    home = tmp_path_factory.mktemp("edit-in-place-home")
    _write_osc_module(home)
    started = Program(home)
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
def osc_file(program: Program) -> Path:
    home = Path(need(program, "test.paths")["home"])
    return home / ctl.USER_DATA_FOLDER / "modules" / "OSC" / "module.json"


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
    """A test profile loaded from a copy (the program saves nothing outside its home)."""
    path = tmp_path / "Edit In Place.xml"
    shutil.copy(PROFILES / "amore_load_profile.xml", path)
    need(program, "run.stop")
    if need(program, "state").get("unsaved"):
        need(program, "profile.save")
    need(program, "profile.load", path=str(path))
    return path


def _free_button(program: Program) -> int:
    rows = need(program, "bindings.list", device=STICK_ID)["bindings"]
    used = {int(r["input"]["id"]) for r in rows if r["input"]["type"] == "button"}
    number = FIRST_FREE_BUTTON
    while number in used:
        number += 1
    return number


# -- small helpers over the control API ---------------------------------------


def editor_title(ui: Ui) -> str:
    deadline = time.monotonic() + WAIT_S
    while True:
        found = [t for t in ui.shown_titles() if EDITOR in t]
        if found:
            return found[0]
        assert time.monotonic() < deadline, f"no shown window titled '{EDITOR}'"
        time.sleep(POLL_S)


def run(ui: Ui, action: str, **args: Any) -> Answer:  # noqa: ANN401
    """One declared action of the editor, its arguments passed as they are (so a `confirm`
    argument of `box.value.set` is the action's own, not the call's)."""
    call: dict[str, Any] = {"window": editor_title(ui), "action": "flowEditor." + action}
    if args:
        call["args"] = args
    return dict(ui.call("action.run", **call))


def new_box(ui: Ui, kind: str, **args: Any) -> str:  # noqa: ANN401
    answer = run(ui, "box.add", kind=kind, **args)
    assert answer.get("ran") is True and answer["result"].get("box"), answer
    return str(answer["result"]["box"])


def set_value(ui: Ui, box: str, key: str, to: Any, **more: Any) -> Answer:  # noqa: ANN401
    return run(ui, "box.value.set", box=box, value=key, to=to, **more)


def shown(ui: Ui, box: str, key: str) -> str:
    """A value's text as the editor opens it; the editor is closed again."""
    opened = run(ui, "box.value.edit", box=box, value=key)
    assert opened.get("ran") is True, opened
    text = str(opened["result"]["text"])
    assert run(ui, "box.value.cancel").get("ran") is True
    return text


def choices(ui: Ui, box: str, key: str) -> list[dict[str, Any]]:
    answer = run(ui, "box.value.choices", box=box, value=key)
    assert answer.get("ran") is True, answer
    return list(answer["result"]["choices"])


def choice_value(rows: list[dict[str, Any]], text: str) -> Any:  # noqa: ANN401
    found = [r for r in rows if r["text"] == text]
    assert len(found) == 1, f"no single choice '{text}' in {[r['text'] for r in rows]}"
    return found[0]["value"]


def graph(program: Program, start: str) -> dict[str, Any]:
    return dict(need(program, "bindings.get", id=start))


def open_editor_with_binding(ui: Ui, program: Program, control: str) -> str:
    """The editor opened on a free control and a binding made on it (`flowEditor.binding.add`);
    the binding's id, which is its start's."""
    mode = str(need(program, "state")["mode"])
    ui.call(
        "window.open",
        id="tools.bindingFlowEditor",
        args={"device": STICK_ID, "control": control, "mode": mode},
    )
    editor_title(ui)
    answer = run(ui, "binding.add", device=STICK_ID, control=control, mode=mode)
    assert answer.get("ran") is True, answer
    return str(answer["result"]["binding"])


@pytest.fixture
def claims_eight_buttons(program: Program) -> Iterator[None]:
    """vJoy 1's module claims only Buttons 1-8 (its test-mode file claims every button), so the
    vJoy driver's list holds outputs it doesn't claim; read at the next `profile.load` (the
    `profile` fixture's). Put back after the test: the program is the module's."""
    home = Path(need(program, "test.paths")["home"])
    path = home / ctl.USER_DATA_FOLDER / "modules" / "vJoy 1" / "module.json"
    kept = path.read_text(encoding="utf-8")
    doc = json.loads(kept)
    doc["claim"]["buttons"] = list(range(1, 9))
    path.write_text(json.dumps(doc, indent=2), encoding="utf-8")
    try:
        yield
    finally:
        path.write_text(kept, encoding="utf-8")


@pytest.fixture
def start(ui: Ui, program: Program, profile: Path) -> str:
    return open_editor_with_binding(ui, program, f"button {_free_button(program)}")


@pytest.fixture
def osc_boxes(ui: Ui, start: str) -> list[str]:
    """Three Send OSC boxes side by side behind the start, each sending to Mixer (the mock-ups'
    profile: one target shared by three boxes). Each is connected from the start's `out`: an
    output box has no point of its own to chain the next from (16 S48). Each gets an address
    of its own, so none is unfinished: a save leaves unfinished boxes out of the file and the
    open profile (04 S11)."""
    boxes = [new_box(ui, "send-osc", after={"box": start, "point": "out"}) for _ in range(3)]
    for n, box in enumerate(boxes, start=1):
        assert set_value(ui, box, "target", MIXER)["ran"] is True
        assert set_value(ui, box, "address", f"/mixer/{n}")["ran"] is True
    return boxes


# -- the lines and one value ----------------------------------------------------


def test_a_send_osc_box_shows_its_values_as_lines(ui: Ui, osc_boxes: list[str]) -> None:
    """16 S67, S324 (picture C-4): a Send OSC box shows its target and the target's address
    ("Mixer", "192.168.1.20:9000") and its Address on lines of their own, and each value opens
    as the declared editor says. Fails today: a box has one `line`, and `box.value.edit` is
    `not_found`."""
    box = osc_boxes[0]
    assert set_value(ui, box, "address", "/mixer/fader1")["ran"] is True
    on_chart = " ".join(texts(ui.call("window.read", window=editor_title(ui))["items"]))
    for part in ("Mixer", f"{MIXER_HOST}:{MIXER_PORT}", "/mixer/fader1"):
        assert part in on_chart, f"'{part}' is not on the chart: {on_chart}"
    opened = run(ui, "box.value.edit", box=box, value="address")
    assert opened["ran"] is True and opened["result"]["editor"] == "text", opened
    assert opened["result"]["text"] == "/mixer/fader1", opened
    assert run(ui, "box.value.cancel")["ran"] is True
    assert shown(ui, box, "target_address") == f"{MIXER_HOST}:{MIXER_PORT}"
    # A key the box lacks is bad_args and lists its keys (13 S170's form).
    with pytest.raises(ctl.CallError) as bad:
        run(ui, "box.value.edit", box=box, value="no-such-value")
    assert bad.value.code == "bad_args" and "address" in str(bad.value), str(bad.value)


def test_a_set_is_one_undo_step_and_redo_puts_it_back(
    ui: Ui, program: Program, osc_boxes: list[str]
) -> None:
    """16 S88, S324: `box.value.set` on Send OSC's Address is one step; `flowEditor.undo` takes
    it back and `flowEditor.redo` puts it back; setting what is already there is no step (05
    S24). Fails today: no `box.value.set`."""
    box = osc_boxes[0]
    before = shown(ui, box, "address")
    assert set_value(ui, box, "address", "/mixer/fader9")["ran"] is True
    assert shown(ui, box, "address") == "/mixer/fader9"
    assert set_value(ui, box, "address", "/mixer/fader9") == {"ran": True}  # no second step
    assert run(ui, "undo")["ran"] is True
    assert shown(ui, box, "address") == before, "one Undo takes the one step back"
    assert run(ui, "redo")["ran"] is True
    assert shown(ui, box, "address") == "/mixer/fader9"


def test_value_check_names_a_bad_value_and_changes_nothing(ui: Ui, osc_boxes: list[str]) -> None:
    """16 S324 (C-3's red frame): `box.value.check` answers `{ok: false, reason}` for a target
    address that is not host:port and `{ok: true}` for one that is; neither changes the box.
    Fails today: no `box.value.check`."""
    box = osc_boxes[0]
    before = shown(ui, box, "target_address")
    bad = run(ui, "box.value.check", box=box, value="target_address", text="not an address")
    assert bad["ran"] is True and bad["result"]["ok"] is False and bad["result"]["reason"], bad
    good = run(ui, "box.value.check", box=box, value="target_address", text="10.0.0.1:9100")
    assert good["ran"] is True and good["result"]["ok"] is True, good
    assert shown(ui, box, "target_address") == before


# -- a shared item (answer 2, S325) -----------------------------------------------


def test_a_shared_address_changes_every_box_and_saves_in_one_write(
    ui: Ui, program: Program, osc_boxes: list[str], osc_file: Path
) -> None:
    """16 S325, 09 S47: the Mixer target's address changed from one box shows on all three; the
    change is unsaved (`state`'s `unsaved`: no title carries a * mark, 16 S54, 01 S57); the
    module file is untouched until `profile.save`, which writes it in one write (one new History
    entry for the save); then Undo makes it unsaved again and puts the three back. Fails today:
    no `box.value.set`, and the box has no shared value."""
    first, second, third = osc_boxes
    assert osc_file.exists(), osc_file
    mtime = osc_file.stat().st_mtime_ns
    assert shown(ui, first, "target_address") == f"{MIXER_HOST}:{MIXER_PORT}"
    need(program, "profile.save")  # a clean start: unsaved only by the edit below
    assert need(program, "state")["unsaved"] is False
    entries = len(need(program, "history.list")["entries"])

    assert set_value(ui, first, "target_address", "192.168.1.30:9100")["ran"] is True
    for box in osc_boxes:
        assert shown(ui, box, "target_address") == "192.168.1.30:9100", box
    assert need(program, "state")["unsaved"] is True
    stored = json.loads(osc_file.read_text(encoding="utf-8"))["targets"]
    assert osc_file.stat().st_mtime_ns == mtime and stored[0]["host"] == MIXER_HOST, "not yet"

    need(program, "profile.save")
    after = json.loads(osc_file.read_text(encoding="utf-8"))["targets"]
    mixer = next(t for t in after if t["id"] == MIXER)
    assert (mixer["host"], mixer["port"]) == ("192.168.1.30", 9100), after
    assert next(t for t in after if t["id"] == STAGE)["host"] == "192.168.1.40", "others stay"
    assert len(need(program, "history.list")["entries"]) == entries + 1, "one entry for the save"

    assert run(ui, "undo")["ran"] is True
    assert need(program, "state")["unsaved"] is True, "Undo of a saved shared edit is unsaved again"
    assert shown(ui, third, "target_address") == f"{MIXER_HOST}:{MIXER_PORT}"
    assert shown(ui, second, "target_address") == f"{MIXER_HOST}:{MIXER_PORT}"


# -- Map to vJoy's list (answers 5 and 6; C-5b, C-5c) -------------------------------


def test_the_vjoy_output_list_holds_used_and_not_claimed_rows(
    ui: Ui, program: Program, claims_eight_buttons: None, start: str
) -> None:
    """16 S326, S263-S264: Map to vJoy's Output list shows an output another control sends to as
    `used` (chooseable, with the record's tooltip) and an output the module doesn't claim as
    `notClaimed` (a set to it is refused with that tooltip and changes nothing); a set to the
    used one works; Health's Used twice names the same output. Fails today: no
    `box.value.choices`, no states."""
    first = new_box(ui, "map-to-vjoy", after={"box": start, "point": "out"})
    # "Used" is another control sending to the output (contract 3.6), and an output box has no
    # point to chain from (16 S48): the second box is on a second free button's binding.
    other = run(
        ui,
        "binding.add",
        device=STICK_ID,
        control=f"button {_free_button(program)}",
        mode=str(need(program, "state")["mode"]),
    )
    assert other.get("ran") is True, other
    other_start = str(other["result"]["binding"])
    assert other_start != start
    second = new_box(ui, "map-to-vjoy", after={"box": other_start, "point": "out"})
    rows = choices(ui, first, "output")
    normal = next(r for r in rows if r["state"] == "normal" and not r["selected"])
    assert run(ui, "box.value.set", box=first, value="output", to=normal["value"])["ran"] is True
    # The second box lists the first's output as used, with the tooltip, still chooseable.
    used = next(r for r in choices(ui, second, "output") if r["value"] == normal["value"])
    assert used["state"] == "used" and "used by" in str(used["note"]), used
    assert "may overwrite each other" in str(used["tip"]), used
    assert set_value(ui, second, "output", used["value"])["ran"] is True
    # Health reads the open profile through the search index, which follows a change a moment
    # later (about 0.5 s here): wait, bounded, until its Used twice has a row (`health.list` is
    # no call wait.until may poll).
    assert wait_until(lambda: need(program, "health.list", check="usedTwice")["count"] > 0), (
        "Health's Used twice found nothing"
    )
    flagged = json.dumps(need(program, "health.list", check="usedTwice"))
    assert str(normal["text"]) in flagged, f"Health's Used twice doesn't name {normal['text']}"
    # A row the module doesn't claim is refused with its tooltip (the glossary's words).
    unclaimed = [r for r in choices(ui, second, "output") if r["state"] == "notClaimed"]
    assert unclaimed, "the vJoy driver's list holds an output vJoy 1's module doesn't claim"
    row = unclaimed[0]
    assert row["tip"] and "isn't claimed" in row["tip"], row
    refused = set_value(ui, second, "output", row["value"])
    assert refused == {"ran": False, "reason": row["tip"]}, refused
    assert shown(ui, second, "output") == str(used["text"]), "the box is as it was"


# -- Change Mode: New Mode... ---------------------------------------------------


def test_new_mode_makes_a_mode_in_one_step_and_undo_removes_it(
    ui: Ui, start: str
) -> None:
    """16 S327: Change Mode's target list ends in New Mode...; `to: {new: "Patrol"}` makes the
    mode and points the box at it in one step "New mode Patrol", Undo removes both; a name taken
    (compared without case, "combat") is refused "That name is taken." and changes nothing.
    Fails today: no `box.value.set`."""
    box = new_box(ui, "change-mode")
    modes_before = [m["text"] for m in choices(ui, box, "target") if m["state"] != "new"]
    taken = modes_before[0].lower()
    refused = set_value(ui, box, "target", {"new": taken})
    assert refused == {"ran": False, "reason": NAME_TAKEN}, refused
    assert [m["text"] for m in choices(ui, box, "target") if m["state"] != "new"] == modes_before

    assert set_value(ui, box, "target", {"new": "Patrol"})["ran"] is True
    assert "Patrol" in [m["text"] for m in choices(ui, box, "target")]
    assert run(ui, "undo")["ran"] is True
    assert "Patrol" not in [m["text"] for m in choices(ui, box, "target")]


# -- the profile running ------------------------------------------------------------


def test_with_the_profile_running_every_set_is_refused(
    ui: Ui, program: Program, osc_boxes: list[str]
) -> None:
    """16 S92, 13 S175: while the profile runs, `box.value.edit`, `set` and `boxes.edit` all
    answer `{ran: false, reason: "The profile is running."}` and change nothing; looking
    (`choices`) still works. Fails today: the ids are not declared."""
    box = osc_boxes[0]
    before = shown(ui, box, "address")
    need(program, "run.start")
    try:
        want = {"ran": False, "reason": RUNNING}
        assert set_value(ui, box, "address", "/x") == want
        assert run(ui, "box.value.edit", box=box, value="address") == want
        assert run(ui, "boxes.edit", boxes=",".join(osc_boxes[:2])) == want
        assert run(ui, "box.value.choices", box=box, value="target")["ran"] is True
    finally:
        need(program, "run.stop")
    assert shown(ui, box, "address") == before


# -- several boxes at once (question 3 a) ---------------------------------------------


def test_edit_settings_of_three_boxes_is_one_undo_step(
    ui: Ui, program: Program, osc_boxes: list[str]
) -> None:
    """16 S83, S328 (question 3 a): "Edit Settings of 3 Boxes..." opens one window over three
    drafts; `boxes.set` changes the window's copy only; `box.ok` writes all three as ONE step;
    one Undo takes all three back; Cancel writes nothing. Fails today: no `boxes.edit`."""
    before = [shown(ui, b, "address") for b in osc_boxes]
    opened = run(ui, "boxes.edit", boxes=",".join(osc_boxes))
    assert opened["ran"] is True, opened
    assert opened["result"]["form"] == "qml/FlowBoxesSettings.qml", opened
    assert run(ui, "boxes.set", value="address", to="/bus/1")["ran"] is True
    assert [shown(ui, b, "address") for b in osc_boxes] == before, "nothing applied before OK"
    assert run(ui, "box.cancel")["ran"] is True
    assert [shown(ui, b, "address") for b in osc_boxes] == before, "Cancel writes nothing"

    assert run(ui, "boxes.edit", boxes=",".join(osc_boxes))["ran"] is True
    assert run(ui, "boxes.set", value="address", to="/bus/1")["ran"] is True
    assert run(ui, "box.ok")["ran"] is True
    assert [shown(ui, b, "address") for b in osc_boxes] == ["/bus/1"] * 3
    assert run(ui, "undo")["ran"] is True
    assert [shown(ui, b, "address") for b in osc_boxes] == before, "one Undo for the three"


# -- keys: F2, Tab, Esc (16 S84) -------------------------------------------------------


def test_f2_tab_and_escape_drive_the_editor(ui: Ui, osc_boxes: list[str], program: Program) -> None:
    """16 S84-S86: F2 on the one selected box opens its first value; Tab moves to the next value
    of the box, and Esc closes the editor changing nothing. Sent with `window.key`. Fails today:
    F2 opens the settings window instead of an in-place editor."""
    box = osc_boxes[0]
    title = editor_title(ui)
    assert run(ui, "select.box", box=box)["ran"] is True
    before = shown(ui, box, "target")
    need(program, "window.key", window=title, keys="F2")
    editing = ui.call("window.read", window=title)["items"]
    first = " ".join(texts(editing))
    assert "Editing:" in first and "one Undo step" in first, first
    need(program, "window.key", window=title, keys="Tab")
    second = " ".join(texts(ui.call("window.read", window=title)["items"]))
    assert second != first, "Tab moved to the next value of the box"
    need(program, "window.key", window=title, keys="Escape")
    assert run(ui, "box.value.cancel").get("ran") is False, "Esc already closed it"
    assert shown(ui, box, "target") == before


# -- the control box (round 3 ruling 5; 16 S85, 05 S46) --------------------------------------


def test_a_control_boxs_note_is_set_in_place_and_undone(ui: Ui, start: str) -> None:
    """16 S85, 3.11: the control box's Note is set with `box.value.set` on the start's id, one
    step "Edit <control>: Note"; Undo takes it back. Fails today: the control box has no
    `box.value.set`."""
    assert set_value(ui, start, "note", "Gear lever")["ran"] is True
    assert shown(ui, start, "note") == "Gear lever"
    assert run(ui, "undo")["ran"] is True
    assert "Gear lever" not in str(need_note(ui, start))


def need_note(ui: Ui, start: str) -> str:
    """The note after an Undo: an empty Note has no line, so a read may refuse; both mean none."""
    opened = run(ui, "box.value.edit", box=start, value="note")
    if opened.get("ran") is True:
        run(ui, "box.value.cancel")
        return str(opened["result"]["text"])
    return ""


def test_treat_as_asks_the_05_s46_question_and_confirm_makes_one_step(
    ui: Ui, program: Program, profile: Path
) -> None:
    """05 S46, 16 S85: an axis control's Treat as, changed while the start has connections, is
    refused without `confirm` with the question's text and changes nothing; with `confirm: true`
    it is one step that removes the connections and Undo puts them back. Fails today: no
    `box.value.set` on a control box."""
    rows = need(program, "bindings.list", device=STICK_ID)["bindings"]
    used = {int(r["input"]["id"]) for r in rows if r["input"]["type"] == "axis"}
    axis = next(n for n in range(1, 9) if n not in used)
    start = open_editor_with_binding(ui, program, f"axis {axis}")
    box = new_box(ui, "map-to-vjoy")
    connected = len(graph(program, start)["connections"])
    assert connected >= 1
    button = choice_value(choices(ui, start, "treat_as"), "Button")

    refused = set_value(ui, start, "treat_as", button)
    assert refused["ran"] is False and str(refused["reason"]).startswith(TREAT_AS_ASKS), refused
    assert len(graph(program, start)["connections"]) == connected, "nothing changed"

    done = set_value(ui, start, "treat_as", button, confirm=True)
    assert done["ran"] is True, done
    assert graph(program, start)["connections"] == [], "the connections went in the same step"
    assert run(ui, "undo")["ran"] is True
    assert len(graph(program, start)["connections"]) == connected, "one Undo puts them back"
    assert box in [b["id"] for b in graph(program, start)["boxes"]]
