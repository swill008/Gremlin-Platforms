# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""The gap between two rows of the Binding Flow Editor's chart (16 S79, S105,
S109): `qml/flow_cull.js` sizes the band the canvas draws under a row's boxes
(a box's or a gate's live words, a found frame's edges, a Wait box's loop
line and its caption) as UNDER_ROW, and the layout
(`native/crates/core/src/flow_layout.rs`) leaves ROW = BOX.h + UNDER_ROW
between rows. The two numbers live in two languages; this test holds them
together, and checks that the band's parts fit it in order. Pure file
reading; no Qt.

Spec: 16 S79, S105, S109."""

from __future__ import annotations

import ast
import re
from pathlib import Path

_ROOT = Path(__file__).resolve().parents[2]
_CULL = _ROOT / "qml" / "flow_cull.js"
_LAYOUT = _ROOT / "native" / "crates" / "core" / "src" / "flow_layout.rs"


def _band() -> dict[str, float]:
    """flow_cull.js's top-level number constants, each worked out from the
    ones above it (sums, differences, products and quotients of numbers and
    earlier names)."""
    found: dict[str, float] = {}

    def value(node: ast.expr) -> float:
        if isinstance(node, ast.Constant) and isinstance(node.value, (int, float)):
            return float(node.value)
        if isinstance(node, ast.Name):
            return found[node.id]
        if isinstance(node, ast.BinOp):
            a, b = value(node.left), value(node.right)
            ops = {ast.Add: a + b, ast.Sub: a - b, ast.Mult: a * b}
            if isinstance(node.op, ast.Div):
                return a / b
            return ops[type(node.op)]
        raise ValueError(f"not a band constant: {ast.dump(node)}")

    for name, expr in re.findall(
        r"^var ([A-Z_]+) = ([A-Z_0-9 +\-*/]+)$", _CULL.read_text("utf-8"), re.M
    ):
        found[name] = value(ast.parse(expr, mode="eval").body)
    return found


def test_the_layout_leaves_the_band_the_canvas_draws_under_a_row() -> None:
    rust = _LAYOUT.read_text("utf-8")
    under = re.search(r"pub const UNDER_ROW: i32 = (\d+);", rust)
    assert under, "flow_layout.rs no longer names UNDER_ROW"
    assert "pub const ROW: i32 = BOX.h + UNDER_ROW;" in rust
    assert _band()["UNDER_ROW"] == int(under.group(1))


def test_the_bands_parts_fit_in_order() -> None:
    b = _band()
    # From the top: the words; a found frame's bottom edge at its widest in its
    # room; the loop's line, at its widest; its caption; then the room for the
    # next row's frame top at its widest. None overlaps.
    assert b["NOTE_BAND"] == b["NOTE_TOP"] + b["NOTE_H"]
    assert b["EDGE_ROOM"] > b["EDGE_MAX"], b
    assert b["NOTE_BAND"] + b["EDGE_ROOM"] <= b["LOOP_Y"] - b["LINE_W"] / 2, b
    assert b["CAPTION_DY"] >= b["LINE_W"] / 2, b
    assert b["LOOP_BAND"] == b["LOOP_Y"] + b["CAPTION_DY"] + b["CAPTION_H"]
    assert b["LOOP_BAND"] + b["EDGE_ROOM"] <= b["UNDER_ROW"], b


def test_a_mode_tag_fits_the_foot_of_the_band() -> None:
    # A control box's mode tag (16 S69, D-16-NO-BANDS) stands in the band's
    # foot, over its control's column: below the row above's words and its
    # found frame's bottom edge at its widest, and reaching above its own row's
    # found frame top at its widest, which runs under it (pathRect() leaves the
    # tag out).
    b = _band()
    assert b["TAG_ROOM"] == b["TAG_H"] + b["TAG_GAP"]
    assert b["NOTE_BAND"] + b["EDGE_ROOM"] <= b["UNDER_ROW"] - b["TAG_ROOM"], b
    assert b["EDGE_ROOM"] - (b["EDGE_ROOM"] - b["EDGE_MAX"]) / 2 <= b["TAG_ROOM"], b
