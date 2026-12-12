# -*- coding: utf-8; -*-
# SPDX-License-Identifier: GPL-3.0-only

"""Axis Sensitivity: the maths (05 S152), saving (S154), the functor and
the editor's model (S151)."""

from __future__ import annotations

import sys

sys.path.append(".")

import math
import pathlib
from collections.abc import Iterator
from unittest import mock
from xml.etree import ElementTree

import pytest
import qt_app  # pyright: ignore[reportMissingImports]  (test/)
from PySide6 import QtCore

from action_plugins.axis_sensitivity import (
    AxisSensitivityData,
    AxisSensitivityFunctor,
)
from action_plugins.axis_sensitivity.model import (
    GRAPH_SAMPLES,
    AxisSensitivityModel,
)
from gremlin import axis_shaping
from gremlin.axis_shaping import (
    CURVATURE_MAX,
    CURVATURE_MIN,
    OUTPUT_MAX,
    OUTPUT_MIN,
    sensitivity,
)
from gremlin.base_classes import Value
from gremlin.profile import Library
from gremlin.types import InputType

_ROOT = pathlib.Path(__file__).resolve().parents[2]
_MODES = [("center", "start"), ("one-end", "start"), ("one-end", "end")]


@pytest.fixture(scope="module")
def _app() -> Iterator[QtCore.QCoreApplication]:
    app = qt_app.app()
    yield app


# --- maths (S152) -----------------------------------------------------------


@pytest.mark.parametrize("k", [CURVATURE_MIN, -20, 0, 35, CURVATURE_MAX])
@pytest.mark.parametrize("s", [OUTPUT_MIN, 50, OUTPUT_MAX])
def test_center_ends_and_centre(k: int, s: int) -> None:
    f = lambda x: sensitivity(x, curvature=k, output_range=s)  # noqa: E731
    assert f(0.0) == 0.0
    assert f(1.0) == pytest.approx(s / 100)
    assert f(-1.0) == pytest.approx(-s / 100)
    # Symmetric around the centre.
    for x in (0.1, 0.37, 0.8):
        assert f(-x) == pytest.approx(-f(x))


@pytest.mark.parametrize("k", [CURVATURE_MIN, 0, CURVATURE_MAX])
@pytest.mark.parametrize("s", [OUTPUT_MIN, 50, OUTPUT_MAX])
def test_one_end_ends(k: int, s: int) -> None:
    start = lambda x: sensitivity(  # noqa: E731
        x, curvature=k, output_range=s, shape="one-end", gentle_end="start"
    )
    end = lambda x: sensitivity(  # noqa: E731
        x, curvature=k, output_range=s, shape="one-end", gentle_end="end"
    )
    # The gentle end stays put; full travel reaches Output range of the way.
    assert start(-1.0) == pytest.approx(-1.0)
    assert start(1.0) == pytest.approx(-1.0 + 2 * s / 100)
    assert end(1.0) == pytest.approx(1.0)
    assert end(-1.0) == pytest.approx(1.0 - 2 * s / 100)


def test_formula_values() -> None:
    # k = 0.5, s = 1: f(t) = 0.5 t + 0.5 t^3.
    assert sensitivity(0.5, curvature=50, output_range=100) == pytest.approx(0.3125)
    # One end, start, k = 0, s = 0.5 (analysis 05 table).
    vals = [
        sensitivity(x, curvature=0, output_range=50, shape="one-end")
        for x in (-1, -0.5, 0, 0.5, 1)
    ]
    assert vals == pytest.approx([-1, -0.75, -0.5, -0.25, 0])
    # One end, end mirrors start.
    for x in (-0.6, 0.1, 0.7):
        a = sensitivity(x, curvature=60, output_range=70, shape="one-end")
        b = sensitivity(
            -x, curvature=60, output_range=70, shape="one-end", gentle_end="end"
        )
        assert b == pytest.approx(-a)


def test_unchanged_at_defaults() -> None:
    for shape, gentle in _MODES:
        for x in (-1, -0.3, 0, 0.42, 1):
            assert sensitivity(
                x, curvature=0, output_range=100, shape=shape, gentle_end=gentle
            ) == pytest.approx(x)


