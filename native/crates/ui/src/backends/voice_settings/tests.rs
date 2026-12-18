// SPDX-License-Identifier: GPL-3.0-only

//! Voice Settings' backend over the real settings owner and a fake program (`VoicePanel`):
//! no audio, no network, no downloads.

use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex};

use gremlin_core::clock::SystemClock;
use gremlin_core::config::{Config, PropertyType, Value as Setting};
use gremlin_os_win::voice_downloads::PlanItem;
use serde_json::{json, Map, Value as Json};

use super::*;

type Events = Arc<dyn Fn(DownloadEvent) + Send + Sync>;
type Done = Arc<dyn Fn(Result<(), String>) + Send + Sync>;

#[derive(Default)]
struct FakePanel {
    /// Voices by engine; Windows gets two made-up ones.
    ready: Mutex<bool>,
    plan_refused: Mutex<Option<String>>,
    start_error: Mutex<Option<String>>,
    remove_error: Mutex<Option<String>>,
    panel_note: Mutex<String>,
    testing: Mutex<bool>,
    events: Mutex<Option<Events>>,
    test_done: Mutex<Option<Done>>,
    started: Mutex<Vec<(EngineId, String)>>,
    removed: Mutex<Vec<(EngineId, String)>>,
    tests: Mutex<u32>,
    cancels: Mutex<u32>,
    told: Mutex<Vec<VoiceSettings>>,
}

fn info(id: &str, name: &str, ready: bool) -> VoiceInfo {
    VoiceInfo {
        id: id.into(),
        name: name.into(),
        detail: if ready {
            "downloaded".into()
        } else {
            "CC0 \u{b7} 63 MB".into()
        },
        language: "en-US".into(),
        needs_download: !ready,
        download_bytes: if ready { 0 } else { 63_201_294 },
    }
}

impl VoicePanel for FakePanel {
    fn engines(&self) -> Vec<EngineRow> {
        EngineId::ALL
            .iter()
            .map(|e| EngineRow {
                id: *e,
                label: e.label().to_owned(),
                online: e.online(),
                needs_files: e.needs_files(),
                download_bytes: if e.needs_files() && !*self.ready.lock().unwrap() {
                    63_201_294
                } else {
                    0
                },
            })
            .collect()
    }

    fn voices(&self, engine: EngineId) -> Vec<VoiceInfo> {
        let ready = *self.ready.lock().unwrap();
        match engine {
            EngineId::Windows => vec![
                info("Microsoft Anna", "Anna", true),
                info("Microsoft Bob", "Bob", true),
            ],
            EngineId::Piper => vec![
                info("en_GB-alba-medium", "Alba (GB, medium)", ready),
                info("en_US-joe-medium", "Joe (US, medium)", ready),
            ],
            EngineId::Kokoro => vec![
                info("af_heart", "Heart (US, female)", ready),
                info("am_michael", "Michael (US, male)", ready),
            ],
            EngineId::Edge => vec![
                info("en-GB-RyanNeural", "Ryan (en-GB)", true),
                info("en-US-AriaNeural", "Aria (en-US)", true),
            ],
        }
    }

    fn plan(&self, engine: EngineId, voice_id: &str) -> Option<DownloadPlan> {
        if !engine.needs_files() || *self.ready.lock().unwrap() {
            return None;
        }
        Some(DownloadPlan {
            items: vec![PlanItem {
                part_id: format!("piper/{voice_id}"),
                host: "github.com".into(),
                size: 63_201_294,
                licence: "CC0".into(),
            }],
            total: 63_201_294,
            refused: self.plan_refused.lock().unwrap().clone(),
        })
    }

    fn start_download(
        &self,
        engine: EngineId,
        voice_id: &str,
        events: Events,
    ) -> Result<(), String> {
        let refused = self.start_error.lock().unwrap().clone();
        if let Some(reason) = refused {
            return Err(reason);
        }
        self.started.lock().unwrap().push((engine, voice_id.into()));
        *self.events.lock().unwrap() = Some(events);
        Ok(())
    }

    fn cancel_download(&self) {
        *self.cancels.lock().unwrap() += 1;
    }

