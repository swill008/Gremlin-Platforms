# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""The QML debug server's plugins ship in every install (01 S220, setting 10).

Pure file checks, no build. tools/package_native.py keeps every qt/plugins folder
tools/package/qt_keep.txt names (trim_qt) and copies in every plugin DLL
tools/package/required_files.txt names that windeployqt left out.

Fails on the old lists: qmltooling was trimmed ("minus ... qmltooling") and no
qmldbg_*.dll was required, so an install had no debug plugins.
"""

from __future__ import annotations

import importlib.util
import pathlib
import sys
from types import ModuleType

_ROOT = pathlib.Path(__file__).resolve().parents[2]
_SCRIPT = _ROOT / "tools" / "package_native.py"

# The 12 plugins of Qt 6.11.2's plugins/qmltooling (release builds).
_PLUGINS = (
    "debugger",
    "inspector",
    "local",
    "messages",
    "native",
    "nativedebugger",
    "preview",
    "profiler",
    "quickeventreplay",
    "quickprofiler",
    "server",
    "tcp",
)


def _package_native() -> ModuleType:
    spec = importlib.util.spec_from_file_location("package_native_dbg", _SCRIPT)
    assert spec is not None and spec.loader is not None
    module = importlib.util.module_from_spec(spec)
    sys.modules[spec.name] = module
    spec.loader.exec_module(module)
    return module


def test_trim_keeps_the_qmltooling_folder() -> None:
    assert "qmltooling" in _package_native().qt_keep("plugin")


def test_every_install_requires_all_12_debug_plugins() -> None:
    required = set(_package_native().required())
    missing = [
        name
        for name in _PLUGINS
        if f"qt/plugins/qmltooling/qmldbg_{name}.dll" not in required
    ]
    assert missing == []


def test_only_the_12_debug_plugins_are_required() -> None:
    # The copy step takes each from <qt>/plugins/qmltooling; a name Qt lacks would stop
    # the
    # package (the "d" debug builds are not shipped).
    required = [
        rel
        for rel in _package_native().required()
        if rel.startswith("qt/plugins/qmltooling/")
    ]
    assert sorted(required) == sorted(
        f"qt/plugins/qmltooling/qmldbg_{name}.dll" for name in _PLUGINS
    )
