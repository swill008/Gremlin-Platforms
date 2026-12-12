# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

from __future__ import annotations

from unittest import mock

import rust_models  # pyright: ignore[reportMissingImports]  (test/)

from gremlin import config


def test_auto_loading_new_entry_and_remove_are_saved() -> None:
    cfg = config.Configuration()
    key = ("profile", "automation", "entries-auto-loading")
    cfg.set(*key, [])
    model = rust_models.auto_loading_model()
    with mock.patch.object(cfg, "save") as save:
        rust_models.run(model, "m.newEntry()")
        assert save.call_count == 1
        rust_models.run(model, "m.removeEntry(0)")
        assert save.call_count == 2
    assert cfg.value(*key) == []


def test_action_order_move_is_saved() -> None:
    cfg = config.Configuration()
    key = ("action", "general", "action-priorities")
    old = [list(entry) for entry in cfg.value(*key)]
    cfg.set(*key, [["first", True], ["second", True]])
    model = rust_models.ordering_model()
    try:
        with mock.patch.object(cfg, "save") as save:
            # Drop targets are "just before this row"; 2 is the end slot.
            rust_models.run(model, "m.move(0, 2)")
            assert save.call_count == 1
        assert [name for name, _ in cfg.value(*key)] == ["second", "first"]
    finally:
        cfg.set(*key, old)


def test_action_order_drops_land_where_shown() -> None:
    cfg = config.Configuration()
    key = ("action", "general", "action-priorities")
    old = [list(entry) for entry in cfg.value(*key)]
    model = rust_models.ordering_model()

    def order(src: int, dst: int) -> list[str]:
        cfg.set(*key, [[n, True] for n in "abcd"])
        rust_models.run(model, f"m.move({src}, {dst})")
        return [name for name, _ in cfg.value(*key)]

    try:
        with mock.patch.object(cfg, "save"):
            assert order(0, 2) == list("bacd")  # Down: before c.
            assert order(3, 1) == list("adbc")  # Up: before b.
            assert order(1, 1) == list("abcd")  # Onto itself.
            assert order(1, 2) == list("abcd")  # Just below itself.
            assert order(0, 4) == list("bcda")  # The end slot.
    finally:
        cfg.set(*key, old)
