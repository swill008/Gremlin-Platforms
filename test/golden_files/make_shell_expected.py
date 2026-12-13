# ruff: noqa
# SPDX-License-Identifier: GPL-3.0-only
"""Computes the expected results for the Rust app shell and its Windows calls (J1-A).

python test/golden_files/make_shell_expected.py <repo root> test/golden_files/shell_expected.json
(run with the Poetry venv Python; it sets a temporary USERPROFILE and the off-screen
Qt platform itself; nothing here shows a box, closes a process or touches the real
Gremlin Platforms folder: every Windows call is a recorder).

Writes, from joystick_gremlin.py, gremlin/qt_log.py and PySide6's QLockFile:
 * `scaling`: `_windows_scaling_disabled` over settings files (01 S1, S2);
 * `off_screen`: `running_offscreen` before Qt (the -platform argument, QT_QPA_PLATFORM);
 * `dialogs`: the second-copy box text and answers, the could-not-start box text, the
   start-failure log message;
 * `second_copy`: `_check_second_copy` over scripted answers (the calls it makes, in order);
 * `main_order`: `main()` over fakes: the start path, the cancelled start, the start failures
   and the quit tail (the steps in order, S14 to S24);
 * `shutdown_cleanup`: the steps S3 to S13 in order, the run-once rule and the log message
   of each step that fails;
 * `about_to_quit`: which aboutToQuit slots are connected, in order (S1, S2, then S3-S13);
 * `qt_log`: the qt.log file for scripted Qt messages (stamp, cap, rotation);
 * `lock`: what `QLockFile` writes and when it takes a left-over lock file."""
# NOTE (J3 gate): this generator needs the removed joystick_gremlin.py (it calls its start-up functions), which is gone with the Python
# program (reference/python/ has no shell). It cannot run any more; the golden it
# wrote stays a fixed file.

import ast
import json
import logging
import os
import pathlib
import sys
import tempfile
import time
import types

ROOT = pathlib.Path(sys.argv[1]).resolve()
OUT = pathlib.Path(sys.argv[2]).resolve()
sys.path.insert(0, str(ROOT))
os.chdir(ROOT)
tmp = pathlib.Path(tempfile.mkdtemp(prefix="shell-gen-"))
os.environ["USERPROFILE"] = str(tmp / "home")
os.environ["HOME"] = str(tmp / "home")
os.environ["QT_QPA_PLATFORM"] = "offscreen"
os.environ["GREMLIN_OFFLINE"] = "1"
(tmp / "home").mkdir()

import gremlin.windows_event_hook as _hooks  # noqa: E402

# No keyboard or mouse hook on this PC, whatever the modules start on import.
_hooks.enabled = False
import gremlin.windows_event_hook as _hooks  # noqa: E402

# No keyboard or mouse hook on this PC, whatever the modules start on import.
_hooks.enabled = False

import joystick_gremlin as jg  # noqa: E402
from PySide6 import QtCore  # noqa: E402

import gremlin  # noqa: E402

out: dict = {}


class Capture(logging.Handler):
    def __init__(self):
        super().__init__(logging.DEBUG)
        self.messages: list[str] = []

    def emit(self, record):
        self.messages.append(record.getMessage())


def capture_system() -> Capture:
    handler = Capture()
    log = logging.getLogger("system")
    log.addHandler(handler)
    log.setLevel(logging.DEBUG)
    return handler


# ---- scaling ---------------------------------------------------------------------------------

