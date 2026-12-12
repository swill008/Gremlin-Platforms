# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""Feeds the Rust UI module's models (Rust port stage H): the What's New
model, the Xbox Setup backend, the Options rows' backend, the Calibration
window's backend, the Reset Devices window's backend, the Drivers window's
backend, the HidHide window's backend, the History window's backend, the
Screen Saver Mode window's backend, the Search window's backend, the Health
window's backend, the pages' edit lock, the Update model and the Device
Library model with its backend.
UI code: it reads the option modules.
The loader itself is gremlin/rust_ui.py (core)."""

from __future__ import annotations

import contextlib
import logging
import types
import uuid
import weakref
from collections.abc import Callable
from pathlib import Path
from typing import TYPE_CHECKING, Any, cast

from PySide6 import QtCore

from gremlin import rust_ui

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
            from gremlin.ui.hardware_profile import HardwareProfile

            self._hw = HardwareProfile()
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
        from gremlin.ui.util import InputListenerModel

        if self._listener is None:
            listener = InputListenerModel(self._owner)
            listener.setProperty("eventTypes", ["axis", "button", "hat", "key"])
            listener.setProperty("multipleInputs", False)
            listener.listeningTerminated.connect(self._on_listened)
            self._listener = listener
        self._listener.enabled = True  # type: ignore[attr-defined]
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
            self._listener.enabled = False  # type: ignore[attr-defined]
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
            kind = getattr(event, "event_type", None)
            ident = getattr(event, "identifier", None)
            try:
                label = common.input_to_ui_string(kind, ident)  # type: ignore[arg-type]
            except Exception:  # noqa: BLE001 - an input with no ui string
                label = str(ident)
            is_key = kind == InputType.Keyboard
            device = (
                ""
                if is_key
                else pairing.device_label(str(getattr(event, "device_guid", "") or ""))
            )
            heard.append((is_key, label, device))
        rust_ui.load().search_listened(heard)

    def _on_osc(self, address: str, _args: object = None, _peer: object = None) -> None:
        rust_ui.load().search_osc(str(address))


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


def _edit_lock_owner() -> int:
    """`Backend.instance`'s QObject* address, 0 before the backend exists."""
    import sys

    import shiboken6

    backend = sys.modules.get("gremlin.ui.backend")
    owner = getattr(getattr(backend, "Backend", None), "instance", None)
    if owner is None:
        return 0
    return int(shiboken6.getCppPointer(owner)[0])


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


def install_logical_layout() -> None:
    """Gives the Rust Logical Device page model (`LogicalLayoutModel {}` in
    LogicalPage.qml) the factory for its Python side. The app does it at
    start-up, before any QML loads; installing again replaces the first."""
    rust_ui.load().set_logical_layout_backend(_make_logical_backend)
