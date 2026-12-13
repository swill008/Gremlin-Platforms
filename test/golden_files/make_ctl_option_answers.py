# -*- coding: utf-8; -*-
# SPDX-License-Identifier: GPL-3.0-only

"""Builds test/golden_files/ctl_option_answers.json: what today's Python control
API answers for option.get, options.list, option.set (the checks before the
change) and the trace and log calls' argument errors, over a small fixed set of
settings (the program's real keys in settings_layout.LAYOUT). The Rust calls
(native/crates/app/src/shell/ctl_calls.rs) must answer the same.

Update the file ONLY when the behaviour changes on purpose (spec change):

    poetry run python test/golden_files/make_ctl_option_answers.py

Run it with a temporary USERPROFILE (set here); the settings are an in-memory
stand-in for `Configuration` (the Rust owner is not needed), nothing is saved.
"""

from __future__ import annotations

import json
import os
import sys
import tempfile
from pathlib import Path
from typing import Any

ROOT = Path(__file__).resolve().parents[2]
os.environ["USERPROFILE"] = tempfile.mkdtemp(prefix="ctl_option_answers_")
sys.path.insert(0, str(ROOT))

import gremlin.windows_event_hook as _hooks  # noqa: E402

# No keyboard or mouse hook on this PC, whatever the modules start on import.
_hooks.enabled = False

import gremlin.config as config  # noqa: E402
from gremlin import control_api, settings_layout  # noqa: E402
from gremlin.control_api import CallError  # noqa: E402
from gremlin.types import PropertyType  # noqa: E402

OUT = ROOT / "test" / "golden_files" / "ctl_option_answers.json"

# (section, group, name, type, value, description, properties)
SETTINGS: list[tuple[str, str, str, PropertyType, Any, str, dict]] = [
    (
        "global",
        "general",
        "refresh-axis-on-activation",
        PropertyType.Bool,
        False,
        "Refresh axes.",
        {},
    ),
    (
        "global",
        "general",
        "device-change-behavior",
        PropertyType.Selection,
        "Disable",
        "What a device change does.",
        {"valid_options": ["Disable", "Ignore"]},
    ),
    (
        "global",
        "history",
        "keep-days",
        PropertyType.Int,
        30,
        "Days to keep.",
        {"min": 1, "max": 365},
    ),
    (
        "ui",
        "general",
        "ui-scale",
        PropertyType.Float,
        1.0,
        "The scale.",
        {"min": 0.5, "max": 2.0},
    ),
    (
        "global",
        "history",
        "max-megabytes",
        PropertyType.Int,
        50,
        "Largest file.",
        {"min": 5, "max": 500},
    ),
    (
        "global",
        "control",
        "allow-other-programs",
        PropertyType.Bool,
        True,
        "The switch.",
        {},
    ),
    ("global", "vjoy", "keep-alive", PropertyType.Dict, {}, "Keep awake.", {}),
    (
        "profile",
        "automation",
        "no-profile-action",
        PropertyType.Selection,
        "stop",
        "No profile.",
        {"valid_options": ["stop", "keep", "default"]},
    ),
    ("global", "general", "debug", PropertyType.String, "text", "Logs.", {}),
]


class FakeConfiguration:
    """Just what the control API and settings_layout read."""

    data: dict[tuple[str, str, str], dict] = {}

    def exists(self, section: str, group: str, name: str) -> bool:
        return (section, group, name) in self.data

    def data_type(self, section: str, group: str, name: str) -> PropertyType:
        return self.data[(section, group, name)]["type"]

    def properties(self, section: str, group: str, name: str) -> dict:
        return self.data[(section, group, name)]["props"]

    def description(self, section: str, group: str, name: str) -> str:
        return self.data[(section, group, name)]["description"]

    def value(self, section: str, group: str, name: str) -> Any:  # noqa: ANN401
        return self.data[(section, group, name)]["value"]

    def get(self, section: str, group: str, name: str, field: str) -> Any:  # noqa: ANN401
        row = self.data[(section, group, name)]
        return row["props"] if field == "properties" else None

    def sections(self) -> list[str]:
        return sorted({k[0] for k in self.data})

    def groups(self, section: str) -> list[str]:
        return sorted({k[1] for k in self.data if k[0] == section})

    def entries(self, section: str, group: str) -> list[str]:
        return sorted(k[2] for k in self.data if k[:2] == (section, group))


