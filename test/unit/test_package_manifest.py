# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""tools/package_native.py builds the decided folder, and the folder is checked.

Two parts (claude/plans/rust-port-packaging.md section 5, decisions 1a, 3a, 4a, 5a):

* a fake source tree and a fake cargo/Qt/Python input in a temp folder (tiny stand-in
  files) go through the script's own layout functions, and the result must pass
  `check_folder` and show the layout facts;
* a real built folder, when GREMLIN_PACKAGE_DIR names one (the end-of-port build), goes
  through the same `check_folder`; skipped otherwise.

No build, no download, no real drivers, nothing outside tmp_path.
"""

from __future__ import annotations

import io
import os
import pathlib
import sys
import zipfile

import pytest

_ROOT = pathlib.Path(__file__).resolve().parents[2]
sys.path.insert(0, str(_ROOT / "tools"))
try:
    import package_native as pn  # type: ignore[import-not-found]
finally:
    sys.path.remove(str(_ROOT / "tools"))


def _touch(path: pathlib.Path, text: str = "x") -> pathlib.Path:
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(text, encoding="utf-8")
    return path


def _fake_source(root: pathlib.Path) -> pathlib.Path:
    """A stand-in repository: only the files copy_data reads."""
    for folder in pn.DATA_DIRS:
        _touch(root / folder / "stand_in.txt")
    _touch(root / "qml" / "sub" / "Main.qml", "import QtQuick\n")
    for name in pn.DATA_FILES:
        _touch(root / name, "{}")
    for rel in pn.DRIVER_DLLS:
        _touch(root / rel)
    _touch(root / "native" / "licenses" / "crate.txt")
    return root


def _fake_release(release: pathlib.Path) -> pathlib.Path:
    """What cargo leaves in target/release."""
    for built in pn.BINARIES:
        _touch(release / built)
    _touch(release / pn.UI_EXTENSION[0])
    return release


def _fake_embed(path: pathlib.Path) -> pathlib.Path:
    """A tiny python-embed zip: DLL, launchers, kept and dropped pyd, a stdlib zip."""
    kept_pyd = sorted(pn.pyd_allow())[0]
    kept_dep = next((d for deps in pn.pyd_allow().values() for d in deps), None)
    inner = io.BytesIO()
    with zipfile.ZipFile(inner, "w") as z:
        z.writestr("os.pyc", "x")
        z.writestr("json/__init__.pyc", "x")
        z.writestr("idlelib/__init__.pyc", "x")
        z.writestr("tkinter/__init__.pyc", "x")
        z.writestr("test/__init__.pyc", "x")
    with zipfile.ZipFile(path, "w") as z:
        z.writestr(f"{pn.PY_TAG}.dll", "dll")
        z.writestr("python3.dll", "forwarder")
        z.writestr("python.exe", "launcher")
        z.writestr("pythonw.exe", "launcher")
        z.writestr("vcruntime140.dll", "crt")
        z.writestr(f"{kept_pyd}.pyd", "pyd")
        if kept_dep:
            z.writestr(kept_dep, "dep")
        z.writestr("_tkinter.pyd", "dropped")
        z.writestr("tcl86t.dll", "dropped")
        z.writestr(f"{pn.PY_TAG}.zip", inner.getvalue())
    return path


def _fake_qt(out: pathlib.Path) -> None:
    """What windeployqt leaves, with extras that trim_qt must delete."""
    for dll in ("Qt6Core.dll", "Qt6Gui.dll", "Qt6Qml.dll", "Qt6Charts.dll"):
        _touch(out / dll)
    for plugin in sorted(pn.qt_keep("plugin")) + ["styles", "tls"]:
        _touch(out / "qt" / "plugins" / plugin / "stand_in.dll")
    _touch(out / "qt" / "plugins" / "platforms" / "qoffscreen.dll")
    for module in sorted(pn.qt_keep("qml")) + ["QtQuick.Controls.Fusion", "QtQuick3D"]:
        _touch(out / "qt" / "qml" / pathlib.Path(*module.split(".")) / "qmldir")


def _build(tmp: pathlib.Path) -> pathlib.Path:
    """The script's steps 2 to 6 on fake inputs (no cargo, windeployqt or download)."""
    out = tmp / "out"
    out.mkdir()
    pn.copy_binaries(_fake_release(tmp / "release"), out)
    _fake_qt(out)
    pn.trim_qt(out)
    pn.write_qt_conf(out)
    pn.copy_data(out, _fake_source(tmp / "src"), tmp / "src" / "native")
    pn.unpack_python(_fake_embed(tmp / "embed.zip"), out)
    pn.write_program_files(out)
    return out


