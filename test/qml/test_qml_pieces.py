# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""Runs the stand-alone QML piece tests (test/qml/*/tst_*.qml) with Qt Quick Test.

The pieces (ConfirmDialog, RenameField, SearchBox, MessageLine, FloatSpinBox,
tooltips, the leave-text filter, the shared pieces) are tested as QML, with
Qt's own test framework, no Python (D-RUST-J-WINDOW-TOOLS item 2, 2026-12-12).
The runner is test/qml/runner (QUICK_TEST_MAIN_WITH_SETUP): the platform is
"offscreen" (set before Qt starts, and the runner refuses to run on another
one), Gremlin.Style is the real qml/Style.qml, `backend.uiScale` is a stand-in
of 100 and the leave-text filter is the program's own C++ file
(native/crates/ui/src/leave_text.cpp). This file builds the runner with CMake
and MSVC against the Qt the program is built against, then runs each tst_*.qml
file in its own process and fails on any failed case, any Qt warning, or the
log line "Overwriting binding".

Folders: gremlin_style/ runs in the program's control style (GremlinStyle),
basic_style/ in Qt's Basic style, as the PySide6 tests they replace did.
stand_ins/ holds QML stand-ins for modules the program registers from Rust.

Spec: none (test-only).
"""

from __future__ import annotations

import os
import pathlib
import re
import sys
import time

import proc_tree  # pyright: ignore[reportMissingImports]  (test/)
import pytest

_ROOT = pathlib.Path(__file__).resolve().parents[2]
_HERE = pathlib.Path(__file__).resolve().parent
_BUILD = _ROOT / "build" / "qml_runner"
_EXE = _BUILD / "gremlin_qml_tests.exe"

# The cases each file holds (instance rows of data tests count one each;
# initTestCase and cleanupTestCase don't): its real count, so a case that goes
# missing fails here. More is fine; raise the floor when a file gains cases.
_AT_LEAST = {
    "gremlin_style/tst_action_library_window.qml": 15,
    "gremlin_style/tst_ask_discard_label.qml": 3,
    "gremlin_style/tst_action_arg_types.qml": 2,
    "gremlin_style/tst_action_kinds_windows.qml": 4,
    "gremlin_style/tst_binding_hover_picture.qml": 4,
    "gremlin_style/tst_binding_path_line.qml": 7,
    "gremlin_style/tst_confirm_dialog.qml": 2,
    "gremlin_style/tst_confirm_then.qml": 2,
    "gremlin_style/tst_control_layout_gate.qml": 7,
    "gremlin_style/tst_convert_files_window.qml": 8,
    "gremlin_style/tst_float_spin_box_format.qml": 4,
    "gremlin_style/tst_flow_box_text.qml": 3,
    "gremlin_style/tst_flow_canvas.qml": 67,
    "gremlin_style/tst_flow_canvas_menu.qml": 2,
    "gremlin_style/tst_flow_central_gates.qml": 14,
    "gremlin_style/tst_flow_central_optin.qml": 8,
    "gremlin_style/tst_flow_connection_value.qml": 3,
    "gremlin_style/tst_flow_library_panel.qml": 21,
    "gremlin_style/tst_flow_save_as_flow.qml": 5,
    "gremlin_style/tst_flow_canvas_view.qml": 22,
    "gremlin_style/tst_flow_canvas_zoom.qml": 2,
    "gremlin_style/tst_flow_grid.qml": 16,
    "gremlin_style/tst_flow_snap.qml": 8,
    "gremlin_style/tst_flow_chart_marks.qml": 4,
    "gremlin_style/tst_flow_drop_message.qml": 6,
    "gremlin_style/tst_flow_frames.qml": 12,
    "gremlin_style/tst_flow_live.qml": 9,
    "gremlin_style/tst_flow_text_sizes.qml": 4,
    "gremlin_style/tst_flow_wrap.qml": 5,
    "gremlin_style/tst_flow_value_drag.qml": 4,
    "gremlin_style/tst_flow_value_editor.qml": 31,
    "gremlin_style/tst_flow_lane_words.qml": 14,
    "gremlin_style/tst_flow_layout_menu.qml": 5,
    "gremlin_style/tst_flow_leaders.qml": 15,
    "gremlin_style/tst_flow_gate_leaders.qml": 9,
    "gremlin_style/tst_flow_resize.qml": 9,
    "gremlin_style/tst_flow_chip_hits.qml": 9,
    "gremlin_style/tst_flow_chips.qml": 3,
    "gremlin_style/tst_flow_mode_dim.qml": 9,
    "gremlin_style/tst_flow_mode_menu.qml": 12,
    "gremlin_style/tst_flow_setup_panel.qml": 3,
    "gremlin_style/tst_flow_setup_unbound.qml": 10,
    "gremlin_style/tst_flow_view_picker.qml": 10,
    "gremlin_style/tst_library_details.qml": 21,
    "gremlin_style/tst_library_flow_chart.qml": 7,
    "gremlin_style/tst_library_mine_drop.qml": 5,
    "gremlin_style/tst_long_name_cut.qml": 8,
    "gremlin_style/tst_message_line.qml": 1,
    "gremlin_style/tst_module_setup_owner.qml": 2,
    "gremlin_style/tst_one_tooltip.qml": 1,
    "gremlin_style/tst_osc_feedback_copies.qml": 3,
    "gremlin_style/tst_rig_delete_spine.qml": 3,
    "gremlin_style/tst_row_clicks.qml": 3,
    "gremlin_style/tst_row_insert_item.qml": 5,
    "gremlin_style/tst_row_library_drop.qml": 7,
    "gremlin_style/tst_scroll_bar.qml": 5,
    "gremlin_style/tst_scroll_room.qml": 10,
    "gremlin_style/tst_search_box.qml": 10,
    "gremlin_style/tst_search_result_row.qml": 3,
    "gremlin_style/tst_shared_pieces.qml": 2,
    "gremlin_style/tst_shortcut_list_bar.qml": 3,
    "gremlin_style/tst_themed_menu_before_show.qml": 1,
    "gremlin_style/tst_treat_as_question.qml": 6,
    "gremlin_style/tst_whats_new_banner.qml": 2,
    "basic_style/tst_leave_text.qml": 14,
    "basic_style/tst_rename_field.qml": 12,
    "basic_style/tst_tool_window_owner.qml": 1,
}

_STYLE_ENV = {
    "gremlin_style": {
        "QT_QUICK_CONTROLS_STYLE": "GremlinStyle",
        "QT_FILE_SELECTORS": "Universal",
    },
    "basic_style": {"QT_QUICK_CONTROLS_STYLE": "Basic"},
}


def _qt_dir() -> pathlib.Path:
    """The Qt the program is built against (tools/qt_fetch.py's default
    version, C:\\Qt\\<version>\\msvc2022_64), or GREMLIN_QT_DIR."""
    named = os.environ.get("GREMLIN_QT_DIR")
    if named:
        return pathlib.Path(named)
    fetch = (_ROOT / "tools" / "qt_fetch.py").read_text(encoding="utf-8")
    found = re.search(r'"--version",\s*default="([\d.]+)"', fetch)
    assert found, "tools/qt_fetch.py no longer names its default Qt version"
    return pathlib.Path(rf"C:\Qt\{found.group(1)}\msvc2022_64")


def _vcvars() -> pathlib.Path:
    vswhere = (
        pathlib.Path(os.environ.get("ProgramFiles(x86)", r"C:\Program Files (x86)"))
        / "Microsoft Visual Studio"
        / "Installer"
        / "vswhere.exe"
    )
    result = proc_tree.run(
        [str(vswhere), "-latest", "-products", "*", "-property", "installationPath"],
        text=True,
        timeout=60,
    )
    root = result.stdout.strip()
    assert root, "Visual Studio (Build Tools) with the C++ tools was not found"
    return pathlib.Path(root) / "VC" / "Auxiliary" / "Build" / "vcvars64.bat"


def _build(qt: pathlib.Path) -> None:
    """CMake configure (once) and build (incremental) the runner, one process
    at a time (a lock file: parts of a run may start together)."""
    _BUILD.parent.mkdir(parents=True, exist_ok=True)
    lock = _BUILD.parent / "qml_runner.lock"
    deadline = time.monotonic() + 600
    while True:
        try:
            fd = os.open(lock, os.O_CREAT | os.O_EXCL | os.O_WRONLY)
            break
        except FileExistsError:
            # A lock older than 15 min is left over from a crashed run.
            if time.time() - lock.stat().st_mtime > 900:
                lock.unlink(missing_ok=True)
                continue
            assert time.monotonic() < deadline, "waited 10 min for the runner build"
            time.sleep(1)
    try:
        script = _BUILD.parent / "qml_runner_build.bat"
        script.write_text(
            "@echo off\r\n"
            f'call "{_vcvars()}" >nul || exit /b 1\r\n'
            f'cmake -S "{_HERE / "runner"}" -B "{_BUILD}" -G Ninja '
            f'-DCMAKE_BUILD_TYPE=Release -DCMAKE_PREFIX_PATH="{qt.as_posix()}" '
            "|| exit /b 1\r\n"
            f'cmake --build "{_BUILD}" || exit /b 1\r\n',
            encoding="ascii",
        )
        result = proc_tree.run(
            ["cmd", "/c", str(script)], text=True, timeout=600, cwd=str(_ROOT)
        )
        assert result.returncode == 0, (
            "building the Qt Quick Test runner failed:\n"
            + result.stdout[-3000:]
            + result.stderr[-3000:]
        )
    finally:
        os.close(fd)
        lock.unlink(missing_ok=True)


@pytest.fixture(scope="module")
def runner() -> pathlib.Path:
    if sys.platform != "win32":
        pytest.skip("the QML piece tests run on Windows (MSVC, Qt msvc2022_64)")
    qt = _qt_dir()
    assert (qt / "bin" / "qmake.exe").is_file(), (
        f"Qt not found at {qt}: python tools/qt_fetch.py installs it"
    )
    _build(qt)
    assert _EXE.is_file()
    return _EXE


_FILES = sorted(p.relative_to(_HERE).as_posix() for p in _HERE.glob("*/tst_*.qml"))

_OFFSCREEN_LIMIT = re.compile(
    r"This plugin does not support (propagateSizeHints|raise)\(\)"
)

# One passed case: "PASS   : qmltestrunner::tst_x::test_y()" or "...::test_y(row)". The case
# name is the part after the last "::" (a plain \S+:: would stop at the first "::" and count
# initTestCase and cleanupTestCase as cases).
_CASE = re.compile(
    r"^PASS\s*: (?:[^:\s]+::)+(?!(?:initTestCase|cleanupTestCase)\()[^:\s(]+\(", re.MULTILINE
)

_TOTALS = re.compile(
    r"^Totals: (\d+) passed, (\d+) failed, (\d+) skipped", re.MULTILINE
)


def test_every_qml_file_has_a_minimum() -> None:
    """A new tst_*.qml file names how many cases it must hold."""
    assert _FILES, "no tst_*.qml files found"
    assert sorted(_AT_LEAST) == _FILES


@pytest.mark.parametrize("name", _FILES)
def test_qml_piece(name: str, runner: pathlib.Path, tmp_path: pathlib.Path) -> None:
    style = name.split("/")[0]
    qt = _qt_dir()
    log = tmp_path / "result.txt"
    env = {
        **os.environ,
        "PATH": str(qt / "bin") + os.pathsep + os.environ.get("PATH", ""),
        # Never on screen, never the real clipboard or input: offscreen, set
        # here and set and asserted again inside the runner.
        "QT_QPA_PLATFORM": "offscreen",
        "GREMLIN_ROOT": str(_ROOT),
        "USERPROFILE": str(tmp_path),
        # Prints "Overwriting binding" (a piece setting its own delay over a
        # binding), which the tooltip test used to look for in the log.
        "QT_LOGGING_RULES": "qt.qml.binding.removal.info=true",
        **_STYLE_ENV[style],
    }
    result = proc_tree.run(
        [
            str(runner),
            "-input",
            str(_HERE / name),
            "-import",
            str(_ROOT / "theme"),
            "-import",
            str(_HERE / "stand_ins"),
            "-o",
            f"{log},txt",
        ],
        text=True,
        timeout=240,
        cwd=str(tmp_path),
        env=env,
    )
    text = log.read_text(encoding="utf-8", errors="replace") if log.is_file() else ""
    shown = f"{text}\n--- stderr ---\n{result.stderr}\n--- stdout ---\n{result.stdout}"
    totals = _TOTALS.search(text)
    assert totals, (
        f"{name}: the runner gave no result (exit {result.returncode})\n{shown}"
    )
    passed, failed = int(totals.group(1)), int(totals.group(2))
    assert failed == 0 and result.returncode == 0, f"{name}: {shown}"
    # A Qt warning (a QML file that did not load, a binding error) fails.
    # The offscreen platform plugin can't raise a window or pass its size hints on; it says so
    # once for each window call a case makes (how many depends on the case), which is a limit of
    # the test platform, not a fault of the piece.
    warnings = [
        ln
        for ln in text.splitlines()
        if ln.startswith(("QWARN", "QSYSTEM")) and not _OFFSCREEN_LIMIT.search(ln)
    ]
    assert warnings == [], f"{name}: {warnings}\n{shown}"
    assert "Overwriting binding" not in shown, shown
    # initTestCase and cleanupTestCase are not cases.
    cases = len(_CASE.findall(text))
    assert cases >= _AT_LEAST[name], f"{name}: {cases} cases, needs {_AT_LEAST[name]}"
    assert passed >= cases
