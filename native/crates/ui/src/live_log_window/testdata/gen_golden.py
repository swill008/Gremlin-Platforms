# -*- coding: utf-8; -*-
# SPDX-License-Identifier: GPL-3.0-only
"""Writes golden.json: what the Python Live Log Reader models (DebugLog, LiveLog,
InputMonitor in gremlin/ui/live_debug.py) do for scripted scenarios over fakes.
The Rust rules in live_log_window.rs replay the same scenarios.

Run from the repo root with the Poetry venv Python (a temporary USERPROFILE is made):
    python native/crates/ui/src/live_log_window/testdata/gen_golden.py
The Python model is read from `frozen_live_debug.py` beside this file (a copy of
gremlin/ui/live_debug.py, so the golden can be regenerated after the Python file is
deleted)."""

# ruff: noqa: ANN001, ANN002, ANN003, ANN201, ANN202, ANN204, ANN205, ANN401, E402, E501, I001, F401

from __future__ import annotations

import importlib.util
import json
import os
import sys
import tempfile
import types
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE
while not (ROOT / "gremlin").is_dir():
    ROOT = ROOT.parent
os.environ["USERPROFILE"] = tempfile.mkdtemp(prefix="h16_home_")
os.environ.setdefault("QT_QPA_PLATFORM", "offscreen")
sys.path.insert(0, str(ROOT))

from PySide6 import QtGui  # noqa: E402

import gremlin.windows_event_hook as _hooks  # noqa: E402

# No keyboard or mouse hook on this PC, whatever the modules start on import.
_hooks.enabled = False

import gremlin.activity_log  # noqa: E402,F401
import gremlin.config  # noqa: E402
import gremlin.input_monitor as im  # noqa: E402
import gremlin.log_feed as lf  # noqa: E402
import gremlin.util  # noqa: E402


def load_model():
    frozen = HERE / "frozen_live_debug.py"
    path = frozen if frozen.exists() else ROOT / "gremlin" / "ui" / "live_debug.py"
    spec = importlib.util.spec_from_file_location("frozen_live_debug", path)
    mod = importlib.util.module_from_spec(spec)
    sys.modules["frozen_live_debug"] = mod
    spec.loader.exec_module(mod)
    return mod


ld = load_model()

DOC_RAW: list = []


class FakeCursor:
    MoveOperation = QtGui.QTextCursor.MoveOperation
    MoveMode = QtGui.QTextCursor.MoveMode

    def __init__(self, doc):
        pass

    def movePosition(self, op, mode=None, n=1):
        DOC_RAW.append(["move", op.name, n if mode is not None else 0])
        return True

    def insertBlock(self):
        DOC_RAW.append(["block"])

    def insertHtml(self, html):
        DOC_RAW.append(["html", html])

    def removeSelectedText(self):
        DOC_RAW.append(["remove"])


class FakeGui:
    QTextCursor = FakeCursor
    QGuiApplication = QtGui.QGuiApplication
    QDesktopServices = QtGui.QDesktopServices


def doc_ops(brief=False):
    """The raw cursor calls as the two document steps the Rust rules emit."""
    ops, i = [], 0
    while i < len(DOC_RAW):
        if DOC_RAW[i] == ["move", "End", 0]:
            had = False
            i += 1
            if DOC_RAW[i] == ["block"]:
                had = True
                i += 1
            ops.append(["append", had, trim(DOC_RAW[i][1], brief)])
            i += 1
        elif DOC_RAW[i] == ["move", "Start", 0]:
            ops.append(["drop", DOC_RAW[i + 1][2]])
            i += 3
        else:
            raise AssertionError(DOC_RAW[i])
    DOC_RAW.clear()
    return ops


class FakeConfig:
    store: dict = {}

    def register(self, *args):
        pass

    def exists(self, *key):
        return tuple(key) in FakeConfig.store

    def value(self, *key):
        return FakeConfig.store.get(tuple(key), "")

    def set(self, *args):
        FakeConfig.store[tuple(args[:-1])] = args[-1]
        CFG_WRITES.append([list(args[:-1])[-1], args[-1]])


CFG_WRITES: list = []
FEED: list = []
FEED_CALLS: list = []
RUNNING = [False]
TMP = tempfile.TemporaryDirectory(prefix="h16_logs_")
DIR = Path(TMP.name)
FLUSHES = [0]
IM = {"on": False, "version": 0, "entries": []}


