# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""The parity corpus: the behaviour suite run through two programs, compared.

    python tools/parity_corpus.py [--rust-exe PATH] [--tests PATH] [-k EXPR]

The corpus is test/behaviour (profiles plus input sequences, driven only
through the test API, spec 13 S32-S37). It runs once on today's Python
program and once on the built Rust app (both in test mode, off-screen, a
temporary user folder, fake vJoy). After each test a recorder reads the
program's outputs (`test.read_outputs`: every vJoy write in order, keys,
mouse, Xbox) and its mode through the same client the tests use, and the
two runs are compared test by test. Any difference, any test that fails on
either program, or a program that ran no test, fails the run with a diff
(RP-TESTS finding 4; proposal section 4 of claude/plans/rust-port-process.md).

The file is also the pytest plugin that records (`-p parity_corpus`); the
runner starts pytest with tools/ on PYTHONPATH.
"""

from __future__ import annotations

import argparse
import difflib
import json
import os
import pathlib
import shutil
import subprocess
import sys
import tempfile
import time
from typing import Any

import pytest

ROOT = pathlib.Path(__file__).resolve().parents[1]
BASELINE = pathlib.Path(__file__).resolve().parent / "parity_baseline.json"
DEFAULT_RUST_EXE = ROOT / "native" / "target" / "debug" / "gremlin_app.exe"
OUT_ENV = "GREMLIN_PARITY_OUT"
# Outcomes that are not a failure: a test the suite itself marks xfail or
# skips (the same on both programs, or the diff shows it).
FINE = {"passed", "skipped", "xfailed"}


# --- the recorder (pytest plugin) -------------------------------------------

_records: dict[str, dict[str, Any]] = {}


def _read_program(item: Any) -> dict[str, Any]:  # noqa: ANN401
    record: dict[str, Any] = {}
    # test/parity_ui: what the program's windows showed and did (Ui.transcript).
    windows = getattr(item.funcargs.get("ui"), "transcript", None)
    if windows is not None:
        record["windows"] = windows
    view = item.funcargs.get("gremlin")
    if view is None:
        return record
    try:
        record.update(outputs=view.outputs(), mode=view.mode())
    except Exception as e:  # the program died or the call failed
        record["read_error"] = f"{type(e).__name__}: {e}"
    return record


@pytest.hookimpl(hookwrapper=True)
def pytest_runtest_call(item: Any) -> Any:  # noqa: ANN401
    """After each test's body, read what the program did (before the
    fixture's reset clears it)."""
    yield
    _records.setdefault(item.nodeid, {}).update(_read_program(item))


@pytest.hookimpl(hookwrapper=True)
def pytest_runtest_makereport(item: Any, call: Any) -> Any:  # noqa: ANN401
    outcome = yield
    report = outcome.get_result()
    # The call phase decides; a setup skip or error has no call phase.
    if report.when == "call" or (report.when == "setup" and not report.passed):
        record = _records.setdefault(item.nodeid, {})
        word = report.outcome
        if hasattr(report, "wasxfail"):
            word = "xfailed" if report.skipped else "xpassed"
        record["outcome"] = word
        if report.failed:
            record["failure"] = str(report.longrepr)[-1500:]


def pytest_sessionfinish(session: Any, exitstatus: int) -> None:  # noqa: ANN401
    path = os.environ.get(OUT_ENV)
    if path:
        pathlib.Path(path).write_text(
            json.dumps(_records, indent=1, sort_keys=True), encoding="utf-8"
        )


# Tests whose output depends on real time even in test mode: a Relative vJoy
# axis moves on its own thread while the stick is off centre, so how many
# writes happened, and the last value, depend on the machine's speed (the
# tests themselves use pytest.approx). Those are compared on the controls
# written and the final axes within LOOSE_TOLERANCE, not write by write.
LOOSE_TESTS = ("test_axis_relative_",)
LOOSE_TOLERANCE = 0.1


# --- the runner -------------------------------------------------------------


def _python_dll_dir() -> str:
    """The folder with python313.dll: the Rust app embeds Python for user
    scripts and needs it on PATH (a venv's own folder has no copy)."""
    return str(pathlib.Path(getattr(sys, "base_prefix", sys.prefix)))


