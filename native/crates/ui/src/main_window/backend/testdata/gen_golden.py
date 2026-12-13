# -*- coding: utf-8; -*-
# SPDX-License-Identifier: GPL-3.0-only
"""Writes golden.json: what the real Python Backend methods (gremlin/ui/backend.py)
do for scripted calls over fakes, so the Rust rules (main_window/backend.rs) can be
compared with them. The ops and their environments are part of the file: the Rust
test replays them against a host that logs the same call texts.

The Backend is a QObject singleton that starts timers, a process monitor and the
input thread; the generator calls the real methods on a stand-in `self` instead
(every method the ops reach is the real function from the class), so only the
Backend's own code runs. Every call out of it is a log line (`log`): config
reads and writes, the input thread, signals, notifications.

Run from the repo root with the Poetry interpreter and a temporary USERPROFILE:
    python native/crates/ui/src/main_window/backend/testdata/gen_golden.py
"""

from __future__ import annotations

import copy
import json
import os
import pathlib
import sys
import types
import uuid
from typing import Any
from unittest import mock

ROOT = pathlib.Path(__file__).resolve().parents[7]
sys.path.insert(0, str(ROOT))

from PySide6 import QtCore  # noqa: E402

app = QtCore.QCoreApplication.instance() or QtCore.QCoreApplication([])


class _NoRust(types.ModuleType):
    def __getattr__(self, name: str) -> object:
        return lambda *args, **kwargs: None


sys.modules["gremlin.ui.rust_install"] = _NoRust("gremlin.ui.rust_install")

import gremlin.windows_event_hook as _hooks  # noqa: E402

# No keyboard or mouse hook on this PC, whatever the modules start on import.
_hooks.enabled = False

import gremlin.ui.backend as backend  # noqa: E402
from gremlin import (  # noqa: E402
    binding_edit,  # noqa: E402
    code_runner,
    device_disable,
    device_initialization,
    event_handler,
    shared_state,
    threads,
    trace,
)
from gremlin import config as gconfig  # noqa: E402
from gremlin.control_api import CallError  # noqa: E402
from gremlin.modules import hardware, output  # noqa: E402
from gremlin.osc import OSC_DEVICE_UUID  # noqa: E402
from gremlin.profile import SaveIncomplete  # noqa: E402
from gremlin.signal import signal  # noqa: E402
from gremlin.types import InputType  # noqa: E402

OUT = pathlib.Path(__file__).with_name("golden.json")
K = backend.Backend.klass
EXE = "C:\\prog\\gremlin.exe"
STICK = uuid.UUID("11111111-2222-3333-4444-555555555555")
LOG: list[str] = []
SET_KEYS: set[str] = set()


def log(text: str) -> None:
    LOG.append(text)


def show(value: object) -> str:
    return repr(value) if not isinstance(value, str) else value


# ---- the environment each op runs in ------------------------------------------------

DEFAULT_ENV: dict[str, Any] = {
    "thread_running": False,
    "thread_inline": False,
    "runner_running": False,
    "snapshot_raises": False,
    "start_raises": False,
    "stop_raises": False,
    "mode_names": ["Default", "Alt"],
    "devices_switching": False,
    "config": {
        "global.general.device-change-behavior": "Reload",
        "profile.automation.enable-auto-loading": True,
        "profile.automation.no-profile-action": "stop",
        "profile.automation.default-profile": "",
        "ui.general.input-highlighting": True,
        "global.internal.last-profile": "",
        "global.internal.recent-profiles": [],
    },
    "regex": {},
    "files": [],
    "unsaved": False,
    "suspend_highlight": False,
    "should_process": True,
    "bridge": None,
    "current_mode": "Default",
}

ENV: dict[str, Any] = {}


class FakeConfig:
    def value(self, section: str, group: str, name: str) -> Any:  # noqa: ANN401
        key = f"{section}.{group}.{name}"
        log(f"config:{key}")
        return copy.deepcopy(ENV["config"].get(key))

    def set(self, section: str, group: str, name: str, value: Any) -> None:  # noqa: ANN401
        key = f"{section}.{group}.{name}"
        log(f"config_set:{key}:{json.dumps(value)}")
        ENV["config"][key] = copy.deepcopy(value)
        SET_KEYS.add(key)


