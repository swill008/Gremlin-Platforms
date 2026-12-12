# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

from __future__ import annotations

from gremlin.config import Configuration
from gremlin.profile import InputItem
from gremlin.types import (
    PropertyType,
)

QML_IMPORT_NAME = "Gremlin.Device"
QML_IMPORT_MAJOR_VERSION = 1


def _description_from_item(item: InputItem | None) -> str:
    """The input's own name (Rename on the input lists, 05 S77): the
    "description" role of every input list model (GL-258)."""
    if item is None:
        return ""
    return str(getattr(item, "action_name", "") or "")


Configuration().register(
    "ui",
    "general",
    "display-mode",
    PropertyType.Selection,
    "Numerical and Label",
    "Defines how input name is displayed.",
    {"valid_options": ["Numerical", "Numerical and Label", "Label"]},
    True,
)
