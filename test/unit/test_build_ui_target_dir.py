# -*- coding: utf-8; -*-
# SPDX-License-Identifier: GPL-3.0-only

"""tools/build_ui.py copies the module from the folder cargo built it in:
CARGO_TARGET_DIR when it is set, native/target when it isn't."""

from __future__ import annotations

import importlib.util
from pathlib import Path
from types import ModuleType

_TOOL = Path(__file__).resolve().parents[2] / "tools" / "build_ui.py"


def _load() -> ModuleType:
    spec = importlib.util.spec_from_file_location("build_ui_under_test", _TOOL)
    assert spec is not None and spec.loader is not None
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


def test_without_cargo_target_dir_the_native_target_is_used() -> None:
    tool = _load()
    assert tool.target_dir({}) == tool.NATIVE / "target"


def test_an_absolute_cargo_target_dir_is_used(tmp_path: Path) -> None:
    tool = _load()
    assert tool.target_dir({"CARGO_TARGET_DIR": str(tmp_path)}) == tmp_path


def test_a_relative_cargo_target_dir_is_relative_to_native() -> None:
    tool = _load()
    assert tool.target_dir({"CARGO_TARGET_DIR": "out"}) == tool.NATIVE / "out"
