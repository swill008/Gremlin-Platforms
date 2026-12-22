# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""Open-every-window check (spec 13 S143, 01 future rows "Repo scripts").

Starts a test copy through `tools/test_copy.py` (its own test home, off-screen, the real data
folder fingerprinted before and after), reads the program's open ids from `commands`, then
opens each one with `window.open` and closes what it opened. It fails, in under a minute and
before the long checks and the continuous integration (CI) mirror, on:

* a window that does not show (`window.open` refused, or no new window in `window.list`);
* a QML error (a new `qt.log` line that names a .qml file or a QML error type);
* a program that does not answer (`program.ping` or the call itself gets no answer).

An id that needs arguments (a device, a binding) is opened only with `--arg ID NAME=VALUE`;
without them it is listed as skipped, never silently passed (`--strict` makes it a failure).
Exit code: 0 all shown, 1 at least one failure, 2 the test copy could not start.
Standard library only.

    python tools/open_every_window.py [--home E:/folder] [--exe path] [--arg ID NAME=VALUE]
"""

from __future__ import annotations

import argparse
import re
import sys
import time
from dataclasses import dataclass, field
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
sys.path.insert(0, str(ROOT / "tools"))
sys.path.insert(0, str(ROOT / "tools" / "gremlin_mcp"))
import mcp_ctl_client as ctl  # noqa: E402  (tools/gremlin_mcp/)

DEFAULT_HOME = Path("E:/RustBuild/open-every-window-home")
SETTLE_S = 5.0  # how long one window may take to show
POLL_S = 0.2
PING_S = 10  # program.ping's own limit
OK, NOT_SHOWN, QML_ERROR, NOT_ANSWERING, REFUSED, SKIPPED = (
    "ok", "not_shown", "qml_error", "not_answering", "refused", "skipped")
FAILURES = (NOT_SHOWN, QML_ERROR, NOT_ANSWERING, REFUSED)

# A qt.log line that is a QML problem: it names a .qml file position, or a QML error type.
QML_ERROR_LINE = re.compile(
    r"\.qml:\d+|TypeError|ReferenceError|Binding loop|Unable to assign|is not a type"
    r"|is not defined|module \"[^\"]*\" is not installed|Cannot read property")


@dataclass
class Target:
    """One thing to open: a menu window command or a page or editor open id."""
    id: str
    kind: str  # "window" | "page" | "editor"
    args: list[str] = field(default_factory=list)  # argument names it needs


@dataclass
class Result:
    id: str
    kind: str
    status: str
    detail: str = ""

    @property
    def failed(self) -> bool:
        return self.status in FAILURES


def split_commands(answer) -> tuple[list, list]:
    """(menu rows, open-id rows) from a `commands` answer: the answer is either the row list
    alone or an object with `commands` and `open_ids`."""
    if isinstance(answer, list):
        return answer, []
    if isinstance(answer, dict):
        rows = answer.get("commands") or answer.get("list") or []
        return list(rows), list(answer.get("open_ids") or [])
    return [], []


def plan(answer) -> list[Target]:
    """Every target the program lists, in its order, each id once: the menu commands that open
    a window (`window: true`), then the page and editor open ids."""
    rows, open_ids = split_commands(answer)
    targets: list[Target] = []
    seen: set[str] = set()
    for row in rows:
        if isinstance(row, dict) and row.get("window") and row.get("id") and row["id"] not in seen:
            seen.add(row["id"])
            targets.append(Target(row["id"], "window"))
    for row in open_ids:
        if isinstance(row, dict) and row.get("id") and row["id"] not in seen:
            seen.add(row["id"])
            kind = row.get("kind") if row.get("kind") in ("page", "editor") else "page"
            targets.append(Target(row["id"], kind, [str(a) for a in row.get("args") or []]))
    return targets


def shown_titles(listing) -> set[str]:
    """Titles of the visible, non-popup windows in a `window.list` answer."""
    return {w["title"] for w in listing or []
            if isinstance(w, dict) and w.get("visible") and not w.get("popup") and w.get("title")}


def qml_errors(lines) -> list[str]:
    return [line for line in lines if QML_ERROR_LINE.search(line)]


class Checker:
    """Opens targets one by one on a connected program. `api.call(name, args)` is a
    `test_copy.TestCopy` (or any object with that method); `clock` and `sleep` are
    injectable so tests need no real waiting."""

    def __init__(self, api, *, supplied: dict[str, dict[str, str]] | None = None,
                 settle_s: float = SETTLE_S, clock=time.monotonic, sleep=time.sleep) -> None:
        self.api = api
        self.supplied = supplied or {}
        self.settle_s = settle_s
        self.clock = clock
        self.sleep = sleep
        self.qt_next = 0

    def mark_qt(self) -> None:
        """Moves the qt.log marker past everything written so far."""
        self.qt_next = int(self.api.call("qt.log", {"after": self.qt_next}).get("next", self.qt_next))

    def new_qt_errors(self) -> list[str]:
        answer = self.api.call("qt.log", {"after": self.qt_next})
        self.qt_next = int(answer.get("next", self.qt_next))
        return qml_errors(answer.get("lines") or [])

    def answers(self) -> bool:
        try:
            self.api.call("program.ping", {"timeout_s": PING_S})
        except ctl.ClientError:
            return False
        return True

    def args_for(self, target: Target) -> tuple[dict, list[str]]:
        have = self.supplied.get(target.id, {})
        return {n: have[n] for n in target.args if n in have}, [n for n in target.args if n not in have]

    def wait_for_new_window(self, before: set[str]) -> set[str]:
        """The titles shown now that were not before; waits up to `settle_s` (bounded)."""
        deadline = self.clock() + self.settle_s
        while True:
            new = shown_titles(self.api.call("window.list")) - before
            if new or self.clock() >= deadline:
                return new
            self.sleep(POLL_S)

    def close_all(self) -> None:
        try:
            self.api.call("window.close_all")
        except ctl.CallError:
            pass  # a window that stays open is found by the next listing

    def check(self, target: Target) -> Result:
        values, missing = self.args_for(target)
        if missing:
            return Result(target.id, target.kind, SKIPPED, "needs " + ", ".join(missing) + " (use --arg)")
        before = shown_titles(self.api.call("window.list"))
        self.new_qt_errors()  # drop what an earlier step left
        call_args: dict = {"id": target.id}
        if values:
            call_args["args"] = values
        try:
            self.api.call("window.open", call_args)
        except ctl.CallError as error:
            return Result(target.id, target.kind, REFUSED, f"{error.code}: {error}")
        except ctl.ClientError as error:
            return Result(target.id, target.kind, NOT_ANSWERING, str(error))
        # A page answers once it shows (13 S143); a window must also appear in the list.
        new = self.wait_for_new_window(before) if target.kind == "window" else set()
        errors = self.new_qt_errors()
        if not self.answers():
            return Result(target.id, target.kind, NOT_ANSWERING, "program.ping got no answer")
        if target.kind == "window" and not new:
            return Result(target.id, target.kind, NOT_SHOWN, "no new window in window.list")
        if errors:
            return Result(target.id, target.kind, QML_ERROR, errors[0])
        return Result(target.id, target.kind, OK, ", ".join(sorted(new)))

    def run(self, targets: list[Target]) -> list[Result]:
        results: list[Result] = []
        self.mark_qt()
        for target in targets:
            result = self.check(target)
            results.append(result)
            if result.status == NOT_ANSWERING:
                break  # nothing after a program that does not answer can be told
            self.close_all()
        else:
            if not self.answers():
                results.append(Result("(end)", "window", NOT_ANSWERING, "program.ping got no answer after the last close"))
        return results


def summary(results: list[Result]) -> str:
    lines = [f"{r.status.upper():13} {r.kind:7} {r.id}" + (f"  {r.detail}" if r.detail else "") for r in results]
    failed = sum(r.failed for r in results)
    skipped = sum(r.status == SKIPPED for r in results)
    lines.append(f"{len(results)} ids: {len(results) - failed - skipped} shown, {failed} failed, {skipped} skipped")
    return "\n".join(lines)


def exit_code(results: list[Result], strict: bool = False) -> int:
    if any(r.failed for r in results) or (strict and any(r.status == SKIPPED for r in results)):
        return 1
    return 0


def parse_supplied(items: list[list[str]]) -> dict[str, dict[str, str]]:
    supplied: dict[str, dict[str, str]] = {}
    for open_id, pair in items:
        name, sep, value = pair.partition("=")
        if not name or not sep:
            raise SystemExit(f"--arg {open_id} {pair}: expected NAME=VALUE")
        supplied.setdefault(open_id, {})[name] = value
    return supplied


def main(argv=None) -> int:
    parser = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    parser.add_argument("--home", default=str(DEFAULT_HOME), help="test home folder (not on C:)")
    parser.add_argument("--exe", default=None, help="gremlin_app.exe to start")
    parser.add_argument("--arg", nargs=2, action="append", default=[], metavar=("ID", "NAME=VALUE"))
    parser.add_argument("--strict", action="store_true", help="an id skipped for missing arguments fails")
    parser.add_argument("--settle", type=float, default=SETTLE_S, help="seconds one window may take to show")
    opts = parser.parse_args(argv)
    import test_copy  # noqa: E402  (tools/test_copy.py)
    try:
        copy = test_copy.start(opts.home, exe=opts.exe)
    except (test_copy.Refused, RuntimeError, ctl.ClientError, OSError) as error:
        print(f"could not start the test copy: {error}", file=sys.stderr)
        return 2
    results: list[Result] = []
    try:
        targets = plan(copy.call("commands"))
        results = Checker(copy, supplied=parse_supplied(opts.arg), settle_s=opts.settle).run(targets)
    except ctl.ClientError as error:
        results.append(Result("(setup)", "window", NOT_ANSWERING, str(error)))
    finally:
        try:
            copy.stop()
        except test_copy.RealDataChanged as error:
            results.append(Result("(real data)", "window", REFUSED, str(error)))
    print(summary(results))
    print(test_copy.report())
    return exit_code(results, opts.strict)


if __name__ == "__main__":
    sys.exit(main())
