# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

from __future__ import annotations

import abc
import math
from typing import cast

from gremlin import util
from gremlin.error import GremlinError
from gremlin.types import Point2D

# Typing alias
type CoordinateList = list[tuple[float, float]]


class AbstractCurve(abc.ABC):
    """Base class for all curves, providing a common interface."""

    def __init__(self, points: CoordinateList | None = None) -> None:
        self._is_symmetric = False
        self._process_points(points if points is not None else self._default_points())
        self.fit()

    @property
    def is_symmetric(self) -> bool:
        return self._is_symmetric

    @is_symmetric.setter
    def is_symmetric(self, value: bool) -> None:
        if value != self._is_symmetric:
            self._is_symmetric = value
            if value:
                self._enforce_symmetry()
            self.fit()

    @abc.abstractmethod
    def control_points(self) -> list[Point2D | CubicBezierSpline.ControlPoint]:
        """Returns the list of all control points.

        Returns:
            List of all control points.
        """
        pass

    @abc.abstractmethod
    def add_control_point(self, x: float, y: float) -> None:
        """Adds a new control point to the curve.

        This also takes care of adding additional points if the curve is in
        the symmetric mode.

        Args:
            x: x-coordinate of the control point (will be clamped).
            y: y-coordinate of the control point (will be clamped).
        """
        pass

    def remove_control_point(self, index: int) -> None:
        """Removes an existing control point from the curve.

        Args:
            index: index of the control point to remove
        """
        points = self.control_points()
        # Removing of edge points or invalid indices is not permitted.
        if not (0 < index < len(points) - 1):
            return

        if self.is_symmetric:
            # Cannot remove the center point in symmetric mode.
            if math.floor(len(points) / 2) == index:
                return
            else:
                # Obtain indices to remove and order them.
                idx1 = index
                idx2 = len(points) - index - 1
                if idx1 > idx2:
                    idx1, idx2 = idx2, idx1
                # Remove points in order and account for the index shift.
                del points[idx1]
                del points[idx2 - 1]
        else:
            del points[index]
        self.fit()

    def set_control_point(self, x: float, y: float, idx: int) -> None:
        """Sets a new position for an existing control point.

        Args:
            x: x-coordinate of the control point (will be clamped).
            y: y-coordinate of the control point (will be clamped).
            idx: index of the control point to set
        """
        x = util.clamp_analog_axis(x)
        y = util.clamp_analog_axis(y)
        points = self.control_points()
        points[idx].x = x
        points[idx].y = y
        if self.is_symmetric:
            len_points = len(points)
            assert len_points % 2, "Symmetric curves must have odd number of points"
            points[len_points - idx - 1].x = -x
            points[len_points - idx - 1].y = -y
        self.fit()

    @abc.abstractmethod
    def invert(self) -> None:
        """Inverts the curve along the y axis."""
        pass

    @abc.abstractmethod
    def fit(self) -> None:
        """Computes internal representation required for proper curve
        computation."""
        pass

    @abc.abstractmethod
    def _enforce_symmetry(self) -> None:
        """Updates the curve definition such that it is symmetric around
        the center."""
        pass

    @abc.abstractmethod
    def _default_points(self) -> CoordinateList:
        """Returns a default set of points for the curve.

        Returns:
            List of default control point coordinates
        """
        pass

    @abc.abstractmethod
    def _process_points(self, points: CoordinateList) -> None:
        """Generates the required data structure for the curve."""
        pass

    @abc.abstractmethod
    def __call__(self, x: float) -> float:
        """Evaluates the curve at the given location.

        Args:
            x: location at which to evaluate the curve

        Returns:
            Function value of the curve at the given location
        """
        pass


