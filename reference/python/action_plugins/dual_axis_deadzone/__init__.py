# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

from __future__ import annotations

import collections
import copy
import logging
import math
import uuid
from collections.abc import Iterable
from typing import override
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
from gremlin.modules import inputs
from gremlin.profile import Library
from gremlin.types import (
    ActionProperty,
    Event,
    InputType,
    PropertyType,
)

Vector2 = collections.namedtuple("Vector2", ["x", "y"])


class DualAxisDeadzoneFunctor(AbstractFunctor):
    """Implements the function executed of the Description action at runtime."""

    def __init__(self, action: DualAxisDeadzoneData) -> None:
        super().__init__(action)

    @override
    def __call__(
        self,
        event: Event,
        value: Value,
        properties: list[ActionProperty] = [],
    ) -> None:
        # Retrieve current joystick values
        # Through the input modules: an unclaimed axis reads as centred.
        axis1, axis2 = self.data.axis1, self.data.axis2
        x_value = inputs.axis_value(axis1.device_guid, axis1.input_id)
        y_value = inputs.axis_value(axis2.device_guid, axis2.input_id)

        # Apply the deadzones, a circular one around the center and a
        # rectangular around the outside.
        alpha = math.atan2(y_value, x_value)
        lower = Vector2(
            abs(math.cos(alpha) * self.data.inner_deadzone),
            abs(math.sin(alpha) * self.data.inner_deadzone),
        )
        upper = Vector2(self.data.outer_deadzone, self.data.outer_deadzone)

        try:
            px = max(0.0, min(1.0, (abs(x_value) - lower.x) / (upper.x - lower.x)))
            py = max(0.0, min(1.0, (abs(y_value) - lower.y) / (upper.y - lower.y)))

            # Create separate value instances and set their values before passing
            # everything on to the child functors. The event will not necessarily
            # corespond to the correct axis but that should be fine.
            value_x = copy.deepcopy(value)
            value_x.current = math.copysign(px, x_value)
            for functor in self.functors["first"]:
                functor(event, value_x, properties)

            value_y = copy.deepcopy(value)
            value_y.current = math.copysign(py, y_value)
            for functor in self.functors["second"]:
                functor(event, value_y, properties)
        except ZeroDivisionError:
            logging.getLogger("system").error(
                f"DualAxisDeadzone: ({self.data.label}) deadzone limits too "
                + "close to each other"
            )


