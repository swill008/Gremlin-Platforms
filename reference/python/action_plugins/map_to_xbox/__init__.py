# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

from __future__ import annotations

import logging
from collections.abc import Iterable
from typing import TYPE_CHECKING, List, override
from xml.etree import ElementTree

from gremlin import references, util
from gremlin.base_classes import (
    AbstractActionData,
    AbstractFunctor,
    UserFeedback,
    Value,
)
from gremlin.modules import output
from gremlin.modules.output import XboxError, XboxTarget
from gremlin.profile import Library
from gremlin.types import (
    ActionProperty,
    Event,
    HatDirection,
    InputType,
    PropertyType,
)

if TYPE_CHECKING:
    pass

_LOG = logging.getLogger("event")


def _default_target(behavior: InputType) -> XboxTarget:
    if behavior == InputType.JoystickAxis:
        return XboxTarget.LEFT_STICK_X
    if behavior == InputType.JoystickHat:
        return XboxTarget.DPAD
    return XboxTarget.A


TRIGGER_FULL = "full"
TRIGGER_UPPER = "upper"


def _is_pressed(current: object) -> bool:
    """A hat is pressed when it is off center.

    A centered hat is (0, 0), which bool() calls true.
    """
    if isinstance(current, HatDirection):
        return current != HatDirection.Center
    if isinstance(current, tuple):
        return any(part != 0 for part in current)
    return bool(current)


def _trigger_value(current: object, trigger_range: str) -> float:
    """Axis value for a trigger. Upper half: rest at 0 is 0% and +1 is 100%.
    A button, key or hat: pressed is a full pull, released none (it used to
    rest at 50%, its False read as the axis middle)."""
    if isinstance(current, (bool, HatDirection, tuple)):
        return 1.0 if _is_pressed(current) else -1.0
    if trigger_range == TRIGGER_UPPER:
        return util.clamp(float(current), 0.0, 1.0) * 2.0 - 1.0
    return float(current)


def _stick_value(current: object, target: XboxTarget) -> float:
    """Stick position. A hat moves it in the hat's direction: on an X target
    left -1 / right +1, on a Y target up +1 / down -1 (it used to fail)."""
    hat = current.value if isinstance(current, HatDirection) else current
    if isinstance(hat, tuple) and len(hat) == 2:
        x, y = hat
        is_y = target in (XboxTarget.LEFT_STICK_Y, XboxTarget.RIGHT_STICK_Y)
        return float(y if is_y else x)
    return float(current)  # type: ignore[arg-type]


# The Xbox controls an input can drive: an axis moves sticks and triggers; a
# button or key presses buttons and pulls triggers; a hat drives the D-pad,
# its directions and sticks.
_KINDS_FOR_INPUT = {
    InputType.JoystickAxis: {"stick", "trigger"},
    InputType.JoystickButton: {"button", "trigger"},
    InputType.Keyboard: {"button", "trigger"},
    InputType.JoystickHat: {"hat", "button", "stick"},
}


def targets_for(behavior: InputType) -> list[XboxTarget]:
    """The Xbox controls that make sense for this input."""
    kinds = _KINDS_FOR_INPUT.get(behavior)
    return [t for t in XboxTarget if kinds is None or t.kind in kinds]


def _read_xml_property(
    node: ElementTree.Element, name: str, ptype: PropertyType, default
):
    # A missing property (older profiles) quietly takes the default.
    try:
        return util.read_property(node, name, ptype, default)
    except Exception:
        return default


class MapToXboxFunctor(AbstractFunctor):
    def __init__(self, action: MapToXboxData) -> None:
        super().__init__(action)

    @override
    def __call__(
        self,
        event: Event,
        value: Value,
        properties: list[ActionProperty] = [],
    ) -> None:
        if not self._should_execute(value):
            return
        # Through the Xbox output module, which passes every control to
        # the pad: Xbox output has no claims (05 S54).
        pad_id = self.data.xbox_device_id
        target = self.data.xbox_target
        try:
            if target.kind == "button":
                pressed = _is_pressed(value.current)
                if self.data.button_inverted:
                    pressed = not pressed
                output.write_xbox(pad_id, target, pressed)
            elif target.kind == "trigger":
                raw = _trigger_value(value.current, self.data.trigger_range)
                output.write_xbox(pad_id, target, raw)
            elif target.kind == "stick":
                output.write_xbox(pad_id, target, _stick_value(value.current, target))
            else:
                output.write_xbox(pad_id, target, value.current)
        except Exception as exc:
            _LOG.error("Map to Xbox failed: %s", exc)


