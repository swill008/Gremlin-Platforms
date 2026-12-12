# -*- coding: utf-8; -*-
# SPDX-License-Identifier: GPL-3.0-only
# TEMP (TMP-252): the Python face of the Rust Backend (profile, configuration, Run,
#   process monitor, recovery copies and health stay Python until the J3 switch), with
#   its _Relay and _SignalProxy: removed at J3 when the Rust app owns them.

from __future__ import annotations

import logging
import os
import sys
from collections.abc import Callable
from typing import Any

import shiboken6
from PySide6 import (
    QtCore,
    QtGui,
    QtQml,
)

import gremlin.ui.device  # noqa: F401  (registers Gremlin.Device for the pages)
import gremlin.ui.hardware_profile  # noqa: F401
import gremlin.ui.type_aliases as ta
from gremlin import (
    code_runner,
    common,
    config,
    device_helpers,
    event_handler,
    input_thread,
    mode_manager,
    process_monitor,
    profile,
    profile_recovery,
    rust_ui,
    shared_state,
    user_script,
)
from gremlin.logical_device import LogicalDevice
from gremlin.signal import (
    display_error,  # noqa: F401 - the host reports through this name; tests replace it
    signal,
)
from gremlin.types import Event, InputType
from gremlin.ui import rust_install
from gremlin.ui.ui_state import UIState

QML_IMPORT_NAME = "Gremlin.UI"
QML_IMPORT_MAJOR_VERSION = 1

_max_recent_profiles = 5


def _open_folder(folder: str) -> None:
    """Shows a folder in Explorer."""
    QtGui.QDesktopServices.openUrl(QtCore.QUrl.fromLocalFile(folder))


def _to_input(fn: Callable[..., object], *args: object) -> None:
    """Run, Stop and the toolbar mode go to the input thread as
    commands (input_thread.call, no wait); before it runs (start-up, a
    test without it), they run here."""
    if input_thread.is_running() or input_thread.is_inline():
        input_thread.call(fn, *args)
    else:
        fn(*args)


def _sync_run_highlight_hold(runner: code_runner.CodeRunner) -> None:
    """Run holds input highlighting off while it runs; Stop lets go of only
    its own hold, so Calibration, OSC Add, Listen or Record still hold
    theirs (03 S114)."""
    if runner.is_running():
        shared_state.hold_input_highlighting("run")
    else:
        shared_state.release_input_highlighting("run")


def _load_logical_device() -> list[str]:
    """Fills LogicalDevice() from its module file (D-04-LD-FILE). Gives a
    warning for the user per control that couldn't be read (AD1)."""
    from gremlin import logical_device_file

    try:
        return list(logical_device_file.load() or [])
    except Exception:
        logging.getLogger("system").exception("Could not read the Logical Device file")
        return []


def _tell_load_warnings(notes: list[tuple[str, str]]) -> None:
    """The module files' load warnings, one note per file (AD1)."""
    for title, text in notes:
        signal.showNotification.emit(title, text)


def _logical_unsaved() -> bool:
    """The Logical Device has edits its file doesn't have yet."""
    return bool(getattr(LogicalDevice(), "dirty", False))


def _load_osc_device() -> list[str]:
    """Fills OscDevice() and its server settings from OSC's module file
    (D-09-OSC-FILE). Gives a warning for the user per input that couldn't
    be read (AD1)."""
    from gremlin import osc_device_file

    try:
        osc_device_file.load()
    except Exception:
        logging.getLogger("system").exception("Could not read OSC's file")
        return []
    rows = osc_device_file._rows(None)
    return list(getattr(rows, "load_warnings", []) or [])


def _osc_unsaved() -> bool:
    """OSC's address list has edits its file doesn't have yet."""
    from gremlin.osc import OscDevice

    rows = getattr(OscDevice(), "rows", None)
    return bool(getattr(rows, "dirty", False))


def _internal_unsaved() -> bool:
    """The shared internal devices (Logical Device, OSC) have edits that
    Save writes too."""
    return _logical_unsaved() or _osc_unsaved()


def _commands_not_ready() -> Exception:
    """The control API's answer while Main.qml hasn't handed over its menu
    commands yet (13 S25)."""
    from gremlin.control_api import CallError

    return CallError("The menu commands aren't ready yet.", "not_ready")


