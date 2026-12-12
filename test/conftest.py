# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

from __future__ import annotations

import os
import pathlib
import sys
import tempfile
import threading
import time
from collections.abc import Callable, Iterator
from typing import IO, TYPE_CHECKING

if TYPE_CHECKING:
    import pluggy

# Tests never put a window on the user's screen: the Gremlin app some tests
# build (pytest-qt's qapp) and every window it opens stay off-screen.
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
# Qt's messages go to the error stream even with no console (as in the
# program, gremlin/qt_log.py), where the CROSS-THREAD-TIMER check reads them.
os.environ.setdefault("QT_FORCE_STDERR_LOGGING", "1")
os.environ.setdefault(
    "QT_QPA_FONTDIR", os.path.join(os.environ.get("WINDIR", "C:/Windows"), "Fonts")
)

# Mock before any imports happen
from unittest.mock import Mock

import pytest

# No test reaches the real vJoy driver (to-do 44): the guard goes in before
# anything that could load vJoyInterface.dll. By its folder: as a plain module
# (pytest -p conftest), "test" is Python's own.
sys.path.insert(0, str(pathlib.Path(__file__).parent))
import vjoy_guard  # noqa: E402  # pyright: ignore[reportMissingImports]

vjoy_guard.install()

# DL1: no test process ever loads the real dill.dll (it loads on first use);
# the fake comes from test/fake_hardware. Child processes get the same guard
# from test/hang_trace/sitecustomize.py.
import dill  # noqa: E402


def _refuse_real_dill(path: str) -> None:
    raise RuntimeError(
        "tests must use test/fake_hardware: the real dill.dll was about to "
        f"load ({path})"
    )


dill._load_dll = _refuse_real_dill  # type: ignore[assignment]

import gremlin.util  # noqa: E402

gremlin.util.userprofile_path = Mock(return_value=tempfile.mkdtemp())

import fake_input  # noqa: E402  # pyright: ignore[reportMissingImports]
import isolation  # noqa: E402  # pyright: ignore[reportMissingImports]

# Tests never hook the keyboard and mouse of the PC they run on, and never
# send keys or mouse input to it (test/fake_input.py). Off before the imports
# below: a module that installs a Rust page at import (TMP-6, hardware_profile's
# install_viewer) makes the first EventListener, which starts the hooks.
import gremlin.windows_event_hook  # noqa: E402

gremlin.windows_event_hook.enabled = False

import gremlin.ui.backend  # noqa: E402
import joystick_gremlin  # noqa: E402

fake_input.install()

# Hang tracing for the programs tests start (test/hang_trace/sitecustomize.py):
# one that stalls or runs longer than this prints every thread's stack and
# ends, and one whose main code has ended doesn't wait for its threads. Below the
# shortest timeout a test gives such a program (60 s), so the stacks arrive
# before the test gives up. Journeys get their own, longer limit
# (test/journeys/_harness.py, JOURNEY_HANG_LIMIT). Tests in this process:
# stall detection below.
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
    """Stops a run that mixes test/unit with the folders needing the Gremlin app.

    The unit tests run on a plain QCoreApplication; test/integration and
    test/action_interaction need JoystickGremlinApp. One process has one
    application, so mixed runs fail in hundreds of confusing ways.
    """
    root = pathlib.Path(__file__).parent
    folders = set()
    for item in items:
        try:
            folders.add(pathlib.Path(str(item.path)).relative_to(root).parts[0])
        except ValueError:
            continue
    if "unit" in folders and folders & {"integration", "action_interaction"}:
        raise pytest.UsageError(
            "Run each test folder in its own pytest run: "
            "pytest test/unit, pytest test/integration, pytest test/action_interaction."
        )
    _shuffle(config, items)


def pytest_collection_finish(session: pytest.Session) -> None:
    """An app a module made at its import is a QApplication.

    A process has one app; pytest-qt's qapp hands out whichever exists. A
    bare QCoreApplication (a golden generator from native/ imported at
    module level) or a QGuiApplication became the app of every test after
    it, and a QML chart (QtCharts needs a QApplication) ended the whole test
    part in an access violation. Tests use qt_app.app() or the qapp fixture;
    test/unit/test_no_bare_core_application.py reads the test files."""
    from PySide6 import QtCore, QtWidgets

    app = QtCore.QCoreApplication.instance()
    if app is not None and not isinstance(app, QtWidgets.QApplication):
        raise pytest.UsageError(
            f"A module imported at collection made a {type(app).__name__}: "
            "use qt_app.app() or the qapp fixture (a generator makes its app "
            "in main())."
        )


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


