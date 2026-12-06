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


# Right-click menu and editFinished (05 Round 5 W, mock-up A30).


def test_right_click_menu_in_the_action_editor(run: dict) -> None:
    """Right-click on the grid: Add Point Here, Delete Point and Reset to
    Default, nothing else; Delete Point greyed while an end point is
    chosen."""
    menu = run["menu"]
    assert menu["opened"] is True
    assert menu["rows"] == [
        "Add Point Here",
        "Delete Point (Delete)",
        "Reset to Default",
    ]
    assert menu["deleteEnabled"] is False
    assert menu["at"] == pytest.approx([-0.5, 0.25], abs=0.02)


def test_add_point_here_and_delete_point(run: dict) -> None:
    menu = run["menu"]
    assert menu["added"] == 1
    assert menu["addedAt"][0] == pytest.approx([-0.5, 0.25], abs=0.02)
    assert menu["finishedAfterAdd"] == 1
    assert menu["deleteEnabledChosen"] is True
    assert menu["afterDelete"] == 0
    assert menu["finishedAfterDelete"] == 2
    # Delete on an end point: nothing removed, nothing sent.
    assert menu["endPointKept"] == 0
    assert menu["finishedAfterEndDelete"] == 2


def test_host_rows_follow_a_separator(run: dict) -> None:
    menu = run["menu"]
    assert menu["hostRows"] == [
        "Add Point Here",
        "Delete Point (Delete)",
        "Reset to Default",
        "-",
        "Undo (Ctrl+Z)",
        "Redo (Ctrl+Y)",
        "-",
        "Reset to Linear",
    ]
    assert menu["redoEnabled"] is False
    assert menu["ran"] == ["undo", "reset"]
    # Built again on each opening, not added twice.
    assert menu["hostCountAgain"] == menu["hostCount"]


def test_edit_finished_once_per_change(run: dict) -> None:
    steps = run["steps"]
    assert steps["plainClick"] == 0
    assert steps["moved"] is True
    assert steps["duringDrag"] == 0
    assert steps["drag"] == 1
    assert (steps["invert"], steps["symmetric"], steps["type"]) == (1, 1, 1)
    assert steps["typeNow"] == "Cubic Spline"
    assert steps["typedAtOnce"] == 0
    assert steps["typed"] == 1
    assert steps["sliderMoved"] is True
    assert steps["sliderDuring"] == 0
    assert steps["slider"] == 1
    assert steps["sliderLater"] == 1
    # Changes the owner makes to the model are not the user's edits.
    assert steps["owner"] == 0


def test_host_interface_declared() -> None:
    assert "property var extraActions: []" in _QML
    assert "signal editFinished()" in _QML
    assert "import Gremlin.Menus" in _QML


# Host layout options (05 Round 8 AG, mock-ups C16 / C17): the defaults are
# the action editor on Device Bindings, unchanged.


def test_default_editor_keeps_boxes_right_of_the_grid(run: dict) -> None:
    d = run["defaultLayout"]
    assert d["leftRoom"] == 0
    assert d["gridShown"] is True
    assert d["gridRect"] == d["grid"]
    # X / Y boxes right of the grid, X above Y; no heading; the type box,
    # the grid and the Deadzone label at the editor's left edge.
    assert d["x"][0] >= d["grid"][0] + d["grid"][2]
    assert d["y"][1] > d["x"][1]
    assert d["heading"][1] is False
    assert d["combo"][0] == 10.0
    assert d["deadzone"][0] == 10.0
    assert d["grid"][0] == 12.0  # 10 + the grid's border
    assert d["xShown"] is True and d["dashShown"] is False


def test_point_boxes_left_under_chosen_point(run: dict) -> None:
    left = run["left"]
    grid, x, y, (head, head_shown) = left["grid"], left["x"], left["y"], left["heading"]
    assert left["gridRect"] == grid
    assert head_shown is True
    # Boxes left of the grid, inside the left room; X above Y.
    assert x[0] + x[2] <= grid[0]
    assert x[0] >= 10.0
    assert grid[0] - 2 == 10.0 + left["leftRoom"]
    assert y[1] > x[1] and y[0] == x[0]
    # The heading over the boxes, centred on them, level with the grid top.
    assert head[1] + head[3] <= x[1]
    assert abs((head[0] + head[2] / 2) - (x[0] + x[2] / 2)) <= 1
    assert head[1] == grid[1]
    # The type row and the Deadzone rows line up with the grid.
    assert left["combo"][0] == grid[0] - 2
    assert left["deadzone"][0] == grid[0] - 2
    assert grid[2] == grid[3] == 400  # fixedSize kept