class PiecewiseLinear(AbstractCurve):
    def __init__(self, points: CoordinateList | None = None) -> None:
        """Creates a piece wise linear curve.

        Args:
            points: collection of (x, y) coordinates defining the curve
        """
        super().__init__(points)
        self.fit()

    def control_points(self) -> list[Point2D]:
        return self.points

    def add_control_point(self, x: float, y: float) -> None:
        x = util.clamp_analog_axis(x)
        y = util.clamp_analog_axis(y)
        self.points.append(Point2D(x, y))
        if self.is_symmetric:
            self.points.append(Point2D(-x, -y))
        self.points = sorted(self.points, key=lambda pt: pt.x)

    def invert(self) -> None:
        for pt in self.points:
            pt.y *= -1

    def fit(self) -> None:
        self.points = sorted(self.points, key=lambda pt: pt.x)

    def _enforce_symmetry(self) -> None:
        count = len(self.points)

        for i in range(int(count / 2.0)):
            p1 = self.points[i]
            p2 = self.points[-i - 1]

            p2.x = -p1.x
            p2.y = -p1.y

        if count % 2:  # Odd number of points.
            self.points[int(count / 2)] = Point2D(0.0, 0.0)
        else:
            self.points.insert(int(count / 2), Point2D(0.0, 0.0))

    def _default_points(self) -> CoordinateList:
        return [(-1.0, -1.0), (1.0, 1.0)]

    def _process_points(self, points: CoordinateList) -> None:
        self.points = [
            Point2D(pt[0], pt[1]) for pt in sorted(points, key=lambda pt: pt[0])
        ]

    def __call__(self, x: float) -> float:
        """Returns the linearly interpolated value for the given position.

        Args:
            x the location at which to evaluate the spline

        Returns:
            linearly interpolated value for the provided position
        """
        # NaN reads as the centre so the curve always gives a value.
        x = 0.0 if math.isnan(x) else util.clamp(x, -1.0, 1.0)

        if x <= self.points[0].x:
            return self.points[0].y
        elif x >= self.points[-1].x:
            return self.points[-1].y
        else:
            for i in range(len(self.points) - 1):
                a = self.points[i]
                b = self.points[i + 1]
                if a.x <= x < b.x:
                    return a.y + (b.y - a.y) * (x - a.x) / (b.x - a.x)
            return self.points[-1].y