scaling = []
SCALING_FILES = [
    ("missing", None),
    ("true", '{"ui": {"general": {"disable-windows-scaling": {"value": true}}}}'),
    ("false", '{"ui": {"general": {"disable-windows-scaling": {"value": false}}}}'),
    ("string 1", '{"ui": {"general": {"disable-windows-scaling": {"value": "1"}}}}'),
    (
        "string Yes",
        '{"ui": {"general": {"disable-windows-scaling": {"value": " Yes "}}}}',
    ),
    (
        "string TRUE",
        '{"ui": {"general": {"disable-windows-scaling": {"value": "TRUE"}}}}',
    ),
    ("string no", '{"ui": {"general": {"disable-windows-scaling": {"value": "no"}}}}'),
    ("number 1", '{"ui": {"general": {"disable-windows-scaling": {"value": 1}}}}'),
    ("number 0", '{"ui": {"general": {"disable-windows-scaling": {"value": 0}}}}'),
    ("null", '{"ui": {"general": {"disable-windows-scaling": {"value": null}}}}'),
    ("no key", '{"ui": {"general": {}}}'),
    ("no section", "{}"),
    ("not an object", "[1, 2]"),
    ("damaged", '{"ui": '),
    ("empty", ""),
]
for name, text in SCALING_FILES:
    root = tmp / ("scaling-" + name.replace(" ", "_"))
    (root / "Gremlin Platforms").mkdir(parents=True)
    if text is not None:
        (root / "Gremlin Platforms" / "configuration.json").write_text(
            text, encoding="utf-8"
        )
    saved = os.environ["USERPROFILE"]
    os.environ["USERPROFILE"] = str(root)
    try:
        value = jg._windows_scaling_disabled()
    finally:
        os.environ["USERPROFILE"] = saved
    scaling.append({"name": name, "text": text, "disabled": value})
out["scaling"] = scaling

# ---- off screen ------------------------------------------------------------------------------

off = []
for argv, env in [
    ([], ""),
    ([], "offscreen"),
    ([], "Offscreen"),
    ([], "offscreen;minimal"),
    ([], "minimal;offscreen"),
    ([], "offscreen:configfile=x"),
    ([], "windows"),
    ([], "  offscreen "),
    (["-platform", "offscreen"], "windows"),
    (["--platform", "windows"], "offscreen"),
    (["-platform"], "offscreen"),
    (["--profile", "x.xml", "-platform", "offscreen:foo"], ""),
]:
    saved_argv, saved_env = sys.argv, os.environ.get("QT_QPA_PLATFORM")
    sys.argv = ["joystick_gremlin.py"] + argv
    os.environ["QT_QPA_PLATFORM"] = env
    try:
        # No application object exists here, so the before-Qt rules decide.
        value = jg.running_offscreen()
    finally:
        sys.argv = saved_argv
        os.environ["QT_QPA_PLATFORM"] = saved_env
    off.append({"argv": argv, "env": env, "off_screen": value})
out["off_screen"] = off

# ---- dialogs ---------------------------------------------------------------------------------

boxes: list[tuple] = []


def fake_box(text, title, flags):
    boxes.append((text, title, flags))
    return 2


jg._message_box = fake_box

second = []
for lock_held, windows, pids, not_closed in [
    (True, [], [], False),
    (True, [], [4242], False),
    (False, ["Gremlin-Platforms R2 1.2.3 - Profile"], [4242, 77], False),
    (False, ["a", "b", "c", "d", "e", "f"], [1, 2, 3], False),
    (True, [], [4242], True),
    (False, [], [31337], False),
    (True, ["w"], [], True),
]:
    boxes.clear()
    jg._confirm_second_instance(lock_held, windows, pids, not_closed)
    text, title, flags = boxes[0]
    answers = {}
    for code in (6, 7, 2, 1, 0):
        jg._message_box = lambda t, ti, f, code=code: code
        answers[str(code)] = jg._confirm_second_instance(
            lock_held, windows, pids, not_closed
        )
    jg._message_box = fake_box
    second.append(
        {
            "lock_held": lock_held,
            "windows": windows,
            "pids": pids,
            "not_closed": not_closed,
            "text": text,
            "title": title,
            "flags": flags,
            "answers": answers,
        }
    )

