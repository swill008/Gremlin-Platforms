# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""A new recording starts without a pause: the first step of a second recording
is not timed from the last step of the first one (found by the Rust port's
Macro editor golden, 05 section 10)."""

from __future__ import annotations

from types import SimpleNamespace

import pytest

import gremlin.ui.util as ui_util
from gremlin.macro import PauseAction
from gremlin.types import InputType


class _Signal:
    def connect(self, callback: object) -> None:
        pass

    def disconnect(self, callback: object) -> None:
        pass


def test_second_recording_has_no_pause_before_its_first_step(
    monkeypatch: pytest.MonkeyPatch,
) -> None:
    listener = SimpleNamespace(
        keyboard_event=_Signal(), mouse_event=_Signal(), joystick_event=_Signal()
    )
    monkeypatch.setattr(
        ui_util, "event_handler", SimpleNamespace(EventListener=lambda: listener)
    )
    monkeypatch.setattr(ui_util.shared_state, "hold_input_highlighting", lambda h: None)
    monkeypatch.setattr(
        ui_util.shared_state, "release_input_highlighting", lambda h: None
    )
    now = [1_000_000_000]
    monkeypatch.setattr(ui_util, "time", SimpleNamespace(monotonic_ns=lambda: now[0]))
    steps: list[object] = []
    recorder = ui_util.MacroRecorder(steps.append)
    marker = object()

    recorder.start([InputType.Keyboard], True)
    recorder._append_recorded(marker)  # type: ignore[arg-type]
    recorder.stop()
    assert steps == [marker]

    now[0] += 60_000_000_000
    steps.clear()
    recorder.start([InputType.Keyboard], True)
    recorder._append_recorded(marker)  # type: ignore[arg-type]
    recorder.stop()
    assert not any(isinstance(s, PauseAction) for s in steps)
    assert steps == [marker]
