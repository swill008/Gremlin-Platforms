# -*- coding: utf-8; -*-
# SPDX-License-Identifier: GPL-3.0-only

"""The HidHide and Device Mapping Editor models keep one
QMetaObject per type (gap PYSIDE-METAOBJECT, program map page 01).

A signal connected to a plain method (no ``@QtCore.Slot``) gives that one
Python QObject its own QMetaObject; QML caches by QMetaObject address, so a
freed model's address reused by a new one is read through the old type.
See test_page_model_metaobject.py for the list pages' models.

No real driver is touched: the driver queries are fakes. (The Drivers model
is a Rust model now: no Python QMetaObject to share.)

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
from gremlin.ui.hardware_profile import HardwareProfile
from test.unit.metaobject_helper import (
    broken_static_metaobjects,
    metaobject_addresses,
    receivers,
    static_address,
)


@pytest.fixture
def fakes(
    qapp: object, tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> Iterator[dict[str, Callable[[QtCore.QObject], QtCore.QObject]]]:
    # The first HardwareProfile in a process hooks the profile-generation
    # counter to the signal hub for good; do it before the counts are read,
    # or the first test to run counts that hook as a leak.
    hardware_profile_module._hook_profile_generation()
    yield {
        "HardwareProfile": HardwareProfile,
    }


NAMES = ["HardwareProfile"]


TYPES = [HardwareProfile]


def _receivers() -> dict[str, int]:
    """Connections on gremlin.signal and the device change event."""
    return receivers(
        [
            ("signal", signal),
            ("listener", event_handler.EventListener()),
        ]
    )


@pytest.fixture(scope="module", autouse=True)
def static_metaobjects_still_work() -> Iterator[None]:
    # Nothing here may leave a measured type's staticMetaObject deleted for
    # the tests that run after this module (see metaobject_helper).
    yield
    assert broken_static_metaobjects(TYPES) == []


@pytest.mark.parametrize("name", NAMES)
def test_one_metaobject_per_type(fakes: dict, name: str) -> None:
    # No parent: see metaobject_helper.
    cls = {t.__name__: t for t in TYPES}[name]
    addresses = metaobject_addresses(fakes[name])
    assert addresses == {static_address(cls)}, (
        f"{name}: a signal is connected to a method without @QtCore.Slot"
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
