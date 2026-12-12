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
        from gremlin.ui.hardware_profile import HardwareProfile

        self._hw = HardwareProfile()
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
        self._hw.setDeviceGuid(guid)
        return self._hw.profilePhotoUrl(name)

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
