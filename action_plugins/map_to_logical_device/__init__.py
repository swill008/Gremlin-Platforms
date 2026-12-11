# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

from __future__ import annotations

from collections.abc import Callable, Iterable
from typing import (
    List,
    cast,
    override,
)
from xml.etree import ElementTree

from action_plugins.common import RelativeAxisLoop
from gremlin import (
    event_handler,
    mode_manager,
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
from gremlin.logical_device import (
    LogicalDevice,
    resolve_logical_reference,
)
from gremlin.modules import ids, output
from gremlin.profile import Library
from gremlin.types import (
    ActionProperty,
    AxisMode,
    DataCreationMode,
    Event,
    HatDirection,
    InputType,
    PropertyType,
)


class MapToLogicalDeviceFunctor(RelativeAxisLoop, AbstractFunctor):
    _loop_name = "logical device relative axis"

    def __init__(self, instance: MapToLogicalDeviceData) -> None:
        super().__init__(instance)
        self._logical = LogicalDevice()
        self._event_listener = event_handler.EventListener()
        self._init_relative()
        # The chain of the event that started the relative loop: its sends
        # continue it (06 S94a).
        self._relative_chain: tuple = ()
        # Drives the control the uid names, by its current number; a missing
        # one does nothing (D-04-LD-FILE).
        self._identifier, _ = resolve_logical_reference(
            instance.logical_input_uid,
            instance.logical_input_type,
            instance.logical_input_id,
        )
        # The last button update turned the control on, and the ending
        # event in another mode may let it go (06 S38).
        self._release_on_end = False

    @override
    def waits_for_end(self) -> bool:
        """True while the control is held: a button on (an inverted one
        after its release) or a hat off centre (06 S38)."""
        if self._identifier is None or not self._logical.exists(self._identifier):
            return False
        input = self._logical[self._identifier]
        if isinstance(input, LogicalDevice.Button):
            return bool(self._release_on_end) and bool(input.is_pressed)
        if isinstance(input, LogicalDevice.Hat):
            centre = HatDirection.Center
            return input.direction not in (centre, centre.value)
        return False

    @override
    def __call__(
        self,
        event: Event,
        value: Value,
        properties: List[ActionProperty] = [],
    ) -> None:
        if self._identifier is None or not self._logical.exists(self._identifier):
            return
        input = self._logical[self._identifier]
        # An inverted button ends on a press (06 S38).
        if not self._should_execute(
            value,
            inverted=input.type == InputType.JoystickButton
            and self.data.button_inverted,
        ):
            return
        # The guard follows the chain the event came through (06 S94a).
        chain = getattr(event, "ld_chain", ())

        # Determine correct event values and update the logical device's
        # internal state.
        is_pressed = None
        input_value = None
        if input.type == InputType.JoystickAxis:
            if self.data.axis_mode == AxisMode.Absolute:
                input_value = value.current
                input.update(input_value)
            else:
                self._relative_chain = chain
                self._relative_input(event.value, value.current, self.data.axis_scaling)
                # Don't emit an event in relative mode.
                return

        elif input.type == InputType.JoystickButton:
            is_pressed = value.current
            if self.data.button_inverted:
                is_pressed = not is_pressed
            input.update(is_pressed)
            self._release_on_end = (
                is_pressed and ActionProperty.DisableAutoRelease not in properties
            )
        elif input.type == InputType.JoystickHat:
            input_value = value.current
            input.update(input_value)

        # Emit an event with the LogicalDevice guid and the rest of the
        # system will then take care of executing it; a loop between
        # controls is stopped by the guard (06 S94).
        mode = mode_manager.ModeManager().current.name
        self._guarded_emit(
            input,
            lambda path: Event(
                event_type=input.type,
                identifier=input.id,
                device_guid=self._logical.device_guid,
                mode=mode,
                value=input_value,
                is_pressed=is_pressed,
                raw_value=value.raw,
                ld_chain=path,
                # Made by the program: never moves a page (05 S131).
                synthetic=True,
            ),
            chain,
        )

    def _guarded_emit(
        self,
        input: LogicalDevice.Input,
        make_event: Callable[[tuple], Event],
        chain: tuple,
    ) -> bool:
        """Sends the event make_event(path) builds for the chain with this
        control added, unless the loop guard stops it."""
        from gremlin import logical_loop

        return logical_loop.guarded(
            (input.type, input.id),
            input.choice_label,
            lambda path: self._event_listener.joystick_event.emit(make_event(path)),
            chain,
        )

    def _relative_axis(self) -> LogicalDevice.Input:
        assert self._identifier is not None
        return self._logical[self._identifier]

    def _relative_read(self) -> float:
        return cast(LogicalDevice.Axis, self._relative_axis()).value

    def _relative_write(self, value: float) -> bool:
        input = self._relative_axis()
        input.update(value)
        # A loop the guard stopped ends this relative loop too (06 S94).
        mode = mode_manager.ModeManager().current.name
        return self._guarded_emit(
            input,
            lambda path: Event(
                event_type=input.type,
                identifier=input.id,
                device_guid=self._logical.device_guid,
                mode=mode,
                value=value,
                raw_value=value,
                ld_chain=path,
                synthetic=True,
            ),
            self._relative_chain,
        )


class MapToLogicalDeviceData(AbstractActionData):
    """Action propagating data to the logical device inputs."""

    version = 1
    name = "Map to Logical Device"
    tag = "map-to-logical-device"
    icon = "\uf6e7"

    functor = MapToLogicalDeviceFunctor

    properties = (ActionProperty.ActivateOnBoth,)
    input_types = (
        InputType.JoystickAxis,
        InputType.JoystickButton,
        InputType.JoystickHat,
        InputType.Keyboard,
    )

    @override
    def changes_axis_value(self) -> bool:
        # Relative mode sends a position built up from the value (S153).
        return self.axis_mode == AxisMode.Relative

    def __init__(self, behavior_type: InputType = InputType.JoystickButton) -> None:
        super().__init__(behavior_type)

        # The first control of the type; with none, number 1 and no uid.
        # Building (profile read, copies) never adds a control: only a new
        # action made in the editor does, in create() (D-04-LD-FILE).
        input_type = self._control_type(behavior_type)
        try:
            first_id = LogicalDevice().inputs_of_type([input_type])[0].id
        except (GremlinError, IndexError):
            first_id = 1

        # Model variables; setting the type or number repoints the uid.
        self._logical_input_uid: str | None = None
        self._logical_input_type = input_type
        self.logical_input_id = first_id
        self.axis_mode = AxisMode.Absolute
        self.axis_scaling = 1.0
        self.button_inverted = False

    @staticmethod
    def _control_type(behavior_type: InputType) -> InputType:
        if behavior_type == InputType.Keyboard:
            return InputType.JoystickButton
        return behavior_type

    @classmethod
    @override
    def create(
        cls, mode: DataCreationMode, behavior_type: InputType = InputType.JoystickButton
    ) -> AbstractActionData:
        # A new action in the editor gets a control to drive: the first of
        # its type, made when the Logical Device has none.
        if mode == DataCreationMode.Create:
            input_type = cls._control_type(behavior_type)
            logical = LogicalDevice()
            if not logical.inputs_of_type([input_type]):
                logical.create(input_type)
        return super().create(mode, behavior_type)

    def start_new(self, profile: object, item: object) -> None:
        """A new action added on a Logical Device control never drives that
        control: the first other one of its type, else a new one (06 S92).
        Called by Add Action only, never on load."""
        logical = LogicalDevice()
        if getattr(item, "device_id", None) != logical.device_guid:
            return
        own = (getattr(item, "input_type", None), getattr(item, "input_id", None))
        if (self.logical_input_type, self.logical_input_id) != own:
            return
        others = [
            entry
            for entry in logical.inputs_of_type([self.logical_input_type])
            if entry.id != self.logical_input_id
        ]
        target = others[0] if others else logical.create(self.logical_input_type)
        self.logical_input_id = target.id

    @property
    def logical_input_type(self) -> InputType:
        return self._logical_input_type

    @logical_input_type.setter
    def logical_input_type(self, value: InputType) -> None:
        self._logical_input_type = value
        self._repoint_uid()

    @property
    def logical_input_id(self) -> int:
        return self._logical_input_id

    @logical_input_id.setter
    def logical_input_id(self, value: int) -> None:
        self._logical_input_id = value
        self._repoint_uid()

    @property
    def logical_input_uid(self) -> str | None:
        """Permanent id of the control this action drives (None: unknown)."""
        return self._logical_input_uid

    def _repoint_uid(self) -> None:
        if hasattr(self, "_logical_input_id"):
            self._logical_input_uid = LogicalDevice().uid_of(
                self._logical_input_type, int(self._logical_input_id)
            )

    @property
    def logical_missing(self) -> bool:
        """The saved control isn't on the Logical Device (D-04-LD-FILE)."""
        identifier, _ = resolve_logical_reference(
            self._logical_input_uid, self._logical_input_type, self._logical_input_id
        )
        return identifier is None

    @override
    def references(self) -> Iterable[references.Reference]:
        target = references.input_ref(
            ids.LOGICAL_DEVICE, self.logical_input_type, self.logical_input_id
        )
        missing = output.logical_cant_send_text(self)
        return (
            references.Reference(
                "sends-output", target, not_found=bool(missing), why=missing or ""
            ),
        )

    @override
    def _from_xml(self, node: ElementTree.Element, library: Library) -> None:
        self._id = util.read_action_id(node)
        saved_id = util.read_property(node, "logical-input-id", PropertyType.Int)
        saved_type = util.read_property(
            node, "logical-input-type", PropertyType.InputType
        )
        saved_uid = util.read_property(
            node, "logical-input-uid", PropertyType.String, ""
        )
        identifier, uid = resolve_logical_reference(saved_uid, saved_type, saved_id)
        if identifier is not None:
            saved_type, saved_id = identifier.type, identifier.id
        self._logical_input_type = saved_type
        self._logical_input_id = saved_id
        self._logical_input_uid = uid
        if self.logical_input_type == InputType.JoystickAxis:
            self.axis_mode = util.read_property(
                node, "axis-mode", PropertyType.AxisMode
            )
            self.axis_scaling = util.read_property(
                node, "axis-scaling", PropertyType.Float
            )
        if self.logical_input_type == InputType.JoystickButton:
            self.button_inverted = util.read_property(
                node, "button-inverted", PropertyType.Bool
            )

    @override
    def _to_xml(self) -> ElementTree.Element:
        node = util.create_action_node(MapToLogicalDeviceData.tag, self._id)
        node.append(
            util.create_property_node(
                "logical-input-id", self.logical_input_id, PropertyType.Int
            )
        )
        node.append(
            util.create_property_node(
                "logical-input-type", self.logical_input_type, PropertyType.InputType
            )
        )
        if self._logical_input_uid:
            node.append(
                util.create_property_node(
                    "logical-input-uid", self._logical_input_uid, PropertyType.String
                )
            )
        if self.logical_input_type == InputType.JoystickAxis:
            node.append(
                util.create_property_node(
                    "axis-mode", self.axis_mode, PropertyType.AxisMode
                )
            )
            node.append(
                util.create_property_node(
                    "axis-scaling", self.axis_scaling, PropertyType.Float
                )
            )
        if self.logical_input_type == InputType.JoystickButton:
            node.append(
                util.create_property_node(
                    "button-inverted", self.button_inverted, PropertyType.Bool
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
        self.logical_input_type = new_behavior


create = MapToLogicalDeviceData
