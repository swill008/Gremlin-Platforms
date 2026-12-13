# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

from __future__ import annotations

import copy
import enum
from collections.abc import Iterable
from typing import (
    List,
    override,
)
from xml.etree import ElementTree

from gremlin import (
    references,
    spline,
    util,
)
from gremlin.axis_shaping import deadzone
from gremlin.base_classes import (
    AbstractActionData,
    AbstractFunctor,
    UserFeedback,
    Value,
)
from gremlin.error import (
    GremlinError,
    ProfileError,
)
from gremlin.profile import Library
from gremlin.types import (
    ActionProperty,
    Event,
    InputType,
    PropertyType,
)


class DeadzoneIndex(enum.Enum):
    """Index of a specific deadzone marker in the deadzone list in
    ResponseCurveData."""

    LOW = 0
    CENTER_LOW = 1
    CENTER_HIGH = 2
    HIGH = 3


class ResponseCurveFunctor(AbstractFunctor):
    """Implements the function executed for the response curve at runtime."""

    def __init__(self, action: ResponseCurveData) -> None:
        super().__init__(action)

    @override
    def __call__(
        self,
        event: Event,
        value: Value,
        properties: List[ActionProperty] = [],
    ) -> None:
        value.current = response_value(self.data, value.current)  # type: ignore[arg-type]


def response_value(data: ResponseCurveData, value: float) -> float:
    """The axis value after a Response Curve: its deadzone, then its curve.
    The functor and the Sensitivity window's Advanced curve (05 S155,
    S160) both use this."""
    dz_value = deadzone(
        value,
        data.deadzone[DeadzoneIndex.LOW.value],
        data.deadzone[DeadzoneIndex.CENTER_LOW.value],
        data.deadzone[DeadzoneIndex.CENTER_HIGH.value],
        data.deadzone[DeadzoneIndex.HIGH.value],
    )
    return data.curve(dz_value)


def curve_copy(data: ResponseCurveData) -> ResponseCurveData:
    """A new Response Curve (own id) with the same deadzone and curve, sharing
    nothing with data."""
    new = ResponseCurveData(InputType.JoystickAxis)
    new.deadzone = list(data.deadzone)
    new.curve = copy.deepcopy(data.curve)
    return new


def _curve_points(curve: spline.AbstractCurve) -> list[tuple[float, float]]:
    """The curve's points, without Bezier handles."""
    points = []
    for cp in curve.control_points():
        center = getattr(cp, "center", cp)
        points.append((center.x, center.y))
    return sorted(points)


def converted_curve(
    curve: spline.AbstractCurve, curve_type: type[spline.AbstractCurve]
) -> spline.AbstractCurve:
    """A curve of curve_type through the same points (Symmetric kept).

    A Bezier curve gets smooth handles along the slope at each point
    (spline.bezier_through), so the shape keeps its curve and a straight
    line stays straight.
    """
    points = _curve_points(curve)
    if len(points) < 2:
        new = curve_type()
    elif curve_type is spline.CubicBezierSpline:
        new = spline.bezier_through(points)
    else:
        new = curve_type(points)
    new.is_symmetric = curve.is_symmetric
    return new


# The default shape of every Curve type (user 2026-12-06, D-05-DEFAULT-SHAPE):
# the gentle S y = 0.5 x + 0.5 x^3. The Bezier slopes (2.0, 0.5, 2.0) are the
# S's own slope at x = -1, 0 and 1, so all three types draw the same curve.
_DEFAULT_S_POINTS = [
    (-1.0, -1.0),
    (-0.5, -0.3125),
    (0.0, 0.0),
    (0.5, 0.3125),
    (1.0, 1.0),
]
_DEFAULT_BEZIER_POINTS = [(-1.0, -1.0), (0.0, 0.0), (1.0, 1.0)]
_DEFAULT_BEZIER_SLOPES = [2.0, 0.5, 2.0]


