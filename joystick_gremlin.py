# -*- coding: utf-8; -*-
# SPDX-License-Identifier: GPL-3.0-only

from __future__ import annotations

import argparse
import ctypes
import gc
import json
import logging
import logging.handlers
import os
import subprocess
import sys
import time
import traceback
import types
from pathlib import Path
from typing import Any


def _windows_scaling_disabled() -> bool:
    """Read the User Interface option before Qt loads. Default is Windows scaling on."""
    root = os.environ.get("USERPROFILE") or os.environ.get("userprofile")
    if not root:
        return False
    # Same folder as gremlin.util.USER_DATA_FOLDER, which cannot be imported
    # before Qt loads.
    path = os.path.join(root, "Gremlin Platforms", "configuration.json")
    try:
        with open(path, encoding="utf-8") as handle:
            data = json.load(handle)
        raw = data["ui"]["general"]["disable-windows-scaling"]["value"]
    except (OSError, ValueError, RecursionError, KeyError, TypeError):
        # A damaged file: config.load moves it aside a moment later.
        return False
    return str(raw).strip().lower() in ("1", "true", "yes")


# Value at launch, put back before a restart so the new process reads the
# setting afresh.
_LAUNCH_HIGHDPI_SCALING = os.environ.get("QT_ENABLE_HIGHDPI_SCALING")
if _windows_scaling_disabled():
    os.environ["QT_ENABLE_HIGHDPI_SCALING"] = "0"

from PySide6 import (
    QtCore,
    QtGui,
    QtQml,
    QtQuick,
    QtWidgets,
)

# A failure while the modules load or the user folder is made (before
# main() runs) is kept here and shown by main() like any other start-up
# failure (01 S16, Q8). Imported by a test, the error is raised as usual.
_startup_failure: tuple[str, str] | None = None


# The settings core imports no UI or module code (01 section 7); it is handed
# these as soon as it loads, before the first setting is read. Each loads its
# module when first called.
def _settings_trace(
    action: str, window: str, function: str, path: object, result: str
) -> None:
    from gremlin import activity_log

    activity_log.trace(action, window, function, path, result)


def _settings_title(name: str, key: str) -> str:
    from gremlin import settings_layout

    return settings_layout.entry_title(name, key)


def _settings_write(path: Path, text: str) -> None:
    from gremlin.modules import module_file

    module_file.write_text(path, text)


try:
    import dill
    import resources  # noqa: F401
    from gremlin import clock
    from gremlin.config import Configuration
    from gremlin.config import use as _use_settings_helpers
    from gremlin.types import PropertyType

    _use_settings_helpers(
        trace=_settings_trace, title=_settings_title, write_text=_settings_write
    )
except Exception as _e:
    if __name__ != "__main__":
        raise
    _startup_failure = (f"{type(_e).__name__}: {_e}", traceback.format_exc())

# Test mode (--test-api or GREMLIN_TEST_API=1): fake drivers and clock go in
# before any driver loads (gremlin/test_api.py).
if _startup_failure is None:
    from gremlin import test_api as _test_api

    if _test_api.requested():
        _test_api.enable()

install_path =os.path.normcase(os.path.dirname(os.path.abspath(sys.argv[0])))
# The folder the program was started from: a relative --profile path is read
# from there, not from the install folder.
launch_dir = os.getcwd()
os.chdir(install_path)

# Universal with scaled sizes, from theme/GremlinStyle.
os.environ["QT_QUICK_CONTROLS_STYLE"] = "GremlinStyle"
# Qt's own message and color dialogs pick their look by style name, so point
# them at the Universal versions GremlinStyle is built from.
os.environ["QT_FILE_SELECTORS"] = ",".join(
    filter(None, [os.environ.get("QT_FILE_SELECTORS", ""), "Universal"])
)

if _startup_failure is None:
    try:
        import gremlin.util

        sys.path.insert(0, gremlin.util.data_folder())
        gremlin.util.setup_userprofile()

        # Several of these modules set things up when they load (settings, QML
        # types), in this order; it has not been checked that any other order gives
        # the same result, so keep it. (Circular imports are a separate matter:
        # test_modules_import_alone loads every module on its own.)
        # isort: off
        import gremlin.audio_player
        import gremlin.config
        import gremlin.device_initialization
        import gremlin.error
        import gremlin.error_report
        import gremlin.event_handler
        import gremlin.gc_guard
        import gremlin.mode_manager
        import gremlin.modules.store
        import gremlin.plugin_manager
        import gremlin.profile_switch
        import gremlin.run_scope
        import gremlin.signal
        import gremlin.tts
        import gremlin.types
        import gremlin.ui.action_models
        import gremlin.ui.backend
        import gremlin.ui.device_map_options
        import gremlin.ui.hardware_profile
        import gremlin.ui.system_tray
        import gremlin.ui.option
        import gremlin.ui.osc_option  # noqa: F401
        import gremlin.ui.log_option  # noqa: F401
        import gremlin.ui.tools
        import gremlin.ui.ui_scale_option
        import gremlin.ui.windows_scale_option
        import gremlin.ui.update_model  # noqa: E402
        import gremlin.ui.util
        import gremlin.osc
        import gremlin.ui.osc_device_model  # noqa: F401
        import gremlin.ui.device_names  # noqa: F401
        import gremlin.ui.highlight_option  # loaded by device_names
        import gremlin.ui.screen_saver_mode_model  # Screen Saver Mode (12)
        import gremlin.ui.live_debug  # noqa: F401
        import gremlin.ui.window_placement
        import gremlin.ui.module_model  # noqa: F401
        import gremlin.activity_log
        import gremlin.log_level
        import gremlin.deferred_write
        import gremlin.threads
        import gremlin.history
        import gremlin.watchdog
        import gremlin.qt_log
        import gremlin.ui.debug_mode
        import gremlin.ui.live_debug  # noqa: F401
        import gremlin.ui.trace_model  # noqa: F401
        import gremlin.ui.input_tester_model  # noqa: F401  # Tools › Input Tester…
        import gremlin.ui.sensitivity_window  # noqa: F401
        import gremlin.ui.search_model  # noqa: F401  # Search (D-01-SEARCH-INDEX)
        import gremlin.ui.osc_layout  # noqa: F401
        import gremlin.ui.module_pairing  # noqa: F401
        import gremlin.ui.shell_option  # noqa: F401
        import gremlin.ui.folder_memory  # noqa: F401
        import gremlin.ui.model_factory  # noqa: F401  # QML objects freed with their page
        import gremlin.osc_persist  # noqa: F401
        import gremlin.windows_event_hook
        # isort: on
    except Exception as _e:
        if __name__ != "__main__":
            raise
        _startup_failure = (f"{type(_e).__name__}: {_e}", traceback.format_exc())


def configure_logger(config: dict[str, Any]) -> None:
    logger = logging.getLogger(config["name"])
    logger.setLevel(config["level"])
    if config["mode"] == "rotate":
        handler = logging.handlers.RotatingFileHandler(
            config["logfile"], maxBytes=1 * 1024 * 1024, backupCount=1,
            encoding="utf-8",
        )
    elif config["mode"] == "session":
        handler = logging.FileHandler(config["logfile"], mode="w", encoding="utf-8")
    else:
        raise gremlin.error.GremlinError(f"Invalid logging mode: {config['mode']}")
    handler.setLevel(config["level"])
    formatter = logging.Formatter(config["format"], "%Y-%m-%d %H:%M:%S")
    handler.setFormatter(formatter)
    logger.addHandler(handler)
    if config["mode"] != "session":
        logger.debug("-" * 80)
        logger.debug(time.strftime("%Y-%m-%d %H:%M"))
        logger.debug("Starting Gremlin-Platforms R2")
        logger.debug("-" * 80)