for sec, grp, nam, kind, val, desc, props in SETTINGS:
    FakeConfiguration.data[(sec, grp, nam)] = {
        "type": kind,
        "value": val,
        "description": desc,
        "props": props,
    }
config.Configuration = FakeConfiguration  # type: ignore[misc, assignment]
# The History title is the Rust owner's (the Rust test checks it on its own).
config.settings_history_title = lambda keys: "Changed " + ", ".join(keys)  # type: ignore[assignment]

CHANGES: list[tuple[tuple[str, str, str], Any]] = []


def _record(key: tuple[str, str, str], value: Any) -> bool:  # noqa: ANN401
    CHANGES.append((key, value))
    return True


settings_layout.change_setting = _record  # type: ignore[assignment]
control_api._by_api = lambda _title, _area, work: work()  # type: ignore[assignment]


def run(call: Any, args: dict) -> dict:  # noqa: ANN401
    """The answer: {"ok": result} or {"error": text, "code": code}."""
    del CHANGES[:]
    try:
        out = {"ok": call(args)}
    except CallError as error:
        out = {"error": str(error), "code": error.code}
    if CHANGES:
        out["changed"] = [["/".join(k), v] for k, v in CHANGES]
    return out


class FakeDevice:
    """What `device_initialization.joystick_devices()` lists."""

    def __init__(self, spec: dict) -> None:
        self.name = spec["name"]
        self.device_guid = spec["guid"]
        self.is_virtual = spec["virtual"]
        self.vjoy_id = spec["vjoy_id"]
        self.axis_count = spec["axes"]
        self.button_count = spec["buttons"]
        self.hat_count = spec["hats"]


def device_cases() -> list[dict]:
    """The `devices` call over fixed plugged-in and known devices."""
    from gremlin import device_initialization  # noqa: PLC0415
    from gremlin.modules import device_class, store  # noqa: PLC0415

    def plugged(
        name: str, guid: str, axes: int, buttons: int, hats: int, vjoy: int = 0
    ) -> dict:
        return {
            "name": name,
            "guid": guid,
            "virtual": bool(vjoy),
            "vjoy_id": vjoy or None,
            "axes": axes,
            "buttons": buttons,
            "hats": hats,
        }

    def known(name: str, guid: str, connected: bool = False, label: str = "") -> dict:
        row = {"name": name, "guid": guid, "connected": connected}
        if label:
            row["label"] = label
        return row

    keyboard = "{" + str(device_class.guid_of_kind("keyboard")).upper() + "}"
    stick = "{6D30B8B5-1111-2222-3333-444455556666}"
    vjoy = "{AAAA0000-1111-2222-3333-444455556666}"
    scenarios = [
        {"plugged": [], "known": []},
        {
            "plugged": [
                plugged("Stick A", stick, 6, 32, 1),
                plugged("Stick B", "11111111-2222-3333-4444-555555555555", 2, 8, 0),
                plugged("vJoy Device", vjoy, 8, 128, 4, vjoy=1),
            ],
            "known": [
                known("Stick A", stick),
                known("Stick B again", "{11111111-2222-3333-4444-555555555555}"),
                known("Plugged", "{22222222-2222-3333-4444-555555555555}", True),
                known("Old Stick", "{33333333-2222-3333-4444-555555555555}"),
                known("Old Stick Twin", "33333333222233334444555555555555"),
                known(
                    "Pedals",
                    "{44444444-2222-3333-4444-555555555555}",
                    label="Rudder pedals",
                ),
                known("No Id", ""),
                known("Keyboard", keyboard),
                known("vJoy Device 1", "{55555555-2222-3333-4444-555555555555}"),
                known("Gremlin vJoy", vjoy),
                known("Odd", "not-a-guid"),
                known("", "{66666666-2222-3333-4444-555555555555}"),
                known("Urn", "urn:uuid:77777777-2222-3333-4444-555555555555"),
            ],
        },
    ]
    out = []
    for scenario in scenarios:
        fakes = [FakeDevice(spec) for spec in scenario["plugged"]]
        device_initialization.joystick_devices = lambda fakes=fakes: fakes  # type: ignore[assignment]
        store.live_devices = lambda fakes=fakes: fakes  # type: ignore[assignment]
        store.known_devices = lambda rows=scenario["known"]: rows  # type: ignore[assignment]
        out.append({**scenario, "answer": run(control_api._devices, {})})
    return out


