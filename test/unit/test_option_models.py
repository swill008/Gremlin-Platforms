# -*- coding: utf-8; -*-
# SPDX-License-Identifier: GPL-3.0-only

"""The Options window's small setting rows as Rust models (native/crates/ui:
UiScaleModel, WindowsScaleModel, HighlightSpeedModel, LogLevelModel; 01
Options). The rules are tested in option_models.rs; here the models run made
by QML against the real Configuration."""

from __future__ import annotations

import json
import os
import pathlib
import sys

import proc_tree  # pyright: ignore[reportMissingImports]  (test/)

_HERE = pathlib.Path(__file__).resolve().parent
_ROOT = _HERE.parents[1]
_SMOKE = _HERE / "option_models_smoke.py"


def _run(tmp_path: pathlib.Path) -> dict:
    home = tmp_path / "home"
    (home / "Gremlin Platforms").mkdir(parents=True)
    env = dict(
        os.environ,
        USERPROFILE=str(home),
        QT_QPA_PLATFORM="offscreen",
        GREMLIN_OFFLINE="1",
        PYTHONIOENCODING="utf-8",
    )
    done = proc_tree.run(
        [sys.executable, str(_SMOKE)], cwd=_ROOT, env=env,
        text=True, encoding="utf-8", errors="replace", timeout=120,
    )
    lines = [ln for ln in (done.stdout or "").splitlines() if ln.startswith("{")]
    assert lines, (done.stdout, done.stderr)
    return json.loads(lines[-1])


# TEMP (TMP-54): removed at J3 (the switch). Kept: what the Options window
# cannot show (the UI scale slider has no objectName, so window.read does not
# list it; the models' hub signal, a second model following, the loggers'
# level, History's Restore). The cases that moved are in
# test/parity_ui/test_options_window.py.
def test_the_rust_option_models_keep_what_the_window_cannot_show(
    tmp_path: pathlib.Path,
) -> None:
    r = _run(tmp_path)
    # UI scale: range, clamped saves, other models follow.
    assert r["scaleRange"] == [70, 200]
    assert r["scaleSaved"] == 150 and r["scaleClamped"] == 200
    assert r["scaleSeenByOther"] == 200 and r["scaleHub"] is True
    assert r["scaleLow"] == 70
    # Highlight speed: anything unknown is Slow.
    assert r["speedBogus"] == "Slow"
    # Log level: applied to the loggers; a change from Python reaches the models.
    assert r["levelLogger"] is True
    assert r["levelFromPython"] == "Info"


def test_the_option_row_pages_use_the_rust_models(tmp_path: pathlib.Path) -> None:
    r = _run(tmp_path)
    for page, model in (
        ("OptionUiScale", "UiScaleModel"),
        ("OptionWindowsScale", "WindowsScaleModel"),
        ("OptionHighlightSpeed", "HighlightSpeedModel"),
        ("OptionLogLevel", "LogLevelModel"),
    ):
        assert r["pages"][page] == "ok"
        assert r[page + "Model"].startswith(model)
