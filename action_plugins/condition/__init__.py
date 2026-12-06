# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

from __future__ import annotations

import logging
import uuid
from collections.abc import Iterable
from typing import (
    TYPE_CHECKING,
    List,
    override,
)
from xml.etree import ElementTree

from PySide6 import QtCore

from gremlin import (
    common,
    error,
    references,
    trace,
    util,
)
from gremlin.base_classes import (
    AbstractActionData,
    AbstractFunctor,
    UserFeedback,
    Value,
    reset_functor_tree,
)
from gremlin.edits import note_edit
from gremlin.logical_device import LogicalDevice
from gremlin.modules import output
from gremlin.profile import Library
from gremlin.signal import signal
from gremlin.types import (
    ActionActivationMode,
    ActionProperty,
    ConditionType,
    Event,
    HatDirection,
    InputType,
    LogicalOperator,
    ModeType,
    PropertyType,
)
from gremlin.ui.action_model import ActionModel

from . import condition as ca

if TYPE_CHECKING:
    from gremlin.ui.action_model import SequenceIndex
    from gremlin.ui.profile import InputItemBindingModel


# The kinds a new vJoy condition can start on, in the order looked at.
_VJOY_KINDS = [InputType.JoystickButton, InputType.JoystickAxis, InputType.JoystickHat]

QML_IMPORT_NAME = "Gremlin.ActionPlugins"
QML_IMPORT_MAJOR_VERSION = 1


class ConditionFunctor(AbstractFunctor):
    def __init__(self, action: ConditionModel) -> None:
        super().__init__(action)
        # The list the last press (hat push, axis move) went to, and whether
        # there is one: the release goes there (05 S145, upstream a448e3f3).
        # Written only on the input thread; functors are rebuilt each Run.
        self._functor_cache: tuple[list[AbstractFunctor], bool] = ([], False)

    @override
    def __call__(
        self,
        event: Event,
        value: Value,
        properties: list[ActionProperty] = [],
    ) -> None:
        if not self._should_execute(value):
            return
        if value.mode_type == ModeType.Foreign:
            # The press happened in another mode (06 S38): the release (hat
            # centre) goes only to the list that ran the press, never to a
            # newly picked one.
            functors, cached = self._functor_cache
            self._functor_cache = ([], False)
            if cached:
                self._process_event(functors, event, value, properties)
            return

        match self.data.behavior_type:
            case InputType.JoystickAxis:
                self._process_axis(event, value, properties)
            case InputType.JoystickHat:
                self._process_hat(event, value, properties)
            case _:
                self._process_button(event, value, properties)

    @override
    def waits_for_end(self) -> bool:
        """Only a Condition acting on press and release passes the end of an
        activation on to its actions (06 S38)."""
        if self.data.activation_mode != ActionActivationMode.Both:
            return False
        return super().waits_for_end()

    def _process_axis(
        self, event: Event, value: Value, properties: list[ActionProperty]
    ) -> None:
        """Every move is evaluated; a change of list resets the old one so
        what it left running stops (upstream d1cd7e1b)."""
        functors = self._select_functors(value)
        old, cached = self._functor_cache
        if cached and functors is not old:
            for functor in old:
                reset_functor_tree(functor)
        if not cached or functors is not old:
            self._trace_branch(event, functors)
        self._functor_cache = (functors, True)
        self._process_event(functors, event, value, properties)

    def _trace_branch(self, event: Event, functors: list[AbstractFunctor]) -> None:
        """One trace line when an axis binding's branch changes (and the
        first one of a Run): "<label> on" for TRUE, "off" for FALSE, with
        the axis and the tested inputs (05 S160)."""
        if not trace.enabled():
            return
        if functors is self.functors["true"]:
            state = "on"
        elif functors is self.functors["false"]:
            state = "off"
        else:
            return  # an error picked no list; logged where it was found
        try:
            names = [
                common.input_to_ui_string(InputType.JoystickAxis, event.identifier)
            ]
            for cond in self.data.conditions:
                names.extend(cond.tested_names())
            label = self.data.action_label or "Condition"
            trace.action(f"{label} {state} ({', '.join(names)})")
        except Exception:
            pass

    def _process_button(
        self, event: Event, value: Value, properties: list[ActionProperty]
    ) -> None:
        """The press picks the list; the release goes to it, or is evaluated
        when no press was seen."""
        if value.current:
            self._functor_cache = (self._select_functors(value), True)
            self._process_event(self._functor_cache[0], event, value, properties)
        else:
            functors, cached = self._functor_cache
            if not cached:
                functors = self._select_functors(value)
            self._functor_cache = ([], False)
            self._process_event(functors, event, value, properties)

    def _process_hat(
        self, event: Event, value: Value, properties: list[ActionProperty]
    ) -> None:
        """Centre goes to the list of the last push; a push that changes
        list first centres the old one."""
        old, cached = self._functor_cache
        if value.current == HatDirection.Center:
            functors = old if cached else self._select_functors(value)
            self._functor_cache = ([], False)
            self._process_event(functors, event, value, properties)
            return
        functors = self._select_functors(value)
        if cached and functors is not old:
            centre = event.clone()
            centre.value = HatDirection.Center
            self._process_event(old, centre, Value(HatDirection.Center), properties)
        self._functor_cache = (functors, True)
        self._process_event(functors, event, value, properties)

    def _select_functors(self, value: Value) -> list[AbstractFunctor]:
        """The list the condition picks now; none on an error."""
        try:
            return (
                self.functors["true"]
                if self._condition_truth_state(value)
                else self.functors["false"]
            )
        except ca.MissingOscInput:
            return []  # logged (bounded) and traced where it was found
        except error.GremlinError as e:
            logging.getLogger("system").error(
                f"ConditionAction: Error executing condition - {e}"
            )
            return []

    def _condition_truth_state(self, value: Value) -> bool:
        """Returns the truth value of the condition.

        Args:
            value: value of the event being evaluated

        Returns:
            True if the condition evaluates to True, False otherwise
        """
        outcomes = [cond(value) for cond in self.data.conditions]
        match self.data.logical_operator:
            case LogicalOperator.All:
                return all(outcomes)
            case LogicalOperator.Any:
                return any(outcomes)
            case _:
                raise error.GremlinError(
                    "ConditionAction: Invalid logical operator present "
                    + f"{self.data.logical_operator}"
                )