class CubicSpline(AbstractCurve):
    """Defines a cubic spline for interpolation.

    The spline requires a set of control points which are used to
    create a C2 spline which passes through all of them.
    """

    _MIN_SEGMENT_WIDTH = 1e-9

    def __init__(self, points: CoordinateList | None = None) -> None:
        """Creates a new CubicSpline object.

        Args:
            points: the set of (x, y) control points
        """
        super().__init__(points)

    def control_points(self) -> list[Point2D]:
        return self.points

    def add_control_point(self, x: float, y: float) -> None:
        x = util.clamp_analog_axis(x)
        y = util.clamp_analog_axis(y)
        self.points.append(Point2D(x, y))
        self.z.append(0.0)
        if self._is_symmetric:
            self.points.append(Point2D(-x, -y))
            self.z.append(0.0)
        self.fit()

    def invert(self) -> None:
        for pt in self.points:
            pt.y *= -1
        self.fit()

    def _enforce_symmetry(self) -> None:
        count = len(self.points)
        for i in range(int(count / 2.0)):
            p1 = self.points[i]
            p2 = self.points[-i - 1]

            p2.x = -p1.x
            p2.y = -p1.y

        if count % 2:  # Odd number of points.
            self.points[int(count / 2)] = Point2D(0.0, 0.0)
        else:
            self.points.insert(int(count / 2), Point2D(0.0, 0.0))
            self.z.insert(int(count / 2), 0.0)

    def fit(self) -> None:
        """Computes the second derivatives for the control points."""
        self.points = sorted(self.points, key=lambda pt: pt.x)
        self.z = [0.0] * len(self.points)
        n = len(self.points) - 1

        if n < 2:
            return

        h = [0.0] * n
        b = [0.0] * n
        u = [0.0] * n
        v = [0.0] * n

        for i in range(n):
            h[i] = max(self.points[i + 1].x - self.points[i].x, self._MIN_SEGMENT_WIDTH)
            b[i] = (self.points[i + 1].y - self.points[i].y) / h[i]

        u[1] = 2 * (h[0] + h[1])
        v[1] = 6 * (b[1] - b[0])
        for i in range(2, n):
            u[i] = 2 * (h[i] + h[i - 1]) - h[i - 1] ** 2 / max(
                u[i - 1], self._MIN_SEGMENT_WIDTH
            )
            v[i] = 6 * (b[i] - b[i - 1]) - (h[i - 1] * v[i - 1]) / max(
                u[i - 1], self._MIN_SEGMENT_WIDTH
            )

        self.z[n] = 0.0
        for i in range(n - 1, 0, -1):
            self.z[i] = (v[i] - h[i] * self.z[i + 1]) / max(
                u[i], self._MIN_SEGMENT_WIDTH
            )
        self.z[0] = 0.0

    def _default_points(self) -> CoordinateList:
        return [(-1.0, -1.0), (1.0, 1.0)]

    def _process_points(self, points: CoordinateList) -> None:
        # Order the points by increasing x coordinate to guarantee proper
        # functioning of the spline code
        self.points = [
            Point2D(pt[0], pt[1]) for pt in sorted(points, key=lambda pt: pt[0])
        ]
        self.z = [0.0] * len(self.points)

    def __call__(self, x: float) -> float:
        """Returns the spline interpolate value at the desired position.

        Args:
            x the location at which to evaluate the spline

        Returns:
            function value at the provided position
        """
        # NaN reads as the centre so the curve always gives a value.
        x = 0.0 if math.isnan(x) else util.clamp(x, -1.0, 1.0)

        n = len(self.points)
        i = 0
        for i in range(n - 1):
            if self.points[i].x <= x <= self.points[i + 1].x:
                break

        h = max(self.points[i + 1].x - self.points[i].x, self._MIN_SEGMENT_WIDTH)
        tmp = (self.z[i] / 2.0) + (x - self.points[i].x) * (
            self.z[i + 1] - self.z[i]
        ) / (6 * h)
        tmp = (
            -(h / 6.0) * (self.z[i + 1] + 2 * self.z[i])
            + (self.points[i + 1].y - self.points[i].y) / h
            + (x - self.points[i].x) * tmp
        )

        # User generic clamp to avoid function call overhead in this call which
        # is time sensitive.
        return util.clamp(self.points[i].y + (x - self.points[i].x) * tmp, -1.0, 1.0)


