# -*- coding: utf-8; -*-
# SPDX-License-Identifier: GPL-3.0-only

"""Device Bindings models (the Rust HardwareLayoutModel) don't pile up
listeners: the program's notices come through one list of live page models
(one listener on the device store, added once), a deleted model is dropped
from it, and a live model hears the store's held changes (memory probe,
claude/audits/2026-11-24-upstream-since-fork/memory.md).

Spec: none (no behaviour change).
"""

from __future__ import annotations

import gc
import uuid
from collections.abc import Iterator

import pytest
import qt_app  # pyright: ignore[reportMissingImports]  (test/)
from PySide6 import QtCore

from gremlin import rust_ui
from gremlin.modules import store
from test.unit.hardware_page_helper import HardwarePage, close, page_on

_APPS: list[QtCore.QCoreApplication] = []
STICK = uuid.UUID("11111111-2222-3333-4444-555555555555")


@pytest.fixture(scope="module", autouse=True)
def _app() -> Iterator[QtCore.QCoreApplication]:
    app = qt_app.app()
    _APPS.append(app)
    yield app


def _flush() -> None:
    QtCore.QCoreApplication.sendPostedEvents(None, QtCore.QEvent.Type.DeferredDelete)
    QtCore.QCoreApplication.processEvents()
    gc.collect()


def test_models_add_no_store_listeners() -> None:
    """Made and deleted as a page switch does: the store's listeners stay."""
    first = HardwarePage()  # installs the one listener
    before = len(store._pending_listeners)
    first.delete()
    for _ in range(5):
        model = HardwarePage()
        model.delete()
        _flush()
    assert len(store._pending_listeners) == before


def test_a_deleted_model_hears_nothing() -> None:
    model = HardwarePage()
    model.delete()
    _flush()
    # A notice with no live model, and one while another lives: no crash.
    rust_ui.load().layout_notice("_on_pending", "held", "")
    other = HardwarePage()
    rust_ui.load().layout_notice("_on_pending", "held", "")
    other.delete()


def test_a_live_model_hears_the_stores_held_change() -> None:
    model = page_on(STICK, (("button", 1),), "Stick")
    try:
        assert [g["name"] for g in model.groups if g["name"]] == []
        store.set_pending_layout(
            str(STICK),
            {"groups": ["Held"], "order": [], "group_of": {}},
            {},
            "Stick",
        )
        assert [g["name"] for g in model.groups if g["name"]] == ["Held"]
    finally:
        close(model)
