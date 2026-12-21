// SPDX-License-Identifier: GPL-3.0-only

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::Arc;

use gremlin_core::clock::{Clock, SystemClock};
use gremlin_core::config::{Config, PropertyType, Value as Setting};
use gremlin_core::notices::hub::Hub;
use gremlin_core::notices::{MainThread, NoticeHub};
use gremlin_core::output::{HostCall, HostRecorder};
use gremlin_ui::options_window::{EntryRole, Key, OptionsBackend, Value};

use super::*;
use crate::runtime::hosts::Hosts;
use crate::runtime::main_jobs::MainJobs;

/// A Run key and Startup Apps record in memory that count their calls.
#[derive(Clone, Default)]
struct Registry {
    value: Arc<Mutex<Option<String>>>,
    approved: Arc<Mutex<Option<Vec<u8>>>>,
    broken: Arc<Mutex<bool>>,
    calls: Arc<AtomicU32>,
}

impl Store for Registry {
    fn get(&self, _name: &str) -> io::Result<Option<String>> {
        self.calls.fetch_add(1, Ordering::SeqCst);
        if *lock(&self.broken) {
            return Err(io::Error::from_raw_os_error(5));
        }
        Ok(lock(&self.value).clone())
    }

    fn set(&self, _name: &str, value: &str) -> io::Result<()> {
        *lock(&self.value) = Some(value.to_owned());
        Ok(())
    }

    fn delete(&self, _name: &str) -> io::Result<()> {
        *lock(&self.value) = None;
        Ok(())
    }
}

impl ApprovedStore for Registry {
    fn get(&self, _name: &str) -> io::Result<Option<Vec<u8>>> {
        Ok(lock(&self.approved).clone())
    }
}

const EXE: &str = "C:\\Program Files\\Gremlin\\gremlin.exe";

fn startup(registry: &Registry) -> (ProgramStartup, RecordingOpener) {
    let opener = RecordingOpener::default();
    let startup = ProgramStartup::with_parts(
        Some(Box::new(registry.clone())),
        Box::new(registry.clone()),
        Box::new(opener.clone()),
        Path::new(EXE),
    );
    (startup, opener)
}

#[test]
fn start_with_windows_follows_the_sign_in_list_and_writes_this_exe() {
    let registry = Registry::default();
    let (startup, _) = startup(&registry);
    assert_eq!(startup.read(), Some(false));
    assert_eq!(startup.note(), None);
    assert!(startup.write(true));
    assert_eq!(
        lock(&registry.value).as_deref(),
        Some("\"C:\\Program Files\\Gremlin\\gremlin.exe\" --start-minimized")
    );
    assert_eq!(startup.read(), Some(true));
    assert!(startup.write(false));
    assert_eq!(*lock(&registry.value), None);
    assert_eq!(startup.read(), Some(false));
}

#[test]
fn an_entry_switched_off_in_windows_shows_its_note_and_only_opens_windows_settings() {
    let registry = Registry::default();
    *lock(&registry.value) = Some("old command".into());
    *lock(&registry.approved) = Some(vec![3, 0, 0, 0]);
    let (startup, opener) = startup(&registry);
    assert_eq!(startup.read(), Some(false));
    assert_eq!(
        startup.note().as_deref(),
        Some("Turned off in Windows' Startup Apps")
    );
    assert!(!startup.write(true), "the switch goes back");
    assert_eq!(opener.opened(), vec!["ms-settings:startupapps".to_owned()]);
    assert_eq!(
        lock(&registry.value).as_deref(),
        Some("old command"),
        "the entry stays as it is"
    );
    assert!(startup.write(false), "switching it off is ours to do");
    assert_eq!(*lock(&registry.value), None);
}

#[test]
fn a_blocked_run_key_shows_the_stored_value_and_changes_nothing() {
    let startup = ProgramStartup::with_parts(
        None,
        Box::new(NoApprovedRecord),
        Box::new(RecordingOpener::default()),
        Path::new(EXE),
    );
    assert_eq!(startup.read(), None);
    assert_eq!(startup.note(), None);
    assert!(!startup.write(true));
}

#[test]
fn a_run_key_that_cannot_be_read_falls_back_to_the_stored_value() {
    let registry = Registry::default();
    *lock(&registry.broken) = true;
    let (startup, _) = startup(&registry);
    assert_eq!(startup.read(), None);
    assert_eq!(startup.note(), None);
    assert!(!startup.write(true));
    assert_eq!(*lock(&registry.value), None);
}

#[test]
fn test_mode_startup_is_in_memory_and_never_the_real_run_key() {
    let first = ProgramStartup::fake(Path::new(EXE));
    assert_eq!(first.read(), Some(false));
    assert!(first.write(true));
    assert_eq!(first.read(), Some(true));
    // Another one starts off: nothing was written outside the first.
    assert_eq!(ProgramStartup::fake(Path::new(EXE)).read(), Some(false));
    // Under a cargo test the real store refuses, so the real one shows the stored value.
    let real = ProgramStartup::real(Path::new(EXE));
    assert_eq!(real.read(), None);
    assert!(!real.write(true));
}

fn recording_host() -> (Host, HostRecorder) {
    let main = Arc::new(MainJobs::default());
    let recorder = HostRecorder::new();
    let (hosts, _) = Hosts::recording(&recorder, main as Arc<dyn MainThread>);
    (Host::new(hosts), recorder)
}

