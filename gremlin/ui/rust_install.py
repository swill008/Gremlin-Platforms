# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""Feeds the Rust UI module's models (Rust port stage H): the What's New
model, the Xbox Setup backend, the Options rows' backend, the Calibration
window's backend, the Reset Devices window's backend, the Drivers window's
backend, the HidHide window's backend, the History window's backend, the
vJoy Viewer's backend and the Update model.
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
    signal.logicalDeviceModified.connect(lambda *a: module.viewer_notice(4))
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
