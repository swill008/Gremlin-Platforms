# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""The gap between two rows of the Binding Flow Editor's chart (16 S79, S105,
S109): `qml/flow_cull.js` sizes the band the canvas draws under a row's boxes
(a box's live words, a found frame's edges, a Wait box's loop line and its
caption) as UNDER_ROW, and the layout (`native/crates/core/src/flow_layout.rs`)
leaves ROW = BOX.h + UNDER_ROW between rows. The two numbers live in two
languages; this test holds them together, and checks that the band's parts
fit it in order. Pure file reading; no Qt.

Spec: 16 S79, S105, S109."""

from __future__ import annotations

import re
from pathlib import Path

_ROOT = Path(__file__).resolve().parents[2]
_CULL = _ROOT / "qml" / "flow_cull.js"
_LAYOUT = _ROOT / "native" / "crates" / "core" / "src" / "flow_layout.rs"


def _band() -> dict[str, float]:
    """flow_cull.js's top-level number constants, each worked out from the
    ones above it (they are sums of numbers and earlier names)."""
    found: dict[str, float] = {}
    for name, expr in re.findall(
        r"^var ([A-Z_]+) = ([A-Z_0-9 +\-]+)$", _CULL.read_text("utf-8"), re.M
    ):
        total = 0.0
        sign = 1
        for token in expr.split():
            if token in "+-":
                sign = 1 if token == "+" else -1
                continue
            total += sign * (float(token) if token[0].isdigit() else found[token])
        found[name] = total
    return found


def test_the_layout_leaves_the_band_the_canvas_draws_under_a_row() -> None:
    rust = _LAYOUT.read_text("utf-8")
    under = re.search(r"pub const UNDER_ROW: i32 = (\d+);", rust)
    assert under, "flow_layout.rs no longer names UNDER_ROW"
    assert "pub const ROW: i32 = BOX.h + UNDER_ROW;" in rust
    assert _band()["UNDER_ROW"] == int(under.group(1))


def test_the_bands_parts_fit_in_order() -> None:
    b = _band()
    # The words, a found frame's bottom edge at its widest, the loop's line,
    # its caption, the next row's frame top at its widest: none overlaps.
    assert b["NOTE_BAND"] == b["NOTE_TOP"] + b["NOTE_H"]
    assert b["NOTE_BAND"] + 1 + b["EDGE_MAX"] < b["LOOP_Y"] - 1
    assert b["LOOP_BAND"] == b["LOOP_Y"] + 2 + b["CAPTION_H"]
    assert b["FOUND_TOP"] >= 2, b
    assert b["LOOP_BAND"] + 1 + b["EDGE_MAX"] + b["FOUND_TOP"] <= b["UNDER_ROW"]
