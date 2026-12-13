# -*- coding: utf-8; -*-
# SPDX-License-Identifier: GPL-3.0-only

from __future__ import annotations

from gremlin import device_initialization, pairing, shared_state
from gremlin.modules import device_class
from gremlin.modules.ids import guid_key

# The Device Mapping Editor's device list (ViewerDeviceModel) is Rust (native/crates/ui,
# input_viewer_model.rs); this is its Python side (gremlin.ui.rust_install._ViewerBackend).


def _is_vjoy_name(name: str) -> bool:
    return str(name or "").lower().startswith("vjoy")


def _connected_keys() -> set[str]:
    keys: set[str] = set()
    for getter in (
        device_initialization.joystick_devices,
        device_initialization.physical_devices,
        device_initialization.input_devices,
    ):
        try:
            devices = getter()
        except Exception:
            continue
        for device in devices or []:
            key = guid_key(getattr(device, "device_guid", ""))
            if key:
                keys.add(key)
    for guid in device_class.INTERNAL_INPUTS:
        keys.add(guid_key(guid))
    return keys


def _pair_label(items: list) -> str:
    """Outputs a device's inputs are wired to. _maps_for_item lists Xbox pads
    with no input type; they are Xbox pads, not vJoy devices."""
    vjoy: set[int] = set()
    xbox: set[int] = set()
    for item in items or []:
        for target, input_type, _ in pairing._maps_for_item(item):
            (xbox if input_type is None else vjoy).add(target)
    labels = [f"vJoy Device {vid}" for vid in sorted(vjoy)]
    labels += [f"Xbox 360 {pad}" for pad in sorted(xbox)]
    return ", ".join(labels)


def device_rows() -> list[dict]:
    """The devices the Device Mapping Editor lists, in the order found (the Rust
    ViewerDeviceModel sorts them: wired devices first, then by name)."""
    rows: list[dict] = []
    seen: set[str] = set()
    connected = _connected_keys()
    profile = shared_state.current_profile
    if profile is not None:
        for device_id, items in (profile.inputs or {}).items():
            if not any(pairing._maps_for_item(item) for item in items or []):
                continue
            guid = str(device_id)
            key = guid_key(guid)
            if key not in connected:
                continue
            rows.append(
                {
                    "guid": guid,
                    "name": pairing.device_label(guid),
                    "pairLabel": _pair_label(items),
                    "mapped": True,
                }
            )
            seen.add(key)
    try:
        devices = device_initialization.physical_devices()
    except Exception:
        devices = []
    for device in devices:
        guid = str(getattr(device, "device_guid", ""))
        name = str(getattr(device, "name", guid))
        if _is_vjoy_name(name):
            continue
        key = guid_key(guid)
        if not key or key not in connected or key in seen:
            continue
        rows.append(
            {
                "guid": guid,
                "name": pairing.device_label(guid) if guid else name,
                "pairLabel": "",
                "mapped": False,
            }
        )
        seen.add(key)
    # The internal inputs (03 S90b), by name: Keyboard, Logical Device, OSC.
    extras = sorted(
        (
            (str(guid), name)
            for guid, (name, _slug) in device_class.INTERNAL_INPUTS.items()
        ),
        key=lambda row: row[1],
    )
    for guid, label in extras:
        key = guid_key(guid)
        if key in seen:
            continue
        rows.append(
            {
                "guid": guid,
                "name": label,
                "pairLabel": "",
                "mapped": False,
            }
        )
        seen.add(key)
    return rows


def available(guid: str, name: str) -> bool:
    """Whether this device's device map can show now: built-ins (vJoy,
    Xbox, Keyboard, Logical Device, OSC) always; a stick only while its
    id is in the live device list, never by its name (03 S90a)."""
    from gremlin.modules import hardware

    return hardware.plugged_in(guid, name)