@pytest.fixture
def built(tmp_path: pathlib.Path) -> pathlib.Path:
    return _build(tmp_path)


def test_fake_build_passes_the_check(built: pathlib.Path) -> None:
    assert pn.check_folder(built) == []


def test_every_required_file_is_present(built: pathlib.Path) -> None:
    for rel in pn.required():
        assert (built / rel).exists(), rel
    assert "Gremlin Input Tester.exe" in pn.required()
    assert "gremlin_ui.pyd" in pn.required()


def test_exes_and_extension_use_installed_names(built: pathlib.Path) -> None:
    for installed in pn.BINARIES.values():
        assert (built / installed).is_file(), installed
    assert (built / "gremlin_ui.pyd").is_file()
    assert not (built / "gremlin_app.exe").exists()


def test_pth_has_the_two_relative_lines_and_no_site(built: pathlib.Path) -> None:
    lines = (built / "python313._pth").read_text(encoding="ascii").splitlines()
    assert lines == ["python313.zip", "DLLs"]
    assert not any("site" in line for line in lines)
    assert not any(os.path.isabs(line) or ":" in line for line in lines)


def test_python_dll_zip_and_dlls_dir(built: pathlib.Path) -> None:
    assert (built / "python313.dll").is_file()
    with zipfile.ZipFile(built / "python313.zip") as z:
        tops = {pn.stdlib_top(n) for n in z.namelist()}
    assert "os" in tops
    assert not tops & {"idlelib", "tkinter", "test"}
    names = {p.name for p in (built / "DLLs").iterdir()}
    assert names, "DLLs/ is empty (gap RUST-PKG-PYD-DLLS)"
    assert names <= pn.python_dll_files()
    assert "_tkinter.pyd" not in names
    for launcher in ("python.exe", "pythonw.exe", "python3.dll", "vcruntime140.dll"):
        assert not (built / launcher).exists()
        assert launcher not in names


def test_qt_is_trimmed_and_configured(built: pathlib.Path) -> None:
    plugins = {p.name for p in (built / "qt" / "plugins").iterdir()}
    assert plugins == pn.qt_keep("plugin")
    assert pn.qt_names(built, "qml") == pn.qt_keep("qml")
    assert (built / "qt" / "qml" / "QtQuick" / "qmldir").is_file()
    assert not (built / "qt" / "qml" / "QtQuick" / "Controls" / "Fusion").exists()
    assert (built / "qt" / "plugins" / "platforms" / "qoffscreen.dll").is_file()
    conf = (built / "qt.conf").read_text(encoding="ascii")
    assert "Plugins = qt/plugins" in conf
    assert "QmlImports = qt/qml" in conf


def test_one_set_of_qt_dlls_beside_the_exes(built: pathlib.Path) -> None:
    assert (built / "Qt6Core.dll").is_file()
    stray = [
        p
        for p in built.rglob("*")
        if p.is_file()
        and p.name.lower().startswith(("qt6", "shiboken6", "pyside6"))
        and p.parent != built
    ]
    assert not stray
    assert not (built / "PySide6").exists()
    assert not (built / "_internal").exists()


def test_data_is_loose_and_drivers_sit_in_their_folders(built: pathlib.Path) -> None:
    assert (built / "qml" / "sub" / "Main.qml").is_file()  # decision 3a: loose QML
    for rel in pn.DRIVER_DLLS:
        assert (built / rel).is_file(), rel
    assert not (built / "dill.dll").exists()  # no root copies for PATH lookup
    assert (built / "licenses" / "rust" / "crate.txt").is_file()


def test_program_files_lists_every_top_level_name(built: pathlib.Path) -> None:
    listed = (built / "program-files.txt").read_text(encoding="utf-8").splitlines()
    on_disk = sorted(p.name for p in built.iterdir() if p.name != "program-files.txt")
    assert listed == on_disk
    assert "qt" in listed and "python313.zip" in listed and "DLLs" in listed


def test_skip_qt_ignores_only_the_qt_requirements(built: pathlib.Path) -> None:
    (built / "qt.conf").unlink()
    pn.write_program_files(built)
    assert any("qt.conf" in p for p in pn.check_folder(built))
    assert pn.check_folder(built, skip_qt=True) == []


