# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""Read-only reader for a Save Diagnostics zip (a "support report").

    python tools/bundle_report.py <zip>                 one-page summary
    python tools/bundle_report.py <zip> --search REGEX  matching lines (file, line)
    python tools/bundle_report.py <zip> --compare <zip2>  what differs between two zips

The summary shows the doctor's list (the README.txt block that starts
"Doctor:"), the previous run (the system.log line about a run that did not end
cleanly), the versions, the newest start's environment, the log's errors and
the last memory lines of trace.log. Anything a zip does not hold is said, never
guessed. Stdlib only; never writes anything and never extracts the zip.
"""

from __future__ import annotations

import argparse
import json
import re
import sys
import zipfile
from pathlib import Path

# One zip entry is read up to this many bytes; the rest is dropped and said.
MAX_ENTRY_BYTES = 32 * 1024 * 1024

_LEVEL_LINE = re.compile(
    r"^(\d{4}-\d\d-\d\d \d\d:\d\d:\d\d)(?:,\d{3})?\s+"
    r"(DEBUG|INFO|WARNING|ERROR|CRITICAL)\s+(.*)$"
)
_TRACE_MEMORY = re.compile(r"^(\d\d:\d\d:\d\d\.\d{3})\s+(.*?)\s{2,}MEMORY\s+(.*)$")
_PREVIOUS = re.compile(r"did not end cleanly|previous run", re.IGNORECASE)

Bundle = dict[str, str]


def load(path: str | Path) -> Bundle:
    """The text of every entry of the zip, by entry name (bad bytes replaced)."""
    out: Bundle = {}
    with zipfile.ZipFile(path) as zf:
        for info in zf.infolist():
            if info.is_dir():
                continue
            with zf.open(info) as f:
                data = f.read(MAX_ENTRY_BYTES + 1)
            text = data[:MAX_ENTRY_BYTES].decode("utf-8", errors="replace")
            if len(data) > MAX_ENTRY_BYTES:
                text += "\n[cut: the entry is larger than the reader's limit]\n"
            out[info.filename] = text
    return out


def _lines(bundle: Bundle, name: str) -> list[str]:
    return bundle.get(name, "").splitlines()


def _log_names(bundle: Bundle, stem: str) -> list[str]:
    """`logs/<stem>` and its rotated copies, oldest first (`.2`, `.1`, the file)."""
    base = f"logs/{stem}"
    rotated = sorted(
        (n for n in bundle if re.fullmatch(re.escape(base) + r"\.\d+", n)),
        key=lambda n: -int(n.rsplit(".", 1)[1]),
    )
    return rotated + ([base] if base in bundle else [])


def doctor_lines(bundle: Bundle) -> list[str]:
    """The README's doctor block: from the line "Doctor:" to the next blank line."""
    lines = _lines(bundle, "README.txt")
    for i, line in enumerate(lines):
        if line.strip().startswith("Doctor:"):
            block = [line]
            for more in lines[i + 1 :]:
                if not more.strip():
                    break
                block.append(more)
            return block
    return []


def previous_run(bundle: Bundle) -> str | None:
    """The newest system.log line that says the last run did not end cleanly."""
    found = None
    for name in _log_names(bundle, "system.log"):
        for line in _lines(bundle, name):
            if _PREVIOUS.search(line):
                found = line.strip()
    return found


def versions(bundle: Bundle) -> dict[str, object]:
    try:
        data = json.loads(bundle.get("versions.json", ""))
    except ValueError:
        return {}
    return data if isinstance(data, dict) else {}


def _flatten(value: object, prefix: str = "") -> dict[str, str]:
    if isinstance(value, dict):
        out: dict[str, str] = {}
        for key, item in value.items():
            out.update(_flatten(item, f"{prefix}.{key}" if prefix else str(key)))
        return out
    if isinstance(value, list):
        return {prefix: json.dumps(value, sort_keys=True)}
    return {prefix: str(value)}


def environment(bundle: Bundle) -> dict[str, str]:
    """The newest start's environment (last readable line of
    start-environments.jsonl)."""
    newest: dict[str, str] = {}
    for line in _lines(bundle, "logs/start-environments.jsonl"):
        try:
            data = json.loads(line)
        except ValueError:
            continue
        if isinstance(data, dict):
            newest = _flatten(data)
    return newest


def log_problems(bundle: Bundle) -> tuple[dict[str, int], list[str]]:
    """(count per level in system.log, its ERROR and CRITICAL lines in file order)."""
    counts: dict[str, int] = {}
    errors: list[str] = []
    for name in _log_names(bundle, "system.log"):
        for line in _lines(bundle, name):
            m = _LEVEL_LINE.match(line)
            if not m:
                continue
            counts[m.group(2)] = counts.get(m.group(2), 0) + 1
            if m.group(2) in ("ERROR", "CRITICAL"):
                errors.append(f"{m.group(1)} {m.group(2)} {m.group(3)}")
    return counts, errors


def memory_lines(bundle: Bundle) -> list[str]:
    """Every MEMORY line of trace.log (and rotated copies), as `time control detail`."""
    out: list[str] = []
    for name in _log_names(bundle, "trace.log"):
        for line in _lines(bundle, name):
            m = _TRACE_MEMORY.match(line)
            if m:
                out.append(f"{m.group(1)}  {m.group(2)}  {m.group(3)}")
    return out