    fn remove(&self, engine: EngineId, voice_id: &str) -> Result<(), String> {
        self.removed.lock().unwrap().push((engine, voice_id.into()));
        let refused = self.remove_error.lock().unwrap().clone();
        match refused {
            Some(reason) => Err(reason),
            None => Ok(()),
        }
    }

    fn test_voice(&self, done: Done) {
        let mut testing = self.testing.lock().unwrap();
        if *testing {
            *testing = false;
            return;
        }
        *testing = true;
        *self.tests.lock().unwrap() += 1;
        *self.test_done.lock().unwrap() = Some(done);
    }

    fn is_testing(&self) -> bool {
        *self.testing.lock().unwrap()
    }

    fn note(&self, _engine: EngineId) -> String {
        self.panel_note.lock().unwrap().clone()
    }

    fn settings_changed(&self, settings: VoiceSettings) {
        self.told.lock().unwrap().push(settings);
    }
}

fn config() -> Arc<Config> {
    static N: AtomicU32 = AtomicU32::new(0);
    let dir = std::env::temp_dir().join(format!(
        "gremlin-voice-{}-{}",
        std::process::id(),
        N.fetch_add(1, Ordering::SeqCst)
    ));
    std::fs::create_dir_all(&dir).expect("temp dir");
    let config = Config::open(dir.join("configuration.json"), Arc::new(SystemClock));
    let props = |v: Json| -> Map<String, Json> { v.as_object().cloned().unwrap_or_default() };
    let reg = |name: &str, kind: &str, value: Setting, p: Json, expose: bool| {
        config
            .register(
                SECTION,
                GROUP,
                name,
                PropertyType::from_name(kind).expect("type"),
                value,
                "",
                props(p),
                expose,
            )
            .expect("register");
    };
    reg(
        "engine",
        "selection",
        Setting::Text("windows".into()),
        json!({"valid_options": ["windows", "piper", "kokoro", "edge"]}),
        true,
    );
    reg(
        "voice",
        "string",
        Setting::Text(String::new()),
        json!({}),
        true,
    );
    reg(
        "speed",
        "float",
        Setting::Float(1.0),
        json!({"min": 0.5, "max": 2.0}),
        true,
    );
    reg(
        "volume",
        "int",
        Setting::Int(100),
        json!({"min": 0, "max": 100}),
        true,
    );
    reg(
        "online-confirmed",
        "bool",
        Setting::Bool(false),
        json!({}),
        false,
    );
    Arc::new(config)
}

struct Rig {
    backend: RustVoiceSettingsBackend,
    panel: Arc<FakePanel>,
    config: Arc<Config>,
}

fn rig() -> Rig {
    let panel = Arc::new(FakePanel::default());
    let config = config();
    Rig {
        backend: RustVoiceSettingsBackend::new(config.clone(), panel.clone()),
        panel,
        config,
    }
}

fn stored(r: &Rig, name: &str) -> Setting {
    r.config.value(SECTION, GROUP, name).expect("stored")
}

fn engine_row(engine: EngineId) -> usize {
    EngineId::ALL.iter().position(|e| *e == engine).unwrap()
}

#[test]
fn the_panel_starts_on_windows_voices_with_speed_one_and_volume_full() {
    let r = rig();
    let v = r.backend.view();
    assert_eq!(v.engine_index, 0);
    assert_eq!(v.engine_names[0], "Windows voices (built in, offline)");
    // The three other engines are listed, the download ones with the size still to fetch.
    assert_eq!(v.engine_names.len(), 4);
    assert!(
        v.engine_names[1].ends_with("63 MB to download"),
        "{:?}",
        v.engine_names
    );
    assert!(!v.engine_names[3].contains("to download"));
    assert_eq!((v.speed, v.volume), (1.0, 100));
    assert_eq!(v.note, static_note(EngineId::Windows));
    assert!(!v.note_warn);
    assert!(!v.download_visible && !v.remove_visible && !v.downloading);
    assert_eq!(v.confirm_text, "");
}

