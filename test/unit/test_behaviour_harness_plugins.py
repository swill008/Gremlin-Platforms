# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""The behaviour harness finds the Qt off-screen plugin before it starts the
Rust program, and skips (no start, no modal error box) when there is none.
Fake folders only: no program is started."""

import pathlib
import sys

import pytest

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parents[1] / "behaviour"))
sys.path.insert(0, str(pathlib.Path(__file__).resolve().parents[2] / "tools" / "gremlin_mcp"))

import harness  # noqa: E402  # pyright: ignore[reportMissingImports]


def _plugin(folder: pathlib.Path) -> pathlib.Path:
    (folder / "platforms").mkdir(parents=True)
    (folder / "platforms" / "qoffscreen.dll").write_bytes(b"")
    return folder


def test_plugin_next_to_the_exe(tmp_path):
    exe = tmp_path / "release" / "gremlin_app.exe"
    _plugin(exe.parent)
    nothing = tmp_path / "nowhere"
    assert harness.find_qt_plugins(exe, {}, nothing) == exe.parent


def test_plugin_in_plugins_and_qt_plugins_folders(tmp_path):
    exe = tmp_path / "a" / "gremlin_app.exe"
    found = _plugin(exe.parent / "qt" / "plugins")
    assert harness.find_qt_plugins(exe, {}, tmp_path / "x") == found


def test_plugin_via_the_qt_install_qmake(tmp_path):
    exe = tmp_path / "release" / "gremlin_app.exe"
    exe.parent.mkdir()
    plugins = _plugin(tmp_path / "Qt" / "plugins")
    env = {"QMAKE": str(tmp_path / "Qt" / "bin" / "qmake.exe")}
    assert harness.find_qt_plugins(exe, env, tmp_path / "x") == plugins


def test_plugin_via_the_fallback_install(tmp_path):
    exe = tmp_path / "release" / "gremlin_app.exe"
    exe.parent.mkdir()
    fallback = _plugin(tmp_path / "fallback")
    assert harness.find_qt_plugins(exe, {}, fallback) == fallback


def test_no_plugin_found(tmp_path):
    exe = tmp_path / "release" / "gremlin_app.exe"
    exe.parent.mkdir()
    assert harness.find_qt_plugins(exe, {}, tmp_path / "x") is None


def test_child_env_names_the_plugin_and_offscreen(tmp_path):
    plugins = tmp_path / "plugins"
    env = harness.program_child_env(tmp_path / "home", plugins)
    assert env["QT_QPA_PLATFORM"] == "offscreen"
    assert env["QT_PLUGIN_PATH"] == str(plugins)
    assert env["QT_QPA_PLATFORM_PLUGIN_PATH"] == str(plugins / "platforms")


def test_start_skips_without_a_plugin_and_never_launches(tmp_path, monkeypatch):
    exe = tmp_path / "release" / "gremlin_app.exe"
    exe.parent.mkdir()
    exe.write_bytes(b"")
    monkeypatch.delenv(harness.PROGRAM_ENV, raising=False)
    monkeypatch.setattr(harness, "program_command", lambda: [str(exe), "--test-api"])
    monkeypatch.setattr(harness, "find_qt_plugins", lambda *_a, **_k: None)
    with pytest.raises(harness.AnotherCopyOpen, match="off-screen plugin"):
        harness.Program(tmp_path / "home").start()
    assert not (tmp_path / "home").exists()
