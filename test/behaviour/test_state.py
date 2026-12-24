# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""The control API's `state` answer: its keys and Screen Saver Mode's status
keys, the same on both programs (control_api._state, 12 S2: off by default)."""

from __future__ import annotations

from .harness import Gremlin

STATE_KEYS = [
    "version", "api_version", "profile", "profile_name", "unsaved", "run",
    "paused", "mode", "tracing", "health", "screen_saver_mode", "previous_exit",
]  # fmt: skip

SCREEN_SAVER_KEYS = [
    "enabled", "listening", "idle_s", "windows_idle_s", "saver_wait_s",
    "saver_windows_wait_s", "saver_from_windows", "saver_fired",
    "saver_remaining_s", "saver_problem", "off_wait_s", "off_windows_wait_s",
    "off_from_windows", "off_fired", "off_remaining_s", "off_problem",
    "keeping_off", "wakes", "wake_count", "waiting_for_devices", "last_away",
    "hold", "hold_program", "hold_device", "problem", "last_reset_by",
    "last_reset_kind", "last_reset_age_s", "program_input_per_min",
]  # fmt: skip


def test_state_keys(gremlin: Gremlin) -> None:
    state = gremlin.state()
    assert list(state) == STATE_KEYS
    assert state["tracing"] is False
    assert state["health"] == 0


def test_screen_saver_mode_is_off_and_has_its_keys(gremlin: Gremlin) -> None:
    status = gremlin.state()["screen_saver_mode"]
    assert list(status) == SCREEN_SAVER_KEYS
    assert status["enabled"] is False
    assert status["listening"] is False
    assert status["last_away"] is None