def install_fakes():
    ld._profile_running = lambda: RUNNING[0]
    gremlin.util.logs_dir = lambda: DIR
    gremlin.config.Configuration = FakeConfig
    ld.QtGui = FakeGui
    ld.time = types.SimpleNamespace(strftime=lambda fmt: "12:34:56")
    lf.last_seq = lambda: FEED[-1]["seq"] if FEED else 0
    lf.entries_after = lambda seq: [
        types.SimpleNamespace(**e) for e in FEED if e["seq"] > seq
    ]
    lf.start = lambda: FEED_CALLS.append("start")
    lf.stop = lambda: FEED_CALLS.append("stop")

    def feed_clear():
        FEED_CALLS.append("clear")
        FEED.clear()

    lf.clear = feed_clear
    gremlin.activity_log.log_path = lambda: DIR / "logs.txt"
    gremlin.activity_log.flush = lambda: FLUSHES.__setitem__(0, FLUSHES[0] + 1)
    im.enabled = lambda: IM["on"]
    im.set_enabled = lambda on: IM.__setitem__("on", bool(on))
    im.version = lambda: IM["version"]
    im.entries = lambda: [tuple(e) for e in IM["entries"]]

    def im_clear():
        IM["entries"] = []
        IM["version"] += 1

    im.clear = im_clear


def reset_env():
    for p in DIR.iterdir():
        p.unlink()
    FakeConfig.store = {}
    CFG_WRITES.clear()
    FEED.clear()
    FEED_CALLS.clear()
    RUNNING[0] = False
    FLUSHES[0] = 0
    DOC_RAW.clear()
    IM.update(on=False, version=0, entries=[])


def env_op(op):
    kind = op[0]
    if kind == "write":
        path = DIR / op[1]
        path.write_bytes(op[2].encode("utf-8"))
        os.utime(path, ns=(op[3], op[3]))
    elif kind == "write_repeat":  # name, line, count, mtime
        path = DIR / op[1]
        path.write_bytes((op[2] * op[3]).encode("utf-8"))
        os.utime(path, ns=(op[4], op[4]))
    elif kind == "delete":
        (DIR / op[1]).unlink()
    elif kind == "feed":
        for rank, source, text in op[1]:
            seq = (FEED[-1]["seq"] if FEED else 0) + 1
            FEED.append({"rank": rank, "source": source, "text": text, "seq": seq})
    elif kind == "feed_gen":  # prefix, count: rank 1, source System
        for i in range(op[2]):
            seq = (FEED[-1]["seq"] if FEED else 0) + 1
            FEED.append({"rank": 1, "source": "System", "text": f"{op[1]} {i}", "seq": seq})
    elif kind == "running":
        RUNNING[0] = op[1]
    elif kind == "cfg":
        FakeConfig.store[tuple(op[1])] = op[2]
    elif kind == "im_add":
        IM["entries"].append(list(op[1]))
        IM["version"] += 1
    else:
        return False
    return True


def trim(html, brief):
    if not brief:
        return html
    return [len(html), html[:120], html[-120:]]


def snapshot_log(log, brief):
    return {
        "file": log.file, "level": log.level, "find": log.find, "live": log.live,
        "startEmpty": log.startEmpty, "session": log.session,
        "path": "LOGS" if log.file == "all" else os.path.basename(log.path),
        "shownCount": log.shownCount,
        "totalCount": log.totalCount, "exists": log.exists,
        "truncated": log.truncated, "tailKilobytes": log.tailKilobytes,
        "loggingOn": log.loggingOn, "running": log.running,
        "html": trim(log.html, brief),
    }


class Doc:
    def textDocument(self):
        return object()


