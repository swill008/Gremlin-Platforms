// SPDX-License-Identifier: GPL-3.0-only

//! Voice Settings, the Options section after Actions (09 S181-S193; contract
//! `claude/plans/voice-settings-contract.md` section 10): [`RustVoiceSettingsBackend`] holds
//! what the panel shows and does, over two owners:
//!
//! - the settings owner ([`ConfigOwner`]): the five `voice/general/*` settings, written
//!   through it so History records them with the Options names (01 S34);
//! - the program, through the one trait [`VoicePanel`] (engines, voices, downloads, Test
//!   voice, the last fallback), which `app/src/options_host.rs` implements.
//!
//! Qt-free. [`crate::voice_settings_model`] (`VoiceSettingsModel` in QML) reads [`View`] and
//! calls the actions. Download and Test voice events arrive on other threads; they only
//! write the shared state, and the model picks them up on the main thread at its next
//! `refresh()` (the QML panel calls it from a timer while it shows).

use std::sync::{Arc, Mutex};

use gremlin_core::config::Value as Setting;
use gremlin_core::owners::ConfigOwner;
use gremlin_core::sync::lock;
use gremlin_core::voice::{split_voice_key, voice_key, EngineId, VoiceInfo, VoiceSettings};
use gremlin_os_win::voice_downloads::{DownloadEvent, DownloadPlan};

const SECTION: &str = "voice";
const GROUP: &str = "general";

/// Speed limits and step (09 S187).
pub const SPEED_MIN: f64 = 0.5;
pub const SPEED_MAX: f64 = 2.0;

/// The one-time question before Microsoft online is first used (09 S190).
pub const ONLINE_CONFIRM_TEXT: &str = "Microsoft online voices send the text of every phrase \
your Text to Speech actions say (with the mode name filled in) to Microsoft over the internet, \
with this PC's network address. Nothing is sent by the other engines. Use Microsoft online voices?";

/// The first row of the Windows engine's list: the voice Windows itself uses.
pub const DEFAULT_ROW: &str = "(default)";

/// What choosing an engine did.
#[derive(Clone, Debug, PartialEq)]
pub enum Choice {
    /// Saved.
    Done,
    /// Not saved: the panel must ask first; the text is the question. Answer with
    /// [`RustVoiceSettingsBackend::confirm_online`].
    NeedsConfirm(String),
}

/// One row of the Engine list.
#[derive(Clone, Debug, PartialEq)]
pub struct EngineRow {
    pub id: EngineId,
    pub label: String,
    pub online: bool,
    pub needs_files: bool,
    /// Bytes still to fetch before this engine can speak (0 when ready or not a download
    /// engine).
    pub download_bytes: u64,
}

/// What the backend asks of the program.
pub trait VoicePanel: Send + Sync {
    fn engines(&self) -> Vec<EngineRow>;
    fn voices(&self, engine: EngineId) -> Vec<VoiceInfo>;
    /// What a download of this voice would fetch; `None` = nothing to download.
    fn plan(&self, engine: EngineId, voice_id: &str) -> Option<DownloadPlan>;
    fn start_download(
        &self,
        engine: EngineId,
        voice_id: &str,
        events: Arc<dyn Fn(DownloadEvent) + Send + Sync>,
    ) -> Result<(), String>;
    fn cancel_download(&self);
    fn remove(&self, engine: EngineId, voice_id: &str) -> Result<(), String>;
    /// Toggles: stops a running test.
    fn test_voice(&self, done: Arc<dyn Fn(Result<(), String>) + Send + Sync>);
    fn is_testing(&self) -> bool;
    /// The licence/online line, or the last fallback reason.
    fn note(&self, engine: EngineId) -> String;
    /// Engine, voice, speed or volume changed: from the next phrase.
    fn settings_changed(&self, settings: VoiceSettings);
}

/// Everything the panel shows, read at one moment.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct View {
    pub engine_names: Vec<String>,
    pub engine_index: i32,
    pub voice_names: Vec<String>,
    pub voice_details: Vec<String>,
    pub voice_index: i32,
    pub speed: f64,
    pub volume: i32,
    pub download_visible: bool,
    pub download_text: String,
    pub download_detail: String,
    pub downloading: bool,
    pub progress: f64,
    pub remove_visible: bool,
    pub testing: bool,
    pub note: String,
    pub note_warn: bool,
    pub confirm_text: String,
}

/// The note under the rows for an engine that has nothing to report (contract section 10).
pub fn static_note(engine: EngineId) -> &'static str {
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
            "Online: sends each phrase to Microsoft. If that fails, a Windows voice speaks instead."
        }
    }
}