class CubicBezierSpline(AbstractCurve):
    """Implementation of a cubic Bezier spline."""

    class ControlPoint:
        def __init__(
            self,
            center: Point2D | None = None,
            handle_left: Point2D | None = None,
            handle_right: Point2D | None = None,
        ) -> None:
            self.center = center
            self.handle_left = handle_left
            self.handle_right = handle_right

    def __init__(self, points: CoordinateList | None = None) -> None:
        """Creates a new CubicBezierSpline object.

        Args:
            points: the set of (x, y) knots and corresponding control points
        """
        self._control_points = []
        self._lookup = []
        super().__init__(points)

    def control_points(self) -> list[ControlPoint]:
        return self._control_points

    def add_control_point(self, x: float, y: float) -> None:
        x = util.clamp_analog_axis(x)
        y = util.clamp_analog_axis(y)
        self._control_points.append(
            CubicBezierSpline.ControlPoint(
                Point2D(x, y), Point2D(x - 0.05, y), Point2D(x + 0.05, y)
            )
        )
        if self._is_symmetric:
            self._control_points.append(
                CubicBezierSpline.ControlPoint(
                    Point2D(-x, -y), Point2D(-x - 0.05, -y), Point2D(-x + 0.05, -y)
                )
            )
        self.fit()

    def invert(self) -> None:
        for cp in self._control_points:
            cp.center.y *= -1
            if cp.handle_left is not None:
                cp.handle_left.y *= -1
            if cp.handle_right is not None:
                cp.handle_right.y *= -1
        self.fit()

    def fit(self) -> None:
        # All or nothing: a failed build leaves the order and lookup as they
        # were, never half-built (a half lookup raised on later reads).
        ordered = sorted(self._control_points, key=lambda cp: cp.center.x)
        lookup = self._lookup_for(ordered)
        self._control_points = ordered
        self._lookup = lookup

    def _enforce_symmetry(self) -> None:
        count = len(self._control_points)
        for i in range(int(count / 2.0)):
            cp1 = self._control_points[i]
            cp2 = self._control_points[-i - 1]

            # cp1 is the reference point for the state to mirror.
            cp2.center = Point2D(-cp1.center.x, -cp1.center.y)

            # Update handles
            if cp1.handle_left is not None:
                cp2.handle_right = cp2.center - (cp1.handle_left - cp1.center)
            if cp1.handle_right is not None:
                cp2.handle_left = cp2.center - (cp1.handle_right - cp1.center)

        # Already have a point to use as the center.
        if count % 2:
            point = self._control_points[int(count / 2)]
            point.center = Point2D(0.0, 0.0)
            point.handle_left.x = -point.handle_right.x
            point.handle_left.y = -point.handle_right.y
        else:
            self._control_points.insert(
                int(count / 2),
                CubicBezierSpline.ControlPoint(
                    Point2D(0, 0), Point2D(-0.05, 0), Point2D(+0.05, 0)
                ),
            )

    def _default_points(self) -> CoordinateList:
        return [(-1.0, -1.0), (-0.95, -0.95), (0.95, 0.95), (1.0, 1.0)]

    def _process_points(self, coords: CoordinateList) -> None:
        points = [Point2D(pt[0], pt[1]) for pt in coords]

        # Generate list of control point structures
        self._control_points = []
        self._control_points.append(
            CubicBezierSpline.ControlPoint(points[0], handle_right=points[1])
        )
        for i in range(3, len(points) - 2, 3):
            self._control_points.append(
                CubicBezierSpline.ControlPoint(
                    center=points[i],
                    handle_left=points[i - 1],
                    handle_right=points[i + 1],
                )
            )
        self._control_points.append(
            CubicBezierSpline.ControlPoint(points[-1], handle_left=points[-2])
        )

    def _generate_lookup(self) -> None:
        """Generates the lookup table mapping x to t values."""
        self._lookup = self._lookup_for(self._control_points)

    def _lookup_for(self, controls: list[ControlPoint]) -> list:
        """The t -> coordinate lookup of each segment of controls (sorted).

        Raises GremlinError when a segment lacks a handle (an end point that
        ended up inside the curve)."""
        lookup = []
        for cp1, cp2 in zip(controls[:-1], controls[1:]):
            # Grab the knots and their in between control points
            points = [cp1.center, cp1.handle_right, cp2.handle_left, cp2.center]
            if any(p is None for p in points):
                raise GremlinError(
                    "Cubic Bezier Spline: an end point is inside the curve"
                )

            # Compute the t -> coordinate mappings
            step_size = 0.01
            segment = cast(list[Point2D], points)
            lookup.append([])
            for i in range(0, 101):
                t = i * step_size
                lookup[-1].append((t, self._value_at_t(segment, t)))
        return lookup

    def _value_at_t(self, points: list[Point2D], t: float) -> Point2D:
        """Returns the Point2D for the spline at time t.

        Args:
            points: the control points defining the spline
            t: the time-like point

        Returns:
            x and y coordinate corresponding to the given time point as Point2D
        """
        t2 = t**2
        t3 = t**3
        mt = 1 - t
        mt2 = mt**2
        mt3 = mt**3

        return Point2D(
            points[0].x * mt3
            + 3 * points[1].x * mt2 * t
            + 3 * points[2].x * mt * t2
            + points[3].x * t3,
            points[0].y * mt3
            + 3 * points[1].y * mt2 * t
            + 3 * points[2].y * mt * t2
            + points[3].y * t3,
        )

    def __call__(self, x: float) -> float:
        """Returns the function value at the desired position.

        Args:
            x: the location at which to evaluate the function

        Returns:
            Function value at the provided position
        """
        # Ensure we have a valid value for x; NaN reads as the centre.
        x = 0.0 if math.isnan(x) else util.clamp(x, -1.0, 1.0)

        # Determine spline group to use
        index = 0
        if self._control_points[0].center.x > x:
            index = 0
        elif self._control_points[-1].center.x < x:
            index = len(self._lookup) - 1
        else:
            # Find segment corresponding to the x value
            index = 0
            for cp1, cp2 in zip(self._control_points[:-1], self._control_points[1:]):
                if cp1.center.x <= x <= cp2.center.x:
                    break
                index += 1

        # Linearly interpolate the lookup table data
        interval = [0, len(self._lookup[index]) - 1]
        searching = True
        while searching:
            distance = interval[1] - interval[0]
            if distance == 1:
                searching = False
                break
            # Binary search to find the correct lookup entries to interpolate
            center_index = interval[0] + int(distance / 2.0)
            if self._lookup[index][center_index][1].x < x:
                interval[0] = center_index
            else:
                interval[1] = center_index

        # Safeguard against out of bounds results.
        if interval[0] < 0:
            interval = [0, 1]
        elif interval[1] >= len(self._lookup[index]):
            interval = [len(self._lookup[index]) - 2, len(self._lookup[index]) - 1]

        low = self._lookup[index][interval[0]][1]
        high = self._lookup[index][interval[1]][1]

        # Use generic clamp to avoid function call overhead in this call which
        # is time sensitive.
        return util.clamp(
            low.y + (x - low.x) * ((high.y - low.y) / (high.x - low.x)), -1.0, 1.0
        )


