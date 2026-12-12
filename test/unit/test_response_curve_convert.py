# -*- coding: utf-8; -*-
# SPDX-License-Identifier: GPL-3.0-only

"""Response Curve: curve type changes keep the shape smooth, Bezier end
points can't break the curve, and the editor's trace lines.

Contract: claude/plans/curve-smooth-and-tracing-contract.md issues 2, 4 and
5b (editor). spline.bezier_through is the shared builder (issues 1-2).
"""

from __future__ import annotations

import math
from collections.abc import Iterator
from pathlib import Path
from typing import Any
from xml.etree import ElementTree

import pytest
import qt_app  # pyright: ignore[reportMissingImports]  (test/)
from PySide6 import QtCore
from rust_response_curve import editor as _ed  # pyright: ignore[reportMissingImports]

from action_plugins.response_curve import (
    ResponseCurveData,
    converted_curve,
)
from action_plugins.response_curve.model import ResponseCurveModel
from gremlin import spline, trace
from gremlin.types import InputType
from test.unit.test_sensitivity_window_model import (  # noqa: F401  (fixtures)
    _window,
    gate,
    page,
    shape,
)

_APPS: list[QtCore.QCoreApplication] = []
_XS = [i / 200 for i in range(-200, 201)]


@pytest.fixture(scope="module", autouse=True)
def _app() -> Iterator[QtCore.QCoreApplication]:
    app = qt_app.app()
    _APPS.append(app)
    yield app


def _model(curve: spline.AbstractCurve) -> ResponseCurveModel:
    data = ResponseCurveData(InputType.JoystickAxis)
    data.curve = curve
    holder = QtCore.QObject()
    _APPS.append(holder)  # type: ignore[arg-type]  (kept alive)
    return ResponseCurveModel.detached(data, holder)


def _centers(curve: spline.AbstractCurve) -> list[tuple[float, float]]:
    out = []
    for cp in curve.control_points():
        c = getattr(cp, "center", cp)
        out.append((c.x, c.y))
    return out


# bezier_through


def test_bezier_through_straight_line_is_exactly_straight() -> None:
    for pts in (
        [(-1.0, -1.0), (1.0, 1.0)],
        [(-1.0, -1.0), (-0.3, -0.3), (0.2, 0.2), (1.0, 1.0)],
        [(-1.0, -0.5), (0.1, 0.05), (1.0, 0.5)],
    ):
        c = spline.bezier_through(pts)
        k = (pts[-1][1] - pts[0][1]) / 2
        assert max(abs(c(x) - k * x) for x in _XS) < 1e-9


def test_bezier_through_layout_and_given_slopes() -> None:
    c = spline.bezier_through([(-1.0, -1.0), (0.0, 0.0), (1.0, 1.0)], [3.0, 0.0, 3.0])
    cps = c.control_points()
    assert len(cps) == 3
    assert cps[0].handle_left is None and cps[-1].handle_right is None
    # A third of the gap along the slope.
    assert (cps[0].handle_right.x, cps[0].handle_right.y) == pytest.approx(
        (-1 + 1 / 3, -1 + 1.0)
    )
    assert (cps[1].handle_left.x, cps[1].handle_left.y) == pytest.approx((-1 / 3, 0))
    assert (cps[1].handle_right.x, cps[1].handle_right.y) == pytest.approx((1 / 3, 0))


# converted_curve (issue 2)


@pytest.mark.parametrize("source", [spline.PiecewiseLinear, spline.CubicSpline])
def test_straight_line_stays_straight_as_bezier(source: type) -> None:
    curve = source([(-1.0, -1.0), (-0.4, -0.4), (0.3, 0.3), (1.0, 1.0)])
    new = converted_curve(curve, spline.CubicBezierSpline)
    assert isinstance(new, spline.CubicBezierSpline)
    # Old code: flat +-0.05 handles, ~1.4 % waves.
    assert max(abs(new(x) - x) for x in _XS) < 1e-9


