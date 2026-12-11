# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""Split Axis: stick axis 1 split at 0.5 into vJoy axes 1 and 2
(from test/action_interaction/test_split_axis.py)."""

from __future__ import annotations

import pytest

from .harness import Gremlin


def test_split(gremlin: Gremlin) -> None:
    gremlin.load("split_axis.xml")

    gremlin.axis_in(1, 0.0)
    assert gremlin.axis(1) == pytest.approx(0.3333, abs=0.01)
    assert gremlin.axis(2) == pytest.approx(0.0, abs=0.001)

    gremlin.axis_in(1, 0.499)
    assert gremlin.axis(1) == pytest.approx(1.0, abs=0.01)
    assert gremlin.axis(2) == pytest.approx(0.0, abs=0.001)

    gremlin.axis_in(1, 0.5)
    assert gremlin.axis(1) == pytest.approx(1.0, abs=0.01)
    assert gremlin.axis(2) == pytest.approx(1.0, abs=0.01)

    gremlin.axis_in(1, 0.75)
    assert gremlin.axis(1) == pytest.approx(1.0, abs=0.01)
    assert gremlin.axis(2) == pytest.approx(0.0, abs=0.01)

    gremlin.axis_in(1, 1.0)
    assert gremlin.axis(1) == pytest.approx(1.0, abs=0.01)
    assert gremlin.axis(2) == pytest.approx(-1.0, abs=0.01)