class FakeProfile:
    """The open profile, or one not adopted yet (each has its own path)."""

    class Modes:
        def mode_names(self) -> list[str]:
            log("mode_names")
            return list(ENV["mode_names"])

    modes = Modes()

    def __init__(self, path: str | None = None) -> None:
        self._fpath = path
        self.load_warnings: list[str] = []

    @property
    def fpath(self) -> Any:  # noqa: ANN401
        return None if self._fpath is None else pathlib.PurePath(self._fpath)

    @fpath.setter
    def fpath(self, value: Any) -> None:  # noqa: ANN401
        log(f"set_fpath:{value}")
        self._fpath = str(value)

    def has_unsaved_changes(self) -> bool:
        log("has_unsaved_changes")
        return bool(ENV["unsaved"])

    def mark_clean(self) -> None:
        log("mark_clean")

    def to_xml(self, path: Any) -> None:  # noqa: ANN401
        log(f"to_xml:{path}")
        mode = ENV.get("to_xml")
        if mode == "incomplete":
            raise backend.profile.SaveIncomplete(path, ["Device Library", "OSC.xml"])
        if mode == "error":
            raise RuntimeError("disk full.")
        if mode == "error_empty":
            raise RuntimeError("")

    def from_xml(self, path: Any) -> None:  # noqa: ANN401
        log(f"from_xml:{path}")
        mode = ENV.get("from_xml")
        if isinstance(mode, dict):
            mode = mode.get(str(path))
        if mode == "error":
            raise ValueError("bad xml")
        if mode == "error_empty":
            raise RuntimeError("")
        self._fpath = str(path)
        self.load_warnings = list(ENV.get("load_warnings", []))

    def __bool__(self) -> bool:
        return True


def make_profile() -> FakeProfile:
    log("Profile()")
    return FakeProfile()


class FakeRunner:
    def is_running(self) -> bool:
        log("runner.is_running")
        return bool(ENV["runner_running"])


class FakeRunControl:
    def start(self, running: object, mode: str) -> None:
        log(f"start:{running}:{mode}")
        if ENV["start_raises"]:
            raise RuntimeError("start failed")

    def stop(self) -> None:
        log("stop")
        if ENV["stop_raises"]:
            raise RuntimeError("stop failed")


class FakeMonitor:
    def should_process(self, event: object) -> bool:
        log("should_process")
        return bool(ENV["should_process"])


class FakeJs:
    """A QJSValue stand-in: callable, with the pieces Backend reads."""

    def __init__(self, spec: dict, which: str) -> None:
        self.spec = spec
        self.which = which

    def isCallable(self) -> bool:  # noqa: N802
        return bool(self.spec.get("callable", True))

    def call(self, args: list) -> Any:  # noqa: ANN401
        log(f"js:{self.which}:" + ",".join(a.toString() for a in args))
        return FakeJsValue(self.spec)


class FakeJsValue:
    def __init__(self, spec: dict) -> None:
        self.spec = spec

    def isError(self) -> bool:  # noqa: N802
        return bool(self.spec.get("error"))

    def toVariant(self) -> Any:  # noqa: N802, ANN401
        return copy.deepcopy(self.spec.get("variant"))

    def toString(self) -> str:  # noqa: N802
        return str(self.spec.get("text", ""))

    def toBool(self) -> bool:  # noqa: N802
        return bool(self.spec.get("bool"))


class FakeRecovery:
    def saved(self, path: Any) -> None:  # noqa: ANN401
        log(f"recovery.saved:{path}")

    def forget_session(self) -> None:
        log("recovery.forget_session")

    def offer_for(self, path: Any) -> Any:  # noqa: ANN401
        log(f"recovery.offer_for:{path}")
        return copy.deepcopy(ENV.get("offer"))


class FakeBackend:
    """The real Backend methods, bound to a stand-in with fakes for what they call."""

    def __init__(self, ui_state: Any) -> None:  # noqa: ANN401
        self.config = FakeConfig()
        self.profile = FakeProfile()
        self.runner = FakeRunner()
        self._run_control = FakeRunControl()
        self.ui_state = ui_state
        self.joystick_change_monitor = FakeMonitor()
        self._starting = False
        self._wanted_active = False
        self._autoload_held: str | None = None
        self._autoload_missing: set[str] = set()
        self._action_state: dict = {}
        self._load_problem = ""
        self._save_failure = ""
        self._recovery = FakeRecovery()
        self._recovery_offer: Any = None
        self._command_list_fn: Any = None
        self._command_run_fn: Any = None
        self.signals: dict[str, Any] = {}
        for name in (
            "windowTitleChanged",
            "profileChanged",
            "recentProfileFailed",
            "lastProfileFailed",
            "recoveryOfferChanged",
            "recentProfilesChanged",
            "activityChanged",
            "runStartHandled",
            "runStopHandled",
            "propertyChanged",
        ):
            self.signals[name] = _Emitter(name)
            setattr(self, name, self.signals[name])

    # the Slot that other methods call: logged only
    def loadProfile(self, fpath: str) -> None:  # noqa: N802
        log(f"loadProfile:{fpath}")