def exception_hook(
    exception_type: type[BaseException],
    value: BaseException,
    trace: types.TracebackType | None,
) -> None:
    msg = " ".join(traceback.format_exception(exception_type, value, trace))
    logging.getLogger("system").error(f"Unhandled exception: {msg}")
    try:
        gremlin.signal.display_error("An unhandled exception occurred.", msg)
    except RuntimeError:
        pass
    gremlin.error_report.pass_on(exception_type, value, trace)


def _platform_argument(argv: list[str]) -> str | None:
    """The value of a -platform (or --platform) argument, if there is one."""
    for i, arg in enumerate(argv[:-1]):
        if arg in ("-platform", "--platform"):
            return argv[i + 1]
    return None


def running_offscreen() -> bool:
    """True when the program runs off-screen (tests, screenshot checks).

    The one check for everything that reaches outside the program's own
    windows: keyboard and mouse hooks, Windows message boxes, closing
    another copy, HidHide, the tray icon. Once Qt has started, the platform
    it started on decides; before that, the -platform argument or
    QT_QPA_PLATFORM. Either can be a fallback list ("offscreen;minimal"),
    where Qt starts on the first entry, and options after ':'
    ("offscreen:configfile=...") don't count.
    """
    app = QtCore.QCoreApplication.instance()
    if isinstance(app, QtGui.QGuiApplication):
        return app.platformName() == "offscreen"
    platform = _platform_argument(sys.argv)
    if platform is None:
        platform = os.environ.get("QT_QPA_PLATFORM", "")
    first = platform.split(";", 1)[0]
    return first.split(":", 1)[0].strip().lower() == "offscreen"


def _no_hooks_offscreen() -> None:
    """Off-screen, no keyboard or mouse hook is installed on the PC."""
    if running_offscreen():
        gremlin.windows_event_hook.enabled = False


def _message_box(text: str, title: str, flags: int) -> int:
    """A Windows message box. Off-screen nothing is shown: the text is
    logged and the answer is Cancel (2)."""
    if running_offscreen():
        logging.getLogger("system").warning(
            f"Message box not shown (off-screen): {title}: {text}"
        )
        return 2
    return ctypes.windll.user32.MessageBoxW(None, text, title, flags)


class StartupError(Exception):
    """The program could not start; details says why (shown to the user)."""

    def __init__(self, summary: str, details: str = "") -> None:
        super().__init__(summary)
        self.details = details


def _default_logs_folder() -> str:
    """The default logs folder, found without gremlin.util (same folder as
    util.USER_DATA_FOLDER)."""
    root = os.environ.get("USERPROFILE") or os.environ.get("userprofile") or ""
    return os.path.join(root, "Gremlin Platforms", "logs")


def _log_startup_failure(summary: str, details: str) -> None:
    """Writes a start-up failure to system.log, also when it came before the
    loggers were set up (the modules didn't load)."""
    log = logging.getLogger("system")
    # No handler anywhere yet (a test's capture handler counts as one).
    if not log.handlers and not logging.getLogger().handlers:
        try:
            folder = _default_logs_folder()
            os.makedirs(folder, exist_ok=True)
            handler = logging.FileHandler(
                os.path.join(folder, "system.log"), encoding="utf-8"
            )
            handler.setFormatter(
                logging.Formatter(
                    "%(asctime)s %(levelname)10s %(message)s", "%Y-%m-%d %H:%M:%S"
                )
            )
            log.addHandler(handler)
            log.setLevel(logging.WARNING)
        except OSError:
            pass
    log.error(f"Could not start: {summary}\n{details}")


def tell_could_not_start(summary: str, details: str) -> None:
    """Shows why the program could not start, in a Windows message box: the
    program's own windows may not exist yet. The text can be copied with
    Ctrl+C for a bug report."""
    lines = [line for line in details.strip().splitlines() if line.strip()]
    shown = "\n".join(lines[-12:])
    try:
        logs = str(gremlin.util.logs_dir())
    except Exception:
        # The modules may not have loaded (01 S16): the default folder.
        logs = _default_logs_folder()
    text = (
        "Gremlin-Platforms could not start.\n\n"
        f"{summary}\n\n{shown}\n\n"
        f"The log files are in:\n{logs}\n\n"
        "Press Ctrl+C to copy this message."
    )
    # MB_OK | MB_ICONERROR
    _message_box(text, "Gremlin-Platforms R2", 0x10)


# Set once shutdown_cleanup ran: the call after the event loop ends skips it
# when aboutToQuit already did it (it ran twice, 01 Q11).
_shutdown_done = False


def shutdown_cleanup() -> None:
    """Stop the Run and what runs outside one, so File/Exit does not leave a
    process. Runs once; stops only what exists (nothing is made just to be
    stopped). The Run's own Stop (run_scope) ends sound, speech, OSC, keys
    and timers, so they aren't stopped a second time here."""
    global _shutdown_done
    if _shutdown_done:
        return
    _shutdown_done = True
    log = logging.getLogger("system")
    try:
        listener = gremlin.event_handler.EventListener.instance
        if listener is not None:
            # terminate() cancels the hot-plug timer and stops the hooks.
            listener.terminate()
    except Exception:
        log.exception("Shutdown: event listener")
    try:
        _stop_run_for_quit()
    except Exception:
        log.exception("Shutdown: Stop")
    try:
        backend = gremlin.ui.backend.Backend.instance
        if backend is not None:
            backend.process_monitor.stop()
    except Exception:
        log.exception("Shutdown: backend")
    try:
        # OSC's port (always listening, D-09-OSC-ALWAYS-LISTEN): closed at
        # quit; only a runtime that was made.
        osc = sys.modules.get("gremlin.osc")
        runtime = osc.OscRuntime.instance if osc is not None else None
        if runtime is not None:
            runtime.close_always()
    except Exception:
        log.exception("Shutdown: OSC")
    try:
        # OSC discovery: goodbye on the network, zeroconf closed (only when
        # it was loaded; it never runs with both switches off).
        discovery = sys.modules.get("gremlin.osc_discovery")
        if discovery is not None:
            discovery.shutdown()
    except Exception:
        log.exception("Shutdown: OSC discovery")
    try:
        # Windows speech: an engine left alive keeps the process for ~5 s
        # after it ends (to-do 81). Only one that was made.
        tts = sys.modules.get("gremlin.tts")
        if tts is not None:
            from gremlin.common import SingletonMetaclass

            manager = SingletonMetaclass._instances.get(tts.TTSManager)
            if manager is not None:
                manager.close()
    except Exception:
        log.exception("Shutdown: text to speech")
    try:
        # Screen Saver Mode (12 S2): its input listener and timer end; only
        # one that was loaded.
        ssm = sys.modules.get("gremlin.ui.screen_saver_mode_model")
        if ssm is not None:
            ssm.shutdown()
    except Exception:
        log.exception("Shutdown: Screen Saver Mode")
    try:
        # The control API's pipe closes and its endpoint file goes; only
        # one that was loaded.
        api = sys.modules.get("gremlin.control_api")
        if api is not None:
            api.stop()
    except Exception:
        log.exception("Shutdown: control API")
    try:
        # The device helper ends with the program (12 S25); only one that
        # was loaded.
        disable = sys.modules.get("gremlin.device_disable")
        if disable is not None:
            disable.manager().stop_helper()
    except Exception:
        log.exception("Shutdown: device helper")
    try:
        from gremlin.modules import output

        # The last word: no vJoy device held, no Xbox pad plugged in (S17).
        output.reset_drivers()
    except Exception:
        log.exception("Shutdown: vJoy / Xbox")