def _switch_mode(name: str) -> None:
    """The toolbar's mode pick, on the input thread."""
    mm = mode_manager.ModeManager()
    if mm.current.name != name:
        mm.switch_to(mode_manager.Mode(name, mm.current.name))


_OWN_SIGNALS: dict[str, tuple[type, ...]] = {
    "windowTitleChanged": (),
    "profileChanged": (),
    "recentProfilesChanged": (),
    "activityChanged": (),
    "runStartHandled": (bool, str),
    "runStopHandled": (),
    "propertyChanged": (),
    "uiChanged": (),
    "quitRequested": (),
    "saveNoted": (str,),
    "lastProfileFailed": (str, str),
    "recentProfileFailed": (str, str),
    "uiScaleChanged": (),
    "restartRequested": (),
    "recoveryOfferChanged": (),
    "unsavedChanged": (),
    "healthChanged": (),
}


class _SignalProxy:
    """One signal of the Rust Backend, for Python code: `connect` and `emit`."""

    def __init__(self, backend: Any, name: str) -> None:  # noqa: ANN401
        self._backend = backend
        self._name = name
        kinds = ",".join(_QT_TYPES[t] for t in _OWN_SIGNALS[name])
        self._signature = f"{name}({kinds})"

    def connect(
        self,
        slot: Callable[..., object],
        type: QtCore.Qt.ConnectionType | None = None,  # noqa: A002
    ) -> None:
        # A connection to the Rust signal by its signature; the relay object keeps the
        # callable alive and runs it on this object's thread.
        self._backend._relay.connect_signal(self._signature, slot, type)

    def disconnect(self, slot: Callable[..., object] | None = None) -> None:
        self._backend._relay.disconnect_signal(self._signature, slot)

    def emit(self, *args: object) -> None:
        self._backend.emit_own(self._name, list(args))


_QT_TYPES = {bool: "bool", str: "QString"}


class _Relay(QtCore.QObject):
    """The Python-side slots that Python signals reach (on the main thread, queued from
    another) and the connections to the Rust Backend's signals."""

    health_poked = QtCore.Signal()

    def __init__(self, backend: Any) -> None:  # noqa: ANN401
        super().__init__()
        self._backend = backend
        self._links: list[tuple[str, Callable[..., object], Any]] = []

    def connect_signal(
        self,
        signature: str,
        slot: Callable[..., object],
        kind: QtCore.Qt.ConnectionType | None,
    ) -> None:
        obj = self._backend.object
        meta = obj.metaObject()
        index = meta.indexOfSignal(signature)
        connection = QtCore.QObject.connect(
            obj,
            QtCore.SIGNAL(signature),
            slot,
            kind if kind is not None else QtCore.Qt.ConnectionType.AutoConnection,
        )
        _ = index
        self._links.append((signature, slot, connection))

    def disconnect_signal(
        self, signature: str, slot: Callable[..., object] | None
    ) -> None:
        for link in list(self._links):
            if link[0] == signature and (slot is None or link[1] is slot):
                QtCore.QObject.disconnect(link[2])
                self._links.remove(link)

    @QtCore.Slot(str)
    def mode_changed(self, name: str) -> None:
        self._backend._call("on_mode_changed", name)

    @QtCore.Slot(bool, str)
    def run_started(self, ok: bool, error: str) -> None:
        self._backend._call("on_run_started", ok, error)

    @QtCore.Slot()
    def run_stopped(self) -> None:
        self._backend._call("on_run_stopped")

    @QtCore.Slot()
    def activity(self) -> None:
        self._backend.emit_own("activityChanged", [])

    @QtCore.Slot()
    def ui_scale(self) -> None:
        self._backend.emit_own("uiScaleChanged", [])

    @QtCore.Slot()
    def unsaved(self) -> None:
        self._backend.emit_own("unsavedChanged", [])

    @QtCore.Slot()
    def health(self) -> None:
        self._backend.emit_own("healthChanged", [])

    @QtCore.Slot()
    def device_change(self) -> None:
        self._backend._call("device_change")

    @QtCore.Slot(str)
    def process_changed(self, path: str) -> None:
        self._backend._active_process_changed_cb(path)

    @QtCore.Slot()
    def profile_changed(self) -> None:
        self._backend._profile_change_handler()

    @QtCore.Slot()
    def sync_process_monitor(self) -> None:
        self._backend._sync_process_monitor()

    @QtCore.Slot()
    def keep_recovery_copy(self) -> None:
        self._backend._keep_recovery_copy()

    def highlight(self, event: Event) -> None:
        self._backend._highlight_input(event)


