# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only
# TEMP (TMP-3): removed at J3 (the switch); hybrid-only, whole file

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

# J1-F: the settings owner (core::config::Config) behind gremlin.config.Configuration.
# Values cross as (kind, text) pairs; an entry is (kind, text, type name, description,
# properties as JSON text, expose, registered).
class RustConfig:
    def __init__(self, path: str) -> None: ...
    def path(self) -> str: ...
    def use_hooks(
        self,
        trace: Callable[[str, str, str, object, str], None],
        title: Callable[[str, str], str],
        recorder: Callable[[str, dict, dict, dict], None],
        writer: Callable[[str, str], None],
        on_change: Callable[[], None],
    ) -> None: ...
    def load_now(self) -> None: ...
    def take_damaged_copy(self) -> str: ...
    def register(
        self,
        section: str,
        group: str,
        name: str,
        type_name: str,
        kind: str,
        text: str,
        description: str,
        properties: str,
        expose: bool,
    ) -> None: ...
    def set(
        self, section: str, group: str, name: str, kind: str, text: str
    ) -> None: ...
    def purge_unused(self, version: str) -> None: ...
    def value(self, section: str, group: str, name: str) -> tuple[str, str]: ...
    def data_type(self, section: str, group: str, name: str) -> str: ...
    def description(self, section: str, group: str, name: str) -> str: ...
    def properties(self, section: str, group: str, name: str) -> str: ...
    def expose(self, section: str, group: str, name: str) -> bool: ...
    def exists(self, section: str, group: str, name: str) -> bool: ...
    def count(self) -> int: ...
    def sections(self, only_exposed: bool) -> list[str]: ...
    def groups(self, section: str, only_exposed: bool) -> list[str]: ...
    def entries(self, section: str, group: str, only_exposed: bool) -> list[str]: ...
    def save_now_to(self, path: str) -> str | None: ...
    def history_view(self) -> str | None: ...
    def set_history_view(self, view: str | None) -> None: ...
    def current_view(self) -> str: ...
    def view_entry(self, section: str, group: str, name: str) -> str | None: ...
    def snapshot(
        self,
    ) -> list[
        tuple[tuple[str, str, str], tuple[str, str, str, str, str, bool, bool]]
    ]: ...
    def restore(
        self,
        entries: list[
            tuple[tuple[str, str, str], tuple[str, str, str, str, str, bool, bool]]
        ],
    ) -> None: ...
    def entry_raw(
        self, section: str, group: str, name: str
    ) -> tuple[str, str, str, str, str, bool, bool] | None: ...
    def put_raw(
        self,
        section: str,
        group: str,
        name: str,
        entry: tuple[str, str, str, str, str, bool, bool],
    ) -> None: ...
    def remove_raw(self, section: str, group: str, name: str) -> None: ...

def config_settings_history_title(
    keys: list[str], title: Callable[[str, str], str]
) -> str: ...

# J1-F: the activity log owner (core::activity_log) behind gremlin.activity_log.
class RustActivityLog:
    def __init__(self) -> None: ...
    def push(
        self, action: str, window: str, function: str, path: str, result: str
    ) -> None: ...
    def clear(self) -> None: ...
    def pending(self) -> int: ...
    def write_to(self, dest: str) -> None: ...
    def start(self, dest: str) -> None: ...
    def empty(self, dest: str) -> None: ...


# J1-F: the writer of the program log files (core::log_file) behind gremlin.log_file.
class RustLogFile:
    def __init__(
        self, path: str, mode: str, max_bytes: int = 0, backups: int = 0
    ) -> None: ...
    def emit(self, text: str) -> None: ...
    def set_max_bytes(self, max_bytes: int) -> None: ...
    def close(self) -> None: ...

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

# ---- H20: Options > Scripts -------------------------------------------------------

class ScriptsBackend:
    """The object set_scripts_backend takes: the scripts of the open profile and
    their variables, a variable known by an integer handle (see
    gremlin.ui.rust_install._ScriptsBackend for every method)."""

def set_scripts_backend(backend: ScriptsBackend) -> None:
    """Installs the Python side of the Scripts page (04 S84-S89); replaces an
    earlier one. A call that raises is logged and reads as nothing."""

def scripts_changed() -> None:
    """The open profile (or its scripts) changed: every ScriptListModel shows
    the scripts again."""

def scripts_started() -> None:
    """A script finished starting (any thread): every ScriptListModel shows its
    rows again."""

def history_written() -> None:
    """The History writer wrote an entry (any thread): every live HistoryModel
    reads again once 300 ms pass without another write."""

# H24 (binding pages)
def set_edit_lock_backend(
    locked: Callable[[], bool], owner: Callable[[], int]
) -> None:
    """EditLock's Python side: editing_locked() and Backend.instance's address."""

def new_control_layout_test_model(
    backend: object, guid: str, groups: list[str], items_json: str
) -> int:
    """Test hook: a parentless ControlLayoutModel (the binding pages' base) over an
    in-memory layout store, its profile questions and pane model answered by
    backend (gremlin.ui.rust_install._LayoutProfileBackend); its QObject*
    address."""

def set_hardware_backend(factory: Callable[[], object]) -> None:
    """The Device Bindings page's Python side: a callable that returns a new
    backend (gremlin.ui.rust_install._HardwareBackend) for each
    HardwareLayoutModel."""

