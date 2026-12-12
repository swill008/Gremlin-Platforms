# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""Runs the tests in parallel, with a clock, so you can watch it.

    python test/run_tests.py                 every test (before a commit)
    python test/run_tests.py --failed        only what failed last time
    python test/run_tests.py --quick PATH... these tests, stop at the first failure
    python test/run_tests.py PATH...         these test files or folders
    python test/run_tests.py --changed       the tests that touch what changed
                                             since the last commit (while working)
    python test/run_tests.py --random-order  any of the above in random order (the
                                             seed is printed; --seed N repeats it)
    python test/run_tests.py --real-vjoy     test/integration against the real vJoy
                                             device, in one process (only when asked;
                                             every other run uses the stand-in vJoy)

The folders run at the same time in separate pytest runs (test/unit can't
share a process with the two that need the Gremlin app), and test/unit is
split into parts, balanced by how long each file took last time (chosen
unit files and --failed tests too: a heavy file test by test; a file with
no time of its own here takes its time from test/test_times.json). Every
line shows the time since the start, which part it is from and how many
tests of all are done. A part that prints nothing for a while says which
test it is in; a part that runs longer than LIMIT_S is stopped. At the end:
each part's result, the total time and the slowest tests. The same output
goes to a log file (its path is shown at the start and end).