class ConditionModel(ActionModel):
    logicalOperatorChanged = QtCore.Signal()
    conditionsChanged = QtCore.Signal()
    actionsChanged = QtCore.Signal()

    def __init__(
        self,
        data: AbstractActionData,
        binding_model: InputItemBindingModel,
        action_index: SequenceIndex,
        parent_index: SequenceIndex,
        parent: QtCore.QObject,
    ) -> None:
        super().__init__(data, binding_model, action_index, parent_index, parent)

    def _qml_path_impl(self) -> str:
        return (
            "file:///"
            + QtCore.QFile("core_plugins:condition/ConditionAction.qml").fileName()
        )

    def _action_behavior(self) -> str:
        return self._binding_model.get_action_model_by_sidx(
            self._parent_sequence_index.index
        ).actionBehavior

    @QtCore.Slot(int)
    def addCondition(self, condition: int) -> None:
        """Adds a new condition.

        Args:
            condition: Numerical value of the condition enum
        """
        condition_lookup = {
            ConditionType.CurrentInput: ca.CurrentInputCondition,
            ConditionType.Joystick: ca.JoystickCondition,
            ConditionType.Keyboard: ca.KeyboardCondition,
            ConditionType.LogicalDevice: ca.LogicalDeviceCondition,
            ConditionType.VJoy: ca.VJoyCondition,
        }

        condition_type = ConditionType(condition)
        if (
            condition_type == ConditionType.LogicalDevice
            and not LogicalDevice().inputs_of_type()
        ):
            # Nothing to compare with: no hidden control is made (06 Q15).
            signal.showNotification.emit(
                "Condition", "Add a Logical Device control first."
            )
            return
        start = None
        if condition_type == ConditionType.VJoy:
            # Starts on the first output a vJoy output module claims; with
            # none there is nothing to check (05 S113).
            start = output.first_claimed_output(_VJOY_KINDS)
            if start is None:
                signal.showNotification.emit(
                    "Condition", "Claim an output on a vJoy output module first."
                )
                return
        if condition_type in condition_lookup:
            cond = condition_lookup[condition_type](self)
            if start is not None and isinstance(cond, ca.VJoyCondition):
                cond.start_on(*start)
            # If the condition is a CurrentInput one set the input type
            if condition_type == ConditionType.CurrentInput:
                cond.set_input_type(self._data.behavior_type)
            self._data.conditions.append(cond)
            note_edit()
        self.conditionsChanged.emit()

    @QtCore.Slot(int)
    def removeCondition(self, index: int) -> None:
        if index >= len(self._data.conditions):
            raise error.GremlinError("Attempting to remove a non-existent condition.")

        del self._data.conditions[index]
        note_edit()
        self.conditionsChanged.emit()

    @QtCore.Property(list, constant=True)
    def logicalOperators(self) -> List[dict[str, str]]:
        return [
            {"value": str(e.value), "text": LogicalOperator.to_display(e)}
            for e in LogicalOperator
        ]

    @QtCore.Property(list, constant=True)
    def conditionOperators(self) -> List[dict[str, str]]:
        return [
            {"value": str(e.value), "text": ConditionType.to_display(e)}
            for e in ConditionType
        ]

    @QtCore.Property(list, notify=conditionsChanged)
    def conditions(self) -> list[ca.AbstractCondition]:
        return self._data.conditions

    def _get_logical_operator(self) -> str:
        return str(self._data.logical_operator.value)

    def _set_logical_operator(self, value: str) -> None:
        try:
            operator = LogicalOperator(int(value))
            if operator == self._data.logical_operator:
                return
            self._data.logical_operator = operator
            self.logicalOperatorChanged.emit()
        except ValueError as e:
            logging.getLogger("system").error(
                f'Condition: Invalid logical operator value obtained: "{e}".'
            )

    logicalOperator = QtCore.Property(
        str,
        fget=_get_logical_operator,
        fset=_set_logical_operator,
        notify=logicalOperatorChanged,
    )


