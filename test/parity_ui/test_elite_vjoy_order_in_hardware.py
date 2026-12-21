# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""Elite window: the vJoy order is folded into the Hardware vJoy rows (spec 15 S19, S35).

Each "vJoy (Elite's vJoy N)" Hardware row also says "is vJoy device M" with its Confirmed mark,
Check and the help mark; there is no separate "vJoy Order" section further down. Check does what
it did: it opens the Press a control popup. The real keybinds (they use vJoy 1 and vJoy 2) are
imported from a copy in the test's own temporary home. Run with GREMLIN_BEHAVIOUR_PROGRAM and
GREMLIN_RESOURCE_DIR naming one built program. The old build had the order in its own section
and nothing on the Hardware rows."""

from __future__ import annotations

from . import wtools
from .harness import named, texts
from .test_elite_real_keybinds import (  # noqa: F401  (rig is the module fixture)
    ELITE_WINDOW,
    Rig,
    open_real_general,
    rig,
)
from .test_plugins_window import has_text


def vjoy_rows(items: list) -> list:
    return sorted(
        (
            x
            for x in items
            if str(x.get("name", "")).startswith("eliteHardwareRow_")
            and str(x.get("text", "")).startswith("vJoy")
        ),
        key=lambda x: x["y"],
    )


def test_hardware_vjoy_rows_carry_the_order(rig: Rig) -> None:
    open_real_general(rig)
    items = rig.wait(
        ELITE_WINDOW,
        lambda i: len(vjoy_rows(i)) == 2 and named(i, "eliteCheck_0") is not None,
        "both Hardware vJoy rows with a Check button",
    )
    rows = vjoy_rows(items)
    for row in rows:
        # The row's own number ("vJoy (Elite's vJoy 2)" is place 1 of the order), whatever its place on screen.
        n = int(str(row["text"]).rsplit(" ", 1)[1].rstrip(")")) - 1
        check = named(items, f"eliteCheck_{n}")
        assert check is not None and check["text"] == "Check", texts(items)
        # Check sits on its own Hardware row.
        assert row["y"] <= check["y"] + check["height"] / 2 < row["y"] + row["height"], (row, check)
    assert has_text(items, "is vJoy device 1") and has_text(items, "is vJoy device 2"), texts(items)
    assert has_text(items, "Confirmed") or has_text(items, "Not confirmed"), texts(items)
    # The order's own section is gone.
    assert not has_text(items, "vJoy Order\u2026"), texts(items)
    assert not has_text(items, "Elite's vJoy 1") or all(
        "(Elite's vJoy" in t for t in texts(items) if "Elite's vJoy 1" in t
    ), texts(items)


def test_check_on_a_hardware_row_asks_for_a_control(rig: Rig) -> None:
    open_real_general(rig)
    rig.wait(ELITE_WINDOW, lambda i: named(i, "eliteCheck_0") is not None, "Check on the vJoy row")
    rig.ui.press(ELITE_WINDOW, "eliteCheck_0")
    rig.wait(
        ELITE_WINDOW,
        lambda i: has_text(i, "Press a control\u2026"),
        "the Press a control popup from Check",
    )
    wtools.key(rig.ui, ELITE_WINDOW, "Escape")
    rig.wait(
        ELITE_WINDOW,
        lambda i: not has_text(i, "Esc to cancel"),
        "the popup closed by Esc",
    )


def test_wide_window_keeps_the_order_on_the_row_line_and_vjoy_1_first(rig: Rig) -> None:
    """The approved picture: the order controls sit on the SAME line as the vJoy row (when there
    is room), and vJoy 1 is listed above vJoy 2. The installed 2.0.7 build put them on a second
    line and listed vJoy 2 first (it has more commands)."""
    open_real_general(rig)
    wtools.resize(rig.ui, ELITE_WINDOW, 1800, 1100)
    items = rig.wait(
        ELITE_WINDOW,
        lambda i: len(vjoy_rows(i)) == 2 and named(i, "eliteCheck_0") is not None,
        "both vJoy rows in a wide window",
    )
    rows = vjoy_rows(items)
    assert [r["text"] for r in rows] == ["vJoy (Elite's vJoy 1)", "vJoy (Elite's vJoy 2)"], rows
    for n, row in enumerate(rows):
        check = named(items, f"eliteCheck_{n}")
        centre = check["y"] + check["height"] / 2
        # The first line of the row: its name label's own height.
        name_line = next(
            x for x in items if x.get("kind") == "text" and x.get("text") == row["text"]
        )
        assert name_line["y"] - 8 <= centre <= name_line["y"] + name_line["height"] + 8, (
            name_line,
            check,
        )
        assert check["x"] > name_line["x"] + name_line["width"], (name_line, check)


def test_narrow_window_still_shows_the_order_controls(rig: Rig) -> None:
    open_real_general(rig)
    wtools.resize(rig.ui, ELITE_WINDOW, 760, 1000)
    items = rig.wait(
        ELITE_WINDOW,
        lambda i: len(vjoy_rows(i)) == 2 and named(i, "eliteCheck_1") is not None,
        "both vJoy rows in a narrow window",
    )
    g = wtools.geometry(rig.ui, ELITE_WINDOW)
    for n in (0, 1):
        check = named(items, f"eliteCheck_{n}")
        assert check["x"] >= 0 and check["x"] + check["width"] <= g["width"], (check, g)
    assert has_text(items, "is vJoy device 1") and has_text(items, "is vJoy device 2"), texts(items)
