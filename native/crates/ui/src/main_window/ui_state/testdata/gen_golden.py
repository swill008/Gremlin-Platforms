# -*- coding: utf-8; -*-
# SPDX-License-Identifier: GPL-3.0-only
"""Writes golden.json: what the real Python UIState (gremlin/ui/backend.py) does for
scripted calls, so the Rust rules (main_window/ui_state.rs) can be compared with it.
The ops are part of the file: the Rust test replays them.

Run from the repo root with the Poetry interpreter and a temporary USERPROFILE:
    python native/crates/ui/src/main_window/ui_state/testdata/gen_golden.py
"""

from __future__ import annotations

import json
import pathlib
import sys
import types
import uuid

ROOT = pathlib.Path(__file__).resolve().parents[7]
sys.path.insert(0, str(ROOT))

from PySide6 import QtCore  # noqa: E402

app = QtCore.QCoreApplication.instance() or QtCore.QCoreApplication([])

# The Rust UI module is not needed to read UIState: a stand-in for rust_install.


class _NoRust(types.ModuleType):
    def __getattr__(self, name: str) -> object:
        return lambda *args, **kwargs: None


sys.modules["gremlin.ui.rust_install"] = _NoRust("gremlin.ui.rust_install")

import gremlin.windows_event_hook as _hooks  # noqa: E402

# No keyboard or mouse hook on this PC, whatever the modules start on import.
_hooks.enabled = False

import dill  # noqa: E402
import gremlin.ui.backend as backend  # noqa: E402
from gremlin import device_initialization, event_handler  # noqa: E402
from gremlin.signal import signal  # noqa: E402
from gremlin.types import InputType  # noqa: E402
from gremlin.ui.device import InputIdentifier  # noqa: E402

OUT = pathlib.Path(__file__).with_name("golden.json")
STICK = "11111111-2222-3333-4444-555555555555"
OTHER = "22222222-2222-3333-4444-555555555555"
KEYBOARD = str(dill.UUID_Keyboard)


class FakeListener(QtCore.QObject):
    device_change_event = QtCore.Signal()
    joystick_event = QtCore.Signal(object)


LISTENER = FakeListener()
event_handler.EventListener = lambda: LISTENER  # type: ignore[assignment,misc]

PHYSICAL: list[str] = []
CALLS: list[str] = []


class Guid:
    def __init__(self, text: str) -> None:
        self.uuid = uuid.UUID(text)

    def __str__(self) -> str:
        return str(self.uuid)


def fake_physical_real() -> list[object]:
    CALLS.append("physical_devices")
    return [types.SimpleNamespace(device_guid=Guid(g)) for g in PHYSICAL]


device_initialization.physical_devices = fake_physical_real  # type: ignore[assignment]


def kind_of(name: str | None) -> InputType | None:
    return None if name is None else InputType.to_enum(name)


def id_of(spec: object) -> object:
    if isinstance(spec, list):
        return (spec[0], bool(spec[1]))
    return spec