@pytest.fixture(autouse=True)
def _input_thread_inline() -> Iterator[None]:
    """Existing tests run the wiring inline on their own thread (user answer,
    2026-11-19); wrong-thread guards raise. End-to-end tests that need the real
    input thread use input_thread_running."""
    from gremlin import input_thread, threads

    input_thread.set_inline(True)
    raising = threads.guards_raise
    threads.guards_raise = True
    yield
    input_thread.set_inline(True)
    threads.guards_raise = raising


@pytest.fixture(autouse=True)
def _no_highlight_hold_left(request: pytest.FixtureRequest) -> Iterator[None]:
    """A test that ends with input highlighting still held off fails and
    names the holder; the hold is cleared so the next test starts free."""
    from gremlin import shared_state

    before = set(shared_state._highlight_holders)
    yield
    left = set(shared_state._highlight_holders) - before
    pending = sorted(h for h in left if h in shared_state._release_timers)
    shared_state.set_suspend_input_highlighting(bool(before))
    if left:
        pytest.fail(
            f"{request.node.nodeid} left input highlighting held by "
            f"{sorted(left)}" + (f" (release pending: {pending})" if pending else ""),
            pytrace=False,
        )


@pytest.fixture
def input_thread_running(qapp: object) -> Iterator[None]:
    """The real input thread for an end-to-end test; stopped within its limit."""
    from gremlin import input_thread

    input_thread.set_inline(False)
    input_thread.start()
    try:
        yield
    finally:
        # Queued answers from the input thread (runStopped) reach the main
        # thread now, as in the program: a Backend made by any test in this
        # process stays connected to RunControl and lets go of its "run"
        # highlighting hold only when runStopped arrives.
        from PySide6 import QtCore

        for _ in range(5):
            QtCore.QCoreApplication.processEvents()
        # The runtime singletons go back to the main thread first, so later
        # tests in this process don't post to a stopped thread.
        from gremlin import code_runner

        code_runner.release_runtime_objects()
        assert input_thread.stop(2.0), "input thread did not stop within 2 s"
        input_thread.set_inline(True)


@pytest.fixture(autouse=True)
def _no_message_boxes(monkeypatch: pytest.MonkeyPatch) -> list[tuple]:
    """No test shows a real Windows message box (they appear on screen even
    off-screen, and wait for a click): they are recorded instead."""
    shown: list[tuple] = []
    monkeypatch.setattr(
        joystick_gremlin, "_message_box", lambda *a: shown.append(a) or 1
    )
    return shown


@pytest.fixture(scope="session")
def qapp_cls() -> type[joystick_gremlin.JoystickGremlinApp]:
    return joystick_gremlin.JoystickGremlinApp


@pytest.fixture(scope="session")
def qapp(qapp: joystick_gremlin.JoystickGremlinApp) -> Iterator[object]:
    """The session's app, built once. Its start connects Log When Not
    Responding to configChanged; a test with a settings file of its own
    (no program settings registered) has no such option to follow, so the
    app's listener leaves it alone there instead of failing (item 130)."""
    import gremlin.config
    import gremlin.signal
    import gremlin.watchdog

    def follow_option() -> None:
        if gremlin.config.Configuration().exists(*gremlin.watchdog.OPTION):
            gremlin.watchdog.apply()

    changed = gremlin.signal.signal.configChanged
    try:
        changed.disconnect(gremlin.watchdog.apply)
    except (RuntimeError, TypeError):
        pass
    changed.connect(follow_option)
    # Building the app starts the real input thread and moves the runtime
    # onto it; existing tests run the wiring inline on their own thread, so
    # bring the runtime back and stop that thread (input_thread_running
    # starts it again for the tests that need it).
    from gremlin import code_runner, input_thread

    code_runner.release_runtime_objects()
    input_thread.stop(2.0)
    input_thread.set_inline(True)
    yield qapp
    try:
        changed.disconnect(follow_option)
    except (RuntimeError, TypeError):
        pass


