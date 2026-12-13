# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

from __future__ import annotations

from collections.abc import Iterable
from typing import (
    List,
    override,
)
from xml.etree import ElementTree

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
from gremlin.profile import Library
from gremlin.types import (
    ActionProperty,
    Event,
    InputType,
    PropertyType,
)


class DescriptionFunctor(AbstractFunctor):
    """Implements the function executed of the Description action at runtime."""

    def __init__(self, action: DescriptionData) -> None:
        super().__init__(action)

    @override
    def __call__(
        self,
        event: Event,
        value: Value,
        properties: list[ActionProperty] = [],
    ) -> None:
        pass


class DescriptionData(AbstractActionData):
    """Model of a description action."""

    version = 1
    name = "Description"
    tag = "description"
    icon = "\uf3b9"

    functor = DescriptionFunctor

    properties = (ActionProperty.ActivateDisabled,)
    input_types = (
        InputType.JoystickAxis,
        InputType.JoystickButton,
        InputType.JoystickHat,
        InputType.Keyboard,
    )

    def __init__(self, behavior_type: InputType = InputType.JoystickButton) -> None:
        super().__init__(behavior_type)

        # Model variables
        self.description = ""

    @override
    def search_texts(self) -> list[str]:
        # The note the user typed.
        return [t for t in (self.description,) if t]

    @override
    def references(self) -> Iterable[references.Reference]:
        # A note only: it points at nothing.
        return ()

    @override
    def _from_xml(self, node: ElementTree.Element, library: Library) -> None:
        self._id = util.read_action_id(node)
        self.description = util.read_property(node, "description", PropertyType.String)

    @override
    def _to_xml(self) -> ElementTree.Element:
        node = util.create_action_node(DescriptionData.tag, self._id)
        node.append(
            util.create_property_node(
                "description", self.description, PropertyType.String
            )
        )
        return node

    @override
    def user_feedback(self) -> List[UserFeedback]:
        return []

    @override
    def _valid_selectors(self) -> List[str]:
        return []

    @override
    def _get_container(self, selector: str) -> List[AbstractActionData]:
        raise GremlinError(f"{self.name}: has no containers")

    @override
    def _handle_behavior_change(
        self, old_behavior: InputType, new_behavior: InputType
    ) -> None:
        pass


create = DescriptionData