class MapToXboxData(AbstractActionData):
    version = 1
    name = "Map to Xbox"
    tag = "map-to-xbox"
    icon = "\uf11b"

    functor = MapToXboxFunctor

    properties = (ActionProperty.ActivateOnBoth,)
    input_types = (
        InputType.JoystickAxis,
        InputType.JoystickButton,
        InputType.JoystickHat,
        InputType.Keyboard,
    )

    def __init__(self, behavior_type: InputType = InputType.JoystickButton) -> None:
        super().__init__(behavior_type)
        self.xbox_device_id = 1
        self.xbox_target = _default_target(behavior_type)
        self.button_inverted = False
        self.trigger_range = TRIGGER_FULL

    @classmethod
    @override
    def can_create(cls) -> bool:
        return True

    @override
    def references(self) -> Iterable[references.Reference]:
        from gremlin.modules import output

        missing = output.xbox_cant_send_text(self.xbox_device_id)
        target = references.xbox(self.xbox_device_id, self.xbox_target)
        return (
            references.Reference(
                "sends-output", target, not_found=bool(missing), why=missing or ""
            ),
        )

    @override
    def _from_xml(self, node: ElementTree.Element, library: Library) -> None:
        self._id = util.read_action_id(node)
        ident = _read_xml_property(node, "xbox-device-id", PropertyType.Int, 1)
        try:
            ident = int(ident)
        except Exception:
            ident = 1
        self.xbox_device_id = max(1, min(4, ident))
        raw_target = _read_xml_property(
            node,
            "xbox-target",
            PropertyType.String,
            _default_target(self.behavior_type).value,
        )
        try:
            self.xbox_target = XboxTarget.from_string(str(raw_target))
        except Exception:
            self.xbox_target = _default_target(self.behavior_type)
        inverted = _read_xml_property(node, "button-inverted", PropertyType.Bool, False)
        self.button_inverted = bool(inverted)
        trigger_range = _read_xml_property(
            node, "trigger-range", PropertyType.String, TRIGGER_FULL
        )
        self.trigger_range = (
            TRIGGER_UPPER if str(trigger_range) == TRIGGER_UPPER else TRIGGER_FULL
        )

    @override
    def _to_xml(self) -> ElementTree.Element:
        node = util.create_action_node(MapToXboxData.tag, self._id)
        node.append(
            util.create_property_node(
                "xbox-device-id", self.xbox_device_id, PropertyType.Int
            )
        )
        node.append(
            util.create_property_node(
                "xbox-target", self.xbox_target.value, PropertyType.String
            )
        )
        node.append(
            util.create_property_node(
                "button-inverted", self.button_inverted, PropertyType.Bool
            )
        )
        node.append(
            util.create_property_node(
                "trigger-range", self.trigger_range, PropertyType.String
            )
        )
        return node

    @override
    def user_feedback(self) -> List[UserFeedback]:
        # Warning only. An Error makes is_valid() false, and an explicit
        # profile save then drops the action. A warning does not.
        if not output.xbox_available():
            return [
                UserFeedback(
                    UserFeedback.FeedbackType.Warning,
                    "ViGEmBus / ViGEmClient.dll not available. "
                    "Install ViGEmBus 1.22.0 and place ViGEmClient.dll in vigem/.",
                )
            ]
        return []

    @override
    def _valid_selectors(self) -> List[str]:
        return []

    @override
    def _get_container(self, selector: str) -> List[AbstractActionData]:
        raise XboxError(f"{self.name}: has no containers")

    @override
    def _handle_behavior_change(
        self, old_behavior: InputType, new_behavior: InputType
    ) -> None:
        self.xbox_target = _default_target(new_behavior)


create = MapToXboxData
