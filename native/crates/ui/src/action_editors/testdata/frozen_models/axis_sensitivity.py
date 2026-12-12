# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""Axis Sensitivity's editor (UI side; registered by gremlin.ui.action_models)."""

from __future__ import annotations

from typing import (
    TYPE_CHECKING,
    cast,
)

from PySide6 import QtCore

from gremlin.axis_shaping import (
    GENTLE_ENDS,
    SHAPES,
    clamp_curvature,
    clamp_output_range,
)
from gremlin.ui.action_model import (
    ActionModel,
    SequenceIndex,
)

if TYPE_CHECKING:
    from action_plugins.axis_sensitivity import AxisSensitivityData
    from gremlin.base_classes import AbstractActionData
    from gremlin.ui.profile import InputItemBindingModel


# Points drawn by the editor's graph, x from -1 to 1.
GRAPH_SAMPLES = 101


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


model = AxisSensitivityModel
