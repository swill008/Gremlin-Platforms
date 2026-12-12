# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only
# TEMP (TMP-1): removed at J3 (the switch); hybrid-only, whole file

"""Feeds the Rust UI module's models (Rust port stage H): the What's New
model, the Xbox Setup backend, the Options rows' backend, the Calibration
window's backend, the Reset Devices window's backend, the Drivers window's
backend, the HidHide window's backend, the History window's backend, the
Screen Saver Mode window's backend, the Search window's backend, the Health
window's backend, the Auto Mapping Tool's lists, the Scripts page's backend,
the pages' edit lock, the Update model and the Device Library model with its
backend.

vJoy Viewer's backend and the Update model.
UI code: it reads the option modules.
The loader itself is gremlin/rust_ui.py (core)."""

from __future__ import annotations

import contextlib
import logging
import types
import typing
import uuid
import weakref
from collections.abc import Callable
from pathlib import Path
from typing import TYPE_CHECKING, Any, cast

from PySide6 import QtCore, QtQml

from gremlin import rust_ui

# ---- Defaults for every page (one owner) ------------------------------------

# Before the port each Python model worked wherever its QML loaded. The Rust
# models need their Python backend installed first, so every page that loads
# without the app's start-up code (tests, smoke scripts, a second Backend)
# gets the same: install_defaults() installs, once, each backend that nobody
# has installed yet. The app's own explicit installs replace the defaults.
_installed: set[str] = set()
_default_installs: list[Callable[[], None]] = []


def _default_install(fn: Callable[..., Any]) -> Callable[..., Any]:
    """Marks an install_* function as done when it has run (with any backend,
    a test's fake too) and lists it for install_defaults(); the signature is
    kept."""
    import functools

    @functools.wraps(fn)
    def run(*args: Any, **kwargs: Any) -> Any:  # noqa: ANN401
        result = fn(*args, **kwargs)
        _installed.add(fn.__name__)
        return result

    _default_installs.append(run)
    return run


# The order the app has always installed them in.
_DEFAULT_ORDER = (
    "install_xbox_setup", "install_calibration", "install_reset_devices",
    "install_drivers", "install_hidhide", "install_history", "install_device_map",
    "install_modules",
    "install_edit_lock", "install_hardware_layout", "install_logical_layout",
    "install_screen_saver", "install_search", "install_health",
    "install_auto_mapping_tool", "install_scripts", "install_live_log",
    "install_xbox", "install_device_pack", "install_osc_monitor",
    "install_osc_card", "install_osc_info", "install_osc_server",
    "install_osc_companion", "install_osc_feedback", "install_viewer",
    "install_keyboard", "install_osc_layout", "install_sensitivity_window",
    "install_tools", "install_window_placement",
    "install_memory_release", "install_window_trace",
    "install_input_listener",
)


def installed() -> frozenset[str]:
    """Names of the install_* functions that have run in this process."""
    return frozenset(_installed)


def install_defaults() -> None:
    """Installs, with its own backend, every Rust page backend not yet
    installed (a fake a test installed first is kept); the models of the
    Options rows are installed by importing their option modules. Safe to
    call again: it only installs what is missing."""
    by_name = {fn.__wrapped__.__name__: fn for fn in _default_installs}  # type: ignore[attr-defined]
    for name in _DEFAULT_ORDER:
        if name not in _installed:
            by_name[name]()


if TYPE_CHECKING:
    from gremlin.profile import Draft, InputItem, Profile

_xbox_connected = False
_options_connected = False


def new_whats_new_model(parent: QtCore.QObject | None = None) -> QtCore.QObject:
    """The "Updated" banner and What's New window's model, `whatsNew` in QML
    (01 S183). Reads the last-run version, so it is made before UpdateModel,
    which records the running one (01 S121)."""
    import logging

    from gremlin import util
    from gremlin.config import Configuration

    try:
        last = Configuration().value("global", "internal", "last-run-version")
        last = str(last or "")
    except Exception:
        logging.getLogger("system").exception("What's New: start check failed")
        last = ""
    address = rust_ui.load().new_whats_new_model(
        util.get_code_version(), last, str(util.resource_path("release-notes"))
    )
    return rust_ui.wrap(address, parent)


def new_update_model(parent: QtCore.QObject | None = None) -> QtCore.QObject:
    """The Update window's model, `updater` in QML (01 S115-S118). Installs
    Python's side first (settings, HTTP, starting the installer: update_model.
    UpdateBackend). Made after the What's New model, which reads the last-run
    version before the update model records the running one (01 S121)."""
    from gremlin.ui import update_model

    module = rust_ui.load()
    module.set_update_backend(update_model.UpdateBackend())
    return rust_ui.wrap(module.new_update_model(), parent)


@_default_install
def install_xbox_setup() -> None:
    """Connects the Rust XboxSetupModel (Xbox Setup window, 06) to the output
    module: the pad count, applying it and the bindings a lower count leaves
    behind, and the hub's xboxPadsChanged. The app does it at start-up, before
    any QML loads; installing again replaces the first."""
    from gremlin.modules import output
    from gremlin.signal import signal

    module = rust_ui.load()
    module.set_xbox_backend(
        lambda: int(output.xbox_pad_count()),
        lambda n: output.set_xbox_pad_count(int(n)),
        lambda pads: list(output.xbox_bindings_on_pads(pads)),
    )
    global _xbox_connected
    if not _xbox_connected:
        signal.xboxPadsChanged.connect(module.xbox_pads_changed)
        _xbox_connected = True


class _OptionBackend:
    """The Options window's small setting rows (01), as the Rust models
    (UiScaleModel, WindowsScaleModel, HighlightSpeedModel, LogLevelModel) use
    them: one object whose methods read and write Python's Configuration and
    apply a log level. The Rust models hold the rules; the settings stay here
    while Configuration is Python's."""

    @staticmethod
    def ui_scale() -> int:
        from gremlin.ui import ui_scale_option

        return ui_scale_option.saved_scale()

    @staticmethod
    def set_ui_scale(value: int) -> None:
        from gremlin.ui import ui_scale_option

        ui_scale_option.set_scale(value)

    @staticmethod
    def windows_scaling_active() -> bool:
        from gremlin.ui import ui_scale_option

        return ui_scale_option.windows_scaling_active()

    @staticmethod
    def windows_scale_disabled() -> bool:
        from gremlin.ui import windows_scale_option

        return windows_scale_option.saved_disabled()

    @staticmethod
    def set_windows_scale_disabled(value: bool) -> None:
        from gremlin.ui import windows_scale_option

        windows_scale_option.set_disabled(value)

    @staticmethod
    def highlight_speed() -> str:
        from gremlin.ui import highlight_option

        return highlight_option.saved_speed()

    @staticmethod
    def set_highlight_speed(value: str) -> None:
        from gremlin.ui import highlight_option

        highlight_option.set_speed(value)

    @staticmethod
    def log_level() -> str:
        from gremlin.ui import log_option

        return log_option.saved_level()

    @staticmethod
    def set_log_level(value: str) -> None:
        from gremlin.ui import log_option

        log_option.set_level(value)


def install_option_models() -> None:
    """Connects the Rust option models to the settings and to the UI scale
    signal (log_option connects the log level notifier to options_changed).
    Importing the option modules does it (before any QML loads), the app too;
    installing again is a no-op. A missing module is left to the app's
    start-up check."""
    global _options_connected
    if _options_connected:
        return
    import logging

    from gremlin.signal import signal

    try:
        module = rust_ui.load()
    except rust_ui.RustUiError:
        logging.getLogger("system").exception("Rust UI module not loaded")
        return
    module.set_option_backend(_OptionBackend())
    signal.uiScaleChanged.connect(module.options_changed)
    _options_connected = True
    install_options_window()  # H7: the Options window's list models


# ---- Options window list models (H7, 01) ------------------------------------

_options_window_connected = False


def install_options_window() -> None:
    """Connects the Rust Options window models (ConfigSectionModel,
    ConfigGroupModel, ConfigEntryModel, ActionSequenceOrdering,
    ProfileAutoLoadingModel, TTSVoiceSelectionModel, ProcessListModel) to the
    settings, the option registry, the voices and the process list
    (gremlin.ui.option.OptionsWindowBackend). install_option_models() calls it;
    installing again is a no-op."""
    global _options_window_connected
    if _options_window_connected:
        return
    from gremlin.ui import option

    rust_ui.load().set_options_window_backend(option.OptionsWindowBackend())
    _options_window_connected = True


def options_changed() -> None:
    """Python changed an option elsewhere (the log level notifier): the live
    Rust option models re-read it. Nothing before the models are installed."""
    module = rust_ui.loaded()
    if _options_connected and module is not None:
        module.options_changed()


# ---- Calibration window (H5, 03) -------------------------------------------

_calibration_connected = False


class _CalibrationBackend:
    """The module files' side of the Calibration window, as the Rust models
    (AxisCalibration, CalibrationModuleModel) use it. The rules (the limits,
    capture, Undo, what may be saved) are Rust's (native/crates/ui
    calibration.rs); which sticks there are, the saved curves and the write
    to the module file (one History entry) stay Python's module store."""

    @staticmethod
    def modules() -> list[tuple[str, str, str, str, str, bool]]:
        from gremlin.modules.calibration import _source_modules

        return [
            (
                row["name"], row["slug"], row["key"], row["guid"],
                str(row["path"] or ""), bool(row["rebind"]),
            )
            for row in _source_modules()
        ]

    @staticmethod
    def device_id_key(name: str, guid: str) -> str:
        from gremlin.modules import store

        return store.id_key(name, guid)

    @staticmethod
    def open(slug: str) -> tuple[str, list[tuple[int, str]]] | None:
        """The stick of the row picked by slug, None when there is no such
        row or its stick is not connected."""
        import uuid

        from gremlin import common
        from gremlin.modules import hardware
        from gremlin.modules.calibration import module_for_slug
        from gremlin.types import InputType

        row = module_for_slug(slug)
        if row is None:
            return None
        try:
            guid = uuid.UUID(str(row["guid"]))
            device = hardware.device_info(str(row["guid"]))
        except Exception:
            return None
        if device is None:
            return None
        axes = [
            (
                int(device.axis_map[i].axis_index),
                common.input_to_ui_string(
                    InputType.JoystickAxis, device.axis_map[i].axis_index
                ),
            )
            for i in range(device.axis_count)
        ]
        return (str(guid), axes)

    @staticmethod
    def claimed_axes(slug: str) -> list[int] | None:
        """The axes the module file claims; None when not known."""
        from pathlib import Path

        from gremlin.modules import store
        from gremlin.modules.calibration import module_for_slug
        from gremlin.modules.claim import read_claim

        row = module_for_slug(slug)
        if not row or not row.get("path"):
            return None
        try:
            doc = store.read_path(Path(str(row["path"])))
        except Exception:
            return None
        return sorted(int(a) for a in read_claim(doc)["axes"])

    @staticmethod
    def saved_curve(
        slug: str, guid: str, axis_id: int
    ) -> tuple[int, int, int, int, bool]:
        import uuid

        from gremlin.modules.calibration import values_for_module

        low, center_low, center_high, high, with_center = values_for_module(
            slug, uuid.UUID(guid), axis_id
        )
        return (int(low), int(center_low), int(center_high), int(high),
                bool(with_center))

    @staticmethod
    def write_axes(
        slug: str, axes: list[tuple[int, int, int, int, int, bool]]
    ) -> bool:
        from gremlin.modules.calibration import write_axes

        return write_axes(
            slug, {a[0]: (a[1], a[2], a[3], a[4], a[5]) for a in axes}
        )

    @staticmethod
    def reload_calibration(guid: str, axis_id: int) -> None:
        import dill
        from gremlin import event_handler

        event_handler.EventListener().reload_calibration(
            dill.GUID.from_str(guid), int(axis_id)
        )

    @staticmethod
    def module_file_path(slug: str) -> str:
        from gremlin.modules.calibration import module_for_slug

        row = module_for_slug(slug)
        return str(row.get("path") or "") if row else ""

    @staticmethod
    def log(message: str) -> None:
        from gremlin.ui.hardware_profile import persist_log

        persist_log(message)


def _calibration_axis_event(event: object) -> None:
    """A joystick event reaches the Calibration models: hardware axes only
    (program-made events, such as refresh axes, are no movement of the stick,
    GL-244)."""
    from gremlin.types import InputType

    if getattr(event, "synthetic", False):
        return
    if getattr(event, "event_type", None) != InputType.JoystickAxis:
        return
    raw = getattr(event, "raw_value", None)
    module = rust_ui.loaded()
    if raw is None or module is None:
        return
    module.calibration_axis_event(
        str(event.device_guid), int(event.identifier), int(raw)  # type: ignore[attr-defined]
    )


@_default_install
def install_calibration() -> None:
    """Connects the Rust AxisCalibration and CalibrationModuleModel (the
    Calibration window, 03) to the module files and to the event handler's
    joystick and device-change signals. The app does it at start-up, before
    any QML loads; installing again replaces the backend."""
    from gremlin import event_handler

    module = rust_ui.load()
    module.set_calibration_backend(_CalibrationBackend())
    global _calibration_connected
    if not _calibration_connected:
        listener = event_handler.EventListener()
        listener.joystick_event.connect(_calibration_axis_event)
        listener.device_change_event.connect(module.calibration_devices_changed)
        _calibration_connected = True


# ---- Reset Devices window (H6, 02) -----------------------------------------

_reset_devices_connected = False

_DeviceTuple = tuple[str, list[str], str, str, int, int, bool, bool]


def _profile_device_names() -> list[str]:
    """Names of the devices the open profile has actions on."""
    import logging

    try:
        from gremlin import shared_state

        profile = shared_state.current_profile
    except Exception:
        return []
    if profile is None:
        return []
    names: list[str] = []
    try:
        known = profile.device_database.devices
        for dev_id, items in profile.inputs.items():
            if not any(getattr(i, "action_sequences", None) for i in items):
                continue
            info = known.get(dev_id)
            if info is not None and info.name:
                names.append(str(info.name))
        from gremlin.device_initialization import joystick_devices

        used = set(profile.inputs)
        for dev in joystick_devices():
            if getattr(dev, "device_guid", None) in used and dev.name:
                names.append(str(dev.name))
    except Exception:
        logging.getLogger("system").exception(
            "Reset Devices: profile devices not read"
        )
    return names


def _device_tuple(d: object) -> _DeviceTuple:
    return (
        d.usb_id, list(d.hid_ids), d.name, d.windows_name,  # type: ignore[attr-defined]
        int(d.vid), int(d.pid), bool(d.hidden), bool(d.in_profile),  # type: ignore[attr-defined]
    )


def _reset_device(t: _DeviceTuple) -> object:
    from gremlin import device_reset

    usb_id, hid_ids, name, windows_name, vid, pid, hidden, in_profile = t
    return device_reset.ResetDevice(
        usb_id=usb_id, hid_ids=list(hid_ids), name=name,
        windows_name=windows_name, vid=vid, pid=pid, hidden=hidden,
        in_profile=in_profile,
    )


class _ResetDevicesBackend:
    """The device work behind the Reset Devices window (02), as the Rust
    ResetDevicesModel uses it. The window's rules (rows, ticks, the live list,
    results) are Rust's (native/crates/ui reset_devices.rs); listing the USB
    game controllers, the elevated pnputil restart with its bounded waits, the
    running games and the log, trace and expected.json lines stay Python's
    (gremlin.device_reset, gremlin.device_reset_log)."""

    @staticmethod
    def list_devices(hidden: list[str], names: dict[str, str]) -> list[_DeviceTuple]:
        from gremlin import device_reset

        found = device_reset.list_devices(
            hidden, _profile_device_names(), gremlin_names=names
        )
        return [_device_tuple(d) for d in found]

    @staticmethod
    def running_games(games: list[str]) -> list[str]:
        from gremlin import device_reset

        return list(device_reset.running_listed_games(games))

    @staticmethod
    def reset(
        devices: list[_DeviceTuple],
    ) -> list[tuple[str, str, str, float | None]]:
        """Resets the devices (blocks, off the UI thread) and records the
        results; raises when the reset itself fails. Not logging is no failure."""
        import logging

        from gremlin import device_reset

        chosen = [_reset_device(t) for t in devices]
        done = device_reset.reset(chosen)  # type: ignore[arg-type]
        # system.log, Trace HIDHIDE lines and expected.json.
        try:
            from gremlin import device_reset_log

            device_reset_log.report(done, chosen)
        except Exception:
            logging.getLogger("system").exception("Reset Devices: not logged")
        return [(r.usb_id, r.text, r.outcome, r.back_after) for r in done]

    @staticmethod
    def report_back(device: _DeviceTuple) -> None:
        """RW3 (02 S144): one system.log line for a device that came back."""
        import logging

        try:
            from gremlin import device_reset_log

            device_reset_log.report_back(_reset_device(device))
        except Exception:
            logging.getLogger("system").exception("Reset Devices: not logged")


@_default_install
def install_reset_devices() -> None:
    """Connects the Rust ResetDevicesModel (the Reset Devices window, 02) to
    the device work and to the event handler's device-change signal. The app
    does it at start-up, before any QML loads; installing again replaces the
    backend."""
    from gremlin import event_handler

    module = rust_ui.load()
    module.set_reset_devices_backend(_ResetDevicesBackend())
    global _reset_devices_connected
    if not _reset_devices_connected:
        listener = event_handler.EventListener()
        listener.device_change_event.connect(module.reset_devices_changed)
        _reset_devices_connected = True


# ---- Drivers window (H8, 06 S185-S188) -----------------------------------------


class _DriversBackend:
    """What the Rust DriversModel (Tools > Drivers) needs from Python. The
    window's rules (rows, ticks, the vJoy layout, the plan, the prompts, the
    run and the HidHide update) are Rust's (native/crates/ui drivers_window.rs
    over gremlin_helper::drivers); the installed versions come from the
    helper's own registry rule through gremlin_ui.driver_installed_version.
    Python keeps what needs Python-only state: the elevated launch of Gremlin
    Device Helper (device_disable: its process handle and Refused error), the
    vJoyConfig reads (driver_jobs' command runner and its test guard), the
    Windows restart, and the folders (the frozen program's, the temp one, the
    data one with vjoy_lost.json)."""

    @staticmethod
    def installed_versions() -> list[tuple[str, str]]:
        from gremlin import drivers

        module = rust_ui.load()
        return [(key, module.driver_installed_version(key)) for key in drivers.DRIVERS]

    @staticmethod
    def app_dir() -> str | None:
        from gremlin import drivers

        app = drivers.app_dir()
        return str(app) if app else None

    @staticmethod
    def temp_dir() -> str:
        import tempfile

        return tempfile.gettempdir()

    @staticmethod
    def lost_path() -> str:
        from gremlin import drivers

        return str(drivers.lost_path())

    @staticmethod
    def vjoy_devices() -> list[tuple[int, list[str], int, int]]:
        from gremlin import driver_jobs

        found = driver_jobs.current_vjoy_devices(driver_jobs.real_runner)
        return [(d.id, list(d.axes), d.buttons, d.hats) for d in found]

    @staticmethod
    def busy_ids() -> list[int]:
        """Ids vJoyConfig reports as held by another program (06 S185)."""
        from gremlin import driver_jobs

        return driver_jobs.busy_vjoy_devices(driver_jobs.real_runner)

    @staticmethod
    def launch(file: str, params: str) -> object:
        """The helper started elevated; raises device_disable.Refused when the
        administrator prompt is declined."""
        from gremlin import device_disable

        return device_disable._real_launcher(file, params)

    @staticmethod
    def restart() -> None:
        import subprocess
        import sys

        if "pytest" in sys.modules:
            from gremlin import device_disable

            raise device_disable.RealCallBlocked("Windows restart called from a test")
        subprocess.Popen(["shutdown.exe", "/r", "/t", "0"], close_fds=True)


@_default_install
def install_drivers(backend: object | None = None) -> None:
    """Connects the Rust DriversModel (Tools > Drivers, the Home HidHide line
    and the start-up prompt) to the driver work. The app does it at start-up,
    before any QML loads; `backend` is for tests (a fake with the same
    methods); installing again replaces the backend."""
    module = rust_ui.load()
    module.set_drivers_backend(backend if backend is not None else _DriversBackend())


# ---- HidHide window (H9, 02 S60-S124) -------------------------------------------


def _module_label(dev: object) -> str:
    if getattr(dev, "is_virtual", False):
        return f"vJoy {int(getattr(dev, 'vjoy_id', 0) or 0)}"
    return str(getattr(dev, "name", "") or "")


def _module_photo(hw: object | None, name: str) -> str:
    if hw is None or not name:
        return ""
    try:
        url = hw.profilePhotoUrl(name) or ""  # type: ignore[attr-defined]
    except Exception:
        url = ""
    if url:
        return url
    if name.lower().startswith("vjoy"):
        try:
            return hw.profilePhotoUrl("vJoy") or ""  # type: ignore[attr-defined]
        except Exception:
            return ""
    return ""


_hidhide_connected = False
_hidhide_watch_connected = False


class _HidHideBackend:
    """What the Rust HidHideModel (Tools > Device Setup > HidHide) needs from
    Python. The window's rules (reload, rows, module links and pictures, sort,
    the setters, Input Tester lines, path checks) are Rust's
    (native/crates/ui hidhide_window.rs). Python keeps the HidHide driver
    client (gremlin.hidhide_driver), the saved setup (gremlin.hidhide_setup),
    the Input Tester link and its datetimes, the process lists, the pathlib
    work, the device list, HardwareProfile pictures, the Reset Devices list and
    QDesktopServices; each method keeps the try/except and the log line the old
    model had around that call."""

    def __init__(self) -> None:
        self._hw: object | None = None

    # The saved setup ---------------------------------------------------
    @staticmethod
    def clear_settings_error() -> None:
        from gremlin import hidhide_setup

        hidhide_setup.clear_settings_error()

    @staticmethod
    def ensure_options() -> None:
        from gremlin import hidhide_setup

        hidhide_setup.ensure_options()

    @staticmethod
    def settings_error() -> str:
        from gremlin import hidhide_setup

        return hidhide_setup.settings_error()

    @staticmethod
    def saved_gaming_only() -> bool:
        from gremlin import hidhide_setup

        return bool(hidhide_setup.saved_gaming_only())

    @staticmethod
    def save_gaming_only(on: bool) -> None:
        from gremlin import hidhide_setup

        hidhide_setup.save_gaming_only(on)

    @staticmethod
    def saved_cloak() -> bool | None:
        from gremlin import hidhide_setup

        value = hidhide_setup.saved_cloak()
        return bool(value) if value is not None else None

    @staticmethod
    def save_cloak(on: bool) -> None:
        from gremlin import hidhide_setup

        hidhide_setup.save_cloak(on)

    @staticmethod
    def saved_block_list() -> bool | None:
        from gremlin import hidhide_setup

        value = hidhide_setup.saved_block_list()
        return bool(value) if value is not None else None

    @staticmethod
    def save_list_mode(block: bool) -> None:
        from gremlin import hidhide_setup

        hidhide_setup.save_list_mode(block)

    @staticmethod
    def saved_hidden() -> list[str] | None:
        from gremlin import hidhide_setup

        value = hidhide_setup.saved_hidden()
        return [str(i) for i in value] if value is not None else None

    @staticmethod
    def save_hidden(ids: list[str]) -> None:
        from gremlin import hidhide_setup

        hidhide_setup.save_hidden(ids)

    @staticmethod
    def hidhide_managed() -> bool:
        from gremlin import hidhide_setup

        return bool(hidhide_setup.hidhide_managed())

    @staticmethod
    def mark_managed() -> None:
        from gremlin import hidhide_setup

        hidhide_setup.mark_managed()

    @staticmethod
    def clear_managed() -> None:
        from gremlin import hidhide_setup

        hidhide_setup.clear_managed()

    @staticmethod
    def start_enabled() -> bool:
        from gremlin import hidhide_setup

        return bool(hidhide_setup.start_enabled())

    @staticmethod
    def save_start(on: bool) -> None:
        from gremlin import hidhide_setup

        hidhide_setup.save_start(on)

    @staticmethod
    def apply_saved_list() -> None:
        from gremlin import hidhide_setup

        hidhide_setup.apply_saved_list()

    @staticmethod
    def tell_link_hidhide_changed(what: str) -> None:
        from gremlin import hidhide_setup

        hidhide_setup.tell_link_hidhide_changed(what)

    @staticmethod
    def load_games() -> list[tuple[str, str]]:
        from gremlin import hidhide_setup

        return [(r["name"], r["path"]) for r in hidhide_setup.load_games()]

    @staticmethod
    def save_games(games: list[tuple[str, str]]) -> None:
        from gremlin import hidhide_setup

        hidhide_setup.save_games([{"name": n, "path": p} for n, p in games])

    @staticmethod
    def load_photos() -> list[tuple[str, str]]:
        from gremlin import hidhide_setup

        return list(hidhide_setup.load_photos().items())

    @staticmethod
    def save_photos(photos: list[tuple[str, str]]) -> None:
        from gremlin import hidhide_setup

        hidhide_setup.save_photos(dict(photos))

    @staticmethod
    def load_links() -> list[tuple[str, str]]:
        from gremlin import hidhide_setup

        return list(hidhide_setup.load_links().items())

    @staticmethod
    def save_links(links: list[tuple[str, str]]) -> None:
        from gremlin import hidhide_setup

        hidhide_setup.save_links(dict(links))

    @staticmethod
    def card_photo(stored: str) -> str | None:
        from gremlin import hidhide_setup

        return hidhide_setup.card_photo(stored)

    @staticmethod
    def forget_unlisted_photos(rows: list[dict]) -> None:
        from gremlin import hidhide_setup

        hidhide_setup.forget_unlisted_photos(rows)

    # The driver --------------------------------------------------------
    @staticmethod
    def driver_present() -> bool:
        from gremlin import hidhide_driver

        return bool(hidhide_driver.driver_present())

    @staticmethod
    def access_denied() -> bool:
        from gremlin import hidhide_driver

        # 02 S67 (D-02-HIDHIDE-BUSY): access denied is HidHide's window open.
        return hidhide_driver.last_open_error() == hidhide_driver.ERROR_ACCESS_DENIED

    @staticmethod
    def get_active() -> bool:
        from gremlin import hidhide_driver

        return bool(hidhide_driver.get_active())

    @staticmethod
    def driver_version() -> str:
        from gremlin import hidhide_driver

        return hidhide_driver.driver_version()

    @staticmethod
    def get_blacklist() -> list[str]:
        from gremlin import hidhide_driver

        return [str(i) for i in hidhide_driver.get_blacklist()]

    @staticmethod
    def set_active(on: bool) -> bool:
        from gremlin import hidhide_driver

        return bool(hidhide_driver.set_active(on))

    @staticmethod
    def set_inverse(on: bool) -> bool:
        from gremlin import hidhide_driver

        return bool(hidhide_driver.set_inverse(on))

    @staticmethod
    def set_blacklist(ids: list[str]) -> bool:
        from gremlin import hidhide_driver

        return bool(hidhide_driver.set_blacklist(ids))

    @staticmethod
    def last_error() -> str:
        from gremlin import hidhide_driver

        return hidhide_driver.last_error() or ""

    @staticmethod
    def list_hid_devices(gaming_only: bool) -> list[dict]:
        import logging

        from gremlin import hidhide_driver

        try:
            return list(hidhide_driver.list_hid_devices(gaming_only))
        except Exception:
            logging.getLogger("system").exception("HidHide device list failed")
            return []

    @staticmethod
    def vid_pid(instance: str) -> tuple[int | None, int | None]:
        from gremlin import hidhide_driver

        return hidhide_driver._vid_pid(instance)

    @staticmethod
    def display_name(row_name: str, device_name: str) -> str:
        from gremlin import hidhide_driver

        return hidhide_driver._display_name("", "", row_name, device_name)

    @staticmethod
    def hh_log(message: str, level: int) -> None:
        from gremlin import hidhide_driver

        hidhide_driver._hh_log(message, level)

    @staticmethod
    def log_set_hidden(
        hidden: bool, instance_id: str, group: list[str], kept: list[str]
    ) -> None:
        from gremlin import hidhide_driver

        hidhide_driver._hh_log(
            f"set hidden={bool(hidden)} id={instance_id} group={group} blacklist={kept}"
        )

    # Devices and pictures ------------------------------------------------
    @staticmethod
    def dill_devices() -> list[tuple]:
        try:
            from gremlin.device_initialization import joystick_devices

            found = list(joystick_devices())
        except Exception:
            found = []
        out = []
        for dev in found:
            virtual = bool(getattr(dev, "is_virtual", False))
            label = _module_label(dev)
            vjoy_id = None
            if virtual:
                try:
                    vjoy_id = int(dev.vjoy_id)  # type: ignore[attr-defined]
                except (TypeError, ValueError, AttributeError):
                    vjoy_id = None
            vendor = product = None
            if not virtual:
                try:
                    vendor = int(dev.vendor_id)  # type: ignore[attr-defined]
                    product = int(dev.product_id)  # type: ignore[attr-defined]
                except Exception:
                    vendor = product = None
            out.append(
                (
                    label,
                    virtual,
                    vjoy_id,
                    vendor,
                    product,
                    getattr(dev, "name", "") or "",
                )
            )
        return out

    def photo_begin(self) -> None:
        try:
            self._hw = hardware_profile()
        except Exception:
            self._hw = None

    def module_photo(self, module: str) -> str:
        return _module_photo(self._hw, module)

    @staticmethod
    def picture_source(path: str) -> str | None:
        from pathlib import Path

        src = Path(path)
        if not src.is_file():
            # QML file url
            text = path
            if text.startswith("file:///"):
                text = text[8:]
            src = Path(text)
        if not src.is_file():
            return None
        return str(src.resolve())

    @staticmethod
    def reset_available(rows: list[dict]) -> bool:
        import logging

        try:
            from gremlin import device_reset

            return bool(device_reset.list_devices([], hid_groups=rows))
        except Exception:
            logging.getLogger("system").exception("Reset Devices: device list failed")
            return False

    # Programs ------------------------------------------------------------
    @staticmethod
    def add_game_rows(
        games: list[tuple[str, str]], name: str, path: str
    ) -> list[tuple[str, str]] | None:
        from pathlib import Path

        path = str(Path(path).resolve()) if path else ""
        if not path:
            return None
        label = (name or "").strip() or Path(path).stem
        rows = [
            {"name": n, "path": p}
            for n, p in games
            if Path(p).resolve().as_posix().lower() != Path(path).as_posix().lower()
        ]
        rows.append({"name": label, "path": path})
        rows.sort(key=lambda r: r["name"].lower())
        return [(r["name"], r["path"]) for r in rows]

    @staticmethod
    def same_path(a: str, b: str) -> bool:
        import os

        return os.path.normcase(os.path.normpath(a)) == os.path.normcase(
            os.path.normpath(b)
        )

    @staticmethod
    def old_tester_entry(paths: list[str], current: str) -> str:
        from gremlin import process_paths

        return process_paths.old_tester_entry(paths, current)

    # The Input Tester ------------------------------------------------------
    @staticmethod
    def tester_path() -> str:
        import logging

        from gremlin import hidhide_setup

        link = hidhide_setup.tester_link()
        if link is None:
            return ""
        try:
            path = link.tester_path()
        except Exception:
            logging.getLogger("system").exception("Input Tester path failed")
            return ""
        return str(path) if path else ""

    @staticmethod
    def tester_link_present() -> bool:
        from gremlin import hidhide_setup

        return hidhide_setup.tester_link() is not None

    @staticmethod
    def tester_result() -> tuple[tuple[str, str] | None, str | None, bool]:
        import datetime
        import logging

        from gremlin import hidhide_setup

        link = hidhide_setup.tester_link()
        result = None
        change = None
        if link is not None:
            try:
                result = link.last_result()
                change = link.last_hidhide_change()
            except Exception:
                logging.getLogger("system").exception("Input Tester result not read")
        changed_at = change[0] if change else None
        if not result:
            return None, None, False
        verdict = str(result.get("verdict") or "")
        written = str(result.get("written") or "")
        clock_text = ""
        stale = False
        try:
            when = datetime.datetime.fromisoformat(written)
            clock_text = when.strftime("%H:%M")
            stale = changed_at is not None and when < changed_at
        except (ValueError, TypeError):
            pass
        summary = str(result.get("summary") or "").strip()
        return (verdict, summary), clock_text, bool(stale)

    @staticmethod
    def launch_tester(fresh: bool) -> tuple[bool, str]:
        import logging

        from gremlin import hidhide_setup

        link = hidhide_setup.tester_link()
        try:
            started = link.launch(fresh=True) if fresh else link.launch()  # type: ignore[union-attr]
            return True, started or ""
        except Exception as exc:
            logging.getLogger("system").exception("Input Tester launch failed")
            return False, str(exc)

    @staticmethod
    def watch_results() -> bool:
        import logging

        from gremlin import hidhide_setup

        global _hidhide_watch_connected
        if hidhide_setup.tester_link() is None:
            return False
        try:
            if not _hidhide_watch_connected:
                from gremlin.ui import input_tester_model

                input_tester_model.watcher().resultChanged.connect(
                    rust_ui.load().hidhide_result_changed
                )
                _hidhide_watch_connected = True
            return True
        except Exception:
            logging.getLogger("system").exception("Input Tester watcher not connected")
            return False

    @staticmethod
    def game_path_problems(games: list[tuple[str, str]]) -> list[str]:
        import logging

        from gremlin import process_paths

        try:
            images = process_paths.running_images()
        except Exception:
            logging.getLogger("system").exception("Process list failed")
            images = []
        return process_paths.game_path_problems(
            [{"name": n, "path": p} for n, p in games], images
        )

    @staticmethod
    def tester_path_problem(game_paths: list[str]) -> str:
        from gremlin import process_paths

        return process_paths.tester_path_problem(
            game_paths, _HidHideBackend.tester_path()
        )

    @staticmethod
    def stale_programs(games: list[tuple[str, str]]) -> tuple[list[str], str]:
        """Warnings for programs on the list (games, the Input Tester) running
        since before Gremlin's last HidHide change; none when no change is known."""
        import logging

        from gremlin import hidhide_setup, process_paths

        link = hidhide_setup.tester_link()
        change = None
        if link is not None:
            try:
                change = link.last_hidhide_change()
            except Exception:
                logging.getLogger("system").exception("HidHide change not read")
        if change is None:
            return [], ""
        tester = _HidHideBackend.tester_path()
        listed = [str(p) for _, p in games if p]
        if not listed:
            return [], ""
        try:
            programs = process_paths.running_programs(listed)
        except Exception:
            logging.getLogger("system").exception("Process list failed")
            programs = []
        out_games: list[str] = []
        tester_text = ""
        for path, start in process_paths.started_before(programs, listed, change[0]):
            text = process_paths.stale_text(path, start, change[0])
            if tester and _HidHideBackend.same_path(path, tester):
                tester_text = tester_text or text
            else:
                out_games.append(text)
        return out_games, tester_text

    # Window layout ---------------------------------------------------------
    @staticmethod
    def window_width() -> int:
        from gremlin import config, hidhide_setup

        hidhide_setup.ensure_options()
        try:
            return max(
                480,
                int(
                    config.Configuration().value(
                        hidhide_setup.CFG_SECTION,
                        hidhide_setup.CFG_GROUP,
                        hidhide_setup.CFG_WINDOW_W,
                    )
                ),
            )
        except (TypeError, ValueError):
            return 720

    @staticmethod
    def window_height() -> int:
        from gremlin import config, hidhide_setup

        hidhide_setup.ensure_options()
        try:
            return max(
                360,
                int(
                    config.Configuration().value(
                        hidhide_setup.CFG_SECTION,
                        hidhide_setup.CFG_GROUP,
                        hidhide_setup.CFG_WINDOW_H,
                    )
                ),
            )
        except (TypeError, ValueError):
            return 640

    @staticmethod
    def save_window_size(width: int, height: int) -> None:
        from gremlin import config, hidhide_setup

        cfg = config.Configuration()
        section, group = hidhide_setup.CFG_SECTION, hidhide_setup.CFG_GROUP
        cfg.set(section, group, hidhide_setup.CFG_WINDOW_W, width)
        cfg.set(section, group, hidhide_setup.CFG_WINDOW_H, height)

    @staticmethod
    def split_share() -> float:
        from gremlin import config, hidhide_setup
        from gremlin.ui import window_placement

        old = 600
        hidhide_setup.ensure_options()
        try:
            section, group = hidhide_setup.CFG_SECTION, hidhide_setup.CFG_GROUP
            old = int(
                config.Configuration().value(section, group, hidhide_setup.CFG_SPLIT)
            )
        except (TypeError, ValueError):
            pass
        return float(window_placement.split_ratio("hardwareHide", old / 1000))

    @staticmethod
    def save_split_share(share: float) -> None:
        from gremlin.ui import window_placement

        window_placement.save_split("hardwareHide", share)

    # The OS ----------------------------------------------------------------
    @staticmethod
    def open_url(url: str) -> None:
        from PySide6 import QtGui

        QtGui.QDesktopServices.openUrl(QtCore.QUrl(url))

    @staticmethod
    def open_game_controllers() -> None:
        import logging
        import os

        if os.name != "nt":
            return
        import subprocess

        from gremlin import hidhide_driver

        try:
            subprocess.Popen(
                ["rundll32.exe", "shell32.dll,Control_RunDLL", "joy.cpl"],
                close_fds=True,
            )
        except OSError as exc:
            hidhide_driver._hh_log(f"joy.cpl failed: {exc}", logging.WARNING)


@_default_install
def install_hidhide(backend: object | None = None) -> None:
    """Connects the Rust HidHideModel (Tools > Device Setup > HidHide) to the
    HidHide driver client, the saved setup and the event handler's device-change
    signal. The app does it at start-up, before any QML loads; `backend` is for
    tests (a fake with the same methods); installing again replaces the
    backend."""
    from gremlin import event_handler

    module = rust_ui.load()
    module.set_hidhide_backend(backend if backend is not None else _HidHideBackend())
    global _hidhide_connected
    if not _hidhide_connected:
        listener = event_handler.EventListener()
        listener.device_change_event.connect(module.hidhide_devices_changed)
        _hidhide_connected = True


# ---- History window (H12, 08 S12, S12b) ------------------------------------------

_history_connected = False


class _HistoryBackend:
    """What the Rust HistoryModel (Tools > History) needs from Python. The
    list rules (rows, runs folded by day and thing, the open runs, tags in
    place, "N new changes", the roles) are Rust's (native/crates/ui
    history_window.rs). What an entry says and does stays here until stage J
    (RUST-HISTORY-WRITER): the History file's writer and its queue are
    Python's, and describing an entry (title, area, dates, effect, details,
    filter and search match) and Restore need the settings layout, the Device
    Pack words, the plug-in names and the open profile
    (gremlin.history, gremlin.history_restore). Rows are looked up by id in
    what was read (entries read earlier stay known until a reload)."""

    def __init__(self) -> None:
        # Every entry read, restores too (newest first), and by id.
        self._all: list[dict] = []
        self._by_id: dict[str, dict] = {}

    def _entry(self, entry_id: str) -> dict:
        return self._by_id.get(entry_id) or {}

    def read(self, replace: bool) -> None:
        from gremlin import history

        self._all = history.entries()
        if replace:
            self._by_id = {}
        for entry in self._all:
            self._by_id[str(entry.get("id", ""))] = entry

    def tags(self) -> list[tuple[str, str]]:
        from gremlin import history_restore

        return list(history_restore._tags(self._all).items())

    def visible(self, filter_text: str, search: str) -> list[tuple[str, bool]]:
        import json

        from gremlin import history, history_restore

        wanted = json.loads(filter_text) if filter_text else {}
        words = search.lower().split()
        return [
            (str(e.get("id", "")), e.get("kind") == history.CLEARED_KIND)
            for e in self._all
            if not history.is_restore(e)
            and history_restore._matches(e, wanted)
            and all(
                w
                in (
                    history_restore._title(e) + " " + json.dumps(e.get("subject"))
                ).lower()
                for w in words
            )
        ]

    def grouping(self, ids: list[str]) -> list[tuple[str, str]]:
        from gremlin import history_restore

        out = []
        for entry_id in ids:
            entry = self._entry(entry_id)
            out.append(
                (
                    history_restore._thing(entry),
                    history_restore._day(entry.get("at", 0)),
                )
            )
        return out

    def text(self, entry_id: str, name: str) -> str:
        from gremlin import history_restore

        entry = self._entry(entry_id)
        if name == "when":
            return history_restore._when(entry.get("at", 0))
        if name == "areaName":
            return history_restore._area_name(entry)
        if name == "title":
            return history_restore._title(entry)
        if name == "day":
            return history_restore._day(entry.get("at", 0))
        if name == "time":
            return history_restore._time(entry.get("at", 0))
        if name == "effect":
            return str(history_restore.describe(entry)["effect"])
        return ""

    @staticmethod
    def normalise_filter(text: str) -> str:
        import json

        try:
            wanted = json.loads(text) if text else {}
        except (ValueError, RecursionError):
            wanted = {}
        return json.dumps(wanted if isinstance(wanted, dict) else {})

    def detail(self, entry_id: str, tag: str | None) -> tuple[str, str, str]:
        import json

        from gremlin import history_restore

        entry = next((e for e in self._all if e.get("id") == entry_id), None)
        shown = history_restore.describe(entry) if entry else {}
        if entry:
            shown["tag"] = tag or ""
            shown["time"] = history_restore._time(entry.get("at", 0))
            shown["day"] = history_restore._day(entry.get("at", 0))
        return (
            json.dumps(shown),
            json.dumps(list(shown.get("diffRows") or [])),
            json.dumps(list(shown.get("diffBlocks") or [])),
        )

    @staticmethod
    def restore(entry_id: str, which: str, outside: bool) -> tuple[str, bool]:
        import json

        from gremlin import history_restore

        if outside:
            result = history_restore.restore(entry_id, which, outside_ok=True)
        else:
            result = history_restore.restore(entry_id, which)
        return json.dumps(result), bool(result.get("ok"))

    @staticmethod
    def summary() -> str:
        import json

        from gremlin import history, history_restore

        found = history.summary()
        return json.dumps(
            {**found, "size": history_restore._size_text(int(found["bytes"]))}
        )

    @staticmethod
    def clear_all() -> str:
        import json

        from gremlin import history

        return json.dumps(history.clear_all())


@_default_install
def install_history(backend: object | None = None) -> None:
    """Connects the Rust HistoryModel (Tools > History) to the History owner
    and to the writer's "an entry was written" notice. The app does it at
    start-up, before any QML loads; `backend` is for tests (a fake with the
    same methods); installing again replaces the backend."""
    from gremlin import history

    module = rust_ui.load()
    module.set_history_backend(backend if backend is not None else _HistoryBackend())
    global _history_connected
    if not _history_connected:
        history.add_written_listener(module.history_written)
        _history_connected = True


# ---- H14: Tools > Device Library (10) ---------------------------------------


def _real_library_api() -> types.SimpleNamespace:
    """The owners the Device Library model calls (imported when first used)."""
    from gremlin import device_library as library
    from gremlin import history, library_copy, library_profiles, library_swap
    from gremlin.modules import output

    def forget(name: str, guid: str) -> None:
        try:
            from gremlin import device_forget
        except ImportError:
            logging.getLogger("system").warning("Device Library: nothing forgets")
            return
        device_forget.forget_device(name, guid)

    return types.SimpleNamespace(
        library=library,
        history=history,
        forget=forget,
        profiles=library_profiles,
        copy=library_copy,
        swap=library_swap,
        vjoy_ids=output.vjoy_ids,
    )


def _path(text: str) -> Path:
    """A path the Rust model worked out (to_local_path's text) as the owners
    take it; "" is the open profile that was never saved (Path(""))."""
    return Path(text)


class _DeviceLibraryBackend:
    """The Device Library window's owners for the Rust DeviceLibraryModel
    (native/crates/ui device_library_model.rs, device_library_ops.rs): one
    Python call per method, named as the Rust side calls it. `api` is the
    owners' namespace (library, history, forget, profiles, copy, swap,
    vjoy_ids); tests give a fake one. A method that raises is logged by the
    Rust side with the old model's message."""

    def __init__(self, api: types.SimpleNamespace | None = None) -> None:
        self._api = api
        # library_profiles.responsive() scopes the Rust side is inside.
        self._responsive: list[contextlib.AbstractContextManager] = []
        # The Rust program threads running the model's background work.
        self._tracked: dict[int, object] = {}
        self._next = 0

    @property
    def api(self) -> types.SimpleNamespace:
        if self._api is None:
            self._api = _real_library_api()
        return self._api

    def has(self, name: str) -> bool:
        if name == "undo_change":
            return getattr(self.api.copy, "undo_change", None) is not None
        return getattr(self.api, name, None) is not None

    # Undo steps (library_undo)

    @staticmethod
    def started() -> float:
        from gremlin import library_undo

        return library_undo.started()

    @staticmethod
    def recorded_since(since: float) -> list[dict]:
        from gremlin import library_undo

        return library_undo.recorded_since(since)

    @staticmethod
    def put_back(ids: list[str], which: str, title: str) -> dict:
        from gremlin import library_undo

        return library_undo.put_back(ids, which, title)

    # The Library (gremlin.device_library)

    def devices(self) -> list:
        return list(self.api.library.devices())

    def settings(self) -> dict:
        return dict(self.api.library.settings())

    def note_seen(self, changed: list[str]) -> None:
        note = getattr(self.api.library, "note_seen", None)
        if note is not None:
            note(changed)

    def inputs(self, key: str) -> object:
        read = getattr(self.api.library, "inputs", None)
        return read(key) if read is not None else None

    def photo(self, key: str) -> object:
        read = getattr(self.api.library, "photo", None)
        return read(key) if read is not None else None

    def device_photo(self, folder: str) -> object:
        read = getattr(self.api.library, "device_photo", None)
        return read(folder) if read is not None else None

    def search(self, text: str) -> list:
        return list(self.api.library.search(text))

    def size_bytes(self) -> int:
        return int(self.api.library.size_bytes())

    def removal_plan(self, key: str) -> object:
        return self.api.library.removal_plan(key)

    def last_change(self) -> object:
        return self.api.library.last_change()

    def rename(self, key: str, name: str) -> object:
        return self.api.library.rename(key, name)

    def describe(self, key: str, text: str) -> object:
        return self.api.library.describe(key, text)

    def keep(self, key: str) -> object:
        return self.api.library.keep(key)

    def save_setup(self, name: str, guid: str, paths: list[str]) -> object:
        return self.api.library.save_setup(name, guid, [_path(p) for p in paths])

    def export_setup(self, key: str, dest: str) -> object:
        return self.api.library.export_setup(key, _path(dest))

    def import_pack(self, path: str) -> object:
        return self.api.library.import_pack(_path(path))

    def delete(self, key: str) -> object:
        return self.api.library.delete(key)

    def remove_device(self, key: str) -> object:
        return self.api.library.remove_device(key)

    def delete_saved_setups(self, key: str) -> object:
        return self.api.library.delete_saved_setups(key)

    def delete_many(self, keys: list[str]) -> object:
        return self.api.library.delete_many(keys)

    def export_current(self, key: str, dest: str) -> object:
        return self.api.library.export_current(key, _path(dest))

    def tidy_preview(self, months: int) -> list:
        return list(self.api.library.tidy_preview(int(months)))

    def tidy(self, keys: list[str]) -> object:
        return self.api.library.tidy(keys)

    def set_settings(self, clean: dict) -> None:
        self.api.library.set_settings(clean)

    # Copy, Swap and Change vJoy Output (library_copy, library_swap)

    def plan_copy(
        self, source: str, name: str, guid: str, parts: list, paths: list, modes: list
    ) -> object:
        return self.api.copy.plan_copy(
            source, name, guid, parts, [_path(p) for p in paths], modes
        )

    def copy(
        self, source: str, name: str, guid: str, parts: list, paths: list, modes: list
    ) -> object:
        return self.api.copy.copy(
            source, name, guid, parts, [_path(p) for p in paths], modes
        )

    @staticmethod
    def _moves(pairs: list) -> dict[int, int]:
        return {int(a): int(b) for a, b in pairs}

    def plan_output(
        self, name: str, guid: str, moves: list, other: bool, paths: list
    ) -> object:
        return self.api.copy.plan_output(
            name, guid, self._moves(moves), other, [_path(p) for p in paths]
        )

    def change_output(
        self, name: str, guid: str, moves: list, other: bool, paths: list
    ) -> object:
        return self.api.copy.change_output(
            name, guid, self._moves(moves), other, [_path(p) for p in paths]
        )

    def restore_to_stick(self, key: str) -> object:
        return self.api.copy.restore_to_stick(key)

    def undo_change(self, change: object) -> object:
        return self.api.copy.undo_change(change)

    def undo_last(self) -> object:
        return self.api.copy.undo_last()

    def plan_swap(self, first: list, second: list, parts: list, paths: list) -> object:
        return self.api.swap.plan_swap(
            tuple(first), tuple(second), parts, [_path(p) for p in paths]
        )

    def swap(self, first: list, second: list, parts: list, paths: list) -> object:
        return self.api.swap.swap(
            tuple(first), tuple(second), parts, [_path(p) for p in paths]
        )

    # Profiles (library_profiles)

    def open_profile_row(self, guids: list[str], always_open: bool) -> object:
        return self.api.profiles.open_profile_row(guids, always_open)

    def saved_profiles_using(self, guids: list[str], open_path: str) -> list:
        return list(self.api.profiles.saved_profiles_using(guids, open_path))

    def responsive_enter(self) -> None:
        make = getattr(self.api.profiles, "responsive", None)
        scope = make() if make is not None else contextlib.nullcontext()
        scope.__enter__()
        self._responsive.append(scope)

    def responsive_exit(self) -> None:
        if self._responsive:
            self._responsive.pop().__exit__(None, None, None)

    # The model's background work in gremlin.threads (running(), shutdown())

    def track(self, name: str) -> int:
        from gremlin import threads

        self._next += 1
        self._tracked[self._next] = threads.track(name)
        return self._next

    def untrack(self, token: int) -> None:
        work = self._tracked.pop(int(token), None)
        if work is not None:
            work.done()  # type: ignore[attr-defined]

    # History, forgetting a device, the vJoy devices, the divider

    def begin_group(self, title: str) -> str:
        return self.api.history.begin_group(title)

    def end_group(self, token: str) -> None:
        self.api.history.end_group(token)

    def forget(self, name: str, guid: str) -> None:
        self.api.forget(name, guid)

    def vjoy_ids(self) -> list:
        return list(self.api.vjoy_ids())

    @staticmethod
    def split_ratio(name: str, default: float) -> float:
        from gremlin.ui import window_placement

        return float(window_placement.split_ratio(name, default))

    @staticmethod
    def save_split(name: str, value: float) -> None:
        from gremlin.ui import window_placement

        window_placement.save_split(name, value)


class _LibraryRelay(QtCore.QObject):
    """Calls one Rust DeviceLibraryModel at once, as the Python model's own
    connections did: a device's name changed or a device came or went
    (refresh), History's Clear (stepsChanged). A child of the model: it goes
    with it, and its connections with it."""

    def __init__(self, model: QtCore.QObject) -> None:
        super().__init__(model)
        self._model = model

    @QtCore.Slot()
    def refresh(self) -> None:
        QtCore.QMetaObject.invokeMethod(
            self._model, "refresh", QtCore.Qt.ConnectionType.DirectConnection
        )

    def steps_cleared(self) -> None:
        QtCore.QMetaObject.invokeMethod(
            self._model, "stepsChanged", QtCore.Qt.ConnectionType.DirectConnection
        )


_library_relays: weakref.WeakSet[_LibraryRelay] = weakref.WeakSet()
_library_connected = False


def _library_history_cleared() -> None:
    """History's Clear: every model's Undo steps empty, and each says so
    (08 S12b). A deleted model is skipped."""
    import shiboken6

    rust_ui.load().device_library_history_cleared()
    for relay in list(_library_relays):
        if shiboken6.isValid(relay):
            relay.steps_cleared()


def install_device_library() -> None:
    """Connects History's Clear to the Rust DeviceLibraryModels (once)."""
    global _library_connected
    if not _library_connected:
        from gremlin import history

        history.add_cleared_listener(_library_history_cleared)
        _library_connected = True


def new_device_library_model(
    parent: QtCore.QObject | None = None,
    api: types.SimpleNamespace | None = None,
    watch_devices: bool = True,
    backend: _DeviceLibraryBackend | None = None,
) -> QtCore.QObject:
    """The Device Library window's model, `deviceLibrary` in QML (10), over
    the owners in `api` (the program's own when None; `backend`: a test's
    own _DeviceLibraryBackend over them). It reads the Library again at once
    when a device's shown name changes and, with watch_devices, when a device
    comes or goes."""
    from gremlin.signal import signal

    install_device_library()
    module = rust_ui.load()
    model = rust_ui.wrap(
        module.new_device_library_model(backend or _DeviceLibraryBackend(api)),
        parent,
    )
    relay = _LibraryRelay(model)
    _library_relays.add(relay)
    signal.deviceNamesChanged.connect(relay.refresh)
    if watch_devices:
        try:
            from gremlin import event_handler

            event_handler.EventListener().device_change_event.connect(relay.refresh)
        except Exception:
            logging.getLogger("system").exception(
                "Device Library: device changes not followed"
            )
    return model


# ---- Screen Saver Mode window (H13, 12) ----------------------------------------------

_screen_saver_connected = False


def _ssm() -> types.ModuleType:
    from gremlin.ui import screen_saver_mode_model

    return screen_saver_mode_model


class _ScreenSaverBackend:
    """What the Rust ScreenSaverModeModel (Tools > Screen Saver Mode) needs
    from Python. The window's state and rules are Rust's (native/crates/ui
    screen_saver_state.rs, screen_saver_window.rs). While the app is hybrid the
    settings store, the core manager (gremlin.screen_saver_mode), the device
    disabler and its helper, hid_report_scan and power_requests are Python's;
    each method is one call to gremlin.ui.screen_saver_mode_model (by module
    attribute, so a test's patch there applies) with the Python model's own
    try/except and log lines. Settings cross as JSON text. scan_devices,
    input_devices, list_requests and set_ignored run on program threads."""

    @staticmethod
    def setup() -> None:
        m = _ssm()
        m._ensure_options()
        m.register_snapshot()

    @staticmethod
    def value(name: str) -> str:
        import json

        return json.dumps(_ssm()._value(name), default=str)

    @staticmethod
    def set(name: str, text: str) -> str:
        """_set(name, value); "" when it worked, else "Type: message" of what
        it raised (the Python slot raised and PySide printed it; the Rust slot
        logs "<slot> raised: <that>")."""
        import json

        try:
            _ssm()._set(name, json.loads(text))
        except Exception as exc:
            return f"{type(exc).__name__}: {exc}"
        return ""

    @staticmethod
    def save_wake(text: str) -> bool:
        import json

        m = _ssm()
        try:
            m._set(m.WAKE_PC, json.loads(text))
        except Exception:
            m._log.exception("Screen Saver Mode: the Wake PC list could not be saved")
            return False
        return True

    @staticmethod
    def changed() -> None:
        m = _ssm()
        m._settings_changed()
        m.snapshot_changed()

    @staticmethod
    def snapshot_changed() -> None:
        _ssm().snapshot_changed()

    @staticmethod
    def set_ignored_names(which: str, names: list[str]) -> None:
        m = _ssm()
        m._ignored[which] = list(names)
        m.snapshot_changed()

    @staticmethod
    def trace(text: str) -> None:
        _ssm()._trace(text)

    @staticmethod
    def log(level: str, text: str) -> None:
        getattr(_ssm()._log, level, _ssm()._log.warning)(text)

    @staticmethod
    def log_exception(text: str, error: str) -> None:
        """_log.exception(text) for a failure that happened in Rust (a thread
        that couldn't start); the traceback names the failure like
        threads.start's did (RuntimeError)."""
        try:
            raise RuntimeError(error.partition(": ")[2] or error)
        except RuntimeError:
            _ssm()._log.exception(text)

    @staticmethod
    def status() -> str:
        import json

        m = _ssm()
        try:
            st = m._core().manager().status()
        except Exception:
            m._log.exception("Screen Saver Mode: status could not be read")
            return "null"
        if st is None:
            return "null"
        out: dict[str, object] = {}
        for name in _STATUS_FIELDS:
            value = getattr(st, name, None)
            if name == "last_away":
                if isinstance(value, dict):
                    out[name] = value
            elif isinstance(value, (bool, int, float, str)):
                out[name] = value
        return json.dumps(out, default=str)

    @staticmethod
    def test_remaining() -> int:
        m = _ssm()
        try:
            read = getattr(m._core().manager(), "test_remaining", None)
            return max(0, int(read())) if read is not None else 0
        except Exception:
            return 0

    @staticmethod
    def pending_device_names() -> list[str]:
        return [str(n) for n in _ssm()._pending_device_names()]

    @staticmethod
    def helper_message() -> str:
        return str(_ssm().helper_message())

    @staticmethod
    def trace_lines() -> list[str] | None:
        try:
            from gremlin import trace

            return [str(line) for line in trace.recent_lines()]
        except Exception:
            return None

    @staticmethod
    def second_of_day(t: float) -> int:
        return int(_ssm()._second_of_day(t))

    @staticmethod
    def now_local() -> tuple[int, int, int, int, int, int]:
        from datetime import datetime

        n = datetime.now()
        return (n.year, n.month, n.day, n.hour, n.minute, n.second)

    @staticmethod
    def monotonic() -> float:
        from gremlin import clock

        return float(clock.monotonic())

    @staticmethod
    def start_test() -> None:
        m = _ssm()
        try:
            m._core().manager().start_test(5.0)
        except Exception:
            m._log.exception("Screen Saver Mode: Test now could not start")

    @staticmethod
    def cancel_test() -> None:
        m = _ssm()
        try:
            m._core().manager().cancel_test()
        except Exception:
            m._log.exception("Screen Saver Mode: the test could not be cancelled")

    @staticmethod
    def retry_devices() -> None:
        m = _ssm()
        try:
            m._disabler().enable_pending()
        except Exception:
            m._log.exception("Screen Saver Mode: enabling the devices again failed")

    @staticmethod
    def try_again() -> None:
        _ssm().try_again()

    @staticmethod
    def ensure_helper() -> None:
        _ssm().ensure_helper()

    @staticmethod
    def save_devices(text: str) -> bool:
        import json

        m = _ssm()
        try:
            m.save_devices(json.loads(text))
        except Exception:
            m._log.exception("Screen Saver Mode: the Devices list could not be saved")
            return False
        return True

    @staticmethod
    def wake_manager() -> bool:
        """_core().manager() as wakeTabOpen looks it up first; a failure is
        logged (before the tab's trace line)."""
        m = _ssm()
        try:
            m._core().manager()
        except Exception:
            m._log.exception("Screen Saver Mode: no manager for Wake PC")
            return False
        return True

    @staticmethod
    def wake_tab(is_open: bool) -> None:
        m = _ssm()
        try:
            manager = m._core().manager()
        except Exception:
            return
        if manager is None:
            return
        module = rust_ui.load()
        if is_open:
            try:
                manager.set_press_listener(
                    lambda pid, kind: module.screen_saver_press(
                        str(pid or ""), str(kind or "")
                    )
                )
                manager.set_activity_listener(
                    lambda pid: module.screen_saver_activity(str(pid or ""))
                )
                if not manager.start_detection():
                    m._log.warning(
                        "Screen Saver Mode: key and button presses can't "
                        "be detected for Wake PC"
                    )
            except Exception:
                m._log.exception("Screen Saver Mode: Wake PC detection failed")
        else:
            try:
                manager.set_press_listener(None)
                manager.set_activity_listener(None)
                manager.stop_detection()
            except Exception:
                m._log.exception("Screen Saver Mode: Wake PC detection stop failed")

    @staticmethod
    def scan_devices(
        stop: Callable[[], bool],
    ) -> tuple[str, str, list[tuple[str, str, float]]]:
        m = _ssm()
        try:
            from gremlin import hid_report_scan

            found = hid_report_scan.scan(m.SCAN_SECONDS, stop)
            # Stopped early: nothing was checked, the list stays.
            if stop():
                return ("stopped", "", [])
            return (
                "found",
                "",
                [
                    (str(d.name), str(d.instance_id), float(d.reports_per_s))
                    for d in found
                ],
            )
        except Exception as exc:
            m._log.exception("Screen Saver Mode: Refresh Devices failed")
            return ("message", f"The devices couldn't be checked: {exc}", [])

    @staticmethod
    def input_devices() -> list[tuple[str, str, list[str]]] | None:
        m = _ssm()
        try:
            return [
                (
                    str(getattr(d, "physical_id", "") or ""),
                    str(getattr(d, "name", "") or ""),
                    [str(k) for k in (getattr(d, "kinds", ()) or ())],
                )
                for d in m._core().WindowsApi().input_devices()
            ]
        except Exception:
            m._log.exception("Screen Saver Mode: keyboards and mice not read")
            return None

    @staticmethod
    def list_requests(
        which: str,
    ) -> tuple[str, str, list[tuple[str, str, list[str], bool, str, str, bool]]]:
        m = _ssm()
        words = m._LISTS[which]
        try:
            from gremlin import power_requests

            result = power_requests.list_requests()
            if not getattr(result, "ok", False):
                # Refused: the window says so and nothing else happens (S13).
                return ("refused", str(getattr(result, "error", "") or ""), [])
            halves = power_requests.split(list(result.programs))
            kept = list(halves[words["half"]])
        except Exception as exc:
            m._log.exception(f"Screen Saver Mode: {words['button']} failed")
            return ("message", f"The {words['what']} couldn't be listed: {exc}", [])
        # Python built the rows later, in the result slot on the Qt thread; a
        # failure there raised out of that slot, not "couldn't be listed".
        try:
            return (
                "rows",
                "",
                [
                    (
                        str(getattr(p, "name", "")),
                        str(getattr(p, "path", "") or ""),
                        [str(k) for k in (getattr(p, "kinds", None) or [])],
                        bool(getattr(p, "ignored", False)),
                        str(getattr(p, "kind", "") or ""),
                        str(getattr(p, "detail", "") or ""),
                        bool(getattr(p, "also_awake", False)),
                    )
                    for p in kept
                ],
            )
        except Exception as exc:
            return ("raised", f"{type(exc).__name__}: {exc}", [])

    @staticmethod
    def set_ignored(name: str, ignored: bool, kind: str) -> tuple[bool, str]:
        m = _ssm()
        try:
            from gremlin import power_requests

            ok, error = power_requests.set_ignored(name, bool(ignored), kind=kind)
        except Exception as exc:
            m._log.exception("Screen Saver Mode: Ignore failed")
            ok, error = False, str(exc)
        return bool(ok), str(error or "")


# The core Status's fields the window reads (gremlin.screen_saver_mode.Status).
_STATUS_FIELDS = (
    "enabled listening idle_s windows_idle_s saver_wait_s saver_windows_wait_s "
    "saver_from_windows saver_fired saver_remaining_s saver_problem off_wait_s "
    "off_windows_wait_s off_from_windows off_fired off_remaining_s off_problem "
    "keeping_off wakes wake_count waiting_for_devices last_away hold hold_program "
    "hold_device problem last_reset_by last_reset_kind last_reset_age_s "
    "program_input_per_min"
).split()


@_default_install
def install_screen_saver(backend: object | None = None) -> None:
    """Connects the Rust ScreenSaverModeModel (Tools > Screen Saver Mode) to
    the settings, the core manager and the device helper, to configChanged
    (History's Restore, the tray) and to the event handler's device-change
    signal (Wake PC). The app does it at start-up, before any QML loads;
    `backend` is for tests (a fake with the same methods); installing again
    replaces the backend."""
    from gremlin import event_handler
    from gremlin.signal import signal

    module = rust_ui.load()
    module.set_screen_saver_backend(
        backend if backend is not None else _ScreenSaverBackend()
    )
    global _screen_saver_connected
    if not _screen_saver_connected:
        signal.configChanged.connect(module.screen_saver_config_changed)
        event_handler.EventListener().device_change_event.connect(
            module.screen_saver_devices_changed
        )
        _screen_saver_connected = True


# ---- Search window (H10, 01 S157-S170, S195) -------------------------------------

_search_connected = False
# The row handle's low bits are the row's place in its snapshot.
_HANDLE_BITS = 24


class _SearchBackend:
    """What the Rust SearchModel needs from Python. The window's rules (typed
    text and toggles, Look in, filters and counts, grouping and sort, folds,
    the detail pane, hints, Recent, suggestions, Listen's state, the fixing
    calls' answers) are Rust's (native/crates/ui search_window.rs, matching
    gremlin_core's search_query). Here stays what needs the program: the
    index (still Python's until the app is Rust), the remembered state, the
    clipboard, device facts, the open profile's modes, the binding edits with
    their Undo records (gremlin.binding_edit) and Listen's listeners.
    A search row crosses as JSON with a handle (`_handle`: snapshot number and
    place); an edit finds the program's own row again by it."""

    def __init__(self, index: object | None = None) -> None:
        self._index = index
        self._number = 0
        self._rows: tuple = ()
        # Edits made from Search and their Undo records, for the profile they
        # are on.
        self._undo: list = []
        self._undo_profile: object = None
        self._listener: QtCore.QObject | None = None
        self._owner = QtCore.QObject()

    def index(self) -> object:
        """The search index (the program's one, unless given)."""
        if self._index is None:
            from gremlin import search_index

            self._index = search_index.default_index()
        return self._index

    # Rows and status.

    def rows_json(self, known: int) -> tuple[int, str | None]:
        """(snapshot number, rows as JSON); no JSON when the number is
        `known`. The number moves when the index hands out other rows."""
        import json
        import logging

        from gremlin.ui import search_model

        try:
            rows = tuple(self.index().rows())  # type: ignore[attr-defined]
        except Exception:  # noqa: BLE001 - no index yet
            logging.getLogger("system").debug("Search: no rows", exc_info=True)
            rows = ()
        if rows is not self._rows or self._number == 0:
            self._number += 1
            self._rows = rows
        if self._number == known:
            return self._number, None
        out = []
        for i, row in enumerate(rows):
            data = {
                field: search_model._qml(
                    getattr(row, field, search_model._FIELD_DEFAULTS.get(field))
                )
                for field, _ in search_model.ROW_FIELDS
            }
            data["_handle"] = (self._number << _HANDLE_BITS) | i
            out.append(data)
        return self._number, json.dumps(out)

    def _row(self, handle: int) -> object:
        number, place = handle >> _HANDLE_BITS, handle & ((1 << _HANDLE_BITS) - 1)
        if number != self._number or not 0 <= place < len(self._rows):
            raise LookupError("the row is gone")
        return self._rows[place]

    def status_json(self) -> str | None:
        import json

        try:
            return json.dumps(dict(self.index().status()))  # type: ignore[attr-defined]
        except Exception:  # noqa: BLE001 - no index yet
            return None

    def input_label(self, input_type: int, input_id: str) -> str:
        import json

        from gremlin import search_query

        return search_query._input_label(input_type, json.loads(input_id))

    def device_label(self, guid: str) -> str:
        from gremlin import search_query

        return search_query._device_name(guid)

    # Remembered state, clipboard and device facts.

    def load_state(self) -> str:
        import json

        from gremlin.ui import search_model

        return json.dumps(search_model._settings_load())

    def save_state(self, state: str) -> None:
        import json

        from gremlin.ui import search_model

        search_model._settings_save(json.loads(state))

    def set_clipboard(self, text: str) -> None:
        from gremlin.ui import search_model

        search_model._set_clipboard(text)

    def plugged(self, guid: str, name: str) -> bool:
        """Whether the row's device is there now (a device fact for Open, not
        a health check)."""
        from gremlin.modules import hardware

        try:
            return bool(hardware.plugged_in(str(guid), str(name)))
        except Exception:  # noqa: BLE001 - no device list: not plugged in
            return False

    def device_name(self, guid: str) -> str | None:
        from gremlin import binding_edit

        try:
            return binding_edit.device_name(str(guid)) or None
        except Exception:  # noqa: BLE001 - the stored name stays
            return None

    def parent_modes(self, mode: str) -> list[str]:
        """The modes `mode` inherits from, nearest first (the hidden root has
        no parent and is not a mode)."""
        from gremlin import shared_state

        modes = getattr(shared_state.current_profile, "modes", None)
        if modes is None:
            return []
        try:
            node = modes.find_mode(mode).parent
        except Exception:  # noqa: BLE001 - no such mode
            return []
        found = []
        while node is not None and node.parent is not None:
            found.append(str(node.value))
            node = node.parent
        return found

    # Fixing a binding (01 S195): the edits are gremlin.binding_edit's.

    def describe(self, handle: int) -> str:
        from gremlin import binding_edit

        return binding_edit.describe(self._row(handle))

    @staticmethod
    def _log_refused(err: Exception) -> None:
        """The log line of a refused edit or undo (as SearchModel._refused
        wrote it): a warning "Search: <why>" with the traceback."""
        import logging

        from gremlin import binding_edit

        if isinstance(err, binding_edit.EditError) and str(err):
            text = str(err)
        else:
            text = "The binding could not be changed. The log has the details."
        logging.getLogger("system").warning("Search: %s", text, exc_info=err)

    def _edited(self, edit: object) -> str | None:
        """Does an edit and keeps its Undo record; None when it worked, else
        why not ("" for no reason of its own)."""

        from gremlin import binding_edit, shared_state

        try:
            record = edit()  # type: ignore[operator]
        except Exception as err:  # noqa: BLE001 - the binding is gone or changed
            self._log_refused(err)
            if isinstance(err, binding_edit.EditError) and str(err):
                return str(err)
            return ""
        if self._undo_profile is not shared_state.current_profile:
            self._undo = []
        self._undo_profile = shared_state.current_profile
        self._undo.append(record)
        return None

    def remove_binding(self, handle: int) -> str | None:
        from gremlin import binding_edit

        return self._edited(lambda: binding_edit.remove_binding(self._row(handle)))

    def change_vjoy_target(
        self, handle: int, vjoy_id: int, kind: str, control: int
    ) -> str | None:
        from gremlin import binding_edit

        return self._edited(
            lambda: binding_edit.change_vjoy_target(
                self._row(handle), int(vjoy_id), str(kind), int(control)
            )
        )

    def _undo_live(self) -> bool:
        """Search's edits can be undone until the profile is saved or closed."""
        from gremlin import shared_state

        profile = shared_state.current_profile
        if not self._undo or profile is None or profile is not self._undo_profile:
            return False
        try:
            return bool(profile.has_unsaved_changes())
        except Exception:  # noqa: BLE001 - no change tracking
            return True

    def can_undo(self) -> bool:
        return self._undo_live()

    def undo(self) -> tuple[str, str]:
        """(done | nothing | ended | refused, why)."""

        from gremlin import binding_edit

        if not self._undo_live():
            if self._undo:
                self._undo = []
                return "ended", ""
            return "nothing", ""
        record = self._undo.pop()
        try:
            binding_edit.undo(record)
        except Exception as err:  # noqa: BLE001 - the profile moved on
            # Refused (the profile is running): it can be undone later.
            if not getattr(record, "done", False):
                self._undo.append(record)
            self._log_refused(err)
            if isinstance(err, binding_edit.EditError) and str(err):
                return "refused", str(err)
            return "refused", ""
        return "done", ""

    # The index.

    def rebuild_open(self) -> None:
        import logging

        from gremlin import shared_state

        try:
            self.index().rebuild_open(shared_state.current_profile)  # type: ignore[attr-defined]
        except Exception:  # noqa: BLE001 - the old rows stay
            logging.getLogger("system").exception(
                "Search: the open profile could not be indexed again"
            )

    def follow(self) -> None:
        """A window opens: the index may be older than it (the toolbar's
        Health count builds it at start-up), so the open profile and the
        Device Library's setups are read again."""
        import logging

        try:
            index = self.index()
            self.rebuild_open()
            refresh = getattr(index, "refresh_sources", None)
            if refresh is not None:
                refresh()
        except Exception:  # noqa: BLE001 - no index: Search shows nothing
            logging.getLogger("system").exception("Search: the index could not start")

    # Listen.

    def listen_start(self) -> bool:
        """Enables the input listener (a stick control, a key); true when OSC
        is listening too (its messages are forwarded)."""
        from gremlin import osc

        if self._listener is None:
            listener = rust_ui.wrap(
                rust_ui.load().new_input_listener_model(), self._owner
            )
            listener.setProperty("eventTypes", ["axis", "button", "hat", "key"])
            listener.setProperty("multipleInputs", False)
            QtCore.QObject.connect(
                listener,
                QtCore.SIGNAL("listeningTerminated(QVariant)"),
                self._on_listened,
            )
            self._listener = listener
        self._listener.setProperty("enabled", True)
        try:
            runtime = osc.OscRuntime()
            on = runtime.listenInfo().get("state") == "listening"
        except Exception:  # noqa: BLE001 - no OSC runtime
            runtime, on = None, False
        if on and runtime is not None:
            runtime.incoming.connect(self._on_osc)
            return True
        return False

    def listen_stop(self, unhook_osc: bool) -> None:
        if self._listener is not None:
            self._listener.setProperty("enabled", False)
        if unhook_osc:
            from gremlin import osc

            try:
                osc.OscRuntime().incoming.disconnect(self._on_osc)
            except (RuntimeError, TypeError):
                pass

    def _on_listened(self, inputs: list) -> None:
        """What a Listen event reads as: (is a key, the input's text, the
        device's label)."""
        from gremlin import common, pairing
        from gremlin.types import InputType

        heard = []
        for event in inputs[:1]:
            # The listener's plain map: `deviceGuid`, `eventType` (the type's name) and
            # `identifier` (a key's scan code and extended flag, or the input's number).
            kind = InputType.to_enum(str(event.get("eventType", "")))
            numbers = event.get("identifier") or []
            ident: object = (
                (int(numbers[0]), bool(numbers[1]))
                if kind == InputType.Keyboard and len(numbers) > 1
                else (numbers[0] if numbers else None)
            )
            try:
                label = common.input_to_ui_string(kind, ident)  # type: ignore[arg-type]
            except Exception:  # noqa: BLE001 - an input with no ui string
                label = str(ident)
            is_key = kind == InputType.Keyboard
            device = (
                ""
                if is_key
                else pairing.device_label(str(event.get("deviceGuid") or ""))
            )
            heard.append((is_key, label, device))
        rust_ui.load().search_listened(heard)

    def _on_osc(self, address: str, _args: object = None, _peer: object = None) -> None:
        rust_ui.load().search_osc(str(address))


@_default_install
def install_search(
    backend: object | None = None, index: object | None = None
) -> object:
    """Connects the Rust SearchModel (the Search window) to the search index
    and to the program's notices (profile, bindings, actions and modes
    changed). The app does it at start-up, before any QML loads; `backend`
    is for tests (a fake with the same methods) and `index` a stand-in index;
    installing again replaces the backend. Returns the backend."""
    from gremlin.signal import signal

    module = rust_ui.load()
    made = backend if backend is not None else _SearchBackend(index)
    module.set_search_backend(made)
    global _search_connected
    if not _search_connected:
        for notice in (
            signal.profileChanged,
            signal.bindingsChanged,
            signal.actionsChanged,
            signal.modesChanged,
        ):
            notice.connect(lambda *_: module.search_notice())
        _search_connected = True
    if isinstance(made, _SearchBackend):
        listener = module.search_index_changed
        try:
            made.index().add_listener(listener)  # type: ignore[attr-defined]
        except Exception:  # noqa: BLE001 - no index yet
            import logging

            logging.getLogger("system").debug(
                "Search: no index to follow", exc_info=True
            )
    return made


# ---- Health window (H11, 01 S197) ------------------------------------------------

_health_connected = False
# Health follows plugging in and out once, from the first window (main thread).
_health_watching = False


def _health_log_refused(err: Exception) -> None:
    """The log line of a refused edit or undo (as HealthModel._refused wrote
    it): a warning "Health: <why>" with the traceback."""
    import logging

    from gremlin import binding_edit

    if isinstance(err, binding_edit.EditError) and str(err):
        text = str(err)
    else:
        text = "The binding could not be changed. The log has the details."
    logging.getLogger("system").warning("Health: %s", text, exc_info=err)


def _health_reason(err: Exception) -> str:
    """Why an edit or undo was refused ("" for no reason of its own)."""
    from gremlin import binding_edit

    if isinstance(err, binding_edit.EditError) and str(err):
        return str(err)
    return ""


class _HealthBackend:
    """What the Rust HealthModel needs from Python. The window's rules (Look
    in, the checks and counts, grouping and folds, the picked lines, the Why
    panel, Copy as text, the fixing calls' answers) are Rust's (native/crates/ui
    health_window.rs). Here stays what needs the program: the index (still
    Python's until the app is Rust), gremlin.health's findings and counts, the
    clipboard, device facts, the binding edits with their Undo records
    (gremlin.binding_edit; a change to several lines is one Undo) and the
    program's notices. A search row crosses as JSON with a handle (`_handle`:
    snapshot number and place); an edit finds the program's own row again by
    it."""

    def __init__(
        self, index: object | None = None, health: object | None = None
    ) -> None:
        self._index = index
        self._health = health
        self._number = 0
        self._rows: tuple = ()
        # One list of binding_edit records per change, for the profile they
        # are on; `_pending` is the change being made.
        self._undo: list[list] = []
        self._undo_profile: object = None
        self._pending: list = []
        self._followers = 0

    def index(self) -> object:
        """The search index (the program's one, unless given)."""
        if self._index is None:
            from gremlin import search_index

            self._index = search_index.default_index()
        return self._index

    def health(self) -> object:
        """gremlin.health (the program's one, unless given)."""
        if self._health is None:
            from gremlin import health

            self._health = health
        return self._health

    # Rows, findings and counts.

    def rows_json(self, known: int) -> tuple[int, str | None]:
        """(snapshot number, rows as JSON); no JSON when the number is
        `known`. The number moves when the index hands out other rows."""
        import json
        import logging

        from gremlin.ui import search_model

        try:
            rows = tuple(self.index().rows())  # type: ignore[attr-defined]
        except Exception:  # noqa: BLE001 - no index yet
            logging.getLogger("system").debug("Health: no rows", exc_info=True)
            rows = ()
        if rows is not self._rows or self._number == 0:
            self._number += 1
            self._rows = rows
        if self._number == known:
            return self._number, None
        out = []
        for i, row in enumerate(rows):
            data = {
                field: search_model._qml(
                    getattr(row, field, search_model._FIELD_DEFAULTS.get(field))
                )
                for field, _ in search_model.ROW_FIELDS
            }
            data["_handle"] = (self._number << _HANDLE_BITS) | i
            out.append(data)
        return self._number, json.dumps(out)

    def _row(self, handle: int) -> object:
        number, place = handle >> _HANDLE_BITS, handle & ((1 << _HANDLE_BITS) - 1)
        if number != self._number or not 0 <= place < len(self._rows):
            raise LookupError("the row is gone")
        return self._rows[place]

    def findings_json(self, handles: list[int]) -> str:
        """Each row's findings as [{check, why, fix}]; none for a row health
        can't read."""
        import json
        import logging

        health = self.health()
        out: list[list[dict[str, str]]] = []
        for handle in handles:
            try:
                found = tuple(health.findings(self._row(handle)))  # type: ignore[attr-defined]
                out.append(
                    [
                        {"check": f.check, "why": str(f.why), "fix": str(f.fix)}
                        for f in found
                    ]
                )
            except Exception:  # noqa: BLE001 - a row health can't read
                logging.getLogger("system").debug(
                    "Health: no findings for a row", exc_info=True
                )
                out.append([])
        return json.dumps(out)

    def counts_json(self, handles: list[int]) -> str | None:
        import json
        import logging

        try:
            rows = [self._row(h) for h in handles]
            return json.dumps(dict(self.health().counts(rows)))  # type: ignore[attr-defined]
        except Exception:  # noqa: BLE001
            logging.getLogger("system").debug("Health: no counts", exc_info=True)
            return None

    # Clipboard and device facts.

    def set_clipboard(self, text: str) -> None:
        from gremlin.ui import search_model

        search_model._set_clipboard(text)

    def device_name(self, guid: str) -> str | None:
        from gremlin import binding_edit

        try:
            return binding_edit.device_name(str(guid)) or None
        except Exception:  # noqa: BLE001 - the stored name stays
            return None

    # Fixing bindings (01 S195 edits, S197 several at once, one Undo).

    def describe(self, handle: int) -> str:
        from gremlin import binding_edit

        return binding_edit.describe(self._row(handle))

    def _edit(self, edit: object) -> str | None:
        """Does one edit and keeps its record for the change being made;
        None when it worked, else why not ("" for no reason of its own)."""
        try:
            self._pending.append(edit())  # type: ignore[operator]
        except Exception as err:  # noqa: BLE001 - the binding is gone or changed
            _health_log_refused(err)
            return _health_reason(err)
        return None

    def remove_binding(self, handle: int) -> str | None:
        from gremlin import binding_edit

        return self._edit(lambda: binding_edit.remove_binding(self._row(handle)))

    def change_vjoy_target(
        self, handle: int, vjoy_id: int, kind: str, control: int
    ) -> str | None:
        from gremlin import binding_edit

        return self._edit(
            lambda: binding_edit.change_vjoy_target(
                self._row(handle), int(vjoy_id), str(kind), int(control)
            )
        )

    def finish_edits(self) -> None:
        """What was done becomes one Undo entry."""
        from gremlin import shared_state

        done, self._pending = self._pending, []
        if not done:
            return
        if self._undo_profile is not shared_state.current_profile:
            self._undo = []
        self._undo_profile = shared_state.current_profile
        self._undo.append(done)

    def can_undo(self) -> bool:
        """Undo lasts until the profile is saved or closed."""
        from gremlin import shared_state

        profile = shared_state.current_profile
        if not self._undo or profile is None or profile is not self._undo_profile:
            return False
        try:
            return bool(profile.has_unsaved_changes())
        except Exception:  # noqa: BLE001 - no change tracking
            return True

    def undo(self) -> tuple[str, str]:
        """Takes back the last change, all its lines:
        (done | nothing | ended | refused, why)."""
        from gremlin import binding_edit

        if not self.can_undo():
            if self._undo:
                self._undo = []
                return "ended", ""
            return "nothing", ""
        group = self._undo.pop()
        while group:
            record = group[-1]
            try:
                binding_edit.undo(record)
            except Exception as err:  # noqa: BLE001 - refused (running): try later
                if not getattr(record, "done", False):
                    self._undo.append(group)
                _health_log_refused(err)
                return "refused", _health_reason(err)
            group.pop()
        return "done", ""

    # The index and Health's results.

    def rebuild_open(self) -> None:
        import logging

        from gremlin import shared_state

        try:
            self.index().rebuild_open(shared_state.current_profile)  # type: ignore[attr-defined]
        except Exception:  # noqa: BLE001 - the old rows stay
            logging.getLogger("system").exception(
                "Health: the open profile could not be indexed again"
            )

    def follow(self) -> None:
        """A window opens: follows device changes (once), reads the index
        again (the toolbar's Health count builds it at start-up) and follows
        Health's results."""
        import logging

        log = logging.getLogger("system")
        global _health_watching
        if not _health_watching:
            try:
                self.health().watch_devices()  # type: ignore[attr-defined]
                _health_watching = True
            except Exception:  # noqa: BLE001 - no device events (tests, early start)
                log.debug("Health: device changes not followed", exc_info=True)
        try:
            self.rebuild_open()
            refresh = getattr(self.index(), "refresh_sources", None)
            if refresh is not None:
                refresh()
        except Exception:  # noqa: BLE001 - the old rows stay
            log.exception("Health: the index could not be read again")
        try:
            self.health().on_changed(self._changed)  # type: ignore[attr-defined]
            self._followers += 1
        except Exception:  # noqa: BLE001 - no health: the list stays as it is
            log.exception("Health: could not follow the results")

    def unfollow(self) -> None:
        """A window closes: the last one stops following Health's results."""
        self._followers = max(0, self._followers - 1)
        if self._followers:
            return
        try:
            self.health().remove_listener(self._changed)  # type: ignore[attr-defined]
        except Exception:  # noqa: BLE001
            pass

    def _changed(self) -> None:
        """Health's results changed (any thread)."""
        rust_ui.load().health_changed()


@_default_install
def install_health(
    backend: object | None = None,
    index: object | None = None,
    health: object | None = None,
) -> object:
    """Connects the Rust HealthModel (the Health window) to the search index,
    gremlin.health and the program's notices (profile, bindings, actions and
    modes changed). The app does it at start-up, before any QML loads;
    `backend` is for tests (a fake with the same methods), `index` and
    `health` stand-ins; installing again replaces the backend. Returns the
    backend."""
    from gremlin.signal import signal

    module = rust_ui.load()
    made = backend if backend is not None else _HealthBackend(index, health)
    module.set_health_backend(made)
    global _health_connected
    if not _health_connected:
        for notice in (
            signal.profileChanged,
            signal.bindingsChanged,
            signal.actionsChanged,
            signal.modesChanged,
        ):
            notice.connect(lambda *_: module.health_notice())
        _health_connected = True
    return made


# ---- Auto Mapping Tool lists (H18, 08 S90) ---------------------------------------

_auto_mapping_tool_connected = False


class _AutoMappingToolBackend:
    """What the Rust AutoMappingToolInputModel and AutoMappingToolOutputModel
    need from Python: the two lists. Which modules are listed (the registry's
    claimed input modules, one per device, and the vJoy output modules of the
    output layer) stays with the module owner
    (gremlin.modules.auto_mapping_tool, page 03); the Rust lists show what it
    returns."""

    @staticmethod
    def _rows(
        rows: list[dict],
    ) -> list[tuple[str, str, str | None, int | None]]:
        return [
            (row["name"], row["slug"], row.get("guid"), row.get("vjoyId"))
            for row in rows
        ]

    def input_modules(self) -> list[tuple[str, str, str | None, int | None]]:
        from gremlin.modules.auto_mapping_tool import input_modules

        return self._rows(input_modules())

    def output_modules(self) -> list[tuple[str, str, str | None, int | None]]:
        from gremlin.modules.auto_mapping_tool import output_modules

        return self._rows(output_modules())


@_default_install
def install_auto_mapping_tool(backend: object | None = None) -> None:
    """Connects the Rust AutoMappingToolInputModel and
    AutoMappingToolOutputModel (Tools > Mapping > Auto Mapping Tool) to the
    module owner, and their re-reads to the notices the Python lists followed:
    profileChanged, configChanged, moduleFilesChanged and the device change.
    The app does it at start-up, before any QML loads; `backend` is for tests;
    installing again replaces the backend."""
    from gremlin import event_handler
    from gremlin.signal import signal

    module = rust_ui.load()
    module.set_auto_mapping_tool_backend(
        backend if backend is not None else _AutoMappingToolBackend()
    )
    global _auto_mapping_tool_connected
    if not _auto_mapping_tool_connected:
        signal.profileChanged.connect(module.auto_mapping_tool_changed)
        signal.configChanged.connect(module.auto_mapping_tool_changed)
        signal.moduleFilesChanged.connect(module.auto_mapping_tool_changed)
        event_handler.EventListener().device_change_event.connect(
            module.auto_mapping_tool_changed
        )
        _auto_mapping_tool_connected = True


# ---- H25: Tools (the Auto Mapping Tool dialog's createMappings) ------------------

# The Auto Mapping Tool's own settings (gremlin.ui.shell_option registers them).
_TOOLS_KEY = ("auto-mapping-tool", "mapper")


class _ToolsBackend:
    """What the Rust Tools object needs from Python: the mapper, the notices
    and the remembered Overwrite choice, each the call the Python class made
    (frozen copy: native/crates/ui/src/tools_window/testdata/frozen_tools.py)."""

    def profile_open(self) -> bool:
        from gremlin import shared_state

        return shared_state.current_profile is not None

    def run_mapper(
        self,
        mode: str,
        sources: list[str],
        dests: list[str],
        overwrite: bool,
        repeat: bool,
        claim_outputs: bool,
        toolbar_mode: str,
    ) -> str:
        from gremlin import auto_mapping_tool, shared_state

        mapper = auto_mapping_tool.AutoMappingTool(
            cast("Profile", shared_state.current_profile)
        )
        return mapper.generate_module_mappings(
            sources,
            dests,
            auto_mapping_tool.AutoMappingToolOptions(
                mode, repeat, overwrite, claim_outputs, toolbar_mode
            ),
        )

    def emit_changed(self) -> None:
        from gremlin import signal

        signal.signal.profileChanged.emit()
        signal.signal.reloadCurrentInputItem.emit()
        signal.signal.configChanged.emit()

    def remember_overwrite(self) -> bool:
        from gremlin import config

        cfg = config.Configuration()
        return bool(
            cfg.exists(*_TOOLS_KEY, "remember-overwrite")
            and cfg.value(*_TOOLS_KEY, "remember-overwrite")
        )

    def set_overwrite_used(self, overwrite: bool) -> None:
        from gremlin import config

        config.Configuration().set(
            *_TOOLS_KEY, "overwrite-used-inputs", bool(overwrite)
        )

    def overwrite_used(self) -> bool:
        from gremlin import config

        cfg = config.Configuration()
        if cfg.exists(*_TOOLS_KEY, "overwrite-used-inputs"):
            return bool(cfg.value(*_TOOLS_KEY, "overwrite-used-inputs"))
        return False


@_default_install
def install_tools(backend: object | None = None) -> None:
    """Connects the Rust Tools object (the Auto Mapping Tool dialog) to the
    mapper, the notices and the settings. The app does it at start-up, before
    any QML loads; `backend` is for tests; installing again replaces it."""
    rust_ui.load().set_tools_backend(
        backend if backend is not None else _ToolsBackend()
    )


# ---- H25: WindowPlacement (where windows reopen, pane and Appearance settings) ----


class _PlacementBackend:
    """What the Rust WindowPlacement needs from Python: the program settings
    it keeps (gremlin.ui.window_placement's `_ensure` and keys, `global/internal`)
    and the address of the main window. The module's functions stay in Python
    for the code that reads the same settings."""

    def ensure(self) -> None:
        from gremlin.ui import window_placement

        window_placement._ensure()

    def value(self, key: str) -> str:
        import json

        from gremlin.config import Configuration
        from gremlin.ui import window_placement as wp

        return json.dumps(Configuration().value(wp.SECTION, wp.GROUP, key))

    def set(self, key: str, json_text: str) -> None:
        import json

        from gremlin.config import Configuration
        from gremlin.ui import window_placement as wp

        Configuration().set(wp.SECTION, wp.GROUP, key, json.loads(json_text))

    def main_window_address(self) -> int:
        import shiboken6
        from PySide6 import QtGui

        window = getattr(QtGui.QGuiApplication.instance(), "main_window", None)
        if window is None or not shiboken6.isValid(window):
            return 0
        return int(shiboken6.getCppPointer(window)[0])


@_default_install
def install_window_placement(backend: object | None = None) -> None:
    """Connects the Rust WindowPlacement (every window and page that remembers
    its place) to the program settings. The app does it at start-up, before any
    QML loads; `backend` is for tests; installing again replaces it."""
    rust_ui.load().set_window_placement_backend(
        backend if backend is not None else _PlacementBackend()
    )


# ---- Scripts page (H20, 04 S84-S89, S96) ------------------------------------------

_scripts_connected = False

# The Rust Kind order (native/crates/ui scripts_window.rs): what each variable class is.
_SCRIPT_KINDS: tuple[str, ...] = (
    "BoolVariable",
    "FloatVariable",
    "IntegerVariable",
    "KeyboardVariable",
    "LogicalDeviceVariable",
    "OscInputVariable",
    "ModeVariable",
    "SelectionVariable",
    "StringVariable",
    "PhysicalInputVariable",
    "VirtualInputVariable",
)


class _ScriptsBackend:
    """What the Rust ScriptListModel and the 11 variable models (Options >
    Scripts) need from Python. Their rules (which signal follows which write,
    written only when different, the Record label, the missing OSC input shown
    last, the Esc-held events) are Rust's (native/crates/ui scripts_window.rs).
    The scripts, their variables and the manager that adds, removes and renames
    them stay here (profile.ScriptManager, user_script) until the script host
    owns them. A variable is known to Rust by a handle (what `variable()`
    gives back); the handles stay valid for the life of this backend. Calls
    raise what Python raised; Rust logs it."""

    def __init__(self, manager: Callable[[], object] | None = None) -> None:
        self._manager_source = manager
        self._vars: list[object] = []
        self._ids: dict[int, int] = {}

    # ---- the list ----

    def _manager(self) -> Any:  # noqa: ANN401
        if self._manager_source is not None:
            return self._manager_source()
        from gremlin import shared_state

        return cast(Any, shared_state.current_profile).scripts

    def _handle(self, var: object) -> int:
        found = self._ids.get(id(var))
        if found is None or self._vars[found] is not var:
            self._vars.append(var)
            found = len(self._vars) - 1
            self._ids[id(var)] = found
        return found

    def _var(self, handle: int) -> Any:  # noqa: ANN401
        return self._vars[handle]

    def script_count(self) -> int:
        return len(self._manager().scripts)

    def script_text(self, row: int, field: str) -> str:
        script = self._manager().scripts[row]
        if field == "path":
            return str(script.path)
        if field == "name":
            return str(script.name)
        return str(script.shown_load_error)

    def script_starting(self, row: int) -> bool:
        return bool(self._manager().scripts[row].starting)

    def script_variables(self, row: int) -> list[int]:
        script = self._manager().scripts[row]
        return [self._handle(v) for v in script.shown_variables.values()]

    def kind(self, handle: int) -> int:
        """The index of the model the variable's class has (`KeyError` for a
        class without one)."""
        from gremlin import user_script

        cls = type(self._var(handle))
        names = {getattr(user_script, n): i for i, n in enumerate(_SCRIPT_KINDS)}
        return names[cls]

    def add_script(self, qml_url: str) -> None:
        from gremlin.ui.util import to_local_path

        self._manager().add_script(to_local_path(qml_url))

    def index_of(self, path: str, name: str) -> int:
        from pathlib import Path

        return int(self._manager().index_of(Path(path), name))

    def remove_script(self, path: str, name: str) -> None:
        from pathlib import Path

        self._manager().remove_script(Path(path), name)

    def rename_script(self, path: str, old_name: str, new_name: str) -> None:
        from pathlib import Path

        self._manager().rename_script(Path(path), old_name, new_name)

    # ---- every variable ----

    def info(self, handle: int) -> tuple[str, str, str, bool]:
        v = self._var(handle)
        return (v.description, v.name, v.xml_tag, bool(v.is_optional))

    def is_valid(self, handle: int) -> bool:
        return bool(self._var(handle).is_valid())

    def value(self, handle: int) -> object:
        return self._var(handle).value

    def set_value(self, handle: int, value: object) -> None:
        self._var(handle).value = value

    def range(self, handle: int) -> tuple[float, float]:
        v = self._var(handle)
        return (float(v.min_value), float(v.max_value))

    def options(self, handle: int) -> list[str]:
        return list(self._var(handle).options)

    def valid_types(self, handle: int) -> list[str]:
        from gremlin.types import InputType

        return [InputType.to_string(t) for t in self._var(handle).valid_types]

    # ---- keyboard ----

    def key_name(self, handle: int) -> str | None:
        key = self._var(handle).value
        return None if key is None else str(key.name)

    def set_key(self, handle: int, identifier: list[int]) -> None:
        from gremlin import keyboard

        self._var(handle).value = keyboard.key_from_code(
            identifier[0], bool(identifier[1])
        )

    # ---- logical device ----

    @staticmethod
    def _resolve_logical(uid: str | None, input_type: Any, input_id: int) -> Any:  # noqa: ANN401
        """Shared Logical Device reference resolver (D-04-LD-FILE)."""
        try:
            from gremlin.logical_device import resolve_logical_reference
        except ImportError:
            from action_plugins.map_to_logical_device import resolve_logical_reference
        return resolve_logical_reference(uid, input_type, input_id)

    def ld_label(self, handle: int) -> str:
        return str(self._var(handle).value.label)

    def ld_shown(self, handle: int) -> tuple[str, int]:
        """The control the variable shows: the one its stored uid names now,
        else the saved type and number."""
        from gremlin.types import InputType

        v = self._var(handle)
        input_type, input_id = v._identifier.type, v._identifier.id
        uid = getattr(v, "uid", None)
        if uid and input_id is not None:
            ident, _ = self._resolve_logical(uid, input_type, input_id)
            if ident is not None:
                input_type, input_id = ident.type, ident.id
        return (InputType.to_string(input_type), cast(int, input_id))

    def ld_choose(self, handle: int, input_type: str, input_id: int) -> bool:
        from gremlin.logical_device import LogicalDevice
        from gremlin.types import InputType

        v = self._var(handle)
        chosen = InputType.to_enum(input_type)
        if chosen not in v.valid_types:
            return False
        v.value = LogicalDevice.Input.Identifier(chosen, input_id)
        # The variable points at the chosen control's permanent id (D-04-LD-FILE).
        try:
            v.uid = LogicalDevice().uid_of(chosen, input_id)
        except AttributeError:
            pass  # data class without a stored uid
        return True

    @staticmethod
    def identifier_object(parent: int, input_type: str, input_id: int) -> int:
        """A new InputIdentifier (Python's QObject, the Logical Device's
        control) owned by the QObject at address `parent`; its address."""
        import shiboken6

        from gremlin.logical_device import LogicalDevice
        from gremlin.types import InputType
        from gremlin.ui.device import InputIdentifier

        owner = cast(Any, shiboken6.wrapInstance(parent, QtCore.QObject))
        made = InputIdentifier(
            LogicalDevice.device_guid, InputType.to_enum(input_type), input_id, owner
        )
        return int(shiboken6.getCppPointer(made)[0])

    @staticmethod
    def identifier_fields(address: int) -> tuple[str, int]:
        import shiboken6

        from gremlin.types import InputType

        found = shiboken6.wrapInstance(address, QtCore.QObject)
        return (InputType.to_string(found.input_type), int(found.input_id))  # type: ignore[attr-defined]

    # ---- OSC input ----

    def osc_choices(self, handle: int) -> list[tuple[str, str]]:
        return [(r.uid, r.label) for r in self._var(handle).choices()]

    def osc_is_missing(self, handle: int) -> bool:
        return bool(self._var(handle).is_missing())

    def osc_uid(self, handle: int) -> str | None:
        return self._var(handle).uid  # type: ignore[no-any-return]

    def set_osc_uid(self, handle: int, uid: str) -> None:
        self._var(handle).uid = uid

    # ---- physical input ----

    def physical_label(self, handle: int) -> str:
        from gremlin.ui.device import InputIdentifier

        return str(InputIdentifier(*self._var(handle).value).label)

    def set_physical(
        self, handle: int, device_guid: str, event_type: str, identifier: int
    ) -> None:
        import uuid

        from gremlin.types import InputType

        self._var(handle).value = (
            uuid.UUID(device_guid),
            InputType.to_enum(event_type),
            identifier,
        )

    # ---- vJoy input ----

    @staticmethod
    def canonical_input_type(text: str) -> str:
        from gremlin.types import InputType

        return InputType.to_string(InputType.to_enum(text))

    def virtual_type(self, handle: int) -> str:
        from gremlin.types import InputType

        return InputType.to_string(self._var(handle)._input_type)

    def set_virtual_type(self, handle: int, input_type: str) -> None:
        from gremlin.types import InputType

        self._var(handle)._input_type = InputType.to_enum(input_type)

    def virtual_input_id(self, handle: int) -> int:
        return int(self._var(handle).input_id)

    def set_virtual_input_id(self, handle: int, value: int) -> None:
        self._var(handle)._input_id = value

    def vjoy_id(self, handle: int) -> int:
        return int(self._var(handle).vjoy_id)

    def set_vjoy_id(self, handle: int, value: int) -> None:
        self._var(handle)._vjoy_id = value


@_default_install
def install_scripts(backend: object | None = None) -> None:
    """Connects the Rust ScriptListModel and variable models (Options >
    Scripts) to the profile's scripts and to the "a script finished starting"
    notice. The app does it at start-up, before any QML loads; `backend` is
    for tests (an object with the same methods, e.g. a _ScriptsBackend over
    one manager); installing again replaces the backend."""
    from gremlin import user_script

    module = rust_ui.load()
    module.set_scripts_backend(backend if backend is not None else _ScriptsBackend())
    global _scripts_connected
    if not _scripts_connected:
        user_script.start_notifier.started.connect(module.scripts_started)
        _scripts_connected = True


def scripts_changed() -> None:
    """The open profile (or its scripts) changed: every Rust ScriptListModel
    shows the scripts again. Does nothing before the Rust module is loaded."""
    if _scripts_connected:
        rust_ui.load().scripts_changed()  # type: ignore[attr-defined]


# ---- Live Log Reader, Trace tab, Save Diagnostics, red debug mode (H16, 01 S125) ----

_live_log_connected = False


class _LiveLogBackend:
    """What the Rust LiveLog and DebugLog (Live Log Reader, Config and Debug
    tabs) need from Python. The rules (the stamp check, the 512 KB tail, the
    entries and filters, All logs, the Live session and its 20,000 rows, the
    HTML) are Rust's (native/crates/ui live_log_window.rs). The files, the
    settings, the log feed, the activity log and the logging handlers stay
    here until stage J."""

    @staticmethod
    def logs_dir() -> str:
        from gremlin.util import logs_dir

        return str(logs_dir())

    @staticmethod
    def activity_path() -> str:
        from gremlin import activity_log

        return str(activity_log.log_path())

    @staticmethod
    def stat(path: str) -> tuple[int, int] | None:
        try:
            found = Path(path).stat()
        except OSError:
            return None
        return (found.st_size, found.st_mtime_ns)

    @staticmethod
    def is_file(path: str) -> bool:
        return Path(path).is_file()

    @staticmethod
    def read_from(path: str, offset: int) -> bytes | None:
        try:
            with Path(path).open("rb") as handle:
                handle.seek(offset)
                return handle.read()
        except OSError:
            return None

    @staticmethod
    def write_text(path: str, text: str) -> bool:
        try:
            Path(path).write_text(text, encoding="utf-8")
        except OSError:
            return False
        return True

    @staticmethod
    def load_choice(name: str) -> str:
        from gremlin.ui import live_debug

        return live_debug._load_choice(name, "")

    @staticmethod
    def save_choice(name: str, value: str) -> None:
        from gremlin.ui import live_debug

        live_debug._save_choice(name, value)

    @staticmethod
    def start_empty() -> bool:
        from gremlin.ui import live_debug

        return live_debug.start_empty()

    @staticmethod
    def set_start_empty(value: bool) -> None:
        from gremlin.ui import live_debug

        live_debug.set_start_empty(value)

    @staticmethod
    def logging_on() -> bool:
        from gremlin.ui import live_debug

        return live_debug.logging_on()

    @staticmethod
    def profile_running() -> bool:
        from gremlin.ui import live_debug

        return live_debug._profile_running()

    @staticmethod
    def hms() -> str:
        import time

        return time.strftime("%H:%M:%S")

    @staticmethod
    def feed_last_seq() -> int:
        from gremlin import log_feed

        return log_feed.last_seq()

    @staticmethod
    def feed_start() -> None:
        from gremlin import log_feed

        log_feed.start()

    @staticmethod
    def feed_stop() -> None:
        from gremlin import log_feed

        log_feed.stop()

    @staticmethod
    def feed_entries_after(seq: int) -> list[tuple[int, str, str, int]]:
        from gremlin import log_feed

        return [
            (e.rank, e.source, e.text, e.seq) for e in log_feed.entries_after(seq)
        ]

    @staticmethod
    def feed_clear() -> None:
        from gremlin import log_feed

        log_feed.clear()

    @staticmethod
    def truncate_through_handler(key: str, path: str) -> bool:
        import logging
        import os

        done = False
        for handler in logging.getLogger(key).handlers:
            name = getattr(handler, "baseFilename", "")
            stream = getattr(handler, "stream", None)
            if stream is None or os.path.normcase(name) != os.path.normcase(path):
                continue
            handler.acquire()
            try:
                stream.flush()
                stream.seek(0)
                stream.truncate()
                done = True
            except (OSError, ValueError):
                pass
            finally:
                handler.release()
        return done

    @staticmethod
    def write_empty(path: str) -> None:
        try:
            if Path(path).is_file():
                Path(path).write_bytes(b"")
        except OSError:
            pass

    @staticmethod
    def activity_flush() -> None:
        from gremlin import activity_log

        activity_log.flush()

    @staticmethod
    def activity_empty(path: str) -> bool:
        from gremlin import activity_log

        try:
            activity_log.empty(Path(path))
        except OSError:
            return False
        return True


class _InputMonitorBackend:
    """The Input Monitor capture (gremlin.input_monitor) for the Rust
    InputMonitor (Live Log Reader, Input Monitor tab)."""

    @staticmethod
    def enabled() -> bool:
        from gremlin import input_monitor

        return input_monitor.enabled()

    @staticmethod
    def set_enabled(on: bool) -> None:
        from gremlin import input_monitor

        input_monitor.set_enabled(on)

    @staticmethod
    def version() -> int:
        from gremlin import input_monitor

        return input_monitor.version()

    @staticmethod
    def entries() -> list[tuple[bool, str]]:
        from gremlin import input_monitor

        return [
            (kind == input_monitor.RAN, text) for kind, text in input_monitor.entries()
        ]

    @staticmethod
    def clear() -> None:
        from gremlin import input_monitor

        input_monitor.clear()

    @staticmethod
    def profile_running() -> bool:
        from gremlin.ui import live_debug

        return live_debug._profile_running()


class _TraceBackend:
    """The trace owner (gremlin.trace) and where each control goes
    (gremlin.trace_targets) for the Rust TraceView and TraceSwitch. Devices
    cross as str(uuid); the uuids of the last connected_devices() list are
    kept so trace_targets.targets gets the uuid it takes."""

    def __init__(self) -> None:
        self._uids: dict[str, object] = {}

    def _uid(self, device: str) -> object:
        return self._uids.get(device, device)

    @staticmethod
    def enabled() -> bool:
        from gremlin import trace

        return trace.enabled()

    @staticmethod
    def set_enabled(on: bool) -> None:
        from gremlin import trace

        trace.set_enabled(bool(on))

    @staticmethod
    def since() -> float | None:
        from gremlin import trace

        return trace.since()

    @staticmethod
    def now() -> float:
        import time

        return time.time()

    @staticmethod
    def local_hms(t: float) -> str:
        from datetime import datetime

        return datetime.fromtimestamp(t).strftime("%H:%M:%S")

    @staticmethod
    def notice() -> str:
        from gremlin import trace

        return trace.notice()

    @staticmethod
    def clear_notice() -> None:
        from gremlin import trace

        trace.clear_notice()

    @staticmethod
    def file_size() -> int:
        from gremlin import trace

        return trace.file_size()

    @staticmethod
    def file_path() -> str:
        from gremlin import trace

        return str(trace.file_path())

    @staticmethod
    def main_is_file() -> bool:
        from gremlin import trace

        return trace.file_path().is_file()

    @staticmethod
    def _older() -> Path:
        from gremlin import trace

        return trace.file_path().with_name(trace.FILE_NAME + ".1")

    def older_is_file(self) -> bool:
        return self._older().is_file()

    def older_size(self) -> int | None:
        try:
            return self._older().stat().st_size
        except OSError:
            return None

    @staticmethod
    def max_mb() -> int:
        from gremlin import trace

        return trace.max_mb()

    @staticmethod
    def axis_rate() -> float:
        from gremlin import trace

        return float(trace.axis_rate())

    @staticmethod
    def version() -> int:
        from gremlin import trace

        return trace.version()

    @staticmethod
    def lines() -> list[tuple[str, str, str, str, bool]]:
        from gremlin import trace

        return trace.lines()

    @staticmethod
    def keep_on() -> bool:
        from gremlin import trace

        return trace.keep_on()

    @staticmethod
    def set_keep_on(on: bool) -> None:
        from gremlin import trace

        trace.set_keep_on(bool(on))

    def connected_devices(self) -> list[tuple[str, str, list[int], int, int]]:
        from gremlin import trace_targets

        found = trace_targets.connected_devices()
        self._uids = {str(uid): uid for uid, *_rest in found}
        return [
            (str(uid), name, list(axes), buttons, hats)
            for uid, name, axes, buttons, hats in found
        ]

    def targets(self, device: str) -> dict[tuple[str, int], str]:
        from gremlin import trace_targets

        return trace_targets.targets(self._uid(device))  # type: ignore[arg-type]

    def device_ticks(self, device: str) -> tuple[bool, list[int], list[int], list[int]]:
        from gremlin import trace

        ticks = trace.device_ticks(self._uid(device))
        return (
            bool(ticks["all"]),
            sorted(ticks["axis"]),
            sorted(ticks["button"]),
            sorted(ticks["hat"]),
        )

    def oos_ticked(self, device: str) -> bool:
        from gremlin import trace

        return trace.oos_ticked(self._uid(device))

    @staticmethod
    def hidhide_ticked() -> bool:
        from gremlin import trace

        return trace.hidhide_ticked()

    @staticmethod
    def screen_saver_ticked() -> bool:
        from gremlin import trace

        return trace.screen_saver_ticked()

    @staticmethod
    def window_ticked() -> bool:
        from gremlin import trace

        return trace.window_ticked()

    @staticmethod
    def timing_ticked() -> bool:
        from gremlin import trace

        return trace.timing_ticked()

    @staticmethod
    def osc_ticked() -> list[str]:
        from gremlin import trace

        return trace.osc_ticked()

    @staticmethod
    def set_device(device: str, on: bool) -> None:
        from gremlin import trace

        trace.set_device(device, on)

    @staticmethod
    def set_tick(device: str, kind: str, index: int, on: bool) -> None:
        from gremlin import trace

        trace.set_tick(device, kind, index, on)

    @staticmethod
    def set_oos(device: str, on: bool) -> None:
        from gremlin import trace

        trace.set_oos(device, on)

    @staticmethod
    def set_hidhide(on: bool) -> None:
        from gremlin import trace

        trace.set_hidhide(on)

    @staticmethod
    def set_screen_saver(on: bool) -> None:
        from gremlin import trace

        trace.set_screen_saver(on)

    @staticmethod
    def set_window(on: bool) -> None:
        from gremlin import trace

        trace.set_window(on)

    @staticmethod
    def set_timing(on: bool) -> None:
        from gremlin import trace

        trace.set_timing(on)

    @staticmethod
    def set_osc(area: str, on: bool) -> None:
        from gremlin import trace

        trace.set_osc(area, on)

    @staticmethod
    def set_osc_all(on: bool) -> None:
        from gremlin import trace

        trace.set_osc_all(on)

    @staticmethod
    def clear_view() -> None:
        from gremlin import trace

        trace.clear_view()

    @staticmethod
    def clear_file() -> str:
        from gremlin import trace

        return trace.clear_file()

    @staticmethod
    def set_max_mb(text: str) -> str:
        from gremlin import trace

        return trace.set_max_mb(text)

    @staticmethod
    def set_axis_rate(text: str) -> str:
        from gremlin import trace

        return trace.set_axis_rate(text)


class _DiagnosticsBackend:
    """gremlin.diagnostics for the Rust Diagnostics (Save Diagnostics, 01
    S132): what a zip holds and writing it. The worker that writes it is a
    Rust gremlin_core thread ("Save diagnostics")."""

    @staticmethod
    def to_local_path(url: str) -> str:
        from gremlin.ui.util import to_local_path

        return str(to_local_path(url))

    @staticmethod
    def collect(include_profile: bool) -> object | None:
        import logging

        from gremlin import diagnostics

        try:
            return diagnostics.collect(bool(include_profile))
        except Exception:
            logging.getLogger("system").exception("Diagnostics: collect failed")
            return None

    @staticmethod
    def failure_text(dest: str) -> str:
        from gremlin import diagnostics

        return diagnostics.failure_text(Path(dest))

    @staticmethod
    def save(plan: object, dest: str) -> tuple[bool, str]:
        from gremlin import diagnostics

        return diagnostics.save(plan, Path(dest))  # type: ignore[arg-type]

    @staticmethod
    def desktop_folder() -> str:
        from gremlin import diagnostics

        return str(diagnostics.desktop_folder())

    @staticmethod
    def default_file() -> str:
        from gremlin import diagnostics

        return str(diagnostics.desktop_folder() / diagnostics.default_name())


class _DebugModeBackend:
    """What red debug mode reads: the Live log feed, tracing and the saved
    Diagnostic logs level."""

    @staticmethod
    def feed_active() -> bool:
        from gremlin import log_feed

        return log_feed.active()

    @staticmethod
    def tracing() -> bool:
        from gremlin import trace

        return trace.enabled()

    @staticmethod
    def saved_level() -> str | None:
        from gremlin.config import Configuration
        from gremlin.log_level import LOG_GROUP, LOG_NAME, LOG_SECTION

        cfg = Configuration()
        if not cfg.exists(LOG_SECTION, LOG_GROUP, LOG_NAME):
            return None
        value = cfg.value(LOG_SECTION, LOG_GROUP, LOG_NAME)
        return None if value is None else str(value)


@_default_install
def install_live_log(
    log: object | None = None,
    monitor: object | None = None,
    trace_backend: object | None = None,
    diagnostics: object | None = None,
    debug_mode: object | None = None,
) -> None:
    """Connects the Rust Live Log Reader models (LiveLog, DebugLog,
    InputMonitor, TraceView, TraceSwitch), Diagnostics and DebugMode to
    Python, and the trace owner's, log feed's and log level's change notices
    to them. The app does it at start-up, before any QML loads; the
    arguments are for tests (fakes with the same methods); installing again
    replaces the backends."""
    from gremlin import log_feed, trace

    module = rust_ui.load()
    module.set_live_log_backends(
        log if log is not None else _LiveLogBackend(),
        monitor if monitor is not None else _InputMonitorBackend(),
        trace_backend if trace_backend is not None else _TraceBackend(),
        diagnostics if diagnostics is not None else _DiagnosticsBackend(),
        debug_mode if debug_mode is not None else _DebugModeBackend(),
    )
    global _live_log_connected
    if not _live_log_connected:
        from gremlin.ui.log_option import _notifier

        trace.on_change(module.trace_changed)
        log_feed.add_listener(module.debug_mode_changed)
        _notifier().changed.connect(module.debug_mode_changed)
        _live_log_connected = True


# ---- Xbox page (H19, 06) ---------------------------------------------------------

_xbox_page_connected = False
_VIGEM_DOWNLOAD = "https://github.com/nefarius/ViGEmBus/releases"


def _xbox_input_text(device_id: str, item: object) -> str:
    """Readable input name: "Button 1", or "Button 1 — Name" for a named
    Logical Device input."""
    from gremlin.pairing import device_label
    from gremlin.types import InputType

    input_type = getattr(item, "input_type", None)
    try:
        number = int(item.input_id)  # type: ignore[attr-defined]
    except (TypeError, ValueError):
        return str(getattr(item, "input_id", ""))
    if device_label(device_id) == "Logical Device":
        from gremlin.logical_device import LogicalDevice

        logical = LogicalDevice()
        ident = LogicalDevice.Input.Identifier(input_type, number)
        if logical.exists(ident):
            return logical[ident].choice_label
    try:
        kind = InputType.to_string(input_type).capitalize()  # type: ignore[arg-type]
    except Exception:
        kind = "Input"
    return f"{kind} {number}"


class _XboxBackend:
    """What the Rust Xbox page (XboxDriverStatus, XboxOutputListModel,
    XboxPadSectionsModel, XboxPadChipsModel, XboxPadLive) needs from Python.
    The rules (rows, filters, chips, sections, live values) are Rust's
    (native/crates/ui xbox_device_window.rs). Python keeps the open profile's
    usages, the readable names, the output module and the two places the page
    opens. Only the inputs that have a Map to Xbox are handed over: the page
    shows nothing for the others."""

    @staticmethod
    def devices() -> list[tuple[str, str, list[tuple[str, int | None, str, list]]]]:
        from gremlin import shared_state
        from gremlin.pairing import device_label
        from gremlin.types import InputType
        from gremlin.ui.xbox_maps import xbox_maps_for_item

        profile = shared_state.current_profile
        if profile is None:
            return []
        kinds: dict[object, str] = {
            InputType.JoystickAxis: "axis",
            InputType.JoystickButton: "button",
            InputType.JoystickHat: "hat",
        }
        out = []
        for device_id, items in (profile.inputs or {}).items():
            guid = str(device_id)
            rows = []
            for item in items or []:
                maps = xbox_maps_for_item(item)
                if not maps:
                    continue
                identifier = getattr(item, "input_id", None)
                rows.append(
                    (
                        kinds.get(getattr(item, "input_type", None), "other"),
                        identifier if isinstance(identifier, int) else None,
                        _xbox_input_text(guid, item),
                        [(int(pad), str(target)) for pad, target in maps],
                    )
                )
            if rows:
                out.append((guid, device_label(guid), rows))
        return out

    @staticmethod
    def bound() -> list[tuple[int, str, str, str]]:
        """Every Map to Xbox in the open profile, any mode: (pad, device guid,
        the device's shown name, control)."""
        from gremlin import shared_state, usages
        from gremlin.pairing import device_label, map_refs

        profile = shared_state.current_profile
        if profile is None:
            return []
        found = []
        for ref in map_refs(list(usages.iter_usages(profile))):
            if ref.target[0] != "xbox":
                continue
            guid = ref.usage.device_guid
            found.append(
                (int(ref.target[1]), str(guid), device_label(guid), str(ref.target[2]))
            )
        return found

    @staticmethod
    def pads_on() -> list[int]:
        from gremlin.modules import output

        return [int(p) for p in output.xbox_pads_on()]

    @staticmethod
    def pad_label(pad: int) -> str:
        from gremlin.modules import output

        return output.xbox_pad_label(int(pad))

    @staticmethod
    def state(pad: int) -> dict[str, float]:
        from gremlin.modules import output

        return {str(k): float(v) for k, v in dict(output.xbox_state(int(pad))).items()}

    @staticmethod
    def driver() -> tuple[bool, str, tuple[str, str]]:
        from gremlin.modules import output

        installed = output.xbox_driver_installed()
        version = output.xbox_driver_version() if installed else ""
        return installed, version, output.xbox_driver_problem()

    @staticmethod
    def open_download() -> None:
        from PySide6 import QtCore, QtGui

        QtGui.QDesktopServices.openUrl(QtCore.QUrl(_VIGEM_DOWNLOAD))

    @staticmethod
    def open_game_controllers() -> None:
        import logging
        import os

        if os.name != "nt":
            return
        import subprocess

        try:
            subprocess.Popen(
                ["rundll32.exe", "shell32.dll,Control_RunDLL", "joy.cpl"],
                close_fds=True,
            )
        except OSError as exc:
            logging.getLogger("system").warning(f"joy.cpl failed: {exc}")


def _xbox_live_forward(module: object) -> object:
    """The input module feed as the Rust XboxPadLive takes it."""
    from gremlin import input_thread
    from gremlin.types import InputType

    def forward(event: object) -> None:
        identifier = getattr(event, "identifier", None)
        kind = getattr(event, "event_type", None)
        word = (
            "axis"
            if kind == InputType.JoystickAxis
            else "button"
            if kind == InputType.JoystickButton
            else "other"
        )
        value = None
        if word == "axis":
            try:
                value = float(event.value)  # type: ignore[attr-defined]
            except (TypeError, ValueError):
                value = None
        module.xbox_live_event(  # type: ignore[attr-defined]
            str(getattr(event, "device_guid", "") or ""),
            identifier if isinstance(identifier, int) else None,
            word,
            value,
            bool(getattr(event, "is_pressed", False)),
            not input_thread.is_inline(),
        )

    return forward


@_default_install
def install_xbox(backend: object | None = None) -> None:
    """Connects the Rust Xbox page (Output View pad sections, the ViGEmBus line)
    to the open profile, the output module, the signal hub's notices and the
    input module feed. The app does it at start-up, before any QML loads;
    `backend` is for tests (a fake with the same methods); installing again
    replaces the backend."""
    from gremlin.modules.runtime import InputModuleRuntime
    from gremlin.signal import signal

    module = rust_ui.load()
    module.set_xbox_page_backend(
        backend if backend is not None else _XboxBackend()
    )
    global _xbox_page_connected
    if _xbox_page_connected:
        return
    _xbox_page_connected = True
    signal.bindingsChanged.connect(lambda *a: module.xbox_page_changed("bindings"))
    signal.deviceNamesChanged.connect(lambda *a: module.xbox_page_changed("names"))
    signal.logicalDeviceModified.connect(
        lambda *a: module.xbox_page_changed("logical")
    )
    signal.xboxPadsChanged.connect(lambda *a: module.xbox_page_changed("pads"))
    # The feed is emitted on the input thread; the Rust page queues it to the main
    # thread.
    InputModuleRuntime().event.connect(  # pyright: ignore[reportAttributeAccessIssue]
        _xbox_live_forward(module)
    )


# ---- Export / Import Device window (H23B, 08 S49-S51, S72-S79, S106-S107) ----------


class _DevicePackBackend:
    """The owners the Rust DevicePackModel (Export / Import Device) calls: the
    module store, gremlin.device_pack, the autosave and the open profile. The
    methods are named as device_pack_window.PackBackend's; a dict goes in and out
    as JSON text; an exception goes to Rust as its text. Plans and built packs
    wait in `_held` by number until Export saves or writes them."""

    def __init__(self) -> None:
        import threading

        self._lock = threading.Lock()
        self._held: dict[int, object] = {}
        self._next = 1
        self._hardware: object | None = None

    # The pictures' resolver reads a device's own folder and the program's
    # pictures (hardware_profile._resolver_for; the Python HardwareProfile's
    # method before H23).
    def _resolver(self, name: str, guid: str):  # noqa: ANN202
        from gremlin.ui.hardware_profile import _resolver_for

        return _resolver_for(name, guid)

    def _hold(self, value: object) -> int:
        with self._lock:
            number = self._next
            self._next += 1
            self._held[number] = value
        return number

    def _take(self, number: int) -> object:
        with self._lock:
            return self._held.pop(number)

    @staticmethod
    def is_file(path: str) -> bool:
        from pathlib import Path

        return Path(path).is_file()

    @staticmethod
    def is_inside(path: str) -> bool:
        from pathlib import Path

        from gremlin.modules import store

        return store.is_inside(Path(path))

    @staticmethod
    def export_dir() -> str:
        from gremlin.util import export_dir

        return str(export_dir())

    @staticmethod
    def shown_name_of(name: str, guid: str) -> str:
        from gremlin.modules import store

        return store.shown_name_of(name, guid)

    @staticmethod
    def folder_name_for(shown: str) -> str:
        from gremlin.modules import store

        return store.folder_name_for(shown)

    @staticmethod
    def known_devices() -> str:
        import json

        from gremlin.modules import store

        return json.dumps(store.known_devices())

    @staticmethod
    def module_file(name: str, guid: str) -> str:
        from gremlin.modules import store

        return str(store.module_file(name, guid))

    @staticmethod
    def damage_of(path: str) -> str:
        from pathlib import Path

        from gremlin.modules import store

        return store.damage_of(Path(path))

    @staticmethod
    def match_device(name: str, guid: str | None) -> str:
        import json

        from gremlin import device_pack

        found = (
            device_pack._match_pack_device(name)
            if guid is None
            else device_pack._match_pack_device(name, guid)
        )
        return json.dumps(found)

    @staticmethod
    def export_refusal(path: str) -> str:
        from pathlib import Path

        from gremlin import device_pack

        return device_pack.export_refusal(Path(path))

    @staticmethod
    def read_module(path: str) -> str:
        import json
        from pathlib import Path

        from gremlin.modules import store

        return json.dumps(store.read_path(Path(path)))

    @staticmethod
    def file_size(path: str) -> int:
        from pathlib import Path

        return Path(path).stat().st_size

    def shown_photo_ref(self, name: str, guid: str, doc: str) -> str:
        import json

        from gremlin.modules import store

        resolve = self._resolver(name, guid)
        return store.shown_photo_ref(json.loads(doc), lambda r: resolve(r) is not None)

    @staticmethod
    def named_refs(doc: str) -> list[str]:
        import json

        from gremlin.modules import store

        return [str(ref) for ref in store.named_refs(json.loads(doc))]

    def resolve(self, name: str, guid: str, reference: str) -> str | None:
        found = self._resolver(name, guid)(reference)
        return str(found) if found else None

    @staticmethod
    def profile_inputs(guid: str) -> list[tuple[str, bool]] | None:
        """device_pack.pack_modes' read: the device's inputs in the open profile
        (mode, has actions); None with no profile or no id."""
        from gremlin import device_pack, shared_state

        uid = device_pack.parse_guid(guid)
        profile = shared_state.current_profile
        if profile is None or uid is None:
            return None
        return [
            (
                str(getattr(item, "mode", "") or ""),
                bool(getattr(item, "action_sequences", None)),
            )
            for item in profile.inputs.get(uid, []) or []
        ]

    @staticmethod
    def describe_zip(path: str) -> str:
        import json
        from pathlib import Path

        from gremlin import device_pack

        return json.dumps(device_pack.describe_zip(Path(path)))

    @staticmethod
    def apply_zip(path: str, target: str, chosen: str, guid: str) -> str:
        import json
        from pathlib import Path

        from gremlin import device_pack

        return json.dumps(
            device_pack.apply_zip(
                Path(path), target, json.loads(chosen), target_guid=guid
            )
        )

    @staticmethod
    def import_as_new(path: str, target: str, chosen: str) -> str:
        import json
        from pathlib import Path

        from gremlin import device_pack

        return json.dumps(
            device_pack.import_as_new(Path(path), target, json.loads(chosen))
        )

    @staticmethod
    def preview_import(path: str, target: str, chosen: str, guid: str) -> str:
        import json
        from pathlib import Path

        from gremlin import device_pack

        return json.dumps(
            device_pack.preview_import(
                Path(path), target, json.loads(chosen), target_guid=guid
            )
        )

    @staticmethod
    def preview_new(path: str, target: str, chosen: str) -> str:
        import json
        from pathlib import Path

        from gremlin import device_pack

        return json.dumps(
            device_pack.preview_new(Path(path), target, json.loads(chosen))
        )

    @staticmethod
    def direction_for(name: str, guid: str) -> str:
        from gremlin.modules import store

        return store.direction_for(name, guid)

    @staticmethod
    def autosave(name: str, guid: str, label: str) -> str:
        from gremlin.ui import hardware_profile

        return hardware_profile._autosave(
            name, guid, "pack", label, hardware_profile._open_profile_paths()
        )

    @staticmethod
    def undo_import(force: bool) -> str:
        import json

        from gremlin import device_pack

        return json.dumps(device_pack.undo_import(bool(force)))

    @staticmethod
    def drop_import_undo() -> None:
        from gremlin import device_pack

        device_pack.drop_import_undo()

    @staticmethod
    def drop_preview() -> None:
        from gremlin import device_pack

        device_pack.drop_preview()

    @staticmethod
    def can_undo_import() -> bool:
        from gremlin import device_pack

        return device_pack.can_undo_import()

    def assemble(
        self, name: str, modes: str | None, notes: str, guid: str
    ) -> tuple[str | None, int]:
        import json

        from gremlin import device_pack

        built = device_pack.assemble(
            name,
            self._resolver(name, guid),
            json.loads(modes) if modes is not None else None,
            json.loads(notes),
            guid=guid,
        )
        if isinstance(built, str):
            return built, 0
        return None, self._hold(built)

    def plan_pack(
        self, name: str, modes: str | None, notes: str, guid: str
    ) -> tuple[str | None, int]:
        import json

        from gremlin import device_pack

        plan = device_pack.plan_pack(
            name,
            self._resolver(name, guid),
            json.loads(modes) if modes is not None else None,
            json.loads(notes),
            guid=guid,
        )
        if isinstance(plan, str):
            return plan, 0
        return None, self._hold(plan)

    def save_pack(self, handle: int, dest: str) -> str:
        import json
        from pathlib import Path

        from gremlin import device_pack

        data, info = self._take(handle)  # pyright: ignore[reportGeneralTypeIssues]
        return json.dumps(device_pack.save_pack(data, info, Path(dest)))

    def write_pack(self, handle: int, dest: str) -> str:
        """The export worker's body (a program thread): no window, no profile."""
        import json
        from pathlib import Path

        from gremlin import device_pack

        plan = self._take(handle)
        return json.dumps(device_pack.write_pack(plan, Path(dest)))  # pyright: ignore[reportArgumentType]

    @staticmethod
    def export_failure(dest: str, fallback: str) -> str:
        from pathlib import Path

        from gremlin.write_failure import export_failure

        return export_failure(Path(dest), fallback=fallback)

    @staticmethod
    def show_folder(folder_url: str) -> None:
        from PySide6 import QtCore, QtGui

        QtGui.QDesktopServices.openUrl(QtCore.QUrl(folder_url))


@_default_install
def install_device_pack(backend: object | None = None) -> None:
    """Connects the Rust DevicePackModel (Tools > Export / Import Device) to the
    module store, the Device Pack owner and the open profile. The app does it at
    start-up, before any QML loads; `backend` is for tests (a fake with the same
    methods); installing again replaces the backend."""
    module = rust_ui.load()
    module.set_device_pack_backend(
        backend if backend is not None else _DevicePackBackend()
    )

# ---- OSC Monitor, Home OSC card line, Add window text (H15, 09 S138) -----------


def _osc_arg(value: object) -> list[object]:
    """One message value in the tagged form osc_monitor_window.rs reads:
    ["b", bool], ["i", int], ["f", repr], ["s", text], ["y", length, float
    of the bytes or null] or ["o", str(value)]."""
    if isinstance(value, bool):
        return ["b", value]
    if isinstance(value, int):
        if -(2**63) <= value < 2**63:
            return ["i", value]
        return ["o", str(value)]
    if isinstance(value, float):
        return ["f", repr(value)]
    if isinstance(value, str):
        return ["s", value]
    if isinstance(value, (bytes, bytearray)):
        try:
            number: str | None = repr(float(value))
        except (TypeError, ValueError):
            number = None
        return ["y", len(value), number]
    return ["o", str(value)]


def osc_entry_json(entry: dict) -> str:
    """One osc_traffic entry as the JSON the Rust Monitor reads."""
    import json
    import time

    stamp = float(entry.get("time", 0.0))
    return json.dumps(
        {
            "seq": int(entry.get("seq", 0)),
            "time": stamp,
            "utc_offset": int(time.localtime(stamp).tm_gmtoff or 0),
            "direction": entry.get("direction", "in"),
            "address": str(entry.get("address", "")),
            "args": [_osc_arg(v) for v in list(entry.get("args") or [])],
            "peer": str(entry.get("peer", "")),
            "matched": [str(m) for m in list(entry.get("matched") or [])],
        }
    )


def osc_listen_json(info: dict) -> str:
    """OscRuntime.listenInfo() as the JSON the Rust card reads (texts)."""
    import json

    reason = info.get("reason")
    return json.dumps(
        {
            "state": info.get("state"),
            "host": str(info.get("host") or ""),
            "port": str(info.get("port")),
            "reason": str(reason) if reason else None,
        }
    )


def osc_first_value_json(payload: object) -> str:
    """The first value of an incoming message, tagged for the Rust card: "" for
    none, ["f", repr], ["y", length] or ["t", str(value)]."""
    import json

    values = tuple(payload) if isinstance(payload, (tuple, list)) else ()
    if not values:
        return ""
    value = values[0]
    if isinstance(value, float):
        return json.dumps(["f", repr(value)])
    if isinstance(value, (bytes, bytearray)):
        return json.dumps(["y", len(value)])
    return json.dumps(["t", str(value)])


def _osc_runtime() -> object | None:
    """OscRuntime(), or None when OSC can't load (traced once, like the old
    Monitor model)."""
    import logging

    from gremlin import trace

    try:
        from gremlin.osc import OscRuntime

        return OscRuntime()
    except Exception as err:  # noqa: BLE001
        text = f"Monitor: OSC not loaded ({type(err).__name__}: {err})"
        trace.log_limited("system", "osc-monitor-runtime", logging.DEBUG, text)
        trace.osc("setup", text, warning=True, key="monitor-runtime")
        return None


class _OscMonitorBackend:
    """What the Rust OscMonitorModel needs from Python: the traffic log, the
    OSC runtime's port holder, the trace and the Allowed senders file."""

    def __init__(self) -> None:
        self._listening = 0

    @staticmethod
    def recent() -> str:
        import json

        from gremlin import osc_traffic

        entries = [json.loads(osc_entry_json(e)) for e in osc_traffic.recent()]
        return json.dumps(entries)

    def listen(self, on: bool) -> None:
        from gremlin import osc_traffic

        if on:
            self._listening += 1
            if self._listening == 1:
                osc_traffic.add_listener(self._note)
        else:
            self._listening = max(0, self._listening - 1)
            if self._listening == 0:
                osc_traffic.remove_listener(self._note)

    @staticmethod
    def _note(entry: dict) -> None:
        rust_ui.load().osc_monitor_note(osc_entry_json(entry))

    @staticmethod
    def hold_open(token: str) -> None:
        hold = getattr(_osc_runtime(), "hold_open", None)
        if callable(hold):
            hold(token)

    @staticmethod
    def release_open(token: str) -> None:
        release = getattr(_osc_runtime(), "release_open", None)
        if callable(release):
            release(token)

    @staticmethod
    def paused_note(address: str) -> None:
        from gremlin import trace

        trace.osc(
            "setup",
            f"Monitor paused: {address} not shown",
            rate=True,
            key="monitor-paused",
        )

    @staticmethod
    def clear() -> None:
        from gremlin import osc_traffic

        osc_traffic.clear()

    @staticmethod
    def allow_sender(host: str) -> str:
        from gremlin.ui import osc_option

        try:
            ok, why = osc_option.add_sender(host)
        except OSError:
            return "Not written. The OSC file could not be saved."
        return "" if ok else why


@_default_install
def install_osc_monitor(backend: object | None = None) -> None:
    """Connects the Rust OscMonitorModel (OSC Monitor panel and window) to the
    traffic log, OSC's runtime and the Allowed senders file. The app does it at
    start-up, before any QML loads; `backend` is for tests."""
    rust_ui.load().set_osc_monitor_backend(
        backend if backend is not None else _OscMonitorBackend()
    )


class _OscCardRelay(QtCore.QObject):
    """Lives on the main thread: the runtime's signals run here, then reach the
    Rust OscCardStatus models."""

    def __init__(self, runtime: QtCore.QObject) -> None:
        super().__init__()
        runtime.listenChanged.connect(self.listen_changed)  # type: ignore[attr-defined]
        runtime.incoming.connect(self.message)  # type: ignore[attr-defined]

    @QtCore.Slot()
    def listen_changed(self) -> None:
        rust_ui.load().osc_card_listen_changed()

    @QtCore.Slot(str, object, object)
    def message(self, address: str, payload: object, peer: object) -> None:
        sender = None
        if isinstance(peer, (tuple, list)) and peer:
            sender = str(peer[0])
        rust_ui.load().osc_card_message(address, osc_first_value_json(payload), sender)


class _OscCardBackend:
    """What the Rust OscCardStatus needs from Python: OscRuntime().listenInfo(),
    and its listenChanged and incoming signals (connected at the first read,
    as the old model's constructor did)."""

    def __init__(self, runtime: QtCore.QObject | None = None) -> None:
        self._runtime = runtime
        self._relay: _OscCardRelay | None = None

    def listen_info(self) -> str:
        if self._runtime is None:
            from gremlin.osc import OscRuntime

            self._runtime = OscRuntime()
        if self._relay is None:
            self._relay = _OscCardRelay(self._runtime)
            app = QtCore.QCoreApplication.instance()
            if app is not None and self._relay.thread() is not app.thread():
                self._relay.moveToThread(app.thread())
        return osc_listen_json(self._runtime.listenInfo())  # type: ignore[attr-defined]


@_default_install
def install_osc_card(backend: object | None = None) -> None:
    """Connects the Rust OscCardStatus (Home OSC card line) to the OSC runtime."""
    rust_ui.load().set_osc_card_backend(
        backend if backend is not None else _OscCardBackend()
    )


class _OscInfoBackend:
    """What the Rust OscSettingsInfo needs: OSC's file (osc_device_file)."""

    @staticmethod
    def settings() -> str:
        import json

        from gremlin import osc_device_file

        server = osc_device_file.read_server()
        return json.dumps(
            {
                "host": str(server.get("host") or ""),
                "enabled": bool(server.get("enabled")),
                "port": str(server.get("port")),
                "output_enabled": bool(server.get("output_enabled")),
                "targets": [
                    f"{t['name']} {t['host']}:{t['port']}"
                    for t in osc_device_file.read_targets()
                ],
            }
        )


@_default_install
def install_osc_info(backend: object | None = None) -> None:
    """Connects the Rust OscSettingsInfo (OSC Add window) to OSC's file."""
    rust_ui.load().set_osc_info_backend(
        backend if backend is not None else _OscInfoBackend()
    )


class _OscServerBackend:
    """What the Rust OscServerModel needs from Python: OSC's file, the allow-list
    edits, discovery, this PC's addresses and the clipboard. A failed write is logged
    and traced here, as the old model did."""

    @staticmethod
    def read_server() -> str:
        import json

        from gremlin import osc_device_file

        return json.dumps(osc_device_file.read_server())

    @staticmethod
    def read_targets() -> str:
        import json

        from gremlin import osc_device_file

        return json.dumps(osc_device_file.read_targets())

    @staticmethod
    def _failed(what: str, exc: BaseException) -> None:
        import logging

        from gremlin import trace

        logging.getLogger("system").error("OSC: %s not written: %s", what, exc)
        trace.osc("setup", f"{what} not written: {exc}", warning=True, key="write")

    def write_server(self, settings: str) -> bool:
        import json

        from gremlin import osc_device_file

        try:
            osc_device_file.write_server(json.loads(settings), "OSC Module Setup")
        except OSError as exc:
            self._failed("server settings", exc)
            return False
        return True

    def write_targets(self, targets: str) -> bool:
        import json

        from gremlin import osc_device_file

        try:
            osc_device_file.write_targets(json.loads(targets), "OSC Module Setup")
        except OSError as exc:
            self._failed("targets", exc)
            return False
        return True

    @staticmethod
    def new_id() -> str:
        from gremlin import osc_device_file

        return osc_device_file.new_id()

    def add_sender(self, text: str) -> str:
        import json

        from gremlin.ui import osc_option

        try:
            ok, why = osc_option.add_sender(text)
        except OSError as exc:
            self._failed("allowed senders", exc)
            return json.dumps({"ok": False, "why": "", "error": True})
        return json.dumps({"ok": ok, "why": why, "error": False})

    def remove_sender(self, entry: str) -> str:
        import json

        from gremlin.ui import osc_option

        try:
            done = osc_option.remove_sender(entry)
        except OSError as exc:
            self._failed("allowed senders", exc)
            return json.dumps({"ok": False, "why": "", "error": True})
        return json.dumps({"ok": done, "why": "", "error": False})

    @staticmethod
    def _discovery() -> object | None:
        try:
            from gremlin import osc_discovery
        except ImportError:
            return None
        return osc_discovery

    def apply_discovery(self, key: str, port: str, announce: bool, find: bool) -> bool:
        """Starts or stops discovery at once when its switch (or the port) changes;
        True when the found list must be read again."""
        import logging

        from gremlin import trace

        found = self._discovery()
        if found is None or key not in ("announce", "find_devices", "port"):
            return False
        try:
            if key in ("announce", "port") and hasattr(found, "set_announce"):
                found.set_announce(announce, int(str(port)))  # type: ignore[attr-defined]
            if key == "find_devices" and hasattr(found, "set_find"):
                found.set_find(find)  # type: ignore[attr-defined]
                return True
        except Exception:  # noqa: BLE001 - discovery trouble never stops a save
            logging.getLogger("system").exception("OSC: discovery switch not applied")
            trace.osc(
                "setup", "discovery switch not applied", warning=True, key="option"
            )
        return False

    def found(self) -> str:
        import json
        import logging

        from gremlin import trace

        found = self._discovery()
        devices: list[dict] = []
        try:
            raw = (
                found.found()  # type: ignore[attr-defined]
                if found is not None and hasattr(found, "found")
                else []
            )
            for entry in raw or []:
                if isinstance(entry, dict) and entry.get("host"):
                    devices.append(
                        {
                            "name": str(entry.get("name") or entry.get("host")),
                            "host": str(entry.get("host")),
                            "port": int(str(entry.get("port") or 0)),
                        }
                    )
        except Exception:  # noqa: BLE001 - a broken list shows as empty
            logging.getLogger("system").exception("OSC: found devices not read")
            trace.osc("setup", "found devices not read", warning=True, key="option")
        return json.dumps(devices)

    def discovery_available(self) -> bool:
        found = self._discovery()
        try:
            return bool(found is not None and found.available())  # type: ignore[attr-defined]
        except Exception:  # noqa: BLE001 - counts as not available
            return False

    @staticmethod
    def pc_addresses() -> str:
        import json

        from gremlin.ui import osc_option

        return json.dumps(osc_option.read_pc_addresses())

    @staticmethod
    def copy_text(text: str) -> bool:
        from PySide6 import QtGui

        app = QtCore.QCoreApplication.instance()
        if not isinstance(app, QtGui.QGuiApplication):
            return False
        app.clipboard().setText(str(text))
        return True


_osc_server_connected = False


@_default_install
def install_osc_server(backend: object | None = None) -> None:
    """Connects the Rust OscServerModel (OSC's Module Setup) to OSC's file,
    discovery and the PC, and Python's OSC file and discovery notices to every
    live model. `backend` is for tests."""
    from gremlin.signal import signal

    module = rust_ui.load()
    module.set_osc_server_backend(
        backend if backend is not None else _OscServerBackend()
    )
    global _osc_server_connected
    if not _osc_server_connected:
        for name in ("oscServerSettingsChanged", "oscDeviceReloaded"):
            sig = getattr(signal, name, None)
            if sig is not None:
                sig.connect(module.osc_server_reload)
        sig = getattr(signal, "oscDevicesFound", None)
        if sig is not None:
            sig.connect(module.osc_server_found)
        _osc_server_connected = True


class _OscCompanionBackend:
    """What the Rust OscCompanionCheck needs: the check and its Trace lines
    (gremlin.osc_companion_check)."""

    @staticmethod
    def check() -> str:
        import json

        from gremlin import osc_companion_check

        return json.dumps(osc_companion_check.check())

    @staticmethod
    def trace_lines(lines: str) -> None:
        import json

        from gremlin import osc_companion_check

        osc_companion_check.trace_lines(json.loads(lines))


@_default_install
def install_osc_companion(backend: object | None = None) -> None:
    """Connects the Rust OscCompanionCheck (OSC's Output tab) to the check."""
    rust_ui.load().set_osc_companion_backend(
        backend if backend is not None else _OscCompanionBackend()
    )


class _OscFeedbackBackend:
    """What the Rust OscFeedbackModel needs from Python: OSC's file, the OSC address
    checker, the vJoy list, the Logical Device and the profile's stateful actions. A
    failed write is logged and traced here, as the old model did."""

    @staticmethod
    def read_server() -> str:
        import json

        from gremlin import osc_device_file

        return json.dumps(osc_device_file.read_server())

    @staticmethod
    def read_feedback() -> str:
        import json

        from gremlin import osc_device_file

        return json.dumps(osc_device_file.read_feedback())

    @staticmethod
    def read_targets() -> str:
        import json

        from gremlin import osc_device_file

        return json.dumps(osc_device_file.read_targets())

    @staticmethod
    def _failed(what: str, exc: BaseException) -> None:
        import logging

        from gremlin import trace

        logging.getLogger("system").error("OSC: %s not written: %s", what, exc)
        trace.osc("setup", f"{what} not written: {exc}", warning=True, key="write")

    def write_server(self, settings: str) -> bool:
        import json

        from gremlin import osc_device_file
        from gremlin.ui import osc_feedback_model

        try:
            osc_device_file.write_server(json.loads(settings), osc_feedback_model.WHO)
        except OSError as exc:
            self._failed("feedback settings", exc)
            return False
        return True

    def write_feedback(self, rows: str) -> bool:
        import json

        from gremlin import osc_device_file
        from gremlin.ui import osc_feedback_model

        try:
            osc_device_file.write_feedback(json.loads(rows), osc_feedback_model.WHO)
        except OSError as exc:
            self._failed("feedback rows", exc)
            return False
        return True

    @staticmethod
    def new_row() -> str:
        import json

        from gremlin.ui import osc_feedback_model

        return json.dumps(osc_feedback_model.new_row())

    @staticmethod
    def check_pattern(address: str) -> str:
        from gremlin import osc_pattern

        # Outgoing addresses are exact (S149).
        return osc_pattern.check(address, allow_pattern=False)

    @staticmethod
    def vjoy_ids() -> str:
        import json

        from gremlin.ui import osc_feedback_model

        return json.dumps(osc_feedback_model._vjoy_ids())

    def companion_target(self, targets: str) -> str:
        """The Companion target's id, added when missing; "" when the file can't
        be written."""
        import json

        from gremlin import osc_device_file
        from gremlin.ui import osc_feedback_model

        found = osc_device_file.find_companion_target(json.loads(targets))
        try:
            if found is None:
                # Same target as Module Setup's Add Companion (Output tab).
                found = osc_device_file.ensure_companion_target(osc_feedback_model.WHO)
        except OSError as exc:
            self._failed("Companion target", exc)
            return ""
        return str(found["id"])

    @staticmethod
    def logical_choices() -> str:
        import json

        from gremlin.ui import osc_feedback_model

        return json.dumps(osc_feedback_model.logical_choices())

    @staticmethod
    def osc_choices() -> str:
        import json

        from gremlin import osc_device_file

        out = []
        for row in osc_device_file.read_inputs():
            uid = str(row.get("uid") or "")
            if uid:
                out.append({"value": uid, "text": str(row.get("label") or uid)})
        return json.dumps(out)

    @staticmethod
    def action_choices() -> str:
        import json

        from gremlin import action_state
        from gremlin.ui import osc_feedback_model

        profile = osc_feedback_model._current_profile()
        if profile is None:
            return "[]"
        return json.dumps(
            [
                {"value": str(aid), "text": label}
                for aid, label in action_state.stateful_actions(profile)
            ]
        )


_osc_feedback_connected = False


@_default_install
def install_osc_feedback(backend: object | None = None) -> None:
    """Connects the Rust OscFeedbackModel (OSC's Module Setup Feedback section) to
    OSC's file and its other owners, and Python's OSC file and Logical Device
    notices to every live model. `backend` is for tests."""
    from gremlin.signal import signal

    module = rust_ui.load()
    module.set_osc_feedback_backend(
        backend if backend is not None else _OscFeedbackBackend()
    )
    global _osc_feedback_connected
    if not _osc_feedback_connected:
        for name in (
            "oscFeedbackChanged",
            "oscServerSettingsChanged",
            "oscDeviceReloaded",
        ):
            sig = getattr(signal, name, None)
            if sig is not None:
                sig.connect(module.osc_feedback_reload)
        signal.logicalDeviceModified.connect(module.osc_feedback_logical)
        _osc_feedback_connected = True

# ---- vJoy Viewer (H17, 03 S122) ----------------------------------------------------

_viewer_connected = False


def _vjoy_ids_by_guid() -> dict[str, int]:
    """vJoy number for each vJoy device, keyed by its comparison GUID."""
    from gremlin import device_initialization
    from gremlin.modules.ids import guid_key

    try:
        devices = list(device_initialization.vjoy_devices() or [])
    except Exception:
        return {}
    return {
        guid_key(dev.device_guid): int(dev.vjoy_id)
        for dev in devices
        if getattr(dev, "vjoy_id", 0) and getattr(dev, "device_guid", None)
    }


def _gremlin_running() -> bool:
    from gremlin import event_handler

    try:
        return bool(event_handler.EventListener().gremlin_active)
    except Exception:
        return False


class _ViewerBackend:
    """What the Rust vJoy Viewer models (ModulePairDeviceModel, ModulePairAxisModel,
    ModulePairButtonModel, PairLiveThrottle) need from Python: the module files, the
    pairing, the claims and the output module. The rows come in the order found; the
    Rust
    models sort them (input_viewer_window.rs)."""

    @staticmethod
    def device_rows() -> list[tuple[str, str, str, str, bool]]:
        from gremlin.ui import module_pairing

        return [
            (
                str(r["guid"]),
                str(r["name"]),
                str(r["deviceName"]),
                str(r["pairLabel"]),
                bool(r["destEmpty"]),
            )
            for r in module_pairing.device_rows()
        ]

    @staticmethod
    def mapped_rows(
        guid: str, device_name: str, kind: str
    ) -> list[tuple[int, str, int, int, str, str, bool]]:
        from gremlin.types import InputType
        from gremlin.ui import module_pairing

        input_type = (
            InputType.JoystickAxis if kind == "axis" else InputType.JoystickButton
        )
        return [
            (
                int(r["identifier"]),
                str(r["label"]),
                int(r["vjoyId"]),
                int(r["vjoyInput"]),
                str(r["vjoyLabel"]),
                str(r["vjoyGuid"]),
                bool(r["destClaimed"]),
            )
            for r in module_pairing._module_pair_rows(guid, device_name, input_type)
        ]

    @staticmethod
    def hardware_key(guid: str) -> str | None:
        from gremlin import pairing
        from gremlin.modules.ids import guid_key

        uid = pairing._guid(guid)
        return guid_key(uid) if uid is not None else None

    @staticmethod
    def watched_vjoy(guid: str) -> list[tuple[str, int]]:
        """The vJoy devices this source's wires send to."""
        from gremlin import pairing
        from gremlin.modules.ids import guid_key
        from gremlin.types import InputType

        watched: set[str] = set()
        kinds = (
            InputType.JoystickAxis,
            InputType.JoystickButton,
            InputType.JoystickHat,
        )
        for kind in kinds:
            for row in pairing._mapped_rows(guid, kind):
                vg = guid_key(row.get("vjoyGuid", ""))
                if vg:
                    watched.add(vg)
        return [
            (key, vid) for key, vid in _vjoy_ids_by_guid().items() if key in watched
        ]

    @staticmethod
    def gremlin_running() -> bool:
        return _gremlin_running()

    @staticmethod
    def vjoy_state(vjoy_id: int) -> list[tuple[str, int, float]]:
        from gremlin.modules import output

        return [
            (str(kind), int(ident), float(value))
            for (kind, ident), value in output.vjoy_state(vjoy_id).items()
        ]

    # ---- the Device Mapping Editor's device list (ViewerDeviceModel) ----

    @staticmethod
    def viewer_device_rows() -> list[tuple[str, str, str, bool]]:
        from gremlin.ui import viewer_devices

        return [
            (str(r["guid"]), str(r["name"]), str(r["pairLabel"]), bool(r["mapped"]))
            for r in viewer_devices.device_rows()
        ]

    @staticmethod
    def plugged_in(guid: str, name: str) -> bool:
        from gremlin.ui import viewer_devices

        return bool(viewer_devices.available(guid, name))

    # ---- the claimed inputs (ModuleClaimedInputModel) ----

    # The device and its input names each claimed list read, by the list ("owner"): kept
    # for that list's `claim_rows` and `description` as the Python model kept them,
    # until the list is dropped (the Rust side tells `forget_owners` at its next call).
    _claimed_devices: dict = {}

    @classmethod
    def read_device(
        cls, owner: int, guid: str
    ) -> tuple[list[int], int, int, int] | None:
        """The device and its input names, read now and kept for `claim_rows` and
        `description`: (axis numbers, axis count, button count, hat count)."""
        from gremlin.input_cache import DeviceDatabase
        from gremlin.modules import hardware

        try:
            device = hardware.device_info(guid)
            mapping = DeviceDatabase().get_mapping(device)
        except Exception:
            cls._claimed_devices.pop(owner, None)
            return None
        cls._claimed_devices.pop(owner, None)
        cls._claimed_devices[owner] = (device, mapping)
        return (
            [int(axis.axis_index) for axis in device.axis_map],
            int(device.axis_count),
            int(device.button_count),
            int(device.hat_count),
        )

    @classmethod
    def forget_owners(cls, owners: list[int]) -> None:
        """The claimed lists that were dropped: what they kept goes with them."""
        for owner in owners:
            cls._claimed_devices.pop(owner, None)

    @classmethod
    def claim_rows(
        cls, owner: int, device_name: str, guid: str
    ) -> list[tuple[str, int, str]] | None:
        from gremlin import common
        from gremlin.modules import store
        from gremlin.modules.claim import (
            claim_friendly,
            claim_ids,
            read_claim,
            type_of,
        )

        doc = store.read(device_name, guid)
        if not doc:
            return None
        claim = read_claim(doc)
        mapping = cls._claimed_devices.get(owner, (None, None))[1]
        out: list[tuple[str, int, str]] = []
        for kind in ("axis", "button", "hat"):
            for hid in claim_ids(claim, kind):
                label = claim_friendly(claim, kind, hid)
                if not label:
                    input_type = type_of(kind)
                    label = None
                    if mapping is not None:
                        try:
                            label = mapping.input_name((input_type, int(hid)))
                        except Exception:
                            label = None
                    if label is None:
                        label = common.input_to_ui_string(input_type, int(hid))
                out.append((kind, int(hid), label))
        return out

    @classmethod
    def description(
        cls, owner: int, guid: str, kind: str, hw_id: int, mode: str
    ) -> str:
        from gremlin import shared_state
        from gremlin.modules.claim import type_of
        from gremlin.ui.device import _description_from_item

        device = cls._claimed_devices.get(owner, (None, None))[0]
        profile = shared_state.current_profile
        if device is None or profile is None:
            return ""
        item = profile.get_input_item(
            device.device_guid.uuid, type_of(kind), int(hw_id), mode
        )
        return _description_from_item(item) if item else ""

    # ---- the live values of a device (DeviceLiveState) ----

    @staticmethod
    def live_device(
        guid: str, incoming: str
    ) -> tuple[int, list[int], list[tuple[int, int]], int, int, str] | None:
        import uuid

        from gremlin.modules import hardware

        try:
            device = hardware.device_info(guid)
            uid = uuid.UUID(incoming)
            axis_ids = []
            for i in range(device.axis_count):
                try:
                    axis_ids.append(int(device.axis_map[i].axis_index))
                except Exception:
                    axis_ids.append(i + 1)
            lookup = []
            for axis_id, position in (
                getattr(device, "axis_lookup", None) or {}
            ).items():
                try:
                    lookup.append((int(axis_id), int(position)))
                except (TypeError, ValueError):
                    continue
            return (
                int(device.axis_count),
                axis_ids,
                lookup,
                int(device.button_count),
                int(device.hat_count),
                str(uid),
            )
        except Exception:
            return None

    @staticmethod
    def resolve_vjoy(device_name: str, guid: str) -> int:
        from gremlin.modules import registry
        from gremlin.modules.ids import guid_key

        try:
            found = int(registry.resolve_vjoy_id(device_name, guid) or 0)
        except Exception:
            found = 0
        if found:
            return found
        if "vjoy" in (device_name or "").lower():
            return int(registry.vjoy_id_from_name(device_name))
        target = guid_key(guid)
        if not target:
            return 0
        try:
            from gremlin import device_initialization

            for vdev in device_initialization.vjoy_devices():
                if guid_key(vdev.device_guid) == target:
                    return int(vdev.vjoy_id)
        except Exception:
            return 0
        return 0

    @staticmethod
    def vjoy_held(vjoy_id: int) -> bool:
        from gremlin.modules import output

        return bool(output.vjoy_held(vjoy_id))

    @staticmethod
    def vjoy_hat_state(vjoy_id: int) -> list[tuple[str, int, float, int, int, bool]]:
        from gremlin.modules import output

        out: list[tuple[str, int, float, int, int, bool]] = []
        for (kind, ident), value in output.vjoy_state(vjoy_id, hats=True).items():
            if kind == "hat":
                hx, hy = _hat_xy(value)
                out.append((str(kind), int(ident), 0.0, hx, hy, True))
            else:
                out.append((str(kind), int(ident), float(value), 0, 0, True))
        return out

    @staticmethod
    def assert_main(what: str) -> str | None:
        """`threads.assert_main(what)`: what it raised ("Type: message"), else None."""
        from gremlin import threads

        try:
            threads.assert_main(what)
        except Exception as e:
            return f"{type(e).__name__}: {e}"
        return None

    @staticmethod
    def runtime_active() -> bool:
        from gremlin import shared_state

        return bool(shared_state.runtime_active())


def _hat_xy(direction: object) -> tuple[int, int]:
    if direction is None:
        return (0, 0)
    raw = getattr(direction, "value", direction)
    if isinstance(raw, (tuple, list)) and len(raw) >= 2:
        try:
            return (int(raw[0]), int(raw[1]))
        except (TypeError, ValueError):
            return (0, 0)
    return (0, 0)


def live_event_args(
    event: object,
) -> tuple[
    str, str, str, int | None, str, float, str, float | None, bool, int, int
]:
    """An input module event as the Rust DeviceLiveState takes it: the device key, the
    device as a lower-case UUID text ("" when it is none), "axis" / "button" / "hat" /
    "other", its number (None when it is not one), an axis value (None when none
    or it is no number), whether a button is pressed and a hat's (x, y)."""
    import uuid

    from gremlin.modules.ids import guid_key
    from gremlin.types import InputType

    raw = getattr(event, "device_guid", None)
    device_uuid = ""
    if isinstance(raw, uuid.UUID):
        device_uuid = str(raw).lower()
    else:
        nested = getattr(raw, "uuid", None)
        if isinstance(nested, uuid.UUID):
            device_uuid = str(nested).lower()
    kind = getattr(event, "event_type", None)
    word = {
        InputType.JoystickAxis: "axis",
        InputType.JoystickButton: "button",
        InputType.JoystickHat: "hat",
    }.get(kind, "other")  # type: ignore[arg-type]
    try:
        identifier: int | None = int(event.identifier)  # type: ignore[attr-defined]
    except Exception:
        identifier = None
    value: float | None = None
    if word == "axis":
        number = getattr(event, "value", None)
        if number is None:
            number = getattr(event, "raw_value", None)
        if number is not None:
            try:
                value = float(number)
            except (TypeError, ValueError):
                value = None
    # A button's or hat's row is `axis_count + identifier - 1`: how that reads.
    number_kind, number, number_error = "int", 0.0, ""
    raw_number = getattr(event, "identifier", None)
    try:
        probe = 0 + raw_number - 1  # type: ignore[operator]
        if isinstance(raw_number, float):
            number_kind, number = "float", float(raw_number)
        del probe
    except Exception as e:
        number_kind, number_error = "error", f"{type(e).__name__}: {e}"
    pressed = bool(getattr(event, "is_pressed", False)) if word == "button" else False
    hat = _hat_xy(getattr(event, "value", None)) if word == "hat" else (0, 0)
    return (
        guid_key(raw),
        device_uuid,
        word,
        identifier,
        number_kind,
        number,
        number_error,
        value,
        pressed,
        hat[0],
        hat[1],
    )


def viewer_event_args(
    event: object,
) -> tuple[str, str, int | None, float | None, bool | None, str, float, float]:
    """An input module event as the Rust PairLiveThrottle takes it: the device key,
    "axis" /
    "button" / "hat" / "other", its number (None when it is not one), an axis value
    (None when
    it is not a number), a button's state (None when unreadable), and the hat value as
    ("pair", a, b), ("pair_bad", 0, 0), ("neutral", 0, 0) or ("other", 0, 0)."""
    from gremlin.modules.ids import guid_key
    from gremlin.types import InputType

    kind = getattr(event, "event_type", None)
    word = {
        InputType.JoystickAxis: "axis",
        InputType.JoystickButton: "button",
        InputType.JoystickHat: "hat",
    }.get(kind, "other")  # type: ignore[arg-type]
    try:
        identifier: int | None = int(event.identifier)  # type: ignore[attr-defined]
    except Exception:
        identifier = None
    value: float | None = None
    if word == "axis":
        try:
            value = float(event.value)  # type: ignore[attr-defined]
        except Exception:
            value = None
    pressed: bool | None = None
    if word == "button":
        try:
            pressed = bool(event.is_pressed)  # type: ignore[attr-defined]
        except Exception:
            pressed = None
    hat = "neutral"
    hat_a = hat_b = 0.0
    if word == "hat":
        val = getattr(event, "value", None)
        if isinstance(val, (list, tuple)) and len(val) >= 2:
            try:
                hat, hat_a, hat_b = "pair", float(val[0]), float(val[1])
            except Exception:
                hat = "pair_bad"
        elif val not in (None, 0, 0.0, "center", "Center", "neutral"):
            hat = "other"
    return (
        guid_key(getattr(event, "device_guid", None)),
        word,
        identifier,
        value,
        pressed,
        hat,
        hat_a,
        hat_b,
    )


def _viewer_live_forward(module: object) -> object:
    """The input module feed as the Rust PairLiveThrottle takes it."""
    from gremlin import input_thread

    def forward(event: object) -> None:
        (key, word, identifier, value, pressed, hat, hat_a, hat_b) = viewer_event_args(
            event
        )
        module.viewer_event(  # type: ignore[attr-defined]
            key,
            word,
            identifier,
            value,
            pressed,
            hat,
            hat_a,
            hat_b,
            not input_thread.is_inline(),
        )

    return forward


def _viewer_state_forward(module: object) -> object:
    """The input module feed as the Rust DeviceLiveState takes it."""
    from gremlin import input_thread

    def forward(event: object) -> None:
        (
            key,
            device_uuid,
            word,
            identifier,
            number_kind,
            number,
            number_error,
            value,
            pressed,
            hat_x,
            hat_y,
        ) = live_event_args(event)
        module.viewer_live_event(  # type: ignore[attr-defined]
            key,
            device_uuid,
            word,
            identifier,
            number_kind,
            number,
            number_error,
            value,
            pressed,
            hat_x,
            hat_y,
            not input_thread.is_inline(),
        )

    return forward


@_default_install
def install_viewer(backend: object | None = None) -> None:
    """Connects the Rust vJoy Viewer models to the module files, the pairing and the
    output
    module, to the signal hub's notices, to the device list's changes and to the input
    module
    feed. The app does it at start-up, before any QML loads; `backend` is for tests (a
    fake
    with the same methods); installing again replaces the backend."""
    from gremlin import event_handler
    from gremlin.modules.runtime import InputModuleRuntime
    from gremlin.signal import signal

    module = rust_ui.load()
    module.set_viewer_backend(backend if backend is not None else _ViewerBackend())
    global _viewer_connected
    if _viewer_connected:
        return
    _viewer_connected = True
    signal.bindingsChanged.connect(lambda *a: module.viewer_notice(0))
    signal.configChanged.connect(lambda *a: module.viewer_notice(1))
    # The user's names for devices (03 S122a; D-01-OWNER-NOTICES 3a).
    signal.deviceNamesChanged.connect(lambda *a: module.viewer_notice(2))
    event_handler.EventListener().device_change_event.connect(
        lambda *a: module.viewer_notice(3)
    )
    # The Logical Device's input names reach the paired-input models through the
    # bindings notice, which follows logicalDeviceModified (pairing's burst). A
    # second, direct connection read twice: the models' read for the direct
    # notice ran before the burst's own zero-length timer, whenever this install
    # came first (import time), so the burst's notice read again.
    # The Device Bindings left list follows the profile and the items' changes.
    signal.profileChanged.connect(lambda *a: module.viewer_notice(5))
    signal.inputItemChanged.connect(lambda *a: module.viewer_notice(6))
    # locked reads the Run state: tell the live states when a Run starts or stops.
    # Emitted
    # on the input thread: queued to the main-thread models (thread-ui.md 1.1).
    from gremlin import code_runner, input_thread

    control = code_runner.run_control()
    control.runStarted.connect(
        lambda *a: module.viewer_run_changed(not input_thread.is_inline())
    )
    control.runStopped.connect(
        lambda *a: module.viewer_run_changed(not input_thread.is_inline())
    )
    # Claimed inputs only: the input module feed, not raw hardware. It is emitted on the
    # input thread; the Rust side queues it to the main thread unless the input thread
    # is
    # inline (thread-ui.md 1.1).
    InputModuleRuntime().event.connect(  # pyright: ignore[reportAttributeAccessIssue]
        _viewer_live_forward(module)
    )
    InputModuleRuntime().event.connect(  # pyright: ignore[reportAttributeAccessIssue]
        _viewer_state_forward(module)
    )


# ---- H22: Home's status cards and Configure Module's list -----------------

_modules_connected = False
# The backend install_modules gave the models (tests look at its caches).
_modules_backend: object | None = None


def _b64(files: dict) -> dict:
    import base64

    return {
        name: base64.b64encode(data).decode("ascii") for name, data in files.items()
    }


def _unb64(files: dict | None) -> dict:
    import base64

    return {name: base64.b64decode(text) for name, text in (files or {}).items()}


class _ModulesBackend:
    """What the Rust module models (ModuleListModel, DriverInputModel,
    ModuleFileWatch, CardSizes; native/crates/ui module_model.rs) ask of the
    program: the options and the Home divider, the module store, hardware
    and vJoy reads, the keyboard tables, OSC's rows and the `_plog` lines.
    Structured values cross as JSON text. The claim caches of the
    last-input line are kept here, per model."""

    def __init__(self) -> None:
        # The Rust HardwareProfile the card photos are read from (made at
        # first use: H23).
        self._hw_made: _PythonHardwareProfile | None = None
        # Per model: slug -> (checked at, stamp, claim) / (vJoy id, claim) / snapshot.
        self._source_claims: dict[int, dict] = {}
        self._dest_targets: dict[int, dict] = {}
        self._dest_snap: dict[int, dict] = {}

    # -- Status --

    @staticmethod
    def value(key: str) -> str:
        import json

        from gremlin import config
        from gremlin.ui import module_model as mm

        mm._ensure_display_options()
        return json.dumps(
            config.Configuration().value(mm._CFG_SECTION, mm._CFG_GROUP, key)
        )

    @staticmethod
    def write(key: str, value: str) -> None:
        import json

        from gremlin.ui import module_model as mm

        mm._write_status(key, json.loads(value))

    @staticmethod
    def split_ratio(old: float) -> float:
        from gremlin.ui import window_placement

        return float(window_placement.split_ratio("home", old))

    @staticmethod
    def save_split(ratio: float) -> bool:
        from gremlin.ui import window_placement

        try:
            window_placement.save_split("home", ratio)
        except Exception:  # noqa: BLE001 - Python's model left the divider where it was
            return False
        return True

    @staticmethod
    def logical_picture() -> str:
        import json

        from gremlin.ui import module_model as mm

        saved = mm._logical_picture()
        return json.dumps({**saved, "files": _b64(saved["files"])})

    @staticmethod
    def image_state(name: str, guid: str) -> str:
        import json

        from gremlin.ui import module_model as mm

        saved = mm._image_state(name, guid)
        return json.dumps({**saved, "files": _b64(saved["files"])})

    @staticmethod
    def put_logical_picture(saved: str) -> str:
        import json

        from gremlin.ui import module_model as mm

        state = json.loads(saved)
        try:
            mm._put_logical_picture({**state, "files": _unb64(state.get("files"))})
        except OSError as exc:
            return repr(exc)
        return ""

    @staticmethod
    def put_image_state(saved: str) -> str:
        import json

        from gremlin.ui import module_model as mm

        state = json.loads(saved)
        try:
            mm._put_image_state({**state, "files": _unb64(state.get("files"))})
        except OSError as exc:
            return repr(exc)
        return ""

    # -- Cards --

    @staticmethod
    def physical_devices() -> list[tuple[str, str, int, int, int, int, int]]:
        from gremlin import device_initialization

        return [
            (
                dev.name,
                str(dev.device_guid),
                int(dev.vendor_id),
                int(dev.product_id),
                int(getattr(dev, "button_count", 0) or 0),
                int(getattr(dev, "axis_count", 0) or 0),
                int(getattr(dev, "hat_count", 0) or 0),
            )
            for dev in device_initialization.physical_devices()
        ]

    @staticmethod
    def vjoy_devices() -> list[tuple[int, str, int, int, int]]:
        from gremlin import device_initialization

        return [
            (
                int(v.vjoy_id),
                str(v.device_guid),
                int(v.button_count),
                int(v.axis_count),
                int(v.hat_count),
            )
            for v in device_initialization.vjoy_devices()
        ]

    @staticmethod
    def card_key(name: str) -> str:
        from gremlin.modules import store

        return store.card_key(name)

    @staticmethod
    def module_exists(name: str, guid: str) -> bool:
        from gremlin.ui import module_model as mm

        return bool(mm.module_exists(name, guid))

    @staticmethod
    def shown(key: str, raw: str) -> str:
        from gremlin.ui import module_model as mm

        return mm._shown(key, raw)

    def photo(self, name: str, guid: str) -> str:
        if self._hw_made is None:
            self._hw_made = hardware_profile()
        self._hw_made.setDeviceGuid(guid)
        return self._hw_made.profilePhotoUrl(name)

    @staticmethod
    def module_damage(name: str, guid: str) -> str:
        from gremlin.ui import module_model as mm

        return str(mm._module_damage(name, guid) or "")

    @staticmethod
    def claimed_counts(name: str, guid: str) -> tuple[int, int, int]:
        from gremlin.modules.claim import read_claim
        from gremlin.ui import module_model as mm

        claim = read_claim(mm._load_module_doc(name, guid) or {})
        return len(claim["buttons"]), len(claim["axes"]), len(claim["hats"])

    @staticmethod
    def has_image(row_json: str) -> bool:
        import json
        import types

        from gremlin.modules import store
        from gremlin.modules.registry import read_doc
        from gremlin.ui import module_model as mm

        row = types.SimpleNamespace(**json.loads(row_json))
        if not mm._takes_image(row):  # pyright: ignore[reportArgumentType]
            return False
        path = store.module_file(row.raw_name or row.name, row.guid)
        if not path.is_file():
            return False
        ref = store.device_image_ref(read_doc(path) or {})
        return bool(ref) and store.find_picture(path.parent, ref) is not None

    @staticmethod
    def vjoy_in_use_elsewhere(vjoy_id: int) -> bool:
        from gremlin.modules.output import vjoy_in_use_elsewhere

        return bool(vjoy_in_use_elsewhere(vjoy_id))

    @staticmethod
    def old_card_key(guid: str) -> str | None:
        from gremlin.modules import store
        from gremlin.modules.registry import read_doc

        try:
            found = store.dir_of_id(guid)
            if found is None:
                return None
            doc = read_doc(store.module_file_in(found)) or {}
            saved_as = str(doc.get("boundName") or doc.get("device") or "")
            return store.card_key(saved_as) if saved_as.strip() else ""
        except Exception:  # noqa: BLE001 - as _renamed_cards: the card is skipped
            return None

    @staticmethod
    def wires() -> list[tuple[str, str, int]]:
        from gremlin.ui import module_model as mm

        return mm._profile_wire_maps()

    @staticmethod
    def cant_send_bindings() -> list[tuple[str, str, str, str]]:
        from gremlin.modules.output import cant_send_bindings

        def text(value: object) -> str:
            return "" if value is None else str(value)

        return [
            (
                text(item.get("device_guid")),
                str(item.get("input_label", "")),
                str(item.get("mode", "")),
                str(item.get("text", "")),
            )
            for item in cant_send_bindings()
        ]

    # -- the models' own reads and writes --

    @staticmethod
    def plog(line: str) -> None:
        from gremlin.ui.hardware_profile import persist_log

        persist_log(line)

    @staticmethod
    def config_changed() -> None:
        from gremlin.signal import signal

        signal.configChanged.emit()

    @staticmethod
    def profile_id() -> int:
        from gremlin import shared_state

        return id(shared_state.current_profile)

    @staticmethod
    def axis_short(number: int) -> str:
        from gremlin import axis_names

        return axis_names.short_name(number)

    @staticmethod
    def view_doc(name: str, guid: str) -> str:
        import json

        from gremlin.activity_log import trace
        from gremlin.modules import store
        from gremlin.modules.registry import read_doc

        doc: dict = {}
        path = store.module_file(name, guid)
        if path.is_file():
            loaded = read_doc(path)
            doc = loaded or {}
            result = "ok" if loaded is not None else "error"
            trace("READ", "Output Configuration", "viewConfigJson", path, result)
        else:
            trace("READ", "Output Configuration", "viewConfigJson", path, "missing")
        return json.dumps(doc)

    @staticmethod
    def save_view(name: str, guid: str, incoming: str) -> str | None:
        import json

        from gremlin.activity_log import trace
        from gremlin.modules import store
        from gremlin.ui import module_model as mm

        try:
            path = store.module_file_in(store.ensure_device_dir(name, guid))
        except OSError as exc:
            mm._plog("save view failed", name=name, error=exc)
            return None
        module = rust_ui.load()

        def change(doc: dict) -> None:
            out = json.loads(module.module_apply_view(json.dumps(doc), incoming, name))
            doc.clear()
            doc.update(out)

        mm._plog("save view", name=name, path=str(path))
        try:
            if not store.update_path(path, change, "Output Configuration"):
                return None
            written = json.loads(path.read_text(encoding="utf-8"))
            trace("SAVE", "Output Configuration", "saveViewConfig", path, "ok")
        except (OSError, json.JSONDecodeError) as exc:
            mm._plog("save view failed", path=str(path), error=exc)
            trace("SAVE", "Output Configuration", "saveViewConfig", path, "error")
            return None
        if not isinstance(written.get("view"), dict):
            mm._plog("save view mismatch", path=str(path))
            return None
        return str(path)

    # How often an input card looks at its module file for a newer save.
    CLAIM_CHECK_S = 0.5

    def source_friendly(
        self, model: int, slug: str, name: str, guid: str, kind: str, hid: int
    ) -> str:
        """The claim's friendly name for an input of an input card."""
        from gremlin.modules.claim import claim_friendly

        claim = self.source_claim(model, slug, name, guid)
        return claim_friendly(claim, kind, hid) or ""

    def source_claim(self, model: int, slug: str, name: str, guid: str) -> dict:
        """`_source_claim`: an input card's claim, re-read only when its module
        file changed (looked at no more than twice a second)."""
        from gremlin import clock
        from gremlin.modules import store
        from gremlin.modules.claim import read_claim
        from gremlin.ui import module_model as mm

        claims = self._source_claims.setdefault(model, {})
        now = clock.monotonic()
        cached = claims.get(slug)
        if cached is not None and now - cached[0] < self.CLAIM_CHECK_S:
            claim = cached[2]
        else:
            path = store.module_file(name, guid)
            try:
                stat = path.stat()
                stamp: tuple[int, int] | None = (stat.st_mtime_ns, stat.st_size)
            except OSError:
                stamp = None
            if cached is not None and cached[1] == stamp:
                claim = cached[2]
            else:
                doc = mm._load_module_doc(name, guid) if stamp else {}
                claim = read_claim(doc) if doc else {}
            claims[slug] = (now, stamp, claim)
        return claim

    def clear_claims(self, model: int) -> None:
        self._dest_targets.pop(model, None)
        self._source_claims.pop(model, None)

    @staticmethod
    def osc_address(guid: str, kind: str, hid: int) -> str:
        from gremlin.ui import module_model as mm

        return mm._osc_address(guid, kind, hid)

    @staticmethod
    def last_from_hid(direction: str) -> bool:
        from gremlin.modules.gate import status_last_from_hid

        return bool(status_last_from_hid(direction))

    def dest_poll(
        self, model: int, rows: list[tuple[str, str, str]]
    ) -> list[tuple[str, str, int, str]]:
        """`_poll_dest_last`'s reads: outputs only change while a profile runs."""
        from gremlin.shared_state import runtime_active

        if not runtime_active():
            self._dest_snap[model] = {}
            return []
        from gremlin.modules.claim import claim_friendly
        from gremlin.modules.gate import dest_last_change
        from gremlin.modules.output import vjoy_state

        snaps = self._dest_snap.setdefault(model, {})
        out: list[tuple[str, str, int, str]] = []
        for slug, name, guid in rows:
            vid, claim = self.dest_target(model, slug, name, guid)
            if not vid:
                continue
            snap = vjoy_state(vid, claim)
            prev = snaps.get(slug)
            snaps[slug] = snap
            changed = dest_last_change(prev or {}, snap)
            if changed is None:
                continue
            kind, hid = changed
            out.append((slug, kind, int(hid), claim_friendly(claim, kind, hid) or ""))
        return out

    def dest_target(
        self, model: int, slug: str, name: str, guid: str
    ) -> tuple[int, dict]:
        """`_dest_target`: vJoy id and claim of an output card's output module,
        read once per reload."""
        from gremlin.modules.claim import read_claim
        from gremlin.modules.registry import resolve_vjoy_id
        from gremlin.ui import module_model as mm

        targets = self._dest_targets.setdefault(model, {})
        target = targets.get(slug)
        if target is None:
            vid = int(resolve_vjoy_id(name, guid) or 0)
            doc = mm._load_module_doc(name, guid) if vid else None
            target = (vid, read_claim(doc) if doc else {})
            targets[slug] = target
        return target

    @staticmethod
    def local_file(url: str) -> bool:
        from gremlin.ui import module_model as mm

        return mm._local_file(url) is not None

    @staticmethod
    def set_device_image(name: str, guid: str, url: str) -> bool:
        from gremlin.modules import store
        from gremlin.ui import module_model as mm

        src = mm._local_file(url)
        if src is None:
            return False
        try:
            ref = store.set_device_image(name, guid, src, "Home")
        except OSError as exc:
            mm._plog("card image failed", name=name, error=exc)
            ref = ""
        return bool(ref)

    @staticmethod
    def remove_device_image(name: str, guid: str) -> bool:
        from gremlin.modules import store
        from gremlin.ui import module_model as mm

        try:
            done = store.remove_device_image(name, guid, "Home")
        except OSError as exc:
            mm._plog("card image remove failed", name=name, error=exc)
            done = False
        return bool(done)

    @staticmethod
    def logical_damaged() -> bool:
        from gremlin import logical_device_file
        from gremlin.modules import module_file, store

        path = logical_device_file.path()
        reason = store.damage_of(path)
        if reason:
            module_file.report_refused(module_file.ModuleFileDamaged(path, reason))
            return True
        return False

    @staticmethod
    def logical_has_photo() -> bool:
        from gremlin.modules import store
        from gremlin.ui import module_model as mm

        return bool(store.photo_files("Logical Device", mm.LOGICAL_GUID))

    @staticmethod
    def set_logical_image(url: str) -> bool:
        from gremlin import logical_device_file
        from gremlin.modules import store
        from gremlin.ui import module_model as mm

        path = logical_device_file.path()
        rel = mm.import_photo("Logical Device", mm.LOGICAL_GUID, url)
        if not rel:
            return False

        def change(doc: dict) -> None:
            store.set_device_photo(doc, rel, path.parent)

        try:
            return bool(store.update_path(path, change, "Home"))
        except OSError:
            return False

    @staticmethod
    def remove_logical_image() -> bool:
        from gremlin import logical_device_file
        from gremlin.modules import store
        from gremlin.ui import module_model as mm

        path = logical_device_file.path()
        found = store.photo_files("Logical Device", mm.LOGICAL_GUID)
        try:
            store.remove_picture_files(found)

            def change(doc: dict) -> object:
                if not store.device_photo_ref(doc):
                    return False
                store.set_device_photo(doc, "", path.parent)
                return None

            store.update_path(path, change, "Home")
        except OSError:
            return False
        return True

    @staticmethod
    def store_call(name: str, args: list[str]) -> str:
        """The store-only slots of ModuleListModel, by name; the result as JSON."""
        import json

        from gremlin.modules import store
        from gremlin.ui import hardware_profile
        from gremlin.ui import module_model as mm

        window = mm._IMPORT_WINDOW
        result: object = None
        if name == "module_file_names":
            result = store.import_choices(args[0], args[1])
        elif name == "module_file_for":
            result = store.device_dir(args[0], args[1]).name
        elif name == "id_key":
            result = store.id_key(args[0], args[1])
        elif name == "maps_folder_url":
            result = store.folder().as_uri()
        elif name == "imported_folder_url":
            result = store.folder().as_uri()
            if args[0]:
                base = store.device_dir(args[0], args[1])
                if base.is_dir():
                    imported = store.imported_dir(args[0], args[1])
                    result = (imported if imported.is_dir() else base).as_uri()
        elif name == "module_file_exists":
            result = store.module_file(args[0], args[1]).is_file()
        elif name == "import_module_file":
            device, guid, file_name, direction = args
            source = store.resolve_import_source(file_name)
            if source is not None:
                file_name = str(source)
            result = str(store.import_file(device, guid, file_name, direction, window))
        elif name == "import_can_undo":
            result = bool(store.can_undo_file_import(args[0], args[1], window))
        elif name == "drop_import_undo":
            store.drop_file_import_undo(args[0], args[1], window)
        elif name == "undo_last_import":
            result = str(store.undo_file_import(args[0], args[1], window))
        elif name == "delete_preview":
            result = hardware_profile.delete_preview(args[0], args[1])
        elif name == "delete_device":
            from gremlin import device_aliases, history

            device, guid = args
            shown = device_aliases.display_name(guid, " ".join(device.split()))
            token = history.begin_group(f"Deleted {shown}")
            try:
                result = hardware_profile.delete_device(device, guid)
            finally:
                history.end_group(token)
        elif name == "start_fresh":
            try:
                copy = store.move_aside(args[0], args[1])
            except OSError as e:
                mm._plog("start fresh failed", name=args[0], error=e)
                copy = None
            result = "" if copy is None else str(copy)
        elif name == "delete_module_file":
            result = hardware_profile.delete_module_file(args[0], args[1])
        else:
            raise ValueError(f"modules backend: unknown store call {name!r}")
        return json.dumps(result)

    # -- Configure Module --

    @staticmethod
    def open_module(name: str, guid: str) -> str:
        import json

        from gremlin.modules.claim import read_claim
        from gremlin.ui import module_model as mm

        doc = mm._load_module_doc(name, guid)
        claim = read_claim(doc)
        mm._plog(
            "open module",
            name=name,
            guid=guid,
            buttons=claim.get("buttons"),
            axes=claim.get("axes"),
            hats=claim.get("hats"),
            friendly=list(claim.get("friendly") or {}),
        )
        return json.dumps(doc)

    @staticmethod
    def device_info(guid: str) -> tuple[list[int], int, int] | None:
        from gremlin.modules import hardware

        try:
            info = hardware.device_info(guid)
        except Exception:  # noqa: BLE001 - as loadDevice: no controls read
            return None
        if info is None:
            return None
        axes = [int(info.axis_map[i].axis_index) for i in range(info.axis_count)]
        return axes, int(info.button_count), int(info.hat_count)

    @staticmethod
    def device_connected(guid: str, name: str) -> bool:
        from gremlin.ui import module_model as mm

        # As the Python model asked: the id alone when there is no name.
        if not name:
            return bool(mm._device_connected(guid))
        return bool(mm._device_connected(guid, name))

    @staticmethod
    def osc_items() -> list[tuple[bool, int, str, str]]:
        from gremlin.osc import OscDevice
        from gremlin.types import InputType

        return [
            (
                item.input_type == InputType.JoystickAxis,
                int(item.input_id),
                str(item.uid),
                str(item.label),
            )
            for item in OscDevice().rows.rows()
        ]

    @staticmethod
    def keyboard_listed() -> list[tuple[int, bool, str]]:
        """The keys `_load_keyboard` walks, in its order."""
        from gremlin import keyboard as gremlin_keyboard

        skip = {"noname", "eraseeof", "zoom"}
        out: list[tuple[int, bool, str]] = []
        for name, key in gremlin_keyboard.g_name_to_key.items():
            if name in skip:
                continue
            out.append((int(key.scan_code), bool(key.is_extended), str(key.name)))
        for ch in list("abcdefghijklmnopqrstuvwxyz0123456789`-=[]\\;'\",./"):
            try:
                key = gremlin_keyboard.key_from_name(ch)
            except Exception:  # noqa: BLE001, S112 - as _load_keyboard
                continue
            out.append((int(key.scan_code), bool(key.is_extended), str(key.name)))
        return out

    @staticmethod
    def key_from_code(scan: int, extended: bool) -> tuple[int, bool, str] | None:
        from gremlin import keyboard as gremlin_keyboard

        try:
            key = gremlin_keyboard.key_from_code(scan, extended)
        except Exception:  # noqa: BLE001 - "Key <scan>"
            return None
        return int(key.scan_code), bool(key.is_extended), str(key.name)

    @staticmethod
    def set_order(keys: list[int]) -> list[int]:
        return list({int(k) for k in keys})

    @staticmethod
    def typing_in_a_text_box() -> bool:
        from gremlin.ui import module_model as mm

        return bool(mm._typing_in_a_text_box())

    @staticmethod
    def same_device(event_guid: str, guid: str, name: str) -> str | None:
        """`_same_device`: the id to keep (a re-plugged stick's new one), or None."""
        from gremlin import device_initialization
        from gremlin.modules import store
        from gremlin.modules.ids import guid_key

        if guid_key(event_guid) == guid_key(guid):
            return guid
        if not name:
            return None
        try:
            devices = list(device_initialization.joystick_devices())
        except Exception:  # noqa: BLE001 - as _same_device
            devices = []
        want = store.card_key(name)
        ev = guid_key(event_guid)
        for dev in devices:
            if guid_key(dev.device_guid) != ev:
                continue
            if store.card_key(dev.name) == want or dev.name == name:
                return str(dev.device_guid)
        return None

    @staticmethod
    def claim_path(name: str, guid: str) -> tuple[str | None, str]:
        from gremlin.modules import store

        try:
            return str(store.module_file_in(store.ensure_device_dir(name, guid))), ""
        except OSError as exc:
            return None, repr(exc)

    @staticmethod
    def write_claim(args_json: str) -> tuple[str, int] | None:
        """saveClaim's write (through the open edit, else the store) and its
        read back; None where Python's saveClaim returned False."""
        import json
        from pathlib import Path

        from gremlin.activity_log import trace
        from gremlin.modules import store
        from gremlin.modules.registry import is_output_name
        from gremlin.ui import module_model as mm

        args = json.loads(args_json)
        name, guid, path = args["name"], args["guid"], Path(args["path"])
        photo, remove_image = args["photo"], bool(args["remove_image"])
        output = is_output_name(name)
        module = rust_ui.load()
        input_json = json.dumps(args["input"])

        def change(doc: dict) -> None:
            params = {
                "name": name,
                "direction": args["direction"],
                "guid": guid,
                "connected": bool(guid) and bool(mm._device_connected(guid, name)),
                "keyboard": bool(args["keyboard"]),
                "photo": photo,
                "remove_image": remove_image,
                "normal_photo": store.normal_ref(photo) if photo else "",
            }
            out, set_photo = module.module_apply_claim(
                json.dumps(doc), input_json, json.dumps(params)
            )
            doc.clear()
            doc.update(json.loads(out))
            if set_photo:
                # An output's photo: the bottom background picture (07 S127).
                store.set_device_photo(doc, photo, path.parent)

        editing = (
            store.edit_temp_dir(name, guid, mm._SETUP_EDIT) / store.STATE_FILE
        ).is_file()
        try:
            if editing:
                error = store.commit_edit(
                    name, guid, change, mm._SETUP_EDIT, "Configure Module"
                )
                if error:
                    mm._plog("save claim failed", path=str(path), error=error)
                    return None
            elif not store.update_path(path, change, "Configure Module"):
                return None
            elif remove_image and not output:
                # No edit to clean up after: the dropped image file goes here.
                store.remove_unused_pictures(name, guid)
            written = json.loads(path.read_text(encoding="utf-8"))
            trace("SAVE", "Configure Module", "saveClaim", path, "ok")
        except (OSError, json.JSONDecodeError) as exc:
            mm._plog("save claim failed", path=str(path), error=exc)
            trace("SAVE", "Configure Module", "saveClaim", path, "error")
            return None
        return json.dumps(written), path.stat().st_size

    @staticmethod
    def slot_overflow(value: str, past_64_bits: bool) -> None:
        """What PySide did when a slot's int result did not fit Qt's int: the
        errors went to sys.excepthook (the program logs them), with its warning
        between them."""
        import sys
        import warnings

        if past_64_bits:
            error = OverflowError("int too big to convert")
            sys.excepthook(OverflowError, error, None)
        warnings.warn(
            f"libshiboken: Overflow: Value {value} exceeds limits of type  "
            '[signed] "int" (4bytes).',
            RuntimeWarning,
            stacklevel=2,
        )
        sys.excepthook(OverflowError, OverflowError(), None)

    # -- module file watch --

    @staticmethod
    def module_stamp(name: str, guid: str) -> tuple[str, tuple[int, int] | None]:
        from gremlin.modules import store

        path = store.module_file(name, guid)
        try:
            stat = path.stat()
        except OSError:
            return str(path), None
        return str(path), (stat.st_mtime_ns, stat.st_size)

    @staticmethod
    def read_doc(name: str, guid: str) -> str:
        import json

        from gremlin.modules import store

        return json.dumps(store.read(name, guid) or None)


def _home_joy(event: object) -> None:
    """InputModuleRuntime().event: the card of the event's device shows it."""
    from gremlin import input_thread
    from gremlin.modules.claim import kind_of

    if event is None:
        return
    kind = kind_of(getattr(event, "event_type", None)) or "button"
    try:
        hid = float(int(getattr(event, "identifier", 0) or 0))
    except (TypeError, ValueError):
        hid = float("nan")
    guid = str(getattr(event, "device_guid", ""))
    module = rust_ui.load()
    # Inline (tests): applied at once; else the newest per device, once per
    # event-loop turn (the model's own queue, as `_joy_pending` was).
    kind_of_notice = "joy-inline" if input_thread.is_inline() else "joy"
    module.modules_notice(0, kind_of_notice, guid, kind, hid, False)


def _joy_spec(event: object) -> str:
    """A joystick event as DriverInputModel reads it (JSON)."""
    import json

    from gremlin.types import InputType

    et = getattr(event, "event_type", None)
    kinds = {
        InputType.JoystickAxis: "axis",
        InputType.JoystickHat: "hat",
        InputType.JoystickButton: "button",
    }
    kind = kinds.get(et, "other") if et is not None else "other"  # pyright: ignore[reportArgumentType, reportCallIssue]
    value = getattr(event, "value", None)
    if isinstance(value, bool):
        value = int(value)
    if isinstance(value, tuple):
        value = list(value) if len(value) == 2 else "?"
    elif value is not None and not isinstance(value, (int, float, str)):
        value = "?"
    try:
        ident: int | None = int(getattr(event, "identifier", None))  # pyright: ignore[reportArgumentType]
    except Exception:  # noqa: BLE001 - as _on_joy: no press
        ident = None
    return json.dumps(
        {
            "synthetic": bool(getattr(event, "synthetic", False)),
            "type": kind,
            "value": value,
            "is_pressed": False
            if getattr(event, "is_pressed", None) is False
            else None,
            "identifier": ident,
            "device_guid": str(getattr(event, "device_guid", "")),
        }
    )


def _input_joy(event: object) -> None:
    if event is None:
        return
    rust_ui.load().modules_notice(1, "joy", _joy_spec(event), "", 0.0, False)


def _input_key(event: object) -> None:
    import json

    if event is None:
        return
    try:
        ident = getattr(event, "identifier", None)
        pair: list | None = [int(ident[0]), bool(ident[1])]  # pyright: ignore[reportOptionalSubscript, reportIndexIssue]
    except Exception:  # noqa: BLE001 - as _on_key: no press
        pair = None
    spec = {
        "synthetic": bool(getattr(event, "synthetic", False)),
        "is_pressed": False if getattr(event, "is_pressed", None) is False else None,
        "identifier": pair,
    }
    rust_ui.load().modules_notice(1, "key", json.dumps(spec), "", 0.0, False)


class _ModulesFeed(QtCore.QObject):
    """Receives the input feeds on the main thread (queued, as the Python
    models' own slots did) and passes each event to the Rust models."""

    @QtCore.Slot(object)
    def home_event(self, event: object) -> None:
        _home_joy(event)

    @QtCore.Slot(object)
    def input_joy(self, event: object) -> None:
        _input_joy(event)

    @QtCore.Slot(object)
    def input_key(self, event: object) -> None:
        _input_key(event)


_feed: _ModulesFeed | None = None


@_default_install
def install_modules(backend: object | None = None) -> None:
    """Connects the Rust module models (Home's cards, Configure Module's
    list, the module file watch, Options' card sizes) to the program and to
    its notices. The app does it at start-up, before any QML loads;
    `backend` is for tests; installing again replaces the backend."""
    from gremlin import event_handler
    from gremlin.signal import signal
    from gremlin.ui import module_model as mm

    module = rust_ui.load()
    mm._ensure_display_options()
    global _modules_backend, _modules_connected
    _modules_backend = backend if backend is not None else _ModulesBackend()
    module.set_modules_backend(_modules_backend)
    if _modules_connected:
        return
    _modules_connected = True

    def notice(cls: int, kind: str):  # noqa: ANN202
        return lambda *_args: module.modules_notice(cls, kind, "", "", 0.0, False)

    global _feed
    _feed = _ModulesFeed()
    queued = QtCore.Qt.ConnectionType.QueuedConnection
    try:
        listener = event_handler.EventListener()
        listener.device_change_event.connect(notice(0, "devices"))
        listener.device_change_event.connect(notice(1, "devices"))
        listener.joystick_event.connect(_feed.input_joy, queued)
        listener.keyboard_event.connect(_feed.input_key, queued)
    except Exception:  # noqa: BLE001, S110 - as DriverInputModel: no listener, no presses
        pass
    signal.profileChanged.connect(notice(0, "profile"))
    signal.configChanged.connect(notice(0, "config"))
    signal.bindingsChanged.connect(notice(0, "bindings"))
    signal.deviceNamesChanged.connect(notice(0, "names"))
    signal.moduleFilesChanged.connect(notice(0, "files"))
    signal.moduleFilesChanged.connect(notice(2, "files"))
    signal.logicalDeviceReloaded.connect(notice(0, "logical"))
    signal.cantSendChanged.connect(notice(0, "cantsend"))
    from gremlin import input_thread
    from gremlin.modules.runtime import InputModuleRuntime

    # Emitted on the input thread: queued, so the slot runs on the main
    # thread (tests: Auto; thread-ui.md 1.1).
    InputModuleRuntime().event.connect(  # pyright: ignore[reportAttributeAccessIssue]
        _feed.home_event,
        QtCore.Qt.ConnectionType.AutoConnection
        if input_thread.is_inline()
        else QtCore.Qt.ConnectionType.QueuedConnection,
    )


def _edit_lock_owner() -> int:
    """`Backend.instance`'s QObject* address, 0 before the backend exists."""
    import sys

    import shiboken6

    backend = sys.modules.get("gremlin.ui.backend")
    owner = getattr(getattr(backend, "Backend", None), "instance", None)
    if owner is None:
        return 0
    return int(shiboken6.getCppPointer(owner)[0])


@_default_install
def install_edit_lock() -> None:
    """Connects the Rust EditLock (the pages' edit lock, 06 S13) to the rule
    (gremlin.binding_summary.editing_locked) and to the backend's Run and Stop
    (each new lock follows `Backend.instance.activityChanged`, as the Python
    one did). The app does it at start-up, before any QML loads; installing
    again replaces the first."""
    from gremlin.binding_summary import editing_locked

    rust_ui.load().set_edit_lock_backend(editing_locked, _edit_lock_owner)


# ---- H24 part A: the binding pages' profile backend (05 S142) -------------------


_Key = tuple[str, str, int, str]


def _no_input(key: _Key | None) -> Exception:
    from gremlin import error

    return error.GremlinError(f"No input {key!r} in the open profile")


class _LayoutProfileBackend:
    """The open profile as the Rust binding pages ask it (native/crates/ui
    python.rs `PyLayoutProfile`, the engine's ProfileAccess, and its
    LayoutHost): one call per question, named as the Rust side calls it.
    Inputs cross as (device guid text, input type name, input id, mode); a
    snapshot as JSON text. `profile` reads the profile (the open one when
    None); tests give their own. The pane's InputItemModel stays Python: it
    is made here over the open draft, its address handed back."""

    def __init__(self, profile: Callable[[], Profile | None] | None = None) -> None:
        self._profile_of = profile
        # The pane's open draft (one at a time) and its InputItemModels.
        self._draft: Draft | None = None
        self.pane_shadow: InputItem | None = None
        self._panes: dict[int, QtCore.QObject] = {}

    def _profile(self) -> Profile | None:
        if self._profile_of is not None:
            return self._profile_of()
        from gremlin import shared_state

        return shared_state.current_profile

    # Keys

    @staticmethod
    def _guid(text: str) -> uuid.UUID:
        return uuid.UUID(text)

    @staticmethod
    def _key_of(item: InputItem) -> _Key:
        from gremlin.types import InputType

        kind, input_id = item.input_type, item.input_id
        if kind is None:
            raise _no_input(None)
        if kind == InputType.Keyboard:
            # A keyboard key's id is its ScanCode (scan code, extended) as the
            # Keyboard module's claim holds it: key_id (extended in bit 16).
            from gremlin.modules.claim import key_id_of

            input_id = key_id_of(input_id)
        if not isinstance(input_id, int):
            raise _no_input(None)
        name = InputType.to_string(kind)
        return (str(item.device_id), name, input_id, str(item.mode))

    def _python_key(self, key: _Key) -> tuple:
        from gremlin.types import InputType

        guid, kind, input_id, mode = key
        kind = InputType.to_enum(kind)
        if kind == InputType.Keyboard:
            # Back to the profile's ScanCode: key_code of the key id.
            from gremlin.key_names import key_code

            return (self._guid(guid), kind, key_code(int(input_id)), mode)
        return (self._guid(guid), kind, int(input_id), mode)

    def _item(self, key: _Key | None, create: bool = False) -> InputItem | None:
        profile = self._profile()
        if key is None or profile is None:
            return None
        guid, kind, input_id, mode = self._python_key(key)
        return profile.get_input_item(
            guid, kind, input_id, mode, create_if_missing=create
        )

    # The profile

    def has_profile(self) -> bool:
        return self._profile() is not None

    @staticmethod
    def editing_locked() -> bool:
        from gremlin.binding_summary import editing_locked

        return bool(editing_locked())

    def mode_names(self) -> list[str]:
        profile = self._profile()
        return list(profile.modes.mode_names()) if profile is not None else []

    def device_bound_modes(self, guid: str) -> list[str]:
        profile = self._profile()
        if profile is None:
            return []
        items = profile.inputs.get(self._guid(guid), [])
        return list(dict.fromkeys(str(i.mode) for i in items if i.action_sequences))

    def find_input(self, guid: str, kind: str, input_id: int, mode: str) -> _Key | None:
        item = self._item((guid, kind, input_id, mode))
        return self._key_of(item) if item is not None else None

    def create_input(
        self, guid: str, kind: str, input_id: int, mode: str
    ) -> _Key | None:
        item = self._item((guid, kind, input_id, mode), create=True)
        return self._key_of(item) if item is not None else None

    def sequences(self, key: _Key | None) -> list[tuple[int, str, str]]:
        from gremlin.binding_summary import sequences_for_item

        return list(sequences_for_item(self._item(key)))

    def leaves(self, key: _Key | None) -> list[tuple[str, str, str]]:
        from gremlin.binding_summary import item_leaves

        return list(item_leaves(self._item(key)))

    def scan(self, key: _Key | None) -> tuple[dict[int, str], int, list[str], bool]:
        # ONE OWNER NOTE: input_scan moves with gremlin/ui/control_layout.py's
        # removal (part E); until then it is read from there.
        from gremlin.ui.control_layout import input_scan

        found = input_scan(self._item(key))
        return (
            dict(found.cant),
            int(found.not_found),
            list(found.devices),
            bool(found.condition),
        )

    def sequence_count(self, key: _Key) -> int:
        item = self._item(key)
        return len(item.action_sequences) if item is not None else 0

    def snapshot(self, key: _Key) -> str | None:
        import json

        profile = self._profile()
        item = self._item(key)
        if profile is None or item is None:
            return None
        copy = profile.library.snapshot(item)
        return None if copy is None else json.dumps(copy)

    def restore_input(self, key: _Key, side: str | None, check_only: bool) -> None:
        import json

        profile = self._profile()
        if profile is None:
            return
        copy = None if side is None else json.loads(side)
        profile.library.restore(self._python_key(key), copy, check_only=check_only)

    def remove_binding(self, key: _Key, index: int) -> None:
        profile = self._profile()
        item = self._item(key)
        if profile is None or item is None:
            return
        binding = item.action_sequences[index]
        item.remove_item_binding(binding)
        profile.library.release([binding.root_action])

    def device_inputs(self, guid: str) -> list[_Key]:
        profile = self._profile()
        if profile is None:
            return []
        return [self._key_of(i) for i in profile.inputs.get(self._guid(guid), [])]

    def drop_inputs(self, guid: str, keys: list[_Key]) -> None:
        profile = self._profile()
        if profile is None:
            return
        wanted = {tuple(k) for k in keys}
        device = self._guid(guid)
        doomed = [
            i for i in profile.inputs.get(device, []) if self._key_of(i) in wanted
        ]
        if doomed:
            profile.drop_inputs(device, doomed)

    # The pane's draft

    def _draft_info(self, draft: Draft) -> tuple[bool, int, str, str]:
        from gremlin.profile import bindings_fingerprint

        self._draft = draft
        self.pane_shadow = draft.item
        sequences = draft.item.action_sequences
        return (
            bool(draft.whole),
            len(sequences),
            bindings_fingerprint(sequences),
            str(draft.item.mode),
        )

    def draft_open(
        self, real: _Key | None, seq: int | None, key: _Key, blank: bool
    ) -> tuple[bool, int, str, str]:
        profile = self._profile()
        if profile is None:
            raise _no_input(key)
        draft = profile.library.draft(
            self._item(real), seq, key=self._python_key(key), blank=blank
        )
        return self._draft_info(draft)

    def draft_reopen(self, real: _Key, only: int | None) -> tuple[bool, int, str, str]:
        item = self._item(real)
        if item is None:
            raise _no_input(real)
        return self._draft_info(item.library.draft(item, only))

    def draft_state(self) -> tuple[int, str] | None:
        from gremlin.profile import bindings_fingerprint

        if self._draft is None:
            return None
        sequences = self._draft.item.action_sequences
        return (len(sequences), bindings_fingerprint(sequences))

    def draft_commit(self, real: _Key, place: int | None) -> int:
        item = self._item(real)
        if item is None or self._draft is None:
            raise _no_input(real)
        # DraftOutdated leaves the draft open, as the Python model's did.
        index = int(item.library.commit(self._draft, item, place))
        self._draft = None
        return index

    def draft_discard(self) -> None:
        draft, self._draft = self._draft, None
        self.pane_shadow = None
        if draft is not None:
            draft.library.discard(draft)

    # The program's side of a page model

    def make_pane_model(self, model: int) -> int:
        """InputItemModel(draft.item, 0, model) over the open draft."""
        import shiboken6

        from gremlin.ui.profile import InputItemModel

        if self.pane_shadow is None:
            return 0
        pane = InputItemModel(self.pane_shadow, 0, rust_ui.wrap(model))
        address = int(shiboken6.getCppPointer(pane)[0])
        self._panes[address] = pane
        return address

    def drop_pane_model(self, pane: int) -> None:
        model = self._panes.pop(int(pane), None)
        if model is not None:
            model.deleteLater()

    def mode_renamed(self, old: str, new: str) -> None:
        """The open pane's item follows a renamed mode (the engine's steps
        follow it themselves)."""
        shadow = self.pane_shadow
        if shadow is not None and shadow.mode == old:
            shadow.mode = new

    @staticmethod
    def notify(title: str, text: str) -> None:
        from gremlin.signal import signal

        signal.showNotification.emit(title, text)

    @staticmethod
    def actions_changed() -> None:
        from gremlin.signal import signal

        signal.actionsChanged.emit()


# ---- H24 part C: the Keyboard page (05 S128, S131) ---------------------------------


class _NoticeForwarder(QtCore.QObject):
    """The program's change notices every binding-page model took from the
    signal hub in its constructor (control_layout's __init__): one connection
    here hands each to every live Rust page model, in their creation order,
    now (native/crates/ui control_layout_model.rs `deliver_notice`)."""

    @QtCore.Slot()
    def on_profile(self) -> None:
        rust_ui.load().layout_notice("_on_profile", "", "")

    @QtCore.Slot(str, str)
    def on_mode_renamed(self, old: str, new: str) -> None:
        rust_ui.load().layout_notice("_on_mode_renamed", old, new)

    @QtCore.Slot(str)
    def on_mode_deleted(self, name: str) -> None:
        rust_ui.load().layout_notice("_on_mode_deleted", name, "")

    @QtCore.Slot()
    def on_cant_send(self) -> None:
        rust_ui.load().layout_notice("_on_cant_send", "", "")


_notices: _NoticeForwarder | None = None


def connect_layout_notices() -> None:
    """Connects the signal hub's notices to the Rust page models (once; every
    page's backend calls it)."""
    global _notices
    if _notices is not None:
        return
    from gremlin.signal import signal

    _notices = _NoticeForwarder()
    signal.profileChanged.connect(_notices.on_profile)
    signal.modeRenamed.connect(_notices.on_mode_renamed)
    signal.modeDeleted.connect(_notices.on_mode_deleted)
    # What can be sent changed: the output layer's one notice.
    signal.cantSendChanged.connect(_notices.on_cant_send)


def disconnect_layout_notices() -> None:
    """Takes the connections back (tests; the app keeps them for its run)."""
    global _notices
    forwarder, _notices = _notices, None
    if forwarder is None:
        return
    from gremlin.signal import signal

    for notice, slot in (
        (signal.profileChanged, forwarder.on_profile),
        (signal.modeRenamed, forwarder.on_mode_renamed),
        (signal.modeDeleted, forwarder.on_mode_deleted),
        (signal.cantSendChanged, forwarder.on_cant_send),
    ):
        with contextlib.suppress(RuntimeError, TypeError):
            notice.disconnect(slot)
    forwarder.deleteLater()


class _KeyForwarder(QtCore.QObject):
    """Hands the Keyboard module's key events to the Rust Keyboard models
    (every live one counts them): the slot the Python model had, on the main
    thread."""

    @QtCore.Slot(object)
    def on_key(self, event: object) -> None:
        from gremlin import threads
        from gremlin.modules.claim import key_id_of

        threads.assert_main("KeyboardLayoutModel._on_key")
        ident = key_id_of(getattr(event, "identifier", None))
        if ident is None:
            return
        rust_ui.load().keyboard_key(
            ident,
            bool(event.is_pressed),  # type: ignore[attr-defined]
            bool(getattr(event, "synthetic", False)),
        )


class _KeyboardBackend(_LayoutProfileBackend):
    """The Keyboard page's questions (native/crates/ui binding_pages/
    keyboard_python.rs): the Keyboard module file's layout and names (the
    store's unsaved layouts), the key table and the Notes, on top of the
    profile questions. Keys cross as (scan code, extended) pairs and key ids."""

    DEVICE_NAME = "Keyboard"
    KEY_PREFIX = "key:"

    def __init__(self, profile: Callable[[], Profile | None] | None = None) -> None:
        super().__init__(profile)
        self._forwarder: _KeyForwarder | None = None

    @staticmethod
    def guid_text() -> str:
        import dill

        return str(dill.UUID_Keyboard)

    def attach(self) -> None:
        """Connects the Keyboard module's key events (once): queued to the
        main thread, none merged (each press and release counts)."""
        if self._forwarder is not None:
            return
        from gremlin import input_thread
        from gremlin.modules.runtime import InputModuleRuntime

        connect_layout_notices()
        self._forwarder = _KeyForwarder()
        InputModuleRuntime().key_event.connect(
            self._forwarder.on_key,
            QtCore.Qt.ConnectionType.AutoConnection
            if input_thread.is_inline()
            else QtCore.Qt.ConnectionType.QueuedConnection,
        )

    def detach(self) -> None:
        """Takes the connections `attach` made back (tests; the app keeps them
        for its whole run)."""
        forwarder, self._forwarder = self._forwarder, None
        if forwarder is None:
            return
        from gremlin.modules.runtime import InputModuleRuntime

        with contextlib.suppress(RuntimeError, TypeError):
            InputModuleRuntime().key_event.disconnect(forwarder.on_key)
        forwarder.deleteLater()
        disconnect_layout_notices()

    # The Keyboard module file's layout and names

    def layout(self) -> tuple[list[str], list[str], list[tuple[str, str]]]:
        from gremlin.modules import store

        layout = store.layout_for(self.guid_text(), self.DEVICE_NAME)
        return (
            list(layout["groups"]),
            list(layout["order"]),
            list(layout["group_of"].items()),
        )

    def friendly_name_for(self, ident: int) -> str:
        from gremlin.modules import store

        return store.friendly_name_for(
            self.guid_text(), self.KEY_PREFIX + str(ident), self.DEVICE_NAME
        )

    def friendly_name(self, ident: int) -> str:
        from gremlin.modules import store

        return store.friendly_name(
            self.guid_text(), self.KEY_PREFIX + str(ident), self.DEVICE_NAME
        )

    def set_pending(
        self,
        groups: list[str],
        order: list[str],
        group_of: list[tuple[str, str]],
        names: list[tuple[str, str]],
    ) -> None:
        from gremlin.modules import store

        store.set_pending_layout(
            self.guid_text(),
            store.normalize_layout(
                {"groups": groups, "order": order, "group_of": dict(group_of)}
            ),
            dict(names),
            self.DEVICE_NAME,
        )

    # The key table and the profile's keys

    def profile_codes(self) -> list[tuple[int, bool]]:
        """Every key of the profile, any mode, in profile order."""
        import dill
        from gremlin.modules.claim import key_id_of

        profile = self._profile()
        items = (
            profile.inputs.get(dill.UUID_Keyboard, []) if profile is not None else []
        )
        codes: list[tuple[int, bool]] = []
        for item in items:
            code = tuple(item.input_id)  # type: ignore[arg-type]
            if key_id_of(code) is not None:
                codes.append((int(code[0]), bool(code[1])))
        return codes

    @staticmethod
    def key_name(scan: int, extended: bool) -> str:
        from gremlin.key_names import key_name

        return key_name((scan, extended))

    @staticmethod
    def virtual_code(scan: int, extended: bool) -> int | None:
        from gremlin import keyboard

        try:
            return int(keyboard.key_from_code(scan, extended).virtual_code)
        except Exception:  # noqa: BLE001 - an unknown key sorts last
            return None

    def item_note(self, key: _Key | None) -> str:
        from gremlin.binding_summary import item_note

        return item_note(self._item(key))

    @staticmethod
    def follow_state() -> tuple[bool, bool, bool]:
        """What may_follow reads: Options "Input highlighting", the hold on
        highlighting and Run."""
        from gremlin import shared_state
        from gremlin.config import Configuration

        return (
            bool(Configuration().value("ui", "general", "input-highlighting")),
            bool(shared_state.suspend_input_highlighting()),
            bool(shared_state.runtime_active()),
        )

    def pending_changed(self, what: str, guid: str) -> None:
        """store's listener: the unsaved Keyboard layout was dropped or
        replaced (also by another writer): the models read it again."""
        import dill
        from gremlin.modules import ids

        if what not in ("discarded", "replaced"):
            return
        if guid and ids.guid_key(guid) != ids.guid_key(dill.UUID_Keyboard):
            return
        rust_ui.load().keyboard_pending()


_keyboard_backend: _KeyboardBackend | None = None


@_default_install
def install_keyboard(backend: object | None = None) -> object:
    """Connects the Rust KeyboardLayoutModel (the Keyboard page) to the
    profile, the Keyboard module file's layout and the key events. The app does
    it at start-up, before any QML loads; `backend` is for tests (a
    `_KeyboardBackend` over their profile); installing again replaces the
    backend. Returns the backend."""
    from gremlin.modules import store

    global _keyboard_backend
    made = backend if backend is not None else _KeyboardBackend()
    rust_ui.load().set_keyboard_backend(made)
    if _keyboard_backend is not None:
        store.remove_pending_listener(_keyboard_backend.pending_changed)
        _keyboard_backend.detach()
    store.add_pending_listener(made.pending_changed)  # type: ignore[attr-defined]
    _keyboard_backend = made  # type: ignore[assignment]
    return made


# ---- H24 part D: the Device Bindings page's backend (05 S121-S131, S142) ---------


# The Device Bindings page models' backends by the model's address (for tests).
hardware_backends: weakref.WeakValueDictionary[int, _HardwareBackend] = (
    weakref.WeakValueDictionary()
)


class _HardwareBackend(_LayoutProfileBackend):
    """What the Rust HardwareLayoutModel asks of the program (native/crates/ui
    binding_pages/hardware_python.rs `PyHardwareBackend`), one object per
    model: the device, its input module file's claim, layout and names, the
    names of the inputs, and the page's own notes. Each call is the one
    Python's HardwareLayoutStore / HardwareLayoutModel made at that point."""

    def __init__(self, profile: Callable[[], Profile | None] | None = None) -> None:
        super().__init__(profile)
        self._device: object | None = None
        self._mapping: object | None = None
        self._mapping_read = False
        # The edit the Sensitivity window set for `applyEdit` (it runs inside
        # the page's Undo step).
        self.pending_edit: Callable[[], None] | None = None

    def run_edit(self) -> None:
        if self.pending_edit is not None:
            self.pending_edit()

    def bind(self, model: int) -> None:
        """The model this backend serves (its QObject* address); the backend
        of a model is found in `hardware_backends`."""
        hardware_backends[int(model)] = self
        connect_layout_notices()

    # The device and its module file

    def device_info(
        self, guid: str
    ) -> tuple[list[int], int, int, int] | None:
        from gremlin.modules import hardware

        self._mapping, self._mapping_read = None, False
        try:
            self._device = hardware.device_info(guid)
        except Exception:  # noqa: BLE001 - not connected: no rows
            self._device = None
        device = self._device
        if device is None:
            return None
        return (
            [int(axis.axis_index) for axis in device.axis_map],  # type: ignore[attr-defined]
            int(device.axis_count),  # type: ignore[attr-defined]
            int(device.button_count),  # type: ignore[attr-defined]
            int(device.hat_count),  # type: ignore[attr-defined]
        )

    def device_uuid(self, guid: str) -> str | None:
        nested = getattr(getattr(self._device, "device_guid", None), "uuid", None)
        return str(nested) if isinstance(nested, uuid.UUID) else None

    @staticmethod
    def _path(guid: str, device_name: str) -> Path | None:
        from gremlin.modules import store

        if not guid:
            return None
        if device_name:
            return store.module_file(device_name, guid)  # type: ignore[no-any-return]
        # By id only: the folder holding the id (03 S1), never one by name.
        folder = store.dir_of_id(guid)
        return store.module_file_in(folder) if folder is not None else None  # type: ignore[no-any-return]

    def claim(
        self, guid: str, device_name: str
    ) -> tuple[list[tuple[str, list[int]]], list[tuple[str, int, str]]]:
        """(claimed ids by kind, your names (kind, id, name))."""
        from gremlin.modules import store
        from gremlin.modules.claim import claim_friendly, claim_ids, read_claim

        path = self._path(guid, device_name)
        doc = store.read_path(path) if path is not None and path.is_file() else {}
        claim = read_claim(doc) if doc else {}
        ids: list[tuple[str, list[int]]] = []
        friendly: list[tuple[str, int, str]] = []
        for kind in ("axis", "button", "hat"):
            claimed = [int(hid) for hid in claim_ids(claim, kind)]
            ids.append((kind, claimed))
            friendly.extend(
                (kind, hid, str(claim_friendly(claim, kind, hid) or ""))
                for hid in claimed
            )
        return ids, friendly

    def mapping_name(self, guid: str, kind: str, hid: int) -> str | None:
        """The device database's name of an input; None: use the plain one."""
        from gremlin.modules.claim import type_of

        if self._device is None:
            return None
        if not self._mapping_read:
            self._mapping_read = True
            try:
                from gremlin.input_cache import DeviceDatabase

                self._mapping = DeviceDatabase().get_mapping(self._device)
            except Exception:  # noqa: BLE001 - no names: the plain ones are used
                self._mapping = None
        if self._mapping is None:
            return None
        try:
            return str(self._mapping.input_name((type_of(kind), int(hid))))  # type: ignore[attr-defined]
        except Exception:  # noqa: BLE001 - the plain name instead
            return None

    @staticmethod
    def plain_name(kind: str, hid: int) -> str:
        from gremlin import common
        from gremlin.modules.claim import type_of

        return common.input_to_ui_string(type_of(kind), int(hid))  # type: ignore[no-any-return]

    @staticmethod
    def layout_for(
        guid: str, device_name: str
    ) -> tuple[list[str], list[str], list[tuple[str, str]]]:
        """The unsaved layout, else the file's: (groups, order, group_of)."""
        from gremlin.modules import store

        layout = store.layout_for(guid, device_name) if guid else {}
        return (
            list(layout.get("groups", [])),
            list(layout.get("order", [])),
            list(dict(layout.get("group_of", {})).items()),
        )

    @staticmethod
    def pending_names(guid: str) -> list[tuple[str, str]] | None:
        from gremlin.modules import store

        pending = store.pending_layout(guid) if guid else None
        if not pending:
            return None
        return list(dict(pending.get("names", {})).items())

    @staticmethod
    def set_pending(
        guid: str,
        groups: list[str],
        order: list[str],
        group_of: list[tuple[str, str]],
        names: list[tuple[str, str]],
        device_name: str,
    ) -> None:
        """Holds the layout and names unsaved until File > Save (CS1)."""
        from gremlin.modules import store

        layout = {"groups": groups, "order": order, "group_of": dict(group_of)}
        store.set_pending_layout(guid, layout, dict(names), device_name)

    # The page's own notes

    def item_note(self, key: _Key | None, indices: list[int] | None) -> str:
        from gremlin.binding_summary import item_note

        return item_note(self._item(key), indices)

    def sequence_leaves(self, key: _Key, index: int) -> list[tuple[str, str, str]]:
        from gremlin.binding_summary import collect_leaves

        item = self._item(key)
        sequences = getattr(item, "action_sequences", None) or []
        root = sequences[index].root_action
        return list(collect_leaves(root)) if root is not None else []

    def sequence_is_simple(self, key: _Key | None, index: int) -> bool:
        from gremlin.binding_summary import sequence_is_simple

        return bool(sequence_is_simple(self._item(key), index))

    @staticmethod
    def type_filter_names() -> list[str]:
        from gremlin.binding_summary import type_filter_names

        return list(type_filter_names())

    @staticmethod
    def input_item_changed(index: int) -> None:
        """`signal.inputItemChanged.emit(index)`: the other views hear it."""
        from gremlin.signal import signal

        signal.inputItemChanged.emit(int(index))


_hardware_connected = False


@_default_install
def install_hardware_layout(
    profile: Callable[[], Profile | None] | None = None,
    backend: Callable[[], object] | None = None,
    device_events: bool = False,
) -> None:
    """Connects the Rust HardwareLayoutModel (the Device Bindings page) to the
    program: a backend per model, and the program's notices to every model: the
    shared hub (`connect_layout_notices`: profile, modes, what can be sent) and
    this page's own (input changes, the config, device changes and the module
    store's held changes), sent through the same `layout_notice`. The app does
    it at start-up, before
    any QML loads (with `device_events`: it follows the device change events
    of the input listener, which starts its threads); `profile` and `backend`
    are for tests; installing again replaces the backend."""
    from gremlin.signal import signal

    module = rust_ui.load()
    module.set_hardware_backend(backend or (lambda: _HardwareBackend(profile)))
    connect_layout_notices()
    global _hardware_connected
    if _hardware_connected:
        return
    _hardware_connected = True

    def notice(what: str, first: str = "", second: str = "") -> None:
        module.layout_notice(what, first, second)

    signal.inputItemChanged.connect(
        lambda index: notice("_on_input_changed", str(index))
    )
    signal.configChanged.connect(lambda *_: notice("_on_config_changed"))
    if device_events:
        try:
            from gremlin import event_handler

            event_handler.EventListener().device_change_event.connect(
                lambda *_: notice("_on_devices_changed")
            )
        except Exception:  # noqa: BLE001 - no device events
            logging.getLogger("system").exception(
                "Device Bindings page: no device change events"
            )
    from gremlin.modules import store

    store.add_pending_listener(lambda what, guid: notice("_on_pending", what, guid))


def layout_call(model: QtCore.QObject, name: str, *args: object) -> object:
    """A slot of a Rust page model as a QML expression (PySide6 cannot call a
    Rust slot that takes or returns an int directly), for Python code that
    holds the model (the Sensitivity window)."""
    import json

    from PySide6 import QtQml

    context = QtQml.QQmlEngine.contextForObject(model)
    text = ", ".join(json.dumps(a) for a in args)
    value, _ = QtQml.QQmlExpression(context, model, f"{name}({text})").evaluate()
    return value


def hardware_backend_of(model: QtCore.QObject) -> _HardwareBackend | None:
    """The Python backend of a Device Bindings model."""
    import shiboken6

    return hardware_backends.get(int(shiboken6.getCppPointer(model)[0]))


# ---- H24 part b: the Logical Device page (05 S131, S142) ------------------------


def _record_out(record: dict) -> dict:
    """A link record as JSON-able data: enums by value (a type), an axis mode
    by name, a key's id as a list."""
    from gremlin.types import AxisMode, InputType

    out = dict(record)
    for name in ("src_type", "logical_type", "behavior"):
        if isinstance(out.get(name), InputType):
            out[name] = out[name].value
    if isinstance(out.get("axis_mode"), AxisMode):
        out["axis_mode"] = AxisMode.to_string(out["axis_mode"])
    if isinstance(out.get("src_id"), tuple):
        out["src_id"] = list(out["src_id"])
    return out


def _record_in(data: dict) -> dict:
    """What `_record_out` made, back as the model's link record."""
    from gremlin.types import AxisMode, InputType

    record = dict(data)
    for name in ("src_type", "logical_type", "behavior"):
        if isinstance(record.get(name), int):
            record[name] = InputType(record[name])
    if isinstance(record.get("axis_mode"), str):
        record["axis_mode"] = AxisMode.to_enum(record["axis_mode"])
    return record


def _logical_kind_of(event_type: object) -> str | None:
    from gremlin.types import InputType

    return {
        InputType.JoystickAxis: "axis",
        InputType.JoystickButton: "button",
        InputType.JoystickHat: "hat",
    }.get(event_type)  # type: ignore[arg-type]


class _LogicalRelay(QtCore.QObject):
    """One Rust `LogicalLayoutModel`'s side of the program's signals only this
    page hears (its store changed or was reloaded, an input event): each is
    passed on as a call of the model's slot, directly. The hub below receives
    the signals once and calls every live relay in creation order. The notices
    every binding page hears (profile, modes, what can be sent) come through
    the shared hub (`connect_layout_notices`)."""

    def __init__(self, address: int, guid: str) -> None:
        super().__init__()
        self._address = address
        self._guid = guid

    def _call(self, name: str, *args: str) -> None:
        rust_ui.load().logical_invoke(self._address, name, list(args))

    def on_external(self) -> None:
        self._call("notice", "_on_external")

    def on_reloaded(self) -> None:
        self._call("notice", "_on_reloaded")

    def on_input(self, event: object) -> None:
        import json

        from gremlin import threads
        from gremlin.modules.ids import guid_key
        from gremlin.types import InputType

        threads.assert_main("LogicalLayoutModel._on_input")
        if guid_key(str(event.device_guid)) != guid_key(self._guid):  # type: ignore[attr-defined]
            return
        event_type = event.event_type  # type: ignore[attr-defined]
        kind = _logical_kind_of(event_type)
        if kind is None:
            return
        value: str | None = None
        pressed = False
        centered = True
        if event_type == InputType.JoystickAxis:
            try:
                value = repr(float(event.value or 0.0))  # type: ignore[attr-defined]
            except (TypeError, ValueError):
                value = None
        elif event_type == InputType.JoystickButton:
            pressed = bool(event.is_pressed)  # type: ignore[attr-defined]
        else:
            raw = getattr(event.value, "value", event.value)  # type: ignore[attr-defined]
            centered = raw in (None, (0, 0))
        self._call(
            "onInput",
            json.dumps(
                {
                    "type": InputType.to_string(event_type),
                    "id": event.identifier,  # type: ignore[attr-defined]
                    "value": value,
                    "pressed": pressed,
                    "hat_centered": centered,
                    "synthetic": bool(getattr(event, "synthetic", False)),
                }
            ),
        )


# The page backend of each live Logical Device model, by its address (tests read
# `pane_shadow` and the like from it).
_logical_backends: dict[int, _LogicalPageBackend] = {}


class _LogicalHub(QtCore.QObject):
    """The program's notices, connected once for all Logical Device models and
    delivered to every live one in creation order."""

    @staticmethod
    def _relays() -> list[_LogicalRelay]:
        import shiboken6

        return [
            b.relay
            for b in list(_logical_backends.values())
            if b.relay is not None and shiboken6.isValid(b.relay)
        ]

    @QtCore.Slot()
    def on_external(self) -> None:
        for r in self._relays():
            r.on_external()

    @QtCore.Slot()
    def on_reloaded(self) -> None:
        for r in self._relays():
            r.on_reloaded()

    @QtCore.Slot(object)
    def on_input(self, event: object) -> None:
        for r in self._relays():
            r.on_input(event)


_logical_hub: _LogicalHub | None = None


def _connect_logical_hub() -> None:
    """Connects the program's signals to the hub, once."""
    global _logical_hub
    if _logical_hub is not None:
        return
    from gremlin import input_thread
    from gremlin.modules.runtime import InputModuleRuntime
    from gremlin.signal import signal

    hub = _LogicalHub()
    _logical_hub = hub
    signal.logicalDeviceModified.connect(hub.on_external)
    signal.logicalDeviceReloaded.connect(hub.on_reloaded)
    # Emitted on the input thread: queued, so the slot runs on the main
    # thread (tests: Auto; thread-ui.md 1.1).
    InputModuleRuntime().event.connect(  # pyright: ignore[reportAttributeAccessIssue]
        hub.on_input,
        QtCore.Qt.ConnectionType.AutoConnection
        if input_thread.is_inline()
        else QtCore.Qt.ConnectionType.QueuedConnection,
    )


class _LogicalPageBackend(_LayoutProfileBackend):
    """The Logical Device page as the Rust `LogicalLayoutModel` asks it
    (native/crates/ui binding_pages/logical_python.rs): the Logical Device's
    store, the links (`Map to Logical Device` actions inside the profile's
    bindings), devices, claims, OSC rows and the keyboard table. One call per
    question; items and records cross as tuples and JSON text. A link source is
    named by its place in the last `links_for` answer (its handle)."""

    def __init__(self, profile: Callable[[], Profile | None] | None = None) -> None:
        super().__init__(profile)
        from gremlin.logical_device import LogicalDevice

        self._logical = LogicalDevice()
        self._links: list[tuple] = []
        self.relay: _LogicalRelay | None = None

    # The model's connections to the program

    def attach(self, address: int) -> None:
        """Makes the relay of the model at `address` (its notices come through
        the hub), before the model's first rebuild."""
        # No Python wrapper of the model is made (shiboken keeps one per address and
        # hands a dead one to a later object there); the relay knows its address.
        self.relay = _LogicalRelay(address, self.device_guid())
        _logical_backends[address] = self
        self._address = address
        connect_layout_notices()
        _connect_logical_hub()

    def closed(self) -> None:
        """The model is gone (the Rust page was dropped): its relay goes with it."""
        _logical_backends.pop(getattr(self, "_address", 0), None)
        relay, self.relay = self.relay, None
        if relay is not None:
            relay.deleteLater()

    # The page's store

    def device_guid(self) -> str:
        return str(self._logical.device_guid)

    @staticmethod
    def emit_store_changed() -> None:
        from gremlin.signal import signal

        signal.logicalDeviceModified.emit()

    @staticmethod
    def _ident(text: str):  # noqa: ANN205
        from gremlin.logical_device import LogicalDevice
        from gremlin.types import InputType

        kind, _, number = text.rpartition("-")
        return LogicalDevice.Input.Identifier(InputType.to_enum(kind), int(number))

    @staticmethod
    def _item_tuple(item: object) -> tuple:
        from gremlin.types import InputType

        return (
            InputType.to_string(item.type),  # type: ignore[attr-defined]
            item.id,  # type: ignore[attr-defined]
            item.group or None,  # type: ignore[attr-defined]
            item.system_name,  # type: ignore[attr-defined]
            item.second_name,  # type: ignore[attr-defined]
            item.label,  # type: ignore[attr-defined]
            item.row_title,  # type: ignore[attr-defined]
            item.choice_label,  # type: ignore[attr-defined]
            bool(getattr(item, "hide_system", False)),
        )

    def store_memento(self) -> str:
        import json

        memo = self._logical.memento()
        return json.dumps(
            {
                "groups": memo["groups"],
                "inputs": [
                    {**entry, "type": entry["type"].value} for entry in memo["inputs"]
                ],
            }
        )

    def store_restore(self, text: str) -> None:
        import json

        from gremlin.types import InputType

        memo = json.loads(text)
        memo["inputs"] = [
            {**entry, "type": InputType(entry["type"])} for entry in memo["inputs"]
        ]
        self._logical.restore(memo)

    def group_names(self) -> list[str]:
        return list(self._logical.group_names())

    def store_items(self) -> list[tuple]:
        return [self._item_tuple(item) for item in self._logical.ordered()]

    def store_exists(self, identifier: str) -> bool:
        return bool(self._logical.exists(self._ident(identifier)))

    def store_item(self, identifier: str) -> tuple | None:
        from gremlin.error import GremlinError

        try:
            return self._item_tuple(self._logical[self._ident(identifier)])
        except (KeyError, GremlinError):
            return None

    def store_ensure_group(self, name: str) -> None:
        self._logical.ensure_group(name)

    def store_rename_group(self, old: str, new: str) -> None:
        self._logical.rename_group(old, new)

    def store_delete_group(self, name: str) -> None:
        self._logical.delete_group(name)

    def store_place(
        self, identifier: str, group: str | None, before: str | None
    ) -> None:
        self._logical.place(
            self._ident(identifier),
            group,  # type: ignore[arg-type]
            self._ident(before) if before is not None else None,
        )

    def store_move_group_before(self, name: str, before: str | None) -> None:
        self._logical.move_group_before(name, before)

    def store_sort_within(self, how: str) -> None:
        self._logical.sort_within(how)

    def store_sort_groups(self) -> None:
        self._logical.sort_groups()

    def store_set_user_label(self, identifier: str, text: str) -> None:
        self._logical.set_user_label(self._ident(identifier), text)

    def store_delete(self, identifier: str) -> None:
        self._logical.delete(self._ident(identifier))

    def store_set_hide_system(self, identifier: str, hide: bool) -> None:
        self._logical[self._ident(identifier)].hide_system = hide

    def create_many(self, kind: str, count: int, group: str, user_name: str) -> None:
        from gremlin.types import InputType

        self._logical.create_many(InputType.to_enum(kind), int(count), group, user_name)

    # Hardware links (Assign Hardware, writer rows)

    def _input_items(self) -> list:
        profile = self._profile()
        if profile is None:
            return []
        rows: list = []
        for items in profile.inputs.values():
            rows.extend(items)
        return rows

    def _links_for(self, kind: object, input_id: int) -> list[tuple]:
        found = []
        for item in self._input_items():
            if item.device_id == self._logical.device_guid:
                continue
            for binding in item.action_sequences or []:
                root = binding.root_action
                if root is None:
                    continue
                kids, _selectors = root.get_actions()
                for child in kids:
                    child = cast("Any", child)
                    if getattr(child, "tag", "") != "map-to-logical-device":
                        continue
                    if child.logical_input_type != kind or int(
                        child.logical_input_id
                    ) != int(input_id):
                        continue
                    found.append((item, binding, child))
        return found

    def links_for(self, kind_name: str, input_id: int) -> list[tuple]:
        from gremlin.types import AxisMode, InputType

        kind = InputType.to_enum(kind_name)
        self._links = self._links_for(kind, input_id)
        rows = []
        for handle, (item, _binding, action) in enumerate(self._links):
            raw = item.input_id
            scan, ext = (
                (int(raw[0]), bool(raw[1]))
                if isinstance(raw, tuple)
                else (int(raw), None)
            )
            axis_mode = (
                AxisMode.to_string(getattr(action, "axis_mode", AxisMode.Absolute))
                if kind == InputType.JoystickAxis
                else ""
            )
            rows.append(
                (
                    handle,
                    str(item.device_id),
                    InputType.to_string(item.input_type),
                    scan,
                    ext,
                    str(item.mode or ""),
                    str(action.id),
                    axis_mode,
                    float(getattr(action, "axis_scaling", 1.0) or 0.0),
                    bool(getattr(action, "button_inverted", False)),
                )
            )
        return rows

    def _link_record(
        self, item, action, op: str, binding=None  # noqa: ANN001
    ) -> dict:
        from xml.etree import ElementTree

        from gremlin.types import AxisMode

        record = {
            "op": op,
            "guid": str(item.device_id),
            "src_type": item.input_type,
            "src_id": item.input_id,
            "mode": item.mode,
            "logical_type": action.logical_input_type,
            "logical_id": int(action.logical_input_id),
            "axis_mode": getattr(action, "axis_mode", AxisMode.Absolute),
            "scale": float(getattr(action, "axis_scaling", 1.0) or 1.0),
            "invert": bool(getattr(action, "button_inverted", False)),
        }
        if self.is_osc(item.device_id):
            record["osc_uid"] = getattr(item, "osc_uid", None) or self._osc_uid_of(
                item.input_type, item.input_id
            )
        # Where the link sits: Undo puts it back into that binding, with its
        # behaviour (a button-behaviour link on an axis stays one).
        if (
            binding is not None
            and binding.root_action is not None
            and binding in item.action_sequences
        ):
            kids = binding.root_action.get_actions()[0]
            record["binding_index"] = item.action_sequences.index(binding)
            record["behavior"] = binding.behavior
            record["alone"] = len(kids) == 1
            record["child_index"] = next(
                (i for i, kid in enumerate(kids) if kid is action), len(kids)
            )
            if binding.virtual_button is not None:
                record["virtual_button"] = ElementTree.tostring(
                    binding.virtual_button.to_xml(), encoding="unicode"
                )
            node = action.to_xml(True)
            if node is not None:
                record["action"] = ElementTree.tostring(node, encoding="unicode")
        return record

    def link_record(self, handle: int, op: str) -> str:
        import json

        item, binding, action = self._links[handle]
        return json.dumps(_record_out(self._link_record(item, action, op, binding)))

    @staticmethod
    def _virtual_button(item, behavior, text):  # noqa: ANN001, ANN205
        """The binding's virtual button kept in a link record, or None."""
        from xml.etree import ElementTree

        from gremlin import error
        from gremlin.profile import VirtualAxisButton, VirtualHatButton
        from gremlin.types import InputType

        if text is None or behavior != InputType.JoystickButton:
            return None
        if item.input_type == InputType.JoystickAxis:
            button: VirtualAxisButton | VirtualHatButton = VirtualAxisButton()
        elif item.input_type == InputType.JoystickHat:
            button = VirtualHatButton()
        else:
            return None
        try:
            button.from_xml(ElementTree.fromstring(text))
        except (ElementTree.ParseError, error.GremlinError, ValueError):
            return None
        return button

    def _add_link(self, record: dict):  # noqa: ANN202
        from xml.etree import ElementTree

        from gremlin import error
        from gremlin.types import AxisMode, DataInsertionMode, InputType

        profile = self._profile()
        if profile is None:
            return None
        try:
            guid = uuid.UUID(str(record["guid"]))
        except ValueError:
            return None
        src_type = record["src_type"]
        src_id = record["src_id"]
        if isinstance(src_id, list):
            src_id = tuple(src_id)
        osc_uid = None
        if self.is_osc(guid):
            found = self._osc_ref(record, src_type, src_id)
            if found is None:
                return None
            src_type, src_id, osc_uid = found
        item = profile.get_input_item(
            guid, src_type, src_id, str(record["mode"]), create_if_missing=True
        )
        if item is None:
            return None
        if osc_uid:
            item.osc_uid = osc_uid  # type: ignore[attr-defined]
        logical_type = record["logical_type"]
        logical_id = int(record["logical_id"])
        for _item, _binding, _action in self._links_for(logical_type, logical_id):
            if (
                _item.device_id == item.device_id
                and _item.input_type == item.input_type
                and _item.input_id == item.input_id
                and _item.mode == item.mode
            ):
                return None
        # The binding it was taken from: still there unless the link was
        # its only action; else a new one with the old behaviour.
        index = record.get("binding_index")
        behavior = record.get("behavior") or src_type
        virtual = self._virtual_button(item, behavior, record.get("virtual_button"))
        if behavior != src_type and virtual is None:
            behavior = src_type
        binding = None
        if (
            index is not None
            and not record.get("alone")
            and 0 <= index < len(item.action_sequences)
            and item.action_sequences[index].behavior == behavior
        ):
            binding = item.action_sequences[index]
        # In the library of the input it goes on (GL-102).
        action: Any = item.library.create("Map to Logical Device", behavior, item=item)
        if action is None:
            return None
        action.logical_input_type = logical_type
        action.logical_input_id = logical_id
        if logical_type == InputType.JoystickAxis:
            action.axis_mode = record.get("axis_mode", AxisMode.Absolute)
            action.axis_scaling = float(record.get("scale", 1.0))
        if logical_type == InputType.JoystickButton:
            action.button_inverted = bool(record.get("invert", False))
        if record.get("action"):
            # Everything the link had (its label too), under the new id.
            try:
                node = ElementTree.fromstring(record["action"])
                node.set("id", str(action.id))
                action.from_xml(node, profile.library)
            except (ElementTree.ParseError, error.GremlinError, ValueError):
                pass
        if binding is None:
            binding = item.add_item_binding()
            binding.behavior = behavior
            binding.virtual_button = virtual
            if index is not None:
                item.action_sequences.remove(binding)
                item.action_sequences.insert(
                    min(max(int(index), 0), len(item.action_sequences)), binding
                )
            binding.root_action.insert_action(  # pyright: ignore[reportOptionalMemberAccess]
                action, "children"
            )
        elif binding.root_action is not None:
            kids = binding.root_action.get_actions()[0]
            position = min(max(int(record.get("child_index", len(kids))), 0), len(kids))
            binding.root_action.insert_action(
                action, "children", DataInsertionMode.Prepend, position
            )
        return action

    def _remove_link(self, record: dict) -> bool:
        profile = self._profile()
        if profile is None:
            return False
        try:
            guid = uuid.UUID(str(record["guid"]))
        except ValueError:
            return False
        src_id = record["src_id"]
        if isinstance(src_id, list):
            src_id = tuple(src_id)
        src_type = record["src_type"]
        if self.is_osc(guid):
            found = self._osc_ref(record, src_type, src_id)
            if found is None:
                return False
            src_type, src_id, _uid = found
        item = profile.get_input_item(
            guid, src_type, src_id, str(record["mode"]), create_if_missing=False
        )
        if item is None:
            return False
        logical_type = record["logical_type"]
        logical_id = int(record["logical_id"])
        for binding in list(item.action_sequences or []):
            root = binding.root_action
            if root is None:
                continue
            kids, selectors = root.get_actions()
            for index in range(len(kids) - 1, -1, -1):
                child = cast("Any", kids[index])
                if getattr(child, "tag", "") != "map-to-logical-device":
                    continue
                if child.logical_input_type != logical_type or int(
                    child.logical_input_id
                ) != logical_id:
                    continue
                root.remove_action(index, selectors[index])
                profile.library.release([child])
                if not root.get_actions()[0]:
                    item.remove_item_binding(binding)
                    profile.library.release([root])
                return True
        return False

    def add_link(self, text: str) -> bool:
        import json

        return self._add_link(_record_in(json.loads(text))) is not None

    def remove_link(self, text: str) -> bool:
        import json

        return self._remove_link(_record_in(json.loads(text)))

    def detach_links(self, kind_name: str, input_id: int) -> list[str]:
        import json

        from gremlin.types import InputType

        records = []
        for item, binding, action in list(
            self._links_for(InputType.to_enum(kind_name), input_id)
        ):
            records.append(
                json.dumps(
                    _record_out(self._link_record(item, action, "remove", binding))
                )
            )
            root = binding.root_action
            kids, selectors = root.get_actions()
            for index, child in enumerate(list(kids)):
                if child is action:
                    root.remove_action(index, selectors[index])
                    profile = self._profile()
                    if profile is not None:
                        profile.library.release([child])
                    break
            if root is not None and not root.get_actions()[0]:
                item.remove_item_binding(binding)
                profile = self._profile()
                if profile is not None:
                    profile.library.release([root])
        return records

    @staticmethod
    def _osc_ref(record: dict, src_type: object, src_id: object):  # noqa: ANN205
        """An Assign Hardware link from an OSC input, by its permanent id
        ("osc_uid"; D-09-OSC-FILE 2): its current type and number. None: OSC's
        file doesn't have it (never re-targeted by number)."""
        from gremlin.osc_persist import resolve_osc_reference

        ident, uid = resolve_osc_reference(
            record.get("osc_uid") or None, src_type, int(src_id)  # type: ignore[arg-type]
        )
        if ident is None:
            return None
        return ident.type, int(ident.id), uid

    @staticmethod
    def _osc_uid_of(src_type: object, src_id: object) -> str | None:
        from gremlin.osc_persist import osc_rows

        try:
            return osc_rows().uid_of(src_type, int(src_id))  # type: ignore[arg-type]
        except (TypeError, ValueError):
            return None

    def osc_uid_of(self, kind_name: str, src_id_json: str) -> str | None:
        import json

        from gremlin.types import InputType

        return self._osc_uid_of(InputType.to_enum(kind_name), json.loads(src_id_json))

    @staticmethod
    def is_osc(guid: object) -> bool:
        from gremlin.modules.ids import guid_key
        from gremlin.ui.module_model import OSC_GUID

        return guid_key(str(guid)) == guid_key(OSC_GUID)

    @staticmethod
    def keyboard_guid() -> str:
        import dill

        return str(dill.UUID_Keyboard)

    @staticmethod
    def device_name(guid: str) -> str:
        import dill
        from gremlin import device_initialization

        try:
            parsed = uuid.UUID(guid)
        except ValueError:
            return "Device"
        if parsed == dill.UUID_Keyboard:
            return "Keyboard"
        try:
            device = device_initialization.device_for_uuid(parsed)
        except Exception:
            return "Device"
        return device.name or "Device"

    @staticmethod
    def key_name(scan: int, extended: bool) -> str | None:
        from gremlin import keyboard

        try:
            return keyboard.key_from_code(scan, bool(extended)).name
        except Exception:
            return None

    def _action_by_id(self, action_id: str):  # noqa: ANN202
        profile = self._profile()
        if profile is None or not action_id:
            return None
        try:
            return profile.library.get_action(uuid.UUID(action_id))
        except Exception:
            return None

    def action_exists(self, action_id: str) -> bool:
        return self._action_by_id(action_id) is not None

    def set_axis_mode(self, action_id: str, mode: str) -> None:
        from gremlin.types import AxisMode

        action = self._action_by_id(action_id)
        if action is not None:
            action.axis_mode = AxisMode.to_enum(mode)

    def set_axis_scaling(self, action_id: str, scale: float) -> None:
        action = self._action_by_id(action_id)
        if action is not None:
            action.axis_scaling = float(scale)

    def set_button_inverted(self, action_id: str, inverted: bool) -> None:
        action = self._action_by_id(action_id)
        if action is not None:
            action.button_inverted = bool(inverted)

    # Assign Hardware

    def assign_modules(self) -> list[tuple]:
        """Saved source input modules; Logical Device is never a writer
        source: `(name, guid, bus, claimed ids by kind, friendly names)`."""
        from gremlin import device_initialization, keyboard, shared_state
        from gremlin.modules import store
        from gremlin.modules.claim import (
            claim_friendly,
            claim_ids,
            key_id,
            read_claim,
        )
        from gremlin.modules.ids import guid_key
        from gremlin.modules.registry import module_direction
        from gremlin.ui.module_model import KEYBOARD_GUID, LOGICAL_GUID, OSC_GUID

        rows: list[dict] = []
        seen: set[str] = set()
        logical = guid_key(LOGICAL_GUID)

        def add(name: str, guid: str, bus: str) -> None:
            key = guid_key(guid) or name.lower()
            if key in seen or key == logical:
                return
            if bus == "osc":
                # OSC's inputs are the rows in its file (D-09-OSC-FILE), never a
                # claim.
                seen.add(key)
                rows.append({"name": name, "guid": guid, "bus": bus, "claim": {}})
                return
            # By name and id (twin sticks each have their own file, 03 S77).
            if not store.exists(name, guid):
                return
            doc = store.read(name, guid)
            if module_direction(doc, name=name) == "dest" and bus != "vjoy-input":
                return
            seen.add(key)
            rows.append(
                {"name": name, "guid": guid, "bus": bus, "claim": read_claim(doc)}
            )

        for dev in device_initialization.physical_devices():
            add(dev.name, str(dev.device_guid.uuid), "hid")
        add("Keyboard", KEYBOARD_GUID, "keyboard")
        add("OSC", OSC_GUID, "osc")
        vjoy_as_input = {}
        if shared_state.current_profile:
            vjoy_as_input = dict(
                shared_state.current_profile.settings.vjoy_as_input or {}
            )
        for vdev in device_initialization.vjoy_devices():
            if not vjoy_as_input.get(vdev.vjoy_id, False):
                continue
            add(f"vJoy {vdev.vjoy_id}", str(vdev.device_guid.uuid), "vjoy-input")
        rows.sort(key=lambda row: row["name"].lower())

        out = []
        for row in rows:
            claim = row["claim"]
            ids = [
                (word, claim_ids(claim, word))
                for word in ("button", "axis", "hat", "key")
            ]
            friendly: list[tuple[str, int, str]] = []
            if row["bus"] != "osc":
                for word, numbers in ids:
                    if word == "key":
                        continue
                    for number in numbers:
                        text = claim_friendly(claim, word, number)
                        if text:
                            friendly.append((word, number, text))
            if row["bus"] == "keyboard":
                for key in keyboard.g_name_to_key.values():
                    hid = key_id(key.scan_code, key.is_extended)
                    text = claim_friendly(claim, "key", hid)
                    if text:
                        friendly.append(("key", hid, text))
            out.append((row["name"], row["guid"], row["bus"], ids, friendly))
        return out

    @staticmethod
    def keyboard_keys() -> list[tuple[int, bool, str]]:
        from gremlin import keyboard

        return [
            (int(key.scan_code), bool(key.is_extended), key.name)
            for key in keyboard.g_name_to_key.values()
        ]

    @staticmethod
    def osc_rows() -> list[tuple[str, int, str]]:
        from gremlin.osc_persist import osc_rows
        from gremlin.types import InputType

        return [
            (InputType.to_string(row.input_type), int(row.input_id), row.label)
            for row in osc_rows().rows()
        ]

    @staticmethod
    def follow_state() -> tuple[bool, bool, bool]:
        from gremlin import shared_state
        from gremlin.config import Configuration

        return (
            bool(Configuration().value("ui", "general", "input-highlighting")),
            bool(shared_state.suspend_input_highlighting()),
            bool(shared_state.runtime_active()),
        )


def _make_logical_backend(address: int) -> _LogicalPageBackend:
    """The factory the Rust `LogicalLayoutModel` calls as QML makes one."""
    backend = _LogicalPageBackend()
    backend.attach(address)
    return backend


def logical_backend_of(model: QtCore.QObject) -> _LogicalPageBackend | None:
    """The page backend of a Rust `LogicalLayoutModel` (its `pane_shadow` and the
    like); tests read it."""
    import shiboken6

    return _logical_backends.get(int(shiboken6.getCppPointer(model)[0]))


@_default_install
def install_logical_layout() -> None:
    """Gives the Rust Logical Device page model (`LogicalLayoutModel {}` in
    LogicalPage.qml) the factory for its Python side. The app does it at
    start-up, before any QML loads; installing again replaces the first."""
    rust_ui.load().set_logical_layout_backend(_make_logical_backend)


# ---- H23: the Device Mapping Editor's models ----------------------------------------

_device_map_hooked = False
_clipboard_hooked = False


def _target_tuple(target: object) -> tuple[str, int, int, int, str]:
    """A use's target as (kind, n1, n2, n3, text) for the Rust Pairing: a vJoy
    ("vjoy", id, input type value, control), an Xbox ("xbox", pad, 0, 0, the
    control's value text); anything else ("", 0, 0, 0, "")."""
    try:
        kind = target[0]  # type: ignore[index]
        if kind == "vjoy":
            kind_value = getattr(target[2], "value", target[2])  # type: ignore[index]
            return (
                "vjoy",
                int(target[1]),  # type: ignore[index]
                int(kind_value) if isinstance(kind_value, int) else 99,
                int(target[3]),  # type: ignore[index]
                "",
            )
        if kind == "xbox":
            value = target[2]  # type: ignore[index]
            text = str(getattr(value, "value", value) or "")
            return ("xbox", int(target[1]), 0, 0, text)  # type: ignore[index]
    except (TypeError, ValueError, IndexError):
        pass
    return ("", 0, 0, 0, "")


class _DeviceMapBackend:
    """What the Rust Device Mapping Editor models read live (the Pairing trait
    in native/crates/ui/src/device_map/chips.rs): the open profile's inputs of
    a device and their uses (gremlin.pairing, gremlin.usages), the device and
    vJoy names, the output modules' claims (gremlin.modules.output), and the
    module store reads the chips stand on."""

    @staticmethod
    def watch_bindings() -> None:
        from gremlin import pairing

        pairing.watch_bindings()

    @staticmethod
    def items_for_guid(guid: str) -> list:
        from gremlin import pairing

        out = []
        for item in pairing.items_for_guid(guid):
            kind = getattr(item, "input_type", None)
            try:
                input_id: int | None = int(typing.cast(typing.Any, item).input_id)
            except Exception:  # noqa: BLE001 - Python skipped such an input
                input_id = None
            refs = [
                (
                    str(ref.usage.role),
                    bool(ref.usage.own),
                    str(ref.usage.action_tag or ""),
                    _target_tuple(ref.target),
                )
                for ref in pairing.item_refs(item)
            ]
            seqs = []
            for seq in getattr(item, "action_sequences", []) or []:
                root = getattr(seq, "root_action", None)
                if root is None:
                    seqs.append(None)
                    continue
                seqs.append(
                    [
                        (
                            str(getattr(action, "tag", "") or ""),
                            str(getattr(action, "name", "") or ""),
                        )
                        for action in pairing.walk_actions(root)
                    ]
                )
            value = getattr(kind, "value", None)
            out.append(
                (value if isinstance(value, int) else None, input_id, refs, seqs)
            )
        return out

    @staticmethod
    def vjoy_guid(vjoy_id: int) -> str:
        from gremlin import pairing

        return str(pairing._vjoy_guid(vjoy_id))

    @staticmethod
    def device_name(guid: str) -> str:
        from gremlin import pairing

        return str(pairing.device_name(guid))

    @staticmethod
    def vjoy_module_name(vjoy_id: int) -> str:
        from gremlin.modules import output

        return str(output.vjoy_module_name(vjoy_id) or "")

    @staticmethod
    def vjoy_claim(vjoy_id: int) -> str:
        import json

        from gremlin.modules import output

        return json.dumps(output.vjoy_claim(vjoy_id) or {})

    @staticmethod
    def gremlin_error(text: str) -> None:
        from gremlin.error import GremlinError

        GremlinError(text)  # logs it as Python's XboxError did

    @staticmethod
    def read_doc(name: str, guid: str) -> str:
        import json

        from gremlin.modules import store

        return json.dumps(store.read(name, guid))

    @staticmethod
    def reported_ids(guid: str) -> tuple:
        from gremlin.ui import hardware_profile

        return tuple(list(ids) for ids in hardware_profile._device_input_ids(guid))

    @staticmethod
    def connected_ids(guid: str) -> tuple | None:
        from gremlin.modules import store

        found = store.connected_input_ids(guid)
        return None if found is None else tuple(sorted(ids) for ids in found)

    @staticmethod
    def osc_names(guid: str) -> dict:
        from gremlin.ui import hardware_profile

        return dict(hardware_profile._osc_names(guid))

    @staticmethod
    def module_stamp(name: str, guid: str) -> tuple | None:
        from gremlin.modules import store

        try:
            stat = store.module_file(name, guid).stat()
        except OSError:
            return None
        return (stat.st_mtime_ns, stat.st_size)

    @staticmethod
    def profile_generation() -> int:
        from gremlin.ui import hardware_profile

        return int(hardware_profile._profile_generation)

    # --- the settings (Settings in native/crates/ui/src/device_map/options.rs) ---
    # Python's Configuration stays the one owner of configuration.json; a raise
    # goes back to Rust as its GremlinError text.

    @staticmethod
    def _setting(pair: tuple[str, str]) -> object:
        import json

        kind, text = pair
        value = json.loads(text)
        if kind == "float":
            return float(value)
        if kind == "int":
            return int(value)
        if kind == "path":
            from pathlib import Path

            return Path(value)
        return value

    @staticmethod
    def cfg_register(
        section: str,
        group: str,
        name: str,
        type_name: str,
        initial: tuple[str, str],
        description: str,
        properties: str,
        expose: bool,
    ) -> None:
        import json

        from gremlin.config import Configuration
        from gremlin.types import PropertyType

        Configuration().register(
            section,
            group,
            name,
            PropertyType.to_enum(type_name),
            _DeviceMapBackend._setting(initial),
            description,
            json.loads(properties),
            expose,
        )

    @staticmethod
    def cfg_set(section: str, group: str, name: str, value: tuple[str, str]) -> None:
        from gremlin.config import Configuration

        Configuration().set(section, group, name, _DeviceMapBackend._setting(value))

    @staticmethod
    def cfg_exists(section: str, group: str, name: str) -> bool:
        from gremlin.config import Configuration

        return bool(Configuration().exists(section, group, name))

    @staticmethod
    def cfg_value(section: str, group: str, name: str) -> tuple[str, str]:
        import json

        from gremlin.config import Configuration
        from gremlin.types import PropertyType

        cfg = Configuration()
        value = cfg.value(section, group, name)
        kind = PropertyType.to_string(cfg.data_type(section, group, name))
        # A Path setting's value is a Path: its text, as str() prints it.
        return kind, json.dumps(value, default=str)

    @staticmethod
    def cfg_data_type(section: str, group: str, name: str) -> str:
        from gremlin.config import Configuration
        from gremlin.types import PropertyType

        return PropertyType.to_string(Configuration().data_type(section, group, name))

    @staticmethod
    def group_title(key: str) -> str:
        from gremlin.settings_layout import group_title

        return str(group_title(key))

    @staticmethod
    def entry_title(name: str) -> str:
        from gremlin.settings_layout import entry_title

        return str(entry_title(name))

    @staticmethod
    def config_changed() -> None:
        from gremlin.signal import signal

        signal.configChanged.emit()


@_default_install
def install_device_map(backend: object | None = None) -> None:
    """Connects the Rust Device Mapping Editor models (MappedAxisModel,
    MappedButtonModel, MappedHatModel, DeviceMapOptions) to the open profile,
    the settings, "what drives what changed" (signal.bindingsChanged) and
    signal.configChanged, delivered at once as the Python models' slots ran.
    The app does it at start-up, before any QML loads; `backend` is for tests;
    installing again replaces the backend."""
    from gremlin.signal import signal

    module = rust_ui.load()
    module.set_device_map_backend(
        backend if backend is not None else _DeviceMapBackend()
    )
    module.set_hardware_profile_backend(_ProfileHardwareBackend())
    global _device_map_hooked
    if not _device_map_hooked:
        signal.bindingsChanged.connect(module.mapped_bindings_changed)
        signal.configChanged.connect(module.options_config_changed)
        signal.bindingsChanged.connect(module.hardware_bindings_changed)
        _device_map_hooked = True


class _ProfileHardwareBackend:
    """The module store calls of the Rust HardwareProfile (MapStore in
    native/crates/ui/src/device_map/hardware.rs), one Python call each, paths
    as text. A store error (OSError) goes back as its text. update_path and
    commit_edit get the Rust change as a callable that edits the document in
    place, called under the store's own lock as the Python function was."""

    @staticmethod
    def folder() -> str:
        from gremlin.modules import store

        return str(store.folder())

    @staticmethod
    def device_dir(name: str, guid: str) -> str:
        from gremlin.modules import store

        return str(store.device_dir(name, guid))

    @staticmethod
    def module_file(name: str, guid: str) -> str:
        from gremlin.modules import store

        return str(store.module_file(name, guid))

    @staticmethod
    def module_file_in(folder: str) -> str:
        from pathlib import Path

        from gremlin.modules import store

        return str(store.module_file_in(Path(folder)))

    @staticmethod
    def templates_dir() -> str:
        from gremlin.modules import store

        return str(store.templates_dir())

    @staticmethod
    def template_dir(name: str) -> str:
        from gremlin.modules import store

        return str(store.template_dir(name))

    @staticmethod
    def recovery_path(name: str, guid: str) -> str:
        from gremlin.modules import store

        return str(store.recovery_path(name, guid))

    @staticmethod
    def ensure_device_dir(name: str, guid: str) -> str:
        """ "" when made (or there), else the OSError's text."""
        from gremlin.modules import store

        try:
            store.ensure_device_dir(name, guid)
        except OSError as exc:
            return str(exc)
        return ""

    @staticmethod
    def module_files() -> list[str]:
        from gremlin.modules import store

        return [str(p) for p in store.module_files()]

    @staticmethod
    def read_path(path: str) -> str:
        import json
        from pathlib import Path

        from gremlin.modules import store

        return json.dumps(store.read_path(Path(path)))

    @staticmethod
    def staged_dir(name: str, guid: str, owner: str) -> str:
        from gremlin.modules import store

        return str(store.staged_dir(name, guid, owner))

    @staticmethod
    def stage_picture(
        name: str, guid: str, src: str | bytes, as_name: str, owner: str
    ) -> tuple[bool, str]:
        """(True, reference) or (False, the OSError's text)."""
        from pathlib import Path

        from gremlin.modules import store

        source = src if isinstance(src, bytes) else Path(src)
        try:
            return True, store.stage_picture(name, guid, source, as_name, owner)
        except OSError as exc:
            return False, str(exc)

    @staticmethod
    def stage_copied(
        name: str, guid: str, src_dir: str, refs: list[str], owner: str
    ) -> tuple[bool, dict | str]:
        from pathlib import Path

        from gremlin.modules import store

        try:
            moved = store.stage_copied(name, guid, Path(src_dir), refs, owner)
        except OSError as exc:
            return False, str(exc)
        return True, dict(moved)

    @staticmethod
    def put_picture_at(dest: str, src: str) -> str:
        from pathlib import Path

        from gremlin.modules import store

        try:
            store.put_picture_at(Path(dest), Path(src))
        except OSError as exc:
            return str(exc)
        return ""

    @staticmethod
    def write_bytes(path: str, data: bytes) -> str:
        from pathlib import Path

        from gremlin.modules import module_file

        try:
            module_file.write_bytes(Path(path), bytes(data))
        except OSError as exc:
            return str(exc)
        return ""

    @staticmethod
    def damage_of(path: str) -> str:
        from pathlib import Path

        from gremlin.modules import store

        return str(store.damage_of(Path(path)))

    @staticmethod
    def named_refs(doc: str) -> list[str]:
        import json

        from gremlin.modules import store

        return sorted(store.named_refs(json.loads(doc)))

    @staticmethod
    def device_image_name(src: str) -> str:
        from gremlin.modules import store

        return str(store.device_image_name(src))

    @staticmethod
    def trace(action: str, who: str, function: str, target: str, result: str) -> None:
        from gremlin.activity_log import trace

        trace(action, who, function, target, result)

    @staticmethod
    def warn(text: str) -> None:
        import logging

        logging.getLogger("system").warning(text)

    @staticmethod
    def report_refused(path: str, reason: str) -> None:
        from pathlib import Path

        from gremlin.modules import module_file

        module_file.report_refused(module_file.ModuleFileDamaged(Path(path), reason))

    @staticmethod
    def read_text(path: str) -> str | None:
        from pathlib import Path

        from gremlin.modules import store

        return store.read_text(Path(path))

    @staticmethod
    def update_path(path: str, change: object, who: str) -> tuple[bool, bool | str]:
        """(True, written) or (False, the OSError's text)."""
        from pathlib import Path

        from gremlin.modules import store

        try:
            return True, store.update_path(Path(path), change, who)  # type: ignore[arg-type]
        except OSError as exc:
            return False, str(exc)

    @staticmethod
    def commit_edit(name: str, guid: str, change: object, owner: str, who: str) -> str:
        from gremlin.modules import store

        return str(store.commit_edit(name, guid, change, owner, who))  # type: ignore[arg-type]

    @staticmethod
    def edit_temp_dir(name: str, guid: str, owner: str) -> str:
        from gremlin.modules import store

        return str(store.edit_temp_dir(name, guid, owner))

    @staticmethod
    def begin_edit(name: str, guid: str, owner: str) -> str:
        from gremlin.modules import store

        try:
            store.begin_edit(name, guid, owner)
        except OSError as exc:
            return str(exc)
        return ""

    @staticmethod
    def cancel_edit(name: str, guid: str, owner: str) -> None:
        from gremlin.modules import store

        store.cancel_edit(name, guid, owner)

    @staticmethod
    def recover_edit(name: str, guid: str, owner: str) -> str:
        from gremlin.modules import store

        return str(store.recover_edit(name, guid, owner))

    @staticmethod
    def remove_unused_pictures(name: str, guid: str) -> None:
        from gremlin.modules import store

        store.remove_unused_pictures(name, guid)

    @staticmethod
    def picture_size(folder: str | None, ref: str) -> tuple[int, int]:
        from pathlib import Path

        from gremlin.modules import store

        width, height = store.picture_size(Path(folder) if folder else None, ref)
        return int(width), int(height)

    # --- what the HardwareProfile model reads besides the store ---

    @staticmethod
    def install_root() -> str:
        import os
        import sys

        return os.path.normcase(os.path.dirname(os.path.abspath(sys.argv[0])))

    @staticmethod
    def hook_profile_generation() -> None:
        from gremlin.ui import hardware_profile

        hardware_profile._hook_profile_generation()

    @staticmethod
    def now() -> str:
        from datetime import datetime

        return datetime.now().isoformat(timespec="seconds")

    @staticmethod
    def persist_log(message: str) -> None:
        from gremlin.ui import hardware_profile

        hardware_profile.persist_log(message)

    @staticmethod
    def to_local_path(url: str) -> str:
        from gremlin.ui.util import to_local_path

        return str(to_local_path(url))

    @staticmethod
    def local_image(url: str) -> str | None:
        """HardwareProfile._local_image: the picture file a URL names, or None."""
        from pathlib import Path

        from gremlin.ui.util import to_local_path

        raw = str(url or "").strip().split("?")[0].split("#")[0]
        if not raw:
            return None
        try:
            if raw.startswith("file:"):
                local = QtCore.QUrl(raw).toLocalFile()
                src = Path(local) if local else Path()
            else:
                src = to_local_path(raw)
        except Exception:  # noqa: BLE001 - as the Python slot read it
            src = Path(raw)
        return str(src) if src.is_file() else None

    @staticmethod
    def pictures_location() -> str:
        return QtCore.QStandardPaths.writableLocation(
            QtCore.QStandardPaths.StandardLocation.PicturesLocation
        )

    @staticmethod
    def home() -> str:
        from pathlib import Path

        return str(Path.home())

    @staticmethod
    def label_profile(guid: str) -> str:
        """The open profile's modes and, for guid ("" for none), that device's
        inputs as plain JSON (labels.rs profile_from_json); "null" for no
        profile. Read as gremlin/ui/device_map_labels.py read the objects."""
        import json
        import uuid

        from gremlin import shared_state
        from gremlin.modules import wiring
        from gremlin.pairing import walk_actions
        from gremlin.types import InputType

        profile = shared_state.current_profile
        if profile is None:
            return "null"
        kinds = {
            InputType.JoystickButton: "btn",
            InputType.JoystickAxis: "axis",
            InputType.JoystickHat: "hat",
        }
        modes = getattr(profile, "modes", None)
        mode_rows = None
        if modes is not None:
            mode_rows = [
                {
                    "value": str(node.value),
                    "parent": str(
                        getattr(getattr(node, "parent", None), "value", "") or ""
                    ),
                }
                for node in modes.mode_list()
            ]

        def action(a: object) -> dict:
            tag = str(getattr(a, "tag", "") or "")
            return {
                "tag": tag,
                "description": str(getattr(a, "description", "") or ""),
                "keys": [
                    str(getattr(k, "name", "") or "") for k in getattr(a, "keys", [])
                ]
                if tag == "map-to-keyboard"
                else [],
                "dest_label": wiring.dest_label(a, short=True)
                if tag in ("map-to-vjoy", "map-to-xbox")
                else "",
                "change_type": str(
                    getattr(getattr(a, "change_type", None), "name", "") or ""
                ),
                "target_modes": [
                    str(t) for t in (getattr(a, "target_modes", None) or [])
                ]
                if tag == "change-mode"
                else [],
                "text": str(getattr(a, "text", "") or ""),
            }

        inputs: dict[str, list] = {}
        try:
            uid = uuid.UUID(str(guid or "").strip().strip("{}"))
        except ValueError:
            uid = None
        for key, items in profile.inputs.items() if uid is not None else []:
            if key != uid:
                continue
            rows = []
            for item in items or []:
                try:
                    input_id: int | None = int(typing.cast(typing.Any, item).input_id)
                except (TypeError, ValueError):
                    input_id = None
                seqs: list = []
                for seq in getattr(item, "action_sequences", []) or []:
                    root = getattr(seq, "root_action", None)
                    seqs.append(
                        None
                        if root is None
                        else [action(a) for a in walk_actions(root)]
                    )
                rows.append(
                    {
                        "mode": str(getattr(item, "mode", "")),
                        "kind": typing.cast(dict, kinds).get(
                            getattr(item, "input_type", None), "other"
                        ),
                        "input_id": input_id,
                        "sequences": seqs,
                    }
                )
            inputs[str(key)] = rows
        return json.dumps({"modes": mode_rows, "inputs": inputs})

    # --- slice a2: the pictures, the photo and the template files ---

    @staticmethod
    def picture_files(urls: object) -> list[str]:
        """_image_files(_as_urls(urls)): the local picture files among them."""
        from gremlin.ui import hardware_profile

        found = hardware_profile._image_files(hardware_profile._as_urls(urls))
        return [str(p) for p in found]

    @staticmethod
    def qrc_size(source: str) -> tuple[int, int]:
        """Qt's reader of a program resource (qrc:), as pictureSize read it."""
        from PySide6 import QtGui

        read = QtGui.QImageReader(source).size()
        ok = read.isValid() and read.width() > 0 and read.height() > 0
        return (read.width(), read.height()) if ok else (0, 0)

    @staticmethod
    def export_dir() -> str:
        from gremlin.util import export_dir

        return str(export_dir())


    @staticmethod
    def makes_device_photo(doc: str, folder: str | None) -> bool:
        import json
        from pathlib import Path

        from gremlin.modules import store

        return bool(
            store.makes_device_photo(json.loads(doc), Path(folder) if folder else None)
        )

    @staticmethod
    def device_photo_current(folder: str, doc: str) -> bool:
        import json
        from pathlib import Path

        from gremlin.modules import store

        return bool(store.device_photo_current(Path(folder), json.loads(doc)))

    @staticmethod
    def want_device_photo(name: str, guid: str) -> None:
        from gremlin.ui import device_photo

        device_photo.want(name, guid)

    @staticmethod
    def export_template(name: str, url: str) -> str:
        """HardwareProfile.exportTemplate's file part: "" when written, else the
        template error text (07 S80). The zip is built by device_zip."""
        from pathlib import Path

        from gremlin.modules import device_zip, module_file, store
        from gremlin.ui import hardware_profile as hp
        from gremlin.ui.util import to_local_path
        from gremlin.write_failure import export_failure

        lead = "Export failed."
        folder = (
            store.template_dir(str(name).strip()) if str(name or "").strip() else None
        )
        path = folder / hp.TEMPLATE_FILE if folder is not None else None
        if not path or hp._read_template(path) is None:
            return hp._missing_template(lead, path, name)
        out = Path(to_local_path(url))
        if out.suffix.lower() != device_zip.GTEMPLATE_EXT:
            out = out.with_name(out.name + device_zip.GTEMPLATE_EXT)
        try:
            if not out.parent.is_dir():
                raise FileNotFoundError(str(out.parent))
            data = device_zip.build_gtemplate(str(name).strip())
            if not isinstance(data, (bytes, bytearray)):
                return export_failure(out, lead, str(data))
            module_file.write_bytes(out, bytes(data))
        except OSError:
            return export_failure(out, lead, fallback=hp._TEMPLATE_FILE_PROBLEM)
        return ""

    @staticmethod
    def import_template(url: str) -> str:
        """HardwareProfile.importTemplate's file part: the template's name, ""
        when the file is not a template (logged)."""
        import logging
        from pathlib import Path

        from gremlin.modules import device_zip
        from gremlin.ui.util import to_local_path

        try:
            return str(device_zip.import_gtemplate(Path(to_local_path(url))) or "")
        except Exception:  # noqa: BLE001 - any unreadable file is "not a template"
            logging.getLogger("system").exception(f"Template import of {url} failed")
            return ""

    @staticmethod
    def default_export_url(device_name: str, guid: str) -> str:
        """HardwareProfile.defaultExportUrl: <export folder>/<name>.gmap."""
        from gremlin.modules import store
        from gremlin.util import export_dir

        name = " ".join(str(device_name or "").split()) or "Device"
        stem = store.folder_name_for(store.shown_name_of(name, guid))
        return (export_dir() / f"{stem}.gmap").as_uri()

    # --- slice a4: the pictures Qt makes (the eyedropper, export, print, paste) ---
    # The Rust slot hands a picture over as its raw pixels (gremlin_ui_image_raw: width,
    # height, bytes per line and format, then the bits), made again here unchanged.

    @staticmethod
    def _image(raw: bytes) -> object:
        import struct

        from PySide6 import QtGui

        if len(raw) < 16:
            return QtGui.QImage()
        width, height, per_line, fmt = struct.unpack("<4i", raw[:16])
        if width <= 0 or height <= 0:
            return QtGui.QImage()
        bits = bytes(raw[16:])
        image = QtGui.QImage(bits, width, height, per_line, QtGui.QImage.Format(fmt))
        return image.copy()

    @staticmethod
    def color_at(address: int, x: float, y: float) -> str:
        import shiboken6

        from gremlin.ui import hardware_profile

        if not address:
            return ""
        window = typing.cast(
            QtCore.QObject, shiboken6.wrapInstance(address, QtCore.QObject)
        )
        return hardware_profile.color_at(window, x, y)

    @staticmethod
    def start_area_export(
        raw: bytes,
        width: int,
        height: int,
        url: str,
        fmt: str,
        setup_json: str,
        done: object,
    ) -> bool:
        from gremlin.ui import hardware_profile

        image = _ProfileHardwareBackend._image(raw)
        return hardware_profile.start_area_export(
            image,  # type: ignore[arg-type]
            width,
            height,
            url,
            fmt,
            setup_json,
            done,  # type: ignore[arg-type]
        )

    @staticmethod
    def print_area(raw: bytes, width: int, height: int, title: str, setup: str) -> bool:
        from gremlin.ui import hardware_profile

        image = _ProfileHardwareBackend._image(raw)
        return hardware_profile.print_area(image, width, height, title, setup)  # type: ignore[arg-type]

    @staticmethod
    def hook_clipboard() -> None:
        """The clipboard's dataChanged reaches every Rust HardwareProfile (once)."""
        global _clipboard_hooked
        from gremlin.ui import hardware_profile

        clipboard = hardware_profile._clipboard()
        if clipboard is None or _clipboard_hooked:
            return
        clipboard.dataChanged.connect(rust_ui.load().hardware_clipboard_changed)
        _clipboard_hooked = True

    @staticmethod
    def clipboard_has_image() -> bool:
        from gremlin.ui import hardware_profile

        return bool(hardware_profile.clipboard_has_image())

    @staticmethod
    def clipboard_pictures() -> tuple[bool, list[str], bytes | None]:
        """(data there, picture files, the picture as savePastedImage's PNG)."""
        from gremlin.ui import hardware_profile

        there, files, image = hardware_profile.clipboard_pictures()
        if files or not there:
            return there, [str(f) for f in files], None
        return there, [], hardware_profile.png_bytes(image)

    @staticmethod
    def png_of(raw: bytes) -> bytes | None:
        from gremlin.ui import hardware_profile

        return hardware_profile.png_bytes(_ProfileHardwareBackend._image(raw))  # type: ignore[arg-type]

    @staticmethod
    def adjusted_photo_url(url: str, look: str) -> str:
        import json

        from gremlin.ui import hardware_profile

        return hardware_profile.adjusted_photo_url(url, json.loads(look))


class _PhotoBackend:
    """The module store calls and the picture work of the Rust DevicePhotoMaker
    (PhotoStore in native/crates/ui/src/device_map/photo.rs), one Python call
    each. A failing call keeps its exception, so log_exception writes the
    line syslog.exception wrote inside the Python maker's except."""

    def __init__(self) -> None:
        self._last: BaseException | None = None

    def device_dir(self, name: str, guid: str) -> tuple[bool, str]:
        from gremlin.modules import store

        try:
            return True, str(store.device_dir(name, guid))
        except Exception as exc:  # noqa: BLE001 - a lookup never stops a page
            self._last = exc
            return False, str(exc)

    @staticmethod
    def device_dirs() -> list[str]:
        from gremlin.modules import store

        return [str(p) for p in store.device_dirs().values()]

    @staticmethod
    def read_doc(folder: str) -> str:
        import json
        from pathlib import Path

        from gremlin.modules import store

        return json.dumps(store.read_path(store.module_file_in(Path(folder))))

    @staticmethod
    def background_key(doc: str, folder: str) -> str:
        import json
        from pathlib import Path

        from gremlin.modules import store

        return str(store.background_key(json.loads(doc), Path(folder)))

    @staticmethod
    def device_photo_key(folder: str) -> str:
        from pathlib import Path

        from gremlin.modules import store

        return str(store.device_photo_key(Path(folder)))

    @staticmethod
    def device_photo_exists(folder: str) -> bool:
        from pathlib import Path

        from gremlin.modules import store

        return store.device_photo_path(Path(folder)).exists()

    def remove_device_photo(self, folder: str) -> str:
        from pathlib import Path

        from gremlin.modules import store

        try:
            store.remove_device_photo(Path(folder))
        except OSError as exc:
            self._last = exc
            return str(exc) or "error"
        return ""

    @staticmethod
    def notify_module_files() -> None:
        from gremlin.modules import store

        store.notify_module_files()

    @staticmethod
    def temp_dir() -> str:
        from gremlin.ui import device_photo

        return str(device_photo._temp_dir())

    def write_device_photo(self, folder: str, png: bytes) -> str:
        from pathlib import Path

        from gremlin.modules import store

        try:
            store.write_device_photo(Path(folder), bytes(png))
        except OSError as exc:
            self._last = exc
            return str(exc) or "error"
        return ""

    @staticmethod
    def new_token() -> str:
        import uuid

        return uuid.uuid4().hex

    @staticmethod
    def local_file_url(path: str) -> str:
        return QtCore.QUrl.fromLocalFile(path).toString()

    def log_exception(self, text: str) -> None:
        import logging

        exc, self._last = self._last, None
        if exc is None:
            logging.getLogger("system").exception(text)
        else:
            logging.getLogger("system").error(
                text, exc_info=(type(exc), exc, exc.__traceback__)
            )

    @staticmethod
    def warn(text: str) -> None:
        import logging

        logging.getLogger("system").warning(text)

    @staticmethod
    def start_delay_ms() -> int:
        from gremlin.ui import device_photo

        return int(device_photo.START_DELAY * 1000)

    @staticmethod
    def job_timeout_ms() -> int:
        from gremlin.ui import device_photo

        return int(device_photo.JOB_TIMEOUT * 1000)

    @staticmethod
    def with_key(on_black: str, on_white: str, key: str) -> bytes | None:
        from pathlib import Path

        from gremlin.ui import device_photo

        return device_photo._with_key(Path(on_black), Path(on_white), key)


def new_device_photo_maker(parent: QtCore.QObject | None = None) -> QtCore.QObject:
    """The Rust DevicePhotoMaker (07 S157), following the module-files notice
    (device_photo.signal's moduleFilesChanged, a Qt connection: it ends with
    the maker). The program's context property devicePhotoMaker; tests make
    their own."""
    import shiboken6

    from gremlin.ui import device_photo

    module = rust_ui.load()
    module.set_photo_backend(_PhotoBackend())
    maker = typing.cast(
        QtCore.QObject,
        shiboken6.wrapInstance(module.new_device_photo_maker(), QtCore.QObject),
    )
    if parent is not None:
        maker.setParent(parent)
    notices = device_photo.signal
    QtCore.QObject.connect(notices, *_photo_methods(notices, maker))
    _photo_notices[id(maker)] = notices
    return maker


# Each maker's notice object (what close disconnects).
_photo_notices: dict[int, QtCore.QObject] = {}


def _photo_methods(
    notices: QtCore.QObject, maker: QtCore.QObject
) -> tuple[QtCore.QMetaMethod, QtCore.QObject, QtCore.QMetaMethod]:
    """moduleFilesChanged -> check_all by meta-method (check_all is an
    invokable, not a slot: the SLOT() string form warns)."""
    sent = notices.metaObject()
    made = maker.metaObject()
    return (
        sent.method(sent.indexOfSignal("moduleFilesChanged()")),
        maker,
        made.method(made.indexOfMethod("check_all()")),
    )


def close_device_photo_maker(maker: QtCore.QObject) -> None:
    """DevicePhotoMaker.close(): stops following module files, drops any job."""
    from gremlin.signal import signal

    notices = _photo_notices.pop(id(maker), signal)
    with contextlib.suppress(RuntimeError, TypeError):
        QtCore.QObject.disconnect(notices, *_photo_methods(notices, maker))
    QtCore.QMetaObject.invokeMethod(maker, "close")


class _PythonHardwareProfile:
    """A Rust HardwareProfile for Python code (Module Setup's card photos, the
    HidHide page's photos): the two slots it calls, through Qt's meta-object
    calls (the object has no Python methods of its own). The Python object it
    replaces kept answering after its Qt side went (its slots were Python): a
    call after the Rust object was deleted with its parent makes a new one,
    with this object's device id, so it answers the same."""

    def __init__(self, parent: QtCore.QObject | None = None) -> None:
        self._guid = ""
        self.qobject = self._make(parent)

    @staticmethod
    def _make(parent: QtCore.QObject | None) -> QtCore.QObject:
        import shiboken6

        module = rust_ui.load()
        made = typing.cast(
            QtCore.QObject,
            shiboken6.wrapInstance(module.new_hardware_profile(), QtCore.QObject),
        )
        if parent is not None:
            made.setParent(parent)
        return made

    def _object(self) -> QtCore.QObject:
        import shiboken6

        if not shiboken6.isValid(self.qobject):
            self.qobject = self._make(None)
            QtCore.QMetaObject.invokeMethod(
                self.qobject, "setDeviceGuid", QtCore.Q_ARG(str, self._guid)
            )
        return self.qobject

    def setDeviceGuid(self, guid: str) -> None:  # noqa: N802 - the slot's name
        self._guid = str(guid or "")
        QtCore.QMetaObject.invokeMethod(
            self._object(), "setDeviceGuid", QtCore.Q_ARG(str, self._guid)
        )

    def profilePhotoUrl(self, device_name: str, guid: str | None = None) -> str:  # noqa: N802
        args = [QtCore.Q_ARG(str, str(device_name or ""))]
        if guid is not None:
            self._guid = str(guid)
            args.append(QtCore.Q_ARG(str, self._guid))
        return str(
            QtCore.QMetaObject.invokeMethod(
                self._object(), "profilePhotoUrl", QtCore.Q_RETURN_ARG(str), *args
            )
            or ""
        )


def hardware_profile(parent: QtCore.QObject | None = None) -> _PythonHardwareProfile:
    """A Rust HardwareProfile for Python code, with parent as its Qt parent."""
    install_device_map()
    return _PythonHardwareProfile(parent)


# ---- OSC page (09 S122, S134, S141, S145-S164) ------------------------------------

_OSC_FEEDBACK_WHO = "OSC page"


osc_backends: weakref.WeakValueDictionary[int, _OscLayoutBackend] = (
    weakref.WeakValueDictionary()
)


class _OscLayoutBackend(_LayoutProfileBackend):
    """What the Rust OscLayoutModel asks of the program (native/crates/ui
    binding_pages/osc_python.rs `PyOscBackend`), one object per model: OSC's
    rows and their layout, the feedback rows in OSC's module file, the live
    state, the OSC Monitor's seen addresses and the settings edits. Each call
    is the one Python's OscLayoutModel and OscLayoutStore made at that point.
    Lists and dicts cross as JSON text."""

    def bind(self, model: int) -> None:
        """The model this backend serves (its QObject* address); the backend
        of a model is found in `osc_backends`."""
        self._model = int(model)
        osc_backends[int(model)] = self

    # OSC's rows

    @staticmethod
    def _rows() -> Any:  # noqa: ANN401
        from gremlin.osc import OscDevice

        return OscDevice().rows

    def _row(self, uid: str) -> Any:  # noqa: ANN401
        return self._rows().by_uid(uid)

    def inputs(self) -> str:
        import json

        from gremlin.types import InputType

        out = []
        for r in self._rows().rows():
            out.append(
                {
                    "uid": r.uid,
                    "kind": (
                        "axis" if r.input_type == InputType.JoystickAxis else "button"
                    ),
                    "id": r.input_id,
                    "label": r.label,
                    "mode": r.mode,
                    "source": r.source,
                    "range_min": r.range_min,
                    "range_max": r.range_max,
                    "enc_format": r.enc_format,
                    "enc_output": r.enc_output,
                    "enc_step": r.enc_step,
                    "enc_accel": r.enc_accel,
                    "delay_ms": r.delay_ms,
                    "cmd_mode": r.cmd_mode,
                    "data": list(r.data),
                    "trigger": bool(r.trigger),
                    "invert": bool(r.invert),
                    "deadzone": list(r.deadzone),
                    "is_pattern": bool(r.is_pattern),
                }
            )
        return json.dumps(out)

    def uid_of(self, kind: str, input_id: int) -> str | None:
        from gremlin.types import InputType

        return self._rows().uid_of(  # type: ignore[no-any-return]
            InputType.JoystickAxis if kind == "axis" else InputType.JoystickButton,
            input_id,
        )

    def layout(
        self,
    ) -> tuple[list[str], list[str], list[tuple[str, str]], list[tuple[str, str]]]:
        from gremlin.modules import store

        rows = self._rows()
        doc = store.normalize_layout(rows.layout)
        return (
            list(doc["groups"]),
            list(doc["order"]),
            [(str(k), str(v)) for k, v in doc["group_of"].items()],
            [(str(k), str(v or "")) for k, v in rows.names.items()],
        )

    def set_layout(
        self,
        groups: list[str],
        order: list[str],
        group_of: list[tuple[str, str]],
        names: list[tuple[str, str]],
    ) -> None:
        self._rows().set_layout(
            {"groups": groups, "order": order, "group_of": dict(group_of)},
            dict(names),
        )

    def rows_dict(self) -> str:
        import json

        return json.dumps(self._rows().to_dict()["inputs"])

    def load_rows(self, text: str) -> None:
        import json

        rows = self._rows()
        rows.load_dict({"inputs": json.loads(text)}, keep_unreadable=True)
        # load_dict counts as saved; this is an edit to save.
        rows.mark_dirty()

    def delete_row(self, uid: str) -> None:
        self._rows().delete(uid)

    # The feedback rows in OSC's module file

    def stored_feedback(self) -> str:
        import copy
        import json

        from gremlin import osc_device_file
        from gremlin.modules import store

        raw = store.read_path(osc_device_file.path()).get(osc_device_file.FEEDBACK_KEY)
        return json.dumps(copy.deepcopy(raw) if isinstance(raw, list) else [])

    def read_feedback(self) -> str:
        import json

        from gremlin import osc_device_file

        return json.dumps(osc_device_file.read_feedback())

    def write_feedback(self, text: str) -> None:
        import json

        from gremlin import osc_device_file

        osc_device_file.write_feedback(json.loads(text), _OSC_FEEDBACK_WHO)

    def read_targets(self) -> str:
        import json

        from gremlin import osc_device_file

        return json.dumps(osc_device_file.read_targets())

    def clean_row(self, text: str) -> str:
        import json

        from gremlin import osc_device_file

        return json.dumps(osc_device_file.clean_feedback([json.loads(text)])[0])

    def new_id(self) -> str:
        from gremlin import osc_device_file

        return osc_device_file.new_id()

    def new_row(self) -> str:
        import json

        from gremlin.ui import osc_feedback_model

        return json.dumps(osc_feedback_model.new_row())

    def action_inputs(self) -> list[tuple[str, str]]:
        from gremlin.ui import osc_feedback_model

        profile = self._profile()
        if profile is None:
            return []
        return list(osc_feedback_model.action_inputs(profile).items())

    def stateful_labels(self) -> list[tuple[str, str]]:
        from gremlin import action_state

        profile = self._profile()
        if profile is None:
            return []
        out: dict[str, str] = {}
        for aid, label in action_state.stateful_actions(profile):
            out.setdefault(str(aid), label)
        return list(out.items())

    def logical_names(self) -> list[tuple[str, str]]:
        from gremlin.ui import osc_feedback_model

        return [(c["value"], c["text"]) for c in osc_feedback_model.logical_choices()]

    def vjoy_ids(self) -> list[int]:
        from gremlin.ui import osc_feedback_model

        return list(osc_feedback_model._vjoy_ids())

    def check_pattern(self, address: str) -> str:
        from gremlin import osc_pattern

        # Outgoing addresses are exact (S149).
        return osc_pattern.check(address, allow_pattern=False)  # type: ignore[no-any-return]

    def address_error(self, address: str) -> str:
        from gremlin import osc_pattern

        return osc_pattern.check(address)  # type: ignore[no-any-return]

    def companion_target(self) -> str:
        from gremlin import osc_device_file

        found = osc_device_file.find_companion_target()
        if found is None:
            found = osc_device_file.ensure_companion_target(_OSC_FEEDBACK_WHO)
        return str(found["id"])

    def template_row(self, kind: str, target_id: str) -> tuple[bool, str]:
        import json

        from gremlin.ui import osc_feedback_model

        row = osc_feedback_model.template_row(kind, {}, target_id)
        if isinstance(row, str):
            return (False, row)
        return (True, json.dumps(row))

    # Live state and the settings edits

    def live(self, uid: str) -> str | None:
        import json

        from gremlin.osc import OscRuntime

        found = OscRuntime().live(uid) if uid else None
        return None if found is None else json.dumps(found)

    def take_press(self, uid: str) -> bool:
        from gremlin.osc import OscRuntime

        return bool(OscRuntime().take_press(uid))

    def now(self) -> float:
        from gremlin import clock

        return float(clock.now())

    def seen_addresses(self) -> list[str]:
        from gremlin.ui import osc_device_model

        return osc_device_model.seen_addresses()

    def seen_matching(self, address: str, seen: list[str] | None) -> list[str]:
        from gremlin.ui import osc_device_model

        return osc_device_model.seen_matching(address, seen)

    def last_edit(self) -> tuple[int, str]:
        from gremlin.ui import osc_device_model

        return osc_device_model.last_edit()

    def emit_modified(self) -> None:
        from gremlin.ui import osc_device_model

        osc_device_model._emit_modified()

    def highlighting_free(self) -> bool:
        from gremlin import shared_state
        from gremlin.config import Configuration

        on = bool(Configuration().value("ui", "general", "input-highlighting"))
        return on and not (
            shared_state.suspend_input_highlighting() or shared_state.runtime_active()
        )

    def update_settings(self, uid: str, text: str) -> str:
        import json

        from gremlin.ui import osc_device_model

        return osc_device_model.update_settings(uid, json.loads(text))

    def has_actions(self, uid: str) -> bool:
        from gremlin.ui import osc_device_model

        row = self._row(uid)
        return row is not None and bool(osc_device_model.has_actions(row))

    def settings_of(self, uid: str) -> str:
        import json

        from gremlin.ui import osc_device_model

        row = self._row(uid)
        return json.dumps({} if row is None else osc_device_model.settings_of(row))

    def companion_text(self, uid: str) -> str:
        from gremlin.ui import osc_device_model

        return osc_device_model.companion_text(self._row(uid))  # type: ignore[no-any-return]

    def copy_text(self, text: str) -> None:
        from gremlin.ui import osc_device_model

        osc_device_model.copy_text(text)

    def send_test(self, uid: str, kind: str, value: float | None) -> bool:
        from gremlin.osc import OscRuntime

        if value is None:
            return bool(OscRuntime().send_test(uid, kind))
        return bool(OscRuntime().send_test(uid, kind, float(value)))

    def release_delay_ms(self) -> int:
        from gremlin import osc_device_file

        return int(osc_device_file.read_server()["autorelease_delay_ms"])

    def schedule_release(self, uid: str, ms: int) -> None:
        from gremlin.osc import OscRuntime

        QtCore.QTimer.singleShot(
            max(1, int(ms)), lambda: OscRuntime().send_test(uid, "release")
        )

    def setting_keys(self) -> list[str]:
        from gremlin.ui import osc_device_model

        return list(osc_device_model.SETTING_KEYS)

    def shaping_keys(self) -> list[str]:
        from gremlin.ui import osc_device_model

        return list(osc_device_model.SHAPING_KEYS)


_osc_layout_connected = False


@_default_install
def install_osc_layout(
    profile: Callable[[], Profile | None] | None = None,
    backend: Callable[[], object] | None = None,
) -> None:
    """Connects the Rust OscLayoutModel (the OSC page) to the program: a
    backend per model, the shared notice hub (`connect_layout_notices`: profile,
    modes, what can be sent) and OSC's own notices (its rows modified, the file
    read again, the feedback rows, the Logical Device, an input's live state),
    sent through the same `layout_notice`. The app does it at start-up, before
    any QML loads (`install_defaults`); `profile` and `backend` are for tests;
    installing again replaces the backend."""
    from gremlin.signal import signal

    module = rust_ui.load()
    module.set_osc_layout_backend(backend or (lambda: _OscLayoutBackend(profile)))
    connect_layout_notices()
    global _osc_layout_connected
    if _osc_layout_connected:
        return
    _osc_layout_connected = True

    def notice(what: str, first: str = "") -> None:
        module.layout_notice(what, first, "")

    for name, what in (
        ("oscFeedbackChanged", "_on_feedback_changed"),
        ("oscDeviceModified", "_on_external"),
        ("oscDeviceReloaded", "_on_file_read"),
        ("logicalDeviceModified", "_on_logical_changed"),
    ):
        found = getattr(signal, name, None)
        if found is not None:
            found.connect(lambda *_, what=what: notice(what))
    from gremlin.osc import OscRuntime

    OscRuntime().liveChanged.connect(lambda uid: notice("_on_live", str(uid)))


# ---- Sensitivity window (H21, 05 S126, S127, S155-S160) ----------------------------
# The window's model is Rust (native/crates/ui sensitivity_model.rs); this is what
# stays Python: reading the axis back from the profile, writing it as one Undo step per
# axis through the Device Bindings page's model, the page's slots, the Advanced curves'
# private Response Curve data and their Rust editors, the precision button, the input
# feed and the two timers. One backend, one record per window model (by handle).

# Window models by their QObject address (tests read the records).
sensitivity_records: dict[int, _SensitivityRecord] = {}

_SENS_CURVES = ("normal", "precision")
_SENS_COLORS = {"normal": "#3e65ff", "precision": "#ff7f0e"}
_SENS_NORMAL_LABEL = "Normal"
_SENS_PRECISION_LABEL = "Precision"
_SENS_CONDITION_LABEL = "Precision"
_SENS_PANE_OPEN = "Close the action editor on this axis first."
_SENS_KIND_NAMES = {
    "PiecewiseLinear": "Piecewise Linear",
    "CubicSpline": "Cubic Spline",
    "CubicBezierSpline": "Cubic Bezier Spline",
}


def _sens_float(value: float) -> object:
    """A float for the Rust side: a number, or "nan" / "inf" / "-inf"."""
    value = float(value)
    if value != value or value in (float("inf"), float("-inf")):
        return str(value)
    return value


def _sens_changers(action: object) -> list[str]:
    """Names of the actions in this tree that change the axis value, each
    declared by its plugin (changes_axis_value)."""
    names: list[str] = []
    try:
        if action.changes_axis_value():  # type: ignore[attr-defined]
            names.append(str(getattr(action, "name", "") or "Action"))
    except Exception:  # noqa: BLE001 - not an action
        return names
    try:
        kids, _containers = action.get_actions()  # type: ignore[attr-defined]
    except Exception:  # noqa: BLE001 - no children
        kids = []
    for kid in kids or []:
        names.extend(_sens_changers(kid))
    return names


def _sens_kind_of(action: object) -> str:
    """ "advanced" for a Response Curve in a slot, else "basic"."""
    tag = str(getattr(action, "tag", "") or "")
    return "advanced" if tag == "response-curve" else "basic"


def _sens_ident(kind: str, device_uuid: object, input_id: object, code: object) -> str:
    """What tells two precision buttons apart (`_Button.ident()`), as text."""
    import json

    return json.dumps(
        [
            kind,
            None if device_uuid is None else str(device_uuid),
            input_id,
            None if code is None else list(code),  # type: ignore[call-overload]
        ]
    )


class _SensButton:
    """The precision button: a stick button or a keyboard key."""

    def __init__(
        self,
        kind: str,
        device_uuid: uuid.UUID | None,
        input_id: int | None,
        key: Any = None,  # noqa: ANN401 - keyboard.Key
    ) -> None:
        self.kind = kind
        self.device_uuid = device_uuid
        self.input_id = input_id
        self.key = key

    def event(self, mode: str) -> Any:  # noqa: ANN401 - Event
        import dill
        from gremlin.types import Event, InputType

        if self.kind == "key":
            return Event(
                InputType.Keyboard,
                (self.key.scan_code, self.key.is_extended),
                dill.UUID_Keyboard,
                mode,
            )
        assert self.device_uuid is not None and self.input_id is not None
        return Event(InputType.JoystickButton, self.input_id, self.device_uuid, mode)

    def condition(self, mode: str) -> Any:  # noqa: ANN401 - AbstractCondition
        from action_plugins.condition.condition import (
            JoystickCondition,
            KeyboardCondition,
        )

        cond = KeyboardCondition() if self.kind == "key" else JoystickCondition()
        cond.set_inputs([self.event(mode)])
        return cond

    def ident(self) -> str:
        key = self.key
        code = (key.scan_code, key.is_extended) if key is not None else None
        return _sens_ident(self.kind, self.device_uuid, self.input_id, code)

    def name(self) -> str:
        try:
            states = self.condition("Default")._states
            return str(states[0].display_name()) if states else ""
        except Exception:  # noqa: BLE001 - a name only
            if self.kind == "key":
                return str(getattr(self.key, "name", "") or "Key")
            return f"Button {self.input_id}"

    def test(self, works: str) -> bool:
        """The button's state at Run (Pressed or Toggled on)."""
        from gremlin.modules import inputs

        if self.kind == "key":
            if works == "switched":
                fn = getattr(inputs, "key_switched_on", None)
                return bool(fn(self.key)) if fn is not None else False
            return inputs.key_pressed(self.key)
        if works == "switched":
            fn = getattr(inputs, "button_switched_on", None)
            return bool(fn(self.device_uuid, self.input_id)) if fn else False
        return inputs.button_pressed(self.device_uuid, int(self.input_id or 0))

    @classmethod
    def from_input(cls, found: dict) -> _SensButton:
        return cls(
            str(found["kind"]),
            found.get("device_uuid"),
            found.get("input_id"),
            found.get("key"),
        )


def _sens_adv(data: Any) -> dict:  # noqa: ANN401 - ResponseCurveData
    """A private Response Curve as the Rust rules hold an Advanced curve."""
    from gremlin import spline

    curve = data.curve
    names = {
        spline.PiecewiseLinear: "PiecewiseLinear",
        spline.CubicSpline: "CubicSpline",
        spline.CubicBezierSpline: "CubicBezierSpline",
    }
    points: list[list[object]] = []
    if isinstance(curve, spline.CubicBezierSpline):
        # As the data's XML lists them: handle, knot, handle.
        for cp in curve.control_points():
            left, right = cp.handle_left, cp.handle_right
            if left:
                points.append([_sens_float(left.x), _sens_float(left.y)])
            center = cp.center
            assert center is not None
            points.append([_sens_float(center.x), _sens_float(center.y)])
            if right:
                points.append([_sens_float(right.x), _sens_float(right.y)])
    else:
        points = [[_sens_float(p.x), _sens_float(p.y)] for p in curve.control_points()]
    return {
        "deadzone": [_sens_float(v) for v in data.deadzone],
        "kind": names[type(curve)],
        "points": points,
        "symmetric": bool(curve.is_symmetric),
    }


def _sens_data(adv: dict) -> Any:  # noqa: ANN401 - ResponseCurveData
    """A new private Response Curve holding an Advanced curve of the rules."""
    from action_plugins.response_curve import ResponseCurveData
    from action_plugins.response_curve import model as rc_model
    from gremlin import spline
    from gremlin.types import InputType

    classes = {
        "PiecewiseLinear": spline.PiecewiseLinear,
        "CubicSpline": spline.CubicSpline,
        "CubicBezierSpline": spline.CubicBezierSpline,
    }
    name = str(adv["kind"])
    points = [[float(x), float(y)] for x, y in adv["points"]]
    state: dict[str, Any] = {
        "kind": _SENS_KIND_NAMES[name],
        "symmetric": bool(adv["symmetric"]),
    }
    if name == "CubicBezierSpline":
        # Flat list: handle, knot, handle (the first knot has no left handle,
        # the last none on the right).
        count = (len(points) + 2) // 3
        knots = []
        at = 0
        for i in range(count):
            left = None
            if i > 0:
                left = points[at]
                at += 1
            center = points[at]
            at += 1
            right = None
            if i < count - 1:
                right = points[at]
                at += 1
            knots.append([center, left, right])
        state["knots"] = knots
    else:
        state["points"] = points
    curve = classes[name]()
    try:
        rc_model._fill(curve, state)  # noqa: SLF001
    except Exception:  # noqa: BLE001 - a curve that cannot be fitted is kept as given
        state["fits"] = False
        rc_model._fill(curve, state)  # noqa: SLF001
    data = ResponseCurveData(InputType.JoystickAxis)
    data.deadzone = [float(v) for v in adv["deadzone"]]
    data.curve = curve
    return data


class _SensRelay(QtCore.QObject):
    """The window model's Python-side listeners and timers, a child of the
    model: Qt frees it with the model. Each calls the Rust model's invokable
    at once, on the main thread, as the Python model's own slots ran."""

    def __init__(self, rec: _SensitivityRecord) -> None:
        super().__init__(rec.model)
        self._rec = rec
        # Live dot: at most one repaint per 33 ms (as the row's green bar).
        self._live_timer = QtCore.QTimer(self)
        self._live_timer.setInterval(33)
        self._live_timer.setSingleShot(True)
        self._live_timer.timeout.connect(self._on_live_timer)
        # Precision on/off: the button's state (Run on, or While held).
        self._poll = QtCore.QTimer(self)
        self._poll.setInterval(100)
        self._poll.timeout.connect(self._on_poll_timer)

    def _invoke(self, name: str, *args: object) -> object:
        from gremlin.ui import rust_action_editors

        return rust_action_editors.invoke(self._rec.model, name, *args)

    @QtCore.Slot()
    def _on_live_timer(self) -> None:
        self._invoke("flushLive")

    @QtCore.Slot()
    def _on_poll_timer(self) -> None:
        self._invoke("pollPrecision")

    def timer(self, name: str) -> QtCore.QTimer:
        return self._live_timer if name == "live" else self._poll

    @QtCore.Slot()
    def refresh(self) -> None:
        self._invoke("refresh")

    @QtCore.Slot(bool, str)
    def on_run_started(self, _ok: bool, _error: str) -> None:
        self._invoke("refresh")

    @QtCore.Slot()
    def on_pane(self) -> None:
        self._invoke("onPaneChanged")

    def edited(self, curve: str) -> None:
        self._invoke("onCurveEdited", curve)

    @QtCore.Slot(object)
    def on_event(self, event: Any) -> None:  # noqa: ANN401 - Event
        import json

        from gremlin.types import InputType

        rec = self._rec
        if event is None or getattr(event, "synthetic", False):
            return
        if event.event_type == InputType.JoystickButton:
            spec = {
                "ident": _sens_ident(
                    "button", event.device_guid, event.identifier, None
                ),
                "kind": "button",
                "device_uuid": str(event.device_guid),
                "input_id": int(event.identifier),
                "key": None,
            }
            self._invoke("heardButton", json.dumps(spec), bool(event.is_pressed))
            return
        if event.event_type != InputType.JoystickAxis:
            return
        if rec.device_uuid is None or event.device_guid != rec.device_uuid:
            return
        if event.identifier != rec.axis_id:
            return
        raw = event.value
        if raw is None:
            return
        try:
            value = float(raw)
        except (TypeError, ValueError):
            return
        self._invoke("heardAxis", max(-1.0, min(1.0, value)))

    @staticmethod
    def _is_esc(event: Any) -> bool:  # noqa: ANN401 - Event
        from gremlin import keyboard

        try:
            return keyboard.key_from_code(*event.identifier) == keyboard.key_from_name(  # type: ignore[misc]
                "esc"
            )
        except Exception:  # noqa: BLE001 - not a key
            return False

    @QtCore.Slot(object)
    def on_key(self, event: Any) -> None:  # noqa: ANN401 - Event
        import json

        if event is None or getattr(event, "synthetic", False):
            return
        scan, extended = event.identifier
        spec = {
            "ident": _sens_ident("key", None, None, (scan, extended)),
            "kind": "key",
            "device_uuid": None,
            "input_id": None,
            "key": [scan, bool(extended)],
        }
        pressed = bool(event.is_pressed)
        self._invoke(
            "heardKey", json.dumps(spec), pressed, pressed and self._is_esc(event)
        )


class _SensitivityRecord:
    """One window model's Python state."""

    def __init__(self, handle: int) -> None:
        self.handle = handle
        self.address = 0
        self.model: Any = None
        self.relay: _SensRelay | None = None
        self.layout: Any = None
        # The page's device, mode and inputs, read before a write's Undo step.
        self.held: dict[str, Any] | None = None
        self.device_uuid: uuid.UUID | None = None
        self.axis_id = 0
        self.feed_on = False
        self.buttons: dict[str, _SensButton] = {}
        # The data id of each Advanced curve the rules number (see c_editor_new).
        self.ids: dict[object, Any] = {}
        # Advanced curves: the window's private Response Curve data (in no
        # profile until Save) and its editor.
        self.data: dict[str, Any] = {curve: None for curve in _SENS_CURVES}
        self.editors: dict[str, Any] = {curve: None for curve in _SENS_CURVES}
        self.placeholder: Any = None


class _SensitivityBackend:
    """What `gremlin_ui.set_sensitivity_backend` calls: one function by name
    for a window model's record (`call(handle, name, *args)`)."""

    def __init__(self) -> None:
        self._records: dict[int, _SensitivityRecord] = {}

    def call(self, handle: int, name: str, *args: object) -> object:
        rec = self._records.get(handle)
        if rec is None:
            rec = self._records[handle] = _SensitivityRecord(handle)
        return getattr(self, f"c_{name}")(rec, *args)

    # ---- the page's model ----------------------------------------------------

    @staticmethod
    def _layout(rec: _SensitivityRecord) -> Any:  # noqa: ANN401
        import shiboken6

        layout = rec.layout
        if layout is None or not shiboken6.isValid(layout):
            return None
        return layout

    def _call(self, rec: _SensitivityRecord, name: str, *args: object) -> Any:  # noqa: ANN401
        return layout_call(rec.layout, name, *args)

    def _backend(self, rec: _SensitivityRecord) -> Any:  # noqa: ANN401 - _HardwareBackend | None
        if self._layout(rec) is None:
            return None
        return hardware_backend_of(rec.layout)

    @staticmethod
    def _page_item(info: dict) -> Any:  # noqa: ANN401 - LayoutItem
        from types import SimpleNamespace

        from gremlin.types import InputType

        return SimpleNamespace(
            type=InputType.to_enum(info["kind"]),
            id=int(info["id"]),
            choice_label=str(info["choiceLabel"]),
        )

    def _device_guid(self, rec: _SensitivityRecord) -> uuid.UUID:
        if rec.held is not None:
            return rec.held["guid"]  # type: ignore[no-any-return]
        return uuid.UUID(str(self._call(rec, "deviceUuid")))

    def _profile(self, rec: _SensitivityRecord) -> Any:  # noqa: ANN401 - Profile | None
        backend = self._backend(rec)
        return backend._profile() if backend is not None else None

    def _mode(self, rec: _SensitivityRecord) -> str:
        import json

        if self._layout(rec) is None:
            return "Default"
        if rec.held is not None:
            return str(rec.held["mode"])
        state = json.loads(str(self._call(rec, "layoutState")))
        return str(state.get("mode") or "Default")

    def _item(
        self, rec: _SensitivityRecord, key: str
    ) -> Any:  # noqa: ANN401 - LayoutItem | None
        import json

        if self._layout(rec) is None:
            return None
        if rec.held is not None:
            info = rec.held["items"].get(key)
            return self._page_item(info) if info else None
        text = str(self._call(rec, "itemInfo", key) or "")
        return self._page_item(json.loads(text)) if text else None

    def _real(
        self, rec: _SensitivityRecord, key: str, create: bool = False
    ) -> Any:  # noqa: ANN401
        profile = self._profile(rec)
        item = self._item(rec, key)
        if profile is None or item is None:
            return None
        return profile.get_input_item(
            self._device_guid(rec),
            item.type,
            item.id,
            self._mode(rec),
            create_if_missing=create,
        )

    @staticmethod
    def _ours(real: Any) -> tuple[Any, dict | None]:  # noqa: ANN401
        """The binding holding the window's pieces (and what they are), else
        the first binding (the outputs) and None."""
        from gremlin.sensitivity_shape import recognise

        sequences = list(getattr(real, "action_sequences", None) or [])
        for binding in sequences:
            found = recognise(binding.root_action)
            if found is not None:
                return binding, found
        return (sequences[0] if sequences else None), None

    # ---- start, layout, small reads ------------------------------------------

    def c_created(self, rec: _SensitivityRecord, address: int) -> dict:
        import sys

        import shiboken6

        from action_plugins.response_curve import ResponseCurveData
        from action_plugins.response_curve.model import ResponseCurveModel
        from gremlin import code_runner, input_thread
        from gremlin.binding_summary import editing_locked
        from gremlin.types import InputType
        from gremlin.ui.rust_action_editors import qml_object

        rec.address = int(address)
        rec.model = shiboken6.wrapInstance(rec.address, QtCore.QObject)
        sensitivity_records[rec.address] = rec
        # Basic shows this disabled in the Response Curve editor's place:
        # a straight line, never saved, edited, fed or in undo / dirty.
        rec.placeholder = ResponseCurveModel.detached(
            ResponseCurveData(InputType.JoystickAxis), rec.model
        )
        running = bool(editing_locked())
        relay = rec.relay = _SensRelay(rec)
        backend = sys.modules.get("gremlin.ui.backend")
        owner = getattr(getattr(backend, "Backend", None), "instance", None)
        if owner is not None:
            owner.activityChanged.connect(relay.refresh)
        # Run start and stop (as DeviceLiveState): running, canSave and the
        # Precision on/off poll follow them live (S155, S160). Emitted on
        # the input thread: queued to this main-thread object.
        queued = (
            QtCore.Qt.ConnectionType.AutoConnection
            if input_thread.is_inline()
            else QtCore.Qt.ConnectionType.QueuedConnection
        )
        control = code_runner.run_control()
        control.runStarted.connect(relay.on_run_started, queued)
        control.runStopped.connect(relay.refresh, queued)

        def forget(*_args: object) -> None:
            self._records.pop(rec.handle, None)
            sensitivity_records.pop(rec.address, None)

        rec.model.destroyed.connect(forget)
        return {
            "running": running,
            "placeholder": int(shiboken6.getCppPointer(qml_object(rec.placeholder))[0]),
        }

    def c_set_layout(self, rec: _SensitivityRecord, address: int) -> None:
        import shiboken6

        relay = rec.relay
        assert relay is not None
        old = rec.layout
        if old is not None and shiboken6.isValid(old):
            try:
                QtCore.QObject.disconnect(
                    old, QtCore.SIGNAL("paneModelChanged()"), relay.on_pane
                )
            except (RuntimeError, TypeError):
                pass
        rec.layout = (
            shiboken6.wrapInstance(int(address), QtCore.QObject) if address else None
        )
        if rec.layout is not None:
            QtCore.QObject.connect(
                rec.layout, QtCore.SIGNAL("paneModelChanged()"), relay.on_pane
            )

    def c_running(self, rec: _SensitivityRecord) -> bool:
        from gremlin.binding_summary import editing_locked

        return bool(editing_locked())

    def c_item_present(self, rec: _SensitivityRecord, key: str) -> bool:
        return self._item(rec, key) is not None

    def c_pane_holds(self, rec: _SensitivityRecord, keys: list) -> bool:
        """A refused write's pane is still open with changes."""
        if not keys or self._layout(rec) is None:
            return False
        return any(
            not self._call(rec, "canDelete", key) and self._call(rec, "paneDirty")
            for key in keys
        )

    def c_pane_block(self, rec: _SensitivityRecord, keys: list) -> dict:
        """An open action pane on an axis written: closed when it has no
        changes, else the write waits (the window says so until the pane
        closes)."""
        for key in keys:
            if not self._call(rec, "canDelete", key):
                if self._call(rec, "paneDirty"):
                    logging.getLogger("system").info(
                        f"Sensitivity: not written: {_SENS_PANE_OPEN}"
                    )
                    return {"blocked": True, "held": [key]}
                self._call(rec, "endPane")
        return {"blocked": False, "held": []}

    # ---- trace -----------------------------------------------------------------

    def c_trace(self, rec: _SensitivityRecord, lines: list) -> None:
        from gremlin import trace

        for text in lines:
            if trace.window_on():
                trace.window("Sensitivity", str(text))

    def c_trace_opened(self, rec: _SensitivityRecord, title: str) -> None:
        from gremlin import trace

        if trace.window_on():
            text = (
                f"opened: {rec.layout.property('deviceName') or ''} "
                f"{title.rsplit(' · ', 1)[-1]}"
            )
            if trace.window_on():
                trace.window("Sensitivity", text)

    # ---- read the axis back (S157) -------------------------------------------------

    def c_read(self, rec: _SensitivityRecord, key: str) -> dict:
        from gremlin.ui.control_layout import parse_parent

        parsed = parse_parent(key)
        item = self._item(rec, key)
        if parsed is None or item is None:
            return {"parsed": parsed is not None, "item": item is not None}
        rec.axis_id = int(parsed[1])
        rec.device_uuid = self._device_guid(rec)
        device = str(rec.layout.property("deviceName") or "")
        out: dict[str, Any] = {
            "parsed": True,
            "item": True,
            "axis_id": rec.axis_id,
            "device": str(rec.device_uuid),
            "title": f"Sensitivity — {device} · {item.choice_label}",
            "has": False,
            "normal": None,
            "precision": None,
            "button": None,
            "works": "held",
        }
        real = self._real(rec, key)
        binding, found = self._ours(real)
        if found is not None:
            out["has"] = True
            out["normal"] = self._read_curve(found["normal"])
            if found["precision"] is not None:
                out["precision"] = self._read_curve(found["precision"])
                button = _SensButton.from_input(found["condition_input"])
                rec.buttons[button.ident()] = button
                out["button"] = {"ident": button.ident(), "name": button.name()}
                out["works"] = "switched" if found["test"] == "switched" else "held"
        out["left_out"] = self._left_out_names(real, binding, found)
        out["also"] = self._also_axes(rec, key, found)
        return out

    @staticmethod
    def _read_curve(action: Any) -> dict:  # noqa: ANN401
        """One slot read back: Basic values, or a copy of the Response
        Curve to edit (S157)."""
        if _sens_kind_of(action) == "advanced":
            from action_plugins.response_curve import curve_copy

            return {"kind": "advanced", "adv": _sens_adv(curve_copy(action))}
        return {
            "kind": "basic",
            "shape": action.shape,
            "gentle_end": action.gentle_end,
            "curvature": action.curvature,
            "output_range": action.output_range,
        }

    @staticmethod
    def _other_actions(real: Any, binding: Any, found: dict | None) -> list:  # noqa: ANN401
        """The axis's actions that are not the window's pieces, in order."""
        actions: list = []
        for seq in list(getattr(real, "action_sequences", None) or []):
            if seq is binding:
                kids = (
                    found["others"] if found is not None else seq.root_action.children
                )
                actions.extend(kids)
            else:
                actions.append(seq.root_action)
        return actions

    @classmethod
    def _left_out_names(cls, real: Any, binding: Any, found: dict | None) -> list[str]:  # noqa: ANN401
        names: list[str] = []
        for action in cls._other_actions(real, binding, found):
            for name in _sens_changers(action):
                if name not in names:
                    names.append(name)
        return names

    def _also_axes(
        self, rec: _SensitivityRecord, own_key: str, found: dict | None
    ) -> list[dict]:
        import json

        from gremlin.types import InputType
        from gremlin.ui.control_layout import parent_key

        if self._layout(rec) is None:
            return []
        normal_id = found["normal"].id if found is not None else None
        rows = []
        for info in json.loads(str(self._call(rec, "orderedItems"))):
            item = self._page_item(info)
            if item.type != InputType.JoystickAxis:
                continue
            key = parent_key(item.type, item.id)
            if key == own_key:
                continue
            ticked = False
            if normal_id is not None:
                _b, other = self._ours(self._real(rec, key))
                ticked = other is not None and other["normal"].id == normal_id
            rows.append({"key": key, "name": item.choice_label, "ticked": ticked})
        return rows

    # ---- the live feed ---------------------------------------------------------------

    def c_connect_feed(self, rec: _SensitivityRecord) -> None:
        if rec.feed_on:
            return
        relay = rec.relay
        assert relay is not None
        try:
            from gremlin import input_thread
            from gremlin.modules.runtime import InputModuleRuntime

            queued = (
                QtCore.Qt.ConnectionType.AutoConnection
                if input_thread.is_inline()
                else QtCore.Qt.ConnectionType.QueuedConnection
            )
            runtime: Any = InputModuleRuntime()
            runtime.event.connect(relay.on_event, queued)
            # Keys: Press… and the precision button's preview (S160).
            runtime.key_event.connect(relay.on_key, queued)
            rec.feed_on = True
        except Exception:  # noqa: BLE001 - no input feed (tests)
            logging.getLogger("system").debug("Sensitivity: no live input feed")

    def c_cached_live(self, rec: _SensitivityRecord) -> float | None:
        """The axis's last known value from the input cache, so the bars,
        dot and Output now show at once (gripe 1). None (NaN) when the
        program never had a value from it or its input module does not
        claim it."""
        import math

        from gremlin import input_cache
        from gremlin.modules import inputs
        from gremlin.types import InputType

        device = rec.device_uuid
        if device is None:
            return None
        try:
            from gremlin.modules.runtime import InputModuleRuntime

            if not InputModuleRuntime().allows(
                device, InputType.JoystickAxis, rec.axis_id
            ):
                return None
            cached = input_cache.Joystick.devices.get(device)
            if cached is None or not getattr(cached.axis(rec.axis_id), "seen", False):
                return None
            value = float(inputs.axis_value(device, rec.axis_id))
        except Exception:  # noqa: BLE001 - no cache entry: no value
            return None
        if math.isnan(value):
            return None
        return max(-1.0, min(1.0, value))

    # ---- the precision button ---------------------------------------------------

    def c_make_button(self, rec: _SensitivityRecord, spec: dict) -> dict:
        from gremlin.keyboard import key_from_code

        if spec["kind"] == "key":
            scan, extended = spec["key"]
            button = _SensButton("key", None, None, key_from_code(scan, extended))
        else:
            button = _SensButton(
                "button", uuid.UUID(str(spec["device_uuid"])), int(spec["input_id"])
            )
        rec.buttons[button.ident()] = button
        return {"ident": button.ident(), "name": button.name()}

    def c_button_name(self, rec: _SensitivityRecord, ident: str) -> str:
        button = rec.buttons.get(ident)
        return button.name() if button is not None else ""

    def c_button_test(self, rec: _SensitivityRecord, ident: str, works: str) -> bool:
        button = rec.buttons.get(ident)
        if button is None:
            return False
        try:
            # Run off, While held: the button as it is now (the input
            # cache and the keyboard hook work without Run).
            return bool(button.test(works))
        except Exception:  # noqa: BLE001 - an unplugged stick reads off
            return False

    # ---- Advanced curves and their editors --------------------------------------

    def c_editor_new(self, rec: _SensitivityRecord, slot: str, adv: dict) -> dict:
        """The private copy and its editor (the one Response Curve editor,
        detached from any binding)."""
        import shiboken6

        from action_plugins.response_curve.model import ResponseCurveModel
        from gremlin.ui.rust_action_editors import qml_object

        if rec.editors[slot] is not None:
            self.c_editor_drop(rec, slot)
        data = _sens_data(adv)
        # A copy of the same curve (an Undo step brings it back) keeps the
        # data's id, as Python's `_clone` did; a new curve has a new one.
        data._id = rec.ids.setdefault(adv.get("id"), data._id)
        rec.data[slot] = data
        # The Rust editor's view: its signals and slots by name.
        editor: Any = ResponseCurveModel.detached(data, rec.model)
        rec.editors[slot] = editor
        relay = rec.relay
        assert relay is not None
        editor.edited.connect(lambda: relay.edited(slot))
        editor.deadzone  # noqa: B018 - made now, so its edits are heard
        editor.setCurveColor(_SENS_COLORS[slot])
        editor.setShowUnchanged(True)
        return {
            "address": int(shiboken6.getCppPointer(qml_object(editor))[0]),
            "handle": int(editor.handle),
        }

    def c_editor_drop(self, rec: _SensitivityRecord, slot: str) -> None:
        editor = rec.editors.get(slot)
        rec.data[slot] = None
        if editor is not None:
            rec.editors[slot] = None
            editor.dispose()
            editor.deleteLater()

    def c_data_state(self, rec: _SensitivityRecord, slot: str) -> dict | None:
        data = rec.data.get(slot)
        return None if data is None else _sens_adv(data)

    # ---- timers ----------------------------------------------------------------

    def c_timer(self, rec: _SensitivityRecord, name: str, action: str) -> bool | None:
        relay = rec.relay
        assert relay is not None
        timer = relay.timer(name)
        if action == "start":
            timer.start()
            return None
        if action == "stop":
            timer.stop()
            return None
        return bool(timer.isActive())

    # ---- Save and Remove (S156, S159): one Undo step per axis (S127) ------------

    def _write(
        self,
        rec: _SensitivityRecord,
        key: str,
        change: Callable[[Any, Any, list], None],
        label: str,
    ) -> bool:
        """One Undo step on the page (S127): change(real, binding, others)
        rebuilds the binding's root children."""
        import json

        from gremlin.types import InputType
        from gremlin.ui.control_layout import parent_key

        real = self._real(rec, key, create=True)
        if real is None:
            return False
        profile = self._profile(rec)

        def edit() -> None:
            binding, found = self._ours(real)
            if binding is None:
                binding = real.add_item_binding()
            root = binding.root_action
            old = []
            if found is not None:
                old = [found["condition"] or found["normal"]]
                others = list(found["others"])
            else:
                others = list(root.children)
            while root.children:
                root.remove_action(0, "children")
            change(real, binding, others)
            if not root.children:
                real.remove_item_binding(binding)
                profile.library.release([root])
            if old:
                profile.library.release(old)

        # One Undo step on the page: the page snapshots the input around the
        # edit (the Rust model's applyEdit runs it through the backend).
        # While the page's step runs its slots can't be asked: what the edit
        # reads of the page is read first.
        backend = self._backend(rec)
        items = {
            parent_key(i.type, i.id): i
            for i in map(
                self._page_item, json.loads(str(self._call(rec, "orderedItems")))
            )
        }
        rec.held = {
            "guid": self._device_guid(rec),
            "mode": self._mode(rec),
            "items": {
                k: {
                    "kind": InputType.to_string(v.type),
                    "id": v.id,
                    "choiceLabel": v.choice_label,
                }
                for k, v in items.items()
            },
        }
        backend.pending_edit = edit
        try:
            return bool(self._call(rec, "applyEdit", key, label))
        finally:
            backend.pending_edit = None
            rec.held = None

    def _new_piece(
        self,
        rec: _SensitivityRecord,
        st: dict,
        real: Any,  # noqa: ANN401
        curve: str,
        label: str,
    ) -> Any:  # noqa: ANN401
        """The slot's action: a Response Curve copied from the private data
        (Advanced) or Axis Sensitivity (Basic) (S156): the selected kind
        only; a kept other side is never written."""
        import copy

        from gremlin.types import InputType

        data = rec.data[curve] if st["kind"][curve] == "advanced" else None
        if data is None:
            values = st[curve]
            action = self._profile(rec).library.create(
                "Axis Sensitivity", InputType.JoystickAxis, item=real
            )
            action.shape = st["shape"]
            action.gentle_end = st["gentle_end"]
            action.curvature, action.output_range = (int(values[0]), int(values[1]))
            action.action_label = label
            return action
        action = self._profile(rec).library.create(
            "Response Curve", InputType.JoystickAxis, item=real
        )
        action.deadzone = list(data.deadzone)
        action.curve = copy.deepcopy(data.curve)
        action.action_label = label
        return action

    def c_save_write(self, rec: _SensitivityRecord, keys: list, st: dict) -> bool:
        """Writes the axis and each ticked Also use for axis, one Undo step
        each (S156); the outputs stay after the pieces, in order."""
        from gremlin.types import InputType

        shared: dict[str, Any] = {}
        button = rec.buttons.get(st["button"]) if st.get("button") else None

        def pieces(real: Any) -> dict[str, Any]:  # noqa: ANN401
            # Made once: every ticked axis gets the same actions (S156).
            if not shared:
                shared["normal"] = self._new_piece(
                    rec, st, real, "normal", _SENS_NORMAL_LABEL
                )
                if st["precision_on"]:
                    shared["precision"] = self._new_piece(
                        rec, st, real, "precision", _SENS_PRECISION_LABEL
                    )
            return shared

        def change(real: Any, binding: Any, others: list) -> None:  # noqa: ANN401
            made = pieces(real)
            root = binding.root_action
            if st["precision_on"] and button is not None:
                condition = self._profile(rec).library.create(
                    "Condition", InputType.JoystickAxis, item=real
                )
                condition.action_label = _SENS_CONDITION_LABEL
                cond = button.condition(self._mode(rec))
                comparator = cond._comparator
                comparator.is_pressed = True
                comparator.test = "switched" if st["works"] == "switched" else "pressed"
                condition.conditions.append(cond)
                condition.insert_action(made["precision"], "true")
                condition.insert_action(made["normal"], "false")
                root.insert_action(condition, "children")
            else:
                root.insert_action(made["normal"], "children")
            for action in others:
                root.insert_action(action, "children")

        done = True
        for key in keys:
            item = self._item(rec, key)
            done = (
                self._write(rec, key, change, f"Sensitivity of {item.choice_label}")
                and done
            )
        return done

    def c_remove_write(
        self, rec: _SensitivityRecord, key: str, label: str | None = None
    ) -> bool:
        """Takes the window's pieces off the axis, keeps the rest (S159).
        Without a label it is Python's own: asked of the page's item."""

        def change(real: Any, binding: Any, others: list) -> None:  # noqa: ANN401
            for action in others:
                binding.root_action.insert_action(action, "children")

        if not label:
            item = self._item(rec, key)
            label = f"Remove sensitivity of {item.choice_label}"
        return self._write(rec, key, change, label)


@_default_install
def install_sensitivity_window(backend: object | None = None) -> object:
    """Connects the Rust SensitivityWindowModel (the Sensitivity window, 05
    S155-S160) to the profile, the Device Bindings page's model and the input
    feed. Every window model gets its own record in the one backend; `backend`
    is for tests (a fake with the same `call`); installing again replaces it.
    Returns the backend."""
    made = backend if backend is not None else _SensitivityBackend()
    rust_ui.load().set_sensitivity_backend(made)
    return made


# ---- H26: window plumbing (01, 13) ------------------------------------------------
#
# The window helpers with no screen of their own; their rules and Qt parts are
# in native/crates/ui/src/window_plumbing*.


def _address(obj: QtCore.QObject) -> int:
    import shiboken6

    return int(shiboken6.getCppPointer(obj)[0])


def program_title() -> str:
    """The program name and version: "Gremlin-Platforms R2 1.0.30" (01 S57)."""
    from gremlin import util

    return rust_ui.load().program_title(util.get_code_version())


def format_title(title: str, program: str | None = None) -> str:
    """The title bar text for a window titled `title`: the program first,
    then the window's own title ("" or the program itself: the program)."""
    return rust_ui.load().window_title(str(title or ""), program or program_title())


def new_title_bars(
    app: QtCore.QObject, native: bool = False, watch_shown: bool = True
) -> QtCore.QObject:
    """A title bar writer owned by `app` (01 S57). With `watch_shown` it
    watches every window shown; with `native` it writes the bars Windows
    draws, else it only keeps the last text (title_bars_last)."""
    module = rust_ui.load()
    address = module.new_title_bars(_address(app), program_title(), native, watch_shown)
    return rust_ui.wrap(address)


def title_bars_watch(bars: QtCore.QObject, window: QtCore.QObject) -> None:
    """Watches `window` (a QWindow) and writes its bar now."""
    rust_ui.load().title_bars_watch(_address(bars), _address(window))


def title_bars_last(bars: QtCore.QObject) -> str:
    """The last title bar text `bars` wrote."""
    return rust_ui.load().title_bars_last(_address(bars))


def install_leave_text(app: QtCore.QObject) -> QtCore.QObject:
    """Leaving a text box (01 S134, D-01-LEAVE-TEXT): installs the
    application-wide filter (C++, owned by `app`); keep the returned object.
    A text box being typed in is left by Esc or by a press anywhere outside
    it, and what was typed is kept. A box's own Esc handling runs first; a
    window or item with ``leaveTextOnEscape: false`` keeps Esc doing nothing
    there (a press outside still leaves the box)."""
    return rust_ui.wrap(rust_ui.load().install_leave_text(_address(app)))


def install_title_bars(app: QtCore.QObject) -> QtCore.QObject | None:
    """Starts writing title bars (Windows only; nothing off-screen)."""
    from PySide6 import QtGui

    if QtGui.QGuiApplication.platformName() != "windows":
        return None
    return new_title_bars(app, native=True, watch_shown=True)


# Unused QML memory (01 S199, D-01-RELEASE-UNUSED). A short while after a
# main-window page unloads (PageLoader.qml) or a tool window closes (helpers.js
# createComponent), and when the window hides to the tray (enter_tray), the
# release runs the JavaScript collection, Python's, then the component cache
# trim. A burst of unloads and closes runs it once, MEMORY_RELEASE_DELAY_MS
# after the last one. The object and its timer are C++/Rust.

# After the last unload or close; a page shown again within it is not rebuilt
# from a trimmed cache (measured 2026-11-23, see the S199 row).
MEMORY_RELEASE_DELAY_MS = 1500


class _MemoryReleaseBackend:
    """What the release needs from Python: its garbage collection and the
    Window trace note."""

    @staticmethod
    def collect() -> None:
        import gc

        gc.collect()

    @staticmethod
    def note(text: str) -> None:
        """A Window trace step; tracing can never break the release."""
        with contextlib.suppress(Exception):
            from gremlin import window_state

            window_state.note("Main window", text)


@_default_install
def install_memory_release(backend: object | None = None) -> None:
    """Connects the release to Python (gc.collect and the trace note); the
    argument is for tests (a fake with collect() and note(text))."""
    be = backend if backend is not None else _MemoryReleaseBackend()
    rust_ui.load().set_memory_release_backend(
        getattr(be, "collect"), getattr(be, "note")
    )


def _memory_release_ready() -> types.ModuleType:
    if "install_memory_release" not in _installed:
        install_memory_release()
    return rust_ui.load()


def release_unused(engine: QtCore.QObject | None) -> bool:
    """JavaScript garbage collection, Python's, then the QML component cache
    trim. Main thread. A release waiting on the timer is dropped: this one
    covers it. False when there was nothing to do it on (no engine, or the
    program is closing)."""
    if engine is None:
        return False
    return bool(_memory_release_ready().memory_release_unused(_address(engine)))


def memory_release_of(engine: QtCore.QObject) -> QtCore.QObject | None:
    """The engine's MemoryRelease, None before memory_release_expose()."""
    address = _memory_release_ready().memory_release_of(_address(engine))
    return rust_ui.wrap(address) if address else None


def memory_release_expose(engine: QtCore.QObject) -> QtCore.QObject:
    """Sets the QML context property memoryRelease (before Main.qml loads):
    request() after a page unloads or a window closes; cancel(); pending().
    Main thread."""
    return rust_ui.wrap(_memory_release_ready().memory_release_expose(_address(engine)))


# Memory while hidden to the tray (01 S87, S199). While Gremlin runs a
# profile from the tray nobody sees its pages, so: the main window unloads
# them (Main.qml enterTray: Home, the device pages, and Device Bindings
# unless it holds unsaved edits), Qt drops the hidden window's graphics,
# unused compiled QML and garbage (release_unused), and Windows is told it
# may take back the memory pages nothing is using. Showing the window again
# (leaveTray) loads the pages afresh. The profile keeps running throughout.
# Whether to enter is the caller's choice (the SystemTray object's sync_tray).


def _wrapper_type(obj: object) -> str:
    """The Python type PySide names in its "already deleted" error."""
    kind = type(obj)
    return f"{kind.__module__}.{kind.__qualname__}"


def _address_or_0(obj: QtCore.QObject | None) -> int:
    return 0 if obj is None else _address(obj)


def enter_tray(window: QtCore.QObject, engine: QtCore.QObject | None) -> bool:
    """The window was hidden to the tray: unload its pages, then clean up
    400 ms later. False when the window could not be told (its pages stay
    loaded)."""
    module = _memory_release_ready()
    return bool(
        module.tray_enter_window(
            _address(window),
            _address_or_0(engine),
            _wrapper_type(window),
            _wrapper_type(engine),
        )
    )


def leave_tray(window: QtCore.QObject) -> bool:
    """The window is shown again: load its pages. False when the window
    could not be told."""
    return bool(rust_ui.load().tray_leave_window(_address(window)))


def tray_release(window: QtCore.QObject, engine: QtCore.QObject | None) -> None:
    """Drops what a hidden window does not need. Does nothing (a "release
    skipped" note) once the window is visible again or the program is
    closing."""
    module = _memory_release_ready()
    module.tray_release_now(_address(window), _address_or_0(engine))


def trim_working_set() -> None:
    """Lets Windows take back the memory pages nothing is using now; they
    come back from memory as they are touched again."""
    rust_ui.load().trim_working_set()


def let_hidden_window_release_graphics(window: QtCore.QObject) -> None:
    """A hidden main window lets go of its scene graph and graphics; they
    are made again when it shows."""
    rust_ui.load().release_hidden_graphics(_address(window))


# Window tracing (01 S175-S178, D-01-WINDOW-TRACE). What the main window, the
# tray and the pages do: shown, hidden, moved, screens, active, page loads.
# Every line goes to the recent events (trace.recent, always, memory only)
# and, while Tracing is on and the Window row is ticked, to the Trace tab as a
# WINDOW line. Save Window State writes the window's state to system.log at
# Warning. The taps are C++ (main thread); the texts and the active gate are
# Rust; the plain store stays gremlin.window_state (any thread).

WINDOW_TRACE_SETTLE_MS = 500
WINDOW_TRACE_ACTIVE_GAP_S = 1.0


class _WindowTraceBackend:
    """What the window trace needs from Python. Every call may raise: the
    trace drops it (tracing can never break the window)."""

    @staticmethod
    def note(control: str, text: str, ring: bool) -> None:
        from gremlin import window_state

        window_state.note(control, text, ring=ring)

    @staticmethod
    def remember(values: dict) -> None:
        from gremlin import window_state

        window_state.remember(**values)

    @staticmethod
    def remember_all(values: dict) -> None:
        from gremlin import window_state

        window_state.remember(**values, at=window_state.clock_text())

    @staticmethod
    def set_page(name: str, what: str) -> None:
        from gremlin import window_state

        window_state.set_page(name, what)

    @staticmethod
    def recall_page_trayed() -> object:
        from gremlin import window_state

        return window_state.recall("page_trayed")

    @staticmethod
    def monotonic() -> float:
        from gremlin import clock

        return clock.monotonic()

    @staticmethod
    def tray_says() -> bool | None:
        from gremlin import window_state

        return window_state.tray_says()

    @staticmethod
    def snapshot() -> dict:
        from gremlin import window_state

        pages, last = window_state.snapshot()
        return {
            "pages": list(pages.items()),
            "displays": last.get("displays") or None,
            "displays_at": last.get("displays_at"),
            "power": last.get("power") or None,
            "power_at": last.get("power_at"),
        }

    @staticmethod
    def recent_lines() -> list[str]:
        from gremlin import trace

        return list(trace.recent_lines())

    @staticmethod
    def recent_max() -> int:
        from gremlin import trace

        return int(trace.RECENT_MAX)

    @staticmethod
    def screen_saver_text() -> str:
        try:
            from gremlin import screen_saver_mode

            mgr = screen_saver_mode._manager
            if mgr is None:
                return "off"
            on = bool(getattr(mgr, "_running", False))
            keeping = bool(getattr(mgr, "_keeping_off", False))
            keep = "yes" if keeping else "no"
            return f"{'on' if on else 'off'}, keeping displays off {keep}"
        except Exception:
            return "unknown"

    @staticmethod
    def log_warning(text: str) -> None:
        logging.getLogger("system").warning(text)

    window_type_text = "PySide6.QtGui.QWindow"

    def window_type(self) -> str:
        """The attached main window's Python type (PySide's "already deleted"
        text names it)."""
        return self.window_type_text

    @staticmethod
    def trace_window(control: str, text: str) -> None:
        from gremlin import trace

        trace.window(control, text)


@_default_install
def install_window_trace(backend: object | None = None) -> None:
    """Connects the window trace to Python and registers its Save Window
    State text with gremlin.window_state; the argument is for tests."""
    from gremlin import window_state

    rust_ui.load().set_window_trace_backend(
        backend if backend is not None else _WindowTraceBackend()
    )
    window_state.set_state_reader(window_trace_state_text)


def _window_trace_ready() -> types.ModuleType:
    if "install_window_trace" not in _installed:
        install_window_trace()
    return rust_ui.load()


def window_trace_bridge() -> QtCore.QObject:
    """The one WindowTrace (made on first use, on the main thread): the QML
    context property windowTrace (page(), saveWindowState())."""
    return rust_ui.wrap(_window_trace_ready().window_trace_bridge())


def window_trace_expose(engine: QtQml.QQmlEngine) -> None:
    """Sets the QML context property windowTrace; before Main.qml loads so
    its first page loads are seen. Main thread."""
    try:
        bridge = window_trace_bridge()
        ctx = engine.rootContext()
        current = ctx.contextProperty("windowTrace")
        if current is None or _address(current) != _address(bridge):
            ctx.setContextProperty("windowTrace", bridge)
    except Exception:
        logging.getLogger("system").exception("Window trace: context property")


def window_trace_install(
    window: QtCore.QObject, engine: QtQml.QQmlEngine | None
) -> None:
    """Connects the main window's taps (main thread, start-up)."""
    from PySide6 import QtGui

    try:
        if not isinstance(window, QtGui.QWindow):
            logging.getLogger("system").warning(
                "Window trace: the main window is not a window"
            )
            return
        if engine is not None:
            window_trace_expose(engine)
        _WindowTraceBackend.window_type_text = _wrapper_type(window)
        _window_trace_ready().window_trace_attach(
            _address(window), _address_or_0(engine)
        )
    except Exception:
        logging.getLogger("system").exception("Window trace: install")


def window_trace_state_text() -> str:
    """The Save Window State block (S178). Main thread; no waits."""
    return str(_window_trace_ready().window_trace_state_text())


def window_trace_save_state() -> None:
    """Debug > Save Window State (S178): the state to system.log at Warning
    and, while the Window row is on, a WINDOW line. Changes nothing."""
    _window_trace_ready().window_trace_save_state()


# The system tray (01 S63, S73, S85, S87, S173-S176, S194, D-01-TRAY-TRUTH).
# Minimizing or closing hides the main window to the tray when the option is
# on; the icon's menu shows or hides the window, runs or stops the profile,
# switches Screen Saver Mode and Start with Windows, and exits. The tray
# window also takes the installer's quit request and records power messages,
# and a native filter catches a show Windows made without Qt. The flow is the
# Rust SystemTray object, the tray window, icon, menu and filters are C++
# (native/crates/ui/src/system_tray*); this is the Python it reaches.


class _SystemTrayBackend:
    """What one tray needs from Python, for the main window `window`.
    `backend` (the Backend) and `configuration` are for tests."""

    def __init__(
        self,
        window: QtCore.QObject,
        backend: object | None = None,
        configuration: Callable[[], Any] | None = None,
    ) -> None:
        if backend is None:
            from gremlin.ui.backend import Backend

            backend = Backend()
        if configuration is None:
            from gremlin.config import Configuration

            configuration = Configuration
        self.window = window
        self.backend: Any = backend
        self.configuration = configuration

    def window_type(self) -> str:
        return _wrapper_type(self.window)

    @staticmethod
    def icon_paths() -> tuple[str, str]:
        import gremlin.util

        idle, active = rust_ui.load().system_tray_constants()["ICON_PATHS"]
        return gremlin.util.resource_path(idle), gremlin.util.resource_path(active)

    @staticmethod
    def strerror(code: int) -> str:
        """pywin32's text for a Windows error."""
        import win32api

        try:
            return str(win32api.FormatMessage(code)).rstrip()
        except Exception:
            return "No error message is available"

    def win_error(self, function: str, code: int) -> BaseException:
        """The error pywin32 raised for a failed call."""
        import pywintypes

        return pywintypes.error(code, function, self.strerror(code))

    @staticmethod
    def log(level: str, text: str, exc: BaseException | None) -> None:
        getattr(logging.getLogger("system"), level)(text, exc_info=exc)

    @staticmethod
    def log_raising(level: str, text: str) -> None:
        getattr(logging.getLogger("system"), level)(text)

    @staticmethod
    def note(text: str) -> None:
        """A Window trace step; tracing can never break the tray."""
        with contextlib.suppress(Exception):
            from gremlin import window_state

            window_state.note("Main window", text)

    @staticmethod
    def warn(text: str) -> None:
        """A "Window:" warning in system.log (01 S175)."""
        with contextlib.suppress(Exception):
            from gremlin import window_state

            window_state.warn(text)

    def minimize_to_tray(self) -> bool:
        key = ("global", "general", "minimize-to-tray")
        return bool(
            self.configuration().exists(*key) and self.configuration().value(*key)
        )

    def notice_due(self) -> bool:
        cfg = self.configuration()
        key = ("global", "internal", "tray-notice-shown")
        return bool(cfg.exists(*key) and not cfg.value(*key))

    def notice_shown(self) -> None:
        self.configuration().set("global", "internal", "tray-notice-shown", True)

    def gremlin_active(self) -> bool:
        return bool(self.backend.gremlinActive)

    def toggle_active_state(self) -> None:
        self.backend.toggleActiveState()

    def quit_requested(self) -> None:
        self.backend.quitRequested.emit()

    def enter_tray(self) -> bool:
        return bool(enter_tray(self.window, self.backend.engine))

    def leave_tray(self) -> bool:
        return bool(leave_tray(self.window))

    def save_window(self) -> None:
        from PySide6 import QtGui

        from gremlin.ui import window_placement

        window_placement.save_window(cast(QtGui.QWindow, self.window))

    def release_graphics(self) -> None:
        let_hidden_window_release_graphics(self.window)

    def connect_activity(self, tray: int) -> None:
        module = rust_ui.load()
        self.backend.activityChanged.connect(lambda: module.system_tray_activity(tray))

    @staticmethod
    def set_tray_reader(tray: int) -> None:
        from gremlin import window_state

        module = rust_ui.load()
        window_state.set_tray_state_reader(
            lambda: module.system_tray_get(tray, "trayed") == 1
        )

    @staticmethod
    def startup_module() -> None:
        from gremlin import startup_entry  # noqa: F401

    @staticmethod
    def startup_state() -> str:
        from gremlin import startup_entry

        return str(startup_entry.state(store=None))

    @staticmethod
    def startup_set(on: bool) -> bool:
        from gremlin import startup_entry

        return bool(startup_entry.set_enabled(on, store=None))

    @staticmethod
    def startup_open() -> bool:
        from gremlin import startup_entry

        return bool(startup_entry.open_windows_startup_settings())

    @staticmethod
    def _ssm_model() -> types.ModuleType | None:
        try:
            from gremlin.ui import screen_saver_mode_model as model

            for name in ("ssm_enabled", "set_ssm_enabled", "turn_displays_off_now"):
                getattr(model, name)
            return model
        except (ImportError, AttributeError):
            return None

    def ssm_available(self) -> bool:
        return self._ssm_model() is not None

    def ssm_enabled(self) -> bool:
        return bool(getattr(self._ssm_model(), "ssm_enabled")())

    def ssm_set(self, on: bool) -> None:
        getattr(self._ssm_model(), "set_ssm_enabled")(on)

    def ssm_off_now(self) -> None:
        getattr(self._ssm_model(), "turn_displays_off_now")()

    @staticmethod
    def ssm_trace(text: str) -> None:
        with contextlib.suppress(Exception):
            from gremlin import trace

            trace.screen_saver(text)


def new_system_tray(
    window: QtCore.QObject, native: bool = True, backend: object | None = None
) -> QtCore.QObject:
    """The tray icon for the main window (a QWindow). Without `native` no
    tray window or icon is made and every tray call is recorded
    (system_tray_calls): what tests use. `backend` is a _SystemTrayBackend
    (tests pass one over fakes). Main thread. Release it at quit
    (release_system_tray)."""
    be = backend if backend is not None else _SystemTrayBackend(window)
    address = rust_ui.load().new_system_tray(_address(window), native, be)
    return rust_ui.wrap(address)


def release_system_tray(tray: QtCore.QObject) -> None:
    """Takes the tray icon, its window and the native filter away."""
    rust_ui.load().system_tray_release(_address(tray))


def system_tray_message(
    tray: QtCore.QObject, message: int, wparam: int = 0, lparam: int = 0
) -> int | None:
    """A message to the tray window as Windows sends it; its answer, None when
    the tray window is gone or the message is not one it takes."""
    return rust_ui.load().system_tray_dispatch(_address(tray), message, wparam, lparam)


def system_tray_native_message(
    tray: QtCore.QObject, hwnd: int, message: int, wparam: int = 0, pos_flags: int = -1
) -> bool:
    """The native show filter on a message for `hwnd` (a WINDOWPOS with
    `pos_flags` when >= 0); whether it took it (never)."""
    return bool(
        rust_ui.load().system_tray_filter(
            _address(tray), hwnd, message, wparam, pos_flags
        )
    )


def system_tray_close(tray: QtCore.QObject, spontaneous: bool = True) -> bool:
    """A close of the main window through the tray's event filter (the X
    when spontaneous); whether the tray took it (and hid the window)."""
    return bool(rust_ui.load().system_tray_close_event(_address(tray), spontaneous))


def system_tray_restore(tray: QtCore.QObject, cause: str = "shown") -> None:
    """Shows the window as it was, raised and active."""
    rust_ui.load().system_tray_restore(_address(tray), cause)


def system_tray_show_balloon(tray: QtCore.QObject, title: str, text: str) -> None:
    """A Windows notification from the tray icon."""
    rust_ui.load().system_tray_show_balloon(_address(tray), title, text)


def system_tray_state(tray: QtCore.QObject, key: str) -> int:
    """"trayed", "icon_present", "last_mode", "adopt_queued", "hide_asked",
    "main_hwnd", "hwnd", "display", "filter_installed"."""
    return int(rust_ui.load().system_tray_get(_address(tray), key))


def system_tray_calls(tray: QtCore.QObject) -> list[dict]:
    """The tray calls a tray made without `native` recorded."""
    import json

    return list(json.loads(rust_ui.load().system_tray_calls(_address(tray))))


def system_tray_poke(tray: QtCore.QObject, key: str, value: int) -> None:
    """Tests: "main_hwnd", "native_state" (bit 0 shown, bit 1 minimized; -2
    off), "display_handle", "last_error", "fail_create", "fail_add",
    "clear_calls", "icon_present", "trayed"."""
    rust_ui.load().system_tray_poke(_address(tray), key, value)


def system_tray_poke_next(key: str, value: int) -> None:
    """Tests: "display_handle", "last_error", "fail_create" or "fail_add"
    for the next tray made (once); `forget_warning` (any key) also lets the
    display power warning be given again."""
    module = rust_ui.load()
    if key == "forget_warning":
        module.system_tray_reset_display_warned()
        return
    module.system_tray_poke(0, key, value)


def system_tray_constants() -> dict:
    """The tray's message numbers, menu ids and the installer's quit request
    name and answer (01 S173)."""
    return dict(rust_ui.load().system_tray_constants())


# The control API's window calls (claude/plans/control-api-contract.md; 13
# S18, S25-S29). Windows are named by their shown title, any case:
# "Options", "device library", or the whole title bar text. Every call runs
# on the main thread (control_api runs them there); a press only checks the
# button and queues the click, so a button that opens a dialog never holds
# the API's reply. Each open, close, press and type writes a system log line
# "... by API" at Warning level (13 S18). Errors are one sentence with names
# in 'quotes' and a code (13 S25, S27); close, type and open say whether
# they worked (13 S29). The windows, items, clicks, typing and pictures are
# C++; the naming, reading and picking rules and the error texts are Rust
# (window_plumbing/windows.rs); this is the registration and the calls'
# order.


def _window_error() -> type:
    from gremlin.control_api import CallError

    global WindowError
    if WindowError is None:

        class _WindowError(CallError):
            """A window call that can't be done; its text is the API's error
            (an expected error: one plain line, no traceback) and code one of
            control_api.CODES."""

        _WindowError.__name__ = _WindowError.__qualname__ = "WindowError"
        WindowError = _WindowError
    return WindowError


WindowError: type | None = None


def _raise(text: str, code: str | None = None) -> typing.NoReturn:
    error = _window_error()
    raise error(text) if code is None else error(text, code)


def _api_log(text: str) -> None:
    logging.getLogger("system").warning(f"{text} by API")


def _wq(name: object) -> str:
    """A name as messages quote it (13 S27)."""
    return f"'{name}'"


def _w_arg(args: dict | None, key: str, call: str) -> str:
    """A required argument (control_api checks the declared ones first;
    this covers a direct call)."""
    value = (args or {}).get(key)
    if value is None or str(value).strip() == "":
        _raise(f"{call} needs {key}.", "bad_args")
    return str(value)


def _find_window(name: str) -> int:
    found, text, code = rust_ui.load().cw_find(name, program_title())
    if found < 0:
        _raise(text, code)
    return int(found)


def _w_title(window: int) -> str:
    return rust_ui.load().cw_window_info(window)[0]


def _w_pick(window: int, name: str, kinds: tuple[str, ...], what: str) -> int:
    found, text, code = rust_ui.load().cw_pick(
        window, name, list(kinds), what, _w_title(window)
    )
    if found < 0:
        _raise(text, code)
    return int(found)


def _w_backend(given: object) -> Any:  # noqa: ANN401
    """The program's Backend: given, else the QML engines' "backend"."""
    if given is not None:
        return given
    from PySide6 import QtGui, QtQuick

    for window in QtGui.QGuiApplication.topLevelWindows():
        if not isinstance(window, QtQuick.QQuickWindow) or not window.title().strip():
            continue
        engine = QtQml.qmlEngine(window)
        if engine is None:
            continue
        value = engine.rootContext().contextProperty("backend")
        if value is not None:
            return value
    return None


def window_call_list(_args: dict | None = None) -> list[dict[str, Any]]:
    return [
        {"title": title, "visible": bool(visible)}
        for _id, title, visible in rust_ui.load().cw_windows()
    ]


def window_call_open(args: dict | None, backend: object = None) -> dict[str, Any]:
    """Runs a main window command that opens a window (13 S29): its row in
    Backend.command_list says so with "window": true."""
    command = _w_arg(args, "id", "window.open")
    be = _w_backend(backend)
    listing = getattr(be, "command_list", None)
    run = getattr(be, "run_command_id", None)
    rows = listing() if listing is not None else []
    if run is None or not rows:
        _raise("The menu commands aren't ready yet.", "not_ready")
    row = next((r for r in rows if r.get("id") == command), None)
    if row is None:
        _raise(f"No command called {_wq(command)}.", "not_found")
    if not row.get("window"):
        _raise(
            f"{_wq(command)} opens no window; run it with command.run"
            " (gremlin-ctl run-command).",
            "refused",
        )
    if not run(command):
        _raise(f"{_wq(command)} can't be used now.", "not_ready")
    _api_log(f"Ran menu command {_wq(command)}")
    return {"ran": True}


def window_call_close(args: dict | None) -> dict[str, Any]:
    """Answers once the window has closed; one that stays open (it asks
    about unsaved changes) is refused (13 S13, S29)."""
    module = rust_ui.load()
    window = _find_window(_w_arg(args, "window", "window.close"))
    title, _shown, is_main = module.cw_window_info(window)
    if is_main:
        _raise("The API doesn't close the main window.", "refused")
    if module.cw_close(window):
        _raise(
            f"{_wq(title)} stayed open; it may be asking about unsaved changes"
            " in the program.",
            "refused",
        )
    _api_log(f"Closed window {_wq(title)}")
    return {"closed": title}


def window_call_read(args: dict | None) -> dict[str, Any]:
    if (args or {}).get("details"):
        # 13 S42: the details come from the window tools (window_plumbing/tools.rs).
        return window_tool_call("window.read", args)
    module = rust_ui.load()
    window = _find_window(_w_arg(args, "window", "window.read"))
    rows: list[dict[str, Any]] = []
    for kind, name, text, enabled, checked, placeholder in module.cw_read(window):
        row: dict[str, Any] = {
            "kind": kind, "name": name, "text": text, "enabled": enabled
        }
        if kind == "check":
            row["checked"] = bool(checked)
        if kind == "field":
            row["placeholder"] = placeholder
        rows.append(row)
    return {"title": _w_title(window), "items": rows}


def window_call_screenshot(args: dict | None) -> dict[str, Any]:
    module = rust_ui.load()
    window = _find_window(_w_arg(args, "window", "window.screenshot"))
    path = _w_arg(args, "path", "window.screenshot")
    if not Path(path).is_absolute():
        _raise("Give the full path.", "bad_args")
    if not path.lower().endswith(".png"):
        _raise("The picture path must end in .png.", "bad_args")
    exists, folder = module.cw_folder(path)
    if not exists:
        _raise(f"No folder {_wq(folder)}.", "not_found")
    title, shown, _main = module.cw_window_info(window)
    if not shown:
        _raise(f"{_wq(title)} isn't shown.", "not_ready")
    grabbed = module.cw_grab(window, path)
    if grabbed == "null":
        _raise(f"Couldn't take a picture of {_wq(title)}.")
    if grabbed == "nosave":
        _raise(f"Couldn't write {_wq(path)}.")
    width, height = (int(n) for n in grabbed.split("x"))
    return {"path": path, "width": width, "height": height}


def _w_click(held: int) -> None:
    """A click as the user's on the pressed item; one gone before the click
    is the warning Python's wrapper raised."""
    if not rust_ui.load().cw_click(held):
        logging.getLogger("system").warning(
            "API press: libshiboken: Internal C++ object "
            "(PySide6.QtQuick.QQuickItem) already deleted."
        )


def window_call_press(args: dict | None) -> dict[str, Any]:
    from gremlin import threads

    module = rust_ui.load()
    window = _find_window(_w_arg(args, "window", "window.press"))
    item = _w_pick(
        window, _w_arg(args, "button", "window.press"), ("button", "check"), "button"
    )
    inside, object_name, _name, _placeholder, enabled, _spin = module.cw_item(item)
    text = inside or object_name
    title = _w_title(window)
    if not enabled:
        _raise(f"{_wq(text)} is turned off in {_wq(title)}.", "refused")
    # Queued: a button that opens a dialog or runs long doesn't hold the reply.
    threads.main_call(_w_click, module.cw_hold(item))
    _api_log(f"Pressed {_wq(text)} in {_wq(title)}")
    return {"pressed": text}


def window_call_type(args: dict | None) -> dict[str, Any]:
    """Types text (required; "" clears the field) and checks the field
    kept it (13 S29)."""
    module = rust_ui.load()
    window = _find_window(_w_arg(args, "window", "window.type"))
    field = _w_pick(window, _w_arg(args, "field", "window.type"), ("field",), "field")
    if (args or {}).get("text") is None:
        _raise("window.type needs text.", "bad_args")
    text = str((args or {})["text"])
    _inside, _object_name, own, placeholder, enabled, in_spin = module.cw_item(field)
    name = own or placeholder
    title = _w_title(window)
    if not enabled:
        _raise(f"{_wq(name)} is turned off in {_wq(title)}.", "refused")
    if not module.cw_type(field, text, in_spin):
        _raise(f"{_wq(name)} in {_wq(title)} doesn't take {_wq(text)}.", "refused")
    _api_log(f"Typed into {_wq(name)} in {_wq(title)}")
    return {"text": module.cw_field_text(field)}


def window_tool_call(name: str, args: dict | None) -> Any:  # noqa: ANN401
    """A window tool (13 S38-S45): the rules and the Qt work are Rust and C++
    shared with the Rust program (window_plumbing/tools.rs,
    ui_shim/src/window_tools.cpp); a change writes its "... by API" line."""
    import json

    ok, text, code, log = rust_ui.load().window_tool_call(
        name, json.dumps(args or {}), program_title()
    )
    if not ok:
        _raise(text, code)
    if log:
        _api_log(log)
    return json.loads(text)


def _tool(name: str, fn_name: str) -> Callable[..., Any]:
    return _named(lambda args: window_tool_call(name, args), fn_name)


def _w_guard(fn: Any) -> Any:  # noqa: ANN401
    """Checks the call runs on the main thread (WindowError is already
    control_api's CallError)."""
    from gremlin import threads

    def run(args: dict | None) -> Any:  # noqa: ANN401
        threads.assert_main(f"control_windows.{fn.__name__}")
        return fn(args)

    run.__name__ = fn.__name__
    return run


def register_window_api_calls(control_api: object, backend: object = None) -> None:
    """Registers the window calls with gremlin/control_api.py (attach_ui).
    backend: the program's Backend (found through the QML engine when not
    given)."""
    from gremlin.control_api import Arg

    _window_error()
    register = getattr(control_api, "register")
    window = Arg("str", required=True, help="the window's shown title, any case")
    calls = (
        ("window.list", _named(window_call_list, "call_list"), 10.0,
         "Every window: title and whether it is shown.", {}),
        ("window.open", _named(lambda args: window_call_open(args, backend),
                               "<lambda>"), 10.0,
         "Opens a window by its menu command id {id} (commands lists them).",
         {"id": Arg("str", required=True, help="a menu command id from commands")}),
        ("window.close", _named(window_call_close, "call_close"), 10.0,
         "Closes a window {window} (not the main window).", {"window": window}),
        ("window.read", _named(window_call_read, "call_read"), 10.0,
         "A window's shown text, buttons, checks and fields {window}.",
         {"window": window,
          "details": Arg("bool", help="also geometry, colour, focus, selection,"
                         " tool tips, popups, values and named items (13 S42)")}),
        ("window.screenshot", _named(window_call_screenshot, "call_screenshot"), 30.0,
         "A PNG of one window {window, path}.",
         {"window": window,
          "path": Arg("str", required=True, help="the full path of a .png file")}),
        ("window.press", _named(window_call_press, "call_press"), 10.0,
         "Presses a button {window, button} (text or objectName).",
         {"window": window,
          "button": Arg("str", required=True, help="its text or objectName")}),
        ("window.type", _named(window_call_type, "call_type"), 10.0,
         "Types into a field {window, field, text}.",
         {"window": window,
          "field": Arg("str", required=True, help="its objectName or placeholder text"),
          "text": Arg("str", required=True, allow_empty=True,
                      help='the text; "" clears the field')}),
        # The window tools for the screen tests (13 S38-S44).
        ("window.key", _tool("window.key", "call_key"), 10.0,
         "Presses keys in a window {window, keys, item?}.",
         {"window": window,
          "keys": Arg("str", required=True,
                      help='key names separated by spaces, e.g. "Ctrl+F Esc"'),
          "item": Arg("str", help="an item that takes the focus first")}),
        ("window.click", _tool("window.click", "call_click"), 10.0,
         "Clicks an item or a point in a window {window, at, button?, count?}.",
         {"window": window,
          "at": Arg("any", required=True,
                    help="an item's objectName or text, or a point [x, y]"),
          "button": Arg("str", choices=("left", "right", "middle"),
                        help="left (default), right or middle"),
          "count": Arg("int", min=1, max=2,
                       help="1 (default) or 2 for a double click")}),
        ("window.drag", _tool("window.drag", "call_drag"), 10.0,
         "Drags from one item or point to another {window, from, to, button?}.",
         {"window": window,
          "from": Arg("any", required=True, help="an item or a point [x, y]"),
          "to": Arg("any", required=True, help="an item or a point [x, y]"),
          "button": Arg("str", choices=("left", "right", "middle"),
                        help="left (default), right or middle")}),
        ("window.resize", _tool("window.resize", "call_resize"), 10.0,
         "Resizes a window {window, width, height}.",
         {"window": window,
          "width": Arg("int", required=True, min=1, max=10000, help="pixels"),
          "height": Arg("int", required=True, min=1, max=10000, help="pixels")}),
        ("window.set", _tool("window.set", "call_set"), 10.0,
         "Sets a combo box, spin box, slider or tab bar {window, item, value}.",
         {"window": window,
          "item": Arg("str", required=True, help="its objectName"),
          "value": Arg("any", required=True,
                       help="an entry's text or index, or a number")}),
    )  # fmt: skip
    for name, fn, timeout_s, summary, args in calls:
        register(
            name,
            _w_guard(fn),
            main_thread=True,
            timeout_s=timeout_s,
            summary=summary,
            args=args,
        )


def _named(fn: Callable[..., Any], name: str) -> Callable[..., Any]:
    """`fn` under the name Python's call function had (the main-thread
    check's message names it)."""

    def run(args: dict | None) -> Any:  # noqa: ANN401
        return fn(args)

    run.__name__ = name
    return run


# ---- Input listener (screen 25) ------------------------------------------------------

# The relay of each live Rust `InputListenerModel`, by the model's address (tests
# read it).
_listener_relays: dict[int, _ListenerRelay] = {}


def plain_events(events: list) -> list[dict]:
    """Recorded events as plain maps (what the Rust listener emits): `deviceGuid`,
    `eventType` (the input type's name) and `identifier` (a list: a key's scan code and
    extended flag, or the input's number)."""
    from gremlin.types import InputType

    out = []
    for event in events:
        ident = event.identifier
        out.append(
            {
                "deviceGuid": str(event.device_guid),
                "eventType": InputType.to_string(event.event_type),
                "identifier": [int(i) for i in ident]
                if isinstance(ident, tuple)
                # A mouse button is a MouseButton member: its number.
                else [int(getattr(ident, "value", ident))],
            }
        )
    return out


class _ListenerRelay(QtCore.QObject):
    """The program's side of one Rust `InputListenerModel` (a child of it): connects
    to the event signals while it listens, applies the filters that need the program
    (events the program made, its own outputs, a stick's noise, the 1 s Esc timer, the
    shared mouse hook, input highlighting) and forwards each event that passed to the
    model's `heard` on the Qt thread. The signals reach it queued from the input
    thread, as they reached Python's `InputListenerModel` (the relay is a QObject of
    the main thread). The rules are Rust's (native/crates/ui input_listener.rs)."""

    def __init__(self, address: int) -> None:
        import shiboken6

        from gremlin.ui import util

        super().__init__()
        self._address = address
        self._types: list = []
        # Esc held 1 s cancels listening (a main-thread timer: it touches Qt signals and
        # the mouse hook).
        self._abort_timer: Any = None
        # Whether this listener holds the shared mouse hook.
        self._mouse_hooked = False
        # Whether its signals are connected (listening right now).
        self._listening = False
        # Its name in the input highlighting holds (03 S114, 09 S33).
        self._highlight_holder = f"listen-{next(util._holder_ids)}"
        # The wrapper of the model stays as long as the relay: when a wrapper goes,
        # PySide6 marks the wrappers of its children gone too.
        self._model: QtCore.QObject = shiboken6.wrapInstance(  # type: ignore[assignment]
            address, QtCore.QObject
        )
        self.setParent(self._model)
        _listener_relays[address] = self
        self.destroyed.connect(lambda *_: _listener_relays.pop(address, None))

    # -- what the Rust model asks of the program ------------------------------------

    def set_event_types(self, names: list[str]) -> None:
        from gremlin.types import InputType

        self._types = [InputType.to_enum(n) for n in names]

    def hold(self) -> None:
        from gremlin import shared_state

        shared_state.hold_input_highlighting(self._highlight_holder)

    def release(self) -> None:
        from gremlin import shared_state
        from gremlin.ui import util

        shared_state.release_input_highlighting(
            self._highlight_holder, util.LISTEN_RELEASE_DELAY
        )

    def connect_listeners(self) -> None:
        from gremlin import event_handler, windows_event_hook
        from gremlin.types import InputType

        # Start listening to user inputs.
        event_listener = event_handler.EventListener()
        self._listening = True
        # Keyboard events are always listened to in order to catch the ESC key to abort
        # input listening.
        event_listener.keyboard_event.connect(self._kb_event_cb)
        if (
            InputType.JoystickAxis in self._types
            or InputType.JoystickButton in self._types
            or InputType.JoystickHat in self._types
        ):
            event_listener.joystick_event.connect(self._joy_event_cb)
        if InputType.Mouse in self._types:
            windows_event_hook.MouseHook().acquire()
            self._mouse_hooked = True
            event_listener.mouse_event.connect(self._mouse_event_cb)

    def disconnect_listeners(self) -> None:
        from gremlin import event_handler, windows_event_hook
        from gremlin.types import InputType

        if not self._listening:
            return
        self._listening = False
        event_listener = event_handler.EventListener()
        event_listener.keyboard_event.disconnect(self._kb_event_cb)
        if (
            InputType.JoystickAxis in self._types
            or InputType.JoystickButton in self._types
            or InputType.JoystickHat in self._types
        ):
            try:
                event_listener.joystick_event.disconnect(self._joy_event_cb)
            except RuntimeError:
                pass
        if InputType.Mouse in self._types:
            try:
                event_listener.mouse_event.disconnect(self._mouse_event_cb)
            except RuntimeError:
                pass

        # Let go of the shared mouse hook; macro Record may still use it.
        if self._mouse_hooked:
            self._mouse_hooked = False
            windows_event_hook.MouseHook().release()

    def cancel_abort(self) -> None:
        if self._abort_timer is not None:
            self._abort_timer.cancel()
            self._abort_timer = None

    def _abort_listening(self) -> None:
        """The Esc timer ran out: stops all listening activities."""
        import shiboken6

        self._abort_timer = None
        if not shiboken6.isValid(self):
            # The model went with its page first; its connections went with it.
            return
        self.disconnect_listeners()
        self._send("aborted", None)

    # -- events -------------------------------------------------------------------

    def _send(
        self,
        kind: str,
        event: Any,  # noqa: ANN401
        pressed: bool = False,
        esc: bool = False,
    ) -> None:
        """Passes what the rules need of an event to the model, now (Qt thread)."""
        import json

        import shiboken6

        from gremlin.types import InputType

        if not shiboken6.isValid(self):
            return
        spec: dict[str, Any] = {"p": pressed, "esc": esc}
        if event is not None:
            ident = event.identifier
            spec.update(
                g=str(event.device_guid),
                t=InputType.to_string(event.event_type),
                id=[int(i) for i in ident]
                if isinstance(ident, tuple)
                else [int(getattr(ident, "value", ident))],
            )
        rust_ui.load().logical_invoke(self._address, "heard", [kind, json.dumps(spec)])

    @QtCore.Slot(object)
    def _joy_event_cb(self, event: Any) -> None:  # noqa: ANN401
        """Processes a joystick event."""
        import dill
        from gremlin import device_helpers, shared_state
        from gremlin.types import HatDirection, InputType
        from gremlin.ui import util

        # Ignore events from non-physical devices and ones the program made (macro
        # steps, refresh axes, Hat as Buttons: GL-244).
        if getattr(event, "synthetic", False):
            return
        if event.device_guid in (dill.UUID_LogicalDevice, dill.UUID_Virtual):
            return

        # Only react to events we're interested in.
        if event.event_type not in self._types:
            return

        # Nor the program's own outputs: while a profile runs, a press comes back from
        # vJoy or the Xbox pad too (02 S63, G22).
        if util._is_output_device(event.device_guid):
            return

        # Ensure input highlighting is turned off, even if input request dialogs are
        # spawned in quick succession.
        shared_state.hold_input_highlighting(self._highlight_holder)

        match event.event_type:
            case InputType.JoystickButton:
                self._send("button", event, pressed=bool(event.is_pressed))
            case InputType.JoystickAxis:
                if device_helpers.JoystickInputSignificant().should_process(event):
                    self._send("single", event)
            case InputType.JoystickHat:
                if event.value != HatDirection.Center:
                    self._send("single", event)

    @QtCore.Slot(object)
    def _kb_event_cb(self, event: Any) -> None:  # noqa: ANN401
        """Processes a keyboard event."""
        from gremlin import keyboard, threads

        # Special handling for the ESC key, to abort listening if it is held.
        is_esc = keyboard.key_from_code(*event.identifier) == keyboard.key_from_name(
            "esc"
        )
        if is_esc:
            # Only a 1 s hold cancels; letting go sooner is no cancel, also when keys
            # are not being listened for (decision D-02-Q9).
            if event.is_pressed:
                if self._abort_timer is None or not self._abort_timer.is_alive():
                    self._abort_timer = threads.main_timer(
                        "input listening abort", 1.0, self._abort_listening
                    )
            else:
                self.cancel_abort()
        self._send("key", event, pressed=bool(event.is_pressed), esc=is_esc)

    @QtCore.Slot(object)
    def _mouse_event_cb(self, event: Any) -> None:  # noqa: ANN401
        """Processes a mouse event."""
        from gremlin.types import MouseButton

        # Only react to events we're interested in.
        if event.event_type not in self._types:
            return
        if event.identifier in [MouseButton.WheelUp, MouseButton.WheelDown]:
            self._send("single", event)
        else:
            self._send("button", event, pressed=bool(event.is_pressed))


@_default_install
def install_input_listener() -> None:
    """Gives the Rust `InputListenerModel` (`InputListener.qml`, the Keyboard page's Add
    Key, Search's Listen) the factory for its Python side. The app does it at start-up,
    before any QML loads; installing again replaces the first."""
    rust_ui.load().set_input_listener_backend(_ListenerRelay)


def listener_relay_of(model: QtCore.QObject) -> _ListenerRelay | None:
    """The relay of a Rust `InputListenerModel` (tests feed events through it)."""
    import shiboken6

    return _listener_relays.get(int(shiboken6.getCppPointer(model)[0]))