def run_debug(scenario):
    reset_env()
    log = ld.DebugLog()
    events: list = []
    log.changed.connect(lambda: events.append("changed"))
    log.appended.connect(lambda: events.append("appended"))
    log.countsChanged.connect(lambda: events.append("countsChanged"))
    brief = scenario.get("brief", False)
    steps = []
    for op in scenario["ops"]:
        result = None
        if env_op(op):
            pass
        elif op[0] == "attach":
            log.attachView(Doc())
        elif op[0] == "set":
            setattr(log, op[1], op[2])
        elif op[0] in ("refresh", "loadWhole", "showFile", "clearView", "clear"):
            getattr(log, op[0])()
        elif op[0] == "restore":
            result = log.restoreChoices()
        elif op[0] == "saveTab":
            log.saveTab(op[1])
        elif op[0] == "copyShown":
            result = log._shown_text()
        elif op[0] == "saveTo":
            result = log.saveTo(str(DIR / op[1]))
            result = [result, (DIR / op[1]).read_text(encoding="utf-8") if result else ""]
        else:
            raise AssertionError(op)
        steps.append({
            "events": events[:], "doc": doc_ops(brief), "state": snapshot_log(log, brief),
            "result": result, "cfg": CFG_WRITES[:], "feed": FEED_CALLS[:],
        })
        events.clear()
        CFG_WRITES.clear()
        FEED_CALLS.clear()
    return {"name": scenario["name"], "ops": scenario["ops"], "brief": brief, "steps": steps}


def run_live_log(scenario):
    reset_env()
    log = ld.LiveLog()
    events: list = []
    log.textChanged.connect(lambda: events.append("textChanged"))
    steps = []
    for op in scenario["ops"]:
        if env_op(op):
            pass
        else:
            getattr(log, op[0])()
        steps.append({
            "events": events[:], "text": log.text, "path": os.path.basename(log.path),
            "flushes": FLUSHES[0],
        })
        events.clear()
    return {"name": scenario["name"], "ops": scenario["ops"], "steps": steps}


def run_monitor(scenario):
    reset_env()
    mon = ld.InputMonitor()
    events: list = []
    mon.changed.connect(lambda: events.append("changed"))
    steps = []
    for op in scenario["ops"]:
        if env_op(op):
            pass
        elif op[0] == "set":
            setattr(mon, op[1], op[2])
        elif op[0] in ("refresh", "clear"):
            getattr(mon, op[0])()
        else:
            raise AssertionError(op)
        steps.append({
            "events": events[:],
            "state": {
                "monitoring": mon.monitoring, "find": mon.find,
                "showUnbound": mon.showUnbound, "mutedColor": mon.mutedColor,
                "running": mon.running, "shownCount": mon.shownCount,
                "totalCount": mon.totalCount, "html": mon.html,
            },
            "copy": "\n".join(text for _r, text in mon._shown),
        })
        events.clear()
    return {"name": scenario["name"], "ops": scenario["ops"], "steps": steps}


T = 1_700_000_000_000_000_000
SYS = (
    "2026-12-01 10:00:00  [System]  INFO     Started\n"
    "2026-12-01 10:00:01  [System]  WARNING  Careful <b>&\n"
    "2026-12-01 10:00:02  [System]  ERROR    Broke \"it\" 'x'\n"
    "Traceback (most recent call last):\n  File \"a.py\", line 1\nValueError: bad\n"
    "2026-12-01 10:00:03,123 DEBUG chatty\n"
    "no stamp but first\n"
)
USER = (
    "2026-12-01 10:00:01  [Scripts]  INFO     script says hi\n"
    "2026-12-01 10:00:02  script no level\n"
)
EVENT = "2026-12-01 10:00:01  [Events]  WARNING  event warn\n"
QT = "2026-12-01 10:00:00  [Qt]  ERROR    qt err\n"

