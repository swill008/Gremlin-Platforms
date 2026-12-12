# -*- coding: utf-8; -*-
# SPDX-License-Identifier: GPL-3.0-only

"""The Sensitivity window's screen (05 S155-S160) and the Device Bindings row
menu's Sensitivity… (S126). The window runs off-screen in its own process
(sensitivity_window_smoke.py) with a fake SensitivityWindowModel (registered
under the Rust model's QML name) holding the contract's API, at the default
size and at a small window with UI scale 200 %. Layout (round 4, A28 / A20 /
A27): rows on shared columns (Control style,
Precision mode, Normal/Precision, Curve), the chart with Stick and Output
bars, the Stick-at table, the key, tooltips in place of grey notes, and each
curve Basic or Advanced (Response Curve). Round 6: bars right of the chart,
the table and key centred under it, Save's reason and the output now as
tooltips, Apply on two lines, and the window opening at its content's size
every time (opened the page's way, on a large off-screen screen). Round 7:
nothing shows or hides on a toggle (unused parts grey), Gentle at None /
Center / Start / End, no running note line. Round 8: nothing moves between
Basic and Advanced (the Response Curve editor always there, Chosen Point
left of the square, grey on a placeholder in Basic). The QML's
model names are checked against the real model, and the menu's rule is run
from the page's own function text."""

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
    row, can be used while Precision mode is on; off, they still show,
    grey (round 7). Each part: [shown, usable]."""
    assert run["precisionOff"] == {
        "sensitivityPrecisionSection": [True, False],
        "sensitivityCurveChoice": [True, False],
    }
    assert run["precisionSet"] is True
    assert run["precisionOn"] == {
        "sensitivityPrecisionSection": [True, True],
        "sensitivityCurveChoice": [True, True],
        "sensitivityStickRow_precision": [True, True],
        "sensitivityKeyPrecision": [True, True],
    }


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
        "stickBar": preview,
        "outputBar": preview,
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


def test_gentle_at_none_center_start_end_grey_by_control_style(run: dict) -> None:
    """Round 7: Gentle at always shows None / Center / Start / End, None in
    the first choice column and the rest evenly spaced after it; Center is
    grey for One end, Start and End grey for Center; the model's gentle is
    the one ticked; a click calls setGentle and ends one Undo step."""
    assert run["gentleCenter"] == {
        "shown": True,
        "usable": ["None", "Center"],
        "checked": ["Center"],
    }
    assert run["gentleOneEnd"] == {
        "shown": True,
        "usable": ["None", "Start", "End"],
        "checked": ["Start"],
    }
    assert run["gentleFirstColumn"] == 0
    gaps = run["gentleGaps"]
    assert max(gaps) - min(gaps) <= 1 and min(gaps) > 0, gaps
    assert run["gentleNoneCalls"] == [["setGentle", "none"], ["commitStep"]]


def test_curvature_is_lit_with_gentle_at_none(run: dict) -> None:
    """Round 6 (2026-12-06, replaces round 7's grey): Curvature (name,
    slider and box) and Output range stay usable with Gentle at None, for
    Center and One end; typing 30 sets it and ends one Undo step."""
    assert run["curvatureNone"] == [True, True, True, True]
    assert run["curvatureNoneCenter"] == [True, True, True]
    assert run["curvatureStart"] == [True, True, True]
    assert run["curvatureTyped"] == [["set", "normalCurvature", 30], ["commitStep"]]


def test_unused_parts_are_grey_not_hidden(run: dict) -> None:
    """Round 7 (S155): at open (Center, Precision mode off, no other axes,
    nothing saved) every part shows; the unused ones are grey: Start / End,
    the precision button / Press… / Hold / Toggle, the Normal/Precision row
    (on Normal), the Stick at table's Precision row and the key's Precision
    entry, Apply ("no other axes") and Remove. Each part: [shown, usable]."""
    grey = run["greyAtOpen"]
    usable = {
        "sensitivityGentleAt",
        "sensitivityGentleNone",
        "sensitivityGentleCenter",
        "sensitivityPrecisionSwitch",
        "sensitivity_normalCurvatureLabel",
        "sensitivity_normalCurvatureSlider",
        "sensitivity_normalCurvatureBox",
        "sensitivity_normalStartFrom",
        "sensitivity_normalFineTune",
    }
    assert grey == {n: [True, n in usable] for n in grey}, grey
    assert run["normalCheckedOff"] is True
    assert run["noOtherAxesText"] == "no other axes"


def test_toggles_never_move_the_window_or_the_chart(run: dict) -> None:
    """Round 7 / round 8: Precision mode, the curve edited, Control style,
    Gentle at and Basic / Advanced change nothing's place: the window and
    its fitted size, the rows above the chart, Start from, the editor
    (Chosen Point, curve-type row, Deadzone), the chart, the bars, the
    Stick at table, the key, Fine-tune, Apply and every button."""
    still = run["stillLayout"]
    start = still["start"]
    assert {"startFrom", "editor", "fineTune", "cancel", "remove"} <= set(start)
    for name, got in still.items():
        for part, where in start.items():
            assert got[part] == where, (name, part, got[part], where)


def test_basic_shows_the_editor_grey_on_the_placeholder(run: dict) -> None:
    """Round 8 (S155): a Basic curve loads the Response Curve editor on the
    model's placeholderEditor, Chosen Point on the left, grey, with no grid
    (the window's chart draws in the square)."""
    assert run["placeholderAtOpen"] == {
        "loaded": True,
        "action": True,
        "pointBoxesLeft": True,
        "showGrid": False,
        "enabled": False,
    }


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
    assert run["saveTipNoButton"] == "Press… to set the precision button."
    assert run["saveEnabledButton"] is True
    assert run["saveTipButton"] == ""


def test_save_reason_is_the_grey_saves_tooltip_with_press_lit(run: dict) -> None:
    """Round 6, item 2: no amber text; the greyed Save's tooltip names why
    (read by a frame the size of Save: a grey button takes no hover). The
    missing button lights Press…."""
    assert run["noAmberProblem"] is True
    assert run["saveFrameOnSave"] is True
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


def test_output_bar_tooltip_says_the_output_now(run: dict) -> None:
    """Round 6, item 3: no Output now line; the Output bar's tooltip is the
    model's outputTip (Precision on/off and "before …" in it); with none,
    the preview note."""
    assert run["noOutputNowLine"] is True
    assert run["outputBarTip"] == "Output 30 %  ·  before Response Curve"
    assert run["outputTipPrecision"] == (
        "Output 30 %  ·  Precision on  ·  before Response Curve"
    )
    assert run["outputTipNone"] == "Preview only: nothing is sent to vJoy until Run."


def test_key_sits_below_the_stick_at_table(run: dict) -> None:
    """Round 4, item 11: Stick at, then the key."""
    assert run["keyBelowTable"] is True


def test_bars_right_of_the_chart_table_and_key_centred_under_it(run: dict) -> None:
    """Round 6, items 1 and 4: Stick then Output right of the chart, their
    tracks as tall as it; the Stick at table and the key under the chart,
    centred on the square (round 8); Fine-tune below them."""
    got = run["round6Layout"]
    assert got["barsRight"] is True, got
    assert got["barsTop"] == [0, 0], got
    assert got["trackHeight"] == 0, got
    assert got["tableBelowChart"] is True, got
    assert abs(got["tableCentre"]) <= 1, got
    assert abs(got["keyCentre"]) <= 1, got
    assert got["fineTuneBelow"] is True, got


def test_apply_row_on_two_lines_naming_the_device(run: dict) -> None:
    """Round 6, items 6 and 7: "Apply to other axes on <device>:" (no
    "this"), the axes on the line below; left, with Fine-tune."""
    assert run["applyText"] == "Apply to other axes on Test Stick:"
    assert run["applyTwoLines"] is True
    assert len(set(run["applyLeft"])) == 1, run["applyLeft"]


def test_stick_and_output_bars_follow_the_live_value(run: dict) -> None:
    """Round 4, item 1: the frames always show; empty with no value."""
    assert run["barsShown"] is True
    assert run["barTexts"] == ["50 %", "30 %"]
    assert run["barsShownNoLive"] is True
    assert run["barTracksShownNoLive"] is True
    assert run["barFillsShownNoLive"] is False


def test_stick_at_table_one_row_per_curve(run: dict) -> None:
    assert run["stickCells"] == ["Normal", "16 %", "100 %", "Precision", "50 %"]


def test_preview_only_is_a_tooltip_while_run_is_off(run: dict) -> None:
    """Round 4: on the Stick bar; none while running."""
    preview = "Preview only: nothing is sent to vJoy until Run."
    assert run["previewTipOff"] == preview
    assert run["previewTipPreviewing"] == preview
    assert run["previewTipRunning"] == ""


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
        "basicShown": True,
        "basicUsable": False,
        "advancedShown": True,
        "editorUsable": True,
        "curvatureUsable": [False, False, False],
        "pointBoxesLeft": True,
        "showGrid": True,
        "loaded": True,
        "actionIsEditor": True,
        "fixedSize": run["advanced"]["chartSize"],
        "chartSize": run["advanced"]["chartSize"],
    }
    assert run["advanced"]["chartSize"] > 0
    # Back to Basic: the placeholder again.
    assert run["editorGone"] is True