could_not = []
real_logs_dir = gremlin.util.logs_dir
gremlin.util.logs_dir = lambda: pathlib.Path("C:/Users/x/Gremlin Platforms/logs")
for summary, details in [
    ("The main window could not be loaded.", "line one\nline two"),
    ("KeyError: 'x'", "\n".join(f"trace line {i}" for i in range(20))),
    ("Short", ""),
    ("Blank lines", "a\n\n   \nb\n\n"),
    ("Exactly twelve", "\n".join(f"l{i}" for i in range(12))),
    ("Thirteen", "\n".join(f"l{i}" for i in range(13))),
]:
    boxes.clear()
    jg.tell_could_not_start(summary, details)
    text, title, flags = boxes[0]
    could_not.append(
        {
            "summary": summary,
            "details": details,
            "text": text,
            "title": title,
            "flags": flags,
        }
    )
gremlin.util.logs_dir = real_logs_dir

failure_log = []
cap = capture_system()
for summary, details in [("S", "d1\nd2"), ("S", "")]:
    cap.messages.clear()
    jg._log_startup_failure(summary, details)
    failure_log.append(
        {"summary": summary, "details": details, "message": cap.messages[-1]}
    )
out["dialogs"] = {
    "second_copy": second,
    "could_not_start": could_not,
    "failure_log": failure_log,
    "default_logs_folder_tail": "Gremlin Platforms\\logs",
}

# ---- second copy flow ------------------------------------------------------------------------


def run_second_copy(script):
    """script: dict(locks=[...], titles=[...], pids=[[...]...], answers=[...])."""
    calls: list[list] = []
    locks = list(script["locks"])
    pid_lists = list(script["pids"])
    answers = list(script["answers"])

    def acquire():
        value = locks.pop(0)
        calls.append(["acquire", value])
        return value

    def titles():
        calls.append(["windows", list(script["titles"])])
        return list(script["titles"])

    def pids():
        value = pid_lists.pop(0) if len(pid_lists) > 1 else pid_lists[0]
        calls.append(["pids", list(value)])
        return list(value)

    def confirm(lock_held, windows, pids_, not_closed=False):
        value = answers.pop(0)
        calls.append(
            ["confirm", lock_held, list(windows), list(pids_), not_closed, value]
        )
        return value

    def terminate(pids_):
        calls.append(["terminate", list(pids_)])

    saved = (
        jg.acquire_instance_lock,
        jg._gremlin_window_titles,
        jg._other_gremlin_pids,
        jg._confirm_second_instance,
        jg._terminate_other_gremlin,
    )
    jg.acquire_instance_lock = acquire
    jg._gremlin_window_titles = titles
    jg._other_gremlin_pids = pids
    jg._confirm_second_instance = confirm
    jg._terminate_other_gremlin = terminate
    scan_before = jg._scan_cache
    try:
        lock, start = jg._check_second_copy()
    finally:
        (
            jg.acquire_instance_lock,
            jg._gremlin_window_titles,
            jg._other_gremlin_pids,
            jg._confirm_second_instance,
            jg._terminate_other_gremlin,
        ) = saved
    return {
        "script": script,
        "calls": calls,
        "lock": lock,
        "start": start,
        "scan_cache_cleared": jg._scan_cache is None,
    }


SC = [
    dict(name="clean start", locks=["L"], titles=[], pids=[[]], answers=[]),
    dict(
        name="lock held, cancel",
        locks=[None],
        titles=[],
        pids=[[4242]],
        answers=["quit"],
    ),
    dict(
        name="window open, continue",
        locks=["L"],
        titles=["Gremlin-Platforms R2 - x"],
        pids=[[9]],
        answers=["continue"],
    ),
    dict(
        name="lock held, continue",
        locks=[None],
        titles=[],
        pids=[[9]],
        answers=["continue"],
    ),
    dict(
        name="close others works",
        locks=[None, "L2"],
        titles=[],
        pids=[[9, 10]],
        answers=["close_others"],
    ),
    dict(
        name="window open, close others works",
        locks=["L", "L2"],
        titles=["w"],
        pids=[[9]],
        answers=["close_others"],
    ),
    dict(
        name="close others fails then continue",
        locks=[None, None],
        titles=[],
        pids=[[9], [9]],
        answers=["close_others", "continue"],
    ),
    dict(
        name="close others fails then cancel",
        locks=[None, None],
        titles=[],
        pids=[[9], [9]],
        answers=["close_others", "quit"],
    ),
    dict(
        name="close others fails twice then works",
        locks=[None, None, "L3"],
        titles=[],
        pids=[[9], [9, 11]],
        answers=["close_others", "close_others"],
    ),
]
for item in SC:
    item.pop("name")
