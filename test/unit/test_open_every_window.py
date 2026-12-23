# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""tools/open_every_window.py (spec 13 S143, repo script): the plan from `commands`, and
the checker's verdicts on a fake program. No program is started."""

import pathlib
import sys

import pytest

TOOLS = pathlib.Path(__file__).resolve().parents[2] / "tools"
sys.path.insert(0, str(TOOLS))
sys.path.insert(0, str(TOOLS / "gremlin_mcp"))

import mcp_ctl_client as ctl  # noqa: E402  # pyright: ignore[reportMissingImports]
import open_every_window as oew  # noqa: E402  # pyright: ignore[reportMissingImports]


class FakeProgram:
    """A scripted program: `opens` maps an id to what window.open does."""

    def __init__(
        self,
        opens: dict,
        qt_lines: dict | None = None,
        ping_ok: bool = True,
        close_lines: list[str] | None = None,
    ) -> None:
        self.opens, self.qt_lines, self.ping_ok = opens, qt_lines or {}, ping_ok
        self.close_lines = close_lines or []
        self.windows = {"Gremlin"}
        self.qt: list[str] = []
        self.calls: list[tuple[str, dict]] = []

    def call(self, name: str, args: dict | None = None) -> object:
        args = args or {}
        self.calls.append((name, args))
        if name == "window.list":
            return [
                {"title": t, "visible": True, "popup": False}
                for t in sorted(self.windows)
            ]
        if name == "window.open":
            action = self.opens[args["id"]]
            if isinstance(action, Exception):
                raise action
            if action:
                self.windows.add(action)
            self.qt += self.qt_lines.get(args["id"], [])
            return {"ran": True}
        if name == "window.close_all":
            self.windows = {"Gremlin"}
            self.qt += self.close_lines
            return {}
        if name == "qt.log":
            after = args.get("after", 0)
            return {"lines": self.qt[after:], "next": len(self.qt), "first": 0}
        if name == "program.ping":
            if not self.ping_ok:
                raise ctl.StoppedAnswering()
            return {}
        raise AssertionError(name)


class Clock:
    def __init__(self) -> None:
        self.now = 0.0

    def __call__(self) -> float:
        return self.now

    def sleep(self, s: float) -> None:
        self.now += s


def _checker(program: FakeProgram, **kw: object) -> oew.Checker:
    clock = Clock()
    return oew.Checker(program, clock=clock, sleep=clock.sleep, **kw)


COMMANDS = {
    "commands": [
        {"id": "tools.options", "text": "Options", "group": "Tools", "window": True},
        {"id": "run.start", "text": "Start", "group": "Run", "window": False},
    ],
    "open_ids": [
        {"id": "page.keyboard", "kind": "page", "args": []},
        {"id": "editor.sensitivity", "kind": "editor", "args": ["device", "binding"]},
    ],
}


def test_plan_lists_window_commands_then_open_ids_and_skips_non_windows() -> None:
    targets = oew.plan(COMMANDS)
    assert [(t.id, t.kind) for t in targets] == [
        ("tools.options", "window"),
        ("page.keyboard", "page"),
        ("editor.sensitivity", "editor"),
    ]
    assert targets[2].args == ["device", "binding"]


def test_plan_reads_the_plain_list_answer_too() -> None:
    assert [t.id for t in oew.plan(COMMANDS["commands"])] == ["tools.options"]


def test_a_window_that_shows_passes_and_is_closed_after() -> None:
    program = FakeProgram({"tools.options": "Options"})
    results = _checker(program).run([oew.Target("tools.options", "window")])
    assert [r.status for r in results] == [oew.OK]
    assert ("window.close_all", {}) in program.calls


def test_a_window_that_never_shows_fails_after_the_bounded_wait() -> None:
    program = FakeProgram({"tools.options": None})
    results = _checker(program, settle_s=1.0).run(
        [oew.Target("tools.options", "window")]
    )
    assert results[0].status == oew.NOT_SHOWN


def test_a_refused_open_id_fails_with_the_code() -> None:
    refusal = ctl.CallError("No id", "not_found")
    results = _checker(FakeProgram({"page.x": refusal})).run(
        [oew.Target("page.x", "page")]
    )
    assert results[0].status == oew.REFUSED and "not_found" in results[0].detail


def test_a_qml_error_in_qt_log_fails_even_when_the_window_shows() -> None:
    program = FakeProgram(
        {"tools.options": "Options"},
        qt_lines={
            "tools.options": ["x qrc:/Options.qml:12: TypeError: Cannot read property"]
        },
    )
    results = _checker(program).run([oew.Target("tools.options", "window")])
    assert results[0].status == oew.QML_ERROR and "Options.qml" in results[0].detail


def test_a_qml_error_written_while_closing_is_blamed_on_that_window() -> None:
    # Fails on the old script: close_all's qt.log lines were dropped by the next
    # check's marker move, and the last target's close was never read.
    program = FakeProgram(
        {"a": "A", "b": "B"}, close_lines=["x Close.qml:3: TypeError: null"]
    )
    results = _checker(program).run(
        [oew.Target("a", "window"), oew.Target("b", "window")]
    )
    assert [r.status for r in results] == [oew.QML_ERROR, oew.QML_ERROR]
    assert all(r.detail.startswith("on close:") for r in results)


def test_an_old_qt_line_before_the_run_is_not_blamed() -> None:
    program = FakeProgram({"page.keyboard": None})
    program.qt = ["old Foo.qml:1: TypeError"]
    assert (
        _checker(program).run([oew.Target("page.keyboard", "page")])[0].status == oew.OK
    )


def test_a_program_that_stops_answering_fails_and_ends_the_run() -> None:
    program = FakeProgram({"a": "A", "b": "B"}, ping_ok=False)
    results = _checker(program).run(
        [oew.Target("a", "window"), oew.Target("b", "window")]
    )
    assert [r.status for r in results] == [oew.NOT_ANSWERING]


def test_ids_that_need_arguments_are_skipped_unless_supplied() -> None:
    program = FakeProgram({"editor.sensitivity": None})
    target = oew.Target("editor.sensitivity", "editor", ["device", "binding"])
    assert _checker(program).run([target])[0].status == oew.SKIPPED
    supplied = {"editor.sensitivity": {"device": "d", "binding": "b"}}
    assert _checker(program, supplied=supplied).run([target])[0].status == oew.OK
    assert (
        "window.open",
        {"id": "editor.sensitivity", "args": {"device": "d", "binding": "b"}},
    ) in program.calls


def test_exit_code_counts_failures_and_strict_counts_skips() -> None:
    ok, skipped, bad = (
        oew.Result("a", "page", oew.OK),
        oew.Result("b", "page", oew.SKIPPED),
        oew.Result("c", "page", oew.NOT_SHOWN),
    )
    assert oew.exit_code([ok, skipped]) == 0
    assert oew.exit_code([ok, skipped], strict=True) == 1
    assert oew.exit_code([ok, bad]) == 1


def test_arg_option_needs_name_equals_value() -> None:
    assert oew.parse_supplied([["id", "device=x=y"]]) == {"id": {"device": "x=y"}}
    with pytest.raises(SystemExit):
        oew.parse_supplied([["id", "device"]])
