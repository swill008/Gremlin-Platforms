# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""The one place that reads and builds an input identifier object for the
Rust editors (Map to Logical Device's `logicalInputIdentifier`). Code that
needs an identifier's parts or a new identifier goes through here, so a change
of the object behind it is a change of this file only.

UI code: no data of its own."""

from __future__ import annotations

import uuid

from PySide6 import QtCore

from gremlin.types import InputType
from gremlin.ui.device import InputIdentifier


def fields(obj: InputIdentifier) -> tuple[uuid.UUID | None, InputType | None, object]:
    """(device guid, input type, input id) of the identifier. Reading a part
    off an object that is not an identifier raises as the attribute read does."""
    return (obj.device_guid, obj.input_type, obj.input_id)


def make(
    guid: uuid.UUID | None,
    input_type: InputType | None,
    input_id: int | None,
    parent: QtCore.QObject | None = None,
) -> InputIdentifier:
    """A new identifier object (owned by `parent` when given)."""
    return InputIdentifier(guid, input_type, input_id, parent=parent)


def set_fields(
    obj: InputIdentifier,
    guid: uuid.UUID | None,
    input_type: InputType | None,
    input_id: int | None,
) -> None:
    """Sets the three parts of the identifier."""
    obj.device_guid = guid
    obj.input_type = input_type
    obj.input_id = input_id
