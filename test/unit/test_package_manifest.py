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
import json
import os
import pathlib
import re
import sys
import zipfile

import pytest

_ROOT = pathlib.Path(__file__).resolve().parents[2]
sys.path.insert(0, str(_ROOT / "tools"))
try:
    import package_native as pn  # type: ignore[import-not-found]
finally:
    sys.path.remove(str(_ROOT / "tools"))


# D-J3-QT-IMAGEFORMATS: the picture formats Python read through PySide6.
_IMAGE_PLUGINS = ("qwebp.dll", "qtiff.dll", "qwbmp.dll", "qicns.dll", "qtga.dll")


def _touch(path: pathlib.Path, text: str = "x") -> pathlib.Path:
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(text, encoding="utf-8")
    return path


def _fake_source(root: pathlib.Path) -> pathlib.Path:
    """A stand-in repository: only the files copy_data reads."""
    for folder in pn.DATA_DIRS:
        _touch(root / folder / "stand_in.txt")
    _touch(root / "qml" / "sub" / "Main.qml", "import QtQuick\n")
    _touch(root / "action_plugins" / "chain" / "ChainAction.qml", "import QtQuick\n")
    for plugin_id, (_package, dll) in pn.PLUGIN_DLLS.items():
        _touch(
            root / "plugins" / plugin_id / "plugin.json",
            json.dumps({"id": plugin_id, "dll": dll, "qml": "ui/Main.qml"}),
        )
        _touch(root / "plugins" / plugin_id / "ui" / "Main.qml", "import QtQuick\n")
        _touch(root / "plugins" / plugin_id / "data" / "stand_in.json", "{}")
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
    for _package, dll in pn.PLUGIN_DLLS.values():
        _touch(release / dll)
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
    for dll in (
        "Qt6Core.dll",
        "Qt6Gui.dll",
        "Qt6Widgets.dll",
        "Qt6Qml.dll",
        "Qt6Quick.dll",
        "Qt6Charts.dll",
    ):
        _touch(out / dll)
    for plugin in sorted(pn.qt_keep("plugin")) + ["styles", "tls"]:
        _touch(out / "qt" / "plugins" / plugin / "stand_in.dll")
    for rel in pn.required():
        if rel.startswith("qt/plugins/") and rel.endswith(".dll"):
            _touch(out / rel)
    for module in sorted(pn.qt_keep("qml")) + ["QtQuick.Controls.Fusion", "QtQuick3D"]:
        _touch(out / "qt" / "qml" / pathlib.Path(*module.split(".")) / "qmldir")


def _build(tmp: pathlib.Path) -> pathlib.Path:
    """The script's steps 2 to 6 on fake inputs (no cargo, windeployqt or download)."""
    out = tmp / "out"
    out.mkdir()
    release = _fake_release(tmp / "release")
    pn.copy_binaries(release, out)
    _fake_qt(out)
    pn.trim_qt(out)
    pn.write_qt_conf(out)
    pn.copy_data(out, _fake_source(tmp / "src"), tmp / "src" / "native")
    pn.copy_plugin_dlls(release, out)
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
    assert "Qt6Widgets.dll" in pn.required()
    assert not any(r.endswith(".pyd") for r in pn.required())


def test_exes_use_installed_names(built: pathlib.Path) -> None:
    for installed in pn.BINARIES.values():
        assert (built / installed).is_file(), installed
    assert not (built / "gremlin_ui.pyd").exists()  # no Python extension any more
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
    for name in _IMAGE_PLUGINS:
        assert (built / "qt" / "plugins" / "imageformats" / name).is_file(), name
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
        ("drop_widgets", "Qt6Widgets.dll"),
        ("drop_python_zip", "python313.zip"),
        ("drop_dlls", "DLLs"),
        ("bad_pth", "python313._pth"),
        ("site_in_pth", "python313._pth"),
        ("extra_stdlib", "python_stdlib.txt"),
        ("extra_pyd", "DLLs/"),
        ("extra_qml", "qt qml"),
        ("extra_plugin", "qt plugin"),
        ("drop_webp", "qwebp.dll"),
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
        case "drop_widgets":
            (built / "Qt6Widgets.dll").unlink()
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
        case "drop_webp":
            (built / "qt" / "plugins" / "imageformats" / "qwebp.dll").unlink()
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


