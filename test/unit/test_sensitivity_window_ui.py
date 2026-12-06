# -*- coding: utf-8; -*-
# SPDX-License-Identifier: GPL-3.0-only

"""The Sensitivity window's screen (05 S155-S160) and the Device Bindings
row menu's Sensitivity… (S126).

The window runs off-screen in its own process (sensitivity_window_smoke.py)
with a fake SensitivityWindowModel holding the contract's API, at the
default size and at a small window with UI scale 200 %. Layout (round 4,
A28 / A20 / A27): rows on shared columns (Control style, Precision mode,
Normal/Precision, Curve), the chart with Stick and Output bars, Output now,
the Stick-at table, the key, tooltips in place of grey notes, and each curve
Basic or Advanced (Response Curve). The QML's model names are checked
against the real model, and the menu's rule is run from the page's own
function text."""

from __future__ import annotations

import json
import os
import pathlib
import re
import sys

import pytest
from PySide6 import QtQml

sys.path.append(str(pathlib.Path(__file__).resolve().parents[1]))

import proc_tree  # noqa: E402  # pyright: ignore[reportMissingImports]  (test/)
import smoke_report  # noqa: E402  # pyright: ignore[reportMissingImports]  (test/)

_HERE = pathlib.Path(__file__).resolve().parent
_ROOT = _HERE.parents[1]
_SMOKE = _HERE / "sensitivity_window_smoke.py"
_WINDOW = (_ROOT / "qml" / "SensitivityWindow.qml").read_text(encoding="utf-8")
_PAGE = (_ROOT / "qml" / "DeviceBindingsPage.qml").read_text(encoding="utf-8")


