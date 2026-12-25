# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""The Binding Flow Editor's canvas gestures on the real window (16 S78, S80,
S96, S200; 13 S171-S173): real drags through `window.drag` on the canvas that
qml/FlowCanvas.qml draws, read back through the control API (`bindings.get`)
and the editor's own status bar. The QML stand-in test
(test/qml/gremlin_style/tst_flow_canvas.qml) checks the canvas's rules; this
file checks that a person's drag reaches the profile through the declared ids
(R2) and the real FlowEditor.

Needs the BINDING-FLOW stage 1 build (checkpoint C): on the old program there is
no `tools.bindingFlowEditor` window, so every test fails at the open.
"""

from __future__ import annotations

import time
from collections.abc import Iterator
from typing import Any

import pytest
from behaviour.harness import Program  # pyright: ignore[reportMissingImports]

from . import pack_helpers as ph
from . import wtools
from .harness import POLL_S, WAIT_S, Ui, idle

_TITLE = "Binding Flow Editor"
_MODE = "Default"
# An empty place on the drawn chart (chart units from its top left): inside the
# lane's band (a place outside every band is laid out instead) and inside the
# chart view of a screen-cut editor, below the one binding. A box added there
# is placed with nothing connected (13 S174). Without a place, `box.add` with
# one control shown connects after its first binding (wave 2 question 12 a),
# and the drag would then not be what connects it.
_EMPTY = {"x": 200, "y": 100}


@pytest.fixture(autouse=True)
def _own_sticks(program: Program) -> Iterator[None]:
    """The stick folders a test makes go when it ends."""
    before = set(ph.folders(program))
    yield
    ph.restore_seed(program, before)


def _title(program: Program) -> str:
    """The editor's shown title ("… - Binding Flow Editor - <profile file>")."""
    deadline = time.monotonic() + WAIT_S
    while time.monotonic() < deadline:
        for w in program.call("window.list"):
            if w.get("visible") and _TITLE in str(w.get("title", "")):
                return str(w["title"])
        time.sleep(POLL_S)
    raise AssertionError("the Binding Flow Editor did not open")


def _run(ui: Ui, title: str, action: str, **args: Any) -> dict[str, Any]:  # noqa: ANN401
    return dict(ui.call("action.run", window=title, action=action, args=args))


def _kind(
    program: Program, takes: str, refuses: str | None = None, points: bool = False
) -> str:
    """An action tag that a `takes` input suits (and a `refuses` one doesn't);
    with `points` False one with several points is skipped (it would be the
    drag's source), with True it is the drag's target and any will do."""
    answer = program.call("actions.types")
    kinds = answer.get("types", answer)
    for k in kinds:
        inputs = k.get("inputs", [])
        if not k.get("can_create", True) or takes not in inputs:
            continue
        if refuses is not None and refuses in inputs:
            continue
        if k.get("points") and not points:
            continue
        return str(k["type"])
    raise AssertionError(f"no kind takes {takes} (and not {refuses}): {kinds}")


def _binding(program: Program, device: str) -> dict[str, Any]:
    rows = program.call("bindings.list", device=device)
    rows = rows.get("bindings", rows) if isinstance(rows, dict) else rows
    mine = [r for r in rows if r.get("mode") == _MODE]
    assert len(mine) == 1, rows
    return dict(program.call("bindings.get", id=mine[0]["id"]))


def _open(program: Program, ui: Ui, name: str) -> tuple[str, str]:
    """A plugged stick with a binding on Button 1 (one box), shown in the
    editor; answers (window title, device guid). The stick's input module
    claims Button 1: the Setup tree, and so the editor's control lookup, lists
    only the controls a module claims (03 S13)."""
    guid = str(
        program.call("test.plug", name=name, axes=2, buttons=4, hats=0)["device"]
    )
    ph.write_device(program, name, name, guid, [1])
    # A stick's claims are read when it is plugged in: plug it in again.
    program.call("test.unplug", device=guid)
    program.call("test.plug", name=name, axes=2, buttons=4, hats=0, device=guid)
    idle(program)
    ui.call(
        "window.open",
        id="tools.bindingFlowEditor",
        args={"device": guid, "control": "button 1", "mode": _MODE},
    )
    title = _title(program)
    answer = _run(
        ui, title, "flowEditor.binding.add",
        device=guid, control="button 1", mode=_MODE, kind=_kind(program, "button"),
    )  # fmt: skip
    assert answer.get("ran") is True, answer
    return title, guid


def _item(ui: Ui, title: str, name: str) -> dict[str, Any]:
    items = wtools.wait(
        ui, title, lambda found: any(i.get("name") == name for i in found), name
    )
    return dict(wtools.first(items, name))


