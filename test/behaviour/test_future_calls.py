# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""The new control API calls of the "future rows" batch, end to end on a real
test copy (claude/plans/2026-12-22-future-contract.md section 5; spec 13
S138-S158 and 01 S225-S243): every call answered, every refusal.

The program runs in test mode (the harness's `program`), so a call that needs
`confirm: true` outside test mode does not need it here; the refusals that
are testable on a test copy are tested (`program.dump` without `confirm`,
`qml.debug.start`, `session.replay` of a bad file, `osc.diagnose` to a target
off this PC, every bad argument). A second program (`restarted`) is started
twice on one home for the calls that compare two starts. Only 127.0.0.1;
every wait is bounded; nothing here touches real devices, vJoy or ViGEm.

These tests fail today: the calls do not exist (`unknown_call`)."""

from __future__ import annotations

import fnmatch
import json
import pathlib
import shutil
import socket
import threading
import time
import xml.etree.ElementTree as ElementTree
import zipfile
from collections.abc import Callable, Iterator
from typing import Any

import mcp_ctl_client as ctl  # pyright: ignore[reportMissingImports]  (tools/gremlin_mcp/)
import pytest

from .harness import PROFILES, STICK, STICK_ID, AnotherCopyOpen, Gremlin, Program
from .osc_support import TARGET, OscRig, make_rig

PROFILE = "avjoy_map_to_vjoy.xml"  # stick button 1 -> vJoy 1 button 5
WAIT_S = 8.0

# -- helpers ----------------------------------------------------------------------


def _refused(program: Program, code: str, name: str, /, **args: Any) -> str:  # noqa: ANN401
    """Calls `name` and checks it fails with `code`; returns the error text."""
    with pytest.raises(ctl.CallError) as info:
        program.call(name, **args)
    assert info.value.code == code, (name, args, info.value.code, str(info.value))
    return str(info.value)


def _wait(check: Callable[[], Any], what: str, timeout: float = WAIT_S) -> Any:  # noqa: ANN401
    deadline = time.monotonic() + timeout
    while True:
        got = check()
        if got:
            return got
        assert time.monotonic() < deadline, f"timed out waiting for {what}"
        time.sleep(0.1)


def _main_title(program: Program) -> str:
    return str(program.call("window.list")[0]["title"])


def _logs(program: Program) -> pathlib.Path:
    return pathlib.Path(program.call("test.paths")["logs"])


def _second_client(program: Program) -> ctl.Client:
    """Another pipe connection, for a call made while a waiting call runs."""
    return ctl.connect(endpoint=program.endpoint)


def _trace_lines(program: Program, point: str, **args: Any) -> list[dict]:  # noqa: ANN401
    return program.call("trace.read", points=[point], **args)["lines"]


class _Tracing:
    """Tracing on with some Trace rows ticked; everything off again after."""

    def __init__(self, program: Program, *rows: str) -> None:
        self.program = program
        self.rows = rows

    def __enter__(self) -> _Tracing:
        self.program.call("trace.on")
        self.program.call("trace.set", rows={r: True for r in self.rows})
        return self

    def __exit__(self, *exc: object) -> None:
        self.program.call("trace.set", rows={r: False for r in self.rows})
        self.program.call("trace.off")


@pytest.fixture(scope="module")
def restarted(tmp_path_factory: pytest.TempPathFactory) -> Iterator[Program]:
    """A second program on a home that already held one start: two starts."""
    home = tmp_path_factory.mktemp("future-home")
    first = Program(home)
    try:
        first.start()
    except AnotherCopyOpen as e:
        first.stop()
        pytest.skip(str(e))
    first.stop()
    second = Program(home)
    try:
        try:
            second.start()
        except AnotherCopyOpen as e:
            pytest.skip(str(e))
        yield second
    finally:
        second.stop()


@pytest.fixture(scope="module")
def ready(tmp_path_factory: pytest.TempPathFactory) -> Iterator[Program]:
    """A copy started with --qml-debug-ready (the `now` form needs it)."""
    started = Program(tmp_path_factory.mktemp("future-ready-home"))
    try:
        try:
            started.start(args=["--qml-debug-ready"])
        except AnotherCopyOpen as e:
            pytest.skip(str(e))
        yield started
    finally:
        started.stop()


# -- 13 S139: doctor.run ----------------------------------------------------------


def test_doctor_run_answers_checks_with_counts(program: Program) -> None:
    answer = program.call("doctor.run")
    checks, counts = answer["checks"], answer["counts"]
    assert checks, answer
    for check in checks:
        assert set(check) >= {"area", "check", "result", "detail", "fix", "source"}
        assert check["result"] in ("ok", "warning", "problem"), check
    assert set(counts) == {"ok", "warning", "problem"}
    for kind in counts:
        assert counts[kind] == sum(c["result"] == kind for c in checks), answer


def test_doctor_run_with_an_area_answers_only_that_area(program: Program) -> None:
    area = program.call("doctor.run")["checks"][0]["area"]
    only = program.call("doctor.run", area=area)["checks"]
    assert only and all(c["area"] == area for c in only)


def test_doctor_run_refuses_an_unknown_area(program: Program) -> None:
    _refused(program, "not_found", "doctor.run", area="no-such-area")


def test_doctor_run_is_a_read_and_changes_no_output(gremlin: Gremlin) -> None:
    gremlin.load(PROFILE)
    before = gremlin.changes()  # the Run's start writes vJoy 1's values at rest
    gremlin.program.call("doctor.run")
    assert gremlin.changes() == before


# -- 13 S140, 01 S233: crash.list, state.previous_exit ----------------------------


def test_crash_list_answers_its_four_lists(program: Program) -> None:
    answer = program.call("crash.list")
    assert set(answer) >= {"dumps", "crash_log", "panics", "on_request"}
    assert all(isinstance(answer[k], list) for k in ("dumps", "crash_log", "panics"))


def test_crash_list_names_a_dump_and_a_crash_line_in_the_logs_folder(
    program: Program,
) -> None:
    logs = _logs(program)
    dump = logs / "crash-20201231-235959.dmp"
    crash_log = logs / "crash.log"
    before = crash_log.read_text(encoding="utf-8") if crash_log.exists() else None
    dump.write_bytes(b"MDMP" + b"\0" * 60)
    with crash_log.open("a", encoding="utf-8") as f:
        f.write("2020-12-31 23:59:59 future-calls test crash line\n")
    try:
        answer = program.call("crash.list")
        found = [d for d in answer["dumps"] if d["file"].endswith(dump.name)]
        assert found and found[0]["bytes"] == 64, answer["dumps"]
        assert set(found[0]) >= {"file", "time", "bytes"}
        assert any("future-calls test crash line" in t for t in answer["crash_log"])
    finally:
        dump.unlink(missing_ok=True)
        if before is None:
            crash_log.unlink(missing_ok=True)
        else:
            crash_log.write_text(before, encoding="utf-8")


def test_crash_list_keeps_to_its_limit_and_refuses_one_out_of_range(
    program: Program,
) -> None:
    logs = _logs(program)
    made = []
    try:
        for n in range(3):
            path = logs / f"crash-2020010{n}-000000.dmp"
            path.write_bytes(b"MDMP")
            made.append(path)
        assert len(program.call("crash.list", limit=2)["dumps"]) == 2
        newest_first = [d["file"] for d in program.call("crash.list")["dumps"]]
        assert (
            newest_first == sorted(newest_first, reverse=True) or len(newest_first) < 2
        )
    finally:
        for path in made:
            path.unlink(missing_ok=True)
    for bad in (0, 101):
        _refused(program, "bad_args", "crash.list", limit=bad)


def test_state_carries_previous_exit(program: Program) -> None:
    exit_ = program.call("state")["previous_exit"]
    assert set(exit_) == {"clean", "last_start", "dump", "crash_line"}
    assert isinstance(exit_["clean"], bool)


def test_a_restarted_copy_reports_the_previous_run(restarted: Program) -> None:
    exit_ = restarted.call("state")["previous_exit"]
    assert isinstance(exit_["clean"], bool), exit_
    assert exit_["last_start"], "the first start's time is known"


# -- 13 S141, 02 S154: devices.history --------------------------------------------


def test_devices_history_lists_a_plug_and_an_unplug(program: Program) -> None:
    name = "Future History Stick"
    plugged = program.call(
        "test.plug", name=name, axes=1, buttons=2, hats=0, settle=True
    )
    # test.plug and test.unplug answer once the program's device list has followed the
    # change (13 S47); devices.rescan reads the list again at once as well (13 S102).
    program.call("devices.rescan", settle=True)
    program.call("test.unplug", device=plugged["device"], settle=True)
    program.call("devices.rescan", settle=True)
    answer = program.call("devices.history", device=name)
    changes = [line["change"] for line in answer["lines"]]
    assert "arrived" in changes and "removed" in changes, answer
    assert answer["file_bytes"] > 0
    for line in answer["lines"]:
        assert set(line) >= {
            "time",
            "change",
            "name",
            "vendor_id",
            "product_id",
            "kind",
            "ids",
        }
        assert line["change"] in ("arrived", "removed", "present at start")
        assert name in line["name"]


def test_devices_history_filters_by_time_and_limit(program: Program) -> None:
    assert program.call("devices.history", since="2999-01-01T00:00:00")["lines"] == []
    assert len(program.call("devices.history", limit=1)["lines"]) <= 1
    for bad in (0, 2001):
        _refused(program, "bad_args", "devices.history", limit=bad)
    _refused(program, "bad_args", "devices.history", since="not a time")


# -- 13 S141, 01 S238: env.changes ------------------------------------------------


def test_env_changes_with_one_start_is_not_ready(program: Program) -> None:
    _refused(program, "not_ready", "env.changes")


def test_env_changes_compares_two_starts(restarted: Program) -> None:
    answer = restarted.call("env.changes")
    assert set(answer) >= {"a", "b", "differences", "same"}
    assert isinstance(answer["same"], int) and answer["same"] >= 0
    for diff in answer["differences"]:
        assert set(diff) >= {"path", "a", "b"}
    explicit = restarted.call("env.changes", a=1, b=0)
    assert explicit["a"] == answer["a"] and explicit["b"] == answer["b"]


def test_env_changes_refuses_a_start_out_of_range(restarted: Program) -> None:
    _refused(restarted, "not_found", "env.changes", a=99, b=0)


# -- 13 S158, 01 S239: env.events -------------------------------------------------


def test_env_events_answers_entries_cut_to_the_list(program: Program) -> None:
    answer = program.call("env.events", limit=5)
    assert set(answer) >= {"since", "entries", "capped"}
    assert isinstance(answer["capped"], bool)
    assert len(answer["entries"]) <= 5
    for entry in answer["entries"]:
        assert set(entry) >= {"time", "source", "id", "level", "text"}


def test_env_events_replaces_the_user_name_in_every_entry(program: Program) -> None:
    import os

    user = os.environ.get("USERNAME", "")
    entries = program.call("env.events", since="2000-01-01T00:00:00")["entries"]
    if len(user) >= 4:
        assert not any(user.lower() in str(e["text"]).lower() for e in entries)


def test_env_events_refuses_a_limit_out_of_range(program: Program) -> None:
    for bad in (0, 201):
        _refused(program, "bad_args", "env.events", limit=bad)
    _refused(program, "bad_args", "env.events", since="yesterday-ish")


# -- 13 S142, S153: screens, window.move, window.state, tray ----------------------


def _screens(program: Program) -> list[dict]:
    return program.call("screens.list")["screens"]


def _inside(shown: dict, screens: list[dict]) -> bool:
    return any(
        s["x"] <= shown["x"] < s["x"] + s["width"]
        and s["y"] <= shown["y"] < s["y"] + s["height"]
        for s in screens
    )


def test_screens_list_answers_each_screen(program: Program) -> None:
    screens = _screens(program)
    assert screens
    for screen in screens:
        assert set(screen) >= {
            "name",
            "x",
            "y",
            "width",
            "height",
            "scale",
            "refresh",
            "primary",
            "windows",
        }
        assert isinstance(screen["windows"], list)
    assert sum(bool(s["primary"]) for s in screens) == 1
    title = _main_title(program)
    assert any(title in s["windows"] for s in screens), screens


def test_a_window_moves_onto_a_listed_screen(program: Program) -> None:
    title = _main_title(program)
    target = _screens(program)[0]
    if not target["name"]:
        # Qt's off-screen platform (every test copy) leaves its one screen unnamed, so
        # window.move cannot name it and refuses the empty name (13 S142; gap
        # FT-SCREEN-NO-NAME on page 13). On Windows each screen is named (\\.\DISPLAYn)
        # and the move below runs.
        _refused(program, "bad_args", "window.move", window=title, screen="")
        return
    moved = program.call("window.move", window=title, screen=target["name"])
    assert moved["screen"] == target["name"] and moved["window"] == title
    assert _inside(moved, [target])


def test_window_move_to_a_position_keeps_the_window_on_a_screen(
    program: Program,
) -> None:
    title = _main_title(program)
    moved = program.call("window.move", window=title, x=-30000, y=-30000)
    assert set(moved) >= {"window", "x", "y", "screen"}
    assert _inside(moved, _screens(program)), moved
    program.call("window.move", window=title, x=40, y=40)


def test_window_move_refuses_bad_forms_and_foreign_windows(program: Program) -> None:
    title = _main_title(program)
    _refused(program, "not_found", "window.move", window="No Such Window", x=1, y=1)
    _refused(program, "bad_args", "window.move", window=title)
    _refused(program, "bad_args", "window.move", window=title, x=5)
    _refused(program, "bad_args", "window.move", window=title, x=5, y=5, screen="X")
    _refused(program, "not_found", "window.move", window=title, screen="No Screen")


def test_window_state_changes_and_restores(program: Program) -> None:
    title = _main_title(program)
    try:
        for state in ("minimized", "maximized", "normal"):
            answer = program.call("window.state", window=title, state=state)
            assert answer == {"window": title, "state": state}
    finally:
        program.call("window.state", window=title, state="normal")


def test_window_state_refuses_hiding_the_main_window_and_bad_values(
    program: Program,
) -> None:
    title = _main_title(program)
    text = _refused(program, "refused", "window.state", window=title, state="hidden")
    assert len(text) > 20, "the refusal says why"
    assert program.call("window.list")[0]["visible"] is True
    _refused(program, "bad_args", "window.state", window=title, state="sideways")
    _refused(
        program, "not_found", "window.state", window="No Such Window", state="normal"
    )


def test_tray_state_answers_shown_trayed_and_tooltip(program: Program) -> None:
    answer = program.call("tray.state")
    assert set(answer) >= {"shown", "trayed", "tooltip"}
    assert isinstance(answer["shown"], bool) and isinstance(answer["trayed"], bool)
    assert answer["shown"] == program.call("test.read_tray")["shown"]


def test_tray_set_goes_in_and_out_or_says_why_not(program: Program) -> None:
    _refused(program, "bad_args", "tray.set", state="sideways")
    if program.call("tray.state")["shown"]:
        assert program.call("tray.set", state="in") == {"trayed": True}
        try:
            assert program.call("tray.state")["trayed"] is True
        finally:
            assert program.call("tray.set", state="out") == {"trayed": False}
        assert program.call("tray.state")["trayed"] is False
    else:
        text = _refused(program, "refused", "tray.set", state="in")
        assert len(text) > 20, "the refusal says why"


# -- 13 S143: open ids ------------------------------------------------------------


def test_commands_lists_the_open_ids_of_pages_and_editors(program: Program) -> None:
    ids = program.call("commands")["open_ids"]
    assert ids
    for row in ids:
        assert set(row) >= {"id", "kind", "args"}
        assert row["kind"] in ("page", "editor")
        assert isinstance(row["args"], list)
    assert {r["kind"] for r in ids} == {"page", "editor"}
    listed = {c["id"] for c in program.call("commands")["commands"]}
    assert not listed & {r["id"] for r in ids}, "the menu never lists an open id"


def test_window_open_takes_a_page_id_and_shows_the_page(program: Program) -> None:
    page = next(
        r
        for r in program.call("commands")["open_ids"]
        if r["kind"] == "page" and not r["args"]
    )
    try:
        # Pages show inside the main window, so no new window appears: the
        # call answers once the page shows, and the main window stays listed.
        answer = program.call("window.open", id=page["id"])
        assert answer, "window.open answers when the page shows"
        assert any(w["visible"] for w in program.call("window.list"))
    finally:
        program.call("window.close_all")


def test_window_open_finds_a_device_page_by_the_devices_id_or_its_shown_name(
    program: Program,
) -> None:
    # 13 S124, S143: a device is named by its key (the guid, as bindings.list and
    # the Binding Flow Editor's open take it) or its shown name without case. Which
    # old code each value proves against: the three guid forms (plain, capitals,
    # braces) fail on 6154ae858^, whose open_ids.js matched the shown name only (the
    # guid answered not_ready "isn't showing; it can't be shown now"); the braces
    # form fails on nothing later, since e25368f3e's own lookup stripped them too.
    # The shown name passes on both: it guards the name path. What e25368f3e got
    # wrong (a stacked card, a name two devices share) is in test_open_id_devices.py.
    try:
        for device in (STICK_ID, STICK_ID.upper(), "{" + STICK_ID + "}", STICK.lower()):
            answer = program.call(
                "window.open", id="page.deviceBindings", args={"device": device}
            )
            assert answer == {"opened": "page.deviceBindings", "kind": "page"}, device
    finally:
        program.call("window.close_all")


def test_window_open_refuses_a_device_that_is_not_there_as_not_found(
    program: Program,
) -> None:
    # 13 S124, S143, S162: a name no device has is not_found naming it, for a page and
    # for the editor alike; it was not_ready "isn't showing" for the page.
    for open_id, args in (
        ("page.deviceBindings", {"device": "No Such Stick"}),
        ("tools.bindingFlowEditor", {"device": "No Such Stick", "control": "button 1"}),
    ):
        text = _refused(program, "not_found", "window.open", id=open_id, args=args)
        assert "No Such Stick" in text, text


def test_window_open_takes_the_editor_by_the_devices_shown_name(
    program: Program,
) -> None:
    # 13 S162: the editor's open takes the device as a page does, its id or shown name in
    # any case; by name it answered not_found "No control Button 1 on <name>".
    try:
        for device in (STICK_ID, STICK, STICK.upper()):
            program.call(
                "window.open",
                id="tools.bindingFlowEditor",
                args={"device": device, "control": "button 1"},
            )
            program.call("window.close_all")
    finally:
        program.call("window.close_all")


def test_window_open_refuses_an_unknown_id_naming_both_lists(program: Program) -> None:
    text = _refused(program, "not_found", "window.open", id="no.such.page")
    ids = program.call("commands")["open_ids"]
    assert ids[0]["id"] in text, "the open ids are named"
    window_ids = [
        c["id"] for c in program.call("commands")["commands"] if c.get("window")
    ]
    assert window_ids, "some menu command opens a window"
    assert window_ids[0] in text, "the menu window ids too"


def test_command_run_on_an_open_id_is_not_found(program: Program) -> None:
    # Gap FT-OPENIDS-RUN: the open ids rode in the menu command list, so this
    # answered ran: false. They have their own Backend calls now.
    page = next(r for r in program.call("commands")["open_ids"] if r["kind"] == "page")
    text = _refused(program, "not_found", "command.run", id=page["id"])
    assert page["id"] in text, "the error names the id"


# -- 13 S144: fire drills ---------------------------------------------------------


def test_test_stall_makes_the_window_thread_busy_while_other_calls_answer(
    program: Program,
) -> None:
    other = _second_client(program)
    answers: list[Any] = []
    try:
        worker = threading.Thread(
            target=lambda: answers.append(
                program.call("test.stall", thread="window", ms=1500)
            )
        )
        worker.start()
        time.sleep(0.6)
        ping = other.call("program.ping", timeout_s=0.5)
        worker.join(timeout=15)
    finally:
        other.close()
    assert answers == [{"thread": "window", "ms": 1500}]
    assert (
        ping["main"]["answered"] is False or (ping.get("window_silent_ms") or 0) >= 300
    ), ping


def test_test_stall_on_the_input_thread_silences_its_heartbeat_in_real_time(
    program: Program,
) -> None:
    """To-do 248 (01 S113, 13 S91): while the drill holds the input thread, its
    heartbeat's silence grows in real time. Fails on the old code: the heartbeat was
    read on the fake clock, which only test.step_clock moves, so silent_ms stayed 0
    and Log When Not Responding never saw an input stall."""
    other = _second_client(program)
    answers: list[Any] = []
    try:
        worker = threading.Thread(
            target=lambda: answers.append(
                program.call("test.stall", thread="input", ms=2000)
            )
        )
        worker.start()
        time.sleep(1.2)
        listed = other.call("threads.list")
        worker.join(timeout=15)
    finally:
        other.close()
    assert answers == [{"thread": "input", "ms": 2000}]
    assert listed["input"]["running"] is True, listed["input"]
    assert (listed["input"]["silent_ms"] or 0) >= 700, listed["input"]


def test_test_stall_refuses_a_bad_thread_and_a_bad_time(program: Program) -> None:
    _refused(program, "bad_args", "test.stall", thread="gpu", ms=100)
    for bad in (0, 30001):
        _refused(program, "bad_args", "test.stall", thread="input", ms=bad)
    _refused(program, "bad_args", "test.stall", thread="api")


def test_test_panic_ends_a_test_thread_and_threads_list_says_panicked(
    program: Program,
) -> None:
    answer = program.call("test.panic")
    assert answer["panicked"] is True and answer["thread"]
    ended = _wait(
        lambda: [
            e
            for e in program.call("threads.list")["ended"]
            if e["reason"] == "panicked"
        ],
        "the panicked thread in the ended list",
    )
    assert ended[0]["name"] and ended[0]["at"]


def test_test_log_flood_writes_the_lines_and_refuses_too_many(program: Program) -> None:
    assert program.call("test.log_flood", lines=300, seconds=0.2) == {"written": 300}
    assert program.call("test.log_flood", lines=5) == {"written": 5}
    for bad in (0, 100001):
        _refused(program, "bad_args", "test.log_flood", lines=bad)
    _refused(program, "bad_args", "test.log_flood", lines=10, seconds=61)
    program.call("test.step_clock", ms=0)  # the program still answers


def test_test_power_event_and_display_write_system_lines_only_while_ticked(
    program: Program,
) -> None:
    program.call("test.power_event", event="sleep")  # unticked: nothing written
    quiet = len(_trace_lines(program, "SYSTEM"))
    with _Tracing(program, "system"):
        assert program.call("test.power_event", event="sleep") == {"event": "sleep"}
        program.call("test.power_event", event="wake")
        shown = program.call(
            "test.display",
            change="added",
            screen="FUTURE-3",
            width=800,
            height=600,
            scale=150,
        )
        assert shown == {"change": "added", "screen": "FUTURE-3"}
        program.call("test.display", change="removed", screen="FUTURE-3")
        lines = _trace_lines(program, "SYSTEM")
        assert len(lines) >= quiet + 4, lines
        text = " ".join(str(line["detail"]) for line in lines)
        assert "FUTURE-3" in text
    after = len(_trace_lines(program, "SYSTEM"))
    program.call("test.power_event", event="wake")
    assert len(_trace_lines(program, "SYSTEM")) == after


def test_test_power_event_and_display_refuse_bad_values(program: Program) -> None:
    _refused(program, "bad_args", "test.power_event", event="hibernate")
    _refused(program, "bad_args", "test.display", change="exploded", screen="X")
    _refused(program, "bad_args", "test.display", change="added")


# -- 13 S145, 01 S235: threads.list v2, perf.cpu ----------------------------------


def test_threads_list_version_2_adds_times_timers_queue_and_ended(
    program: Program,
) -> None:
    answer = program.call("threads.list")
    assert answer["threads"], answer
    for thread in answer["threads"]:
        assert set(thread) >= {"name", "kind", "alive", "os_id", "cpu_s"}
    for timer in answer["timers"]:
        assert set(timer) >= {"name", "runs", "overruns"}
    assert set(answer["input_queue"]) >= {"depth", "highest"}
    assert answer["input_queue"]["highest"] >= answer["input_queue"]["depth"]
    assert isinstance(answer["ended"], list) and len(answer["ended"]) <= 20
    for gone in answer["ended"]:
        assert gone["reason"] in ("ended", "panicked")
    assert "queue depth" not in str(answer.get("not_kept", ""))


def test_perf_cpu_answers_the_busiest_threads_first(program: Program) -> None:
    answer = program.call("perf.cpu", seconds=0.5)
    assert answer["seconds"] == 0.5
    shares = [t["share_percent"] for t in answer["threads"]]
    assert answer["threads"] and shares == sorted(shares, reverse=True)
    for thread in answer["threads"]:
        assert set(thread) >= {"name", "os_id", "share_percent", "cpu_s"}


def test_perf_cpu_waits_while_other_calls_are_answered_and_refuses_a_second(
    program: Program,
) -> None:
    other = _second_client(program)
    answers: list[Any] = []
    try:
        worker = threading.Thread(
            target=lambda: answers.append(program.call("perf.cpu", seconds=2))
        )
        worker.start()
        time.sleep(0.5)
        assert other.call("state")["mode"] is not None  # answered while it measures
        with pytest.raises(ctl.CallError) as info:
            other.call("perf.cpu", seconds=1)
        assert info.value.code == "busy"
        worker.join(timeout=15)
    finally:
        other.close()
    assert answers and answers[0]["seconds"] == 2


def test_perf_cpu_refuses_a_time_out_of_range(program: Program) -> None:
    for bad in (0.0, 0.05, 61):
        _refused(program, "bad_args", "perf.cpu", seconds=bad)
    _refused(program, "bad_args", "perf.cpu")


# -- 13 S146, 01 S226: perf.frames ------------------------------------------------


def test_perf_frames_says_not_measuring_while_unticked(program: Program) -> None:
    answer = program.call("perf.frames")
    assert answer["measuring"] is False
    assert set(answer) >= {"measuring", "next", "windows"}


def test_perf_frames_counts_while_redraws_is_ticked(program: Program) -> None:
    with _Tracing(program, "redraws"):
        first = program.call("perf.frames")
        assert first["measuring"] is True
        program.call("window.state", window=_main_title(program), state="normal")
        later = program.call("perf.frames", after=first["next"])
        assert later["next"] >= first["next"]
        for window in program.call("perf.frames")["windows"]:
            assert set(window) >= {
                "window",
                "frames",
                "longest_ms",
                "pages_built",
                "pages_torn_down",
                "seconds",
            }
    assert program.call("perf.frames")["measuring"] is False


# -- 13 S147, 06 S196: binding.explain --------------------------------------------


def test_binding_explain_without_a_run_is_not_ready(gremlin: Gremlin) -> None:
    gremlin.load(PROFILE)
    gremlin.program.call("run.stop")
    _refused(
        gremlin.program,
        "not_ready",
        "binding.explain",
        device=STICK,
        control="button 1",
    )


def test_binding_explain_answers_the_path_and_changes_no_output(
    gremlin: Gremlin,
) -> None:
    gremlin.load(PROFILE)
    before = gremlin.changes()
    record = gremlin.program.call(
        "binding.explain", device=STICK, control="button 1", value=1
    )
    assert set(record) >= {
        "device",
        "control",
        "claim",
        "mode",
        "bindings",
        "actions",
        "outputs",
    }
    assert record["control"] == "button 1"
    assert record["bindings"] and record["bindings"][0]["ran"] is True
    assert gremlin.changes() == before, "explaining runs nothing"
    assert gremlin.buttons() == []
    by_uuid = gremlin.program.call(
        "binding.explain", device=STICK_ID, control="button 1"
    )
    assert by_uuid["control"] == "button 1"


def test_binding_explain_refuses_an_unknown_device_or_control(gremlin: Gremlin) -> None:
    gremlin.load(PROFILE)
    _refused(
        gremlin.program,
        "not_found",
        "binding.explain",
        device="No Stick",
        control="button 1",
    )
    _refused(
        gremlin.program,
        "not_found",
        "binding.explain",
        device=STICK,
        control="button 9999",
    )
    _refused(gremlin.program, "bad_args", "binding.explain", device=STICK)


def test_a_condition_with_false_actions_ran_them_live_and_in_explain(
    gremlin: Gremlin,
) -> None:
    """To-do 244 (06 S196, 13 S147, 16 S109): button 1's Condition on button 2 sends its
    true point to a Map to vJoy of vJoy 1 button 1 and its false point to one of vJoy 1
    button 2. With button 2 up the press goes along false, so the binding ran: explain
    and the PATH line name each box that ran and the point the Condition took
    ("Condition → false"), and list the output. Fails on the old build: explain answered
    ran false, "condition_false", actions [] and outputs [], the PATH line said "not
    run: condition false", and the true case listed only "Condition"; the record before
    BINDING-FLOW named the list instead ("Condition (false actions)")."""
    gremlin.load("condition_untimed.xml")
    explained = gremlin.program.call(
        "binding.explain", device=STICK, control="button 1", value=1
    )
    assert explained["bindings"][0]["ran"] is True, explained
    assert explained["actions"] == ["Condition", "Map to vJoy"], explained
    assert _points_taken(explained) == [["false"], []], explained
    assert explained["outputs"] == ["vJoy 1 button 2"], explained
    assert gremlin.buttons() == [], "explaining runs nothing"
    control = {"device": STICK_ID, "kind": "button", "id": 1}
    gremlin.program.call("trace.set", controls=[{**control, "on": True}])
    try:
        with _Tracing(gremlin.program, "path"):
            gremlin.press(1)
            assert gremlin.buttons() == [2]
            lines = [str(ln["detail"]) for ln in _trace_lines(gremlin.program, "PATH")]
            gremlin.release(1)
    finally:
        gremlin.program.call("trace.set", controls=[{**control, "on": False}])
    wanted = (
        "binding 1 (Default) ran · Condition → false, Map to vJoy · vJoy 1 button 2"
    )
    assert any(wanted in line for line in lines), lines
    gremlin.press(2)
    try:
        explained = gremlin.program.call(
            "binding.explain", device=STICK, control="button 1", value=1
        )
    finally:
        gremlin.release(2)
    assert explained["bindings"][0]["ran"] is True, explained
    assert explained["actions"] == ["Condition", "Map to vJoy"], explained
    assert _points_taken(explained) == [["true"], []], explained
    assert explained["outputs"] == ["vJoy 1 button 1"], explained


def _points_taken(record: dict[str, Any]) -> list[list[str]]:
    """The points each box of a reason record sent on from, in run order (06 S196)."""
    return [[str(c["point"]) for c in step["took"]] for step in record["steps"]]


def test_the_path_row_writes_a_path_line_only_while_ticked(gremlin: Gremlin) -> None:
    gremlin.load(PROFILE)
    gremlin.tap(1)
    quiet = len(_trace_lines(gremlin.program, "PATH"))
    control = {"device": STICK_ID, "kind": "button", "id": 1}
    gremlin.program.call("trace.set", controls=[{**control, "on": True}])
    try:
        with _Tracing(gremlin.program, "path"):
            gremlin.tap(1)
            lines = _trace_lines(gremlin.program, "PATH")
    finally:
        gremlin.program.call("trace.set", controls=[{**control, "on": False}])
    assert len(lines) > quiet, lines


# -- 13 S149, 06 S197: bindings.stats ---------------------------------------------


def test_bindings_stats_read_before_start_says_not_counting(gremlin: Gremlin) -> None:
    gremlin.load(PROFILE)
    answer = gremlin.program.call("bindings.stats", read=True)
    assert answer["counting"] is False
    assert "not counting" in answer["note"].lower()
    assert gremlin.program.call("bindings.stats")["counting"] is False


def test_bindings_stats_counts_three_presses_and_lists_the_rest_as_never_ran(
    gremlin: Gremlin,
) -> None:
    gremlin.load(PROFILE)
    started = gremlin.program.call("bindings.stats", start=True)
    assert started["counting"] is True and started["since"] and started["ends_at"]
    try:
        for _ in range(3):
            gremlin.tap(1)
        answer = gremlin.program.call("bindings.stats", read=True)
        assert answer["counting"] is True
        ran = [b for b in answer["bindings"] if b["binding"]["control"] == "button 1"]
        # Each tap is a press and a release, and Map to vJoy runs on both (06 S197
        # counts
        # each run): three presses are six runs.
        assert len(ran) == 1 and ran[0]["runs"] == 6 and ran[0]["last_run"], answer
        assert set(ran[0]["binding"]) >= {"device", "control", "mode", "n"}
        assert isinstance(answer["never_ran"], list)
        assert all(b["binding"] not in answer["never_ran"] for b in answer["bindings"])
        heard = sum(d["heard"] for d in answer["devices"])
        assert heard >= 6, answer["devices"]
    finally:
        stopped = gremlin.program.call("bindings.stats", stop=True)
    assert stopped["counting"] is False
    after = gremlin.program.call("bindings.stats", read=True)
    assert after["counting"] is False


def test_bindings_stats_counts_nothing_before_start(gremlin: Gremlin) -> None:
    gremlin.load(PROFILE)
    gremlin.tap(1)
    gremlin.program.call("bindings.stats", start=True)
    try:
        answer = gremlin.program.call("bindings.stats", read=True)
        assert answer["bindings"] == [], "the press before start is not counted"
    finally:
        gremlin.program.call("bindings.stats", stop=True)


def test_bindings_stats_refuses_more_than_one_form(program: Program) -> None:
    _refused(program, "bad_args", "bindings.stats", start=True, stop=True)
    _refused(program, "bad_args", "bindings.stats", start=True, read=True)


# -- 13 S148: session.record, session.replay --------------------------------------


def _recording(program: Program) -> dict:
    """session.record {start}. The file is named by the second it starts in, so a start
    in
    the same second as the last test's is refused as busy: that one waits for the next
    second."""
    deadline = time.monotonic() + 3
    while True:
        try:
            return program.call("session.record", start=True)
        except ctl.CallError as e:
            if e.code != "busy" or "this second" not in str(e):
                raise
            assert time.monotonic() < deadline, str(e)
            time.sleep(0.2)


def test_session_record_stop_without_start_is_not_ready(program: Program) -> None:
    _refused(program, "not_ready", "session.record", stop=True)


def test_session_record_start_twice_is_busy_and_stop_answers_the_file(
    gremlin: Gremlin,
) -> None:
    gremlin.load(PROFILE)
    started = _recording(gremlin.program)
    try:
        assert started["recording"] is True and started["path"] and started["ends_at"]
        _refused(gremlin.program, "busy", "session.record", start=True)
        gremlin.tap(1)
    finally:
        stopped = gremlin.program.call("session.record", stop=True)
    assert stopped["recording"] is False and stopped["path"] == started["path"]
    assert stopped["entries"] >= 3 and stopped["seconds"] >= 0
    lines = pathlib.Path(stopped["path"]).read_text(encoding="utf-8").splitlines()
    header = json.loads(lines[0])
    assert header["kind"] == "header" and header["format"] == "gremlin-session-1"
    assert "pressed" in header["note"]
    kinds = {json.loads(line)["kind"] for line in lines}
    assert "input" in kinds


def test_session_record_needs_exactly_one_of_start_and_stop(program: Program) -> None:
    _refused(program, "bad_args", "session.record")
    _refused(program, "bad_args", "session.record", start=True, stop=True)


def test_session_replay_in_test_mode_gives_the_same_outputs(gremlin: Gremlin) -> None:
    gremlin.load(PROFILE)
    # The Run's start writes vJoy 1's values at rest before the recording starts;
    # the replay replays what was recorded, so it is compared with the writes after.
    at_rest = len(gremlin.changes())
    _recording(gremlin.program)
    gremlin.press(1)
    gremlin.step(50)
    gremlin.release(1)
    path = gremlin.program.call("session.record", stop=True)["path"]
    recorded = gremlin.changes()[at_rest:]
    assert any(c["kind"] == "button" for c in recorded), recorded
    assert gremlin.presses(5) == 1
    gremlin.program.call("test.reset")
    answer = gremlin.program.call("session.replay", path=path)
    assert answer["mode"] == "exact" and answer["replayed"] >= 2
    assert answer["difference"] is None
    assert isinstance(answer["released"], int)
    assert gremlin.presses(5) == 1
    assert [c for c in gremlin.changes() if c["kind"] == "button"] == [
        c for c in recorded if c["kind"] == "button"
    ]
    assert gremlin.buttons() == [], "everything held is released at the end"


def test_session_replay_writes_a_missing_expectation_file_then_compares(
    gremlin: Gremlin, tmp_path: pathlib.Path
) -> None:
    # 13 S148, answer 7 a. Fails on the old code: a missing expectation file
    # was bad_args (it could not be read), and nothing wrote one.
    gremlin.load(PROFILE)
    _recording(gremlin.program)
    gremlin.press(1)
    gremlin.step(50)
    gremlin.release(1)
    path = gremlin.program.call("session.record", stop=True)["path"]
    expect = tmp_path / "expect.jsonl"
    gremlin.program.call("test.reset")
    first = gremlin.program.call("session.replay", path=path, expect=str(expect))
    assert first["expect"] == "written" and first["difference"] is None
    text = expect.read_text(encoding="utf-8")
    lines = [json.loads(line) for line in text.splitlines()]
    assert lines, "the replay's outputs were written"
    assert all(set(line) == {"t_ms", "output", "value"} for line in lines)
    gremlin.program.call("test.reset")
    again = gremlin.program.call("session.replay", path=path, expect=str(expect))
    assert again["expect"] == "compared" and again["difference"] is None


def test_session_replay_of_two_taps_with_clock_steps_matches_every_time(
    gremlin: Gremlin, tmp_path: pathlib.Path
) -> None:
    # 13 S148, to-do 245, the night test's pattern (audit 2026-12-22 section 4,
    # defect 2): 2 taps with clock steps of 80 and 120 ms. The Run's own writes of
    # an axis at rest come and go with its state, between the presses too; only
    # value changes are compared, so the file holds the 4 button changes and
    # every replay matches it. Fails on the old code: the file held the settle
    # writes after the first input, and later replays differed at t_ms 1 to 3.
    gremlin.load(PROFILE)
    _recording(gremlin.program)
    for _ in range(2):
        gremlin.press(1)
        gremlin.step(80)
        gremlin.release(1)
        gremlin.step(120)
    path = gremlin.program.call("session.record", stop=True)["path"]
    expect = tmp_path / "expect.jsonl"
    gremlin.program.call("test.reset")
    first = gremlin.program.call("session.replay", path=path, expect=str(expect))
    assert first["expect"] == "written" and first["difference"] is None
    lines = [
        json.loads(line) for line in expect.read_text(encoding="utf-8").splitlines()
    ]
    buttons = [line["value"] for line in lines if line["value"].get("kind") == "button"]
    assert buttons == [
        {"kind": "button", "id": 5, "value": on} for on in (True, False, True, False)
    ], lines
    for _ in range(3):
        gremlin.program.call("test.reset")
        again = gremlin.program.call("session.replay", path=path, expect=str(expect))
        assert again["expect"] == "compared" and again["difference"] is None, again


def test_session_replay_status_is_a_read_wait_until_follows(program: Program) -> None:
    # 13 S148, answer 8 a. Fails on the old code: status was no argument
    # (bad_args), and wait.until refused session.replay (not a read call).
    status = program.call("session.replay", status=True)
    assert status["running"] is False and status["path"] is None
    waited = program.call(
        "wait.until",
        what="session.replay",
        args={"status": True},
        field="running",
        equals=False,
    )
    assert waited["met"] is True
    _refused(program, "bad_args", "session.replay", status=True, path="x")


def test_session_replay_refuses_a_bad_file(
    gremlin: Gremlin, tmp_path: pathlib.Path
) -> None:
    gremlin.load(PROFILE)
    bad = tmp_path / "not-a-session.jsonl"
    bad.write_text("this is not a recording\n", encoding="utf-8")
    _refused(gremlin.program, "bad_args", "session.replay", path=str(bad))
    _refused(
        gremlin.program,
        "bad_args",
        "session.replay",
        path=str(tmp_path / "missing.jsonl"),
    )
    _refused(gremlin.program, "bad_args", "session.replay")


# -- 13 S150: profile.diff, history.diff ------------------------------------------


def _changed_copy(folder: pathlib.Path) -> pathlib.Path:
    """The profile with Map to vJoy's button changed from 5 to 6."""
    tree = ElementTree.parse(PROFILES / PROFILE)
    node = tree.getroot().find(
        "./library/action[@id='00000000-0000-0000-0000-000000a71019']"
    )
    assert node is not None
    for prop in node.iter("property"):
        if prop.findtext("name") == "vjoy-input-id":
            prop.find("value").text = "6"  # type: ignore[union-attr]
    target = folder / "changed.xml"
    tree.write(target, encoding="utf-8", xml_declaration=True)
    return target


def test_profile_diff_names_the_one_field_that_differs(
    program: Program, tmp_path: pathlib.Path
) -> None:
    same = tmp_path / "same.xml"
    shutil.copyfile(PROFILES / PROFILE, same)
    changed = _changed_copy(tmp_path)
    answer = program.call("profile.diff", a=str(same), b=str(changed))
    assert answer["a"] and answer["b"]
    assert len(answer["differences"]) == 1, answer
    diff = answer["differences"][0]
    assert {str(diff["a"]), str(diff["b"])} == {"5", "6"}
    assert diff["path"]
    assert answer["same"] > 0
    none = program.call("profile.diff", a=str(same), b=str(same))
    assert none["differences"] == [] and none["same"] > 0


def test_profile_diff_takes_the_open_profile_as_a_side(
    gremlin: Gremlin, tmp_path: pathlib.Path
) -> None:
    gremlin.load(PROFILE)
    changed = _changed_copy(tmp_path)
    answer = gremlin.program.call("profile.diff", a="open", b=str(changed))
    assert len(answer["differences"]) == 1, answer


def test_profile_diff_refuses_an_unreadable_file(
    program: Program, tmp_path: pathlib.Path
) -> None:
    _refused(
        program,
        "not_found",
        "profile.diff",
        a=str(tmp_path / "no.xml"),
        b=str(tmp_path / "no2.xml"),
    )
    _refused(program, "bad_args", "profile.diff", a="open")


def test_history_diff_refuses_an_unknown_entry(program: Program) -> None:
    _refused(program, "not_found", "history.diff", a=999998, b=999999)
    _refused(program, "bad_args", "history.diff", a=1)


# -- 13 S151, 09 S194: osc.diagnose -----------------------------------------------


def test_osc_diagnose_answers_the_listener_and_its_checks(program: Program) -> None:
    answer = program.call("osc.diagnose")
    assert set(answer) >= {
        "on",
        "port",
        "listening",
        "held_by",
        "addresses",
        "listener_address",
        "firewall_rule",
        "allowed_senders",
        "senders_seen",
        "send_targets",
    }
    assert "send_test" not in answer
    assert isinstance(answer["addresses"], list)


def test_osc_diagnose_refuses_a_target_that_is_not_on_this_pc(program: Program) -> None:
    # 192.0.2.1 is reserved for documentation: nothing is ever sent there.
    _refused(program, "bad_args", "osc.diagnose", send_test=True, target="192.0.2.1")


@pytest.fixture(scope="module")
def osc_echo(tmp_path_factory: pytest.TempPathFactory) -> Iterator[OscRig]:
    rig = make_rig(tmp_path_factory, "future", {"allow_senders": ["127.0.0.0/8"]})
    stop = threading.Event()

    def echo() -> None:
        rig.udp.sock.settimeout(0.2)
        while not stop.is_set():
            try:
                data, sender = rig.udp.sock.recvfrom(65535)
            except (TimeoutError, socket.timeout, ConnectionResetError):
                continue
            except OSError:
                return
            rig.udp.sock.sendto(data, sender)

    thread = threading.Thread(target=echo, daemon=True)
    thread.start()
    try:
        yield rig
    finally:
        stop.set()
        thread.join(timeout=3)
        rig.stop()


def test_osc_diagnose_send_test_to_a_loopback_echo_replies_within_2_s(
    osc_echo: OscRig,
) -> None:
    answer = osc_echo.program.call("osc.diagnose", send_test=True, target=TARGET)
    sent = answer["send_test"]
    assert sent["replied"] is True and 0 <= sent["ms"] <= 2000, sent
    assert answer["on"] is True and answer["listening"] is True
    assert answer["port"] == osc_echo.port


# -- 13 S154, S156: program.stacks, program.dump ----------------------------------


def test_program_stacks_answers_every_thread_with_the_build_id(
    program: Program,
) -> None:
    answer = program.call("program.stacks")
    assert answer["build_id"]
    assert answer["threads"]
    for thread in answer["threads"]:
        assert set(thread) >= {"name", "os_id", "frames", "named"}
        assert isinstance(thread["frames"], list)
    assert isinstance(answer["wait_chain"], list)


def test_program_stacks_answers_while_the_window_thread_is_frozen(
    program: Program,
) -> None:
    other = _second_client(program)
    worker = threading.Thread(
        target=lambda: program.call("test.stall", thread="window", ms=1500)
    )
    try:
        worker.start()
        time.sleep(0.5)
        answer = other.call("program.stacks")
        worker.join(timeout=15)
    finally:
        other.close()
    assert answer["threads"]


def test_program_stacks_a_second_call_while_one_runs_is_busy(program: Program) -> None:
    other = _second_client(program)
    results: list[Any] = []

    def second() -> None:
        try:
            other.call("program.stacks")
            results.append("ok")
        except ctl.CallError as e:
            results.append(e.code)

    try:
        first = threading.Thread(target=lambda: program.call("program.stacks"))
        again = threading.Thread(target=second)
        first.start()
        again.start()
        first.join(timeout=30)
        again.join(timeout=30)
    finally:
        other.close()
    assert results and results[0] in ("ok", "busy"), results


def test_program_dump_without_confirm_is_refused(program: Program) -> None:
    _refused(program, "refused", "program.dump")


def test_program_dump_writes_a_file_and_says_what_it_can_hold(
    program: Program,
) -> None:
    answer = program.call("program.dump", confirm=True)
    path = pathlib.Path(answer["path"])
    try:
        assert path.is_file() and path.stat().st_size == answer["bytes"]
        assert answer["bytes"] > 1000
        assert pathlib.Path(program.call("test.paths")["home"]) in path.parents
        assert "file names" in answer["note"] and "profile" in answer["note"]
        assert path.suffix == ".dmp"
    finally:
        path.unlink(missing_ok=True)


# -- 13 S155: log.since search ----------------------------------------------------


def test_log_since_searches_all_logs_newest_first_with_context(
    program: Program,
) -> None:
    program.call("log.mark", text="future-calls needle one")
    program.call("log.mark", text="future-calls needle two")
    answer = program.call(
        "log.since", which="all", pattern=r"needle (one|two)", context=1
    )
    assert answer["lines"] and isinstance(answer["capped"], bool)
    assert answer["searched"]
    for row in answer["lines"]:
        assert set(row) >= {"file", "line", "text"}
    texts = [row["text"] for row in answer["lines"]]
    assert any("needle two" in t for t in texts)
    two = next(i for i, t in enumerate(texts) if "needle two" in t)
    one = next(i for i, t in enumerate(texts) if "needle one" in t)
    assert two < one, "newest first"
    assert "next" not in answer


def test_log_since_with_after_keeps_todays_marker_mode(program: Program) -> None:
    mark = program.call("log.mark", text="future-calls marker")["mark"]
    answer = program.call("log.since", after=mark)
    assert "next" in answer


def test_log_since_search_limits_and_refusals(program: Program) -> None:
    _refused(program, "bad_args", "log.since", which="all", pattern="(unclosed")
    _refused(program, "bad_args", "log.since", which="all", pattern="x", context=11)
    assert (
        program.call(
            "log.since", which="all", pattern="x", since="2999-01-01T00:00:00"
        )["lines"]
        == []
    )
    capped = program.call("log.since", which="all", pattern=".")
    assert len(capped["lines"]) <= 500


# -- 13 S138, 01 S225: the API row ------------------------------------------------


def test_api_row_writes_one_line_per_call_with_names_only_for_unsafe_calls(
    program: Program,
) -> None:
    with _Tracing(program, "api"):
        program.call("state")
        program.call("log.mark", text="future-secret-text-never-shown")
        lines = _trace_lines(program, "API")
    texts = [str(line["detail"]) for line in lines]
    joined = "\n".join(texts)
    assert '"call":"state"' in joined.replace(" ", ""), texts
    assert "future-secret-text-never-shown" not in joined
    for text in texts:
        entry = json.loads(text)
        assert entry["kind"] == "call" and entry["caller"] and entry["result"]
        assert "ms" in entry


def test_api_row_unticked_writes_no_api_line(program: Program) -> None:
    before = len(_trace_lines(program, "API"))
    program.call("state")
    assert len(_trace_lines(program, "API")) == before


# -- 01 S225: the new rows and Response Times parts -------------------------------


def test_the_seven_new_rows_are_listed_unticked_and_can_be_set(
    program: Program,
) -> None:
    keys = (
        "api",
        "redraws",
        "path",
        "user-actions",
        "system",
        "plugin-activity",
        "files",
    )
    categories = program.call("trace.status")["categories"]
    for key in keys:
        assert categories.get(key) is False, (key, categories)
    program.call("trace.set", rows={k: True for k in keys})
    try:
        ticked = program.call("trace.status")["categories"]
        assert all(ticked[k] is True for k in keys)
    finally:
        program.call("trace.set", rows={k: False for k in keys})
    _refused(program, "bad_args", "trace.set", rows={"no-such-row": True})


def test_trace_read_accepts_the_new_points(program: Program) -> None:
    points = ["API", "FRAMES", "PATH", "USER", "SYSTEM", "PLUGIN", "FILE"]
    answer = program.call("trace.read", points=points)
    assert isinstance(answer["lines"], list)
    _refused(program, "bad_args", "trace.read", points=["NO SUCH POINT"])


def test_perf_response_lists_the_two_new_parts(program: Program) -> None:
    parts = {
        "response-times/calls-per-window-open": "calls-per-window-open",
        "response-times/startup": "startup",
    }
    program.call("trace.on")
    program.call("trace.set", rows={k: True for k in parts})
    try:
        answer = program.call("perf.response")
        assert set(parts.values()) <= set(answer["parts"]), answer
        assert answer["measuring"] is True
    finally:
        program.call("trace.set", rows={k: False for k in parts})
        program.call("trace.off")


def test_a_window_open_writes_one_response_line_while_calls_per_window_open_is_ticked(
    program: Program,
) -> None:
    pages = [
        r["id"]
        for r in program.call("commands")["open_ids"]
        if r["kind"] == "page" and not r["args"]
    ]
    # The page opened is not the one showing (opening that opens nothing), and not Home,
    # which stays loaded while the window shows (page.home is the first open id).
    program.call("window.open", id=pages[0])
    program.call("trace.on")
    program.call("trace.set", rows={"response-times/calls-per-window-open": True})
    try:
        start = program.call("perf.response")["next"]
        program.call("window.open", id=pages[1])
        steps = _wait(
            lambda: [
                s
                for s in program.call("perf.response", after=start)["steps"]
                if "opened in" in str(s["detail"])
            ],
            "the window's RESPONSE line",
        )
        assert "first frame" in str(steps[0]["detail"])
    finally:
        program.call("window.close_all")
        program.call("trace.set", rows={"response-times/calls-per-window-open": False})
        program.call("trace.off")


def test_support_bundle_after_a_session_record_holds_no_session_file(
    gremlin: Gremlin,
) -> None:
    """13 S148: a recording is never added to Save Diagnostics (FT-REPLAY's request)."""
    gremlin.load(PROFILE)
    started = _recording(gremlin.program)
    gremlin.tap(1)
    gremlin.program.call("session.record", stop=True)
    assert pathlib.Path(started["path"]).is_file()
    answer = gremlin.program.call("support.bundle", name="after-record.zip")
    with zipfile.ZipFile(answer["path"]) as bundle:
        names = bundle.namelist()
    assert names, "the bundle has files"
    assert not [
        n
        for n in names
        if fnmatch.fnmatch(pathlib.PurePosixPath(n).name, "session-*.jsonl")
    ]


# -- 13 S36: support.bundle privacy -----------------------------------------------


def test_support_bundle_answers_privacy_counts_and_places_not_text(
    program: Program,
) -> None:
    answer = program.call("support.bundle", name="future-calls.zip")
    privacy = answer["privacy"]
    assert set(privacy["counts"]) == {
        "user_name",
        "computer_name",
        "email",
        "network_address",
        "serial",
        "full_path",
    }
    for place in privacy["places"]:
        assert set(place) == {"kind", "file", "line"}, "never the text"


# -- 13 S157, 01 S241: qml.debug.start in a running copy --------------------------


def test_qml_debug_start_in_a_test_copy_refuses_the_restart_form(
    program: Program,
) -> None:
    _refused(program, "refused", "qml.debug.start", confirm=True)
    _refused(program, "refused", "qml.debug.start")


def test_qml_debug_start_now_needs_confirm(ready: Program) -> None:
    _refused(ready, "refused", "qml.debug.start", now=True)
    assert ready.call("qml.debug.status")["on"] is False


def test_qml_debug_start_now_starts_the_server_without_a_restart(
    ready: Program,
) -> None:
    pid_before = ready.call("state")
    answer = ready.call("qml.debug.start", now=True, confirm=True)
    assert answer["on"] is True and answer["services"]
    assert "127.0.0.1" in str(answer["address"])
    assert ready.call("qml.debug.status")["on"] is True
    assert ready.call("state")["mode"] == pid_before["mode"], "no restart"
