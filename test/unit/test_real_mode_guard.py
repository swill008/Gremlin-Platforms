# -*- coding: utf-8; -*-
# ruff: noqa: E501

# SPDX-License-Identifier: GPL-3.0-only

"""Real ports refuse by default (GUARD-FIX, incident 2026-12-12).

A gremlin_ui test exe started directly (not through `cargo test`) had every
"under test" guard off: in a dependency crate `cfg!(test)` is false, and
`CARGO_MANIFEST_DIR` is set only by cargo. It reached a real elevated
`pnputil /restart-device` (UAC is off on the user's PC, so it ran).

The rule now: `gremlin_core::real_mode` is off until a program's `main`
enables it in normal mode. Every real port asks `real_mode::refused()`. This
scan keeps it that way:

1. no Rust code reads `CARGO_MANIFEST_DIR` at run time except
   `core/src/real_mode.rs` (and its tests);
2. every `cfg!(test)` guard also asks `real_mode::refused()`;
3. only a program's `main.rs` calls `real_mode::enable`;
4. the known real ports still carry their guard.

Pure file reading; no Qt, no cargo."""

from __future__ import annotations

import re
from pathlib import Path

_ROOT = Path(__file__).resolve().parents[2]
_CRATES = _ROOT / "native" / "crates"
_OWNER = _CRATES / "core" / "src" / "real_mode.rs"
_OWNER_TESTS = _CRATES / "core" / "src" / "real_mode" / "tests.rs"

_RUNTIME_MANIFEST = re.compile(r'var(?:_os)?\(\s*"CARGO_MANIFEST_DIR"')
_ENABLE = re.compile(r"real_mode::(?:enable\b|\{[^}]*\benable\b)")

# Each file holding a real port, and how many guards it has at least.
_GUARDED = {
    "helper/src/runner.rs": 1,  # cmd lines (pnputil, shutdown.exe, installers)
    "os_win/src/device_reset.rs": 1,  # elevated cmd.exe "runas" (pnputil)
    "os_win/src/power_requests.rs": 1,  # elevated cmd.exe "runas" (powercfg)
    "os_win/src/screen_saver_win/helper_seams.rs": 1,  # helper "runas"
    "os_win/src/screen_saver_win/raw_listener.rs": 1,  # raw input
    "os_win/src/screen_saver_win/win_api.rs": 2,  # saver, display off
    "os_win/src/launcher.rs": 2,  # CreateProcess, ShellExecuteEx "runas"
    "os_win/src/startup_entry.rs": 1,  # Run key, Windows settings
    "os_win/src/device_watch_win.rs": 2,  # CM_Register_Notification
    "os_win/src/hid_report_scan.rs": 1,  # opens HID devices
    "os_win/src/input_tester_link/real.rs": 1,  # starts the Input Tester
    "os_win/src/sendinput.rs": 1,  # SendInput
    "os_win/src/event_hook.rs": 1,  # keyboard and mouse hooks
    "os_win/src/http.rs": 1,  # network beyond loopback
    "drivers/src/hidhide/win.rs": 1,  # HidHide driver
    "drivers/src/xbox_output.rs": 2,  # ViGEm bus
    "app/src/shell/startup.rs": 1,  # program restart
    "input_tester/src/app.rs": 1,  # starts Gremlin
    # GUARD-QT: the Qt side, driver DLLs, OSC sockets, process control
    "drivers/src/tester_probe.rs": 1,  # the XInput system DLL load
    "drivers/src/dll.rs": 1,  # every driver DLL load (dill, vJoy, ViGEm)
    "os_win/src/instance_win.rs": 2,  # terminate_processes (also taskkill), message_box
    "os_win/src/osc_net.rs": 1,  # OSC listener bound beyond loopback
    "os_win/src/osc_discovery/mdns.rs": 1,  # route probe and name lookup
    "ui/src/live_debug_model.rs": 1,  # clipboard (open a folder went with Log Files…, tour TRACE-UI, 01 S250)
    "ui/src/system_tray.rs": 1,  # the real tray icon (moved from system_tray_python.rs, J3-OWN)
    "input_tester/src/qt_model.rs": 2,  # Input Tester clipboard, open a folder
    "app/src/main_window.rs": 1,  # open a folder in the file manager
    "app/src/log_files_host.rs": 2,  # File Explorer, open a folder (Log Files, 01 S250)
    "app/src/recycle_bin.rs": 1,  # the Recycle Bin: the one owner for Log Files, a plugin's Remove, Delete Old Files (test mode's fake first; 13 S189)
    "ui/src/backends/diagnostics/show_file.rs": 1,  # File Explorer (Save Diagnostics)
    "app/src/hook_host.rs": 1,  # RealHooks::new (HOOK-B)
}


