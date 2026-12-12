# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""Python's side of `InputIdentifier`, the identifier of one input item.

The object is a Rust QObject (native/crates/ui/src/input_identifier_model.rs,
QML module Gremlin.Backend); a wrapper made by shiboken has no Python
attributes, so Python code makes, reads and compares identifiers through the
functions here. Its three parts are the device id (uuid.UUID or None), the
input type (InputType or None) and the input number (an int, a key's
(scan code, extended) pair, or None). The Qt properties `label`, `isValid`
and `linearIndex` are the rules of the old Python class
(native/crates/ui/src/main_window/device.rs); this module installs the
facts they read (names, labels, hardware counts) the first time it is used.
"""

from __future__ import annotations

import uuid
from typing import Any, cast

import shiboken6
from PySide6 import QtCore

from gremlin import rust_ui
from gremlin.error import GremlinError
from gremlin.signal import signal
from gremlin.types import InputType

Fields = tuple[uuid.UUID | None, Any, Any]

_names_hooked = False


class _Backend:
    """What the Rust object asks of Python: one method per fact."""

    def osc_label(self, input_type: str, input_id: int) -> str:
        from gremlin import osc_persist

        return osc_persist.osc_label(InputType.to_enum(input_type), input_id)

    def shown_name(self, guid: str) -> str:
        # The one shown name (alias, twin name, vJoy number; GL-124).
        from gremlin.device_aliases import shown_name

        return shown_name(uuid.UUID(guid))

    def input_label(self, input_type: str, input_id: Any, guid: str) -> str:  # noqa: ANN401
        # The one input naming (02 S10, D-05-UPSTREAM-B2).
        from gremlin import references

        return references.input_label(
            InputType.to_enum(input_type), input_id, uuid.UUID(guid)
        )

    def device_info(self, guid: str) -> tuple[int, int, int, list[int]]:
        from gremlin.modules import hardware

        info = hardware.device_info(uuid.UUID(guid))
        return (
            info.axis_count,
            info.button_count,
            info.hat_count,
            [axis.axis_index for axis in info.axis_map],
        )


def _module() -> Any:  # noqa: ANN401
    """The Rust UI module, with the backend installed and the names notice
    connected (once)."""
    global _names_hooked
    module = rust_ui.load()
    if not _names_hooked:
        _names_hooked = True
        module.set_identifier_backend(_Backend())
        # The label carries the device's shown name (D-01-OWNER-NOTICES) and
        # Options > Input names (D-05-UPSTREAM-B2): both send this notice.
        signal.deviceNamesChanged.connect(module.identifiers_names_changed)
    return module


def _encode(
    device_guid: uuid.UUID | str | None, input_type: InputType | None, input_id: Any  # noqa: ANN401
) -> list[str]:
    if input_id is None:
        kind, number, ext = "none", "", "0"
    elif isinstance(input_id, tuple):
        kind, number, ext = "key", str(int(input_id[0])), "1" if input_id[1] else "0"
    else:
        kind, number, ext = "num", str(int(input_id)), "0"
    return [
        "" if device_guid is None else str(device_guid),
        "" if input_type is None else InputType.to_string(input_type),
        kind,
        number,
        ext,
    ]


def make(
    device_guid: uuid.UUID | str | None = None,
    input_type: InputType | None = None,
    input_id: Any = None,  # noqa: ANN401
    parent: QtCore.QObject | None = None,
) -> QtCore.QObject:
    """A new InputIdentifier. With a parent the parent owns it; without one,
    the Python reference does (it is freed with it)."""
    module = _module()
    # Without a parent, a holder QObject (owned by Python, kept by the wrapper)
    # is the parent: both go when the last Python reference does.
    holder = QtCore.QObject() if parent is None else None
    owner = cast(QtCore.QObject, parent if parent is not None else holder)
    parent_address = int(shiboken6.getCppPointer(owner)[0])
    obj = cast(
        QtCore.QObject,
        shiboken6.wrapInstance(module.new_identifier(parent_address), QtCore.QObject),
    )
    if holder is not None:
        obj._holder = holder  # type: ignore[attr-defined]
    if device_guid is not None or input_type is not None or input_id is not None:
        obj.setProperty("fields", _encode(device_guid, input_type, input_id))
    return obj


def is_identifier(obj: object) -> bool:
    """obj is one of the Rust identifiers."""
    return isinstance(obj, QtCore.QObject) and obj.metaObject().className() == (
        "InputIdentifier"
    )


def fields(obj: Any) -> Fields:  # noqa: ANN401
    """The three parts of an identifier; any other object that has
    device_guid, input_type and input_id (an AxisRef) gives its own."""
    if not is_identifier(obj):
        return (
            getattr(obj, "device_guid", None),
            getattr(obj, "input_type", None),
            getattr(obj, "input_id", None),
        )
    guid, kind, id_kind, number, ext = obj.property("fields")
    return (
        uuid.UUID(guid) if guid else None,
        InputType.to_enum(kind) if kind else None,
        None
        if id_kind == "none"
        else (int(number), ext == "1")
        if id_kind == "key"
        else int(number),
    )


def device_guid(obj: Any) -> uuid.UUID | None:  # noqa: ANN401
    return fields(obj)[0]


def input_type(obj: Any) -> InputType | None:  # noqa: ANN401
    return fields(obj)[1]


def input_id(obj: Any) -> Any:  # noqa: ANN401
    return fields(obj)[2]


def set_fields(
    obj: QtCore.QObject,
    device_guid: uuid.UUID | str | None,
    input_type: InputType | None,
    input_id: Any,  # noqa: ANN401
) -> None:
    """Sets the three parts and sends `changed` once."""
    obj.setProperty("fields", _encode(device_guid, input_type, input_id))


def same(a: Any, b: Any) -> bool:  # noqa: ANN401
    """The three parts are equal (the old `InputIdentifier.__eq__`)."""
    return fields(a) == fields(b)


def is_valid(obj: QtCore.QObject) -> bool:
    return bool(obj.property("isValid"))


def label(obj: QtCore.QObject) -> str:
    return str(obj.property("label"))


def linear_index(obj: QtCore.QObject) -> int:
    """The input's place in its device's axes, buttons and hats; raises as the
    old property did (GremlinError, ValueError, TypeError...)."""
    index = int(obj.property("linearIndex"))
    if index >= 0:
        return index
    error = str(obj.property("linearIndexError"))
    name, _, message = error.partition("\n")
    if name == "GremlinError":
        # The text is a KeyError's: the message in quotes.
        raise GremlinError(message[1:-1] if message[:1] == "'" else message)
    import builtins

    raise getattr(builtins, name, RuntimeError)(message)


class _Relay(QtCore.QObject):
    changed = QtCore.Signal()


def changed_signal(obj: QtCore.QObject) -> QtCore.SignalInstance:
    """The identifier's `changed` as a Python signal (a wrapper made by shiboken
    has none): for Python code that connects to it, and for tests."""
    relay = getattr(obj, "_relay", None)
    if relay is None:
        relay = _Relay()
        QtCore.QObject.connect(obj, QtCore.SIGNAL("changed()"), relay.changed.emit)
        obj._relay = relay  # type: ignore[attr-defined]
    return relay.changed