class _Emitter:
    def __init__(self, name: str) -> None:
        self.name = name

    def emit(self, *args: object) -> None:
        log(f"emit:{self.name}" + "".join(f":{a}" for a in args))


for _name in (
    "activate_gremlin",
    "_on_run_started",
    "_on_run_stopped",
    "_device_change",
    "_on_mode_changed",
    "selectMode",
    "_active_process_changed_cb",
    "_highlight_input",
    "_command_bridge",
    "command_list",
    "run_command_id",
    "register_api_calls",
    "last_save_problem",
    "saveProblem",
    "setCommandBridge",
    "isActionExpanded",
    "setIsActionExpanded",
    "forgetProfile",
    "_record_profile_use",
    "toggleActiveState",
    "profilePath",
    "saveProfile",
    "_read_profile",
    "_load_profile",
    "newProfile",
    "loadRecentProfile",
    "_opened_by_user",
    "_set_recovery_offer",
    "run_profile",
    "openLastProfile",
):
    setattr(FakeBackend, _name, getattr(K, _name))
FakeBackend.loadProfileReal = K.loadProfile  # type: ignore[attr-defined]
FakeBackend.windowTitle = property(K.windowTitle.fget)  # type: ignore[attr-defined]


# ---- patches of what the Backend module calls ---------------------------------------


def fake_to_input_call(fn: Any, *args: object) -> None:  # noqa: ANN401
    log(f"call:{fn.__name__}:" + ",".join(show(a) for a in args))
    if ENV["thread_inline"]:
        fn(*args)


def fake_is_running() -> bool:
    log("input_thread.is_running")
    return bool(ENV["thread_running"])


def fake_is_inline() -> bool:
    log("input_thread.is_inline")
    return bool(ENV["thread_inline"])


def fake_snapshot(profile: object) -> str:
    log("profile_snapshot")
    if ENV["snapshot_raises"]:
        raise RuntimeError("snapshot failed")
    return "SNAP"


def _switch_mode(name: str) -> None:
    log(f"switch_mode:{name}")


def fake_same_path(a: Any, b: Any) -> bool:  # noqa: ANN401
    log(f"same_path:{a}:{b}")
    if a is None or b is None or not str(a) or not str(b):
        return False
    return str(a).lower() == str(b).lower()


def fake_regex(path: str) -> Any:  # noqa: ANN401
    log(f"get_profile_with_regex:{path}")
    return ENV["regex"].get(path)


def fake_isfile(path: str) -> bool:
    log(f"isfile:{path}")
    return str(path) in ENV["files"]


def fake_updated(recent: list, path: Any, limit: int) -> list:  # noqa: ANN401
    log(f"updated_recent_profiles:{json.dumps(recent)}:{path}:{limit}")
    return [str(path), *[r for r in recent if r != str(path)]][:limit]


def fake_assert_main(what: str) -> None:
    log(f"assert_main:{what}")


def fake_hold(holder: str) -> None:
    log(f"hold:{holder}")


def fake_release(holder: str) -> None:
    log(f"release:{holder}")


def fake_suspend() -> bool:
    log("suspend_input_highlighting")
    return bool(ENV["suspend_highlight"])


def fake_switching() -> bool:
    log("devices_switching")
    return bool(ENV["devices_switching"])


def fake_screen_saver(text: str) -> None:
    log(f"trace.screen_saver:{text}")


threads.assert_main = fake_assert_main  # type: ignore[assignment]
shared_state.hold_input_highlighting = fake_hold  # type: ignore[assignment]
shared_state.release_input_highlighting = fake_release  # type: ignore[assignment]
shared_state.suspend_input_highlighting = fake_suspend  # type: ignore[assignment]
code_runner.profile_snapshot = fake_snapshot  # type: ignore[assignment]
device_disable.devices_switching = fake_switching  # type: ignore[assignment]
trace.screen_saver = fake_screen_saver  # type: ignore[assignment]
backend.input_thread = types.SimpleNamespace(
    is_running=fake_is_running, is_inline=fake_is_inline, call=fake_to_input_call
)
backend._switch_mode = _switch_mode
backend.util = types.SimpleNamespace(same_path=fake_same_path)
backend.config = types.SimpleNamespace(get_profile_with_regex=fake_regex)
backend.updated_recent_profiles = fake_updated
gconfig.get_profile_with_regex = fake_regex  # type: ignore[assignment]