/// Test mode's Voice Settings panel (contract section 10): two made-up Windows voices, no
/// engine, no downloads, nothing spoken; saved settings are only recorded. Fails on the old
/// code: there was no `ProgramVoice` (only `ProgramSpeech` with voice names).
#[test]
fn test_mode_voice_panel_lists_made_up_voices_and_only_records_the_settings() {
    use gremlin_core::voice::{EngineId, VoiceSettings};
    use gremlin_ui::backends::voice_settings::VoicePanel;

    let (host, recorder) = recording_host();
    let panel = ProgramVoice::new(host, VoiceSettings::default());
    let ids: Vec<String> = panel
        .voices(EngineId::Windows)
        .into_iter()
        .map(|v| v.id)
        .collect();
    assert_eq!(ids, FAKE_VOICES.map(String::from).to_vec());
    assert!(panel.voices(EngineId::Piper).is_empty());
    let engines: Vec<EngineId> = panel.engines().into_iter().map(|row| row.id).collect();
    assert_eq!(engines, EngineId::ALL.to_vec());
    assert_eq!(panel.plan(EngineId::Piper, ""), None);
    assert!(panel
        .start_download(EngineId::Piper, "", Arc::new(|_| {}))
        .is_err());
    assert!(panel.remove(EngineId::Piper, "").is_err());
    let answers = Arc::new(Mutex::new(Vec::new()));
    let sink = Arc::clone(&answers);
    panel.test_voice(Arc::new(move |r| lock(&sink).push(r)));
    assert_eq!(lock(&answers).len(), 1, "answered at once");
    assert!(lock(&answers)[0].is_err(), "test mode speaks nothing");
    assert!(!panel.is_testing());
    assert_eq!(
        panel.note(EngineId::Windows),
        "Voices installed in Windows. Nothing is downloaded or sent."
    );
    let settings = VoiceSettings {
        engine: EngineId::Piper,
        voice: "en_GB-alba-medium".into(),
        ..VoiceSettings::default()
    };
    panel.settings_changed(settings.clone());
    assert_eq!(recorder.calls(), vec![HostCall::Voice(settings)]);
}

struct Listed(Vec<&'static str>);

impl ProcessSource for Listed {
    fn processes(&self, _wanted: Option<&std::collections::HashSet<String>>) -> Vec<Program> {
        self.0.iter().map(|p| ((*p).to_owned(), None)).collect()
    }
}

#[test]
fn the_process_list_is_normalised_with_slashes_sorted_and_unique() {
    let list = ProgramProcesses {
        source: Box::new(Listed(vec![
            "C:\\b\\x.exe",
            "C:/a/y.exe",
            "C:\\b\\.\\x.exe",
            "C:\\b\\x.exe",
        ])),
    };
    assert_eq!(list.processes(), vec!["C:/a/y.exe", "C:/b/x.exe"]);
    assert_eq!(
        ProgramProcesses::fake().processes(),
        vec!["C:/Games/Test Game/game.exe"]
    );
}

#[test]
fn the_rows_are_the_registered_option_rows_of_the_python_program() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../test/golden_files/options_backend.json");
    let golden: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
    let expected: Vec<RowOption> = golden["rows"]
        .as_array()
        .unwrap()
        .iter()
        .map(|r| RowOption {
            key: (
                r["key"][0].as_str().unwrap().into(),
                r["key"][1].as_str().unwrap().into(),
                r["key"][2].as_str().unwrap().into(),
            ),
            description: r["description"].as_str().unwrap().into(),
            qml_path: r["qml"].as_str().unwrap().into(),
        })
        .collect();
    assert_eq!(rows(), expected);
}

#[test]
fn the_qml_search_path_names_are_resolved_to_the_programs_qml_folder() {
    // The old program resolves `qml:Name.qml` through the `qml` search path; Qt in the Rust program
    // needs the file URL itself ("file:///qml:Name.qml" fails to load).
    let rows = rows_in(Path::new("C:\\prog dir"));
    let log = rows
        .iter()
        .find(|r| r.key.2 == "debug")
        .expect("the log level row");
    assert_eq!(log.qml_path, "file:///C:/prog dir/qml/OptionLogLevel.qml");
    assert!(rows.iter().all(|r| !r.qml_path.contains("qml:")));
}

fn temp_dir(tag: &str) -> PathBuf {
    let dir =
        std::env::temp_dir().join(format!("gremlin-app-options-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

#[test]
fn the_window_backend_over_test_mode_reads_and_writes_only_fakes() {
    let dir = temp_dir("window");
    let config = Arc::new(Config::open(
        dir.join("configuration.json"),
        Arc::new(SystemClock) as Arc<dyn Clock>,
    ));
    // The program registers no settings yet (page 14, WIRE-5 gap); this test registers the one
    // it touches, as the old program's modules do.
    config
        .register(
            "global",
            "general",
            "start-with-windows",
            PropertyType::Bool,
            Setting::Bool(false),
            "",
            Default::default(),
            true,
        )
        .unwrap();
    let main = Arc::new(MainJobs::default());
    let notices: Arc<dyn NoticeHub> = Arc::new(Hub::new(Arc::clone(&main) as Arc<dyn MainThread>));
    let (host, recorder) = recording_host();
    let backend = backend(
        config,
        notices,
        host,
        Path::new(EXE),
        Path::new("C:/prog"),
        true,
    );

    assert_eq!(backend.processes(), vec!["C:/Games/Test Game/game.exe"]);
    assert!(recorder.calls().is_empty());

    let key: Key = (
        "global".into(),
        "general".into(),
        "start-with-windows".into(),
    );
    assert_eq!(
        backend.entry_value(&key, EntryRole::Value),
        Value::Bool(false)
    );
    assert_eq!(backend.set_entry(&key, Value::Bool(true)), Some(true));
    assert_eq!(
        backend.entry_value(&key, EntryRole::Value),
        Value::Bool(true),
        "the in-memory entry answers, not Windows' Run key"
    );
    let _ = std::fs::remove_dir_all(dir);
}
