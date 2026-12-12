# -*- coding: utf-8; -*-
# SPDX-License-Identifier: GPL-3.0-only

"""Test helper: the Search window's Rust model (SearchModel, Gremlin.Backend,
native/crates/ui source search_model.rs) made the way DialogSearch.qml makes
it, over the real Python side (gremlin.ui.rust_install._SearchBackend) and a
stand-in index. Nothing else real is touched.

`SearchModel(index=...)` reads like the old Python model: `rowCount`, `index`,
`data`, `roleNames`, the properties (`text`, `matchCase`, `wholeWord`,
`regex`, `suggestionsOn`, `lookIn`, `detailOpen` can be set), the signals
connect like Qt signals, and the slots go through QML expressions (see
rust_models.py). `get(row)` is one row's roles."""

from __future__ import annotations

import json
from typing import Any

import rust_models  # pyright: ignore[reportMissingImports]  (test/)
import shiboken6
from PySide6 import QtCore

DEBOUNCE_MS = 120
REBUILD_MS = 300
RECENT_MS = 1500
RECENT_MAX = 10

PROPERTIES = frozenset(
    {
        "text", "matchCase", "wholeWord", "regex", "suggestionsOn", "lookIn",
        "detailOpen", "filters", "resultCount", "profileCount", "didYouMean",
        "nothingFoundHints", "nothingFoundText", "queryError", "statusText",
        "unreadable", "recent", "suggestions", "prefixes", "listening",
        "heardText", "listenError", "canUndo",
    }
)  # fmt: skip
WRITABLE = frozenset(
    {"text", "matchCase", "wholeWord", "regex", "suggestionsOn", "lookIn", "detailOpen"}
)
SIGNALS = {
    "textChanged": "textChanged()",
    "togglesChanged": "togglesChanged()",
    "lookInChanged": "lookInChanged()",
    "resultsChanged": "resultsChanged()",
    "statusChanged": "statusChanged()",
    "recentChanged": "recentChanged()",
    "suggestionsChanged": "suggestionsChanged()",
    "listenChanged": "listenChanged()",
    "detailOpenChanged": "detailOpenChanged()",
    "undoChanged": "undoChanged()",
    "editRefused": "editRefused(QString,QString)",
}


class _Signal:
    def __init__(self, model: QtCore.QObject, signature: str) -> None:
        self._model = model
        self._signature = signature

    def connect(self, slot: Any) -> None:  # noqa: ANN401
        QtCore.QObject.connect(self._model, QtCore.SIGNAL(self._signature), slot)


class SearchModel:
    """A Rust SearchModel made by QML, with the old model's calling style."""

    def __init__(
        self, index: object | None = None, backend: object | None = None
    ) -> None:
        from gremlin.ui import rust_install

        self.backend = rust_install.install_search(backend, index)
        made = rust_models.Made("SearchModel")
        object.__setattr__(self, "_made", made)
        object.__setattr__(self, "m", made.m)
        object.__setattr__(
            self,
            "_item",
            shiboken6.wrapInstance(
                shiboken6.getCppPointer(made.m)[0], QtCore.QAbstractListModel
            ),
        )

    # The item model, as the view uses it.
    def rowCount(self) -> int:  # noqa: N802
        return self._item.rowCount()

    def index(self, row: int, column: int = 0) -> QtCore.QModelIndex:
        return self._item.index(row, column)

    def data(self, index: QtCore.QModelIndex, role: int) -> object:
        return self._item.data(index, role)

    def roleNames(self) -> dict[int, QtCore.QByteArray]:  # noqa: N802
        return self._item.roleNames()

    def deleteLater(self) -> None:  # noqa: N802
        self.m.deleteLater()

    def __getattr__(self, name: str) -> Any:  # noqa: ANN401
        if name in SIGNALS:
            return _Signal(self.m, SIGNALS[name])
        if name in PROPERTIES:
            value = self.m.property(name)
            if name in (
                "filters", "nothingFoundHints", "unreadable", "recent",
                "suggestions", "prefixes",
            ):  # fmt: skip
                return list(value or [])
            return value
        if name.startswith("_"):
            raise AttributeError(name)

        def call(*args: object) -> object:
            text = ", ".join(json.dumps(a) for a in args)
            return self._made.run(f"m.{name}({text})")

        return call

    def __setattr__(self, name: str, value: object) -> None:
        if name in WRITABLE:
            self.m.setProperty(name, value)
        else:
            object.__setattr__(self, name, value)