# Longest quitting waits for the Run's Stop on the input thread (01 S95).
_QUIT_STOP_LIMIT_S = 5.0


SWITCH_INTERVAL_S = 0.0005


def _start_input_thread() -> None:
    """Starts the input thread. If it can't start, the input path runs on
    the main thread as before (inline) and that is logged."""
    # Loaded here, not with the modules above (their order is kept).
    from gremlin import input_thread

    # Python lets one thread run at a time; hand over every 0.5 ms (default
    # 5 ms) so the input thread isn't kept waiting while the window is busy
    # in Python (01 S182; claude/plans/fix-plans/switch-interval.md).
    sys.setswitchinterval(SWITCH_INTERVAL_S)
    try:
        input_thread.start()
    except Exception:
        logging.getLogger("system").exception(
            "The input thread could not start; input runs on the main thread"
        )
        input_thread.set_inline(True)


def _adopt_runtime_objects() -> None:
    from gremlin import code_runner, input_thread

    try:
        code_runner.adopt_runtime_objects()
    except Exception:
        logging.getLogger("system").exception(
            "Could not move the runtime to the input thread; it runs on the "
            "main thread"
        )
        input_thread.set_inline(True)


def _stop_run_for_quit() -> None:
    """Quit: the Run stops on the input thread, waited for at most
    _QUIT_STOP_LIMIT_S; a stuck Stop is logged and quitting goes on
    (threads.shutdown then stops the thread). Only a RunControl that was
    made; without one, run_scope's Stop (a Run with no window)."""
    code_runner = sys.modules.get("gremlin.code_runner")
    control = code_runner.existing_run_control() if code_runner else None
    if control is None:
        gremlin.run_scope.stop()
        return
    from gremlin import input_thread

    try:
        input_thread.call_wait(control.stop, timeout=_QUIT_STOP_LIMIT_S)
    except TimeoutError:
        logging.getLogger("system").warning(
            f"Quit: Stop on the {input_thread.NAME} took over "
            f"{_QUIT_STOP_LIMIT_S:.0f} s; quitting anyway"
        )
    except RuntimeError:
        # The input thread is gone: Stop runs here.
        control.runner.stop()


def _recover_devices() -> None:
    """12 S24: the journal's devices not yet enabled are enabled again
    (the helper starts for it; the work runs on a program thread)."""
    try:
        from gremlin import device_disable

        device_disable.manager().recover_at_start()
    except Exception:
        logging.getLogger("system").exception(
            "Screen Saver Mode: device recovery at start"
        )


def _this_process_tree() -> set[int]:
    tree = {os.getpid()}
    try:
        tree.add(os.getppid())
    except Exception:
        pass
    try:
        class PROCESSENTRY32(ctypes.Structure):
            _fields_ = [
                ("dwSize", ctypes.c_ulong),
                ("cntUsage", ctypes.c_ulong),
                ("th32ProcessID", ctypes.c_ulong),
                ("th32DefaultHeapID", ctypes.c_void_p),
                ("th32ModuleID", ctypes.c_ulong),
                ("cntThreads", ctypes.c_ulong),
                ("th32ParentProcessID", ctypes.c_ulong),
                ("pcPriClassBase", ctypes.c_long),
                ("dwFlags", ctypes.c_ulong),
                ("szExeFile", ctypes.c_wchar * 260),
            ]

        kernel32 = ctypes.windll.kernel32
        snapshot = kernel32.CreateToolhelp32Snapshot(2, 0)
        if snapshot in (0, -1, 0xFFFFFFFF, 0xFFFFFFFFFFFFFFFF):
            return tree
        entry = PROCESSENTRY32()
        entry.dwSize = ctypes.sizeof(PROCESSENTRY32)
        parents: dict[int, int] = {}
        if kernel32.Process32FirstW(snapshot, ctypes.byref(entry)):
            while True:
                parents[int(entry.th32ProcessID)] = int(entry.th32ParentProcessID)
                if not kernel32.Process32NextW(snapshot, ctypes.byref(entry)):
                    break
        kernel32.CloseHandle(snapshot)
        pid = os.getpid()
        for _ in range(8):
            parent = parents.get(pid)
            if not parent or parent in tree or parent <= 4:
                break
            tree.add(parent)
            pid = parent
    except Exception:
        pass
    return tree


def _process_image_name(pid: int) -> str:
    """Returns the executable basename for a PID, or an empty string."""
    if pid <= 0:
        return ""
    kernel32 = ctypes.windll.kernel32
    process_query_limited = 0x1000
    handle = kernel32.OpenProcess(process_query_limited, False, pid)
    if not handle:
        handle = kernel32.OpenProcess(0x0400, False, pid)
    if not handle:
        return ""
    try:
        buf = ctypes.create_unicode_buffer(32768)
        size = ctypes.c_ulong(len(buf))
        query = getattr(kernel32, "QueryFullProcessImageNameW", None)
        if query and query(handle, 0, buf, ctypes.byref(size)):
            return os.path.basename(buf.value).lower()
    except Exception:
        pass
    finally:
        kernel32.CloseHandle(handle)
    return ""


# Installed build first (joystick_gremlin.spec), then the name older builds used.
_GREMLIN_EXE_NAMES = ("gremlin_platforms.exe", "joystick_gremlin.exe")


# While main() checks for a second copy, the process scan (1-2 s) runs at
# most once; None outside that check.
_scan_cache: dict[str, set[int]] | None = None


def _gremlin_command_line_pids() -> set[int]:
    if _scan_cache is None:
        return _command_line_process_ids()
    if "pids" not in _scan_cache:
        _scan_cache["pids"] = _command_line_process_ids()
    return _scan_cache["pids"]


def _is_gremlin_process(pid: int, python_pids: set[int] | None = None) -> bool:
    """True if the PID is a Gremlin exe or a Python interpreter running it."""
    name = _process_image_name(pid)
    if name in _GREMLIN_EXE_NAMES:
        return True
    if name in ("python.exe", "pythonw.exe"):
        known = python_pids if python_pids is not None else _gremlin_command_line_pids()
        return pid in known
    return False


def _gremlin_windows() -> list[tuple[int, str, bool]]:
    """(process id, title, visible) of every window another Gremlin-Platforms
    copy has open: the one window scan of the second-copy check."""
    found: list[tuple[int, str, bool]] = []
    protected = _this_process_tree()
    try:
        user32 = ctypes.windll.user32

        @ctypes.WINFUNCTYPE(ctypes.c_bool, ctypes.wintypes.HWND, ctypes.wintypes.LPARAM)
        def _enum(hwnd: int, _: int) -> bool:
            length = user32.GetWindowTextLengthW(hwnd) + 1
            buf = ctypes.create_unicode_buffer(length)
            user32.GetWindowTextW(hwnd, buf, length)
            title = buf.value
            if not title or "Gremlin-Platforms" not in title:
                return True
            pid = ctypes.c_ulong()
            user32.GetWindowThreadProcessId(hwnd, ctypes.byref(pid))
            value = int(pid.value)
            if not value or value in protected or not _is_gremlin_process(value):
                return True
            found.append((value, title, bool(user32.IsWindowVisible(hwnd))))
            return True

        user32.EnumWindows(_enum, 0)
    except Exception:
        pass
    return found