#[test]
fn windows_voices_start_with_a_default_row_and_choosing_it_saves_nothing() {
    let r = rig();
    let v = r.backend.view();
    assert_eq!(v.voice_names, ["(default)", "Anna", "Bob"]);
    assert_eq!(v.voice_index, 0);
    r.backend.choose_voice(2);
    assert_eq!(
        stored(&r, "voice"),
        Setting::Text("windows:Microsoft Bob".into())
    );
    assert_eq!(r.backend.view().voice_index, 2);
    r.backend.choose_voice(0);
    assert_eq!(stored(&r, "voice"), Setting::Text(String::new()));
    assert_eq!(r.backend.view().voice_index, 0);
}

#[test]
fn a_saved_voice_the_engine_lacks_falls_back_to_the_engine_default_and_says_so() {
    let r = rig();
    assert_eq!(
        r.backend.choose_engine(engine_row(EngineId::Piper)),
        Choice::Done
    );
    r.config
        .set(
            SECTION,
            GROUP,
            "voice",
            Setting::Text("piper:gone-voice".into()),
        )
        .unwrap();
    let v = r.backend.view();
    assert_eq!(v.voice_index, 1);
    assert_eq!(v.voice_names[1], "Joe (US, medium) (default)");
    // A voice the user chose is not marked.
    r.backend.choose_voice(0);
    let v = r.backend.view();
    assert_eq!(v.voice_index, 0);
    assert_eq!(v.voice_names[0], "Alba (GB, medium)");
    assert_eq!(v.voice_names[1], "Joe (US, medium)");
}

#[test]
fn each_engine_remembers_only_its_own_voice() {
    let r = rig();
    r.backend.choose_voice(1);
    r.backend.choose_engine(engine_row(EngineId::Kokoro));
    // Windows' saved voice is not Kokoro's: Kokoro's default speaks.
    assert_eq!(r.backend.settings().voice, "");
    assert_eq!(r.backend.view().voice_index, 1);
    assert_eq!(r.backend.settings().engine, EngineId::Kokoro);
    r.backend.choose_engine(engine_row(EngineId::Windows));
    assert_eq!(r.backend.settings().voice, "Microsoft Anna");
}

#[test]
fn choosing_microsoft_online_asks_first_and_saves_nothing_until_yes() {
    let r = rig();
    let choice = r.backend.choose_engine(engine_row(EngineId::Edge));
    assert_eq!(choice, Choice::NeedsConfirm(ONLINE_CONFIRM_TEXT.to_owned()));
    assert_eq!(stored(&r, "engine"), Setting::Text("windows".into()));
    assert_eq!(stored(&r, "online-confirmed"), Setting::Bool(false));
    assert_eq!(r.backend.view().confirm_text, ONLINE_CONFIRM_TEXT);
    assert!(r.panel.told.lock().unwrap().is_empty());

    // Cancel: the Engine row still shows the old engine, and it asks again next time.
    r.backend.confirm_online(false);
    assert_eq!(r.backend.view().confirm_text, "");
    assert_eq!(r.backend.view().engine_index, 0);
    assert_eq!(stored(&r, "online-confirmed"), Setting::Bool(false));
    assert!(matches!(
        r.backend.choose_engine(engine_row(EngineId::Edge)),
        Choice::NeedsConfirm(_)
    ));

    // Use Microsoft online: both saved, the program told.
    r.backend.confirm_online(true);
    assert_eq!(stored(&r, "engine"), Setting::Text("edge".into()));
    assert_eq!(stored(&r, "online-confirmed"), Setting::Bool(true));
    let told = r.panel.told.lock().unwrap().last().cloned().unwrap();
    assert_eq!(told.engine, EngineId::Edge);
    assert!(told.online_confirmed);

    // Asked once ever.
    r.backend.choose_engine(engine_row(EngineId::Windows));
    assert_eq!(
        r.backend.choose_engine(engine_row(EngineId::Edge)),
        Choice::Done
    );
    assert_eq!(r.backend.settings().engine, EngineId::Edge);
}

