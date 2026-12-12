# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""Feeds the Rust UI module's models (Rust port stage H): the What's New
model, the Xbox Setup backend, the Options rows' backend, the Calibration
window's backend, the Reset Devices window's backend, the Drivers window's
backend, the HidHide window's backend, the History window's backend and the
Update model.
UI code: it reads the option modules.
The loader itself is gremlin/rust_ui.py (core)."""

from __future__ import annotations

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
