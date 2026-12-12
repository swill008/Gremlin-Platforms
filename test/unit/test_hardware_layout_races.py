# -*- coding: utf-8; -*-
# SPDX-License-Identifier: GPL-3.0-only

"""The Device Bindings page's Rust model under overlapping events, made
deterministic: a notice that arrives while the page's own step runs (the
device goes and comes back while the page is writing; input events while the
pane commits) is skipped silently, as Python's writing guards did; the page's
own `inputItemChanged` is heard by the other pages, not by itself; a notice
from another thread is queued to the model's thread.

Spec: 05 S127, S131, S142 (no behaviour change).
"""

from __future__ import annotations

import threading
import uuid
from collections.abc import Iterator
from pathlib import Path
from typing import Any

import pytest
from PySide6 import QtCore

from gremlin import plugin_manager, rust_ui, shared_state
from gremlin.modules import store
from gremlin.profile import Profile
from gremlin.signal import signal
from gremlin.types import InputType
from test.unit.hardware_page_helper import FixedInputs, close, page_on

STICK = uuid.UUID("11111111-2222-3333-4444-555555555555")
GUID = str(STICK)


@pytest.fixture
def profile(tmp_path: Path, monkeypatch: pytest.MonkeyPatch) -> Iterator[Profile]:
    folder = tmp_path / "modules"
    folder.mkdir()
    monkeypatch.setattr(store, "folder", lambda: folder)
    saved = shared_state.current_profile
    opened = Profile()
    shared_state.current_profile = opened
    store.discard_pending()
    yield opened
    store.discard_pending()
    shared_state.current_profile = saved


def _map(profile: Profile, button: int, out: int) -> None:
    item = profile.get_input_item(
        STICK, InputType.JoystickButton, button, "Default", create_if_missing=True
    )
    action = plugin_manager.PluginManager().create_instance(
        "Map to vJoy", InputType.JoystickButton
    )
    action.vjoy_device_id = 1
    action.vjoy_input_id = out
    action.vjoy_input_type = InputType.JoystickButton
    item.add_item_binding().root_action.insert_action(action, "children")


def _groups(model: Any) -> list[str]:  # noqa: ANN401
    return [g["name"] for g in model.groups if g["name"]]


def _parents(model: Any) -> list[str]:  # noqa: ANN401
    return [r["key"] for r in model._rows if r["rowKind"] == "parent"]


class Disconnecting(FixedInputs):
    """The device goes away (and comes back) while the page writes its layout."""

    present = True
    during_write: list[str] = []

    def device_info(self, guid: str) -> tuple[list[int], int, int, int] | None:
        return super().device_info(guid) if Disconnecting.present else None

    def set_pending(self, *args: Any) -> None:  # noqa: ANN401
        # The write is a step of the page: the device events arrive inside it.
        Disconnecting.present = False
        rust_ui.load().layout_notice("_on_devices_changed", "", "")
        Disconnecting.present = True
        rust_ui.load().layout_notice("_on_devices_changed", "", "")
        Disconnecting.during_write.append("both heard")
        super().set_pending(*args)


def test_a_device_leaving_and_returning_during_a_write_is_skipped(
    profile: Profile,
) -> None:
    Disconnecting.present = True
    Disconnecting.during_write = []
    model = page_on(
        STICK, (("button", 1), ("button", 2)), "Stick", backend_base=Disconnecting
    )
    try:
        before = _parents(model)
        assert before == ["parent:button:1", "parent:button:2"]
        model.addGroup("Held")
        # Both notices ran inside the write and were skipped: the write finished
        # whole, the rows and the group agree, no step was lost.
        assert Disconnecting.during_write
        assert _groups(model) == ["Held"]
        assert _parents(model) == before
        assert model.canUndo
        assert model._writing is False
    finally:
        close(model)