class ConditionData(AbstractActionData):
    version = 1
    name = "Condition"
    tag = "condition"
    icon = "\uf109"

    functor = ConditionFunctor
    model = ConditionModel

    properties = (ActionProperty.ActivateOnBoth,)
    input_types = (
        InputType.JoystickAxis,
        InputType.JoystickButton,
        InputType.JoystickHat,
        InputType.Keyboard,
    )

    def __init__(self, behavior_type: InputType = InputType.JoystickButton) -> None:
        super().__init__(behavior_type)

        self.logical_operator = LogicalOperator.All
        self.true_actions = []
        self.false_actions = []
        self.conditions = []

    @override
    def references(self) -> Iterable[references.Reference]:
        # Its conditions say what they check; its true and false actions
        # are walked by the finder.
        return tuple(
            references.in_condition(number, ref)
            for number, cond in enumerate(self.conditions, start=1)
            for ref in cond.references()
        )

    @override
    def _from_xml(self, node: ElementTree.Element, library: Library) -> None:
        self._id = util.read_action_id(node)
        # Parse IF action ids
        true_ids = util.read_action_ids(node.find("true-actions"))
        self.true_actions = [library.get_action(aid) for aid in true_ids]
        # Parse ELSE action ids
        false_ids = util.read_action_ids(node.find("false-actions"))
        self.false_actions = [library.get_action(aid) for aid in false_ids]

        self.logical_operator = LogicalOperator.to_enum(
            util.read_property(node, "logical-operator", PropertyType.String)
        )

        self.conditions = []
        for entry in node.iter("condition"):
            condition_type = ConditionType.to_enum(
                util.read_property(entry, "condition-type", PropertyType.String)
            )
            cond_obj = None
            match condition_type:
                case ConditionType.CurrentInput:
                    cond_obj = ca.CurrentInputCondition()
                case ConditionType.Joystick:
                    cond_obj = ca.JoystickCondition()
                case ConditionType.Keyboard:
                    cond_obj = ca.KeyboardCondition()
                case ConditionType.LogicalDevice:
                    cond_obj = ca.LogicalDeviceCondition()
                case ConditionType.VJoy:
                    cond_obj = ca.VJoyCondition()
                case _:
                    logging.getLogger("system").error(
                        "ConditionAction: Unknown condition type "
                        f"{condition_type} encountered during XML parsing."
                    )
            if cond_obj is not None:
                cond_obj.from_xml(entry)
                self.conditions.append(cond_obj)

    @override
    def _to_xml(self) -> ElementTree.Element:
        node = util.create_action_node(ConditionData.tag, self._id)
        node.append(
            util.create_property_node(
                "logical-operator",
                LogicalOperator.to_string(self.logical_operator),
                PropertyType.String,
            )
        )
        for condition in [cond for cond in self.conditions if cond.is_valid()]:
            node.append(condition.to_xml())
        node.append(
            util.create_action_ids(
                "true-actions", [action.id for action in self.true_actions]
            )
        )
        node.append(
            util.create_action_ids(
                "false-actions", [action.id for action in self.false_actions]
            )
        )

        return node

    @override
    def user_feedback(self) -> List[UserFeedback]:
        return []

    @override
    def _valid_selectors(self) -> List[str]:
        return ["true", "false"]

    @override
    def _get_container(self, selector: str) -> List[AbstractActionData]:
        match selector:
            case "true":
                return self.true_actions
            case "false":
                return self.false_actions
            case _:
                raise error.GremlinError(
                    f"{self.name}: has no container with name {selector}"
                )

    @override
    def _handle_behavior_change(
        self, old_behavior: InputType, new_behavior: InputType
    ) -> None:
        if old_behavior != new_behavior:
            for condition in self.conditions:
                condition.set_input_type(new_behavior)

    @override
    def swap_uuid(self, old_uuid: uuid.UUID, new_uuid: uuid.UUID) -> bool:
        performed_swap = False
        for condition in self.conditions:
            if condition.swap_uuid(old_uuid, new_uuid):
                performed_swap = True
        return performed_swap


create = ConditionData
