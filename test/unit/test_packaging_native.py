# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""The packaging pieces that are text (packaging gap list P2-P4, items 17, 20, 21, 25,
28, 30, 32): the installer's move-aside reads program-files.txt, the workflows run
tools/package_native.py and keep the .pdb files, the exes carry an icon and version
resource and the program is windowed, and the DLL search is restricted first thing in
main. Text checks only; the built folder is checked by test_package_manifest.py."""

from __future__ import annotations

import pathlib
import re

_ROOT = pathlib.Path(__file__).resolve().parents[2]
_NATIVE = _ROOT / "native"


def _read(*parts: str) -> str:
    return _ROOT.joinpath(*parts).read_text(encoding="utf-8")


def _routine(text: str, header: str) -> str:
    body = text[text.index(header) :]
    return body[: body.index("\nend;") + 5]


def test_move_aside_reads_program_files_and_not_the_old_names() -> None:
    iss = _read("installer", "gremlin_platforms.iss")
    assert "_internal" not in iss
    assert "ProgramFilesList = 'program-files.txt'" in iss
    prepare = _routine(iss, "function PrepareToInstall(")
    assert "ReadNames(AppFile(ProgramFilesList))" in prepare
    assert "MoveAside(AsideNames[I])" in prepare
    assert "PutBackAll(AsideNames)" in prepare  # a name stuck in use puts all back
    # names from the list cannot leave the install folder
    add = _routine(iss, "procedure AddName(")
    for bad in ("'..'", "Pos('\\', Name)", "Pos('/', Name)", "Pos(':', Name)"):
        assert bad in add


def test_uninstall_removes_the_old_copies() -> None:
    iss = _read("installer", "gremlin_platforms.iss")
    section = iss[iss.index("[UninstallDelete]") : iss.index("[Code]")]
    assert 'Name: "{app}\\*.old"' in section


def test_installer_script_checks_the_package_manifest() -> None:
    ps1 = _read("installer", "build_installer.ps1")
    assert "required_files.txt" in ps1
    assert "program-files.txt" in ps1
    assert "pyinstaller" not in ps1.lower()


def _job(workflow: str, name: str) -> str:
    text = _read(".github", "workflows", workflow)
    match = re.search(rf"^  {name}:\n(.*?)(?=^  \S+:\n|\Z)", text, re.M | re.S)
    assert match, f"{workflow} has no job {name}"
    return match.group(1)


def test_ci_has_a_package_job_that_keeps_the_pdb_files() -> None:
    job = _job("ci.yml", "package")
    assert "tools/package_native.py" in job
    assert "--pdb-dir" in job and "upload-artifact" in job and "*.pdb" in job
    assert "GREMLIN_PACKAGE_DIR" in job


def test_release_builds_the_rust_program_not_the_pyinstaller_folder() -> None:
    text = _read(".github", "workflows", "release-exe.yml")
    assert "tools/package_native.py" in text
    assert "pyinstaller" not in text.lower()
    assert "build_ui.py" not in text and "poetry" not in text.lower()
    assert "--pdb-dir" in text and "*.pdb" in text


def test_exes_get_icon_version_and_the_windowed_subsystem() -> None:
    for crate in ("app", "ctl", "input_tester", "helper"):
        build = (_NATIVE / "crates" / crate / "build.rs").read_text(encoding="utf-8")
        assert 'include!("../../build_support/resource.rs");' in build, crate
        assert "embed(&ExeResource" in build, crate
    shared = (_NATIVE / "build_support" / "resource.rs").read_text(encoding="utf-8")
    assert "gfx" in shared and "icon.ico" in shared and "version.json" in shared
    assert "/SUBSYSTEM:WINDOWS" in shared
    assert "/ENTRY:mainCRTStartup" in shared
    windowed = {
        crate: 'windowed: std::env::var_os("CARGO_FEATURE_QT").is_some()'
        in (_NATIVE / "crates" / crate / "build.rs").read_text(encoding="utf-8")
        for crate in ("app", "ctl", "input_tester", "helper")
    }
    assert windowed == {
        "app": True,
        "ctl": False,
        "input_tester": True,
        "helper": False,
    }


def test_main_restricts_the_dll_search_before_anything_else() -> None:
    main = _read("native", "crates", "app", "src", "main.rs")
    body = main[main.index("fn main() -> ExitCode {") :]
    first = [
        line.strip()
        for line in body.splitlines()[1:]
        if line.strip() and not line.strip().startswith("//")
    ][0]
    assert (
        first
        == "let _ = gremlin_os_win::dll_search::restrict_to_application_and_system();"
    )
    src = _read("native", "crates", "os_win", "src", "dll_search.rs")
    assert "LOAD_LIBRARY_SEARCH_APPLICATION_DIR" in src
    assert "LOAD_LIBRARY_SEARCH_SYSTEM32" in src
    assert "LOAD_LIBRARY_SEARCH_USER_DIRS" not in src  # PATH must not be searched