# The op list: every entry is (op, args...). Objects are named: "make" creates one.
OPS: list[list[object]] = [
    ["physical", [STICK, OTHER]],
    ["str"],
    ["setCurrentDevice", STICK],  # room is "status": the device change is not run
    ["deviceChange"],
    ["setCurrentRoom", "devices"],
    ["setCurrentRoom", "devices"],
    ["setCurrentRoom", ""],
    ["setCurrentRoom", "devices"],
    ["setCurrentTab", "physical"],
    ["setCurrentTab", "logical"],
    ["deviceChange"],
    ["setCurrentTab", "physical"],
    ["setCurrentDevice", "{" + STICK.upper() + "}"],
    ["setCurrentDevice", "  " + STICK + " "],
    ["setCurrentDevice", OTHER],
    ["setCurrentDevice", "not a uuid"],
    ["setCurrentDevice", ""],
    ["setCurrentDevice", "   "],
    ["setCurrentDevice", "{}"],
    ["setCurrentDevice", OTHER.replace("-", "")],
    ["setCurrentDevice", "urn:uuid:" + STICK],
    ["setCurrentDevice", "{" + OTHER + "}"],
    ["setCurrentDevice", "0x" + "1" * 30],
    ["setCurrentDevice", "0x_" + "1" * 29],
    ["setCurrentDevice", "+" + "2" * 31],
    ["setCurrentDevice", "-" + "2" * 32],
    ["setCurrentDevice", "1_" * 15 + "12"],
    ["setCurrentDevice", "1__" + "2" * 29],
    ["setCurrentDevice", "g" * 32],
    ["setCurrentDevice", "1" * 31],
    ["setCurrentDevice", "1" * 33],
    ["setCurrentDevice", "١" * 32],
    ["setCurrentDevice", "١" * 16 + "a" * 16],
    ["setCurrentDevice", "0x" + "٣" * 30],
    ["setCurrentDevice", "１" * 32],
    ["setCurrentDevice", "Ａ" * 32],
    ["setCurrentDevice", "৯" * 8 + "F" * 24],
    ["setCurrentDevice", "1²" * 16],
    ["setCurrentDevice", "Ⅶ" * 32],
    ["setCurrentDevice", "1٣_" * 10 + "12"],
    ["setCurrentDevice", "\U0001d7ff" * 32],
    ["setCurrentDevice", " " + "5" * 30 + " "],
    ["setCurrentDevice", "5" * 15 + " " + "5" * 16],
    ["setCurrentDevice", STICK],
    ["deviceChange"],
    ["physical", [OTHER]],
    ["deviceChange"],
    ["physical", [OTHER, STICK]],
    ["setCurrentDevice", STICK],
    ["deviceChange"],
    ["physical", []],
    ["deviceChange"],
    ["physical", [STICK]],
    ["setCurrentTab", "physical"],
    ["setCurrentDevice", STICK],
    ["currentInput"],
    ["make", "a", STICK, "axis", 1],
    ["make", "b", STICK, "button", 3],
    ["make", "a2", STICK, "axis", 1],
    ["make", "k", KEYBOARD, "key", [30, False]],
    ["make", "empty", None, None, None],
    ["make", "other", OTHER, "hat", 1],
    ["setCurrentInput", "a", 4],
    ["setCurrentInput", "a", 4],
    ["setCurrentInput", "a2", 4],
    ["setCurrentInput", "a", 5],
    ["setCurrentInput", "b", 5],
    ["setCurrentInput", "b", 6],
    ["setCurrentInput", None, 6],
    ["setCurrentInput", "other", 2],
    ["setCurrentInput", "k", 1],
    ["setCurrentInput", "empty", 0],
    ["setCurrentInput", "empty", 0],
    ["setCurrentDevice", OTHER],
    ["setCurrentDevice", KEYBOARD],
    ["str"],
    ["clearKeyboardInput"],
    ["clearKeyboardInput"],
    ["setCurrentInput", "k", 1],
    ["setCurrentDevice", STICK],
    ["profileChanged"],
    ["setCurrentDevice", KEYBOARD],
    ["setCurrentInput", "k", 1],
    ["profileChanged"],
    ["setCurrentMode", "Default"],
    ["setCurrentMode", "Alt"],
    ["setCurrentMode", "Alt"],
    ["setCurrentMode", ""],
    ["setCurrentRoom", "status"],
    ["setCurrentTab", "logical"],
    ["deviceChanged"],
]


def main() -> None:
    state = backend.UIState()
    seen: list[str] = []
    for name in (
        "deviceChanged",
        "inputChanged",
        "modeChanged",
        "tabChanged",
        "roomChanged",
    ):
        getattr(state, name).connect(lambda n=name: seen.append(n))
    made: dict[str, InputIdentifier] = {}
    by_id: dict[int, str] = {}
    steps = []
    for op in OPS:
        CALLS.clear()
        seen.clear()
        name = op[0]
        result: object = None
        if name == "physical":
            PHYSICAL[:] = op[1]  # type: ignore[index]
        elif name == "make":
            obj = InputIdentifier(
                None if op[2] is None else uuid.UUID(op[2]),  # type: ignore[arg-type]
                kind_of(op[3]),  # type: ignore[arg-type]
                id_of(op[4]),  # type: ignore[arg-type]
            )
            made[op[1]] = obj  # type: ignore[index]
            by_id[id(obj)] = op[1]  # type: ignore[assignment]
        elif name == "setCurrentInput":
            obj = None if op[1] is None else made[op[1]]  # type: ignore[index]
            state.setCurrentInput(obj, op[2])  # type: ignore[arg-type]
        elif name == "deviceChange":
            LISTENER.device_change_event.emit()
        elif name == "profileChanged":
            signal.profileChanged.emit()
        elif name == "deviceChanged":
            LISTENER.device_change_event.emit()
        elif name == "str":
            result = str(state)
        elif name == "currentInput":
            pass
        else:
            getattr(state, name)(*op[1:])
        current = state.currentInput
        steps.append(
            {
                "op": op,
                "emits": list(seen),
                "calls": list(CALLS),
                "result": result,
                "device": state.currentDevice,
                "input": by_id.get(id(current), "fresh"),
                "index": state.currentInputIndex,
                "mode": state.currentMode,
                "tab": state.currentTab,
                "room": state.currentRoom,
                "text": str(state),
            }
        )
    OUT.write_text(json.dumps({"steps": steps}, indent=1), encoding="utf-8")
    print("wrote", OUT, OUT.stat().st_size)


main()
