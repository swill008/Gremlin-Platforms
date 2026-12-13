# -*- coding: utf-8; -*-
# SPDX-License-Identifier: GPL-3.0-only
# Stand-in classes for the library under test: no annotations needed.
# ruff: noqa: ANN001, ANN002, ANN201, ANN202, ANN204, E501

"""Builds native/crates/core/src/osc_companion_check/testdata/cases.json: the Companion
setup check's lines and Trace calls from today's Python (Rust port stage J1, group I),
read by native/crates/core/src/osc_companion_check/tests.rs.

    python test/golden_files/make_osc_companion_check_expected.py <repo root> <out dir>

Run it with a temporary USERPROFILE. Nothing is read from OSC's file (the inputs are
given), no port is opened and nothing is traced for real."""

from __future__ import annotations

import itertools
import json
import os
import sys
import tempfile
from pathlib import Path

ROOT = (
    Path(sys.argv[1]).resolve()
    if len(sys.argv) > 1
    else Path(__file__).resolve().parents[2]
)
OUT = (
    Path(sys.argv[2])
    if len(sys.argv) > 2
    else ROOT / ("native/crates/core/src/osc_companion_check/testdata")
)
os.environ["USERPROFILE"] = tempfile.mkdtemp(prefix="companion_check_")
sys.path.insert(0, str(ROOT))

import gremlin.windows_event_hook as _hooks  # noqa: E402

# No keyboard or mouse hook on this PC, whatever the modules start on import.
_hooks.enabled = False

from gremlin import osc_companion_check as cc  # noqa: E402
from gremlin import trace  # noqa: E402

TARGETS = {
    "none": [],
    "named": [{"id": "a", "name": "Companion", "host": "10.0.0.5", "port": 12321}],
    "named_other_port": [
        {"id": "a", "name": "Companion", "host": "192.168.1.9", "port": 9000}
    ],
    "named_sharp_s": [
        {"id": "a", "name": "ß", "host": "h", "port": 1},
        {"id": "b", "name": "SS", "host": "h", "port": 2},
    ],
    "by_address": [{"id": "b", "name": "Stage", "host": "127.0.0.1", "port": 12321}],
    "other_only": [{"id": "d", "name": "Lights", "host": "10.1.1.1", "port": 8000}],
    "by_address_other_port": [
        {"id": "b", "name": "Stage", "host": "127.0.0.1", "port": 12322}
    ],
    "blank_name_at_address": [
        {"id": "c", "name": "", "host": "127.0.0.1", "port": 12321}
    ],
    "name_wins_over_address": [
        {"id": "e", "name": "Stage", "host": "127.0.0.1", "port": 12321},
        {"id": "f", "name": "companion", "host": "9.9.9.9", "port": 7},
    ],
}
SERVERS = {
    "default": {
        "enabled": True,
        "port": 9000,
        "host": "",
        "output_enabled": True,
        "feedback_enabled": True,
    },
    "all_off": {
        "enabled": False,
        "port": 9000,
        "host": "0.0.0.0",
        "output_enabled": False,
        "feedback_enabled": False,
    },
    "missing_keys": {},
    "string_port": {"port": "8123"},
    "no_output": {
        "enabled": True,
        "port": 9001,
        "host": "127.0.0.1",
        "output_enabled": False,
        "feedback_enabled": True,
    },
}
RUNTIME = {
    "open": (True, None),
    "held": (False, ("chrome.exe", 4242)),
    "held_unnamed": (False, ("a program", 7)),
    "free": (False, None),
}
FEEDBACK = [0, 2]


class Rec:
    def __init__(self) -> None:
        self.calls: list[dict] = []

    def osc(self, area: str, text: str, **kw: object) -> None:
        self.calls.append(
            {
                "area": area,
                "text": text,
                "warning": bool(kw.get("warning", False)),
                "key": kw.get("key"),
            }
        )


def main() -> None:
    cases = []
    for (sname, server), (tname, targets), (
        rname,
        (is_open, held),
    ), fb in itertools.product(
        SERVERS.items(), TARGETS.items(), RUNTIME.items(), FEEDBACK
    ):
        holder_calls: list[list] = []

        def holder(port: int, host: str, held=held, holder_calls=holder_calls):
            holder_calls.append([port, host])
            return held

        lines = cc.check(
            server=server,
            targets=targets,
            feedback=[{}] * fb,
            is_open=lambda is_open=is_open: is_open,
            holder=holder,
        )
        rec = Rec()
        trace.osc_on = lambda area: True
        trace.osc = rec.osc
        cc.trace_lines(lines)
        cases.append(
            {
                "name": f"{sname}/{tname}/{rname}/fb{fb}",
                "server": server,
                "targets": targets,
                "feedback_rows": fb,
                "is_open": is_open,
                "held": list(held) if held else None,
                "lines": lines,
                "holder_calls": holder_calls,
                "trace": rec.calls,
            }
        )
    OUT.mkdir(parents=True, exist_ok=True)
    (OUT / "cases.json").write_text(
        json.dumps(cases, ensure_ascii=False, separators=(",", ":")) + "\n",
        encoding="utf-8",
    )
    print(f"{len(cases)} cases")


main()
