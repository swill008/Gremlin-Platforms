# ruff: noqa
# SPDX-License-Identifier: GPL-3.0-only
"""Computes the expected results for the Rust What's New backend tests (J2-W4A).

python test/golden_files/make_whats_new_backend.py <repo root> test/golden_files/whats_new_backend.json
(run with a temporary USERPROFILE; it sets one itself; no Qt object is made: the Rust UI
module is replaced by a recorder).

It drives `rust_install.new_whats_new_model` (the Python function the Rust
`RustWhatsNewBackend` replaces) over the program's real settings file in a temporary folder
and records the three texts the model is made with (the running version, the version that ran
last, the release notes folder) and the system.log lines, for a first start, a start after an
update, the same version, a newer last-run version, a text that is not a version, and a
setting that was never registered (the read raises)."""

import json
import logging
import os
import pathlib
import sys
import tempfile
from unittest import mock

ROOT = pathlib.Path(sys.argv[1])
OUT = pathlib.Path(sys.argv[2])
sys.path.insert(0, str(ROOT))
os.chdir(ROOT)
tmp = pathlib.Path(tempfile.mkdtemp(prefix="whats-new-gen-"))
os.environ["USERPROFILE"] = str(tmp / "home")
os.environ["HOME"] = str(tmp / "home")
os.environ.setdefault("QT_QPA_PLATFORM", "offscreen")

import gremlin.windows_event_hook as _hooks  # noqa: E402

# No keyboard or mouse hook on this PC, whatever the modules start on import.
_hooks.enabled = False

from gremlin import util  # noqa: E402
from gremlin.config import Configuration  # noqa: E402
from gremlin.types import PropertyType  # noqa: E402
from gremlin.ui import rust_install  # noqa: E402


class Lines(logging.Handler):
    def __init__(self):
        super().__init__()
        self.lines = []

    def emit(self, record):
        self.lines.append([record.levelname, record.getMessage()])


handler = Lines()
logging.getLogger("system").addHandler(handler)
logging.getLogger("system").setLevel(logging.DEBUG)


class Recorder:
    def __init__(self):
        self.args = None

    def new_whats_new_model(self, current, last, notes):
        self.args = [current, last, notes]
        return 1


def run():
    recorder = Recorder()
    handler.lines.clear()
    with mock.patch.object(rust_install.rust_ui, "load", lambda: recorder), \
            mock.patch.object(rust_install.rust_ui, "wrap", lambda address, parent: address):
        rust_install.new_whats_new_model(None)
    return {"args": recorder.args, "log": handler.lines[:]}


cfg = Configuration()
out = {"current": util.get_code_version(), "notes_dir": str(util.resource_path("release-notes")),
       "cases": []}
out["cases"].append({"setting": "never registered", **run()})
cfg.register("global", "internal", "last-run-version", PropertyType.String, "", "Last.", {})
for value in ["", "1.0.38", out["current"], "99.0.0", "not a version", "  1.0.1  "]:
    cfg.set("global", "internal", "last-run-version", value)
    out["cases"].append({"setting": value, **run()})
OUT.write_text(json.dumps(out, indent=1, ensure_ascii=False) + "\n", encoding="utf-8")
print(f"wrote {OUT}")