DEBUG_SCENARIOS = [
    {"name": "file_view", "ops": [
        ["refresh"],
        ["write", "system.log", SYS, T],
        ["refresh"], ["refresh"],
        ["set", "level", "Warning"],
        ["set", "level", "bogus"],
        ["set", "find", "  CAREFUL "],
        ["set", "level", "All"], ["set", "find", ""],
        ["set", "warningColor", "#111111"], ["set", "errorColor", "#222"],
        ["set", "dividerColor", "#333"],
        ["copyShown"],
        ["write", "system.log", SYS + "2026-12-01 10:00:09  [System]  ERROR    more\n", T + 5],
        ["refresh"],
        ["set", "file", "user"], ["set", "file", "user"],
        ["write", "user.log", USER, T + 1],
        ["refresh"],
        ["set", "file", "nope"],
        ["set", "file", "event"],
        ["delete", "system.log"],
        ["set", "file", "system"],
        ["clear"],
        ["running", True], ["refresh"], ["running", False], ["refresh"],
        ["cfg", ["global", "general", "log-level"], "Off"],
        ["refresh"],
    ]},
    {"name": "big_file", "ops": [
        ["write_repeat", "system.log",
         "2026-12-01 10:00:00  [System]  INFO     0123456789abcdef0123456789abcdef\n",
         12000, T],
        ["refresh"],
        ["loadWhole"],
        ["refresh"],
        ["set", "file", "user"],
        ["set", "file", "system"],
    ], "brief": True},
    {"name": "all_logs", "ops": [
        ["write", "system.log", SYS, T],
        ["write", "user.log", USER, T + 1],
        ["write", "event.log", EVENT, T + 2],
        ["write", "qt.log", QT, T + 3],
        ["set", "file", "all"],
        ["refresh"],
        ["set", "level", "Error"],
        ["set", "find", "err"],
        ["write", "qt.log", QT + "2026-12-01 10:00:05  [Qt]  ERROR    err two\n", T + 9],
        ["refresh"], ["refresh"],
        ["set", "level", "All"], ["set", "find", ""],
        ["delete", "qt.log"],
        ["refresh"],
        ["clear"],
        ["set", "file", "system"],
    ]},
    {"name": "live_keeps_file", "ops": [
        ["write", "system.log", SYS, T],
        ["attach"],
        ["set", "file", "system"],
        ["refresh"],
        ["set", "live", True],
        ["feed", [[1, "System", "2026-12-01 11:00:00  [System]  INFO     live one"],
                  [2, "Scripts", "2026-12-01 11:00:01  [Scripts]  WARNING  live two"],
                  [3, "Events", "2026-12-01 11:00:02  [Events]  ERROR    live three"]]],
        ["refresh"],
        ["feed", [[0, "System", "debug four"]]],
        ["refresh"],
        ["set", "level", "Warning"],
        ["set", "find", "THREE"],
        ["feed", [[3, "Events", "no match"], [3, "Events", "three again"]]],
        ["refresh"],
        ["set", "find", ""], ["set", "level", "All"],
        ["set", "file", "user"],
        ["set", "file", "event"],
        ["refresh"],
        ["clearView"],
        ["feed", [[1, "System", "after clear"]]],
        ["refresh"],
        ["set", "live", False],
        ["set", "live", False],
        ["feed", [[1, "System", "while stopped"]]],
        ["refresh"],
        ["copyShown"],
        ["clearView"],
        ["set", "live", True],
        ["showFile"],
        ["set", "live", False],
        ["showFile"],
        ["refresh"],
    ]},
    {"name": "live_no_view", "ops": [
        ["write", "system.log", SYS, T],
        ["set", "file", "all"],
        ["write", "event.log", EVENT, T + 1],
        ["refresh"],
        ["set", "live", True],
        ["feed", [[1, "System", "x"]]],
        ["refresh"],
        ["attach"],
        ["feed", [[1, "System", "y"]]],
        ["refresh"],
        ["set", "live", False],
        ["set", "file", "system"],
        ["clear"],
        ["saveTo", "saved.txt"],
    ]},
    {"name": "live_start_empty", "ops": [
        ["cfg", ["global", "internal", "live-start-empty"], True],
        ["write", "system.log", SYS, T],
        ["attach"],
        ["refresh"],
        ["set", "live", True],
        ["feed", [[1, "System", "first"]]],
        ["refresh"],
        ["set", "startEmpty", False],
        ["set", "live", False],
        ["set", "live", True],
        ["refresh"],
        ["set", "live", False],
    ]},
    {"name": "live_cap", "brief": True, "ops": [
        ["attach"],
        ["set", "live", True],
        ["feed_gen", "row", 15000],
        ["refresh"],
        ["feed_gen", "more", 9000],
        ["refresh"],
        ["feed", [[1, "System", "tail"]]],
        ["set", "find", "tail"],
        ["set", "find", ""],
        ["refresh"],
    ]},
    {"name": "restore_choices", "ops": [
        ["write", "system.log", SYS, T],
        ["restore"],
        ["cfg", ["global", "internal", "live-log-file"], "all"],
        ["cfg", ["global", "internal", "live-log-level"], "Error"],
        ["cfg", ["global", "internal", "live-log-tab"], "2"],
        ["restore"],
        ["cfg", ["global", "internal", "live-log-file"], "gone"],
        ["cfg", ["global", "internal", "live-log-level"], "Nope"],
        ["cfg", ["global", "internal", "live-log-tab"], "9"],
        ["restore"],
        ["cfg", ["global", "internal", "live-log-tab"], "x"],
        ["restore"],
        ["saveTab", 3], ["saveTab", 4], ["saveTab", -1],
        ["cfg", ["global", "internal", "live-log-file"], "user"],
        ["set", "live", True],
        ["restore"],
        ["set", "live", False],
        ["restore"],
    ]},
]

