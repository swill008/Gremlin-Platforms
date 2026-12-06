# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

from __future__ import annotations

import logging
import uuid
from abc import (
    ABCMeta,
    abstractmethod,
)
from typing import (
    Any,
    Iterable,
    List,
    Optional,
    cast,
    override,
)
from xml.etree import ElementTree

from PySide6 import (
    QtCore,
)

import gremlin.ui.type_aliases as ta
from action_plugins.condition.comparator import (
    AbstractComparator,
    AbstractComparatorModel,
    DirectionComparator,
    PressedComparator,
    RangeComparator,
)
from gremlin import (
    common,
    error,
    trace,
    util,
)
from gremlin import references as refs
from gremlin.base_classes import Value
from gremlin.edits import EditNoted, note_edit
from gremlin.input_cache import (
    DeviceDatabase,
    Joystick,
)
from gremlin.keyboard import key_from_code
from gremlin.logical_device import LogicalDevice
from gremlin.modules import ids, inputs, output
from gremlin.signal import signal
from gremlin.types import (
    ConditionType,
    Event,
    HatDirection,
    InputType,
    PropertyType,
)
from gremlin.ui.device import InputIdentifier

QML_IMPORT_NAME = "Gremlin.ActionPlugins"
QML_IMPORT_MAJOR_VERSION = 1


class AbstractState(metaclass=ABCMeta):
    """Represents a state against which a comparator can be evaluated.

    Stores the information erquired to evaluate the state's value as well
    as obtaining a human readable representation of the state.
    """

    @abstractmethod
    def get(self, value: Value) -> float | bool | HatDirection:
        """Returns the current value of the state.

        Args:
            value: Value of the input event being evaluated.

        Returns:
            Current value of the state.
        """
        pass

    @abstractmethod
    def display_name(self) -> str:
        """Returns a human readable representation of the state.

        Returns:
            Human readable representation of the state.
        """
        pass

    def get_switched(self) -> bool:
        """The input's on/off ("Switched on", 02 S41a); off for inputs
        without one."""
        return False

    def short_name(self) -> str:
        """The input's name without its device, for trace lines."""
        return self.display_name()


