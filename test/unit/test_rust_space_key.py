# -*- coding: utf-8; -*-
# SPDX-License-Identifier: GPL-3.0-only

"""The Rust DeviceMapSpaceKey (H23, Gremlin.Backend, space_key_model.rs and
space_key.cpp) against the frozen Python class (testdata/frozen_device_map_options.py).

Real key events go to an off-screen QML window (Qt-internal sendEvent, nothing
reaches the OS), with focus in a text field and out of it, with Space
auto-repeating, with Space released, and with the application deactivating.
For each step the Rust and the Python filter must agree on `held` and on the
heldChanged signals, and every event must be accepted or ignored exactly as with
no filter at all (the filter only watches)."""

from __future__ import annotations

import importlib.util
import pathlib
from collections.abc import Callable
from typing import Any

import pytest
import rust_models  # pyright: ignore[reportMissingImports]  (test/)
from PySide6 import QtCore, QtQml

FROZEN = (
    pathlib.Path(__file__).resolve().parents[2]
    / "native/crates/ui/src/device_map/testdata/frozen_device_map_options.py"
)

QML = b"""
import QtQuick
Window {
    width: 200; height: 100; visible: true
    TextInput { objectName: "field"; anchors.fill: parent; focus: true }
}
"""

KEY = QtCore.Qt.Key
EV = QtCore.QEvent.Type


def _frozen() -> Any:  # noqa: ANN401
    spec = importlib.util.spec_from_file_location("frozen_space_key", FROZEN)
    assert spec is not None and spec.loader is not None
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


def _key(kind: QtCore.QEvent.Type, key: int, repeat: bool = False) -> Any:  # noqa: ANN401
    from PySide6 import QtGui

    return QtGui.QKeyEvent(
        kind,
        key,
        QtCore.Qt.KeyboardModifier.NoModifier,
        " " if key == KEY.Key_Space else "",
        repeat,
    )


# (name, event factory, focus in the text field first)
STEPS: list[tuple[str, Callable[[], Any], bool]] = [
    ("press, field focused", lambda: _key(EV.KeyPress, KEY.Key_Space), True),
    ("auto-repeat press", lambda: _key(EV.KeyPress, KEY.Key_Space, True), True),
    ("auto-repeat release", lambda: _key(EV.KeyRelease, KEY.Key_Space, True), True),
    ("release, field focused", lambda: _key(EV.KeyRelease, KEY.Key_Space), True),
    ("press, no focus", lambda: _key(EV.KeyPress, KEY.Key_Space), False),
    (
        "auto-repeat press, no focus",
        lambda: _key(EV.KeyPress, KEY.Key_Space, True),
        False,
    ),
    ("other key press", lambda: _key(EV.KeyPress, KEY.Key_A), False),
    ("other key release", lambda: _key(EV.KeyRelease, KEY.Key_A), False),
    ("release, no focus", lambda: _key(EV.KeyRelease, KEY.Key_Space), False),
    ("release again", lambda: _key(EV.KeyRelease, KEY.Key_Space), False),
    ("press again, field focused", lambda: _key(EV.KeyPress, KEY.Key_Space), True),
    ("other key while held", lambda: _key(EV.KeyPress, KEY.Key_Escape), True),
    ("application deactivates", lambda: QtCore.QEvent(EV.ApplicationDeactivate), True),
    ("deactivate again", lambda: QtCore.QEvent(EV.ApplicationDeactivate), True),
    ("press after deactivate", lambda: _key(EV.KeyPress, KEY.Key_Space), True),
    ("activate leaves it", lambda: QtCore.QEvent(EV.ApplicationActivate), True),
    ("release last", lambda: _key(EV.KeyRelease, KEY.Key_Space), True),
]


def _run(
    make: Callable[[], tuple[QtCore.QObject, Any]] | None,
) -> list[tuple[bool, bool, list[bool]]]:
    """Each step's (accepted, held, heldChanged values) with one filter or none."""
    app = rust_models.app()
    engine = QtQml.QQmlEngine()
    component = QtQml.QQmlComponent(engine)
    component.setData(QML, QtCore.QUrl())
    window = component.create()
    assert window is not None, [e.toString() for e in component.errors()]
    field = window.findChild(QtCore.QObject, "field")
    assert field is not None
    rust_models.settle(50)
    model, keep = make() if make is not None else (None, None)
    seen: list[bool] = []
    if model is not None:
        model.heldChanged.connect(lambda: seen.append(bool(model.property("held"))))
    out = []
    for _name, make_event, focus in STEPS:
        field.setProperty("focus", focus)
        if focus:
            QtCore.QMetaObject.invokeMethod(field, "forceActiveFocus")
        del seen[:]
        event = make_event()
        target = (
            app
            if event.type() in (EV.ApplicationDeactivate, EV.ApplicationActivate)
            else window
        )
        QtCore.QCoreApplication.sendEvent(target, event)
        held = bool(model.property("held")) if model is not None else False
        out.append((event.isAccepted(), held, seen[:]))
    del keep
    window.deleteLater()
    rust_models.settle(50)
    return out


def _python() -> tuple[QtCore.QObject, Any]:
    model = _frozen().DeviceMapSpaceKey()
    return model, model


def _rust() -> tuple[QtCore.QObject, Any]:
    made = rust_models.Made("DeviceMapSpaceKey")
    return made.m, made


@pytest.fixture(scope="module")
def runs() -> dict[str, list[tuple[bool, bool, list[bool]]]]:
    rust_models.app()
    return {"none": _run(None), "python": _run(_python), "rust": _run(_rust)}


def test_held_and_signals_match_the_python_class(runs: dict) -> None:
    for n, (name, _event, _focus) in enumerate(STEPS):
        assert runs["rust"][n][1:] == runs["python"][n][1:], name


def test_no_event_is_accepted_or_ignored_differently(runs: dict) -> None:
    for n, (name, _event, _focus) in enumerate(STEPS):
        assert runs["rust"][n][0] == runs["none"][n][0] == runs["python"][n][0], name


def test_space_goes_on_to_the_focused_field(runs: dict) -> None:
    # The filter only watches: a focused text field still takes the key.
    assert runs["rust"][0] == (True, True, [True])


def test_the_steps_exercise_both_values(runs: dict) -> None:
    helds = {step[1] for step in runs["rust"]}
    assert helds == {True, False}
    assert any(step[2] for step in runs["rust"])


def test_it_is_a_rust_type_in_gremlin_backend() -> None:
    made = rust_models.Made("DeviceMapSpaceKey")
    assert made.m.metaObject().className() == "DeviceMapSpaceKey"
    assert made.m.property("held") is False


def test_held_follows_space_and_the_application_deactivating(runs: dict) -> None:
    names = [s[0] for s in STEPS]
    held = {name: runs["rust"][n][1] for n, name in enumerate(names)}
    assert held["auto-repeat release"] is True  # an auto-repeat release does not let go
    assert held["release, field focused"] is False
    assert held["other key while held"] is True
    assert held["application deactivates"] is False
    assert held["press after deactivate"] is True
    assert held["activate leaves it"] is True
    assert held["release last"] is False
