# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""A `label` read that raises: the Rust InputIdentifier does what PySide did for the
old Python property (frozen in frozen_input_identifier.py): the exception goes to
sys.excepthook (the program logs it; with none it is a traceback on stderr), Qt warns
"An error occurred executing the property metacall", the QML binding that reads it
gets the exception as a JavaScript error, and a read from Python gives an empty
text."""

from __future__ import annotations

import importlib.util
import pathlib
import re
import sys
import uuid
from typing import Any

import pytest
from PySide6 import QtCore, QtQml

from gremlin import device_aliases
from gremlin.types import InputType

_GUID = uuid.UUID("11111111-2222-3333-4444-555555555555")

QML = b"""import QtQml
QtObject {
    property string out: ""
    Component.onCompleted: {
        try {
            var v = obj.label
            out = "read " + typeof v
        } catch (e) {
            out = "threw " + e
        }
    }
}"""


def _frozen() -> Any:  # noqa: ANN401
    spec = importlib.util.spec_from_file_location(
        "frozen_input_identifier",
        pathlib.Path(__file__).with_name("frozen_input_identifier.py"),
    )
    assert spec is not None and spec.loader is not None
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module.InputIdentifier


def _probe(obj: QtCore.QObject, monkeypatch: pytest.MonkeyPatch) -> dict:
    """What a Python read, a QML read, sys.excepthook and Qt's message handler saw."""
    hooks: list[tuple[str, str]] = []
    messages: list[str] = []
    monkeypatch.setattr(
        sys,
        "excepthook",
        lambda kind, value, _tb: hooks.append((kind.__name__, str(value))),
    )
    previous = QtCore.qInstallMessageHandler(lambda _t, _c, text: messages.append(text))
    try:
        python_read = obj.property("label")
        engine = QtQml.QQmlEngine()
        engine.rootContext().setContextProperty("obj", obj)
        component = QtQml.QQmlComponent(engine)
        component.setData(QML, QtCore.QUrl())
        shown = component.create()
        return {
            "python": python_read,
            "qml": shown.property("out"),
            "hooks": hooks,
            "messages": [m for m in messages if "libpyside" in m],
        }
    finally:
        QtCore.qInstallMessageHandler(previous)


def test_a_label_that_raises_matches_what_pyside_did(
    monkeypatch: pytest.MonkeyPatch, qapp: QtCore.QCoreApplication
) -> None:
    from gremlin.ui import input_identifier

    def boom(_guid: object) -> str:
        raise ValueError("boom")

    monkeypatch.setattr(device_aliases, "shown_name", boom)
    old = _frozen()(_GUID, InputType.JoystickButton, 3)
    new = input_identifier.make(_GUID, InputType.JoystickButton, 3)
    try:
        was = _probe(old, monkeypatch)
        now = _probe(new, monkeypatch)
    finally:
        old.deleteLater()
    assert was["python"] == now["python"] == ""
    assert was["qml"] == now["qml"] == "threw Error: boom"
    # One report per read (the Python read and the QML read).
    assert was["hooks"] == now["hooks"] == [("ValueError", "boom")] * 2
    pattern = re.compile(
        r'libpyside: An error occurred executing the property metacall ReadProperty '
        r'on property "label" of \w+/0x[0-9a-f]+'
    )
    assert len(was["messages"]) == len(now["messages"]) == 2
    assert all(pattern.fullmatch(m) for m in was["messages"] + now["messages"])
