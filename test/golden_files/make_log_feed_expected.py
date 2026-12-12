# ruff: noqa
# SPDX-License-Identifier: GPL-3.0-only
"""Computes the expected results for the Rust live log feed owner (J2W5-FEED-OWNER).

python test/golden_files/make_log_feed_expected.py <repo root> test/golden_files/log_feed_expected.json
(run with a temporary USERPROFILE; it sets one itself).

Drives the real `gremlin.log_feed` and `gremlin.log_level.apply_log_level` over the real
`logging` loggers system, user and event, each with a stand-in file handler (a list) at the
Diagnostic logs level, through a script of steps (apply a level, start, stop, log a record,
clear, add a listener, read entries after a number). After each step it records the feed's
state, the lines the file handlers got, and how often the listeners ran. The text of a caught
line starts with a local time stamp; it is written as <T> (the Rust replay puts its own in)."""

import json
import logging
import os
import pathlib
import re
import sys
import tempfile

ROOT = pathlib.Path(sys.argv[1])
OUT = pathlib.Path(sys.argv[2])
sys.path.insert(0, str(ROOT))
os.chdir(ROOT)
tmp = pathlib.Path(tempfile.mkdtemp(prefix="logfeed-gen-"))
os.environ["USERPROFILE"] = str(tmp / "home")
os.environ["HOME"] = str(tmp / "home")

import gremlin.windows_event_hook as _hooks  # noqa: E402

# No keyboard or mouse hook on this PC, whatever the modules start on import.
_hooks.enabled = False

from gremlin import log_feed, log_level  # noqa: E402

SAVED = {"level": None}


class FakeConfiguration:
    """The saved Diagnostic logs level (the settings owner is Rust and not loaded here)."""

    def exists(self, *key):
        return SAVED["level"] is not None

    def value(self, *key):
        return SAVED["level"]


log_level.Configuration = FakeConfiguration

NAMES = ("system", "user", "event")
FIXED = {"t": 0.0}
_make = logging.getLogRecordFactory()


def factory(*args, **kwargs):
    record = _make(*args, **kwargs)
    record.created = FIXED["t"]
    return record


logging.setLogRecordFactory(factory)


class Lines(logging.Handler):
    def __init__(self):
        super().__init__(logging.WARNING)
        self.lines = []

    def emit(self, record):
        self.lines.append(f"{record.levelname} {record.getMessage()}")


files = {}
for name in NAMES:
    handler = Lines()
    logger = logging.getLogger(name)
    logger.addHandler(handler)
    logger.setLevel(logging.WARNING)
    logger.propagate = False
    files[name] = handler

calls = {"n": 0, "raise": 0}


def listener():
    calls["n"] += 1


def bad_listener():
    calls["raise"] += 1
    raise RuntimeError("boom")


STAMP = re.compile(r"^\d{4}-\d\d-\d\d \d\d:\d\d:\d\d")


def entry_json(entry):
    assert STAMP.match(entry.text), entry.text
    return {
        "rank": entry.rank,
        "source": entry.source,
        "text": "<T>" + entry.text[19:],
        "seq": entry.seq,
    }


def snapshot():
    gates = {}
    for name in NAMES:
        logger = logging.getLogger(name)
        gates[name] = {
            "disabled": logger.disabled,
            "level": logger.level,
            "file_level": files[name].level,
        }
    return {
        "active": log_feed.active(),
        "last_seq": log_feed.last_seq(),
        "version_changed": None,
        "entries": [entry_json(e) for e in log_feed.entries()],
        "files": {name: list(files[name].lines) for name in NAMES},
        "calls": calls["n"],
        "raised": calls["raise"],
        "gates": gates,
    }


LEVELS = {"DEBUG": logging.DEBUG, "INFO": logging.INFO, "WARNING": logging.WARNING, "ERROR": logging.ERROR}
steps = []
results = []