def run_corpus(
    label: str, program: str, args: argparse.Namespace, work: pathlib.Path
) -> tuple[dict[str, dict[str, Any]], int, float]:
    """One pass of the corpus on one program. `program` is the value for
    GREMLIN_BEHAVIOUR_PROGRAM ("" is today's Python program)."""
    home = work / f"home-{label}"
    home.mkdir()
    out = work / f"{label}.json"
    env = dict(os.environ)
    env.update(
        USERPROFILE=str(home),
        HOME=str(home),
        GREMLIN_BEHAVIOUR_PROGRAM=program,
        GREMLIN_OFFLINE="1",
        QT_QPA_PLATFORM="offscreen",
        PYTHONUNBUFFERED="1",
        PYTHONUTF8="1",
        PYTHONPATH=os.pathsep.join(
            [str(ROOT / "tools"), env.get("PYTHONPATH", "")]
        ).rstrip(os.pathsep),
        PATH=_python_dll_dir() + os.pathsep + env.get("PATH", ""),
    )
    env[OUT_ENV] = str(out)
    # Never real hardware: the suite's guards stay on (test/vjoy_guard.py).
    env.pop("GREMLIN_REAL_VJOY", None)
    command = [
        sys.executable,
        "-m",
        "pytest",
        args.tests,
        "-p",
        "parity_corpus",
        "-p",
        "no:cacheprovider",
        "-v",
        "-q",
        "--tb=short",
        "--basetemp",
        str(work / f"tmp-{label}"),
    ]
    if args.k:
        command += ["-k", args.k]
    print(
        f"== {label}: {' '.join(command[2:5])} "
        f"(program: {program or 'python joystick_gremlin.py'})",
        flush=True,
    )
    started = time.monotonic()
    code = subprocess.run(command, cwd=ROOT, env=env, check=False).returncode
    took = time.monotonic() - started
    records = json.loads(out.read_text(encoding="utf-8")) if out.is_file() else {}
    print(
        f"== {label}: pytest exit {code}, {len(records)} tests, {took:.0f} s",
        flush=True,
    )
    return records, code, took


def _pretty(record: dict[str, Any]) -> list[str]:
    shown = {k: v for k, v in record.items() if k != "failure"}
    return json.dumps(shown, indent=1, sort_keys=True).splitlines()


def _loose(record: dict[str, Any]) -> dict[str, Any]:
    """The record of a time-driven test: the write list becomes the set of
    controls written, and the axes (compared by `_loose_axes_differ`) go."""
    shown = json.loads(json.dumps(record))
    for device in shown.get("outputs", {}).get("vjoy", {}).values():
        device["changes"] = sorted(
            {(c["kind"], c["id"]) for c in device.get("changes", [])}
        )
        device["axes"] = {}
    return shown


def _loose_axes_differ(a: dict[str, Any], b: dict[str, Any]) -> list[str]:
    out: list[str] = []
    da = a.get("outputs", {}).get("vjoy", {})
    db = b.get("outputs", {}).get("vjoy", {})
    for dev in sorted(set(da) | set(db)):
        xa = da.get(dev, {}).get("axes", {})
        xb = db.get(dev, {}).get("axes", {})
        for axis in sorted(set(xa) | set(xb)):
            if abs(xa.get(axis, 0.0) - xb.get(axis, 0.0)) > LOOSE_TOLERANCE:
                out.append(
                    f"vJoy {dev} axis {axis}: python {xa.get(axis)} "
                    f"rust {xb.get(axis)} (more than {LOOSE_TOLERANCE})"
                )
    return out


