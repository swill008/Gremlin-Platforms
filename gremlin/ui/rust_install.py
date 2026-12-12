# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""Feeds the Rust UI module's models (Rust port stage H): the What's New
model, the Xbox Setup backend, the Options rows' backend, the Calibration
window's backend, the Reset Devices window's backend, the Drivers window's
backend, the HidHide window's backend, the History window's backend, the
Device Mapping Editor's backend and the Update model.
UI code: it reads the option modules.
The loader itself is gremlin/rust_ui.py (core)."""

from __future__ import annotations

import typing

from PySide6 import QtCore

from gremlin import rust_ui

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
        return kind, json.dumps(value)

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
    module.set_hardware_backend(_HardwareBackend())
    global _device_map_hooked
    if not _device_map_hooked:
        signal.bindingsChanged.connect(module.mapped_bindings_changed)
        signal.configChanged.connect(module.options_config_changed)
        signal.bindingsChanged.connect(module.hardware_bindings_changed)
        _device_map_hooked = True


class _HardwareBackend:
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
    def show_folder(folder_url: str) -> None:
        from PySide6 import QtGui

        QtGui.QDesktopServices.openUrl(QtCore.QUrl(folder_url))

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

    # --- the Device Pack slots, forwarded to Python until H23B ---

    @staticmethod
    def new_pack_slots(device_guid: object, done: object, changed: object) -> object:
        """hardware_profile.PackSlots for one Rust HardwareProfile: its id
        now, the export worker's result (queued to the model) and
        packExportingChanged at once."""
        from gremlin.ui import hardware_profile

        return hardware_profile.PackSlots(device_guid, done, changed)  # type: ignore[arg-type]

    @staticmethod
    def pack_call(slots: object, name: str, args: str) -> str:
        """slots.<name>(*args) with the JSON args; the result as JSON."""
        import json

        return json.dumps(getattr(slots, name)(*json.loads(args)))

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

        image = _HardwareBackend._image(raw)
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

        image = _HardwareBackend._image(raw)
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

        return hardware_profile.png_bytes(_HardwareBackend._image(raw))  # type: ignore[arg-type]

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
    def with_key(on_black: str, on_white: str, key: str) -> bytes | None:
        from pathlib import Path

        from gremlin.ui import device_photo

        return device_photo._with_key(Path(on_black), Path(on_white), key)


def new_device_photo_maker(parent: QtCore.QObject | None = None) -> QtCore.QObject:
    """The Rust DevicePhotoMaker (07 S157), following signal.moduleFilesChanged
    (a Qt connection: it ends with the maker). The program's context property
    devicePhotoMaker; tests make their own."""
    import shiboken6

    from gremlin.signal import signal

    module = rust_ui.load()
    module.set_photo_backend(_PhotoBackend())
    maker = typing.cast(
        QtCore.QObject,
        shiboken6.wrapInstance(module.new_device_photo_maker(), QtCore.QObject),
    )
    if parent is not None:
        maker.setParent(parent)
    QtCore.QObject.connect(
        signal, QtCore.SIGNAL("moduleFilesChanged()"), maker, QtCore.SLOT("check_all()")
    )
    return maker


def close_device_photo_maker(maker: QtCore.QObject) -> None:
    """DevicePhotoMaker.close(): stops following module files, drops any job."""
    from gremlin.signal import signal

    QtCore.QObject.disconnect(
        signal, QtCore.SIGNAL("moduleFilesChanged()"), maker, QtCore.SLOT("check_all()")
    )
    QtCore.QMetaObject.invokeMethod(maker, "close")