def test_long_path_check_uses_the_install_prefix_and_the_240_limit(
    built: pathlib.Path,
) -> None:
    assert pn.INSTALL_PREFIX == "C:\\Program Files\\Gremlin Platforms\\"
    assert pn.MAX_INSTALLED_PATH == 240
    assert pn.long_paths(built) == []  # the fake build is short
    room = pn.MAX_INSTALLED_PATH - len(pn.INSTALL_PREFIX) - len("qml\\" + "\\x.q")
    fits = "qml\\" + "a" * (room - 1) + "\\x.q"  # 239 characters with the prefix
    over = "qml\\" + "a" * room + "\\x.q"  # 240
    assert len(pn.INSTALL_PREFIX + fits) == 239
    assert pn.too_long([fits]) == []
    assert len(pn.too_long([fits, over])) == 1
    assert "installed path" in pn.too_long([over])[0]


def test_repository_data_fits_under_a_typical_install_prefix() -> None:
    """The loose data folders are copied as they are: the longest file in the
    repository must stay installable (the real build checks the whole folder)."""
    longest = 0
    for folder in pn.DATA_DIRS:
        for p in (_ROOT / folder).rglob("*"):
            if p.is_file():
                rel = str(p.relative_to(_ROOT)).replace("/", "\\")
                longest = max(longest, len(pn.INSTALL_PREFIX + rel))
    assert longest < pn.MAX_INSTALLED_PATH, longest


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
    assert set(pn.QT_TARGETS) == {"gremlin_platforms.exe", "Gremlin Input Tester.exe"}
    assert set(pn.QT_PACKAGES) == {"gremlin_app", "gremlin_input_tester"}
    assert pn.BINARIES["gremlin_input_tester.exe"] == "Gremlin Input Tester.exe"


def test_one_cargo_build_of_the_four_programs_with_the_qt_side_on() -> None:
    command = pn.cargo_command()
    assert command[:5] == ["cargo", "build", "--release", "--locked", "-p"]
    packages = [command[i + 1] for i, a in enumerate(command) if a == "-p"]
    # The four programs, then the shipped plugins' DLLs (15-plugins S12).
    assert packages == [
        "gremlin_app",
        "gremlin_input_tester",
        "gremlin_helper",
        "gremlin_ctl",
        "gremlin_plugin_example",
        "gremlin_plugin_elite",
    ]
    assert "gremlin_ui" not in packages  # the cdylib / .pyd is gone
    assert command[-2:] == ["--features", "gremlin_app/qt,gremlin_input_tester/qt"]
    # every shipped exe comes from a built package
    assert set(pn.BINARIES.values()) >= set(pn.GUI_EXES)


def test_pdb_files_are_kept_apart_and_never_in_the_folder(
    built: pathlib.Path, tmp_path: pathlib.Path
) -> None:
    release = tmp_path / "release"
    for name in ("gremlin_app", "gremlin_input_tester", "gremlin_ctl"):
        _touch(release / f"{name}.pdb")
    _touch(release / "gremlin-ctl.pdb")  # cargo names the file after the binary
    kept = pn.copy_pdb(release, tmp_path / "pdb")
    assert "gremlin_app.pdb" in kept
    assert not list(built.rglob("*.pdb"))


def _pe(subsystem: int, linker: tuple[int, int] = (14, 44), rsrc: bool = True) -> bytes:
    """A minimal PE32+ header with one or two section names."""
    sections = [b".text\0\0\0"] + ([b".rsrc\0\0\0"] if rsrc else [])
    opt = bytearray(112 + 16 * 8)
    opt[0:2] = (0x20B).to_bytes(2, "little")
    opt[2], opt[3] = linker
    opt[68:70] = subsystem.to_bytes(2, "little")
    coff = (
        b"PE\0\0"
        + (0x8664).to_bytes(2, "little")
        + len(sections).to_bytes(2, "little")
        + bytes(12)
        + len(opt).to_bytes(2, "little")
        + bytes(2)
    )
    table = b"".join(s + bytes(32) for s in sections)
    return b"MZ" + bytes(58) + (64).to_bytes(4, "little") + coff + bytes(opt) + table