def _rust_files() -> list[Path]:
    return sorted(_CRATES.glob("*/**/*.rs"))


def _rel(path: Path) -> str:
    return path.relative_to(_CRATES).as_posix()


def _is_program_main(path: Path) -> bool:
    parts = path.relative_to(_CRATES).parts
    return len(parts) == 3 and parts[1] == "src" and parts[2] == "main.rs"


def test_no_runtime_cargo_manifest_dir_outside_the_owner() -> None:
    bad = [
        f"{_rel(p)}:{n}"
        for p in _rust_files()
        if p not in (_OWNER, _OWNER_TESTS)
        and p.name != "build.rs"  # a build script: cargo always sets the variable
        for n, line in enumerate(p.read_text(encoding="utf-8").splitlines(), 1)
        if _RUNTIME_MANIFEST.search(line)
    ]
    assert not bad, (
        "A guard reads CARGO_MANIFEST_DIR at run time; a test exe started "
        "directly has none. Ask gremlin_core::real_mode::refused() instead: "
        + ", ".join(bad)
    )


def test_every_cfg_test_guard_also_asks_real_mode() -> None:
    bad = [
        f"{_rel(p)}:{n}"
        for p in _rust_files()
        if p != _OWNER
        for n, line in enumerate(p.read_text(encoding="utf-8").splitlines(), 1)
        if "cfg!(test)" in line
        and "real_mode::refused()" not in line
        and not line.lstrip().startswith("//")
    ]
    assert not bad, (
        "cfg!(test) is false in a dependency crate; a guard must also ask "
        "gremlin_core::real_mode::refused(): " + ", ".join(bad)
    )


def test_only_program_mains_enable_real_mode() -> None:
    bad = [
        f"{_rel(p)}:{n}"
        for p in _rust_files()
        if not _is_program_main(p)
        for n, line in enumerate(p.read_text(encoding="utf-8").splitlines(), 1)
        if _ENABLE.search(line)
    ]
    assert not bad, "real_mode::enable outside a program's main.rs: " + ", ".join(bad)


def test_the_app_main_enables_real_mode_only_outside_test_mode() -> None:
    text = (_CRATES / "app" / "src" / "main.rs").read_text(encoding="utf-8")
    assert re.search(
        r"if !test_mode::requested\(.*?\)\s*\{\s*(?://[^\n]*\s*)*gremlin_core::real_mode::enable\(\);",
        text,
    ), "gremlin_app's main must enable real mode only when test mode is not requested"


def test_the_known_real_ports_keep_their_guard() -> None:
    short = {}
    for rel, least in _GUARDED.items():
        text = (_CRATES / rel).read_text(encoding="utf-8")
        found = text.count("real_mode::refused()") + len(
            re.findall(r"\bunder_test\(\)", text)
        )
        if found < least:
            short[rel] = (found, least)
    assert not short, f"real ports lost their guard (found, wanted): {short}"


def test_real_hooks_are_made_only_by_the_host_and_the_program_install() -> None:
    """HOOK-B: `RealHooks::new` may be named only in hook_host.rs (its owner) and the
    program's install (shell/program.rs); never in a test file."""
    # The owner's own tests name it only to check that it refuses.
    allowed = {
        "app/src/hook_host.rs",
        "app/src/hook_host/tests.rs",
        "app/src/shell/program.rs",
    }
    bad = [
        f"{_rel(p)}:{n}"
        for p in _rust_files()
        if _rel(p) not in allowed
        for n, line in enumerate(p.read_text(encoding="utf-8").splitlines(), 1)
        if re.search(r"\bRealHooks::new\b", line)
    ]
    assert not bad, "RealHooks::new outside the owner and the install: " + ", ".join(bad)
    owner = (_CRATES / "app" / "src" / "hook_host" / "tests.rs").read_text(encoding="utf-8")
    assert "RealHooks::new().is_none()" in owner, "the refusal test is gone"