def test_curve_basic_advanced_switch_never_asks(run: dict) -> None:
    """Round 5, item 2: Basic <-> Advanced keeps both sides, so no "Replace
    your custom curve?" question; each click is one setKind."""
    back = run["toBasic"]
    assert back["asked"] == [False, False, False]
    assert back["calls"] == [
        ["setKind", "normal", "advanced"],
        ["setKind", "normal", "basic"],
        ["setKind", "normal", "advanced"],
        ["setKind", "normal", "basic"],
    ]
    assert back["kind"] == "basic"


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
    """S155, S160. Round 7: no "Profile running" line; the controls are
    grey (the Normal/Precision row still picks what is shown) and Save's
    tooltip says why."""
    assert run["runningNoteGone"] is True
    assert run["runningGrey"] == {
        "sensitivityShapeCenter": False,
        "sensitivityGentleNone": False,
        "sensitivityPrecisionSwitch": False,
        "sensitivityPressButton": False,
        "sensitivityKindBasic": False,
        "sensitivity_normalPick_Linear": False,
        "sensitivity_normalCurvatureSlider": False,
        "sensitivity_normalOutputBox": False,
        "sensitivityAlso_parent:axis:2": False,
        "sensitivityEditPrecision": True,
    }
    assert run["saveTipRunning"] == "Profile running: stop it to edit"
    assert run["saveEnabledRunning"] is False
    assert run["removeEnabledRunning"] is False
    # Precision on: the Output bar takes the Precision curve's colour.
    assert run["outputBarColorRunning"] == run["precisionColor"]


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
    import rust_models  # pyright: ignore[reportMissingImports]  (test/)

    meta = rust_models.Made("SensitivityWindowModel").m.metaObject()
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
    import rust_models  # pyright: ignore[reportMissingImports]  (test/)

    shown = re.search(
        r'model: \["Linear", "Gentle", "Very gentle", "Half speed"\]', _WINDOW
    )
    assert shown is not None
    names = ("Linear", "Gentle", "Very gentle", "Half speed")
    # Quick picks (S155): name -> (curvature, output range %), as the model has them.
    picks = {"linear": (0, 100), "gentle": (40, 100), "very gentle": (80, 100),
             "half speed": (0, 50)}  # fmt: skip
    assert sorted(picks) == sorted(n.lower() for n in names)
    made = rust_models.Made("SensitivityWindowModel")
    for name in names:
        made.run("m.normalCurvature = 7; m.normalOutput = 33")
        made.run(f'm.quickPick("normal", "{name}")')
        got = (made.m.property("normalCurvature"), made.m.property("normalOutput"))
        assert got == picks[name.lower()], name
        assert made.m.property("normalPick") == name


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
    assert run["paneProblemTip"] == "Close the action editor on this axis first."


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
    # The size load() opens it at (on a 2560x1440 off-screen screen).
    return _run(tmp_path_factory.mktemp("home"), "fit", "noscale", "real-editor")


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
    # Round 8: X / Y boxes (Chosen Point) left of the grid, Deadzone below.
    bottom = image[1] + image[3]
    for spin in ed["spins"]:
        assert spin[0] + spin[2] <= image[0], (spin, image)
    assert ed["deadzoneLabel"][1] >= bottom, (ed["deadzoneLabel"], image)
    for slider in ed["sliders"]:
        assert slider[1] >= bottom, (slider, image)
    # The editor holds all of it and fits the chart area's width.
    editor, tab = ed["editor"], ed["tab"]
    assert editor[1] + editor[3] >= max(s[1] + s[3] for s in ed["sliders"])
    assert editor[0] >= tab[0] and editor[0] + editor[2] <= tab[0] + tab[2] + 1
    assert max(s[0] + s[2] for s in ed["spins"]) <= tab[0] + tab[2] + 1
    # The readouts (Stick at, key) sit below the editor.
    assert ed["readouts"][1] >= editor[1] + editor[3], ed