def _gremlin_window_titles() -> list[str]:
    """Titles of the other copies' visible windows."""
    return [title for _pid, title, visible in _gremlin_windows() if visible]


def _window_process_ids() -> set[int]:
    """Process ids of the other copies that have a window (shown or not)."""
    return {pid for pid, _title, _visible in _gremlin_windows()}


def _command_line_process_ids() -> set[int]:
    pids: set[int] = set()
    exe_match = " -or ".join(f"$_.Name -eq '{name}'" for name in _GREMLIN_EXE_NAMES)
    try:
        completed = subprocess.run(
            [
                "powershell",
                "-NoProfile",
                "-Command",
                "Get-CimInstance Win32_Process | Where-Object {"
                f" {exe_match} -or "
                "(($_.Name -eq 'python.exe' -or $_.Name -eq 'pythonw.exe') -and "
                "$_.CommandLine -and ($_.CommandLine -match 'joystick_gremlin\\.py'))"
                "} | ForEach-Object { $_.ProcessId }",
            ],
            capture_output=True,
            text=True,
            timeout=4,
            creationflags=0x08000000,
        )
        for line in completed.stdout.splitlines():
            line = line.strip()
            if line.isdigit():
                pids.add(int(line))
    except Exception:
        pass
    return pids


def _lock_owner_pid() -> int | None:
    lock = QtCore.QLockFile(
        os.path.join(gremlin.util.data_folder(), "gremlin.lock")
    )
    try:
        owner_pid, _host, _app = lock.getLockInfo()
        if owner_pid:
            return int(owner_pid)
    except Exception:
        pass
    return None


def _other_gremlin_pids() -> list[int]:
    protected = _this_process_tree()
    pids = _window_process_ids() | _gremlin_command_line_pids()
    owner = _lock_owner_pid()
    if owner:
        pids.add(owner)
    return sorted(pid for pid in pids if pid > 0 and pid not in protected)


def _terminate_other_gremlin(pids: list[int]) -> None:
    if running_offscreen():
        logging.getLogger("system").warning(
            f"Other Gremlin-Platforms not closed (off-screen): {pids}"
        )
        return
    protected = _this_process_tree()
    kernel32 = ctypes.windll.kernel32
    process_terminate = 0x0001
    for pid in pids:
        if pid in protected:
            continue
        handle = kernel32.OpenProcess(process_terminate, False, pid)
        if handle:
            kernel32.TerminateProcess(handle, 1)
            kernel32.CloseHandle(handle)
            continue
        try:
            subprocess.run(
                ["taskkill", "/PID", str(pid), "/F"],
                capture_output=True,
                timeout=3,
                creationflags=0x08000000,
            )
        except Exception:
            pass
    clock.sleep(0.4)


def _confirm_second_instance(
    lock_held: bool, windows: list[str], pids: list[int], not_closed: bool = False
) -> str:
    """Yes / No / Cancel. not_closed: Yes was chosen but the other copy
    still holds the lock; the box starts by saying so."""
    pid_text = ", ".join(str(pid) for pid in pids) if pids else "unknown"
    extra = ""
    if windows:
        extra = "\nOpen window:\n- " + "\n- ".join(windows[:4])
    elif lock_held and not pids:
        extra = "\nAnother copy of Gremlin-Platforms is using its lock file."
    hung_hint = ""
    if pids and not windows:
        hung_hint = (
            "\nA Gremlin-Platforms process is running with no visible window."
            " It may be hung."
        )
    first = (
        "The other copy could not be closed.\n"
        if not_closed
        else "Another Gremlin-Platforms window is already running.\n"
    )
    text = (
        first
        + f"Process IDs: {pid_text}"
        f"{extra}{hung_hint}\n\n"
        "Only one copy can own vJoy.\n\n"
        "Yes = Close the other process(es) and start this copy. Changes not "
        "saved in the other copy are lost.\n"
        "No = Start this copy anyway. vJoy mapping may not respond.\n"
        "Cancel = Do not start this copy."
    )
    result = _message_box(text, "Gremlin-Platforms R2", 0x33)
    if result == 6:
        return "close_others"
    if result == 7:
        return "continue"
    return "quit"


def acquire_instance_lock() -> QtCore.QLockFile | None:
    lock = QtCore.QLockFile(
        os.path.join(gremlin.util.data_folder(), "gremlin.lock")
    )
    lock.setStaleLockTime(30000)
    if lock.tryLock(100):
        return lock
    return None