class AbstractCondition(EditNoted, QtCore.QObject):
    """Base class of all individual condition representations."""

    conditionTypeChanged = QtCore.Signal()
    comparatorChanged = QtCore.Signal()
    statesChanged = QtCore.Signal(list)

    def __init__(self, parent: ta.OQO = None) -> None:
        """Creates a new AbstractCondition instance."""
        super().__init__(parent)

        # Specific condition type needed for QT side of things. Every
        # subclass constructor sets this to the correct value.
        self._condition_type: ConditionType = ConditionType.CurrentInput
        # Comparator object implementing the condition and the accompanying
        # UI model.
        self._comparator: Optional[AbstractComparator] = None
        self._comparator_ui: Optional[AbstractComparatorModel] = None
        # States whose values will be compared within the comparator.
        self._states: List[AbstractState] = []

    def __call__(self, value: Value) -> bool:
        """Evaluates the truth state of the condition.

        Args:
            value: Value of the input event being evaluated.

        Returns:
            True if the condition is fulfilled, False otherwise.
        """
        if self._comparator is not None:
            if self._reads_switched():
                states = [s.get_switched() for s in self._states]
            else:
                states = [s.get(value) for s in self._states]
            return self._comparator(value, states)
        return False

    def can_switch(self) -> bool:
        """Whether this test may read Switched on: stick buttons and keys
        only (05 S161). Subclasses that can say so."""
        return False

    def _reads_switched(self) -> bool:
        return (
            isinstance(self._comparator, PressedComparator)
            and self._comparator.test == "switched"
            and self.can_switch()
        )

    def tested_names(self) -> list[str]:
        """The tested inputs' names without devices (trace lines, 05 S160)."""
        return [s.short_name() for s in self._states]

    @QtCore.Property(bool, notify=statesChanged)
    def canSwitch(self) -> bool:
        """The editor offers Switched on (05 S161)."""
        return self.can_switch()

    def from_xml(self, node: ElementTree.Element) -> None:
        """Populates the object with data from an XML node.

        Args:
            node: The XML node to parse for data.
        """
        raise error.MissingImplementationError(
            "AbstractCondition.from_xmT not implemented in subclass."
        )

    def to_xml(self) -> ElementTree.Element:
        """Returns an XML node containing the object's data.

        Returns:
            XML node containing the object's data.
        """
        raise error.MissingImplementationError(
            "AbstractCondition.to_xml not implemented in subclass."
        )

    def references(self) -> Iterable[refs.Reference]:
        """What this condition checks (gremlin.references); () when only
        the binding's own input. Every condition type declares its own."""
        raise error.MissingImplementationError(
            "AbstractCondition.references not implemented in subclass."
        )

    def is_valid(self) -> bool:
        """Returns whether or not a condition is validly specified.

        Returns:
            True if the condition is properly specified, False otherwise.
        """
        if self._condition_type == ConditionType.CurrentInput:
            return True
        else:
            # TODO: Ensure condition type and comparator are compatible.
            return (self._comparator is not None) and (len(self._states) > 0)

    @QtCore.Property(bool, notify=comparatorChanged)
    def isValid(self) -> bool:
        """Returns whether or not the condition is validly specified.

        Returns:
            True if the condition is properly specified, False otherwise.
        """
        return self.is_valid()

    @QtCore.Property(AbstractComparatorModel, notify=comparatorChanged)
    def comparator(self) -> AbstractComparatorModel | None:
        """Returns the current comparator instnace.

        Returns:
            Current comparator instance.
        """
        return self._comparator_ui

    @QtCore.Property(str, notify=conditionTypeChanged)
    def conditionType(self) -> str:
        """Returns the name of the condition type.

        Returns:
            String representation of the condition's type.
        """
        return ConditionType.to_string(self._condition_type)

    @QtCore.Property(list, notify=statesChanged)
    def states(self) -> List[str]:
        """Returns a human readable textual representation for each state.

        Returns:
            List of human readable state names.
        """
        return [s.display_name() for s in self._states]

    def set_input_type(self, input_type: InputType) -> None:
        """Sets the InputType of the input the condition is triggered within.

        This method forwards the change to each condition such that they can
        decide what, if any, change is needed.

        Args:
            input_type: New type of input the condition is based on.
        """
        self._update_comparator_if_needed(input_type)

    def _update_comparator_if_needed(self, input_type: InputType) -> None:
        """Updates the comparator if the current one is not adequate.

        Args:
            input_type: The InputType the comparator should support.
        """
        raise error.GremlinError(
            "AbstractCondition::_update_comparator_if_needed implementation missing."
        )

    def _comparator_from_xml(self, node: ElementTree.Element) -> None:
        """Creates the comparator from XML data.

        Args:
            node: The XML node to parse for data.
        """
        comp_node = node.find("comparator")
        if comp_node is None:
            raise error.ProfileError(
                "ConditionAction: Missing comparator node in condition XML."
            )
        comparator_type = util.read_property(
            comp_node, "comparator-type", PropertyType.String
        )
        if comparator_type == "pressed":
            self._comparator = PressedComparator()
        elif comparator_type == "range":
            self._comparator = RangeComparator()
        elif comparator_type == "direction":
            self._comparator = DirectionComparator()
        else:
            raise error.ProfileError(
                "ConditionAction: Unable to create comparator of type "
                f'"{comparator_type}".'
            )
        self._comparator.from_xml(comp_node)
        self._comparator_ui = self._comparator.model(self._comparator)

    def _create_condition_node(self) -> ElementTree.Element:
        """Creates the base condition XML node with comparator contents.

        Returns:
            Condition XML node for the uderlying type.
        """
        if self._comparator is None:
            raise error.GremlinError(
                "ConditionAction: Cannot serialize condition without comparator."
            )

        node = util.create_node_from_data(
            "condition",
            [
                (
                    "condition-type",
                    ConditionType.to_string(self._condition_type),
                    PropertyType.String,
                )
            ],
        )
        node.append(self._comparator.to_xml())
        return node

    def _create_comparator(self, input_type: InputType) -> None:
        """Creates the comparator based on the type of input.

        Args:
            input_type: Type of input the comparator is meant for.
        """
        comparator_map = {
            InputType.JoystickAxis: RangeComparator,
            InputType.JoystickButton: PressedComparator,
            InputType.JoystickHat: DirectionComparator,
            InputType.Keyboard: PressedComparator,
        }

        if not isinstance(self._comparator, comparator_map[input_type]):
            self._comparator = comparator_map[input_type]()
            self._comparator_ui = self._comparator.model(self._comparator)
            self.comparatorChanged.emit()

    def _update_states(self, state_list: List[AbstractState]) -> None:
        """Updates the list of states used by the condition.

        Args:
            state_list: New list of states to use.
        """
        if set(state_list) != set(self._states):
            self._states = state_list
            self.statesChanged.emit(self.states)
            self.comparatorChanged.emit()

    def swap_uuid(self, old_uuid: uuid.UUID, new_uuid: uuid.UUID) -> bool:
        """Swaps occurrences of the old UUID with the new one for this condition."""
        return False