def run(step):
    op = step["op"]
    extra = {}
    if op == "apply":
        log_level.apply_log_level(step["level"])
    elif op == "start":
        log_feed.start()
    elif op == "stop":
        log_feed.stop()
    elif op == "log":
        FIXED["t"] = step["t"]
        logging.getLogger(step["logger"]).log(LEVELS[step["level"]], step["msg"])
    elif op == "clear":
        log_feed.clear()
    elif op == "listener":
        log_feed.add_listener(listener)
    elif op == "bad_listener":
        log_feed.add_listener(bad_listener)
    elif op == "reassert":
        log_feed.reassert()
    elif op == "after":
        extra["after"] = [entry_json(e) for e in log_feed.entries_after(step["seq"])]
    elif op == "saved":
        # the Diagnostic logs level the feed returns to on stop
        SAVED["level"] = step["level"]
    results.append({"step": step, "state": snapshot(), **extra})


script = [
    {"op": "apply", "level": "Warning"},
    {"op": "log", "logger": "system", "level": "INFO", "msg": "before start, info", "t": 1000000000.0},
    {"op": "log", "logger": "system", "level": "WARNING", "msg": "before start, warning", "t": 1000000001.0},
    {"op": "listener"},
    {"op": "bad_listener"},
    {"op": "listener"},
    {"op": "start"},
    {"op": "start"},
    {"op": "log", "logger": "system", "level": "DEBUG", "msg": "debug while running", "t": 1000000002.0},
    {"op": "log", "logger": "user", "level": "INFO", "msg": "script line\nsecond line", "t": 1000000003.0},
    {"op": "log", "logger": "event", "level": "ERROR", "msg": "event error", "t": 1000000004.0},
    {"op": "log", "logger": "user", "level": "WARNING", "msg": "script warning", "t": 1000000005.0},
    {"op": "after", "seq": 2},
    {"op": "apply", "level": "Error"},
    {"op": "log", "logger": "event", "level": "INFO", "msg": "event info under Error", "t": 1000000006.0},
    {"op": "log", "logger": "system", "level": "ERROR", "msg": "system error", "t": 1000000007.0},
    {"op": "apply", "level": "Off"},
    {"op": "log", "logger": "user", "level": "ERROR", "msg": "user error under Off", "t": 1000000008.0},
    {"op": "log", "logger": "system", "level": "ERROR", "msg": "system error under Off", "t": 1000000009.0},
    {"op": "reassert"},
    {"op": "clear"},
    {"op": "log", "logger": "event", "level": "WARNING", "msg": "after clear", "t": 1000000010.0},
    {"op": "after", "seq": 0},
    {"op": "saved", "level": "Info"},
    {"op": "stop"},
    {"op": "stop"},
    {"op": "log", "logger": "system", "level": "DEBUG", "msg": "debug after stop", "t": 1000000011.0},
    {"op": "log", "logger": "system", "level": "INFO", "msg": "info after stop at Info", "t": 1000000012.0},
    {"op": "log", "logger": "user", "level": "INFO", "msg": "user info after stop", "t": 1000000013.0},
    {"op": "apply", "level": "ALL"},
    {"op": "log", "logger": "event", "level": "DEBUG", "msg": "debug at ALL", "t": 1000000014.0},
    {"op": "start"},
    {"op": "log", "logger": "event", "level": "DEBUG", "msg": "debug at ALL, running", "t": 1000000015.0},
    {"op": "after", "seq": 99},
]
for step in script:
    run(step)

# The wrap of the buffer: MAX_ENTRIES + 5 lines (a short copy of the run; entries kept).
log_feed.clear()
wrap = {"max": log_feed.MAX_ENTRIES, "first_seq_before": log_feed.last_seq()}
FIXED["t"] = 1000000100.0
for i in range(log_feed.MAX_ENTRIES + 5):
    logging.getLogger("system").error("wrap %d", i)
kept = log_feed.entries()
wrap["count"] = len(kept)
wrap["first"] = entry_json(kept[0])
wrap["last"] = entry_json(kept[-1])
wrap["last_seq"] = log_feed.last_seq()

OUT.write_text(json.dumps({"results": results, "wrap": wrap}, indent=1, ensure_ascii=False), encoding="utf-8")
print("wrote", OUT)