def set_osc_layout_backend(factory: Callable[[], object]) -> None:
    """The OSC page's Python side: a callable that returns a new backend
    (gremlin.ui.rust_install._OscLayoutBackend) for each OscLayoutModel."""

# ---- H23: Device Mapping Editor ----------------------------------------------------

class DeviceMapBackend:
    """The object set_device_map_backend takes
    (gremlin.ui.rust_install._DeviceMapBackend)."""

    def watch_bindings(self) -> None:
        """pairing.watch_bindings(): a mapped-control model was made."""
    def items_for_guid(self, guid: str) -> list[tuple[object, ...]]:
        """(input type value or None, int(input_id) or None, refs as (role, own,
        action tag, (kind, n1, n2, n3, text)), each sequence's walked
        (tag, name) or None) per input of the open profile."""
    def vjoy_guid(self, vjoy_id: int) -> str: ...
    def device_name(self, guid: str) -> str: ...
    def vjoy_module_name(self, vjoy_id: int) -> str: ...
    def vjoy_claim(self, vjoy_id: int) -> str:
        """The claim dict as JSON."""
    def gremlin_error(self, text: str) -> None:
        """Makes GremlinError(text), which logs it."""
    def read_doc(self, name: str, guid: str) -> str: ...
    def reported_ids(self, guid: str) -> tuple[list[int], list[int], list[int]]: ...
    def connected_ids(
        self, guid: str
    ) -> tuple[list[int], list[int], list[int]] | None: ...
    def osc_names(self, guid: str) -> dict[str, str]: ...
    def module_stamp(self, name: str, guid: str) -> tuple[int, int] | None: ...
    def profile_generation(self) -> int: ...
    # The settings (Python's Configuration stays the one owner); a raise goes
    # back as its GremlinError text.
    def cfg_register(
        self,
        section: str,
        group: str,
        name: str,
        type_name: str,
        initial: tuple[str, str],
        description: str,
        properties: str,
        expose: bool,
    ) -> None: ...
    def cfg_set(
        self, section: str, group: str, name: str, value: tuple[str, str]
    ) -> None: ...
    def cfg_exists(self, section: str, group: str, name: str) -> bool: ...
    def cfg_value(self, section: str, group: str, name: str) -> tuple[str, str]:
        """(data type name, the value as JSON)."""
    def cfg_data_type(self, section: str, group: str, name: str) -> str: ...
    def group_title(self, key: str) -> str: ...
    def entry_title(self, name: str) -> str: ...
    def config_changed(self) -> None:
        """signal.configChanged.emit()."""

def set_device_map_backend(backend: DeviceMapBackend) -> None:
    """Installs the Python side of the Device Mapping Editor's models; replaces
    an earlier one. A call that raises is logged and reads as nothing."""

def mapped_bindings_changed() -> None:
    """signal.bindingsChanged: every live mapped-control model reads its rows
    again, at once on the Qt thread."""

def options_config_changed() -> None:
    """signal.configChanged: every live DeviceMapOptions runs _on_config at once."""

def set_hardware_profile_backend(backend: object) -> None:
    """Installs the Python side of the Rust HardwareProfile
    (gremlin.ui.rust_install._ProfileHardwareBackend: the module store and what the
    model reads besides it); replaces an earlier one."""

def new_hardware_profile() -> int:
    """A new Rust HardwareProfile (not a QML type until the H23 switch), as an
    address for shiboken6.wrapInstance; the caller owns it."""

def hardware_bindings_changed() -> None:
    """signal.bindingsChanged: every HardwareProfile restarts its labels timer."""

def hardware_clipboard_changed() -> None:
    """The clipboard changed: every HardwareProfile counts it (clipboardSerial)
    and sends clipboardChanged, at once, in the order they were made."""

def set_photo_backend(backend: object) -> None:
    """Installs the Python side of the Rust DevicePhotoMaker
    (gremlin.ui.rust_install._PhotoBackend)."""

def new_device_photo_maker() -> int:
    """A new Rust DevicePhotoMaker as an address for shiboken6.wrapInstance;
    the caller owns it."""

def device_photo_want(name: str, guid: str) -> bool:
    """device_photo.want: the running Rust maker's request; False without one."""

# ---- H14: Tools > Device Library ---------------------------------------------------

class DeviceLibraryBackend:
    """The object new_device_library_model takes
    (gremlin.ui.rust_install._DeviceLibraryBackend): one Python call per owner
    method the Rust model calls (native/crates/ui device_library_ops.rs Backend),
    with JSON-like arguments and values; a raise is logged by the Rust side."""

def new_device_library_model(backend: DeviceLibraryBackend) -> int:
    """A new parentless DeviceLibraryModel (`deviceLibrary` in QML) over backend;
    its QObject* address (wrap it with shiboken6.wrapInstance)."""

def device_library_history_cleared() -> None:
    """History's Clear: every Device Library model's Undo steps empty (Python
    then sends each model's stepsChanged)."""

def device_library_use_virtual_clock(on: bool) -> None:
    """Test hook: the Device Library models' timers wait on a virtual clock from
    now on (on), or on real time again."""

def device_library_step_clock(ms: int) -> bool:
    """Test hook: moves the virtual clock on by ms; False when none is in use."""

