# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""Hang tracing for the programs the tests start.

Python loads this at start-up because test/conftest.py puts this folder on
PYTHONPATH for the programs the tests start (only when
GREMLIN_TEST_HANG_LIMIT is set, so it does nothing anywhere else).

Why such a program could sit until its test's timeout without a word:

* JoystickGremlinApp replaces sys.excepthook with one that only logs to
  system.log and shows an error dialog (invisible off-screen), so an
  uncaught error printed nothing.
* The program's own threads (process monitor, event handler, Windows event
  hook) are not daemon threads. The program ends through os._exit, but a
  script that ends any other way, an uncaught error included, waits for
  them forever.

So here: when the main code ends while other threads still run, the error
(if any) is printed and the program ends at once; a program whose main
thread stops making progress prints every thread's stack and ends
(stall_watch.py), as does one that runs longer than the limit.
"""

from __future__ import annotations

import os
import sys
import threading
import traceback

_LIMIT = os.environ.get("GREMLIN_TEST_HANG_LIMIT", "")

# test/ itself, after everything else: the helpers a test's program imports.
_TESTS = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
if _TESTS not in sys.path:
    sys.path.append(_TESTS)


def _end_when_the_main_code_ends() -> None:
    main = threading.main_thread()
    main.join()  # returns once the main code has ended
    error = getattr(sys, "last_exc", None)
    others = [
        t.name for t in threading.enumerate()
        if t is not threading.current_thread() and t is not main and not t.daemon
    ]
    if not others:
        return  # nothing to wait for: Python ends as usual
    if error is not None and sys.excepthook is not sys.__excepthook__:
        # Python's own hook would have printed it; the program's doesn't.
        sys.stderr.write("".join(traceback.format_exception(error)))
    sys.stderr.write(
        "hang trace: the main code ended; not waiting for the threads "
        f"still running ({', '.join(others)})\n"
    )
    sys.stdout.flush()
    sys.stderr.flush()
    # A program that ended with sys.exit(n) ends with 0 here: that code
    # isn't visible to Python at this point. Tests' programs end through
    # os._exit or with an error.
    stall_watch_end = os._exit  # _end_without_unload once installed below
    stall_watch_end(1 if error is not None else 0)


def _stalled(report: str) -> None:
    import stall_watch

    stall_watch.write(sys.stderr, f"program: {' '.join(sys.argv)}{report}")
    stall_watch.end_process(3)


def _end_without_unload(code: int = 0) -> None:
    """os._exit for the programs the tests start: flush and end the process
    at once (stall_watch.end_process). os._exit unloads Qt's DLLs while Qt
    and other threads may still be alive; during that unload Qt can run our
    Python event filters, which can wait forever for a thread Windows has
    already killed (claude/plans/fix-plans/switch-slowdown.md)."""
    sys.stdout.flush()
    sys.stderr.flush()
    if sys.platform == "win32":
        import ctypes

        ctypes.windll.kernel32.TerminateProcess(ctypes.c_void_p(-1), code)
    _real_exit(code)


_real_exit = os._exit


if _LIMIT:
    import stall_watch

    os._exit = _end_without_unload  # type: ignore[assignment]

    threading.Thread(
        target=_end_when_the_main_code_ends, name="hang-trace", daemon=True
    ).start()
    # Start-up, until the event loop first runs, gets the longer allowance
    # (to-do 128: the Main.qml load stands still for seconds on a busy PC).
    _watch = stall_watch.StallWatch(
        _stalled,
        sys.stderr,
        limit=float(_LIMIT),
        start_up=stall_watch.STARTUP_BLOCKED_AFTER,
    )
    _watch.watch("this program")
    _watch.start()
    stall_watch.PROGRAM_WATCH = _watch