@ta.QmlElement
class VJoyCondition(AbstractCondition):
    """vJoy input state based condition."""

    vjoyConditionChanged = QtCore.Signal()

    class State(AbstractState):
        def __init__(self, vjoy_id: int, input_type: InputType, input_id: int) -> None:
            self.vjoy_id = vjoy_id
            self.input_type = input_type
            self.input_id = input_id

        def get(self, value: Value) -> bool | float | HatDirection:
            # Read through the vJoy output module: an unclaimed output reads
            # as neutral.
            match self.input_type:
                case InputType.JoystickAxis:
                    return output.vjoy_value(self.vjoy_id, "axis", self.input_id)
                case InputType.JoystickButton:
                    return output.vjoy_value(self.vjoy_id, "button", self.input_id)
                case InputType.JoystickHat:
                    return output.vjoy_value(self.vjoy_id, "hat", self.input_id)
                case _:
                    raise error.GremlinError(
                        f"ConditionAction: Invalid InputType {self.input_type} "
                        "in VJoyCondition."
                    )

        def display_name(self) -> str:
            vjoy_name = output.vjoy_module_name(self.vjoy_id) or f"vJoy {self.vjoy_id}"
            match self.input_type:
                case InputType.JoystickAxis:
                    return f"{vjoy_name} - Axis: {self.input_id}"
                case InputType.JoystickButton:
                    return f"{vjoy_name} - Button: {self.input_id}"
                case InputType.JoystickHat:
                    return f"{vjoy_name} - Hat: {self.input_id}"
                case _:
                    raise error.GremlinError(
                        f"ConditionAction: Invalid InputType {self.input_type} "
                        "in VJoyCondition."
                    )

    def __init__(self, parent: ta.OQO = None) -> None:
        super().__init__(parent)

        self._states = [self.State(1, InputType.JoystickButton, 1)]
        self._condition_type = ConditionType.VJoy
        self._create_comparator(self._states[0].input_type)

    def start_on(self, vjoy_id: int, input_type: InputType, input_id: int) -> None:
        """A new condition starts on this output (05 S113)."""
        self._create_comparator(input_type)
        self._states = [self.State(int(vjoy_id), input_type, int(input_id))]

    def references(self) -> Iterable[refs.Reference]:
        found = []
        for state in cast(list[VJoyCondition.State], self._states):
            target = refs.vjoy(state.vjoy_id, state.input_type, state.input_id)
            words = f"vJoy {state.vjoy_id} " + refs.input_label(
                state.input_type, state.input_id
            )
            found.append(refs.Reference("checks-output", target, words))
        return found

    def from_xml(self, node: ElementTree.Element) -> None:
        self._comparator_from_xml(node)
        self._states = [
            self.State(
                util.read_property(node, "vjoy-id", PropertyType.Int),
                util.read_property(node, "input-type", PropertyType.InputType),
                util.read_property(node, "input-id", PropertyType.Int),
            )
        ]

    def to_xml(self) -> ElementTree.Element[str]:
        node = self._create_condition_node()
        util.append_property_nodes(
            node,
            [
                ("vjoy-id", self._states[0].vjoy_id, PropertyType.Int),
                ("input-type", self._states[0].input_type, PropertyType.InputType),
                ("input-id", self._states[0].input_id, PropertyType.Int),
            ],
        )
        return node

    def _update_comparator_if_needed(self, input_type: InputType) -> None:
        pass

    def _get_vjoy_device_id(self) -> int:
        return self._states[0].vjoy_id

    def _set_vjoy_device_id(self, vjoy_device_id: int) -> None:
        if vjoy_device_id != self._states[0].vjoy_id:
            self._create_comparator(self._states[0].input_type)
            self._update_states(
                [
                    self.State(
                        vjoy_device_id,
                        self._states[0].input_type,
                        self._states[0].input_id,
                    )
                ]
            )

    def _get_vjoy_input_id(self) -> int:
        return self._states[0].input_id

    def _set_vjoy_input_id(self, vjoy_input_id: int) -> None:
        if vjoy_input_id != self._states[0].input_id:
            self._update_states(
                [
                    self.State(
                        self._states[0].vjoy_id,
                        self._states[0].input_type,
                        vjoy_input_id,
                    )
                ]
            )

    def _get_vjoy_input_type(self) -> str:
        return InputType.to_string(self._states[0].input_type)

    def _set_vjoy_input_type(self, input_type: str) -> None:
        input_type_tmp = InputType.to_enum(input_type)
        if input_type_tmp != self._states[0].input_type:
            self._create_comparator(input_type_tmp)
            self._update_states(
                [
                    self.State(
                        self._states[0].vjoy_id,
                        input_type_tmp,
                        self._states[0].input_id,
                    )
                ]
            )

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


