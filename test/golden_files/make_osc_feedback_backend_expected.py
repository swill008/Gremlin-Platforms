# ruff: noqa
# SPDX-License-Identifier: GPL-3.0-only
"""Computes the expected results for the Rust OSC Feedback backend tests (J2-W3A).

python test/golden_files/make_osc_feedback_backend_expected.py <repo root> test/golden_files/osc_feedback_backend_expected.json
(run with a temporary USERPROFILE; it sets one itself; the Logical Device, the vJoy
driver and the profile's actions are stand-ins).

It records what `rust_install._OscFeedbackBackend` answers over the real OSC file: the
three reads, the writes (and a failing write: the log and the Setup trace line), `new_row`,
`check_pattern` for many addresses, `vjoy_ids`, `companion_target` (found and added),
`logical_choices`, `osc_choices` and `action_choices`."""

import json
import logging
import os
import pathlib
import shutil
import sys
import tempfile
from types import SimpleNamespace
from unittest import mock

ROOT = pathlib.Path(sys.argv[1])
OUT = pathlib.Path(sys.argv[2])
sys.path.insert(0, str(ROOT))
os.chdir(ROOT)
tmp = pathlib.Path(tempfile.mkdtemp(prefix="osc-feedback-gen-"))
os.environ["USERPROFILE"] = str(tmp / "home")
os.environ["HOME"] = str(tmp / "home")
os.environ.setdefault("QT_QPA_PLATFORM", "offscreen")

import gremlin.windows_event_hook as _hooks  # noqa: E402

# No keyboard or mouse hook on this PC, whatever the modules start on import.
_hooks.enabled = False

from gremlin import action_state  # noqa: E402
from gremlin import osc_device_file as odf  # noqa: E402
from gremlin import trace  # noqa: E402
from gremlin.ui import osc_feedback_model as fm  # noqa: E402
from gremlin.ui import rust_install  # noqa: E402
import gremlin.logical_device as ld  # noqa: E402
import gremlin.modules.output as mo  # noqa: E402

counter = [0]


def row(row_id):
    return {
        "id": row_id,
        "enabled": True,
        "source": {"kind": "mode", "device": None, "input": None},
        "target": "reply",
        "address": "/gremlin/mode",
        "min": 0.0,
        "max": 1.0,
        "type": "auto",
    }


def fixed_id():
    counter[0] += 1
    return f"{counter[0]:032x}"


class Capture(logging.Handler):
    def __init__(self):
        super().__init__()
        self.lines = []

    def emit(self, record):
        text = record.getMessage()
        if "not written" in text:
            self.lines.append(text)


ADDRESSES = [
    "/fire",
    "/a/b",
    "/a/*",
    "/a b",
    "fire",
    "",
    " /x ",
    "/a/{b,c}",
    "/a//b",
    "/",
    "//",
    "/a?",
    "/[ab]",
    "/a/b/",
    "/ünï",
    "/a\tb",
    "/#bundle",
    "/a,b",
    "/a b/c",
    "/a/**",
    "/a*b",
]
CONTROLS = [
    {"uid": "u1", "label": "Button 1", "user-label": "Fire"},
    {"uid": "u2", "label": "Button 2"},
    {"uid": "u3"},
    {"uid": "", "label": "No uid"},
    {"label": "No uid key"},
    {"uid": "u4", "label": "", "user-label": ""},
    {"uid": 5, "label": 6},
]
INPUTS = [
    {"uid": "o1", "label": "Fire"},
    {"uid": "o2"},
    {"uid": "", "label": "x"},
    {"label": "no uid"},
    {"uid": "o3", "label": None},
    {"uid": "o4", "label": 7},
]
ACTIONS = [
    ("11111111-1111-1111-1111-111111111111", "Button 1 · Default · Smart Toggle"),
    ("22222222-2222-2222-2222-222222222222", "Button 2 · Mode · Tempo"),
]
FILES = {
    "defaults": {"server": {}, "targets": None, "feedback": []},
    "with_rows": {
        "server": {"feedback_enabled": False, "feedback_rate": 20, "host": "10.0.0.2"},
        "targets": [
            {"id": "a" * 32, "name": "Companion", "host": "127.0.0.1", "port": 12321}
        ],
        "feedback": [row("f" * 32)],
    },
    "no_companion": {
        "server": {},
        "targets": [
            {"id": "b" * 32, "name": "Other", "host": "10.0.0.9", "port": 8000}
        ],
        "feedback": [],
    },
    "by_address": {
        "server": {},
        "targets": [
            {"id": "c" * 32, "name": "Bitfocus", "host": "127.0.0.1", "port": 12321}
        ],
        "feedback": [],
    },
}