A part must end within EXIT_HANG_S of pytest's summary line. One that
doesn't is an EXIT HANG: it is named with its files, its stacks are waited
for (test/conftest.py's deadman prints them), it is ended and the run
fails.
"""

from __future__ import annotations

import argparse
import json
import os
import pathlib
import queue
import re
import shutil
import subprocess
import sys
import tempfile
import threading
import time
from dataclasses import dataclass, field
from typing import Any

sys.path.insert(0, str(pathlib.Path(__file__).parent))
import proc_tree  # noqa: E402  (test/)

FOLDERS = [
    "test/unit", "test/action_interaction", "test/integration", "test/journeys",
    # The behaviour suite: the program in test mode, driven through the
    # control API only (test/behaviour/README.md).
    "test/behaviour",
    # The window parity suite: the program's windows driven through the
    # control API's window calls only (test/parity_ui/README.md).
    "test/parity_ui",
    # The stand-alone QML piece tests, run by Qt Quick Test (test/qml/runner).
    "test/qml",
]
# 8 cores: 6 unit parts and the other folders. Full runs, 2026-10-10: about
# 3 min with 6 parts, the longest unit parts held up by two files split over
# every part (each part rebuilt their 35 s module fixture). Since a file's
# setup is booked once and only its test time decides a split, expected
# shorter: NOT VERIFIED until the next full run.
UNIT_PARTS = 6
# A part still running after this is stopped (a hang the per-test stall
# watch missed). GREMLIN_TEST_PART_LIMIT (seconds) raises it on a slower
# machine: CI's 2 unit parts take ~8-11 min on the runner.
LIMIT_S = int(os.environ.get("GREMLIN_TEST_PART_LIMIT", "600"))
QUIET_S = 15  # say which test a part is in after this long without output
# A part still running this long after pytest's summary line is an EXIT
# HANG (claude/test-plan.md). test/conftest.py's deadman prints its stacks
# about then; STACKS_S is how long to wait for them before ending it.
EXIT_HANG_S = 20.0
STACKS_S = 5.0
# Set only by --real-vjoy: test/integration then drives the real vJoy device.
REAL_VJOY_ENV = "GREMLIN_REAL_VJOY"
REAL_VJOY_NOTE = "Real vJoy run: drives your real vJoy device; don't stop it mid-run."

_ROOT = pathlib.Path(__file__).parents[1]
# GREMLIN_TEST_STATE moves the times and last-failed lists: CI keeps them
# in its cache, so each run is balanced by the last run's times.
_RUNS = pathlib.Path(tempfile.gettempdir()) / "gremlin-test-runs"
_STATE = pathlib.Path(os.environ.get("GREMLIN_TEST_STATE") or _RUNS)
# Times of every file from a CI run (tools/ci_test_times.py writes it): the
# split for a file this PC has no time for yet, and for CI's first run.
_SEED_TIMES = _ROOT / "test" / "test_times.json"
_LOG = pathlib.Path(tempfile.gettempdir()) / "gremlin-test-run.log"
_COUNT = re.compile(r"\[\s*(\d+)/(\d+)\]\s*$")
_RESULT = re.compile(r"^(\S+::\S+) (PASSED|FAILED|ERROR|SKIPPED|XFAIL|XPASS)")
_SUMMARY = re.compile(r"=+ (.* in [\d.]+s.*) =+$")
_SLOW = re.compile(r"^(\d+\.\d+)s (call|setup|teardown)\s+(\S+)")
# pytest found the tests: start-up and collection are no test's time.
_COLLECTED = re.compile(r"^(collecting \.\.\. )?collected \d+ item")


@dataclass
class Part:
    name: str
    folder: str
    targets: list[str]
    process: subprocess.Popen | None = None
    # The part's process tree (proc_tree): ended with the part (ORPHAN-PROCS).
    tree: proc_tree.Tree | None = None
    began: float = 0.0
    done: int = 0
    total: int = 0
    current: str = ""
    last_output: float = 0.0
    last_note: float = 0.0
    summary: str = "no summary (see the log)"
    finished: bool = False
    took: float = 0.0
    failed: list[str] = field(default_factory=list)
    # When the last test result came: the time since then is the next one's.
    last_result: float = 0.0
    # Per file: the time to its first result here (its module fixtures'
    # setup included), then each later result's.
    first_times: dict[str, float] = field(default_factory=dict)
    rest_times: dict[str, list[float]] = field(default_factory=dict)
    # When pytest's summary line came, and when the part was found hung after it.
    summary_at: float = 0.0
    exit_hang_at: float = 0.0
    # The real vJoy run: never ended from here (ending a process that has
    # the vJoy device open crashed the PC once, to-do 44).
    real_vjoy: bool = False

    @property
    def exit_hang(self) -> bool:
        return self.exit_hang_at > 0.0

    def files(self) -> list[str]:
        return sorted({t.replace("\\", "/").split("::")[0] for t in self.targets})


def _clock(start: float) -> str:
    seconds = int(time.monotonic() - start)
    return f"{seconds // 60:02d}:{seconds % 60:02d}"


def _read(path: pathlib.Path, default: Any) -> Any:  # noqa: ANN401
    try:
        return json.loads(path.read_text(encoding="utf-8"))
    except (OSError, ValueError):
        return default


def _write(path: pathlib.Path, value: object) -> None:
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(json.dumps(value, indent=1), encoding="utf-8")


def _load(name: str, default: Any) -> Any:  # noqa: ANN401
    return _read(_STATE / name, default)


def _save(name: str, value: object) -> None:
    _write(_STATE / name, value)


# One run at a time on this PC: two (from two checkouts or sessions) slow
# each other down several times over, fail tests on timing and spoil the
# times the parts are balanced by. A run that finds another going waits
# (whatever GREMLIN_TEST_STATE says).
_RUNNING = _RUNS / "running.json"
_WAIT_S = 900


def _alive(pid: int) -> bool:
    import ctypes

    kernel32 = ctypes.windll.kernel32
    handle = kernel32.OpenProcess(0x1000, False, pid)  # query limited info
    if not handle:
        return False
    try:
        code = ctypes.c_ulong()
        kernel32.GetExitCodeProcess(handle, ctypes.byref(code))
        return code.value == 259  # still active
    finally:
        kernel32.CloseHandle(handle)


def _wait_for_other_run() -> None:
    start = time.monotonic()
    said = 0.0
    while True:
        other = _read(_RUNNING, {})
        pid = int(other.get("pid") or 0)
        if not pid or pid == os.getpid() or not _alive(pid):
            break
        waited = time.monotonic() - start
        if waited > _WAIT_S:
            print(f"Still another test run after {_WAIT_S // 60} min: going ahead.")
            break
        if waited - said >= 15 or said == 0.0:
            said = waited or 0.001
            print(f"Waiting for another test run to finish (pid {pid}, "
                  f"{other.get('root', '?')}), {int(waited)} s...", flush=True)
        time.sleep(2)
    _write(_RUNNING, {"pid": os.getpid(), "root": str(_ROOT)})


def _done_running() -> None:
    if int(_read(_RUNNING, {}).get("pid") or 0) == os.getpid():
        try:
            _RUNNING.unlink()
        except OSError:
            pass


def _known_times() -> dict[str, float]:
    """Each file's time: this PC's last run, else the times kept in the
    repository."""
    try:
        seed = json.loads(_SEED_TIMES.read_text(encoding="utf-8"))
    except (OSError, ValueError):
        seed = {}
    return {**seed, **_load("file-times.json", {})}


def _known_setup() -> dict[str, float]:
    """Each file's one-off setup (its module fixtures) from this PC's last
    full run: a part that runs any of its tests pays it again."""
    return _load("file-setup.json", {})


def _failed_file() -> str:
    """Each checkout keeps its own list of what failed last."""
    import hashlib

    tag = hashlib.sha1(str(_ROOT).lower().encode()).hexdigest()[:8]
    return f"last-failed-{tag}.json"


def _folder_of(target: str) -> str:
    path = target.replace("\\", "/")
    for folder in FOLDERS:
        if path == folder or path.startswith(folder + "/"):
            return folder
    raise SystemExit(f"Not in a test folder: {target}")


def _split(files: list[str], parts: int, times: dict[str, float]) -> list[list[str]]:
    """Files in parts of about equal time (longest first, each to the
    part with the least so far)."""
    loads = [[0.0, []] for _ in range(parts)]
    for f in sorted(files, key=lambda f: -times.get(f, 1.0)):
        least = min(loads, key=lambda load: load[0])
        least[0] += times.get(f, 1.0)
        least[1].append(f)
    return [sorted(files) for _, files in loads if files]


def _tests_in(test_file: str) -> list[str]:
    """The test ids in test_file (pytest --collect-only)."""
    result = subprocess.run(
        [sys.executable, "-m", "pytest", "--collect-only", "-q",
         "-p", "no:cacheprovider", test_file],
        cwd=_ROOT, capture_output=True, text=True, timeout=120, check=False,
    )
    return [line for line in result.stdout.splitlines() if "::" in line]


def _units(
    files: list[str], parts: int, times: dict[str, float],
    setup: dict[str, float] | None = None,
) -> tuple[list[str], dict[str, float]]:
    """What to spread over the parts: files, except that a file whose tests
    take over half a part's share is spread test by test (one file could
    otherwise keep its part running long after the others are done). Its
    setup doesn't count: every part it goes to would build it again."""
    setup = setup or {}
    share = sum(times.get(f, 1.0) for f in files) / parts
    units: list[str] = []
    weights: dict[str, float] = {}
    for f in files:
        took = times.get(f, 1.0)
        calls = max(0.0, took - setup.get(f, 0.0))
        # A single test (from --failed) is never split further.
        tests = _tests_in(f) if calls > share / 2 and "::" not in f else []
        if len(tests) > 1:
            for test in tests:
                units.append(test)
                weights[test] = took / len(tests)
        else:
            units.append(f)
            weights[f] = took
    return units, weights