second_flow = []
SC_NAMES = [
    "clean start",
    "lock held, cancel",
    "window open, continue",
    "lock held, continue",
    "close others works",
    "window open, close others works",
    "close others fails then continue",
    "close others fails then cancel",
    "close others fails twice then works",
]
for name, script in zip(SC_NAMES, SC):
    result = run_second_copy(script)
    result["name"] = name
    second_flow.append(result)
out["second_copy"] = second_flow

# Test mode: no lock, no scan, no question (13 S32).
jg._test_api.requested = lambda: True
cap.messages.clear()
test_result = jg._check_second_copy()
out["second_copy_test_mode"] = {
    "lock": test_result[0],
    "start": test_result[1],
    "message": cap.messages[-1],
}
jg._test_api.requested = lambda: False

# ---- the Python copies' command lines -------------------------------------------------------

seen: dict = {}


def fake_run(args, **kwargs):
    seen["args"] = list(args)
    seen["timeout"] = kwargs.get("timeout")
    seen["creationflags"] = kwargs.get("creationflags")
    return types.SimpleNamespace(stdout=seen["stdout"])


saved_run = jg.subprocess.run
jg.subprocess.run = fake_run
parse_cases = []
NL = chr(10)
CR = chr(13)
for text in [
    "123" + CR + NL + "  45 " + NL + "abc" + NL + NL + "6x" + NL + "7" + NL,
    "",
    NL + NL,
    "0" + NL + "99999999999" + NL,
]:
    seen["stdout"] = text
    ids = sorted(jg._command_line_process_ids())
    parse_cases.append({"stdout": text, "pids": ids})
jg.subprocess.run = saved_run
out["command_line"] = {
    "args": seen["args"],
    "timeout": seen["timeout"],
    "creationflags": seen["creationflags"],
    "parse": parse_cases,
}

# ---- shutdown_cleanup ------------------------------------------------------------------------

order: list[str] = []


def installed_fakes(fail_all: bool = False):
    """Fakes for every module shutdown_cleanup looks at; each records its step."""

    def step(name):
        def run(*a, **k):
            order.append(name)
            if fail_all:
                raise RuntimeError(name)

        return run

    class Listener:
        terminate = staticmethod(step("event listener terminate"))

    gremlin.event_handler.EventListener.instance = Listener()
    jg._stop_run_for_quit = step("stop the run")

    class Monitor:
        stop = staticmethod(step("process monitor stop"))

    class Backend:
        process_monitor = Monitor()

    gremlin.ui.backend.Backend.instance = Backend()

    class Runtime:
        close_always = staticmethod(step("osc close always"))

    osc = types.ModuleType("gremlin.osc")
    osc.OscRuntime = types.SimpleNamespace(instance=Runtime())
    sys.modules["gremlin.osc"] = osc
    disc = types.ModuleType("gremlin.osc_discovery")
    disc.shutdown = step("osc discovery shutdown")
    sys.modules["gremlin.osc_discovery"] = disc

    class Manager:
        close = staticmethod(step("text to speech close"))

    tts = types.ModuleType("gremlin.tts")
    tts.TTSManager = Manager
    sys.modules["gremlin.tts"] = tts
    from gremlin.common import SingletonMetaclass

    SingletonMetaclass._instances[Manager] = Manager()
    ssm = types.ModuleType("gremlin.ui.screen_saver_mode_model")
    ssm.shutdown = step("screen saver mode shutdown")
    sys.modules["gremlin.ui.screen_saver_mode_model"] = ssm
    api = types.ModuleType("gremlin.control_api")
    api.stop = step("control api stop")
    sys.modules["gremlin.control_api"] = api

    class DisableManager:
        stop_helper = staticmethod(step("device helper stop"))

    disable = types.ModuleType("gremlin.device_disable")
    disable.manager = lambda: DisableManager()
    sys.modules["gremlin.device_disable"] = disable
    from gremlin.modules import output

    output.reset_drivers = step("output reset drivers")
    gremlin.signal.close_hub = step("notice hub close")