def snapshot():
    return {
        "server": odf.read_server(),
        "targets": odf.read_targets(),
        "feedback": odf.read_feedback(),
    }


def run(name, sc):
    odf.write_server(sc["server"], "gen")
    if sc["targets"] is not None:
        odf.write_targets(sc["targets"], "gen")
    odf.write_feedback(sc["feedback"], "gen")
    out = {
        "before": snapshot(),
        "ops": [],
        "stubs": {"controls": CONTROLS, "inputs": INPUTS, "actions": ACTIONS},
    }
    counter[0] = 0
    cap = Capture()
    logging.getLogger("system").addHandler(cap)
    traces = []
    real_trace = trace.osc

    def spy(area, text, *a, **kw):
        if kw.get("key"):
            traces.append([text, bool(kw.get("warning")), kw.get("key")])
        return real_trace(area, text, *a, **kw)

    be = rust_install._OscFeedbackBackend()

    def record(op, args, result, **extra):
        out["ops"].append(
            {
                "op": op,
                "args": args,
                "result": result,
                "after": snapshot(),
                "logs": list(cap.lines),
                "traces": list(traces),
                **extra,
            }
        )
        cap.lines.clear()
        traces.clear()

    with (
        mock.patch.object(odf, "new_id", fixed_id),
        mock.patch.object(trace, "osc", spy),
    ):
        record("read_server", [], json.loads(be.read_server()))
        record("read_feedback", [], json.loads(be.read_feedback()))
        record("read_targets", [], json.loads(be.read_targets()))
        counter[0] = 100
        record("new_row", [], json.loads(be.new_row()))
        record("new_row", [], json.loads(be.new_row()))
        for a in ADDRESSES:
            record("check_pattern", [a], be.check_pattern(a))
        for ids in ([1, 3, 5], [], [2]):
            with mock.patch.object(mo, "vjoy_ids", lambda ids=ids: ids):
                record("vjoy_ids", [ids], json.loads(be.vjoy_ids()))

        def boom():
            raise RuntimeError("no driver")

        with mock.patch.object(mo, "vjoy_ids", boom):
            record("vjoy_ids", ["raises"], json.loads(be.vjoy_ids()))
        with mock.patch.object(
            ld,
            "LogicalDevice",
            lambda: SimpleNamespace(to_dict=lambda: {"controls": CONTROLS}),
        ):
            record("logical_choices", [], json.loads(be.logical_choices()))
        with mock.patch.object(odf, "read_inputs", lambda: INPUTS):
            record("osc_choices", [], json.loads(be.osc_choices()))
        with mock.patch.object(fm, "_current_profile", lambda: None):
            record("action_choices", ["no profile"], json.loads(be.action_choices()))
        with (
            mock.patch.object(fm, "_current_profile", lambda: object()),
            mock.patch.object(
                action_state,
                "stateful_actions",
                lambda profile: [(__import__("uuid").UUID(i), t) for i, t in ACTIONS],
            ),
        ):
            record("action_choices", ["profile"], json.loads(be.action_choices()))
        targets = odf.read_targets()
        record("companion_target", [targets], be.companion_target(json.dumps(targets)))
        record("companion_target", [targets], be.companion_target(json.dumps(targets)))
        record("companion_target", [[]], be.companion_target(json.dumps([])))
        with mock.patch.object(
            odf, "ensure_companion_target", mock.Mock(side_effect=OSError("disk full"))
        ):
            record(
                "companion_target",
                [[]],
                be.companion_target(json.dumps([])),
                write_fails=True,
            )
        with mock.patch.object(
            odf, "write_server", mock.Mock(side_effect=OSError("disk full"))
        ):
            record(
                "write_server",
                [{"feedback_rate": 9}],
                be.write_server(json.dumps({"feedback_rate": 9})),
                write_fails=True,
            )
        with mock.patch.object(
            odf, "write_feedback", mock.Mock(side_effect=OSError("disk full"))
        ):
            record(
                "write_feedback",
                [[]],
                be.write_feedback(json.dumps([])),
                write_fails=True,
            )
        record(
            "write_server",
            [{"feedback_rate": 9, "feedback_enabled": True}],
            be.write_server(json.dumps({"feedback_rate": 9, "feedback_enabled": True})),
        )
        rows = [row("e" * 32), row("e" * 32)]
        record("write_feedback", [rows], be.write_feedback(json.dumps(rows)))
    logging.getLogger("system").removeHandler(cap)
    return out


def main():
    result = {name: run(name, sc) for name, sc in FILES.items()}
    OUT.write_text(json.dumps(result, indent=1, sort_keys=True), encoding="utf-8")
    shutil.rmtree(tmp, ignore_errors=True)


main()
