# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only
# TEMP (TMP-254): the Python face of the Rust UIState: removed at J3.

"""Python's handle on `UIState`, the main window's current device, input, mode,
tab and room (QML: `backend.uiState`).

The state is a Rust QObject (native/crates/ui/src/ui_state_model.rs, rules in
native/crates/ui/src/main_window/ui_state.rs); a wrapper made by shiboken has no
Python slots or attributes, so this class keeps the object (`.object`, what QML
gets) and calls through to it with the names the Python class had. The
program's two signals that move the selection (the device change event and a
profile change) reach every UIState through `gremlin_ui.ui_state_deliver`.
"""

from __future__ import annotations

import uuid
from typing import Any, cast

import shiboken6
from PySide6 import QtCore

from gremlin import event_handler, rust_ui
from gremlin.signal import signal
from gremlin.ui import device_models, rust_objects

_ui_states_hooked = False

# The slot numbers of gremlin_ui.ui_state_call.
_DEVICE, _INPUT, _CLEAR_KEYBOARD, _MODE, _TAB, _ROOM = range(6)


def _hook() -> Any:  # noqa: ANN401
    """The Rust module, with the signals connected to it (once)."""
    global _ui_states_hooked
    device_models.install()  # the physical device list the selection follows
    module = rust_ui.load()
    if not _ui_states_hooked and hasattr(
        event_handler.EventListener(), "device_change_event"
    ):
        _ui_states_hooked = True
        event_handler.EventListener().device_change_event.connect(
            lambda: module.ui_state_deliver(0)
        )
        signal.profileChanged.connect(lambda: module.ui_state_deliver(1))
    return module


class UIState:
    """The Python face of one Rust UIState."""

    def __init__(self, parent: QtCore.QObject | None = None) -> None:
        module = _hook()
        self.object = rust_objects.wrap(module.new_ui_state, parent)
        address = int(shiboken6.getCppPointer(self.object)[0])
        self._module = module
        self._address = address

    def _call(self, slot: int, text: str = "", index: int = 0, obj: int = 0) -> None:
        self._module.ui_state_call(self._address, slot, text, index, obj)

    def _device_change(self) -> None:
        """The selection follows a device change (what the device change event and a
        profile change do), now."""
        QtCore.QMetaObject.invokeMethod(
            self.object, "deviceChange", QtCore.Qt.ConnectionType.DirectConnection
        )

    def emit_signal(self, name: str) -> None:
        """Sends one of the signals (deviceChanged, inputChanged, modeChanged,
        tabChanged, roomChanged) now."""
        QtCore.QMetaObject.invokeMethod(
            self.object, name, QtCore.Qt.ConnectionType.DirectConnection
        )

    def setCurrentDevice(self, device_name: object) -> None:  # noqa: N802
        self._call(_DEVICE, str(device_name or ""))

    def setCurrentInput(self, input: QtCore.QObject | None, index: int) -> None:  # noqa: A002, N802
        address = 0 if input is None else int(shiboken6.getCppPointer(input)[0])
        self._call(_INPUT, "", int(index), address)

    def clearKeyboardInput(self) -> None:  # noqa: N802
        self._call(_CLEAR_KEYBOARD)

    def setCurrentMode(self, mode_name: str) -> None:  # noqa: N802
        self._call(_MODE, mode_name)

    def setCurrentTab(self, tab: str) -> None:  # noqa: N802
        self._call(_TAB, tab)

    def setCurrentRoom(self, room: str) -> None:  # noqa: N802
        self._call(_ROOM, room)

    @property
    def logicalDeviceGuid(self) -> str:  # noqa: N802
        return str(self.object.property("logicalDeviceGuid"))

    @property
    def oscDeviceGuid(self) -> str:  # noqa: N802
        return str(self.object.property("oscDeviceGuid"))

    @property
    def currentDevice(self) -> str:  # noqa: N802
        return str(self.object.property("currentDevice"))

    @property
    def currentInput(self) -> QtCore.QObject:  # noqa: N802
        return cast(QtCore.QObject, self.object.property("currentInput"))

    @property
    def currentInputIndex(self) -> int:  # noqa: N802
        return int(self.object.property("currentInputIndex"))

    @property
    def currentInputGuid(self) -> uuid.UUID | None:  # noqa: N802
        """The device the current input names, without making an identifier."""
        text = str(self.object.property("currentInputGuid"))
        return uuid.UUID(text) if text else None

    @property
    def currentMode(self) -> str:  # noqa: N802
        return str(self.object.property("currentMode"))

    @property
    def currentTab(self) -> str:  # noqa: N802
        return str(self.object.property("currentTab"))

    @property
    def currentRoom(self) -> str:  # noqa: N802
        return str(self.object.property("currentRoom"))

    def __getattr__(self, name: str) -> Any:  # noqa: ANN401
        # What the QObject has (deleteLater, parent, ...).
        return getattr(self.object, name)

    def __str__(self) -> str:
        return str(self.object.property("stateText"))
