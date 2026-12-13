// SPDX-License-Identifier: GPL-3.0-only

//! J3 wiring group 5 (WIRE-5): the program's side of the Options window
//! (`ui::backends::options_window`). The backend holds the list models' rules; this file is
//! what it asks of the program, as permanent adapters over the Rust owners:
//!
//! - [`ProgramStartup`]: Start with Windows over `os_win::startup_entry` (Python
//!   `settings_layout._start_with_windows_*`). Test mode never touches the real Run key or
//!   Windows' Settings: an in-memory entry and a recording opener stand in.
//! - [`ProgramVoice`]: Voice Settings' panel (09 S181-S193; `VoicePanel`) over the program's
//!   speech host, Microsoft online's factory and the voice files' owner
//!   (`runtime::hosts::VoiceParts`); test mode lists two made-up Windows voices, has no
//!   engine and no downloads, and only records the settings.
//! - [`ProgramProcesses`]: `process_monitor.list_current_processes` over
//!   `os_win::process_paths`; test mode lists one made-up program.
//! - [`rows`]: the registered `MetaConfigOption` rows (the `MetaConfigOption().register(..)`
//!   calls of `gremlin/ui/{option,device_map_options,log_option,osc_option,shell_option,
//!   ui_scale_option,windows_scale_option}.py`), copied from the golden
//!   `test/golden_files/options_backend.json`.
//!
//! The Scripts page's backend is not installed here: its `ScriptHost` needs an owner for a
//! script's variables (the loaded `Script` objects) that is not Rust yet (page 14, WIRE-5).

#![cfg_attr(
    not(any(test, feature = "qt")),
    allow(dead_code, reason = "installed by the Qt shell (feature qt)")
)]

use std::io;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use gremlin_core::notices::NoticeHub;
use gremlin_core::output::SpeechService;
use gremlin_core::owners::ConfigOwner;
use gremlin_core::sync::lock;
use gremlin_core::voice::{
    catalogue_voices, default_voice, manifest, parts_to_remove, EngineId, Part, VoiceInfo,
    VoiceManifest, VoiceSettings,
};
use gremlin_os_win::process_paths::{self, LocalTime, ProcessSource, Program, WinProcesses};
use gremlin_os_win::startup_entry::{
    self, ApprovedRun, ApprovedStore, Opener, RunStore, ShellOpener, State, Store,
};
use gremlin_os_win::voice_downloads::{DownloadEvent, DownloadPlan};
use gremlin_ui::backends::options_window::{
    ProcessList, RowOption, RustOptionsWindowBackend, StartupEntry,
};
use gremlin_ui::backends::voice_settings::{EngineRow, VoicePanel};

use crate::host::Host;
use crate::runtime::hosts::VoiceParts;

// ---- Start with Windows --------------------------------------------------------------------

/// Test mode's Run key: one value in memory.
#[derive(Default)]
struct MemoryStore(Mutex<Option<String>>);

impl Store for MemoryStore {
    fn get(&self, _name: &str) -> io::Result<Option<String>> {
        Ok(lock(&self.0).clone())
    }

    fn set(&self, _name: &str, value: &str) -> io::Result<()> {
        *lock(&self.0) = Some(value.to_owned());
        Ok(())
    }

    fn delete(&self, _name: &str) -> io::Result<()> {
        *lock(&self.0) = None;
        Ok(())
    }
}

/// Windows' Startup Apps record when there is none to read (test mode): no record.
struct NoApprovedRecord;

impl ApprovedStore for NoApprovedRecord {
    fn get(&self, _name: &str) -> io::Result<Option<Vec<u8>>> {
        Ok(None)
    }
}

/// Test mode's opener of Windows' Settings page: it only remembers it was asked.
#[derive(Clone, Default)]
pub(crate) struct RecordingOpener(Arc<Mutex<Vec<String>>>);

impl RecordingOpener {
    /// The pages asked for, in order.
    #[cfg(test)]
    pub(crate) fn opened(&self) -> Vec<String> {
        lock(&self.0).clone()
    }
}

impl Opener for RecordingOpener {
    fn open(&self, uri: &str) -> io::Result<()> {
        lock(&self.0).push(uri.to_owned());
        Ok(())
    }
}

