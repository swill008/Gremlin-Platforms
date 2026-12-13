# -*- coding: utf-8; -*-
# SPDX-License-Identifier: GPL-3.0-only

"""The three parts of an InputIdentifier (the Rust QObject, QML module
Gremlin.Backend), read for core code: gremlin.ui.input_identifier is the
Python face for the UI, and core code (an action's AxisRef) must not import
gremlin.ui, so the reader lives here."""

from __future__ import annotations

import uuid
from typing import Any

from PySide6 import QtCore

from gremlin.types import InputType

Fields = tuple[uuid.UUID | None, Any, Any]


def is_identifier(obj: object) -> bool:
    """obj is one of the Rust identifiers."""
    # The Rust class has the `fields` property; a Python class of the same name (a
    # frozen test reference) does not.
    return (
        isinstance(obj, QtCore.QObject)
        and obj.metaObject().className() == "InputIdentifier"
        and obj.metaObject().indexOfProperty("fields") >= 0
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
