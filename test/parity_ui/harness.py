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

import datetime
import re
import time
from collections.abc import Callable
from typing import Any

import mcp_ctl_client as ctl  # pyright: ignore[reportMissingImports]
from behaviour.harness import Program  # pyright: ignore[reportMissingImports]

# How long a window may take to show a change (the program's own queued
# work and its History writer thread), polled in short steps.
WAIT_S = 10.0
# The longest `window.wait` the program takes in one call (13 S59).
WAIT_CALL_MAX_MS = 30_000
POLL_S = 0.1
# How long the program may take to settle (wait.idle) after a change.
IDLE_S = 10.0

Item = dict[str, Any]

# "09:29 · Settings": the clock in a row differs between runs.
_CLOCK = re.compile(r"\b\d{2}:\d{2}\b")


def need(program: Program, name: str, /, **args: Any) -> Any:  # noqa: ANN401
    """`program.call`, with a missing call made a clear failure: the calls
    used here are the control API's (claude/plans/2026-12-19-control-api),
    and a test that quietly did without one would hide a build that lacks it.
    A call that runs out of time (`timeout`) fails the test with the
    program's own text."""
    try:
        return program.call(name, **args)
    except ctl.CallError as e:
        if e.code == "unknown_call":
            raise AssertionError(
                f"This program build has no '{name}' call (control API "
                f"batch 1); build the program with it before running the "
                f"window parity suite."
            ) from e
        if e.code == "timeout":
            raise AssertionError(f"'{name}' timed out: {e}") from e
        raise


def idle(program: Program, timeout_s: float = IDLE_S) -> None:
    """Waits until the program's queued work, debounce timers and file
    watchers are empty (`wait.idle`): the end of every fixed sleep that
    waited for "something to happen" or to prove it did not."""
    need(program, "wait.idle", timeout_s=timeout_s)


def next_second(program: Program) -> None:
    """Makes the next saved date differ from the last: sets the program's
    wall clock (test mode, `test.clock.set`) two seconds on, in place of a
    1.1 s sleep for the time stamps' one-second resolution."""
    seen = getattr(program, "_wall_clock", None)
    if seen is None:
        seen = datetime.datetime.now(datetime.timezone.utc).replace(microsecond=0)
    seen += datetime.timedelta(seconds=2)
    program._wall_clock = seen  # type: ignore[attr-defined]  # noqa: SLF001
    need(program, "test.clock.set", iso=seen.isoformat())


def exit_program(program: Program) -> None:
    """Ends the program the test started through `program.exit` (discarding
    any unsaved test profile) instead of killing the process; the pipe
    closes with the answer, so the next call is not made."""
    client = program.client
    try:
        need(program, "program.exit", discard=True)
    except ctl.ClientError:
        pass  # the pipe closed as the program quit
    finally:
        program.client = None
        if client is not None:
            try:
                client.close()
            except Exception:  # noqa: BLE001, S110 - the pipe is gone already
                pass


def log_mark(program: Program, text: str = "") -> int:
    """A marker in the program's log (`log.mark`); `log_since` reads what
    came after it."""
    return int(need(program, "log.mark", text=text)["mark"])