def compare(
    py: dict[str, dict[str, Any]], rs: dict[str, dict[str, Any]]
) -> tuple[list[str], dict[str, str]]:
    """(problems, differences): problems are the readable failures other
    than output differences (a test failing, a program that ran nothing, a
    test on one program only); differences map a test id to its diff."""
    problems: list[str] = []
    differences: dict[str, str] = {}
    for label, records in (("Python", py), ("Rust", rs)):
        ran = [r for r in records.values() if r.get("outcome") != "skipped"]
        if not ran:
            problems.append(f"{label}: no test ran (all skipped, or none found)")
        for node, record in sorted(records.items()):
            if record.get("outcome", "none") not in FINE:
                problems.append(
                    f"{label}: {node} {record.get('outcome', 'did not finish')}\n"
                    + str(record.get("failure", ""))
                )
    for node in sorted(set(py) | set(rs)):
        if node not in py or node not in rs:
            side = "Rust only" if node in rs else "Python only"
            problems.append(f"{node}: ran on one program only ({side})")
            continue
        if any(name in node for name in LOOSE_TESTS):
            extra = _loose_axes_differ(py[node], rs[node])
            a, b = _pretty(_loose(py[node])), _pretty(_loose(rs[node]))
            if extra:
                differences[node] = "\n".join(extra)
                continue
        else:
            a, b = _pretty(py[node]), _pretty(rs[node])
        if a != b:
            diff = "\n".join(
                difflib.unified_diff(a, b, "python", "rust", lineterm="", n=3)
            )
            differences[node] = diff
    return problems, differences


def _read_baseline() -> dict[str, str]:
    """Known output differences (test id -> note), like the lint baseline:
    allowed until fixed, a new one fails."""
    if not BASELINE.is_file():
        return {}
    return dict(json.loads(BASELINE.read_text(encoding="utf-8"))["known_differences"])


def _write_baseline(known: dict[str, str], differences: dict[str, str]) -> None:
    notes = {n: known.get(n, "open: not yet looked at") for n in sorted(differences)}
    BASELINE.write_text(
        json.dumps({"known_differences": notes}, indent=1) + "\n", encoding="utf-8"
    )


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    parser.add_argument(
        "--rust-exe",
        default=str(DEFAULT_RUST_EXE),
        help="the built Rust app (default: native/target/debug)",
    )
    parser.add_argument(
        "--python-program",
        default="",
        help="the Python program's command line (default: "
        "python joystick_gremlin.py of this checkout)",
    )
    parser.add_argument(
        "--tests",
        default="test/behaviour",
        help="the corpus folder (default: test/behaviour)",
    )
    parser.add_argument("-k", default="", help="pytest -k expression")
    parser.add_argument(
        "--update-baseline",
        action="store_true",
        help="write the differences found into parity_baseline.json",
    )
    parser.add_argument(
        "--keep", action="store_true", help="keep the work folder (records and homes)"
    )
    args = parser.parse_args(argv)

    exe = pathlib.Path(args.rust_exe)
    if not exe.is_file():
        print(
            f"The Rust app is not built: {exe}\n"
            "  cargo build -p gremlin_app --locked   (in native/)",
            file=sys.stderr,
        )
        return 2
    work = pathlib.Path(tempfile.mkdtemp(prefix="gremlin-parity-"))
    try:
        py, _, py_s = run_corpus("python", args.python_program, args, work)
        rs, _, rs_s = run_corpus("rust", f'"{exe}"', args, work)
        problems, differences = compare(py, rs)
        print(
            f"\nParity corpus: {len(py)} tests on Python ({py_s:.0f} s), "
            f"{len(rs)} on Rust ({rs_s:.0f} s)"
        )
        known = _read_baseline()
        if args.update_baseline:
            _write_baseline(known, differences)
            print(f"baseline written: {len(differences)} known difference(s)")
            return 1 if problems else 0
        new = {n: d for n, d in differences.items() if n not in known}
        for node, note in sorted(known.items()):
            if node in differences:
                print(f"known difference: {node}  ({note})")
            else:
                print(f"now the same, remove from {BASELINE.name}: {node}")
        if problems or new:
            print(
                f"\nFAILED: {len(problems)} problem(s), {len(new)} new difference(s)\n"
            )
            print("\n\n".join(problems))
            for node, diff in sorted(new.items()):
                print(f"\nDIFFERENCE {node}\n{diff}")
            return 1
        old = len(differences) - len(new)
        print(
            f"OK: {len(py) - old} tests give the same outputs on both "
            f"programs; {old} differ as listed in {BASELINE.name}."
        )
        return 0
    finally:
        if args.keep:
            print(f"work folder kept: {work}")
        else:
            shutil.rmtree(work, ignore_errors=True)


if __name__ == "__main__":
    sys.exit(main())
