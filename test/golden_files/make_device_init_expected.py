# -*- coding: utf-8; -*-
# SPDX-License-Identifier: GPL-3.0-only

"""Builds test/golden_files/device_init_expected.json: what today's Python
`gremlin/device_initialization.py` gives for scripted device scans (Rust port,
stage J1 group C: `native/crates/app/src/runtime/devices.rs`).

Each case is a list of steps: a scan (the devices the driver lists and the
vJoy devices the vJoy driver has set up) or `announce` (the main window is
up). After every step the generator records the device lists, the vJoy
numbers, what was left out and why, the log and trace lines, the errors shown,
the vJoy resets, the twin names saved, what was forgotten and the folder-name
and layout calls. Nothing reaches a driver: dill, the output module, the
settings, the module store and the notices are fakes.

Read by native/crates/app/src/runtime/tests.rs.

Update the file ONLY when the behaviour changes on purpose (spec change):

    poetry run python test/golden_files/make_device_init_expected.py

Run it with a temporary USERPROFILE (it sets one itself).
"""

from __future__ import annotations

import json
import logging
import os
import sys
import tempfile
import uuid
from pathlib import Path
from typing import Any
from unittest import mock

ROOT = Path(__file__).resolve().parents[2]
os.environ["USERPROFILE"] = tempfile.mkdtemp(prefix="device_init_")
sys.path.insert(0, str(ROOT))

import gremlin.windows_event_hook as _hooks  # noqa: E402

# No keyboard or mouse hook on this PC, whatever the modules start on import.
_hooks.enabled = False

import dill  # noqa: E402
from gremlin import device_initialization as di  # noqa: E402
from gremlin.modules.ids import guid_key  # noqa: E402

OUT = Path(__file__).with_name("device_init_expected.json")


class _Map:
    def __init__(self, linear: int, axis: int) -> None:
        self.linear_index = linear
        self.axis_index = axis


class FakeGuid:
    """The parts of dill.GUID the module reads."""

    def __init__(self, text: str) -> None:
        self.uuid = uuid.UUID(text)

    def __str__(self) -> str:
        h = self.uuid.hex.upper()
        return f"{h[0:8]}-{h[8:12]}-{h[12:16]}-{h[16:20]}-{h[20:32]}"


class FakeSummary:
    """dill.DeviceSummary as the scan reads it."""

    def __init__(self, spec: dict[str, Any]) -> None:
        self.device_guid = FakeGuid(spec["guid"])
        self.name = spec["name"]
        self.vendor_id = spec.get("vendor", 0x7E57)
        self.product_id = spec.get("product", 1)
        axes = spec.get("axes", [1, 2, 3])
        self.axis_count = len(axes)
        self.axis_map = [_Map(i + 1, a) for i, a in enumerate(axes)] + [
            _Map(0, 0) for _ in range(8 - len(axes))
        ]
        self.button_count = spec.get("buttons", 8)
        self.hat_count = spec.get("hats", 1)
        self.vjoy_id = -1
        self.own_pad = bool(spec.get("own_pad", False))

    @property
    def is_virtual(self) -> bool:
        return self.vendor_id == 0x1234 and self.product_id == 0xBEAD

    def set_vjoy_id(self, vjoy_id: int) -> None:
        assert self.is_virtual is True
        self.vjoy_id = vjoy_id


def vjoy_spec(guid: str, axes: int, buttons: int, hats: int) -> dict[str, Any]:
    return {
        "guid": guid,
        "name": "vJoy Device",
        "vendor": 0x1234,
        "product": 0xBEAD,
        "axes": list(range(1, axes + 1)),
        "buttons": buttons,
        "hats": hats,
    }


G = [f"{i:08x}-0000-0000-0000-{i:012x}" for i in range(1, 20)]

