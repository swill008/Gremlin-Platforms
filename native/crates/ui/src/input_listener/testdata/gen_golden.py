# -*- coding: utf-8; -*-
# SPDX-License-Identifier: GPL-3.0-only
"""Writes golden.json: what the real Python `InputListenerModel` (the frozen copy,
frozen_input_listener.py) does for scripted calls to its rules, so the Rust rules
(input_listener.rs) can be compared with it.

Run from the repo root with the Poetry interpreter and a temporary USERPROFILE:
    python native/crates/ui/src/input_listener/testdata/gen_golden.py

Each script is a list of ops; each op records what the class did: the program calls
it made (Hold, Connect, CancelAbort, Disconnect, Release), its `listeningTerminated`
emissions (as plain maps), its signals and its properties after the op. The Esc abort
timer and the connections themselves are faked (they are the relay's, in Python).
"""

from __future__ import annotations

import json
import pathlib
import sys
import uuid

HERE = pathlib.Path(__file__).resolve().parent
ROOT = HERE.parents[5]
sys.path.insert(0, str(ROOT))
sys.path.insert(0, str(HERE))

from PySide6 import QtCore  # noqa: E402

app = QtCore.QCoreApplication.instance() or QtCore.QCoreApplication([])

import frozen_input_listener as frozen  # noqa: E402

import gremlin.windows_event_hook as _hooks  # noqa: E402

# No keyboard or mouse hook on this PC, whatever the modules start on import.
_hooks.enabled = False

from gremlin import keyboard  # noqa: E402
from gremlin.types import Event, InputType, MouseButton  # noqa: E402

OUT = HERE / "golden.json"
G1 = str(uuid.UUID("11111111-2222-3333-4444-555555555555"))
G2 = str(uuid.UUID("99999999-2222-3333-4444-555555555555"))
_esc = keyboard.key_from_name("esc")
ESC = [_esc.scan_code, int(_esc.is_extended)]

LOG: list = []


class _Timer:
    def is_alive(self) -> bool:
        return True

    def cancel(self) -> None:
        pass


frozen.threads.main_timer = lambda *a, **k: _Timer()  # type: ignore[attr-defined]
frozen.shared_state.hold_input_highlighting = lambda holder: LOG.append("Hold")  # type: ignore[assignment]
frozen.shared_state.release_input_highlighting = lambda holder, delay=0: LOG.append(
    "Release"
)  # type: ignore[assignment]


class Probe(frozen.InputListenerModel):
    def _cancel_abort(self) -> None:
        LOG.append("CancelAbort")
        super()._cancel_abort()

    def _disconnect_listeners(self) -> None:
        LOG.append("Disconnect")

    def _connect_listeners(self) -> None:
        LOG.append("Connect")


def plain(event: Event) -> dict:
    return Probe.plain(None, [event])[0]  # type: ignore[arg-type]


def make_event(spec: dict) -> Event:
    kind = spec["t"]
    ident = spec["id"]
    if kind == "key":
        identifier: object = (ident[0], bool(ident[1]))
    elif kind == "mouse":
        identifier = MouseButton(ident[0])
    else:
        identifier = ident[0]
    return Event(
        InputType.to_enum(kind),
        identifier,  # type: ignore[arg-type]
        uuid.UUID(spec["g"]),
        "Default",
        is_pressed=spec.get("p"),
    )


def run(script: list[dict]) -> list[dict]:
    model = Probe()
    emitted: list = []
    counts = {"enabled": 0, "types": 0, "multiple": 0}
    model.listeningTerminated.connect(
        lambda inputs: emitted.append(Probe.plain(None, inputs))
    )  # type: ignore[arg-type]
    model.enabledChanged.connect(
        lambda *_: counts.__setitem__("enabled", counts["enabled"] + 1)
    )
    model.eventTypesChanged.connect(
        lambda *_: counts.__setitem__("types", counts["types"] + 1)
    )
    model.multipleInputsChanged.connect(
        lambda *_: counts.__setitem__("multiple", counts["multiple"] + 1)
    )
    records = []
    for op in script:
        LOG.clear()
        emitted.clear()
        error = None
        name = op["op"]
        before = dict(counts)
        try:
            if name == "types":
                model.setProperty("eventTypes", op["v"])
                model.eventTypes = op["v"]
            elif name == "multiple":
                model.multipleInputs = op["v"]
            elif name == "enable":
                model.enabled = op["v"]
            elif name == "button":
                model._process_button(make_event(op["e"]))
            elif name == "single":
                model._process_single_input_only(make_event(op["e"]))
            elif name == "key":
                model._kb_event_cb(make_event(op["e"]))
            elif name == "mouse":
                model._mouse_event_cb(make_event(op["e"]))
            elif name == "abort":
                model._abort_listening()
        except Exception as e:  # noqa: BLE001
            error = f"{type(e).__name__}: {e}"
        records.append(
            {
                "calls": list(LOG),
                "emitted": [list(e) for e in emitted],
                "error": error,
                "signals": {k: counts[k] - before[k] for k in counts},
                "types": model.eventTypes,
                "multiple": model.multipleInputs,
                "enabled": model.enabled,
                "inputs": len(model._inputs),
            }
        )
    return records


def ev(kind: str, ident: list[int], pressed: bool | None = None, g: str = G1) -> dict:
    out = {"t": kind, "id": ident, "g": g}
    if pressed is not None:
        out["p"] = pressed
    return out