# hardware.device_info for InputIdentifier.linear_index (the highlight)
class LoggedList(list):
    def insert(self, index: int, item: object) -> None:  # type: ignore[override]
        log(f"sys.path.insert:{index}:{item}")
        super().insert(index, item)


SYS_PATH = LoggedList(["C:\\known"])


class FakeLogger:
    def __init__(self, name: str) -> None:
        self.name = name

    def warning(self, text: str) -> None:
        log(f"{self.name}.warning:{text}")

    def exception(self, text: str) -> None:
        log(f"{self.name}.exception:{text}")


def fake_to_local_path(text: Any) -> pathlib.Path:  # noqa: ANN401
    log(f"to_local_path:{text}")
    if text is None or str(text) == "":
        return pathlib.Path()
    if str(text).startswith("file:///"):
        return pathlib.Path(str(text)[8:])
    return pathlib.Path(str(text))


def fake_cant_send(profile: object = None) -> list[dict]:
    log("cant_send_bindings")
    mode = ENV.get("cant_send")
    if mode == "raises":
        raise RuntimeError("no list")
    return copy.deepcopy(mode or [])


def fake_binding_name(guid: object, profile: object = None) -> str:
    log(f"binding_edit.device_name:{guid}")
    return f"Name of {str(guid)[:4]}"


backend.logging = types.SimpleNamespace(getLogger=FakeLogger)
backend.persist_log = lambda text: log(f"persist_log:{text}")
backend.display_error = lambda message, details="": log(
    f"display_error:{message}:{details}"
)
backend.to_local_path = fake_to_local_path
backend.profile = types.SimpleNamespace(
    Profile=make_profile, SaveIncomplete=SaveIncomplete
)
output.cant_send_bindings = fake_cant_send  # type: ignore[assignment]
binding_edit.device_name = fake_binding_name  # type: ignore[assignment]
backend.sys = types.SimpleNamespace(executable=EXE, path=SYS_PATH)
signal.reloadCurrentInputItem.connect(lambda: log("reloadCurrentInputItem"))

hardware.device_info = lambda guid: (
    types.SimpleNamespace(
        axis_count=3,
        button_count=5,
        hat_count=2,
        axis_map=[types.SimpleNamespace(axis_index=i) for i in (1, 2, 4)],
    )
    if uuid.UUID(str(guid)) == STICK
    else (_ for _ in ()).throw(ValueError("device not found"))
)


class FakeListener(QtCore.QObject):
    device_change_event = QtCore.Signal()
    joystick_event = QtCore.Signal(object)


LISTENER = FakeListener()
event_handler.EventListener = lambda: LISTENER  # type: ignore[assignment,misc]


class Guid:
    def __init__(self, text: str) -> None:
        self.uuid = uuid.UUID(text)

    def __str__(self) -> str:
        return str(self.uuid)


device_initialization.physical_devices = lambda: [
    types.SimpleNamespace(device_guid=Guid(str(STICK)))
]


# ---- the ops -------------------------------------------------------------------------


def event_of(spec: dict) -> Any:  # noqa: ANN401
    ident = spec["identifier"]
    return types.SimpleNamespace(
        device_guid=uuid.UUID(spec["guid"]),
        event_type=InputType.to_enum(spec["type"]),
        identifier=(ident[0], bool(ident[1])) if isinstance(ident, list) else ident,
        synthetic=spec.get("synthetic", False),
    )


def err(exc: BaseException) -> dict:
    out = {"error": type(exc).__name__, "message": str(exc)}
    if isinstance(exc, CallError):
        out["code"] = exc.code
    return out


OSC = str(OSC_DEVICE_UUID)
A = str(STICK)

OPS: list[dict] = []


def op(name: str, *args: object, **env: object) -> None:
    OPS.append({"op": name, "args": list(args), "env": env})