saved_modules = {
    k: sys.modules.get(k)
    for k in (
        "gremlin.osc",
        "gremlin.osc_discovery",
        "gremlin.tts",
        "gremlin.ui.screen_saver_mode_model",
        "gremlin.control_api",
        "gremlin.device_disable",
    )
}
cap = capture_system()
jg._shutdown_done = False
order.clear()
installed_fakes()
jg.shutdown_cleanup()
first_order = list(order)
order.clear()
jg.shutdown_cleanup()
second_order = list(order)
jg._shutdown_done = False
order.clear()
cap.messages.clear()
installed_fakes(fail_all=True)
jg.shutdown_cleanup()
failing_order = list(order)
failing_messages = [m for m in cap.messages if m.startswith("Shutdown")]
out["shutdown_cleanup"] = {
    "order": first_order,
    "second_call": second_order,
    "when_every_step_fails": failing_order,
    "failure_messages": failing_messages,
}
for k, v in saved_modules.items():
    if v is None:
        sys.modules.pop(k, None)
    else:
        sys.modules[k] = v

# ---- main() over fakes -----------------------------------------------------------------------


class Exit(BaseException):
    def __init__(self, code):
        self.code = code


def run_main(case: dict) -> dict:
    """case keys: cancel, startup_failure, app_error, restart, installing, launch_scaling"""
    steps: list[str] = []
    messages: list[str] = []
    handler = Capture()
    system = logging.getLogger("system")
    system.addHandler(handler)
    system.setLevel(logging.DEBUG)

    def rec(name, value=None):
        def run(*a, **k):
            steps.append(name)
            return value

        return run

    class FakeLock:
        def unlock(self):
            steps.append("instance lock unlock")

    class FakeApp:
        def __init__(self, argv):
            steps.append("app built")
            if case.get("app_error") == "startup":
                raise jg.StartupError(
                    "The main window could not be loaded.", "qml error"
                )
            if case.get("app_error") == "other":
                raise KeyError("boom")
            self.backend = types.SimpleNamespace(
                restart_on_exit=bool(case.get("restart"))
            )
            self.updater = object()

        def exec(self):
            steps.append("event loop")
            return 0

    saved = {}

    def patch(obj, name, value):
        saved[(id(obj), name)] = (obj, name, getattr(obj, name))
        setattr(obj, name, value)

    patch(jg, "_startup_failure", case.get("startup_failure"))
    patch(jg, "_no_hooks_offscreen", rec("no hooks off-screen"))
    patch(
        jg,
        "_check_second_copy",
        lambda: (
            steps.append("second-copy check")
            or ((None if case.get("cancel") else FakeLock()), not case.get("cancel"))
        ),
    )
    patch(jg.gremlin.qt_log, "install", rec("qt.log install", True))
    patch(jg, "JoystickGremlinApp", FakeApp)
    patch(jg, "_log_startup_failure", lambda s, d: steps.append("log start failure"))
    patch(jg, "tell_could_not_start", lambda s, d: steps.append("could-not-start box"))
    patch(
        jg,
        "_end_at_once",
        lambda code: (
            steps.append(f"end at once {code}"),
            (_ for _ in ()).throw(Exit(code)),
        )[1],
    )
    patch(logging, "shutdown", rec("logging shutdown"))
    import gremlin.osc_discovery as discovery

    patch(discovery, "start", rec("osc discovery start"))
    patch(jg, "_osc_open_always", rec("osc open always"))
    patch(gremlin.ui.screen_saver_mode_model, "start", rec("screen saver mode start"))
    import gremlin.control_api as api

    patch(api, "attach_ui", rec("control api attach"))
    patch(api, "start", rec("control api start"))
    patch(jg, "shutdown_cleanup", rec("shutdown cleanup (S3-S13)"))
    patch(
        gremlin.threads,
        "shutdown",
        lambda timeout=None: steps.append(f"threads shutdown {timeout}"),
    )
    patch(gremlin.deferred_write, "flush_all", rec("flush deferred writes"))
    patch(gremlin.history, "close", rec("history close"))
    patch(
        gremlin.ui.update_model,
        "start_pending_install",
        lambda: (steps.append("start pending installer"), bool(case.get("installing")))[
            1
        ],
    )
    patch(
        gremlin.util,
        "restart_command",
        lambda *a, **k: (steps.append("restart command"), ("prog.exe", ["--x"]))[1],
    )
    patch(
        QtCore.QProcess,
        "startDetached",
        staticmethod(
            lambda program, args, path: steps.append(
                "restart start: highdpi=%r"
                % os.environ.get("QT_ENABLE_HIGHDPI_SCALING")
            )
        ),
    )
    patch(jg, "release_qt", lambda app, limit=3.0: steps.append("release qt"))
    patch(
        os,
        "_exit",
        lambda code: (
            steps.append(f"process exit {code}"),
            (_ for _ in ()).throw(Exit(code)),
        )[1],
    )
    patch(jg, "_LAUNCH_HIGHDPI_SCALING", case.get("launch_scaling"))
    saved_env = os.environ.get("QT_ENABLE_HIGHDPI_SCALING")
    os.environ["QT_ENABLE_HIGHDPI_SCALING"] = "0"
    result = None
    try:
        result = jg.main()
    except Exit as e:
        result = "exit %s" % e.code
    finally:
        env_after = os.environ.get("QT_ENABLE_HIGHDPI_SCALING")
        if saved_env is None:
            os.environ.pop("QT_ENABLE_HIGHDPI_SCALING", None)
        else:
            os.environ["QT_ENABLE_HIGHDPI_SCALING"] = saved_env
        for obj, name, value in saved.values():
            setattr(obj, name, value)
        system.removeHandler(handler)
    return {
        "case": case,
        "steps": steps,
        "result": result,
        "messages": [
            m for m in handler.messages if m.startswith(("Terminating", "Restarting"))
        ],
        "env_after": env_after,
    }