/// Start with Windows (`startup_entry`, 01 S194): Windows' own sign-in list is the truth.
pub(crate) struct ProgramStartup {
    /// `None` when Windows' Run key can't be opened: the stored setting is shown.
    store: Option<Box<dyn Store + Send + Sync>>,
    approved: Box<dyn ApprovedStore + Send + Sync>,
    opener: Box<dyn Opener + Send + Sync>,
    /// The sign-in command: this exe with `--start-minimized`.
    command: String,
}

impl ProgramStartup {
    /// Normal mode: the real Run key, the real Startup Apps record, Windows' Settings.
    pub(crate) fn real(exe: &Path) -> Self {
        let store = RunStore::new()
            .ok()
            .map(|s| Box::new(s) as Box<dyn Store + Send + Sync>);
        let approved: Box<dyn ApprovedStore + Send + Sync> = match ApprovedRun::new() {
            Ok(record) => Box::new(record),
            Err(_) => Box::new(NoApprovedRecord),
        };
        Self::with_parts(store, approved, Box::new(ShellOpener), exe)
    }

    /// Test mode: nothing leaves the process (no registry value, no Windows page).
    pub(crate) fn fake(exe: &Path) -> Self {
        Self::with_parts(
            Some(Box::new(MemoryStore::default())),
            Box::new(NoApprovedRecord),
            Box::new(RecordingOpener::default()),
            exe,
        )
    }

    pub(crate) fn with_parts(
        store: Option<Box<dyn Store + Send + Sync>>,
        approved: Box<dyn ApprovedStore + Send + Sync>,
        opener: Box<dyn Opener + Send + Sync>,
        exe: &Path,
    ) -> Self {
        Self {
            store,
            approved,
            opener,
            command: startup_entry::command(&exe.to_string_lossy()),
        }
    }

    fn state(&self) -> Option<io::Result<State>> {
        let store = self.store.as_deref()?;
        Some(startup_entry::state(store, &*self.approved))
    }
}

impl StartupEntry for ProgramStartup {
    fn read(&self) -> Option<bool> {
        match self.state()? {
            Ok(state) => Some(state == State::On),
            Err(error) => {
                // Python: the OSError is not caught; the call fails and the row reads as the
                // stored value.
                log::error!("Options: start-with-windows read raised: OSError: {error}");
                None
            }
        }
    }

    fn note(&self) -> Option<String> {
        match self.state()? {
            Ok(State::OffInWindows) => Some(startup_entry::NOTE_OFF_IN_WINDOWS.to_owned()),
            _ => None,
        }
    }

    fn write(&self, on: bool) -> bool {
        let Some(store) = self.store.as_deref() else {
            return false;
        };
        match self.state() {
            Some(Ok(State::OffInWindows)) if on => {
                // Only the user can switch it on there; the entry stays as it is.
                startup_entry::open_windows_startup_settings(&*self.opener);
                false
            }
            Some(Err(error)) => {
                log::error!("Options: start-with-windows write raised: OSError: {error}");
                false
            }
            _ => startup_entry::set_enabled(on, store, &self.command),
        }
    }
}

// ---- Voice Settings ------------------------------------------------------------------------

/// Test mode's voices: two made-up Windows voices, so nothing asks Windows' speech engine
/// (D-13).
pub(crate) const FAKE_VOICES: [&str; 2] = ["Test Voice 1", "Test Voice 2"];

/// The note line of each engine when nothing went wrong (contract section 10).
fn engine_note(engine: EngineId) -> &'static str {
    match engine {
        EngineId::Windows => "Voices installed in Windows. Nothing is downloaded or sent.",
        EngineId::Piper => {
            "Runs on this PC. Voices are public domain, CC0 or CC-BY 4.0 (credits in Help). \
             espeak-ng is GPL-3.0."
        }
        EngineId::Kokoro => {
            "Runs on this PC and uses more processor time. Model and voices Apache-2.0; \
             espeak-ng GPL-3.0."
        }
        EngineId::Edge => {
            "Online: every phrase is sent to Microsoft. If it fails, a Windows voice speaks."
        }
    }
}

/// A voice's manifest; "" is the engine's default voice.
fn manifest_of(engine: EngineId, voice_id: &str) -> Option<VoiceManifest> {
    let voice = if voice_id.is_empty() {
        default_voice(engine)
    } else {
        voice_id
    };
    manifest(engine, voice)
}

