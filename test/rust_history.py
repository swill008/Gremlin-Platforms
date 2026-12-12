# -*- coding: utf-8; -*-
# SPDX-License-Identifier: GPL-3.0-only

"""Test helper: the History window's Rust model (HistoryModel, Gremlin.Backend,
native/crates/ui source history_model.rs) made the way DialogHistory.qml
makes it, over the real Python History owner (gremlin.ui.rust_install.
_HistoryBackend over gremlin.history and gremlin.history_restore). Nothing
else real is touched: the tests point History at a temporary folder.

`HistoryModel()` reads like the old Python model: `rowCount`, `index`, `data`,
`roleNames`, the properties `newCount`, `filterText`, `diffRows`, `diffBlocks`,
`diffChanged`/`filterChanged`/`newCountChanged` connect like signals, and the
slots (`reload`, `refresh`, `showNew`, `toggleGroup`, `setFilter`, `setSearch`,
`detail`, `restore`, `restoreOutside`, `summary`, `clearAll`) go through QML
expressions (see rust_models.py). `_rows` and `_shown` give the entries'
`id` and `title` (`_shown` is every entry the list holds, folded ones too)."""

from __future__ import annotations

import json
from typing import Any

import rust_models  # pyright: ignore[reportMissingImports]  (test/)
import shiboken6
from PySide6 import QtCore

# The roles, in the order of their ids (UserRole + 1 + index).
_ROLES = (
    "entryId",
    "when",
    "areaName",
    "title",
    "danger",
    "day",
    "time",
    "groupKey",
    "groupSize",
    "groupFirst",
    "groupOpen",
    "tag",
    "effect",
)

PROPERTIES = frozenset({"newCount", "filterText", "diffRows", "diffBlocks"})
SIGNALS = frozenset({"diffChanged", "filterChanged", "newCountChanged"})


def wrap(model: QtCore.QObject) -> QtCore.QAbstractListModel:
    """A Rust HistoryModel that QML made (a window's `_model`) as an item model:
    rowCount, index, data and roleNames."""
    return shiboken6.wrapInstance(  # type: ignore[no-any-return]
        shiboken6.getCppPointer(model)[0], QtCore.QAbstractListModel
    )


class _Signal:
    def __init__(self, model: QtCore.QObject, signature: str) -> None:
        self._model = model
        self._signature = signature

    def connect(self, slot: Any) -> None:  # noqa: ANN401
        QtCore.QObject.connect(self._model, QtCore.SIGNAL(self._signature), slot)


class HistoryModel:
    """A Rust HistoryModel made by QML, with the old model's calling style."""

    def __init__(self, backend: object | None = None) -> None:
        from gremlin.ui import rust_install

        rust_install.install_history(backend)
        made = rust_models.Made("HistoryModel")
        self._made = made
        self.m: QtCore.QObject = made.m
        self._item: QtCore.QAbstractListModel = shiboken6.wrapInstance(
            shiboken6.getCppPointer(made.m)[0], QtCore.QAbstractListModel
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

    def _column(self, name: str) -> list[object]:
        role = QtCore.Qt.ItemDataRole.UserRole + 1 + _ROLES.index(name)
        return [
            self._item.data(self._item.index(r, 0), role)
            for r in range(self._item.rowCount())
        ]

    @property
    def _rows(self) -> list[dict]:
        return [
            {"id": i, "title": t}
            for i, t in zip(self._column("entryId"), self._column("title"), strict=True)
        ]

    @property
    def _shown(self) -> list[dict]:
        """Every entry the list holds: the folded runs are opened for a look
        and closed again."""
        opened = [
            str(k)
            for k, size, first, was in zip(
                self._column("groupKey"),
                self._column("groupSize"),
                self._column("groupFirst"),
                self._column("groupOpen"),
                strict=True,
            )
            if first and int(size) > 1 and not was  # pyright: ignore[reportArgumentType]
        ]
        for key in opened:
            self.toggleGroup(key)
        found = self._rows
        for key in opened:
            self.toggleGroup(key)
        return found

    def __getattr__(self, name: str) -> Any:  # noqa: ANN401
        if name in SIGNALS:
            return _Signal(self.m, f"{name}()")
        if name in PROPERTIES:
            value = self.m.property(name)
            if name in ("diffRows", "diffBlocks"):
                return list(value or [])
            return value
        if name.startswith("_"):
            raise AttributeError(name)

        def call(*args: object) -> object:
            text = ", ".join(json.dumps(a) for a in args)
            return self._made.run(f"m.{name}({text})")

        return call
