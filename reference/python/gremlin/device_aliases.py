# -*- coding: utf-8; -*-
# SPDX-License-Identifier: GPL-3.0-only
# TEMP (TMP-51): removed at J3 (the switch)

"""The names the user gives devices (the Home card name, 10 S7): kept in the
settings, read by every screen. Not UI: gremlin/modules (the Device Library)
reads and renames through it. A rename renames the device's folder first
and is refused, unsaved, when that fails (03 S131). It owns the "device
names changed" notice (signal.deviceNamesChanged, D-01-OWNER-NOTICES): a
rename, a forget, a History put-back of the names and a device scan send it,
once per burst, on the main thread.

The names, their rules and the notice are Rust (core::device_aliases, through
gremlin_ui.RustDeviceAliases; stage J1-D1). This module keeps the public names
and the seams the program and the tests replace (Configuration,
device_initialization, store, device_class, event_handler, _app_instance)."""

from __future__ import annotations

import json
import logging
import uuid
from collections.abc import Callable
from typing import Any

from PySide6 import QtCore

from gremlin.config import Configuration
from gremlin.types import PropertyType

SECTION = "devices"
GROUP = "display"
NAME = "aliases"

# Options > Input names: the inputs' shown names follow it, so a change
# sends the same notice a rename does (02 S10, D-05-UPSTREAM-B2).
_INPUT_NAMES_KEY = ("ui", "general", "display-mode")

_owner: Any = None


def _rust() -> Any:  # noqa: ANN401
    """The Rust UI module (gremlin_ui), loaded once: it holds the names."""
    from gremlin import rust_ui

    return rust_ui.load()


def _app_instance() -> QtCore.QCoreApplication | None:
    """The Qt application, or None (the notice is then sent at once). A test
    replaces this to run without one."""
    return QtCore.QCoreApplication.instance()


def _names() -> Any:  # noqa: ANN401
    """The Rust owner of the names, made once, over this module's hooks. It
    joins the notice hub to Python's signals first (once)."""
    global _owner
    if _owner is None:
        from gremlin import signal as signal_module

        signal_module.attach_hub()
        _owner = _rust().RustDeviceAliases(_Hooks())
    return _owner


def _uid(text: str) -> object:
    """The id as the device list keys it (a UUID; other text as it is)."""
    try:
        return uuid.UUID(text)
    except ValueError:
        return text


class _Hooks:
    """What the owner calls back. Each looks this module's current name up on
    every call, so a test's replacement takes effect at once."""

    def exists(self) -> bool:
        return Configuration().exists(SECTION, GROUP, NAME)

    def register(self) -> None:
        Configuration().register(
            SECTION,
            GROUP,
            NAME,
            PropertyType.List,
            [],
            "Friendly display names for devices and inputs.",
            {},
            False,
        )

    def value(self) -> str:
        return json.dumps(Configuration().value(SECTION, GROUP, NAME), default=str)

    def set(self, rows: str) -> None:
        Configuration().set(SECTION, GROUP, NAME, json.loads(rows))

    def input_names(self) -> str:
        try:
            return json.dumps(Configuration().value(*_INPUT_NAMES_KEY), default=str)
        except Exception:  # noqa: BLE001 - not registered (some tests)
            return "null"

    def shown_name(self, uid: str) -> str:
        from gremlin import device_initialization

        return device_initialization.shown_name(_uid(uid))

    def device_name(self, uid: str) -> str:
        from gremlin import device_initialization

        return device_initialization.device_name(_uid(uid)) or ""

    def is_virtual(self, uid: str) -> bool | None:
        from gremlin import device_initialization

        try:
            return bool(device_initialization.device_for_uuid(
                    _uid(uid)  # type: ignore[arg-type]
                ).is_virtual)
        except KeyError:
            return None

    def is_fixed_id(self, uid: str) -> bool:
        from gremlin.modules import device_class

        return bool(device_class.is_fixed_id(_uid(uid)))

    def joystick_uids(self) -> list[str]:
        from gremlin import device_initialization

        return [
            str(getattr(dev.device_guid, "uuid", dev.device_guid))
            for dev in device_initialization.joystick_devices()
        ]

    def rename_device_dir(self, name: str, uid: str, shown: str) -> tuple:
        from gremlin.modules import store

        try:
            ok, reason = store.rename_device_dir(name, uid, shown)
        except Exception as exc:  # noqa: BLE001 - a failed rename is refused
            return True, False, str(exc)
        return False, bool(ok), reason or ""

    def sync_dir_name(self, name: str, uid: str) -> tuple:
        from gremlin.modules import store

        try:
            store.sync_dir_name(name, uid)
        except Exception as exc:  # noqa: BLE001 - logged; the names still change
            return True, False, str(exc)
        return False, True, ""

    def connect_device_change(self) -> str:
        try:
            from gremlin import event_handler

            event_handler.EventListener().device_change_event.connect(_scanned)
        except Exception as exc:  # noqa: BLE001 - no device listener (some tests)
            return str(exc) or "no device listener"
        return ""

    def log(self, level: str, text: str) -> None:
        # The traceback an `exception()` line carried is not kept (user,
        # 2026-12-12: a Rust owner logs the message, not a Python stack).
        system = logging.getLogger("system")
        if level == "warning":
            system.warning(text)
        elif level == "debug":
            system.debug(text)
        else:
            system.error(text)

    def has_app(self) -> bool:
        return _app_instance() is not None