# Run state
op("activate", True)
op("activate", False)
op("activate", True, thread_running=True)
op("activate", False, thread_running=True)
op("activate", True, thread_inline=True)
op("activate", True, thread_inline=True, runner_running=True)
op("activate", False, thread_inline=True, runner_running=True)
op("activate", True, snapshot_raises=True)
op("activate", True, thread_running=True, snapshot_raises=True)
op("activate", True, start_raises=True)
op("activate", True, thread_running=True, start_raises=True)
op("activate", True, thread_inline=True, start_raises=True)
op("activate", False, stop_raises=True)
op("activate", False, thread_inline=True, stop_raises=True)
op("toggle")
op("runStarted", True, "")
op("activate", True, thread_running=True)
op("runStarted", False, "boom")
op("activate", True, thread_running=True)
op("runStarted", True, "")
op("runStopped", runner_running=True)
op("activate", True, thread_running=True)
op("runStopped")
op("runStopped")
# Device change
op("deviceChange")
op("deviceChange", devices_switching=True)
op("setConfig", "global.general.device-change-behavior", "Disable")
op("deviceChange")
op("setConfig", "global.general.device-change-behavior", "Ignore")
op("deviceChange")
op("setConfig", "global.general.device-change-behavior", "Reload")
op("activate", True, thread_running=True)
op("deviceChange", thread_running=True)
op("setConfig", "global.general.device-change-behavior", "Other")
op("deviceChange")
# Modes
op("modeChanged", "Alt")
op("modeChanged", "")
op("modeChanged", None)
op("selectMode", "Alt")
op("selectMode", "Nope")
op("selectMode", "")
op("selectMode", None)
op("selectMode", "Default", thread_running=True)
op("selectMode", "Alt", thread_inline=True)
# Auto-load
prof = "C:\\games\\sim.xml"
other = "C:\\games\\other.xml"
dflt = "C:\\games\\default.xml"
op(
    "processChanged",
    "C:\\sim\\sim.exe",
    config={"profile.automation.enable-auto-loading": False},
)
op("processChanged", EXE)
op("processChanged", "C:\\sim\\sim.exe", regex={"C:\\sim\\sim.exe": prof}, files=[prof])
op(
    "processChanged",
    "C:\\sim\\sim.exe",
    regex={"C:\\sim\\sim.exe": prof},
    files=[prof],
    profile_path=prof,
)
op("processChanged", "C:\\sim\\sim.exe", regex={"C:\\sim\\sim.exe": prof}, files=[])
op("processChanged", "C:\\sim\\sim.exe", regex={"C:\\sim\\sim.exe": prof}, files=[])
op("processChanged", "C:\\sim\\none.exe", wanted=True)
op(
    "processChanged",
    "C:\\sim\\none.exe",
    config={"profile.automation.no-profile-action": "keep"},
)
op(
    "processChanged",
    "C:\\sim\\none.exe",
    config={
        "profile.automation.no-profile-action": "default",
        "profile.automation.default-profile": dflt,
    },
    files=[dflt],
)
op(
    "processChanged",
    "C:\\sim\\none.exe",
    config={
        "profile.automation.no-profile-action": "default",
        "profile.automation.default-profile": dflt,
    },
    files=[],
)
op(
    "processChanged",
    "C:\\sim\\none.exe",
    config={
        "profile.automation.no-profile-action": "default",
        "profile.automation.default-profile": ".",
    },
)
op(
    "processChanged",
    "C:\\sim\\sim.exe",
    regex={"C:\\sim\\sim.exe": prof},
    files=[prof],
    profile_path=other,
    unsaved=True,
)
op(
    "processChanged",
    "C:\\sim\\sim.exe",
    regex={"C:\\sim\\sim.exe": prof},
    files=[prof],
    profile_path=other,
    unsaved=True,
)
op(
    "processChanged",
    "C:\\sim\\sim.exe",
    regex={"C:\\sim\\sim.exe": prof},
    files=[prof],
    profile_path=other,
    unsaved=False,
)
op(
    "processChanged",
    "C:\\sim\\sim.exe",
    regex={"C:\\sim\\sim.exe": prof},
    files=[prof],
    profile_path=prof,
)
# Highlight
ev = {"guid": A, "type": "axis", "identifier": 2}
op("highlight", ev)
op("highlight", ev, config={"ui.general.input-highlighting": False})
op("highlight", ev, suspend_highlight=True)
op("highlight", {**ev, "guid": OSC})
op("highlight", {**ev, "synthetic": True})
op("highlight", ev, should_process=False)
op("setRoom", "devices")
op("setDevice", A)
op("highlight", ev)
op("highlight", {**ev, "type": "button", "identifier": 3})
op("highlight", {**ev, "type": "hat", "identifier": 1})
op("highlight", {**ev, "identifier": 9})
op("highlight", {**ev, "type": "key", "identifier": [30, False]})
op("highlight", {**ev, "guid": "22222222-2222-3333-4444-555555555555"})
op("setTab", "logical")
op("highlight", ev)
# Commands
op("commandList")
op("setBridge", {"callable": True, "variant": []}, {"callable": True, "bool": True})
op(
    "commandList",
    bridge=None,
)
op("setBridge", {"callable": False}, {"callable": True})
op("commandList")
op("setBridge", {"callable": True, "variant": "no list"}, {"callable": True})
op("commandList")
rows = [
    {"id": "file.open", "text": "Open", "group": "File", "window": True},
    {"id": "", "text": "Skipped"},
    {"text": "No id"},
    "not a dict",
    {"id": 7, "text": None, "group": 3, "window": 0},
    {"id": "a", "window": "yes"},
    {"id": ["x"], "text": 1.5, "group": True},
]
op("setBridge", {"callable": True, "variant": rows}, {"callable": True, "bool": True})
op("commandList")
op("setBridge", {"callable": True, "error": True}, {"callable": True})
op("commandList")
op(
    "setBridge",
    {"callable": True, "variant": rows},
    {"callable": True, "error": True, "text": "TypeError: x is undefined."},
)
op("runCommand", "file.open")
op(
    "setBridge",
    {"callable": True, "variant": rows},
    {"callable": True, "error": True, "text": "  Something broke...  "},
)
op("runCommand", "x")
op("setBridge", {"callable": True, "variant": rows}, {"callable": True, "bool": False})
op("runCommand", "file.open")
op("setBridge", {"callable": True, "variant": rows}, {"callable": True, "bool": True})
op("apiRegister")
op("apiRun", {"id": "file.open"})
op("apiRun", {"id": "  file.open "})
op("apiRun", {"id": "nope"})
op("apiRun", {"id": ""})
op("apiRun", {})
op("apiRun", None)
op("apiRun", {"id": None})
op("apiCommands")
op("setBridge", None, None)
op("apiRun", {"id": "file.open"})
op("apiCommands")
# Text and small state
op("windowTitle")
op("windowTitle", profile_path="C:\\profiles\\Flight.xml")
op("windowTitle", profile_path="")
op("lastSaveProblem")
op("setSave", "disk full", "")
op("lastSaveProblem")
op("saveProblem")
op("setSave", "", "no file")
op("lastSaveProblem")
op("saveProblem")
op("profilePath")
op("profilePath", profile_path="C:\\profiles\\Flight.xml")
op("isExpanded", "11111111-2222-3333-4444-555555555555", 0)
op("setExpanded", "11111111-2222-3333-4444-555555555555", 0, False)
op("isExpanded", "11111111-2222-3333-4444-555555555555", 0)
op("isExpanded", "{11111111-2222-3333-4444-555555555555}", 0)
op("isExpanded", "11111111-2222-3333-4444-555555555555", 1)
op("setExpanded", "11111111222233334444555555555555", 1, 5)
op("isExpanded", "11111111-2222-3333-4444-555555555555", 1)
op("isExpanded", "bad", 0)
op("setExpanded", "bad", 0, True)
# Recent profiles
op("recordUse", "C:\\p\\a.xml")
op("recordUse", "C:\\p\\b.xml")
op("recordUse", "C:\\p\\a.xml")
op("forget", "C:\\p\\a.xml")
op("forget", "C:\\P\\B.XML")
op("forget", "C:\\p\\zzz.xml")
op(
    "forget",
    "C:\\p\\q.xml",
    config={"global.internal.last-profile": "C:\\p\\q.xml"},
)