# ---- H10: the Search window ---------------------------------------------------------

class SearchBackend:
    """The object set_search_backend takes (gremlin.ui.rust_install._SearchBackend)."""

    def rows_json(self, known: int) -> tuple[int, str | None]:
        """(snapshot number, the rows as JSON with a `_handle` each); no JSON
        when the number is `known`."""
    def status_json(self) -> str | None: ...
    def input_label(self, input_type: int, input_id: str) -> str: ...
    def device_label(self, guid: str) -> str: ...
    def load_state(self) -> str: ...
    def save_state(self, state: str) -> None: ...
    def set_clipboard(self, text: str) -> None: ...
    def plugged(self, guid: str, name: str) -> bool: ...
    def device_name(self, guid: str) -> str | None: ...
    def parent_modes(self, mode: str) -> list[str]: ...
    def describe(self, handle: int) -> str: ...
    def remove_binding(self, handle: int) -> str | None:
        """None when done, else why not ("" for no reason of its own)."""
    def change_vjoy_target(
        self, handle: int, vjoy_id: int, kind: str, control: int
    ) -> str | None: ...
    def can_undo(self) -> bool: ...
    def undo(self) -> tuple[str, str]:
        """(done | nothing | ended | refused, why)."""
    def rebuild_open(self) -> None: ...
    def follow(self) -> None: ...
    def listen_start(self) -> bool: ...
    def listen_stop(self, unhook_osc: bool) -> None: ...

def set_search_backend(backend: SearchBackend) -> None:
    """Installs the Python side of the Search window (01 S157-S170, S195);
    replaces an earlier one. A call that raises is logged and reads as nothing."""

def search_index_changed() -> None:
    """The search index changed (any thread): every live SearchModel searches
    again."""

def search_notice() -> None:
    """A profile, binding, action or mode notice: the open profile is indexed
    again once 300 ms pass without another."""

def search_listened(inputs: list[tuple[bool, str, str]]) -> None:
    """Listen's input listener ended: (is a key, the input's text, the
    device's label) of what was heard; empty when cancelled."""

def search_osc(address: str) -> None:
    """An OSC message came in while Listen waited."""

# ---- H11: the Health window ---------------------------------------------------------

class HealthBackend:
    """The object set_health_backend takes (gremlin.ui.rust_install._HealthBackend)."""

    def rows_json(self, known: int) -> tuple[int, str | None]:
        """(snapshot number, the rows as JSON with a `_handle` each); no JSON
        when the number is `known`."""
    def findings_json(self, handles: list[int]) -> str:
        """A list of {check, why, fix} per row."""
    def counts_json(self, handles: list[int]) -> str | None: ...
    def set_clipboard(self, text: str) -> None: ...
    def device_name(self, guid: str) -> str | None: ...
    def describe(self, handle: int) -> str: ...
    def remove_binding(self, handle: int) -> str | None:
        """None when done, else why not ("" for no reason of its own)."""
    def change_vjoy_target(
        self, handle: int, vjoy_id: int, kind: str, control: int
    ) -> str | None: ...
    def finish_edits(self) -> None:
        """What was done becomes one Undo entry."""
    def can_undo(self) -> bool: ...
    def undo(self) -> tuple[str, str]:
        """(done | nothing | ended | refused, why)."""
    def rebuild_open(self) -> None: ...
    def follow(self) -> None: ...
    def unfollow(self) -> None: ...

def set_health_backend(backend: HealthBackend) -> None:
    """Installs the Python side of the Health window (01 S197); replaces an
    earlier one. A call that raises is logged and reads as nothing."""

def health_changed() -> None:
    """Health's results changed (any thread): every open HealthModel shows
    them again."""

def health_notice() -> None:
    """A profile, binding, action or mode notice: the open profile is indexed
    again once 300 ms pass without another."""
# ---- H18: Tools > Mapping > Auto Mapping Tool ------------------------------------

class AutoMappingToolBackend:
    """The object set_auto_mapping_tool_backend takes
    (gremlin.ui.rust_install._AutoMappingToolBackend). Each list is rows of
    (name, slug, guid or None, vJoy id or None)."""

    def input_modules(self) -> list[tuple[str, str, str | None, int | None]]: ...
    def output_modules(self) -> list[tuple[str, str, str | None, int | None]]: ...

def set_auto_mapping_tool_backend(backend: AutoMappingToolBackend) -> None:
    """Installs the Python side of the Auto Mapping Tool's two lists (08 S90);
    replaces an earlier one. A list that raises is logged and keeps its rows."""

class ToolsBackend:
    """The object set_tools_backend takes (gremlin.ui.rust_install._ToolsBackend):
    what the Auto Mapping Tool dialog's Tools object needs (H25)."""

    def profile_open(self) -> bool: ...
    def run_mapper(
        self,
        mode: str,
        sources: list[str],
        dests: list[str],
        overwrite: bool,
        repeat: bool,
        claim_outputs: bool,
        toolbar_mode: str,
    ) -> str: ...
    def emit_changed(self) -> None: ...
    def remember_overwrite(self) -> bool: ...
    def set_overwrite_used(self, overwrite: bool) -> None: ...
    def overwrite_used(self) -> bool: ...