def _same_key(key: object) -> str:
    """Device ids match without braces or case ({ABC-1} == abc-1); other
    keys ("keyboard", "xbox") as they are, trimmed."""
    return _rust().device_aliases_same_key(str(key or ""))


def _stored_key(names: dict[str, str], key: object) -> str | None:
    return _rust().device_aliases_stored_key(list(names), str(key or ""))


def _ensure() -> Configuration:
    _names().ensure()
    return Configuration()


def _load() -> dict[str, str]:
    return dict(_names().load())


def _save(names: dict[str, str]) -> None:
    _names().save(list(names.items()))


def display_name(key: str, default: str) -> str:
    """The alias the user gave (Home device list, Device Mapping Editor), else default.
    A reader of the names: the notice is started, so it hears a History
    put-back and a device scan."""
    return _names().display_name(str(key), str(default))


def shown_name(device_guid: object) -> str:
    """The name every screen shows for a device: the user's alias, else the
    device's own name (device_initialization.shown_name: twin name, vJoy
    number)."""
    from gremlin import device_initialization

    uid = getattr(device_guid, "uuid", device_guid)
    return display_name(str(uid), device_initialization.shown_name(uid))


def _stored_raw() -> list:
    return json.loads(_names().stored_raw()) or []


def _settings_changed() -> None:
    _names().settings_changed()


def _scanned() -> None:
    """After a device scan: announced only when a device plugged in before
    and after shows another name (a twin's number); a device plugged in or
    out is the device list's own news (device_change_event)."""
    _names().scanned()


def watch_names() -> bool | None:
    """Starts the notice (once, on the main thread); every reader of the
    shown names calls it. True when it is running, None without a Qt
    application or on another thread before it started."""
    return True if _names().watch() else None


def notify_names() -> None:
    """A device's shown name may have changed: signal.deviceNamesChanged
    goes out once for a burst, on the main thread. Any thread may call it."""
    _names().notify()


def set_alias(key: str, value: str) -> str:
    """Gives a device its shown name (an empty value takes the alias away).
    Its folder is renamed first (03 S131); when that is refused nothing
    changes and the reason is returned. "" when done."""
    return _names().set_alias(str(key), str(value or ""))


def forget(gone: Callable[[str], bool]) -> bool:
    """Drops the alias of every device gone(id) says is forgotten (no module
    file, not plugged in: D-02-GL243-FORGET); keys that aren't device
    ids ("keyboard", "xbox") stay. True when one was dropped."""
    return _names().forget(gone)


# What a test keeps and puts back (test/unit/conftest.py): the cached names, the
# names as last announced and the last scan.
def _snapshot() -> str:
    return _names().snapshot()


def _restore(snapshot: str) -> None:
    _names().restore(snapshot)


def _drop_cache() -> None:
    """The names are read from the settings again next time."""
    _names().drop_cache()


def _announce_stored() -> None:
    """The stored names count as announced (a test puts the setting back and
    does not want that read as a History put-back)."""
    held = json.loads(_snapshot())
    held["announced_raw"] = _stored_raw()
    _restore(json.dumps(held))