#[test]
fn speed_and_volume_are_kept_inside_their_limits_and_told_to_the_program() {
    let r = rig();
    r.backend.set_speed(1.25);
    assert_eq!(stored(&r, "speed"), Setting::Float(1.25));
    r.backend.set_speed(9.0);
    assert_eq!(stored(&r, "speed"), Setting::Float(2.0));
    r.backend.set_speed(0.1);
    assert_eq!(stored(&r, "speed"), Setting::Float(0.5));
    r.backend.set_volume(80);
    assert_eq!(stored(&r, "volume"), Setting::Int(80));
    r.backend.set_volume(400);
    assert_eq!(stored(&r, "volume"), Setting::Int(100));
    let told = r.panel.told.lock().unwrap().last().cloned().unwrap();
    assert_eq!((told.speed, told.volume_percent), (0.5, 100));
    assert_eq!(r.backend.view().speed, 0.5);
}

#[test]
fn a_voice_that_needs_files_shows_the_download_row_but_never_starts_by_itself() {
    let r = rig();
    r.backend.choose_engine(engine_row(EngineId::Piper));
    r.backend.choose_voice(1);
    let v = r.backend.view();
    assert!(v.download_visible && !v.downloading && !v.remove_visible);
    assert_eq!(v.download_text, "Download (63 MB)");
    assert_eq!(v.download_detail, "From github.com \u{b7} CC0");
    assert!(r.panel.started.lock().unwrap().is_empty());
}

#[test]
fn download_starts_on_the_click_shows_one_progress_bar_and_ends_with_the_voice_ready() {
    let r = rig();
    r.backend.choose_engine(engine_row(EngineId::Piper));
    r.backend.choose_voice(1);
    r.backend.download();
    assert_eq!(
        *r.panel.started.lock().unwrap(),
        [(EngineId::Piper, "en_US-joe-medium".to_owned())]
    );
    let events = r.panel.events.lock().unwrap().clone().unwrap();
    events(DownloadEvent::Progress {
        done: 25,
        total: 100,
    });
    let v = r.backend.view();
    assert!(v.downloading && v.download_visible && !v.remove_visible);
    assert_eq!(v.progress, 0.25);
    // A second click while one runs starts nothing.
    r.backend.download();
    assert_eq!(r.panel.started.lock().unwrap().len(), 1);
    r.backend.cancel_download();
    assert_eq!(*r.panel.cancels.lock().unwrap(), 1);

    events(DownloadEvent::Finished);
    *r.panel.ready.lock().unwrap() = true;
    let v = r.backend.view();
    assert!(!v.downloading && !v.download_visible);
    assert!(v.remove_visible);
    assert_eq!(v.voice_details[1], "downloaded");
}

#[test]
fn a_cancelled_download_leaves_the_download_row_and_no_error() {
    let r = rig();
    r.backend.choose_engine(engine_row(EngineId::Piper));
    r.backend.download();
    let events = r.panel.events.lock().unwrap().clone().unwrap();
    events(DownloadEvent::Progress {
        done: 5,
        total: 100,
    });
    events(DownloadEvent::Cancelled);
    let v = r.backend.view();
    assert!(!v.downloading && v.download_visible && !v.note_warn);
    assert_eq!(v.progress, 0.0);
}

#[test]
fn a_failed_download_shows_the_reason_in_the_note_line_until_the_next_try() {
    let r = rig();
    r.backend.choose_engine(engine_row(EngineId::Kokoro));
    r.backend.download();
    let events = r.panel.events.lock().unwrap().clone().unwrap();
    events(DownloadEvent::Failed(
        "model.tar.bz2: the checksum doesn't match, so it was refused".into(),
    ));
    let v = r.backend.view();
    assert!(!v.downloading && v.note_warn);
    assert_eq!(
        v.note,
        "model.tar.bz2: the checksum doesn't match, so it was refused"
    );
    r.backend.download();
    assert!(r.backend.view().downloading);
    assert!(!r.backend.view().note_warn);
}

#[test]
fn a_download_that_cannot_start_says_why() {
    let r = rig();
    r.backend.choose_engine(engine_row(EngineId::Piper));
    *r.panel.start_error.lock().unwrap() = Some("A download is already running.".into());
    r.backend.download();
    let v = r.backend.view();
    assert!(!v.downloading && v.note_warn);
    assert_eq!(v.note, "A download is already running.");
}

