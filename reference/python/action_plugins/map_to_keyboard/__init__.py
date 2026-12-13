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
    keyboard,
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


class MapToKeyboardFunctor(AbstractFunctor):
    """Holds the keys while the input is held (05 S85).

    Keys go out at once through gremlin.keyboard, not the macro queue, so an
    exclusive macro never delays them. keyboard.send_key_down notes each key
    in run_scope, so Stop releases any still held.
    """

    @override
    def __call__(
        self,
        event: Event,
        value: Value,
        properties: list[ActionProperty] = [],
    ) -> None:
        if self._should_execute(value):
            if value.current:
                for key in self.data.keys:
                    keyboard.send_key_down(key)
            else:
                for key in reversed(self.data.keys):
                    keyboard.send_key_up(key)




class MapToKeyboardData(AbstractActionData):
    """Model of a map to keyboard action."""

    version = 1
    name = "Map to Keyboard"
    tag = "map-to-keyboard"
    icon = "\uf451"

    functor = MapToKeyboardFunctor

    properties = (ActionProperty.ActivateOnBoth,)
    input_types = (
        InputType.JoystickButton,
        InputType.Keyboard,
    )

    def __init__(self, behavior_type: InputType = InputType.JoystickButton) -> None:
        super().__init__(behavior_type)

        self.keys = []

    @override
    def references(self) -> Iterable[references.Reference]:
        return tuple(
            references.Reference("sends-output", references.keyboard(key))
            for key in self.keys or []
        )

    @override
    def _from_xml(self, node: ElementTree.Element, library: Library) -> None:
        self._id = util.read_action_id(node)
        for key_node in node.findall("input"):
            key = keyboard.key_from_code(
                util.read_property(key_node, "scan-code", PropertyType.Int),
                util.read_property(key_node, "is-extended", PropertyType.Bool),
            )
            self.keys.append(key)

    @override
    def _to_xml(self) -> ElementTree.Element:
        node = util.create_action_node(MapToKeyboardData.tag, self._id)
        for key in self.keys:
            node.append(
                util.create_node_from_data(
                    "input",
                    [
                        ("scan-code", key.scan_code, PropertyType.Int),
                        ("is-extended", key.is_extended, PropertyType.Bool),
                    ],
                )
            )
        return node

    @override
    def user_feedback(self) -> List[UserFeedback]:
        messages = []
        if len(self.keys) == 0:
            messages.append(
                UserFeedback(
                    UserFeedback.FeedbackType.Error,
                    "No keys chosen: this action does nothing yet.",
                )
            )
        return messages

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


create = MapToKeyboardData