/// Voice Settings' panel over the program (`VoicePanel`, contract section 10).
pub(crate) struct ProgramVoice {
    /// The settings go to the speech service through the host (recorded in test mode).
    host: Host,
    /// None in test mode.
    parts: Option<VoiceParts>,
    /// The settings as last saved (the chosen engine's note line).
    settings: Mutex<VoiceSettings>,
    /// Microsoft online's voice list was asked for once since its confirm.
    edge_refreshed: AtomicBool,
}

impl ProgramVoice {
    pub(crate) fn new(host: Host, settings: VoiceSettings) -> Self {
        let parts = host.voice_parts();
        Self {
            host,
            parts,
            settings: Mutex::new(settings),
            edge_refreshed: AtomicBool::new(false),
        }
    }

    /// Test mode's voice rows.
    fn fake_voices(engine: EngineId) -> Vec<VoiceInfo> {
        if engine != EngineId::Windows {
            return Vec::new();
        }
        FAKE_VOICES
            .iter()
            .map(|name| VoiceInfo {
                id: (*name).to_owned(),
                name: (*name).to_owned(),
                detail: "en-US".to_owned(),
                language: "en-US".to_owned(),
                needs_download: false,
                download_bytes: 0,
            })
            .collect()
    }

    /// Bytes still to download before the engine can speak: 0 when one of its voices is
    /// ready, else what its default voice needs (S182).
    fn engine_missing(parts: &VoiceParts, engine: EngineId) -> u64 {
        if !engine.needs_files() {
            return 0;
        }
        let ready = catalogue_voices(engine)
            .into_iter()
            .filter_map(|(id, _, _)| manifest(engine, id))
            .any(|m| parts.downloads.missing_bytes(&m) == 0);
        if ready {
            return 0;
        }
        manifest_of(engine, "").map_or(0, |m| parts.downloads.missing_bytes(&m))
    }
}

impl VoicePanel for ProgramVoice {
    fn engines(&self) -> Vec<EngineRow> {
        EngineId::ALL
            .into_iter()
            .map(|engine| EngineRow {
                id: engine,
                label: engine.label().to_owned(),
                online: engine.online(),
                needs_files: engine.needs_files(),
                download_bytes: self
                    .parts
                    .as_ref()
                    .map_or(0, |parts| Self::engine_missing(parts, engine)),
            })
            .collect()
    }

    fn voices(&self, engine: EngineId) -> Vec<VoiceInfo> {
        let Some(parts) = &self.parts else {
            return Self::fake_voices(engine);
        };
        match engine {
            EngineId::Windows => {
                parts.speech.prepare_engine();
                parts.speech.voices(engine)
            }
            EngineId::Edge => parts.edge.voices(),
            EngineId::Piper | EngineId::Kokoro => parts.speech.voices(engine),
        }
    }

    fn plan(&self, engine: EngineId, voice_id: &str) -> Option<DownloadPlan> {
        let parts = self.parts.as_ref()?;
        let m = manifest_of(engine, voice_id)?;
        let plan = parts.downloads.plan(&m);
        if plan.refused.is_none() && parts.downloads.missing_bytes(&m) == 0 {
            return None; // everything is there
        }
        Some(plan)
    }

    fn start_download(
        &self,
        engine: EngineId,
        voice_id: &str,
        events: Arc<dyn Fn(DownloadEvent) + Send + Sync>,
    ) -> Result<(), String> {
        let parts = self.parts.as_ref().ok_or("Test mode downloads nothing.")?;
        let m = manifest_of(engine, voice_id).ok_or("This voice has nothing to download.")?;
        parts.downloads.start(m, events)
    }

    fn cancel_download(&self) {
        if let Some(parts) = &self.parts {
            parts.downloads.cancel();
        }
    }

    /// S185: the voice's files, and the shared parts no other ready voice needs. The engine's
    /// speech stops first (a model in use can't be deleted).
    fn remove(&self, engine: EngineId, voice_id: &str) -> Result<(), String> {
        let parts = self.parts.as_ref().ok_or("Test mode has no voice files.")?;
        let m = manifest_of(engine, voice_id).ok_or("This voice has no files.")?;
        let downloads = Arc::clone(&parts.downloads);
        let gone = parts_to_remove(&m, &|part: &Part| downloads.is_ready(part));
        for neural in EngineId::ALL.into_iter().filter(|e| e.needs_files()) {
            parts.speech.release(neural);
        }
        parts.downloads.remove(&gone)
    }

