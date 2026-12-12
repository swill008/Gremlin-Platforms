# ruff: noqa
# SPDX-License-Identifier: GPL-3.0-only
"""Computes the expected results for the Rust Live Log Reader backend tests (J2-W5).

python test/golden_files/make_live_log_backend_expected.py <repo root> test/golden_files/live_log_backend_expected.json
(run with a temporary USERPROFILE; it sets one itself; it reads and writes only its own
temporary folder and never loads real vJoy).

Runs the calls the Rust Live Log Reader models make on `rust_install._LiveLogBackend` and
`_InputMonitorBackend` over a temporary logs folder, the real settings (`Configuration`), the
real activity log, real logging file handlers and the real log feed (lines made with fixed
times), and records each answer and the bytes the files hold after it. Paths of the
temporary folder are written as <ROOT>."""

import base64
import json
import logging
import os
import pathlib
import sys
import tempfile
import time

os.environ["TZ"] = "XYZ-5"
ROOT = pathlib.Path(sys.argv[1])
OUT = pathlib.Path(sys.argv[2])
sys.path.insert(0, str(ROOT))
os.chdir(ROOT)
tmp = pathlib.Path(tempfile.mkdtemp(prefix="livelog-gen-"))
os.environ["USERPROFILE"] = str(tmp / "home")
os.environ["HOME"] = str(tmp / "home")
os.environ.setdefault("QT_QPA_PLATFORM", "offscreen")
time.tzset() if hasattr(time, "tzset") else None

import gremlin.windows_event_hook as _hooks  # noqa: E402

# No keyboard or mouse hook on this PC, whatever the modules start on import.
_hooks.enabled = False

from gremlin import activity_log, input_monitor, log_feed, util  # noqa: E402
from gremlin.config import Configuration  # noqa: E402
from gremlin.ui import live_debug, log_option, rust_install  # noqa: E402,F401

logs = tmp / "logs"
logs.mkdir()
util.logs_dir = lambda: logs
backend = rust_install._LiveLogBackend()
monitor = rust_install._InputMonitorBackend()
out = {}


def mark(text):
    return str(text).replace(str(tmp), "<ROOT>")


def raw(path):
    return base64.b64encode(pathlib.Path(path).read_bytes()).decode() if pathlib.Path(path).is_file() else None


out["dirs"] = {"logs_dir": mark(backend.logs_dir()), "activity_path": mark(backend.activity_path())}

# ------------------------------------------------------------------ files
files = []
sample = logs / "sample.log"
sample.write_bytes("alpha\nbeta äö\ngamma\n".encode())
folder = logs / "folder"
folder.mkdir()
for label, path, offset in [
    ("sample0", sample, 0), ("sample7", sample, 7), ("sample_end", sample, sample.stat().st_size),
    ("sample_past", sample, 999), ("missing", logs / "none.log", 0), ("folder", folder, 0),
]:
    stat = backend.stat(str(path))
    files.append({
        "label": label, "path": mark(path), "offset": offset,
        "stat_size": None if stat is None else stat[0],
        "stat_ns_matches": None if stat is None else stat[1] == path.stat().st_mtime_ns,
        "is_file": backend.is_file(str(path)),
        "read": None if (r := backend.read_from(str(path), offset)) is None
        else base64.b64encode(r).decode(),
    })
out["files"] = files
writes = []
for label, path, text in [
    ("new", logs / "w1.txt", "hello ä\nsecond"), ("again", logs / "w1.txt", "replaced"),
    ("empty", logs / "w2.txt", ""), ("folder", folder, "x"), ("no_dir", logs / "no" / "w.txt", "x"),
]:
    ok = backend.write_text(str(path), text)
    writes.append({"label": label, "path": mark(path), "text": text, "ok": ok, "bytes": raw(path)})
w3 = logs / "w3.txt"
w3.write_bytes(b"data")
backend.write_empty(str(w3))
writes.append({"label": "write_empty_file", "bytes": raw(w3)})
backend.write_empty(str(logs / "never.txt"))
writes.append({"label": "write_empty_missing", "exists": (logs / "never.txt").exists()})
out["writes"] = writes

# ------------------------------------------------------------------ settings
live_debug.register_options()
settings = []
settings.append({"step": "load_default", **{n: backend.load_choice(n) for n in ("tab", "file", "level")}})
for name, value in [("tab", "Live"), ("file", "system.log"), ("level", "Warning"), ("tab", "")]:
    backend.save_choice(name, value)
    settings.append({"step": f"save_{name}", "value": value,
                     **{n: backend.load_choice(n) for n in ("tab", "file", "level")}})
settings.append({"step": "start_empty_default", "value": backend.start_empty()})
backend.set_start_empty(True)
settings.append({"step": "start_empty_set", "value": backend.start_empty()})
backend.set_start_empty(False)
settings.append({"step": "start_empty_unset", "value": backend.start_empty()})
cfg = Configuration()
from gremlin.types import PropertyType  # noqa: E402

cfg.register("global", "general", "log-level", PropertyType.String, "Warning", "Diagnostic logs.", {}, False)
logging_on = [{"step": "default", "value": backend.logging_on()}]
for level in ["Off", "off", "ALL", "debug", "Info", "Warning", "Warn", "Error", "bogus", ""]:
    cfg.set("global", "general", "log-level", level)
    logging_on.append({"step": level, "value": backend.logging_on()})
out["settings"] = settings
out["logging_on"] = logging_on

# ------------------------------------------------------------------ the activity log
act = []


