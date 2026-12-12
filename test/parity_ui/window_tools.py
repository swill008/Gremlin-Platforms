# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""The window tools (13 S39-S44: `window.key`, `window.click`, `window.read`
with details) for tests, each kept in the `Ui` transcript like the calls of
harness.py, so tools/parity_corpus.py compares the two programs' windows for
them too. Nothing here imports the program's code."""

from __future__ import annotations

from typing import Any

from .harness import Item, Ui, _normal_items


def details(ui: Ui, title: str, record: bool = True) -> dict[str, Any]:
    """`window.read` with details: rows with x, y, width, height, checked and
    focus, and `focused`, the name of the item with the keyboard focus. A
    poll that waits for a change passes `record=False` and reads once more
    when it is over (how many polls it took differs between programs)."""
    read = ui.program.call("window.read", window=title, details=True)
    if record:
        ui.transcript.append(
            {
                "details": title,
                "focused": read["focused"],
                "items": _normal_items(list(read["items"])),
            }
        )
    return read


def rows(ui: Ui, title: str, record: bool = True) -> list[Item]:
    return list(details(ui, title, record)["items"])


def focused(ui: Ui, title: str) -> str:
    return str(details(ui, title)["focused"])


def key(ui: Ui, title: str, keys: str, item: str | None = None) -> dict[str, Any]:
    args: dict[str, Any] = {"window": title, "keys": keys}
    if item is not None:
        args["item"] = item
    answer = ui.program.call("window.key", **args)
    ui.transcript.append({"key": title, "keys": keys, "item": item, "answer": answer})
    return answer


def click(ui: Ui, title: str, at: str | list[int]) -> dict[str, Any]:
    answer = ui.program.call("window.click", window=title, at=at)
    ui.transcript.append({"click": title, "at": at, "answer": answer})
    return answer


def typed(ui: Ui, title: str, text: str) -> None:
    """Types `text` key by key (a space is Space)."""
    key(ui, title, " ".join("Space" if c == " " else c for c in text))
