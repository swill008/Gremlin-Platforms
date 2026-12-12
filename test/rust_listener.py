# -*- coding: utf-8; -*-
# SPDX-License-Identifier: GPL-3.0-only

"""Test helper: the Rust `InputListenerModel` (Gremlin.Backend) with its Python relay
(`rust_install._ListenerRelay`), read the way the old Python class's tests read it.

`RustListener()` makes a model (as Search's backend does); `RustListener(existing=obj)`
wraps one a page's QML made. Properties and signals are the model's; the event
callbacks and the Esc timer (`_kb_event_cb`, `_joy_event_cb`, `_mouse_event_cb`,
`_abort_listening`, `_abort_timer`) are the relay's: setting one of them sets it on the
relay. `listeningTerminated.connect(slot)` gets the recorded inputs as plain maps."""

from __future__ import annotations

from collections.abc import Callable
from typing import Any

import shiboken6
from PySide6 import QtCore

from gremlin import rust_ui
from gremlin.ui import rust_install

_SIGNALS = {
    "listeningTerminated": "listeningTerminated(QVariant)",
    "enabledChanged": "enabledChanged(bool)",
    "eventTypesChanged": "eventTypesChanged()",
    "multipleInputsChanged": "multipleInputsChanged(bool)",
}


class _Signal:
    def __init__(self, owner: QtCore.QObject, signature: str) -> None:
        self._owner = owner
        self._signature = signature

    def connect(self, slot: Callable[..., Any]) -> None:
        QtCore.QObject.connect(self._owner, QtCore.SIGNAL(self._signature), slot)


class RustListener:
    """One Rust input listener and its relay."""

    def __init__(
        self,
        parent: QtCore.QObject | None = None,
        *,
        existing: QtCore.QObject | None = None,
    ) -> None:
        rust_install.install_defaults()
        if existing is None:
            module = rust_ui.load()
            existing = rust_ui.wrap(module.new_input_listener_model(), parent)
        object.__setattr__(self, "m", existing)
        relay = rust_install.listener_relay_of(existing)
        assert relay is not None, "no relay for the listener"
        object.__setattr__(self, "relay", relay)

    # The model's properties and signals.
    @property
    def enabled(self) -> bool:
        return bool(self.m.property("enabled"))  # type: ignore[attr-defined]

    @enabled.setter
    def enabled(self, value: bool) -> None:
        self.m.setProperty("enabled", value)  # type: ignore[attr-defined]

    def setProperty(self, name: str, value: object) -> bool:  # noqa: N802
        return self.m.setProperty(name, value)  # type: ignore[attr-defined,no-any-return]

    def property(self, name: str) -> object:
        return self.m.property(name)  # type: ignore[attr-defined]

    def __getattr__(self, name: str) -> Any:  # noqa: ANN401
        if name in _SIGNALS:
            return _Signal(self.m, _SIGNALS[name])  # type: ignore[attr-defined]
        if name.startswith("_"):
            return getattr(self.relay, name)  # type: ignore[attr-defined]
        raise AttributeError(name)

    def __setattr__(self, name: str, value: object) -> None:
        if name == "enabled":
            object.__setattr__(self, name, value)  # the property above
        else:
            setattr(self.relay, name, value)  # type: ignore[attr-defined]

    def delete(self) -> None:
        """Deletes the model now (the relay goes with it)."""
        shiboken6.delete(self.m)  # type: ignore[attr-defined]


_KEEP: list[RustListener] = []


def find_in(
    root: QtCore.QObject, name: str = "keyboardAddKeyListener"
) -> list[RustListener]:
    """The listeners a QML page made under `root` with this object name (the Keyboard
    page's Add Key by default). Only they are wrapped: PySide6 deletes a QML-made item
    when its wrapper is collected, so a search over every child would delete the
    page's items; the wrappers found are kept for the process."""
    found = [
        RustListener(existing=child)
        for child in root.findChildren(QtCore.QObject, name)
        if child.inherits("InputListenerModel")
    ]
    _KEEP.extend(found)
    return found