def _with_pe(built: pathlib.Path, name: str, data: bytes) -> None:
    (built / name).write_bytes(data)


def _all_pe(built: pathlib.Path) -> None:
    for installed in pn.BINARIES.values():
        sub = pn.SUBSYSTEM_GUI if installed in pn.GUI_EXES else pn.SUBSYSTEM_CONSOLE
        _with_pe(built, installed, _pe(sub))


def test_real_pe_headers_pass_when_windowed_with_resources(built: pathlib.Path) -> None:
    _all_pe(built)
    assert pn.pe_problems(built) == []


@pytest.mark.parametrize(
    ("name", "data", "expect"),
    [
        ("gremlin_platforms.exe", _pe(3), "subsystem 3, want 2"),
        ("Gremlin Input Tester.exe", _pe(3), "subsystem 3, want 2"),
        ("gremlin-ctl.exe", _pe(2), "subsystem 2, want 3"),
        ("gremlin_platforms.exe", _pe(2, rsrc=False), "no resource section"),
        ("Qt6Core.dll", _pe(2, linker=(14, 60)), "newer than the bundled runtime"),
    ],
)
def test_pe_check_catches(
    built: pathlib.Path, name: str, data: bytes, expect: str
) -> None:
    _all_pe(built)
    _with_pe(built, name, data)
    assert any(expect in p for p in pn.pe_problems(built)), pn.pe_problems(built)


def test_driver_dlls_are_covered_by_the_runtime_check(built: pathlib.Path) -> None:
    _all_pe(built)
    _with_pe(built, "dill/dill.dll", _pe(2, linker=(14, 50)))  # dill.dll's real toolset
    assert pn.pe_problems(built) == []
    _with_pe(built, "dill/dill.dll", _pe(2, linker=(14, 60)))
    assert any("dill/dill.dll" in p for p in pn.pe_problems(built))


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


# -- every folder the Rust program reads at run time is packaged -----------------

_NATIVE = _ROOT / "native" / "crates"
# `root.join("<name>")` / `self.root.join("gfx")` in non-test program code.
_ROOT_JOIN = re.compile(r"\broot\w*(?:\(\))?\s*\.join\(\s*\"([^\"/\\]+)\"")
# `const X_QML: &str = "qml/Main.qml"`: a path from the root as one string.
_ROOT_CONST = re.compile(
    r"const\s+\w+\s*:\s*&str\s*=\s*\"([A-Za-z_]+)/[^\"]*\.(?:qml|js|svg|png)\""
)
# Folders under the root that belong to the user's data or to tests, not the install.
# Folders made at run time or inside the Save Diagnostics zip ("screenshots",
# 01 S251), never read from the install root.
_RUNTIME_ONLY = {
    "modules", "library", "exports", "history", "photos", "logs", "screenshots"
}


def _program_sources() -> list[pathlib.Path]:
    out = []
    for p in _NATIVE.rglob("*.rs"):
        parts = p.relative_to(_NATIVE).parts
        if (
            "tests" in parts
            or "testdata" in parts
            or p.stem.endswith("tests")
            or p.stem == "tests"
            # A plugin crate is its own DLL: it reads its game's folders (Steam's
            # steamapps, Epic's manifests), never the program's install root.
            or parts[0].startswith("plugin_")
        ):
            continue
        out.append(p)
    return out


def _root_names() -> dict[str, str]:
    """Top-level name the program reads below the install root -> a file that does."""
    found: dict[str, str] = {}
    for p in _program_sources():
        text = p.read_text(encoding="utf-8")
        # Drop an inline `mod tests { ... }` tail: its folders are fixtures.
        text = text.split("#[cfg(test)]", 1)[0]
        for rx in (_ROOT_JOIN, _ROOT_CONST):
            for m in rx.finditer(text):
                found.setdefault(m.group(1), p.relative_to(_ROOT).as_posix())
    return found