# Save, load and the notices
SAVE_ENV = {"files": ["C:\\p\\a.xml"]}
op("save", "file:///C:/p/a.xml", **SAVE_ENV)
op("save", "", **SAVE_ENV)
op("save", "C:\\p\\a.xml", **SAVE_ENV)
op("save", "C:\\p\\gone.xml", **SAVE_ENV)
op("save", "C:\\p\\a.xml", to_xml="incomplete", **SAVE_ENV)
op("save", "C:\\p\\a.xml", to_xml="error", **SAVE_ENV)
op("save", "C:\\p\\a.xml", to_xml="error_empty", **SAVE_ENV)
op("save", None, **SAVE_ENV)
LOAD = {"files": ["C:\\p\\a.xml", "C:\\p\\b.xml", "D:\\other\\c.xml"]}
op("loadProfileReal", "C:\\p\\a.xml", **LOAD)
op("loadProfileReal", "file:///C:/p/b.xml", **LOAD)
op("loadProfileReal", "C:\\p\\missing.xml", **LOAD)
op("loadProfileReal", "D:\\other\\c.xml", load_warnings=["Unknown action x"], **LOAD)
op(
    "loadProfileReal",
    "C:\\p\\a.xml",
    cant_send=[
        {"device_guid": A, "device_name": "Stick"},
        {"device_guid": A, "device_name": ""},
        {"device_guid": OSC, "device_name": "{" + OSC + "}"},
        {"device_guid": "", "device_name": "Live"},
        {"device_guid": "", "device_name": ""},
        {"device_guid": "{" + A.upper() + "}", "device_name": A},
    ],
    **LOAD,
)
op("loadProfileReal", "C:\\p\\a.xml", cant_send="raises", **LOAD)
op("loadProfileReal", "C:\\p\\a.xml", from_xml="error", **LOAD)
op("loadProfileReal", "C:\\p\\b.xml", from_xml="error_empty", **LOAD)
op("loadProfileReal", "C:\\p\\a.xml", **LOAD)
op("loadProfileReal", "C:\\p\\b.xml", from_xml={"C:\\p\\b.xml": "error"}, **LOAD)
op("loadProfileReal", "C:\\p\\b.xml", from_xml="error", **LOAD)
op("loadProfileReal", "C:\\p\\a.xml", **LOAD)
op("loadProfileReal", "C:\\p\\a.xml", from_xml="error", **LOAD)
op("loadRecent", "C:\\p\\a.xml", offer={"path": "x"}, **LOAD)
op("loadRecent", "C:\\p\\missing.xml", **LOAD)
op("loadRecent", "C:\\p\\a.xml", from_xml="error", **LOAD)
op("newProfile", offer={"path": "n"})
op("newProfile")
op("openLast", "C:\\p\\a.xml", offer={"path": "o"}, **LOAD)
op("openLast", "C:\\p\\a.xml", **LOAD)
op("openLast", "C:\\p\\missing.xml", **LOAD)
op("runProfile", "C:\\p\\a.xml", **LOAD)
op("runProfile", "C:\\p\\missing.xml", **LOAD)
op("loadNotes", ["a", "b"], [])
op("loadNotes", [], ["x"])
op("loadNotes", [], [])
op("loadNotes", ["a"], ["x", "y"])