def plan(targets: list[str], parts: int) -> list[Part]:
    by_folder: dict[str, list[str]] = {}
    for target in targets:
        by_folder.setdefault(_folder_of(target), []).append(target)
    jobs = []
    times = _known_times()
    for folder, chosen in by_folder.items():
        short = folder.split("/")[-1]
        if folder == "test/unit" and parts > 1:
            if chosen == [folder]:
                files = sorted(
                    p.relative_to(_ROOT).as_posix()
                    for p in (_ROOT / folder).rglob("test_*.py")
                )
            else:
                # Chosen files and --failed tests are spread the same way.
                files = sorted({t.replace("\\", "/") for t in chosen})
            units, weights = _units(files, parts, times, _known_setup())
            split = _split(units, min(parts, len(units)), weights)
            if len(split) == 1:
                jobs.append(Part("unit", folder, split[0]))
                continue
            for i, part_units in enumerate(split, 1):
                jobs.append(Part(f"unit-{i}", folder, part_units))
        else:
            jobs.append(Part(short, folder, chosen))
    return jobs


def _validate_report(part: Part) -> pathlib.Path:
    """Each part's own validate report (test/conftest.py writes it): parts
    running at once don't write into one file."""
    return pathlib.Path(tempfile.gettempdir()) / f"gremlin-validate-{part.name}.txt"


