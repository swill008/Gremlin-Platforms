# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""The viewers follow the input module feed on the main thread (thread batch
THR-VIEWERS, thread-ui.md 1.1): emitted from the input thread, each slot
runs queued on the main thread, and a burst is one update (R7)."""

from __future__ import annotations

import threading
import types
from collections.abc import Callable, Iterator

import pytest
from PySide6 import QtCore

from gremlin import input_thread, threads
from gremlin.modules.runtime import InputModuleRuntime
from gremlin.types import InputType


def _event() -> types.SimpleNamespace:
    return types.SimpleNamespace(
        device_guid="{AAAA}",
        event_type=InputType.JoystickAxis,
        identifier=1,
        value=0.5,
        is_pressed=False,
        synthetic=False,
    )


@pytest.fixture
def queued(qapp: object, monkeypatch: pytest.MonkeyPatch) -> Iterator[list[bool]]:
    """Not inline (the program's mode); the thread each guarded slot ran on
    is recorded: True when it was the main thread."""
    ran: list[bool] = []
    monkeypatch.setattr(
        threads,
        "assert_main",
        lambda what: ran.append(threading.current_thread() is threading.main_thread()),
    )
    input_thread.set_inline(False)
    yield ran
    input_thread.set_inline(True)


def _emit_from_worker(signal: object, count: int = 1) -> None:
    def work() -> None:
        for _ in range(count):
            signal.emit(_event())  # type: ignore[attr-defined]

    worker = threading.Thread(target=work)
    worker.start()
    worker.join(5.0)
    assert not worker.is_alive()
    QtCore.QCoreApplication.processEvents()


def _make_live() -> object:
    from gremlin.ui.live_input import DeviceLiveState

    return DeviceLiveState()


def _make_pair() -> object:
    from gremlin.ui.pair_live import PairLiveThrottle

    return PairLiveThrottle()


def _make_logical() -> object:
    from gremlin.ui.logical_layout import LogicalLayoutModel

    return LogicalLayoutModel()


def _home_cards(monkeypatch: pytest.MonkeyPatch) -> tuple[object, list[bool]]:
    """Home's Rust card list with a card for the event's device; the backend
    records the thread each applied event ran on (True: the main thread)."""
    from rust_modules import (
        ModuleListModel,  # pyright: ignore[reportMissingImports]  (test/)
    )

    from gremlin import device_initialization
    from gremlin.ui import rust_install

    stick = types.SimpleNamespace(
        name="Stick", device_guid="{AAAA}", vendor_id=1, product_id=1,
        button_count=1, axis_count=1, hat_count=0,
    )
    monkeypatch.setattr(device_initialization, "physical_devices", lambda: [stick])
    monkeypatch.setattr(device_initialization, "vjoy_devices", lambda: [])
    model = ModuleListModel()
    backend = rust_install._modules_backend
    applied: list[bool] = []

    def last_from_hid(_direction: str) -> bool:
        applied.append(threading.current_thread() is threading.main_thread())
        return False

    monkeypatch.setattr(backend, "last_from_hid", last_from_hid)
    return model, applied


@pytest.mark.parametrize(
    ("make", "name"),
    [
        (_make_live, "_on_event"),
        (_make_pair, "_on_event"),
        (_make_logical, "_on_input"),
    ],
)
def test_event_slot_runs_on_the_main_thread(
    queued: list[bool], make: Callable[[], object], name: str
) -> None:
    # Old: a direct connection, so the slot ran on the emitting thread.
    viewer = make()
    try:
        _emit_from_worker(InputModuleRuntime().event)
        assert queued, f"{name} never ran"
        assert all(queued), f"{name} ran off the main thread"
    finally:
        InputModuleRuntime().event.disconnect(getattr(viewer, name))


def test_the_rust_xbox_pad_takes_the_feed_on_the_main_thread(
    queued: list[bool],
) -> None:
    # The Rust XboxPadLive (Gremlin.Backend): the feed is emitted on the input thread
    # and reaches the page queued, so its value is there only once the main thread
    # runs its events.
    from rust_xbox import XboxPadLive  # pyright: ignore[reportMissingImports]  (test/)

    live = XboxPadLive()
    live.active = True
    seen: list[float] = []

    def work() -> None:
        InputModuleRuntime().event.emit(_event())
        seen.append(live.hwAxis("{AAAA}", 1))

    worker = threading.Thread(target=work)
    worker.start()
    worker.join(5.0)
    assert not worker.is_alive()
    assert seen == [0.0], "the event was applied on the input thread"
    import rust_models  # pyright: ignore[reportMissingImports]  (test/)

    rust_models.settle(120)
    assert live.hwAxis("{AAAA}", 1) == 0.5
    live.active = False


def test_home_cards_apply_events_on_the_main_thread(
    queued: list[bool], monkeypatch: pytest.MonkeyPatch
) -> None:
    import rust_models  # pyright: ignore[reportMissingImports]  (test/)

    _model, applied = _home_cards(monkeypatch)
    _emit_from_worker(InputModuleRuntime().event)
    rust_models.settle(100)
    assert applied, "the card list never applied the event"
    assert all(applied), "the card list applied it off the main thread"


def test_keyboard_slot_runs_on_the_main_thread(queued: list[bool]) -> None:
    from gremlin.ui.keyboard_layout import KeyboardLayoutModel

    model = KeyboardLayoutModel()
    try:
        _emit_from_worker(InputModuleRuntime().key_event)
        assert queued
        assert all(queued)
    finally:
        InputModuleRuntime().key_event.disconnect(model._on_key)  # noqa: SLF001


def test_a_burst_for_one_device_is_applied_once(
    queued: list[bool], monkeypatch: pytest.MonkeyPatch
) -> None:
    import rust_models  # pyright: ignore[reportMissingImports]  (test/)

    _model, applied = _home_cards(monkeypatch)
    _emit_from_worker(InputModuleRuntime().event, count=500)
    rust_models.settle(200)
    # Old: one update per event (500).
    assert len(applied) == 1
