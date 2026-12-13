# -*- coding: utf-8; -*-
# SPDX-License-Identifier: GPL-3.0-only

"""Builds test/golden_files/output_module_devices_expected.json: what the Python
program's `OutputModuleDevices` (`gremlin/ui/output_modules.py`, the vJoy selector's
model) answers and sends over a few worlds (no vJoy, vJoy 1 and 2 with claims, a vJoy
turned off, a module change notice), for the Rust rules
(native/crates/core/src/output_devices.rs, MH-OUTDEV) to match.

A world is the output modules (name, claim) and what the vJoy driver lists for each
(`output.vjoy_modules` and `output.vjoy_driver_ids` are the two seams; nothing touches
a real driver). Each step is a call on the model or a change of the world followed by
`signal.cantSendChanged`; it records the signals sent, in order, and every property.

Update the file ONLY when the behaviour changes on purpose (spec change):

    poetry run python test/golden_files/make_output_module_devices_expected.py

Run with a temporary USERPROFILE (set here); it opens no window and loads no driver.
"""

from __future__ import annotations

import json
import os
import sys
import tempfile
from pathlib import Path
from types import SimpleNamespace
from typing import Any
from unittest import mock

ROOT = Path(__file__).resolve().parents[2]
os.environ["USERPROFILE"] = tempfile.mkdtemp(prefix="output_devices_")
sys.path.insert(0, str(ROOT))
import gremlin.windows_event_hook  # noqa: E402

# No keyboard or mouse hook, ever (as test/conftest.py).
gremlin.windows_event_hook.enabled = False
# isort: split
from gremlin.modules import claim as claim_module  # noqa: E402
from gremlin.modules import output  # noqa: E402
from gremlin.signal import signal  # noqa: E402
from gremlin.ui import output_modules  # noqa: E402

OUT = ROOT / "test" / "golden_files" / "output_module_devices_expected.json"

# The OSC rows' uids by (kind, number): the one seam of an OSC claim's names.
OSC_UIDS = {"button:2": "abc"}

PROPS = (
    "vjoyDevices",
    "inputChoices",
    "validTypes",
    "hasValidVJoyDevices",
    "currentUnclaimed",
    "currentReason",
)


def module(
    vjoy_id: int,
    name: str,
    claim: dict[str, Any],
    driver: dict[str, list[int]] | None,
) -> dict[str, Any]:
    """A vJoy output module and the ids the driver lists (None: not listed)."""
    return {"vjoy_id": vjoy_id, "name": name, "claim": claim, "driver": driver}


def driver(axes: int, buttons: int, hats: int) -> dict[str, list[int]]:
    return {
        "axes": list(range(1, axes + 1)),
        "buttons": list(range(1, buttons + 1)),
        "hats": list(range(1, hats + 1)),
    }


class World:
    """The two seams, read from the current list of modules."""

    def __init__(self, modules: list[dict[str, Any]]) -> None:
        self.modules = modules

    def vjoy_modules(self) -> list[tuple[int, Any]]:
        return sorted(
            (
                m["vjoy_id"],
                SimpleNamespace(name=m["name"], claim=dict(m["claim"])),
            )
            for m in self.modules
        )

    def driver_ids(self, vjoy_id: int) -> dict[str, set[int]]:
        for m in self.modules:
            if m["vjoy_id"] == int(vjoy_id) and m["driver"]:
                return {k: set(v) for k, v in m["driver"].items()}
        return {"axes": set(), "buttons": set(), "hats": set()}


def run_world(name: str, modules: list[dict[str, Any]], steps: list[dict]) -> dict:
    world = World(modules)
    with (
        mock.patch.object(output, "vjoy_modules", world.vjoy_modules),
        mock.patch.object(output, "vjoy_driver_ids", world.driver_ids),
        mock.patch.object(
            claim_module,
            "_osc_uid",
            lambda kind, number: OSC_UIDS.get(f"{kind}:{number}", ""),
        ),
    ):
        model = output_modules.OutputModuleDevices()
        seen: list[list[Any]] = []
        model.choicesChanged.connect(lambda: seen.append(["choicesChanged", []]))
        model.validTypesChanged.connect(lambda: seen.append(["validTypesChanged", []]))
        model.currentSelectionChanged.connect(
            lambda *a: seen.append(["currentSelectionChanged", list(a)])
        )
        model.currentValuesChanged.connect(
            lambda *a: seen.append(["currentValuesChanged", list(a)])
        )
        done = []
        for step in steps:
            seen.clear()
            error = ""
            call, args = step["call"], step.get("args", [])
            try:
                if call == "validTypes":
                    model.setProperty("validTypes", args[0])
                    # The property setter raises into Qt, not here: read it back.
                    if args[0] and model.property("validTypes") != args[0]:
                        error = "Invalid type in lookup"
                elif call == "setInitialState":
                    model.setInitialState(*args)
                elif call == "setState":
                    model.setState(*args)
                elif call == "world":
                    world.modules = step["modules"]
                    signal.cantSendChanged.emit()
                else:
                    raise ValueError(call)
            except Exception as exc:  # noqa: BLE001 - recorded
                error = str(exc)
            done.append(
                {
                    **step,
                    "signals": [list(s) for s in seen],
                    "error": error,
                    "props": {p: model.property(p) for p in PROPS},
                }
            )
        return {"name": name, "modules": modules, "steps": done}