def set_tools_backend(backend: ToolsBackend) -> None:
    """Installs the Python side of Tools (createMappings, lastOverwriteUsedInputs)."""

class PlacementBackend:
    """The object set_window_placement_backend takes
    (gremlin.ui.rust_install._PlacementBackend): the program settings
    WindowPlacement keeps, each value as json.dumps text, and the main window's
    address (0 when none)."""

    def ensure(self) -> None: ...
    def value(self, key: str) -> str: ...
    def set(self, key: str, json_text: str) -> None: ...
    def main_window_address(self) -> int: ...

def set_window_placement_backend(backend: PlacementBackend) -> None:
    """Installs the Python side of WindowPlacement (H25)."""

def auto_mapping_tool_changed() -> None:
    """One of Python's notices (profileChanged, configChanged, moduleFilesChanged,
    the device change): every live list reads again."""

# H25 (main window): InputIdentifier (gremlin/ui/input_identifier.py)
def set_identifier_backend(backend: object) -> None:
    """Installs the facts an InputIdentifier's label and linear index read:
    `osc_label(type, id)`, `shown_name(guid)`, `input_label(type, id, guid)`
    and `device_info(guid) -> (axes, buttons, hats, [axis ids])`."""

def new_identifier(parent: int) -> int:
    """A new InputIdentifier as a QObject address, owned by the QObject at
    `parent` (0: the caller owns it)."""

def identifiers_names_changed() -> None:
    """signal.deviceNamesChanged: every identifier sends `changed` now."""
# ---- H16: Live Log Reader, Trace tab, Save Diagnostics, red debug mode -------------

# H16: Live Log Reader (LiveLog, DebugLog, InputMonitor, TraceView, TraceSwitch),
# Save Diagnostics (Diagnostics) and red debug mode (DebugMode). The backends'
# methods are those of gremlin.ui.rust_install._LiveLogBackend,
# _InputMonitorBackend, _TraceBackend, _DiagnosticsBackend and _DebugModeBackend.

def set_live_log_backends(
    log: object, monitor: object, trace: object, diagnostics: object, debug_mode: object
) -> None:
    """Installs the Python side of the Live Log Reader models, Diagnostics and
    DebugMode; replaces earlier ones. A call that raises is logged and reads
    as nothing."""

def trace_changed() -> None:
    """trace.on_change (any thread): TraceSwitch, TraceView and DebugMode
    follow, at once on the Qt thread and queued from another."""

def debug_mode_changed() -> None:
    """The Live log feed started or stopped, or Diagnostic logs changed (any
    thread): every DebugMode tells QML."""

# ---- H19: the Xbox page -----------------------------------------------------------

class XboxBackend:
    """The object set_xbox_page_backend takes
    (gremlin.ui.rust_install._XboxBackend)."""

    def devices(
        self,
    ) -> list[
        tuple[str, str, list[tuple[str, int | None, str, list[tuple[int, str]]]]]
    ]:
        """(guid, shown name, inputs that have a Map to Xbox) per device of the
        open profile; an input is (axis|button|hat|other, number or None,
        readable name, [(pad, control)])."""
    def bound(self) -> list[tuple[int, str, str, str]]:
        """(pad, device guid, device shown name, control) of every Map to Xbox."""
    def pads_on(self) -> list[int]: ...
    def pad_label(self, pad: int) -> str: ...
    def state(self, pad: int) -> dict[str, float]: ...
    def driver(self) -> tuple[bool, str, tuple[str, str]]:
        """(installed, version, (problem, hint))."""
    def open_download(self) -> None: ...
    def open_game_controllers(self) -> None: ...

def set_xbox_page_backend(backend: XboxBackend) -> None:
    """Installs the Python side of the Xbox page (06); replaces an earlier one.
    A call that raises is logged and reads as nothing."""

def xbox_page_changed(kind: str) -> None:
    """The signal hub's notice: "bindings", "names", "logical" or "pads"."""

def xbox_live_event(
    guid: str,
    identifier: int | None,
    kind: str,
    value: float | None,
    pressed: bool,
    queued: bool = False,
) -> None:
    """An input module event for the live pad sections (any thread); kind is
    "axis", "button" or other. `queued` is Python's queued connection (the input
    thread is not inline); otherwise the call is direct on the Qt thread."""

# ---- H23B: Export / Import Device -------------------------------------------------