CASES: list[dict[str, Any]] = [
    {
        "name": "start_one_stick_and_vjoy",
        "files": {},
        "module_files": [],
        "steps": [
            {
                "scan": [
                    {"guid": G[0], "name": "Stick"},
                    vjoy_spec(G[1], 8, 32, 4),
                ],
                "vjoy": {"1": [8, 32, 4, True]},
            },
            {"announce": True},
            {
                "scan": [
                    {"guid": G[0], "name": "Stick"},
                    vjoy_spec(G[1], 8, 32, 4),
                ],
                "vjoy": {"1": [8, 32, 4, True]},
            },
        ],
    },
    {
        "name": "sorted_physical_by_name_vjoy_by_number",
        "files": {},
        "module_files": [],
        "steps": [
            {
                "scan": [
                    vjoy_spec(G[5], 8, 64, 0),
                    {"guid": G[0], "name": "Zeta"},
                    vjoy_spec(G[4], 8, 32, 4),
                    {"guid": G[1], "name": "Alpha"},
                    {"guid": G[2], "name": "alpha"},
                ],
                "vjoy": {"1": [8, 64, 0, True], "2": [8, 32, 4, True]},
            },
        ],
    },
    {
        "name": "twins_named_and_forgotten",
        "files": {"T.16000M": G[3]},
        "module_files": [],
        "steps": [
            {
                "scan": [
                    {"guid": G[2], "name": "T.16000M"},
                    {"guid": G[3], "name": "T.16000M"},
                    {"guid": G[4], "name": "T.16000M"},
                ],
                "vjoy": {},
            },
            {
                "scan": [
                    {"guid": G[2], "name": "T.16000M"},
                    {"guid": G[3], "name": "T.16000M"},
                    {"guid": G[4], "name": "T.16000M"},
                ],
                "vjoy": {},
            },
            {
                "scan": [
                    {"guid": G[3], "name": "T.16000M"},
                    {"guid": G[4], "name": "T.16000M"},
                ],
                "vjoy": {},
            },
        ],
    },
    {
        "name": "stale_twin_name_dropped",
        "files": {},
        "module_files": [["Old Stick (2)", G[6].upper()]],
        "stored_twins": {G[6].upper(): "Old Stick (2)", G[7].upper(): "Gone (2)"},
        "steps": [
            {
                "scan": [
                    {"guid": G[6], "name": "New Name"},
                ],
                "vjoy": {},
            },
        ],
    },
    {
        "name": "vjoy_problems",
        "files": {},
        "module_files": [],
        "steps": [
            {
                "scan": [
                    {"guid": G[0], "name": "Stick"},
                    vjoy_spec(G[10], 8, 32, 4),
                    vjoy_spec(G[11], 6, 16, 0),
                    vjoy_spec(G[12], 6, 16, 0),
                    vjoy_spec(G[13], 4, 8, 1),
                ],
                "vjoy": {
                    "1": [8, 32, 4, False],
                    "2": [6, 16, 0, True],
                    "3": [6, 16, 0, True],
                    "4": [4, 8, 1, True],
                    "5": [4, 8, 1, True],
                    "6": [2, 2, 0, True],
                },
            },
            {"announce": True},
            {
                "scan": [
                    {"guid": G[0], "name": "Stick"},
                    vjoy_spec(G[10], 8, 32, 4),
                    vjoy_spec(G[11], 6, 16, 0),
                    vjoy_spec(G[12], 6, 16, 0),
                    vjoy_spec(G[13], 4, 8, 1),
                    {"guid": G[1], "name": "Pedals"},
                ],
                "vjoy": {
                    "1": [8, 32, 4, False],
                    "2": [6, 16, 0, True],
                    "3": [6, 16, 0, True],
                    "4": [4, 8, 1, True],
                    "5": [4, 8, 1, True],
                    "6": [2, 2, 0, True],
                },
            },
            {
                "scan": [
                    {"guid": G[0], "name": "Stick"},
                    vjoy_spec(G[10], 8, 32, 4),
                ],
                "vjoy": {"1": [8, 32, 4, True]},
            },
            {
                "scan": [
                    {"guid": G[0], "name": "Stick"},
                ],
                "vjoy": {"1": [8, 32, 4, True]},
            },
        ],
    },
    {
        "name": "own_pad_and_layout_change",
        "files": {},
        "module_files": [["Pad", G[8].upper()]],
        "steps": [
            {
                "scan": [
                    {
                        "guid": G[8],
                        "name": "Pad",
                        "axes": [1, 2, 3, 4, 5],
                        "buttons": 10,
                    },
                    {
                        "guid": G[9],
                        "name": "Xbox 360 Controller",
                        "vendor": 0x045E,
                        "product": 0x028E,
                        "own_pad": True,
                    },
                ],
                "vjoy": {},
            },
            {
                "scan": [
                    {
                        "guid": G[8],
                        "name": "Pad",
                        "axes": [1, 2, 4, 5, 6, 7],
                        "buttons": 16,
                    },
                    {
                        "guid": G[9],
                        "name": "Xbox 360 Controller",
                        "vendor": 0x045E,
                        "product": 0x028E,
                        "own_pad": True,
                    },
                ],
                "vjoy": {},
            },
            {
                "scan": [
                    {
                        "guid": G[8],
                        "name": "Pad",
                        "axes": [1, 2, 4, 5, 6, 7],
                        "buttons": 16,
                    },
                ],
                "vjoy": {},
            },
        ],
    },
    {
        "name": "unplugged_without_module_file_is_forgotten",
        "files": {},
        "module_files": [["Kept", G[15].upper()]],
        "profile_names": {},
        "steps": [
            {
                "scan": [
                    {"guid": G[14], "name": "Brief"},
                    {"guid": G[15], "name": "Kept"},
                    vjoy_spec(G[16], 8, 32, 4),
                ],
                "vjoy": {"1": [8, 32, 4, True]},
            },
            {"scan": [], "vjoy": {"1": [8, 32, 4, True]}},
        ],
        "forget_candidates": {
            "devices": [G[14].upper(), G[15].upper(), G[16].upper()],
            "labels": ["Brief", "Kept", "vJoy 1", "vJoy 2"],
        },
    },
]