def _out_point(item: dict[str, Any]) -> list[float]:
    """A control's box's out point: the middle of its right edge."""
    return [item["x"] + item["width"] - 1, item["y"] + item["height"] // 2]


def _path_out_point(ui: Ui, title: str, start: str) -> list[float]:
    """The out point a path's own connection is drawn from: its last gate's (the Claim gate, else
    the Mode gate), middle of the right edge. A line from the control's own out point straight to
    a box would skip the gates, so it is refused (gates pass, 37 a)."""
    items = wtools.read(ui, title)
    for gate in ("claim", "mode"):
        found = [i for i in items if i.get("name") == f"flowGate:{start}/{gate}"]
        if found:
            return _out_point(dict(found[0]))
    raise AssertionError(f"no gate is drawn for the path {start}")


def test_a_box_drag_is_one_move_step(program: Program, ui: Ui) -> None:
    title, guid = _open(program, ui, "Flow Move Stick")
    got = _binding(program, guid)
    box = got["boxes"][0]
    assert box.get("place") is None, box
    # A screen-cut editor is narrow, and the chart view clips the laid-out box
    # (it sits right of the view). Make the editor as wide as it asks for, take
    # hold of the box where the view shows it, and move it left and down.
    wtools.resize(ui, title, 1500, 860)
    start = _item(ui, title, f"flowBox:{box['id']}")
    view = wtools.first(wtools.read(ui, title), "flowCanvasView")
    shown = min(start["x"] + start["width"], view["x"] + view["width"])
    assert shown > start["x"] + 20, (start, view)
    grab = [(start["x"] + shown) // 2, start["y"] + start["height"] // 2]
    to = wtools.inside(ui, title, [grab[0] - 120, grab[1] + 60], "flowCanvasView")
    wtools.drag(ui, title, grab, to)
    moved = _binding(program, guid)["boxes"][0]
    assert moved.get("place") is not None, moved
    # One drag, one step (16 S96): one Undo puts the box back where it was laid out.
    _run(ui, title, "flowEditor.undo")
    assert _binding(program, guid)["boxes"][0].get("place") is None


def test_a_drag_onto_empty_chart_makes_no_connection(program: Program, ui: Ui) -> None:
    title, guid = _open(program, ui, "Flow Empty Stick")
    got = _binding(program, guid)
    before = len(got["connections"])
    control = _item(ui, title, f"flowBox:{got['id']}")
    geo = wtools.geometry(ui, title)
    wtools.drag(ui, title, _out_point(control), [geo["width"] - 60, geo["height"] - 80])
    assert len(_binding(program, guid)["connections"]) == before


def test_a_drag_onto_a_box_connects_it(program: Program, ui: Ui) -> None:
    title, guid = _open(program, ui, "Flow Connect Stick")
    # A screen-cut editor is narrow: the Claim gate (where the path's own connection starts) is
    # drawn right of its chart view, so make the editor as wide as it asks for first.
    wtools.resize(ui, title, 1500, 860)
    added = _run(
        ui, title, "flowEditor.box.add", kind=_kind(program, "button"), **_EMPTY
    )
    assert added.get("ran") is True, added
    new_box = str(added["result"]["box"])
    got = _binding(program, guid)
    before = len(got["connections"])
    target = _item(ui, title, f"flowBox:{new_box}")
    wtools.drag(
        ui,
        title,
        _path_out_point(ui, title, got["id"]),
        wtools.inside(ui, title, wtools.centre(target), "flowCanvasView"),
    )
    after = _binding(program, guid)["connections"]
    assert len(after) == before + 1, after
    assert any(c["to"]["box"] == new_box for c in after), after


def test_a_refused_drag_says_why_and_makes_nothing(program: Program, ui: Ui) -> None:
    title, guid = _open(program, ui, "Flow Refuse Stick")
    wtools.resize(ui, title, 1500, 860)  # the Claim gate is drawn right of a narrow view
    added = _run(
        ui, title, "flowEditor.box.add",
        kind=_kind(program, "axis", refuses="button", points=True), **_EMPTY,
    )  # fmt: skip
    assert added.get("ran") is True, added
    axis_box = str(added["result"]["box"])
    got = _binding(program, guid)
    before = len(got["connections"])
    target = _item(ui, title, f"flowBox:{axis_box}")
    wtools.drag(
        ui,
        title,
        _path_out_point(ui, title, got["id"]),
        wtools.inside(ui, title, wtools.centre(target), "flowCanvasView"),
    )
    assert len(_binding(program, guid)["connections"]) == before
    # The status bar says why in one line, no message box (16 S80).
    texts = [str(i.get("text", "")) for i in wtools.read(ui, title)]
    assert any(t.startswith("Not connected:") for t in texts), texts