def _child_env(part: Part) -> dict[str, str]:
    """The environment of a part's pytest: the real vJoy only in the real
    vJoy run, whatever this shell has set."""
    env = dict(
        os.environ,
        PYTHONUNBUFFERED="1",
        GREMLIN_VALIDATE_REPORT=str(_validate_report(part)),
    )
    env.pop(REAL_VJOY_ENV, None)
    if part.real_vjoy:
        env[REAL_VJOY_ENV] = "1"
    return env


def _start(
    part: Part, quick: bool, lines: queue.Queue, extra: tuple[str, ...] = ()
) -> None:
    command = [
        sys.executable, "-m", "pytest", "-v", "-p", "no:cacheprovider",
        "-o", "console_output_style=count", "--durations=15", *extra,
        *part.targets,
    ]
    if quick:
        command.insert(4, "-x")
    options: dict[str, Any] = dict(
        cwd=_ROOT, stdout=subprocess.PIPE, stderr=subprocess.STDOUT,
        text=True, encoding="utf-8", errors="replace", env=_child_env(part),
    )
    if part.real_vjoy:  # never ended from here (to-do 44)
        part.process = subprocess.Popen(command, **options)
    else:
        part.tree = proc_tree.popen(command, **options)
        part.process = part.tree.process
    part.began = part.last_output = part.last_result = time.monotonic()

    def read() -> None:
        assert part.process is not None and part.process.stdout is not None
        for line in part.process.stdout:
            lines.put((part, line.rstrip("\n")))
        lines.put((part, None))

    threading.Thread(target=read, daemon=True).start()


def _add_time(part: Part, test_file: str) -> None:
    """A result came: the time since the last one (its setup included, a
    module fixture's too) was this test's, so its file's."""
    now = time.monotonic()
    took, part.last_result = now - part.last_result, now
    _book(part, test_file, took)


def _book(part: Part, test_file: str, took: float) -> None:
    if test_file in part.first_times:
        part.rest_times.setdefault(test_file, []).append(took)
    else:
        part.first_times[test_file] = took


def _measured(parts: list[Part]) -> tuple[dict[str, float], dict[str, float]]:
    """Each file's time and setup from this run. A part's first result of a
    file carries the file's setup; the rest are its tests alone. A file
    spread over parts built its setup in each: it is booked once (the
    largest), so the file doesn't look heavier the more it is split."""
    total: dict[str, float] = {}
    setup: dict[str, float] = {}
    for f in {f for p in parts for f in p.first_times}:
        firsts = [p.first_times[f] for p in parts if f in p.first_times]
        rest = [t for p in parts for t in p.rest_times.get(f, [])]
        per_test = sum(rest) / len(rest) if rest else 0.0
        setups = [max(0.0, first - per_test) for first in firsts]
        calls = sum(rest) + sum(first - s for first, s in zip(firsts, setups))
        setup[f] = max(setups)
        total[f] = setup[f] + calls
    return total, setup


def _saves_times(targets: list[str], args: argparse.Namespace) -> bool:
    """Only a run of whole folders measures whole files: a run of chosen
    files, --changed, --failed or --quick (stops at a failure) would save
    times that aren't the full run's."""
    return (
        not (args.failed or args.changed or args.quick or args.real_vjoy)
        and all(t.replace("\\", "/").rstrip("/") in FOLDERS for t in targets)
    )


