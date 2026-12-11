# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""Reading what happens over program time: the timed scenarios step the
program's clock (test.step_clock) in small steps and note each new state,
so a pulse (pressed, then released 50 ms later) shows as two states, the
way the old suite's event list showed two events."""

from __future__ import annotations

from collections.abc import Callable
from typing import Any

from .harness import Gremlin

# Small against every time in the profiles (pulses 50 ms, thresholds
# 100 ms and up).
EVERY_MS = 10


def watch(gremlin: Gremlin, ms: int,
          read: Callable[[], Any] | None = None,  # noqa: ANN401
          every: int = EVERY_MS) -> list[Any]:
    """The states read (default: vJoy 1's pressed buttons) now and after
    each step of `every` ms, for `ms` ms of program time; a state the same
    as the one before is left out."""
    if read is None:
        def read() -> list[int]:
            return sorted(gremlin.buttons())
    seen = [read()]
    for _ in range(ms // every):
        gremlin.step(every)
        now = read()
        if now != seen[-1]:
            seen.append(now)
    return seen
