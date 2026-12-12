# -*- coding: utf-8; -*-
# SPDX-License-Identifier: GPL-3.0-only

"""Test helper: the Sensitivity window's Rust model (SensitivityWindowModel,
Gremlin.Backend, native/crates/ui source sensitivity_model.rs) made the way
SensitivityWindow.qml makes it, over the real Python side
(gremlin.ui.rust_install's Sensitivity backend). Nothing else real is
touched.

`SensitivityWindowModel()` reads like the old Python class: the properties by
name (the writable ones can be set), the signals connect like Qt signals, the
slots go through QML expressions (see rust_models.py), and the private names
tests used to reach (`_on_event`, `_flush_live`, `_poll_precision`, `_undo`,
`_advanced`, `_editors`, `_poll`, `_item` ...) are shims over the model's
entry points and the backend's records (contract: scratchpad h21b_contract).

The helper is a QObject that owns the Rust model, so `shiboken6.delete(window)`
deletes both (the window goes with the test)."""

from __future__ import annotations

import json
from types import SimpleNamespace
from typing import Any

import rust_models  # pyright: ignore[reportMissingImports]  (test/)
import shiboken6
from PySide6 import QtCore, QtQml

PROPERTIES = frozenset(
    {
        "title", "inputKey", "running", "shape", "gentle", "gentleEnd",
        "normalCurvature", "normalOutput", "precisionOn", "precisionCurvature",
        "precisionOutput", "works", "buttonText", "alsoAxes", "hasSensitivity",
        "dirty", "precisionTip", "graphNormal", "graphPrecision", "stickTable",
        "normalPick", "precisionPick", "leftOut", "liveValue", "precisionLive",
        "previewing", "outputNow", "outputTip", "normalKind", "precisionKind",
        "placeholderEditor", "normalCurveEditor", "precisionCurveEditor",
        "canSave", "saveProblem", "capturing", "canUndo", "canRedo", "layout",
    }
)  # fmt: skip
WRITABLE = frozenset(
    {
        "shape", "gentle", "gentleEnd", "normalCurvature", "normalOutput",
        "precisionOn", "precisionCurvature", "precisionOutput", "works", "layout",
    }
)  # fmt: skip
SIGNALS = {
    "changed": "changed()",
    "runningChanged": "runningChanged()",
    "liveChanged": "liveChanged()",
    "layoutChanged": "layoutChanged()",
    "captureChanged": "captureChanged()",
    "captureDone": "captureDone(bool)",
    "saved": "saved(bool)",
    "historyChanged": "historyChanged()",
}
# The live timer (33 ms single shot) and the poll timer (100 ms), children of the model.
LIVE_MS = 33
POLL_MS = 100


class _Signal:
    def __init__(self, model: QtCore.QObject, signature: str) -> None:
        self._model = model
        self._signature = signature

    def connect(self, slot: Any) -> None:  # noqa: ANN401
        QtCore.QObject.connect(self._model, QtCore.SIGNAL(self._signature), slot)

    def disconnect(self, slot: Any) -> None:  # noqa: ANN401
        QtCore.QObject.disconnect(self._model, QtCore.SIGNAL(self._signature), slot)


class _Depth:
    """`len(window._undo)`: the depth the model reports (the steps themselves
    are the model's)."""

    def __init__(self, ask: Any) -> None:  # noqa: ANN401
        self._ask = ask

    def __len__(self) -> int:
        return int(self._ask())


class _Timer:
    """A timer of the model by its interval (`isActive()`)."""

    def __init__(self, model: QtCore.QObject, interval: int) -> None:
        self._model = model
        self._interval = interval

    def _timer(self) -> QtCore.QTimer | None:
        for timer in self._model.findChildren(QtCore.QTimer):
            if timer.interval() == self._interval:
                return timer
        return None

    def isActive(self) -> bool:  # noqa: N802
        timer = self._timer()
        return timer is not None and timer.isActive()