class FakeConfig:
    store: dict[str, Any] = {}

    def value(self, section: str, group: str, name: str) -> Any:  # noqa: ANN401
        return FakeConfig.store.get(f"{section}/{group}/{name}")

    def set(self, section: str, group: str, name: str, value: Any) -> None:  # noqa: ANN401
        FakeConfig.store[f"{section}/{group}/{name}"] = value
        Record.current["saved_twins"].append(dict(value))


class Record:
    current: dict[str, Any] = {}


class Capture(logging.Handler):
    def emit(self, record: logging.LogRecord) -> None:
        if "log" in Record.current:
            Record.current["log"].append([record.levelname, record.getMessage()])


def run_case(case: dict[str, Any]) -> list[dict[str, Any]]:
    # Fresh module state.
    di._joystick_devices = __import__("collections").OrderedDict()
    di._left_out = set()
    di._vjoy_problems = []
    di._told = ()
    di._window_up = False
    di._own_pads = []
    di._layout_changed = set()
    di._twins_unsaved = None
    FakeConfig.store = {}
    if "stored_twins" in case:
        FakeConfig.store["global/internal/twin-device-names"] = dict(
            case["stored_twins"]
        )
    module_files = {(n, g) for n, g in case["module_files"]}
    candidates = case.get("forget_candidates", {"devices": [], "labels": []})
    state: dict[str, Any] = {"devices": [], "vjoy": {}}
    steps_out: list[dict[str, Any]] = []

    def device_count() -> int:
        return len(state["devices"])

    def device_by_index(i: int) -> FakeSummary:
        return FakeSummary(state["devices"][i])

    def has_module_file(name: str, guid: str) -> bool:
        # The fake store: a file by name (and id, when one is given), else by id.
        key = guid.upper()
        if name:
            return any(n == name and key in ("", g) for n, g in module_files)
        return any(g == key for _n, g in module_files)

    def aliases_forget(gone: Any) -> None:  # noqa: ANN401
        Record.current["forgot_devices"].extend(
            d for d in candidates["devices"] if gone(d)
        )

    def hidhide_forget(gone: Any) -> None:  # noqa: ANN401
        Record.current["forgot_labels"].extend(
            label for label in candidates["labels"] if gone(label)
        )

    syslog = logging.getLogger("system")
    syslog.setLevel(logging.DEBUG)
    syslog.propagate = False
    handler = Capture()
    syslog.addHandler(handler)
    try:
        with (
            mock.patch.object(dill.DILL, "get_device_count", device_count, create=True),
            mock.patch.object(
                dill.DILL,
                "get_device_information_by_index",
                device_by_index,
                create=True,
            ),
            mock.patch("vigem.ids.is_vigem_xbox_summary", lambda d: d.own_pad),
            mock.patch(
                "gremlin.modules.output.vjoy_ids",
                lambda: sorted(int(k) for k in state["vjoy"]),
            ),
            mock.patch(
                "gremlin.modules.output.vjoy_layout",
                lambda i: tuple(state["vjoy"][str(i)][:3]),
            ),
            mock.patch(
                "gremlin.modules.output.vjoy_hats_continuous",
                lambda i: bool(state["vjoy"][str(i)][3]),
            ),
            mock.patch(
                "gremlin.modules.output.reset_vjoy",
                lambda: Record.current.__setitem__(
                    "vjoy_resets", Record.current["vjoy_resets"] + 1
                ),
            ),
            mock.patch("gremlin.config.Configuration", FakeConfig),
            mock.patch.object(
                di,
                "_file_bound_guid",
                lambda name: guid_key(case["files"].get(name, "")),
            ),
            mock.patch.object(di, "_has_module_file", has_module_file),
            mock.patch.object(
                di, "_profile_names", lambda: dict(case.get("profile_names", {}))
            ),
            mock.patch("gremlin.device_aliases.forget", aliases_forget),
            mock.patch("gremlin.hidhide_setup.forget_devices", hidhide_forget),
            mock.patch("gremlin.input_cache.Joystick") as joystick,
            mock.patch(
                "gremlin.modules.store.sync_dir_name",
                lambda name, guid: Record.current["synced"].append([name, guid]),
            ),
            mock.patch(
                "gremlin.trace.event", lambda text: Record.current["trace"].append(text)
            ),
            mock.patch(
                "gremlin.signal.display_error",
                lambda m, d="": Record.current["errors"].append([m, d]),
            ),
        ):
            joystick.return_value.follow_layouts.side_effect = lambda devs: (
                Record.current["followed"].append([str(d.device_guid) for d in devs])
            )
            for step in case["steps"]:
                Record.current = {
                    "log": [],
                    "trace": [],
                    "errors": [],
                    "vjoy_resets": 0,
                    "saved_twins": [],
                    "forgot_devices": [],
                    "forgot_labels": [],
                    "followed": [],
                    "synced": [],
                }
                if step.get("announce"):
                    di.announce_vjoy_problems()
                    out: dict[str, Any] = {"step": "announce"}
                else:
                    state["devices"] = step["scan"]
                    state["vjoy"] = step["vjoy"]
                    di.joystick_devices_initialization()
                    out = {"step": "scan"}
                out.update(snapshot())
                out.update(Record.current)
                steps_out.append(out)
    finally:
        syslog.removeHandler(handler)
    return steps_out


def describe(dev: Any) -> list[Any]:  # noqa: ANN401
    return [str(dev.device_guid), dev.name, dev.vjoy_id, dev.is_virtual]


def snapshot() -> dict[str, Any]:
    return {
        "joystick_devices": [describe(d) for d in di.joystick_devices()],
        "vjoy_devices": [describe(d) for d in di.vjoy_devices()],
        "physical_devices": [describe(d) for d in di.physical_devices()],
        "information": [describe(d) + [note] for d, note in di.information_devices()],
        "layout_changed": sorted(str(u).upper() for u in di.layout_changed()),
        "problems": [[i, t] for i, t in di._vjoy_problems],
        "stored_twins": dict(sorted(di.stored_twins().items())),
    }


def main() -> None:
    result = {case["name"]: {"case": case, "steps": run_case(case)} for case in CASES}
    OUT.write_text(
        json.dumps(result, indent=1, ensure_ascii=False) + "\n", encoding="utf-8"
    )
    print(f"wrote {OUT}")


if __name__ == "__main__":
    main()