def test_rising_for_every_allowed_value() -> None:
    xs = [-1 + 2 * i / 400 for i in range(401)]
    for shape, gentle in _MODES:
        for k in range(CURVATURE_MIN, CURVATURE_MAX + 1):
            for s in range(OUTPUT_MIN, OUTPUT_MAX + 1, 5):
                ys = [
                    sensitivity(
                        x, curvature=k, output_range=s, shape=shape, gentle_end=gentle
                    )
                    for x in xs
                ]
                assert all(b > a for a, b in zip(ys, ys[1:])), (shape, gentle, k, s)


def test_curvature_range() -> None:
    assert (CURVATURE_MIN, CURVATURE_MAX) == (-100, 100)
    assert axis_shaping.clamp_curvature(-100) == -100
    assert axis_shaping.clamp_curvature(100) == 100


_XS = [-1 + 2 * i / 200 for i in range(201)]


@pytest.mark.parametrize("mode", _MODES)
def test_negative_is_the_mirror_of_positive(mode: tuple[str, str]) -> None:
    # f_{-c}(f_c(x)) = x and f_c(f_{-c}(x)) = x (mirror across the diagonal).
    shape, gentle = mode
    for c in range(1, CURVATURE_MAX + 1):
        kw = dict(output_range=100, shape=shape, gentle_end=gentle)
        for x in _XS:
            y = sensitivity(x, curvature=c, **kw)
            assert abs(sensitivity(y, curvature=-c, **kw) - x) < 1e-9, (c, x)
            y = sensitivity(x, curvature=-c, **kw)
            assert abs(sensitivity(y, curvature=c, **kw) - x) < 1e-9, (c, x)


def test_negative_closed_form_values() -> None:
    # -100 is the inverse of t^3: the cube root.
    for x in (-1, -0.5, -0.008, 0, 0.001, 0.125, 0.9, 1):
        want = math.copysign(abs(x) ** (1 / 3), x)
        assert sensitivity(x, curvature=-100, output_range=100) == pytest.approx(
            want, abs=1e-12
        )
    # -50 at y = 0.3125 is 0.5 (f_50(0.5) = 0.3125), scaled by the range.
    assert sensitivity(0.3125, curvature=-50, output_range=100) == pytest.approx(
        0.5, abs=1e-12
    )
    # Negative curvature is quicker near the centre.
    assert sensitivity(0.1, curvature=-40, output_range=100) > 0.1


def test_negative_center_is_odd_and_ends_hold() -> None:
    for c in range(CURVATURE_MIN, 0):
        for s in (OUTPUT_MIN, 55, OUTPUT_MAX):
            kw = dict(curvature=c, output_range=s)
            assert sensitivity(0.0, **kw) == 0.0
            assert sensitivity(1.0, **kw) == pytest.approx(s / 100, abs=1e-12)
            assert sensitivity(-1.0, **kw) == pytest.approx(-s / 100, abs=1e-12)
            for x in (0.03, 0.4, 0.77):
                assert sensitivity(-x, **kw) == -sensitivity(x, **kw)
            st = dict(kw, shape="one-end")
            assert sensitivity(-1.0, **st) == pytest.approx(-1.0, abs=1e-12)
            assert sensitivity(1.0, **st) == pytest.approx(-1 + 2 * s / 100, abs=1e-12)


def test_continuous_through_zero() -> None:
    # +1 and -1 sit either side of the unchanged line, about equally far.
    for shape, gentle in _MODES:
        kw = dict(output_range=100, shape=shape, gentle_end=gentle)
        for x in _XS:
            up = sensitivity(x, curvature=1, **kw) - x
            down = sensitivity(x, curvature=-1, **kw) - x
            assert abs(up) < 0.01 and abs(down) < 0.01
            assert up + down == pytest.approx(0.0, abs=1e-3)


def test_settings_clamped() -> None:
    assert sensitivity(0.5, curvature=500, output_range=100) == sensitivity(
        0.5, curvature=CURVATURE_MAX, output_range=100
    )
    assert sensitivity(0.5, curvature=-500, output_range=100) == sensitivity(
        0.5, curvature=CURVATURE_MIN, output_range=100
    )
    assert sensitivity(1.0, curvature=0, output_range=0) == pytest.approx(0.1)
    assert sensitivity(1.0, curvature=0, output_range=300) == pytest.approx(1.0)
    assert axis_shaping.clamp_curvature(float("nan")) == 0
    assert axis_shaping.clamp_output_range(float("nan")) == OUTPUT_MAX
    assert axis_shaping.clamp_curvature(12.4) == 12