class SensitivityWindowModel(QtCore.QObject):
    """A Rust SensitivityWindowModel made by QML, with the old class's calling
    style."""

    def __init__(self, parent: QtCore.QObject | None = None) -> None:
        super().__init__(parent)
        from gremlin.ui import rust_install

        rust_install.install_defaults()
        made = rust_models.Made("SensitivityWindowModel")
        object.__setattr__(self, "_made", made)
        object.__setattr__(self, "m", made.m)
        object.__setattr__(self, "_layout_object", None)
        # The helper owns the model: deleting the helper deletes it.
        made.m.setParent(self)

    # QML expressions (errors are errors: a missing slot is an AttributeError).

    def _run(self, code: str) -> object:
        made = self._made  # type: ignore[attr-defined]
        expression = QtQml.QQmlExpression(
            QtQml.QQmlEngine.contextForObject(made.root), made.root, code
        )
        value, _undefined = expression.evaluate()
        if expression.hasError():
            raise AttributeError(expression.error().toString())
        return value

    def _has_method(self, name: str) -> bool:
        meta = self.m.metaObject()  # type: ignore[attr-defined]
        return any(
            bytes(meta.method(i).name().data()).decode() == name
            for i in range(meta.methodCount())
        )

    def _record(self) -> Any:  # noqa: ANN401
        from gremlin.ui import rust_install

        address = int(shiboken6.getCppPointer(self.m)[0])  # type: ignore[attr-defined]
        return rust_install.sensitivity_records[address]  # type: ignore[attr-defined]

    # The old class's private names.

    @property
    def _undo(self) -> _Depth:
        return _Depth(lambda: self._run("m._undoDepth()"))

    @property
    def _redo(self) -> _Depth:
        return _Depth(lambda: self._run("m._redoDepth()"))

    @property
    def _advanced(self) -> dict[str, Any]:
        data = self._record().data
        return {slot: data.get(slot) for slot in ("normal", "precision")}

    @property
    def _editors(self) -> dict[str, Any]:
        editors = self._record().editors
        return {slot: editors.get(slot) for slot in ("normal", "precision")}

    @property
    def _poll(self) -> _Timer:
        return _Timer(self.m, POLL_MS)  # type: ignore[attr-defined]

    @property
    def _live_timer(self) -> _Timer:
        return _Timer(self.m, LIVE_MS)  # type: ignore[attr-defined]

    def _on_event(self, event: object) -> None:
        self._record().relay.on_event(event)

    def _on_claimed_key(self, event: object) -> None:
        self._record().relay.on_key(event)

    def _flush_live(self) -> None:
        self._run("m.flushLive()")

    def _poll_precision(self) -> None:
        self._run("m.pollPrecision()")

    def _clear_history(self) -> None:
        self._run("m._clearHistory()")

    def _on_pane_changed(self) -> None:
        self._run("m.onPaneChanged()")

    def _on_curve_edited(self, curve: str) -> None:
        self._run(f"m.onCurveEdited({json.dumps(curve)})")

    def _item(self, key: str) -> Any:  # noqa: ANN401
        """The page's row for `key` (type, id, choice_label), None for none."""
        from gremlin.types import InputType
        from gremlin.ui import rust_install

        layout = self._layout_object  # type: ignore[attr-defined]
        if layout is None:
            return None
        text = str(rust_install.layout_call(layout, "itemInfo", key) or "")
        if not text:
            return None
        info = json.loads(text)
        return SimpleNamespace(
            type=InputType.to_enum(info["kind"]),
            id=int(info["id"]),
            choice_label=str(info["choiceLabel"]),
        )

    # Properties, signals and slots by name.

    def __getattr__(self, name: str) -> Any:  # noqa: ANN401
        if name in SIGNALS:
            return _Signal(self.m, SIGNALS[name])  # type: ignore[attr-defined]
        if name in PROPERTIES:
            if name == "layout":
                return self._layout_object  # type: ignore[attr-defined]
            value = self.m.property(name)  # type: ignore[attr-defined]
            if name in ("alsoAxes", "leftOut", "graphNormal", "graphPrecision"):
                return list(value or [])
            return value
        if name.startswith("_"):
            raise AttributeError(name)

        if not self._has_method(name):
            raise AttributeError(name)

        def call(*args: object) -> object:
            text = ", ".join(json.dumps(a) for a in args)
            return self._run(f"m.{name}({text})")

        return call

    def __setattr__(self, name: str, value: object) -> None:
        if name in WRITABLE:
            if name == "layout":
                object.__setattr__(self, "_layout_object", value)
            self.m.setProperty(name, value)  # type: ignore[attr-defined]
        else:
            super().__setattr__(name, value)