def register_config_options() -> None:
    cfg = gremlin.config.Configuration()

    cfg.register(
        "global", "internal", "last-mode-per-profile", PropertyType.Dict, {},
        "Last active mode for each profile path", {},
    )
    cfg.register(
        "global", "internal", "twin-device-names", PropertyType.Dict, {},
        "Names given to identical devices, by device id", {},
    )
    cfg.register(
        "global", "internal", "own-xbox-pads", PropertyType.List, [],
        "The devices that are virtual Xbox pads made by Gremlin-Platforms", {},
    )
    cfg.register(
        "global", "internal", "last-profile", PropertyType.String, "",
        "Most recently used profile", {},
    )
    cfg.register(
        "global", "internal", "recent-profiles", PropertyType.List, [],
        "List of recently opened profiles", {},
    )
    cfg.register(
        "global", "general", "check-for-updates", PropertyType.Bool, True,
        "Check online for a new version when the program starts.", {}, True,
    )
    cfg.register(
        "global", "internal", "skipped-update-version", PropertyType.String, "",
        "Release the user chose to skip in the Update dialog.", {},
    )
    cfg.register(
        "global", "internal", "device-map-recent-colours", PropertyType.List, [],
        "Colors last applied in the Device Mapping Editor, newest first.", {},
    )
    cfg.register(
        "global", "internal", "last-folders", PropertyType.Dict, {},
        "The last folder used for each kind of file, by kind.", {},
    )
    cfg.register(
        "global", "internal", "last-run-version", PropertyType.String, "",
        "Version that ran last, to say so once after an update.", {},
    )
    cfg.register(
        "global", "internal", "update-feed-url", PropertyType.String, "",
        "Release feed used instead of GitHub (testing only).", {},
    )
    cfg.register(
        "global", "files", "data-folder", PropertyType.Path,
        gremlin.util.userprofile_path(),
        "Root folder for user files. Takes effect on the next start.",
        {
            "is_folder": True,
            "allow_reset": True,
            "default_path": gremlin.util.userprofile_path(),
        },
        True,
    )
    for name, key, description in (
        ("modules", "modules-folder", "Device files, pictures, and imported copies."),
        (
            "logs",
            "logs-folder",
            "Live log and the diagnostic logs. Takes effect on the next start.",
        ),
        ("profiles", "profiles-folder", "Folder the profile dialogs open in."),
        ("scripts", "scripts-folder", "User scripts."),
        ("export", "export-folder", "Device packs saved from the program."),
        (
            "history",
            "history-folder",
            "The history of every saved change. Changes saved before the "
            "folder is moved stay in the old folder.",
        ),
        # The Device Library's folder: chosen in Device Library Settings, not
        # Options (10 S37); there is no deleted devices folder any more.
        (
            "device library",
            "device-library-folder",
            "The Device Library: saved setups and autosaves.",
        ),
    ):
        default = str(Path(gremlin.util.data_folder()) / name)
        cfg.register(
            "global", "files", key, PropertyType.Path, default, description,
            {"is_folder": True, "allow_reset": True, "default_path": default},
            True,
        )
    gremlin.util.ensure_data_folders()
    cfg.register(
        "action", "general", "action-priorities", PropertyType.List, [],
        "Priority order of the actions", {}, True,
    )
    cfg.register(
        "global", "general", "device-change-behavior", PropertyType.Selection,
        "Reload",
        "What a running profile does when a controller is plugged in or "
        "removed: Stop stops it, Ignore does nothing, Reload stops it and runs "
        "it again.",
        # "Disable" is shown as Stop (gremlin.settings_layout; 02 Q2).
        {"valid_options": ["Disable", "Ignore", "Reload"]}, True,
    )
    cfg.register(
        "ui", "general", "dark-mode", PropertyType.Bool, True,
        "Use the dark mode UI.", {}, True,
    )
    # Defined once, by the modules that show them in Options.
    gremlin.ui.ui_scale_option.register()
    gremlin.ui.windows_scale_option.register()
    # One setting covers minimizing and closing.
    cfg.register(
        "global", "general", "minimize-to-tray", PropertyType.Bool, False,
        "Minimizing or closing the window hides it to the system tray, and the "
        "profile keeps running. Exit from File > Exit or the tray icon's menu.",
        {}, True,
    )
    # Options shows and changes Windows' own sign-in list (01 S194,
    # gremlin/startup_entry.py); the stored value only follows it.
    cfg.register(
        "global", "general", "start-with-windows", PropertyType.Bool, False,
        "Gremlin-Platforms opens minimized when you sign in to Windows; "
        "Run is not started.",
        {}, True,
    )
    cfg.register(
        "global", "internal", "tray-notice-shown", PropertyType.Bool, False,
        "The one-time notice that closing kept the program in the tray was shown.",
        {}, False,
    )
    # Unexposed: Options shows it through the Diagnostic logs row
    # (gremlin.ui.log_option); History records it anyway (gremlin.config).
    cfg.register(
        "global", "general", "log-level", PropertyType.String, "Warning",
        "Diagnostic log level written to the user-profile log files.", {}, False,
    )
    cfg.register(
        "global", "general", "refresh-axis-on-activation", PropertyType.Bool, True,
        "Use known physical device state to perform actions using these values "
        "when the profile starts running.", {}, True,
    )
    cfg.register(
        "global", "general", "refresh-axis-on-mode-change", PropertyType.Bool, True,
        "Force an update of all axes by emitting axis events upon a mode change.",
        {}, True,
    )
    cfg.register(
        "global", "history", "keep-days", PropertyType.Int,
        gremlin.history.KEEP_DAYS,
        "Days the history keeps each saved change (Tools > History). "
        "Checked at start.",
        {"min": 1, "max": 3650}, True,
    )
    cfg.register(
        "global", "history", "max-megabytes", PropertyType.Int,
        gremlin.history.MAX_MEGABYTES,
        "Largest size of each history file, in MB. The oldest changes go "
        "first. Checked at start.",
        {"min": 1, "max": 500}, True,
    )
    cfg.register(
        "global", "general", "log-when-not-responding", PropertyType.Bool, False,
        "When the program stops responding for 5 seconds, write where it is "
        "stuck to the log.",
        {}, True,
    )
    cfg.register(
        "ui", "general", "input-highlighting", PropertyType.Bool, True,
        "Select the input in the UI by using an input on the physical device. "
        "Selects only inputs if the active tab matches the device.", {}, True,
    )
    cfg.register(
        "profile", "automation", "enable-auto-loading", PropertyType.Bool, False,
        "Load and run a profile when its program comes to the front.", {},
        True,
    )
    # 02 S90, S90a (D-B5-UPSTREAM).
    cfg.register(
        "profile", "automation", "no-profile-action", PropertyType.Selection,
        "stop",
        "What happens when a program with no profile comes to the front: "
        "stop the profile, keep it running or load the default profile.",
        {"valid_options": ["stop", "keep", "default"]}, True,
    )
    cfg.register(
        "profile", "automation", "default-profile", PropertyType.Path, "",
        "The profile loaded when a program with no profile comes to the "
        "front, with Load the default profile chosen.",
        {"is_folder": False}, True,
    )
    cfg.register(
        "profile", "automation", "entries-auto-loading", PropertyType.List, [],
        "List of executable and profile combinations for automatic loading.",
        {}, False,
    )
    cfg.register(
        "devices", "display", "aliases", PropertyType.List, [],
        "Friendly display names for devices and inputs.", {}, False,
    )
    # Status layout and the chosen module file must be registered before
    # purge_unused() or the next launch deletes them.
    gremlin.ui.module_model._ensure_display_options()
    from gremlin import hidhide_setup
    hidhide_setup.ensure_options()
    gremlin.ui.screen_saver_mode_model.register_options()  # 12 S2-S7, S10
    from gremlin import trace

    trace._ensure_options()  # noqa: SLF001 - the Trace ticks (D-01-TRACE)
    gremlin.ui.window_placement._ensure()
    gremlin.ui.device_map_options.register()
    gremlin.ui.hardware_profile.register_options()
    gremlin.ui.live_debug.register_options()
    gremlin.ui.update_model._register(cfg)
    # Registered when its module loads (through device_names); named here so
    # this list stays the one place every setting is registered before the
    # purge (01 S6, section 7).
    gremlin.ui.highlight_option.ensure_registered()
    from gremlin import control_api

    control_api.register_options()  # Allow control from other programs


def configure_loggers() -> None:
    configure_logger({
        "name": "system", "level": logging.WARNING,
        "logfile": os.path.join(gremlin.util.logs_dir(), "system.log"),
        "format": "%(asctime)s %(levelname)10s %(message)s", "mode": "rotate",
    })
    configure_logger({
        "name": "user", "level": logging.WARNING,
        "logfile": os.path.join(gremlin.util.logs_dir(), "user.log"),
        "format": "%(asctime)s %(message)s", "mode": "rotate",
    })
    configure_logger({
        "name": "event", "level": logging.WARNING,
        "logfile": os.path.join(gremlin.util.logs_dir(), "event.log"),
        "format": "%(asctime)s,%(levelname)s,%(message)s", "mode": "session",
    })


def update_action_priorities() -> None:
    cfg = gremlin.config.Configuration()
    key = ["action", "general", "action-priorities"]
    priorities = []
    if cfg.exists(*key):
        # A copy, so set() below saves only when the list really changed.
        priorities = [list(v) for v in cfg.value(*key)]
    priority_names = [v[0] for v in priorities]
    priority_actions = ["Map to vJoy", "Macro", "Response Curve"]
    plugin_names = [
        p.name for p in gremlin.plugin_manager.PluginManager().repository.values()
    ]
    plugin_names = [n for n in priority_actions if n in plugin_names] + sorted(
        [n for n in plugin_names if n not in priority_actions]
    )
    for tag in plugin_names:
        if tag not in priority_names:
            priorities.append([tag, True])
    to_delete = []
    for i, tag in enumerate(priority_names):
        if tag not in plugin_names:
            to_delete.append(i)
    for idx in reversed(to_delete):
        del priorities[idx]
    cfg.set(*key, priorities)