def test_input_clamped_and_nan() -> None:
    for shape, gentle in _MODES:
        kw = dict(curvature=40, output_range=80, shape=shape, gentle_end=gentle)
        assert sensitivity(3.0, **kw) == sensitivity(1.0, **kw)
        assert sensitivity(-3.0, **kw) == sensitivity(-1.0, **kw)
        assert sensitivity(float("nan"), **kw) == sensitivity(0.0, **kw)
        assert not math.isnan(sensitivity(float("nan"), **kw))


# --- data, XML (S151, S154) --------------------------------------------------


def test_defaults_and_plugin_fields() -> None:
    d = AxisSensitivityData()
    assert (d.shape, d.gentle_end, d.curvature, d.output_range) == (
        "center",
        "start",
        0,
        100,
    )
    assert d.name == "Axis Sensitivity"
    assert d.tag == "axis-sensitivity"
    assert d.input_types == (InputType.JoystickAxis,)
    assert list(d.references()) == []


def _round_trip(d: AxisSensitivityData) -> AxisSensitivityData:
    node = d.to_xml()
    assert node is not None
    text = ElementTree.tostring(node, encoding="unicode")
    loaded = AxisSensitivityData()
    loaded.from_xml(ElementTree.fromstring(text), Library())
    return loaded


def test_xml_round_trip() -> None:
    d = AxisSensitivityData()
    d.shape, d.gentle_end, d.curvature, d.output_range = "one-end", "end", -35, 40
    loaded = _round_trip(d)
    assert loaded.id == d.id
    assert (loaded.shape, loaded.gentle_end, loaded.curvature, loaded.output_range) == (
        "one-end",
        "end",
        -35,
        40,
    )


def _set_property(node: ElementTree.Element, name: str, value: str) -> None:
    for prop in node.findall("property"):
        if prop.findtext("name") == name:
            value_node = prop.find("value")
            assert value_node is not None
            value_node.text = value
            return
    raise AssertionError(name)


def test_xml_bad_values_clamped() -> None:
    node = AxisSensitivityData().to_xml()
    assert node is not None
    _set_property(node, "curvature", "250")
    _set_property(node, "output-range", "3")
    _set_property(node, "shape", "sideways")
    _set_property(node, "gentle-end", "middle")
    loaded = AxisSensitivityData()
    loaded.from_xml(node, Library())
    assert loaded.curvature == CURVATURE_MAX
    assert loaded.output_range == OUTPUT_MIN
    assert loaded.shape == "center"
    assert loaded.gentle_end == "start"

    _set_property(node, "curvature", "-250")
    _set_property(node, "output-range", "1000")
    loaded.from_xml(node, Library())
    assert loaded.curvature == CURVATURE_MIN
    assert loaded.output_range == OUTPUT_MAX


# --- functor (S152) ----------------------------------------------------------


def test_functor_changes_value_in_place() -> None:
    d = AxisSensitivityData()
    d.curvature, d.output_range = 50, 80
    functor = AxisSensitivityFunctor(d)
    value = Value(0.5)
    functor(mock.MagicMock(), value)
    assert value.current == pytest.approx(
        sensitivity(0.5, curvature=50, output_range=80)
    )
    # Later actions see the changed value; the raw value stays.
    assert value.raw == 0.5


def test_functor_uses_current_not_raw() -> None:
    d = AxisSensitivityData()
    d.output_range = 50
    value = Value(1.0)
    value.current = -0.4
    AxisSensitivityFunctor(d)(mock.MagicMock(), value)
    assert value.current == pytest.approx(-0.2)


# --- editor model (S151) -----------------------------------------------------


def _model(data: AxisSensitivityData) -> AxisSensitivityModel:
    return AxisSensitivityModel(data, mock.MagicMock(), None, None, None)  # type: ignore[arg-type]


