# ruff: noqa
# SPDX-License-Identifier: GPL-3.0-only
"""Computes the expected results for the Rust `process_paths` tests (J1-G).

python test/golden_files/make_process_paths_expected.py <repo root> test/golden_files/process_paths_expected.json
(run with a temporary USERPROFILE; it sets one itself; nothing reads a real process).

Runs the pure parts of gremlin/process_paths.py over a fixed set of inputs: the path
keys (`_key`, `_name`), `game_path_problems`, `old_tester_entry`, `tester_path_problem`,
`started_before`, `stale_text`, and `_filetime` under a fixed zone (TZ=XYZ-5, UTC+5 with no
daylight saving), so the Rust conversion can be checked with an offset it is given.
Dates are written as ISO text."""

import datetime
import json
import os
import pathlib
import sys
import tempfile

# A fixed zone for _filetime (read once by the C runtime, so before any local time).
os.environ["TZ"] = "XYZ-5"

ROOT = pathlib.Path(sys.argv[1])
OUT = pathlib.Path(sys.argv[2])
sys.path.insert(0, str(ROOT))
os.chdir(ROOT)
tmp = pathlib.Path(tempfile.mkdtemp(prefix="pp-gen-"))
os.environ["USERPROFILE"] = str(tmp / "home")
os.environ["HOME"] = str(tmp / "home")

from gremlin import process_paths as pp  # noqa: E402

PATHS = [
    "", " ", ".", "..", "a", "A", r"C:\Games\Sim.exe", r"c:/games/SIM.exe",
    r"  C:\Games\Sim.exe  ", "C:\\Games\\\\Sim.exe", r"C:\Games\.\Sim.exe",
    r"C:\Games\x\..\Sim.exe", r"C:\..\Sim.exe", r"C:\Games\..\..\Sim.exe",
    r"C:Sim.exe", r"C:", "C:\\\\", "C:/", r"\Games\Sim.exe", "\\\\", r"\\server\share",
    r"\\server\share\dir\Sim.exe", r"\\?\C:\Games\Sim.exe", r"\\?\UNC\server\share\a\..\b",
    r"\\.\pipe\x", r"..\Games", r"..\..\a\.\b", r"a\b\c\..\..\..\..", r"a\..",
    "\u00c4\u00d6\u00dc\\\u00df.EXE", "\u01c4.exe", "\u0130.exe", "\u03a3.exe", "C:\\ABC\\\u03a3",
    r"tester\Gremlin Input Tester.exe", r"C:\Tools\Gremlin Input Tester.EXE",
    "C:\\a b\\c.exe\t", "x\x00y", r"C:\Games\Sim.exe.", "C:\\Games\\Sim.exe ",
    "\u00a0C:\\a\u00a0",
]

out = {}
out["key"] = [[p, pp._key(p), pp._name(p)] for p in PATHS]

GAMES = [
    [{"path": r"C:\Games\Sim.exe"}, {"path": r"D:\Other\Sim.EXE"}, {"path": ""}, {}],
    [{"path": r"C:\Games\Sim.exe"}],
    [],
    [{"path": r"C:\a\b.exe"}, {"path": "c:/A/B.exe"}],
]
IMAGES = [
    [r"C:\Games\Sim.exe", r"E:\Copy\sim.exe", r"e:\copy\SIM.EXE", "", r"C:\x\other.exe",
     r"D:\Other\Sim.exe", r"E:\Copy\Sim.exe"],
    [r"C:\Games\Sim.exe"],
    [r"C:\a\b.exe", r"C:\A\.\B.exe", r"Z:\b.exe"],
    [],
]
out["game_path_problems"] = [
    {"games": g, "images": i, "result": pp.game_path_problems(g, i)}
    for g in GAMES for i in IMAGES
]

CUR = r"C:\Tools\Gremlin Input Tester.exe"
APPS = [
    [],
    [CUR],
    [r"D:\old\Gremlin Input Tester.exe"],
    [r"D:\old\Gremlin Input Tester.exe", CUR],
    [CUR.upper(), r"D:\old\Gremlin Input Tester.exe"],
    [r"D:\old\gremlin input tester.EXE", r"E:\x\Gremlin Input Tester.exe"],
    [r"D:\x\Other.exe"],
    ["  c:/tools/gremlin input tester.exe "],
]
out["tester"] = []
for apps in APPS:
    for cur in (CUR, "", r"C:\Tools\..\Tools\Gremlin Input Tester.exe", r"E:\x\Gremlin Input Tester.exe"):
        out["tester"].append({
            "apps": apps, "current": cur,
            "old": pp.old_tester_entry(apps, cur),
            "problem": pp.tester_path_problem(apps, cur),
        })


def dt(text):
    return None if text is None else datetime.datetime.fromisoformat(text)


def iso(value):
    return None if value is None else value.isoformat()


PROGRAMS = [
    (r"C:\Games\Sim.exe", "2026-01-01T10:00:00"),
    (r"c:\games\SIM.exe", "2026-01-01T09:00:00"),
    (r"C:\Games\Sim.exe", "2026-01-01T12:00:00"),
    (r"C:\Tools\Gremlin Input Tester.exe", "2026-01-01T08:30:00.250000"),
    (r"C:\Other\x.exe", "2026-01-01T07:00:00"),
    (r"C:\Games\NoStart.exe", None),
    ("", "2026-01-01T07:00:00"),
    (r"C:\Games\Late.exe", "2026-01-01T11:00:00"),
]
LISTED = [
    [r"C:\Games\Sim.exe", r"C:\Tools\Gremlin Input Tester.exe", r"C:\Games\NoStart.exe", ""],
    [r"C:\Games\Late.exe"],
    [],
    [""],
]
WHENS = [None, "2026-01-01T10:00:00", "2026-01-01T09:00:00", "2026-01-01T11:00:00",
         "2026-01-01T08:30:00.250000", "2026-01-02T00:00:00"]
out["started_before"] = []
for listed in LISTED:
    for when in WHENS:
        progs = [(p, dt(s)) for p, s in PROGRAMS]
        got = pp.started_before(progs, listed, dt(when))
        out["started_before"].append({
            "programs": [[p, s] for p, s in PROGRAMS],
            "listed": listed, "when": when,
            "result": [[p, iso(s)] for p, s in got],
        })

out["stale_text"] = []
for path in (r"C:\Games\Sim.exe", r"C:\Tools\Gremlin Input Tester.exe", "  C:\a\b.exe ",
             "gremlin input tester.EXE", "noext"):
    for start, change in (("2026-01-01T08:05:00", "2026-01-01T13:07:00"),
                          ("2026-03-04T23:59:59.999999", "2026-03-05T00:00:00")):
        out["stale_text"].append({
            "path": path, "start": start, "change": change,
            "text": pp.stale_text(path, dt(start), dt(change)),
        })

TICKS = [0, -5, 1, 9, 10, 116444736000000000, 132000000000000000, 133500000000000000,
         133500000000000009, 133500000012345670, 160000000000000000, 2650467743990000000,
         3000000000000000000]
out["filetime"] = []
for t in TICKS:
    try:
        r = pp._filetime(t)
        out["filetime"].append([t, iso(r)])
    except (OverflowError, ValueError, OSError) as exc:
        out["filetime"].append([t, "error:" + type(exc).__name__])

OUT.parent.mkdir(parents=True, exist_ok=True)
OUT.write_text(json.dumps(out, indent=1, ensure_ascii=False) + "\n", encoding="utf-8")
print("wrote", OUT)