@pytest.fixture(scope="session")
def test_root_dir() -> pathlib.Path:
    return pathlib.Path(__file__).parent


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


@pytest.hookimpl(trylast=True)  # after pytest's faulthandler kept the real stderr
def pytest_configure(config: pytest.Config) -> None:
    config.addinivalue_line(
        "markers",
        "validate_off: leave the test out of the rule checks (it builds "
        "broken state on purpose)",
    )
    if not config.pluginmanager.is_registered(vjoy_guard):
        config.pluginmanager.register(vjoy_guard, "vjoy_guard")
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
    watch = stall_watch.StallWatch(_test_stalled, _Stalls.out, limit=120.0)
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
def pytest_runtest_protocol(item: pytest.Item, nextitem: pytest.Item | None):  # noqa: ANN201
    if _Stalls.watch is not None:
        _Stalls.watch.watch(item.nodeid)
    try:
        yield
        _receivers_at_end(item, _Receivers.start.pop(item.nodeid, None))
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
    """The run is over: stop the program's threads, so none keeps the
    process open. Any that still won't stop is named, with its stack, and
    the process ends with pytest's own result instead of waiting.

    And a deadman: a process still alive EXIT_DEADMAN_S from here (stuck in
    atexit or native teardown, to-do 42) prints every thread's stack and is
    ended, an EXIT HANG test/run_tests.py also reports."""
    _arm_exit_deadman()
    import gremlin.threads

    gremlin.threads.shutdown(timeout=2.0)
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
# | on Qt's loader thread, gremlin/qt_log.py): Qt's messages during setup and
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
        "from another thread than its own (gremlin/gc_guard.py):\n" + "\n".join(found)
    )


@pytest.fixture(autouse=True)
def _gc_on_main_thread() -> Iterator[None]:
    """The cycle collector runs on the main thread, as in the program
    (gremlin/gc_guard.py, installed with the application): installed for
    any application a test made, turned off again after a test turned it
    back on, and one collection step after each test so garbage doesn't
    pile up between event loops."""
    import gc

    from PySide6 import QtCore

    from gremlin import gc_guard

    app = QtCore.QCoreApplication.instance()
    if app is not None:
        gc_guard.install(app)
    yield
    if gc_guard.installed():
        gc.disable()
        gc_guard.collect()


# | Deferred Qt work (to-do 133): a test's deleteLater objects are deleted at
# | its own end, not inside a later test's event loop (a qtbot.wait), where a
# | crash named the wrong test (crash 797969: test_final_06's models deleted
# | in test_owner_notices_senders). Named so it sorts first among the autouse
# | fixtures here: set up first, torn down after the test's other fixtures.
# | And a warning in the rule-check report when a test leaves more
# | connections on gremlin.signal than it found (a model or closure kept).
# | Counted when this fixture starts, compared in pytest_runtest_protocol
# | after pytest dropped the test's fixture values (item.funcargs): a
# | fixture's connected object isn't the test's leak.
# | Not when the test started one of the program's once-per-process hooks
# | or shared objects (a module's _hooked flag, a BurstNotice's listener, a
# | singleton, a module-level QObject): the first test to make one connects
# | for the rest of the run, which isn't a leak.

RECEIVERS_GREW = "TEST-SIGNAL-RECEIVERS-GREW"


class _Receivers:
    names: list[str] | None = None
    # nodeid: (connections, once-hooks) when the test's fixture started.
    start: dict[str, tuple[dict[str, int], frozenset[str]] | None] = {}


def _signal_receivers() -> dict[str, int]:
    """Connections per gremlin.signal signal ({} before it is imported)."""
    module = sys.modules.get("gremlin.signal")
    hub = getattr(module, "signal", None) if module else None
    if hub is None:
        return {}
    from PySide6 import QtCore

    if _Receivers.names is None:
        meta = hub.metaObject()
        _Receivers.names = [
            bytes(method.methodSignature()).decode()
            for method in (
                meta.method(i) for i in range(meta.methodOffset(), meta.methodCount())
            )
            if method.methodType() == QtCore.QMetaMethod.MethodType.Signal
        ]
    return {name: hub.receivers("2" + name) for name in _Receivers.names}


