# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""The Binding Flow Editor's views and the Overview's checks, end to end (VIEWS-E2E;
Spec: 16 S55, S59, S62, S63, S66, S102, S141; 13 S169; the contract
review/layout/2026-12-25-view-contract.md 2.3-2.8; the user, 2026-12-25, "approved all",
89 a-99 a).

Before the View pass there is no view list: every test fails on the base (pf9/gates4
1c18f401b) at its first step: `flowEditor.view.open`, `view.switch`, `view.close` and
`overview.check` are not declared (the act is refused), and the editor has no `viewsJson`.

The program in test mode on a test copy, driven only through the control API (`action.run` of
the editor's declared ids, `window.read`, `profile.load`, `profile.save`, `history.list`).
Nothing here imports the program's code. The profile: two modes, Default (the Test Stick's
Button 1 and Button 2) and Combat (its Button 3), each binding a vJoy button.

Reads: ONE seam, `views(ui, title)`, the editor's `viewsJson` (contract 2.4) as the text of
the window item named `flowViews` (the View dropdown, FlowViewPicker.qml, whose `text` is the
editor's `viewsJson`) in `window.read` with details. The window is made 1500 x 1100 when it
opens: at its first size the Setup panel, which holds the dropdown, is folded away and not read.
Status words are the item `flowStatusShown` (16 S66). The chart is `window.read`'s `flowEditor`
key. The pan cannot be set through the control API (no action pans; a zoom step moves it), and
the editor's record of it (`panX`/`panY`) is the one QML told at the last call that left the
view, so the pan is checked by where a box of the view is drawn (its item's x and y).

Ids of the Setup rows (contract 2.6): `<uuid>/` (a device), `<uuid>/<control text>`,
`mode/<name>`.
"""

from __future__ import annotations

import json
import re
import time
from collections.abc import Callable, Iterator
from pathlib import Path
from typing import Any

import mcp_ctl_client as ctl  # pyright: ignore[reportMissingImports]
import pytest
from parity_ui import wtools
from parity_ui.harness import POLL_S, WAIT_S, Ui, exit_program, need

from .harness import STICK_ID, AnotherCopyOpen, Program

EDITOR = "Binding Flow Editor"
VIEWS_ITEM = "flowViews"  # the View dropdown; its text is `viewsJson`
STATUS_SHOWN = "flowStatusShown"
VIEW_OPEN = "flowEditor.view.open"
VIEW_SWITCH = "flowEditor.view.switch"
VIEW_CLOSE = "flowEditor.view.close"
CHECK = "flowEditor.overview.check"
SHOW_CONTROL = "flowEditor.show.control"
SHOW_EVERYTHING = "flowEditor.show.everything"
SETUP_SELECT = "flowEditor.setup.select"
ZOOM = "flowEditor.zoom"
SELECT_BOX = "flowEditor.select.box"

DEVICE_ROW = f"{STICK_ID}/"
BUTTON1 = f"{STICK_ID}/button 1"
BUTTON3 = f"{STICK_ID}/button 3"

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

# (device, button, mode): Default has Buttons 1 and 2, Combat has Button 3.
BINDINGS = [(STICK_ID, 1, "Default"), (STICK_ID, 2, "Default"), (STICK_ID, 3, "Combat")]


# -- fixtures -----------------------------------------------------------------


@pytest.fixture(scope="module")
def program(tmp_path_factory: pytest.TempPathFactory) -> Iterator[Program]:
    started = Program(tmp_path_factory.mktemp("views-home"))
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


class Rig:
    """The loaded profile."""

    def __init__(self, path: Path) -> None:
        self.path = path


def _load(program: Program, tmp_path: Path, extra: list[tuple[str, int, str]]) -> Rig:
    path = tmp_path / "Views.xml"
    path.write_text(BASE, encoding="utf-8")
    need(program, "run.stop")
    if need(program, "state").get("unsaved"):
        need(program, "profile.save")
    need(program, "profile.load", path=str(path))
    need(program, "modes.add", name="Combat")
    for device, button, mode in [*BINDINGS, *extra]:
        need(
            program,
            "bindings.add",
            device=device,
            input={"type": "button", "id": button},
            mode=mode,
            action={
                "type": "map-to-vjoy",
                "settings": {"vjoy-device-id": 1, "vjoy-input-id": button},
            },
        )
    need(program, "modes.switch", mode="Default", wait=True)
    need(program, "profile.save")
    return Rig(path)


@pytest.fixture
def rig(program: Program, tmp_path: Path) -> Iterator[Rig]:
    yield _load(program, tmp_path, [])
    need(program, "run.stop")


# -- small helpers ------------------------------------------------------------


def editor_title(ui: Ui) -> str:
    deadline = time.monotonic() + WAIT_S
    while True:
        found = [t for t in ui.shown_titles() if EDITOR in t]
        if found:
            return found[0]
        assert time.monotonic() < deadline, f"no shown window titled '{EDITOR}'"
        time.sleep(POLL_S)


def open_editor(ui: Ui, **args: Any) -> str:  # noqa: ANN401
    """The editor, opened as `window.open` does (with no args: showing the profile's current
    view, 16 S141), made 1500 x 1100 so the Setup panel, which holds the View dropdown, is shown
    (a narrow window folds it away); its title."""
    call: dict[str, Any] = {"id": "tools.bindingFlowEditor"}
    if args:
        call["args"] = args
    ui.call("window.open", **call)
    title = editor_title(ui)
    wtools.resize(ui, title, 1500, 1100)
    return title


def ran(ui: Ui, title: str, action: str, **args: Any) -> dict[str, Any]:  # noqa: ANN401
    answer = dict(ui.act(title, action, **args))
    assert answer.get("ran") is True, (action, args, answer)
    return answer


def refusal(ui: Ui, title: str, action: str, **args: Any) -> str:  # noqa: ANN401
    """The sentence a refused run gives: `{"ran": False, "reason": ...}` or a call error."""
    try:
        answer = dict(ui.act(title, action, **args))
    except ctl.CallError as e:
        return str(e)
    assert answer.get("ran") is False, (action, args, answer)
    return str(answer.get("reason", answer))


def chart(ui: Ui, title: str) -> dict[str, Any]:
    return dict(ui.call("window.read", window=title)["flowEditor"])


def _items(ui: Ui, title: str) -> list[dict[str, Any]]:
    return list(ui.call("window.read", window=title, details=True)["items"])


def views(ui: Ui, title: str) -> dict[str, Any]:
    """The editor's `viewsJson` (contract 2.4). THE ONE SEAM for the view list."""
    found = [i for i in _items(ui, title) if i.get("name") == VIEWS_ITEM]
    assert found, f"no {VIEWS_ITEM} item: the editor shows no view list"
    return dict(json.loads(str(found[0].get("text", ""))))


def wait_views(ui: Ui, title: str, ok: Callable[[dict[str, Any]], bool]) -> dict[str, Any]:
    deadline = time.monotonic() + WAIT_S
    while True:
        got = views(ui, title)
        if ok(got):
            return got
        assert time.monotonic() < deadline, f"the view list reads {got}"
        time.sleep(POLL_S)


def status(ui: Ui, title: str) -> str:
    found = [str(i.get("text", "")) for i in _items(ui, title) if i.get("name") == STATUS_SHOWN]
    assert found, f"no {STATUS_SHOWN} item in the status bar"
    return found[0]


def wait_status(ui: Ui, title: str, ok: Callable[[str], bool]) -> str:
    deadline = time.monotonic() + WAIT_S
    while True:
        got = status(ui, title)
        if ok(got):
            return got
        assert time.monotonic() < deadline, f"the status bar shows {got!r}"
        time.sleep(POLL_S)


def ids_of(v: dict[str, Any]) -> list[str]:
    return [str(x["id"]) for x in v["views"]]


def start_ids(c: dict[str, Any]) -> set[str]:
    """The drawn bindings, by their start box (the chart's `bindings[].start`)."""
    return {str(b["start"]) for b in c["bindings"]}


def selected_boxes(ui: Ui, title: str) -> set[str]:
    return {
        str(i["name"]).removeprefix("flowBox:")
        for i in _items(ui, title)
        if str(i.get("name", "")).startswith("flowBox:") and i.get("selected") is True
    }


def box_at(ui: Ui, title: str, box: str) -> tuple[int, int]:
    """Where the box is drawn in the window (its item's x and y), once two reads agree: the
    view's pan and zoom put it there."""
    def read() -> tuple[int, int]:
        found = [i for i in _items(ui, title) if i.get("name") == f"flowBox:{box}"]
        assert found, f"box {box} is not drawn"
        return int(found[0]["x"]), int(found[0]["y"])

    last = read()
    deadline = time.monotonic() + WAIT_S
    while True:
        time.sleep(POLL_S)
        now = read()
        if now == last:
            return now
        assert time.monotonic() < deadline, f"box {box} does not stay put: {last}, {now}"
        last = now


def wait_box_at(ui: Ui, title: str, box: str, place: tuple[int, int]) -> None:
    deadline = time.monotonic() + WAIT_S
    while (now := box_at(ui, title, box)) != place:
        assert time.monotonic() < deadline, f"box {box} is drawn at {now}, not {place}"
        time.sleep(POLL_S)


def overview_editor(ui: Ui) -> str:
    """The editor on the Overview with everything checked and no other view open: opened with no
    row (a row way in opens that row's control view, 16 S142), on a new profile that is the
    Overview (16 S141)."""
    title = open_editor(ui)
    ran(ui, title, SHOW_EVERYTHING)
    wait_views(ui, title, lambda v: v["current"] == "overview")
    return title


# -- the four ids and the view list (2.4, 2.7) ---------------------------------


def test_open_switch_and_close_a_view_through_the_ids(ui: Ui, rig: Rig) -> None:
    """2.7: `view.open` adds a control view (or a device view with no control) at the end and
    shows it; opening an open one switches to it; `view.switch` and `view.close` take its id
    or `overview`. Fails on the base: `flowEditor.view.open` is not declared."""
    title = overview_editor(ui)
    first = views(ui, title)
    assert ids_of(first) == ["overview"]
    assert first["views"][0]["closable"] is False
    ran(ui, title, VIEW_OPEN, device=STICK_ID, control="button 1")
    v = wait_views(ui, title, lambda x: len(x["views"]) == 2)
    assert v["current"] == ids_of(v)[1] and ids_of(v)[1].endswith("/button 1")
    assert v["views"][1]["kind"] == "control" and v["views"][1]["closable"] is True
    ran(ui, title, VIEW_OPEN, device=STICK_ID)
    v = wait_views(ui, title, lambda x: len(x["views"]) == 3)
    assert v["views"][2]["kind"] == "device" and ids_of(v)[2].endswith("/")
    # Opening an open view only shows it: still three.
    ran(ui, title, VIEW_OPEN, device=STICK_ID, control="button 1")
    v = wait_views(ui, title, lambda x: x["current"].endswith("/button 1"))
    assert len(v["views"]) == 3
    ran(ui, title, VIEW_SWITCH, view="overview")
    wait_views(ui, title, lambda x: x["current"] == "overview")
    ran(ui, title, VIEW_SWITCH, view=ids_of(v)[2])
    wait_views(ui, title, lambda x: x["current"] == ids_of(v)[2])
    ran(ui, title, VIEW_CLOSE, view=ids_of(v)[1])
    after = wait_views(ui, title, lambda x: len(x["views"]) == 2)
    assert ids_of(after) == ["overview", ids_of(v)[2]]
    assert after["current"] == ids_of(v)[2], "closing a view that is not shown leaves the shown one"


def test_the_serial_goes_up_at_each_switch_open_and_close(ui: Ui, rig: Rig) -> None:
    """2.4: `serial` goes up at each switch, open and close of the shown view (and at a load):
    QML applies the stored pan only when it changed. Closing a view that is not shown leaves the
    shown view and its serial as they are (a new serial would put back the pan kept at the last
    switch over the one the person has panned to since). Fails on the base: no `viewsJson`."""
    title = overview_editor(ui)
    seen = [views(ui, title)["serial"]]
    for action, args in (
        (VIEW_OPEN, {"device": STICK_ID, "control": "button 2"}),
        (VIEW_SWITCH, {"view": "overview"}),
        (VIEW_SWITCH, {"view": f"{STICK_ID}/button 2"}),
        (VIEW_CLOSE, {"view": f"{STICK_ID}/button 2"}),  # the shown one: the Overview is shown
        (VIEW_OPEN, {"device": STICK_ID, "control": "button 1"}),
        (VIEW_SWITCH, {"view": "overview"}),
    ):
        ran(ui, title, action, **args)
        seen.append(wait_views(ui, title, lambda x, s=seen[-1]: x["serial"] > s)["serial"])
    assert seen == sorted(set(seen)), seen
    ran(ui, title, VIEW_CLOSE, view=f"{STICK_ID}/button 1")  # not shown
    after = wait_views(ui, title, lambda x: len(x["views"]) == 1)
    assert after["current"] == "overview" and after["serial"] == seen[-1], (after, seen)


def test_each_view_keeps_its_zoom_and_selection(ui: Ui, rig: Rig) -> None:
    """2.4 and 16 S102: zoom and selection (and the pan record) are per view; switching away
    and back finds them as left; a new view starts at 100 with nothing selected. Fails on the
    base: `view.open` is not declared (and one zoom serves the whole window)."""
    title = overview_editor(ui)
    ran(ui, title, ZOOM, percent=150)
    start = sorted(start_ids(chart(ui, title)))
    box = str(chart(ui, title)["boxes"][0]["id"])
    ran(ui, title, SELECT_BOX, box=box)
    wait_views(ui, title, lambda x: x["zoom"] == 150)
    in_overview = box_at(ui, title, box)
    ran(ui, title, VIEW_OPEN, device=STICK_ID, control="button 1")
    fresh = wait_views(ui, title, lambda x: x["current"].endswith("/button 1"))
    assert fresh["zoom"] == 100, "a new view starts at 100"
    assert selected_boxes(ui, title) == set(), "a new view starts with nothing selected"
    ran(ui, title, ZOOM, percent=60)
    wait_views(ui, title, lambda x: x["zoom"] == 60)
    ran(ui, title, VIEW_SWITCH, view="overview")
    back = wait_views(ui, title, lambda x: x["current"] == "overview")
    assert back["zoom"] == 150
    wait_box_at(ui, title, box, in_overview)
    assert selected_boxes(ui, title) == {box}
    assert sorted(start_ids(chart(ui, title))) == start
    ran(ui, title, VIEW_SWITCH, view=ids_of(fresh)[-1])
    again = wait_views(ui, title, lambda x: x["current"].endswith("/button 1"))
    assert again["zoom"] == 60


def test_closing_the_shown_view_shows_the_overview(ui: Ui, rig: Rig) -> None:
    """2.4, 99 a: closing the view that is shown shows the Overview. Fails on the base: no
    `view.close`."""
    title = overview_editor(ui)
    ran(ui, title, VIEW_OPEN, device=STICK_ID, control="button 1")
    shown = wait_views(ui, title, lambda x: x["current"].endswith("/button 1"))["current"]
    ran(ui, title, VIEW_CLOSE, view=shown)
    v = wait_views(ui, title, lambda x: len(x["views"]) == 1)
    assert v["current"] == "overview"
    assert start_ids(chart(ui, title)) != set(), "the Overview draws its checked parts again"


def test_the_overview_cannot_be_closed(ui: Ui, rig: Rig) -> None:
    """2.4, 2.7, 99 a: `The Overview can't be closed.`; the list is as it was. Fails on the
    base: `view.close` is not declared."""
    title = overview_editor(ui)
    ran(ui, title, VIEW_OPEN, device=STICK_ID, control="button 1")
    before = wait_views(ui, title, lambda x: len(x["views"]) == 2)
    assert refusal(ui, title, VIEW_CLOSE, view="overview") == "The Overview can't be closed."
    assert views(ui, title)["views"] == before["views"]


def test_a_view_nobody_opened_is_refused(ui: Ui, rig: Rig) -> None:
    """2.4: `No open view is called <x>.` for a switch or a close of a name no open view has.
    Fails on the base: the ids are not declared."""
    title = overview_editor(ui)
    before = views(ui, title)
    assert refusal(ui, title, VIEW_SWITCH, view="nowhere") == "No open view is called nowhere."
    assert refusal(ui, title, VIEW_CLOSE, view="nowhere") == "No open view is called nowhere."
    assert views(ui, title)["views"] == before["views"]


# -- the Overview's checks (2.4, 2.6, 2.8) --------------------------------------


def test_the_status_words_of_the_overview(ui: Ui, rig: Rig) -> None:
    """2.8: everything checked reads `Showing: everything (1 device, 2 modes, 3 bindings)`; with
    a mode unchecked `Showing: Overview (1 device, 1 mode, 2 bindings)`; with every mode cleared
    (the Modes heading) `Showing: nothing selected` (16 S66: nothing checked); a control view
    reads as today. Fails on the base: `overview.check` is not declared."""
    title = overview_editor(ui)
    assert wait_status(ui, title, lambda s: s.startswith("Showing:")).startswith(
        "Showing: everything (1 device, 2 modes, 3 bindings)"
    )
    ran(ui, title, CHECK, row="mode/Combat", on=False)
    wait_status(ui, title, lambda s: s.startswith("Showing: Overview (1 device, 1 mode, 2 bindings)"))
    ran(ui, title, CHECK, row="mode/Combat", on=True)
    wait_status(ui, title, lambda s: s.startswith("Showing: everything ("))
    ran(ui, title, CHECK, row="modes", on=False)
    wait_status(ui, title, lambda s: s.startswith("Showing: nothing selected"))
    ran(ui, title, VIEW_OPEN, device=STICK_ID, control="button 1")
    wait_status(ui, title, lambda s: s.startswith("Showing: ") and " · Button 1" in s)


def test_unchecking_a_part_hides_it_and_checking_brings_it_back(ui: Ui, rig: Rig) -> None:
    """2.1, 2.4: a mode unchecked hides its bindings in the Overview, the others stay; a
    device unchecked hides all of its; `on` left out toggles; a control row hides one
    binding. Fails on the base: `overview.check` is not declared."""
    title = overview_editor(ui)
    every = start_ids(chart(ui, title))
    assert len(every) == 3
    ran(ui, title, CHECK, row="mode/Combat", on=False)
    deadline = time.monotonic() + WAIT_S
    while len(start_ids(chart(ui, title))) != 2:
        assert time.monotonic() < deadline, "Combat's binding is still drawn"
        time.sleep(POLL_S)
    ran(ui, title, CHECK, row="mode/Combat")  # toggles: on again
    deadline = time.monotonic() + WAIT_S
    while start_ids(chart(ui, title)) != every:
        assert time.monotonic() < deadline, "Combat's binding did not come back"
        time.sleep(POLL_S)
    ran(ui, title, CHECK, row=BUTTON1, on=False)
    deadline = time.monotonic() + WAIT_S
    while len(start_ids(chart(ui, title))) != 2:
        assert time.monotonic() < deadline, "Button 1's binding is still drawn"
        time.sleep(POLL_S)
    ran(ui, title, CHECK, row=DEVICE_ROW, on=False)
    deadline = time.monotonic() + WAIT_S
    while start_ids(chart(ui, title)):
        assert time.monotonic() < deadline, "the unchecked device is still drawn"
        time.sleep(POLL_S)
    ran(ui, title, CHECK, row=DEVICE_ROW, on=True)
    deadline = time.monotonic() + WAIT_S
    while start_ids(chart(ui, title)) != every:
        assert time.monotonic() < deadline, "the device on again shows its controls again"
        time.sleep(POLL_S)


def test_a_check_from_a_control_view_changes_only_the_overview(ui: Ui, rig: Rig) -> None:
    """2.4: a check changes only the Overview record, from any view; the view shown does not
    change; the Overview shows it when it is shown again. Fails on the base: no
    `overview.check`."""
    title = overview_editor(ui)
    ran(ui, title, VIEW_OPEN, device=STICK_ID, control="button 1")
    shown = wait_views(ui, title, lambda x: x["current"].endswith("/button 1"))
    drawn = start_ids(chart(ui, title))
    ran(ui, title, CHECK, row="mode/Combat", on=False)
    time.sleep(POLL_S)
    after = views(ui, title)
    assert after["current"] == shown["current"]
    assert start_ids(chart(ui, title)) == drawn
    ran(ui, title, VIEW_SWITCH, view="overview")
    deadline = time.monotonic() + WAIT_S
    while len(start_ids(chart(ui, title))) != 2:
        assert time.monotonic() < deadline, "the Overview did not keep the check"
        time.sleep(POLL_S)


def test_a_row_no_setup_has_is_refused(ui: Ui, rig: Rig) -> None:
    """2.4: `No row <x>.` and nothing changes. Fails on the base: `overview.check` is not
    declared."""
    title = overview_editor(ui)
    every = start_ids(chart(ui, title))
    assert refusal(ui, title, CHECK, row="mode/Nowhere") == "No row mode/Nowhere."
    assert start_ids(chart(ui, title)) == every


# -- the kept ids' new meaning (2.4, 2.7) --------------------------------------


def test_show_only_the_picked_control_opens_that_controls_view(ui: Ui, rig: Rig) -> None:
    """2.4, 2.7 (S59): `show.control` opens (or switches to) the control's view; the Overview
    stays first. Fails on the base: the window shows the control in the one map and keeps no
    view list."""
    title = overview_editor(ui)
    ran(ui, title, SHOW_CONTROL, device=STICK_ID, control="button 2")
    v = wait_views(ui, title, lambda x: len(x["views"]) == 2)
    assert v["current"].endswith("/button 2") and ids_of(v)[0] == "overview"
    ran(ui, title, SHOW_CONTROL, device=STICK_ID, control="button 2")
    time.sleep(POLL_S)
    assert len(views(ui, title)["views"]) == 2, "the same control opens one view"


def test_show_everything_is_the_overview_with_everything_checked(ui: Ui, rig: Rig) -> None:
    """2.4, 2.7 (98 a): `show.everything` switches to the Overview and checks everything; the
    control views stay open. Fails on the base: no views, so no Overview to switch to."""
    title = overview_editor(ui)
    ran(ui, title, VIEW_OPEN, device=STICK_ID, control="button 1")
    wait_views(ui, title, lambda x: len(x["views"]) == 2)
    ran(ui, title, CHECK, row="mode/Combat", on=False)
    ran(ui, title, CHECK, row=DEVICE_ROW, on=False)
    ran(ui, title, SHOW_EVERYTHING)
    v = wait_views(ui, title, lambda x: x["current"] == "overview")
    assert len(v["views"]) == 2, "the control views stay"
    wait_status(ui, title, lambda s: s.startswith("Showing: everything (1 device, 2 modes, 3 bindings)"))


def test_setup_select_only_selects(ui: Ui, rig: Rig) -> None:
    """2.4 (92 a): `setup.select` selects; it opens no view and changes none; when the control
    is drawn its box is selected. Fails on the base: it shows only that control's path."""
    title = overview_editor(ui)
    every = start_ids(chart(ui, title))
    before = views(ui, title)
    ran(ui, title, SETUP_SELECT, row=BUTTON3)
    deadline = time.monotonic() + WAIT_S
    while not selected_boxes(ui, title):
        assert time.monotonic() < deadline, "no box of Button 3 was selected"
        time.sleep(POLL_S)
    after = views(ui, title)
    assert after["views"] == before["views"] and after["current"] == "overview"
    assert start_ids(chart(ui, title)) == every, "the map still shows everything"


# -- no Undo step, no History entry (2.5) --------------------------------------


def _undo_row(ui: Ui, title: str) -> dict[str, Any]:
    return next(a for a in ui.actions(title) if a["id"] == "flowEditor.undo")


def test_views_make_no_undo_step_and_no_history_entry(ui: Ui, program: Program, rig: Rig) -> None:
    """2.5, 2.3 (94 a): opening, switching, closing, checking, zoom and selection make no Undo
    step and no History entry, and the profile is not marked changed. Fails on the base: the
    first view id is not declared."""
    title = overview_editor(ui)
    need(program, "profile.save")
    entries = len(need(program, "history.list", limit=500)["entries"])
    undo = _undo_row(ui, title)
    ran(ui, title, VIEW_OPEN, device=STICK_ID, control="button 1")
    wait_views(ui, title, lambda x: len(x["views"]) == 2)
    ran(ui, title, ZOOM, percent=130)
    ran(ui, title, CHECK, row="mode/Combat", on=False)
    ran(ui, title, VIEW_SWITCH, view="overview")
    ran(ui, title, SELECT_BOX, box=str(chart(ui, title)["boxes"][0]["id"]))
    ran(ui, title, VIEW_CLOSE, view=ids_of(views(ui, title))[1])
    wait_views(ui, title, lambda x: len(x["views"]) == 1)
    assert _undo_row(ui, title)["enabled"] == undo["enabled"], "a view change made an Undo step"
    assert len(need(program, "history.list", limit=500)["entries"]) == entries
    assert need(program, "state").get("unsaved") is not True, "a view change marked the profile"


# -- saved with the profile, back on reload (2.3) ------------------------------


def test_views_are_saved_with_the_profile_and_come_back(ui: Ui, program: Program, rig: Rig) -> None:
    """2.3: the file holds a `<views>` section once there is a view to keep (never the compared
    text: `profile.get` has none), the views, their zoom and the Overview's unchecks come back on
    a reload, and the window opens showing the profile's current view (16 S141). A profile with
    no views is written as it was. Fails on the base: no views, so no `<views>` in the file."""
    assert "<views" not in rig.path.read_text(encoding="utf-8"), "a profile with none is as it was"
    title = overview_editor(ui)
    ran(ui, title, CHECK, row="mode/Combat", on=False)
    ran(ui, title, VIEW_OPEN, device=STICK_ID, control="button 1")
    wait_views(ui, title, lambda x: len(x["views"]) == 2)
    ran(ui, title, ZOOM, percent=150)
    wait_views(ui, title, lambda x: x["zoom"] == 150)
    assert need(program, "state").get("unsaved") is not True
    need(program, "profile.save")
    assert "<views" in rig.path.read_text(encoding="utf-8"), "Save wrote no views"
    assert "<views" not in str(need(program, "profile.get", part="xml")["xml"]), (
        "the compared text holds the views"
    )
    ui.close_all()
    need(program, "profile.load", path=str(rig.path))
    title = open_editor(ui)
    v = wait_views(ui, title, lambda x: len(x["views"]) == 2)
    assert v["current"].endswith("/button 1") and v["zoom"] == 150
    ran(ui, title, VIEW_SWITCH, view="overview")
    deadline = time.monotonic() + WAIT_S
    while len(start_ids(chart(ui, title))) != 2:
        assert time.monotonic() < deadline, "the Overview came back with Combat checked"
        time.sleep(POLL_S)
    assert need(program, "state").get("unsaved") is not True, "a reload marked the profile"