def test_show_grid_false_keeps_the_room_and_draws_nothing(run: dict) -> None:
    ng = run["noGrid"]
    assert ng["layout"]["gridShown"] is False
    assert ng["layout"]["grid"] == run["left"]["grid"]
    assert ng["layout"]["gridRect"] == run["left"]["gridRect"]
    assert ng["line"] == [False]
    assert ng["dot"] == [False]
    assert ng["points"] and not any(ng["points"])
    assert ng["clickAdded"] == 0  # no mouse on the grid
    assert ng["widgetSize"] == 400
    # Nothing else moved.
    for key in ("x", "y", "combo", "deadzone", "heading"):
        assert ng["layout"][key] == run["left"][key]


def test_disabled_editor_greys_every_control_and_dashes_the_boxes(run: dict) -> None:
    dis = run["disabled"]
    assert dis["layout"]["xShown"] is False
    assert dis["layout"]["dashShown"] is True
    assert dis["layout"]["dashText"] == "\u2014"
    assert all(v is False for v in dis["enabled"].values())
    assert set(dis["enabled"]) >= {
        "Invert Curve",
        "Symmetric",
        "Deadzone",
        "Lower half",
        "Upper half",
        "X",
        "Y",
        "Chosen Point",
    }
    assert dis["combo"] is False
    assert dis["sliders"] == [False, False]
    assert dis["lowerColour"].lower() == run["fgDisabled"].lower()
    assert run["enabledColour"].lower() != run["fgDisabled"].lower()
    # The Deadzone value boxes grey too: text and frames (four boxes).
    assert len(dis["boxText"]) == 4
    assert all(c.lower() == run["fgDisabled"].lower() for c in dis["boxText"])
    assert all(c.lower() != run["fgDisabled"].lower() for c in run["enabledBoxText"])
    assert all(
        d != e for d, e in zip(dis["boxFrame"], run["enabledBoxFrame"], strict=True)
    )
    # Nothing moves when it greys or comes back.
    for key in ("x", "y", "grid", "combo", "deadzone", "heading"):
        assert dis["layout"][key] == run["left"][key]
        assert run["reenabled"][key] == run["left"][key]
    assert run["reenabled"]["xShown"] is True


def test_host_layout_options_declared() -> None:
    assert "property bool pointBoxesLeft: false" in _QML
    assert "property bool showGrid: true" in _QML
    assert "readonly property int pointBoxesWidth:" in _QML
    assert "readonly property rect gridRect:" in _QML


def test_switch_to_bezier_gives_handle_dots_and_a_drag_moves_the_curve(
    run: dict,
) -> None:
    """Curve contract issue 3: after the type box picks Cubic Bezier Spline
    the dots are HandleControl ones, and dragging the middle point moves the
    curve (the old PointControl dots wrote .x/.y the Bezier ignored)."""
    bezier = run["bezier"]
    assert bezier["before"] == {"handle": 0, "point": 3}
    assert bezier["type"] == "Cubic Bezier Spline"
    assert bezier["after"] == {"handle": 3, "point": 0}
    assert bezier["dragRise"] > 0.05
    # The type change is one step; the point drag one more, at the release.
    assert bezier["typeFinished"] == 1
    assert bezier["dragFinished"] == 1


def test_handle_drag_is_one_step_and_a_plain_click_none(run: dict) -> None:
    """Each point / handle ends its own drag on release (upstream's way):
    a handle drag sends editFinished once, at the release; a click that
    moves nothing sends none."""
    bezier = run["bezier"]
    assert bezier["plainClick"] == 0
    assert bezier["handleMoved"] is True
    assert bezier["handleDuring"] == 0
    assert bezier["handleDrag"] == 1
    assert bezier["handleLater"] == 1


def test_an_added_point_gets_its_dot_at_once(run: dict) -> None:
    """The dots follow controlPointChanged itself, not the signal after it
    (QML read the points before the model marked them stale, so the dots
    were one change behind and a release rebuilt them under the mouse)."""
    dots, points = run["steps"]["dotsAfterAdd"]
    assert dots == points


def test_dots_follow_the_model_after_a_drag(run: dict) -> None:
    """A dragged handle drags again, and every dot and handle is drawn
    where the model has it after each release and after a later model
    change (a drag used to drop the dot's binding, so Invert left it
    behind, off the curve)."""
    bezier = run["bezier"]
    assert bezier["secondDragMoved"] is True
    assert bezier["dragAfterInvertMoved"] is True
    for key in ("afterDrags", "afterInvert", "afterInvertDrag"):
        drawn, model = bezier[key]["drawn"], bezier[key]["model"]
        assert len(drawn) == len(model) > 3, key
        for got, want in zip(drawn, model):
            assert got == pytest.approx(want, abs=0.02), key


