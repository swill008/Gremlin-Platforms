# -*- coding: utf-8; -*-
# SPDX-License-Identifier: GPL-3.0-only

"""Axis shaping maths shared by the Response Curve action, the Axis
Sensitivity action (05 S152) and OSC's axis inputs (S161). Pure, no Qt."""

from __future__ import annotations

import math

# Axis Sensitivity limits (05 S151, S152): within them the output keeps
# rising over the whole travel. Negative curvature is the mirror of the
# positive one across the diagonal, so -100..+100 all rise.
CURVATURE_MIN, CURVATURE_MAX = -100, 100
OUTPUT_MIN, OUTPUT_MAX = 10, 100
SHAPES = ("center", "one-end")
GENTLE_ENDS = ("start", "end")


def deadzone(
    value: float, low: float, low_center: float, high_center: float, high: float
) -> float:
    """Returns the mapped value taking the provided deadzone into
    account.

    The following relationship between the limits has to hold.
    -1 <= low < low_center <= 0 <= high_center < high <= 1

    Args:
        value: the raw input value
        low: low deadzone limit
        low_center: lower center deadzone limit
        high_center: upper center deadzone limit
        high: high deadzone limit

    Returns:
        Corrected value
    """
    if value >= 0:
        return min(
            1.0, max(0.0, (value - high_center) / max(0.01, abs(high - high_center)))
        )
    else:
        return max(
            -1.0, min(0.0, (value - low_center) / max(0.01, abs(low - low_center)))
        )


def shape(value: float, invert: bool, low: float, high: float) -> float:
    """An OSC axis value (-1..1) after its centre deadzone (values between
    low <= 0 and high >= 0 become 0, the rest stretched to the full range)
    and then Invert. (0, 0) is no deadzone."""
    if low != 0.0 or high != 0.0:
        value = deadzone(value, -1.0, low, high, 1.0)
    return -value if invert else value


def clamp_curvature(value: float) -> int:
    """Curvature set to the nearest allowed whole number (05 S151); NaN is
    the default, 0."""
    if math.isnan(value):
        return 0
    return int(round(min(CURVATURE_MAX, max(CURVATURE_MIN, value))))


def clamp_output_range(value: float) -> int:
    """Output range (%) set to the nearest allowed whole number (05 S151);
    NaN is the default, 100."""
    if math.isnan(value):
        return OUTPUT_MAX
    return int(round(min(OUTPUT_MAX, max(OUTPUT_MIN, value))))


def _cubic(t: float, k: float) -> float:
    """f(t) = (1 - k) t + k t^3, 0 <= k <= 1: rising, odd, f(+-1) = +-1."""
    return (1.0 - k) * t + k * t**3


def _cubic_inverse(y: float, k: float) -> float:
    """The t with _cubic(t, k) = y, 0 <= k <= 1.

    Solves k t^3 + (1 - k) t - y = 0, i.e. t^3 + p t + q = 0 with
    p = (1 - k) / k >= 0, q = -y / k. With p > 0 there is one real root,
    t = -2 sqrt(p / 3) sinh(asinh(3 q / (2 p) sqrt(3 / p)) / 3), which does
    not lose digits to cancellation the way Cardano's sum of cube roots
    does; k = 1 is the cube root. One Newton step polishes the last bits.
    """
    if k <= 0.0 or y == 0.0:
        return y
    if k >= 1.0:
        return math.copysign(abs(y) ** (1.0 / 3.0), y)
    p = (1.0 - k) / k
    q = -y / k
    r = math.sqrt(p / 3.0)
    t = -2.0 * r * math.sinh(math.asinh(1.5 * q / (p * r)) / 3.0)
    slope = (1.0 - k) + 3.0 * k * t * t
    if slope > 0.0:
        t -= (_cubic(t, k) - y) / slope
    return min(1.0, max(-1.0, t))


def sensitivity(
    value: float,
    *,
    curvature: int,
    output_range: int,
    shape: str = "center",
    gentle_end: str = "start",
) -> float:
    """The axis value after Axis Sensitivity (05 S152).

    With k = |curvature| / 100, s = output_range / 100 and
    f(t) = (1 - k) t + k t^3 for curvature >= 0, or the inverse of that
    f (its mirror across the diagonal) for curvature < 0: "center" gives
    s f(x); "one-end" gives -1 + 2 s f((x + 1) / 2) gentle at the start,
    1 - 2 s f((1 - x) / 2) gentle at the end. The input is clamped to
    -1..1 and NaN counts as 0.
    """
    if math.isnan(value):
        value = 0.0
    x = min(1.0, max(-1.0, value))
    c = clamp_curvature(curvature)
    k = abs(c) / 100.0
    s = clamp_output_range(output_range) / 100.0

    def f(t: float) -> float:
        return _cubic(t, k) if c >= 0 else _cubic_inverse(t, k)

    if shape == "one-end":
        if gentle_end == "end":
            result = 1.0 - 2.0 * s * f((1.0 - x) / 2.0)
        else:
            result = -1.0 + 2.0 * s * f((x + 1.0) / 2.0)
    else:
        result = s * f(x)
    return min(1.0, max(-1.0, result))


# Curvature -100 is a cube root: its slope at the middle is unbounded, so
# the slope given to a Bezier handle is capped (the curve stays within 1 %
# of the Basic curve for every Curvature down to -90).
BEZIER_SLOPE_MAX = 10.0


def basic_to_bezier(
    *,
    shape: str,
    gentle_end: str,
    curvature: int,
    output_range: int,
) -> tuple[list[tuple[float, float]], list[float]]:
    """Points on the Basic curve (sensitivity()) and the curve's exact slope
    at each, for a smooth Cubic Bezier Spline Response Curve when a curve
    turns Advanced (05 S155). Points at x = -1, 0, 1; also -0.5 and 0.5
    when Curvature is negative (that curve is steep at the middle and
    flat at the ends, so it needs the extra two)."""
    xs = [-1.0, -0.5, 0.0, 0.5, 1.0] if curvature < 0 else [-1.0, 0.0, 1.0]

    def y_at(x: float) -> float:
        return sensitivity(
            x,
            curvature=curvature,
            output_range=output_range,
            shape=shape,
            gentle_end=gentle_end,
        )

    step = 1e-4
    points = []
    slopes = []
    for x in xs:
        lo = max(-1.0, x - step)
        hi = min(1.0, x + step)
        slope = (y_at(hi) - y_at(lo)) / (hi - lo)
        slopes.append(min(BEZIER_SLOPE_MAX, max(-BEZIER_SLOPE_MAX, slope)))
        points.append((float(x), float(y_at(x))))
    return points, slopes
