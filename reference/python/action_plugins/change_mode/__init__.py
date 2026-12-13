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
    error,
    mode_manager,
    references,
    shared_state,
    util,
)
from gremlin.base_classes import (
    AbstractActionData,
    AbstractFunctor,
    UserFeedback,
    Value,
)
from gremlin.profile import Library
from gremlin.types import (
    ActionProperty,
    Event,
    InputType,
    ModeType,
    PropertyType,
)


class ChangeType(enum.Enum):
    Switch = 1
    Cycle = 2
    Previous = 3
    Unwind = 4
    Temporary = 5

    @staticmethod
    def lookup(value: str) -> ChangeType:
        match value:
            case "Switch":
                return ChangeType.Switch
            case "Cycle":
                return ChangeType.Cycle
            case "Previous":
                return ChangeType.Previous
            case "Unwind":
                return ChangeType.Unwind
            case "Temporary":
                return ChangeType.Temporary
            case _:
                return ChangeType.Switch


class ChangeModeFunctor(AbstractFunctor):
    """Executes a mode change action callback."""

    def __init__(self, action: ChangeModeData) -> None:
        super().__init__(action)

        self._mode_sequence = None
        if self.data.change_type == ChangeType.Cycle:
            self._mode_sequence = mode_manager.ModeSequence(self.data._target_modes)
        # A Temporary change pressed and not yet released.
        self._in_temporary = False

    @override
    def waits_for_end(self) -> bool:
        """True while a Temporary change waits for its release (06 S38)."""
        return self._in_temporary

    @override
    def __call__(
        self,
        event: Event,
        value: Value,
        properties: List[ActionProperty] = [],
    ) -> None:
        is_temporary = self.data.change_type == ChangeType.Temporary
        # From another mode only a Temporary change's release comes (06 S38).
        if value.mode_type == ModeType.Foreign and not (
            is_temporary and not value.current
        ):
            return
        if not self._should_execute(value) and not is_temporary:
            return

        # Switch, Cycle and Temporary with no mode to go to: nothing to do
        # (they used to divide by zero or raise IndexError).
        if (
            self.data.change_type
            in (ChangeType.Switch, ChangeType.Cycle, ChangeType.Temporary)
            and not self.data.target_modes
        ):
            return

        mm = mode_manager.ModeManager()
        if self.data.change_type == ChangeType.Switch:
            mm.switch_to(mode_manager.Mode(self.data.target_modes[0], mm.current.name))
        elif self.data.change_type == ChangeType.Previous:
            mm.previous()
        elif self.data.change_type == ChangeType.Cycle:
            mm.cycle(self._mode_sequence)
        elif self.data.change_type == ChangeType.Unwind:
            mm.unwind()
        elif self.data.change_type == ChangeType.Temporary:
            # Enter the temporary mode when the input is pressed
            if value.current:
                mm.switch_to(
                    mode_manager.Mode(self.data.target_modes[0], mm.current.name, True)
                )
                self._in_temporary = True
            # Leave the temporary mode when the input is released while in the
            # correct mode; the release from the mode where the press happened
            # comes here too (06 S38).
            else:
                self._in_temporary = False
                self._release_temporary_mode()

        logging.getLogger("system").debug(
            f"Mode Stack : [{', '.join(m.name for m in mm._mode_stack)}], "
            + f"Action : {self.data.change_type.name}"
        )

    def _release_temporary_mode(self) -> None:
        if not self.data.target_modes:
            return
        mm = mode_manager.ModeManager()
        if mm.current.name == self.data._target_modes[0] and mm.current.is_temporary:
            mm.unwind()




class ChangeModeData(AbstractActionData):
    """Action permitting changing of modes."""

    version = 1
    name = "Change Mode"
    tag = "change-mode"
    icon = "\uf544"

    functor = ChangeModeFunctor

    properties = (ActionProperty.ActivateOnPress,)
    input_types = (
        InputType.JoystickButton,
        InputType.Keyboard,
    )

    def __init__(self, behavior_type: InputType = InputType.JoystickButton) -> None:
        super().__init__(behavior_type)

        self._change_type = ChangeType.Switch
        self._target_modes = [shared_state.current_profile.modes.first_mode]

    @property
    def change_type(self) -> ChangeType:
        return self._change_type

    @change_type.setter
    def change_type(self, value: ChangeType) -> None:
        if value == self._change_type:
            return

        self._change_type = value
        match value:
            case ChangeType.Switch | ChangeType.Temporary:
                self._target_modes = [shared_state.current_profile.modes.first_mode]
            case ChangeType.Previous | ChangeType.Unwind | ChangeType.Cycle:
                self._target_modes = []

    @property
    def target_modes(self) -> List[str]:
        return self._target_modes

    @target_modes.setter
    def target_modes(self, value: List[str]) -> None:
        if len(value) > 0 and self._change_type in [
            ChangeType.Previous,
            ChangeType.Unwind,
        ]:
            raise error.GremlinError("Too many modes for change type")
        elif len(value) != 1 and self._change_type in [
            ChangeType.Switch,
            ChangeType.Temporary,
        ]:
            raise error.GremlinError("Incorrect number of modes for change type")

        self._target_modes = value

    @override
    def references(self) -> Iterable[references.Reference]:
        kind = self.change_type.name
        return tuple(
            references.Reference(
                "switches-mode",
                references.mode(name),
                f"Change Mode ({kind}): {name}",
            )
            for name in self.target_modes
        )

    @override
    def _from_xml(self, node: ElementTree.Element, library: Library) -> None:
        self._id = util.read_action_id(node)
        self._change_type = ChangeType.lookup(
            util.read_property(node, "change-type", PropertyType.String)
        )
        self._target_modes = []
        for entry in node.iter("target-mode"):
            self._target_modes.append(
                util.read_property(entry, "name", PropertyType.String)
            )

    @override
    def _to_xml(self) -> ElementTree.Element:
        node = util.create_action_node(ChangeModeData.tag, self._id)
        node.append(
            util.create_property_node(
                "change-type", self._change_type.name, PropertyType.String
            )
        )
        for mode_name in self._target_modes:
            node.append(
                util.create_node_from_data(
                    "target-mode", [("name", mode_name, PropertyType.String)]
                )
            )
        return node

    @override
    def user_feedback(self) -> List[UserFeedback]:
        """Warns (never an error, so a save keeps the action) when a target
        mode no longer exists, or a Switch, Temporary or Cycle has none."""
        profile = shared_state.current_profile
        if profile is None:
            return []
        known = set(profile.modes.mode_names())
        messages = []
        missing = [m for m in self._target_modes if m not in known]
        if missing:
            messages.append(
                UserFeedback(
                    UserFeedback.FeedbackType.Warning,
                    "Mode "
                    + ", ".join(f"'{m}'" for m in missing)
                    + " no longer exists. Pick the mode again.",
                )
            )
        needs_target = self._change_type in (
            ChangeType.Switch, ChangeType.Temporary, ChangeType.Cycle
        )
        if needs_target and not self._target_modes:
            messages.append(
                UserFeedback(
                    UserFeedback.FeedbackType.Warning,
                    "No mode chosen: this action does nothing yet.",
                )
            )
        return messages

    @override
    def _valid_selectors(self) -> List[str]:
        return []

    @override
    def _get_container(self, selector: str) -> List[AbstractActionData]:
        raise error.GremlinError(f"{self.name}: has no containers")

    @override
    def _handle_behavior_change(
        self, old_behavior: InputType, new_behavior: InputType
    ) -> None:
        pass


create = ChangeModeData
