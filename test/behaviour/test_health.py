# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""Health count in the control API's `state` (01 S197, 13 S3): the open
profile's bindings whose output isn't found, the same on both programs.

avjoy_map_to_vjoy.xml: stick button 1 -> vJoy 1 button 5 (action
...a71019). vJoy 1 is the only vJoy there (an output module claiming up to
128 buttons; the fake driver has 64), so a binding to vJoy 9 or to button 99
can't be sent."""

from __future__ import annotations

import time

from .harness import Gremlin

BUTTON_1_TO_VJOY = "00000000-0000-0000-0000-000000a71019"


def _health(gremlin: Gremlin, want: int, wait_s: float = 10.0) -> int:
    """The Health count once it is `want` (Python rebuilds its search index
    on its own thread after a load), else the last count."""
    deadline = time.monotonic() + wait_s
    while True:
        count = gremlin.state()["health"]
        if count == want or time.monotonic() >= deadline:
            return count
        time.sleep(0.2)


def test_a_profile_whose_outputs_are_all_there_has_no_problems(
    gremlin: Gremlin,
) -> None:
    gremlin.load("avjoy_map_to_vjoy.xml")
    assert _health(gremlin, 0) == 0


def test_a_binding_to_a_vjoy_that_is_not_there_is_counted(gremlin: Gremlin) -> None:
    gremlin.load("avjoy_map_to_vjoy.xml", {BUTTON_1_TO_VJOY: {"vjoy-device-id": "9"}})
    assert _health(gremlin, 1) == 1


def test_a_binding_to_a_button_the_vjoy_lacks_is_counted(gremlin: Gremlin) -> None:
    gremlin.load("avjoy_map_to_vjoy.xml", {BUTTON_1_TO_VJOY: {"vjoy-input-id": "99"}})
    assert _health(gremlin, 1) == 1


def test_opening_a_good_profile_clears_the_count(gremlin: Gremlin) -> None:
    gremlin.load("avjoy_map_to_vjoy.xml", {BUTTON_1_TO_VJOY: {"vjoy-device-id": "9"}})
    assert _health(gremlin, 1) == 1
    gremlin.load("avjoy_map_to_vjoy.xml")
    assert _health(gremlin, 0) == 0
