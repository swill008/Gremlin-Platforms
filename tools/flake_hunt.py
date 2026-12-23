# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""Runs one test N times, alone and then under load, and prints each pass rate
and the slowest run.

    python tools/flake_hunt.py <test node id> <n> [--load-procs K] [--no-load]

The loaded phase starts K busy processes (default: the CPU count) for its
duration, so it first asks tools/load_guard.py; a refusal skips the loaded
phase and says why. Each run has a time limit (--limit, seconds): a run past
it counts as a failure. Exit code: 0 when every run passed, 1 otherwise.
Standard library only.
"""

from __future__ import annotations

import argparse
import multiprocessing
import os
import subprocess
import sys
import time
from collections.abc import Callable
from dataclasses import dataclass
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
sys.path.insert(0, str(ROOT / "tools"))
sys.path.insert(0, str(ROOT / "test"))
import load_guard  # noqa: E402  (tools/load_guard.py)
import proc_tree  # noqa: E402  (test/proc_tree.py)

DEFAULT_LIMIT_S = 120.0
REAL_VJOY_ENV = "GREMLIN_REAL_VJOY"

# One run: returns (passed, seconds).
Runner = Callable[[str], tuple[bool, float]]


@dataclass
class Phase:
    name: str
    results: list[tuple[bool, float]]

    @property
    def passed(self) -> int:
        return sum(1 for ok, _ in self.results if ok)

    @property
    def rate(self) -> float:
        return self.passed / len(self.results) if self.results else 0.0

    @property
    def slowest(self) -> float:
        return max((t for _, t in self.results), default=0.0)

    def line(self) -> str:
        return (
            f"{self.name}: {self.passed}/{len(self.results)} passed "
            f"({self.rate * 100:.0f}%), slowest run {self.slowest:.2f} s"
        )


def pytest_runner(limit_s: float = DEFAULT_LIMIT_S) -> Runner:
    def run(test: str) -> tuple[bool, float]:
        start = time.monotonic()
        try:
            # The whole process tree is ended on a timeout; the real vJoy
            # is never loaded (as run_tests._child_env).
            env = {k: v for k, v in os.environ.items() if k != REAL_VJOY_ENV}
            done = proc_tree.run(
                [sys.executable, "-m", "pytest", "-q", "-p", "no:cacheprovider", test],
                timeout=limit_s,
                cwd=ROOT,
                env=env,
            )
            ok = done.returncode == 0
        except subprocess.TimeoutExpired:
            ok = False
        return ok, time.monotonic() - start

    return run


def _burn(stop) -> None:  # noqa: ANN001
    while not stop.is_set():
        sum(i * i for i in range(20000))


class Load:
    """K busy processes while the block is open; all ended on exit."""

    def __init__(self, procs: int) -> None:
        self.procs = procs
        self._stop = multiprocessing.Event()
        self._workers: list[multiprocessing.Process] = []

    def __enter__(self) -> Load:
        for _ in range(self.procs):
            worker = multiprocessing.Process(
                target=_burn, args=(self._stop,), daemon=True
            )
            worker.start()
            self._workers.append(worker)
        return self

    def __exit__(self, *_exc: object) -> None:
        self._stop.set()
        for worker in self._workers:
            worker.join(timeout=5)
            if worker.is_alive():
                worker.terminate()


def hunt(test: str, n: int, runner: Runner, name: str) -> Phase:
    return Phase(name, [runner(test) for _ in range(n)])


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=(__doc__ or "").split("\n\n")[0])
    parser.add_argument("test", help="a pytest node id or test file")
    parser.add_argument("n", type=int, help="runs per phase")
    parser.add_argument("--load-procs", type=int, default=os.cpu_count() or 4)
    parser.add_argument("--no-load", action="store_true", help="only the alone phase")
    parser.add_argument("--limit", type=float, default=DEFAULT_LIMIT_S)
    args = parser.parse_args(argv)
    if args.n < 1:
        parser.error("n must be at least 1")
    runner = pytest_runner(args.limit)
    phases = [hunt(args.test, args.n, runner, "alone")]
    print(phases[0].line(), flush=True)
    if not args.no_load:
        reasons = load_guard.refusals("the loaded phase")
        if reasons:
            print("Loaded phase skipped: " + "; ".join(reasons))
        else:
            with Load(args.load_procs):
                name = f"under load ({args.load_procs} procs)"
                phases.append(hunt(args.test, args.n, runner, name))
            print(phases[-1].line(), flush=True)
    return 0 if all(p.passed == len(p.results) for p in phases) else 1


if __name__ == "__main__":
    sys.exit(main())