def main() -> None:
    worlds = []
    worlds.append(
        run_world(
            "no vJoy",
            [],
            [
                {"call": "validTypes", "args": [["button"]]},
                {"call": "setInitialState", "args": [1, "button", 3]},
                {
                    "call": "setState",
                    "args": ["vJoy 1 (no output module)", "⚠ Button 3"],
                },
                {"call": "setState", "args": ["vJoy 7", "Button 1"]},
                {"call": "setInitialState", "args": [0, "button", 0]},
            ],
        )
    )
    claim1 = {
        "axes": [1, 2, 3, 4],
        "buttons": [1, 2, 3, 4, 5, 6, 7, 8],
        "hats": [1],
        "friendly": {"button:2": "Fire", "axis:1": "Roll"},
    }
    claim2 = {"axes": [1, 2], "buttons": list(range(1, 41)), "hats": []}
    both = [
        module(1, "vJoy 1", claim1, driver(6, 32, 1)),
        module(2, "Rudder pedals", claim2, driver(8, 4, 0)),
    ]
    worlds.append(
        run_world(
            "vJoy 1 and 2 with claims",
            both,
            [
                {"call": "validTypes", "args": [["button", "axis"]]},
                {"call": "validTypes", "args": [["button", "axis"]]},
                {"call": "setInitialState", "args": [1, "button", 2]},
                {"call": "setState", "args": ["vJoy 1", "Button 3"]},
                {"call": "setState", "args": ["Rudder pedals", "Button 3"]},
                {"call": "setState", "args": ["vJoy 1", "Button 3"]},
                {"call": "setState", "args": ["vJoy 1", "Fire"]},
                {"call": "setInitialState", "args": [1, "axis", 1]},
                {"call": "setState", "args": ["Rudder pedals", "Roll"]},
                {"call": "setState", "args": ["Nothing", "Nothing"]},
                {"call": "setInitialState", "args": [2, "button", 40]},
                {"call": "setInitialState", "args": [2, "axis", 5]},
                {"call": "setState", "args": ["Rudder pedals", "⚠ Z Axis"]},
                {"call": "setState", "args": ["Rudder pedals", "Y Axis"]},
                {"call": "setInitialState", "args": [1, "hat", 1]},
                {"call": "validTypes", "args": [["hat", "button"]]},
                {"call": "setInitialState", "args": [1, "hat", 1]},
                {"call": "setInitialState", "args": [3, "button", 1]},
                {"call": "setInitialState", "args": [1, "bogus", 1]},
                {"call": "validTypes", "args": [["bogus"]]},
                {"call": "validTypes", "args": [[]]},
                {"call": "setInitialState", "args": [1, "button", 1]},
            ],
        )
    )
    off = [
        module(
            3, "vJoy 3", {"axes": [1, 2], "buttons": [1, 2, 3, 40], "hats": []}, None
        ),
        module(
            4, "vJoy 4", {"axes": [1], "buttons": [1, 2], "hats": []}, driver(8, 2, 0)
        ),
    ]
    on = [
        module(
            3,
            "vJoy 3",
            {"axes": [1, 2], "buttons": [1, 2, 3, 40], "hats": []},
            driver(8, 32, 0),
        ),
        module(
            4, "vJoy 4", {"axes": [1], "buttons": [1, 2], "hats": []}, driver(8, 2, 0)
        ),
    ]
    worlds.append(
        run_world(
            "a vJoy turned off, then on",
            off,
            [
                {"call": "validTypes", "args": [["button"]]},
                {"call": "setInitialState", "args": [3, "button", 2]},
                {"call": "setState", "args": ["vJoy 4", "Button 2"]},
                {"call": "setState", "args": ["vJoy 3", "Button 2"]},
                {"call": "setInitialState", "args": [3, "button", 40]},
                {"call": "world", "modules": on},
                {"call": "setInitialState", "args": [3, "button", 40]},
                {"call": "world", "modules": off},
                {"call": "world", "modules": off},
            ],
        )
    )
    changed = [
        module(
            1,
            "Stick base",
            {"axes": [1, 2], "buttons": [1, 2, 3], "hats": [1]},
            driver(8, 32, 1),
        ),
    ]
    renamed = [
        module(
            1,
            "Stick base 2",
            {"axes": [1], "buttons": [2, 3], "hats": [1]},
            driver(8, 32, 1),
        ),
        module(
            2, "vJoy 2", {"axes": [1], "buttons": [1], "hats": []}, driver(8, 32, 1)
        ),
    ]
    osc = [
        module(
            1,
            "Osc named",
            {
                "axes": [1],
                "buttons": [1, 2],
                "hats": [],
                "friendly": {"osc:abc": "Named by uid", "button:1": "Ignored"},
            },
            driver(8, 32, 1),
        )
    ]
    worlds.append(
        run_world(
            "a module change notice",
            changed,
            [
                {"call": "validTypes", "args": [["button", "hat"]]},
                {"call": "setInitialState", "args": [1, "button", 3]},
                {"call": "world", "modules": renamed},
                {"call": "setState", "args": ["Stick base 2", "Button 3"]},
                {"call": "world", "modules": renamed},
                {"call": "world", "modules": []},
                {"call": "world", "modules": changed},
                {"call": "world", "modules": osc},
            ],
        )
    )
    OUT.write_text(
        json.dumps({"osc_uids": OSC_UIDS, "worlds": worlds}, indent=1) + "\n",
        encoding="utf-8",
    )
    print(f"wrote {OUT}")


if __name__ == "__main__":
    main()
    sys.stdout.flush()
    # The program's import starts threads that would keep the process alive.
    os._exit(0)