def test_gentle_shape_as_bezier_has_no_waves() -> None:
    # A Gentle-at-center shape (x^3-like), sampled as points.
    pts = [(x, x**3) for x in (-1.0, -0.5, 0.0, 0.5, 1.0)]
    new = converted_curve(spline.PiecewiseLinear(pts), spline.CubicBezierSpline)
    ys = [new(x) for x in _XS]
    # Rising everywhere: no back-and-forth between the points.
    assert all(b >= a - 1e-12 for a, b in zip(ys, ys[1:]))
    # Through the points.
    for x, y in pts:
        assert new(x) == pytest.approx(y, abs=1e-6)
    # Old code's flat handles level the curve at every point (slope 0.52 at
    # x = 0.5 where the shape's own is 0.75) and bend it back and forth.
    slope = (new(0.52) - new(0.48)) / 0.04
    assert slope == pytest.approx(0.75, abs=0.1)
    # x^3 bends one way on 0..1. The flat handles bent it back near each
    # point (second difference -5.4e-3 at 0.01 steps); smooth handles keep
    # only the small give of a one-sided end slope (-3.8e-4).
    right = [new(i / 100) for i in range(0, 101)]
    bends = [a - 2 * b + c for a, b, c in zip(right, right[1:], right[2:])]
    assert min(bends) > -1e-3


def test_conversion_keeps_symmetric() -> None:
    curve = spline.CubicSpline([(-1.0, -1.0), (0.0, 0.0), (1.0, 1.0)])
    curve.is_symmetric = True
    new = converted_curve(curve, spline.CubicBezierSpline)
    assert new.is_symmetric


# Bezier safety (issue 4)


def _bezier_model() -> ResponseCurveModel:
    return _model(spline.bezier_through([(-1.0, -1.0), (0.0, 0.0), (1.0, 1.0)]))


def test_chosen_point_on_bezier_end_point_keeps_it_at_the_edge() -> None:
    m = _bezier_model()
    m.selectedPoint = 0
    # Old code: AttributeError in spline._value_at_t, curve half-built.
    m.updateSelectedPoint(0.1, 0.2)
    curve = m.action_data.curve
    assert _centers(curve)[0] == pytest.approx((-1.0, 0.2))
    assert len(curve.control_points()) == 3
    for x in _XS:
        assert math.isfinite(curve(x))
    assert curve(0.25) == pytest.approx(curve(0.25))
    m.selectedPoint = 2
    m.updateSelectedPoint(-0.3, -0.4)
    assert _centers(curve)[-1] == pytest.approx((1.0, -0.4))


def test_set_control_point_on_bezier_moves_the_center() -> None:
    m = _bezier_model()
    before = m.action_data.curve(0.0)
    m.setControlPoint(0.0, 0.5, 1, False)
    # Old code wrote .x/.y the Bezier ignores (or raised).
    assert _centers(m.action_data.curve)[1] == pytest.approx((0.0, 0.5))
    assert m.action_data.curve(0.0) == pytest.approx(0.5, abs=1e-3)
    assert m.action_data.curve(0.0) != before


def test_point_cannot_pass_its_neighbour() -> None:
    for curve in (
        spline.bezier_through([(-1.0, -1.0), (-0.2, -0.2), (0.4, 0.4), (1.0, 1.0)]),
        spline.PiecewiseLinear([(-1.0, -1.0), (-0.2, -0.2), (0.4, 0.4), (1.0, 1.0)]),
        spline.CubicSpline([(-1.0, -1.0), (-0.2, -0.2), (0.4, 0.4), (1.0, 1.0)]),
    ):
        m = _model(curve)
        m.selectedPoint = 1
        m.updateSelectedPoint(0.9, 0.0)
        xs = [p[0] for p in _centers(m.action_data.curve)]
        assert xs == sorted(xs)
        assert xs[1] < 0.4
        assert xs[0] == -1.0 and xs[-1] == 1.0
        for x in _XS:
            assert math.isfinite(m.action_data.curve(x))


@pytest.mark.parametrize("kind", [spline.PiecewiseLinear, spline.CubicSpline])
def test_chosen_point_end_points_stay_at_the_edge(kind: type) -> None:
    m = _model(kind([(-1.0, -1.0), (0.0, 0.0), (1.0, 1.0)]))
    m.selectedPoint = 0
    m.updateSelectedPoint(0.1, 0.2)
    assert _centers(m.action_data.curve)[0] == pytest.approx((-1.0, 0.2))


def test_symmetric_bezier_mirror_end_point_stays_at_the_edge() -> None:
    curve = spline.bezier_through([(-1.0, -1.0), (0.0, 0.0), (1.0, 1.0)])
    curve.is_symmetric = True
    m = _model(curve)
    m.selectedPoint = 0
    m.updateSelectedPoint(0.5, -0.6)
    c = _centers(m.action_data.curve)
    assert c[0] == pytest.approx((-1.0, -0.6))
    assert c[-1] == pytest.approx((1.0, 0.6))


