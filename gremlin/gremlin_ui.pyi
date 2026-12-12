# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""Typed interface of the Rust UI module gremlin/gremlin_ui.pyd
(native/crates/ui/src/python.rs; built by tools/build_ui.py, loaded through
gremlin/rust_ui.py). Pointers cross as integers."""

from collections.abc import Callable

def rust_qt() -> tuple[str, str, str]:
    """(built, running, Qt6Core.dll path) of the Qt the module is bound to."""

def check_qt(pyside_version: str, pyside_qtcore_path: str) -> None:
    """The start-up guard; RuntimeError unless PySide6 and the module run one Qt."""

def init_qml() -> None:
    """Registers the QML module Gremlin.Backend."""

def qml_uri() -> str: ...

def set_context_property(engine: int, name: str, object: int) -> bool:
    """engine.rootContext().setContextProperty(name, object); False if
    engine is not a QQmlEngine."""

def new_whats_new_model(current: str, last_run: str, notes_dir: str) -> int:
    """A new parentless WhatsNewModel (01 S183); its QObject* address."""

class UpdateBackend:
    """The object set_update_backend takes (gremlin.ui.update_model.UpdateBackend;
    native/crates/ui/src/update.rs)."""

    def running_version(self) -> str: ...
    def install_kind(self) -> str:
        """"installed", "portable" or "source"."""
    def updates_dir(self) -> str: ...
    def offline(self) -> bool: ...
    def check_for_updates(self) -> bool: ...
    def feed_url(self) -> str: ...
    def skipped_version(self) -> str: ...
    def set_skipped_version(self, version: str) -> None: ...
    def last_run_version(self) -> str: ...
    def set_last_run_version(self, version: str) -> None: ...
    def pending(self) -> tuple[str, str]: ...
    def set_pending(self, version: str, setup: str) -> None: ...
    def save_now(self) -> None: ...
    def fetch(self, url: str, timeout_ms: int) -> bytes:
        """The reply's bytes; raises with the transport's words."""
    def download(
        self,
        url: str,
        part: str,
        stall_ms: int,
        progress: Callable[[int], None],
        cancelled: Callable[[], bool],
    ) -> tuple[str, str]:
        """("finished" | "cancelled" | "write" | "network", text)."""
    def start_detached(self, program: str, args: list[str], cwd: str) -> bool: ...
    def open_url(self, url: str) -> None: ...

def set_update_backend(backend: UpdateBackend) -> None:
    """Installs Python's side of the Update window; replaces an earlier one."""

def new_update_model() -> int:
    """A new parentless UpdateModel (01 S115-S118), the context property
    `updater`; its QObject* address. Install the backend first."""

def update_start_pending_install() -> bool:
    """Starts the verified installer after the program shut down; False when
    none is to start."""

def set_xbox_backend(
    pad_count: Callable[[], int],
    set_pad_count: Callable[[int], None],
    bindings_on_pads: Callable[[list[int]], list[str]],
) -> None:
    """Installs the output module's side of Xbox Setup (06); replaces an
    earlier one. A callable that raises is logged and reads as no change."""

def xbox_pads_changed() -> None:
    """The signal hub's xboxPadsChanged: every live XboxSetupModel re-reads
    the pad count and emits padCountChanged."""

class OptionBackend:
    """The object set_option_backend takes (gremlin.ui.rust_install._OptionBackend)."""

    def ui_scale(self) -> int: ...
    def set_ui_scale(self, value: int) -> None: ...
    def windows_scaling_active(self) -> bool: ...
    def windows_scale_disabled(self) -> bool: ...
    def set_windows_scale_disabled(self, value: bool) -> None: ...
    def highlight_speed(self) -> str: ...
    def set_highlight_speed(self, value: str) -> None: ...
    def log_level(self) -> str: ...
    def set_log_level(self, value: str) -> None: ...

def set_option_backend(backend: OptionBackend) -> None:
    """Installs the Python side of the Options window's small setting rows
    (UiScaleModel, WindowsScaleModel, HighlightSpeedModel, LogLevelModel);
    replaces an earlier one. A method that raises is logged and reads as the
    setting's default."""

def options_changed() -> None:
    """Python changed an option elsewhere: every live option model re-reads
    its setting and emits its changed signal."""

def available_versions(notes_dir: str) -> list[str]:
    """Every version with a notes file, newest first."""

def notes_html(entries: list[tuple[str, str]]) -> str:
    """Release notes (version, body) as HTML (01 S133); "" when none has a
    What's new part."""

class CalibrationBackend:
    """The object set_calibration_backend takes
    (gremlin.ui.rust_install._CalibrationBackend)."""

    def modules(self) -> list[tuple[str, str, str, str, str, bool]]:
        """(name, slug, key, guid, path, rebind) per connected stick."""
    def device_id_key(self, name: str, guid: str) -> str: ...
    def open(self, slug: str) -> tuple[str, list[tuple[int, str]]] | None:
        """(guid, [(axis id, label)]) or None."""
    def claimed_axes(self, slug: str) -> list[int] | None: ...
    def saved_curve(
        self, slug: str, guid: str, axis_id: int
    ) -> tuple[int, int, int, int, bool]: ...
    def write_axes(
        self, slug: str, axes: list[tuple[int, int, int, int, int, bool]]
    ) -> bool: ...
    def reload_calibration(self, guid: str, axis_id: int) -> None: ...
    def module_file_path(self, slug: str) -> str: ...
    def log(self, message: str) -> None: ...

def set_calibration_backend(backend: CalibrationBackend) -> None:
    """Installs the module files' side of the Calibration window (03);
    replaces an earlier one. A method that raises is logged and reads as
    nothing there."""

def calibration_axis_event(device_guid: str, axis_id: int, raw: int) -> None:
    """A hardware axis value: every live AxisCalibration of that stick shows
    it and, while capturing, takes the new limits."""

def calibration_devices_changed() -> None:
    """The signal hub's device change: the stick lists list again, and an
    AxisCalibration waiting for an unplugged stick reads it."""

class ResetDevicesBackend:
    """The object set_reset_devices_backend takes
    (gremlin.ui.rust_install._ResetDevicesBackend). A device is (usb id, hid
    ids, name, Windows name, vid, pid, hidden, in the profile)."""

    def list_devices(
        self, hidden: list[str], names: dict[str, str]
    ) -> list[tuple[str, list[str], str, str, int, int, bool, bool]]: ...
    def running_games(self, games: list[str]) -> list[str]: ...
    def reset(
        self, devices: list[tuple[str, list[str], str, str, int, int, bool, bool]]
    ) -> list[tuple[str, str, str, float | None]]:
        """(usb id, text, outcome, back after seconds or None) per device;
        blocks, so the Rust model calls it on a worker."""
    def report_back(
        self, device: tuple[str, list[str], str, str, int, int, bool, bool]
    ) -> None: ...

def set_reset_devices_backend(backend: ResetDevicesBackend) -> None:
    """Installs the device work behind the Reset Devices window (02);
    replaces an earlier one. list_devices and running_games that raise are
    logged and read as not readable; a raising reset shows as `failed: ...`
    on every device."""

def reset_devices_changed() -> None:
    """The signal hub's device change: every open Reset Devices window lists
    the devices again."""