@ta.QmlElement
class KeyboardCondition(AbstractCondition):
    """Keyboard state based condition.

    The condition can contain a sequence of keys which will be treated as one
    for the purpose of determining truth value.
    """

    class State(AbstractState):
        def __init__(self, scan_code: int, is_extended: bool) -> None:
            self.key = key_from_code(scan_code, is_extended)

        def get(self, value: Value) -> bool:
            return inputs.key_pressed(self.key)

        def get_switched(self) -> bool:
            return inputs.key_switched_on(self.key)

        def display_name(self) -> str:
            return self.key.name

    def __init__(self, parent: ta.OQO = None) -> None:
        """Creates a new instance."""
        super().__init__(parent)

        self._condition_type = ConditionType.Keyboard

    def can_switch(self) -> bool:
        return True

    def references(self) -> Iterable[refs.Reference]:
        return [
            refs.Reference("checks-input", refs.keyboard(state.key), state.key.name)
            for state in cast(list[KeyboardCondition.State], self._states)
        ]

    def from_xml(self, node: ElementTree.Element) -> None:
        """Populates the object with data from an XML node.

        Args:
            node: the XML node to parse for data
        """
        self._comparator_from_xml(node)
        for item_node in node.findall("input"):
            self._states.append(
                self.State(
                    util.read_property(item_node, "scan-code", PropertyType.Int),
                    util.read_property(item_node, "is-extended", PropertyType.Bool),
                )
            )

    def to_xml(self) -> ElementTree.Element:
        """Returns an XML node containing the objects data.

        Returns:
            XML node containing the object's data
        """
        node = self._create_condition_node()
        for state in self._states:
            node.append(
                util.create_node_from_data(
                    "input",
                    [
                        ("scan-code", state.key.scan_code, PropertyType.Int),
                        ("is-extended", state.key.is_extended, PropertyType.Bool),
                    ],
                )
            )
        return node

    @QtCore.Slot(list)
    def updateFromUserInput(self, data: List[Event]) -> None:
        # Esc held: the listener sends no inputs; keep the current condition.
        if not data:
            return
        # Verify the comparator type is still adequate and modify / warn as
        # needed. First determine the correct type and then check if changes
        # are needed.
        for evt in data:
            if evt.event_type != InputType.Keyboard:
                raise error.GremlinError(
                    f"ConditionAction: Invalid InputType {evt.event_type} in "
                    "KeyboardCondition."
                )

        # If we have no comparator, create a default one.
        if self._comparator is None:
            self._create_comparator(InputType.Keyboard)

        self._update_states(
            [self.State(evt.identifier[0], evt.identifier[1]) for evt in data]
        )

    def _update_comparator_if_needed(self, input_type: InputType) -> None:
        pass


