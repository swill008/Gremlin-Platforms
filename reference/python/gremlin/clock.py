# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""The time the program's timed loops run on.

The relative axis loops read the time and sleep between steps. They do it
through here, so a test can run them on a clock it steps itself (replace
now and sleep) instead of patching the time module. Code that measures how
long something took (timeouts, retry gaps, the watchdog) reads monotonic(),
which a test replaces the same way. A wait that something must be able to
end early (a macro's Pause, its repeat delay) goes through wait().
"""

from __future__ import annotations

import threading
import time


def now() -> float:
    """Seconds since the epoch, like time.time()."""
    return time.time()


def monotonic() -> float:
    """Seconds that only go forward, like time.monotonic(): for elapsed time."""
    return time.monotonic()


def sleep(seconds: float) -> None:
    """Waits seconds, like time.sleep()."""
    time.sleep(seconds)


def wait(event: threading.Event, seconds: float) -> bool:
    """Waits seconds, or less when event is set; True if it was set, like
    event.wait()."""
    return event.wait(max(0.0, seconds))