def bezier_through(
    points: CoordinateList, slopes: list[float] | None = None
) -> CubicBezierSpline:
    """A smooth Cubic Bezier Spline through points (sorted by x, at least 2).

    Each handle lies along the point's slope, a third of the gap to the
    neighbour on its side away; the end points have one handle. slopes None:
    estimated from the neighbours (one-sided at the ends, central difference
    inside), limited so a rising or falling run of points gives no waves.
    A straight line through any points stays exactly straight.
    """
    pts = [(float(x), float(y)) for x, y in sorted(points, key=lambda p: p[0])]
    if len(pts) < 2:
        raise ValueError("bezier_through needs at least 2 points")
    if slopes is None:
        slopes = _estimated_slopes(pts)
    elif len(slopes) != len(pts):
        raise ValueError("bezier_through needs one slope per point")

    flat: CoordinateList = []
    last = len(pts) - 1
    for i, (x, y) in enumerate(pts):
        m = float(slopes[i])
        if i > 0:
            gap = (x - pts[i - 1][0]) / 3.0
            flat.append((x - gap, y - m * gap))
        flat.append((x, y))
        if i < last:
            gap = (pts[i + 1][0] - x) / 3.0
            flat.append((x + gap, y + m * gap))
    return CubicBezierSpline(flat)


def _estimated_slopes(pts: CoordinateList) -> list[float]:
    """Slopes at pts from their neighbours, with the Fritsch-Carlson limit
    (no overshoot between two points)."""
    n = len(pts)
    secants = []
    for (x0, y0), (x1, y1) in zip(pts[:-1], pts[1:]):
        dx = x1 - x0
        secants.append((y1 - y0) / dx if dx > 0 else 0.0)

    slopes = [0.0] * n
    slopes[0] = secants[0]
    slopes[-1] = secants[-1]
    for i in range(1, n - 1):
        dx = pts[i + 1][0] - pts[i - 1][0]
        slopes[i] = (pts[i + 1][1] - pts[i - 1][1]) / dx if dx > 0 else 0.0
        # A peak or dip between the neighbours: level there.
        if secants[i - 1] * secants[i] <= 0:
            slopes[i] = 0.0

    for i, d in enumerate(secants):
        if d == 0:
            slopes[i] = 0.0
            slopes[i + 1] = 0.0
            continue
        a = slopes[i] / d
        b = slopes[i + 1] / d
        s = a * a + b * b
        if s > 9.0:
            t = 3.0 / math.sqrt(s)
            slopes[i] = t * a * d
            slopes[i + 1] = t * b * d
    return slopes