class MissingOscInput(error.GremlinError):
    """A condition's OSC input is gone. Not logged when made: get() logs
    it, at most 10 times per input per Run (E8, D-09-OSC-TRACE)."""

    def __init__(self, value: str) -> None:
        Exception.__init__(self, value)
        self.value = value


@ta.QmlElement
class JoystickCondition(AbstractCondition):
    """Joystick input state based condition.

    This condition is based on the state of a joystick axis, button, or hat.
    """

    class State(AbstractState):
        def __init__(
            self,
            device_uuid: uuid.UUID,
            input_type: InputType,
            input_id: int,
            osc_uid: str | None = None,
        ) -> None:
            self.device_uuid: uuid.UUID
            self.input_type = input_type
            self.input_id = input_id
            # An OSC input is kept by its permanent id (09 S159); type and
            # number are its current ones.
            self.osc_uid: str | None = None
            if device_uuid == ids.OSC:
                from gremlin.osc_persist import resolve_osc_reference

                ident, self.osc_uid = resolve_osc_reference(
                    osc_uid or None, input_type, input_id
                )
                if ident is not None:
                    self.input_type, self.input_id = ident[0], int(ident[1])
            self.joystick = None
            self.initialize_for_uuid(device_uuid)

        def _refresh_osc(self) -> bool:
            """An OSC input's current type and number from its uid; False
            when OSC's file no longer has it."""
            if self.device_uuid != ids.OSC or not self.osc_uid:
                return self.device_uuid != ids.OSC
            from gremlin.osc_persist import osc_rows

            ident = osc_rows().identifier_of_uid(self.osc_uid)
            if ident is None:
                return False
            self.input_type, self.input_id = ident[0], int(ident[1])
            return True

        def initialize_for_uuid(self, device_uuid: uuid.UUID) -> None:
            # Cleared first: a new device that isn't connected otherwise
            # kept the old stick, which was then shown and read.
            self.joystick = None
            try:
                self.joystick = Joystick()[device_uuid]
            except error.GremlinError:
                pass
            self.device_uuid = device_uuid
            self.device_lookup = DeviceDatabase().get_mapping_by_uuid(device_uuid)

        def _find_joystick(self) -> None:
            """Looks the stick up again while it is missing: one plugged in
            after the profile loaded used to fail every press until reload."""
            if self.joystick is None:
                try:
                    self.joystick = Joystick()[self.device_uuid]
                except error.GremlinError:
                    return
                if self.device_lookup is None:
                    self.device_lookup = DeviceDatabase().get_mapping_by_uuid(
                        self.device_uuid
                    )

        def get(self, value: Value) -> bool | float | HatDirection:
            self._find_joystick()
            if self.joystick is None:
                raise error.GremlinError(
                    f"ConditionAction: Joystick with UUID {self.device_uuid} "
                    "not present."
                )
            if not self._refresh_osc():
                # Bounded log and a trace line; no traceback per press (E8).
                uid = self.osc_uid
                trace.log_limited(
                    "system",
                    f"condition-osc {uid}",
                    logging.WARNING,
                    f"Condition: OSC input {uid} is missing; the condition "
                    "runs neither branch.",
                )
                trace.osc(
                    "inputs",
                    f"condition: OSC input {uid} is missing (no branch runs)",
                    blocked=True,
                    warning=True,
                    key=f"condition {uid}",
                )
                raise MissingOscInput(f"ConditionAction: OSC input {uid} not present.")
            # Through the input modules: an unclaimed input reads as neutral.
            guid, ident = self.device_uuid, self.input_id
            match self.input_type:
                case InputType.JoystickAxis:
                    return inputs.axis_value(guid, ident)
                case InputType.JoystickButton:
                    return inputs.button_pressed(guid, ident)
                case InputType.JoystickHat:
                    return inputs.hat_direction(guid, ident)
                case _:
                    raise error.GremlinError(
                        f"ConditionAction: Invalid InputType {self.input_type} "
                        "in JoystickCondition."
                    )

        def get_switched(self) -> bool:
            if self.input_type != InputType.JoystickButton:
                return False
            if self.device_uuid == ids.OSC:
                return False
            return inputs.button_switched_on(self.device_uuid, self.input_id)

        def short_name(self) -> str:
            if self.device_uuid == ids.OSC:
                return self.display_name()
            self._find_joystick()
            if self.device_lookup:
                return self.device_lookup.input_name((self.input_type, self.input_id))
            return common.input_to_ui_string(self.input_type, self.input_id)

        def display_name(self) -> str:
            self._find_joystick()
            if self.device_uuid == ids.OSC:
                from gremlin.osc_persist import osc_rows

                row = osc_rows().by_uid(self.osc_uid) if self.osc_uid else None
                return f"OSC - {row.label if row else 'Missing input'}"
            input_name = common.input_to_ui_string(self.input_type, self.input_id)
            if self.device_lookup:
                input_name = self.device_lookup.input_name(
                    (self.input_type, self.input_id)
                )
            # The shown name (alias, twin name); for an unplugged stick the
            # name the profile stored (05 S146).
            from gremlin.ui import device_names

            name = device_names.shown_name(self.device_uuid)
            return f"{name or 'Unknown Joystick'} - {input_name}"

        def is_connected(self) -> bool:
            """The stick is plugged in now; an OSC input always counts as
            there (its own missing case is E8, MissingOscInput)."""
            if self.device_uuid == ids.OSC:
                return True
            from gremlin.modules import hardware

            return hardware.device_connected(self.device_uuid)

    def __init__(self, parent: ta.OQO = None) -> None:
        """Creates a new instance."""
        super().__init__(parent)

        self._condition_type = ConditionType.Joystick
        # The editor's names follow renames and device scans (05 S140).
        signal.deviceNamesChanged.connect(self._follow_names)

    def _follow_names(self) -> None:
        self.statesChanged.emit(self.states)

    def can_switch(self) -> bool:
        """Stick buttons only: not OSC, axes or hats (05 S161)."""
        states = cast(list[JoystickCondition.State], self._states)
        return bool(states) and all(
            s.input_type == InputType.JoystickButton and s.device_uuid != ids.OSC
            for s in states
        )

    def __call__(self, value: Value) -> bool:
        # A check on an unplugged stick counts as false, whatever it checks
        # (05 S146); its value is still read through the input module.
        if not all(
            cast(JoystickCondition.State, s).is_connected() for s in self._states
        ):
            return False
        return super().__call__(value)

    def references(self) -> Iterable[refs.Reference]:
        found = []
        for state in cast(list[JoystickCondition.State], self._states):
            target = refs.input_ref(
                state.device_uuid, state.input_type, state.input_id
            )
            words = f"{refs.device_name(state.device_uuid)} " + refs.input_label(
                state.input_type, state.input_id
            )
            found.append(refs.Reference("checks-input", target, words))
        return found

    def from_xml(self, node: ElementTree.Element) -> None:
        """Populates the object with data from an XML node.

        Args:
            node: The XML node to parse for data.
        """
        self._comparator_from_xml(node)
        for entry in node.findall("input"):
            self._states.append(
                self.State(
                    util.read_property(entry, "device-guid", PropertyType.UUID),
                    util.read_property(entry, "input-type", PropertyType.InputType),
                    util.read_property(entry, "input-id", PropertyType.Int),
                    util.read_property(entry, "osc-uid", PropertyType.String, "")
                    or None,
                )
            )

    def to_xml(self) -> ElementTree.Element:
        """Returns an XML node containing the objects data.

        Returns:
            XML node containing the object's data.
        """
        node = self._create_condition_node()
        for state in self._states:
            properties = [
                ("device-guid", state.device_uuid, PropertyType.UUID),
                ("input-type", state.input_type, PropertyType.InputType),
                ("input-id", state.input_id, PropertyType.Int),
            ]
            osc_uid = getattr(state, "osc_uid", None)
            if osc_uid:
                properties.append(("osc-uid", osc_uid, PropertyType.String))
            node.append(util.create_node_from_data("input", properties))
        return node

    @QtCore.Slot(list)
    def updateFromUserInput(self, data: List[Event]) -> None:
        # Esc held: the listener sends no inputs; keep the current condition.
        if not data:
            return
        # Verify the comparator type is still adequate and modify / warn as
        # needed. First determine the correct type and then check if changes
        # are needed.
        input_types = [evt.event_type for evt in data]
        if len(set(input_types)) > 1:
            # Should never happen for a condition to make sense
            raise error.GremlinError(
                "ConditionAction: Multiple InputType types present in a "
                "single condition."
            )

        # Create a new comparator based on the input type if needed.
        self._create_comparator(input_types[0])

        # Create state objects and update.
        self._update_states(
            [
                self.State(evt.device_guid, evt.event_type, evt.identifier)
                for evt in data
            ]
        )

    def _update_comparator_if_needed(self, input_type: InputType) -> None:
        # No need to change the comparator as we don't rely on the input's
        # type for condition checks.
        pass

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
        from gremlin.osc_persist import osc_rows

        ident = osc_rows().identifier_of_uid(uid)
        if ident is None:
            return
        self._create_comparator(ident[0])
        self._update_states([self.State(ids.OSC, ident[0], int(ident[1]), uid)])

    @override
    def swap_uuid(self, old_uuid: uuid.UUID, new_uuid: uuid.UUID) -> bool:
        performed_swap = False
        for state in self._states:
            if state.device_uuid == old_uuid:
                state.initialize_for_uuid(new_uuid)
                performed_swap = True
        return performed_swap