@pytest.mark.parametrize("curve", ["normal", "precision"])
@pytest.mark.parametrize("kind", ["basic", "advanced"])
def test_one_chart_keeps_its_place(real_editor: dict, kind: str, curve: str) -> None:
    """Round 3 (A7 / A8), round 8: one chart area. The chart square, the
    REAL Response Curve editor (Chosen Point left, curve-type row above,
    Deadzone below), Start from, the bars right next to the square, the
    readouts and Fine-tune are at the same place in Basic and Advanced and
    for both curves; in Advanced the editor's grid lies on the square, at
    the size the window gives it. Basic: the editor grey, Start from and
    Fine-tune usable; Advanced the other way round."""
    places = real_editor["places"]
    want = places["basic_normal"]
    got = places[f"{kind}_{curve}"]
    for name in (
        "chart",
        "editor",
        "chosenPoint",
        "startFrom",
        "fineTune",
        "stickBar",
        "outputBar",
        "readouts",
    ):
        assert got[name] is not None, (name, got)
        assert got[name] == pytest.approx(want[name], abs=1), (name, got, want)
    chart_right = got["chart"][0] + got["chart"][2]
    gap = got["stickBar"][0] - chart_right
    assert 0 <= gap <= 24, got
    assert got["stickBar"][1] == pytest.approx(got["chart"][1], abs=1), got
    assert got["chosenPoint"][0] + got["chosenPoint"][2] <= got["chart"][0], got
    assert got["startFrom"][1] + got["startFrom"][3] <= got["editor"][1], got
    assert got["editorEnabled"] is (kind == "advanced"), got
    assert got["basicEnabled"] is (kind == "basic"), got
    if kind == "advanced":
        assert got["grid"] == pytest.approx(want["chart"], abs=1), got
        assert got["fixedSize"] == round(want["chart"][2])