class DevicePackBackend:
    """The owners of the Export / Import Device window (08): the methods of
    device_pack_window.PackBackend by the same names; a dict goes in and out as
    JSON text and an exception goes to Rust as its text (rust_install.py
    `_DevicePackBackend`)."""

    def is_file(self, path: str) -> bool: ...
    def is_inside(self, path: str) -> bool: ...
    def export_dir(self) -> str: ...
    def shown_name_of(self, name: str, guid: str) -> str: ...
    def folder_name_for(self, shown: str) -> str: ...
    def known_devices(self) -> str: ...
    def module_file(self, name: str, guid: str) -> str: ...
    def damage_of(self, path: str) -> str: ...
    def match_device(self, name: str, guid: str | None) -> str: ...
    def export_refusal(self, path: str) -> str: ...
    def read_module(self, path: str) -> str: ...
    def file_size(self, path: str) -> int: ...
    def shown_photo_ref(self, name: str, guid: str, doc: str) -> str: ...
    def named_refs(self, doc: str) -> list[str]: ...
    def resolve(self, name: str, guid: str, reference: str) -> str | None: ...
    def profile_inputs(self, guid: str) -> list[tuple[str, bool]] | None: ...
    def describe_zip(self, path: str) -> str: ...
    def apply_zip(self, path: str, target: str, chosen: str, guid: str) -> str: ...
    def import_as_new(self, path: str, target: str, chosen: str) -> str: ...
    def preview_import(
        self, path: str, target: str, chosen: str, guid: str
    ) -> str: ...
    def preview_new(self, path: str, target: str, chosen: str) -> str: ...
    def direction_for(self, name: str, guid: str) -> str: ...
    def autosave(self, name: str, guid: str, label: str) -> str: ...
    def undo_import(self, force: bool) -> str: ...
    def drop_import_undo(self) -> None: ...
    def drop_preview(self) -> None: ...
    def can_undo_import(self) -> bool: ...
    def assemble(
        self, name: str, modes: str | None, notes: str, guid: str
    ) -> tuple[str | None, int]: ...
    def plan_pack(
        self, name: str, modes: str | None, notes: str, guid: str
    ) -> tuple[str | None, int]: ...
    def save_pack(self, handle: int, dest: str) -> str: ...
    def write_pack(self, handle: int, dest: str) -> str: ...
    def export_failure(self, dest: str, fallback: str) -> str: ...
    def show_folder(self, folder_url: str) -> None: ...

def set_device_pack_backend(backend: DevicePackBackend) -> None:
    """Installs the owners of the Export / Import Device window (08); replaces an
    earlier one."""
# ---- H15: OSC Monitor, Home OSC card line, Add window text -------------------------

class OscMonitorBackend:
    """The object set_osc_monitor_backend takes
    (gremlin.ui.rust_install._OscMonitorBackend)."""

    def recent(self) -> str:
        """osc_traffic.recent() as a JSON list of entries."""
    def listen(self, on: bool) -> None:
        """Starts or stops delivering each new message to osc_monitor_note."""
    def hold_open(self, token: str) -> None: ...
    def release_open(self, token: str) -> None: ...
    def paused_note(self, address: str) -> None: ...
    def clear(self) -> None: ...
    def allow_sender(self, host: str) -> str: ...

def set_osc_monitor_backend(backend: OscMonitorBackend) -> None:
    """Installs the Python side of the OSC Monitor (09 S138); replaces an earlier one.
    A call that raises is logged as `<slot> raised: <Type>: <message>`."""

def osc_monitor_note(entry: str) -> None:
    """The traffic log noted a message (JSON; main thread): every active OscMonitorModel
    takes it at the end of the current step."""

class OscCardBackend:
    """The object set_osc_card_backend takes
    (gremlin.ui.rust_install._OscCardBackend)."""

    def listen_info(self) -> str:
        """OscRuntime().listenInfo() as JSON (texts)."""

def set_osc_card_backend(backend: OscCardBackend) -> None:
    """Installs the Python side of the Home OSC card line."""

def osc_card_listen_changed() -> None:
    """The OSC runtime's listen state changed (main thread)."""

def osc_card_message(address: str, first: str, sender: str | None) -> None:
    """A message arrived (main thread); `first` is its first value tagged (""
    for none)."""

class OscInfoBackend:
    """The object set_osc_info_backend takes
    (gremlin.ui.rust_install._OscInfoBackend)."""

    def settings(self) -> str:
        """OSC's server settings and Targets as JSON."""

def set_osc_info_backend(backend: OscInfoBackend) -> None:
    """Installs the Python side of the OSC Add window's Listening text."""

class OscServerBackend:
    """The object set_osc_server_backend takes
    (gremlin.ui.rust_install._OscServerBackend). JSON texts carry OSC's file."""

    def read_server(self) -> str: ...
    def read_targets(self) -> str: ...
    def write_server(self, settings: str) -> bool: ...
    def write_targets(self, targets: str) -> bool: ...
    def new_id(self) -> str: ...
    def add_sender(self, text: str) -> str:
        """JSON {ok, why, error}."""
    def remove_sender(self, entry: str) -> str: ...
    def apply_discovery(self, key: str, port: str, announce: bool, find: bool) -> bool:
        """True when the found list must be read again."""
    def found(self) -> str: ...
    def discovery_available(self) -> bool: ...
    def pc_addresses(self) -> str: ...
    def copy_text(self, text: str) -> bool: ...

def set_osc_server_backend(backend: OscServerBackend) -> None:
    """Installs the Python side of OSC's Module Setup Server section."""

def osc_server_reload() -> None:
    """OSC's file changed (Python's notices): every OscServerModel reads it again."""

def osc_server_found() -> None:
    """Discovery's list changed: every OscServerModel reads it again."""

class OscCompanionBackend:
    """The object set_osc_companion_backend takes
    (gremlin.ui.rust_install._OscCompanionBackend)."""

    def check(self) -> str:
        """The check's lines, a JSON array of {label, ok, warn, fix}."""
    def trace_lines(self, lines: str) -> None: ...

def set_osc_companion_backend(backend: OscCompanionBackend) -> None:
    """Installs the Python side of the Companion setup check."""