def _end(part: Part) -> None:
    """Ends pytest and anything it started, even what outlived pytest."""
    if part.tree is not None:
        part.tree.kill()
    elif part.process is not None:
        subprocess.run(
            ["taskkill", "/PID", str(part.process.pid), "/T", "/F"],
            capture_output=True, check=False,
        )


def run(  # noqa: PLR0913
    parts: list[Part], quick: bool, log, extra: tuple[str, ...] = (),  # noqa: ANN001
    exit_hang_s: float = EXIT_HANG_S, stacks_s: float = STACKS_S,
) -> tuple[list[tuple[float, str]], float]:
    start = time.monotonic()

    def say(part: Part | None, text: str) -> None:
        done = sum(p.done for p in parts)
        total = sum(p.total for p in parts)
        name = f"{part.name:<11}" if part else " " * 11
        line = f"[{_clock(start)}] {name} {done}/{total or '?'}  {text}"
        print(line, flush=True)
        log.write(line + "\n")
        log.flush()

    lines: queue.Queue = queue.Queue()
    for part in parts:
        _start(part, quick, lines, extra)
        what = " ".join(part.targets)
        if len(part.targets) > 3:
            what = f"{len(part.targets)} files"
        say(part, f"started: {what}")
    def exit_hang(p: Part, text: str) -> None:
        p.exit_hang_at = time.monotonic()
        say(p, f"!!! EXIT HANG: {text} (files: {' '.join(p.files())})")

    def check(now: float) -> None:
        for p in parts:
            if p.finished:
                continue
            assert p.process is not None
            if p.tree is not None and p.process.poll() is not None:
                # pytest ended but something it started still holds its
                # output open: end that too, so the part can finish.
                p.tree.kill()
            elif p.exit_hang:
                # Its stacks had their time (test/conftest.py's deadman).
                if not p.real_vjoy and now - p.exit_hang_at > stacks_s:
                    say(p, "!!! EXIT HANG: ending it")
                    _end(p)
                    p.exit_hang_at = float("inf")  # ended: not again
            elif p.summary_at and now - p.summary_at > exit_hang_s:
                exit_hang(p, f"still running {exit_hang_s:.0f} s after pytest's "
                             "summary")
                if p.real_vjoy:
                    say(p, "!!! real vJoy run: not ending it (to-do 44); it has "
                           "to end by itself")
            elif now - p.began > LIMIT_S:
                if not p.real_vjoy:
                    say(p, f"!!! over {LIMIT_S // 60} min, stopping it")
                    _end(p)
                    p.summary = f"STOPPED after {LIMIT_S // 60} min"
                elif now - p.last_note > QUIET_S:
                    p.last_note = now
                    say(p, f"!!! over {LIMIT_S // 60} min; real vJoy run: not "
                           "stopping it (to-do 44)")
            elif now - p.last_output > QUIET_S and now - p.last_note > QUIET_S:
                p.last_note = now
                where = ("after pytest's summary" if p.summary_at
                         else f"in {p.current or 'start-up'}")
                say(p, f"... still {where} ({int(now - p.last_output)} s)")

    try:
        slow: list[tuple[float, str]] = []
        poll = min(1.0, exit_hang_s / 4, stacks_s / 4)
        checked = 0.0
        while not all(p.finished for p in parts):
            try:
                part, line = lines.get(timeout=poll)
            except queue.Empty:
                part, line = None, ""
            now = time.monotonic()
            if now - checked >= poll:  # also while a part streams its stacks
                checked = now
                check(now)
            if part is None:
                continue
            if line is None:
                assert part.process is not None
                part.process.wait()
                part.finished = True
                ended = time.monotonic()
                if part.summary_at:  # the time after the summary is no test's
                    part.took = part.summary_at - part.began
                    if not part.exit_hang and ended - part.summary_at > exit_hang_s:
                        exit_hang(part, f"ended {ended - part.summary_at:.0f} s after "
                                        "pytest's summary")
                else:
                    part.took = ended - part.began
                    # A part that died without a summary (to-do 50): name the
                    # exit code (0xC0000005 access violation, 3 abort).
                    code = part.process.returncode
                    part.summary += f"; exit code {code} ({code & 0xFFFFFFFF:#x})"
                hung = " + EXIT HANG" if part.exit_hang else ""
                say(part, f"=== {part.summary}{hung} ({part.took:.0f} s)")
                continue
            part.last_output = time.monotonic()
            if _COLLECTED.match(line):
                part.last_result = part.last_output
            if m := _COUNT.search(line):
                part.done, part.total = int(m.group(1)), int(m.group(2))
            if m := _RESULT.match(line):
                node, outcome = m.group(1), m.group(2)
                part.current = node
                _add_time(part, node.split("::")[0])
                if outcome in ("FAILED", "ERROR") and node not in part.failed:
                    part.failed.append(node)
            if m := _SUMMARY.search(line):
                part.summary = m.group(1)
                part.summary_at = part.last_output
            if m := _SLOW.match(line):
                slow.append((float(m.group(1)), f"{m.group(2):<8} {m.group(3)}"))
            say(part, line)
    finally:
        # Normal end, a hang or Ctrl+C: no part leaves a process behind.
        for p in parts:
            if p.tree is not None:
                p.tree.close()
    return slow, time.monotonic() - start


