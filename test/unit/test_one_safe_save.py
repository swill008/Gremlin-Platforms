# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""One shared safe save (01 S242, setting 30 a): every program data file
(settings, profiles, module files, History, the Library, the program's plugin
state, recovery copies) is written through core's
`module_file_io::write_bytes` (whole files) or `append_guarded` (History's
append-only files). A direct file write (`fs::write`, `File::create`,
`OpenOptions::new`, `fs::rename`, `fs::copy`) anywhere else in the program's
crates must be on the written allowed list below, with its reason: files that
are not data files (logs, trace files, downloads, markers), the Device Helper
(its own process) and the plugin crates (no link to the program's core).

Pure file reading; no Qt, no cargo."""

from __future__ import annotations

import re
from pathlib import Path

_ROOT = Path(__file__).resolve().parents[2]
_CRATES = _ROOT / "native" / "crates"
_OWNER = "native/crates/core/src/module_file_io.rs"

_WRITE = re.compile(
    r"\b(?:fs::write|File::create|OpenOptions::new|fs::rename|fs::copy)\s*\("
)
# An inline test module: everything after it is test code.
_TEST_MOD = re.compile(
    r"^[ \t]*#\[cfg\(test\)\][ \t]*\r?\n"
    r"[ \t]*(?:pub(?:\([^)]*\))?[ \t]+)?mod[ \t]+\w+[ \t]*\{",
    re.MULTILINE,
)

_LOGS = "a log or trace file the program appends to and turns over, not a data file"
_MOVE = "moves or copies a file that is already there (a rename or a copy), not a save"
_DOWNLOAD = "a download's .part file, renamed when the download is whole"
_OS = "a short-lived work file of a Windows call (a script or a result), not data"
_PROBE = (
    "the doctor's write check (01 S236, S237): one empty probe file made and removed, "
    "writes no data"
)

# Direct writes outside the shared save, each with its reason (setting 30 a).
ALLOWED: dict[str, str] = {
    "native/crates/app/src/log_files_host.rs": (
        "empties qt.log or the Device Helper's log in place "
        "(Log Files window, 01 S250), "
        "logs that are only appended to, not a data file"
    ),
    "native/crates/app/src/logs.rs": _LOGS,
    "native/crates/app/src/shell/qt_log.rs": _LOGS,
    "native/crates/core/src/activity_log.rs": _LOGS,
    "native/crates/core/src/log.rs": _LOGS,
    "native/crates/core/src/log_file.rs": _LOGS,
    "native/crates/core/src/log_file/copies.rs": _LOGS,
    "native/crates/core/src/trace/state.rs": _LOGS,
    "native/crates/core/src/trace/file_io.rs": _LOGS,
    "native/crates/input_tester/src/log.rs": (
        "the Input Tester's own log (its own process)"
    ),
    "native/crates/ui/src/backends/live_log.rs": (
        "the Live log's saved text and its emptied log, not a data file"
    ),
    "native/crates/core/src/config/loading.rs": (
        "keeps a damaged settings file aside as a .bad copy (a rename)"
    ),
    "native/crates/core/src/action_library/store/move_with.rs": _MOVE,
    "native/crates/core/src/library/move_to.rs": _MOVE,
    "native/crates/core/src/module_folders.rs": _MOVE,
    "native/crates/core/src/module_pictures.rs": _MOVE,
    "native/crates/core/src/module_store.rs": (
        "keeps a deleted module file aside as a copy (a rename)"
    ),
    "native/crates/ui/src/device_map/hardware.rs": _MOVE,
    "native/crates/app/src/test_mode/snapshots.rs": (
        "test mode only: a copy of the test home for a snapshot"
    ),
    "native/crates/app/src/test_mode/test_home.rs": (
        "test mode only: the test home's marker file"
    ),
    "native/crates/app/src/test_mode.rs": (
        "test mode only: the fake devices' files in the test home"
    ),
    "native/crates/app/src/test_mode/fake_bin.rs": (
        "test mode only: moves what the program sends to the Recycle Bin into the test "
        "home's own Recycle Bin folder (a rename, 13 S189), and the tests' marker file"
    ),
    "native/crates/app/src/tool_hosts/update_tool.rs": _DOWNLOAD,
    "native/crates/os_win/src/http.rs": _DOWNLOAD,
    "native/crates/os_win/src/voice_downloads.rs": _DOWNLOAD,
    "native/crates/os_win/src/speech/edge.rs": (
        "a spoken text's sound file in the speech cache"
    ),
    "native/crates/ui/src/update.rs": _DOWNLOAD,
    "native/crates/app/src/library_owners/configs.rs": (
        "a picture in the photo cache, made again when missing"
    ),
    "native/crates/app/src/server.rs": (
        "the control API's endpoint file, written private (pipe::write_private_file) "
        "and renamed"
    ),
    "native/crates/app/src/shell/diag_calls/bundle.rs": (
        "the Save Diagnostics zip the person asked for"
    ),
    "native/crates/os_win/src/diagnostics/zip_write.rs": (
        "the Save Diagnostics zip, written as .part and renamed"
    ),
    "native/crates/os_win/src/pipe.rs": (
        "a private file (its access list set) for the control API, renamed"
    ),
    "native/crates/os_win/src/file_identity.rs": (
        "opens a file to ask its identity; writes nothing"
    ),
    "native/crates/os_win/src/instance_win.rs": _OS,
    "native/crates/os_win/src/device_reset.rs": _OS,
    "native/crates/os_win/src/power_requests.rs": _OS,
    "native/crates/os_win/src/input_tester_link.rs": (
        "the Input Tester's hand-over file, read by the tester's own process"
    ),
    "native/crates/input_tester/src/result.rs": (
        "the Input Tester's result file (its own process)"
    ),
    "native/crates/helper/src/drivers.rs": (
        "the Device Helper: its own process, with no link to the program's core "
        "(setting 30 a)"
    ),
    "native/crates/helper/src/runner.rs": (
        "the Device Helper: its own process, with no link to the program's core "
        "(setting 30 a)"
    ),
    "native/crates/plugin_elite/src/dispatch/keybinds.rs": (
        "a plugin crate: no link to the program's core (setting 30 a)"
    ),
    "native/crates/plugin_elite/src/snapshots.rs": (
        "a plugin crate: no link to the program's core (setting 30 a)"
    ),
    "native/crates/plugin_elite/src/store.rs": (
        "a plugin crate: no link to the program's core (setting 30 a)"
    ),
    "native/crates/plugin_elite/src/util.rs": (
        "a plugin crate: no link to the program's core (setting 30 a)"
    ),
    "native/crates/app/src/doctor_checks/access.rs": _PROBE,
    "native/crates/core/src/library_build.rs": (
        "Export to the file the person picked, not a data file: written beside it, "
        "read back and checked before it replaces the old one (D-XI-FIXES 3); and "
        "write_problem's probe, which writes nothing"
    ),
    "native/crates/app/src/previous_run.rs": (
        "the previous-run marker in the logs folder (01 S233), not a data file"
    ),
    "native/crates/app/src/session_record.rs": (
        "a session recording in the diagnostics folder (13 S148), never a data file"
    ),
    "native/crates/os_win/src/crash_dump.rs": (
        "the memory dump program.dump asks for (13 S156), a new file, never a data file"
    ),
    "native/crates/app/src/shell/session_calls.rs": (
        "the expectation file session.replay writes: a new file, never over one that "
        "is already there, not a data file"
    ),
    "native/crates/core/src/plugins/state.rs": (
        "the plugins' in-call, quit and remove markers (15 S7), not data; the state "
        "file goes through the shared save"
    ),
    "native/crates/core/src/screen_saver/device_disable.rs": (
        "keeps a damaged list of disabled devices aside as a .bad copy (a rename); the "
        "list goes through the shared save"
    ),
    "native/crates/core/src/recovery.rs": (
        "the R2 set-aside rename never replaces a file"
    ),
    "native/crates/core/src/profile_model/tests_damaged.rs": (
        "a test's own temp file"
    ),
}


def _is_test_file(path: Path) -> bool:
    parts = path.relative_to(_CRATES).parts
    return (
        path.name in ("tests.rs", "testkit.rs")
        or path.name.endswith("_tests.rs")
        or "tests" in parts[2:-1]
        or "testdata" in parts
    )


def direct_writes(text: str) -> list[int]:
    """The line numbers of direct file writes in `text`, test modules left out."""
    cut = _TEST_MOD.search(text)
    if cut:
        text = text[: cut.start()]
    return [
        n
        for n, line in enumerate(text.splitlines(), 1)
        if _WRITE.search(line) and not line.lstrip().startswith("//")
    ]


def writers() -> dict[str, list[int]]:
    """Every program source file (crate `src`, no tests) with a direct file write."""
    found: dict[str, list[int]] = {}
    for path in sorted(_CRATES.glob("*/src/**/*.rs")):
        if _is_test_file(path):
            continue
        hits = direct_writes(path.read_text(encoding="utf-8", errors="replace"))
        if hits:
            found[path.relative_to(_ROOT).as_posix()] = hits
    return found


def outside(found: dict[str, list[int]]) -> dict[str, list[int]]:
    """The writers that are neither the owner nor on the allowed list."""
    listed = set(ALLOWED) | {_OWNER}
    return {f: lines for f, lines in found.items() if f not in listed}


def test_every_direct_write_is_the_shared_save_or_on_the_list() -> None:
    stray = outside(writers())
    assert not stray, (
        "These files write data files without the shared save "
        "(module_file_io::write_bytes / append_guarded): move them to it, or put "
        f"them on ALLOWED with the reason (01 S242): {stray}"
    )


def test_the_guard_fails_on_a_new_direct_write() -> None:
    text = 'fn save(p: &Path) {\n    std::fs::write(p, b"x").unwrap();\n}\n'
    assert direct_writes(text) == [2]
    found = {"native/crates/core/src/new_writer.rs": [2]}
    assert outside(found) == found
    # A write in a test module is not the program's.
    tested = (
        "fn a() {}\n#[cfg(test)]\nmod tests {\n"
        "    fn b() { std::fs::write(p, x); }\n}\n"
    )
    assert direct_writes(tested) == []


def test_settings_and_history_write_through_the_shared_save() -> None:
    """Fails on the old code: config/writing.rs had its own write_atomic and
    history/files.rs its own swap and append."""
    found = writers()
    for moved in (
        "native/crates/core/src/config/writing.rs",
        "native/crates/core/src/history/files.rs",
    ):
        assert moved not in found, (moved, found.get(moved))
        assert moved not in ALLOWED
    history = (_ROOT / "native/crates/core/src/history/files.rs").read_text(
        encoding="utf-8"
    )
    assert "append_guarded(" in history
    owner = (_ROOT / _OWNER).read_text(encoding="utf-8")
    assert "pub fn append_guarded(" in owner
    assert re.search(r"#\[track_caller\]\s*pub fn write_bytes\(", owner)


# The saves that wrote by themselves until TMP-1242 (FT-FILES-TOMOVE) and now go through
# the shared save; the two with markers or a .bad rename left are on ALLOWED for those.
MOVED = (
    "native/crates/core/src/library/disk.rs",
    "native/crates/core/src/library_copy/disk.rs",
    "native/crates/core/src/library_copy/helpers.rs",
    "native/crates/core/src/library_profiles.rs",
    "native/crates/app/src/library_owners.rs",
    "native/crates/app/src/library_store/pack.rs",
)
KEEP_MARKERS = (
    "native/crates/core/src/plugins/state.rs",
    "native/crates/core/src/screen_saver/device_disable.rs",
    "native/crates/core/src/recovery.rs",
)


def test_the_moved_saves_go_through_the_shared_save() -> None:
    """Fails on the old code: each of these wrote its own temporary file and rename (or
    wrote in place) and was on the TO_MOVE list (TMP-1242)."""
    found = writers()
    for moved in MOVED:
        assert moved not in found, (moved, found.get(moved))
        assert moved not in ALLOWED, moved
    for path in MOVED + KEEP_MARKERS:
        text = (_ROOT / path).read_text(encoding="utf-8")
        cut = _TEST_MOD.search(text)
        program = text[: cut.start()] if cut else text
        assert "module_file_io::write_bytes(" in program, path


# The converter (16 S277-S306, OT-8): its file port and the core module that flushed by itself.
_CONVERTER = (
    "native/crates/app/src/converter_host.rs",
    "native/crates/core/src/converter/plan.rs",
)


def test_the_converter_writes_through_the_shared_save() -> None:
    """01 S242, 16 S291: the converter's files (profiles, Library configurations,
    recovery copies, OSC's module file, the zip) are written through the shared owner:
    each part file by `module_file_io::write_part`, flushed by `flush_to_disk` and renamed
    by `rename_guarded`. Fails on the old code: converter_host.rs's RealFs wrote and
    renamed with std::fs, and converter/plan.rs opened files itself to flush them."""
    found = writers()
    for path in _CONVERTER:
        assert path not in found, (path, found.get(path))
        assert path not in ALLOWED, path
    host = (_ROOT / _CONVERTER[0]).read_text(encoding="utf-8")
    real_fs = re.search(r"impl ConvertFs for RealFs \{(.*?)\n\}", host, re.S)
    assert real_fs, "RealFs's ConvertFs impl is gone"
    for call in ("write_part(", "flush_to_disk(", "rename_guarded("):
        assert f"module_file_io::{call}" in real_fs.group(1), call
    owner = (_ROOT / _OWNER).read_text(encoding="utf-8")
    assert re.search(r"#\[track_caller\]\s*pub fn write_part\(", owner)
    assert "pub fn rename_guarded(" in owner
    assert "pub fn flush_to_disk(" in owner


def test_every_listed_file_still_writes_and_has_a_reason() -> None:
    found = writers()
    for path, reason in ALLOWED.items():
        assert path in found, f"{path} no longer writes directly: unlist it"
        assert reason.strip(), path