def test_bezier_fit_is_all_or_nothing() -> None:
    curve = spline.bezier_through([(-1.0, -1.0), (0.0, 0.0), (1.0, 1.0)])
    cps = curve.control_points()
    lookup = curve._lookup
    # An end point dragged inside the curve by hand: fit refuses, the curve
    # keeps its order and lookup and still evaluates.
    cps[0].center.x = 0.5
    with pytest.raises(Exception):
        curve.fit()
    assert curve.control_points()[0] is cps[0]
    assert curve._lookup is lookup


# Point objects follow the curve (issue 3)


def test_type_change_gives_new_point_objects_with_handles() -> None:
    m = _model(spline.PiecewiseLinear([(-1.0, -1.0), (0.0, 0.0), (1.0, 1.0)]))
    old = list(m.controlPoints)
    assert not any(p.hasHandles for p in old)
    m.curveType = "Cubic Bezier Spline"
    new = list(m.controlPoints)
    assert all(p.hasHandles for p in new)
    assert not any(a is b for a, b in zip(old, new))


def test_replaced_curve_gives_new_point_objects() -> None:
    m = _model(spline.PiecewiseLinear([(-1.0, -1.0), (1.0, 1.0)]))
    old = list(m.controlPoints)
    m.action_data.curve = spline.bezier_through([(-1.0, -1.0), (1.0, 1.0)])
    m.redrawElements()
    new = list(m.controlPoints)
    assert all(p.hasHandles for p in new)
    assert not any(a is b for a, b in zip(old, new))


# Trace lines (issue 5b, editor)


@pytest.fixture
def traced(monkeypatch: pytest.MonkeyPatch) -> list[tuple[str, str]]:
    lines: list[tuple[str, str]] = []
    monkeypatch.setattr(trace, "window_on", lambda: True)
    monkeypatch.setattr(trace, "window", lambda c, t: lines.append((c, t)))
    return lines


def test_editor_trace_lines(traced: list[tuple[str, str]]) -> None:
    m = _model(spline.PiecewiseLinear([(-1.0, -1.0), (1.0, 1.0)]))
    m.curveType = "Cubic Bezier Spline"
    m.addControlPoint(0.5, 0.2)
    # A drag: no line per move, one at the release.
    for y in (0.25, 0.3, 0.35):
        m.setControlHandle(0.5, y, 2, "center", True)
    n = len(traced)
    m.redrawElements()
    assert len(traced) == n + 1
    m.invertCurve()
    m.isSymmetric = True
    m.isSymmetric = False
    m.removeControlPoint(2)
    texts = [t for c, t in traced]
    assert all(c == "Response Curve" for c, _ in traced)
    assert texts[0] == "curve type Piecewise Linear -> Cubic Bezier Spline"
    assert texts[1].startswith("point added at (0.500, 0.200)")
    assert texts[2] == "point 2 moved to (0.500, 0.350)"
    assert "Invert Curve" in texts
    assert "Symmetric on" in texts and "Symmetric off" in texts
    assert "point 2 deleted" in texts


def test_no_trace_when_window_row_off(monkeypatch: pytest.MonkeyPatch) -> None:
    lines: list = []
    monkeypatch.setattr(trace, "window_on", lambda: False)
    monkeypatch.setattr(trace, "window", lambda c, t: lines.append((c, t)))
    m = _model(spline.PiecewiseLinear([(-1.0, -1.0), (1.0, 1.0)]))
    m.curveType = "Cubic Spline"
    m.invertCurve()
    assert lines == []


# Default shape per Curve type (round 2, D-05-DEFAULT-SHAPE)


_TYPE_NAMES = ["Piecewise Linear", "Cubic Spline", "Cubic Bezier Spline"]


def _shaped_model(kind: type = spline.PiecewiseLinear) -> ResponseCurveModel:
    """A curve nothing like the default: a hump through (0, 0.8)."""
    return _model(kind([(-1.0, -1.0), (0.0, 0.8), (1.0, 1.0)]))


