# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

from __future__ import annotations

import enum
import logging
import uuid
from collections.abc import Iterable
from typing import (
    List,
    override,
)
from xml.etree import ElementTree

from gremlin import (
    macro,
    references,
    util,
)
from gremlin.base_classes import (
    AbstractActionData,
    AbstractFunctor,
    UserFeedback,
    Value,
)
from gremlin.config import Configuration
from gremlin.edits import EditNoted
from gremlin.error import GremlinError
from gremlin.macro_raw import RawMacroStep
from gremlin.profile import Library
from gremlin.types import (
    ActionProperty,
    Event,
    InputType,
    PropertyType,
)


class MacroRepeatModes(enum.Enum):
    Single = 1
    Count = 2
    Toggle = 3
    Hold = 4

    @staticmethod
    def lookup(value: str) -> MacroRepeatModes:
        match value.lower():
            case "single":
                return MacroRepeatModes.Single
            case "count":
                return MacroRepeatModes.Count
            case "toggle":
                return MacroRepeatModes.Toggle
            case "hold":
                return MacroRepeatModes.Hold
            case _:
                raise GremlinError(f"Invalid macro repeat mode: {value}")


class MacroRepeatData(EditNoted):
    def __init__(self, delay: float = 0.1, count: int = 1) -> None:
        self.count = count
        self.delay = delay


class MacroFunctor(AbstractFunctor):
    """Implements the function executed of the Description action at runtime."""

    def __init__(self, action: MacroData) -> None:
        super().__init__(action)

        # A Hold macro started and not yet released.
        self._holding = False
        self.macro = macro.Macro()
        for action in self.data.actions:
            if isinstance(action, RawMacroStep):
                continue  # kept as saved, does nothing at Run (05 S117)
            self.macro.add_action(action)
        self.macro.is_exclusive = self.data.is_exclusive
        self.macro.is_preempting = self.data.is_preemptive
        match self.data.repeat_mode:
            case MacroRepeatModes.Count:
                self.macro.repeat = macro.CountRepeat(
                    self.data.repeat_data.count, self.data.repeat_data.delay
                )
            case MacroRepeatModes.Hold:
                self.macro.repeat = macro.HoldRepeat(self.data.repeat_data.delay)
            case MacroRepeatModes.Toggle:
                self.macro.repeat = macro.ToggleRepeat(self.data.repeat_data.delay)

    @override
    def __call__(
        self,
        event: Event,
        value: Value,
        properties: list[ActionProperty] = [],
    ) -> None:
        manager = macro.MacroManager()
        is_hold = self.data.repeat_mode == MacroRepeatModes.Hold
        # A release stops a Hold macro, also one from the mode where the
        # press happened (06 S38).
        if is_hold and self._holding and not value.current:
            self._holding = False
            manager.stop_macro(self.macro)
            return
        if not self._should_execute(value):
            return
        from gremlin import logical_loop

        # Its Logical Device steps continue this event's chain (06 S94a).
        chain = logical_loop.chain_of(getattr(event, "ld_chain", ()))
        if self.data.repeat_mode == MacroRepeatModes.Toggle:
            manager.toggle_macro(self.macro, chain)
            return
        manager.run_macro(self.macro, chain)
        if is_hold:
            if value.current:
                self._holding = True
            else:
                # Started by a release: the input is already up.
                manager.stop_macro(self.macro)

    @override
    def waits_for_end(self) -> bool:
        """True while its Hold macro runs (06 S38)."""
        return self._holding