def summary(bundle: Bundle, errors_shown: int = 8, memory_shown: int = 5) -> str:
    out: list[str] = ["Support report"]
    readme = _lines(bundle, "README.txt")
    made = next((ln for ln in readme if ln.startswith("Made:")), None)
    out.append(made if made else "Made: not in the zip (no README.txt line)")
    out.append(f"Files: {len(bundle)}")

    out += ["", "Doctor"]
    doctor = doctor_lines(bundle)
    out += [f"  {ln}" for ln in doctor] if doctor else ["  none in README.txt"]

    out += ["", "Previous run"]
    prev = previous_run(bundle)
    out.append(
        f"  {prev}" if prev else "  no line about a run that did not end cleanly"
    )

    out += ["", "Versions"]
    vers = versions(bundle)
    out += (
        [f"  {k}: {v}" for k, v in vers.items()]
        if vers
        else ["  versions.json not read"]
    )

    out += ["", "Environment (newest start)"]
    env = environment(bundle)
    out += (
        [f"  {k}: {v}" for k, v in sorted(env.items())] if env else ["  none recorded"]
    )

    counts, errors = log_problems(bundle)
    out += ["", "Log"]
    if counts:
        out.append("  " + ", ".join(f"{k} {v}" for k, v in sorted(counts.items())))
    else:
        out.append("  no system.log lines")
    shown = errors[-errors_shown:]
    if len(errors) > len(shown):
        out.append(f"  last {len(shown)} of {len(errors)} errors:")
    out += [f"  {ln}" for ln in shown]

    out += ["", "Memory"]
    mem = memory_lines(bundle)
    if mem:
        shown = min(memory_shown, len(mem))
        out.append(f"  {len(mem)} MEMORY lines in trace.log; the last {shown}:")
        out += [f"  {ln}" for ln in mem[-memory_shown:]]
    else:
        out.append("  no MEMORY lines in trace.log")
    return "\n".join(out) + "\n"


def search(
    bundle: Bundle, pattern: str, ignore_case: bool = True
) -> list[tuple[str, int, str]]:
    """(file, line number from 1, line) of every line matching the regular expression.

    A pattern that is not a valid regular expression is searched as plain text.
    """
    flags = re.IGNORECASE if ignore_case else 0
    try:
        rx = re.compile(pattern, flags)
    except re.error:
        rx = re.compile(re.escape(pattern), flags)
    hits: list[tuple[str, int, str]] = []
    for name in sorted(bundle):
        for number, line in enumerate(bundle[name].splitlines(), 1):
            if rx.search(line):
                hits.append((name, number, line))
    return hits


def compare(a: Bundle, b: Bundle) -> str:
    """What differs between two zips: files, versions, environment, doctor, levels."""
    out: list[str] = ["Compare (A -> B)"]

    only_a = sorted(set(a) - set(b))
    only_b = sorted(set(b) - set(a))
    out += ["", "Files"]
    out += [f"  only in A: {n}" for n in only_a]
    out += [f"  only in B: {n}" for n in only_b]
    if not only_a and not only_b:
        out.append("  same names")

    def diff(title: str, left: dict[str, str], right: dict[str, str]) -> None:
        out.extend(["", title])
        rows = [
            f"  {k}: {left.get(k, '(none)')} -> {right.get(k, '(none)')}"
            for k in sorted(set(left) | set(right))
            if left.get(k) != right.get(k)
        ]
        out.extend(rows or ["  same"])

    diff("Versions", _flatten(versions(a)), _flatten(versions(b)))
    diff("Environment (newest start)", environment(a), environment(b))

    da, db = doctor_lines(a), doctor_lines(b)
    out += ["", "Doctor"]
    rows = [f"  only in A: {ln}" for ln in da if ln not in db]
    rows += [f"  only in B: {ln}" for ln in db if ln not in da]
    out += rows or ["  same"]

    ca, _ = log_problems(a)
    cb, _ = log_problems(b)
    diff(
        "Log lines per level",
        {k: str(v) for k, v in ca.items()},
        {k: str(v) for k, v in cb.items()},
    )
    return "\n".join(out) + "\n"


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description="Read a Save Diagnostics zip.")
    parser.add_argument("zip", help="the diagnostics zip")
    parser.add_argument(
        "--search", metavar="REGEX", help="print matching lines with file and line"
    )
    parser.add_argument(
        "--case", action="store_true", help="make --search case sensitive"
    )
    parser.add_argument("--compare", metavar="ZIP2", help="compare with a second zip")
    args = parser.parse_args(argv)
    try:
        first = load(args.zip)
        second = load(args.compare) if args.compare else None
    except (OSError, zipfile.BadZipFile) as error:
        print(f"Cannot read the zip: {error}", file=sys.stderr)
        return 2
    if args.search is not None:
        hits = search(first, args.search, ignore_case=not args.case)
        for name, number, line in hits:
            print(f"{name}:{number}: {line}")
        print(f"{len(hits)} matching lines")
        return 0 if hits else 1
    if second is not None:
        sys.stdout.write(compare(first, second))
        return 0
    sys.stdout.write(summary(first))
    return 0


if __name__ == "__main__":
    sys.exit(main())
