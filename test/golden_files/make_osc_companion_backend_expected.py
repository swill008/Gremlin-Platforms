# ruff: noqa
# SPDX-License-Identifier: GPL-3.0-only
"""Computes the expected results for the Rust OSC Companion check backend tests (J2-W3A).

python test/golden_files/make_osc_companion_backend_expected.py <repo root> test/golden_files/osc_companion_backend_expected.json
(run with a temporary USERPROFILE; it sets one itself).

For each state of OSC's file (server settings, targets, feedback rows), whether the runtime
has the port open and who holds it, it records what `rust_install._OscCompanionBackend`
answers: `check()` (the lines) and `trace_lines(lines)` (the Trace calls, with the Setup
area on and off)."""

import itertools
import json
import os
import pathlib
import shutil
import sys
import tempfile
from unittest import mock

ROOT = pathlib.Path(sys.argv[1])
OUT = pathlib.Path(sys.argv[2])
sys.path.insert(0, str(ROOT))
os.chdir(ROOT)
tmp = pathlib.Path(tempfile.mkdtemp(prefix="osc-companion-gen-"))
os.environ["USERPROFILE"] = str(tmp / "home")
os.environ["HOME"] = str(tmp / "home")
os.environ.setdefault("QT_QPA_PLATFORM", "offscreen")

import gremlin.windows_event_hook as _hooks  # noqa: E402

# No keyboard or mouse hook on this PC, whatever the modules start on import.
_hooks.enabled = False

from gremlin import osc_companion_check as occ  # noqa: E402
from gremlin import osc_device_file as odf  # noqa: E402
from gremlin import trace  # noqa: E402
from gremlin.ui import rust_install  # noqa: E402

SERVERS = {
    "defaults": {},
    "off": {"enabled": False},
    "port_9000_host": {"port": 9000, "host": "10.0.0.2"},
    "no_output": {"output_enabled": False},
    "no_feedback": {"feedback_enabled": False, "port": 1},
}
TARGETS = {
    "none": [],
    "companion_default": [
        {"id": "a" * 32, "name": "Companion", "host": "127.0.0.1", "port": 12321}
    ],
    "companion_other_port": [
        {"id": "b" * 32, "name": "companion", "host": "10.0.0.9", "port": 9000}
    ],
    "by_address": [
        {"id": "c" * 32, "name": "Bitfocus", "host": "127.0.0.1", "port": 12321}
    ],
    "unrelated": [{"id": "d" * 32, "name": "Other", "host": "10.0.0.9", "port": 8000}],
}
ROW = {
    "enabled": True,
    "source": {"kind": "mode", "device": None, "input": None},
    "target": odf.REPLY,
    "address": "/gremlin/mode",
    "min": 0.0,
    "max": 1.0,
    "type": "auto",
}
FEEDBACK = {
    "none": [],
    "two": [dict(ROW, id="e" * 32), dict(ROW, id="f" * 32, address="/gremlin/mode2")],
}
RUNTIME = {
    "open": (True, None),
    "free": (False, None),
    "held": (False, ["Companion.exe", 1234]),
    "held_unknown": (False, ["a program", 5]),
}


def snapshot():
    return {
        "server": odf.read_server(),
        "targets": odf.read_targets(),
        "feedback": odf.read_feedback(),
    }


def main():
    out = []
    n = 0
    for (sn, server), (tn, targets), (fn, feedback), (
        rn,
        (is_open, held),
    ) in itertools.product(
        SERVERS.items(), TARGETS.items(), FEEDBACK.items(), RUNTIME.items()
    ):
        n += 1
        odf.write_server(server, "gen")
        odf.write_targets(targets, "gen")
        odf.write_feedback(feedback, "gen")
        calls = []

        def holder(port, host):
            calls.append([port, host])
            return tuple(held) if held else None

        be = rust_install._OscCompanionBackend()
        with (
            mock.patch.object(occ, "_runtime_open", lambda: is_open),
            mock.patch.object(occ, "_port_holder", holder),
        ):
            lines = json.loads(be.check())
        entry = {
            "name": f"{sn}/{tn}/{fn}/{rn}",
            "file": snapshot(),
            "is_open": is_open,
            "held": held,
            "lines": lines,
            "holder_calls": calls,
            "trace": {},
        }
        for on in (True, False):
            traced = []
            real = trace.osc

            def spy(area, text, *a, **kw):
                traced.append([text, bool(kw.get("warning")), kw.get("key")])

            with (
                mock.patch.object(trace, "osc_on", lambda area, on=on: on),
                mock.patch.object(trace, "osc", spy),
            ):
                be.trace_lines(json.dumps(lines))
            entry["trace"]["on" if on else "off"] = traced
        out.append(entry)
    OUT.write_text(json.dumps(out, indent=1, sort_keys=True), encoding="utf-8")
    shutil.rmtree(tmp, ignore_errors=True)


main()