class DualAxisDeadzoneData(AbstractActionData):
    """Model of a description action."""

    version = 1
    name = "Dual Axis Deadzone"
    tag = "dual-axis-deadzone"
    icon = "\uf1de"

    functor = DualAxisDeadzoneFunctor

    properties = (ActionProperty.ActivateDisabled,)
    input_types = (InputType.JoystickAxis,)

    @override
    def changes_axis_value(self) -> bool:
        # Passes on the values after its deadzones.
        return True

    def __init__(self, behavior_type: InputType = InputType.JoystickAxis) -> None:
        super().__init__(behavior_type)

        self.label = ""
        self.inner_deadzone = 0.0
        self.outer_deadzone = 1.0
        self.axis1 = AxisRef()
        self.axis2 = AxisRef()

        self.output1_actions = []
        self.output2_actions = []

    @override
    def search_texts(self) -> list[str]:
        # The label the user typed.
        return [t for t in (self.label,) if t]

    @override
    def references(self) -> Iterable[references.Reference]:
        # The two axes it reads; its actions are walked by the finder.
        return axis_pair.axis_references(self.name, (self.axis1, self.axis2))

    @override
    def _from_xml(self, node: ElementTree.Element, library: Library) -> None:
        self._id = util.read_action_id(node)

        # Parse deadzone information
        self.label = util.read_property(node, "label", PropertyType.String)
        self.inner_deadzone = util.read_property(
            node, "inner-deadzone", PropertyType.Float
        )
        self.outer_deadzone = util.read_property(
            node, "outer-deadzone", PropertyType.Float
        )

        # Parse axes data
        self.axis1.input_type = InputType.JoystickAxis
        self.axis1.device_guid = util.read_property(
            node, "axis1-guid", PropertyType.UUID
        )
        self.axis1.input_id = util.read_property(
            node, "axis1-axis", [PropertyType.Int, PropertyType.UUID]
        )
        self.axis2.input_type = InputType.JoystickAxis
        self.axis2.device_guid = util.read_property(
            node, "axis2-guid", PropertyType.UUID
        )
        self.axis2.input_id = util.read_property(
            node, "axis2-axis", [PropertyType.Int, PropertyType.UUID]
        )

        # Parse child actions
        output1_actions = util.read_action_ids(node.find("output1-actions"))
        self.output1_actions = [library.get_action(aid) for aid in output1_actions]
        output2_actions = util.read_action_ids(node.find("output2-actions"))
        self.output2_actions = [library.get_action(aid) for aid in output2_actions]

    @override
    def _to_xml(self) -> ElementTree.Element:
        node = util.create_action_node(DualAxisDeadzoneData.tag, self._id)

        # Write axis and deadzone data
        entries = [
            ["label", self.label, PropertyType.String],
            ["inner-deadzone", self.inner_deadzone, PropertyType.Float],
            ["outer-deadzone", self.outer_deadzone, PropertyType.Float],
            ["axis1-guid", self.axis1.device_guid, PropertyType.UUID],
            ["axis1-axis", self.axis1.input_id, [PropertyType.Int, PropertyType.UUID]],
            ["axis2-guid", self.axis2.device_guid, PropertyType.UUID],
            ["axis2-axis", self.axis2.input_id, [PropertyType.Int, PropertyType.UUID]],
        ]
        util.append_property_nodes(node, entries)

        # Write action ids
        node.append(
            util.create_action_ids(
                "output1-actions", [action.id for action in self.output1_actions]
            )
        )
        node.append(
            util.create_action_ids(
                "output2-actions", [action.id for action in self.output2_actions]
            )
        )

        return node

    def start_new(self, profile: object, item: object) -> None:
        """Added with Add Action: a new, named instance (05 S120)."""
        axis_pair.start_new(self, profile, item)

    @override
    def user_feedback(self) -> list[UserFeedback]:
        messages = []
        if not (is_set(self.axis1) and is_set(self.axis2)):
            messages.append(
                UserFeedback(
                    UserFeedback.FeedbackType.Error, "Both axes must be assigned."
                )
            )
        if abs(self.outer_deadzone - self.inner_deadzone) < 0.01:
            messages.append(
                UserFeedback(
                    UserFeedback.FeedbackType.Error,
                    "Outer and inner deadzone are too close to each other.",
                )
            )
        return messages

    @override
    def _valid_selectors(self) -> list[str]:
        return ["first", "second"]

    @override
    def _get_container(self, selector: str) -> list[AbstractActionData]:
        if selector == "first":
            return self.output1_actions
        elif selector == "second":
            return self.output2_actions

    @override
    def swap_uuid(self, old_uuid: uuid.UUID, new_uuid: uuid.UUID) -> bool:
        performed_swap = False
        if self.axis1.device_guid == old_uuid:
            self.axis1.device_guid = new_uuid
            performed_swap = True
        if self.axis2.device_guid == old_uuid:
            self.axis2.device_guid = new_uuid
            performed_swap = True
        return performed_swap

    @override
    def copy_unfinished(self) -> DualAxisDeadzoneData:
        copy = DualAxisDeadzoneData(self.behavior_type)
        copy.action_label = self.action_label
        copy.activation_mode = self.activation_mode
        copy.label = self.label
        copy.inner_deadzone = self.inner_deadzone
        copy.outer_deadzone = self.outer_deadzone
        copy.axis1 = AxisRef.of(self.axis1)
        copy.axis2 = AxisRef.of(self.axis2)
        return copy

    @override
    def _handle_behavior_change(
        self, old_behavior: InputType, new_behavior: InputType
    ) -> None:
        pass


create = DualAxisDeadzoneData
