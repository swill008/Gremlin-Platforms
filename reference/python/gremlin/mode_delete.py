# -*- coding: utf-8; -*-
# SPDX-License-Identifier: GPL-3.0-only
"""Deletes a mode of the open profile everywhere: the profile, the running
mode stack, the main window and the pages. The main window follow is a hook
the UI registers (ui/profile.py); with none registered nothing follows."""

from __future__ import annotations

from collections.abc import Callable

from gremlin import shared_state
from gremlin.signal import signal

_follow_hook: Callable[[str, str], None] | None = None


def set_follow_hook(hook: Callable[[str, str], None] | None) -> None:
    """Registers (or with None, clears) the main window follow, called as
    hook(deleted_mode, mode_to_show)."""
    global _follow_hook
    _follow_hook = hook


def _follow(old_name: str, new_name: str) -> None:
    if _follow_hook is not None:
        _follow_hook(old_name, new_name)


def delete_mode(name: str) -> dict | None:
    """Deletes a mode of the open profile everywhere: the profile, the
    running mode stack, the main window (moves to the first mode) and the
    pages (modeDeleted). Every delete goes through here (Undo Import
    skipped all but the profile). Returns what undo_delete_mode needs."""
    from gremlin.mode_manager import ModeManager

    profile = shared_state.current_profile
    if profile is None:
        return None
    modes = profile.modes
    memo = modes.delete_mode(name)
    ModeManager().drop_mode(name)
    _follow(name, modes.first_mode)
    signal.modeDeleted.emit(name)
    signal.modesChanged.emit()
    return memo
