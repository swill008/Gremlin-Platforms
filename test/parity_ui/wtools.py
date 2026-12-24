# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""Window tools the family L tests use beyond `Ui` (keys, clicks, drags,
resize, set, read details; spec 13 S39-S44), written as functions over a
`Ui` so each action goes into its transcript the way `Ui.press` does.

Nothing here imports the program's code."""

from __future__ import annotations

import time
from collections.abc import Callable
from typing import Any

import mcp_ctl_client as ctl  # pyright: ignore[reportMissingImports]

from .harness import POLL_S, WAIT_S, Item, Ui, normal

Point = list[float]


def read(ui: Ui, title: str) -> list[Item]:
    """The window's rows with S42's details (geometry, colour, popup, ...)."""
    return list(ui.call("window.read", window=title, details=True)["items"])


def geometry(ui: Ui, title: str) -> dict[str, int]:
    """The window's own x, y, width and height."""
    return dict(ui.call("window.read", window=title, details=True)["geometry"])


def wait(
    ui: Ui,
    title: str,
    ready: Callable[[list[Item]], object],
    what: str,
    timeout_s: float = WAIT_S,
) -> list[Item]:
    """`Ui.wait` for a read with details; the last read goes in the
    transcript (kinds, names and texts only: positions and colours differ
    between programs' builds)."""
    # The window first, through the program's own wait (no polling for it).
    ui.wait_for(title, timeout_s=timeout_s)
    deadline = time.monotonic() + timeout_s
    items: list[Item] = []
    while True:
        try:
            items = read(ui, title)
            if ready(items):
                ui.transcript.append(
                    {
                        "read": title,
                        "items": [
                            {
                                "name": i.get("name"),
                                "text": normal(str(i.get("text", ""))),
                            }
                            for i in items
                        ],
                    }
                )
                return items
        except ctl.CallError as e:  # the window closed since the wait, or
            # a dialog with the window's own title is open for a moment
            if e.code != "not_found" and "windows match" not in str(e):
                raise
        if time.monotonic() >= deadline:
            raise AssertionError(
                f"Waited {timeout_s:.0f} s for {what}; last read of '{title}': "
                f"{[str(i.get('text', '')) for i in items][:40]}"
            )
        time.sleep(POLL_S)


def wait_save_enabled(ui: Ui, title: str = "Save Diagnostics") -> None:
    """Waits (bounded, `WAIT_S`) until the Save Diagnostics window's Save...
    button (objectName `diagSave`) is enabled: it stays off, tool tip "Still
    finding files...", until the full file list is in (01 S252). Reads the
    button's own enabled state through `window.wait`, never a heading's text:
    "Files in the zip (20 selected)" shows ~0.3 s before Save turns on."""
    ui.wait_for(title, item="diagSave", enabled=True)


def named_all(items: list[Item], name: str) -> list[Item]:
    return [i for i in items if i.get("name") == name]


def first(items: list[Item], name: str) -> Item:
    found = named_all(items, name)
    assert found, f"no '{name}' in the window"
    return found[0]


def inside(
    ui: Ui, title: str, point: Point, within: str | None = None, margin: int = 40
) -> Point:
    """`point` moved into the window's real geometry (`margin` pixels from its
    edges), or into the shown item `within`: a window cut to a small screen is
    narrower than the size it asks for, and a drag to a point outside it, or
    to a part of a row the window clips, finds nothing."""
    if within is None:
        geo = geometry(ui, title)
        left, top, right, bottom = 0, 0, geo["width"], geo["height"]
    else:
        box = first(read(ui, title), within)
        left, top = box["x"], box["y"]
        right, bottom = left + box["width"], top + box["height"]
    return [
        min(max(point[0], left + margin), right - margin),
        min(max(point[1], top + margin), bottom - margin),
    ]


def centre(item: Item) -> Point:
    """The middle of a row, in the window's own pixels."""
    return [item["x"] + item["width"] // 2, item["y"] + item["height"] // 2]


def _log(ui: Ui, entry: dict[str, Any]) -> None:
    ui.transcript.append(entry)


def key(ui: Ui, title: str, keys: str, item: str | None = None) -> dict[str, Any]:
    args: dict[str, Any] = {"window": title, "keys": keys}
    if item is not None:
        args["item"] = item
    answer = ui.call("window.key", **args)
    _log(ui, {"key": title, "keys": keys, "item": item, "answer": answer})
    return dict(answer)


def click(
    ui: Ui, title: str, at: str | Point, button: str = "left", count: int = 1
) -> None:
    answer = ui.call(
        "window.click", window=title, at=at, button=button, count=count
    )
    shown = at if isinstance(at, str) else "point"
    _log(ui, {"click": title, "at": shown, "button": button, "count": count})
    assert answer is not None


def click_when_still(ui: Ui, title: str, name: str) -> None:
    """Clicks a row that has only just appeared: waits (`window.wait`) until
    it is shown and two reads in a row find the window the same, as a person
    would see it, then clicks."""
    ui.wait_for(title, item=name, stable=True)
    click(ui, title, name)


def drag(ui: Ui, title: str, start: str | Point, end: str | Point) -> None:
    ui.call("window.drag", window=title, **{"from": start, "to": end})
    _log(ui, {"drag": title})


def resize(ui: Ui, title: str, width: int, height: int) -> dict[str, int]:
    answer = ui.call("window.resize", window=title, width=width, height=height)
    _log(ui, {"resize": title, "width": width, "height": height})
    return dict(answer)


def set_value(ui: Ui, title: str, item: str, value: Any) -> Any:  # noqa: ANN401
    answer = ui.call("window.set", window=title, item=item, value=value)
    _log(ui, {"set": title, "item": item, "value": value, "answer": answer})
    return answer["value"]


def popup_texts(ui: Ui) -> list[str]:
    """The shown texts of the open menus and popups (`window.popups`), in
    order; empty when none is open."""
    return ui.popup_texts()


def wait_popup(ui: Ui, title: str, row: str) -> list[str]:
    """Waits (`window.wait`) for a menu or popup showing the row `row` and
    returns all its rows' texts (`window.popups`)."""
    ui.wait_for(title, text=row)
    return ui.popup_texts()
