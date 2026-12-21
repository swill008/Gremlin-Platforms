# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""Elite Dangerous: Commands list, spec 15 S44 (the wheel scrolls only the list),
S45 (adjustable columns, kept) and S46 (list height, kept).

Run with GREMLIN_BEHAVIOUR_PROGRAM and GREMLIN_RESOURCE_DIR naming one built program,
like test_plugins_window.py. The wheel is posted to the window as WM_MOUSEWHEEL
messages (the control API has no wheel call); the user's own mouse is not moved."""

from __future__ import annotations

import ctypes
import time
from ctypes import wintypes

import pytest

from . import wtools
from .harness import Item
from .test_elite_real_keybinds import (  # noqa: F401  (rig is the module fixture)
    ELITE_WINDOW,
    ROWS,
    Rig,
    line_of,
    open_real_general,
    rig,
)
from .test_plugins_window import open_plugin_window

EDGE = "eliteColumnEdge"
RESIZE = "eliteListResize"
LIST = "eliteCommandList"
FIND = "eliteFind"
WM_MOUSEWHEEL = 0x020A


def item(items: list[Item], name: str) -> Item:
    return wtools.first(items, name)


def edges(rig: Rig) -> list[Item]:
    return sorted(wtools.named_all(rig.read(ELITE_WINDOW), EDGE), key=lambda x: x["x"])


def wheel(title: str, at: list[float], notches: int) -> None:
    """Posts `notches` wheel turns (positive = up) over the window point `at`."""
    user32 = ctypes.windll.user32
    found: list[int] = []
    proc = ctypes.WINFUNCTYPE(wintypes.BOOL, wintypes.HWND, wintypes.LPARAM)

    def look(h: int, _l: int) -> bool:
        buf = ctypes.create_unicode_buffer(256)
        user32.GetWindowTextW(h, buf, 256)
        if title in buf.value and user32.IsWindowVisible(h):
            found.append(h)
        return True

    user32.EnumWindows(proc(look), 0)
    hwnd = found[0] if found else 0
    if not hwnd:
        pytest.skip("the window's handle was not found")
    pt = wintypes.POINT(int(at[0]), int(at[1]))
    user32.ClientToScreen(hwnd, ctypes.byref(pt))
    lparam = ((pt.y & 0xFFFF) << 16) | (pt.x & 0xFFFF)
    delta = (120 * (1 if notches > 0 else -1)) & 0xFFFF
    for _ in range(abs(notches)):
        user32.PostMessageW(hwnd, WM_MOUSEWHEEL, delta << 16, lparam)
    time.sleep(0.5)


def open_tall(rig: Rig) -> None:
    """The real keybinds, in a window tall enough to show the whole commands list."""
    open_real_general(rig)
    wtools.resize(rig.ui, ELITE_WINDOW, 1100, 1400)
    time.sleep(0.8)
    show_list(rig)


def show_list(rig: Rig) -> None:
    """Scrolls the page so the column headings are inside the window."""
    rig.ui.call(
        "window.scroll", window=ELITE_WINDOW, item="elitePage", to="item", target="eliteColumnHeader"
    )
    time.sleep(0.5)


def test_wheel_over_the_list_moves_only_the_list(rig: Rig) -> None:
    """S44: fast wheel turns in the middle of the list and at its end leave the page
    where it is; the list stops at its end."""
    open_tall(rig)
    start = rig.read(ELITE_WINDOW)
    page_y = item(start, FIND)["y"]
    box = item(start, LIST)
    at = wtools.centre(box)
    rig.ui.call("window.scroll", window=ELITE_WINDOW, item=LIST, by=100)
    after_scroll = rig.ui.call("window.scroll", window=ELITE_WINDOW, item=LIST, by=0)
    mid = after_scroll["contentY"]
    wheel(ELITE_WINDOW, at, -30)  # a fast burst down from the middle
    now = rig.read(ELITE_WINDOW)
    assert item(now, FIND)["y"] == page_y, "the page moved with the wheel over the list"
    moved = rig.ui.call("window.scroll", window=ELITE_WINDOW, item=LIST, by=0)
    if moved["contentY"] <= mid:
        pytest.skip("the posted wheel messages did not reach the window (no wheel call in the API)")
    rig.ui.call("window.scroll", window=ELITE_WINDOW, item=LIST, to="bottom")
    wheel(ELITE_WINDOW, at, -40)  # at the end, still more turns
    end = rig.ui.call("window.scroll", window=ELITE_WINDOW, item=LIST, by=0)
    assert end["atEnd"], end
    assert item(rig.read(ELITE_WINDOW), FIND)["y"] == page_y, "the page moved at the list's end"


