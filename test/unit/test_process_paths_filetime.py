# -*- coding: utf-8; -*-
# SPDX-License-Identifier: GPL-3.0-only
"""A process start time the local clock can't show is unknown (J1-G gap)."""

from __future__ import annotations

import pytest

from gremlin import process_paths


@pytest.mark.parametrize(
    "ticks",
    [
        1,  # 1601: before 1970
        9,
        10,
        2650467743990000000,  # year 9999
        3000000000000000000,  # past datetime's range
    ],
)
def test_filetime_out_of_range_is_unknown(ticks: int) -> None:
    assert process_paths._filetime(ticks) is None


def test_filetime_in_range_is_a_local_time() -> None:
    got = process_paths._filetime(133500000000000000)
    assert got is not None
    assert got.year == 2024
    assert process_paths._filetime(0) is None