def main() -> int:
    # A test's output may hold characters the console (or a redirect) can't
    # show: show a stand-in rather than stop the run.
    for stream in (sys.stdout, sys.stderr):
        try:
            stream.reconfigure(errors="replace")
        except (AttributeError, ValueError):
            pass
    parser = argparse.ArgumentParser(description=(__doc__ or "").split("\n\n")[0])
    parser.add_argument("targets", nargs="*", help="test files or folders")
    parser.add_argument("--failed", action="store_true",
                        help="only the tests that failed in the last run")
    parser.add_argument("--changed", action="store_true",
                        help="tests touching what changed since the last commit")
    parser.add_argument("--quick", action="store_true",
                        help="stop at the first failure")
    parser.add_argument("--parts", type=int, default=UNIT_PARTS,
                        help=f"parts test/unit is split into (default {UNIT_PARTS})")
    parser.add_argument("--random-order", action="store_true",
                        help="run the tests in random order (test/conftest.py "
                             "shuffles them; the seed is printed)")
    parser.add_argument("--seed", type=int, default=None,
                        help="the random order's seed (implies --random-order)")
    parser.add_argument("--real-vjoy", action="store_true",
                        help="run test/integration against the real vJoy device, "
                             "in one process (other runs use the stand-in vJoy)")
    args = parser.parse_args()

    if args.real_vjoy:
        if args.targets or args.failed or args.changed or args.quick:
            parser.error("--real-vjoy runs test/integration only, on its own")
        targets = ["test/integration"]
    elif args.failed:
        targets = list(_load(_failed_file(), []))
        if not targets:
            print("Nothing failed in the last run.")
            return 0
    elif args.changed:
        sys.path.insert(0, str(_ROOT / "test"))
        import changed_tests

        changed = changed_tests.changed_files()
        if not changed:
            print("Nothing changed since the last commit.")
            return 0
        targets, reasons = changed_tests.choose(changed)
        print(f"Changed: {len(changed)} files. Tests that touch them: {len(targets)}")
        for reason in reasons:
            print("  " + reason)
        if not targets:
            print("No test touches these changes.")
            return 0
    else:
        targets = args.targets or [*FOLDERS, *_default_rust()]
    _wait_for_other_run()
    try:
        return _run_and_report(targets, args)
    finally:
        _done_running()


