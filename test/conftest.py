# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

from __future__ import annotations

import os
import pathlib
import sys
import threading
import time
from collections.abc import Iterator
from typing import IO

import pytest

# Tests never put a window on the user's screen: pytest-qt's qapp and every
# window a test opens stay off-screen.
os.environ["QT_QPA_PLATFORM"] = "offscreen"
# Nor reach the network (the programs tests start inherit it): the update
# check is off. HTTPS_PROXY doesn't stop Qt's network calls.
os.environ["GREMLIN_OFFLINE"] = "1"
# Tests are running (D-03-DEVICE-FOLDERS): the program's start shows no
# message box that would wait for a click. Programs tests start inherit it.
os.environ["GREMLIN_TESTS"] = "1"
# A program a test starts prints every thread's stack if it crashes in
# native code (access violation), so the failure explains itself.
os.environ.setdefault("PYTHONFAULTHANDLER", "1")
# Qt's messages go to the error stream even with no console, where the
# CROSS-THREAD-TIMER check reads them.
os.environ.setdefault("QT_FORCE_STDERR_LOGGING", "1")
os.environ.setdefault(
    "QT_QPA_FONTDIR", os.path.join(os.environ.get("WINDIR", "C:/Windows"), "Fonts")
)

# By their folders: as a plain module (pytest -p conftest), "test" is Python's own.
sys.path.insert(0, str(pathlib.Path(__file__).parent))
# The one Python control-pipe client lives with the MCP server (tests import tools).
sys.path.insert(0, str(pathlib.Path(__file__).resolve().parents[1] / "tools" / "gremlin_mcp"))

# Hang tracing for the Python programs tests start (test/hang_trace/sitecustomize.py):
# one that stalls or runs longer than this prints every thread's stack and
# ends, and one whose main code has ended doesn't wait for its threads. Below the
# shortest timeout a test gives such a program (60 s), so the stacks arrive
# before the test gives up. Tests in this process: stall detection below.
os.environ.setdefault("GREMLIN_TEST_HANG_LIMIT", "50")
_HANG_TRACE = str(pathlib.Path(__file__).parent / "hang_trace")
if _HANG_TRACE not in os.environ.get("PYTHONPATH", "").split(os.pathsep):
    os.environ["PYTHONPATH"] = os.pathsep.join(
        p for p in (_HANG_TRACE, os.environ.get("PYTHONPATH", "")) if p
    )
sys.path.insert(0, _HANG_TRACE)
import stall_watch  # noqa: E402  # pyright: ignore[reportMissingImports]



def pytest_collection_modifyitems(
    session: pytest.Session, config: pytest.Config, items: list[pytest.Item]
) -> None:
    """Shuffles the run when --random-order is given."""
    _shuffle(config, items)


# | Random test order (off by default): --random-order shuffles with a new
# | seed, --random-seed=N (or GREMLIN_TEST_SEED=N with --random-order) with
# | that one. The seed is in the header, so a run can be repeated. Files are
# | shuffled, then the tests inside each file: a file's fixtures are still
# | set up once.


def pytest_addoption(parser: pytest.Parser) -> None:
    group = parser.getgroup("gremlin", "Gremlin-Platforms test options")
    group.addoption(
        "--random-order",
        action="store_true",
        default=False,
        help="Run the tests in a random order (seed in the header).",
    )
    group.addoption(
        "--random-seed",
        type=int,
        default=None,
        help="Run the tests in the random order of this seed (implies --random-order).",
    )


def _order_seed(config: pytest.Config) -> int | None:
    """The shuffle seed, or None when the order isn't shuffled."""
    seed = config.getoption("--random-seed", None)
    if seed is None and not config.getoption("--random-order", False):
        return None
    if seed is None:
        try:
            seed = int(os.environ.get("GREMLIN_TEST_SEED", ""))
        except ValueError:
            import random

            seed = random.randrange(1, 1_000_000)
    return int(seed)


_ORDER_SEED = pytest.StashKey[int | None]()