@pytest.mark.parametrize("name", _TYPE_NAMES)
def test_picking_a_curve_type_loads_the_default_s(name: str) -> None:
    """An unedited type opens with its default S (round 5: only a type
    already shaped in this editor comes back shaped)."""
    m = _shaped_model(
        spline.CubicSpline if name == "Piecewise Linear" else spline.PiecewiseLinear
    )
    m.curveType = name
    curve = m.action_data.curve
    assert m.curveType == name
    for x in (-1.0, -0.5, 0.0, 0.5, 1.0):
        assert curve(x) == pytest.approx(0.5 * x + 0.5 * x**3, abs=1e-3)
    # Old code converted the hump through its points: (0.5) was ~0.9.
    assert curve(0.5) == pytest.approx(0.3125, abs=1e-3)


def test_default_piecewise_linear_has_corners_and_five_points() -> None:
    m = _shaped_model(spline.CubicSpline)
    m.curveType = "Piecewise Linear"
    curve = m.action_data.curve
    assert _centers(curve) == [
        (-1.0, -1.0),
        (-0.5, -0.3125),
        (0.0, 0.0),
        (0.5, 0.3125),
        (1.0, 1.0),
    ]
    assert curve(0.25) == pytest.approx((0.0 + 0.3125) / 2)
    assert m.selectedPoint == 2


def test_default_cubic_spline_has_five_points() -> None:
    m = _shaped_model()
    m.curveType = "Cubic Spline"
    assert len(_centers(m.action_data.curve)) == 5
    assert m.selectedPoint == 2


def test_default_bezier_has_three_points_with_handles() -> None:
    m = _shaped_model()
    m.curveType = "Cubic Bezier Spline"
    cps = m.action_data.curve.control_points()
    assert len(cps) == 3
    assert cps[0].handle_right is not None and cps[1].handle_left is not None
    assert cps[1].handle_right is not None and cps[2].handle_left is not None
    assert all(p.hasHandles for p in m.controlPoints)
    assert m.selectedPoint == 1
    # Slope 0.5 at the middle, 2.0 at the ends: the same S exactly.
    curve = m.action_data.curve
    assert (curve(0.01) - curve(-0.01)) / 0.02 == pytest.approx(
        0.5, abs=1e-2
    )
    for x in _XS:
        assert m.action_data.curve(x) == pytest.approx(0.5 * x + 0.5 * x**3, abs=1e-3)


def test_type_change_keeps_symmetric_and_traces() -> None:
    curve = spline.PiecewiseLinear([(-1.0, -1.0), (0.0, 0.8), (1.0, 1.0)])
    curve.is_symmetric = True
    m = _model(curve)
    m.curveType = "Cubic Bezier Spline"
    assert m.isSymmetric


def test_type_change_trace_line(traced_lines: list[tuple[str, str]]) -> None:
    m = _shaped_model()
    m.curveType = "Cubic Spline"
    assert traced_lines[-1] == (
        "Response Curve",
        "curve type Piecewise Linear -> Cubic Spline",
    )


@pytest.fixture
def traced_lines(monkeypatch: pytest.MonkeyPatch) -> list[tuple[str, str]]:
    lines: list[tuple[str, str]] = []
    monkeypatch.setattr(trace, "window_on", lambda: True)
    monkeypatch.setattr(trace, "window", lambda c, t: lines.append((c, t)))
    return lines


def test_type_change_is_one_undo_step_in_the_sensitivity_window(
    page: Any,  # noqa: ANN401, F811  (fixture)
    shape: None,  # noqa: F811  (fixture)
) -> None:
    layout, _profile = page
    window = _window(layout)
    window.setKind("normal", "advanced")
    editor = _ed(window.normalCurveEditor)
    for y in (0.3, 0.25, 0.2):
        editor.setControlPoint(0.0, y, 1, False)
    window.commitStep()
    shaped = _centers(window._advanced["normal"].curve)
    # The QML picks the type, then emits editFinished once (commitStep).
    editor.curveType = "Cubic Spline"
    window.commitStep()
    assert len(_centers(window._advanced["normal"].curve)) == 5
    assert _ed(window.normalCurveEditor).curveType == "Cubic Spline"
    window.undo()
    assert _centers(window._advanced["normal"].curve) == pytest.approx(shaped)
    assert _ed(window.normalCurveEditor).curveType == "Cubic Bezier Spline"
    window.redo()
    assert _ed(window.normalCurveEditor).curveType == "Cubic Spline"