def test_a_device_gone_then_back_reloads_its_rows(profile: Profile) -> None:
    Disconnecting.present = True
    model = page_on(
        STICK, (("button", 1), ("button", 2)), "Stick", backend_base=Disconnecting
    )
    try:
        # Gone: the page reads the device again and has no rows.
        Disconnecting.present = False
        model.reload()
        assert _parents(model) == []
        # Back: the devices notice reloads the rows.
        Disconnecting.present = True
        rust_ui.load().layout_notice("_on_devices_changed", "", "")
        assert _parents(model) == ["parent:button:1", "parent:button:2"]
        # A page that still has its device does nothing for a devices notice.
        revisions: list[int] = []
        model.filtersChanged.connect(lambda: revisions.append(1))
        rust_ui.load().layout_notice("_on_devices_changed", "", "")
        assert revisions == []
    finally:
        close(model)


class Busy(FixedInputs):
    """Input events arrive while the pane commits."""

    fired: list[str] = []

    def draft_commit(self, real: Any, place: int | None) -> int:  # noqa: ANN401
        rust_ui.load().layout_notice("_on_input_changed", "0", "")
        rust_ui.load().layout_notice("_on_profile", "", "")
        Busy.fired.append("commit")
        return super().draft_commit(real, place)  # type: ignore[no-any-return]


def test_input_events_during_a_pane_commit_are_skipped(profile: Profile) -> None:
    Busy.fired = []
    _map(profile, 1, 3)
    model = page_on(STICK, (("button", 1),), "Stick", backend_base=Busy)
    try:
        model.beginPane("parent:button:1", -1)
        model._pane_shadow.action_sequences[0].root_action.get_actions()[0][
            0
        ].vjoy_input_id = 8
        assert model.commitPane() >= 0
        assert Busy.fired == ["commit"]
        model.endPane()
        # The commit finished whole: one step, the row shows the edit.
        assert len(model._undo) == 1
        assert model.canUndo
    finally:
        close(model)


def test_a_commit_is_heard_by_other_pages_not_by_itself(profile: Profile) -> None:
    _map(profile, 1, 3)
    first = page_on(STICK, (("button", 1),), "Stick")
    other = page_on(STICK, (("button", 1),), "Stick")
    try:
        heard: list[int] = []

        def on_input(index: int) -> None:
            heard.append(index)

        signal.inputItemChanged.connect(on_input)
        own_rebuilds: list[int] = []
        other_rebuilds: list[int] = []
        first.filtersChanged.connect(lambda: own_rebuilds.append(1))
        other.filtersChanged.connect(lambda: other_rebuilds.append(1))
        first.beginPane("parent:button:1", -1)
        first._pane_shadow.action_sequences[0].root_action.get_actions()[0][
            0
        ].vjoy_input_id = 8
        own_rebuilds.clear()
        other_rebuilds.clear()
        assert first.commitPane() >= 0
        signal.inputItemChanged.disconnect(on_input)
        # Button 1 is device index 0 (no axes). Said twice, as the Python page
        # did: the step's own announcement, then the commit's.
        assert heard == [0, 0]
        # The page that committed does not rebuild for its own announcement
        # (only for its own commit's change); the other page rebuilds for it.
        assert len(other_rebuilds) >= 1
        assert len(own_rebuilds) <= len(other_rebuilds)
        first.endPane()
    finally:
        close(first)
        close(other)


def test_a_notice_from_another_thread_runs_on_the_models_thread(
    profile: Profile,
) -> None:
    model = page_on(STICK, (("button", 1), ("button", 2)), "Stick")
    try:
        assert model.rowCount() >= 2
        _map(profile, 2, 5)
        before = [r.get("subtitle") for r in model._rows]
        ran_on: list[bool] = []

        def other_thread() -> None:
            rust_ui.load().layout_notice("_on_profile", "", "")
            ran_on.append(True)

        thread = threading.Thread(target=other_thread)
        thread.start()
        thread.join()
        assert ran_on == [True]
        # Queued: nothing ran on the sender's thread.
        assert [r.get("subtitle") for r in model._rows] == before
        QtCore.QCoreApplication.processEvents()
        child_rows = [r for r in model._rows if r["rowKind"] == "child"]
        assert any(r["parentKey"] == "parent:button:2" for r in child_rows)
    finally:
        close(model)