class OscFeedbackBackend:
    """The object set_osc_feedback_backend takes
    (gremlin.ui.rust_install._OscFeedbackBackend). JSON texts carry OSC's file."""

    def read_server(self) -> str: ...
    def read_feedback(self) -> str: ...
    def read_targets(self) -> str: ...
    def write_server(self, settings: str) -> bool: ...
    def write_feedback(self, rows: str) -> bool: ...
    def new_row(self) -> str: ...
    def check_pattern(self, address: str) -> str:
        """Why an outgoing address can't be used ("" when it can)."""
    def vjoy_ids(self) -> str: ...
    def companion_target(self, targets: str) -> str:
        """The Companion target's id; "" when the file can't be written."""
    def logical_choices(self) -> str: ...
    def osc_choices(self) -> str: ...
    def action_choices(self) -> str: ...

def set_osc_feedback_backend(backend: OscFeedbackBackend) -> None:
    """Installs the Python side of OSC's Module Setup Feedback section."""

def osc_feedback_reload() -> None:
    """OSC's file changed: every OscFeedbackModel reads it again."""

def osc_feedback_logical() -> None:
    """The Logical Device changed: every OscFeedbackModel announces `changed`."""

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

# ---- H22: Home's status cards and Configure Module's list (module_model.rs) ----

def set_modules_backend(backend: object) -> None:
    """Installs the Python side of the module models (ModuleListModel,
    DriverInputModel, ModuleFileWatch, CardSizes):
    gremlin.ui.rust_install._ModulesBackend; replaces an earlier one. A call
    that raises is logged and reads as nothing."""

def modules_notice(cls: int, kind: str, a: str, b: str, n: float, queued: bool) -> None:
    """A program notice for the module models of `cls` (0 Home cards, 1
    Configure Module list, 2 module file watch): at once on the main thread
    unless `queued`, else queued to the models' thread."""

def module_apply_claim(doc: str, input: str, params: str) -> tuple[str, bool]:
    """saveClaim's document rule (JSON in and out); True when an output's
    photo is still to set (store.set_device_photo)."""

def module_apply_view(doc: str, incoming: str, name: str) -> str:
    """saveViewConfig's document rule (JSON in and out)."""

def modules_quiet() -> None:
    """Test seam: every module model made so far gets no more notices and its
    timers stop."""


# H24 part C (the Keyboard page)
def set_keyboard_backend(backend: object) -> None:
    """The Keyboard page's Python side (rust_install._KeyboardBackend); replaces an
    earlier one. A KeyboardLayoutModel made by QML uses it."""

def keyboard_key(ident: int | None, pressed: bool, synthetic: bool) -> None:
    """A key of the Keyboard module's claim (its key id) went down or up: every live
    KeyboardLayoutModel counts it now. None: not a key, nothing happens."""

def keyboard_pending() -> None:
    """The unsaved Keyboard layout was discarded or replaced: every live model reads it
    again."""

def layout_notice(name: str, a: str, b: str) -> None:
    """One of the program's change notices (_on_profile, _on_mode_renamed(a, b),
    _on_mode_deleted(a), _on_cant_send; the Device Bindings page's own
    _on_config_changed,
    _on_devices_changed, _on_input_changed(index), _on_pending(what, device)) for every
    live binding-page model, in creation order, now on the Qt thread, queued from any
    other."""
def logical_invoke(address: int, name: str, args: list[str]) -> bool:
    """Calls the slot `name` (0 to 2 string arguments) of the Qt object at `address`
    (the Logical page model; the input listener's `heard`), directly."""

def set_input_listener_backend(factory: Callable[[int], object]) -> None:
    """The input listener's Python side (screen 25): `factory(address)` makes the
    relay (`rust_install._ListenerRelay`, a child of the model) of the new
    `InputListenerModel` at `address`. Replaces an earlier one."""

def new_input_listener_model() -> int:
    """A new parentless `InputListenerModel`; its `QObject*` address (the caller owns
    it). Install the backend first."""

def set_logical_layout_backend(factory: Callable[[int], object]) -> None:
    """The Logical Device page model's Python side (H24 part b): `factory(address)`
    makes the page backend of the new `LogicalLayoutModel` at `address`
    (rust_install._LogicalPageBackend)."""

# ---- H26: window plumbing ----
def window_title(title: str, program: str) -> str:
    """The title bar text for a window titled `title` (01 S57)."""
def program_title(version: str) -> str:
    """"Gremlin-Platforms R2 <version>"."""
def new_title_bars(app: int, program: str, native: bool, watch_shown: bool) -> int:
    """A new TitleBars owned by the application at `app`; its address."""
def title_bars_watch(bars: int, window: int) -> None:
    """Watches the QWindow at `window` and writes its bar now."""
def title_bars_last(bars: int) -> str:
    """The last title bar text written."""
def set_memory_release_backend(
    collect: Callable[[], object], note: Callable[[str], object]
) -> None:
    """The release's Python side: gc.collect and the Window trace note."""
def memory_release_unused(engine: int) -> bool:
    """release_unused(engine) (01 S199)."""
def memory_release_of(engine: int) -> int:
    """The engine's MemoryRelease address, 0 when none."""
def memory_release_expose(engine: int) -> int:
    """Sets the context property memoryRelease; its address."""