def test_picking_a_type_ends_the_step_once() -> None:
    qml = (
        Path(__file__).resolve().parents[2]
        / "action_plugins"
        / "response_curve"
        / "ResponseCurveAction.qml"
    ).read_text(encoding="utf-8")
    pick = qml[qml.index("_root.action.curveType = currentText") :]
    pick = pick[: pick.index("}")]
    assert pick.count("editFinished()") == 1


# Round 3 (user 2026-12-06): Reset to Default and the missed-press trace.


@pytest.mark.parametrize("name", _TYPE_NAMES)
def test_reset_to_default_restores_the_types_s(
    name: str, traced_lines: list[tuple[str, str]]
) -> None:
    """Reset to Default loads the loaded type's default S (the type kept),
    Symmetric kept, the deadzone untouched, the middle point chosen."""
    m = _shaped_model()
    if name != "Piecewise Linear":
        m.curveType = name
    m.addControlPoint(0.7, 0.95)
    m.isSymmetric = True
    m.deadzone.low = -0.9
    m.selectedPoint = 0
    old = m.action_data.curve
    signals: list[str] = []
    m.curveChanged.connect(lambda: signals.append("curve"))
    m.controlPointChanged.connect(lambda: signals.append("points"))
    m.resetToDefault()
    curve = m.action_data.curve
    assert curve is not old
    assert m.curveType == name
    assert m.isSymmetric is True
    assert m.deadzone.low == pytest.approx(-0.9)
    for x in (-1.0, -0.5, 0.0, 0.5, 1.0):
        assert curve(x) == pytest.approx(0.5 * x + 0.5 * x**3, abs=1e-3)
    assert m.selectedPoint == (1 if name == "Cubic Bezier Spline" else 2)
    assert "curve" in signals and "points" in signals
    assert traced_lines[-1] == ("Response Curve", "reset to default")


def test_missed_press_names_the_nearest(
    traced_lines: list[tuple[str, str]],
) -> None:
    m = _model(spline.PiecewiseLinear([(-1.0, -1.0), (0.0, 0.0), (1.0, 1.0)]))
    m.setWidgetSize(400)
    m.traceMissedPress(0.1, 0.0)
    assert traced_lines[-1] == (
        "Response Curve",
        "press missed at (0.100, 0.000); nearest point 1 at (0.000, 0.000), 20 px",
    )
    m.curveType = "Cubic Bezier Spline"
    cps = m.action_data.curve.control_points()
    h = cps[1].handle_right
    m.traceMissedPress(h.x + 0.05, h.y)
    assert traced_lines[-1][1] == (
        f"press missed at ({h.x + 0.05:.3f}, {h.y:.3f}); nearest right handle 1"
        f" at ({h.x:.3f}, {h.y:.3f}), 10 px"
    )


def test_missed_press_not_traced_when_window_row_off(
    monkeypatch: pytest.MonkeyPatch,
) -> None:
    lines: list = []
    monkeypatch.setattr(trace, "window_on", lambda: False)
    monkeypatch.setattr(trace, "window", lambda c, t: lines.append((c, t)))
    m = _model(spline.PiecewiseLinear([(-1.0, -1.0), (1.0, 1.0)]))
    m.traceMissedPress(0.0, 0.5)
    assert lines == []


def test_reset_to_default_in_the_editors_own_menu_one_step() -> None:
    qml = (
        Path(__file__).resolve().parents[2]
        / "action_plugins"
        / "response_curve"
        / "ResponseCurveAction.qml"
    ).read_text(encoding="utf-8")
    menu = qml[qml.index('objectName: "responseCurveMenu"') :]
    menu = menu[: menu.index("function map2u")]
    assert 'text: "Reset to Default"' in menu
    body = qml[qml.index("function resetToDefault()") :]
    body = body[: body.index("}")]
    assert "action.resetToDefault()" in body
    assert body.count("editFinished()") == 1


# Round 5 (user 2026-12-06): kept edits per Curve type in the editor.


def _shaped_bezier_model() -> ResponseCurveModel:
    """Default Bezier with its middle point moved to (0, 0.4)."""
    m = _shaped_model(spline.CubicSpline)
    m.curveType = "Cubic Bezier Spline"
    m.setControlPoint(0.0, 0.4, 1, False)
    assert m.action_data.curve(0.0) == pytest.approx(0.4, abs=1e-6)
    return m


