# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""What the Trace tab and the Input Tester link read from the program: the
connected joystick devices and where each control goes in the open profile."""

from __future__ import annotations

import uuid
from typing import Any


def connected_devices() -> list[tuple[uuid.UUID, str, list[int], int, int]]:
    """(uuid, name, axis indices, buttons, hats) per connected joystick
    device (not the keyboard: its keys aren't traced)."""
    from gremlin import device_initialization, input_monitor

    found: list[tuple[uuid.UUID, str, list[int], int, int]] = []
    try:
        devices = device_initialization.physical_devices()
    except Exception:
        devices = []
    for dev in devices:
        try:
            uid = dev.device_guid.uuid
            axes = [dev.axis_map[i].axis_index for i in range(dev.axis_count)]
            found.append((
                uid, input_monitor.device_name(uid), axes,
                int(dev.button_count), int(dev.hat_count),
            ))
        except Exception:
            continue
    found.sort(key=lambda d: d[1].casefold())
    return found


def targets(device_uuid: uuid.UUID) -> dict[tuple[str, int], str]:
    """{("axis", 1): "→ vJoy 3 X"}: where each control goes in the open
    profile, from its Map to vJoy actions in any mode."""
    from gremlin import shared_state, usages
    from gremlin.modules import wiring
    from gremlin.types import InputType
    
    kinds: dict[Any, str] = {
        InputType.JoystickAxis: "axis",
        InputType.JoystickButton: "button",
        InputType.JoystickHat: "hat",
    }
    profile = shared_state.current_profile
    found: dict[tuple[str, int], list[str]] = {}
    try:
        items = profile.inputs.get(device_uuid, []) if profile is not None else []
    except Exception:
        items = []
    for item in items or []:
        kind = kinds.get(getattr(item, "input_type", None))
        if kind is None:
            continue
        try:
            key = (kind, int(getattr(item, "input_id", 0)))
        except (TypeError, ValueError):
            continue
        for seq in getattr(item, "action_sequences", []) or []:
            root = getattr(seq, "root_action", None)
            if root is None:
                continue
            for action in usages.walk_actions(root):
                if getattr(action, "tag", "") != "map-to-vjoy":
                    continue
                label = wiring.dest_label(action, short=True)
                if label:
                    found.setdefault(key, []).append(label)
    return {
        key: "→ " + ", ".join(dict.fromkeys(labels)) for key, labels in found.items()
    }
