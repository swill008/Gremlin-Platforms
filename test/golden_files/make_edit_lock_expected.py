# ruff: noqa
# SPDX-License-Identifier: GPL-3.0-only
"""Expected results for the Rust edit lock backend (J2-W6).

python test/golden_files/make_edit_lock_expected.py <repo root> test/golden_files/edit_lock_expected.json

Runs the program's own rule (`gremlin.binding_summary.editing_locked`, which
`rust_install.install_edit_lock` hands to the Rust EditLock) over a script of
Run starts and Stops and records its answer after each step."""

import json
import os
import pathlib
import sys
import tempfile

ROOT = pathlib.Path(sys.argv[1])
OUT = pathlib.Path(sys.argv[2])
sys.path.insert(0, str(ROOT))
os.chdir(ROOT)
tmp = pathlib.Path(tempfile.mkdtemp(prefix="edit-lock-gen-"))
os.environ["USERPROFILE"] = str(tmp / "home")
os.environ["HOME"] = str(tmp / "home")
os.environ.setdefault("QT_QPA_PLATFORM", "offscreen")

import gremlin.windows_event_hook as _hooks  # noqa: E402

# No keyboard or mouse hook on this PC, whatever the modules start on import.
_hooks.enabled = False

from gremlin import run_scope  # noqa: E402
from gremlin.binding_summary import editing_locked  # noqa: E402

SCRIPTS = {
    "idle": [],
    "run_then_stop": ["begin", "stop"],
    "stop_twice": ["begin", "stop", "stop"],
    "begin_twice": ["begin", "begin", "stop"],
    "stop_without_run": ["stop", "begin"],
    "many": ["begin", "stop", "begin", "stop", "begin"],
}


def main():
    out = {}
    for name, steps in SCRIPTS.items():
        run_scope.stop()
        seen = [bool(editing_locked())]
        for step in steps:
            getattr(run_scope, step)()
            seen.append(bool(editing_locked()))
        out[name] = {"steps": steps, "locked": seen}
        run_scope.stop()
    OUT.write_text(json.dumps(out, indent=1, sort_keys=True), encoding="utf-8")


main()
