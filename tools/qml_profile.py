# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""Wraps Qt's qmlprofiler.exe for a Gremlin-Platforms test copy and always writes a
.qtd recording (read it with tools/qtd_summary.py). Standard library only.

  python tools/qml_profile.py attach --port 52431 --preset memory --seconds 90 --out
  E:\\...\\editor.qtd
      Attaches to a running copy that has the QML debug server on (`qml.debug.status`
      names the port; the server listens on 127.0.0.1 only). Records for --seconds, then
      writes.
  python tools/qml_profile.py launch --test-home E:\\RustBuild\\mem\\prof --preset speed
  --out x.qtd
      qmlprofiler starts a test copy itself (with --qml-debug=profiler, so only the
      profiler set is loaded) and records start-up too. Ends after --seconds.

Presets: memory = memory, pixmapcache, creating, compiling; speed = javascript, binding,
handlingsignal, scenegraph, animations, painting; all = no filter. Only the profiler set
is ever asked for. A hard time limit (--seconds, default 120) ends the recording; if the
tool does not answer in time it is ended by its own pid. Attach is meant for a test
copy; the
user's own copy only on the user's OK. The real data folder is
fingerprinted before and after a launch.

Unverified until the first real run (left for the build check): qmlprofiler's
interactive command words and its exit behaviour.
"""

from __future__ import annotations

import argparse
import subprocess
import sys
import time
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import test_copy  # noqa: E402

QMLPROFILER = Path("C:/Qt/6.11.2/msvc2022_64/bin/qmlprofiler.exe")
PRESETS = {
    "memory": ("memory", "pixmapcache", "creating", "compiling"),
    "speed": (
        "javascript",
        "binding",
        "handlingsignal",
        "scenegraph",
        "animations",
        "painting",
    ),
    "all": (),
}
PROFILER_SET = "--qml-debug=profiler"
DEFAULT_SECONDS = 120.0


def features(preset: str) -> tuple[str, ...]:
    if preset not in PRESETS:
        raise SystemExit(f"unknown preset {preset!r}; one of {', '.join(PRESETS)}")
    return PRESETS[preset]


def _feature_args(preset: str) -> list[str]:
    names = features(preset)
    return ["--include", ",".join(names)] if names else []


def attach_command(
    port: int, out: Path, preset: str, profiler: Path = QMLPROFILER
) -> list[str]:
    """qmlprofiler attached to 127.0.0.1:port, driven through its interactive
    commands."""
    return [
        str(profiler),
        "--attach",
        "127.0.0.1",
        "--port",
        str(port),
        "--interactive",
        "-o",
        str(out),
        *_feature_args(preset),
    ]


def launch_command(
    home: Path,
    out: Path,
    preset: str,
    exe: Path | str | None = None,
    profiler: Path = QMLPROFILER,
) -> list[str]:
    """qmlprofiler starts the test copy itself; the copy gets the profiler set alone."""
    copy = test_copy.build_command(home, exe=exe, args=[PROFILER_SET])
    return [str(profiler), "-o", str(out), *_feature_args(preset), "--force", *copy]


def interactive_script(seconds: float, out: Path) -> list[tuple[float, str]]:
    """(delay before sending, text) pairs for the interactive session: record, wait,
    stop, write, quit."""
    return [(0.0, "r\n"), (seconds, "r\n"), (1.0, f"o {out}\n"), (1.0, "q\n")]


def _drive(
    proc: subprocess.Popen, script: list[tuple[float, str]], limit_s: float
) -> bool:
    """Sends the script to the process; True if it ended in time, False if it had to be
    ended."""
    deadline = time.monotonic() + limit_s
    try:
        for delay, text in script:
            end = min(time.monotonic() + delay, deadline)
            while time.monotonic() < end:
                if proc.poll() is not None:
                    return True
                time.sleep(0.1)
            if proc.stdin and proc.poll() is None:
                proc.stdin.write(text)
                proc.stdin.flush()
        proc.wait(timeout=max(1.0, deadline - time.monotonic()))
        return True
    except (subprocess.TimeoutExpired, OSError):
        return False


def _end(proc: subprocess.Popen) -> None:
    """Ends the process we started, by its own handle."""
    if proc.poll() is None:
        proc.terminate()
        try:
            proc.wait(timeout=10)
        except subprocess.TimeoutExpired:
            proc.kill()
            proc.wait(timeout=10)


def _finish(out: Path, ended_in_time: bool) -> int:
    """Always leaves a file: an empty marker one when the recording did not produce
    any."""
    if not out.is_file():
        out.parent.mkdir(parents=True, exist_ok=True)
        out.write_text("", encoding="utf-8")
        print(f"no recording was written; left an empty {out}")
        return 1
    print(
        f"wrote {out} ({out.stat().st_size} bytes)"
        + ("" if ended_in_time else "; ended at the time limit")
    )
    return 0 if ended_in_time or out.stat().st_size else 1


def run_attach(a: argparse.Namespace) -> int:
    out = Path(a.out)
    out.parent.mkdir(parents=True, exist_ok=True)
    proc = subprocess.Popen(
        attach_command(a.port, out, a.preset, Path(a.profiler)),
        stdin=subprocess.PIPE,
        text=True,
    )
    try:
        ok = _drive(proc, interactive_script(a.seconds, out), a.seconds + 30)
    finally:
        _end(proc)
    return _finish(out, ok)


def run_launch(a: argparse.Namespace) -> int:
    home = test_copy.check_home(Path(a.test_home))
    out = Path(a.out)
    out.parent.mkdir(parents=True, exist_ok=True)
    home.mkdir(parents=True, exist_ok=True)
    with test_copy.RealDataGuard():
        proc = subprocess.Popen(
            launch_command(home, out, a.preset, a.exe, Path(a.profiler)),
            stdin=subprocess.PIPE,
            text=True,
        )
        try:
            try:
                proc.wait(timeout=a.seconds)
                ok = True
            except subprocess.TimeoutExpired:
                ok = False
        finally:
            _end(proc)
    return _finish(out, ok)


def main(argv: list[str] | None = None) -> int:
    p = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    p.add_argument(
        "--profiler", default=str(QMLPROFILER), help="path of qmlprofiler.exe"
    )
    sub = p.add_subparsers(dest="mode", required=True)
    for name in ("attach", "launch"):
        s = sub.add_parser(name)
        s.add_argument("--preset", choices=sorted(PRESETS), default="memory")
        s.add_argument(
            "--seconds",
            type=float,
            default=DEFAULT_SECONDS,
            help="hard time limit (default 120)",
        )
        s.add_argument("--out", required=True, help="the .qtd file (always written)")
    sub.choices["attach"].add_argument("--port", type=int, required=True)
    sub.choices["launch"].add_argument("--test-home", required=True)
    sub.choices["launch"].add_argument("--exe")
    a = p.parse_args(argv)
    if a.mode == "attach":
        return run_attach(a)
    return run_launch(a)


if __name__ == "__main__":
    raise SystemExit(main())
