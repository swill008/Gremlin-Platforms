# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""Merge Axis: stick axes 1 and 2 merged, through a Response Curve that
maps x to -x/2, to vJoy axis 1, for each operation
(from test/action_interaction/test_merge_axis.py; the operation is set in
the profile copy instead of on the loaded profile object)."""

from __future__ import annotations

import pytest

from .harness import Gremlin

# F6: the converter split the shared Merge Axis into one copy per input
# (axis 1 and axis 2 each reach their own copy with its own curve), so the
# operation is set on both copies.
_MERGES = (
    "3c3ab772-a723-4ccb-a4ca-cf09061aa4d1",
    "4a82027b-96cd-855b-b9c8-9f20e6d053b3",
)

# operation: [(axis 1, axis 2, vJoy axis 1), ...] in order.
_CASES = {
    "average": [
        (0.0, 0.0, 0.0),
        (1.0, -1.0, 0.0),
        (-1.0, -1.0, 0.5),
        (1.0, 1.0, -0.5),
        (1.0, 0.0, -0.25),
    ],
    "maximum": [
        (0.0, 0.0, 0.0),
        (1.0, -1.0, -0.5),
        (-1.0, -1.0, 0.5),
        (1.0, 1.0, -0.5),
        (1.0, 0.0, -0.5),
    ],
    "minimum": [
        (0.0, 0.0, 0.0),
        (1.0, -1.0, 0.5),
        (-1.0, -1.0, 0.5),
        (1.0, 1.0, -0.5),
        (1.0, 0.0, 0.0),
    ],
    "sum": [
        (0.0, 0.0, 0.0),
        (1.0, -1.0, 0.0),
        (-1.0, -1.0, 0.5),
        (1.0, 1.0, -0.5),
        (1.0, 0.0, -0.5),
        (-0.25, 0.75, -0.25),
    ],
    "bidirectional": [
        (0.0, 0.0, 0.0),
        (1.0, -1.0, 0.5),
        (-1.0, 1.0, -0.5),
        (1.0, 1.0, 0.0),
        (-1.0, -1.0, 0.0),
        (1.0, 0.0, 0.25),
        (-0.25, 0.75, -0.25),
    ],
    # 05 S114 (R7): the axis furthest from centre wins; ties go to axis 2.
    "maximum-deflection": [
        (0.0, 0.0, 0.0),
        (1.0, -1.0, 0.5),
        (-0.5, 0.5, -0.25),
        (-0.25, 0.75, -0.375),
        (-0.75, 0.25, 0.375),
        (1.0, 0.0, -0.5),
    ],
}


@pytest.mark.parametrize("operation", list(_CASES))
def test_merge(gremlin: Gremlin, operation: str) -> None:
    gremlin.load(
        "merge_axis.xml", {merge: {"operation": operation} for merge in _MERGES}
    )

    for first, second, expected in _CASES[operation]:
        gremlin.axis_in(1, first)
        gremlin.axis_in(2, second)
        assert gremlin.axis(1) == pytest.approx(expected, abs=0.001), (
            operation,
            first,
            second,
        )