def run_op(state: Any, desc: dict) -> dict:  # noqa: ANN401
    global ENV
    env = copy.deepcopy(DEFAULT_ENV)
    wanted = desc["env"].get("wanted")
    cfg = copy.deepcopy(state["config"])
    for key, value in desc["env"].items():
        if key == "config":
            cfg.update(value)
        elif key != "wanted":
            env[key] = value
    env["config"] = cfg
    ENV = env
    SET_KEYS.clear()
    fake = state["self"]
    if "profile_path" in desc["env"]:
        fake.profile._fpath = desc["env"]["profile_path"]
    if wanted is not None:
        fake._wanted_active = bool(wanted)
    LOG.clear()
    name = desc["op"]
    args = desc["args"]
    result: Any = None
    error: dict | None = None
    try:
        with mock.patch.object(os.path, "isfile", fake_isfile):
            result = dispatch(fake, state, name, args)
    except Exception as exc:  # noqa: BLE001
        error = err(exc)
    for key in SET_KEYS:
        state["config"][key] = copy.deepcopy(cfg[key])
    out = {
        **desc,
        "log": list(LOG),
        "result": result,
        "error": error,
        "state": {
            "starting": fake._starting,
            "wanted_active": fake._wanted_active,
            "autoload_held": fake._autoload_held,
            "autoload_missing": sorted(fake._autoload_missing),
            "load_problem": fake._load_problem,
            "save_failure": fake._save_failure,
            "save_problem": getattr(fake, "_save_problem", ""),
            "ui_mode": fake.ui_state.currentMode,
            "ui_device": fake.ui_state.currentDevice,
            "ui_room": fake.ui_state.currentRoom,
            "ui_tab": fake.ui_state.currentTab,
            "config": copy.deepcopy(state["config"]),
            "bridge": fake._command_list_fn is not None,
            "profile_path": fake.profile._fpath,
            "recovery_offer": fake._recovery_offer,
            "sys_path": list(SYS_PATH),
        },
    }
    return out


