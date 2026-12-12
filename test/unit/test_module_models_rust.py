# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""The Rust module models (native/crates/ui module_model.rs) where they must
behave as Python's ModuleListModel and DriverInputModel did at the edges: a
card size past Qt's int raises in the QML call, a friendly name the module
file holds as 0 or false shows as that value, Configure Module's events come
on the same event-loop turn as before, the no-argument and short overloads
still answer, and a notice during the model's own write is handled where
Python's nested handler ran."""

from __future__ import annotations

import types
from collections.abc import Iterator

import pytest
import rust_modules  # pyright: ignore[reportMissingImports]  (test/)
from PySide6 import QtCore, QtQml

from gremlin import device_initialization, event_handler, input_thread
from gremlin.signal import signal
from gremlin.ui import module_model


@pytest.fixture(scope="module", autouse=True)
def _app() -> Iterator[QtCore.QCoreApplication]:
    app = QtCore.QCoreApplication.instance() or QtCore.QCoreApplication([])
    yield app


def _expr(model: object, code: str) -> tuple[object, bool, str]:
    m = model.m  # type: ignore[attr-defined]
    expr = QtQml.QQmlExpression(QtQml.QQmlEngine.contextForObject(m), m, code)
    value, _undefined = expr.evaluate()
    return value, expr.hasError(), expr.error().toString() if expr.hasError() else ""


def _python_like(value: int) -> tuple[object, bool, str]:
    """What PySide's own int slot gives QML for `value` (the old model's way)."""

    class Old(QtCore.QObject):
        @QtCore.Slot(result=int)
        def w(self) -> int:
            return value

    engine = QtQml.QQmlEngine()
    old = Old()
    engine.rootContext().setContextProperty("old", old)
    expr = QtQml.QQmlExpression(engine.rootContext(), None, "old.w()")
    got, _undefined = expr.evaluate()
    return got, expr.hasError(), expr.error().toString() if expr.hasError() else ""


@pytest.mark.qt_no_exception_capture
def test_card_sizes_past_qt_int_raise_as_python_did(
    monkeypatch: pytest.MonkeyPatch,
) -> None:
    import sys
    import warnings

    module_model._set_sizes({"a": (300, 200), "b": (2**31, 200), "c": (10**30, 200)})
    hooked: list[str] = []
    monkeypatch.setattr(
        sys, "excepthook", lambda _t, value, _tb: hooked.append(repr(value))
    )
    try:
        model = rust_modules.ModuleListModel()
        assert _expr(model, "cardWidth('a')") == (300, False, "")
        assert _expr(model, "cardHeight('b')") == (200, False, "")
        for slug, value in (("b", 2**31), ("c", 10**30)):
            with warnings.catch_warnings(record=True) as ours_warned:
                warnings.simplefilter("always")
                hooked.clear()
                got = _expr(model, f"cardWidth('{slug}')")
                ours = list(hooked)
            with warnings.catch_warnings(record=True) as theirs_warned:
                warnings.simplefilter("always")
                hooked.clear()
                want = _python_like(value)
                theirs = list(hooked)
            # The same QML error, the same errors to the hook, the same warning.
            assert got[1:] == want[1:], slug
            assert ours == theirs, slug
            assert [str(w.message) for w in ours_warned] == [
                str(w.message) for w in theirs_warned
            ], slug
    finally:
        module_model._set_sizes({})


@pytest.fixture
def pjoy(monkeypatch: pytest.MonkeyPatch) -> str:
    devices = device_initialization.physical_devices()
    return str(next(d for d in devices if d.name == "pJoy Pro").device_guid)


def test_a_friendly_name_of_0_or_false_shows_the_raw_value(
    pjoy: str, monkeypatch: pytest.MonkeyPatch
) -> None:
    doc = {"claim": {"buttons": [1, 2], "friendly": {"button:1": 0, "button:2": False}}}
    monkeypatch.setattr(module_model, "_load_module_doc", lambda *_a: doc)
    model = rust_modules.DriverInputModel()
    model.loadDevice(pjoy, "pJoy Pro")
    rows = model._rows
    one = next(
        i for i, r in enumerate(rows) if r["kind"] == "button" and r["hwId"] == 1
    )
    two = next(
        i for i, r in enumerate(rows) if r["kind"] == "button" and r["hwId"] == 2
    )
    assert rows[one]["friendly"] == 0 and rows[one]["friendly"] is not False
    assert rows[two]["friendly"] is False
    # An edit and its Undo put back the text Python kept: str(value or "").
    model.setFriendly(one, "Fire")
    model.undo()
    assert model._rows[one]["friendly"] == ""
    model.deleteLater()


def test_module_setup_key_events_come_on_the_same_turn_as_before() -> None:
    input_thread.set_inline(True)
    model = rust_modules.DriverInputModel()
    model._load_keyboard({"keys": [], "keysChosen": True, "friendly": {}})
    before = model.rowCount()
    event = types.SimpleNamespace(
        is_pressed=True, identifier=(0x7F, True), synthetic=False
    )
    # Python's connection was queued: nothing during the emit, the press after
    # one turn of the event loop.
    event_handler.EventListener().keyboard_event.emit(event)
    assert model.rowCount() == before
    QtCore.QCoreApplication.processEvents()
    assert model.rowCount() == before + 1
    model.deleteLater()


def test_the_no_argument_and_short_forms_still_answer(pjoy: str) -> None:
    home = rust_modules.ModuleListModel()
    assert _expr(home, "importCanUndo()") == (False, False, "")
    assert _expr(home, "dropImportUndo()")[1:] == (False, "")
    value, failed, _ = _expr(home, "undoLastImport()")
    assert not failed and isinstance(value, str)
    setup = rust_modules.DriverInputModel()
    setup.loadDevice("{DEADBEEF-0000-0000-0000-000000000000}", "Gone Stick")
    # Refused (not plugged in) in each form, but answered: not a QML error.
    assert _expr(setup, "saveClaim('Gone Stick', 'source')") == (False, False, "")
    assert _expr(setup, "saveClaim('Gone Stick', 'source', '')") == (False, False, "")
    setup.deleteLater()


def test_a_notice_during_the_models_own_write_is_handled_where_python_did(
    monkeypatch: pytest.MonkeyPatch, tmp_path: object
) -> None:
    from gremlin.ui import rust_install

    home = rust_modules.ModuleListModel()
    backend = rust_install._modules_backend
    order: list[str] = []
    home.claimsChanged.connect(lambda: order.append("claimsChanged"))
    home.stepsChanged.connect(lambda: order.append("stepsChanged"))

    def write(_name: str, _guid: str, _url: str) -> bool:
        # The store's change notice comes inside the write (D-01-OWNER-NOTICES 6b).
        order.append("write")
        signal.moduleFilesChanged.emit()
        return True

    monkeypatch.setattr(backend, "local_file", lambda _url: True)
    monkeypatch.setattr(backend, "set_device_image", write)
    monkeypatch.setattr(backend, "image_state", lambda *_a: '{"n": %d}' % len(order))
    assert _expr(home, "setCardImage('keyboard', 'file:///x.png')")[1] is False
    # Python: the write, its notice's refresh in the middle of the step, then
    # the step itself.
    assert order[:3] == ["write", "claimsChanged", "stepsChanged"]