def acttext(path):
    data = pathlib.Path(path).read_bytes().decode("utf-8")
    return data.replace(str(tmp).lower(), "<root>")


dest = logs / "logs.txt"
act.append({"step": "start", "empty": backend.activity_empty(str(dest)), "text": acttext(dest)})
activity_log.trace("READ", "Live Log", "load", logs / "x.xml", "ok")
activity_log.trace("SAVE", "Live Log", "save", logs / "y.xml", "failed: ä")
backend.activity_flush()
act.append({"step": "flushed", "text": acttext(dest)})
activity_log.trace("READ", "Live Log", "again", logs / "z.xml", "ok")
act.append({"step": "empty_drops_waiting", "ok": backend.activity_empty(str(dest)), "text": acttext(dest),
            "pending": len(activity_log._buffer)})
backend.activity_flush()
act.append({"step": "flush_nothing", "text": acttext(dest)})
act.append({"step": "empty_unwritable", "ok": backend.activity_empty(str(folder))})
out["activity"] = act
# ------------------------------------------------------------------ truncating through a handler
trunc = []
sys_log = logs / "system.log"
user_log = logs / "user.log"
handlers = {}
for key, path in (("system", sys_log), ("user", user_log)):
    handler = logging.FileHandler(path, encoding="utf-8")
    handler.setFormatter(logging.Formatter("%(message)s"))
    logging.getLogger(key).addHandler(handler)
    logging.getLogger(key).setLevel(logging.INFO)
    handlers[key] = handler
for key in handlers:
    logging.getLogger(key).info("line one")
    logging.getLogger(key).info("line two")
    handlers[key].flush()
trunc.append({"step": "written", "system": raw(sys_log), "user": raw(user_log)})
trunc.append({"step": "wrong_key", "done": backend.truncate_through_handler("event", str(sys_log))})
trunc.append({"step": "wrong_path", "done": backend.truncate_through_handler("system", str(user_log)),
              "user": raw(user_log)})
trunc.append({"step": "system", "done": backend.truncate_through_handler("system", str(sys_log)),
              "bytes": raw(sys_log), "user": raw(user_log)})
logging.getLogger("system").info("after clear")
handlers["system"].flush()
trunc.append({"step": "after_clear", "bytes": raw(sys_log)})
trunc.append({"step": "upper_case_path", "done": backend.truncate_through_handler(
    "user", str(user_log).upper().replace("/", "\\")), "user": raw(user_log)})
handlers["system"].close()
trunc.append({"step": "closed", "done": backend.truncate_through_handler("system", str(sys_log)),
              "bytes": raw(sys_log)})
out["truncate"] = trunc

# ------------------------------------------------------------------ the feed
feed = []
record = logging.LogRecord("system", logging.WARNING, "x", 1, "something %s", ("odd",), None)
record.created = 1700000000.0
log_feed.clear()
seq0 = backend.feed_last_seq()
feed.append({"step": "start_seq", "value": seq0})
backend.feed_start()
feed.append({"step": "active_after_start", "value": log_feed.active()})
for name, level, message, created in [
    ("system", logging.DEBUG, "d line", 1700000001.0), ("user", logging.INFO, "i line", 1700000002.5),
    ("event", logging.ERROR, "e line", 1700000003.0), ("system", logging.CRITICAL, "c line", 1700000004.0),
    ("system", logging.WARNING, "w ä line", 1700000005.0),
]:
    rec = logging.LogRecord(name, level, "x", 1, message, (), None)
    rec.created = created
    logging.getLogger(name).handle(rec)
feed.append({"step": "last_seq", "value": backend.feed_last_seq()})
feed.append({"step": "after_0", "entries": backend.feed_entries_after(0)})
feed.append({"step": "after_3", "entries": backend.feed_entries_after(3)})
backend.feed_clear()
feed.append({"step": "cleared", "entries": backend.feed_entries_after(0), "last_seq": backend.feed_last_seq()})
backend.feed_stop()
feed.append({"step": "active_after_stop", "value": log_feed.active()})
out["feed"] = feed
out["hms"] = {"at": 1700000000, "text": time.strftime("%H:%M:%S", time.localtime(1700000000))}

# ------------------------------------------------------------------ the Input Monitor
mon = []
input_monitor.clear()
mon.append({"step": "start", "enabled": monitor.enabled(), "version": monitor.version(), "entries": monitor.entries()})
monitor.set_enabled(True)
mon.append({"step": "on", "enabled": monitor.enabled()})
input_monitor._entries.append((input_monitor.RAN, "10:00:00.001  Stick · Button 1  pressed  [Default]  →  Map to vJoy"))
input_monitor._entries.append((input_monitor.NONE, "10:00:00.002  Stick · Button 2  released  [Default]  →  no bindings"))
input_monitor._version += 2
mon.append({"step": "two", "version": monitor.version(), "entries": monitor.entries()})
input_monitor._axis_pending[("g", 1)] = (input_monitor.RAN, "10:00:00.003 axis")
mon.append({"step": "pending_axis_counts", "version": monitor.version()})
mon.append({"step": "pending_axis_recorded", "entries": monitor.entries(), "version": monitor.version()})
monitor.clear()
mon.append({"step": "cleared", "version": monitor.version(), "entries": monitor.entries()})
monitor.set_enabled(False)
mon.append({"step": "off", "enabled": monitor.enabled()})
out["monitor"] = mon

OUT.parent.mkdir(parents=True, exist_ok=True)
OUT.write_text(json.dumps(out, indent=1, ensure_ascii=False) + "\n", encoding="utf-8")
print("wrote", OUT)