@pytest.mark.parametrize(
    ("damage", "expect"),
    [
        ("drop_ctl", "gremlin-ctl.exe"),
        ("drop_pyd", "gremlin_ui.pyd"),
        ("drop_python_zip", "python313.zip"),
        ("drop_dlls", "DLLs"),
        ("bad_pth", "python313._pth"),
        ("site_in_pth", "python313._pth"),
        ("extra_stdlib", "python_stdlib.txt"),
        ("extra_pyd", "DLLs/"),
        ("extra_qml", "qt qml"),
        ("extra_plugin", "qt plugin"),
        ("pyside", "PySide6"),
        ("second_qt", "second Qt"),
        ("stale_list", "program-files.txt"),
    ],
)
def test_check_catches_damage(built: pathlib.Path, damage: str, expect: str) -> None:
    def rebuild_zip(extra: str) -> None:
        zp = built / "python313.zip"
        with zipfile.ZipFile(zp, "a") as z:
            z.writestr(extra, "x")

    match damage:
        case "drop_ctl":
            (built / "gremlin-ctl.exe").unlink()
        case "drop_pyd":
            (built / "gremlin_ui.pyd").unlink()
        case "drop_python_zip":
            (built / "python313.zip").unlink()
        case "drop_dlls":
            for p in (built / "DLLs").iterdir():
                p.unlink()
            (built / "DLLs").rmdir()
        case "bad_pth":
            (built / "python313._pth").write_text("C:\\Python313\n", encoding="ascii")
        case "site_in_pth":
            (built / "python313._pth").write_text(
                "python313.zip\nDLLs\nimport site\n", encoding="ascii"
            )
        case "extra_stdlib":
            rebuild_zip("idlelib/__init__.pyc")
        case "extra_pyd":
            _touch(built / "DLLs" / "_tkinter.pyd")
        case "extra_qml":
            _touch(built / "qt" / "qml" / "QtQuick3D" / "qmldir")
        case "extra_plugin":
            _touch(built / "qt" / "plugins" / "tls" / "x.dll")
        case "pyside":
            _touch(built / "PySide6" / "Qt6Core.dll")
        case "second_qt":
            _touch(built / "DLLs" / "Qt6Core.dll")
        case "stale_list":
            _touch(built / "new_top_level_file.txt")
    problems = pn.check_folder(built)
    assert any(expect in p for p in problems), problems


def test_unpack_python_full_stdlib_keeps_everything(tmp_path: pathlib.Path) -> None:
    out = tmp_path / "full"
    out.mkdir()
    pn.unpack_python(_fake_embed(tmp_path / "embed.zip"), out, full_stdlib=True)
    with zipfile.ZipFile(out / "python313.zip") as z:
        tops = {pn.stdlib_top(n) for n in z.namelist()}
    assert {"idlelib", "tkinter"} <= tops
    assert (out / "DLLs" / "_tkinter.pyd").is_file()


def test_pin_matches_only_the_exact_file(tmp_path: pathlib.Path) -> None:
    fake = _fake_embed(tmp_path / "embed.zip")
    assert not pn.matches(fake, pn.PYTHON)
    assert not pn.matches(tmp_path / "missing.zip", pn.PYTHON)


def test_qt_targets_cover_the_qt_linked_binaries() -> None:
    assert set(pn.QT_TARGETS) == {"gremlin_ui.dll", "Gremlin Input Tester.exe"}
    assert set(pn.QT_PACKAGES) == {"gremlin_ui", "gremlin_input_tester"}
    assert pn.BINARIES["gremlin_input_tester.exe"] == "Gremlin Input Tester.exe"


# --- a real built folder (the end-of-port build) ---

_REAL = os.environ.get("GREMLIN_PACKAGE_DIR")


@pytest.mark.skipif(
    not _REAL,
    reason="set GREMLIN_PACKAGE_DIR to a folder built by tools/package_native.py",
)
def test_real_built_folder_passes_the_check() -> None:
    folder = pathlib.Path(_REAL or "")
    assert folder.is_dir(), folder
    assert pn.check_folder(folder) == []
    # Facts a stand-in tree cannot show: real Qt and Python files are in place.
    assert (folder / "Qt6Core.dll").is_file()
    assert (folder / "qt" / "plugins" / "platforms" / "qwindows.dll").is_file()
    assert (folder / "python313.dll").stat().st_size > 1_000_000
    assert (folder / "DLLs").is_dir() and any((folder / "DLLs").iterdir())
    assert not list(folder.rglob("*.pdb")), "symbols are never installed"