def test_model_properties(_app: QtCore.QCoreApplication) -> None:
    d = AxisSensitivityData()
    m = _model(d)
    seen: list[int] = []
    m.changed.connect(lambda: seen.append(1))

    m.setProperty("shape", "one-end")
    m.setProperty("gentleEnd", "end")
    m.setProperty("curvature", 30)
    m.setProperty("outputRange", 60)
    assert (d.shape, d.gentle_end, d.curvature, d.output_range) == (
        "one-end",
        "end",
        30,
        60,
    )
    assert m.property("shape") == "one-end"
    assert m.property("gentleEnd") == "end"
    assert m.property("curvature") == 30
    assert m.property("outputRange") == 60
    assert seen

    # Unknown choices are ignored; numbers set to the nearest end.
    m.setProperty("shape", "sideways")
    m.setProperty("gentleEnd", "middle")
    assert (d.shape, d.gentle_end) == ("one-end", "end")
    m.setProperty("curvature", 200)
    m.setProperty("outputRange", 0)
    assert (d.curvature, d.output_range) == (CURVATURE_MAX, OUTPUT_MIN)
    m.setProperty("curvature", -200)
    m.setProperty("outputRange", 999)
    assert (d.curvature, d.output_range) == (CURVATURE_MIN, OUTPUT_MAX)


def test_model_graph_values(_app: QtCore.QCoreApplication) -> None:
    d = AxisSensitivityData()
    m = _model(d)
    values = m.property("graphValues")
    assert len(values) == GRAPH_SAMPLES
    assert values[0] == pytest.approx(-1.0)
    assert values[-1] == pytest.approx(1.0)
    m.setProperty("outputRange", 50)
    m.setProperty("curvature", 60)
    values = m.property("graphValues")
    assert values[-1] == pytest.approx(0.5)
    mid = GRAPH_SAMPLES // 2
    assert values[mid] == pytest.approx(0.0)
    assert values[mid + 10] == pytest.approx(
        sensitivity(0.2, curvature=60, output_range=50)
    )


def test_editor_qml_names_and_words() -> None:
    folder = _ROOT / "action_plugins" / "axis_sensitivity"
    text = (folder / "AxisSensitivityAction.qml").read_text(encoding="utf-8")
    for word in (
        '"Control style"',
        '"Center"',
        '"One end"',
        '"Gentle at"',
        '"Start"',
        '"End"',
        '"Curvature"',
        '"Output range"',
        "0 is unchanged. Above 0: gentler near the center (or the gentle end);"
        " below 0: quicker. ±100 is the strongest.",
        '"Full deflection gives this much output."',
    ):
        assert word in text, word
    assert (folder / "SensitivityGraph.qml").exists()
    # Curvature runs over the whole range, the help line is a tooltip (P).
    assert text.count("from: -100") == 2 and text.count("to: 100") == 4
    assert "from: -50" not in text and "to: 90" not in text
    assert "ToolTip.text:" in text


# --- Basic curve as points, for Advanced (05 S155) ------------------------


@pytest.mark.parametrize("mode", _MODES)
@pytest.mark.parametrize(
    "k,s",
    [(0, 100), (40, 70), (90, 100), (-50, 10), (-80, 60), (100, 100), (-100, 100)],
)
def test_basic_to_bezier_points_lie_on_the_curve_with_its_slope(
    mode: tuple[str, str], k: int, s: int
) -> None:
    shape, gentle = mode
    points, slopes = axis_shaping.basic_to_bezier(
        shape=shape, gentle_end=gentle, curvature=k, output_range=s
    )
    xs = [x for x, _y in points]
    assert xs == ([-1.0, -0.5, 0.0, 0.5, 1.0] if k < 0 else [-1.0, 0.0, 1.0])
    assert len(slopes) == len(points)
    h = 1e-3
    for (x, y), slope in zip(points, slopes, strict=True):
        assert y == pytest.approx(
            sensitivity(x, curvature=k, output_range=s, shape=shape, gentle_end=gentle)
        )
        lo, hi = max(-1.0, x - h), min(1.0, x + h)
        ref = (
            sensitivity(hi, curvature=k, output_range=s, shape=shape, gentle_end=gentle)
            - sensitivity(
                lo, curvature=k, output_range=s, shape=shape, gentle_end=gentle
            )
        ) / (hi - lo)
        assert slope == pytest.approx(
            min(
                axis_shaping.BEZIER_SLOPE_MAX, max(-axis_shaping.BEZIER_SLOPE_MAX, ref)
            ),
            abs=0.01,
        )


def test_basic_to_bezier_linear_is_the_diagonal() -> None:
    points, slopes = axis_shaping.basic_to_bezier(
        shape="center", gentle_end="start", curvature=0, output_range=100
    )
    assert points == [(-1.0, -1.0), (0.0, 0.0), (1.0, 1.0)]
    assert slopes == pytest.approx([1.0, 1.0, 1.0])
