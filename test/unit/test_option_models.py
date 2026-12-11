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


def test_the_rust_option_models_read_and_write_the_configuration(
    tmp_path: pathlib.Path,
) -> None:
    r = _run(tmp_path)
    # UI scale: default, range, clamped saves, other models follow.
    assert r["scaleStart"] == 100 and r["scaleRange"] == [70, 200]
    assert r["scaleSaved"] == 150 and r["scaleClamped"] == 200
    assert r["scaleSeenByOther"] == 200 and r["scaleHub"] is True
    assert r["scaleLow"] == 70
    # Windows scaling check box: saved at once, runs from the next start.
    assert r["winStart"] is False
    assert r["winSaved"] is True and r["winProp"] is True and r["winBack"] is False
    # Highlight speed: normalized, anything unknown is Slow.
    assert r["speedStart"] == "Slow" and r["speedSaved"] == "Fast"
    assert r["speedBogus"] == "Slow"
    # Log level: one setting for every model, applied to the loggers.
    assert r["levelStart"] == "Warning" and r["levelReader"] == "Error"
    assert r["levelLogger"] is True and r["levelSaved"] == "Error"
    assert r["levelFromPython"] == "Info"


def test_the_option_row_pages_use_the_rust_models(tmp_path: pathlib.Path) -> None:
    r = _run(tmp_path)
    assert r["pages"] == dict.fromkeys(
        (
            "OptionUiScale",
            "OptionWindowsScale",
            "OptionHighlightSpeed",
            "OptionLogLevel",
        ),
        "ok",
    )
    for page, model in (
        ("OptionUiScale", "UiScaleModel"),
        ("OptionWindowsScale", "WindowsScaleModel"),
        ("OptionHighlightSpeed", "HighlightSpeedModel"),
        ("OptionLogLevel", "LogLevelModel"),
    ):
        assert r[page + "Model"].startswith(model)