def _receivers_grew(before: dict[str, int], after: dict[str, int]) -> str | None:
    grew = {
        n: after[n] - before.get(n, 0) for n in after if after[n] > before.get(n, 0)
    }
    if not grew:
        return None
    named = ", ".join(f"{n.split('(')[0]} +{d}" for n, d in sorted(grew.items()))
    return f"{RECEIVERS_GREW}: the test left more gremlin.signal connections: {named}"


def _once_hooks() -> frozenset[str]:
    """The program's once-per-process hooks and shared objects so far, in
    gremlin* and action_plugins* modules: flags named *_hooked
    (gremlin/osc_feedback.py, ...), started BurstNotices (gremlin/notice.py),
    made SingletonDecorator instances (gremlin/common.py) and module-level
    QObjects (InputModuleRuntime, deferred_write._SCHEDULER, ...); objects by
    id, so a replaced one counts as new."""
    from PySide6 import QtCore

    notice = sys.modules.get("gremlin.notice")
    burst = getattr(notice, "BurstNotice", None) if notice else None
    common = sys.modules.get("gremlin.common")
    single = getattr(common, "SingletonDecorator", None) if common else None
    started = set()
    for name, module in list(sys.modules.items()):
        if module is None or not name.startswith(("gremlin", "action_plugins")):
            continue
        for attr, value in list(vars(module).items()):
            if attr.endswith("_hooked") and value is True:
                started.add(f"{name}.{attr}")
            elif burst is not None and isinstance(value, burst):
                if getattr(value, "_timer", None) is not None:
                    started.add(f"{name}.{attr}")
            elif single is not None and isinstance(value, single):
                if value.instance is not None:
                    started.add(f"id:{id(value.instance)}")
            elif isinstance(value, QtCore.QObject):
                started.add(f"id:{id(value)}")
    return frozenset(started)


def _flush_deferred_deletes() -> None:
    from PySide6 import QtCore

    if QtCore.QCoreApplication.instance() is not None:
        QtCore.QCoreApplication.sendPostedEvents(
            None, QtCore.QEvent.Type.DeferredDelete
        )


def _receivers_at_start() -> tuple[dict[str, int], frozenset[str]] | None:
    try:
        before = _signal_receivers()
        return (before, _once_hooks()) if before else None
    except Exception:
        return None


def _receivers_at_end(
    item: pytest.Item, start: tuple[dict[str, int], frozenset[str]] | None
) -> None:
    """After teardown and pytest's reset of item.funcargs: what is still
    connected is held by the test's own leftovers (or a once-per-process
    hook it started)."""
    if start is None:  # gremlin.signal not loaded yet: nothing to compare
        return
    before, hooks = start
    try:
        _flush_deferred_deletes()
        problem = _receivers_grew(before, _signal_receivers())
        if problem:  # objects already unreachable still hold connections
            import gc

            gc.collect()
            _flush_deferred_deletes()
            problem = _receivers_grew(before, _signal_receivers())
        if problem and _once_hooks() != hooks:
            return  # a once-per-process hook started: its connections stay
    except Exception:
        return
    if problem:
        _note(item.nodeid, [problem])


@pytest.fixture(autouse=True)
def _deferred_deletes_at_test_end(request: pytest.FixtureRequest) -> Iterator[None]:
    # Taken here, after the module and session fixtures are made: theirs
    # aren't this test's connections.
    _Receivers.start[request.node.nodeid] = _receivers_at_start()
    yield
    _flush_deferred_deletes()


def _stop_history_writer(deadline: float) -> None:
    """The History writer idles a second after its last item before ending.
    Let it write what is queued, then end it now (bounded); the join below
    still checks that it did."""
    history = sys.modules.get("gremlin.history")
    if history is None or not history.writer_running():
        return
    history.stop_writer(max(0.0, deadline - time.monotonic()))


@pytest.fixture(autouse=True)
def _no_pending_install_left() -> Iterator[None]:
    """Rust's update state (a verified installer, "install on exit") is
    process-wide. A test that turned install on exit on may not leave it for a
    later test calling main(), which would start the installer and skip its
    restart (RACE-F01)."""
    yield
    module = sys.modules.get("gremlin.rust_ui")
    loaded = module.loaded() if module is not None else None
    reset = getattr(loaded, "update_reset_install", None)
    if reset is not None:
        reset()