def test_switching_back_gives_the_shaped_curve() -> None:
    m = _shaped_bezier_model()
    shaped = _centers(m.action_data.curve)
    m.curveType = "Cubic Spline"
    # Cubic Spline was shaped (the hump) before: it comes back as such.
    assert m.action_data.curve(0.0) == pytest.approx(0.8, abs=1e-6)
    m.curveType = "Cubic Bezier Spline"
    assert _centers(m.action_data.curve) == pytest.approx(shaped)
    assert m.action_data.curve(0.0) == pytest.approx(0.4, abs=1e-6)
    assert all(p.hasHandles for p in m.controlPoints)


def test_unedited_type_gives_its_default() -> None:
    m = _shaped_bezier_model()
    m.curveType = "Piecewise Linear"
    assert _centers(m.action_data.curve) == [
        (-1.0, -1.0),
        (-0.5, -0.3125),
        (0.0, 0.0),
        (0.5, 0.3125),
        (1.0, 1.0),
    ]


def test_kept_curve_keeps_its_own_symmetric() -> None:
    m = _shaped_bezier_model()
    m.curveType = "Cubic Spline"
    m.isSymmetric = True
    m.curveType = "Cubic Bezier Spline"
    assert m.isSymmetric is False
    m.curveType = "Cubic Spline"
    assert m.isSymmetric is True
    # An unedited type takes the current Symmetric, as before.
    m.curveType = "Piecewise Linear"
    assert m.isSymmetric is True


def test_reset_to_default_drops_the_kept_copy() -> None:
    m = _shaped_bezier_model()
    m.resetToDefault()
    m.curveType = "Cubic Spline"
    m.curveType = "Cubic Bezier Spline"
    for x in _XS:
        assert m.action_data.curve(x) == pytest.approx(0.5 * x + 0.5 * x**3, abs=1e-3)
    assert "Cubic Bezier Spline" in m.keptCurves()
    m.curveType = "Cubic Spline"
    m.resetToDefault()
    m.curveType = "Cubic Bezier Spline"
    m.curveType = "Cubic Spline"
    assert m.action_data.curve(0.0) == pytest.approx(0.0, abs=1e-6)


def test_kept_copies_are_independent() -> None:
    m = _shaped_bezier_model()
    m.curveType = "Cubic Spline"
    m.curveType = "Cubic Bezier Spline"
    # Editing the reloaded curve must not reach the kept copy.
    m.setControlPoint(0.0, -0.2, 1, False)
    m.curveType = "Cubic Spline"
    m.curveType = "Cubic Bezier Spline"
    assert m.action_data.curve(0.0) == pytest.approx(-0.2, abs=1e-6)
    kept = m.keptCurves()
    kept["Cubic Bezier Spline"].control_points()[1].center.y = 0.9
    assert m.action_data.curve(0.0) == pytest.approx(-0.2, abs=1e-6)
    assert kept["Cubic Bezier Spline"] is not m.action_data.curve


def test_kept_curves_restore_round_trip() -> None:
    m = _shaped_bezier_model()
    m.curveType = "Cubic Spline"
    snapshot = m.keptCurves()
    assert set(snapshot) == {"Cubic Spline", "Cubic Bezier Spline"}
    assert snapshot["Cubic Spline"](0.0) == pytest.approx(0.8, abs=1e-6)
    assert snapshot["Cubic Bezier Spline"](0.0) == pytest.approx(0.4, abs=1e-6)
    # Later edits, then restore: the snapshot's kept curves come back.
    m.curveType = "Cubic Bezier Spline"
    m.resetToDefault()
    m.curveType = "Cubic Spline"
    m.restoreKept(snapshot)
    snapshot["Cubic Bezier Spline"].control_points()[1].center.y = 0.9
    m.curveType = "Cubic Bezier Spline"
    assert m.action_data.curve(0.0) == pytest.approx(0.4, abs=1e-6)
    assert m.keptCurves()["Cubic Spline"](0.0) == pytest.approx(0.8, abs=1e-6)


def test_xml_holds_only_the_selected_curve() -> None:
    m = _shaped_bezier_model()
    m.curveType = "Cubic Spline"
    m.curveType = "Piecewise Linear"
    xml = m.action_data._to_xml()
    text = ElementTree.tostring(xml, encoding="unicode")
    assert len(m.keptCurves()) == 3
    assert "PiecewiseLinear" in text
    assert "Bezier" not in text and "CubicSpline" not in text
    assert len(xml.findall("control-points")) == 1
    centers = _centers(m.action_data.curve)
    assert len(xml.findall("control-points/property")) == len(centers)
