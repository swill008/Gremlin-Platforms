# -*- coding: utf-8; -*-
# SPDX-License-Identifier: GPL-3.0-only

"""Test helper: the Auto Mapping Tool's two Rust lists (AutoMappingToolInputModel
and AutoMappingToolOutputModel, Gremlin.Backend, native/crates/ui source
auto_mapping_tool_modules.rs) made the way DialogAutoMappingTool.qml makes
them, over a fake module owner (`install_auto_mapping_tool(backend)`).

`lists(inputs, outputs)` installs the fake and returns the two lists as item
models (rowCount, index, data, roleNames, modelReset); `.count` and the slot
`reload` go through the `Made` object."""

from __future__ import annotations

import rust_models  # pyright: ignore[reportMissingImports]  (test/)
import shiboken6
from PySide6 import QtCore

ROLES = ("name", "slug", "guid", "vjoyId")

Row = tuple[str, str, str | None, int | None]

# The made lists live as long as the test run (their QML root owns them).
_KEPT: list[object] = []


class FakeOwner:
    """What gremlin.ui.rust_install._AutoMappingToolBackend returns, by hand."""

    def __init__(self, inputs: list[Row], outputs: list[Row]) -> None:
        self.inputs = inputs
        self.outputs = outputs
        self.raises: Exception | None = None
        self.reads = 0

    def input_modules(self) -> list[Row]:
        self.reads += 1
        if self.raises is not None:
            raise self.raises
        return list(self.inputs)

    def output_modules(self) -> list[Row]:
        self.reads += 1
        if self.raises is not None:
            raise self.raises
        return list(self.outputs)


class List:
    """One Rust list made by QML."""

    def __init__(self, type_name: str) -> None:
        self.made = rust_models.Made(type_name)
        self.m: QtCore.QObject = self.made.m
        self.item: QtCore.QAbstractListModel = shiboken6.wrapInstance(
            shiboken6.getCppPointer(self.m)[0], QtCore.QAbstractListModel
        )

    @property
    def count(self) -> int:
        return int(self.m.property("count"))  # type: ignore[call-overload]

    def reload(self) -> None:
        self.made.call("reload()")

    def rows(self) -> list[tuple[object, ...]]:
        """Each row's (name, slug, guid, vjoyId) as the roles give them."""
        base = QtCore.Qt.ItemDataRole.UserRole + 1
        return [
            tuple(
                self.item.data(self.item.index(r, 0), base + i)
                for i in range(len(ROLES))
            )
            for r in range(self.item.rowCount())
        ]

    def delete(self) -> None:
        self.m.deleteLater()


def lists(
    inputs: list[Row], outputs: list[Row], owner: FakeOwner | None = None
) -> tuple[List, List, FakeOwner]:
    from gremlin.ui import rust_install

    owner = owner or FakeOwner(inputs, outputs)
    rust_install.install_auto_mapping_tool(owner)
    made = List("AutoMappingToolInputModel"), List("AutoMappingToolOutputModel")
    _KEPT.extend(made)
    return made[0], made[1], owner
