# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""Whether a game controller is in use, for Screen Saver Mode's hold (12 S7b).

A button press, a hat off centre, or an axis moving by at least Movement
needed within one second on a physical controller counts as use; the hold
lasts Hold for after the last use. Where an axis rests never counts, only
change. Gremlin's own vJoy and Xbox outputs and the devices on the Devices
tab (matched by vendor and product id) never count.

The slot runs on the driver's thread: lock-protected, no Qt, no logging.
"""

from __future__ import annotations

import re
import threading
import uuid
from collections.abc import Callable, Iterable

from gremlin import clock
from gremlin.types import Event, HatDirection, InputType

MOVEMENT_DEFAULT_PCT = 5
MOVEMENT_MIN_PCT = 1
MOVEMENT_MAX_PCT = 50
HOLD_DEFAULT_S = 300
HOLD_MIN_S = 60
HOLD_MAX_S = 3600
WINDOW_S = 1.0

_VID_PID = re.compile(r"VID_([0-9A-F]{4}).*?PID_([0-9A-F]{4})", re.IGNORECASE)


def _clamp(value: int, low: int, high: int) -> int:
    return max(low, min(high, int(value)))


def _describe(device_uuid: uuid.UUID) -> tuple[str, int, int, bool] | None:
    """(name, vendor id, product id, Gremlin's own output) or None when the
    driver can't describe the device."""
    try:
        # The one door to the device driver (D-02-Q11).
        from gremlin.modules import hardware

        info = hardware.device_info(device_uuid)
    except Exception:
        return None
    own = bool(info.is_virtual)
    if not own:
        try:
            from vigem.ids import is_vigem_xbox_summary

            own = bool(is_vigem_xbox_summary(info))
        except Exception:
            pass
    return info.name, int(info.vendor_id), int(info.product_id), own


class ControllerActivity:
    """When a physical game controller was last used, and which one."""

    def __init__(self, now: Callable[[], float] = clock.monotonic) -> None:
        self._now = now
        self._lock = threading.Lock()
        self._movement_pct = MOVEMENT_DEFAULT_PCT
        self._hold_s = HOLD_DEFAULT_S
        self._ignored: set[tuple[int, int]] = set()
        # (device, axis) -> (t0, v0)
        self._anchors: dict[tuple[str, int], tuple[float, float]] = {}
        self._last_use: float | None = None
        self._last_name = ""
        # device uuid -> (name, vid, pid, own) or None; looked up once.
        self._devices: dict[uuid.UUID, tuple[str, int, int, bool] | None] = {}
        self._attached = False

    def configure(self, *, movement_pct: int, hold_s: int) -> None:
        with self._lock:
            self._movement_pct = _clamp(
                movement_pct, MOVEMENT_MIN_PCT, MOVEMENT_MAX_PCT
            )
            self._hold_s = _clamp(hold_s, HOLD_MIN_S, HOLD_MAX_S)

    @property
    def movement_pct(self) -> int:
        return self._movement_pct

    @property
    def hold_s(self) -> int:
        return self._hold_s

    def set_ignored(self, windows_ids: Iterable[str]) -> None:
        """Devices-tab instance ids; their VID_/PID_ pairs never count."""
        pairs = set()
        for wid in windows_ids:
            m = _VID_PID.search(str(wid))
            if m:
                pairs.add((int(m.group(1), 16), int(m.group(2), 16)))
        with self._lock:
            self._ignored = pairs

    def note_axis(self, device: str, axis: int, value: float, name: str) -> None:
        now = self._now()
        key = (device, axis)
        with self._lock:
            anchor = self._anchors.get(key)
            if anchor is None or now - anchor[0] > WINDOW_S:
                self._anchors[key] = (now, value)
                return
            if abs(value - anchor[1]) / 2 * 100 >= self._movement_pct:
                self._anchors[key] = (now, value)
                self._last_use = now
                self._last_name = name

    def note_press(self, device: str, name: str) -> None:
        now = self._now()
        with self._lock:
            self._last_use = now
            self._last_name = name

    def in_use(self) -> tuple[bool, str]:
        now = self._now()
        with self._lock:
            if self._last_use is None or now - self._last_use >= self._hold_s:
                return False, ""
            return True, self._last_name

    def clear(self) -> None:
        with self._lock:
            self._anchors.clear()
            self._last_use = None
            self._last_name = ""

    def attach(self) -> None:
        from PySide6 import QtCore

        from gremlin import event_handler

        with self._lock:
            if self._attached:
                return
            self._attached = True
            self._devices.clear()
        event_handler.EventListener().joystick_event.connect(
            self._on_event, QtCore.Qt.ConnectionType.DirectConnection
        )

    def detach(self) -> None:
        from gremlin import event_handler

        with self._lock:
            if not self._attached:
                return
            self._attached = False
        try:
            event_handler.EventListener().joystick_event.disconnect(self._on_event)
        except (RuntimeError, TypeError):
            pass

    def _device(self, device_uuid: uuid.UUID) -> tuple[str, int, int, bool] | None:
        with self._lock:
            if device_uuid in self._devices:
                return self._devices[device_uuid]
        found = _describe(device_uuid)
        with self._lock:
            self._devices[device_uuid] = found
        return found

    def _on_event(self, event: Event) -> None:
        found = self._device(event.device_guid)
        if found is None:
            return
        name, vid, pid, own = found
        if own or (vid, pid) in self._ignored:
            return
        device = str(event.device_guid)
        if event.event_type == InputType.JoystickAxis:
            axis, value = event.identifier, event.value
            if isinstance(axis, int) and isinstance(value, (int, float)):
                self.note_axis(device, axis, float(value), name)
        elif event.event_type == InputType.JoystickButton:
            if event.is_pressed:
                self.note_press(device, name)
        elif event.event_type == InputType.JoystickHat:
            if event.value not in (None, HatDirection.Center, (0, 0)):
                self.note_press(device, name)


_TRACKER: ControllerActivity | None = None
_TRACKER_LOCK = threading.Lock()


def tracker() -> ControllerActivity:
    """The one instance."""
    global _TRACKER
    with _TRACKER_LOCK:
        if _TRACKER is None:
            _TRACKER = ControllerActivity()
        return _TRACKER