def dispatch(fake: Any, state: Any, name: str, args: list) -> Any:  # noqa: ANN401, C901, PLR0911, PLR0912
    if name == "activate":
        return fake.activate_gremlin(args[0])
    if name == "toggle":
        return fake.toggleActiveState()
    if name == "runStarted":
        return fake._on_run_started(*args)
    if name == "runStopped":
        return fake._on_run_stopped()
    if name == "deviceChange":
        return fake._device_change()
    if name == "setConfig":
        state["config"][args[0]] = args[1]
        ENV["config"][args[0]] = args[1]
        return None
    if name == "modeChanged":
        return fake._on_mode_changed(*args)
    if name == "selectMode":
        return fake.selectMode(*args)
    if name == "processChanged":
        return fake._active_process_changed_cb(args[0])
    if name == "highlight":
        return fake._highlight_input(event_of(args[0]))
    if name == "setRoom":
        fake.ui_state.setCurrentRoom(args[0])
        return None
    if name == "setDevice":
        fake.ui_state.setCurrentDevice(args[0])
        # a current input for the device, so the highlight can compare
        from gremlin.ui.device import InputIdentifier

        ident = InputIdentifier(uuid.UUID(args[0]), InputType.JoystickAxis, 1)
        state["keep"].append(ident)
        fake.ui_state.setCurrentInput(ident, 0)
        return None
    if name == "setTab":
        fake.ui_state.setCurrentTab(args[0])
        return None
    if name == "setBridge":
        fake._command_list_fn = None if args[0] is None else FakeJs(args[0], "list")
        fake._command_run_fn = None if args[1] is None else FakeJs(args[1], "run")
        return None
    if name == "commandList":
        return fake.command_list()
    if name == "runCommand":
        return fake.run_command_id(args[0])
    if name == "apiRegister":
        state["api"] = {}

        class Api:
            CallError = CallError

            @staticmethod
            def Arg(*a: object, **k: object) -> dict:  # noqa: N802
                return {"arg": list(a), **k}

            @staticmethod
            def register(call: str, fn: Any, **kw: Any) -> None:  # noqa: ANN401
                state["api"][call] = fn
                log(f"register:{call}:{kw.get('main_thread')}:{kw.get('summary')}")

        fake.register_api_calls(Api)
        return None
    if name == "apiRun":
        return state["api"]["command.run"](args[0])
    if name == "apiCommands":
        return state["api"]["commands"](None)
    if name == "windowTitle":
        return FakeBackend.windowTitle.fget(fake)
    if name == "lastSaveProblem":
        return fake.last_save_problem()
    if name == "saveProblem":
        return fake.saveProblem()
    if name == "setSave":
        fake._save_problem = args[0]
        fake._save_failure = args[1]
        return None
    if name == "profilePath":
        return fake.profilePath()
    if name == "isExpanded":
        return fake.isActionExpanded(*args)
    if name == "setExpanded":
        return fake.setIsActionExpanded(*args)
    if name == "recordUse":
        return fake._record_profile_use(pathlib.Path(args[0]))
    if name == "save":
        return fake.saveProfile(args[0])
    if name == "loadProfileReal":
        return fake.loadProfileReal(args[0])
    if name == "loadRecent":
        return fake.loadRecentProfile(args[0])
    if name == "newProfile":
        return fake.newProfile()
    if name == "openLast":
        return fake.openLastProfile(args[0])
    if name == "runProfile":
        return fake.run_profile(args[0])
    if name == "loadNotes":
        return backend._load_notes(args[0], args[1])
    if name == "forget":
        return fake.forgetProfile(args[0])
    raise AssertionError(name)


def main() -> None:
    ui = backend.UIState()
    ui.deviceChanged.connect(lambda: log("ui:deviceChanged"))
    ui.inputChanged.connect(lambda: log("ui:inputChanged"))
    ui.modeChanged.connect(lambda: log("ui:modeChanged"))
    ui.tabChanged.connect(lambda: log("ui:tabChanged"))
    ui.roomChanged.connect(lambda: log("ui:roomChanged"))
    signal.showNotification.connect(lambda t, x: log(f"notify:{t}:{x}"))
    signal.setInputIndex.connect(lambda i: log(f"setInputIndex:{i}"))
    fake = FakeBackend(ui)
    state: dict[str, Any] = {
        "self": fake,
        "config": copy.deepcopy(DEFAULT_ENV["config"]),
        "keep": [],
    }
    steps = [run_op(state, desc) for desc in OPS]
    OUT.write_text(
        json.dumps({"exe": EXE, "defaults": DEFAULT_ENV, "steps": steps}, indent=1),
        encoding="utf-8",
    )
    print("wrote", OUT, OUT.stat().st_size)


main()