MAIN_CASES = [
    dict(name="normal quit"),
    dict(name="cancelled at the second-copy question", cancel=True),
    dict(name="modules failed to load", startup_failure=("ImportError: x", "tb")),
    dict(name="app build fails with a start error", app_error="startup"),
    dict(name="app build fails with another error", app_error="other"),
    dict(name="installer started", installing=True, restart=True),
    dict(name="restart, launch scaling unset", restart=True, launch_scaling=None),
    dict(name="restart, launch scaling set", restart=True, launch_scaling="1"),
]
main_order = []
for case in MAIN_CASES:
    name = case.pop("name")
    entry = run_main(case)
    entry["name"] = name
    main_order.append(entry)
out["main_order"] = main_order

# ---- aboutToQuit connections (source order, S1 S2 S3-S13) ------------------------------------

tree = ast.parse((ROOT / "joystick_gremlin.py").read_text(encoding="utf-8"))
cls = next(
    n
    for n in tree.body
    if isinstance(n, ast.ClassDef) and n.name == "JoystickGremlinApp"
)
connects: dict[str, list[tuple[int, str]]] = {}
for fn in cls.body:
    if isinstance(fn, ast.FunctionDef):
        for node in ast.walk(fn):
            if (
                isinstance(node, ast.Call)
                and isinstance(node.func, ast.Attribute)
                and node.func.attr == "connect"
                and isinstance(node.func.value, ast.Attribute)
                and node.func.value.attr == "aboutToQuit"
            ):
                arg = node.args[0]
                text = ast.unparse(arg)
                if isinstance(arg, ast.Lambda):
                    text = ast.unparse(arg.body.func)
                connects.setdefault(fn.name, []).append((node.lineno, text))
