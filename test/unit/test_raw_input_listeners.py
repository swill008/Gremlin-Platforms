# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""Only the input module runtime and the input module's own tools listen to
raw hardware. Everything else uses the claimed feed (InputModuleRuntime)."""

from __future__ import annotations

import re
from pathlib import Path

_ROOT = Path(__file__).resolve().parents[2]

# File -> why it may read raw hardware.
_ALLOWED = {
    "gremlin/modules/runtime.py": "the input module runtime itself",
    "gremlin/ui/module_model.py": "Configure Input Module: sees inputs to claim them",
    "gremlin/ui/device.py": "the axis graph (input module setup)",
    "gremlin/ui/rust_install.py": (
        "calibration (input module setup): the Calibration window's raw axes, "
        "moved here from device.py's AxisCalibration with the Rust model (H5)"
    ),
    "gremlin/ui/backend.py": "input highlighting (kept as is by choice)",
    "gremlin/ui/device_models.py": (
        "the Rust DeviceAxisSeries' axis stream (it draws the live axes of a "
        "stick, as the Python model did, H25)"
    ),
    "gremlin/ui/util.py": "Listen for input (kept as is) and macro recording",
    "gremlin/controller_activity.py": (
        "Screen Saver Mode's controller hold (12 S7b): sees every physical "
        "controller, including those the game reads directly"
    ),
}

_RAW = re.compile(r"\.(joystick_event|keyboard_event)\.connect\(")


def test_raw_hardware_listeners_are_only_the_allowed_ones() -> None:
    found = set()
    for path in [*_ROOT.joinpath("gremlin").rglob("*.py"),
                 *_ROOT.joinpath("action_plugins").rglob("*.py")]:
        if _RAW.search(path.read_text(encoding="utf-8")):
            found.add(path.relative_to(_ROOT).as_posix())
    assert found <= set(_ALLOWED), sorted(found - set(_ALLOWED))


def test_viewers_and_live_values_use_the_claimed_feed() -> None:
    # The Rust Xbox page (XboxPadLive) and the vJoy Viewer's cards take the claimed feed
    # through the functions that connect it (rust_install), never raw hardware.
    text = (_ROOT / "gremlin/ui/rust_install.py").read_text(encoding="utf-8")
    forwards = ("_xbox_live_forward", "_viewer_live_forward", "_viewer_state_forward")
    for forward in forwards:
        assert re.search(
            r"InputModuleRuntime\(\)\.event\.connect\([^)]*" + forward, text
        ), forward