def test_no_press_watching_layer_over_the_editor(run: dict) -> None:
    """The invisible full-size z:100 PointHandler layer is gone (after the
    editor was used, the Sensitivity window's mouse input got stuck)."""
    assert run["layer"] == {"pointHandlers": 0, "highZ": 0}
    assert "PointHandler" not in _QML
    assert "_press" not in _QML


def test_chosen_point_on_a_bezier_end_point_keeps_the_curve_whole(
    run: dict,
) -> None:
    """Curve contract issue 4: Chosen Point on point 0 of a Bezier curve
    raised AttributeError and left the curve half-built."""
    bezier = run["bezier"]
    assert bezier["chosenError"] == ""
    assert bezier["firstPoint"] == pytest.approx([-1.0, 0.2])
    assert isinstance(bezier["values"], list) and len(bezier["values"]) == 41


# Round 3 (curve-smooth-and-tracing contract, user 2026-12-06): grab areas,
# the missed-press trace, Reset to Default in the editor's own menu.


def test_grab_areas_are_bigger_than_the_drawn_dots(run: dict) -> None:
    grab = run["grab"]
    assert grab["drawn"] == 10
    assert grab["area"] == 24


def test_press_beside_a_handle_drags_it(run: dict) -> None:
    """A press 11 px from a handle's centre (6 px outside its drawn square)
    landed on the grid before; now it drags the handle, which keeps its
    offset from the mouse (no jump), and the drag is one step."""
    grab = run["grab"]
    assert grab["handleMoved"] is True
    assert grab["handleFinished"] == 1
    assert grab["handleShift"][0] == pytest.approx(0, abs=2)
    assert grab["handleShift"][1] == pytest.approx(-20, abs=2)


def test_press_beside_a_point_drags_it(run: dict) -> None:
    grab = run["grab"]
    assert grab["pointMoved"] is True
    assert grab["pointShift"][0] == pytest.approx(0, abs=2)
    assert grab["pointShift"][1] == pytest.approx(-20, abs=2)


def test_press_far_from_points_drags_nothing_and_is_traced(run: dict) -> None:
    grab = run["grab"]
    assert grab["farMoved"] is False
    assert grab["farFinished"] == 0
    assert grab["missedControl"] == ["Response Curve"]
    (line,) = grab["missed"]
    assert line.startswith("press missed at (-0.6")
    assert "; nearest " in line and line.endswith(" px")


def test_right_click_beside_a_point_still_opens_the_menu(run: dict) -> None:
    grab = run["grab"]
    assert grab["menuNearPoint"] is True
    assert grab["menuRows"][:3] == [
        "Add Point Here",
        "Delete Point (Delete)",
        "Reset to Default",
    ]


def test_reset_to_default_from_the_menu(run: dict) -> None:
    """Reset to Default after the drags: the default S of the loaded type,
    the dots drawn on it, one editFinished, one trace line."""
    grab = run["grab"]
    assert grab["resetType"] == "Cubic Bezier Spline"
    assert grab["resetValues"] == pytest.approx(
        [-1.0, -0.3125, 0.0, 0.3125, 1.0], abs=1e-3
    )
    assert grab["resetFinished"] == 1
    assert grab["resetTrace"] == ["reset to default"]
    assert grab["resetDots"] == [[-1.0, -1.0], [0.0, 0.0], [1.0, 1.0]]


# Round 4 (contract curve-smooth-and-tracing, user 2026-12-06): end points
# and right-half points, Symmetric off and on; Shift + drag scaling.


def test_end_points_drag_through_the_full_range(run: dict) -> None:
    """Each end point keeps its x and reaches y +1, -1 and +1 again, for
    every Curve type, Symmetric off and on."""
    ends = run["round4"]["ends"]
    assert len(ends) == 6
    for name, reached in ends.items():
        first, last = reached[:3], reached[3:]
        assert first == [[-1.0, 1.0], [-1.0, -1.0], [-1.0, 1.0]], name
        assert last == [[1.0, 1.0], [1.0, -1.0], [1.0, 1.0]], name


def test_right_half_point_drags_through_the_full_range(run: dict) -> None:
    for name, steps in run["round4"]["middle"].items():
        ys = [step[3][1] for step in steps]
        assert ys == pytest.approx([1.0, -1.0, 0.4], abs=0.01), name
        if name.endswith("/sym"):
            # Its mirror follows at -y; the centre stays (0, 0).
            assert [step[1][1] for step in steps] == pytest.approx(
                [-1.0, 1.0, -0.4], abs=0.01
            ), name
            assert all(step[2] == [0.0, 0.0] for step in steps), name


def test_symmetric_last_point_moves_and_its_mirror_follows(run: dict) -> None:
    mirror = run["round4"]["mirror"]
    assert len(mirror) == 3
    for name, points in mirror.items():
        assert points[-1] == pytest.approx([1.0, 0.4], abs=0.01), name
        assert points[0] == pytest.approx([-1.0, -0.4], abs=0.01), name