/// "63 MB": decimal units, as the voice lists show sizes.
pub fn size_text(bytes: u64) -> String {
    if bytes >= 1_000_000_000 {
        format!("{:.1} GB", bytes as f64 / 1e9)
    } else if bytes >= 1_000_000 {
        format!("{:.0} MB", bytes as f64 / 1e6)
    } else if bytes >= 1_000 {
        format!("{:.0} KB", bytes as f64 / 1e3)
    } else {
        format!("{bytes} B")
    }
}

/// The list the Voice row shows for an engine: Windows gets a first row for the voice
/// Windows itself uses.
fn voice_rows(engine: EngineId, voices: Vec<VoiceInfo>) -> Vec<VoiceInfo> {
    if engine != EngineId::Windows {
        return voices;
    }
    let mut rows = vec![VoiceInfo {
        id: String::new(),
        name: DEFAULT_ROW.to_owned(),
        detail: "The voice Windows uses".to_owned(),
        language: String::new(),
        needs_download: false,
        download_bytes: 0,
    }];
    rows.extend(voices);
    rows
}

/// Which row speaks: the saved voice, else the engine's default (S59, S186). The flag is
/// true when the saved voice (or none) fell back to the engine's default voice.
fn chosen_row(engine: EngineId, saved: &str, rows: &[VoiceInfo]) -> (usize, bool) {
    if !saved.is_empty() {
        if let Some(i) = rows.iter().position(|v| v.id == saved) {
            return (i, false);
        }
    }
    let default = gremlin_core::voice::default_voice(engine);
    let i = rows.iter().position(|v| v.id == default).unwrap_or(0);
    (i, true)
}

#[derive(Default)]
struct State {
    downloading: bool,
    done: u64,
    total: u64,
    /// Why the last download, Remove or Test voice did not work; cleared by the next try.
    error: Option<String>,
    /// Microsoft online is waiting for the confirm.
    confirm: bool,
}

/// The panel's backend.
pub struct RustVoiceSettingsBackend {
    config: Arc<dyn ConfigOwner>,
    panel: Arc<dyn VoicePanel>,
    state: Arc<Mutex<State>>,
}

impl RustVoiceSettingsBackend {
    pub fn new(config: Arc<dyn ConfigOwner>, panel: Arc<dyn VoicePanel>) -> Self {
        Self {
            config,
            panel,
            state: Arc::new(Mutex::new(State::default())),
        }
    }

    fn read(&self, name: &str) -> Option<Setting> {
        if !self.config.exists(SECTION, GROUP, name) {
            return None;
        }
        match self.config.value(SECTION, GROUP, name) {
            Ok(value) => Some(value),
            Err(error) => {
                log::error!("Options: voice setting {name} raised: {error}");
                None
            }
        }
    }

    fn write(&self, name: &str, value: Setting) {
        if let Err(error) = self.config.set(SECTION, GROUP, name, value) {
            log::error!("Options: set voice setting {name} raised: {error}");
        }
    }

    /// The five settings as the program uses them: an unknown engine is Windows; a saved
    /// voice of another engine is the engine's default; Speed and Volume stay inside their
    /// limits.
    pub fn settings(&self) -> VoiceSettings {
        let engine = match self.read("engine") {
            Some(Setting::Text(text)) => EngineId::from_key(&text).unwrap_or(EngineId::Windows),
            _ => EngineId::Windows,
        };
        let voice = match self.read("voice") {
            Some(Setting::Text(text)) => match split_voice_key(&text) {
                Some((saved, id)) if saved == engine => id.to_owned(),
                _ => String::new(),
            },
            _ => String::new(),
        };
        let speed = match self.read("speed") {
            Some(Setting::Float(f)) if f.is_finite() => f.clamp(SPEED_MIN, SPEED_MAX),
            Some(Setting::Int(i)) => (i as f64).clamp(SPEED_MIN, SPEED_MAX),
            _ => 1.0,
        };
        let volume_percent = match self.read("volume") {
            Some(Setting::Int(i)) => i.clamp(0, 100) as u8,
            Some(Setting::Float(f)) if f.is_finite() => f.clamp(0.0, 100.0) as u8,
            _ => 100,
        };
        let online_confirmed = matches!(self.read("online-confirmed"), Some(Setting::Bool(true)));
        VoiceSettings {
            engine,
            voice,
            speed,
            volume_percent,
            online_confirmed,
        }
    }

    fn changed(&self) {
        self.panel.settings_changed(self.settings());
    }

