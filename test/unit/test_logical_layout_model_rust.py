# -*- coding: utf-8; -*-
# SPDX-License-Identifier: GPL-3.0-only

"""The Rust Logical Device page model (H24 part b, native/crates/ui/src/
logical_layout_model.rs) made by QML over the Python page backend
(rust_install._LogicalPageBackend): its roles, the live tint and follow, the 33 ms
axis timer, and the two races it must survive: a "changed elsewhere" notice while
the page writes, and an input event while a step runs."""

from __future__ import annotations

from collections.abc import Iterator

import pytest
import rust_layout  # pyright: ignore[reportMissingImports]  (test/)
import rust_models  # pyright: ignore[reportMissingImports]  (test/)

from gremlin import shared_state
from gremlin.logical_device import LogicalDevice
from gremlin.modules.runtime import InputModuleRuntime
from gremlin.profile import Profile
from gremlin.signal import signal
from gremlin.types import Event, InputType


@pytest.fixture
def layout(qapp: object) -> Iterator[rust_layout.RustLayout]:
    LogicalDevice().load_dict({"controls": [], "groups": []})
    old = shared_state.current_profile
    shared_state.current_profile = Profile()
    device = LogicalDevice()
    device.create(InputType.JoystickButton)
    device.create(InputType.JoystickButton)
    device.create(InputType.JoystickAxis)
    model = rust_layout.RustLayout()
    yield model
    model.endPane()
    model.deleteLater()
    rust_models.settle(20)
    shared_state.current_profile = old
    LogicalDevice().load_dict({"controls": [], "groups": []})


def _event(kind: InputType, ident: int, **fields: object) -> Event:
    return Event(
        event_type=kind,
        identifier=ident,
        device_guid=LogicalDevice().device_guid,
        mode="Default",
        **fields,  # type: ignore[arg-type]
    )


def _send(event: Event) -> None:
    InputModuleRuntime().event.emit(event)  # pyright: ignore[reportAttributeAccessIssue]


def test_roles_and_rows_are_the_python_models(layout: rust_layout.RustLayout) -> None:
    roles = {bytes(v).decode(): r for r, v in layout.roleNames().items()}
    assert len(roles) == 33
    assert sorted(roles, key=roles.__getitem__)[-1] == "liveIndex"
    keys = [r["key"] for r in layout._rows]
    assert keys == ["group:", "parent:button:1", "parent:button:2", "parent:axis:1"]
    assert layout.stamp == 0
    assert layout.kindAt(layout._rows[1]["liveIndex"]) == "button"


def test_a_press_moves_the_stamp_and_follows_an_axis_waits_for_its_timer(
    layout: rust_layout.RustLayout,
) -> None:
    stamps: list[int] = []
    follows: list[str] = []
    layout.stampChanged.connect(lambda: stamps.append(layout.stamp))
    layout.followInput.connect(follows.append)
    _send(_event(InputType.JoystickButton, 2, is_pressed=True))
    assert stamps == [1] and follows == ["parent:button:2"]
    index = layout._rows[2]["liveIndex"]
    assert layout.valueAt(index) == 1.0
    _send(_event(InputType.JoystickButton, 2, is_pressed=False))
    assert layout.valueAt(index) == 0.0 and follows == ["parent:button:2"]
    stamps.clear()
    _send(_event(InputType.JoystickAxis, 1, value=0.5))
    _send(_event(InputType.JoystickAxis, 1, value=0.75))
    assert stamps == []  # the stamp waits for the 33 ms timer
    rust_models.settle(120)
    assert len(stamps) == 1
    assert layout.valueAt(layout._rows[3]["liveIndex"]) == 0.75


def test_another_devices_event_is_ignored(layout: rust_layout.RustLayout) -> None:
    stamps: list[int] = []
    layout.stampChanged.connect(lambda: stamps.append(1))
    other = Event(
        event_type=InputType.JoystickButton,
        identifier=1,
        device_guid=__import__("uuid").uuid4(),
        mode="Default",
        is_pressed=True,
    )
    _send(other)
    assert stamps == []


def test_a_store_change_notice_while_the_page_writes_does_not_rebuild_twice(
    layout: rust_layout.RustLayout,
) -> None:
    revisions: list[int] = []
    layout.revisionChanged.connect(lambda: revisions.append(1))
    heard: list[int] = []

    # The program's notice reaches the page inside its own write (it is emitted there).
    def listener() -> None:
        heard.append(1)

    signal.logicalDeviceModified.connect(listener)
    try:
        layout.setUserName("parent:button:1", "Trigger")
        assert heard and len(revisions) == 1
        assert layout._writing is False
        # An outside change after the write rebuilds.
        signal.logicalDeviceModified.emit()
        assert len(revisions) == 2
    finally:
        signal.logicalDeviceModified.disconnect(listener)


def test_an_input_event_during_a_pane_commit_is_kept_and_applied(
    layout: rust_layout.RustLayout,
) -> None:
    layout.beginNewAction("parent:button:1")
    layout._pane_shadow.add_item_binding()
    assert layout.paneDirty()
    stamps: list[int] = []
    layout.stampChanged.connect(lambda: stamps.append(layout.stamp))
    sent: list[int] = []

    def during_the_write() -> None:
        # logicalDeviceModified is emitted inside the commit's step.
        if not sent:
            sent.append(1)
            _send(_event(InputType.JoystickButton, 1, is_pressed=True))

    signal.logicalDeviceModified.connect(during_the_write)
    try:
        layout.commitPane()
    finally:
        signal.logicalDeviceModified.disconnect(during_the_write)
    assert sent == [1]
    assert stamps == [1]
    assert layout.valueAt(layout._rows[1]["liveIndex"]) == 1.0
    layout.endPane()
    layout.undo()  # the written action goes again