@pytest.mark.parametrize("kind", ["basic", "advanced"])
def test_default_size_shows_everything_without_scrolling(
    real_editor: dict, kind: str
) -> None:
    """At the size it opens at (its content's, round 6 item 8) the bottom
    (Apply to other axes on <device>) fits above Remove / Cancel / Save,
    with the chart at its ~300 px floor or more, in Basic and Advanced."""
    place = real_editor["places"][f"{kind}_normal"]
    assert place["contentHeight"] <= place["scrollHeight"] + 1, place
    assert place["applyBottom"] <= place["saveBottom"] - 8, place
    assert place["saveBottom"] <= place["windowHeight"], place
    assert place["chart"][2] >= 300


def test_default_size_is_the_contents_size(real_editor: dict) -> None:
    """Round 4, item 12: the default size fits the Precision-on layout: no
    scrolling, no empty space below; the chart at its default. Round 8: the
    block (Chosen Point, the square, the bars right next to it) fills the
    width, ending at the Output bar."""
    fit = real_editor["fit"]
    assert fit["window"] == fit["size"], fit
    assert fit["contentHeight"] <= fit["scrollHeight"] + 1, fit
    assert fit["contentHeight"] >= fit["scrollHeight"] - 4, fit
    assert abs(fit["chart"] - fit["wantChart"]) <= 2, fit
    assert abs(fit["blockSpace"][0] - fit["blockSpace"][1]) <= 1, fit
    assert fit["blockRightIsBars"] <= 1, fit
    assert 0 <= fit["bottomSpace"] <= 16, fit


