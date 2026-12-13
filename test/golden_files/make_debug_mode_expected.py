# ruff: noqa
# SPDX-License-Identifier: GPL-3.0-only
"""Computes the expected results for the Rust red debug mode backend tests (J2-W5).

python test/golden_files/make_debug_mode_expected.py <repo root> test/golden_files/debug_mode_expected.json
(run with a temporary USERPROFILE; it sets one itself).

Runs `rust_install._DebugModeBackend.saved_level` and the red frame's rule
(`gremlin.ui.debug_mode`'s reading of it) for each saved Diagnostic logs value, with the
Live log feed and tracing off, and records `saved_level()` and whether the frame shows."""

import json
import os
import pathlib
import sys
import tempfile

ROOT = pathlib.Path(sys.argv[1])
OUT = pathlib.Path(sys.argv[2])
sys.path.insert(0, str(ROOT))
os.chdir(ROOT)
tmp = pathlib.Path(tempfile.mkdtemp(prefix="debugmode-gen-"))
os.environ["USERPROFILE"] = str(tmp / "home")
os.environ["HOME"] = str(tmp / "home")
os.environ.setdefault("QT_QPA_PLATFORM", "offscreen")

import gremlin.windows_event_hook as _hooks  # noqa: E402

# No keyboard or mouse hook on this PC, whatever the modules start on import.
_hooks.enabled = False

from gremlin import log_feed, trace  # noqa: E402
from gremlin.config import Configuration  # noqa: E402
from gremlin.log_level import normalize_level  # noqa: E402
from gremlin.types import PropertyType  # noqa: E402
from gremlin.ui import rust_install  # noqa: E402

backend = rust_install._DebugModeBackend()
cfg = Configuration()
rows = [{"step": "unregistered", "saved": backend.saved_level()}]
cfg.register("global", "general", "log-level", PropertyType.String, "Warning", "Diagnostic logs.", {}, False)
rows.append({"step": "default", "saved": backend.saved_level()})
for value in ["ALL", "all", "debug", "Info", "Warning", "Off", "bogus", ""]:
    cfg.set("global", "general", "log-level", value)
    saved = backend.saved_level()
    rows.append({"step": value, "saved": saved, "all": normalize_level(saved) == "ALL"})
state = {"feed": backend.feed_active(), "tracing": backend.tracing()}
log_feed.start()
state["feed_after_start"] = backend.feed_active()
log_feed.stop()
trace.set_enabled(True)
state["tracing_on"] = backend.tracing()
trace.set_enabled(False)
OUT.parent.mkdir(parents=True, exist_ok=True)
OUT.write_text(json.dumps({"rows": rows, "state": state}, indent=1) + "\n", encoding="utf-8")
print("wrote", OUT)
