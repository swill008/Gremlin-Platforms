# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

from __future__ import annotations

import uuid
from collections.abc import Iterable
from enum import Enum
from typing import (
    List,
    override,
)
from xml.etree import ElementTree

from action_plugins import axis_pair
from action_plugins.axis_pair import AxisRef, is_set
from gremlin import (
    references,
    util,
)
from gremlin.base_classes import (
    AbstractActionData,
    AbstractFunctor,
    UserFeedback,
    Value,
)
from gremlin.error import GremlinError
from gremlin.modules import inputs
from gremlin.profile import Library
from gremlin.types import (
    ActionProperty,
    Event,
    InputType,
    PropertyType,
)


class MergeOperation(Enum):
    """Represents the available merge operations."""

    Average = 0
    Minimum = 1
    Maximum = 2
    Sum = 3
    Bidirectional = 4
    ClosestToCenter = 5
    MaximumDeflection = 6

    @classmethod
    def to_string(cls, value: MergeOperation) -> str:
        """The name profiles store (also the drop-down's value)."""
        res = _NAMES.get(value, None)
        if res is None:
            raise GremlinError(f"MergeOperation: invalid value in lookup '{value}'")
        return res[0]

    @classmethod
    def to_enum(cls, value: str) -> MergeOperation:
        for operation, (stored, _) in _NAMES.items():
            if stored == value.lower():
                return operation
        raise GremlinError(f"MergeOperation: invalid value in lookup '{value.lower()}'")

    @classmethod
    def to_display(cls, value: MergeOperation) -> str:
        """The name shown in the editor."""
        res = _NAMES.get(value, None)
        if res is None:
            raise GremlinError(f"MergeOperation: invalid value in lookup '{value}'")
        return res[1]


# Each operation: stored name -> shown name. One table, so the drop-down's
# values are exactly what profiles store and the editor's getter returns.
_NAMES: dict[MergeOperation, tuple[str, str]] = {
    MergeOperation.Average: ("average", "Average"),
    MergeOperation.Minimum: ("minimum", "Minimum"),
    MergeOperation.Maximum: ("maximum", "Maximum"),
    MergeOperation.Sum: ("sum", "Sum"),
    MergeOperation.Bidirectional: ("bidirectional", "Bidirectional"),
    MergeOperation.ClosestToCenter: ("closest-to-center", "Closest to Center"),
    MergeOperation.MaximumDeflection: ("maximum-deflection", "Maximum Deflection"),
}


class MergeAxisFunctor(AbstractFunctor):
    def __init__(self, action: MergeAxisData) -> None:
        super().__init__(action)

    @override
    def __call__(
        self,
        event: Event,
        value: Value,
        properties: list[ActionProperty] = [],
    ) -> None:
        # Through the input modules: an unclaimed axis reads as centred.
        in1, in2 = self.data.axis_in1, self.data.axis_in2
        axis1 = inputs.axis_value(in1.device_guid, in1.input_id)
        axis2 = inputs.axis_value(in2.device_guid, in2.input_id)

        value.current = MergeAxisFunctor.actions[self.data.operation](axis1, axis2)

        for functor in self.functors["children"]:
            functor(event, value, properties)

    @staticmethod
    def _average(value1: float, value2: float) -> float:
        return (value2 + value1) / 2.0

    @staticmethod
    def _minimum(value1: float, value2: float) -> float:
        return min(value1, value2)

    @staticmethod
    def _maximum(value1: float, value2: float) -> float:
        return max(value1, value2)

    @staticmethod
    def _sum(value1: float, value2: float) -> float:
        return util.clamp(value1 + value2, -1.0, 1.0)

    @staticmethod
    def _bidirectional(value1: float, value2: float) -> float:
        """Merges two axes into one:
            - the 1st axis controls the lower half of the value range
            - the 2nd axis controls the upper half

        Allows full deflection either way if only one axis is used.
        Performs differential mixing if both are used.

        Use case example: merging two pedal axes into a single left/right axis.
        """
        return (value2 - value1) / 2.0

    @staticmethod
    def _closest_to_center(value1: float, value2: float) -> float:
        """Use the axis closest to center."""
        return value1 if abs(value1) < abs(value2) else value2

    @staticmethod
    def _maximum_deflection(value1: float, value2: float) -> float:
        """Use the axis furthest from center; a tie goes to the 2nd axis."""
        return value1 if abs(value1) > abs(value2) else value2

    actions = {
        MergeOperation.Average: _average,
        MergeOperation.Minimum: _minimum,
        MergeOperation.Maximum: _maximum,
        MergeOperation.Sum: _sum,
        MergeOperation.Bidirectional: _bidirectional,
        MergeOperation.ClosestToCenter: _closest_to_center,
        MergeOperation.MaximumDeflection: _maximum_deflection,
    }