class JoystickGremlinApp(QtWidgets.QApplication):
    def __init__(self, argv: list[str]) -> None:
        parser = argparse.ArgumentParser()
        parser.add_argument("--profile", help="Path to the profile to load on startup")
        parser.add_argument(
            "--enable", help="Enable Gremlin-Platforms upon launch", action="store_true"
        )
        parser.add_argument(
            "--start-minimized",
            help="Start Gremlin-Platforms minimized",
            action="store_true",
        )
        parser.add_argument(
            "--test-api",
            help="Test mode: fake drivers and clock, test.* control calls",
            action="store_true",
        )
        cmd_args, qt_argv = parser.parse_known_args(argv)
        super().__init__(qt_argv)
        # Cycles are collected on this (the main) thread only, never on a
        # worker that frees a main-thread QObject (gremlin/gc_guard.py).
        gremlin.gc_guard.install(self)
        # Before the first EventListener (Backend, below) starts the hook.
        _no_hooks_offscreen()
        # The input thread: input -> wiring -> output runs there, so a busy
        # window never delays a binding (contract-THR.md).
        _start_input_thread()

        configure_loggers()
        gremlin.activity_log.start()
        self.syslog = logging.getLogger("system")
        register_config_options()
        # Keep tracing on after a restart (01 S186): tracing and its rows
        # come back on, with the state snapshot (S185).
        from gremlin.ui import trace_model as _trace_model

        _trace_model.start()
        # Screen Saver Mode (12 S24): devices it disabled and didn't get
        # back are re-enabled before the window shows (async).
        _recover_devices()
        gremlin.log_level.apply_log_level()
        # HidHide settings are for the whole PC, not for an off-screen run.
        if running_offscreen():
            self.syslog.info("HidHide start skipped (off-screen)")
        else:
            try:
                from gremlin import hidhide_setup
                hidhide_setup.apply_on_start()
            except Exception:
                self.syslog.exception("HidHide start")
        sys.excepthook = exception_hook
        gremlin.error_report.install(gremlin.util.logs_dir())
        # Log When Not Responding (Options), and when the option changes.
        gremlin.watchdog.apply()
        gremlin.signal.signal.configChanged.connect(gremlin.watchdog.apply)
        # Trace (D-01-TRACE): the watches start and stop with tracing.
        from gremlin import hidhide_watch, trace_watch

        trace_watch.install()
        hidhide_watch.install()

        dill.DILL.init()
        device_initialization_error = None
        try:
            gremlin.device_initialization.joystick_devices_initialization()
        except gremlin.error.GremlinError as e:
            device_initialization_error = str(e)[1:-1]

        # The owners' notices listen from the start (D-01-OWNER-NOTICES).
        from gremlin import device_aliases, pairing

        pairing.watch_bindings()
        device_aliases.watch_names()

        self.initialize_qt()
        # Before any Run (--enable runs below): the runtime's objects live on
        # the input thread from here on.
        _adopt_runtime_objects()

        if device_initialization_error is not None:
            self.engine.load(
                QtCore.QUrl.fromLocalFile(
                    gremlin.util.resource_path("qml/MainFailure.qml")
                )
            )
            self.engine.rootContext().setContextProperty(
                "errorString", device_initialization_error
            )
            self.aboutToQuit.connect(shutdown_cleanup)
            return

        self.syslog.info("Initializing plugins")
        gremlin.plugin_manager.PluginManager()
        gremlin.ui.action_models.register_all()
        self.cfg.purge_unused()
        update_action_priorities()

        # Main.qml's errors, for the message if it fails (01 S15); collected
        # during the load only, or every later window's warnings would pile up.
        qml_errors: list[str] = []

        def collect(warnings: list[QtQml.QQmlError]) -> None:
            qml_errors.extend(w.toString() for w in warnings)

        self.engine.warnings.connect(collect)
        try:
            self.engine.load(
                QtCore.QUrl.fromLocalFile(gremlin.util.resource_path("qml/Main.qml"))
            )
        finally:
            self.engine.warnings.disconnect(collect)
        if not self.engine.rootObjects():
            raise StartupError(
                "The main window could not be loaded.", "\n".join(qml_errors)
            )

        self.process_cmd_args(cmd_args)
        gremlin.ui.update_model.startup(self.updater)
        gremlin.config.announce_damaged_settings()
        gremlin.util.announce_folder_fallbacks()
        gremlin.device_initialization.announce_vjoy_problems()

        self.main_window = self.engine.rootObjects()[0]
        from gremlin.ui import window_trace

        window_trace.install(self.main_window, self.engine)
        # Red debug mode: a frame on every window while debugging.
        gremlin.ui.debug_mode.install(self)
        self.tray_icon = None
        # No real tray icon during off-screen runs.
        if not running_offscreen():
            self.tray_icon = gremlin.ui.system_tray.SystemTrayIcon(self.main_window)
            self.aboutToQuit.connect(self.tray_icon.release_resources)
        self.syslog.info("Gremlin UI launching")
        self.aboutToQuit.connect(shutdown_cleanup)

    def process_cmd_args(self, args: argparse.Namespace) -> None:
        profile = None
        if args.profile is not None:
            profile = os.path.normpath(os.path.join(launch_dir, args.profile))
            if not os.path.isfile(profile):
                self.syslog.warning(f"--profile not found: {profile}")
                last = str(
                    Configuration().value("global", "internal", "last-profile")
                    or ""
                )
                # No last profile: the new one stays open (04 Q16).
                instead = (
                    "The last profile used was opened instead."
                    if last
                    else "A new profile is open."
                )
                gremlin.signal.display_error(
                    "Profile not found.", f"{profile}\n\n{instead}"
                )
                profile = None
        if profile is not None:
            self.backend.loadProfile(profile)
        else:
            last = Configuration().value("global", "internal", "last-profile")
            last = str(last or "")
            if last:
                self.backend.openLastProfile(last)

        if args.enable:
            self.backend.activate_gremlin(True)
        if args.start_minimized:
            self.backend.minimize()

    def initialize_qt(self) -> None:
        QtCore.QLoggingCategory.setFilterRules("qt.qml.binding.removal.info=true")
        QtQuick.QQuickWindow.setTextRenderType(QtQuick.QQuickWindow.NativeTextRendering)
        app_id = "joystick.gremlin"
        ctypes.windll.shell32.SetCurrentProcessExplicitAppUserModelID(app_id)
        self.setWindowIcon(QtGui.QIcon(gremlin.util.resource_path("gfx/icon.png")))
        # Windows adds " - <display name>" to a window title that doesn't end
        # with it: the main title ends with the version (01 S57), so the
        # display name carries it too, or the name showed twice.
        self.setApplicationDisplayName(
            f"Gremlin-Platforms R2 {gremlin.util.get_code_version()}"
        )
        self.setOrganizationName("H2IK")
        self.setOrganizationDomain("https://whitemagic.github.io/JoystickGremlin/")
        self.setApplicationName("Gremlin-Platforms R2")
        font = QtGui.QFont("Segoe UI")
        font.setPixelSize(gremlin.ui.ui_scale_option.dp(15))
        self.setFont(font)
        if QtGui.QFontDatabase.addApplicationFont(":/BootstrapIcons") < 0:
            self.syslog.error("Failed to load BootstrapIcons")
        # A text box is left by Esc or a click outside it (01 S134).
        from gremlin.ui import leave_text

        self.leave_text = leave_text.install(self)
        # Title bars start with the program name and version (01 S57).
        from gremlin.ui import window_titles

        self.title_bars = window_titles.install(self)

        # The Rust UI module (stage H) on PySide6's own Qt, registered before
        # any QML loads; the program refuses to start otherwise.
        from gremlin import rust_ui
        from gremlin.ui import rust_install

        try:
            rust_ui.load()
        except rust_ui.RustUiError as e:
            raise StartupError(
                "The program's Rust UI module could not be loaded.", str(e)
            ) from e

        self.engine = QtQml.QQmlApplicationEngine(parent=self)
        self.engine.addImportPath(gremlin.util.resource_path("theme"))
        QtQml.qmlRegisterSingletonType(
            QtCore.QUrl.fromLocalFile(gremlin.util.resource_path("qml/Style.qml")),
            "Gremlin.Style", 1, 0, "Style",
        )
        QtCore.QDir.addSearchPath(
            "core_plugins", gremlin.util.resource_path("action_plugins/")
        )
        QtCore.QDir.addSearchPath("qml", gremlin.util.resource_path("qml/"))

        self.cfg = Configuration()

        self.backend = gremlin.ui.backend.Backend(self.engine)
        gremlin.profile_switch.use(
            has_unsaved_changes=lambda: self.backend.profile.has_unsaved_changes(),
            run_profile=self.backend.run_profile,
        )
        self.backend.newProfile()
        self.engine.rootContext().setContextProperty("backend", self.backend)
        self.engine.rootContext().setContextProperty("uiState", self.backend.ui_state)
        self.engine.rootContext().setContextProperty("signal", gremlin.signal.signal)
        # Window tracing (01 S176, S178): windowTrace before Main.qml loads.
        from gremlin.ui import window_trace

        window_trace.expose(self.engine)
        # Unused QML memory released after unloads and closes (01 S199).
        from gremlin.ui import memory_release

        memory_release.expose(self.engine)
        # What's New (01 S183): made before UpdateModel, which records the
        # version that ran, so it can still see the previous one.
        self.whats_new = rust_install.new_whats_new_model(self)
        self.engine.rootContext().setContextProperty("whatsNew", self.whats_new)
        # Xbox Setup (06): the Rust model reads the pad count from the output module.
        rust_install.install_xbox_setup()
        # Calibration (03): the Rust models read the module files and the live axes.
        rust_install.install_calibration()
        # Reset Devices (02): the Rust model lists and resets devices through Python.
        rust_install.install_reset_devices()
        # Tools > Drivers (06): the Rust DriversModel works through Python.
        rust_install.install_drivers()
        # Tools > Device Setup > HidHide (02): the Rust HidHideModel, through Python.
        rust_install.install_hidhide()
        # Tools > History (08): the Rust HistoryModel works through Python's History.
        rust_install.install_history()
        # Home cards and Configure Module (03): the Rust module models, through Python.
        rust_install.install_modules()
        # The pages' edit lock (06 S13): the Rust EditLock reads editing_locked().
        rust_install.install_edit_lock()
        # The Device Bindings page (05 S121-S131): the Rust HardwareLayoutModel.
        rust_install.install_hardware_layout(device_events=True)
        # The Logical Device page (05 S131): the Rust LogicalLayoutModel's Python side.
        rust_install.install_logical_layout()
        # Tools > Screen Saver Mode (12): the Rust ScreenSaverModeModel, through Python.
        rust_install.install_screen_saver()
        # Search (01 S157-S170): the Rust SearchModel works through Python's index.
        rust_install.install_search()
        # Health (01 S197): the Rust HealthModel, over Python's index and health.
        rust_install.install_health()
        # Tools > Mapping > Auto Mapping Tool (08): the Rust module lists.
        rust_install.install_auto_mapping_tool()
        # Options > Scripts (04): the Rust script models work through Python's scripts.
        rust_install.install_scripts()
        # Live Log Reader, Save Diagnostics, red debug mode and the Tracing switch (01
        # S125, S132): the Rust models work through Python's logs, trace and settings.
        rust_install.install_live_log()
        # The Xbox page (06): the Rust pad sections and ViGEmBus line, through Python.
        rust_install.install_xbox()
        # Export / Import Device (08): the Rust DevicePackModel, via Python owners.
        rust_install.install_device_pack()

        # OSC Monitor, Home OSC card line and Add window text (09): Rust models,
        # through Python's OSC traffic, runtime and file.
        rust_install.install_osc_monitor()
        rust_install.install_osc_card()
        rust_install.install_osc_info()
        rust_install.install_osc_server()
        rust_install.install_osc_companion()
        rust_install.install_osc_feedback()

        # The vJoy Viewer (03 S122): the Rust models work through Python's pairing.
        rust_install.install_viewer()
        # The Keyboard page (05 S128): the Rust KeyboardLayoutModel, over Python's
        # profile, the Keyboard module file's layout and the key events.
        rust_install.install_keyboard()
        # The Update window (01 S115-S118): the Rust UpdateModel, `updater` in QML.
        self.updater = rust_install.new_update_model(self)
        self.engine.rootContext().setContextProperty("updater", self.updater)
        # The Device Library window's model (10): the Rust DeviceLibraryModel over
        # the Library's owners; it follows device changes.
        self.device_library = rust_install.new_device_library_model(self)
        self.engine.rootContext().setContextProperty(
            "deviceLibrary", self.device_library
        )

        # The device's background picture (07 S157): drawn by DevicePhotoHost.qml.
        from gremlin.ui.device_photo import DevicePhotoMaker

        self.device_photo_maker = DevicePhotoMaker(self)
        self.engine.rootContext().setContextProperty(
            "devicePhotoMaker", self.device_photo_maker
        )
        self.aboutToQuit.connect(self.device_photo_maker.close)