@pytest.fixture(scope="module")
def real_editor_big(tmp_path_factory: pytest.TempPathFactory) -> dict:
    return _run(tmp_path_factory.mktemp("home"), "1700x1300", "noscale", "real-editor")


def test_chart_grows_with_the_window(real_editor: dict, real_editor_big: dict) -> None:
    """The square takes the free height (up to 560 dp) and keeps its place in
    Basic and Advanced and for both curves at the larger size too (the bars
    and readouts the same for both curves of a kind, round 6)."""
    small = real_editor["places"]["basic_normal"]["chart"][2]
    places = real_editor_big["places"]
    big = places["basic_normal"]
    assert big["chart"][2] > small + 100
    assert big["chart"][2] <= 560
    assert big["contentHeight"] <= big["scrollHeight"] + 1
    for name, got in places.items():
        assert got["chart"] == pytest.approx(big["chart"], abs=1), name
        for part in ("stickBar", "outputBar", "readouts", "editor", "fineTune"):
            assert got[part] == pytest.approx(big[part], abs=1), (name, part)


# +-------------------------------------------------------------------------
# | Round 5 (A29 / A30): Undo / Redo and the right-click menu

_MENU = [
    "Undo (Ctrl+Z)",
    "Redo (Ctrl+Y)",
    "-",
    "Copy Normal to Precision",
    "Reset to Linear",
    "Reset to Default",
    "-",
    "Revert to Saved",
]


def test_ctrl_z_undoes_and_ctrl_y_or_ctrl_shift_z_redoes(run: dict) -> None:
    """S155 (round 5): the window's keys, as the Device Bindings page's;
    nothing while the profile runs or with nothing to redo."""
    assert run["undoKeys"] == {
        "ctrlZ": [["undo"]],
        "ctrlYOff": [],
        "ctrlY": [["redo"]],
        "ctrlShiftZ": [["redo"]],
        "running": [],
    }


def test_right_click_anywhere_opens_the_window_menu(run: dict) -> None:
    """A29: the same menu on the Basic chart, a row's label and the
    readouts; rows that can't be used now are grey, not hidden."""
    menu = run["menu"]
    assert menu["onChart"] == _MENU
    assert menu["onLabel"] == _MENU
    assert menu["onReadouts"] == _MENU
    assert menu["enabledOnChart"] == {
        "Undo": True,
        "Redo": False,
        "Copy": True,
        "Reset": True,
        "Revert": False,
    }


def test_a_text_box_keeps_its_own_menu(run: dict) -> None:
    assert run["menu"]["onTextBox"] == []
    assert run["menu"]["textBoxPopups"] == 1


def test_copy_row_follows_the_curve_being_edited(run: dict) -> None:
    """Copy Precision to Normal while editing Precision; no copy row with
    Precision mode off."""
    assert run["menu"]["editingPrecision"][3] == "Copy Precision to Normal"
    assert run["menu"]["precisionOff"] == [r for r in _MENU if not r.startswith("Copy")]


def test_revert_to_saved_needs_changes(run: dict) -> None:
    assert run["menu"]["revertCleanEnabled"] is False


def test_menu_rows_call_the_model_for_the_edited_curve(run: dict) -> None:
    assert run["menuCalls"] == [
        ["undo"],
        ["redo"],
        ["copyCurve", "precision", "normal"],
        ["resetToLinear", "precision"],
        ["resetBasicToDefault", "precision"],
        ["revertToSaved"],
    ]


def test_menu_rows_are_grey_while_running(run: dict) -> None:
    assert run["menuRunningEnabled"] == []


