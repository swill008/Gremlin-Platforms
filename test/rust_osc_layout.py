# -*- coding: utf-8; -*-
# SPDX-License-Identifier: GPL-3.0-only

"""Test helper: the OSC page's Rust model (native/crates/ui, Gremlin.Backend:
OscLayoutModel) as the Python model's API (see rust_hardware_layout). The
program's OSC notices the old tests called as private handlers
(`_on_external`, `_on_feedback_changed`, `_on_file_read`, `_on_logical_changed`,
`_on_live(uid)`) go through the program's notice (`layout_notice`), to every
live page model.

Spec: none (test helper).
"""

from __future__ import annotations

from collections.abc import Callable
from typing import Any

import rust_hardware_layout  # pyright: ignore[reportMissingImports]  (test/)
import rust_models  # pyright: ignore[reportMissingImports]  (test/)

OSC_PROPERTIES = rust_hardware_layout.BASE_PROPERTIES | {
    "feedbackMessage",
    "feedbackEditor",
    "stamp",
}
OSC_SIGNALS = rust_hardware_layout.BASE_SIGNALS | {
    "feedbackMessageChanged",
    "feedbackEditorChanged",
    "stampChanged",
    "followInput",
    # The item model's own signals.
    "dataChanged",
    "rowsInserted",
    "rowsRemoved",
    "modelReset",
}

_OSC_NOTICES = frozenset(
    {
        "_on_external",
        "_on_feedback_changed",
        "_on_logical_changed",
        "_on_file_read",
        "_on_live",
    }
)


class OscPage(rust_hardware_layout.RustLayout):
    """The Rust OscLayoutModel made by QML, shown as the Python model.
    `profile` reads the open profile (the open one when None)."""

    TYPE = "OscLayoutModel"
    PROPERTIES = OSC_PROPERTIES
    SIGNALS = OSC_SIGNALS

    @staticmethod
    def _backend_of(model: Any) -> Any:  # noqa: ANN401
        import shiboken6

        from gremlin.ui import rust_install

        return rust_install.osc_backends.get(int(shiboken6.getCppPointer(model)[0]))

    def __init__(self, profile: Callable[[], Any] | None = None) -> None:
        from gremlin.ui import rust_install

        made: list[Any] = []

        def factory() -> object:
            backend = rust_install._OscLayoutBackend(profile)
            made.append(backend)
            return backend

        rust_install.install_osc_layout(backend=factory)
        super().__init__()
        self.backend = made[-1]

    def delete(self) -> None:
        """Deletes the model now: only one this helper made. A model the app's
        page made (`wrap`) belongs to its page; a dropped wrapper must not
        delete it (that left the page with a null model)."""
        if isinstance(self._made, rust_hardware_layout._Bound):
            return
        super().delete()

    def property(self, name: str) -> Any:  # noqa: ANN401
        """`QObject.property` of the model."""
        return self.model.property(name)

    def _private(self, name: str) -> Any:  # noqa: ANN401
        if name in _OSC_NOTICES:
            return lambda *args: self._osc_notice(name, *args)
        return super()._private(name)

    def _osc_notice(self, name: str, *args: str) -> None:
        from gremlin import rust_ui

        rust_ui.load().layout_notice(name, str(args[0]) if args else "", "")
        rust_models.settle(0)