class MacroData(AbstractActionData):
    """Model of a macro action."""

    version = 1
    name = "Macro"
    tag = "macro"
    icon = "\uf585"

    functor = MacroFunctor

    properties = (ActionProperty.ActivateOnPress,)
    input_types = (InputType.JoystickButton, InputType.Keyboard)

    def __init__(self, behavior_type: InputType = InputType.JoystickButton) -> None:
        super().__init__(behavior_type)

        # Model variables
        self.actions = []
        self.is_exclusive = False
        self.is_preemptive = False
        self.repeat_mode = MacroRepeatModes.Single
        self.repeat_data = MacroRepeatData()

    @override
    def references(self) -> Iterable[references.Reference]:
        # Its steps say what they use; the macro numbers them.
        return tuple(
            references.in_step(number, ref)
            for number, step in enumerate(self.actions, start=1)
            for ref in step.references()
        )

    @override
    def _from_xml(self, node: ElementTree.Element, library: Library) -> None:
        self._id = util.read_action_id(node)
        self.is_exclusive = util.read_property(node, "is-exclusive", PropertyType.Bool)
        self.is_preemptive = util.read_property(
            node, "is-preemptive", PropertyType.Bool, False
        )
        self.repeat_mode = MacroRepeatModes.lookup(
            util.read_property(node, "repeat-mode", PropertyType.String)
        )
        self.repeat_data.count = util.read_property(
            node, "repeat-count", PropertyType.Int
        )
        self.repeat_data.delay = util.read_property(
            node, "repeat-delay", PropertyType.Float
        )

        # A step that can't be read, or of an unknown type, is kept as it
        # was and doesn't stop the profile opening (05 S117).
        for entry in node.iter("macro-action"):
            action_type = entry.get("type")
            if action_type not in macro.STEP_TYPES:
                step: macro.AbstractAction = RawMacroStep.unknown_type(entry)
            else:
                try:
                    step = macro.STEP_TYPES[action_type].create()
                    step.from_xml(entry)
                except Exception as err:  # noqa: BLE001 - any bad data
                    step = RawMacroStep.unreadable(entry, err)
            if isinstance(step, RawMacroStep):
                logging.getLogger("system").warning(
                    f"Macro {self._id}: {step.problem}"
                )
            self.actions.append(step)

    @override
    def _to_xml(self) -> ElementTree.Element:
        node = util.create_action_node(MacroData.tag, self._id)
        util.append_property_nodes(
            node,
            [
                ["is-exclusive", self.is_exclusive, PropertyType.Bool],
                ["is-preemptive", self.is_preemptive, PropertyType.Bool],
                ["repeat-mode", self.repeat_mode.name, PropertyType.String],
                ["repeat-count", self.repeat_data.count, PropertyType.Int],
                ["repeat-delay", self.repeat_data.delay, PropertyType.Float],
            ],
        )
        for entry in self.actions:
            if not _never_filled_in(entry):
                node.append(entry.to_xml())
        return node

    def unreadable_steps(self) -> list[RawMacroStep]:
        """Steps kept as saved because they can't be read (05 S117)."""
        return [step for step in self.actions if isinstance(step, RawMacroStep)]

    @override
    def user_feedback(self) -> List[UserFeedback]:
        raw = self.unreadable_steps()
        if raw:
            # A warning: the steps are kept and saved back (05 S117).
            return [
                UserFeedback(UserFeedback.FeedbackType.Warning, step.problem)
                for step in raw
            ]
        if not self.actions:
            # A warning, not an error, so a save keeps the macro.
            return [
                UserFeedback(
                    UserFeedback.FeedbackType.Warning,
                    "No steps yet: record or add keys, or this does nothing.",
                )
            ]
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

    @override
    def swap_uuid(self, old_uuid: uuid.UUID, new_uuid: uuid.UUID) -> bool:
        performed_swap = False
        for action in self.actions:
            if action.swap_uuid(old_uuid, new_uuid):
                performed_swap = True
        return performed_swap


def _never_filled_in(step: macro.AbstractAction) -> bool:
    """A step added but never filled in, left out on Save. A Logical Device
    step whose control is missing is kept (05 S117)."""
    if isinstance(step, macro.LogicalDeviceAction):
        return step.input_id is None
    is_valid = getattr(step, "is_valid", None)
    return callable(is_valid) and not is_valid()


create = MacroData

Configuration().register(
    "action",
    "macro",
    "axis-minimum-change-amount",
    PropertyType.Float,
    0.05,
    "Minimum amount of change required for a joystick axis event to be recorded "
    "during macro recording.",
    {"min": 0.0, "max": 1.0},
    True,
)

Configuration().register(
    "action",
    "macro",
    "axis-minimum-time-interval",
    PropertyType.Float,
    0.01,
    "Minimum time in seconds between subsequent axis events of the same input in order "
    "to record a new macro action.",
    {"min": 0.0, "max": 100.0},
    True,
)

Configuration().register(
    "action",
    "macro",
    "record-event-types",
    PropertyType.List,
    ["axis", "button", "hat"],
    "Input event types recorded during macro recording.",
    {},
    False,
)

Configuration().register(
    "action",
    "macro",
    "record-timings",
    PropertyType.Bool,
    False,
    "Whether to record timing pauses between inputs during macro recording.",
    {},
    False,
)