def _check_second_copy() -> tuple[QtCore.QLockFile | None, bool]:
    """The instance lock, and False when the user chose not to start.

    A clean start (lock taken, no Gremlin-Platforms window) runs no process
    scan; otherwise the scan runs once.
    """
    global _scan_cache
    if _test_api.requested():
        # Test mode starts beside the user's own copy: no lock, no scan, no
        # question (13 S32). A skipped check is not a second instance.
        logging.getLogger("system").info(
            "Test mode: second-copy check skipped (no instance lock)"
        )
        return None, True
    _scan_cache = {}
    try:
        lock = acquire_instance_lock()
        windows = _gremlin_window_titles()
        if lock is None or windows:
            pids = _other_gremlin_pids()
            choice = _confirm_second_instance(lock is None, windows, pids)
            if choice == "quit":
                return lock, False
            if choice == "close_others":
                _terminate_other_gremlin(pids)
                lock = acquire_instance_lock()
                # Still held: the other copy didn't close. Say so and ask
                # again rather than start without the lock (01 Q9).
                while lock is None:
                    pids = _other_gremlin_pids()
                    choice = _confirm_second_instance(True, [], pids, not_closed=True)
                    if choice == "quit":
                        return lock, False
                    if choice == "continue":
                        break
                    _terminate_other_gremlin(pids)
                    lock = acquire_instance_lock()
        return lock, True
    finally:
        _scan_cache = None


