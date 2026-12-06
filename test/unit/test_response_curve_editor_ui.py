# -*- coding: utf-8; -*-
# SPDX-License-Identifier: GPL-3.0-only

"""The REAL Response Curve editor (ResponseCurveAction.qml) off-screen on a
detached ResponseCurveModel (05 Round 3, answers 3-6): the live dot (filled
when the curve is in use, a hollow ring when not), the owner's curve colour,
faint extra curves, the dashed Unchanged line, a fixed grid size, and the
Deadzone on two rows ("Lower half" / "Upper half"). Runs
response_curve_editor_smoke.py in its own process with a temp USERPROFILE."""

from __future__ import annotations

import json
import os
import pathlib
import sys

import pytest

sys.path.append(str(pathlib.Path(__file__).resolve().parents[1]))

import proc_tree  # noqa: E402  # pyright: ignore[reportMissingImports]  (test/)
import smoke_report  # noqa: E402  # pyright: ignore[reportMissingImports]  (test/)

_HERE = pathlib.Path(__file__).resolve().parent
_ROOT = _HERE.parents[1]
_SMOKE = _HERE / "response_curve_editor_smoke.py"
_QML = (
    _ROOT / "action_plugins" / "response_curve" / "ResponseCurveAction.qml"
).read_text(encoding="utf-8")


def _run(home: pathlib.Path, *args: str) -> dict:
    (home / "Gremlin Platforms").mkdir(parents=True, exist_ok=True)
    env = dict(
        os.environ,
        USERPROFILE=str(home),
        QT_QPA_PLATFORM="offscreen",
        GREMLIN_OFFLINE="1",
        PYTHONIOENCODING="utf-8",
        HTTPS_PROXY="http://127.0.0.1:9",
        QT_QPA_FONTDIR=os.environ.get(
            "QT_QPA_FONTDIR",
            os.path.join(os.environ.get("WINDIR", "C:/Windows"), "Fonts"),
        ),
    )
    done = proc_tree.run(
        [sys.executable, str(_SMOKE), *args],
        cwd=_HERE,
        env=env,
        text=True,
        encoding="utf-8",
        errors="replace",
        timeout=150,
    )
    lines = [ln for ln in done.stdout.splitlines() if ln.startswith("RESULT ")]
    assert lines, smoke_report.explain(done)
    return json.loads(lines[-1][len("RESULT ") :])


@pytest.fixture(scope="module")
def run(tmp_path_factory: pytest.TempPathFactory) -> dict:
    return _run(tmp_path_factory.mktemp("home"))


def test_editor_loads_without_warnings(run: dict) -> None:
    assert run["warnings"] == []
    assert run["hasLive"] is True


def test_no_live_value_no_dot_and_the_editor_as_before(run: dict) -> None:
    start = run["start"]
    assert start["dot"]["visible"] is False
    assert start["unchanged"] is False
    assert start["extra"] == 0
    # No owner colour: the editor's own grey, width-based size.
    assert start["line"] != "#3e65ff"
    assert start["visSize"] == 450
    assert run["cleared"] is False  # NaN hides it again


def test_live_dot_sits_on_the_curve_at_the_stick(run: dict) -> None:
    live = run["live"]
    assert live["visible"] is True
    assert run["liveOutput"] == pytest.approx(0.5)
    assert live["at"][0] == pytest.approx(0.5, abs=0.02)
    assert live["at"][1] == pytest.approx(0.5, abs=0.02)
    assert live["fillAlpha"] == 1.0
    assert live["border"].lower() == "#ffffff"


def test_curve_not_in_use_shows_a_hollow_ring(run: dict) -> None:
    ring = run["notInUse"]
    assert ring["visible"] is True
    assert ring["fillAlpha"] == 0.0
    assert ring["border"].lower() != "#ffffff"
    assert ring["at"] == pytest.approx(run["live"]["at"], abs=0.01)


def test_owner_colour_extra_curves_and_unchanged_line(run: dict) -> None:
    assert run["curveColour"] == "#3e65ff"
    assert len(run["extra"]) == 1
    assert run["extra"][0]["opacity"] == pytest.approx(0.5)
    assert run["extra"][0]["rect"] == run["grid"]  # drawn on the grid
    assert run["unchanged"] is True


def test_fixed_size_wins_over_the_width(run: dict) -> None:
    fixed = run["fixed"]
    assert fixed["visSize"] == 300
    assert fixed["widgetSize"] == 300
    assert fixed["grid"][2] == 300 and fixed["grid"][3] == 300


def test_deadzone_on_two_rows(run: dict) -> None:
    dz = run["deadzone"]
    (lower_rect, lower_text), (upper_rect, upper_text) = dz["lower"], dz["upper"]
    assert (lower_text, upper_text) == ("Lower half", "Upper half")
    lower_slider, upper_slider = dz["sliders"]
    # Each label left of its slider, on the same row; Upper below Lower.
    for label, slider in ((lower_rect, lower_slider), (upper_rect, upper_slider)):
        assert label[0] + label[2] <= slider[0]
        centre = label[1] + label[3] / 2
        assert slider[1] <= centre <= slider[1] + slider[3]
    assert upper_slider[1] >= lower_slider[1] + lower_slider[3]
    assert dz["label"][1] < lower_slider[1]
    # The old hint labels are gone; editing still writes the deadzone.
    assert not any("outer end" in t for t in run["texts"])
    assert run["deadzoneLow"] == pytest.approx(-0.8)


def test_layout_fix_and_names_kept() -> None:
    """The grid's Layout size follows its size (the earlier fix) and the
    names other tests use stay."""
    for name in (
        "responseCurveVis",
        "responseCurveGrid",
        "responseCurveLine",
        "responseCurveDeadzoneLabel",
        "responseCurveLiveDot",
    ):
        assert f'objectName: "{name}"' in _QML
    assert "Layout.preferredWidth: implicitWidth" in _QML
    assert "implicitWidth: size + 2 * border" in _QML


def test_deadzone_sliders_line_up(run: dict) -> None:
    """Both rows' boxes and sliders line up (mock-up A5), whatever the
    numbers in the boxes."""
    lower, upper = run["deadzone"]["sliders"]
    assert lower[0] == upper[0]
    assert lower[2] == upper[2]
    lower_bar, upper_bar = run["deadzone"]["bars"]
    assert lower_bar[0] == upper_bar[0]
    assert lower_bar[2] == upper_bar[2]
