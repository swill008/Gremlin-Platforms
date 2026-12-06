# -*- coding: utf-8; -*-
# SPDX-License-Identifier: GPL-3.0-only

"""Axis shaping maths shared by the Response Curve action, the Axis
Sensitivity action (05 S152) and OSC's axis inputs (S161). Pure, no Qt."""

from __future__ import annotations

import math

# Axis Sensitivity limits (05 S151, S152): within them the output keeps
# rising over the whole travel.
CURVATURE_MIN, CURVATURE_MAX = -50, 90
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


def sensitivity(
    value: float,
    *,
    curvature: int,
    output_range: int,
    shape: str = "center",
    gentle_end: str = "start",
) -> float:
    """The axis value after Axis Sensitivity (05 S152).

    With k = curvature / 100, s = output_range / 100 and
    f(t) = (1 - k) t + k t^3: "center" gives s f(x); "one-end" gives
    -1 + 2 s f((x + 1) / 2) gentle at the start, 1 - 2 s f((1 - x) / 2)
    gentle at the end. The input is clamped to -1..1 and NaN counts as 0.
    """
    if math.isnan(value):
        value = 0.0
    x = min(1.0, max(-1.0, value))
    k = clamp_curvature(curvature) / 100.0
    s = clamp_output_range(output_range) / 100.0

    def f(t: float) -> float:
        return (1.0 - k) * t + k * t**3

    if shape == "one-end":
        if gentle_end == "end":
            result = 1.0 - 2.0 * s * f((1.0 - x) / 2.0)
        else:
            result = -1.0 + 2.0 * s * f((x + 1.0) / 2.0)
    else:
        result = s * f(x)
    return min(1.0, max(-1.0, result))


def basic_to_points(
    *,
    shape: str,
    gentle_end: str,
    curvature: int,
    output_range: int,
    count: int = 9,
) -> list[tuple[float, float]]:
    """Points on the Basic curve (sensitivity()) at count evenly spaced
    x from -1 to 1, both ends included, for a Piecewise Linear Response
    Curve when a curve turns Advanced (05 S155)."""
    if count < 2:
        raise ValueError(f"count must be at least 2, got {count}")
    points = []
    for i in range(count):
        x = -1.0 if i == 0 else 1.0 if i == count - 1 else -1.0 + 2.0 * i / (count - 1)
        y = sensitivity(
            x,
            curvature=curvature,
            output_range=output_range,
            shape=shape,
            gentle_end=gentle_end,
        )
        points.append((float(x), float(y)))
    return points
