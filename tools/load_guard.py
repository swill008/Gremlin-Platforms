# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""The load guard: refuses a heavy job when this PC has too little free memory
or a Gremlin-Platforms test copy is running (a test copy is started with
`--test-home`, see tools/test_copy.py). Windows; standard library only.

    python tools/load_guard.py [--min-free-mb N]     exit 0 = go ahead, 3 = refused

Other tools call `refusals()` (a list of plain-words reasons, empty = go ahead)
or `require()` (raises `LoadRefused`). `GREMLIN_LOAD_MIN_FREE_MB` changes the
default memory floor; on a CI runner (GITHUB_ACTIONS set) the guard
always says go ahead. `scale_limit()` stretches a time limit by how many test
parts run at once (test/run_tests.py puts the count in `GREMLIN_TEST_PARTS`).
"""

from __future__ import annotations

import argparse
import ctypes
import os
import subprocess
import sys
from collections.abc import Callable

PARTS_ENV = "GREMLIN_TEST_PARTS"
MIN_FREE_ENV = "GREMLIN_LOAD_MIN_FREE_MB"
CI_ENV = "GITHUB_ACTIONS"
DEFAULT_MIN_FREE_MB = 6144
TEST_COPY_FLAG = "--test-home"
REFUSED_CODE = 3
_LIST_TIMEOUT_S = 20


class LoadRefused(RuntimeError):
    """The heavy job was refused; the message says why."""


class _MemoryStatus(ctypes.Structure):
    _fields_ = [
        ("dwLength", ctypes.c_ulong),
        ("dwMemoryLoad", ctypes.c_ulong),
        ("ullTotalPhys", ctypes.c_ulonglong),
        ("ullAvailPhys", ctypes.c_ulonglong),
        ("ullTotalPageFile", ctypes.c_ulonglong),
        ("ullAvailPageFile", ctypes.c_ulonglong),
        ("ullTotalVirtual", ctypes.c_ulonglong),
        ("ullAvailVirtual", ctypes.c_ulonglong),
        ("ullAvailExtendedVirtual", ctypes.c_ulonglong),
    ]


def free_memory_mb() -> int:
    """Free physical memory in MiB (what Windows can hand out now)."""
    status = _MemoryStatus()
    status.dwLength = ctypes.sizeof(_MemoryStatus)
    kernel32 = ctypes.windll.kernel32  # type: ignore[attr-defined]
    if not kernel32.GlobalMemoryStatusEx(ctypes.byref(status)):
        raise OSError("GlobalMemoryStatusEx failed")
    return int(status.ullAvailPhys // (1024 * 1024))


def command_lines() -> list[str]:
    """The command line of every running process (bounded wait). Raises
    LoadRefused when the process list cannot be read in time."""
    script = ("Get-CimInstance Win32_Process | ForEach-Object "
              "{ $_.CommandLine } | Where-Object { $_ }")
    try:
        done = subprocess.run(
            ["powershell", "-NoLogo", "-NoProfile", "-Command", script],
            capture_output=True, text=True, encoding="utf-8", errors="replace",
            timeout=_LIST_TIMEOUT_S, check=False,
        )
    except subprocess.TimeoutExpired as error:
        raise LoadRefused(
            f"the process list took over {_LIST_TIMEOUT_S} s to read") from error
    except OSError as error:
        raise LoadRefused(f"the process list cannot be read ({error})") from error
    return done.stdout.splitlines()


def test_copies(lines: list[str] | None = None) -> list[str]:
    """The command lines of the running test copies: a program started with
    `--test-home`. This guard's own command line and pytest runs that merely
    mention the flag are not copies."""
    found = []
    for line in command_lines() if lines is None else lines:
        text = line.strip()
        if TEST_COPY_FLAG not in text:
            continue
        lowered = text.lower()
        if "python" in lowered or "pytest" in lowered or "powershell" in lowered:
            continue
        found.append(text)
    return found


def min_free_mb() -> int:
    try:
        return int(os.environ.get(MIN_FREE_ENV, ""))
    except ValueError:
        return DEFAULT_MIN_FREE_MB


def refusals(
    job: str = "this job",
    floor_mb: int | None = None,
    free: Callable[[], int] = free_memory_mb,
    copies: Callable[[], list[str]] = test_copies,
) -> list[str]:
    """Why `job` should not start now; an empty list means go ahead."""
    if os.environ.get(CI_ENV):
        return []  # a CI runner is a fresh machine with no test copies
    floor = min_free_mb() if floor_mb is None else floor_mb
    reasons = []
    have = free()
    if have < floor:
        reasons.append(
            f"only {have} MiB of memory is free (need {floor} MiB for {job})")
    try:
        running = copies()
    except LoadRefused as error:
        return [*reasons, str(error)]
    if running:
        reasons.append(f"{len(running)} test copy(ies) running "
                       f"(started with {TEST_COPY_FLAG})")
    return reasons


def require(job: str = "this job", floor_mb: int | None = None, **kwargs) -> None:  # noqa: ANN003
    """Raises LoadRefused when `refusals` is not empty."""
    reasons = refusals(job, floor_mb, **kwargs)
    if reasons:
        raise LoadRefused(f"Refusing {job}: " + "; ".join(reasons))


def scale_limit(seconds: float, cores: int | None = None) -> float:
    """A time limit stretched when more test parts than cores run at once
    (the part count is in GREMLIN_TEST_PARTS; unset or bad means no stretch)."""
    try:
        parts = int(os.environ.get(PARTS_ENV, "1"))
    except ValueError:
        parts = 1
    have = cores or os.cpu_count() or 1
    return seconds * max(1.0, parts / have)


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=(__doc__ or "").split("\n\n")[0])
    parser.add_argument("--min-free-mb", type=int, default=None)
    parser.add_argument("--job", default="the heavy job")
    args = parser.parse_args(argv)
    reasons = refusals(args.job, args.min_free_mb)
    for reason in reasons:
        print(f"REFUSED: {reason}")
    if not reasons:
        print("Load guard: go ahead.")
    return REFUSED_CODE if reasons else 0


if __name__ == "__main__":
    sys.exit(main())
