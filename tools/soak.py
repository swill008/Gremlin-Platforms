# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""Soak runner: runs a test copy for hours and says what grew (spec 13 S136, S137
test copies). Control API only (perf.memory, threads.list, qml.objects.now, window.open,
 window.close, window.list, run.start, run.stop, input.simulate); standard
library. It starts the copy only through tools/test_copy.py and checks the real data
folder before and after.

  python tools/soak.py --home E:\\RustBuild\\mem\\soak --hours 4 --window tools.options
  \\
      --run --device "<device name>" --button 1

Each round: open and close every named window; optionally, with the profile running,
press and release a button on one device (made-up input through the bindings), then
stop the profile. After each round it reads the copy's private memory (perf.memory),
the thread count and each thread name's count (threads.list), and the QML object
total (qml.objects.now). Round 1 is apart (caches fill); the growth per round is the
least-squares slope from round 2 on. A series that grows every round is a leak; a flat
one is a one-time cost.

This is a load test: it keeps a copy busy for hours. It follows the load-test
announcement
rule: three identical LOAD TEST STARTING lines before it starts.
"""

from __future__ import annotations

import argparse
import json
import sys
import time
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import test_copy  # noqa: E402

MIB = 1048576
MEMORY_MIB_PER_ROUND = (
    0.5  # later rounds growing by more than this per round count as a leak
)
COUNT_PER_ROUND = 0.2  # threads or objects growing by more than this per round
MIN_ROUNDS_TO_TELL = 4  # round 1 apart, then at least 3 more
BANNER = (
    "LOAD TEST STARTING: soak runner keeps one test copy busy ({windows} windows"
    "{run} each round, {limit}, one test copy, to find what grows over hours)"
)


def slope(values: list[float]) -> float:
    """Least-squares change per round of the series (0 for fewer than two points)."""
    n = len(values)
    if n < 2:
        return 0.0
    mean_x = (n - 1) / 2
    mean_y = sum(values) / n
    num = sum((i - mean_x) * (v - mean_y) for i, v in enumerate(values))
    den = sum((i - mean_x) ** 2 for i in range(n))
    return num / den


def analyse(values: list[float], threshold: float) -> dict:
    """One series (one value per round): round 1 apart, growth per round from round 2
    on."""
    if not values:
        return {
            "rounds": 0,
            "first": 0,
            "last": 0,
            "per_round": 0.0,
            "verdict": "no rounds",
        }
    later = values[1:]
    per_round = slope(later) if len(later) >= 2 else 0.0
    if len(values) < MIN_ROUNDS_TO_TELL:
        verdict = f"too few rounds to tell (need {MIN_ROUNDS_TO_TELL} or more)"
    elif per_round > threshold:
        verdict = "grows every round: a leak"
    else:
        verdict = "flat after round 1"
    return {
        "rounds": len(values),
        "first": values[0],
        "last": values[-1],
        "per_round": per_round,
        "verdict": verdict,
    }


def grown_threads(first: dict[str, int], last: dict[str, int]) -> list[dict]:
    """Thread names with more threads alive at the end than at the end of round 1."""
    rows = [
        {"name": n, "first": first.get(n, 0), "last": c}
        for n, c in last.items()
        if c > first.get(n, 0)
    ]
    return sorted(rows, key=lambda r: (r["first"] - r["last"], r["name"]))


def thread_counts(answer: dict) -> dict[str, int]:
    """Alive threads and timers of a threads.list answer, counted by name."""
    counts: dict[str, int] = {}
    for t in answer.get("threads", []):
        if t.get("alive", True):
            counts[t["name"]] = counts.get(t["name"], 0) + 1
    return counts


def sample(copy: object) -> dict:
    """What one round leaves behind: private bytes, threads by name, QML objects
    alive."""
    private = int(copy.call("perf.memory")["process"]["private_bytes"])
    threads = thread_counts(copy.call("threads.list"))
    objects = int(copy.call("qml.objects.now", {"top": 1}).get("total", 0))
    return {
        "private_bytes": private,
        "threads": threads,
        "thread_total": sum(threads.values()),
        "objects": objects,
    }


def visible_titles(copy: object) -> list[str]:
    """Titles of the visible, non-popup windows (closed tool windows stay listed,
    hidden)."""
    return [
        w["title"]
        for w in copy.call("window.list")
        if w.get("visible", True) and not w.get("popup")
    ]


def run_round(copy: object, a: object, sleep: object = time.sleep) -> None:
    """One round of work: every window opened and closed, then optionally the profile
    running with one pressed and released button."""
    for window_id in a.window:
        before = visible_titles(copy)
        copy.call("window.open", {"id": window_id, "wait": True})
        sleep(a.step_wait)
        for title in [t for t in visible_titles(copy) if t not in before]:
            copy.call("window.close", {"window": title, "wait": True})
        sleep(a.step_wait)
    if a.run:
        copy.call("run.start")
        sleep(a.step_wait)
        if a.device:
            for value in (True, False):
                copy.call(
                    "input.simulate",
                    {
                        "device": a.device,
                        "kind": "button",
                        "id": a.button,
                        "value": value,
                    },
                )
                sleep(0.2)
        copy.call("run.stop")
        sleep(a.step_wait)


def soak(
    copy: object, a: object, sleep: object = time.sleep, clock: object = time.monotonic
) -> list[dict]:
    """Rounds until `a.rounds` or the deadline (`a.hours`), a sample after each. A stop
    with
    Ctrl-C ends the loop and keeps what was read."""
    deadline = clock() + a.hours * 3600 if a.hours else None
    samples: list[dict] = []
    try:
        while (not a.rounds or len(samples) < a.rounds) and (
            deadline is None or clock() < deadline
        ):
            run_round(copy, a, sleep)
            sleep(a.round_wait)
            samples.append(sample(copy))
            print(
                f"round {len(samples)}: private "
                f"{samples[-1]['private_bytes'] / MIB:.1f} MiB, "
                f"threads {samples[-1]['thread_total']}, objects "
                f"{samples[-1]['objects']}",
                flush=True,
            )
    except KeyboardInterrupt:
        print("stopped by Ctrl-C; reporting the rounds read so far", flush=True)
    return samples


def summarise(samples: list[dict]) -> dict:
    memory = analyse([s["private_bytes"] for s in samples], MEMORY_MIB_PER_ROUND * MIB)
    threads = analyse([s["thread_total"] for s in samples], COUNT_PER_ROUND)
    objects = analyse([s["objects"] for s in samples], COUNT_PER_ROUND)
    first = samples[0]["threads"] if samples else {}
    last = samples[-1]["threads"] if samples else {}
    return {
        "memory": memory,
        "threads": threads,
        "objects": objects,
        "grown_threads": grown_threads(first, last),
    }


def format_report(result: dict) -> str:
    m, t, o = result["memory"], result["threads"], result["objects"]
    lines = [
        f"rounds: {m['rounds']}",
        f"memory: {m['verdict']}",
        f"  round 1 value {m['first'] / MIB:.1f} MiB, last {m['last'] / MIB:.1f} MiB, "
        f"later rounds {m['per_round'] / MIB:+.2f} MiB per round",
        f"threads: {t['verdict']} ({t['first']:.0f} -> {t['last']:.0f}, "
        f"{t['per_round']:+.2f} per round)",
        f"QML objects: {o['verdict']} ({o['first']:.0f} -> {o['last']:.0f}, "
        f"{o['per_round']:+.2f} per round)",
    ]
    lines += [
        f"  more threads named {g['name']}: {g['first']} -> {g['last']}"
        for g in result["grown_threads"]
    ]
    return "\n".join(lines)


def build_parser() -> argparse.ArgumentParser:
    p = argparse.ArgumentParser(
        description="Keep a test copy busy for hours; report what grows."
    )
    p.add_argument("--home", required=True, help="test home folder (on E:)")
    p.add_argument(
        "--window",
        action="append",
        default=None,
        help="menu command id of a window (repeatable; default tools.options)",
    )
    p.add_argument(
        "--hours",
        type=float,
        default=0.0,
        help="stop starting rounds after this many hours",
    )
    p.add_argument(
        "--rounds",
        type=int,
        default=0,
        help="stop after this many rounds (0: only the hours decide)",
    )
    p.add_argument(
        "--run", action="store_true", help="run the profile each round, then stop it"
    )
    p.add_argument(
        "--device",
        help="device (id or shown name) that gets a simulated button press in the Run",
    )
    p.add_argument(
        "--button", type=int, default=1, help="the button number to press (default 1)"
    )
    p.add_argument(
        "--step-wait",
        type=float,
        default=2.0,
        help="seconds after each open, close and Run step",
    )
    p.add_argument(
        "--round-wait",
        type=float,
        default=5.0,
        help="seconds to settle before each sample",
    )
    p.add_argument(
        "--copy-from",
        help="a data folder to copy into the test home (the real one is only read)",
    )
    p.add_argument("--exe")
    p.add_argument("--json", action="store_true")
    return p


def main(argv: list[str] | None = None) -> int:
    p = build_parser()
    a = p.parse_args(argv)
    if not a.hours and not a.rounds:
        p.error("give --hours or --rounds")
    if a.device and not a.run:
        p.error(
            "--device needs --run (input.simulate works only while the profile "
            "is running)"
        )
    a.window = a.window or ["tools.options"]
    limit = f"for {a.hours:g} h" if a.hours else f"{a.rounds} rounds"
    for _ in range(3):
        print(
            BANNER.format(
                windows=len(a.window),
                run=" and the profile running" if a.run else "",
                limit=limit,
            ),
            flush=True,
        )
    with test_copy.start(a.home, exe=a.exe, copy_from=a.copy_from) as copy:
        samples = soak(copy, a)
    result = summarise(samples)
    print(json.dumps(result, indent=1) if a.json else format_report(result))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
