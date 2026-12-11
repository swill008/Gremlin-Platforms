# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""What a Load Profile action asks of the program (05 Load Profile, 06 S16,
S105): whether the open profile has unsaved edits, and the call that stops
the Run, opens a profile and runs it. The UI hands both in at start (use);
the core imports no UI. Main thread only, as the hand-off is."""

from __future__ import annotations

from collections.abc import Callable

from gremlin import error

_has_unsaved: Callable[[], bool] | None = None
_run_profile: Callable[[str], object] | None = None


def use(
    has_unsaved_changes: Callable[[], bool], run_profile: Callable[[str], object]
) -> None:
    """Start: the open profile's unsaved check and the Stop-open-Run call."""
    global _has_unsaved, _run_profile
    _has_unsaved = has_unsaved_changes
    _run_profile = run_profile


def has_unsaved_changes() -> bool:
    if _has_unsaved is None:
        raise error.GremlinError("Load Profile: the program gave no profile check")
    return bool(_has_unsaved())


def run_profile(path: str) -> None:
    if _run_profile is None:
        raise error.GremlinError("Load Profile: the program gave no way to run it")
    _run_profile(path)
