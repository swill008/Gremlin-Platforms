# -*- coding: utf-8; -*-
# SPDX-License-Identifier: GPL-3.0-only

"""The Configuration page's model (the Rust HardwareLayoutModel, 05 S121) on a
stick with no module file and no connected device: the claimed rows are given
here, so tests of the pane, Undo and Delete reach the page's real model.

Spec: none (test helper).
"""

from __future__ import annotations

import uuid
from collections.abc import Callable
from typing import Any

import rust_hardware_layout  # pyright: ignore[reportMissingImports]  (test/)

from gremlin.modules import store
from gremlin.types import InputType
from gremlin.ui import rust_install
from gremlin.ui.control_layout import parent_key

HARDWARE_PROPERTIES = rust_hardware_layout.BASE_PROPERTIES | {
    "guid",
    "deviceName",
    "actionType",
    "typeFilterNames",
    "typeFilterKeys",
    "destChoices",
    "paneKey",
}
HARDWARE_SIGNALS = rust_hardware_layout.BASE_SIGNALS | {
    "deviceChanged",
    "filtersChanged",
    "paneChanged",
}


def key(kind: InputType, hid: int) -> str:
    """The parent row key ("parent:button:1")."""
    return parent_key(kind, hid)


class HardwarePage(rust_hardware_layout.RustLayout):
    """The Rust HardwareLayoutModel made by QML, shown as the Python model.
    `backend` is the page's Python backend (`rust_install._HardwareBackend`
    or the `backend_type` given); `profile` reads the open profile."""

    TYPE = "HardwareLayoutModel"
    PROPERTIES = HARDWARE_PROPERTIES
    SIGNALS = HARDWARE_SIGNALS

    @staticmethod
    def _backend_of(model: Any) -> Any:  # noqa: ANN401
        import shiboken6

        return rust_install.hardware_backends.get(
            int(shiboken6.getCppPointer(model)[0])
        )

    @classmethod
    def find(cls, page: Any) -> Any:  # noqa: ANN401
        """The model a QML page made (`page.findChild` by class name), or None."""
        found = find_models(page)
        return cls.wrap(found[0]) if found else None

    def __init__(
        self,
        profile: Callable[[], Any] | None = None,
        backend_type: type[rust_install._HardwareBackend] | None = None,
    ) -> None:
        made: list[Any] = []

        def factory() -> object:
            backend = (backend_type or rust_install._HardwareBackend)(profile)
            made.append(backend)
            return backend

        rust_install.install_hardware_layout(backend=factory)
        super().__init__()
        self.backend = made[-1]


class FixedInputs(rust_install._HardwareBackend):
    """A backend whose device claims exactly `inputs` (no module file, no
    device): "button", 1 ... in the order given; the device index is the
    input's place on the device (axes, buttons, hats)."""

    inputs: tuple[tuple[str, int], ...] = ()

    def device_info(self, guid: str) -> tuple[list[int], int, int, int] | None:
        axes = [hid for kind, hid in self.inputs if kind == "axis"]
        buttons = [hid for kind, hid in self.inputs if kind == "button"]
        hats = [hid for kind, hid in self.inputs if kind == "hat"]
        return (axes, len(axes), max(buttons, default=0), max(hats, default=0))

    def device_uuid(self, guid: str) -> str | None:
        return None

    def claim(
        self, guid: str, device_name: str
    ) -> tuple[list[tuple[str, list[int]]], list[tuple[str, int, str]]]:
        return (
            [
                (kind, [hid for k, hid in self.inputs if k == kind])
                for kind in ("axis", "button", "hat")
            ],
            [],
        )

    def mapping_name(self, guid: str, kind: str, hid: int) -> str | None:
        return None


def page_on(
    guid: uuid.UUID,
    inputs: list[tuple[str, int]] | tuple[tuple[str, int], ...] = (("button", 1),),
    device_name: str = "",
    profile: Callable[[], Any] | None = None,
    backend_base: type[FixedInputs] = FixedInputs,
) -> Any:  # noqa: ANN401 - HardwarePage
    """The page's model showing these claimed inputs ("button", 1), ..."""
    given = tuple((str(k), int(h)) for k, h in inputs)
    backend_type = type("_Fixed", (backend_base,), {"inputs": given})
    model = HardwarePage(profile, backend_type)
    model.setDevice(str(guid), device_name)
    return model


def close(model: Any) -> None:  # noqa: ANN401
    """Closes the pane, drops what the page held unsaved, and deletes the
    model now, so it takes no more notices on a later test's stand-in
    profile."""
    guid = model.guid
    model.endPane()
    if guid:
        store.discard_pending(guid)
    model.delete()


def find_models(parent: Any) -> list[Any]:  # noqa: ANN401
    """The Device Bindings models under a QML item or window (as the page made them)."""
    from PySide6 import QtCore

    return [
        child
        for child in parent.findChildren(QtCore.QObject)
        # (Not metaObject(): a QMetaObject wrapper that goes would delete it.)
        if child.inherits("ControlLayoutModel")
        and child.property("typeFilterKeys") is not None
    ]


def find_model(parent: Any) -> Any:  # noqa: ANN401
    """The first of them, or None."""
    found = find_models(parent)
    return found[0] if found else None
