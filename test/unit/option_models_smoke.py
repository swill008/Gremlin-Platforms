# -*- coding: utf-8; -*-
# SPDX-License-Identifier: GPL-3.0-only

"""TEMP (TMP-54): removed at J3 (the switch); with test_option_models.py.

Drives the Rust option models (UiScaleModel, WindowsScaleModel,
HighlightSpeedModel, LogLevelModel; native/crates/ui) made by QML against the
real Configuration in a temporary profile, and prints what happened as JSON,
for test_option_models.py. Also loads the four Options row pages."""

from __future__ import annotations

import json
import logging
import sys
from pathlib import Path

from smoke_exit import smoke_exit

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT))
sys.path.insert(0, str(ROOT / "test"))

import rust_models  # noqa: E402
from PySide6 import QtCore, QtQml  # noqa: E402

import gremlin.ui.model_factory  # noqa: E402,F401  (registers Gremlin.UI, as the app does)
from gremlin.config import Configuration  # noqa: E402
from gremlin.signal import signal  # noqa: E402
from gremlin.ui import (  # noqa: E402
    highlight_option,
    log_option,
    ui_scale_option,
    windows_scale_option,
)

ui_scale_option.register()
windows_scale_option.register()
highlight_option.ensure_registered()
from gremlin.types import PropertyType  # noqa: E402

cfg = Configuration()
cfg.register(
    "global", "general", "log-level", PropertyType.String, "Warning", "", {}, False
)
out: dict[str, object] = {}

# UI scale: clamped on save, the hub signal fires, a second model follows.
scale = rust_models.Made("UiScaleModel")
other = rust_models.Made("UiScaleModel")
hub: list[int] = []
signal.uiScaleChanged.connect(lambda: hub.append(1))
seen: list[int] = []
other.m.scaleChanged.connect(lambda: seen.append(int(other.prop("scale"))))
out["scaleRange"] = [scale.prop("minimum"), scale.prop("maximum")]
scale.call("setScale(150)")
out["scaleSaved"] = cfg.value("ui", "general", "ui-scale")
scale.call("setScale(999)")
out["scaleClamped"] = cfg.value("ui", "general", "ui-scale")
out["scaleSeenByOther"] = other.prop("scale")
out["scaleHub"] = len(hub) > 0 and len(seen) > 0
scale.call("setScale(-4)")
out["scaleLow"] = scale.prop("scale")

# Highlight speed.
speed = rust_models.Made("HighlightSpeedModel")
speed.call("setSpeed('fast')")
speed.call("setSpeed('bogus')")
out["speedBogus"] = speed.prop("speed")

# Log level: applied to the loggers, saved, and shared by every model.
opt = rust_models.Made("LogLevelModel")
reader = rust_models.Made("LogLevelModel")
opt.call("setLevel('Error')")
out["levelLogger"] = logging.getLogger("user").level == logging.ERROR
# A change from Python (History's Restore) reaches the models.
log_option.set_level("Info")
rust_models.settle()
out["levelFromPython"] = reader.prop("level")

# The four Options row pages load and bind.
engine = QtQml.QQmlEngine()
engine.addImportPath(str(ROOT / "theme"))
engine.addImportPath(str(ROOT / "qml"))
QtQml.qmlRegisterSingletonType(
    QtCore.QUrl.fromLocalFile(str(ROOT / "qml" / "Style.qml")),
    "Gremlin.Style", 1, 0, "Style",
)
pages = {}
for name in (
    "OptionUiScale",
    "OptionWindowsScale",
    "OptionHighlightSpeed",
    "OptionLogLevel",
):
    component = QtQml.QQmlComponent(
        engine, QtCore.QUrl.fromLocalFile(str(ROOT / "qml" / f"{name}.qml"))
    )
    item = component.create()
    pages[name] = (
        "ok" if item is not None
        else [e.toString() for e in component.errors()]
    )
    if item is not None:
        value, _ = QtQml.QQmlExpression(
            QtQml.QQmlEngine.contextForObject(item), item, "_model.toString()"
        ).evaluate()
        out[name + "Model"] = value
out["pages"] = pages
print(json.dumps(out), flush=True)
smoke_exit(0)
