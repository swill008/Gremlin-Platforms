# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""The window parity suite's harness: the program in test mode, its windows
driven only through the control API's window calls (spec 13 S6, S14-S16,
S29; D-RUST-J-WINDOW-TESTS).

Nothing here imports the program's code. The program is a command line
(GREMLIN_BEHAVIOUR_PROGRAM, as for test/behaviour: empty is today's Python
program) started by test/behaviour/harness.py with an off-screen Qt, a
temporary user folder and no network, and every check goes through
tools/gremlin_mcp/mcp_ctl_client.py. The same test files therefore run against the hybrid
program today and against the Rust program after J3.

`Ui` also keeps a transcript of what the windows showed (each read, press and
type, times normalised). tools/parity_corpus.py records it after each test
when the test has a `ui` fixture, so the two programs' windows are compared
the way test/behaviour compares their outputs.
"""

from __future__ import annotations

import re
import time
from collections.abc import Callable
from typing import Any

from behaviour.harness import Program  # pyright: ignore[reportMissingImports]

# How long a window may take to show a change (the program's own queued
# work and its History writer thread), polled in short steps.
WAIT_S = 10.0
POLL_S = 0.1
# How long close_all waits for the windows to be gone.
CLOSE_WAIT_S = 5.0

Item = dict[str, Any]

# "09:29 · Settings": the clock in a row differs between runs.
_CLOCK = re.compile(r"\b\d{2}:\d{2}\b")


def normal(text: str) -> str:
    """Text as the transcript keeps it: clock times replaced."""
    return _CLOCK.sub("<time>", text)


class Ui:
    """One test's view of the program's windows."""

    def __init__(self, program: Program) -> None:
        self.program = program
        # Every window action the test made and what the program showed.
        self.transcript: list[dict[str, Any]] = []

    # windows

    def titles(self) -> list[str]:
        return [w["title"] for w in self.program.call("window.list")]

    def open(self, command_id: str, title: str) -> list[Item]:
        """Opens the window of a menu command (`commands` lists the ids) and
        waits for it to be shown under `title`."""
        self.program.call("window.open", id=command_id)
        self.transcript.append({"open": command_id, "title": title})
        return self.wait(title, lambda items: True, f"the '{title}' window")

    def close(self, title: str) -> None:
        self.program.call("window.close", window=title)
        self.transcript.append({"close": title})

    def close_all(self) -> None:
        """Closes every window but the main one (the first listed)."""
        for title in self.titles()[1:]:
            try:
                self.program.call("window.close", window=title)
            except Exception:  # noqa: BLE001, S110 - a window that asks first stays; the next test copes
                pass
        # Closing is queued in the program: wait (bounded) until they are gone,
        # so the next test doesn't find two windows of one title.
        deadline = time.monotonic() + CLOSE_WAIT_S
        while len(self.titles()) > 1 and time.monotonic() < deadline:
            time.sleep(POLL_S)

    # reading

    def read(self, title: str) -> list[Item]:
        """The window's shown texts, buttons, checks and fields, in order."""
        return list(self.program.call("window.read", window=title)["items"])

    def wait(
        self,
        title: str,
        ready: Callable[[list[Item]], object],
        what: str,
        timeout_s: float = WAIT_S,
    ) -> list[Item]:
        """Reads the window until `ready(items)` is true, then returns what
        was read; fails naming `what` and the last read after `timeout_s`.
        Only the last read goes in the transcript (how many polls it took
        differs between programs)."""
        deadline = time.monotonic() + timeout_s
        items: list[Item] = []
        while True:
            try:
                items = self.read(title)
                if ready(items):
                    self.transcript.append(
                        {"read": title, "items": _normal_items(items)}
                    )
                    return items
            except Exception as e:  # noqa: BLE001 - the window is not up yet
                if "No window" not in str(e):
                    raise
            if time.monotonic() >= deadline:
                raise AssertionError(
                    f"Waited {timeout_s:.0f} s for {what}; last read of "
                    f"'{title}': {texts(items)}"
                )
            time.sleep(POLL_S)

    # acting

    def press(self, title: str, button: str) -> None:
        answer = self.program.call("window.press", window=title, button=button)
        self.transcript.append({"press": title, "button": button, "answer": answer})

    def type(self, title: str, field: str, text: str) -> None:
        answer = self.program.call("window.type", window=title, field=field, text=text)
        self.transcript.append({"type": title, "field": field, "answer": answer})

    def screenshot(self, title: str, path: str) -> None:
        self.program.call("window.screenshot", window=title, path=path)


def _normal_items(items: list[Item]) -> list[Item]:
    return [{**i, "text": normal(str(i.get("text", "")))} for i in items]


def texts(items: list[Item]) -> list[str]:
    """The shown text of every item, in order."""
    return [str(i.get("text", "")) for i in items]


def named(items: list[Item], name: str) -> Item | None:
    """The first item with this objectName, or None."""
    return next((i for i in items if i.get("name") == name), None)


def has_text(items: list[Item], text: str) -> bool:
    return any(str(i.get("text", "")) == text for i in items)
