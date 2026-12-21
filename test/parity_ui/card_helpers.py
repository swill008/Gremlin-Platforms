# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""What the Home card and Module Setup tests (family C) share: finding a
Home card in the main window's rows, right-clicking it and reading or
choosing from its menu, and the device folder files read back. Nothing here
imports the program's code."""

from __future__ import annotations

import json
import time
from pathlib import Path
from typing import Any

from behaviour.harness import Program  # pyright: ignore[reportMissingImports]

from . import window_tools as wt
from . import wtools
from .harness import Item, Ui


def main_title(program: Program) -> str:
    return str(program.call("window.list")[0]["title"])


def cards(ui: Ui, program: Program) -> dict[str, Item]:
    """The Home cards by their shown name: each one's `statusCard` row."""
    main = main_title(program)
    items = wt.rows(ui, main, record=False)
    found: dict[str, Item] = {}
    for title in (i for i in items if i["name"] == "cardTitle"):
        for row in items:
            if (
                row["name"] == "statusCard"
                and row["x"] <= title["x"] < row["x"] + row["width"]
                and row["y"] <= title["y"] < row["y"] + row["height"]
            ):
                found[str(title["text"])] = row
    return found


def wait_card(ui: Ui, program: Program, name: str) -> Item:
    main = main_title(program)
    ui.wait_for(main, text=name)
    # `text=` matches a part of a name ("Act Map Stick" is in "Act Map Stick 3", a card
    # an earlier test left until Home redraws), so wait for the card of exactly this name.
    deadline = time.monotonic() + 10
    found = cards(ui, program)
    while name not in found and time.monotonic() < deadline:
        time.sleep(0.2)
        found = cards(ui, program)
    assert name in found, f"no Home card '{name}': {list(found)}"
    return found[name]


def card_texts(ui: Ui, program: Program, name: str) -> list[str]:
    """Every text shown inside one card's rectangle."""
    card = wait_card(ui, program, name)
    main = main_title(program)
    return [
        str(i.get("text", ""))
        for i in wt.rows(ui, main, record=False)
        if i.get("text")
        and card["x"] <= i["x"] < card["x"] + card["width"]
        and card["y"] <= i["y"] < card["y"] + card["height"]
    ]


def _row(item: Item, popup_name: str) -> Item:
    """One `window.popups` row as the helpers read it: the program gives a
    sub menu's head with its clean text and `submenu` / `open`, so its
    mark (▸ closed, ▾ open) is put back for `open_submenu`."""
    text = str(item.get("text", ""))
    if item.get("submenu"):
        text = f"{'\u25be' if item.get('open') else '\u25b8'} {text}"
    kind = "check" if "checked" in item else "button"
    x, y, width, height = item.get("rect") or [0, 0, 0, 0]
    return {
        **item,
        "text": text,
        "kind": kind,
        "popup": popup_name,
        "x": x,
        "y": y,
        "width": width,
        "height": height,
    }


def popup(ui: Ui, program: Program) -> list[Item]:
    """The open menu's rows (`window.popups`): text, position and size."""
    return [
        _row(i, str(p.get("name", "popup")))
        for p in ui.popups()
        for i in p.get("items", [])
        if not i.get("separator")
    ]


def open_menu(ui: Ui, program: Program, name: str) -> list[Item]:
    """Right-clicks the card and returns the menu's rows."""
    main = main_title(program)
    card = wait_card(ui, program, name)
    # real click: the right-click that opens the menu is what is tested
    wtools.click(ui, main, wtools.centre(card), button="right")
    ui.wait_for(main, stable=True)
    rows = popup(ui, program)
    assert rows, f"no menu for '{name}'"
    return rows


def menu_texts(rows: list[Item]) -> list[str]:
    return [
        str(i.get("text", "")) for i in rows if i.get("kind") != "item" or i.get("text")
    ]


def open_submenu(ui: Ui, program: Program, submenu: str) -> None:
    """Opens the heading `submenu` of the open menu (▸ closed, ▾ open)."""
    main = main_title(program)
    ui.wait_for(main, stable=True)
    heads = [
        i
        for i in popup(ui, program)
        if i["text"][2:] == submenu and i["text"][:1] in "▸▾"
    ]
    assert heads, f"no '{submenu}' submenu"
    if heads[0]["text"].startswith("▸"):
        # real click: the menu's own heading has no action
        wtools.click(ui, main, wtools.centre(heads[0]))
        # The submenu's rows are shown (the heading turns to ▾): no sleep.
        ui.wait_for(main, text=f"\u25be {submenu}", stable=True)


def choose(ui: Ui, program: Program, entry: str, submenu: str = "") -> None:
    """Chooses `entry` in the open menu; `submenu` names the heading that
    holds it (opened first when it is closed)."""
    main = main_title(program)
    if submenu:
        open_submenu(ui, program, submenu)
    ui.wait_for(main, text=entry)
    row = next((i for i in popup(ui, program) if i["text"] == entry), None)
    assert row, f"no menu entry {entry!r}"
    # real click: the menu row is what is chosen (home.card.menu would skip the menu)
    wtools.click(ui, main, wtools.centre(row))


def doc(path: Path) -> dict[str, Any]:
    return dict(json.loads(path.read_text(encoding="utf-8")))
