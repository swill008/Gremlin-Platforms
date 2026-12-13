# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""Send OSC: sends one OSC message to a target, or back to the last sender
(decision D-09-OSC-OUTPUT). Sends only while a profile runs."""

from __future__ import annotations

import json
from collections.abc import Iterable
from typing import (
    TYPE_CHECKING,
    List,
    override,
)
from xml.etree import ElementTree

from gremlin import (
    osc_output,
    osc_pattern,
    references,
    trace,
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
    ActionActivationMode,
    ActionProperty,
    Event,
    InputType,
    PropertyType,
)

if TYPE_CHECKING:
    pass

FIXED = "fixed"
INPUT = "input"


def clean_values(raw: object) -> list[dict]:
    """Values as {source: fixed|input, value: str, type: auto|int|...}."""
    out = []
    for entry in raw if isinstance(raw, list) else []:
        if not isinstance(entry, dict):
            continue
        source = INPUT if entry.get("source") == INPUT else FIXED
        kind = str(entry.get("type") or "auto")
        out.append(
            {
                "source": source,
                "value": "" if entry.get("value") is None else str(entry["value"]),
                "type": kind if kind in osc_output.VALUE_TYPES else "auto",
            }
        )
    return out


def address_error(address: str) -> str:
    """Why address can't be sent to ("" when it can); outgoing addresses
    are exact, never patterns (S149)."""
    return osc_pattern.check(str(address or "").strip(), allow_pattern=False)


def _targets() -> list[dict]:
    try:
        from gremlin import osc_device_file

        return osc_device_file.read_targets()
    except Exception:
        return []


def _first_target() -> str:
    targets = _targets()
    return str(targets[0]["id"]) if targets else osc_output.REPLY


def _name_of(target_id: str, targets: list[dict]) -> str | None:
    """The target's current name; None when the id isn't a target."""
    for t in targets:
        if str(t.get("id")) == target_id:
            return str(t.get("name") or "")
    return None


class SendOscFunctor(AbstractFunctor):
    def __init__(self, instance: SendOscData) -> None:
        super().__init__(instance)
        self._osc = instance

    def input_value(self, value: Value) -> float:
        """A button gives 1 or 0; an axis (-1..1) is scaled to min..max."""
        current = value.current
        if isinstance(current, bool):
            return 1.0 if current else 0.0
        try:
            position = (float(current) + 1.0) / 2.0  # type: ignore[arg-type]
        except (TypeError, ValueError):
            return 0.0
        low, high = self._osc.input_min, self._osc.input_max
        return low + max(0.0, min(1.0, position)) * (high - low)

    @override
    def __call__(
        self,
        event: Event,
        value: Value,
        properties: List[ActionProperty] = [],
    ) -> None:
        address = self._osc.address
        if isinstance(value.current, bool):
            if not self._should_execute(value):
                if trace.osc_on("output"):
                    trace.osc(
                        "output",
                        f"Send OSC {address}: not this press or release (no send)",
                        rate=True,
                        key=f"send-osc skip {address}",
                    )
                return
        elif self.data.activation_mode == ActionActivationMode.Deactivated:
            if trace.osc_on("output"):
                trace.osc(
                    "output",
                    f"Send OSC {address}: action is Deactivated (no send)",
                    blocked=True,
                    key=f"send-osc {address}",
                )
            return
        why = address_error(address)
        if why:
            # E9: the refusal is traced, never silent.
            if trace.osc_on("output"):
                trace.osc(
                    "output",
                    f"Send OSC refused: {address!r}: {why}",
                    blocked=True,
                    key=f"send-osc {address}",
                )
            return
        values = []
        types = []
        for entry in self._osc.values:
            if entry["source"] == INPUT:
                values.append(self.input_value(value))
            else:
                values.append(entry["value"])
            types.append(entry["type"])
        # A refused or failed send is traced (and logged) by osc_output.
        osc_output.send(self._osc.target, address, values, types, source="Send OSC")


class SendOscData(AbstractActionData):
    """Sends an OSC message (D-09-OSC-OUTPUT)."""

    version = 1
    name = "Send OSC"
    tag = "send-osc"
    icon = ""

    functor = SendOscFunctor

    properties = (ActionProperty.ActivateOnPress,)
    input_types = (
        InputType.JoystickAxis,
        InputType.JoystickButton,
        InputType.Keyboard,
    )

    def __init__(self, behavior_type: InputType = InputType.JoystickButton) -> None:
        super().__init__(behavior_type)

        # Model variables
        self._target = ""
        self.target_name = ""
        self.target = _first_target()
        self.address: str = ""
        self.values: list[dict] = [{"source": INPUT, "value": "", "type": "auto"}]
        self.input_min: float = 0.0
        self.input_max: float = 1.0

    @property
    def target(self) -> str:
        """The target's id; its name is kept in target_name."""
        return self._target

    @target.setter
    def target(self, value: str) -> None:
        value = str(value)
        if value != self._target:
            self._target = value
            self.target_name = ""
            self.refresh_target_name()

    def refresh_target_name(self, targets: list[dict] | None = None) -> bool:
        """Takes the target's current name when its id is still a target
        (D-09-SENDOSC-TARGET-NAME); a missing target keeps its saved name.
        True when the name changed."""
        if self._target == osc_output.REPLY:
            return False
        name = _name_of(self._target, _targets() if targets is None else targets)
        if name is None or name == self.target_name:
            return False
        self.target_name = name
        return True

    @override
    def references(self) -> Iterable[references.Reference]:
        from gremlin.modules import output

        missing = output.osc_cant_send_text(self.target, None, self.target_name)
        target = references.osc_out(self.target, self.address)
        return (
            references.Reference(
                "sends-output", target, not_found=bool(missing), why=missing or ""
            ),
        )

    @override
    def _from_xml(self, node: ElementTree.Element, library: Library) -> None:
        self._id = util.read_action_id(node)
        self._target = str(
            util.read_property(node, "target", PropertyType.String, osc_output.REPLY)
        )
        self.target_name = str(
            util.read_property(node, "target-name", PropertyType.String, "") or ""
        )
        self.refresh_target_name()
        self.address = util.read_property(node, "address", PropertyType.String, "")
        try:
            raw = json.loads(
                util.read_property(node, "values", PropertyType.String, "[]") or "[]"
            )
        except ValueError:
            raw = []
        self.values = clean_values(raw)
        self.input_min = util.read_property(node, "input-min", PropertyType.Float, 0.0)
        self.input_max = util.read_property(node, "input-max", PropertyType.Float, 1.0)

    @override
    def _to_xml(self) -> ElementTree.Element:
        self.refresh_target_name()
        node = util.create_action_node(SendOscData.tag, self._id)
        util.append_property_nodes(
            node,
            [
                ["target", self.target, PropertyType.String],
                ["target-name", self.target_name, PropertyType.String],
                ["address", self.address, PropertyType.String],
                ["values", json.dumps(self.values), PropertyType.String],
                ["input-min", self.input_min, PropertyType.Float],
                ["input-max", self.input_max, PropertyType.Float],
            ],
        )
        return node

    @override
    def user_feedback(self) -> List[UserFeedback]:
        why = address_error(self.address)
        if why:
            return [UserFeedback(UserFeedback.FeedbackType.Error, why)]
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


create = SendOscData