def log_since(program: Program, mark: int, contains: str = "") -> list[str]:
    """The log's lines after `mark`, only those with `contains` in them when
    it is given (`log.since`)."""
    args: dict[str, Any] = {"after": mark}
    if contains:
        args["contains"] = contains
    return [str(line) for line in need(program, "log.since", **args)["lines"]]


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

    def call(self, name: str, /, **args: Any) -> Any:  # noqa: ANN401
        """A control API call; a call the program lacks fails the test."""
        if name != "action.list":
            return need(self.program, name, **args)
        # 13 S119: a window that is still opening answers not_ready; ask again,
        # a bounded number of times.
        deadline = time.monotonic() + WAIT_S
        while True:
            try:
                return need(self.program, name, **args)
            except ctl.CallError as e:
                if e.code != "not_ready" or time.monotonic() > deadline:
                    raise
                time.sleep(POLL_S)

    # actions (13 S119-S123): what a click does, without a click

    def actions(self, window: str, page: str | None = None) -> list[dict[str, Any]]:
        """The window's action list (`action.list`): id, text, enabled, args, ..."""
        args: dict[str, Any] = {"window": window}
        if page is not None:
            args["page"] = page
        answer = self.call("action.list", **args)
        return list(answer["actions"] if isinstance(answer, dict) else answer)

    def act(
        self,
        window: str,
        action: str,
        /,
        *,
        confirm: bool | None = None,
        wait: bool | None = None,
        **args: Any,  # noqa: ANN401
    ) -> Any:  # noqa: ANN401
        """Runs one declared action (`action.run`), as its button or menu row would.
        `confirm=True` answers a destructive action's question with yes."""
        call: dict[str, Any] = {"window": window, "action": action}
        if args:
            call["args"] = args
        if confirm is not None:
            call["confirm"] = confirm
        if wait is not None:
            call["wait"] = wait
        self.transcript.append({"act": action, "window": window, "args": args})
        return self.call("action.run", **call)

    def titles(self) -> list[str]:
        return [w["title"] for w in self.call("window.list")]

    def shown_titles(self) -> list[str]:
        """The titles of the windows that are shown: `window.list` also names
        one that was closed or hidden (a dialog already answered)."""
        return [w["title"] for w in self.call("window.list") if w.get("visible")]

    def open(self, command_id: str, title: str) -> list[Item]:
        """Opens the window of a menu command (`commands` lists the ids) and
        waits for it to be shown under `title`."""
        self.call("window.open", id=command_id)
        self.transcript.append({"open": command_id, "title": title})
        self.wait_for(title)
        return self.wait(title, lambda items: True, f"the '{title}' window")

    def close(self, title: str) -> None:
        self.call("window.close", window=title)
        self.transcript.append({"close": title})

    def close_all(self) -> None:
        """Closes every window but the main one (`window.close_all`, test
        mode: it returns when they are gone). A window that stays is asking
        something first: the test that left it open is the one that fails."""
        answer = self.call("window.close_all")
        stayed = list(answer.get("stayed", []))
        # The Binding Flow Editor over unsaved work asks Save / Don't Save / Cancel (LG19, Save in
        # the editor): a test that edited the profile and left the editor open answers Don't Save
        # here (the tests of that question answer it themselves).
        asking = [t for t in stayed if str(t).startswith("Binding Flow Editor")
                  and any(a["id"] == "message.discard" for a in self.actions(t))]
        if asking:
            for title in asking:
                self.act(title, "message.discard")
            answer = self.call("window.close_all")
            stayed = list(answer.get("stayed", []))
        assert not stayed, f"These windows stayed open at the end: {stayed}"

    # reading

    def read(self, title: str) -> list[Item]:
        """The window's shown texts, buttons, checks and fields, in order."""
        return list(self.call("window.read", window=title)["items"])

    def wait_for(
        self,
        title: str,
        item: str | None = None,
        text: str | None = None,
        enabled: bool | None = None,
        gone: bool = False,
        stable: bool = False,
        popup: str | None = None,
        timeout_s: float = WAIT_S,
    ) -> dict[str, Any]:
        """One `window.wait`: returns when the window shows what is asked
        (an item by name or text, a text, enabled, gone, a popup, or the same
        two reads in a row), or fails with the program's own text (the last
        rows it saw) after `timeout_s`. No polling here, no sleep. The program
        takes at most 30 s a call (13 S59), so a longer wait is made of calls of
        30 s or less, one after the other."""
        args: dict[str, Any] = {"window": title}
        for key, value in (
            ("item", item),
            ("text", text),
            ("enabled", enabled),
            ("popup", popup),
        ):
            if value is not None:
                args[key] = value
        if gone:
            args["gone"] = True
        if stable:
            args["stable"] = True
        deadline = time.monotonic() + timeout_s
        while True:
            left = max(deadline - time.monotonic(), 0.001)
            args["timeout_ms"] = max(1, min(int(left * 1000), WAIT_CALL_MAX_MS))
            try:
                answer = self.program.call("window.wait", **args)
                break
            except ctl.CallError as e:
                if e.code != "timeout":
                    answer = self.call("window.wait", **args)  # the usual failure text
                if time.monotonic() >= deadline:
                    raise AssertionError(f"'window.wait' timed out: {e}") from e
        assert answer.get("matched") is True, answer
        return dict(answer)

    def find(self, title: str, name: str) -> list[Item]:
        """The shown items called `name` (an object name or a text), with
        their positions (`window.find`): no whole-window read."""
        return list(self.call("window.find", window=title, item=name)["matches"])

    def popups(self) -> list[dict[str, Any]]:
        """What menus and popups are open now, in every window
        (`window.popups`); an empty list means none."""
        return list(self.call("window.popups")["popups"])

    def popup_texts(self) -> list[str]:
        """The shown texts of the open popups' rows, in order."""
        return [
            str(i.get("text", ""))
            for p in self.popups()
            for i in p.get("items", [])
            if not i.get("separator")
        ]

    def idle(self) -> None:
        """Waits for the program's queued work to finish (`wait.idle`)."""
        idle(self.program)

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
        # The window comes first, through the program's own wait: no polling
        # for it, and the failure text is the program's.
        self.wait_for(title, timeout_s=timeout_s)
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
            except ctl.CallError as e:
                # The window closed between the wait and the read: the next
                # pass fails with the program's words, or the window is back.
                if e.code != "not_found":
                    raise
            if time.monotonic() >= deadline:
                raise AssertionError(
                    f"Waited {timeout_s:.0f} s for {what}; last read of "
                    f"'{title}': {texts(items)}"
                )
            # A change the program is still working on comes first: the next
            # read is then the settled one, not the next tick of a timer.
            try:
                idle(self.program, timeout_s=1.0)
            except AssertionError as e:
                if "timed out" not in str(e):
                    raise  # a missing call; a busy program just reads again
            time.sleep(POLL_S)

    # acting

    def press(self, title: str, button: str) -> None:
        answer = self.call("window.press", window=title, button=button)
        self.transcript.append({"press": title, "button": button, "answer": answer})

    def type(self, title: str, field: str, text: str) -> None:
        answer = self.call("window.type", window=title, field=field, text=text)
        self.transcript.append({"type": title, "field": field, "answer": answer})

    def screenshot(self, title: str, path: str) -> None:
        self.call("window.screenshot", window=title, path=path)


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
