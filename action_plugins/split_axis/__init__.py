# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

from __future__ import annotations

import copy
from collections.abc import Iterable
from typing import (
    TYPE_CHECKING,
    List,
    override,
)
from xml.etree import ElementTree

from PySide6 import QtCore

from gremlin import references, util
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
from gremlin.ui.action_model import (
    ActionModel,
    SequenceIndex,
)

if TYPE_CHECKING:
    from gremlin.ui.profile import InputItemBindingModel


class SplitAxisFunctor(AbstractFunctor):
    def __init__(self, action: SplitAxisData) -> None:
        super().__init__(action)
        # The half the input was in last time ("lower" / "upper").
        self._side: str | None = None

    @override
    def __call__(
        self, event: Event, value: Value, properties: list[ActionProperty] = []
    ) -> None:
        if value.mode_type == ModeType.Foreign:
            # Axis values never go to the old mode (06 S38a).
            return
        side = "lower" if value.current < self.data.split_value else "upper"
        if self._side is not None and side != self._side:
            # Crossing the split: the half being left goes to rest (-1), as it
            # would with a slow move; with a fast one it kept its last value
            # (a throttle/brake split stayed partly on).
            rest = copy.copy(value)
            rest.current = -1.0
            for functor in self.functors[self._side]:
                functor(event, rest, properties)
        self._side = side
        # The half-axis value stays inside the two lists: actions after the
        # Split Axis see the input's value (05 Q10).
        half = copy.copy(value)
        if side == "lower":
            half.current = -util.linear_axis_value_interpolation(
                value.current, -1.0, self.data.split_value
            )
        else:
            half.current = util.linear_axis_value_interpolation(
                value.current,
                self.data.split_value,
                1.0,
            )
        for functor in self.functors[side]:
            functor(event, half, properties)


class SplitAxisModel(ActionModel):
    splitValueChanged = QtCore.Signal()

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
            + QtCore.QFile("core_plugins:split_axis/SplitAxisAction.qml").fileName()
        )

    def _action_behavior(self) -> str:
        return self._binding_model.get_action_model_by_sidx(
            self._parent_sequence_index.index
        ).actionBehavior

    def _get_split_value(self) -> float:
        return self._data.split_value

    def _set_split_value(self, value: float) -> None:
        if self._data.split_value != value:
            self._data.split_value = value
            self.splitValueChanged.emit()

    splitValue = QtCore.Property(
        float, fget=_get_split_value, fset=_set_split_value, notify=splitValueChanged
    )


class SplitAxisData(AbstractActionData):
    version = 1
    name = "Split Axis"
    tag = "split-axis"
    icon = "\uf859"

    functor = SplitAxisFunctor
    model = SplitAxisModel

    properties = (ActionProperty.ActivateDisabled,)
    input_types = (InputType.JoystickAxis,)

    @override
    def changes_axis_value(self) -> bool:
        # Its halves get the value stretched to a full axis.
        return True

    def __init__(self, behavior_type: InputType = InputType.JoystickAxis) -> None:
        super().__init__(behavior_type)

        self.lower_actions: List[AbstractActionData] = []
        self.upper_actions: List[AbstractActionData] = []
        self.split_value: float = 0.0

    @override
    def references(self) -> Iterable[references.Reference]:
        # A container: its actions are walked by the finder, not here.
        return ()

    @override
    def _from_xml(self, node: ElementTree.Element, library: Library) -> None:
        self._id = util.read_action_id(node)
        lower_ids = util.read_action_ids(node.find("lower-actions"))
        self.lower_actions = [library.get_action(id) for id in lower_ids]
        upper_ids = util.read_action_ids(node.find("upper-actions"))
        self.upper_actions = [library.get_action(id) for id in upper_ids]
        self.split_value = util.read_property(node, "split-value", PropertyType.Float)

    @override
    def _to_xml(self) -> ElementTree.Element:
        node = util.create_action_node(self.tag, self._id)
        node.append(
            util.create_property_node(
                "split-value", self.split_value, PropertyType.Float
            )
        )
        node.append(
            util.create_action_ids(
                "lower-actions", [action.id for action in self.lower_actions]
            )
        )
        node.append(
            util.create_action_ids(
                "upper-actions", [action.id for action in self.upper_actions]
            )
        )
        return node

    @override
    def user_feedback(self) -> list[UserFeedback]:
        return self._empty_feedback()

    @override
    def _valid_selectors(self) -> List[str]:
        return ["lower", "upper"]

    @override
    def _get_container(self, selector: str) -> List[AbstractActionData]:
        match selector:
            case "lower":
                return self.lower_actions
            case "upper":
                return self.upper_actions
            case _:
                raise GremlinError(
                    f"{self.name}: has no container with name {selector}"
                )

    @override
    def _handle_behavior_change(
        self, old_behavior: InputType, new_behavior: InputType
    ) -> None:
        pass


create = SplitAxisData