def _order_options(args: argparse.Namespace) -> tuple[str, ...]:
    """The random-order options for every part (all with the same seed, so
    the run can be repeated): --seed, else GREMLIN_TEST_SEED, else a new
    one."""
    if not args.random_order and args.seed is None:
        return ()
    seed = args.seed
    if seed is None:
        try:
            seed = int(os.environ.get("GREMLIN_TEST_SEED", ""))
        except ValueError:
            import random

            seed = random.randrange(1, 1_000_000)
    return ("--random-order", f"--random-seed={seed}")


def real_vjoy_parts() -> list[Part]:
    """--real-vjoy: test/integration in one process, with the real vJoy."""
    return [Part("integration", "test/integration", ["test/integration"],
                 real_vjoy=True)]


# The Rust workspace (native/, page 14): a "rust" part beside the pytest
# parts. Targets: "native" (the whole workspace) or "native:<package>" (from
# --changed). A full run (no targets) includes it when cargo is installed.
RUST_FOLDER = _ROOT / "native"


def _cargo() -> str | None:
    found = shutil.which("cargo")
    if found:
        return found
    home = pathlib.Path.home() / ".cargo" / "bin" / "cargo.exe"
    return str(home) if home.is_file() else None


def _default_rust() -> list[str]:
    """The Rust part in a full run, unless GREMLIN_SKIP_RUST=1 (CI's Python
    job: the Rust job runs it)."""
    return [] if os.environ.get("GREMLIN_SKIP_RUST") == "1" else ["native"]


def _split_rust(targets: list[str]) -> tuple[list[str], list[str]]:
    """(pytest targets, Rust targets)."""
    rust = [t for t in targets if t == "native" or t.startswith("native:")]
    return [t for t in targets if t not in rust], rust


class RustPart:
    """cargo test in native/, running beside the pytest parts. Never loads
    the real vJoy (GREMLIN_REAL_VJOY is removed) and keeps its test threads
    few so it doesn't fight the Python parts for cores."""

    name = "rust"

    def __init__(self, targets: list[str], quick: bool = False) -> None:
        self.targets = targets
        self.quick = quick
        self.process: subprocess.Popen | None = None
        self.output = pathlib.Path(tempfile.gettempdir()) / "gremlin-rust-test.log"
        self.summary = "not run"
        self.ok = True
        self.took = 0.0
        self.began = 0.0

    def command(self, cargo: str) -> list[str]:
        packages = sorted({t.split(":", 1)[1] for t in self.targets if ":" in t})
        whole = "native" in self.targets or not packages
        cmd = [cargo, "test", "--locked", "--color", "never"]
        cmd += ["--workspace"] if whole else [a for p in packages for a in ("-p", p)]
        return cmd + ["--", "--test-threads=2"]

    def start(self) -> None:
        cargo = _cargo()
        if cargo is None:
            self.summary = "SKIPPED: cargo is not installed (install rustup)"
            print(f"rust: {self.summary}", flush=True)
            return
        env = {k: v for k, v in os.environ.items() if k != REAL_VJOY_ENV}
        env["PYTHONUNBUFFERED"] = "1"
        self.began = time.monotonic()
        with self.output.open("w", encoding="utf-8") as out:
            print(f"rust: {' '.join(self.command(cargo))}", flush=True)
            self.process = subprocess.Popen(
                self.command(cargo), cwd=RUST_FOLDER, env=env,
                stdout=out, stderr=subprocess.STDOUT,
            )

    def finish(self) -> None:
        """Wait (bounded by the part limit) and print the output."""
        if self.process is None:
            return
        try:
            code = self.process.wait(timeout=LIMIT_S)
        except subprocess.TimeoutExpired:
            self.process.kill()
            code = None
        self.took = time.monotonic() - self.began
        text = self.output.read_text(encoding="utf-8", errors="replace")
        for line in text.splitlines():
            print(f"rust: {line}", flush=True)
        results = re.findall(r"test result: (\w+)[.] (\d+) passed; (\d+) failed", text)
        passed_n = sum(int(r[1]) for r in results)
        failed_n = sum(int(r[2]) for r in results)
        if code is None:
            self.ok, self.summary = False, f"STOPPED after {LIMIT_S} s"
        else:
            self.ok = code == 0
            tail = "" if self.ok else f", exit code {code}"
            self.summary = f"{passed_n} passed, {failed_n} failed{tail}"
            if self.ok and not results:
                self.summary = "0 passed (no test result lines)"


