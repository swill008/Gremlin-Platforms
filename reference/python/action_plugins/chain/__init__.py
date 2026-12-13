# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

from __future__ import annotations

from collections.abc import Iterable
from typing import override
from xml.etree import ElementTree

from gremlin import (
    clock,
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
    ModeType,
    PropertyType,
)


class ChainFunctor(AbstractFunctor["ChainData"]):
    """Implements the function executed of the Description action at runtime."""

    def __init__(self, action: ChainData) -> None:
        super().__init__(action)

        self.current_index = 0
        self.last_execution = 0.0
        # The step the current press went to: its release goes there too.
        self._pressed_index: int | None = None

    @override
    def __call__(
        self,
        event: Event,
        value: Value,
        properties: list[ActionProperty] = [],
    ) -> None:
        # Every sequence removed: nothing to run (it used to raise KeyError).
        if not self.data.chain_sequences:
            return
        count = len(self.data.chain_sequences)
        pressed = getattr(self, "_pressed_index", None)
        if value.mode_type == ModeType.Foreign:
            # The press happened in another mode (06 S38): a press here
            # starts nothing; a release ends the step its press went to and
            # advances the chain.
            if value.current or pressed is None:
                return
        if value.current:
            # The timeout is checked on a press only: checked on a release
            # too, a step held past it was reset to step 0 before its release
            # was sent, and stayed down.
            if self.data.timeout > 0.0:
                now = clock.monotonic()
                if self.last_execution + self.data.timeout < now:
                    self.current_index = 0
                self.last_execution = now
            self.current_index %= count
            index = self._pressed_index = self.current_index
        else:
            if self.data.timeout > 0.0:
                self.last_execution = clock.monotonic()
            index = pressed if pressed is not None else self.current_index % count

        for functor in self.functors.get(str(index), []):
            functor(event, value, properties)

        if not value.current:
            self.current_index = (index + 1) % count
            self._pressed_index = None

    @override
    def waits_for_end(self) -> bool:
        """A pressed step waits for its release, which advances the chain,
        even when no action in it acts on the release (06 S38)."""
        return (
            getattr(self, "_pressed_index", None) is not None
            or super().waits_for_end()
        )




class ChainData(AbstractActionData):
    """Model of a description action."""

    version = 1
    name = "Chain"
    tag = "chain"
    icon = "\uf813"

    functor = ChainFunctor

    properties = (ActionProperty.ActivateDisabled,)
    input_types = (InputType.JoystickButton, InputType.Keyboard)

    def __init__(self, behavior_type: InputType = InputType.JoystickButton) -> None:
        super().__init__(behavior_type)

        self.chain_sequences = [
            [],
        ]
        self.timeout = 0.0

    @override
    def references(self) -> Iterable[references.Reference]:
        # A container: its actions are walked by the finder, not here.
        return ()

    @override
    def _from_xml(self, node: ElementTree.Element, library: Library) -> None:
        self._id = util.read_action_id(node)
        self.timeout = util.read_property(node, "timeout", PropertyType.Float)
        chain_dict = {}
        # Every chain-N entry, empty ones included; reading only entries with an
        # action-id dropped empty sequences and shifted the later ones down.
        for elem in node:
            parts = elem.tag.split("-")
            if len(parts) != 2 or parts[0] != "chain" or not parts[1].isdigit():
                continue
            action_ids = util.read_action_ids(elem)
            chain_dict[int(parts[1])] = [library.get_action(aid) for aid in action_ids]
        self.chain_sequences = [chain_dict[idx] for idx in sorted(chain_dict)]
        if not self.chain_sequences:
            self.chain_sequences = [[]]

    @override
    def _to_xml(self) -> ElementTree.Element:
        node = util.create_action_node(ChainData.tag, self._id)
        for i, chain in enumerate(self.chain_sequences):
            node.append(
                util.create_action_ids(f"chain-{i}", [action.id for action in chain])
            )
        node.append(
            util.create_property_node("timeout", self.timeout, PropertyType.Float)
        )
        return node

    @override
    def user_feedback(self) -> list[UserFeedback]:
        return self._empty_feedback()

    @override
    def _valid_selectors(self) -> list[str]:
        return [str(i) for i in range(len(self.chain_sequences))]

    @override
    def _get_container(self, selector: str) -> list[AbstractActionData]:
        index = int(selector)
        if index < 0 or index >= len(self.chain_sequences):
            raise GremlinError(f"Index {index} invalid as chain container")
        return self.chain_sequences[index]

    @override
    def _handle_behavior_change(
        self, old_behavior: InputType, new_behavior: InputType
    ) -> None:
        pass


create = ChainData