@pytest.fixture(autouse=True)
def _no_threads_left_running() -> Iterator[None]:
    """A test may not leave threads running (a program thread left behind
    keeps the process from ending, see test/hang_trace/sitecustomize.py)."""
    before = set(threading.enumerate())
    yield
    new = [t for t in threading.enumerate() if t not in before and not t.daemon]
    watch = _Stalls.watch
    label = watch.label if watch is not None else None
    if watch is not None:
        watch.watch(None)  # a short wait on purpose, not a stall
    deadline = time.monotonic() + 2.0
    _stop_history_writer(deadline)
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


@pytest.fixture(autouse=True)
def _no_controller_tracker_left() -> Iterator[None]:
    """A test may not leave Screen Saver Mode's game controller tracker
    attached to the joystick events (test/isolation.py)."""
    yield
    isolation.forget_controller_tracker()


@pytest.fixture(autouse=True)
def _history_written_before_the_test() -> None:
    """History work an earlier test left (a writer still busy when its thread
    check gave up) is written before this test's fixtures point History at
    their own folder; otherwise it lands in theirs."""
    history = sys.modules.get("gremlin.history")
    if history is None:
        return
    deadline = time.monotonic() + 5.0
    while history.writer_running() and time.monotonic() < deadline:
        time.sleep(0.02)
    history.flush()


@pytest.fixture(autouse=True)
def _settings_history_view_from_now(monkeypatch: pytest.MonkeyPatch) -> None:
    """History's view of the settings (Configuration._history_view, the
    last saved values a save compares against) starts at today's values.
    An earlier test that changed settings on a copy of its own left the view
    at its values, so this test's first save recorded them as a change
    (FLAKY-LOGLEVEL-HISTORY). Only an existing Configuration: making one
    here would read the settings file before the test points it elsewhere."""
    config = sys.modules.get("gremlin.config")
    if config is None:
        return
    from gremlin import common

    cfg = common.SingletonMetaclass._instances.get(config.Configuration)
    if cfg is not None:
        monkeypatch.setattr(cfg, "_history_view", cfg._settings_view(), raising=False)


# | Rule checks (gremlin/validate.py): after each test the open profile is
# | checked, and after a test that ran or stopped a CodeRunner, what a Run
# | leaves behind. A problem that isn't a warning (validate.WARNINGS) fails
# | the test (D-TEST-RULES-FAIL): the profile check fails the test itself,
# | the Run check is an error at teardown. Every problem, warnings too, goes
# | to a report file (GREMLIN_VALIDATE_REPORT, else gremlin-validate-report.txt
# | in the temp folder; each run adds its own block) and a one-line summary
# | ends the run. @pytest.mark.validate_off leaves a test out.


class _Validate:
    run_before = 0
    last_profile: tuple[int, tuple[str, ...]] | None = None
    found: dict[str, list[str]] = {}


def _run_number() -> int:
    scope = sys.modules.get("gremlin.run_scope")
    return int(scope.number()) if scope else 0


def _validate_report_path() -> pathlib.Path:
    named = os.environ.get("GREMLIN_VALIDATE_REPORT", "").strip()
    if named:
        return pathlib.Path(named)
    return pathlib.Path(tempfile.gettempdir()) / "gremlin-validate-report.txt"


def _note(nodeid: str, problems: list[str]) -> list[str]:
    if problems:
        _Validate.found.setdefault(nodeid, []).extend(problems)
    return problems


def _damage(problems: list[str]) -> list[str]:
    """The problems that fail a test: all but the warnings."""
    from gremlin import validate

    return [p for p in problems if not validate.is_warning(p)]


def _fail_on_damage(
    outcome: pluggy.Result[None], problems: list[str], when: str
) -> None:
    """Fails the test phase (outcome) with the damage among the problems,
    unless it failed already (its own failure says more)."""
    damage = _damage(problems)
    if not damage or outcome.excinfo is not None:
        return
    text = "\n".join(f"    {p}" for p in damage)
    outcome.force_exception(
        pytest.fail.Exception(
            f"Rule checks (gremlin/validate.py) found damage {when}:\n{text}\n"
            "(@pytest.mark.validate_off leaves out a test that builds it on purpose)",
            pytrace=False,
        )
    )