def _run_and_report(targets: list[str], args: argparse.Namespace) -> int:
    targets, rust_targets = _split_rust(targets)
    rust = RustPart(rust_targets, args.quick) if rust_targets else None
    if args.real_vjoy:
        print(REAL_VJOY_NOTE, flush=True)
        parts = real_vjoy_parts()
    else:
        parts = plan(targets, args.parts) if targets else []
    extra = _order_options(args)
    with _LOG.open("w", encoding="utf-8") as log:
        print(f"Log: {_LOG}", flush=True)
        if extra:
            seed = extra[1].split("=")[1]
            note = f"Random order, seed {seed} (repeat with --seed {seed})"
            print(note, flush=True)
            log.write(note + "\n")
        if rust is not None:
            rust.start()
        slow, took = run(parts, args.quick, log, extra) if parts else ([], 0.0)
        if rust is not None:
            rust.finish()
        failed = [node for p in parts for node in p.failed]
        if not args.failed or not failed:
            _save(_failed_file(), failed)
        if _saves_times(targets, args):
            measured, setup = _measured(parts)
            _save("file-times.json", _load("file-times.json", {}) | measured)
            _save("file-setup.json", _known_setup() | setup)
        out = ["", f"=== All done in {int(took) // 60:02d}:{int(took) % 60:02d}"]
        out += [f"  {p.name:<11} {p.summary} ({p.took:.0f} s)" for p in parts]
        if rust is not None:
            out.append(f"  {rust.name:<11} {rust.summary} ({rust.took:.0f} s)")
        if failed:
            out.append(f"Failed ({len(failed)}), rerun with --failed:")
            out += [f"  {node}" for node in failed]
        if slow:
            out.append("Slowest:")
            slowest = sorted(slow, reverse=True)[:10]
            out += [f"  {s:6.2f}s {what}" for s, what in slowest]
        out += exit_hang_report(parts)
        out.append("Validate reports:")
        out += [f"  {p.name:<11} {_validate_report(p)}" for p in parts]
        out.append(f"Log: {_LOG}")
        for line in out:
            print(line, flush=True)
            log.write(line + "\n")
    rust_ok = rust is None or rust.ok
    return 0 if passed(parts, failed) and rust_ok else 1


def exit_hang_report(parts: list[Part]) -> list[str]:
    """The final summary's lines about exit hangs (and, on GitHub Actions,
    an annotation for each)."""
    hung = [p for p in parts if p.exit_hang]
    if not hung:
        return []
    out = [f"EXIT HANG ({len(hung)}), FAILURE: the part didn't end within "
           f"{EXIT_HANG_S:.0f} s of pytest's summary (stacks in the log above):"]
    for p in hung:
        out.append(f"  EXIT HANG {p.name}: {' '.join(p.files())}")
        if os.environ.get("GITHUB_ACTIONS"):
            out.append(
                f"::error title=EXIT HANG {p.name}::{p.name} didn't end within "
                f"{EXIT_HANG_S:.0f} s of pytest's summary. Files: "
                f"{' '.join(p.files())}"
            )
    return out


def passed(parts: list[Part], failed: list[str]) -> bool:
    # A part that never reached pytest's summary (pytest missing, a crash)
    # is a failure too: CI once passed with no test run at all.
    return not failed and all(
        " failed" not in p.summary and "STOPPED" not in p.summary
        and " error" not in p.summary
        and re.search(r"\d+ (passed|skipped|xfailed|deselected)", p.summary)
        and not p.exit_hang  # to-do 42: an exit hang fails the run
        for p in parts
    )


if __name__ == "__main__":
    sys.exit(main())