def test_every_root_folder_the_program_loads_is_in_the_package_lists() -> None:
    """A folder the program reads from its install root must be copied by the script
    and named in required_files.txt: action_plugins was missing from both, so every
    action editor would have failed to load in the installed program."""
    names = _root_names()
    # The scan itself must see the folders we know: a regex that finds nothing passes.
    assert {"qml", "theme", "gfx", "action_plugins", "release-notes"} <= set(names), (
        names
    )
    shipped = (
        set(pn.DATA_DIRS)
        | set(pn.DATA_FILES)
        | {p.split("/")[0] for p in pn.DRIVER_DLLS}
    )
    listed = {r[1].split("/")[0] for r in pn.read_list("required_files.txt")}
    # A driver DLL is found by its own folder (the driver check covers it).
    missing = {
        n: where
        for n, where in names.items()
        if n not in _RUNTIME_ONLY and n not in shipped and not n.endswith(".dll")
    }
    assert not missing, f"read at run time but not in DATA_DIRS / DATA_FILES: {missing}"
    unlisted = {n for n in names if n in shipped and n not in listed}
    assert not unlisted, f"shipped but not in required_files.txt: {unlisted}"


def test_action_plugins_is_copied_and_its_editors_are_required(
    built: pathlib.Path,
) -> None:
    assert "action_plugins" in pn.DATA_DIRS
    assert (built / "action_plugins" / "stand_in.txt").is_file()
    assert "action_plugins" in pn.required()
    assert "action_plugins/chain/ChainAction.qml" in pn.required()
    assert (_ROOT / "action_plugins" / "chain" / "ChainAction.qml").is_file()


def test_check_catches_a_missing_action_plugins_folder(built: pathlib.Path) -> None:
    import shutil

    shutil.rmtree(built / "action_plugins")
    problems = pn.check_folder(built)
    assert any("action_plugins" in p for p in problems), problems


def test_shipped_plugins_sit_in_the_plugins_folder_with_their_dll(
    built: pathlib.Path,
) -> None:
    """15-plugins S12, decision 5a: the example (and the Elite plugin) ship in the
    install under plugins/<id>/ with plugin.json, the DLL and the window's QML."""
    assert "plugins" in pn.DATA_DIRS
    assert set(pn.PLUGIN_DLLS) == {"example", "elite-dangerous"}
    for plugin_id, (_package, dll) in pn.PLUGIN_DLLS.items():
        folder = built / "plugins" / plugin_id
        assert (folder / "plugin.json").is_file(), plugin_id
        assert (folder / dll).is_file(), plugin_id
        assert (folder / "ui" / "Main.qml").is_file(), plugin_id
        assert f"plugins/{plugin_id}/{dll}" in pn.required()
    assert "plugins" in (built / "program-files.txt").read_text().splitlines()
    assert pn.check_folder(built) == []


def test_the_real_example_plugin_matches_its_packaging_entry() -> None:
    """The repository's plugins/example/plugin.json names the DLL packaging copies."""
    data = json.loads(
        (_ROOT / "plugins" / "example" / "plugin.json").read_text("utf-8")
    )
    assert data["id"] == "example"
    assert data["dll"] == pn.PLUGIN_DLLS["example"][1]
    assert (_ROOT / "plugins" / "example" / data["qml"]).is_file()
    cargo = (_ROOT / "native" / "crates" / "plugin_example" / "Cargo.toml").read_text(
        "utf-8"
    )
    assert f'name = "{pn.PLUGIN_DLLS["example"][0]}"' in cargo


def test_check_catches_a_plugin_whose_dll_is_missing(built: pathlib.Path) -> None:
    (built / "plugins" / "example" / "gremlin_plugin_example.dll").unlink()
    problems = pn.check_folder(built)
    assert any("plugins/example" in p and "dll" in p for p in problems), problems


def test_check_catches_a_plugin_whose_manifest_names_another_id(
    built: pathlib.Path,
) -> None:
    manifest = built / "plugins" / "example" / "plugin.json"
    manifest.write_text(
        json.dumps({"id": "other", "dll": "x.dll", "qml": "ui/Main.qml"})
    )
    assert any("plugin.json id" in p for p in pn.check_folder(built))
