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

def update_reset_install() -> None: ...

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

# ---- H7: Options window list models -----------------------------------------

class OptionsWindowBackend:
    """The object set_options_window_backend takes
    (gremlin.ui.option.OptionsWindowBackend). A key is (section, group, name)."""

    def sections(
        self,
    ) -> list[tuple[str, list[tuple[str, list[tuple[str, str, str]]]] | None]]:
        """(section name, display groups (title, keys) or None) per section."""
    def group_rows(
        self, section: str, groups: list[tuple[str, list[tuple[str, str, str]]]] | None
    ) -> list[tuple[str, list[tuple[str, str, str]] | None, str]]:
        """(heading, keys or None, stored group name) per group."""
    def entry_keys(
        self, section: str, group: str, keys: list[tuple[str, str, str]] | None
    ) -> list[tuple[str, str, str]]: ...
    def entry_value(self, key: tuple[str, str, str], role: str) -> object:
        """One role ("data_type", "value", "description", "properties", "name",
        "enabled") of one setting."""
    def entry_description(self, key: tuple[str, str, str]) -> str: ...
    def full_title(self, key: tuple[str, str, str]) -> str: ...
    def search_text(self, text: str) -> str: ...
    def set_entry(self, key: tuple[str, str, str], value: object) -> bool: ...
    def depends_on(
        self, key: tuple[str, str, str], changed: tuple[str, str, str]
    ) -> bool: ...
    def action_priorities(self) -> list[tuple[str, bool]]: ...
    def set_action_priorities(self, rows: list[tuple[str, bool]]) -> None: ...
    def auto_loading(self) -> list[tuple[str, str, bool]]: ...
    def set_auto_loading(self, rows: list[tuple[str, str, bool]]) -> None: ...
    def voices(self) -> list[str]: ...
    def saved_voice(self) -> str: ...
    def set_voice(self, name: str) -> None: ...
    def processes(self) -> list[str]: ...

def set_options_window_backend(backend: OptionsWindowBackend) -> None:
    """Installs the Python side of the Options window's list models (01);
    replaces an earlier one. A method that raises is logged and reads as
    nothing there."""

def new_config_section_model() -> int:
    """A new parentless ConfigSectionModel; its QObject* address."""

def new_config_group_model(
    section: str, groups: list[tuple[str, list[tuple[str, str, str]]]] | None = None
) -> int:
    """A new parentless ConfigGroupModel; its QObject* address."""

def new_config_entry_model(
    section: str, group: str, keys: list[tuple[str, str, str]] | None = None
) -> int:
    """A new parentless ConfigEntryModel; its QObject* address."""

def new_action_sequence_ordering() -> int:
    """A new parentless ActionSequenceOrdering; its QObject* address."""

def new_profile_auto_loading_model() -> int:
    """A new parentless ProfileAutoLoadingModel; its QObject* address."""

def new_tts_voice_selection_model() -> int:
    """A new parentless TTSVoiceSelectionModel; its QObject* address."""

def new_process_list_model() -> int:
    """A new parentless ProcessListModel; its QObject* address."""

# ---- H8: Tools > Drivers ----------------------------------------------------------

class DriversBackend:
    """The object set_drivers_backend takes
    (gremlin.ui.rust_install._DriversBackend)."""

    def installed_versions(self) -> list[tuple[str, str]]:
        """(key, installed version or "") per driver the window lists."""
    def app_dir(self) -> str | None: ...
    def temp_dir(self) -> str: ...
    def lost_path(self) -> str: ...
    def vjoy_devices(self) -> list[tuple[int, list[str], int, int]]:
        """(id, axes, buttons, hats) per device; raises when vJoyConfig cannot
        be read. Called on a worker."""
    def busy_ids(self) -> list[int]: ...
    def launch(self, file: str, params: str) -> object:
        """Starts the helper elevated; raises a class named Refused when the
        administrator prompt is declined. The process may have running() and
        close()."""
    def restart(self) -> None: ...

def set_drivers_backend(backend: DriversBackend) -> None:
    """Installs the Python side of the Drivers window (06 S185); replaces an
    earlier one. A reader that raises is logged and reads as nothing there."""

def driver_installed_version(key: str) -> str:
    """The installed version of "vjoy", "vigembus" or "hidhide" ("" when not
    installed), read by gremlin_helper::drivers."""

def emit_log(target: str, level: str, message: str, from_thread: bool) -> None:
    """Test seam: one record through the Rust log macros (level: error, warn,
    info, debug, trace), optionally from another thread joined under the GIL."""

def set_drivers_test_hooks(poll_ms: int, inline_reads: bool) -> None:
    """Test hook: the Drivers window's poll interval (ms) and whether its
    vJoyConfig reads run on the Qt thread instead of a worker."""

# ---- H9: Tools > Device Setup > HidHide -------------------------------------------

class HidHideBackend:
    """The object set_hidhide_backend takes (gremlin.ui.rust_install._HidHideBackend):
    one Python call per method of HidHideBackend in native/crates/ui hidhide_window.rs
    (the saved setup, the driver client, devices and pictures, programs, the Input
    Tester, the window layout, the OS). Each keeps the try/except and log line the
    old model had around the call."""

def set_hidhide_backend(backend: HidHideBackend) -> None:
    """Installs the Python side of the HidHide window; replaces an earlier one."""

def hidhide_devices_changed() -> None:
    """Python's device_change_event: every HidHide window lists the devices again."""

def hidhide_result_changed() -> None:
    """The Input Tester's result watcher fired: the HidHide windows that watch it
    read the result again."""
