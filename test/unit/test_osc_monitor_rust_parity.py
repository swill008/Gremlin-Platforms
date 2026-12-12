# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""The Rust OscMonitorModel (the real Qt model, Gremlin.Backend) says what the Python
model said: native/crates/ui/src/osc_monitor_window/testdata/golden.json holds the
rows, the row and property signals, the backend calls and the answers of the old model
for the same steps (gen_golden.py ran its frozen copy over fakes). The Rust rules are
checked against the same file in osc_monitor_window/tests.rs; this runs the model that
wraps them in Qt's signals."""

from __future__ import annotations

import json
import pathlib
from typing import Any

import pytest
import rust_osc  # pyright: ignore[reportMissingImports]  (test/)
from PySide6 import QtCore

_GOLDEN = (
    pathlib.Path(__file__).resolve().parents[2]
    / "native/crates/ui/src/osc_monitor_window/testdata/golden.json"
)


class _Backend:
    """What _OscMonitorBackend does, recorded: the calls the Python model made to
    osc_traffic, the runtime and the trace."""

    def __init__(self) -> None:
        self.calls: list[str] = []
        self.recent_entries: list[dict] = []

    def recent(self) -> str:
        return json.dumps(self.recent_entries)

    def listen(self, on: bool) -> None:
        self.calls.append("listen" if on else "unlisten")

    def hold_open(self, token: str) -> None:
        self.calls.append("hold")

    def release_open(self, token: str) -> None:
        self.calls.append("release")

    def paused_note(self, address: str) -> None:
        self.calls.append(f"paused:{address}")

    def clear(self) -> None:
        self.calls.append("clear")

    def allow_sender(self, host: str) -> str:
        answers = {
            "good": "",
            "oserr": "Not written. The OSC file could not be saved.",
        }
        return answers.get(host, "Not an address.")


def _golden() -> list[dict]:
    return json.loads(_GOLDEN.read_text(encoding="utf-8"))["scenarios"]


@pytest.mark.parametrize("scenario", _golden(), ids=lambda s: s["name"])
def test_the_rust_model_follows_the_python_model(scenario: dict) -> None:
    from gremlin import rust_ui

    backend = _Backend()
    model = rust_osc.OscMonitorModel(backend)
    events: list[str] = []
    item: Any = model._item  # pyright: ignore[reportAttributeAccessIssue]
    item.modelReset.connect(lambda: events.append("reset"))
    item.rowsInserted.connect(lambda _p, a, b: events.append(f"insert {a} {b}"))
    item.rowsRemoved.connect(lambda _p, a, b: events.append(f"remove {a} {b}"))
    for label, name in (
        ("count", "countChanged"), ("paused", "pausedChanged"),
        ("filter", "filterTextChanged"), ("showOut", "showOutgoingChanged"),
        ("active", "activeChanged"),
    ):
        getattr(model, name).connect(lambda label=label: events.append(label))
    address_role = QtCore.Qt.ItemDataRole.UserRole + 3
    steps = zip(scenario["ops"], scenario["results"], strict=True)
    for step, (op, want) in enumerate(steps):
        events.clear()
        backend.calls.clear()
        ret: object = None
        kind = op["op"]
        if kind == "activate":
            backend.recent_entries = op.get("recent", [])
            model.active = op["on"]
        elif kind == "note":
            rust_ui.load().osc_monitor_note(json.dumps(op["entry"]))
            rust_osc.pump(30)
        elif kind == "filter":
            model.filterText = op["text"]
        elif kind == "show_out":
            model.showOutgoing = op["on"]
        elif kind == "paused":
            model.paused = op["on"]
        elif kind == "clear":
            model.clear()
        elif kind == "add_settings":
            ret = model.addSettings(op["row"])
        elif kind == "allow":
            ret = model.allowSender(op["host"])
        at = f"{scenario['name']} step {step}: {op}"
        assert events == want["events"], at
        assert backend.calls == want["calls"], at
        rows = [
            model.data(model.index(i, 0), address_role) for i in range(model.rowCount())
        ]
        assert rows == want["rows"], at
        assert model.count == want["count"], at
        if kind in ("add_settings", "allow"):
            assert ret == want["ret"], at


def test_a_message_reaches_the_model_in_the_call() -> None:
    """Python's traffic listener ran the model's handler at once: so does the Rust
    model, with no pass of the event loop between."""
    from gremlin import rust_ui

    model = rust_osc.OscMonitorModel(_Backend())
    model.active = True
    entry = {
        "seq": 1, "time": 1.0, "utc_offset": 0, "direction": "in",
        "address": "/now", "args": [["i", 1]], "peer": "h:1", "matched": [],
    }
    rust_ui.load().osc_monitor_note(json.dumps(entry))
    assert model.rowCount() == 1
    assert model.count == 1
