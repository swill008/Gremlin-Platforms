# -*- coding: utf-8; -*-
# SPDX-License-Identifier: GPL-3.0-only

"""What drives what: an input's bindings read as refs, Map to vJoy / Xbox
destinations and labels, device labels, and the one "bindings changed"
notice (D-01-OWNER-NOTICES). Core, no UI; ui/input_pairing.py shows it."""

from __future__ import annotations

import uuid

from gremlin import device_initialization, shared_state, usages
from gremlin.axis_names import short_name
from gremlin.modules import wiring
from gremlin.notice import BurstNotice, NoticeTimer
from gremlin.signal import signal
from gremlin.types import InputType


def _guid(value: object) -> uuid.UUID | None:
    try:
        return uuid.UUID(str(value or "").strip().strip("{}"))
    except Exception:
        return None


def item_refs(item: object) -> list:
    """Every use in one input's bindings (gremlin.usages, the one walk)."""
    return list(usages.item_usages(None, item))


_MAP_TAGS = ("map-to-vjoy", "map-to-xbox")


def map_refs(refs: list) -> list:
    """The sends of Map to vJoy and Map to Xbox actions themselves (not a
    macro's vJoy steps), in binding order."""
    return [
        ref
        for ref in refs
        if ref.usage.role == "sends-output"
        and ref.usage.own
        and ref.usage.action_tag in _MAP_TAGS
    ]


def _maps_of(refs: list) -> list[tuple[int, object, int]]:
    """(vJoy id, input type, control) per Map to vJoy; (pad, None, 0) per
    Map to Xbox, so ViewerDeviceModel includes the device."""
    out: list[tuple[int, object, int]] = []
    for ref in map_refs(refs):
        target = ref.target
        if target[0] == "vjoy":
            out.append((target[1], InputType(target[2]), target[3]))
        else:
            out.append((target[1], None, 0))
    return out


def _labels_of(refs: list) -> list[str]:
    """Short destination labels of the Map to vJoy / Map to Xbox actions."""
    labels: list[str] = []
    for ref in map_refs(refs):
        target = ref.target
        try:
            if target[0] == "vjoy":
                text = wiring.vjoy_dest(
                    target[1], InputType(target[2]), target[3], short=True
                )
            else:
                text = wiring.xbox_dest(target[1], target[2], short=True)
        except (TypeError, ValueError):
            continue
        if text:
            labels.append(text)
    return labels


def _maps_for_item(item: object) -> list[tuple[int, object, int]]:
    return _maps_of(item_refs(item))


def _dest_labels_for_item(item: object) -> list[str]:
    return _labels_of(item_refs(item))


def _items_for_guid(guid: str) -> list:
    profile = shared_state.current_profile
    if profile is None:
        return []
    uid = _guid(guid)
    if uid is None:
        return []
    return profile.inputs.get(uid, []) or []


def _vjoy_guid(vjoy_id: int) -> str:
    try:
        for device in device_initialization.vjoy_devices():
            if int(getattr(device, "vjoy_id", -1)) == int(vjoy_id):
                return str(device.device_guid)
    except Exception:
        return ""
    return ""


def _device_name(guid: str) -> str:
    uid = _guid(guid)
    hardware = str(guid)
    try:
        if uid is not None:
            hardware = device_initialization.device_name(uid) or hardware
    except Exception:
        pass
    return hardware


# Public doors (GL-093). They call the underscore names, which stay for now.


def parse_guid(value: object) -> uuid.UUID | None:
    """A device id as a UUID (None when it isn't one)."""
    return _guid(value)


# The one depth-first action walk (gremlin.usages); device_map_labels,
# hardware_profile and trace_model call it by this name.
walk_actions = usages.walk_actions


def dest_labels_for_item(item: object) -> list[str]:
    """Short labels of the outputs an input drives."""
    return _dest_labels_for_item(item)


def items_for_guid(guid: str) -> list:
    """The open profile's inputs of a device."""
    return list(_items_for_guid(guid))


def device_name(guid: str) -> str:
    """A device's name by its id (the id when unknown)."""
    return _device_name(guid)


def device_label(guid: str) -> str:
    """Name to show for a device. DILL only knows hardware, so the built-in
    devices are named here; _device_name stays for module file lookups."""
    from gremlin.modules.device_class import INTERNAL_INPUTS

    uid = _guid(guid)
    if uid in INTERNAL_INPUTS:
        return INTERNAL_INPUTS[uid][0]
    if uid is not None:
        # The name every screen shows (alias, twin name, vJoy number).
        from gremlin import device_aliases

        try:
            shown = device_aliases.shown_name(uid)
        except Exception:
            shown = ""
        if shown:
            return shown
    return _device_name(guid)


def _mapped_rows(guid: str, input_type: InputType) -> list[dict]:
    rows: list[dict] = []
    seen: set[int] = set()
    for item in _items_for_guid(guid):
        if getattr(item, "input_type", None) != input_type:
            continue
        try:
            identifier = int(item.input_id)
        except Exception:
            continue
        refs = item_refs(item)
        dests = _labels_of(refs)
        vjoy_maps = [m for m in _maps_of(refs) if m[1] is not None]
        if not dests and not vjoy_maps:
            continue
        if identifier in seen:
            continue
        seen.add(identifier)
        if input_type == InputType.JoystickAxis:
            src = short_name(identifier)
        elif input_type == InputType.JoystickHat:
            src = f"H{identifier}"
        else:
            src = str(identifier)
        vjoy_id = int(vjoy_maps[0][0]) if vjoy_maps else 0
        vinput = int(vjoy_maps[0][2]) if vjoy_maps else 0
        rows.append(
            {
                "identifier": identifier,
                "label": src,
                "vjoyId": vjoy_id,
                "vjoyInput": vinput,
                "vjoyLabel": " + ".join(dests) if dests else "",
                "vjoyGuid": _vjoy_guid(vjoy_id) if vjoy_id else "",
            }
        )
    rows.sort(key=lambda row: (row["identifier"], row["vjoyId"], row["vjoyInput"]))
    return rows


# --- the "bindings changed" notice (D-01-OWNER-NOTICES) -----------------------


def _listen_bindings(timer: NoticeTimer) -> None:
    """What can change which inputs drive which outputs."""
    for sig in (
        signal.profileChanged,
        signal.actionsChanged,
        signal.inputItemChanged,
        signal.logicalDeviceModified,
        signal.logicalDeviceReloaded,
        signal.oscDeviceModified,
        signal.oscDeviceReloaded,
        signal.modesChanged,
        signal.modeDeleted,
    ):
        sig.connect(timer.ask)


_bindings = BurstNotice(signal.bindingsChanged.emit, _listen_bindings)


def watch_bindings() -> NoticeTimer | None:
    """Starts the notice (once, on the main thread); every reader of what
    drives what calls it, so it is listening before anything is shown."""
    return _bindings.watch()


def notify_bindings() -> None:
    """Which inputs drive which outputs may have changed:
    signal.bindingsChanged goes out once for a burst, on the main thread.
    Any thread may call it."""
    _bindings.notify()