# __init__ calls initialize_qt before the tray and the final connect.
init_lines = [t for _l, t in sorted(connects.get("__init__", []))]
early = [t for _l, t in connects.get("initialize_qt", [])]
out["about_to_quit"] = {
    # the first connect in __init__ is the device-initialization failure path (it returns)
    "when_the_main_window_loaded": early + init_lines[1:],
    "when_devices_failed_to_start": early + init_lines[:1],
}

# ---- qt.log ----------------------------------------------------------------------------------

from gremlin import qt_log  # noqa: E402

FIXED = "2026-12-12 09:30:05 "
real_strftime = time.strftime
qt_cases = []


def run_copy(chunks, cap_bytes, preset=b""):
    """qt_log._copy over chunks, each one read the way the pipe gives it."""
    run_copy.count += 1
    folder = tmp / ("qtlog-%d" % run_copy.count)
    folder.mkdir()
    path = folder / "qt.log"
    if preset:
        path.write_bytes(preset)
    pending = list(chunks)
    real_read = os.read
    fixed = time.struct_time((2026, 12, 12, 9, 30, 5, 5, 347, -1))
    os.read = lambda fd, n: pending.pop(0) if pending else b""
    time.strftime = lambda fmt, *a: real_strftime(fmt, fixed)
    read_fd, write_fd = os.pipe()
    os.close(write_fd)
    try:
        qt_log._copy(read_fd, path, None, cap_bytes)
    finally:
        time.strftime = real_strftime
        os.read = real_read
    return path.read_bytes().decode("utf-8")


run_copy.count = 0
for name, messages, cap_bytes in [
    ("one message", ["qt.qml.binding.removal: x"], 5_000_000),
    ("marker", [qt_log.MARKER], 5_000_000),
    ("three messages", ["a", "b b", "c"], 5_000_000),
    ("empty message", ["", "x"], 5_000_000),
    ("cap reached", ["aaaaaaaaaa", "bbbbbbbbbb", "cc", "dd"], 80),
    ("cap exactly", ["x"], 22),
    ("cap one short", ["x"], 21),
    ("non-ascii", ["Größe — 日本"], 5_000_000),
]:
    # Qt ends each message with a newline when it writes to the error stream.
    chunks = [m.encode("utf-8") + b"\n" for m in messages]
    text = run_copy(chunks, cap_bytes)
    qt_cases.append(
        {"name": name, "messages": messages, "cap": cap_bytes, "file": text}
    )
carriage = run_copy([b"one\r\n", b"two\r\n"], 5_000_000)
unfinished = run_copy([b"done\n", b"no newline at the end"], 5_000_000)
rotation = []
for size_delta in (-1, 0, 1):
    folder = tmp / ("rotate-%d" % size_delta)
    folder.mkdir()
    path = folder / "qt.log"
    path.write_bytes(b"x" * (100 + size_delta))
    qt_log._rotate(path, 100)
    rotation.append(
        {
            "size": 100 + size_delta,
            "limit": 100,
            "moved": (folder / "qt.log.1").exists(),
            "left": path.exists(),
        }
    )
folder = tmp / "rotate-replace"
folder.mkdir()
(folder / "qt.log").write_bytes(b"n" * 101)
(folder / "qt.log.1").write_bytes(b"old")
qt_log._rotate(folder / "qt.log", 100)
rotation.append(
    {
        "size": 101,
        "limit": 100,
        "replaces_old": (folder / "qt.log.1").read_bytes() == b"n" * 101,
    }
)
out["qt_log"] = {
    "marker": qt_log.MARKER,
    "name": qt_log.NAME,
    "max_bytes": qt_log.MAX_BYTES,
    "cap_bytes": qt_log.CAP_BYTES,
    "stamp": FIXED,
    "messages": qt_cases,
    "carriage_returns": carriage,
    "unfinished_last_line": unfinished,
    "rotation": rotation,
}

# ---- QLockFile ---------------------------------------------------------------------------------

lockdir = tmp / "lock"
lockdir.mkdir()
path = str(lockdir / "gremlin.lock")


def new_lock():
    lock = QtCore.QLockFile(path)
    lock.setStaleLockTime(30000)
    return lock


