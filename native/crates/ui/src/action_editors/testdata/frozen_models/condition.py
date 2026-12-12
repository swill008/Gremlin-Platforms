# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""Condition's editor (UI side; registered by gremlin.ui.action_models).

FROZEN copy of the Python editor the Rust one replaced (model.py before the move);
the QML registrations are dropped so it can be imported beside the Rust types.
Only the golden generator and the parity tests load it.

The tests and comparators are plain data (condition.py, comparator.py); the
editor shows each through a QML object made here."""

from __future__ import annotations

import logging
from typing import (
    TYPE_CHECKING,
    Any,
    Callable,
    List,
    cast,
)

import shiboken6
from PySide6 import (
    QtCore,
)

import gremlin.ui.type_aliases as ta
from action_plugins.condition import condition as ca
from action_plugins.condition.comparator import (
    PRESSED_TESTS,
    AbstractComparator,
    DirectionComparator,
    PressedComparator,
    RangeComparator,
)
from gremlin import error
from gremlin.edits import note_edit
from gremlin.logical_device import LogicalDevice
from gremlin.modules import output
from gremlin.signal import signal
from gremlin.types import (
    ConditionType,
    Event,
    InputType,
    LogicalOperator,
)
from gremlin.ui.action_model import (
    ActionModel,
    SequenceIndex,
)
from gremlin.ui.profile import HatDirectionModel
from test.unit.frozen_input_identifier import InputIdentifier

if TYPE_CHECKING:
    from gremlin.base_classes import AbstractActionData
    from gremlin.ui.profile import InputItemBindingModel


QML_IMPORT_NAME = "Gremlin.ActionPlugins"
QML_IMPORT_MAJOR_VERSION = 1

# The kinds a new vJoy condition can start on, in the order looked at.
_VJOY_KINDS = [InputType.JoystickButton, InputType.JoystickAxis, InputType.JoystickHat]


# +---------------------------------------------------------------------------
# | Comparators
# +---------------------------------------------------------------------------


class AbstractComparatorModel(QtCore.QObject):
    """Base class for comparator QML models.

    Provides information needed for UI presentation.
    """

    name: str = ""

    typeChanged = QtCore.Signal(str)

    def __init__(self, parent: ta.OQO = None) -> None:
        """Creates a new instance.

        Args:
            parent: parent instance of this object
        """
        super().__init__(parent)

    @QtCore.Property(str, notify=typeChanged)
    def typeName(self) -> str:
        """Returns the comparator's type name.

        Returns:
            Name of the comparator
        """
        return self.name


class RangeComparatorModel(AbstractComparatorModel):
    """Compares the state of an axis to a specific range."""

    name = "range"

    lowerLimitChanged = QtCore.Signal()
    upperLimitChanged = QtCore.Signal()

    def __init__(self, data: RangeComparator) -> None:
        """Creates a new axis range comparison object.

        Args:
            lower: lower value of the axis range
            high: upper value of the axis range
        """
        super().__init__()

        self.data = data

    def _set_lower_limit(self, value: float) -> None:
        if self.data.lower != value:
            self.data.lower = value
            self.lowerLimitChanged.emit()

    def _set_upper_limit(self, value: float) -> None:
        if self.data.upper != value:
            self.data.upper = value
            self.upperLimitChanged.emit()

    @QtCore.Property(float, fset=_set_lower_limit, notify=lowerLimitChanged)
    def lowerLimit(self) -> float:
        return self.data.lower

    @QtCore.Property(float, fset=_set_upper_limit, notify=upperLimitChanged)
    def upperLimit(self) -> float:
        return self.data.upper


class PressedComparatorModel(AbstractComparatorModel):
    """Compares the state of a button to a specific state."""

    name = "pressed"

    isPressedChanged = QtCore.Signal()
    testChanged = QtCore.Signal()

    def __init__(self, data: PressedComparator) -> None:
        """Creates a new comparator instance.

        Args:
            is_pressed: state in which the button should be in
        """
        super().__init__()

        self.data = data

    def _set_is_pressed(self, is_pressed: bool) -> None:
        if self.data.is_pressed != is_pressed:
            self.data.is_pressed = is_pressed
            self.isPressedChanged.emit()

    @QtCore.Property(bool, fset=_set_is_pressed, notify=isPressedChanged)
    def isPressed(self) -> bool:
        return self.data.is_pressed

    def _set_test(self, test: str) -> None:
        if test not in PRESSED_TESTS:
            return
        if self.data.test != test:
            self.data.test = test
            self.testChanged.emit()

    @QtCore.Property(str, fset=_set_test, notify=testChanged)
    def test(self) -> str:
        """The test: "pressed" (Press / Release) or "switched" (05 S161)."""
        return self.data.test


class DirectionComparatorModel(AbstractComparatorModel):
    """Compares the state of a hat to the specified states."""

    name = "direction"

    directionsChanged = QtCore.Signal()

    def __init__(self, data: DirectionComparator) -> None:
        """Creates a new comparator instance.

        Args:
            directions: list of valid directions
        """
        super().__init__()

        self.data = data
        self._model = HatDirectionModel(self.data.directions)

    @QtCore.Property(HatDirectionModel, notify=directionsChanged)
    def model(self) -> HatDirectionModel:
        return self._model


# Each comparator's editor, by the comparator's class.
_COMPARATOR_MODELS: dict[
    type[AbstractComparator], Callable[[Any], AbstractComparatorModel]
] = {
    RangeComparator: RangeComparatorModel,
    PressedComparator: PressedComparatorModel,
    DirectionComparator: DirectionComparatorModel,
}


def comparator_model(comparator: AbstractComparator) -> AbstractComparatorModel:
    """A new editor of the comparator."""
    return _COMPARATOR_MODELS[type(comparator)](comparator)


# +---------------------------------------------------------------------------
# | Conditions
# +---------------------------------------------------------------------------


class AbstractConditionModel(QtCore.QObject):
    """One condition as the editor shows it; the condition (condition.py)
    holds the data and says what changed."""

    conditionTypeChanged = QtCore.Signal()
    comparatorChanged = QtCore.Signal()
    statesChanged = QtCore.Signal(list)

    def __init__(self, condition: ca.AbstractCondition, parent: ta.OQO = None) -> None:
        super().__init__(parent)

        self._condition = condition
        # The comparator's editor and the comparator it shows; made when
        # first shown and again when the condition's comparator is replaced.
        self._comparator_model: (
            tuple[AbstractComparator, AbstractComparatorModel] | None
        ) = None
        condition.watch(self._on_changed)

    @property
    def condition(self) -> ca.AbstractCondition:
        return self._condition

    def dispose(self) -> None:
        """The condition left the list: its editor stops following anything."""

    def _on_changed(self, what: str) -> None:
        if not shiboken6.isValid(self):
            return  # its editor is gone
        match what:
            case "states":
                self.statesChanged.emit(self.states)
                self.comparatorChanged.emit()
            case "comparator":
                self.comparatorChanged.emit()

    @QtCore.Property(bool, notify=statesChanged)
    def canSwitch(self) -> bool:
        """The editor offers Switched on (05 S161)."""
        return self._condition.can_switch()

    @QtCore.Property(bool, notify=comparatorChanged)
    def isValid(self) -> bool:
        """Returns whether or not the condition is validly specified.

        Returns:
            True if the condition is properly specified, False otherwise.
        """
        return self._condition.is_valid()

    @QtCore.Property(AbstractComparatorModel, notify=comparatorChanged)
    def comparator(self) -> AbstractComparatorModel | None:
        """Returns the current comparator instnace.

        Returns:
            Current comparator instance.
        """
        comparator = self._condition.comparator
        if comparator is None:
            return None
        if (
            self._comparator_model is None
            or self._comparator_model[0] is not comparator
        ):
            self._comparator_model = (comparator, comparator_model(comparator))
        return self._comparator_model[1]

    @QtCore.Property(str, notify=conditionTypeChanged)
    def conditionType(self) -> str:
        """Returns the name of the condition type.

        Returns:
            String representation of the condition's type.
        """
        return ConditionType.to_string(self._condition.condition_type)

    @QtCore.Property(list, notify=statesChanged)
    def states(self) -> List[str]:
        """Returns a human readable textual representation for each state.

        Returns:
            List of human readable state names.
        """
        return self._condition.state_names()


class VJoyConditionModel(AbstractConditionModel):
    """vJoy input state based condition."""

    vjoyConditionChanged = QtCore.Signal()

    def _vjoy(self) -> ca.VJoyCondition:
        return cast(ca.VJoyCondition, self._condition)

    def _get_vjoy_device_id(self) -> int:
        return self._vjoy().vjoy_id

    def _set_vjoy_device_id(self, vjoy_device_id: int) -> None:
        self._vjoy().set_vjoy_device_id(vjoy_device_id)

    def _get_vjoy_input_id(self) -> int:
        return self._vjoy().vjoy_input_id

    def _set_vjoy_input_id(self, vjoy_input_id: int) -> None:
        self._vjoy().set_vjoy_input_id(vjoy_input_id)

    def _get_vjoy_input_type(self) -> str:
        return InputType.to_string(self._vjoy().vjoy_input_type)

    def _set_vjoy_input_type(self, input_type: str) -> None:
        self._vjoy().set_vjoy_input_type(InputType.to_enum(input_type))

    vjoyDeviceId = QtCore.Property(
        int,
        fget=_get_vjoy_device_id,
        fset=_set_vjoy_device_id,
        notify=vjoyConditionChanged,
    )
    vjoyInputId = QtCore.Property(
        int,
        fget=_get_vjoy_input_id,
        fset=_set_vjoy_input_id,
        notify=vjoyConditionChanged,
    )
    vjoyInputType = QtCore.Property(
        str,
        fget=_get_vjoy_input_type,
        fset=_set_vjoy_input_type,
        notify=vjoyConditionChanged,
    )


class KeyboardConditionModel(AbstractConditionModel):
    """Keyboard state based condition."""

    @QtCore.Slot(list)
    def updateFromUserInput(self, data: List[Event]) -> None:
        cast(ca.KeyboardCondition, self._condition).set_inputs(data)


class JoystickConditionModel(AbstractConditionModel):
    """Joystick input state based condition."""

    def __init__(self, condition: ca.AbstractCondition, parent: ta.OQO = None) -> None:
        super().__init__(condition, parent)

        # The editor's names follow renames and device scans (05 S140).
        signal.deviceNamesChanged.connect(self._follow_names)

    def _follow_names(self) -> None:
        self.statesChanged.emit(self.states)

    def dispose(self) -> None:
        if shiboken6.isValid(self):
            signal.deviceNamesChanged.disconnect(self._follow_names)

    def _joystick(self) -> ca.JoystickCondition:
        return cast(ca.JoystickCondition, self._condition)

    @QtCore.Slot(list)
    def updateFromUserInput(self, data: List[Event]) -> None:
        self._joystick().set_inputs(data)

    @QtCore.Property(list, constant=True)
    def oscInputs(self) -> list[dict[str, str]]:
        """OSC's axis and button inputs for the picker, by address (as in
        the Assign Hardware list)."""
        from gremlin.osc_persist import osc_rows

        rows = sorted(
            (
                r
                for r in osc_rows().rows()
                if r.input_type in (InputType.JoystickAxis, InputType.JoystickButton)
            ),
            key=lambda r: r.label.casefold(),
        )
        kind = {InputType.JoystickAxis: "Axis", InputType.JoystickButton: "Button"}
        return [
            {"uid": r.uid, "text": f"{r.label} ({kind[r.input_type]})"} for r in rows
        ]

    @QtCore.Slot(str)
    def setOscInput(self, uid: str) -> None:
        """Picks one OSC input by its permanent id."""
        self._joystick().set_osc_input(uid)


class CurrentInputConditionModel(AbstractConditionModel):
    """Condition based on the current input state."""


class LogicalDeviceConditionModel(AbstractConditionModel):
    """Logical Device input state based condition."""

    logicalInputIdentifierChanged = QtCore.Signal()

    def _on_changed(self, what: str) -> None:
        if what == "logical-input" and shiboken6.isValid(self):
            self.logicalInputIdentifierChanged.emit()
        super()._on_changed(what)

    def _logical(self) -> ca.LogicalDeviceCondition:
        return cast(ca.LogicalDeviceCondition, self._condition)

    def _get_logical_input_identifier(self) -> InputIdentifier:
        input_type, input_id = self._logical().logical_input
        return InputIdentifier(
            LogicalDevice().device_guid, input_type, input_id, parent=self
        )

    def _set_logical_input_identifier(self, identifier: InputIdentifier) -> None:
        self._logical().set_logical_input(identifier.input_type, identifier.input_id)

    logicalInputIdentifier = QtCore.Property(
        QtCore.QObject,
        fget=_get_logical_input_identifier,
        fset=_set_logical_input_identifier,
        notify=logicalInputIdentifierChanged,
    )


# Each condition's editor, by the condition's class.
_CONDITION_MODELS: dict[type[ca.AbstractCondition], type[AbstractConditionModel]] = {
    ca.VJoyCondition: VJoyConditionModel,
    ca.KeyboardCondition: KeyboardConditionModel,
    ca.JoystickCondition: JoystickConditionModel,
    ca.CurrentInputCondition: CurrentInputConditionModel,
    ca.LogicalDeviceCondition: LogicalDeviceConditionModel,
}


def condition_model(
    condition: ca.AbstractCondition, parent: ta.OQO = None
) -> AbstractConditionModel:
    """A new editor of the condition."""
    return _CONDITION_MODELS[type(condition)](condition, parent)


# +---------------------------------------------------------------------------
# | The action
# +---------------------------------------------------------------------------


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
        # Each condition's editor, by the condition's id; kept while this
        # editor lives.
        self._condition_models: dict[int, AbstractConditionModel] = {}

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
            cond = condition_lookup[condition_type]()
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

        conditions = self._data.conditions
        removed = conditions[index] if -len(conditions) <= index else None
        del conditions[index]
        # Its editor no longer follows device names (a removed Joystick
        # condition kept logging for an unplugged stick).
        gone = self._condition_models.pop(id(removed), None)
        if gone is not None:
            gone.dispose()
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

    def _condition_model(self, cond: ca.AbstractCondition) -> AbstractConditionModel:
        found = self._condition_models.get(id(cond))
        if found is None or found.condition is not cond:
            found = condition_model(cond, self)
            self._condition_models[id(cond)] = found
        return found

    @QtCore.Property(list, notify=conditionsChanged)
    def conditions(self) -> list[AbstractConditionModel]:
        return [self._condition_model(cond) for cond in self._data.conditions]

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


model = ConditionModel