def install_leave_text(app: int) -> int:
    """Installs the text box filter (01 S134) on the application; its address."""
def tray_enter_window(
    window: int, engine: int, window_type: str, engine_type: str
) -> bool:
    """Tells the window it is hidden to the tray; releases 400 ms later."""
def tray_leave_window(window: int) -> bool:
    """Tells the window it is shown again."""
def tray_release_now(window: int, engine: int) -> None:
    """Drops what the hidden window does not need, now."""
def trim_working_set() -> None:
    """Lets Windows take back unused memory pages."""
def release_hidden_graphics(window: int) -> None:
    """A hidden QQuickWindow lets go of its scene graph and graphics."""
def set_window_trace_backend(backend: object) -> None:
    """The window trace's Python side (rust_install._WindowTraceBackend)."""
def window_trace_bridge() -> int:
    """The one WindowTrace's address."""
def window_trace_attach(window: int, engine: int) -> None:
    """Connects the main window's taps."""
def window_trace_state_text() -> str:
    """The Save Window State block."""
def window_trace_save_state() -> None:
    """Debug > Save Window State."""
def window_trace_poke(what: str, value: float) -> None:
    """Tests: trayed_at, active_line_at, or active_changed (runs one)."""
def window_trace_reset() -> None:
    """Tests: forget the attached window's state."""


# J1-B: the hybrid's bridge to the Rust notice hub (facade/notices.rs).
def notice_open(signal: object) -> None:
    """Makes the notice hub and its bridge to `gremlin.signal.signal` (once)."""

def notice_send(name: str, args: tuple) -> None:
    """Python's forwarder: signal `name` was emitted with `args` on this thread."""

def notice_close() -> None:
    """Program end: the hub sends nothing more and drops queued notices."""

def notice_test_subscribe(name: str, delivery: str, label: str) -> int:
    """Test seam: a recording Rust subscriber ("auto", "direct" or "queued")."""

def notice_test_unsubscribe(id: int) -> None:  # noqa: A002
    """Test seam: removes a test subscriber."""

def notice_test_take() -> list[tuple[str, str, list[str], bool]]:
    """Test seam: (label, name, arguments, on the main thread) seen so far."""

def notice_test_send(name: str, args: tuple) -> bool:
    """Test seam: a Rust owner sends signal `name` with `args`."""

# The system tray (01 S63, S73, S85, S87, S173-S176, S194; src/system_tray*).
def new_system_tray(window: int, native: bool, backend: object) -> int:
    """A tray for the QWindow at `window`; its address. Raises what its
    start-up raised."""
def system_tray_alive(tray: int) -> bool:
    """Whether `tray` is a live tray."""
def system_tray_release(tray: int) -> None:
    """Takes the native filter, tray window, icon, class and icons away."""
def system_tray_dispatch(
    tray: int, message: int, wparam: int, lparam: int
) -> int | None:
    """A message to the tray window; its answer, None when not taken."""
def system_tray_filter(
    tray: int, hwnd: int, message: int, wparam: int, pos_flags: int
) -> bool:
    """The native filter on a message for `hwnd`; whether it took it."""
def system_tray_activity(tray: int) -> None:
    """Backend.activityChanged."""
def system_tray_close_event(tray: int, spontaneous: bool) -> bool:
    """A close through the tray's event filter; whether it was taken."""
def system_tray_restore(tray: int, cause: str) -> None:
    """Shows the window as it was."""
def system_tray_show_balloon(tray: int, title: str, text: str) -> None:
    """A notification from the tray icon."""
def system_tray_get(tray: int, key: str) -> int:
    """A state value; -1 when unknown or gone."""
def system_tray_calls(tray: int) -> str:
    """The recorded tray calls (a tray made without `native`) as JSON."""
def system_tray_poke(tray: int, key: str, value: int) -> None:
    """Tests: a fake knob (tray 0: for the next tray made)."""
def system_tray_reset_display_warned() -> None:
    """Tests: the display power warning may be given again."""
def system_tray_constants() -> dict[str, object]:
    """The tray's message numbers, menu ids and quit request name/answer."""

# J1-E: OSC's file owner (core::osc_files::OscFiles) behind gremlin.osc_device_file.
# Structured values cross as JSON text. `hooks` is the module's _Hooks object.
class RustOscFiles:
    def __init__(self, hooks: object) -> None: ...
    def read_inputs(self) -> str: ...
    def read_server(self) -> str: ...
    def read_targets(self) -> str: ...
    def read_feedback(self) -> str: ...
    def write_server(self, settings: str, who: str) -> bool: ...
    def write_targets(self, targets: str, who: str) -> bool: ...
    def write_feedback(self, rows: str, who: str) -> bool: ...
    def save(self, rows: str, who: str) -> bool: ...
    def ensure_companion_target(self, who: str) -> str: ...
    def trace_cleaned(self, raw: str) -> None: ...
    def trace_loaded(self, doc: str, unreadable: int) -> None: ...
    def reloaded(self, warnings: list[str]) -> None: ...

def osc_file_clean_server(raw: str) -> str: ...
def osc_file_clean_senders(raw: str) -> str: ...
def osc_file_sender_entry(raw: str) -> str | None: ...
def osc_file_clean_targets(raw: str, new_id: Callable[[], str]) -> str: ...
def osc_file_clean_feedback(raw: str, new_id: Callable[[], str]) -> str: ...
def osc_file_default_target() -> str: ...
def osc_file_find_companion_target(targets: str) -> str | None: ...
def osc_file_read_names(doc: str) -> str: ...

