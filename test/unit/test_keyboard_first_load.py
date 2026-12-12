# -*- coding: utf-8; -*-
# SPDX-License-Identifier: GPL-3.0-only

"""The Keyboard page (the Rust KeyboardLayoutModel) shows the module file's
groups and key order the first time it opens, and a first edit keeps them in
the file (05 S131).

The Python page never loaded the store at start-up (only a Discard or a
replaced file did), so it opened empty and the next edit wrote that partial
store over the file. The Rust model loads at construction.

Spec: 05 S131.
"""

from __future__ import annotations

import json
from collections.abc import Iterator
from pathlib import Path

import pytest
from rust_keyboard_layout import (
    RustKeyboardPage,  # pyright: ignore[reportMissingImports]  (test/)
)

import dill
from gremlin import shared_state
from gremlin.modules import store
from gremlin.profile import Profile
from gremlin.ui.keyboard_layout import key_row
from test.unit._device_folders import put_module

LAYOUT = {"groups": ["Fn"], "order": ["key:30"], "group_of": {"key:30": "Fn"}}


@pytest.fixture
def opened(
    qapp: object, tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> Iterator[Path]:
    folder = tmp_path / "modules"
    folder.mkdir()
    monkeypatch.setattr(store, "folder", lambda: folder)
    path = put_module(
        folder,
        "Keyboard",
        {"name": "Keyboard", "layout": LAYOUT},
        guid=str(dill.UUID_Keyboard),
    )
    old = shared_state.current_profile
    shared_state.current_profile = Profile()
    # A start-up store: nothing loaded, nothing held.
    store.discard_pending("")
    try:
        yield path
    finally:
        store.discard_pending("")
        shared_state.current_profile = old


def test_first_open_shows_the_saved_groups(opened: Path) -> None:
    model = RustKeyboardPage()
    try:
        assert [g["name"] for g in model.groups] == ["", "Fn"]
    finally:
        model.endPane()
        model.deleteLater()


def test_first_edit_keeps_the_saved_groups_in_the_file(opened: Path) -> None:
    model = RustKeyboardPage()
    try:
        model.setUserName(key_row((30, False)), "Fire")
        store.save_pending()
        layout = json.loads(opened.read_text(encoding="utf-8"))["layout"]
        assert layout["groups"] == ["Fn"]
        assert layout["order"] == ["key:30"]
        assert layout["group_of"] == {"key:30": "Fn"}
    finally:
        model.endPane()
        model.deleteLater()
