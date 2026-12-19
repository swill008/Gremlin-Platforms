# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""tools/deploy_batch.py with a fake windeployqt (nothing real is run)."""

from __future__ import annotations

import pathlib
import sys
import types
from collections.abc import Callable

import pytest

_ROOT = pathlib.Path(__file__).resolve().parents[2]
sys.path.insert(0, str(_ROOT / "tools"))
import deploy_batch as db  # type: ignore[import-not-found]  # noqa: E402
import package_native as pkg  # type: ignore[import-not-found]  # noqa: E402


def _repo(tmp_path: pathlib.Path) -> pathlib.Path:
    repo = tmp_path / "repo"
    for name in pkg.DATA_DIRS:
        (repo / name).mkdir(parents=True)
        (repo / name / "x.txt").write_text("x")
    for name in pkg.DATA_FILES:
        (repo / name).write_text("{}")
    for rel in pkg.DRIVER_DLLS:
        (repo / rel).parent.mkdir(parents=True, exist_ok=True)
        (repo / rel).write_text("dll")
    for plugin_id, (_package, dll) in pkg.PLUGIN_DLLS.items():
        folder = repo / "plugins" / plugin_id
        (folder / "ui").mkdir(parents=True)
        (folder / "ui" / "Main.qml").write_text("Item {}")
        manifest = f'{{"id": "{plugin_id}", "dll": "{dll}", "qml": "ui/Main.qml"}}'
        (folder / "plugin.json").write_text(manifest)
    return repo


def _target(tmp_path: pathlib.Path) -> pathlib.Path:
    target = tmp_path / "release"
    target.mkdir()
    for built in pkg.BINARIES:
        (target / built).write_text("exe")
        (target / (built.removesuffix(".exe").replace("-", "_") + ".pdb")).write_text(
            "pdb"
        )
    for _package, dll in pkg.PLUGIN_DLLS.values():
        (target / dll).write_text("dll")
    return target


def _tool(tmp_path: pathlib.Path) -> pathlib.Path:
    bin_dir = tmp_path / "qt" / "bin"
    bin_dir.mkdir(parents=True)
    tool = bin_dir / "windeployqt.exe"
    tool.write_text("")
    off = tmp_path / "qt" / "plugins" / "platforms"
    off.mkdir(parents=True)
    (off / "qoffscreen.dll").write_text("dll")
    return tool


def _fake(
    modules: tuple[str, ...], calls: list[list[str]]
) -> Callable[..., types.SimpleNamespace]:
    def run(command: list[str], **_kw: object) -> types.SimpleNamespace:
        calls.append(command)
        out = pathlib.Path(command[command.index("--dir") + 1])
        for module in modules:
            (out / "qml" / module).mkdir(parents=True, exist_ok=True)
            (out / "qml" / module / "qmldir").write_text("module")
        return types.SimpleNamespace(returncode=0)

    return run


def test_full_deploy_passes_the_check(tmp_path: pathlib.Path) -> None:
    calls: list[list[str]] = []
    repo, out, res = _repo(tmp_path), tmp_path / "app", tmp_path / "res"
    problems = db.deploy(
        _target(tmp_path),
        out,
        res,
        repo,
        _tool(tmp_path),
        _fake(db.REQUIRED_QML, calls),
        lambda _n: [],
    )
    assert problems == []
    assert [pathlib.Path(c[-1]).name for c in calls] == [
        "gremlin_app.exe",
        "Gremlin Input Tester.exe",
    ]
    assert all(str(repo / "qml") in c for c in calls)
    assert (out / "Gremlin Device Helper.exe").is_file()
    assert (out / "Gremlin Device Helper.pdb").is_file()
    assert (out / "platforms" / "qoffscreen.dll").is_file()
    assert (res / "version.json").is_file() and (
        res / "vjoy" / "vJoyInterface.dll"
    ).is_file()
    # The shipped plugins' DLLs sit beside their plugin.json (fails on the old deploy,
    # which copied the plugins folder from the repo but no DLL into it).
    for plugin_id, (_package, dll) in pkg.PLUGIN_DLLS.items():
        assert (res / "plugins" / plugin_id / dll).is_file()


def test_a_plugin_without_its_dll_is_reported(tmp_path: pathlib.Path) -> None:
    repo, out, res = _repo(tmp_path), tmp_path / "app", tmp_path / "res"
    target = _target(tmp_path)
    (target / pkg.PLUGIN_DLLS["example"][1]).unlink()
    with pytest.raises(db.DeployError, match="plugin"):
        db.deploy(
            target,
            out,
            res,
            repo,
            _tool(tmp_path),
            _fake(db.REQUIRED_QML, []),
            lambda _n: [],
        )


def test_deploy_missing_quick_fails_the_check(tmp_path: pathlib.Path) -> None:
    repo, out, res = _repo(tmp_path), tmp_path / "app", tmp_path / "res"
    modules = tuple(m for m in db.REQUIRED_QML if m != "QtQuick")
    problems = db.deploy(
        _target(tmp_path),
        out,
        res,
        repo,
        _tool(tmp_path),
        _fake(modules, []),
        lambda _n: [],
    )
    assert any("QML module QtQuick " in p for p in problems)


def test_missing_offscreen_and_exe_are_reported(tmp_path: pathlib.Path) -> None:
    out = tmp_path / "app"
    out.mkdir()
    problems = db.check(out, tmp_path / "res")
    assert any("qoffscreen" in p for p in problems)
    assert any("gremlin_app.exe" in p for p in problems)


def test_refuses_a_folder_with_a_running_app(tmp_path: pathlib.Path) -> None:
    out = tmp_path / "app"
    with pytest.raises(db.DeployError, match="running"):
        db.refuse_if_running(out, lambda _n: [out / "gremlin_app.exe"])
    db.refuse_if_running(out, lambda _n: [tmp_path / "other" / "gremlin_app.exe"])


def test_windeployqt_failure_is_an_error(tmp_path: pathlib.Path) -> None:
    def bad(command: list[str], **_kw: object) -> types.SimpleNamespace:
        return types.SimpleNamespace(returncode=3)

    (tmp_path / "app").mkdir()
    with pytest.raises(db.DeployError, match="exit 3"):
        db.deploy_qt(tmp_path / "app", _repo(tmp_path), _tool(tmp_path), bad)


def test_missing_release_exe_is_an_error(tmp_path: pathlib.Path) -> None:
    (tmp_path / "app").mkdir()
    with pytest.raises(db.DeployError, match="not found"):
        db.copy_programs(tmp_path / "empty", tmp_path / "app")


def test_find_windeployqt_uses_qmake_folder(tmp_path: pathlib.Path) -> None:
    tool = _tool(tmp_path)
    assert db.find_windeployqt({"QMAKE": str(tool.parent / "qmake.exe")}) == tool
