# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""The Rust input listener (screen 25) beside what the Python class did: its label
text, its signals, the plain maps it emits, and input that arrives while it is being
stopped or deleted (a queued event is delivered late, as Python's queued call was; none
reaches a model that is gone)."""

from __future__ import annotations

import uuid
from collections.abc import Iterator

import pytest
import qt_app  # pyright: ignore[reportMissingImports]  (test/)
import rust_listener  # pyright: ignore[reportMissingImports]  (test/)
from PySide6 import QtCore, QtQml

from gremlin import keyboard, shared_state
from gremlin.types import Event, InputType
from gremlin.ui import rust_install

_KB = uuid.UUID("{6F1D2B61-D5A0-11CF-BFC7-444553540000}")
_STICK = uuid.UUID("{61111111-2222-3333-4444-555555555555}")


@pytest.fixture(scope="module", autouse=True)
def _app() -> Iterator[QtCore.QCoreApplication]:
    yield qt_app.app()


@pytest.fixture(autouse=True)
def _highlighting() -> Iterator[None]:
    before = shared_state.suspend_input_highlighting()
    yield
    shared_state.set_suspend_input_highlighting(before)


def _key(name: str, pressed: bool = True) -> Event:
    key = keyboard.key_from_name(name)
    return Event(
        InputType.Keyboard, (key.scan_code, key.is_extended), _KB, "Default",
        is_pressed=pressed,
    )


def _button(number: int, pressed: bool = True) -> Event:
    return Event(
        InputType.JoystickButton, number, _STICK, "Default", is_pressed=pressed
    )


def _listener(
    kinds: list[str], several: bool = False
) -> tuple[rust_listener.RustListener, list]:
    model = rust_listener.RustListener()
    done: list[list] = []
    model.listeningTerminated.connect(lambda inputs: done.append(list(inputs)))
    model.setProperty("eventTypes", kinds)
    model.setProperty("multipleInputs", several)
    model.setProperty("enabled", True)
    return model, done


def test_the_label_reads_one_noncharacter_per_recorded_input(
    monkeypatch: pytest.MonkeyPatch,
) -> None:
    """Python's list of events reads in a QML Label as one U+FFFF each; it is kept."""
    monkeypatch.setattr("gremlin.ui.util._is_output_device", lambda guid: False)
    model, done = _listener(["button"], several=True)
    engine = QtQml.QQmlEngine()
    component = QtQml.QQmlComponent(engine)
    component.setData(
        b"import QtQml\nQtObject { property var m; property string t: m.currentInput }",
        QtCore.QUrl(),
    )
    holder = component.create()
    assert holder is not None
    holder.setProperty("m", model.m)
    assert holder.property("t") == ""
    model._joy_event_cb(_button(3))
    model._joy_event_cb(_button(4))
    model._joy_event_cb(_button(3, False))
    assert len(done) == 1
    assert holder.property("t") == "\uffff\uffff"
    model.enabled = False


def test_the_inputs_arrive_as_plain_maps_in_press_order_each_once() -> None:
    model, done = _listener(["button"], several=True)
    for number in (5, 3, 5):
        model._joy_event_cb(_button(number))
    model._joy_event_cb(_button(5, False))
    assert done == [
        [
            {"deviceGuid": str(_STICK), "eventType": "button", "identifier": [5]},
            {"deviceGuid": str(_STICK), "eventType": "button", "identifier": [3]},
        ]
    ]
    assert rust_install.plain_events([_button(5)]) == done[0][:1]
    model.enabled = False


def test_signals_fire_once_per_change() -> None:
    model = rust_listener.RustListener()
    seen: list[object] = []
    model.enabledChanged.connect(lambda v: seen.append(("enabled", v)))
    model.eventTypesChanged.connect(lambda: seen.append("types"))
    model.multipleInputsChanged.connect(lambda v: seen.append(("multiple", v)))
    model.setProperty("eventTypes", ["key", "axis"])
    model.setProperty("eventTypes", ["axis", "key"])
    assert model.property("eventTypes") == ["axis", "key"]
    model.setProperty("multipleInputs", True)
    model.setProperty("multipleInputs", True)
    model.enabled = True
    model.enabled = True
    model.enabled = False
    assert seen == [
        "types", ("multiple", True), ("enabled", True), ("enabled", False),
    ]


def test_input_that_arrives_after_stop_is_still_delivered_once_as_in_python() -> None:
    """A press queued before the listener was stopped is handled when it arrives:
    the old class ended Listen with it as well (golden `late_input_after_stop`)."""
    model, done = _listener(["button"])
    model.enabled = False
    model._joy_event_cb(_button(4))
    assert [[e["identifier"] for e in d] for d in done] == [[[4]]]


class _Source(QtCore.QObject):
    key = QtCore.Signal(object)


def test_a_queued_event_is_delivered_after_the_listener_was_stopped() -> None:
    model, done = _listener(["key"])
    source = _Source()
    source.key.connect(model._kb_event_cb, QtCore.Qt.ConnectionType.QueuedConnection)
    source.key.emit(_key("a"))
    assert done == []  # queued, not yet delivered
    model.enabled = False
    qt_app.app().processEvents()
    scan = keyboard.key_from_name("a").scan_code
    assert [[e["identifier"] for e in d] for d in done] == [[[scan, 0]]]


def test_a_queued_event_for_a_deleted_listener_is_dropped() -> None:
    model, done = _listener(["key"])
    relay = model.relay
    source = _Source()
    queued = QtCore.Qt.ConnectionType.QueuedConnection
    source.key.connect(relay._kb_event_cb, queued)  # type: ignore[attr-defined]
    source.key.emit(_key("a"))
    address = int(__import__("shiboken6").getCppPointer(model.m)[0])
    model.delete()
    qt_app.app().processEvents()
    assert done == []
    assert address not in rust_install._listener_relays


def test_the_esc_timer_of_a_deleted_listener_does_nothing() -> None:
    model, done = _listener(["button"])
    relay = model.relay
    model._kb_event_cb(_key("esc"))
    assert relay._abort_timer is not None  # type: ignore[attr-defined]
    model.delete()
    relay._abort_listening()  # type: ignore[attr-defined]  # the timer ran out late
    assert done == []
    relay.cancel_abort()  # type: ignore[attr-defined]
