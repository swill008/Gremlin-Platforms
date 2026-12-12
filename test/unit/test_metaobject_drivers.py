# -*- coding: utf-8; -*-
# SPDX-License-Identifier: GPL-3.0-only

"""The HidHide and Device Mapping Editor models keep one
QMetaObject per type (gap PYSIDE-METAOBJECT, program map page 01).

A signal connected to a plain method (no ``@QtCore.Slot``) gives that one
Python QObject its own QMetaObject; QML caches by QMetaObject address, so a
freed model's address reused by a new one is read through the old type.
See test_page_model_metaobject.py for the list pages' models.

No real driver is touched: the driver queries are fakes. (The Drivers model
and HardwareProfile are Rust models now: one QMetaObject per type is theirs by
construction; the checks stay on what they connect to in Python.)

Spec: none (no behaviour change; the windows work as specified).
"""

from __future__ import annotations

from collections.abc import Callable, Iterator
from pathlib import Path

import pytest
import shiboken6
from PySide6 import QtCore

from gremlin import event_handler
from gremlin.signal import signal
from gremlin.ui import hardware_profile as hardware_profile_module
from test import rust_device_map  # pyright: ignore[reportMissingImports]
from test.unit.metaobject_helper import (
    metaobject_addresses,
    receivers,
)


def _hardware_profile(parent: QtCore.QObject | None) -> QtCore.QObject:
    """A Rust HardwareProfile (the Python class is gone: H23)."""
    return rust_device_map.HardwareProfile(parent).m


@pytest.fixture
def fakes(
    qapp: object, tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> Iterator[dict[str, Callable[[QtCore.QObject], QtCore.QObject]]]:
    # The first HardwareProfile in a process hooks the profile-generation
    # counter to the signal hub for good; do it before the counts are read,
    # or the first test to run counts that hook as a leak.
    hardware_profile_module._hook_profile_generation()
    yield {
        "HardwareProfile": _hardware_profile,
    }


NAMES = ["HardwareProfile"]


def _receivers() -> dict[str, int]:
    """Connections on gremlin.signal and the device change event."""
    return receivers(
        [
            ("signal", signal),
            ("listener", event_handler.EventListener()),
        ]
    )


@pytest.mark.parametrize("name", NAMES)
def test_one_metaobject_per_type(fakes: dict, name: str) -> None:
    # No parent: see metaobject_helper. A Rust type has one QMetaObject for
    # every object it makes.
    addresses = metaobject_addresses(fakes[name])
    assert len(addresses) == 1, (
        f"{name}: its objects do not share one QMetaObject: {addresses}"
    )


@pytest.mark.parametrize("name", NAMES)
def test_deleted_model_drops_its_connections(fakes: dict, name: str) -> None:
    before = _receivers()
    host = QtCore.QObject()
    model = fakes[name](host)
    shiboken6.delete(host)
    assert not shiboken6.isValid(model)
    after = _receivers()
    grew = {k: after[k] - before[k] for k in after if after[k] != before[k]}
    assert grew == {}, f"{name}: connections kept after delete"
