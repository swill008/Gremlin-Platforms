# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""Host test script: top-level code that waits about two seconds, then registers a callback."""

import gremlin.clock as clock
from gremlin.user_script import periodic

for _ in range(40):
    clock.sleep(0.05)


@periodic(1.0)
def late() -> None:
    """Registered only if the load waited for it."""