import winreg  # noqa: E402

with winreg.OpenKey(
    winreg.HKEY_LOCAL_MACHINE, r"SOFTWARE\Microsoft\Cryptography"
) as _key:
    machine_guid = winreg.QueryValueEx(_key, "MachineGuid")[0]
first = new_lock()
got = first.tryLock(100)
content = pathlib.Path(path).read_bytes().decode("utf-8")
parts = content.split("\n")
info = first.getLockInfo()
second_lock = new_lock()
t0 = time.monotonic()
second_got = second_lock.tryLock(100)
waited = time.monotonic() - t0
first.unlock()
lock_out = {
    "first_locks": got,
    "second_locks_while_held": second_got,
    "second_waited_at_least_100ms": waited >= 0.095,
    "file_removed_by_unlock": not os.path.exists(path),
    "content_line_count_at_least": len([p for p in parts if p != ""]),
    "pid_line_is_this_process": int(parts[0]) == os.getpid(),
    "info_pid_is_this_process": info[0] == os.getpid(),
    "app_name_line": parts[1],
    "host_line_is_computername": parts[2] == os.environ["COMPUTERNAME"],
    "id_line_is_machine_guid": parts[3] == machine_guid,
    "boot_line_is_empty": parts[4] == "",
    "ends_with_one_newline_after_boot": content.endswith(chr(10)) and len(parts) == 6,
}


def leftover(pid, app, host, age_s=0, hostid="", bootid=""):
    pathlib.Path(path).write_bytes(
        f"{pid}\n{app}\n{host}\n{hostid}\n{bootid}\n".encode("utf-8")
    )
    if age_s:
        old = time.time() - age_s
        os.utime(path, (old, old))
    lock = new_lock()
    result = lock.tryLock(100)
    if result:
        lock.unlock()
    else:
        try:
            os.remove(path)
        except OSError:
            pass
    return result


host = QtCore.QSysInfo.machineHostName()
own_name = os.path.splitext(os.path.basename(sys.executable))[0]
lock_out["leftover"] = {
    "dead pid": leftover(999999, own_name, host),
    "live pid, same name, fresh": leftover(os.getpid(), own_name, host),
    "live pid, same name, old": leftover(os.getpid(), own_name, host, age_s=60),
    "live pid, other name": leftover(os.getpid(), "some other program", host),
    "live pid, empty name": leftover(os.getpid(), "", host),
    "dead pid, other host": leftover(999999, own_name, "another-pc"),
    "live pid, other host, fresh": leftover(os.getpid(), "other", "another-pc"),
    "live pid, other host, old": leftover(os.getpid(), "other", "another-pc", age_s=60),
    "live pid, same name, own machine id": leftover(
        os.getpid(), own_name, host, hostid=machine_guid
    ),
    "live pid, same name, other machine id, fresh": leftover(
        os.getpid(), own_name, host, hostid="not-this-machine"
    ),
    "dead pid, other machine id, fresh": leftover(
        999999, own_name, host, hostid="not-this-machine"
    ),
    "live pid, same name, a boot id": leftover(
        os.getpid(), own_name, host, hostid=machine_guid, bootid="some-boot"
    ),
}
pathlib.Path(path).write_bytes(b"junk")
junk = new_lock()
lock_out["leftover"]["not a lock file, fresh"] = junk.tryLock(100)
os.remove(path)
pathlib.Path(path).write_bytes(b"junk")
old = time.time() - 60
os.utime(path, (old, old))
junk = new_lock()
lock_out["leftover"]["not a lock file, old"] = junk.tryLock(100)
if junk.isLocked():
    junk.unlock()
else:
    os.remove(path)
lock_out["stale_time_ms"] = 30000
lock_out["wait_ms"] = 100
out["lock"] = lock_out

OUT.write_text(json.dumps(out, indent=1, ensure_ascii=False) + "\n", encoding="utf-8")
print("wrote", OUT)
sys.stdout.flush()
# Program threads the imports started must not keep this script alive.
os._exit(0)