def key_ev(scan: int, pressed: bool, ext: int = 0) -> dict:
    return ev("key", [scan, ext], pressed, G1)


def setup(types: list[str], multiple: bool, enable: bool = True) -> list[dict]:
    out = [
        {"op": "types", "v": types},
        {"op": "multiple", "v": multiple},
    ]
    if enable:
        out.append({"op": "enable", "v": True})
    return out


SCRIPTS: dict[str, list[dict]] = {}
A = 30
B = 31
SCRIPTS["types"] = [
    {"op": "types", "v": ["key", "axis"]},
    {"op": "types", "v": ["axis", "key"]},
    {"op": "types", "v": ["KEY"]},
    {"op": "types", "v": ["hat", "button", "axis", "mouse"]},
    {"op": "types", "v": ["nope"]},
    {"op": "multiple", "v": True},
    {"op": "multiple", "v": True},
    {"op": "multiple", "v": False},
    {"op": "enable", "v": True},
    {"op": "enable", "v": True},
    {"op": "enable", "v": False},
    {"op": "enable", "v": False},
]
SCRIPTS["single_button"] = setup(["button"], False) + [
    {"op": "button", "e": ev("button", [3], False)},
    {"op": "button", "e": ev("button", [3], True)},
    {"op": "button", "e": ev("button", [5], True)},
    {"op": "enable", "v": True},
    {"op": "button", "e": ev("key", [A, 0], True)},
]
SCRIPTS["multiple_buttons"] = setup(["button"], True) + [
    {"op": "button", "e": ev("button", [3], True)},
    {"op": "button", "e": ev("button", [5], True)},
    {"op": "button", "e": ev("button", [3], True)},
    {"op": "button", "e": ev("button", [5], True, G2)},
    {"op": "button", "e": ev("button", [3], False)},
    {"op": "enable", "v": False},
    {"op": "enable", "v": True},
    {"op": "button", "e": ev("button", [9], False)},
]
SCRIPTS["single_inputs"] = setup(["axis", "hat"], False) + [
    {"op": "single", "e": ev("axis", [1])},
    {"op": "enable", "v": False},
    {"op": "enable", "v": True},
    {"op": "single", "e": ev("hat", [1])},
]
SCRIPTS["keys_single"] = setup(["key"], False) + [
    {"op": "key", "e": key_ev(A, True)},
    {"op": "enable", "v": True},
    {"op": "enable", "v": False},
    {"op": "enable", "v": True},
    {"op": "key", "e": key_ev(ESC[0], True, int(ESC[1]))},
    {"op": "key", "e": key_ev(ESC[0], False, int(ESC[1]))},
    {"op": "key", "e": key_ev(A, True, 1)},
]
SCRIPTS["keys_multiple"] = setup(["key"], True) + [
    {"op": "key", "e": key_ev(A, True)},
    {"op": "key", "e": key_ev(B, True)},
    {"op": "key", "e": key_ev(ESC[0], True, int(ESC[1]))},
    {"op": "key", "e": key_ev(A, True)},
    {"op": "key", "e": key_ev(B, False)},
    {"op": "enable", "v": True},
    {"op": "key", "e": key_ev(ESC[0], False, int(ESC[1]))},
]
SCRIPTS["keys_not_listened"] = setup(["button"], False) + [
    {"op": "key", "e": key_ev(ESC[0], True, int(ESC[1]))},
    {"op": "key", "e": key_ev(ESC[0], False, int(ESC[1]))},
    {"op": "key", "e": key_ev(A, True)},
]
SCRIPTS["keys_esc_multiple_not_listened"] = setup(["axis"], True) + [
    {"op": "key", "e": key_ev(ESC[0], True, int(ESC[1]))},
    {"op": "key", "e": key_ev(ESC[0], False, int(ESC[1]))},
]
SCRIPTS["mouse"] = setup(["mouse"], False) + [
    {"op": "mouse", "e": ev("mouse", [MouseButton.Left.value], False)},
    {"op": "mouse", "e": ev("mouse", [MouseButton.Left.value], True)},
    {"op": "enable", "v": True},
    {"op": "mouse", "e": ev("mouse", [MouseButton.WheelUp.value], True)},
    {"op": "enable", "v": True},
    {"op": "multiple", "v": True},
    {"op": "mouse", "e": ev("mouse", [MouseButton.Right.value], True)},
    {"op": "mouse", "e": ev("mouse", [MouseButton.WheelDown.value], True)},
    {"op": "types", "v": ["key"]},
    {"op": "mouse", "e": ev("mouse", [MouseButton.Right.value], True)},
]
SCRIPTS["abort"] = setup(["key"], True) + [
    {"op": "key", "e": key_ev(A, True)},
    {"op": "abort"},
    {"op": "key", "e": key_ev(A, False)},
    {"op": "abort"},
]
SCRIPTS["late_input_after_stop"] = setup(["button"], False) + [
    {"op": "enable", "v": False},
    {"op": "button", "e": ev("button", [4], True)},
    {"op": "button", "e": ev("button", [4], True)},
]


def main() -> None:
    out = {
        "esc": ESC,
        "wheels": [MouseButton.WheelUp.value, MouseButton.WheelDown.value],
        "scripts": {
            name: {"ops": ops, "records": run(ops)} for name, ops in SCRIPTS.items()
        },
    }
    OUT.write_text(json.dumps(out, indent=1, sort_keys=True) + "\n", encoding="utf-8")
    print("wrote", OUT)


if __name__ == "__main__":
    main()