    /// Toggles: a running test stops; otherwise one starts (S188).
    fn test_voice(&self, done: Arc<dyn Fn(Result<(), String>) + Send + Sync>) {
        let Some(parts) = &self.parts else {
            done(Err("Test mode speaks nothing.".to_owned()));
            return;
        };
        if parts.speech.is_testing() {
            parts.speech.stop_test();
        } else {
            parts.speech.test_voice(done);
        }
    }

    fn is_testing(&self) -> bool {
        self.parts
            .as_ref()
            .is_some_and(|parts| parts.speech.is_testing())
    }

    /// The chosen engine's last fallback reason while it applies, else the engine's note.
    fn note(&self, engine: EngineId) -> String {
        let chosen = lock(&self.settings).engine;
        if engine == chosen {
            if let Some(reason) = self.parts.as_ref().and_then(|p| p.speech.last_fallback()) {
                return reason;
            }
        }
        engine_note(engine).to_owned()
    }

    /// The backend saved new settings: the speech host uses them from the next phrase;
    /// Microsoft online learns the confirm and reads its voice list the first time it is
    /// chosen after it (S190).
    fn settings_changed(&self, settings: VoiceSettings) {
        if let Some(parts) = &self.parts {
            parts.edge.set_confirmed(settings.online_confirmed);
            if settings.engine == EngineId::Edge
                && settings.online_confirmed
                && !self.edge_refreshed.swap(true, Ordering::SeqCst)
            {
                parts.edge.refresh_voices();
            }
        }
        *lock(&self.settings) = settings.clone();
        self.host.clone().set_voice_settings(settings);
    }
}

// ---- Running programs ----------------------------------------------------------------------

/// Test mode's process list: one made-up program.
struct FakeProcesses;

impl ProcessSource for FakeProcesses {
    fn processes(&self, _wanted: Option<&std::collections::HashSet<String>>) -> Vec<Program> {
        let start: Option<LocalTime> = None;
        vec![
            ("C:\\Games\\Test Game\\game.exe".to_owned(), start),
            ("C:\\Games\\Test Game\\game.exe".to_owned(), start),
        ]
    }
}

/// `process_monitor.list_current_processes`: the running programs' paths, normalised with
/// `/`, each once, in order.
pub(crate) struct ProgramProcesses {
    source: Box<dyn ProcessSource + Send + Sync>,
}

impl ProgramProcesses {
    pub(crate) fn real() -> Self {
        Self {
            source: Box::new(WinProcesses),
        }
    }

    pub(crate) fn fake() -> Self {
        Self {
            source: Box::new(FakeProcesses),
        }
    }
}

impl ProcessList for ProgramProcesses {
    fn processes(&self) -> Vec<String> {
        let mut paths: Vec<String> = process_paths::running_images(&*self.source)
            .iter()
            .map(|path| process_paths::nt_normpath(path).replace('\\', "/"))
            .collect();
        paths.sort();
        paths.dedup();
        paths
    }
}

// ---- The rows ------------------------------------------------------------------------------

