# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""Reads a Qt QML Profiler recording (.qtd, as tools/qml_profile.py writes it) without
Qt Creator. Standard library only.

  python tools/qtd_summary.py trace.qtd [--top 20] [--json]
  python tools/qtd_summary.py --diff before.qtd after.qtd [--json]

Prints: pictures by decoded size (width x height x 4, largest first, with the load
count), creation cost per QML file (count, total and self time), compile cost per
file, the slowest bindings and signal handlers, and the JavaScript heap over time
(used and allocated per second). --diff shows before and after.

The layout is the one qmlprofiler 6.11.2 writes: <eventData> holds <event index=...>
with
child elements (<type>, <filename>, <line>, <details>, <cacheEventType>,
<memoryEventType>) and the ranges follow as <range startTime= duration= eventIndex=
width= height= amount=/> (times in nanoseconds). Picture event kinds: 0 size known,
3 loading started. Memory event kinds: 0 heap page, 1 large item, 2 small item.
"""

from __future__ import annotations

import argparse
import json
import sys
import xml.etree.ElementTree as ET
from collections import defaultdict
from pathlib import Path

NS = 1_000_000_000
PIXMAP_LOAD_KIND = "3"
HEAP_PAGE_KIND = "0"
HEAP_USED_KINDS = ("1", "2")


def _attr(attrib: object, name: str, default: str = "") -> str:
    return attrib.get(name, default)


def _num(text: str, default: float = 0.0) -> float:
    try:
        return float(text)
    except ValueError:
        return default


class Trace:
    """events: index -> {type, file, line, details}; ranges: [{start, dur, event,
    attrs}]."""

    def __init__(self) -> None:
        self.events: dict[int, dict] = {}
        self.ranges: list[dict] = []


def parse(path: Path | str) -> Trace:
    t = Trace()
    for _ev, el in ET.iterparse(str(path), events=("end",)):
        if el.tag == "event":
            idx = int(_num(el.attrib.get("index", "-1"), -1))
            f = {c.tag: (c.text or "") for c in el}
            t.events[idx] = {
                "type": f.get("type", "").lower(),
                "file": f.get("filename", ""),
                "line": f.get("line", ""),
                "details": f.get("details") or f.get("displayname", ""),
                "cache_kind": f.get("cacheEventType", ""),
                "memory_kind": f.get("memoryEventType", ""),
            }
            el.clear()
        elif el.tag == "range":
            t.ranges.append(
                {
                    "start": _num(_attr(el.attrib, "startTime")),
                    "dur": _num(_attr(el.attrib, "duration")),
                    "event": int(_num(_attr(el.attrib, "eventIndex"), -1)),
                    "attrs": dict(el.attrib),
                }
            )
            el.clear()
    return t


def _file_name(ev: dict) -> str:
    """The QML file of an event: its filename, else the details if they name one."""
    name = ev["file"] or (
        ev["details"] if ev["details"].lower().endswith((".qml", ".js")) else ""
    )
    return name.replace("\\", "/").rsplit("/", 1)[-1] if name else "(unknown)"


def _self_times(ranges: list[dict]) -> list[float]:
    """Self time of each range: its duration minus its direct children's (nesting by
    time)."""
    order = sorted(
        range(len(ranges)), key=lambda i: (ranges[i]["start"], -ranges[i]["dur"])
    )
    selfs = [r["dur"] for r in ranges]
    stack: list[int] = []
    for i in order:
        r = ranges[i]
        while (
            stack
            and ranges[stack[-1]]["start"] + ranges[stack[-1]]["dur"] <= r["start"]
        ):
            stack.pop()
        if stack:
            selfs[stack[-1]] -= r["dur"]
        stack.append(i)
    return [max(0.0, s) for s in selfs]


def _group(trace: Trace, kinds: tuple[str, ...], key: object) -> dict[str, dict]:
    chosen = [
        r for r in trace.ranges if trace.events.get(r["event"], {}).get("type") in kinds
    ]
    selfs = _self_times(chosen)
    out: dict[str, dict] = defaultdict(
        lambda: {"count": 0, "total_ms": 0.0, "self_ms": 0.0}
    )
    for r, s in zip(chosen, selfs):
        row = out[key(trace.events[r["event"]])]
        row["count"] += 1
        row["total_ms"] += r["dur"] / 1e6
        row["self_ms"] += s / 1e6
    return dict(out)


def pictures(trace: Trace) -> list[dict]:
    """One row per picture file: decoded size (the largest seen), bytes (w x h x 4),
    loads."""
    seen: dict[str, dict] = {}
    for r in trace.ranges:
        ev = trace.events.get(r["event"], {})
        if ev.get("type") != "pixmapcache":
            continue
        name = (
            _file_name(ev)
            if _file_name(ev) != "(unknown)"
            else (ev["details"] or "(unknown)")
        )
        row = seen.setdefault(
            name, {"file": name, "width": 0, "height": 0, "bytes": 0, "loads": 0}
        )
        if "width" in r["attrs"]:
            w, h = (
                int(_num(r["attrs"].get("width", "0"))),
                int(_num(r["attrs"].get("height", "0"))),
            )
            if w * h > row["width"] * row["height"]:
                row.update(width=w, height=h, bytes=w * h * 4)
        if ev["cache_kind"] == PIXMAP_LOAD_KIND:
            row["loads"] += 1
    return sorted(seen.values(), key=lambda p: -p["bytes"])


def heap(trace: Trace) -> list[dict]:
    """JavaScript heap per second: allocated (heap pages) and used (small and large
    items), in bytes."""
    deltas: dict[int, list[float]] = defaultdict(lambda: [0.0, 0.0])
    for r in trace.ranges:
        ev = trace.events.get(r["event"], {})
        if ev.get("type") != "memoryallocation":
            continue
        kind = ev["memory_kind"]
        amount = _num(r["attrs"].get("amount", "0"))
        second = int(r["start"] // NS)
        if kind == HEAP_PAGE_KIND:
            deltas[second][0] += amount
        elif kind in HEAP_USED_KINDS:
            deltas[second][1] += amount
    out, allocated, used = [], 0.0, 0.0
    for second in sorted(deltas):
        allocated += deltas[second][0]
        used += deltas[second][1]
        out.append(
            {
                "second": second,
                "allocated_bytes": int(allocated),
                "used_bytes": int(used),
            }
        )
    return out


def summarize(trace: Trace, top: int = 20) -> dict:
    creating = _group(trace, ("creating",), _file_name)
    compiling = _group(trace, ("compiling",), _file_name)
    bindings = _group(
        trace,
        ("binding", "handlingsignal"),
        lambda e: f"{e['details'] or '(no text)'} [{_file_name(e)}:{e['line']}]",
    )
    pics = pictures(trace)

    def rank(d: dict[str, dict], by: str) -> list[dict]:
        return [
            dict(name=k, **v) for k, v in sorted(d.items(), key=lambda kv: -kv[1][by])
        ][:top]

    return {
        "pictures": pics[:top],
        "pictures_total_bytes": sum(p["bytes"] for p in pics),
        "creation": rank(creating, "total_ms"),
        "compile": rank(compiling, "total_ms"),
        "slowest_bindings": rank(bindings, "total_ms"),
        "heap": heap(trace),
    }


def diff(a: dict, b: dict) -> dict:
    """What changed from summary a to summary b: pictures, creation and compile totals,
    the heap peak."""

    def by_name(rows: list[dict], key: str, value: str) -> dict[str, float]:
        return {r[key]: r[value] for r in rows}

    def delta(x: dict[str, float], y: dict[str, float]) -> list[dict]:
        rows = [
            {
                "name": n,
                "before": x.get(n, 0),
                "after": y.get(n, 0),
                "change": y.get(n, 0) - x.get(n, 0),
            }
            for n in sorted(set(x) | set(y))
        ]
        return sorted((r for r in rows if r["change"]), key=lambda r: -abs(r["change"]))

    peak = lambda s: max((h["used_bytes"] for h in s["heap"]), default=0)  # noqa: E731
    return {
        "pictures_bytes": delta(
            by_name(a["pictures"], "file", "bytes"),
            by_name(b["pictures"], "file", "bytes"),
        ),
        "pictures_total": {
            "before": a["pictures_total_bytes"],
            "after": b["pictures_total_bytes"],
        },
        "creation_ms": delta(
            by_name(a["creation"], "name", "total_ms"),
            by_name(b["creation"], "name", "total_ms"),
        ),
        "compile_ms": delta(
            by_name(a["compile"], "name", "total_ms"),
            by_name(b["compile"], "name", "total_ms"),
        ),
        "heap_peak_used_bytes": {"before": peak(a), "after": peak(b)},
    }


def _mib(n: float) -> str:
    return f"{n / 1048576:.2f} MiB"


def text(s: dict) -> str:
    lines = [f"Pictures by decoded size (total {_mib(s['pictures_total_bytes'])})"]
    lines += [
        f"  {p['width']}x{p['height']}  {_mib(p['bytes']):>10}  loaded {p['loads']}x  "
        f"{p['file']}"
        for p in s["pictures"]
    ]
    for title, key in (
        ("Creation cost per QML file", "creation"),
        ("Compile cost per QML file", "compile"),
    ):
        lines += ["", title]
        lines += [
            f"  {r['count']:6}x  total {r['total_ms']:9.1f} ms  self "
            f"{r['self_ms']:9.1f} ms  {r['name']}"
            for r in s[key]
        ]
    lines += ["", "Slowest bindings and signal handlers"]
    lines += [
        f"  {r['count']:6}x  total {r['total_ms']:9.1f} ms  {r['name']}"
        for r in s["slowest_bindings"]
    ]
    lines += ["", "JavaScript heap per second"]
    lines += [
        f"  {h['second']:5} s  used {_mib(h['used_bytes']):>10}  allocated "
        f"{_mib(h['allocated_bytes']):>10}"
        for h in s["heap"]
    ]
    return "\n".join(lines)


def diff_text(d: dict) -> str:
    t = d["pictures_total"]
    lines = [
        f"Pictures total: {_mib(t['before'])} -> {_mib(t['after'])}",
        f"Heap peak used: {_mib(d['heap_peak_used_bytes']['before'])} -> "
        f"{_mib(d['heap_peak_used_bytes']['after'])}",
    ]
    for title, key, unit in (
        ("Picture bytes", "pictures_bytes", "B"),
        ("Creation", "creation_ms", "ms"),
        ("Compile", "compile_ms", "ms"),
    ):
        lines += ["", title]
        lines += [
            f"  {r['change']:+12.1f} {unit}  ({r['before']:.1f} -> {r['after']:.1f})  "
            f"{r['name']}"
            for r in d[key]
        ]
    return "\n".join(lines)


def main(argv: list[str] | None = None) -> int:
    p = argparse.ArgumentParser(description="Summarise a QML Profiler .qtd recording.")
    p.add_argument("files", nargs="+", help="one .qtd (two with --diff: before, after)")
    p.add_argument("--diff", action="store_true", help="compare two recordings")
    p.add_argument("--json", action="store_true", help="print JSON for agents")
    p.add_argument("--top", type=int, default=20)
    a = p.parse_args(argv)
    if a.diff != (len(a.files) == 2):
        p.error("--diff takes exactly two files; without it, one")
    try:
        summaries = [summarize(parse(f), a.top) for f in a.files]
    except (ET.ParseError, OSError) as e:
        print(f"cannot read the recording: {e}", file=sys.stderr)
        return 1
    result = diff(*summaries) if a.diff else summaries[0]
    print(
        json.dumps(result, indent=1)
        if a.json
        else (diff_text(result) if a.diff else text(result))
    )
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