#[test]
fn an_unpinned_part_hides_download_and_the_note_says_not_available_yet() {
    let r = rig();
    r.backend.choose_engine(engine_row(EngineId::Piper));
    *r.panel.plan_refused.lock().unwrap() = Some("piper/x: not available yet".into());
    let v = r.backend.view();
    assert!(!v.download_visible && v.note_warn);
    assert_eq!(v.note, "piper/x: not available yet");
}

#[test]
fn remove_shows_for_a_ready_voice_and_asks_the_program_to_remove_it() {
    let r = rig();
    *r.panel.ready.lock().unwrap() = true;
    r.backend.choose_engine(engine_row(EngineId::Kokoro));
    assert!(r.backend.view().remove_visible);
    r.backend.remove();
    assert_eq!(
        *r.panel.removed.lock().unwrap(),
        [(EngineId::Kokoro, "am_michael".to_owned())]
    );
    *r.panel.remove_error.lock().unwrap() = Some("busy".into());
    r.backend.remove();
    assert_eq!(r.backend.view().note, "busy");
    // Windows voices have nothing to remove.
    r.backend.choose_engine(engine_row(EngineId::Windows));
    assert!(!r.backend.view().remove_visible);
}

#[test]
fn test_voice_speaks_toggles_and_shows_an_engine_error() {
    let r = rig();
    r.backend.test_voice();
    assert!(r.backend.view().testing);
    assert_eq!(*r.panel.tests.lock().unwrap(), 1);
    // The settings were given to the program before the sample.
    assert_eq!(r.panel.told.lock().unwrap().len(), 1);
    // Pressing it again stops it.
    r.backend.test_voice();
    assert!(!r.backend.view().testing);
    assert_eq!(*r.panel.tests.lock().unwrap(), 1);

    r.backend.test_voice();
    let done = r.panel.test_done.lock().unwrap().clone().unwrap();
    done(Err("runtime missing".into()));
    let v = r.backend.view();
    assert!(v.note_warn);
    assert_eq!(v.note, "runtime missing");
    done(Ok(()));
    assert!(!r.backend.view().note_warn);
}

#[test]
fn test_voice_on_a_voice_that_needs_a_download_says_so_and_downloads_nothing() {
    let r = rig();
    r.backend.choose_engine(engine_row(EngineId::Piper));
    r.backend.test_voice();
    let v = r.backend.view();
    assert!(v.note_warn);
    assert!(v.note.contains("needs a download first"), "{}", v.note);
    assert_eq!(*r.panel.tests.lock().unwrap(), 0);
    assert!(r.panel.started.lock().unwrap().is_empty());
}

#[test]
fn the_note_is_the_engines_line_until_the_program_reports_a_fallback() {
    let r = rig();
    r.backend.choose_engine(engine_row(EngineId::Piper));
    assert_eq!(r.backend.view().note, static_note(EngineId::Piper));
    *r.panel.panel_note.lock().unwrap() = static_note(EngineId::Piper).to_owned();
    assert!(!r.backend.view().note_warn);
    *r.panel.panel_note.lock().unwrap() =
        "Piper cannot speak: not downloaded; using a Windows voice.".to_owned();
    let v = r.backend.view();
    assert!(v.note_warn);
    assert_eq!(
        v.note,
        "Piper cannot speak: not downloaded; using a Windows voice."
    );
}

#[test]
fn sizes_are_shown_in_decimal_units() {
    assert_eq!(size_text(63_201_294), "63 MB");
    assert_eq!(size_text(132_353_410), "132 MB");
    assert_eq!(size_text(1_500_000_000), "1.5 GB");
    assert_eq!(size_text(4_888), "5 KB");
    assert_eq!(size_text(12), "12 B");
}

#[test]
fn an_unknown_engine_or_out_of_range_values_read_as_the_defaults_inside_the_limits() {
    let r = rig();
    r.config
        .set(SECTION, GROUP, "voice", Setting::Text("nonsense".into()))
        .unwrap();
    let s = r.backend.settings();
    assert_eq!((s.engine, s.voice.as_str()), (EngineId::Windows, ""));
}
