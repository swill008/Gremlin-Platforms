# -*- coding: utf-8; -*-
# SPDX-License-Identifier: GPL-3.0-only

"""The Sensitivity window's screen (05 S155-S160) and the Device Bindings
row menu's Sensitivity… (S126).

The window runs off-screen in its own process (sensitivity_window_smoke.py)
with a fake SensitivityWindowModel holding the contract's API, at the
default size and at a small window with UI scale 200 %. The QML's model
names are checked against the real model, and the menu's rule is run from
the page's own function text."""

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


def test_precision_section_follows_the_switch(run: dict) -> None:
    assert run["precisionShownOff"] is False
    assert run["precisionSet"] is True
    assert run["precisionShownOn"] is True


def test_gentle_at_only_for_one_end(run: dict) -> None:
    assert run["gentleShownCenter"] is False
    assert run["gentleShownOneEnd"] is True


def test_quick_picks_name_their_curve(run: dict) -> None:
    assert run["picks"] == [
        ["quickPick", "precision", "Half speed"],
        ["quickPick", "normal", "Very gentle"],
    ]


def test_save_is_off_with_its_reason_and_no_unread_warning(run: dict) -> None:
    """S156, S158 (changed: an unticked button is simply not heard)."""
    assert run["noNotReadMessage"] is True
    assert run["saveEnabledNoButton"] is False
    assert run["saveProblemShown"] is True
    assert run["saveEnabledButton"] is True


def test_lists_graph_and_readout(run: dict) -> None:
    assert run["alsoShown"] is True
    assert run["alsoTick"] is True
    assert run["alsoCalls"] == [["also", "parent:axis:2", True]]
    assert run["otherText"] == "Also on this axis: Map to vJoy"
    assert run["halfway"].startswith("Half-way gives ")
    assert run["dotShown"] is True
    assert run["removeShown"] is True


def test_while_running_it_can_be_read_not_saved(run: dict) -> None:
    """S155, S160."""
    assert run["runningNote"] is True
    assert run["saveEnabledRunning"] is False
    assert run["removeEnabledRunning"] is False
    assert run["liveShown"] is True
    assert run["liveText"] == "Precision: on"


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