class MergeAxisData(AbstractActionData):
    version = 1
    name = "Merge Axis"
    tag = "merge-axis"
    icon = "\uf85c"

    functor = MergeAxisFunctor

    properties = (
        ActionProperty.ReuseByDefault,
        ActionProperty.ActivateDisabled,
    )
    input_types = (InputType.JoystickAxis,)

    @override
    def changes_axis_value(self) -> bool:
        # Passes on the merge of two axes.
        return True

    def __init__(self, behavior_type: InputType = InputType.JoystickButton) -> None:
        super().__init__(behavior_type)

        self.label = ""
        self.axis_in1 = AxisRef()
        self.axis_in2 = AxisRef()
        self.operation = MergeOperation.Average

        self.children = []

    @override
    def search_texts(self) -> list[str]:
        # The label the user typed.
        return [t for t in (self.label,) if t]

    @override
    def references(self) -> Iterable[references.Reference]:
        # The two axes it reads; its actions are walked by the finder.
        return axis_pair.axis_references(self.name, (self.axis_in1, self.axis_in2))

    @override
    def _from_xml(self, node: ElementTree.Element, library: Library) -> None:
        self._id = util.read_action_id(node)
        self.label = util.read_property(node, "label", PropertyType.String)
        self.axis_in1.input_type = InputType.JoystickAxis
        self.axis_in1.device_guid = util.read_property(
            node, "axis1-guid", PropertyType.UUID
        )
        self.axis_in1.input_id = util.read_property(
            node, "axis1-axis", [PropertyType.Int, PropertyType.UUID]
        )
        self.axis_in2.input_type = InputType.JoystickAxis
        self.axis_in2.device_guid = util.read_property(
            node, "axis2-guid", PropertyType.UUID
        )
        self.axis_in2.input_id = util.read_property(
            node, "axis2-axis", [PropertyType.Int, PropertyType.UUID]
        )
        self.operation = MergeOperation.to_enum(
            util.read_property(node, "operation", PropertyType.String)
        )
        child_ids = util.read_action_ids(node.find("actions"))
        self.children = [library.get_action(aid) for aid in child_ids]

    @override
    def _to_xml(self) -> ElementTree.Element:
        node = util.create_action_node(MergeAxisData.tag, self._id)
        entries = [
            ["label", self.label, PropertyType.String],
            ["axis1-guid", self.axis_in1.device_guid, PropertyType.UUID],
            [
                "axis1-axis",
                self.axis_in1.input_id,
                [PropertyType.Int, PropertyType.UUID],
            ],
            ["axis2-guid", self.axis_in2.device_guid, PropertyType.UUID],
            [
                "axis2-axis",
                self.axis_in2.input_id,
                [PropertyType.Int, PropertyType.UUID],
            ],
            [
                "operation",
                MergeOperation.to_string(self.operation),
                PropertyType.String,
            ],
        ]
        util.append_property_nodes(node, entries)
        node.append(
            util.create_action_ids("actions", [child.id for child in self.children])
        )
        return node

    def start_new(self, profile: object, item: object) -> None:
        """Added with Add Action: a new, named instance (05 S120)."""
        axis_pair.start_new(self, profile, item)

    @override
    def user_feedback(self) -> List[UserFeedback]:
        messages = []
        if not (is_set(self.axis_in1) and is_set(self.axis_in2)):
            messages.append(
                UserFeedback(
                    UserFeedback.FeedbackType.Error, "Both axes have to be assigned."
                )
            )
        return messages

    @override
    def swap_uuid(self, old_uuid: uuid.UUID, new_uuid: uuid.UUID) -> bool:
        performed_swap = False
        if self.axis_in1.device_guid == old_uuid:
            self.axis_in1.device_guid = new_uuid
            performed_swap = True
        if self.axis_in2.device_guid == old_uuid:
            self.axis_in2.device_guid = new_uuid
            performed_swap = True
        return performed_swap

    @override
    def copy_unfinished(self) -> MergeAxisData:
        copy = MergeAxisData(self.behavior_type)
        copy.action_label = self.action_label
        copy.activation_mode = self.activation_mode
        copy.label = self.label
        copy.operation = self.operation
        copy.axis_in1 = AxisRef.of(self.axis_in1)
        copy.axis_in2 = AxisRef.of(self.axis_in2)
        return copy

    @override
    def _valid_selectors(self) -> list[str]:
        return ["children"]

    @override
    def _get_container(self, selector: str) -> list[AbstractActionData]:
        if selector == "children":
            return self.children

    @override
    def _handle_behavior_change(
        self, old_behavior: InputType, new_behavior: InputType
    ) -> None:
        pass


create = MergeAxisData