LIVE_LOG_SCENARIOS = [
    {"name": "config_tab", "ops": [
        ["refresh"],
        ["write", "logs.txt", "line one\nline two\n", T],
        ["refresh"], ["refresh"],
        ["write", "logs.txt", "line one\nline two\nline three\n", T + 1],
        ["refresh"],
        ["write", "logs.txt", "line one\nline two\nline three\n", T + 2],
        ["refresh"],
        ["clear"],
        ["refresh"],
        ["delete", "logs.txt"],
        ["refresh"],
    ]},
]

MONITOR_SCENARIOS = [
    {"name": "monitor", "ops": [
        ["refresh"],
        ["im_add", ["ran", "Stick Button 1 -> vJoy 1 Button 1"]],
        ["im_add", ["none", "Stick Button 2 <dim> & none"]],
        ["refresh"], ["refresh"],
        ["set", "showUnbound", False],
        ["set", "find", " BUTTON 1"],
        ["set", "find", ""],
        ["set", "showUnbound", True],
        ["set", "mutedColor", "#444444"],
        ["set", "monitoring", True],
        ["set", "monitoring", True],
        ["running", True], ["refresh"],
        ["clear"],
        ["set", "monitoring", False],
    ]},
]


def main():
    install_fakes()
    golden = {
        "debug": [run_debug(s) for s in DEBUG_SCENARIOS],
        "live_log": [run_live_log(s) for s in LIVE_LOG_SCENARIOS],
        "monitor": [run_monitor(s) for s in MONITOR_SCENARIOS],
        "pure": pure_cases(),
    }
    out = HERE / "golden.json"
    out.write_text(json.dumps(golden, ensure_ascii=False, indent=1), encoding="utf-8")
    print("wrote", out)


def pure_cases():
    texts = [SYS, USER, "", "\n\n", "plain\n  indented\n2026-12-01 10:00:00 INFO x\ttab\r\nCRLF\r\n",
             "2026-12-01 10:00:00,5 ERROR a\n2026-12-01 10:00:01 CRITICAL b\n2026-12-01 10:00:02 WARNINGS c\n"]
    out = {"entries": [], "filter": [], "tagged": [], "merged": [], "html": []}
    for text in texts:
        entries = ld.debug_entries(text)
        out["entries"].append({"text": text, "entries": [list(e) for e in entries]})
        for level in ("All", "Info", "Warning", "Error", "weird"):
            for find in ("", " THE ", "x"):
                out["filter"].append({
                    "entries": [list(e) for e in entries], "level": level, "find": find,
                    "result": [list(e) for e in ld.filter_entries(entries, level, find)],
                })
        out["tagged"].append({
            "entries": [list(e) for e in entries],
            "result": [list(e) for e in ld.tagged(entries, "Qt")],
        })
        out["html"].append({
            "rows": [[r, t] for r, t in entries + [(99, "── Live started ──"), (-1, "dim <&>")]],
            "result": ld._html(entries + [(99, "── Live started ──"), (-1, "dim <&>")],
                               {"warn": "#w", "error": "#e", "divider": "#d", "muted": "#m"}),
        })
    out["merged"].append({
        "files": {"System": SYS, "Scripts": USER, "Events": EVENT, "Qt": QT},
        "result": [list(e) for e in ld.merged_entries(
            {"System": SYS, "Scripts": USER, "Events": EVENT, "Qt": QT})],
    })
    out["merged"].append({"files": {}, "result": []})
    out["tag_source"] = [
        {"text": t, "result": ld._tag_source(t)}
        for t in ("2026-12-01 10:00:00 [Qt] x", "[Events] y", "2026-12-01 10:00:00 plain", "")
    ]
    return out


if __name__ == "__main__":
    main()
