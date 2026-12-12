# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""The vJoy Viewer's Rust models (H17; 03 S122, native/crates/ui,
input_viewer_model.rs):
what the Python models did that the rules' golden tests (input_viewer_window/tests.rs)
cannot show, on the real path: the input module feed reaching a card queued from the
input
thread and direct on the main thread, Python's notices reaching every model at once, and
the event Python hands over."""

from __future__ import annotations

import threading
import types
from collections.abc import Iterator

import pytest
import rust_viewer  # pyright: ignore[reportMissingImports]  (test/)
from PySide6 import QtCore

from gremlin import input_thread
from gremlin.modules.runtime import InputModuleRuntime
from gremlin.types import InputType
from gremlin.ui import rust_install

GUID = "{AAAA1111-0000-0000-0000-000000000001}"


class _Backend(rust_install._ViewerBackend):
    """The real backend with the hardware id the card follows given."""

    @staticmethod
    def watched_vjoy(guid: str) -> list[tuple[str, int]]:
        return []


def _event(identifier: int = 3, pressed: bool = True) -> types.SimpleNamespace:
    return types.SimpleNamespace(
        device_guid=GUID,
        event_type=InputType.JoystickButton,
        identifier=identifier,
        value=0.0,
        is_pressed=pressed,
        synthetic=False,
    )


@pytest.fixture
def card(qapp: object) -> Iterator[rust_viewer.PairLiveThrottle]:
    live = rust_viewer.PairLiveThrottle(_Backend())
    live.guid = GUID
    yield live
    live.delete()
    input_thread.set_inline(True)


def _emit_from_worker(event: object) -> None:
    worker = threading.Thread(target=lambda: InputModuleRuntime().event.emit(event))
    worker.start()
    worker.join(5.0)
    assert not worker.is_alive()


def test_the_feed_reaches_the_card_queued_from_the_input_thread(
    card: rust_viewer.PairLiveThrottle,
) -> None:
    # Thread-ui.md 1.1: the program's mode; emitted off the main thread, the card
    # changes on
    # the main thread when its event loop turns, not before.
    input_thread.set_inline(False)
    _emit_from_worker(_event())
    assert card.buttonValue(3) == 0.0
    # Python's forwarder (a callable on the signal) runs on the signal's thread, then
    # the card's own queued call: two turns of the loop at most.
    main = threading.main_thread().ident
    for _ in range(3):
        QtCore.QCoreApplication.processEvents()
    assert card.buttonValue(3) == 1.0
    assert main == threading.get_ident()


def test_the_feed_reaches_the_card_at_once_when_the_thread_is_inline(
    card: rust_viewer.PairLiveThrottle,
) -> None:
    # Python's connection was automatic: emitted on the main thread, the slot ran at
    # once.
    input_thread.set_inline(True)
    InputModuleRuntime().event.emit(_event(4))
    assert card.buttonValue(4) == 1.0


def test_a_burst_of_axis_events_is_one_repaint(
    card: rust_viewer.PairLiveThrottle,
) -> None:
    # R7: the latest value per input, one stamp change per 50 ms step.
    input_thread.set_inline(True)
    stamps: list[int] = []
    card.axisStampChanged.connect(lambda: stamps.append(card.axisStamp))
    for number in range(500):
        InputModuleRuntime().event.emit(
            types.SimpleNamespace(
                device_guid=GUID,
                event_type=InputType.JoystickAxis,
                identifier=1,
                value=number / 500,
                is_pressed=False,
                synthetic=False,
            )
        )
    assert stamps == []
    assert card.axisValue(1) == pytest.approx(499 / 500)
    QtCore.QCoreApplication.processEvents()
    import time

    deadline = time.monotonic() + 2.0
    while not stamps and time.monotonic() < deadline:
        QtCore.QCoreApplication.processEvents()
        time.sleep(0.005)
    assert stamps == [1]


def test_an_event_of_another_device_is_ignored(
    card: rust_viewer.PairLiveThrottle,
) -> None:
    input_thread.set_inline(True)
    other = _event()
    other.device_guid = "{BBBB2222-0000-0000-0000-000000000002}"
    InputModuleRuntime().event.emit(other)
    assert card.buttonValue(3) == 0.0
    assert card.buttonStamp == 0


def test_the_event_python_hands_over() -> None:
    args = rust_install.viewer_event_args

    class Bad:
        def __float__(self) -> float:
            raise ValueError

        def __int__(self) -> int:
            raise ValueError

    def ns(**kw: object) -> types.SimpleNamespace:
        base = {
            "device_guid": GUID,
            "event_type": InputType.JoystickAxis,
            "identifier": 2,
            "value": "0.25",
            "is_pressed": False,
        }
        return types.SimpleNamespace(**{**base, **kw})

    key = "aaaa1111000000000000000000000001"
    assert args(ns()) == (key, "axis", 2, 0.25, None, "neutral", 0.0, 0.0)
    assert args(ns(value=Bad()))[3] is None
    assert args(ns(identifier=Bad()))[2] is None
    assert args(ns(event_type=InputType.JoystickButton, is_pressed=True))[4] is True
    hat = ns(event_type=InputType.JoystickHat)
    assert args(types.SimpleNamespace(**{**vars(hat), "value": (0, 1)}))[5:] == (
        "pair",
        0.0,
        1.0,
    )
    assert args(types.SimpleNamespace(**{**vars(hat), "value": ("a", "b")}))[5] == (
        "pair_bad"
    )
    for neutral in (None, 0, 0.0, "center", "Center", "neutral"):
        assert args(types.SimpleNamespace(**{**vars(hat), "value": neutral}))[5] == (
            "neutral"
        )
    assert args(types.SimpleNamespace(**{**vars(hat), "value": 8}))[5] == "other"
    assert args(types.SimpleNamespace(**{**vars(hat), "value": [1]}))[5] == "other"
    assert args(ns(event_type=InputType.Keyboard))[1] == "other"


def test_a_notice_from_another_thread_reaches_the_models_queued(
    qapp: object,
) -> None:
    from gremlin.signal import signal

    rust_viewer.install()
    devices = rust_viewer.ModulePairDeviceModel()
    resets = []
    devices.modelReset.connect(lambda: resets.append(threading.get_ident()))
    try:
        QtCore.QCoreApplication.processEvents()
        resets.clear()
        # On the main thread: at once.
        signal.deviceNamesChanged.emit()
        assert len(resets) == 1
        resets.clear()
        # From another thread: queued to the model's thread.
        worker = threading.Thread(target=signal.deviceNamesChanged.emit)
        worker.start()
        worker.join(5.0)
        assert resets == []
        QtCore.QCoreApplication.processEvents()
        assert resets == [threading.main_thread().ident]
    finally:
        devices.delete()


def test_a_wrong_thread_ends_the_slot_and_is_logged(
    card: rust_viewer.PairLiveThrottle,
    monkeypatch: pytest.MonkeyPatch,
    caplog: pytest.LogCaptureFixture,
) -> None:
    # Python's slot started with threads.assert_main; with the guard raising (tests),
    # the slot ended there: nothing changes and the error is logged
    # (RUST-H8-SLOT-RAISE).
    from gremlin import threads

    def guard(what: str) -> None:
        if what == "PairLiveThrottle._on_event":
            raise threads.WrongThread(f"{what} must run on the main thread")

    monkeypatch.setattr(threads, "assert_main", guard)
    input_thread.set_inline(True)
    InputModuleRuntime().event.emit(_event(5))
    assert card.buttonValue(5) == 0.0
    assert any(
        "_onEvent raised: WrongThread: PairLiveThrottle._on_event must run on the main"
        in record.getMessage()
        for record in caplog.records
    )


def test_the_guard_sees_the_thread_the_slot_runs_on(
    card: rust_viewer.PairLiveThrottle, monkeypatch: pytest.MonkeyPatch
) -> None:
    from gremlin import threads

    ran: list[tuple[str, bool]] = []
    monkeypatch.setattr(
        threads,
        "assert_main",
        lambda what: ran.append(
            (what, threading.current_thread() is threading.main_thread())
        ),
    )
    input_thread.set_inline(False)
    _emit_from_worker(_event(6))
    for _ in range(3):
        QtCore.QCoreApplication.processEvents()
    ours = [on_main for what, on_main in ran if what == "PairLiveThrottle._on_event"]
    assert ours == [True]


def _claimed_fakes(monkeypatch: pytest.MonkeyPatch) -> None:
    from gremlin.modules import hardware

    device = types.SimpleNamespace(
        axis_map=[], axis_count=0, button_count=2, hat_count=0
    )
    monkeypatch.setattr(hardware, "device_info", lambda guid: device)
    import gremlin.input_cache as input_cache

    monkeypatch.setattr(
        input_cache,
        "DeviceDatabase",
        lambda: types.SimpleNamespace(get_mapping=lambda d: None),
    )
    rust_install._ViewerBackend._claimed_devices.clear()


def test_a_hundred_live_claimed_lists_keep_their_devices(
    qapp: object, monkeypatch: pytest.MonkeyPatch
) -> None:
    # A live list's device is never evicted (the Python model kept its own until it
    # died).
    _claimed_fakes(monkeypatch)
    models = []
    try:
        for n in range(100):
            model = rust_viewer.ModuleClaimedInputModel()
            model.guid = f"{{00000000-0000-0000-0000-{n:012d}}}"
            models.append(model)
        assert all(model._device for model in models)
        assert len(rust_install._ViewerBackend._claimed_devices) == 100
    finally:
        for model in models:
            model.delete()


def test_a_dropped_claimed_list_is_forgotten_at_the_next_call(
    qapp: object, monkeypatch: pytest.MonkeyPatch
) -> None:
    _claimed_fakes(monkeypatch)
    keep = rust_viewer.ModuleClaimedInputModel()
    gone = rust_viewer.ModuleClaimedInputModel()
    try:
        keep.guid = "{00000000-0000-0000-0000-000000000001}"
        gone.guid = "{00000000-0000-0000-0000-000000000002}"
        assert len(rust_install._ViewerBackend._claimed_devices) == 2
        gone.delete()
        # Nothing yet: no Python call in the drop.
        assert len(rust_install._ViewerBackend._claimed_devices) == 2
        keep.deviceName = "x"  # a backend call
        assert len(rust_install._ViewerBackend._claimed_devices) == 1
        assert keep._device
    finally:
        keep.delete()