def main() -> None:
    cases: list[dict] = []

    def add(name: str, call: Any, args: dict) -> None:  # noqa: ANN401
        cases.append({"call": name, "args": args, **{"answer": run(call, args)}})

    add("options.list", control_api._options_list, {})
    for key in (
        "global/general/refresh-axis-on-activation",
        "global/general/device-change-behavior",
        "global/history/keep-days",
        "ui/general/ui-scale",
        "global/control/allow-other-programs",
        "global/vjoy/keep-alive",
        "profile/automation/no-profile-action",
        "global/general/debug",
        "global/general",
        "global/general/",
        "a/b/c/d",
        "global/general/nothing",
        "nothing/at/all",
    ):
        add("option.get", control_api._option_get, {"key": key})
    sets: list[tuple[str, Any]] = [
        ("global/general/refresh-axis-on-activation", True),
        ("global/general/refresh-axis-on-activation", "Yes"),
        ("global/general/refresh-axis-on-activation", " off "),
        ("global/general/refresh-axis-on-activation", 1),
        ("global/general/refresh-axis-on-activation", 2),
        ("global/general/refresh-axis-on-activation", 1.5),
        ("global/general/refresh-axis-on-activation", "maybe"),
        ("global/general/refresh-axis-on-activation", ["x"]),
        ("global/general/device-change-behavior", "Ignore"),
        ("global/general/device-change-behavior", "Stop"),
        ("global/general/device-change-behavior", "Disable"),
        ("global/general/device-change-behavior", 3),
        ("global/history/keep-days", 45),
        ("global/history/keep-days", "45"),
        ("global/history/keep-days", " 45 "),
        ("global/history/keep-days", 45.0),
        ("global/history/keep-days", 45.5),
        ("global/history/keep-days", 0),
        ("global/history/keep-days", 366),
        ("global/history/keep-days", "many"),
        ("global/history/keep-days", True),
        ("global/history/keep-days", "inf"),
        ("global/history/max-megabytes", 4),
        ("global/history/max-megabytes", 5),
        ("ui/general/ui-scale", 1.25),
        ("ui/general/ui-scale", "2"),
        ("ui/general/ui-scale", 0.1),
        ("ui/general/ui-scale", 2.5),
        ("global/vjoy/keep-alive", {}),
        ("global/control/allow-other-programs", False),
        ("global/general/debug", "more"),
        ("global/general/debug", 5),
        ("global/general/nothing", 5),
        ("bad", 5),
    ]
    for key, value in sets:
        add("option.set", control_api._option_set, {"key": key, "value": value})
    from gremlin import trace  # noqa: PLC0415

    add("trace.on", control_api._trace_on, {"category": "nothing"})
    add("trace.off", control_api._trace_off, {"category": "osc/nothing"})
    out = {
        "trace_categories": [c.name for c in trace.categories()],
        "settings": [
            {
                "key": f"{s}/{g}/{n}",
                "type": PropertyType.to_string(kind),
                "value": val,
                "description": desc,
                "properties": props,
            }
            for s, g, n, kind, val, desc, props in SETTINGS
        ],
        "switch_refused": control_api.SWITCH_REFUSED_TEXT,
        "devices": device_cases(),
        "cases": cases,
    }
    OUT.write_text(
        json.dumps(out, indent=2, ensure_ascii=False) + "\n", encoding="utf-8"
    )
    print(f"wrote {OUT} ({len(cases)} cases)")
    sys.stdout.flush()
    os._exit(0)


if __name__ == "__main__":
    main()
