# -*- coding: utf-8; -*-
# SPDX-License-Identifier: GPL-3.0-only
"""An OSC input whose "id" is an infinite number is an input that can't be read: it is
skipped, named and kept, like every other unreadable entry (found by the Rust port's
rows golden, OSC-ROWS; the load used to stop with an OverflowError).

Spec: 09 AD1 (OSC keeps unreadable rows at Save, in their places).
"""

from __future__ import annotations

from gremlin.osc_rows import OscRows


def test_an_infinite_id_skips_that_input_and_the_rest_load() -> None:
    rows = OscRows()
    entries = [
        {"label": "/a", "id": float("inf")},
        {"label": "/b"},
        {"label": "/c", "id": float("-inf")},
    ]
    rows.load_dict({"inputs": entries})
    assert [r.label for r in rows.rows()] == ["/b"]
    assert [place for place, _ in rows.unreadable] == [0, 2]
    assert len(rows.load_warnings) == 2
    assert "cannot convert float infinity to integer" in rows.load_warnings[0]
    assert not rows.dirty
