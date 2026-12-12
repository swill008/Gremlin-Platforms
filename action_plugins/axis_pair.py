# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""What Merge Axis and Dual Axis Deadzone share at run time: the two axes they
read, kept as plain values in the action data (05 RB7), and instance naming
(05 Q14, S120). The editor's half is gremlin/ui/axis_pair_view.py."""

from __future__ import annotations

import dataclasses
import uuid
from collections.abc import Iterable
from typing import Any

from gremlin import references
from gremlin.edits import EditNoted
from gremlin.types import InputType


@dataclasses.dataclass
class AxisRef(EditNoted):
    """An input as action data keeps it: no Qt type in the data."""

    device_guid: uuid.UUID | None = None
    input_type: InputType | None = None
    input_id: int | uuid.UUID | None = None

    @classmethod
    def of(cls, source: Any) -> AxisRef:  # noqa: ANN401
        """A copy of any input identifier (an InputIdentifier from a page)."""
        if source is None:
            return cls()
        # The one reader of an identifier QObject (others give their attributes).
        from gremlin.ui import input_identifier

        return cls(*input_identifier.fields(source))

    @property
    def is_valid(self) -> bool:
        return is_set(self)

    def __eq__(self, other: object) -> bool:
        return (
            self.device_guid == getattr(other, "device_guid", None)
            and self.input_type == getattr(other, "input_type", None)
            and self.input_id == getattr(other, "input_id", None)
        )


def is_set(ref: Any) -> bool:  # noqa: ANN401
    """The axis is chosen (device, type and id all set)."""
    return (
        getattr(ref, "device_guid", None) is not None
        and getattr(ref, "input_type", None) is not None
        and getattr(ref, "input_id", None) is not None
    )


def axis_references(
    name: str, axes: Iterable[AxisRef]
) -> tuple[references.Reference, ...]:
    """The axes an action reads, as "<name>: <device> <axis>"; an axis not
    chosen yet points at nothing."""
    found = []
    for ref in axes:
        if not is_set(ref):
            continue
        axis = InputType.JoystickAxis
        words = (
            f"{name}: {references.device_name(ref.device_guid)} "
            f"{references.input_label(axis, ref.input_id)}"
        )
        target = references.input_ref(ref.device_guid, axis, ref.input_id)
        found.append(references.Reference("reads-input", target, words))
    return tuple(found)


def next_label(library: Any, data_cls: type) -> str:  # noqa: ANN401
    """The first free "<action name> N" in the library ("Merge Axis 1")."""
    taken = {getattr(a, "label", "") for a in library.actions_by_type(data_cls)}
    number = 1
    while f"{data_cls.name} {number}" in taken:
        number += 1
    return f"{data_cls.name} {number}"


def start_new(action: Any, profile: Any, item: Any) -> None:  # noqa: ANN401
    """Added with Add Action: starts on its own instance, named as "+" names
    one (05 S120). A shared one handed back (Merge Axis Reuse) keeps its
    name; never on load."""
    if getattr(action, "label", ""):
        return
    library = getattr(item, "library", None) or getattr(profile, "library", None)
    if library is not None:
        action.label = next_label(library, type(action))
