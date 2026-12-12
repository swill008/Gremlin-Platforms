# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""ConfigSectionModel works out main_layout() once per instance, not on
every rowCount/data/matchingSections call, and still answers exactly what
a fresh main_layout() gives. A new instance works it out again, so settings
registered since show the next time Options opens."""

from __future__ import annotations

import json
import sys

import pytest
import rust_models  # pyright: ignore[reportMissingImports]  (test/)
from PySide6 import QtCore

sys.path.append(".")

from gremlin import settings_layout
from gremlin.ui import option  # noqa: E402

_WORDS = ["folder", "tempo", "e", "zzqxj-nothing", "  Other  ", "", "a b"]


@pytest.fixture
def counted(monkeypatch: pytest.MonkeyPatch) -> list[int]:
    calls = [0]
    real = settings_layout.main_layout

    def counting() -> list:
        calls[0] += 1
        return real()

    monkeypatch.setattr(option, "main_layout", counting)
    return calls


def _drive(model: QtCore.QAbstractListModel) -> list[tuple[str, list]]:
    """What QML asks of the model: rows, every role per row, searches."""
    shown = []
    for _ in range(3):
        rows = model.rowCount()
    for row in range(rows):
        index = model.index(row, 0)
        values = {
            bytes(role_name.data()).decode(): model.data(index, role)
            for role, role_name in model.roleNames().items()
        }
        name = values["name"]
        groups = values["groupModel"]
        shown.append((name, [
            groups.data(groups.index(g, 0), QtCore.Qt.ItemDataRole.UserRole + 1)
            for g in range(groups.rowCount())
        ]))
    for word in _WORDS:
        rust_models.run(model, f"m.matchingSections({json.dumps(word)})")
    return shown


def test_layout_worked_out_once_per_instance(counted: list[int]) -> None:
    model = rust_models.section_model()
    _drive(model)
    assert counted[0] <= 1, f"main_layout() ran {counted[0]} times for one model"

    second = rust_models.section_model()
    _drive(second)
    _drive(model)
    assert counted[0] == 2, f"a new model should work it out again: {counted[0]}"


def test_answers_equal_a_fresh_layout() -> None:
    fresh = settings_layout.main_layout()
    model = rust_models.section_model()
    shown = _drive(model)
    assert shown == [(title, [g for g, _keys in groups]) for title, groups in fresh]
    for title, groups in fresh:
        for g, keys in groups:
            assert all(len(k) == 3 for k in keys), (title, g)
    for word in _WORDS:
        needle = word.strip().lower()
        expected = [] if not needle else [
            row for row, (_t, groups) in enumerate(settings_layout.main_layout())
            if rust_models.run(
                rust_models.group_model("", groups), f"m.matches({json.dumps(needle)})"
            )
        ]
        assert rust_models.run(
            model, f"m.matchingSections({json.dumps(word)})"
        ) == expected, word