def _run(home: pathlib.Path, *args: str) -> dict:
    (home / "Gremlin Platforms").mkdir(parents=True, exist_ok=True)
    env = dict(
        os.environ,
        USERPROFILE=str(home),
        QT_QPA_PLATFORM="offscreen",
        GREMLIN_OFFLINE="1",
        PYTHONIOENCODING="utf-8",
        HTTPS_PROXY="http://127.0.0.1:9",
        # The real fonts, so text widths are the program's.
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


@pytest.fixture(scope="module")
def small(tmp_path_factory: pytest.TempPathFactory) -> dict:
    return _run(tmp_path_factory.mktemp("home"), "440x420", "scale")


def test_opens_with_no_errors_or_warnings(run: dict) -> None:
    assert run["errors"] == []
    assert run["warnings"] == []
    assert run["opened"] == [["open", "parent:axis:1"]]
    assert run["title"] == "Sensitivity — Test Stick · X Axis"


def test_every_control_has_its_object_name(run: dict) -> None:
    assert run["missing"] == []


def test_normal_precision_row_picks_the_curve(run: dict) -> None:
    """S155 (round 4, no tabs): Normal is edited at open; the
    Normal/Precision row switches the settings below to the other curve."""
    assert run["editAtOpen"] == {
        "editing": "normal",
        "normalChecked": True,
        "normalShown": True,
        "precisionShown": False,
    }
    assert run["editPrecision"] == {
        "editing": "precision",
        "precisionChecked": True,
        "normalShown": False,
        "precisionShown": True,
        "graphEditing": "precision",
    }
    assert run["editBack"] == "normal"


def test_precision_section_follows_the_switch(run: dict) -> None:
    """The precision button and Hold / Toggle, and the Normal/Precision
    row, show while Precision mode is on."""
    assert run["precisionShownOff"] is False
    assert run["choiceShownOff"] is False
    assert run["precisionSet"] is True
    assert run["precisionShownOn"] is True
    assert run["choiceShownOn"] is True


def test_choice_columns_line_up(run: dict) -> None:
    """Round 4, item 7: Control style, Normal/Precision and Curve share
    their columns; the second starts just past the widest first choice."""
    cols = run["columns"]
    assert len(set(cols["first"])) == 1, cols
    assert len(set(cols["second"])) == 1, cols
    assert 0 < cols["secondGap"] <= 40, cols


def test_row_words(run: dict) -> None:
    """Round 4: the approved row words; Hold / Toggle have no label."""
    assert run["rowLabels"] == [
        "Control style",
        "Normal/Precision",
        "Curve",
        "Precision mode",
        "Precision button",
    ]
    assert run["worksTexts"] == ["Hold", "Toggle"]


def test_grey_notes_are_tooltips(run: dict) -> None:
    """Round 4, item 6: every explanatory note is a tooltip on its control."""
    hold = (
        "Hold: precision while the button is down. "
        "Toggle: one press on, the next press off."
    )
    dots = "Filled dot: the curve in use. Hollow: the other curve."
    preview = "Preview only: nothing is sent to vJoy until Run."
    assert run["tips"] == {
        "switch": "Optional. A second curve, used while the precision button is on.",
        "label": "Optional. A second curve, used while the precision button is on.",
        "hold": hold,
        "toggle": hold,
        "normalPrecision": "Which curve the settings below change. "
        "Or click a curve on the chart.",
        "basic": "Curvature and Output range, or a Start from pick.",
        "advanced": "Your own points, curve type and deadzone.",
        "key": dots,
        "dot": dots,
        "hollow": dots,
        "bars": preview,
        "outputNow": preview,
    }


def test_curvature_runs_minus_100_to_100(run: dict) -> None:
    """Round 4, item 9: the slider and the box both run -100..+100."""
    assert run["curvatureRange"] == [[-100, 100], [-100, 100]]


def test_clicking_the_faint_curve_edits_it(run: dict) -> None:
    """Round 4, item 3: a click on the other curve selects it; a click on
    neither changes nothing."""
    assert run["clickFaint"] == "precision"
    assert run["clickNowhere"] == "precision"
    assert run["clickNormal"] == "normal"


def test_gentle_at_only_for_one_end(run: dict) -> None:
    assert run["gentleShownCenter"] is False
    assert run["gentleShownOneEnd"] is True


def test_quick_picks_name_their_curve(run: dict) -> None:
    assert run["picks"] == [
        ["quickPick", "precision", "Half speed"],
        ["quickPick", "normal", "Very gentle"],
    ]


def test_start_from_lights_the_matching_pick(run: dict) -> None:
    assert run["pickLit"] == {
        "Linear": False,
        "Gentle": True,
        "Very_gentle": False,
        "Half_speed": False,
    }
    assert run["precisionPickLit"] == []


def test_tooltips_follow_control_style(run: dict) -> None:
    """Curvature and Output range tooltips (round 4: were grey lines)."""
    assert run["helpCenter"] == [
        "0 is unchanged. Above 0: gentler near the center, quicker at the edges. "
        "Below 0: quicker near the center. ±100 is the strongest.",
        "Full stick gives this much output.",
    ]
    assert run["helpBoxes"] == run["helpCenter"]
    assert run["helpOneEnd"] == [
        "0 is unchanged. Above 0: gentler near the gentle end, quicker at the "
        "other end. Below 0: quicker near the gentle end. ±100 is the strongest.",
        "Full throttle gives this much output.",
    ]


def test_save_is_off_with_its_reason_and_no_unread_warning(run: dict) -> None:
    """S156, S158 (changed: an unticked button is simply not heard)."""
    assert run["noNotReadMessage"] is True
    assert run["saveEnabledNoButton"] is False
    assert run["saveProblemShown"] is True
    assert run["saveEnabledButton"] is True


def test_save_problem_is_amber_beside_save_with_press_lit(run: dict) -> None:
    """The missing button lights Press…; the reason sits just left of Save."""
    assert run["saveProblemColor"] == run["warnColor"]
    assert run["problemBeside"]["sameLine"] is True
    assert 0 <= run["problemBeside"]["gap"] <= 20
    assert run["pressLitNoButton"] is True
    assert run["pressLitButton"] is False


def test_lists_graph_and_readout(run: dict) -> None:
    assert run["alsoShown"] is True
    assert run["alsoTick"] is True
    assert run["alsoCalls"] == [["also", "parent:axis:2", True]]
    assert run["dotShown"] is True
    assert run["removeShown"] is True


def test_no_old_words(run: dict) -> None:
    """Gone: the half-way readout, "Quick picks", Save writes, Also on this
    axis, the tabs' and round 3's words, and the notes now in tooltips."""
    assert run["oldWords"] == []


def test_output_now_names_the_actions_after_it(run: dict) -> None:
    """Round 4, item 13: grey headings, bold values, no colons."""
    now = run["outputNow"]
    assert now["value"] == "30 %"
    assert now["valueBold"] is True
    assert now["after"] == "(before Response Curve)"
    assert now["headings"] == ["Output now", "Precision"]
    assert now["headingColors"] == [run["mutedColor"]]


def test_key_sits_below_the_stick_at_table(run: dict) -> None:
    """Round 4, item 11: Output now, then Stick at, then the key."""
    assert run["nowAboveTable"] is True
    assert run["keyBelowTable"] is True


def test_stick_and_output_bars_follow_the_live_value(run: dict) -> None:
    """Round 4, item 1: the frames always show; empty with no value."""
    assert run["barsShown"] is True
    assert run["barTexts"] == ["50 %", "30 %"]
    assert run["barsShownNoLive"] is True
    assert run["barTracksShownNoLive"] is True
    assert run["barFillsShownNoLive"] is False
    assert run["outputNowShownNoLive"] is False


def test_stick_at_table_one_row_per_curve(run: dict) -> None:
    assert run["stickCells"] == ["Normal", "16 %", "100 %", "Precision", "50 %"]


def test_preview_only_is_a_tooltip_while_run_is_off(run: dict) -> None:
    """Round 4: on Output now and the bars; none while running."""
    preview = "Preview only: nothing is sent to vJoy until Run."
    assert run["previewTipOff"] == preview
    assert run["previewBarsTipOff"] == preview
    assert run["previewTipPreviewing"] == preview
    assert run["previewTipRunning"] == ""


def test_preview_shows_precision_with_run_off(run: dict) -> None:
    """S160: Precision on/off shows with Run off too (the window's preview);
    the button and how it works is the line's tooltip (round 4, item 10)."""
    assert run["previewLiveText"] == "on"
    assert run["previewLiveOff"] == "off"
    assert run["precisionNowTip"] == "Precision button: Test Stick · Button 5 (hold)"


@pytest.mark.parametrize("kind", ["basic", "advanced"])
@pytest.mark.parametrize("running", [False, True])
@pytest.mark.parametrize("live", ["off", "on"])
def test_live_dot_sits_on_the_curve_in_use(
    run: dict, kind: str, running: bool, live: str
) -> None:
    """S160: Normal while precision is off, Precision while on; Run off and
    on. Basic: the window's chart has the filled dot on the curve in use
    (graphNormal / graphPrecision at liveValue, not the other curve) and a
    hollow one on the other curve. Advanced (Response Curve): the window's
    chart is hidden; the editor draws the chart and its dot (round 3)."""
    (dot,) = [
        d
        for d in run["dots"]
        if d["kind"] == kind and d["running"] is running and d["live"] == live
    ]
    if kind == "advanced":
        assert dot["chartShown"] is False
        assert dot["shown"] is False
        return
    assert dot["chartShown"] is True
    assert dot["shown"] is True
    assert dot["error"] < 0.005
    assert dot["otherError"] > 0.02
    assert dot["hollowShown"] is True
    assert dot["hollowError"] < 0.005


def test_curve_basic_to_advanced_loads_the_response_curve_editor(run: dict) -> None:
    """Round 2: Advanced shows the Response Curve action's own editor with
    the model's editor object as its action, in place of Start from."""
    assert run["kindCalls"] == [["setKind", "normal", "advanced"]]
    assert run["advanced"] == {
        "basicShown": False,
        "advancedShown": True,
        "loaded": True,
        "actionIsEditor": True,
        "fixedSize": run["advanced"]["chartSize"],
        "chartSize": run["advanced"]["chartSize"],
    }
    assert run["advanced"]["chartSize"] > 0
    assert run["editorGone"] is True


def test_curve_advanced_to_basic_asks_first(run: dict) -> None:
    """Round 2 answer 5a, round 4 item 2: asks only when the Advanced curve
    was changed (advancedEdited); Cancel keeps it; Replace switches."""
    back = run["toBasic"]
    assert back["asked"] is True
    assert back["title"] == "Replace your custom curve?"
    assert back["text"] == "Your custom curve will be replaced by the Basic curve."
    assert back["action"] == "Replace"
    assert back["afterCancel"] == []
    assert back["afterReplace"] == [["setKind", "normal", "basic"]]


def test_curve_advanced_to_basic_unchanged_does_not_ask(run: dict) -> None:
    """Round 4, item 2."""
    unchanged = run["toBasicUnchanged"]
    assert unchanged["asked"] is False
    assert unchanged["calls"] == [
        ["setKind", "normal", "advanced"],
        ["advancedEdited", "normal"],
        ["setKind", "normal", "basic"],
    ]


def test_remove_is_red_and_asks_a_short_question(run: dict) -> None:
    """S159 (round 4, A27/A28): Remove (danger button); the question has
    no body text; Cancel removes nothing."""
    assert run["removeText"] == "Remove"
    assert run["removeIsDanger"] is True
    assert run["removeAsk"] == {
        "asked": True,
        "title": "Remove sensitivity settings from the X Axis?",
        "text": "",
        "action": "Remove",
        "removed": False,
    }


def test_advanced_editor_is_the_response_curve_actions_own() -> None:
    """One owner for curves: the window loads the editor's own qmlPath
    (ResponseCurveAction.qml), never a copy."""
    assert "setSource(Qt.resolvedUrl(editor.qmlPath), { action: editor })" in _WINDOW
    assert "_model.normalCurveEditor" in _WINDOW
    assert "_model.precisionCurveEditor" in _WINDOW
    assert not (_ROOT / "qml" / "ResponseCurveAction.qml").exists()


def test_while_running_it_can_be_read_not_saved(run: dict) -> None:
    """S155, S160."""
    assert run["runningNote"] is True
    assert run["saveEnabledRunning"] is False
    assert run["removeEnabledRunning"] is False
    assert run["liveShown"] is True
    assert run["liveText"] == "on"
    assert run["liveColor"] == run["precisionColor"]


def test_press_uses_the_models_capture(run: dict) -> None:
    """S158: the model listens to the input modules' claimed feed."""
    assert run["captureStarted"] == [["startCapture"]]
    assert run["capturing"] is True
    assert run["popupOpen"] is True
    assert run["prompt"] == ["Press a stick button or key. Hold Esc to cancel."]
    assert run["popupOpenAfter"] is False
    assert run["cancelledAfterDone"] == []
    assert run["cancelledOnClose"] == [["cancelCapture"]]


def test_save_calls_the_model(run: dict) -> None:
    assert run["saved"] is True


def test_fits_a_small_window_at_double_scale(small: dict) -> None:
    assert small["errors"] == []
    assert small["warnings"] == []
    assert small["tooWide"] == []
    assert small["missing"] == []


# +-------------------------------------------------------------------------
# | The window against the real model


def test_window_uses_only_the_real_models_names() -> None:
    from gremlin.ui.sensitivity_window import SensitivityWindowModel

    meta = SensitivityWindowModel.staticMetaObject
    used = set(re.findall(r"_model\.(\w+)", _WINDOW))
    used |= set(re.findall(r'_root\._set\("(\w+)"', _WINDOW))
    # CurveRows writes "<which>Curvature" / "<which>Output".
    used |= {
        f"{w}{p}" for w in ("normal", "precision") for p in ("Curvature", "Output")
    }
    known = {meta.property(i).name() for i in range(meta.propertyCount())}
    known |= {
        bytes(meta.method(i).name().data()).decode() for i in range(meta.methodCount())
    }
    assert sorted(used - known) == []


def test_quick_pick_names_are_the_models() -> None:
    from gremlin.ui.sensitivity_window import QUICK_PICKS

    shown = re.search(
        r'model: \["Linear", "Gentle", "Very gentle", "Half speed"\]', _WINDOW
    )
    assert shown is not None
    assert sorted(QUICK_PICKS) == sorted(
        n.lower() for n in ("Linear", "Gentle", "Very gentle", "Half speed")
    )


# +-------------------------------------------------------------------------
# | Device Bindings row menu (S126)


def _offered() -> QtQml.QJSValue:
    body = re.search(
        r"function sensitivityOffered\(st, key\) \{.*?\n    \}", _PAGE, re.S
    )
    assert body is not None
    engine = QtQml.QJSEngine()
    fn = engine.evaluate("(" + body.group(0) + ")")
    assert fn.isCallable()
    _offered.engine = engine  # type: ignore[attr-defined]  # keeps it alive
    return fn


@pytest.mark.parametrize(
    ("state", "key", "shown"),
    [
        ({"onRow": True, "many": False}, "parent:axis:3", True),
        ({"onRow": True, "many": False}, "parent:button:3", False),
        ({"onRow": True, "many": False}, "parent:hat:1", False),
        ({"onRow": True, "many": True}, "parent:axis:3", False),
        # st.onRow is false while the profile runs (control_menu.js state()).
        ({"onRow": False, "many": False}, "parent:axis:3", False),
    ],
)
def test_menu_item_axis_rows_only(
    qapp: object, state: dict, key: str, shown: bool
) -> None:
    fn = _offered()
    engine = _offered.engine  # type: ignore[attr-defined]
    st = engine.toScriptValue(state)
    assert fn.call([st, key]).toBool() is shown


def test_menu_item_sits_after_module_setup_and_opens_the_window() -> None:
    quick = re.search(r"quickEnd: function\(st\) \{(.*?)\n            \},", _PAGE, re.S)
    assert quick is not None
    text = quick.group(1)
    assert text.index('"Module Setup…"') < text.index('"Sensitivity…"')
    assert "sensitivityOffered(st, _menuKey)" in text
    assert 'Helpers.createComponent("SensitivityWindow.qml"' in _PAGE


def test_a_refused_save_shows_why(run: dict) -> None:
    """Answer 6a: an action editor with changes on the axis."""
    assert run["paneProblemShown"] is True
    assert run["paneProblemText"] == "Close the action editor on this axis first."


def test_sensitivity_again_reads_the_new_axis_when_nothing_changed(run: dict) -> None:
    clean = run["reopenClean"]
    assert clean["asked"] is False
    assert clean["key"] == "parent:axis:2"
    assert clean["opened"] == ["open", "parent:axis:2"]


def test_sensitivity_again_asks_before_dropping_changes(run: dict) -> None:
    """Answer 9a: the shared confirm question; Cancel keeps the window."""
    dirty = run["reopenDirty"]
    assert dirty["asked"] is True
    assert dirty["title"] == "Discard your changes to Y Axis?"
    assert dirty["text"] == "The window has changes that aren't saved."
    assert dirty["action"] == "Discard"
    assert dirty["undoable"] is False
    assert dirty["keyAfterCancel"] == "parent:axis:2"
    assert dirty["keyAfterDiscard"] == "parent:axis:3"
    assert dirty["openedAfterDiscard"] == ["open", "parent:axis:3"]


def test_the_page_reuses_the_open_window() -> None:
    body = re.search(
        r"function openSensitivity\(key, title\) \{.*?\n    \}", _PAGE, re.S
    )
    assert body is not None
    text = body.group(0)
    assert text.index('Helpers.windowOf("SensitivityWindow.qml")') < text.index(
        "Helpers.createComponent"
    )
    assert "open.reopen(props)" in text


def test_press_prompt_takes_the_keyboard_focus(run: dict) -> None:
    assert run["escFocus"] == "sensitivityEscCatcher"


def test_a_tap_of_esc_does_not_cancel_press(run: dict) -> None:
    """Answer 1a: only a held Esc cancels."""
    assert run["escTap"] == {"cancelled": 0, "popupOpen": True}


def test_esc_held_one_second_cancels_press(run: dict) -> None:
    """Answer 1a: Esc held 1 s, auto-repeat ignored, cancels once."""
    assert run["escHeld"] == {"cancelled": 1, "popupOpen": False}


@pytest.fixture(scope="module")
def real_editor(tmp_path_factory: pytest.TempPathFactory) -> dict:
    return _run(tmp_path_factory.mktemp("home"), "1100x860", "noscale", "real-editor")


def _inside(point: list[float], rect: list[float], slack: float = 1.0) -> bool:
    x, y, w, h = rect
    return (
        x - slack <= point[0] <= x + w + slack
        and y - slack <= point[1] <= y + h + slack
    )


def test_real_response_curve_editor_draws_inside_its_grid(real_editor: dict) -> None:
    """Advanced (Response Curve) in the window: the REAL ResponseCurveAction.qml
    on a detached ResponseCurveModel. The curve and its points lie on the grid
    image, the X / Y boxes sit beside it and the Deadzone row below it, and the
    editor fits the tab (the installed build drew the points ~160 px up-left
    and the boxes over the grid)."""
    assert real_editor["warnings"] == []
    assert real_editor["realLoaded"] is True
    ed = real_editor["realEditor"]
    image = ed["image"]
    size = ed["visSize"]
    assert ed["widgetSize"] == size
    assert image[2] == size and image[3] == size
    # The line's box is the grid's box.
    assert abs(ed["line"][0] - image[0]) <= 1 and abs(ed["line"][1] - image[1]) <= 1
    # The default curve's two end points: bottom-left and top-right corners.
    assert len(ed["points"]) >= 2
    for point in ed["points"]:
        assert _inside(point, image, slack=6), (point, image)
    # X / Y boxes beside the grid, Deadzone below it.
    right = image[0] + image[2]
    bottom = image[1] + image[3]
    for spin in ed["spins"]:
        assert spin[0] >= right, (spin, image)
    assert ed["deadzoneLabel"][1] >= bottom, (ed["deadzoneLabel"], image)
    for slider in ed["sliders"]:
        assert slider[1] >= bottom, (slider, image)
    # The editor holds all of it and fits the chart area's width.
    editor, tab = ed["editor"], ed["tab"]
    assert editor[1] + editor[3] >= max(s[1] + s[3] for s in ed["sliders"])
    assert editor[0] >= tab[0] and editor[0] + editor[2] <= tab[0] + tab[2] + 1
    assert max(s[0] + s[2] for s in ed["spins"]) <= tab[0] + tab[2] + 1
    # X / Y stay left of the readouts (key, Output now, Stick at).
    assert max(s[0] + s[2] for s in ed["spins"]) <= ed["readouts"][0], ed


@pytest.mark.parametrize("curve", ["normal", "precision"])
@pytest.mark.parametrize("kind", ["basic", "advanced"])
def test_one_chart_keeps_its_place(real_editor: dict, kind: str, curve: str) -> None:
    """Round 3 (A7 / A8): one chart area. The chart square, the Stick and
    Output bars and the readouts are at the same place and size in Basic
    and Advanced and for both curves; in Advanced the REAL Response Curve
    editor's grid lies on the square, at the size the window gives it."""
    places = real_editor["places"]
    want = places["basic_normal"]
    got = places[f"{kind}_{curve}"]
    for name in ("chart", "stickBar", "outputBar", "readouts"):
        assert got[name] == pytest.approx(want[name], abs=1), (name, got, want)
    if kind == "advanced":
        assert got["grid"] == pytest.approx(want["chart"], abs=1), got
        assert got["fixedSize"] == round(want["chart"][2])


@pytest.mark.parametrize("kind", ["basic", "advanced"])
def test_default_size_shows_everything_without_scrolling(
    real_editor: dict, kind: str
) -> None:
    """At 1100x860 the bottom (Apply to other axes on this device) fits
    above Remove / Cancel / Save, with the chart at its ~300 px floor or
    more."""
    place = real_editor["places"][f"{kind}_normal"]
    assert place["contentHeight"] <= place["scrollHeight"] + 1, place
    assert place["applyBottom"] <= place["saveBottom"] - 8, place
    assert place["saveBottom"] <= place["windowHeight"], place
    assert place["chart"][2] >= 300


def test_default_size_is_the_contents_size(real_editor: dict) -> None:
    """Round 4, item 12: the default size fits the Precision-on layout: no
    scrolling, no empty space right or below; the chart at its default."""
    fit = real_editor["fit"]
    assert fit["window"] == fit["size"], fit
    assert fit["contentHeight"] <= fit["scrollHeight"] + 1, fit
    assert fit["contentHeight"] >= fit["scrollHeight"] - 4, fit
    assert abs(fit["chart"] - fit["wantChart"]) <= 2, fit
    assert 0 <= fit["rightSpace"] <= 24, fit
    assert 0 <= fit["bottomSpace"] <= 16, fit


@pytest.fixture(scope="module")
def real_editor_big(tmp_path_factory: pytest.TempPathFactory) -> dict:
    return _run(tmp_path_factory.mktemp("home"), "1400x1100", "noscale", "real-editor")


def test_chart_grows_with_the_window(real_editor: dict, real_editor_big: dict) -> None:
    """The square takes the free height (up to 560 dp) and keeps its place in
    Basic and Advanced and on both tabs at the larger size too."""
    small = real_editor["places"]["basic_normal"]["chart"][2]
    places = real_editor_big["places"]
    big = places["basic_normal"]
    assert big["chart"][2] > small + 100
    assert big["chart"][2] <= 560
    assert big["contentHeight"] <= big["scrollHeight"] + 1
    for name, got in places.items():
        for part in ("chart", "stickBar", "outputBar", "readouts"):
            assert got[part] == pytest.approx(big[part], abs=1), (name, part)