def test_each_change_ends_one_undo_step(run: dict) -> None:
    """A slider drag (many moves) is one step, ended on release; a box
    edit, a choice, a quick pick, a tick and a finished Press… are one each;
    a cancelled Press… and the Normal/Precision row (window only) none."""
    steps = run["steps"]
    assert steps["dragMidway"] == 0
    assert steps["drag"] == 1
    assert steps["dragSets"] > 1
    for name in (
        "shape",
        "quickPick",
        "works",
        "precisionSwitch",
        "alsoAxis",
        "box",
        "captureDone",
    ):
        assert steps[name] == 1, name
    assert steps["captureCancelled"] == 0
    assert steps["editingChoice"] == 0


def test_advanced_editor_gets_the_window_rows_and_ends_steps(run: dict) -> None:
    """A30: the Response Curve editor's extraActions are the window's rows
    after a separator; its editFinished ends one step."""
    assert run["editorExtra"] == [
        "-",
        ["Undo", "Ctrl+Z", False],
        ["Redo", "Ctrl+Y", False],
        "-",
        ["Copy Normal to Precision", "", True],
        ["Reset to Linear", "", True],
        "-",
        ["Revert to Saved", "", False],
    ]
    assert run["editorCommits"] == 1


def test_real_editor_grid_menu_adds_the_window_rows(real_editor: dict) -> None:
    """A30 on the REAL editor: Add Point Here, Delete Point, then the
    window's rows; the window's own menu stays shut."""
    assert real_editor["editorMenu"] == {
        "rows": [
            "Add Point Here",
            "Delete Point (Delete)",
            "Reset to Default",
            "-",
            "Undo (Ctrl+Z)",
            "Redo (Ctrl+Y)",
            "-",
            "Copy Normal to Precision",
            "Reset to Linear",
            "-",
            "Revert to Saved",
        ],
        "windowMenuOpen": False,
    }


# +-------------------------------------------------------------------------
# | Round 6, item 8: the window opens at its content's size every time


@pytest.fixture(scope="module", params=["noscale", "scale150", "scale"])
def fit_open(
    request: pytest.FixtureRequest, tmp_path_factory: pytest.TempPathFactory
) -> dict:
    return _run(tmp_path_factory.mktemp("home"), "fit", request.param, "fit-open")


def test_opens_at_its_content_size_every_time(fit_open: dict) -> None:
    """Round 6, item 8 (the bug: ToolWindowMemory restored the last saved
    size, 1583x1101 in the user's settings, over the content's size). Opened
    the page's way (its openSensitivity: Helpers.createComponent, the real
    ToolWindowMemory saving to the temp profile) at UI scale 100 / 150 /
    200 %: it opens at its content's size (within the screen); resized
    larger, closed (the larger size is saved) and opened again, it is back
    at that size; larger again and Sensitivity… for another axis while it
    is open (the same window re-used), it fits again. The chart block is
    centred."""
    assert fit_open["errors"] == []
    assert fit_open["warnings"] == []
    first = fit_open["first"]
    assert first["size"] == first["fit"], first
    # The larger size was saved: the old code opened at it.
    saved = fit_open["saved"]
    assert [saved["w"], saved["h"]] == fit_open["resized"], fit_open
    assert fit_open["resized"][0] > first["size"][0], fit_open
    assert fit_open["newWindow"] is True
    assert fit_open["again"]["size"] == first["fit"], fit_open["again"]
    assert fit_open["reused"] is True
    assert fit_open["reopenedKey"] == "parent:axis:2"
    assert fit_open["reopened"]["size"] == first["fit"], fit_open["reopened"]
    for name in ("first", "again", "reopened"):
        got = fit_open[name]
        assert abs(got["blockLeft"] - got["blockRight"]) <= 1, (name, got)
        # Not held by the screen: the content's own size, all of it shown.
        if got["rawFit"] == got["fit"]:
            assert got["contentHeight"] <= got["scrollHeight"] + 1, (name, got)


def test_window_writes_no_binding_notice_opening_or_switching(
    real_editor: dict,
) -> None:
    """qt.log showed "qt.qml.binding.removal: The target property of the
    Binding element ... SensitivityWindow.qml was changed from elsewhere" at
    every open. With that logging on (as the program does) the real editor
    opening and the window switching Basic / Advanced and Normal /
    Precision write none."""
    assert [w for w in real_editor["warnings"] if "Binding" in w] == []
    assert real_editor["realLoaded"] is True
