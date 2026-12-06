# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""Axis Sensitivity: one Curvature and one Output range shape an axis
around its center or one end (05 S151-S154)."""

from __future__ import annotations

from collections.abc import Iterable
from typing import (
    TYPE_CHECKING,
    List,
    cast,
    override,
)
from xml.etree import ElementTree

from PySide6 import QtCore

from gremlin import (
    references,
    util,
)
from gremlin.axis_shaping import (
    GENTLE_ENDS,
    SHAPES,
    clamp_curvature,
    clamp_output_range,
    sensitivity,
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
    PropertyType,
)
from gremlin.ui.action_model import (
    ActionModel,
    SequenceIndex,
)

if TYPE_CHECKING:
    from gremlin.ui.profile import InputItemBindingModel


# Points drawn by the editor's graph, x from -1 to 1.
GRAPH_SAMPLES = 101


class AxisSensitivityFunctor(AbstractFunctor["AxisSensitivityData"]):
    """Changes the value in place, so later actions see it (S152)."""

    def __init__(self, action: AxisSensitivityData) -> None:
        super().__init__(action)

    @override
    def __call__(
        self,
        event: Event,
        value: Value,
        properties: List[ActionProperty] = [],
    ) -> None:
        current = value.current
        if not isinstance(current, (int, float)) or isinstance(current, bool):
            return
        value.current = self.data.apply(float(current))


class AxisSensitivityModel(ActionModel):
    changed = QtCore.Signal()

    def __init__(
        self,
        data: AbstractActionData,
        binding_model: InputItemBindingModel,
        action_index: SequenceIndex,
        parent_index: SequenceIndex,
        parent: QtCore.QObject,
    ) -> None:
        super().__init__(data, binding_model, action_index, parent_index, parent)

    @property
    def _sens(self) -> AxisSensitivityData:
        return cast("AxisSensitivityData", self._data)

    def _qml_path_impl(self) -> str:
        return (
            "file:///"
            + QtCore.QFile(
                "core_plugins:axis_sensitivity/AxisSensitivityAction.qml"
            ).fileName()
        )

    def _action_behavior(self) -> str:
        # As its parent; str() as the stub types actionBehavior a Property.
        return str(
            self._binding_model.get_action_model_by_sidx(
                self._parent_sequence_index.index
            ).actionBehavior
        )

    def _get_shape(self) -> str:
        return self._sens.shape

    def _set_shape(self, value: str) -> None:
        if value in SHAPES and value != self._sens.shape:
            self._sens.shape = value
            self.changed.emit()

    def _get_gentle_end(self) -> str:
        return self._sens.gentle_end

    def _set_gentle_end(self, value: str) -> None:
        if value in GENTLE_ENDS and value != self._sens.gentle_end:
            self._sens.gentle_end = value
            self.changed.emit()

    def _get_curvature(self) -> int:
        return self._sens.curvature

    def _set_curvature(self, value: int) -> None:
        value = clamp_curvature(value)
        if value != self._sens.curvature:
            self._sens.curvature = value
        # Always: a typed value set to its nearest end shows that end.
        self.changed.emit()

    def _get_output_range(self) -> int:
        return self._sens.output_range

    def _set_output_range(self, value: int) -> None:
        value = clamp_output_range(value)
        if value != self._sens.output_range:
            self._sens.output_range = value
        self.changed.emit()

    def _get_graph_values(self) -> list[float]:
        # Output at x = -1..1 in GRAPH_SAMPLES steps; the graph only scales
        # them, so the maths lives in one place.
        last = GRAPH_SAMPLES - 1
        return [self._sens.apply(-1.0 + 2.0 * i / last) for i in range(GRAPH_SAMPLES)]

    shape = QtCore.Property(str, fget=_get_shape, fset=_set_shape, notify=changed)
    gentleEnd = QtCore.Property(
        str, fget=_get_gentle_end, fset=_set_gentle_end, notify=changed
    )
    curvature = QtCore.Property(
        int, fget=_get_curvature, fset=_set_curvature, notify=changed
    )
    outputRange = QtCore.Property(
        int, fget=_get_output_range, fset=_set_output_range, notify=changed
    )
    graphValues = QtCore.Property(list, fget=_get_graph_values, notify=changed)


class AxisSensitivityData(AbstractActionData):
    """Shape around, Gentle at, Curvature and Output range (S151, S154)."""

    version = 1
    name = "Axis Sensitivity"
    tag = "axis-sensitivity"
    icon = "\uf552"

    functor = AxisSensitivityFunctor
    model = AxisSensitivityModel

    properties = (ActionProperty.ActivateDisabled,)
    input_types = (InputType.JoystickAxis,)

    @override
    def changes_axis_value(self) -> bool:
        # Reshapes the value (05 S152).
        return True

    def __init__(self, behavior_type: InputType = InputType.JoystickAxis) -> None:
        super().__init__(behavior_type)
        self.shape = "center"
        self.gentle_end = "start"
        self.curvature = 0
        self.output_range = 100

    def apply(self, value: float) -> float:
        """The value after this action's settings (S152)."""
        return sensitivity(
            value,
            curvature=self.curvature,
            output_range=self.output_range,
            shape=self.shape,
            gentle_end=self.gentle_end,
        )

    @override
    def references(self) -> Iterable[references.Reference]:
        # Shapes the axis value: it points at nothing.
        return ()

    @override
    def _from_xml(self, node: ElementTree.Element, library: Library) -> None:
        self._id = util.read_action_id(node)
        shape = util.read_property(node, "shape", PropertyType.String, "center")
        self.shape = shape if shape in SHAPES else "center"
        gentle_end = util.read_property(
            node, "gentle-end", PropertyType.String, "start"
        )
        self.gentle_end = gentle_end if gentle_end in GENTLE_ENDS else "start"
        # Out-of-range values are set to the nearest end (S151).
        self.curvature = clamp_curvature(
            util.read_property(node, "curvature", PropertyType.Int, 0)
        )
        self.output_range = clamp_output_range(
            util.read_property(node, "output-range", PropertyType.Int, 100)
        )

    @override
    def _to_xml(self) -> ElementTree.Element:
        node = util.create_action_node(self.tag, self._id)
        node.append(util.create_property_node("shape", self.shape, PropertyType.String))
        node.append(
            util.create_property_node(
                "gentle-end", self.gentle_end, PropertyType.String
            )
        )
        node.append(
            util.create_property_node(
                "curvature", clamp_curvature(self.curvature), PropertyType.Int
            )
        )
        node.append(
            util.create_property_node(
                "output-range",
                clamp_output_range(self.output_range),
                PropertyType.Int,
            )
        )
        return node

    @override
    def user_feedback(self) -> list[UserFeedback]:
        return []

    @override
    def _valid_selectors(self) -> list[str]:
        return []

    @override
    def _get_container(self, selector: str) -> List[AbstractActionData]:
        raise GremlinError(f"{self.name}: has no containers")

    @override
    def _handle_behavior_change(
        self, old_behavior: InputType, new_behavior: InputType
    ) -> None:
        pass


create = AxisSensitivityData
