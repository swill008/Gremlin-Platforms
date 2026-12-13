# ruff: noqa
# SPDX-License-Identifier: GPL-3.0-only
"""Computes the expected results for the Rust History window backend (J2-W8).

python test/golden_files/make_history_window_backend_expected.py <repo root> test/golden_files/history_window_backend_expected.json
(run with a temporary USERPROFILE; it sets one itself; needs the built gremlin_ui.pyd).

It plants the entries of history_describe.json (the 67 describe cases and the restore
lists) in a temporary History folder, then calls `rust_install._HistoryBackend` (Python's
own backend class of the History window) in the order the window does and records every
answer: read, tags, visible (filters and searches), grouping, text, normalise_filter,
detail, restore (refused ones), summary, clear_all. Text that Python takes from other
owners (Device Pack words, settings names, plug-in names, Library text) is recorded as
Python answered, with each local time offset; the Rust test's fake host answers the same."""

import json
import os
import pathlib
import sys
import tempfile
from datetime import UTC, datetime

ROOT = pathlib.Path(sys.argv[1])
OUT = pathlib.Path(sys.argv[2])
sys.path.insert(0, str(ROOT))
os.chdir(ROOT)
tmp = pathlib.Path(tempfile.mkdtemp(prefix="history-window-gen-"))
os.environ["USERPROFILE"] = str(tmp / "home")
os.environ["HOME"] = str(tmp / "home")
os.environ.setdefault("QT_QPA_PLATFORM", "offscreen")

import gremlin.windows_event_hook as _hooks  # noqa: E402

# No keyboard or mouse hook on this PC, whatever the modules start on import.
_hooks.enabled = False

from gremlin import (  # noqa: E402
    clock,
    config,
    device_library,
    device_pack,
    history,
    history_restore,
    settings_layout,
)
from gremlin.ui import rust_install  # noqa: E402

SRC = json.loads((ROOT / "test/golden_files/history_describe.json").read_text("utf-8"))
NOW = SRC["now"]
clock.now = lambda: NOW  # type: ignore[assignment]
HOST: dict[str, list] = {k: [] for k in SRC["host"]}
OFFSETS: dict[float, int] = {}


def _add(bucket, item):
    if item not in HOST[bucket]:
        HOST[bucket].append(item)


def _wrap(holder, name, bucket, record):
    real = getattr(holder, name)

    def wrapper(*args, **kwargs):
        out = real(*args, **kwargs)
        record(bucket, args, out)
        return out

    setattr(holder, name, wrapper)


_wrap(device_pack, "module_text", "moduleText",
      lambda b, a, o: _add(b, {"doc": a[0], "shown": list(a[1]) if a[1] is not None else None, "out": o}))
_wrap(history_restore, "entry_title", "entryTitle",
      lambda b, a, o: _add(b, {"name": a[0], "key": a[1], "out": o}))
_wrap(settings_layout, "shown_choice", "shownChoice",
      lambda b, a, o: _add(b, {"key": list(a[0]), "value": a[1], "out": f"{o}"}))
_wrap(config, "settings_history_title", "settingsTitle",
      lambda b, a, o: _add(b, {"keys": list(a[0]), "out": o}))
_wrap(device_library, "history_text", "libraryText",
      lambda b, a, o: _add(b, {"side": a[0], "out": o}))
_wrap(history_restore, "_plugin_name", "pluginName",
      lambda b, a, o: _add(b, {"tag": a[0], "out": o}))


def offset(at):
    try:
        value = float(at)
        OFFSETS[value] = int(
            (datetime.fromtimestamp(value) - datetime.fromtimestamp(value, UTC).replace(tzinfo=None)).total_seconds()
        )
    except (TypeError, ValueError, OSError, OverflowError):
        pass


entries = [c["entry"] for c in SRC["cases"]]
for lst in SRC["tagLists"].values():
    entries.extend(lst["entries"])
seen, planted = set(), []
for e in entries:
    key = json.dumps(e, sort_keys=True)
    if key in seen:
        continue
    seen.add(key)
    planted.append(e)
# ids must be unique for the window (it looks entries up by id).
ids = set()
unique = []
for e in planted:
    if e.get("id") in ids:
        continue
    ids.add(e.get("id"))
    unique.append(e)
planted = unique
for e in planted:
    offset(e.get("at") or 0)
    offset(e.get("at", 0))
offset(NOW)

folder = history.folder()
folder.mkdir(parents=True, exist_ok=True)
files: dict[str, list[str]] = {}
for e in planted:
    area = e.get("area") if e.get("area") in history.AREAS else "profile"
    files.setdefault(area, []).append(json.dumps(e))
texts = {}
for area, lines in files.items():
    texts[area] = "\n".join(lines) + "\n"
    (folder / f"{area}.jsonl").write_text(texts[area], encoding="utf-8", newline="\n")

be = rust_install._HistoryBackend()
calls: list[dict] = []


def rec(method, *args):
    out = getattr(be, method)(*args)
    calls.append({"method": method, "args": list(args), "out": out})
    return out


rec("read", True)
rec("tags")
FILTERS = [
    "", "{}", '{"area": "profile"}', '{"area": "settings"}', '{"area": "modules"}',
    '{"area": "history"}', '{"profile": "C:/p/Foo.xml"}', '{"deviceName": "x"}',
    '{"ofDevice": {"name": "Alpha"}}', '{"deviceId": "AB"}', '{"mode": "Default"}',
]
SEARCHES = ["", "title", "Saved", "  saved  title ", "zzzz", "profile", "{"]
for f in FILTERS:
    for s in SEARCHES:
        rec("visible", f, s)
every = [str(e.get("id", "")) for e in planted] + ["nope"]
rec("grouping", every)
NAMES = ["when", "areaName", "title", "day", "time", "effect", "bogus"]
for i in every:
    for n in NAMES:
        rec("text", i, n)
for t in ["", "{}", '{"area":"profile"}', "[1]", "not json", '"s"', "null", '{"a":1,"b":[1,2.5],"c":"\u00e9"}', "{", "1e999"]:
    rec("normalise_filter", t)
for i in every:
    rec("detail", i, None)
    rec("detail", i, "Restored \u00b7 12:00")
# Restores that put nothing back (the others write History entries with new ids).
for i in every:
    if i == "nope":
        continue
    found = next((e for e in be._all if e.get("id") == i), None)
    if found is None:
        continue
    shown = history_restore.describe(found)
    for which in ("before", "after"):
        if not shown["canRestoreBefore" if which == "before" else "canRestoreAfter"]:
            rec("restore", i, which, False)
rec("restore", "nope", "before", False)
rec("restore", "nope", "after", True)
rec("summary")
rec("read", False)
rec("clear_all")
rec("read", True)
rec("summary")
after = rec("visible", "", "")
doc = {
    "about": "Made by make_history_window_backend_expected.py from today's Python; see its docstring.",
    "now": NOW,
    "offsets": [[k, v] for k, v in sorted(OFFSETS.items())],
    "host": HOST,
    "files": texts,
    "calls": calls,
}
OUT.write_text(json.dumps(doc, indent=1, ensure_ascii=False) + "\n", encoding="utf-8")
print(f"wrote {OUT}: {len(calls)} calls")