/// The rows that are not stored settings: (key, description, QML file).
const ROWS: &[((&str, &str, &str), &str, &str)] = &[
    (
        ("action", "general", "action-list"),
        "Choose which actions the Add Action menu offers. Drag one by its handle to change its place among its kind.",
        "file:///qml:OptionActionSequenceOrdering.qml",
    ),
    (
        ("action", "text-to-speech", "voice-settings-pointer"),
        "Voice settings are in Voice Settings.",
        "file:///qml:OptionVoiceSettingsPointer.qml",
    ),
    (
        ("device-mapping-editor", "library", "saved-styles-and-templates"),
        "Styles saved from the Device Mapping Editor's right-click menus, and layout templates (File > Templates). Rename or delete them here.",
        "file:///qml:OptionDeviceMapLibrary.qml",
    ),
    (
        ("display", "status", "reset-card-sizes"),
        "Restore every Home card to its default size. Stacks, order, and hidden cards stay as they are. Right-click a card for Reset Size, or Reset Card Layout (size and stacking).",
        "file:///qml:OptionStatusCards.qml",
    ),
    (
        ("global", "general", "debug"),
        "Write diagnostic logs to the logs folder (Options → Folders).",
        "file:///qml:OptionLogLevel.qml",
    ),
    (
        ("global", "general", "hidhide-start"),
        "To turn HidHide on each time the program starts, use Automatically Start in Tools → Device Setup → HidHide.",
        "",
    ),
    (
        ("osc", "connection", "module-setup"),
        "OSC settings are in OSC › Module Setup.",
        "file:///qml:OptionOscModuleSetup.qml",
    ),
    (
        ("profile", "automation", "auto-loading"),
        "Each program and the profile it loads. A program's path can be typed by hand, or written as a regular expression to match several.",
        "file:///qml:OptionProfileAutoLoading.qml",
    ),
    (
        ("ui", "general", "disable-windows-scaling"),
        "Ignore Windows display scaling and use the UI scale slider instead. Takes effect on the next start.",
        "file:///qml:OptionWindowsScale.qml",
    ),
    (
        ("ui", "general", "ui-scale"),
        "Scale the program UI when Windows scaling is disabled. The UI resizes when the slider is released.",
        "file:///qml:OptionUiScale.qml",
    ),
    (
        ("voice", "general", "voice-settings"),
        "Engine, voice, speed and volume for every Text to Speech action.",
        "file:///qml:OptionVoiceSettings.qml",
    ),
];

/// The registered `MetaConfigOption` rows.
pub(crate) fn rows() -> Vec<RowOption> {
    ROWS.iter()
        .map(|((section, group, name), description, qml)| RowOption {
            key: (
                (*section).to_owned(),
                (*group).to_owned(),
                (*name).to_owned(),
            ),
            description: (*description).to_owned(),
            qml_path: (*qml).to_owned(),
        })
        .collect()
}

/// The rows with each `qml:` search-path name made a real file URL, as Python's
/// `"file:///" + QFile("qml:Name.qml").fileName()` answers once the program has added the
/// `qml` search path (the golden rows keep the unresolved name: its generator had none).
pub(crate) fn rows_in(root: &Path) -> Vec<RowOption> {
    let folder = root.join("qml").display().to_string().replace('\\', "/");
    let mut rows = rows();
    for row in &mut rows {
        if let Some(name) = row.qml_path.strip_prefix("file:///qml:") {
            row.qml_path = format!("file:///{}/{name}", folder.trim_end_matches('/'));
        }
    }
    rows
}

// ---- Install -------------------------------------------------------------------------------

/// Voice Settings' panel backend over the same settings (09 S181); the Qt model exists only in
/// the Qt build.
#[cfg(feature = "qt")]
fn install_voice_settings(config: &Arc<dyn ConfigOwner>, host: Host) {
    use crate::runtime::hosts::voice_settings;
    use gremlin_ui::backends::voice_settings::RustVoiceSettingsBackend;
    let voice = ProgramVoice::new(host, voice_settings(&**config));
    gremlin_ui::voice_settings_model::set_backend(Arc::new(RustVoiceSettingsBackend::new(
        Arc::clone(config),
        Arc::new(voice) as Arc<dyn VoicePanel>,
    )));
}

/// The Options window's backend over the owners (J3 wiring group 5).
pub(crate) fn backend(
    config: Arc<dyn ConfigOwner>,
    notices: Arc<dyn NoticeHub>,
    #[cfg_attr(not(feature = "qt"), allow(unused_variables))] host: Host,
    exe: &Path,
    root: &Path,
    test_mode: bool,
) -> Arc<RustOptionsWindowBackend> {
    let startup: Arc<dyn StartupEntry> = if test_mode {
        Arc::new(ProgramStartup::fake(exe))
    } else {
        Arc::new(ProgramStartup::real(exe))
    };
    let processes: Arc<dyn ProcessList> = if test_mode {
        Arc::new(ProgramProcesses::fake())
    } else {
        Arc::new(ProgramProcesses::real())
    };
    // Voice Settings' panel (09 S181): its own backend over the same settings.
    #[cfg(feature = "qt")]
    install_voice_settings(&config, host);
    Arc::new(RustOptionsWindowBackend::new(
        config,
        rows_in(root),
        notices,
        startup,
        processes,
    ))
}

#[cfg(test)]
mod parity_tests;

#[cfg(test)]
mod tests;
