# SPDX-License-Identifier: GPL-3.0-only
# ruff: noqa
"""Writes osc_feedback_python_steps.json: the frozen Python OscFeedbackModel's answers to the
steps test/unit/test_osc_feedback_rust_parity.py replays on the Rust model.

Run from the repo root with a temporary USERPROFILE and the venv python:
  python test/golden_files/make_osc_feedback_steps.py
"""
import json
import pathlib
import sys
import tempfile

sys.path[:0] = ["test", "test/unit", "test/golden_files", "."]
import qt_app

qt_app.app()
import frozen_osc_feedback_model as fbm
import test_osc_feedback_rust_parity as t
import gremlin.windows_event_hook as _hooks  # noqa: E402

# No keyboard or mouse hook on this PC, whatever the modules start on import.
_hooks.enabled = False

from gremlin import osc_device_file as odf

d = pathlib.Path(tempfile.mkdtemp()) / "osc.json"
odf.path = lambda: d
fbm._vjoy_ids = lambda: [2, 3]
py = t._run(lambda: fbm.OscFeedbackModel(), d)
out = pathlib.Path("test/golden_files/osc_feedback_python_steps.json")
out.write_text(json.dumps(py, indent=1, default=list) + chr(10), "utf-8")
print("WROTE", out)
