# -*- coding: utf-8; -*-
# SPDX-License-Identifier: GPL-3.0-only

"""The binding pages' Rust base model (ControlLayoutModel, H24 part A) made
over a small in-memory layout through the Python profile backend
(rust_install._LayoutProfileBackend): the role names, a slot's row brackets
and signals reaching Python, Undo, and the pane's Python InputItemModel made
before paneModelChanged and gone at endPane."""

from __future__ import annotations

import json
import uuid

import rust_models  # pyright: ignore[reportMissingImports]  (test/)
import shiboken6
from PySide6 import QtCore

from gremlin import rust_ui
from gremlin.profile import Profile
from gremlin.ui import rust_install

_ITEMS = [
    {"kind": "button", "id": 1, "system_name": "Button 1"},
    {"kind": "button", "id": 2, "system_name": "Button 2", "group": "Grip"},
    {"kind": "axis", "id": 1, "system_name": "X Axis"},
]


def _model(
    profile: Profile,
) -> tuple[QtCore.QAbstractListModel, rust_install._LayoutProfileBackend]:
    backend = rust_install._LayoutProfileBackend(lambda: profile)
    address = rust_ui.load().new_control_layout_test_model(
        backend, str(uuid.uuid4()), ["Grip"], json.dumps(_ITEMS)
    )
    model = shiboken6.wrapInstance(address, QtCore.QAbstractListModel)
    return model, backend


def test_the_base_model_runs_over_the_python_profile_backend(qapp: object) -> None:
    model, backend = _model(Profile())
    roles = rust_models.role_ids(model)
    ordered = sorted(roles, key=roles.__getitem__)
    assert ordered[:3] == ["rowKind", "key", "title"]
    assert ordered[-1] == "groupOtherModes"
    assert len(roles) == 32
    assert roles["rowKind"] == 256 + 1
    count = model.rowCount()
    assert count > 0
    assert model.data(model.index(0, 0), roles["key"]) == "group:"

    inserted: list[tuple[int, int, int]] = []
    model.rowsInserted.connect(
        lambda _parent, first, last: inserted.append((first, last, model.rowCount()))
    )
    revisions: list[bool] = []
    model.revisionChanged.connect(lambda: revisions.append(True))  # type: ignore[attr-defined]
    rust_models.run(model, "m.addGroup('Hat')")
    # rowCount already reads the new row when rowsInserted arrives.
    assert inserted and inserted[0][2] == count + 1
    assert revisions
    assert model.property("canUndo") is True
    assert model.property("lastChange")

    removed: list[int] = []
    model.rowsRemoved.connect(lambda *_: removed.append(model.rowCount()))
    rust_models.run(model, "m.undo()")
    assert removed == [count]
    assert model.property("canUndo") is False
    state = json.loads(rust_models.run(model, "m.layoutState()"))
    assert state["mode"] == "Default"
    assert len(state["rows"]) == count
    model.deleteLater()


def test_the_pane_model_is_pythons_and_follows_the_pane(qapp: object) -> None:
    model, backend = _model(Profile())
    seen: list[object] = []
    model.paneModelChanged.connect(  # type: ignore[attr-defined]
        lambda: seen.append(model.property("paneModel"))
    )
    rust_models.run(model, "m.beginNewAction('parent:button:1')")
    assert seen and seen[-1] is not None
    pane = seen[-1]
    assert type(pane).__name__ == "InputItemModel"
    assert backend.pane_shadow is not None
    assert rust_models.run(model, "m.paneDirty()") is False
    rust_models.run(model, "m.endPane()")
    assert seen[-1] is None
    assert model.property("paneModel") is None
    model.deleteLater()
