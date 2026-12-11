# -*- coding: utf-8; -*-
# SPDX-License-Identifier: GPL-3.0-only
"""gremlin.mode_delete: the delete works with no follow hook, and calls the
registered hook (the main window follow) with the deleted and first mode."""

from __future__ import annotations

from collections.abc import Iterator

import pytest

from gremlin import mode_delete, shared_state
from gremlin.profile import Profile


@pytest.fixture
def profile() -> Iterator[Profile]:
    p = Profile()
    p.modes.add_mode("Combat")
    old = shared_state.current_profile
    old_hook = mode_delete._follow_hook
    shared_state.current_profile = p
    yield p
    shared_state.current_profile = old
    mode_delete._follow_hook = old_hook


def test_delete_works_with_no_hook(profile: Profile) -> None:
    mode_delete.set_follow_hook(None)
    assert mode_delete.delete_mode("Combat") is not None
    assert not profile.modes.mode_exists("Combat")


def test_delete_calls_the_hook(profile: Profile) -> None:
    seen: list[tuple[str, str]] = []
    mode_delete.set_follow_hook(lambda old, new: seen.append((old, new)))
    mode_delete.delete_mode("Combat")
    assert seen == [("Combat", profile.modes.first_mode)]


def test_ui_profile_registers_its_follow() -> None:
    from gremlin.ui import profile as ui_profile

    assert mode_delete._follow_hook is ui_profile._follow_editor
