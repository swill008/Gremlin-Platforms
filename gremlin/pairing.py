# -*- coding: utf-8; -*-
# SPDX-License-Identifier: GPL-3.0-only
# TEMP (TMP-51): removed at J3 (the switch)

"""What drives what: an input's bindings read as refs, Map to vJoy / Xbox
destinations and labels, device labels, and the one "bindings changed"
notice (D-01-OWNER-NOTICES). Core, no UI; ui/input_pairing.py shows it.

The rules and the notice are Rust (core::pairing, through gremlin_ui.pairing_*
and RustPairing; stage J1-D1). This module keeps the public names, reads the
open profile's inputs and their refs (gremlin.usages, until the profile moves)
and the seams the program and the tests replace (shared_state, usages, output,
device_initialization, device_aliases, device_class)."""

from __future__ import annotations

import json
import logging
import uuid
from typing import Any

from PySide6 import QtCore

from gremlin import device_initialization, shared_state, usages
from gremlin.modules import output
from gremlin.types import InputType


def _rust() -> Any:  # noqa: ANN401
    """The Rust UI module (gremlin_ui), loaded once: it holds the rules."""
    from gremlin import rust_ui

    return rust_ui.load()


def _guid(value: object) -> uuid.UUID | None:
    try:
        return uuid.UUID(str(value or "").strip().strip("{}"))
    except Exception:
        return None


def item_refs(item: object) -> list:
    """Every use in one input's bindings (gremlin.usages, the one walk)."""
    return list(usages.item_usages(None, item))


_MAP_TAGS = ("map-to-vjoy", "map-to-xbox")


def _ref_row(ref: Any) -> list:  # noqa: ANN401
    """One ref as the owner reads it: [role, own, tag, target, labelled]. Only
    the sends of Map actions have their target read."""
    usage = ref.usage
    role, own, tag = usage.role, bool(usage.own), usage.action_tag
    if role != "sends-output" or not own or tag not in _MAP_TAGS:
        return [role, own, tag, [], False]
    target = tuple(ref.target)
    if target[0] == "vjoy":
        kind = getattr(target[2], "value", target[2])
        return [role, own, tag, [target[0], target[1], kind, target[3]], False]
    last = target[2]
    value = str(getattr(last, "value", last) or "")
    labelled = bool(str(getattr(last, "label", "") or ""))
    return [role, own, tag, [target[0], target[1], value], labelled]


def _rows_text(refs: list) -> str:
    return json.dumps([_ref_row(ref) for ref in refs], default=str)


def map_refs(refs: list) -> list:
    """The sends of Map to vJoy and Map to Xbox actions themselves (not a
    macro's vJoy steps), in binding order."""
    return [refs[i] for i in _rust().pairing_map_refs(_rows_text(refs))]


def _maps_of(refs: list) -> list[tuple[int, object, int]]:
    """(vJoy id, input type, control) per Map to vJoy; (pad, None, 0) per
    Map to Xbox, so ViewerDeviceModel includes the device."""
    maps = json.loads(_rust().pairing_maps_of(_rows_text(refs)))
    return [(m[0], None if m[1] is None else InputType(m[1]), m[2]) for m in maps]


def _labels_of(refs: list) -> list[str]:
    """Short destination labels of the Map to vJoy / Map to Xbox actions."""
    return _rust().pairing_labels_of(_Rules(), _rows_text(refs))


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


class _Rules:
    """What the owner reads outside itself, for one call. Each looks this
    module's current name up on every call, so a test's replacement takes
    effect at once."""

    def __init__(self) -> None:
        self._items: list = []

    def items(self, guid: str) -> str:
        self._items = list(_items_for_guid(guid))
        rows = []
        for item in self._items:
            kind = getattr(getattr(item, "input_type", None), "value", None)
            try:
                number: int | None = int(item.input_id)
            except Exception:  # noqa: BLE001 - an input without a number is skipped
                number = None
            rows.append([kind, number])
        return json.dumps(rows)

    def item_refs(self, index: int) -> str:
        return _rows_text(item_refs(self._items[index]))

    def vjoy_guid(self, vjoy_id: int) -> str:
        return _vjoy_guid(vjoy_id)

    def init_device_name(self, uid: str) -> str:
        return device_initialization.device_name(uuid.UUID(uid)) or ""

    def internal_name(self, uid: str) -> str | None:
        from gremlin.modules.device_class import INTERNAL_INPUTS

        found = INTERNAL_INPUTS.get(uuid.UUID(uid))
        return None if found is None else found[0]

    def shown_name(self, uid: str) -> str:
        from gremlin import device_aliases

        return device_aliases.shown_name(uuid.UUID(uid))

    def vjoy_module_name(self, vjoy_id: int) -> str:
        return output.vjoy_module_name(vjoy_id)

    def vjoy_claim(self, vjoy_id: int) -> str:
        return json.dumps(output.vjoy_claim(vjoy_id), default=str)

    def gremlin_error(self, text: str) -> None:
        # What a GremlinError logs when it is made (gremlin.error).
        logging.getLogger("system").error(text)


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


def _device_name(guid: str) -> str:
    return _rust().pairing_device_name(_Rules(), str(guid))


def device_name(guid: str) -> str:
    """A device's name by its id (the id when unknown)."""
    return _device_name(guid)


def device_label(guid: str) -> str:
    """Name to show for a device. DILL only knows hardware, so the built-in
    devices are named here; _device_name stays for module file lookups."""
    return _rust().pairing_device_label(_Rules(), str(guid))


def _mapped_rows(guid: str, input_type: InputType) -> list[dict]:
    return json.loads(
        _rust().pairing_mapped_rows(_Rules(), str(guid), input_type.value)
    )


# --- the "bindings changed" notice (D-01-OWNER-NOTICES) -----------------------

_owner: Any = None


def _app_instance() -> QtCore.QCoreApplication | None:
    """The Qt application, or None (the notice is then sent at once). A test
    replaces this to run without one."""
    return QtCore.QCoreApplication.instance()


class _Notice:
    """What the notice's owner calls back."""

    def has_app(self) -> bool:
        return _app_instance() is not None


def _notice() -> Any:  # noqa: ANN401
    """The Rust owner of the notice, made once. It joins the notice hub to
    Python's signals first (once)."""
    global _owner
    if _owner is None:
        from gremlin import signal as signal_module

        signal_module.attach_hub()
        _owner = _rust().RustPairing(_Notice())
    return _owner


def watch_bindings() -> bool | None:
    """Starts the notice (once, on the main thread); every reader of what
    drives what calls it, so it is listening before anything is shown. True
    when it is running, None without a Qt application or on another thread
    before it started."""
    return True if _notice().watch() else None


def notify_bindings() -> None:
    """Which inputs drive which outputs may have changed:
    signal.bindingsChanged goes out once for a burst, on the main thread.
    Any thread may call it."""
    _notice().notify()