# J1-E: the Logical Device file's owner (core::logical_store::LogicalFile) behind
# gremlin.logical_device_file. Structured values cross as JSON text.
class RustLogicalFile:
    def __init__(self, hooks: object) -> None: ...
    def save(self, to_dict: str, unreadable: str, who: str) -> bool: ...
    def reloaded(self, warnings: list[str]) -> None: ...

def logical_file_clean(layout: str, every_control: bool) -> str: ...

# J1-D1: the device names, forgetting a device and pairing (core::device_aliases,
# core::device_forget, core::pairing) behind gremlin.device_aliases,
# gremlin.device_forget and gremlin.pairing. Structured values cross as JSON text.
class RustDeviceAliases:
    def __init__(self, hooks: object) -> None: ...
    def ensure(self) -> None: ...
    def load(self) -> list[tuple[str, str]]: ...
    def save(self, names: list[tuple[str, str]]) -> None: ...
    def display_name(self, key: str, default: str) -> str: ...
    def stored_raw(self) -> str: ...
    def settings_changed(self) -> None: ...
    def scanned(self) -> None: ...
    def watch(self) -> bool: ...
    def notify(self) -> None: ...
    def set_alias(self, key: str, value: str) -> str: ...
    def forget(self, gone: object) -> bool: ...
    def snapshot(self) -> str: ...
    def restore(self, text: str) -> None: ...
    def drop_cache(self) -> None: ...

def device_aliases_same_key(key: str) -> str: ...
def device_aliases_stored_key(keys: list[str], key: str) -> str | None: ...
def device_forget_run(hooks: object, name: str, guid: str) -> None: ...

class RustPairing:
    def __init__(self, hooks: object) -> None: ...
    def watch(self) -> bool: ...
    def notify(self) -> None: ...

def pairing_mapped_rows(hooks: object, guid: str, input_type: int) -> str: ...
def pairing_device_label(hooks: object, guid: str) -> str: ...
def pairing_device_name(hooks: object, guid: str) -> str: ...
def pairing_labels_of(hooks: object, refs: str) -> list[str]: ...
def pairing_maps_of(refs: str) -> str: ...
def pairing_map_refs(refs: str) -> list[int]: ...
# J1-F2: History's owner (core::history::History::shared) behind gremlin.history.
Fail = tuple[str, int, int, list[int]]
def history_use_folder(folder: str) -> None: ...
def history_set_internal_inputs(names: dict[str, str]) -> None: ...
def history_session(
    closing: bool, cleanup: tuple[float, int | float] | None = None
) -> None: ...
def history_record(
    area: str, title: str, subject: str, before: str, after: str, kind: str,
    now: float, who: str | None,
) -> str: ...
def history_write_now(
    area: str, title: str, subject: str, before: str, after: str, kind: str,
    now: float, who: str | None,
) -> str: ...
def history_make(
    area: str, title: str, subject: str, before: str, after: str, kind: str,
    now: float, who: str | None,
) -> str: ...
def history_append(entry: str) -> None: ...
def history_group_entry(
    area: str, title: str, parts: str, now: float, who: str | None
) -> str: ...
def history_begin_group(title: str, area: str, extra: str | None = None) -> str: ...
def history_group_mine(token: str) -> bool: ...
def history_end_group(token: str, now: float, who: str | None) -> None: ...
def history_drop_link(token: str) -> None: ...
def history_flush() -> None: ...
def history_close() -> None: ...
def history_entries(area: str | None = None) -> str: ...
def history_lines(area: str) -> str: ...
def history_settle() -> None: ...
def history_summary() -> tuple[int, int]: ...
def history_clear_all(
    running: bool, now: float
) -> tuple[bool, str, int, int, Fail | None]: ...
def history_prune(oldest: float, limit: int | float) -> Fail | None: ...
def history_keep_file(content: bytes, file_name: str) -> str: ...
def history_writer_running() -> bool: ...
def history_stop_writer(timeout: float) -> bool: ...
def history_parsed_bytes() -> int: ...
def history_take_traces() -> list[tuple[str, bool]]: ...
def history_module_before_change(path: str, refs: str) -> None: ...
def history_module_knows(path: str) -> bool: ...
def history_module_keep(path: str, refs: str) -> str: ...
def history_module_note_write(
    path: str, text: str, old: str | None, device_id: str, old_refs: str,
    new_refs: str, now: float, who: str | None,
) -> None: ...
def history_module_note_delete(
    path: str, text: str | None, pictures: str, device_id: str, old_refs: str,
    moved_to: str | None, now: float, who: str | None,
) -> None: ...
def history_profile_record_save(
    path: str, file_name: str, before: str | None, after: str, now: float,
    who: str | None,
) -> None: ...
def history_parse(text: str) -> str: ...
def history_named_by_content(name: str) -> bool: ...
def history_whole(name: str, data: bytes) -> bool: ...
def history_kept_name(name: str) -> bool: ...
def history_original_title(entry: str) -> str: ...
def history_restore_word(which: str) -> str: ...
