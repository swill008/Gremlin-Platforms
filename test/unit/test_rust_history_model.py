# -*- coding: utf-8; -*-
# SPDX-License-Identifier: GPL-3.0-only

"""The Rust HistoryModel's own seams (H12): the role names QML reads, the
filter text as Python wrote it, and the writer's "an entry was written" notice
reaching the model through gremlin_ui.history_written (refresh after the
writes settle; the rows stay, newCount counts)."""

from __future__ import annotations

import time
from collections.abc import Iterator
from pathlib import Path

import pytest
import rust_history  # pyright: ignore[reportMissingImports]  (test/)
import rust_models  # pyright: ignore[reportMissingImports]  (test/)

from gremlin import history, shared_state
from gremlin.profile import Profile


def _settle_writer() -> None:
    deadline = time.monotonic() + 5
    while history._writer is not None and time.monotonic() < deadline:
        time.sleep(0.02)


@pytest.fixture
def store(monkeypatch: pytest.MonkeyPatch, tmp_path: Path) -> Iterator[Path]:
    folder = tmp_path / "history"
    monkeypatch.setattr(history, "folder", lambda: folder)
    monkeypatch.setattr(history, "_pruned", True)
    monkeypatch.setattr(shared_state, "current_profile", Profile())
    yield folder
    _settle_writer()


def test_role_names_are_the_old_ones_in_order(store: Path, qapp: object) -> None:
    model = rust_history.HistoryModel()
    names = {int(k) - 256 - 1: bytes(v).decode() for k, v in model.roleNames().items()}
    assert [names[i] for i in range(len(names))] == list(rust_history._ROLES)
    model.deleteLater()


def test_filter_text_is_what_python_dumps(store: Path, qapp: object) -> None:
    model = rust_history.HistoryModel()
    assert model.filterText == "{}"
    told: list[bool] = []
    model.filterChanged.connect(lambda: told.append(True))
    model.setFilter('{"area":"modules"}')
    assert model.filterText == '{"area": "modules"}'
    assert told
    model.setFilter("not json")
    assert model.filterText == "{}"
    model.setFilter("[1, 2]")
    assert model.filterText == "{}"
    model.deleteLater()


def test_a_written_entry_is_noticed_once_the_writes_settle(
    store: Path, qapp: object
) -> None:
    model = rust_history.HistoryModel()
    model.reload()
    assert model.rowCount() == 0
    history.record("settings", "Changed a setting", {"keys": ["a/b/c"]}, {}, {})
    _settle_writer()
    # The writer's notice reaches the live model; 300 ms later it has read again.
    rust_models.settle(900)
    assert model.newCount == 1
    assert model.rowCount() == 0
    model.showNew()
    assert model.rowCount() == 1
    assert model.newCount == 0
    model.deleteLater()
