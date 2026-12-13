# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

from __future__ import annotations

from collections.abc import Iterable
from typing import (
    TYPE_CHECKING,
    List,
    override,
)
from xml.etree import ElementTree

from gremlin import references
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
    InputType,
)

if TYPE_CHECKING:
    from gremlin.types import Event


class ReferenceFunctor(AbstractFunctor):
    """A placeholder does nothing at Run (05 Q3: Run skips unfinished
    actions), so one left in an input can't make Run fail."""

    @override
    def __call__(
        self, event: Event, value: Value, properties: list[ActionProperty] = []
    ) -> None:
        pass


class ReferenceData(AbstractActionData):
    """Data for the library reference action."""

    version = 1
    name = "Reference"
    tag = "reference"
    icon = "\uf470"

    functor = ReferenceFunctor

    properties = (ActionProperty.ActivateDisabled,)
    input_types = (
        InputType.JoystickAxis,
        InputType.JoystickButton,
        InputType.JoystickHat,
        InputType.Keyboard,
    )

    def __init__(self, behavior_type: InputType = InputType.JoystickButton) -> None:
        super().__init__(behavior_type)

    @override
    def references(self) -> Iterable[references.Reference]:
        # The library action it shows is walked by the finder, not here.
        return ()

    @override
    def _from_xml(self, node: ElementTree.Element, library: Library) -> None:
        pass

    @override
    def _to_xml(self) -> ElementTree.Element:
        return ElementTree.Element("")

    @override
    def user_feedback(self) -> List[UserFeedback]:
        return [
            UserFeedback(
                UserFeedback.FeedbackType.Error,
                "Always invalid, use to insert an existing action into the profile.",
            )
        ]

    @override
    def copy_unfinished(self) -> ReferenceData:
        copy = ReferenceData(self.behavior_type)
        copy.action_label = self.action_label
        copy.activation_mode = self.activation_mode
        return copy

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


create = ReferenceData