def _shuffle(config: pytest.Config, items: list[pytest.Item]) -> None:
    if _ORDER_SEED not in config.stash:
        config.stash[_ORDER_SEED] = _order_seed(config)
    seed = config.stash[_ORDER_SEED]
    if seed is None:
        return
    import random

    rng = random.Random(seed)
    files: dict[str, list[pytest.Item]] = {}
    for item in items:
        files.setdefault(str(item.path), []).append(item)
    order = list(files)
    rng.shuffle(order)
    shuffled: list[pytest.Item] = []
    for name in order:
        tests = files[name]
        rng.shuffle(tests)
        shuffled.extend(tests)
    items[:] = shuffled


def pytest_report_header(config: pytest.Config) -> str | None:
    if _ORDER_SEED not in config.stash:
        config.stash[_ORDER_SEED] = _order_seed(config)
    seed = config.stash[_ORDER_SEED]
    if seed is None:
        return None
    return f"random order: seed {seed} (repeat with --random-seed={seed})"




# | Stall detection (test/hang_trace/stall_watch.py): a test whose main thread
# | stops making progress fails within seconds with the stack of every thread,
# | and the run goes on. A test may run 120 s at most.


class _Stalls:
    watch: stall_watch.StallWatch | None = None
    out: IO[str] = sys.stderr
    reports: dict[str, str] = {}
    finished = 0
    exit_status = 0
    exit_deadman: object = None
    # When the app's start-up (the qapp fixture's setup) began, while it runs.
    starting: float | None = None


# | Start-up (to-do 128): the first test's qapp setup builds the Gremlin app,
# | whose Main.qml load stands still in Qt for seconds, more than the 10 s
# | stall limit on a busy PC. It is given 6 times the limit (60 s by default,
# | half the 120 s a test may run): slow, not stuck. Past that it is stuck,
# | and the run ends with the report: an exception raised into the main
# | thread inside Qt's start-up crashed the process (access violation).
# | GREMLIN_TEST_STARTUP_STALL_AFTER sets it, for the stall tests themselves.
STARTUP_STALL_AFTER = stall_watch.STARTUP_BLOCKED_AFTER


class _StartUp:
    """Marks the qapp fixture's setup. A plugin of its own (registered in
    pytest_configure): a conftest's fixture hooks only see fixtures of its
    own folder, and the session-scoped qapp belongs to the session."""

    @staticmethod
    @pytest.hookimpl(hookwrapper=True)
    def pytest_fixture_setup(fixturedef: pytest.FixtureDef):  # noqa: ANN205
        if fixturedef.argname != "qapp" or _Stalls.starting is not None:
            yield  # not the app, or the inner of the two qapp fixtures
            return
        _Stalls.starting = time.monotonic()
        try:
            yield
        finally:
            _Stalls.starting = None


def _test_limit() -> float:
    """120 s a test, stretched by the part count run_tests.py gives (FT-FLAKE-2: the
    limits scale, tools/load_guard.py scale_limit)."""
    import importlib.util

    path = pathlib.Path(__file__).resolve().parents[1] / "tools" / "load_guard.py"
    spec = importlib.util.spec_from_file_location("load_guard_for_limits", path)
    if spec is None or spec.loader is None:
        return 120.0
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return float(module.scale_limit(120.0))


@pytest.hookimpl(trylast=True)  # after pytest's faulthandler kept the real stderr
def pytest_configure(config: pytest.Config) -> None:
    if not config.pluginmanager.has_plugin("stall_start_up"):
        config.pluginmanager.register(_StartUp(), "stall_start_up")
    try:
        from _pytest.faulthandler import fault_handler_stderr_fd_key

        _Stalls.out = os.fdopen(
            os.dup(config.stash[fault_handler_stderr_fd_key]), "w", encoding="utf-8"
        )
    except Exception:
        _Stalls.out = sys.__stderr__ or sys.stderr
    if stall_watch.PROGRAM_WATCH is not None:  # pytest started by a test
        stall_watch.PROGRAM_WATCH.stop()
    watch = stall_watch.StallWatch(_test_stalled, _Stalls.out, limit=_test_limit())
    watch.start()
    _Stalls.watch = watch


