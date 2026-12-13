# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

from __future__ import annotations

import enum
import logging
from collections.abc import Iterable
from typing import (
    List,
    override,
)
from xml.etree import ElementTree

from gremlin import (
    event_handler,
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


class PauseResumeType(enum.Enum):
    Pause = 1
    Resume = 2
    Toggle = 3

    @staticmethod
    def lookup(value: str) -> PauseResumeType:
        match value:
            case "Pause":
                return PauseResumeType.Pause
            case "Resume":
                return PauseResumeType.Resume
            case "Toggle":
                return PauseResumeType.Toggle
            case _:
                logging.getLogger("system").warning(
                    f"Pause and Resume: unknown operation {value!r}, using Pause"
                )
                return PauseResumeType.Pause


class PauseResumeFunctor(AbstractFunctor):
    def __init__(self, action: PauseResumeData) -> None:
        super().__init__(action)

    @override
    def __call__(
        self,
        event: Event,
        value: Value,
        properties: list[ActionProperty] = [],
    ) -> None:
        if self._should_execute(value):
            if self.data.operation == PauseResumeType.Pause:
                event_handler.EventHandler().pause()
            elif self.data.operation == PauseResumeType.Resume:
                event_handler.EventHandler().resume()
            elif self.data.operation == PauseResumeType.Toggle:
                event_handler.EventHandler().toggle_active()




class PauseResumeData(AbstractActionData):
    """Model of a pause and resume action."""

    version = 1
    name = "Pause and Resume"
    tag = "pause-resume"
    icon = "\uf4c4"

    functor = PauseResumeFunctor

    properties = (
        ActionProperty.AlwaysExecute,
        ActionProperty.ActivateOnPress,
    )
    input_types = (
        InputType.JoystickButton,
        InputType.Keyboard,
    )

    def __init__(self, behavior_type: InputType = InputType.JoystickButton) -> None:
        super().__init__(behavior_type)

        # Model variables
        self.operation = PauseResumeType.Pause

    @override
    def references(self) -> Iterable[references.Reference]:
        # Pauses or resumes the whole program: it points at nothing.
        return ()

    @override
    def _from_xml(self, node: ElementTree.Element, library: Library) -> None:
        self._id = util.read_action_id(node)
        self.operation = PauseResumeType.lookup(
            util.read_property(node, "operation", PropertyType.String)
        )

    @override
    def _to_xml(self) -> ElementTree.Element:
        node = util.create_action_node(PauseResumeData.tag, self._id)
        node.append(
            util.create_property_node(
                "operation", self.operation.name, PropertyType.String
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


create = PauseResumeData