def _osc_open_always() -> None:
    try:
        gremlin.osc.OscRuntime().open_always()
    except Exception:
        logging.getLogger("system").exception("Could not start OSC listening")


def _end_at_once(code: int) -> None:
    """End the process without Qt's DLL unload (01 S154, emergency exits only).
    os._exit runs ExitProcess, which unloads Qt while Qt and threads may be
    alive; Qt then runs our Python event filters, which can wait forever for
    the GIL from a thread Windows already killed. TerminateProcess ends at once."""
    for stream in (sys.stdout, sys.stderr):
        try:
            if stream is not None:
                stream.flush()
        except Exception:
            pass
    if sys.platform == "win32":
        try:
            import ctypes

            kernel32 = ctypes.windll.kernel32
            kernel32.GetCurrentProcess.restype = ctypes.c_void_p
            kernel32.TerminateProcess(kernel32.GetCurrentProcess(), code)
        except Exception:
            pass
    os._exit(code)


def main() -> int:
    if _startup_failure is not None:
        # The modules didn't load or the user folder couldn't be made.
        summary, details = _startup_failure
        _log_startup_failure(summary, details)
        tell_could_not_start(summary, details)
        logging.shutdown()
        _end_at_once(1)
    _no_hooks_offscreen()
    lock, start = _check_second_copy()
    if not start:
        return 0
    # Qt's own messages (QML warnings, binding notices) in logs/qt.log too.
    try:
        gremlin.qt_log.install(gremlin.util.logs_dir())
    except Exception:
        logging.getLogger("system").exception("Could not start qt.log")
    try:
        app = JoystickGremlinApp(sys.argv)
    except Exception as e:
        summary = str(e) if isinstance(e, StartupError) else f"{type(e).__name__}: {e}"
        details = getattr(e, "details", "") or traceback.format_exc()
        _log_startup_failure(summary, details)
        tell_could_not_start(summary, details)
        gremlin.deferred_write.flush_all()
        gremlin.threads.shutdown(timeout=1.0)
        # Threads started before the failure must not keep the process alive.
        logging.shutdown()
        _end_at_once(1)
    app._instance_lock = lock
    try:
        # OSC discovery follows the saved switches (both off: nothing runs).
        # Returns at once; the network work is on its own thread.
        from gremlin import osc_discovery

        osc_discovery.start()
    except Exception:
        logging.getLogger("system").exception("Could not start OSC discovery")
    # OSC listens while the program is open and "Listen for OSC messages"
    # is on (D-09-OSC-ALWAYS-LISTEN); the window is loaded, so a bind error
    # shows there once.
    _osc_open_always()
    try:
        # Screen Saver Mode follows its saved settings (off: nothing runs,
        # 12 S2) and their changes.
        gremlin.ui.screen_saver_mode_model.start()
    except Exception:
        logging.getLogger("system").exception("Could not start Screen Saver Mode")
    try:
        # Control from other programs (Options switch, off at first): the
        # window's calls join, then the pipe opens while the switch is on.
        from gremlin import control_api
        from gremlin.ui import backend as ui_backend
        from gremlin.ui import control_windows

        def menu_calls(api: object) -> None:
            backend = ui_backend.Backend.instance
            if backend is None:
                raise RuntimeError("the window's Backend is not there yet")
            backend.register_api_calls(api)

        control_api.attach_ui(
            menu_calls,
            lambda api: control_windows.register_api_calls(
                api, backend=ui_backend.Backend.instance
            ),
            lambda: ui_backend.Backend.instance,
        )
        control_api.start()
    except Exception:
        logging.getLogger("system").exception("Could not start the control API")
    app.exec()
    logging.getLogger("system").info("Terminating Gremlin")
    try:
        shutdown_cleanup()
    except Exception:
        logging.getLogger("system").exception("Shutdown after exec")
    # Every program thread is asked to stop; any that don't are logged.
    gremlin.threads.shutdown()
    # Writes still waiting (settings, the activity log): os._exit below skips
    # atexit, and a restart must start from saved settings.
    gremlin.deferred_write.flush_all()
    # History: what the settings write recorded is written now,
    # and no writer is left mid-line when the program ends.
    gremlin.history.close()
    # The activity lines History just added.
    gremlin.deferred_write.flush_all()
    if lock is not None:
        try:
            lock.unlock()
        except Exception:
            pass
    backend = getattr(app, "backend", None)
    # A started installer launches the new version itself when it is done.
    installing = (
        getattr(app, "updater", None) is not None
        and gremlin.ui.update_model.start_pending_install()
    )
    if not installing and backend is not None and backend.restart_on_exit:
        program, args = gremlin.util.restart_command(
            sys.argv,
            os.path.join(install_path, os.path.basename(sys.argv[0])),
            bool(getattr(sys, "frozen", False)),
            sys.executable,
        )
        if _LAUNCH_HIGHDPI_SCALING is None:
            os.environ.pop("QT_ENABLE_HIGHDPI_SCALING", None)
        else:
            os.environ["QT_ENABLE_HIGHDPI_SCALING"] = _LAUNCH_HIGHDPI_SCALING
        logging.getLogger("system").info(f"Restarting: {program} {args}")
        QtCore.QProcess.startDetached(program, args, install_path)
    release_qt(app)
    # A thread that didn't stop (logged above) must not keep the program
    # open.
    os._exit(0)


# Longest the Qt tear-down may take before the process ends anyway (S154).
_RELEASE_LIMIT_S = 3.0


def release_qt(app: QtGui.QGuiApplication, limit: float = _RELEASE_LIMIT_S) -> None:
    """Closes the windows, deletes the QML engine and lets the application
    go (01 S154, D-01-QUIT-CLOSE), so Qt's clean-up at DLL unload never runs
    on objects still alive (the Qt6Gui.dll exit crash, AUD-THREADS-01).
    Bounded: a stuck step ends the process after limit seconds."""
    log = logging.getLogger("system")
    guard = gremlin.threads.timer("quit-guard", limit, _release_timed_out)
    try:
        for window in QtGui.QGuiApplication.topLevelWindows():
            window.hide()
            window.destroy()
        engine = getattr(app, "engine", None)
        if engine is not None:
            engine.deleteLater()
        # The event loop has ended: deleteLater is done here.
        QtCore.QCoreApplication.sendPostedEvents(
            None, QtCore.QEvent.Type.DeferredDelete
        )
        gc.collect()
        # Windows made in QML without a parent go with the engine; any left
        # (made from Python) are deleted with the application.
        app.shutdown()
    except Exception:
        log.exception("Shutdown: releasing Qt")
    finally:
        guard.cancel()


def _release_timed_out() -> None:
    logging.getLogger("system").warning(
        f"Releasing Qt took over {_RELEASE_LIMIT_S:.0f} s; ending anyway"
    )
    logging.shutdown()
    _end_at_once(0)


if __name__ == "__main__":
    # The data and logs folders stay as they are now until the next start
    # (01 Q4). Only here: tests that call main() keep following Options.
    if _startup_failure is None:
        gremlin.util.freeze_start_folders()
    sys.exit(main())
