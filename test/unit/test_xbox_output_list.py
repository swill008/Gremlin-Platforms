# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""The Xbox Output View's list model (03 S115-S139, 05 S121-S135): parents
in pad order, a child line per source from a real profile's Map to Xbox
actions, Find text, type and "sending" filters, selection, live values from
output.xbox_state, and no undo."""

from __future__ import annotations

import uuid
from collections.abc import Iterator

import pytest
import rust_models  # pyright: ignore[reportMissingImports]  (test/)
from rust_xbox import (
    XboxOutputListModel,  # pyright: ignore[reportMissingImports]  (test/)
)

from gremlin import shared_state
from gremlin.modules import output
from gremlin.signal import signal
from gremlin.types import InputType
from vigem.xbox import XboxTarget

_STICK = uuid.UUID("{51111111-2222-3333-4444-555555555555}")
_NAME = "VKBsim Gladiator EVO R"


def _bind(profile: object, button: int, pad: int, target: XboxTarget) -> None:
    action = profile.library.create(  # type: ignore[attr-defined]
        "Map to Xbox", InputType.JoystickButton
    )
    action.xbox_device_id = pad
    action.xbox_target = target
    item = profile.get_input_item(  # type: ignore[attr-defined]
        _STICK, InputType.JoystickButton, button, "Default", True
    )
    item.add_item_binding().root_action.insert_action(action, "children")


@pytest.fixture
def model(
    qapp: object, monkeypatch: pytest.MonkeyPatch
) -> Iterator[XboxOutputListModel]:
    from gremlin.profile import Profile

    profile = Profile()
    _bind(profile, 1, 1, XboxTarget.A)
    _bind(profile, 2, 1, XboxTarget.A)
    _bind(profile, 3, 1, XboxTarget.LEFT_TRIGGER)
    _bind(profile, 4, 2, XboxTarget.B)
    monkeypatch.setattr(shared_state, "current_profile", profile)
    monkeypatch.setattr("gremlin.pairing.device_label", lambda guid: _NAME)
    made = XboxOutputListModel()
    yield made
    made.liveActive = False
    made.deleteLater()


def _rows(model: XboxOutputListModel) -> list[dict]:
    return model.rows()


def _parents(model: XboxOutputListModel) -> list[str]:
    return [r["title"] for r in _rows(model) if r["rowKind"] == "parent"]


def test_parents_in_pad_order_with_tree_roles(model: XboxOutputListModel) -> None:
    rows = _rows(model)
    assert _parents(model) == [t.label for t in XboxTarget]
    assert model.parentCount == len(XboxTarget)
    for need in (
        "rowKind", "key", "title", "subtitle", "parentKey", "groupKey",
        "groupName", "systemName", "userName", "sequenceIndex", "childCount",
        "fixedGroup", "liveIndex", "sending",
    ):
        assert need in rows[0]
    # The list has no binding roles: nothing shows (05 S142).
    assert all(r["bindingCount"] == 0 and r["bindingTargets"] == [] for r in rows)
    first = rows[0]
    assert first["key"] == "parent:axis:left_stick_x"
    assert first["groupKey"] == "" and first["fixedGroup"] is True
    keys = [r["key"] for r in rows if r["rowKind"] == "parent"]
    assert "parent:axis:left_trigger" in keys
    assert "parent:button:a" in keys
    assert "parent:hat:dpad_up" in keys and "parent:hat:dpad" in keys


def test_child_line_per_source(model: XboxOutputListModel) -> None:
    rows = _rows(model)
    at = next(i for i, r in enumerate(rows) if r["key"] == "parent:button:a")
    parent = rows[at]
    assert parent["childCount"] == 2 and parent["sending"] is True
    children = rows[at + 1 : at + 3]
    assert [c["title"] for c in children] == [
        f"{_NAME} · Button 1",
        f"{_NAME} · Button 2",
    ]
    assert [c["key"] for c in children] == ["child:a:0", "child:a:1"]
    assert all(c["parentKey"] == "parent:button:a" for c in children)
    assert all(c["rowKind"] == "child" and c["liveIndex"] == -1 for c in children)
    # Pad 2's binding is not this pad's.
    b = next(r for r in rows if r["key"] == "parent:button:b")
    assert b["childCount"] == 0 and b["sending"] is False


def test_pad_id_switches_sources(model: XboxOutputListModel) -> None:
    model.padId = 2
    rows = _rows(model)
    b = next(r for r in rows if r["key"] == "parent:button:b")
    assert b["childCount"] == 1
    assert next(r for r in rows if r["key"] == "parent:button:a")["childCount"] == 0


def test_find_text_matches_label_and_source(model: XboxOutputListModel) -> None:
    model.setFilter("left trig", "all", False)
    assert _parents(model) == ["Left Trigger"]
    model.setFilter("button 2", "all", False)
    assert _parents(model) == ["A"]
    assert model.parentCount == 1


def test_type_filter(model: XboxOutputListModel) -> None:
    model.setFilter("", "trigger", False)
    assert _parents(model) == ["Left Trigger", "Right Trigger"]
    model.setFilter("", "dpad", False)
    assert _parents(model) == [
        "DPad Up", "DPad Down", "DPad Left", "DPad Right", "DPad"
    ]
    model.setFilter("", "stick", False)
    assert len(_parents(model)) == 4
    model.setFilter("", "button", False)
    assert "A" in _parents(model) and "DPad Up" not in _parents(model)
    assert [c["value"] for c in model.typeChoices] == [
        "all", "stick", "trigger", "button", "dpad"
    ]


def test_sending_filter(model: XboxOutputListModel) -> None:
    model.setFilter("", "all", True)
    assert _parents(model) == ["Left Trigger", "A"]
    assert model.filters == [
        {"label": "Show only bound controls", "name": "sending"}
    ]


def test_selection_and_key_at(model: XboxOutputListModel) -> None:
    model.setSelection(["parent:button:a", "child:a:0"])
    assert list(model.selected()) == ["parent:button:a"]
    assert model.keyAt(0) == "parent:axis:left_stick_x"
    assert model.keyAt(9999) == ""


def test_no_undo(model: XboxOutputListModel) -> None:
    assert model.canUndo is False and model.canRedo is False
    assert model.undoTip == model.redoTip == model.lastChange == model.undone == ""
    model.undo()
    model.redo()
    model.setCantSendOnly(True)
    assert model.parentCount == len(XboxTarget)


def test_bindings_changed_refreshes(model: XboxOutputListModel) -> None:
    _bind(shared_state.current_profile, 5, 1, XboxTarget.Y)
    signal.bindingsChanged.emit()
    rust_models.settle(40)
    y = next(r for r in _rows(model) if r["key"] == "parent:button:y")
    assert y["childCount"] == 1


def test_live_reads_xbox_state_only_while_active(
    model: XboxOutputListModel, monkeypatch: pytest.MonkeyPatch
) -> None:
    reads: list[int] = []
    state = {"left_stick_x": 0.5, "left_trigger": 1.0, "a": 1.0, "dpad_up": 1.0}

    def fake(pad: int) -> dict:
        reads.append(pad)
        return dict(state)

    monkeypatch.setattr(output, "xbox_state", fake)
    targets = list(XboxTarget)
    ix = {t: i for i, t in enumerate(targets)}
    rows = {r["key"]: r for r in _rows(model)}
    assert rows["parent:button:a"]["liveIndex"] == ix[XboxTarget.A]

    assert model.kindAt(ix[XboxTarget.LEFT_STICK_X]) == "axis"
    assert model.kindAt(ix[XboxTarget.LEFT_TRIGGER]) == "axis"
    assert model.kindAt(ix[XboxTarget.A]) == "button"
    assert model.kindAt(ix[XboxTarget.DPAD_UP]) == "hat"
    assert model.valueAt(ix[XboxTarget.A]) == 0.0
    assert not reads  # nothing read until the page turns live on

    before = model.stamp
    model.liveActive = True
    assert reads == [1]
    assert model.stamp > before
    assert model.valueAt(ix[XboxTarget.LEFT_STICK_X]) == 0.5
    assert model.valueAt(ix[XboxTarget.LEFT_TRIGGER]) == 1.0  # 0..1 to -1..1
    assert model.valueAt(ix[XboxTarget.A]) == 1.0
    assert model.valueAt(ix[XboxTarget.DPAD_UP]) == 1.0

    # It keeps reading on the 50 ms step while live, and a change moves the stamp.
    reads.clear()
    state["a"] = 0.0
    stamp = model.stamp
    for _ in range(40):  # about three 50 ms steps, with room for a busy machine
        rust_models.settle(50)
        if len(reads) >= 3:
            break
    assert len(reads) >= 3, reads
    assert model.stamp > stamp
    assert model.valueAt(ix[XboxTarget.A]) == 0.0

    model.liveActive = False
    reads.clear()
    rust_models.settle(150)
    assert not reads  # the timer stopped
    assert model.valueAt(ix[XboxTarget.A]) == 0.0