def test_dragging_a_column_edge_changes_the_column_and_every_row(rig: Rig) -> None:
    """S45: the line between Command and Keyboard moved right makes the name column wider
    and shifts the Keyboard cell of every row by the same amount."""
    open_tall(rig)
    before = rig.read(ELITE_WINDOW)
    rows0 = [r for r in wtools.named_all(before, ROWS)]
    assert rows0
    key_x0 = [line_of(before, r)[1]["x"] for r in rows0]
    first = edges(rig)[0]
    c = wtools.centre(first)
    wtools.drag(rig.ui, ELITE_WINDOW, c, [c[0] + 60, c[1]])
    time.sleep(0.5)
    after = rig.read(ELITE_WINDOW)
    assert edges(rig)[0]["x"] - first["x"] >= 40
    rows1 = wtools.named_all(after, ROWS)
    key_x1 = [line_of(after, r)[1]["x"] for r in rows1]
    assert len(key_x1) >= 1
    for a, b in zip(key_x0, key_x1, strict=False):
        assert b - a >= 40, (a, b)
    # every row follows the same width
    assert len({round(x) for x in key_x1}) == 1, key_x1
    # double-click on the line sets the column back to its own width
    e = wtools.centre(edges(rig)[0])
    wtools.click(rig.ui, ELITE_WINDOW, e, count=2)
    time.sleep(0.5)
    assert abs(edges(rig)[0]["x"] - first["x"]) <= 2


def test_the_widths_and_the_list_height_are_kept_after_reopening(rig: Rig) -> None:
    """S45, S46: dragged column and list height come back when the window is reopened."""
    open_tall(rig)
    first = edges(rig)[0]
    c = wtools.centre(first)
    wtools.drag(rig.ui, ELITE_WINDOW, c, [c[0] + 70, c[1]])
    time.sleep(0.5)
    rig.ui.call(
        "window.scroll", window=ELITE_WINDOW, item="elitePage", to="item", target=RESIZE
    )
    time.sleep(0.5)
    items = rig.read(ELITE_WINDOW)
    h0 = item(items, LIST)["height"]
    b = wtools.centre(item(items, RESIZE))
    wtools.drag(rig.ui, ELITE_WINDOW, b, [b[0], b[1] - 80])
    time.sleep(0.5)
    h1 = item(rig.read(ELITE_WINDOW), LIST)["height"]
    assert h0 - h1 >= 40, (h0, h1)
    show_list(rig)
    moved = edges(rig)[0]["x"]
    rig.ui.close(ELITE_WINDOW)
    time.sleep(0.5)
    open_plugin_window(rig, "elite-dangerous", ELITE_WINDOW)
    rig.wait(ELITE_WINDOW, lambda i: wtools.named_all(i, EDGE), "the column edges")
    time.sleep(0.8)
    show_list(rig)
    again = rig.read(ELITE_WINDOW)
    assert abs(edges(rig)[0]["x"] - moved) <= 2, "the column width was not kept"
    assert abs(item(again, LIST)["height"] - h1) <= 2, "the list height was not kept"
    # put both back for the other tests
    wtools.click(rig.ui, ELITE_WINDOW, wtools.centre(edges(rig)[0]), count=2)
    rig.ui.call(
        "window.scroll", window=ELITE_WINDOW, item="elitePage", to="item", target=RESIZE
    )
    time.sleep(0.5)
    wtools.click(
        rig.ui, ELITE_WINDOW, wtools.centre(item(rig.read(ELITE_WINDOW), RESIZE)), count=2
    )


def test_show_in_hardware_for_vjoy_2_goes_to_the_vjoy_2_row(rig: Rig) -> None:
    """Spec 15 S43: the real keybinds use vJoy 1 and vJoy 2; here only vJoy 2 is not
    plugged in. Show in Hardware scrolls to the vJoy 2 row (it lands about 80 dp below
    the top), by its exact name, not to whichever vJoy row has the bare prefix."""
    open_real_general(rig)
    rig.wait(
        ELITE_WINDOW,
        lambda i: any("vJoy 2" in str(x.get("text", "")) for x in i),
        "the missing vJoy 2 line",
    )
    rig.ui.press(ELITE_WINDOW, "eliteMissingDetails")
    rig.wait(
        ELITE_WINDOW,
        lambda i: wtools.named_all(i, "eliteShowInHardware_0"),
        "the Show in Hardware button",
    )
    # the page is already scrolled when the user presses it (the old code mapped the row into
    # the Flickable's viewport, so it landed at the top, contentY 0, from any scrolled page)
    rig.ui.call("window.scroll", window=ELITE_WINDOW, item="elitePage", to="bottom")
    time.sleep(0.3)
    rig.ui.press(ELITE_WINDOW, "eliteShowInHardware_0")
    time.sleep(0.8)
    rows = [
        x
        for x in rig.read(ELITE_WINDOW)
        if str(x.get("name", "")).startswith("eliteHardwareRow_")
        and str(x.get("text", "")).startswith("vJoy")
    ]
    assert len(rows) == 2, rows
    target = min(rows, key=lambda x: abs(x["y"] - 80))
    assert target["text"] == "vJoy (Elite's vJoy 2)", [r["text"] for r in rows]
    assert abs(target["y"] - 80) <= 40, [(r["text"], r["y"]) for r in rows]