    /// The voice rows of the chosen engine and which one speaks.
    fn rows(&self, settings: &VoiceSettings) -> (Vec<VoiceInfo>, usize, bool) {
        let rows = voice_rows(settings.engine, self.panel.voices(settings.engine));
        let (index, fell_back) = chosen_row(settings.engine, &settings.voice, &rows);
        (rows, index, fell_back)
    }

    /// Everything the panel shows now.
    pub fn view(&self) -> View {
        let settings = self.settings();
        let engines = self.panel.engines();
        let engine_names = engines
            .iter()
            .map(|e| {
                if e.needs_files && e.download_bytes > 0 {
                    format!(
                        "{} \u{b7} {} to download",
                        e.label,
                        size_text(e.download_bytes)
                    )
                } else {
                    e.label.clone()
                }
            })
            .collect();
        let engine_index = engines
            .iter()
            .position(|e| e.id == settings.engine)
            .map_or(0, |i| i as i32);

        let (rows, index, fell_back) = self.rows(&settings);
        let voice_names = rows
            .iter()
            .enumerate()
            .map(|(i, v)| {
                if i == index && fell_back && v.name != DEFAULT_ROW {
                    format!("{} {DEFAULT_ROW}", v.name)
                } else {
                    v.name.clone()
                }
            })
            .collect();
        let voice_details = rows.iter().map(|v| v.detail.clone()).collect();
        let chosen = rows.get(index);

        let state = lock(&self.state);
        let downloading = state.downloading;
        let progress = if state.total > 0 {
            (state.done as f64 / state.total as f64).clamp(0.0, 1.0)
        } else {
            0.0
        };
        let mut error = state.error.clone();
        let confirm_text = if state.confirm {
            ONLINE_CONFIRM_TEXT.to_owned()
        } else {
            String::new()
        };
        let (done, total) = (state.done, state.total);
        drop(state);

        let mut download_visible = false;
        let mut download_text = String::new();
        let mut download_detail = String::new();
        let mut remove_visible = false;
        if downloading {
            download_visible = true;
            download_text = format!("Downloading {} of {}", size_text(done), size_text(total));
        } else if let Some(voice) = chosen.filter(|_| settings.engine.needs_files()) {
            match self.panel.plan(settings.engine, &voice.id) {
                Some(plan) => match &plan.refused {
                    Some(reason) => {
                        error.get_or_insert_with(|| reason.clone());
                    }
                    None => {
                        download_visible = true;
                        download_text = format!("Download ({})", size_text(plan.total));
                        download_detail = plan_detail(&plan);
                    }
                },
                None => remove_visible = !voice.needs_download,
            }
        }

        let testing = self.panel.is_testing();
        let (note, note_warn) = match error {
            Some(text) => (text, true),
            None => {
                let panel_note = self.panel.note(settings.engine);
                let fixed = static_note(settings.engine);
                if panel_note.is_empty() {
                    (fixed.to_owned(), false)
                } else {
                    let warn = panel_note != fixed;
                    (panel_note, warn)
                }
            }
        };

        View {
            engine_names,
            engine_index,
            voice_names,
            voice_details,
            voice_index: index as i32,
            speed: settings.speed,
            volume: i32::from(settings.volume_percent),
            download_visible,
            download_text,
            download_detail,
            downloading,
            progress,
            remove_visible,
            testing,
            note,
            note_warn,
            confirm_text,
        }
    }

    /// The engine of row `index` of the Engine list is chosen. Microsoft online asks first
    /// (09 S190): nothing is saved until [`Self::confirm_online`] says yes.
    pub fn choose_engine(&self, index: usize) -> Choice {
        let Some(row) = self.panel.engines().into_iter().nth(index) else {
            return Choice::Done;
        };
        let settings = self.settings();
        if row.id == settings.engine {
            return Choice::Done;
        }
        lock(&self.state).error = None;
        if row.id.online() && !settings.online_confirmed {
            lock(&self.state).confirm = true;
            return Choice::NeedsConfirm(ONLINE_CONFIRM_TEXT.to_owned());
        }
        self.write("engine", Setting::Text(row.id.key().to_owned()));
        self.changed();
        Choice::Done
    }

    /// The answer to the Microsoft online question: yes saves the confirmation and the
    /// engine; no changes nothing.
    pub fn confirm_online(&self, accepted: bool) {
        lock(&self.state).confirm = false;
        if !accepted {
            return;
        }
        self.write("online-confirmed", Setting::Bool(true));
        self.write("engine", Setting::Text(EngineId::Edge.key().to_owned()));
        self.changed();
    }