@common.SingletonDecorator
class Backend:
    """The Python face of the Rust `Backend` (the context property `backend`): what
    Python owns (the profile, the configuration, the Run, the process monitor, the
    recovery copies, health) and the calls that reach the Rust object."""

    def __init__(
        self, engine: QtQml.QQmlApplicationEngine, parent: ta.OQO = None
    ) -> None:

        self.engine = engine
        self.config = config.Configuration()
        self._attach(parent)
        # One Logical Device for every profile, read from its module file
        # once, before any profile (D-04-LD-FILE, 04 S2).
        logical_warnings = _load_logical_device()
        # OSC's address list and server settings likewise (D-09-OSC-FILE).
        osc_warnings = _load_osc_device()
        # Rows those files couldn't read are said once the main window is
        # up: the timer fires when the event loop starts, after QML has
        # connected to showNotification (AD1).
        notes = self._notes(logical_warnings, osc_warnings)
        if notes:
            QtCore.QTimer.singleShot(0, lambda: _tell_load_warnings(notes))
        self.profile = profile.Profile()
        self.profile.mark_clean()
        shared_state.current_profile = self.profile
        # Read by main() after the event loop ends; set only by the quit path.
        self.restart_on_exit = False
        # The Run itself lives on the input thread (RunControl); its runner
        # is read here for the status only.
        self._run_control = code_runner.run_control()
        self.runner = self._run_control.runner
        self.process_monitor = process_monitor.ProcessMonitor()
        self.joystick_change_monitor = device_helpers.JoystickInputSignificant()
        self._recovery = profile_recovery.ProfileRecovery()

        # Connected before the monitor starts: the program in front at start
        # was missed (GL-129, 02 G21).
        self.process_monitor.process_changed.connect(self._relay.process_changed)
        # It runs only while auto-load is on (02 Q19).
        self._sync_process_monitor()
        signal.configChanged.connect(self._relay.sync_process_monitor)
        mm = mode_manager.ModeManager()
        # Emitted on the input thread: queued to the main thread.
        queued = QtCore.Qt.ConnectionType.QueuedConnection
        mm.mode_changed.connect(self._relay.mode_changed, queued)
        self._run_control.runStarted.connect(self._relay.run_started, queued)
        self._run_control.runStopped.connect(self._relay.run_stopped, queued)
        # One handler, in order: the open profile first, then its modes.
        self.profileChanged.connect(self._relay.profile_changed)
        event_handler.EventHandler().is_active.connect(self._relay.activity, queued)
        event_handler.EventListener().device_change_event.connect(
            self._relay.device_change
        )
        event_handler.EventListener().joystick_event.connect(self._relay.highlight)
        signal.uiScaleChanged.connect(self._relay.ui_scale)
        # A Logical page edit changes the "*" (04 S2: Save writes it); so does an OSC
        # page edit (D-09-OSC-FILE).
        signal.logicalDeviceModified.connect(self._relay.unsaved)
        signal.oscDeviceModified.connect(self._relay.unsaved)
        # Recovery copies of unsaved edits, kept about every minute (04 S94).
        self._recovery_timer = QtCore.QTimer(self.object)
        self._recovery_timer.setInterval(int(profile_recovery.INTERVAL_SECONDS * 1000))
        self._recovery_timer.timeout.connect(self._relay.keep_recovery_copy)
        self._recovery_timer.start()
        app = QtCore.QCoreApplication.instance()
        if app is not None:
            # A clean close: this session's copies go.
            app.aboutToQuit.connect(self._recovery.forget_session)
        # The toolbar's Health count (01 S197) follows Health's results.
        from gremlin import health

        self._relay.health_poked.connect(self._relay.health, queued)
        health.on_changed(self._relay.health_poked.emit)
        self.profileChanged.emit()

    def _notes(self, logical: list[str], osc: list[str]) -> list[tuple[str, str]]:
        """(title, text) per module file with warnings: one note each."""
        return [(a, b) for a, b in self._call("load_notes", logical, osc)]  # type: ignore[attr-defined, misc]

    def release(self) -> None:
        """Stops answering the global signals and ticking (a Backend a test made)."""
        import contextlib
        import warnings

        with contextlib.suppress(RuntimeError, AttributeError):
            self._recovery_timer.stop()
        listener = event_handler.EventListener()
        control = self._run_control
        relay = self._relay
        with warnings.catch_warnings():
            # PySide warns, as well as raising, when a slot was not connected.
            warnings.simplefilter("ignore", RuntimeWarning)
            for sig_of, slot in (
                (lambda: listener.device_change_event, relay.device_change),
                (lambda: listener.joystick_event, relay.highlight),
                (lambda: control.runStarted, relay.run_started),
                (lambda: control.runStopped, relay.run_stopped),
                (lambda: mode_manager.ModeManager().mode_changed, relay.mode_changed),
                (lambda: self.process_monitor.process_changed, relay.process_changed),
                (lambda: signal.configChanged, relay.sync_process_monitor),
                (lambda: signal.uiScaleChanged, relay.ui_scale),
                (lambda: signal.logicalDeviceModified, relay.unsaved),
                (lambda: signal.oscDeviceModified, relay.unsaved),
                (lambda: event_handler.EventHandler().is_active, relay.activity),
            ):
                with contextlib.suppress(RuntimeError, TypeError, AttributeError):
                    sig_of().disconnect(slot)
        with contextlib.suppress(Exception):
            self._wanted_active = False
        shared_state.release_input_highlighting("run")

    def _attach(self, parent: ta.OQO = None) -> None:
        """The Rust Backend object, its host and its signals (what a test that
        stands in the Run and the profile makes without the program's start-up)."""
        from gremlin.ui import backend_host, device_models, rust_objects

        self.ui_state = UIState()
        self._host = backend_host.BackendHost(self)
        device_models.install()
        module = rust_ui.load()
        ui_address = int(shiboken6.getCppPointer(self.ui_state.object)[0])
        self.object = rust_objects.wrap(
            lambda owner: module.new_backend(self._host, ui_address, owner), parent
        )
        self._module = module
        self._relay = _Relay(self)
        for name in _OWN_SIGNALS:
            setattr(self, name, _SignalProxy(self, name))

    # ---- calls into the Rust object ----

    def _call(self, name: str, *args: object) -> object:
        """`Backend.call(name, args)`: the answer, or the exception the call raised."""
        import json

        answer = QtCore.QMetaObject.invokeMethod(
            self.object,
            "call",
            QtCore.Qt.ConnectionType.DirectConnection,
            QtCore.Q_RETURN_ARG(str),
            QtCore.Q_ARG(str, name),
            QtCore.Q_ARG(str, json.dumps(list(args), default=str)),
        )
        reply = json.loads(str(answer))
        if "error" in reply:
            raised = self._module.backend_last_error()
            if raised is not None:
                raise raised
            error = reply["error"]
            if error["class"] == "CallError":
                from gremlin.control_api import CallError

                raise CallError(error["message"], error.get("code") or "failed")
            raise RuntimeError(error["message"])
        return reply["ok"]

    def _invoke(self, name: str, *args: object) -> None:
        """A slot with no answer."""
        QtCore.QMetaObject.invokeMethod(
            self.object,
            name,
            QtCore.Qt.ConnectionType.DirectConnection,
            *[QtCore.Q_ARG(type(a), a) for a in args],
        )

    def _invoke_bool(self, name: str, *args: object) -> bool:
        return bool(
            QtCore.QMetaObject.invokeMethod(
                self.object,
                name,
                QtCore.Qt.ConnectionType.DirectConnection,
                QtCore.Q_RETURN_ARG(bool),
                *[QtCore.Q_ARG(type(a), a) for a in args],
            )
        )

    def _invoke_text(self, name: str) -> str:
        return str(
            QtCore.QMetaObject.invokeMethod(
                self.object,
                name,
                QtCore.Qt.ConnectionType.DirectConnection,
                QtCore.Q_RETURN_ARG(str),
            )
        )

    def emit_own(self, name: str, args: list[object]) -> None:
        """Sends one of the Rust Backend's signals now (the arguments as text)."""
        if not shiboken6.isValid(self.object):  # deleted: nobody to tell
            return
        kinds = _OWN_SIGNALS[name]
        values: list[object] = []
        for kind, value in zip(kinds, args, strict=False):
            values.append(value in ("True", True) if kind is bool else str(value))
        QtCore.QMetaObject.invokeMethod(
            self.object,
            name,
            QtCore.Qt.ConnectionType.DirectConnection,
            *[QtCore.Q_ARG(k, v) for k, v in zip(kinds, values, strict=True)],
        )

    # ---- what Python handles ----

    def _highlight_input(self, event: Event) -> None:
        self._host.event = event
        self._call(
            "highlight_input",
            str(event.device_guid),
            InputType.to_string(event.event_type)
            if getattr(event, "event_type", None) is not None
            else "axis",
            getattr(event, "identifier", 0)
            if isinstance(getattr(event, "identifier", 0), int)
            else 0,
            bool(getattr(event, "synthetic", False)),
        )

    def _profile_change_handler(self) -> None:
        # The open profile is set first: the start mode is worked out from
        # it, not from the profile open before (04 S52, GL-053).
        shared_state.current_profile = self.profile
        # The Logical Device and OSC stay as they are: each one list from
        # its own file, loaded at start, for every profile (D-04-LD-FILE,
        # D-09-OSC-FILE).
        user_script.forget_other_scripts(self.profile.scripts.scripts)
        mm = mode_manager.ModeManager()
        # reset() sets the stack on the input thread; current may still be the
        # old mode here, so use the start mode it returns.
        self.ui_state.setCurrentMode(mm.reset())
        self.windowTitleChanged.emit()
        signal.profileChanged.emit()
        # The Scripts page's Rust models show the new profile's scripts.
        rust_install.scripts_changed()

    def _on_mode_changed(self, name: str) -> None:
        self._call("on_mode_changed", name)

    def _on_run_started(self, ok: bool, error: str) -> None:
        self._call("on_run_started", ok, error)

    def _on_run_stopped(self) -> None:
        self._call("on_run_stopped")

    def _device_change(self) -> None:
        self._call("device_change")

    def _sync_process_monitor(self) -> None:
        """Watches the program in front only while auto-load is on."""
        if self.config.value("profile", "automation", "enable-auto-loading"):
            self.process_monitor.start()
        else:
            self.process_monitor.stop()

    def _active_process_changed_cb(self, path: str) -> None:
        self._call("active_process_changed", path)

    def _keep_recovery_copy(self) -> None:
        try:
            self._recovery.tick(self.profile)
        except Exception:
            logging.getLogger("system").exception("Keeping the recovery copy")

    def _restore_recovery(self, fpath: str) -> bool:
        """Restore: the open profile (fpath, "" for Untitled) becomes its
        recovery copy, unsaved."""
        path = fpath or None
        current = self.profile.fpath
        key = profile_recovery.profile_key
        if key(current) != key(path) and (
            path is not None or self.profile.has_unsaved_changes()
        ):
            return False
        restored = self._recovery.restore(path, self.profile)
        if restored is None:
            signal.showNotification.emit(
                "Unsaved Edits Found", "The unsaved edits could not be read."
            )
            return False
        self.activate_gremlin(False)
        self.profile = restored
        if path:
            folder = os.path.dirname(str(path))
            if folder not in sys.path:
                sys.path.insert(0, folder)
        self.profileChanged.emit()
        self.windowTitleChanged.emit()
        self.propertyChanged.emit()
        signal.reloadCurrentInputItem.emit()
        return True

    def _discard_logical_device(self) -> None:
        """Discard on the save-changes question: the Logical Device's edits
        go with the profile's, read again from its file (D-04-LD-FILE)."""
        if not _logical_unsaved():
            return
        _tell_load_warnings(self._notes(_load_logical_device(), []))
        signal.logicalDeviceReloaded.emit()
        signal.logicalDeviceModified.emit()

    def _discard_osc_device(self) -> None:
        """Discard on the save-changes question: OSC's address edits go
        with the profile's, read again from OSC's file (D-09-OSC-FILE)."""
        if not _osc_unsaved():
            return
        _tell_load_warnings(self._notes([], _load_osc_device()))
        signal.oscDeviceReloaded.emit()
        signal.oscDeviceModified.emit()

    def minimize(self) -> None:
        root_window = self.engine.rootObjects()[0]
        root_window.setVisibility(QtGui.QWindow.Visibility.Minimized)

    # ---- the Run ----

    def activate_gremlin(self, activate: bool) -> None:
        self._call("activate_gremlin", activate)

    def run_profile(self, fpath: str) -> bool:
        return bool(self._call("run_profile", fpath))

    def openLastProfile(self, fpath: str) -> None:  # noqa: N802
        self._call("open_last_profile", fpath)

    def toggleActiveState(self) -> None:  # noqa: N802
        self._call("toggle_active_state")

    # ---- menu commands ----

    def setCommandBridge(self, list_fn: object, run_fn: object) -> None:  # noqa: N802
        QtCore.QMetaObject.invokeMethod(
            self.object,
            "setCommandBridge",
            QtCore.Qt.ConnectionType.DirectConnection,
            QtCore.Q_ARG("QVariant", list_fn),
            QtCore.Q_ARG("QVariant", run_fn),
        )

    def command_list(self) -> list[dict]:
        """The main window's menu commands: [{"id", "text", "group",
        "window"}] in menu order. Before Main.qml is up: CallError not_ready
        (13 S25). Main thread only."""
        return list(self._call("command_list"))  # type: ignore[call-overload]

    def run_command_id(self, command_id: str) -> bool:
        """Runs a main window menu command by its id (main_commands.js)."""
        return bool(self._call("run_command_id", command_id))

    def register_api_calls(self, control_api: object) -> None:
        """The control API's command calls (claude/plans/control-api-contract.md):
        "commands" and "command.run" {id}."""
        register = getattr(control_api, "register")
        arg = getattr(control_api, "Arg")
        register(
            "commands",
            lambda args: self.command_list(),
            main_thread=True,
            summary="The main window's menu commands: id, text and group.",
        )
        register(
            "command.run",
            lambda args: self._call("api_command_run", args),
            main_thread=True,
            summary="Runs a main window menu command by its id, as the menus do.",
            args={
                "id": arg(
                    "str",
                    required=True,
                    help="The menu command id, from 'commands'.",
                ),
            },
        )

    def last_load_problem(self) -> str:
        """Why the last profile load failed ("" if it didn't), for the
        control API's profile.load answer."""
        return str(self._state()["load_problem"] or "")

    def last_save_problem(self) -> str:
        """Why the last saveProfile returned False ("" if it saved)."""
        return str(self._state()["last_save_problem"] or "")

    def _state(self) -> dict:
        return dict(self._call("state"))  # type: ignore[call-overload]

    # ---- state the tests and Python code read and set ----

    @property
    def _wanted_active(self) -> bool:
        return bool(self._state()["wanted_active"])

    @_wanted_active.setter
    def _wanted_active(self, value: bool) -> None:
        self._call("set_state", {"wanted_active": bool(value)})

    @property
    def _starting(self) -> bool:
        return bool(self._state()["starting"])

    @property
    def _load_problem(self) -> str:
        return str(self._state()["load_problem"])

    @_load_problem.setter
    def _load_problem(self, value: str) -> None:
        self._call("set_state", {"load_problem": str(value)})

    @property
    def _save_failure(self) -> str:
        return str(self._state()["save_failure"])

    @property
    def _autoload_held(self) -> str | None:
        return self._state()["autoload_held"]  # type: ignore[no-any-return]

    @property
    def _autoload_missing(self) -> set[str]:
        return set(self._state()["autoload_missing"])

    @property
    def _recovery_offer(self) -> dict | None:
        return self._state()["recovery_offer"]  # type: ignore[no-any-return]

    # ---- properties ----

    def _property(self, name: str) -> Any:  # noqa: ANN401
        return self.object.property(name)

    @property
    def uiState(self) -> QtCore.QObject:  # noqa: N802
        return self.ui_state.object

    @property
    def gremlinVersion(self) -> str:  # noqa: N802
        return str(self._property("gremlinVersion"))

    @property
    def gremlinPaused(self) -> bool:  # noqa: N802
        return bool(self._property("gremlinPaused"))

    @property
    def gremlinActive(self) -> bool:  # noqa: N802
        return bool(self._property("gremlinActive"))

    @property
    def gremlinStarting(self) -> bool:  # noqa: N802
        return bool(self._property("gremlinStarting"))

    @property
    def useDarkMode(self) -> bool:  # noqa: N802
        return bool(self._property("useDarkMode"))

    @property
    def healthBrokenCount(self) -> int:  # noqa: N802
        return int(self._property("healthBrokenCount"))

    @property
    def uiScale(self) -> int:  # noqa: N802
        return int(self._property("uiScale"))

    @property
    def recentProfiles(self) -> list[str]:  # noqa: N802
        return list(self._property("recentProfiles"))

    @property
    def profileContainsUnsavedChanges(self) -> bool:  # noqa: N802
        return bool(self._property("profileContainsUnsavedChanges"))

    @property
    def profileLooksUnsaved(self) -> bool:  # noqa: N802
        return bool(self._property("profileLooksUnsaved"))

    @property
    def currentMode(self) -> str:  # noqa: N802
        return str(self._property("currentMode"))

    @property
    def windowTitle(self) -> str:  # noqa: N802
        return str(self._property("windowTitle"))

    # ---- slots ----

    def selectMode(self, mode_name: str) -> None:  # noqa: N802
        self._call("select_mode", mode_name)

    def openProgramFolder(self) -> None:  # noqa: N802
        self._invoke("openProgramFolder")

    def openDataFolder(self) -> None:  # noqa: N802
        self._invoke("openDataFolder")

    def requestRestart(self) -> None:  # noqa: N802
        self._invoke("requestRestart")

    def setRestartOnExit(self, restart: bool) -> None:  # noqa: N802
        self._invoke("setRestartOnExit", bool(restart))

    def emitConfigChanged(self) -> None:  # noqa: N802
        self._invoke("emitConfigChanged")

    def pauseInputHighlighting(self, holder: str) -> None:  # noqa: N802
        self._invoke("pauseInputHighlighting", holder)

    def resumeInputHighlighting(self, holder: str) -> None:  # noqa: N802
        self._invoke("resumeInputHighlighting", holder)

    def isActionExpanded(self, uuid_str: str, index: int) -> bool:  # noqa: N802
        return bool(self._call("is_action_expanded", uuid_str, index))

    def setIsActionExpanded(  # noqa: N802
        self, uuid_str: str, index: int, is_expanded: bool
    ) -> None:
        self._call("set_is_action_expanded", uuid_str, index, bool(is_expanded))

    def takeRecoveryOffer(self) -> dict:  # noqa: N802
        offer = self._state()["recovery_offer"]
        self._call("set_recovery_offer", None)
        return dict(offer) if offer else {}

    def restoreRecovery(self, fpath: str) -> bool:  # noqa: N802
        return self._invoke_bool("restoreRecovery", fpath)

    def discardLogicalDevice(self) -> None:  # noqa: N802
        self._invoke("discardLogicalDevice")

    def discardOscDevice(self) -> None:  # noqa: N802
        self._invoke("discardOscDevice")

    def discardDeviceBindingsLayouts(self) -> None:  # noqa: N802
        self._invoke("discardDeviceBindingsLayouts")

    def discardRecovery(self, fpath: str) -> None:  # noqa: N802
        self._invoke("discardRecovery", fpath)

    def newProfile(self) -> None:  # noqa: N802
        self._call("new_profile")

    def unfinishedActions(self) -> list[str]:  # noqa: N802
        import json

        return list(json.loads(self._host.unfinished_actions()))

    def saveProfile(self, qml_url: str) -> bool:  # noqa: N802
        return self._invoke_bool("saveProfile", qml_url)

    def saveProblem(self) -> str:  # noqa: N802
        return self._invoke_text("saveProblem")

    def noteSave(self, text: str) -> None:  # noqa: N802
        self._invoke("noteSave", text)

    def profilesFolderUrl(self) -> str:  # noqa: N802
        return self._invoke_text("profilesFolderUrl")

    def scriptsFolderUrl(self) -> str:  # noqa: N802
        return self._invoke_text("scriptsFolderUrl")

    def profilePath(self) -> str:  # noqa: N802
        return self._invoke_text("profilePath")

    def loadRecentProfile(self, fpath: str) -> None:  # noqa: N802
        self._call("load_recent_profile", fpath)

    def loadProfile(self, fpath: str) -> None:  # noqa: N802
        self._call("load_profile", fpath)

    def forgetProfile(self, fpath: str) -> None:  # noqa: N802
        self._call("forget_profile", fpath)

    def _record_profile_use(self, path: object) -> None:
        self._call("record_profile_use", str(path))

    def _read_profile(self, fpath: str) -> None:
        self._call("read_profile", fpath)

    def _load_profile(self, fpath: str, report: bool = True) -> bool:
        return bool(self._call("load_profile_file", fpath, report))

    def _command_bridge(self) -> bool:
        return bool(self._call("command_bridge"))

    def __getattr__(self, name: str) -> Any:  # noqa: ANN401
        # What the QObject has (property, findChildren, deleteLater, ...).
        if name in ("object", "__setstate__"):
            raise AttributeError(name)
        return getattr(self.object, name)