def _check_profile(item: pytest.Item) -> list[str]:
    """The open profile, right after the test (before its fixtures put
    another one back)."""
    if item.get_closest_marker("validate_off") is not None:
        return []
    state = sys.modules.get("gremlin.shared_state")
    current = getattr(state, "current_profile", None) if state else None
    profile_module = sys.modules.get("gremlin.profile")
    if current is None or profile_module is None:
        return []
    if not isinstance(current, profile_module.Profile):
        return []  # a test's stand-in, not a profile to check
    from gremlin import validate

    found = validate.profile(current)
    # The same profile with the same problems: named once, at the first test
    # that left it so.
    key = (id(current), tuple(found))
    if key != _Validate.last_profile:
        _Validate.last_profile = key
        return _note(item.nodeid, found)
    return []


def _check_run(item: pytest.Item) -> list[str]:
    """What a Run left behind, after a test that ran or stopped one (its
    fixtures stopped it by now)."""
    if _run_number() == _Validate.run_before:
        return []
    if item.get_closest_marker("validate_off") is not None:
        return []
    state = sys.modules.get("gremlin.shared_state")
    if state is not None and state.runtime_active():
        return []  # still running (a Run shared by a class or module of tests)
    from gremlin import validate

    found = validate.after_stop()
    if any(validate.code_of(p) == "RUN-THREADS-LEFT" for p in found):
        # Stop asks the Run's threads to end; give them a moment.
        import gremlin.threads

        names = {gremlin.threads.PREFIX + n for n in validate.RUN_THREADS}
        deadline = time.monotonic() + 1.0
        for thread in threading.enumerate():
            if thread.name in names and thread is not threading.current_thread():
                thread.join(max(0.0, deadline - time.monotonic()))
        found = validate.after_stop()
    return _note(item.nodeid, found)


def _guard(item: pytest.Item, check: Callable[[pytest.Item], list[str]]) -> list[str]:
    try:
        return check(item)
    except Exception as exc:
        try:
            problem = f"VALIDATE-ERROR: the check after the test failed: {exc!r}"
            return _note(item.nodeid, [problem])
        except Exception:
            return []


@pytest.hookimpl(hookwrapper=True)
def pytest_runtest_setup(item: pytest.Item):  # noqa: ANN201
    try:
        _Validate.run_before = _run_number()
    except Exception:
        pass
    yield
    # pytest-qt's Qt message capture; it drops it after the test.
    capture = getattr(item, "qt_log_capture", None)
    if capture is not None:
        item.stash[_QT_CAPTURE] = capture


@pytest.hookimpl(hookwrapper=True)
def pytest_runtest_call(item: pytest.Item):  # noqa: ANN201
    outcome = yield
    _fail_on_damage(outcome, _guard(item, _check_profile), "in the open profile")


@pytest.hookimpl(hookwrapper=True)
def pytest_runtest_teardown(item: pytest.Item, nextitem: pytest.Item | None):  # noqa: ANN201
    outcome = yield
    _fail_on_damage(outcome, _guard(item, _check_run), "after the Run")


def pytest_terminal_summary(
    terminalreporter: pytest.TerminalReporter, exitstatus: int, config: pytest.Config
) -> None:
    try:
        from collections import Counter

        found = _Validate.found
        codes = Counter(
            p.split(":", 1)[0].strip() for problems in found.values() for p in problems
        )
        path = _validate_report_path()
        lines = [
            f"=== {time.strftime('%Y-%m-%d %H:%M:%S')} pid {os.getpid()}: "
            f"pytest {' '.join(config.invocation_params.args)}"
        ]
        for nodeid, problems in found.items():
            lines.append(nodeid)
            lines.extend(f"    {p}" for p in problems)
        if not found:
            lines.append("No problems.")
        try:
            if path.is_file() and path.stat().st_size > 2_000_000:
                path.unlink()  # a fresh start instead of a file without end
        except OSError:
            pass
        with path.open("a", encoding="utf-8") as report:
            report.write("\n".join(lines) + "\n\n")
        total = sum(codes.values())
        summary = ", ".join(f"{code} x{n}" for code, n in codes.most_common())
        terminalreporter.write_line(
            f"validate: {total} problem(s) in {len(found)} test(s)"
            + (f" [{summary}]" if summary else "")
            + f" -> {path}"
        )
    except Exception as exc:
        try:
            terminalreporter.write_line(f"validate: no report ({exc!r})")
        except Exception:
            pass
