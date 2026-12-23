# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""Opens and closes each named window N times in a test copy and says what stayed.
Control API only (qml.objects, perf.memory, facts.keep, facts.compare, window.open,
window.close); standard library. Runs only on a test copy it starts itself
(tools/test_copy.py, with --qml-census so counting is on) and checks the real data
folder before and after.

  python tools/qml_leak_check.py --home E:\\RustBuild\\mem\\leak --window tools.options
  --rounds 5

Per window it reports: the types still alive since the mark, the MiB that stayed, round
1 on its own (a first open fills caches: a one-time cost) and the growth per round
from round 2 on (a real leak grows every round; a cache stays flat).

This is a load test: it opens and closes windows in a loop (about rounds x windows x
a few seconds, plus the settle). Start it only on purpose.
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
GROWTH_MIB_PER_ROUND = (
    0.5  # later rounds growing by more than this per round count as a leak
)
DEFAULT_WINDOWS = ("tools.options",)
BANNER = (
    "LOAD TEST STARTING: qml_leak_check opens and closes windows in a test copy "
    "({windows} windows x {rounds} rounds, one test copy, about {minutes} min, "
    "to find what stays in memory)"
)


def analyse(
    private_bytes: list[int],
    start_bytes: int,
    threshold_mib: float = GROWTH_MIB_PER_ROUND,
) -> dict:
    """private_bytes: the copy's private memory after round 1, 2, ... N. Round 1 apart;
    growth per round is the average change from round 2 on."""
    if not private_bytes:
        return {
            "rounds": 0,
            "round1_bytes": 0,
            "later_per_round_bytes": 0.0,
            "verdict": "no rounds",
        }
    round1 = private_bytes[0] - start_bytes
    later = private_bytes[1:]
    per_round = (later[-1] - later[0]) / (len(later) - 1) if len(later) >= 2 else 0.0
    if len(later) < 2:
        verdict = "too few rounds to tell (need 3 or more)"
    elif per_round > threshold_mib * MIB:
        verdict = "grows every round: a leak"
    else:
        verdict = "flat after round 1: a one-time cache"
    return {
        "rounds": len(private_bytes),
        "round1_bytes": round1,
        "later_per_round_bytes": per_round,
        "stayed_bytes": private_bytes[-1] - start_bytes,
        "verdict": verdict,
    }


def alive_types(answer: dict, top: int = 15) -> list[dict]:
    """The `types` of a qml.objects answer that have more alive than at the mark."""
    rows = [t for t in answer.get("types", []) if t.get("alive", 0) > 0]
    return sorted(rows, key=lambda t: -t["alive"])[:top]


def private_bytes_of(answer: dict) -> int:
    return int(answer["process"]["private_bytes"])


def check_window(
    copy: object,
    window_id: str,
    index: int,
    rounds: int,
    settle_s: float,
    round_wait_s: float,
    sleep: object = time.sleep,
) -> dict:
    """One window: mark, N open/close rounds, settle, release, then read what stayed."""
    copy.call("qml.objects", {"mark": True})
    before = f"leak-{index}-before"
    copy.call("facts.keep", {"name": before})
    start = private_bytes_of(copy.call("perf.memory"))
    per_round: list[int] = []
    for _ in range(rounds):
        opened = copy.call("window.open", {"id": window_id, "wait": True})
        title = opened.get("title") or opened.get("window") or ""
        if not title:
            titles = [
                w["title"] for w in copy.call("window.list") if not w.get("popup")
            ]
            title = titles[-1] if titles else ""
        sleep(round_wait_s)
        copy.call("window.close", {"window": title, "wait": True})
        sleep(round_wait_s)
        per_round.append(private_bytes_of(copy.call("perf.memory")))
    sleep(settle_s)
    released = copy.call("perf.memory", {"release": True})
    after_release = int(
        released.get("release", {})
        .get("after", {})
        .get("private_bytes", per_round[-1] if per_round else start)
    )
    after = f"leak-{index}-after"
    copy.call("facts.keep", {"name": after})
    compared = copy.call("facts.compare", {"a": before, "b": after})
    objects = copy.call("qml.objects", {"since": True, "top": 50})
    result = analyse(per_round, start)
    result.update(
        window=window_id,
        private_after_release_bytes=after_release,
        stayed_after_release_bytes=after_release - start,
        alive_types=alive_types(objects),
        differences=compared.get("differences", [])[:20],
    )
    return result


def format_report(results: list[dict]) -> str:
    lines = []
    for r in results:
        lines += [
            f"{r['window']}: {r['verdict']}",
            f"  round 1 (apart): {r['round1_bytes'] / MIB:+.1f} MiB",
            f"  later rounds: {r['later_per_round_bytes'] / MIB:+.2f} MiB per round",
            f"  stayed after the release: {r['stayed_after_release_bytes'] / MIB:+.1f} "
            "MiB",
        ]
        lines += [
            f"  alive {t['alive']:5}  {t['type_name']} ({t.get('file') or '-'})"
            for t in r["alive_types"]
        ] or ["  no QML types left alive"]
    return "\n".join(lines)


def main(argv: list[str] | None = None) -> int:
    p = argparse.ArgumentParser(
        description="Open and close windows N times in a test copy; report what stays."
    )
    p.add_argument("--home", required=True, help="test home folder (on E:)")
    p.add_argument(
        "--window",
        action="append",
        help="menu command id of a window (repeatable; default tools.options)",
    )
    p.add_argument(
        "--rounds",
        type=int,
        default=5,
        help="open/close rounds per window (3 or more tells leak from cache)",
    )
    p.add_argument(
        "--settle",
        type=float,
        default=30.0,
        help="seconds to settle before the release (default 30)",
    )
    p.add_argument(
        "--round-wait",
        type=float,
        default=2.0,
        help="seconds after each open and each close",
    )
    p.add_argument(
        "--copy-from",
        help="a data folder to copy into the test home (the real one is only read)",
    )
    p.add_argument("--exe")
    p.add_argument("--json", action="store_true")
    a = p.parse_args(argv)
    windows = a.window or list(DEFAULT_WINDOWS)
    minutes = max(
        1, round(len(windows) * (a.rounds * a.round_wait * 2 + a.settle) / 60)
    )
    for _ in range(3):
        print(
            BANNER.format(windows=len(windows), rounds=a.rounds, minutes=minutes),
            flush=True,
        )
    results: list[dict] = []
    with test_copy.RealDataGuard():
        with test_copy.start(
            a.home, exe=a.exe, args=["--qml-census"], copy_from=a.copy_from
        ) as copy:
            for i, w in enumerate(windows):
                results.append(
                    check_window(copy, w, i, a.rounds, a.settle, a.round_wait)
                )
    print(json.dumps(results, indent=1) if a.json else format_report(results))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
