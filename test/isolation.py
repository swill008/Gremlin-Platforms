# -*- coding: utf-8; -*-
# SPDX-License-Identifier: GPL-3.0-only

"""Program state that one test must not hand to the next (test isolation).

conftest.py runs these after every test."""

from __future__ import annotations

import sys


def forget_controller_tracker() -> None:
    """Switch off and forget Screen Saver Mode's game controller tracker
    (gremlin.controller_activity, S7b).

    A test that applies Screen Saver Mode settings attaches the real
    tracker to the joystick events; left attached, it read a later test's
    stand-in devices and failed them all (CI run 48759917639, seed 43112:
    55 Sensitivity window tests, "no attribute 'is_virtual'")."""
    module = sys.modules.get("gremlin.controller_activity")
    if module is None:
        return
    tracker = getattr(module, "_TRACKER", None)
    if tracker is None:
        return
    try:
        tracker.detach()
    finally:
        module._TRACKER = None