@ta.QmlElement
class CurrentInputCondition(AbstractCondition):
    """Condition based on the current input state."""

    class State(AbstractState):
        def __init__(self) -> None:
            pass

        def get(self, value: Value) -> float | bool | HatDirection:
            return value.current

        def display_name(self) -> str:
            return "Current Input"

    def __init__(self, parent: ta.OQO = None) -> None:
        super().__init__(parent)

        self._condition_type = ConditionType.CurrentInput
        self._states = [self.State()]

    def references(self) -> Iterable[refs.Reference]:
        return ()  # checks the binding's own input, which Search finds anyway

    def from_xml(self, node: ElementTree.Element) -> None:
        self._comparator_from_xml(node)

    def to_xml(self) -> ElementTree.Element:
        return self._create_condition_node()

    def _update_comparator_if_needed(self, input_type: InputType) -> None:
        # Create a new comparator as the InputType of the selected input
        # itself changed, i.e. axis treated as button. Thus a different
        # comparator is required.
        self._create_comparator(input_type)


@ta.QmlElement
class LogicalDeviceCondition(AbstractCondition):
    """Logical Device input state based condition."""

    logicalInputIdentifierChanged = QtCore.Signal()

    class State(AbstractState):
        def __init__(
            self, input_type: InputType, input_id: int, uid: str | None = None
        ) -> None:
            # The uid names the control; type and number are its current
            # ones. A uid the Logical Device lacks is missing (D-04-LD-FILE).
            from action_plugins.map_to_logical_device import (
                resolve_logical_reference,
            )

            identifier, self.uid = resolve_logical_reference(
                uid, input_type, input_id
            )
            if identifier is not None:
                input_type, input_id = identifier.type, identifier.id
            self.input_type = input_type
            self.input_id = input_id
            self.input = (
                LogicalDevice()[identifier] if identifier is not None else None
            )

        @property
        def missing(self) -> bool:
            return self.input is None

        def get(self, value: Value) -> float | bool | HatDirection:
            if self.input is None:
                raise error.GremlinError(
                    "LogicalDeviceCondition: the control is missing."
                )
            match self.input_type:
                case InputType.JoystickAxis:
                    return self.input.value
                case InputType.JoystickButton:
                    return self.input.is_pressed
                case InputType.JoystickHat:
                    return self.input.direction
                case _:
                    raise error.GremlinError(
                        f"ConditionAction: Invalid InputType {self.input_type} "
                        "in LogicalDeviceCondition."
                    )

        def display_name(self) -> str:
            if self.input is None:
                return "(missing)"
            return self.input.label

    def __init__(self, parent: ta.OQO = None) -> None:
        super().__init__(parent)

        self._condition_type = ConditionType.LogicalDevice
        # An empty Logical Device leaves it with no control (from_xml sets
        # one); the editor asks for a control first (06 Q15).
        controls = LogicalDevice().inputs_of_type()
        if controls:
            self._states = [self.State(controls[0].type, controls[0].id)]
            self._create_comparator(self._states[0].input_type)

    def __call__(self, value: Value) -> bool:
        # A missing control never fulfils the condition.
        if any(cast(LogicalDeviceCondition.State, s).missing for s in self._states):
            return False
        return super().__call__(value)

    def references(self) -> Iterable[refs.Reference]:
        found = []
        for state in cast(list[LogicalDeviceCondition.State], self._states):
            target = refs.input_ref(
                ids.LOGICAL_DEVICE, state.input_type, state.input_id
            )
            words = "Logical Device " + refs.input_label(
                state.input_type, state.input_id
            )
            why = ""
            if state.missing:
                label = output.logical_control_label(state.input_type, state.input_id)
                why = f"Logical Device {label} is not Found."
            found.append(
                refs.Reference("checks-input", target, words, state.missing, why=why)
            )
        return found

    def from_xml(self, node: ElementTree.Element) -> None:
        self._comparator_from_xml(node)
        self._states = [
            self.State(
                util.read_property(node, "input-type", PropertyType.InputType),
                util.read_property(node, "input-id", PropertyType.Int),
                util.read_property(node, "uid", PropertyType.String, ""),
            )
        ]

    def to_xml(self) -> ElementTree.Element[str]:
        node = self._create_condition_node()
        state = cast(LogicalDeviceCondition.State, self._states[0])
        properties: list[tuple[str, Any, PropertyType]] = [
            ("input-type", state.input_type, PropertyType.InputType),
            ("input-id", state.input_id, PropertyType.Int),
        ]
        if state.uid:
            properties.append(("uid", state.uid, PropertyType.String))
        util.append_property_nodes(node, properties)
        return node

    def _update_comparator_if_needed(self, input_type: InputType) -> None:
        pass

    def _get_logical_input_identifier(self) -> InputIdentifier:
        return InputIdentifier(
            LogicalDevice().device_guid,
            self._states[0].input_type,
            self._states[0].input_id,
            parent=self,
        )

    def _set_logical_input_identifier(self, identifier: InputIdentifier) -> None:
        if (identifier.input_type != self._states[0].input_type) or (
            identifier.input_id != self._states[0].input_id
        ):
            self._states[0] = self.State(identifier.input_type, identifier.input_id)
            note_edit()
            self.logicalInputIdentifierChanged.emit()
            self._create_comparator(self._states[0].input_type)

    logicalInputIdentifier = QtCore.Property(
        InputIdentifier,
        fget=_get_logical_input_identifier,
        fset=_set_logical_input_identifier,
        notify=logicalInputIdentifierChanged,
    )