def _test_stalled(report: str) -> None:
    """From the watchdog thread: fail the stalled test, or end the run when
    it can't be stopped (stuck inside C code)."""
    watch = _Stalls.watch
    nodeid = report.split("\n", 2)[1].removeprefix("=== STALLED: ")
    starting = _Stalls.starting
    if starting is not None:
        if time.monotonic() - starting < STARTUP_STALL_AFTER and watch is not None:
            watch.watch(nodeid)  # slow, not stuck yet: watch on (from now)
            return
        stall_watch.write(
            _Stalls.out,
            report + f"Start-up hasn't finished within {STARTUP_STALL_AFTER:g} s: "
            "ending the run (nothing raised into Qt's start-up).\n",
        )
        stall_watch.end_process(3)
        return
    _Stalls.reports[nodeid] = report
    finished = _Stalls.finished
    stall_watch.write(_Stalls.out, report + "Failing this test.\n")
    stall_watch.raise_in_main_thread(stall_watch.TestStalled)
    deadline = time.monotonic() + stall_watch.STOP_GRACE
    while time.monotonic() < deadline:
        moved_on = watch is not None and watch.label not in (None, nodeid)
        if _Stalls.finished != finished or moved_on:
            return
        time.sleep(0.1)
    stall_watch.write(
        _Stalls.out,
        f"The test didn't stop within {stall_watch.STOP_GRACE:.0f} s (stuck inside "
        "C code): ending the run.\n" + stall_watch.describe_threads(),
    )
    stall_watch.end_process(3)


@pytest.hookimpl(hookwrapper=True)
def pytest_runtest_setup(item: pytest.Item):  # noqa: ANN201
    yield
    # pytest-qt's Qt message capture; it drops it after the test.
    capture = getattr(item, "qt_log_capture", None)
    if capture is not None:
        item.stash[_QT_CAPTURE] = capture


@pytest.hookimpl(hookwrapper=True)
def pytest_runtest_protocol(item: pytest.Item, nextitem: pytest.Item | None):  # noqa: ANN201
    if _Stalls.watch is not None:
        _Stalls.watch.watch(item.nodeid)
    try:
        yield
    finally:
        if _Stalls.watch is not None:
            _Stalls.watch.watch(None)
        if item.nodeid in _Stalls.reports:
            stall_watch.raise_in_main_thread(None)  # not raised yet: take it back
        _Stalls.finished += 1


@pytest.hookimpl(trylast=True)
def pytest_sessionfinish(session: pytest.Session, exitstatus: int) -> None:
    _Stalls.exit_status = int(exitstatus)
    _delete_qml_engines()


def _delete_qml_engines() -> None:
    """The app's QML engines go while the app still exists: an engine that
    loaded a picture keeps Qt's picture reader thread, which otherwise held
    the process ~20 s at Python's shutdown, until the exit deadman (item 42).
    Posted deletes are safe to run here: the run is over."""
    from PySide6 import QtCore, QtQml

    app = QtCore.QCoreApplication.instance()
    if app is None:
        return
    for engine in app.findChildren(QtQml.QQmlEngine):
        engine.deleteLater()
    QtCore.QCoreApplication.sendPostedEvents(None, QtCore.QEvent.Type.DeferredDelete)


# GREMLIN_TEST_EXIT_DEADMAN (seconds) shortens it for test_exit_hang.py.
EXIT_DEADMAN_S = 20.0


def _arm_exit_deadman() -> None:
    try:
        seconds = float(os.environ.get("GREMLIN_TEST_EXIT_DEADMAN") or EXIT_DEADMAN_S)
    except ValueError:
        seconds = EXIT_DEADMAN_S
    try:
        # Stacks by faulthandler, then TerminateProcess from a Windows timer:
        # no Python, no GIL (see stall_watch._Deadman). Kept alive to the end.
        deadman = stall_watch._Deadman(_Stalls.out)  # noqa: SLF001
        deadman.arm(seconds)
        _Stalls.exit_deadman = deadman
    except Exception:
        import faulthandler

        faulthandler.dump_traceback_later(seconds, exit=True, file=_Stalls.out)