    /// Row `index` of the Voice list is chosen.
    pub fn choose_voice(&self, index: usize) {
        let settings = self.settings();
        let (rows, _, _) = self.rows(&settings);
        let Some(voice) = rows.get(index) else {
            return;
        };
        lock(&self.state).error = None;
        let stored = if voice.id.is_empty() {
            String::new()
        } else {
            voice_key(settings.engine, &voice.id)
        };
        self.write("voice", Setting::Text(stored));
        self.changed();
    }

    /// Speed, saved when the slider is let go.
    pub fn set_speed(&self, speed: f64) {
        if !speed.is_finite() {
            return;
        }
        let speed = (speed.clamp(SPEED_MIN, SPEED_MAX) * 100.0).round() / 100.0;
        self.write("speed", Setting::Float(speed));
        self.changed();
    }

    /// Volume (0 to 100), saved when the slider is let go.
    pub fn set_volume(&self, volume: i32) {
        self.write("volume", Setting::Int(i64::from(volume.clamp(0, 100))));
        self.changed();
    }

    /// The engine and voice id the Download, Remove and Test voice buttons act on.
    fn target(&self) -> Option<(EngineId, VoiceInfo)> {
        let settings = self.settings();
        let (rows, index, _) = self.rows(&settings);
        rows.into_iter().nth(index).map(|v| (settings.engine, v))
    }

    /// Download (09 S183, S184): starts only because the user clicked it.
    pub fn download(&self) {
        let Some((engine, voice)) = self.target() else {
            return;
        };
        {
            let mut state = lock(&self.state);
            if state.downloading {
                return;
            }
            *state = State {
                downloading: true,
                ..State::default()
            };
        }
        let shared = Arc::clone(&self.state);
        let events: Arc<dyn Fn(DownloadEvent) + Send + Sync> = Arc::new(move |event| {
            let mut state = lock(&shared);
            match event {
                DownloadEvent::Progress { done, total } => {
                    state.done = done;
                    state.total = total;
                }
                DownloadEvent::Finished | DownloadEvent::Cancelled => {
                    state.downloading = false;
                    state.done = 0;
                    state.total = 0;
                }
                DownloadEvent::Failed(reason) => {
                    state.downloading = false;
                    state.done = 0;
                    state.total = 0;
                    state.error = Some(reason);
                }
            }
        });
        if let Err(reason) = self.panel.start_download(engine, &voice.id, events) {
            let mut state = lock(&self.state);
            state.downloading = false;
            state.error = Some(reason);
        }
    }

    pub fn cancel_download(&self) {
        self.panel.cancel_download();
    }

    /// Remove (09 S185): the chosen voice's files, and what no other voice needs.
    pub fn remove(&self) {
        let Some((engine, voice)) = self.target() else {
            return;
        };
        lock(&self.state).error = None;
        if let Err(reason) = self.panel.remove(engine, &voice.id) {
            lock(&self.state).error = Some(reason);
        }
    }

    /// Test voice (09 S188): speaks the sample, or stops it. A voice that still needs a
    /// download says so in the note line; nothing is downloaded.
    pub fn test_voice(&self) {
        if self.panel.is_testing() {
            self.panel.test_voice(Arc::new(|_| {}));
            return;
        }
        lock(&self.state).error = None;
        if let Some((engine, voice)) = self.target() {
            if engine.needs_files() && voice.needs_download {
                lock(&self.state).error = Some(format!(
                    "{} needs a download first ({}). Test voice doesn't download it.",
                    voice.name,
                    size_text(voice.download_bytes)
                ));
                return;
            }
        }
        self.changed();
        let shared = Arc::clone(&self.state);
        self.panel.test_voice(Arc::new(move |result| {
            lock(&shared).error = result.err();
        }));
    }
}

/// "From huggingface.co · CC0": the hosts and the licences of a plan, each once.
fn plan_detail(plan: &DownloadPlan) -> String {
    let mut hosts: Vec<&str> = Vec::new();
    let mut licences: Vec<&str> = Vec::new();
    for item in &plan.items {
        if !hosts.contains(&item.host.as_str()) {
            hosts.push(&item.host);
        }
        if !item.licence.is_empty() && !licences.contains(&item.licence.as_str()) {
            licences.push(&item.licence);
        }
    }
    let mut text = format!("From {}", hosts.join(", "));
    if !licences.is_empty() {
        text.push_str(" \u{b7} ");
        text.push_str(&licences.join(" \u{b7} "));
    }
    text
}

#[cfg(test)]
mod tests;
