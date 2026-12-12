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

def set_hardware_backend(backend: object) -> None:
    """Installs the Python side of the Rust HardwareProfile
    (gremlin.ui.rust_install._HardwareBackend: the module store and what the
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

def auto_mapping_tool_changed() -> None:
    """One of Python's notices (profileChanged, configChanged, moduleFilesChanged,
    the device change): every live list reads again."""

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