def _scaled_by(before: list[float], after: list[float]) -> float:
    """The one factor taking before to after (every y), checked."""
    big = max(range(len(before)), key=lambda i: abs(before[i]))
    factor = after[big] / before[big]
    assert after == pytest.approx([y * factor for y in before], abs=1e-9)
    return factor


def test_shift_drag_halfway_scales_every_point_by_half(run: dict) -> None:
    half = run["round4"]["scale"]["half"]
    assert _scaled_by(half["before"], half["after"]) == pytest.approx(0.5, abs=0.02)
    assert half["finished"] == 1
    scale = run["round4"]["scale"]
    assert scale["xsKept"] is True
    assert scale["halfTrace"] == ["scaled to 50 %"]
    assert scale["dots"] == pytest.approx(
        [round(y, 2) for y in half["after"]], abs=0.015
    )


def test_shift_drag_scales_bezier_handles_too(run: dict) -> None:
    scale = run["round4"]["scale"]
    bz = scale["bezier"]
    assert _scaled_by(bz["before"], bz["after"]) == pytest.approx(0.5, abs=0.02)
    assert bz["finished"] == 1
    # A Shift drag on a handle scales the whole curve as well.
    hd = scale["bezierHandle"]
    assert _scaled_by(hd["before"], hd["after"]) == pytest.approx(0.5, abs=0.05)
    assert hd["finished"] == 2


def test_shift_drag_to_ten_and_one_percent(run: dict) -> None:
    scale = run["round4"]["scale"]
    ten, one = scale["ten"], scale["one"]
    assert _scaled_by(ten["before"], ten["after"]) == pytest.approx(0.1, abs=0.01)
    assert ten["trace"] == ["scaled to 10 %"]
    assert ten["finished"] == 1
    # Dragged past zero: held at the 1 % floor, never flipped.
    assert _scaled_by(one["before"], one["after"]) == pytest.approx(0.01)
    assert one["trace"] == ["scaled to 1 %"]
    assert one["finished"] == 1


def test_shift_press_on_a_zero_point_is_a_plain_drag(run: dict) -> None:
    zero = run["round4"]["scale"]["zeroStart"]
    assert zero["after"][2] == pytest.approx(0.3, abs=0.01)
    assert (
        zero["after"][:2] + zero["after"][3:] == zero["before"][:2] + zero["before"][3:]
    )


# Round 5 (contract curve-smooth-and-tracing, 2026-12-06): hover hints.
_POINT_TIP = (
    "Drag to move \u00b7 Shift+drag to scale the whole curve \u00b7 "
    "Delete removes the chosen point"
)
_END_TIP = "Drag up or down \u00b7 Shift+drag to scale the whole curve"
_HANDLE_TIP = "Drag to bend the curve here \u00b7 Shift+drag to scale the whole curve"
_GRID_TIP = "Double-click to add a point \u00b7 Right-click for more"


def test_hover_hint_on_a_point(run: dict) -> None:
    pl = run["round5"]["pl"]
    assert pl["middle"]["texts"] == [_POINT_TIP]
    assert run["round5"]["bez"]["middle"]["texts"] == [_POINT_TIP]


def test_hover_hint_on_end_points(run: dict) -> None:
    for key in ("pl", "bez"):
        assert run["round5"][key]["first"]["texts"] == [_END_TIP]
        assert run["round5"][key]["last"]["texts"] == [_END_TIP]


def test_hover_hint_on_bezier_handles(run: dict) -> None:
    bez = run["round5"]["bez"]
    assert bez["right"]["texts"] == [_HANDLE_TIP]
    assert bez["left"]["texts"] == [_HANDLE_TIP]


def test_hover_hint_on_the_empty_chart_only(run: dict) -> None:
    for key in ("pl", "bez"):
        assert run["round5"][key]["grid"]["texts"] == [_GRID_TIP]
    # Over a point only the point's hint shows, not the chart's.
    assert run["round5"]["pl"]["middle"]["texts"] == [_POINT_TIP]


def test_hover_hint_on_the_live_dot(run: dict) -> None:
    pl = run["round5"]["pl"]
    assert pl["dotVisible"] is True
    assert pl["live"]["texts"] == ["Where the stick is now"]


def test_hover_hints_hide_while_pressed(run: dict) -> None:
    for key in ("pl", "bez"):
        assert run["round5"][key]["gridPressed"] == [False]
        assert not any(run["round5"][key]["pointPressed"])


def test_hint_text_is_in_the_qml() -> None:
    assert "Where the stick is now" in _QML
    assert "Double-click to add a point" in _QML


def test_hovering_over_points_and_handles_edits_nothing(run: dict) -> None:
    for key in ("pl", "bez"):
        assert run["round5"][key]["hoverMoved"] is False
