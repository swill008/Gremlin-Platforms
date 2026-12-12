# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""Python's side of `InputIdentifier`, the identifier of one input item: the
one place Python code makes, reads, sets and compares an identifier's three
parts (device id, input type, input number). Code outside this module does
not read `device_guid`, `input_type` or `input_id` off an identifier object
itself, so the object's class can change without touching those readers."""

from __future__ import annotations

import uuid
from typing import Any

from PySide6 import QtCore

from gremlin.types import InputType
from gremlin.ui.device import InputIdentifier

Fields = tuple[uuid.UUID | None, Any, Any]


def make(
    device_guid: uuid.UUID | str | None = None,
    input_type: InputType | None = None,
    input_id: Any = None,  # noqa: ANN401
    parent: QtCore.QObject | None = None,
) -> QtCore.QObject:
    """A new InputIdentifier (owned by the parent when there is one)."""
    guid = uuid.UUID(device_guid) if isinstance(device_guid, str) else device_guid
    return InputIdentifier(guid, input_type, input_id, parent)


def fields(obj: Any) -> Fields:  # noqa: ANN401
    """The three parts of an identifier; any other object that has
    device_guid, input_type and input_id (an AxisRef) gives its own."""
    return (
        getattr(obj, "device_guid", None),
        getattr(obj, "input_type", None),
        getattr(obj, "input_id", None),
    )


def set_fields(
    obj: Any,  # noqa: ANN401
    device_guid: uuid.UUID | str | None,
    input_type: InputType | None,
    input_id: Any,  # noqa: ANN401
) -> None:
    """Sets the three parts and sends `changed` once."""
    guid = uuid.UUID(device_guid) if isinstance(device_guid, str) else device_guid
    obj.device_guid, obj.input_type, obj.input_id = guid, input_type, input_id
    obj.changed.emit()


def same(a: Any, b: Any) -> bool:  # noqa: ANN401
    """The three parts are equal."""
    return fields(a) == fields(b)
