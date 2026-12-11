# -*- coding: utf-8; -*-
# SPDX-License-Identifier: GPL-3.0-only

"""Screen Saver Mode's game controller tracker never outlives a test.

CI run 48759917639 (seed 43112): test_snapshot_hold_now left the real
tracker attached to the joystick events, and it then read the Sensitivity
window tests' stand-in devices (no is_virtual) and failed 55 of them."""

from __future__ import annotations

import uuid
from types import SimpleNamespace

import isolation  # pyright: ignore[reportMissingImports]
import pytest

from gremlin import controller_activity
from gremlin.modules import hardware
from gremlin.types import InputType


def _stand_in_event() -> SimpleNamespace:
    return SimpleNamespace(
        device_guid=uuid.uuid4(),
        event_type=InputType.JoystickAxis,
        identifier=1,
        value=0.5,
    )


def test_a_left_tracker_reads_stand_in_devices_and_fails(
    monkeypatch: pytest.MonkeyPatch,
) -> None:
    """What CI saw: an attached tracker asks the driver about every event's
    device, and a stand-in device without is_virtual breaks it."""
    monkeypatch.setattr(
        hardware,
        "device_info",
        lambda _uuid: SimpleNamespace(name="Stand-in", vendor_id=1, product_id=2),
    )
    tracker = controller_activity.tracker()
    tracker.attach()
    with pytest.raises(AttributeError, match="is_virtual"):
        tracker._on_event(_stand_in_event())


def test_forgetting_the_tracker_detaches_and_drops_it() -> None:
    tracker = controller_activity.tracker()
    tracker.attach()
    assert tracker._attached

    isolation.forget_controller_tracker()

    assert not tracker._attached
    assert controller_activity._TRACKER is None
    # The next tracker starts detached.
    assert not controller_activity.tracker()._attached


def test_forgetting_without_a_tracker_does_nothing() -> None:
    isolation.forget_controller_tracker()
    isolation.forget_controller_tracker()
    assert controller_activity._TRACKER is None
