# ruff: noqa
# SPDX-License-Identifier: GPL-3.0-only
"""Computes the expected results for the Rust `startup_entry` tests (J1-G).

python test/golden_files/make_startup_entry_expected.py <repo root> test/golden_files/startup_entry_expected.json
(run with a temporary USERPROFILE; it sets one itself; the real registry is never read
or written: gremlin/startup_entry.py takes its Store and ApprovedStore as arguments).

Writes: the sign-in command for an installed exe, `state` / `is_enabled` over a fake Store and
a fake ApprovedStore (entry missing, present, StartupApproved byte odd/even/empty/not bytes,
the record raising OSError), and `set_enabled` (the store calls, the result and the
`system` log lines, with a store that works and one that raises OSError(5))."""

import json
import logging
import os
import pathlib
import sys
import tempfile

ROOT = pathlib.Path(sys.argv[1])
OUT = pathlib.Path(sys.argv[2])
sys.path.insert(0, str(ROOT))
os.chdir(ROOT)
tmp = pathlib.Path(tempfile.mkdtemp(prefix="startup-gen-"))
os.environ["USERPROFILE"] = str(tmp / "home")
os.environ["HOME"] = str(tmp / "home")

import gremlin.windows_event_hook as _hooks  # noqa: E402

# No keyboard or mouse hook on this PC, whatever the modules start on import.
_hooks.enabled = False

from gremlin import startup_entry as se  # noqa: E402


class Store:
    def __init__(self, value=None, fail=False):
        self.value, self.fail, self.calls = value, fail, []

    def get(self, name):
        self.calls.append(["get", name])
        return self.value

    def set(self, name, value):
        self.calls.append(["set", name, value])
        if self.fail:
            raise OSError(5, "Access is denied", None, 5)
        self.value = value

    def delete(self, name):
        self.calls.append(["delete", name])
        if self.fail:
            raise OSError(5, "Access is denied", None, 5)
        self.value = None


class Approved:
    def __init__(self, data=None, raises=False):
        self.data, self.raises = data, raises

    def get(self, name):
        if self.raises:
            raise OSError(5, "Access is denied", None, 5)
        return self.data


class Capture(logging.Handler):
    def __init__(self):
        super().__init__()
        self.lines = []

    def emit(self, record):
        self.lines.append([record.levelname, record.getMessage()])


capture = Capture()
logging.getLogger("system").addHandler(capture)
logging.getLogger("system").setLevel(logging.DEBUG)

out = {
    "constants": {
        "run_key": se.RUN_KEY,
        "value_name": se.VALUE_NAME,
        "approved_key": se.APPROVED_KEY,
        "note_off": se.NOTE_OFF_IN_WINDOWS,
        "settings_uri": se.SETTINGS_URI,
    },
    "command": [
        [exe, se.command(exe)]
        for exe in (
            r"C:\Program Files\Gremlin-Platforms\Gremlin-Platforms.exe",
            r"D:\a b\x.exe",
            "",
        )
        if exe
    ],
}

APPROVED = [
    ("none", None, False),
    ("empty", b"", False),
    ("even", b"\x02\x00\x00\x00", False),
    ("odd", b"\x03\x00\x00\x00", False),
    ("one", b"\x01", False),
    ("zero", b"\x00", False),
    ("high_odd", b"\xff", False),
    ("raises", None, True),
    ("str", "x", False),
]
states = []
for entry in (None, r'"C:\x.exe" --start-minimized', ""):
    for label, data, raises in APPROVED:
        store = Store(entry)
        approved = Approved(data, raises)
        states.append({
            "entry": entry, "approved": label,
            "state": se.state(store, approved),
            "enabled": se.is_enabled(store, approved),
        })
out["state"] = states

sets = []
for on in (True, False):
    for fail in (False, True):
        capture.lines.clear()
        store = Store(r'"C:\old.exe"' if not on else None, fail=fail)
        result = se.set_enabled(on, store)
        # The set value is the program's own command; the test fixes it by comparing
        # only the shape here (the Rust side passes its exe path).
        calls = [c if c[0] != "set" else ["set", c[1], "<command>"] for c in store.calls]
        sets.append({
            "on": on, "fail": fail, "result": result, "calls": calls,
            "log": capture.lines[:],
        })
out["set_enabled"] = sets

OUT.parent.mkdir(parents=True, exist_ok=True)
OUT.write_text(json.dumps(out, indent=1, ensure_ascii=False) + "\n", encoding="utf-8")
print("wrote", OUT)