def default_curve(curve_type: type[spline.AbstractCurve]) -> spline.AbstractCurve:
    """The default shape of a Curve type: a gentle S, in the type's own style.

    Picking a type in the editor loads this in place of the shaped curve.
    The caller keeps the Symmetric flag.
    """
    if curve_type is spline.CubicBezierSpline:
        return spline.bezier_through(_DEFAULT_BEZIER_POINTS, _DEFAULT_BEZIER_SLOPES)
    return curve_type(list(_DEFAULT_S_POINTS))


class ResponseCurveData(AbstractActionData):
    """Model of a description action."""

    version = 1
    name = "Response Curve"
    tag = "response-curve"
    icon = "\uf18c"

    functor = ResponseCurveFunctor

    properties = (ActionProperty.ActivateDisabled,)
    input_types = (InputType.JoystickAxis,)

    @override
    def changes_axis_value(self) -> bool:
        # Passes on the value through its curve and deadzone.
        return True

    def __init__(self, behavior_type: InputType = InputType.JoystickAxis) -> None:
        super().__init__(behavior_type)

        # Model variables
        self.deadzone = [-1.0, 0.0, 0.0, 1.0]
        self.curve = spline.PiecewiseLinear()

    @override
    def references(self) -> Iterable[references.Reference]:
        # Shapes the axis value: it points at nothing.
        return ()

    @override
    def _from_xml(self, node: ElementTree.Element, library: Library) -> None:
        lookup = {
            "PiecewiseLinear": spline.PiecewiseLinear,
            "CubicSpline": spline.CubicSpline,
            "CubicBezierSpline": spline.CubicBezierSpline,
        }

        self._id = util.read_action_id(node)

        # Read deadzone values.
        dz_node = node.find("deadzone")
        if dz_node is None:
            raise ProfileError("Missing deadzone node")
        self.deadzone = [
            util.read_property(dz_node, "low", PropertyType.Float),
            util.read_property(dz_node, "center-low", PropertyType.Float),
            util.read_property(dz_node, "center-high", PropertyType.Float),
            util.read_property(dz_node, "high", PropertyType.Float),
        ]

        # Create curve using XML values.
        cp_node = node.find("control-points")
        if cp_node is None:
            raise ProfileError("Missing control-points node")
        points = util.read_properties(cp_node, "point", PropertyType.Point2D)
        self.curve = lookup[
            util.read_property(node, "curve-type", PropertyType.String)
        ]([[p.x, p.y] for p in points])
        self.curve.is_symmetric = util.read_property(
            node, "symmetric", PropertyType.Bool, False
        )

    @override
    def _to_xml(self) -> ElementTree.Element:
        lookup = {
            spline.PiecewiseLinear: "PiecewiseLinear",
            spline.CubicSpline: "CubicSpline",
            spline.CubicBezierSpline: "CubicBezierSpline",
        }

        node = util.create_action_node(ResponseCurveData.tag, self._id)
        node.append(
            util.create_node_from_data(
                "deadzone",
                [
                    ("low", self.deadzone[DeadzoneIndex.LOW.value], PropertyType.Float),
                    (
                        "center-low",
                        self.deadzone[DeadzoneIndex.CENTER_LOW.value],
                        PropertyType.Float,
                    ),
                    (
                        "center-high",
                        self.deadzone[DeadzoneIndex.CENTER_HIGH.value],
                        PropertyType.Float,
                    ),
                    (
                        "high",
                        self.deadzone[DeadzoneIndex.HIGH.value],
                        PropertyType.Float,
                    ),
                ],
            )
        )

        points = []
        match type(self.curve):
            case spline.PiecewiseLinear | spline.CubicSpline:
                points = self.curve.control_points()
            case spline.CubicBezierSpline:
                for cp in self.curve.control_points():
                    if cp.handle_left:
                        points.append(cp.handle_left)
                    points.append(cp.center)
                    if cp.handle_right:
                        points.append(cp.handle_right)

        node.append(
            util.create_node_from_data(
                "control-points", [("point", cp, PropertyType.Point2D) for cp in points]
            )
        )
        node.append(
            util.create_property_node(
                "curve-type", lookup[type(self.curve)], PropertyType.String
            )
        )
        node.append(
            util.create_property_node(
                "symmetric", bool(self.curve.is_symmetric), PropertyType.Bool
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


create = ResponseCurveData