@pytest.hookimpl(trylast=True)
def pytest_unconfigure(config: pytest.Config) -> None:
    """The run is over: check that no thread keeps the
    process open. Any that still won't stop is named, with its stack, and
    the process ends with pytest's own result instead of waiting.

    And a deadman: a process still alive EXIT_DEADMAN_S from here (stuck in
    atexit or native teardown, to-do 42) prints every thread's stack and is
    ended, an EXIT HANG test/run_tests.py also reports."""
    _arm_exit_deadman()
    main = threading.main_thread()
    left = [
        t
        for t in threading.enumerate()
        if t is not main and not t.daemon and t.is_alive()
    ]
    if left:
        stall_watch.write(
            _Stalls.out,
            "\n=== These threads would keep the test run from ending: "
            f"{', '.join(t.name for t in left)}\n"
            + stall_watch.describe_threads()
            + "=== Ending the run.\n",
        )
        stall_watch.end_process(_Stalls.exit_status)


@pytest.hookimpl(hookwrapper=True)
def pytest_runtest_makereport(item: pytest.Item, call: pytest.CallInfo):  # noqa: ANN201
    outcome = yield
    report = _Stalls.reports.get(item.nodeid)
    if report is not None and call.excinfo is not None:
        outcome.get_result().sections.append(("stall report", report))
    if call.when == "teardown":
        _fail_on_cross_thread_timer(item, outcome.get_result())


# | A QObject with a timer freed on another thread than its own (Python's
# | cycle collector on a worker, CI run 38205139995): Qt says so, and the
# | timer's next tick can reach freed memory. The test it happened in fails.
# | No message handler of our own (a Python one deadlocks while QML compiles
# | on Qt's loader thread): Qt's messages during setup and
# | the test are in pytest-qt's capture (its handler, kept from setup below),
# | the rest on the captured error stream. With capture off (-s), only
# | pytest-qt's part is seen.

CROSS_THREAD_TIMER = (
    "Timers cannot be stopped from another thread",
    "Timers cannot be started from another thread",
)


_QT_CAPTURE = pytest.StashKey[object]()


def _fail_on_cross_thread_timer(item: pytest.Item, report: pytest.TestReport) -> None:
    capture = item.stash.get(_QT_CAPTURE, None)
    lines = [
        str(getattr(record, "message", ""))
        for record in getattr(capture, "records", ())
    ] + [
        line
        for name, text in report.sections
        if name.startswith("Captured stderr")
        for line in text.splitlines()
    ]
    found = [
        line.strip()
        for line in lines
        if any(message in line for message in CROSS_THREAD_TIMER)
    ]
    if not found or report.failed:
        return
    report.outcome = "failed"
    report.longrepr = (
        f"CROSS-THREAD-TIMER in {item.nodeid}: Qt freed or touched a timer "
        "from another thread than its own:\n" + "\n".join(found)
    )




def _flush_deferred_deletes() -> None:
    from PySide6 import QtCore

    if QtCore.QCoreApplication.instance() is not None:
        QtCore.QCoreApplication.sendPostedEvents(
            None, QtCore.QEvent.Type.DeferredDelete
        )


@pytest.fixture(autouse=True)
def _deferred_deletes_at_test_end() -> Iterator[None]:
    """A test's deleteLater objects are deleted at its own end, not inside a
    later test's event loop, where a crash named the wrong test (to-do 133)."""
    yield
    _flush_deferred_deletes()


@pytest.fixture(autouse=True)
def _no_threads_left_running() -> Iterator[None]:
    """A test may not leave threads running (a thread left behind keeps the
    process from ending, see test/hang_trace/sitecustomize.py)."""
    before = set(threading.enumerate())
    yield
    new = [t for t in threading.enumerate() if t not in before and not t.daemon]
    watch = _Stalls.watch
    label = watch.label if watch is not None else None
    if watch is not None:
        watch.watch(None)  # a short wait on purpose, not a stall
    deadline = time.monotonic() + 2.0
    for thread in new:
        try:
            thread.join(max(0.0, deadline - time.monotonic()))
        except RuntimeError:
            # Listed but still starting: let it start, then wait as usual.
            time.sleep(0.05)
            thread.join(max(0.0, deadline - time.monotonic()))
    if watch is not None and label is not None:
        watch.watch(label)
    left = [thread.name for thread in new if thread.is_alive()]
    if left:
        pytest.fail(f"The test left threads running: {', '.join(left)}")