# ---- H12: Tools > History ---------------------------------------------------------

class HistoryBackend:
    """The object set_history_backend takes
    (gremlin.ui.rust_install._HistoryBackend)."""

    def read(self, replace: bool) -> None:
        """Reads History again; `replace` forgets the entries read before."""
    def tags(self) -> list[tuple[str, str]]:
        """(entry id, tag) of each restored entry."""
    def visible(self, filter: str, search: str) -> list[tuple[str, bool]]:
        """(id, is a "History cleared" entry) of the entries that show, newest
        first, restores left out."""
    def grouping(self, ids: list[str]) -> list[tuple[str, str]]:
        """(thing, day) of each id."""
    def text(self, id: str, name: str) -> str:
        """"when", "areaName", "title", "day", "time" or "effect" of an entry."""
    def normalise_filter(self, text: str) -> str: ...
    def detail(self, id: str, tag: str | None) -> tuple[str, str, str]:
        """(details JSON, diffRows JSON, diffBlocks JSON)."""
    def restore(self, id: str, which: str, outside: bool) -> tuple[str, bool]:
        """(result JSON, ok)."""
    def summary(self) -> str: ...
    def clear_all(self) -> str: ...

def set_history_backend(backend: HistoryBackend) -> None:
    """Installs the Python side of the History window (08 S12); replaces an
    earlier one. A call that raises is logged and reads as nothing."""

def history_written() -> None:
    """The History writer wrote an entry (any thread): every live HistoryModel
    reads again once 300 ms pass without another write."""

# ---- H17: the vJoy Viewer ---------------------------------------------------------

class ViewerBackend:
    """The object set_viewer_backend takes
    (gremlin.ui.rust_install._ViewerBackend)."""

    def device_rows(self) -> list[tuple[str, str, str, str, bool]]:
        """(guid, shown name, raw module name, pair label, destination empty) of each
        source module with vJoy wires, in the order found."""
    def mapped_rows(
        self, guid: str, device_name: str, kind: str
    ) -> list[tuple[int, str, int, int, str, str, bool]]:
        """(identifier, label, vJoy id, vJoy input, vJoy label, vJoy guid, claimed) of
        the
        wired axes ("axis") or buttons ("button") of a source module."""
    def hardware_key(self, guid: str) -> str | None: ...
    def watched_vjoy(self, guid: str) -> list[tuple[str, int]]:
        """(guid key, vJoy id) of the vJoy devices the source's wires send to."""
    def gremlin_running(self) -> bool: ...
    def vjoy_state(self, vjoy_id: int) -> list[tuple[str, int, float]]:
        """("axis" or "button", number, value) of the claimed outputs."""
    def viewer_device_rows(self) -> list[tuple[str, str, str, bool]]:
        """(guid, name, pair label, wired) of each Device Mapping Editor device."""
    def plugged_in(self, guid: str, name: str) -> bool: ...
    def read_device(
        self, owner: int, guid: str
    ) -> tuple[list[int], int, int, int] | None:
        """(axis numbers, axis count, button count, hat count), or None."""
    def forget_owners(self, owners: list[int]) -> None:
        """The claimed lists that were dropped: forget what they kept."""
    def claim_rows(
        self, owner: int, device_name: str, guid: str
    ) -> list[tuple[str, int, str]] | None:
        """(kind, number, shown name) of each claimed input; None without a file."""
    def description(
        self, owner: int, guid: str, kind: str, hw_id: int, mode: str
    ) -> str: ...
    def live_device(
        self, guid: str, incoming: str
    ) -> tuple[int, list[int], list[tuple[int, int]], int, int, str] | None:
        """(axis count, axis numbers, lookup pairs, buttons, hats, UUID), or None."""
    def resolve_vjoy(self, device_name: str, guid: str) -> int: ...
    def vjoy_held(self, vjoy_id: int) -> bool: ...
    def vjoy_hat_state(
        self, vjoy_id: int
    ) -> list[tuple[str, int, float, int, int, bool]]:
        """(kind, number, value, hat x, hat y, present) of the vJoy output module."""
    def runtime_active(self) -> bool: ...
    def assert_main(self, what: str) -> str | None:
        """`threads.assert_main(what)`: what it raised, else None."""

def set_viewer_backend(backend: ViewerBackend) -> None:
    """Installs the Python side of the vJoy Viewer (03 S122); replaces an earlier one. A
    call that raises is logged and reads as nothing."""

def viewer_notice(kind: int) -> None:
    """The models' notices: 0 bindingsChanged, 1 configChanged, 2 deviceNamesChanged, 3
    a
    device change, 4 logicalDeviceModified, 5 profileChanged, 6 inputItemChanged. Each
    model's slot runs at once on the Qt
    thread, queued from another thread."""

def viewer_event(
    device_key: str,
    kind: str,
    identifier: int | None,
    value: float | None,
    pressed: bool | None,
    hat: str,
    hat_a: float,
    hat_b: float,
    queued: bool = False,
) -> None:
    """One input module event for every live PairLiveThrottle (any thread). `queued` is
    Python's queued connection (the input thread is not inline)."""


def viewer_live_event(
    device_key: str,
    device_uuid: str,
    kind: str,
    identifier: int | None,
    number_kind: str,
    number: float,
    number_error: str,
    value: float | None,
    pressed: bool,
    hat_x: int,
    hat_y: int,
    queued: bool = False,
) -> None:
    """One input module event for every live DeviceLiveState (any thread)."""

def viewer_run_changed(queued: bool = False) -> None:
    """A Run started or stopped: every live DeviceLiveState asks if it is locked."""
