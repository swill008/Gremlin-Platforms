// SPDX-License-Identifier: GPL-3.0-only

//! The open profile's owner against the old program's saved answers: `testdata/expected.json` holds
//! saved answers, kept by hand (first recorded from commit 4cb9187a's
//! the old program's profile and recovery code, with the Backend's restore rule, over
//! fakes); each scenario is replayed here step by step and every answer, event,
//! file and recovery copy compared. Then the races: a save during a load, an outside edit
//! while saving, a recovery tick during a save.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime};

use gremlin_core::clock::{Clock, VirtualClock};
use gremlin_core::fingerprint::{profile_recovery_key, python_json_dumps_sorted, sha1_hex};
use gremlin_core::library_profiles::{ProfileFiles, ProfileHistory};
use gremlin_core::notices::hub::Hub;
use gremlin_core::notices::{Delivery, Notice, NoticeHub, Topic};
use gremlin_core::profile_model::OutsideEdits;
use gremlin_core::recovery::{ProfileRecovery, StdFs};
use gremlin_core::sync::lock;
use gremlin_core::threads;
use serde_json::{json, Value};

use super::*;
use crate::runtime::main_jobs::MainJobs;

const EXPECTED: &str = include_str!("testdata/expected.json");
const STICK: &str = "11111111-1111-4111-8111-111111111111";
/// 2026-12-11 10:30:00 UTC, the record's clock.
const T0: u64 = 1_796_985_000;

/// A temporary folder of its own, removed after.
pub(crate) struct TempDir(pub PathBuf);

impl TempDir {
    pub(crate) fn new(tag: &str) -> Self {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let path = std::env::temp_dir().join(format!(
            "gremlin-profile-host-{tag}-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::SeqCst)
        ));
        let _ = std::fs::remove_dir_all(&path);
        std::fs::create_dir_all(&path).unwrap();
        Self(path)
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// `os.path.normcase`: lower case, backslashes.
fn normcase(text: &str) -> String {
    text.to_lowercase().replace('/', "\\")
}

/// The recovery key's hash part (it follows the run's folder) as `{KEY}`.
fn keyless(text: &str) -> String {
    let mut out = String::new();
    let bytes: Vec<char> = text.chars().collect();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == '-'
            && i + 17 < bytes.len() + 1
            && bytes.get(i + 17) == Some(&'.')
            && bytes[i + 1..i + 17].iter().all(|c| c.is_ascii_hexdigit())
        {
            out.push_str("-{KEY}");
            i += 17;
            continue;
        }
        out.push(bytes[i]);
        i += 1;
    }
    out
}

fn scrub(value: Value) -> Value {
    match value {
        Value::String(s) => Value::String(keyless(&s)),
        Value::Array(items) => Value::Array(items.into_iter().map(scrub).collect()),
        Value::Object(map) => Value::Object(map.into_iter().map(|(k, v)| (k, scrub(v))).collect()),
        other => other,
    }
}

/// The world the owner works in, recording what it sends outside itself.
pub(crate) struct TestEnv {
    pub root: PathBuf,
    pub events: Mutex<Vec<Value>>,
    pub other_unsaved: AtomicBool,
    pub fail: Mutex<serde_json::Map<String, Value>>,
    pub bindings_notified: AtomicUsize,
    /// This world's outside edit count: other tests in the process don't move it.
    pub outside: Arc<OutsideEdits>,
    /// Tells whether a Run is going (`editing_locked`); none: never.
    pub run_going: Mutex<Option<Arc<dyn Fn() -> bool + Send + Sync>>>,
    /// The Logical Device control types a new action asked to have made (`ensure_logical`).
    pub ensured: Mutex<Vec<InputType>>,
}

impl TestEnv {
    pub(crate) fn new(root: &Path) -> Arc<Self> {
        Arc::new(Self {
            root: root.to_path_buf(),
            events: Mutex::new(Vec::new()),
            other_unsaved: AtomicBool::new(false),
            fail: Mutex::new(serde_json::Map::new()),
            bindings_notified: AtomicUsize::new(0),
            outside: Arc::new(OutsideEdits::default()),
            run_going: Mutex::new(None),
            ensured: Mutex::new(Vec::new()),
        })
    }

    pub(crate) fn shown(&self, text: &str) -> String {
        let root = self.root.to_string_lossy().into_owned();
        text.replace(&root, "{ROOT}")
            .replace(&normcase(&root), "{ROOT}")
    }

    fn push(&self, event: Value) {
        lock(&self.events).push(event);
    }
}

impl ProfileEnv for TestEnv {
    fn options_macro_delay(&self) -> f64 {
        0.05
    }

    fn ensure_logical(&self, kind: InputType) -> Option<(i64, String)> {
        lock(&self.ensured).push(kind);
        None
    }

    fn connected_name(&self, device_id: &str) -> Option<String> {
        (normalize_uuid(device_id) == STICK).then(|| "Test Stick".to_owned())
    }

    fn other_unsaved(&self) -> bool {
        self.other_unsaved.load(Ordering::SeqCst)
    }

    fn editing_locked(&self) -> bool {
        lock(&self.run_going).as_ref().is_some_and(|going| going())
    }

    fn save_other(&self, file: OtherFile) -> Result<(), StepFailure> {
        let key = match file {
            OtherFile::Logical => "logical",
            OtherFile::Osc => "osc",
            OtherFile::Layouts => "layouts",
        };
        self.push(json!(["save_other", key]));
        let Some(spec) = lock(&self.fail).get(key).cloned() else {
            return Ok(());
        };
        let text = |k: &str| spec[k].as_str().map(str::to_owned);
        let os = !spec["filename"].is_null() || !spec["strerror"].is_null();
        Err(StepFailure {
            filename: text("filename"),
            strerror: text("strerror"),
            text: text("text").unwrap_or_default(),
            class: if os { "OSError" } else { "RuntimeError" }.to_owned(),
        })
    }

    fn other_path(&self, file: OtherFile) -> Option<PathBuf> {
        match file {
            OtherFile::Logical => Some(self.root.join("modules/Logical Device/module.json")),
            OtherFile::Osc => Some(self.root.join("modules/OSC/module.json")),
            OtherFile::Layouts => None,
        }
    }

    fn trace(&self, action: &str, window: &str, function: &str, path: &Path, result: &str) {
        let shown = self.shown(&normcase(&path.to_string_lossy()));
        self.push(json!(["trace", action, window, function, shown, result]));
    }

    fn notify_bindings(&self) {
        self.bindings_notified.fetch_add(1, Ordering::SeqCst);
    }

    fn outside_edits(&self) -> Arc<OutsideEdits> {
        Arc::clone(&self.outside)
    }
}

/// History's record and Search's re-read, as events.
pub(crate) struct TestHistory(pub Arc<TestEnv>);

impl ProfileHistory for TestHistory {
    fn note_saved(&self, path: &str) {
        self.0.push(json!(["note_saved", self.0.shown(path)]));
    }

    fn record_save(
        &self,
        path: &str,
        before: Option<&str>,
        text: &str,
        _by_api: &[gremlin_core::profile_model::InputKey],
    ) {
        self.0.push(json!([
            "record_save",
            self.0.shown(path),
            before.map(|b| sha1_hex(b.as_bytes(), 40)),
            sha1_hex(text.as_bytes(), 40)
        ]));
    }
}

pub(crate) fn cwd() -> String {
    std::env::current_dir()
        .map(|p| p.to_string_lossy().into_owned())
        .unwrap_or_default()
}

pub(crate) struct World {
    pub dir: TempDir,
    pub env: Arc<TestEnv>,
    pub clock: VirtualClock,
    pub hub: Arc<Hub>,
    pub main: Arc<MainJobs>,
    pub host: Arc<ProfileHost>,
    /// TEST-RULES: see [`World::rules_off`].
    pub rules_off: std::sync::atomic::AtomicBool,
}

impl World {
    /// TEST-RULES: the open profile's rule problems (the library holds what the inputs use,
    /// the modes and bindings hold together). A test that builds damage on purpose calls
    /// `rules_off` first.
    pub(crate) fn rules_problems(&self) -> Vec<String> {
        self.host.with_open(|model| {
            gremlin_core::rules::profile_model(model, &gremlin_core::rules::ProfileEnv::default())
        })
    }

    /// TEST-RULES: this test builds damage on purpose; the end-of-test check is left out.
    pub(crate) fn rules_off(&self) {
        self.rules_off.store(true, Ordering::SeqCst);
    }
}

impl Drop for World {
    fn drop(&mut self) {
        if !self.rules_off.load(Ordering::SeqCst) {
            gremlin_core::rules::fail_on_damage(&self.rules_problems(), "in the test's profile");
        }
    }
}

pub(crate) fn world(tag: &str, offset_seconds: i32) -> World {
    crate::test_registry::ensure_registry();
    let dir = TempDir::new(tag);
    let env = TestEnv::new(&dir.0);
    let clock = VirtualClock::new(
        SystemTime::UNIX_EPOCH + Duration::from_secs(T0),
        Duration::ZERO,
    );
    let main = Arc::new(MainJobs::default());
    let hub = Arc::new(Hub::new(
        Arc::clone(&main) as Arc<dyn gremlin_core::notices::MainThread>
    ));
    let shared: Arc<dyn Clock> = Arc::new(clock.clone());
    let recovery = ProfileRecovery::new(
        dir.0.join("recovery"),
        Box::new(StdFs),
        Arc::clone(&shared),
        &cwd(),
    )
    .with_offset_seconds(offset_seconds);
    let host = ProfileHost::new(
        Arc::clone(&env) as Arc<dyn ProfileEnv>,
        Arc::new(TestHistory(Arc::clone(&env))),
        Arc::new(AppProfileFiles::new(
            dir.0.clone(),
            Vec::new(),
            Arc::clone(&shared),
        )),
        Arc::clone(&hub) as Arc<dyn NoticeHub>,
        shared,
        recovery,
        &cwd(),
    );
    World {
        dir,
        env,
        clock,
        hub,
        main,
        host,
        rules_off: std::sync::atomic::AtomicBool::new(false),
    }
}

fn copies(world: &World) -> Vec<Value> {
    let folder = world.dir.0.join("recovery");
    let mut names: Vec<PathBuf> = std::fs::read_dir(&folder)
        .map(|d| d.filter_map(|e| e.ok().map(|e| e.path())).collect())
        .unwrap_or_default();
    names.sort();
    let mut out: Vec<Value> = names
        .iter()
        .map(|item| {
            let text = std::fs::read_to_string(item).unwrap();
            let Ok(Value::Object(doc)) = serde_json::from_str::<Value>(&text) else {
                return json!({"damaged": true});
            };
            let path = doc["path"].as_str().unwrap_or_default();
            let key = profile_recovery_key(path, &cwd());
            json!({
                "name_is_key": item.file_name().unwrap().to_string_lossy() == format!("{key}.json"),
                "path": world.env.shown(path),
                "savedAt": doc["savedAt"],
                "xml_sha1": sha1_hex(doc["xml"].as_str().unwrap_or_default().as_bytes(), 40),
            })
        })
        .collect();
    out.sort_by_key(python_json_dumps_sorted);
    out
}

fn full(world: &World, name: &str) -> Option<PathBuf> {
    (!name.is_empty()).then(|| world.dir.0.join(name))
}

fn text_of(path: Option<&PathBuf>) -> Option<String> {
    path.map(|p| p.to_string_lossy().into_owned())
}

/// One step of a scenario: the answer, as the generator writes it.
fn step(world: &World, op: &[Value]) -> Value {
    let host = &world.host;
    let kind = op[0].as_str().unwrap();
    let arg = |i: usize| op[i].as_str().unwrap_or_default().to_owned();
    match kind {
        "new" => {
            host.open_new();
            Value::Null
        }
        "unsaved" => json!([host.looks_unsaved(), host.has_unsaved_changes()]),
        "tick" => {
            host.keep_recovery_copy();
            Value::Null
        }
        "advance" => {
            world
                .clock
                .step(Duration::from_secs(op[1].as_u64().unwrap()));
            Value::Null
        }
        "edit_macro_delay" => {
            let delay = op[1].as_f64().unwrap();
            host.with_open(|m| m.edit_settings(|s| s.macro_default_delay = Some(delay)));
            Value::Null
        }
        "edit_startup" => {
            let mode = arg(1);
            host.with_open(|m| m.edit_settings(|s| s.startup_mode = mode));
            Value::Null
        }
        "other_unsaved" => {
            world
                .env
                .other_unsaved
                .store(op[1].as_bool().unwrap(), Ordering::SeqCst);
            Value::Null
        }
        "fail_other" => {
            *lock(&world.env.fail) = op[1].as_object().unwrap().clone();
            Value::Null
        }
        "save" => {
            let path = world.dir.0.join(arg(1));
            let mut answer = match host.save(&path) {
                Ok(()) => json!({"ok": true}),
                Err(SaveIssue::Incomplete { message, failed }) => {
                    json!({"incomplete": message, "failed": failed})
                }
                Err(other) => panic!("{other:?}"),
            };
            let data = std::fs::read(&path).unwrap();
            answer["file"] = json!({"sha1": sha1_hex(&data, 40), "length": data.len()});
            host.set_profile_path(Some(path));
            answer
        }
        "load" => match host.load(&world.dir.0.join(arg(1))) {
            Ok(warnings) => json!({"ok": true, "warnings": warnings}),
            Err(error) => json!(error.to_string()),
        },
        "profile_names" => json!(host.profile_names()),
        "mode_names" => json!(host.mode_names()),
        "unfinished" => json!(host.unfinished_actions()),
        "snapshot" => match host.snapshot_text() {
            Ok(text) => json!({"sha1": sha1_hex(text.as_bytes(), 40)}),
            Err(error) => json!(error.to_string()),
        },
        "recovery_saved" => {
            host.recovery_saved(text_of(full(world, &arg(1)).as_ref()).as_deref());
            Value::Null
        }
        "forget_session" => {
            host.recovery_forget_session();
            Value::Null
        }
        "discard" => {
            host.discard_recovery(text_of(full(world, &arg(1)).as_ref()).as_deref());
            Value::Null
        }
        "offer" => match host.recovery_offer_for(text_of(full(world, &arg(1)).as_ref()).as_deref())
        {
            None => Value::Null,
            Some(offer) => json!({
                "path": world.env.shown(&offer.path),
                "name": offer.name,
                "savedAt": offer.saved_at,
            }),
        },
        "crash_copy" => {
            // The scaffolding the generator uses: an earlier session's copy.
            let path = full(world, &arg(1));
            let mut model = match &path {
                Some(p) => {
                    world.env.trace("READ", "Profile", "from_xml", p, "ok");
                    let text = std::fs::read_to_string(p).unwrap();
                    ProfileModel::load(&text, Some(p.clone()), &host.load_context()).unwrap()
                }
                None => {
                    let mut m = ProfileModel::new();
                    m.set_rules(host.load_context().rules);
                    m.mark_clean();
                    m
                }
            };
            let delay = op[3].as_f64().unwrap();
            model.edit_settings(|s| s.macro_default_delay = Some(delay));
            let xml = model.xml_text_keeping_unfinished();
            let where_ = text_of(path.as_ref()).unwrap_or_default();
            let doc = json!({"path": where_, "savedAt": op[4], "xml": xml});
            let key = profile_recovery_key(&where_, &cwd());
            let target = world.dir.0.join("recovery").join(format!("{key}.json"));
            std::fs::create_dir_all(target.parent().unwrap()).unwrap();
            std::fs::write(&target, doc.to_string()).unwrap();
            json!({"xml_sha1": sha1_hex(xml.as_bytes(), 40)})
        }
        "damaged_copy" => {
            let where_ = text_of(full(world, &arg(1)).as_ref()).unwrap_or_default();
            let key = profile_recovery_key(&where_, &cwd());
            let target = world.dir.0.join("recovery").join(format!("{key}.json"));
            std::fs::create_dir_all(target.parent().unwrap()).unwrap();
            std::fs::write(&target, "{not json").unwrap();
            Value::Null
        }
        "restore" => {
            let where_ = text_of(full(world, &arg(1)).as_ref()).unwrap_or_default();
            let outcome = host.read_recovery(&where_);
            host.adopt_restored();
            json!(match outcome {
                RestoreOutcome::Refused => "refused",
                RestoreOutcome::Unreadable => "unreadable",
                RestoreOutcome::Restored => "restored",
            })
        }
        other => panic!("unknown op {other}"),
    }
}

#[test]
fn every_scenario_matches_the_saved_answers() {
    let expected: Value = serde_json::from_str(EXPECTED).unwrap();
    let offset = i32::try_from(expected["utc_offset_seconds"].as_i64().unwrap()).unwrap();
    for scenario in expected["scenarios"].as_array().unwrap() {
        let name = scenario["name"].as_str().unwrap();
        let world = world(name, offset);
        for (file, text) in scenario["files"].as_object().unwrap() {
            std::fs::write(world.dir.0.join(file), text.as_str().unwrap()).unwrap();
        }
        for (index, want) in scenario["steps"].as_array().unwrap().iter().enumerate() {
            lock(&world.env.events).clear();
            let op = want["op"].as_array().unwrap();
            let answer = step(&world, op);
            let got = json!({
                "op": op,
                "answer": answer,
                "events": lock(&world.env.events).clone(),
                "copies": copies(&world),
            });
            assert_eq!(
                scrub(got),
                scrub(want.clone()),
                "{name} step {index} {op:?}"
            );
        }
    }
}

#[test]
fn the_known_action_types_are_the_v17_kinds() {
    let expected: Value = serde_json::from_str(EXPECTED).unwrap();
    let python: Vec<String> = expected["known_action_types"]
        .as_array()
        .unwrap()
        .iter()
        .map(|t| t.as_str().unwrap().to_owned())
        .collect();
    assert_eq!(known_action_types(), python);
    assert_eq!(expected["options_macro_delay"], json!(0.05));
}

#[test]
fn failed_file_reads_the_error_as_python_does() {
    let os = StepFailure {
        filename: Some("C:\\x\\logical.json".into()),
        strerror: Some("Access is denied".into()),
        text: "[WinError 5] Access is denied".into(),
        class: "PermissionError".into(),
    };
    assert_eq!(
        failed_file("the file", None, &os),
        "the file (logical.json): Access is denied"
    );
    let plain = StepFailure {
        text: String::new(),
        class: "RuntimeError".into(),
        ..StepFailure::default()
    };
    assert_eq!(
        failed_file(
            "OSC's file",
            Some(Path::new("C:/m/OSC/module.json")),
            &plain
        ),
        "OSC's file (module.json): RuntimeError"
    );
    assert_eq!(
        failed_file("a layout", None, &plain),
        "a layout: RuntimeError"
    );
}

#[test]
fn a_profile_that_cant_be_written_says_why_and_stays_unsaved() {
    let w = world("unwritable", 0);
    w.host
        .with_open(|m| m.edit_settings(|s| s.macro_default_delay = Some(0.3)));
    // A folder where the file should be: the write is refused.
    let path = w.dir.0.join("taken.xml");
    std::fs::create_dir_all(&path).unwrap();
    let Err(SaveIssue::Failed { class, text }) = w.host.save(&path) else {
        panic!("saved over a folder");
    };
    assert!(class.ends_with("Error"), "{class}");
    assert!(
        text.starts_with("[Errno") || text.starts_with("[WinError"),
        "{text}"
    );
    assert!(w.host.has_unsaved_changes());
    assert_eq!(w.host.profile_path(), None);
    // Nothing went to History, Search or the other files.
    assert!(lock(&w.env.events).is_empty());
}

#[test]
fn a_file_that_isnt_there_is_a_missing_file_error() {
    let w = world("missing", 0);
    let issue = w.host.load(&w.dir.0.join("gone.xml")).unwrap_err();
    assert!(matches!(issue, ProfileLoadError::FileMissing(_)), "{issue}");
    assert!(
        issue
            .detail()
            .starts_with("[Errno 2] No such file or directory: '"),
        "{issue}"
    );
    // The open profile stays.
    assert_eq!(w.host.profile_path(), None);
}

// ---- notices and the device list's hooks -------------------------------------------

#[test]
fn a_library_change_announces_once_unless_it_said_so_itself() {
    let w = world("announce", 0);
    let heard = Arc::new(Mutex::new(Vec::new()));
    for topic in [Topic::ConfigChanged, Topic::ProfileChanged] {
        let h = Arc::clone(&heard);
        w.hub.subscribe(
            topic,
            Delivery::Auto,
            Arc::new(move |n: &Notice| lock(&h).push(n.topic())),
        );
    }
    let open: &dyn OpenProfile = w.host.as_ref();
    open.with(&mut |_| {});
    open.announce();
    w.main.run_pending();
    assert_eq!(
        *lock(&heard),
        vec![Topic::ConfigChanged, Topic::ProfileChanged]
    );
    assert_eq!(w.env.bindings_notified.load(Ordering::SeqCst), 1);
    // A change that sent profileChanged itself (a Device Pack import) isn't announced again.
    lock(&heard).clear();
    let hub = Arc::clone(&w.hub);
    open.with(&mut |_| {
        hub.send(
            Notice::Plain(Topic::ProfileChanged),
            gremlin_core::notices::Origin::Rust,
        );
    });
    open.announce();
    w.main.run_pending();
    assert_eq!(*lock(&heard), vec![Topic::ProfileChanged]);
    assert_eq!(w.env.bindings_notified.load(Ordering::SeqCst), 2);
}

/// 13 S58 (4), 16 S85, 05 S36: the open profile's "a settings dialog has edits not applied" and
/// "a settings dialog is open" are told as `settingsHaveEditsChanged` once per lend that turned
/// either, after the lock is let go, and not for a lend that left them as they were; another
/// profile opened turns them too. Fails on the old code: there was no such notice (the
/// Sensitivity window listened for a signal no page had), and an open dialog was never told.
#[test]
fn a_settings_dialogs_edits_are_told_once_per_flip_after_the_lend() {
    let w = world("settings-edits", 0);
    let heard = Arc::new(AtomicUsize::new(0));
    let h = Arc::clone(&heard);
    w.hub.subscribe(
        Topic::SettingsHaveEditsChanged,
        Delivery::Direct,
        Arc::new(move |_: &Notice| {
            h.fetch_add(1, Ordering::SeqCst);
        }),
    );
    let told = || heard.load(Ordering::SeqCst);
    w.host.with_open(|m| {
        m.set_held_edits(1, true);
        assert_eq!(told(), 0, "nothing is told while the profile is lent");
    });
    assert_eq!(told(), 1, "held edits set");
    w.host.with_open(|m| m.set_held_edits(2, true));
    w.host.with_open(|_| {});
    assert_eq!(told(), 1, "still edits: nothing turned");
    w.host.with_open(|m| {
        m.set_held_edits(1, false);
        m.set_held_edits(2, false);
    });
    assert_eq!(told(), 2, "every dialog's edits dropped: told once");
    w.host.with_open(|m| m.set_held_edits(1, true));
    assert_eq!(told(), 3);
    w.host.open_new();
    assert_eq!(told(), 4, "the new profile has no dialog with edits");
    // 05 S36: a dialog OPEN with nothing changed is told too (the pages grey Undo and say why),
    // and its closing.
    w.host.with_open(|m| m.set_settings_open(true));
    assert_eq!(told(), 5, "a settings dialog opened");
    w.host.with_open(|m| m.set_settings_open(true));
    assert_eq!(told(), 5, "still open");
    w.host.with_open(|m| m.set_settings_open(false));
    assert_eq!(told(), 6, "closed");
}

#[test]
fn the_device_list_reads_the_open_profiles_names() {
    let w = world("names", 0);
    std::fs::write(
        w.dir.0.join("p.xml"),
        format!(
            "<?xml version=\"1.0\" ?><profile version=\"17\"><inputs/><settings><startup-mode>Last Active</startup-mode>\n             <macro-default-delay>0.05</macro-default-delay></settings><library/>\
             <modes><mode>Default</mode></modes><scripts/><devices><device>\
             <device-id>{{{}}}</device-id><device-name>Old Stick</device-name></device>\
             </devices></profile>",
            STICK.to_uppercase()
        ),
    )
    .unwrap();
    w.host.load(&w.dir.0.join("p.xml")).unwrap();
    let names = w.host.profile_names();
    assert_eq!(
        names,
        BTreeMap::from([(STICK.to_uppercase(), "Old Stick".to_owned())])
    );
}

/// An unplugged device (not `STICK`, which the test env has connected).
const GONE: &str = "03357ca0-a6e3-11f1-8001-444553540000";

/// The open profile with `GONE` stored as `stored`.
fn open_with_gone(tag: &str, stored: &str) -> World {
    let w = world(tag, 0);
    std::fs::write(
        w.dir.0.join("p.xml"),
        format!(
            "<?xml version=\"1.0\" ?><profile version=\"17\"><inputs/><settings><startup-mode>Last Active</startup-mode>\n             <macro-default-delay>0.05</macro-default-delay></settings><library/>\
             <modes><mode>Default</mode></modes><scripts/><devices><device>\
             <device-id>{{{}}}</device-id><device-name>{stored}</device-name></device>\
             </devices></profile>",
            GONE.to_uppercase()
        ),
    )
    .unwrap();
    w.host.load(&w.dir.0.join("p.xml")).unwrap();
    w
}

/// 02 S151 (gap NAMES-ONE-PATH): an unplugged device is named by the one rule, from any
/// spelling of its id: the name the open profile stored (trimmed), never its id.
#[test]
fn an_unplugged_device_is_named_by_the_profiles_stored_name_in_any_id_form() {
    let w = open_with_gone("rule-stored", " VKBsim Gladiator EVO R  ");
    let bare = GONE.replace('-', "");
    for form in [
        GONE.to_owned(),
        GONE.to_uppercase(),
        format!("{{{}}}", GONE.to_uppercase()),
        bare.clone(),
        bare.to_uppercase(),
    ] {
        assert_eq!(
            w.host.device_name(&form, ""),
            "VKBsim Gladiator EVO R",
            "{form}"
        );
    }
}

/// 02 S151: the rule's other steps: a built-in by its own name, a connected device by its
/// connected name, and a device nothing knows as "Unnamed device" (the last step only).
#[test]
fn the_one_rule_names_built_ins_connected_devices_and_unknown_ids() {
    let w = open_with_gone("rule-steps", "Stored Name");
    assert_eq!(
        w.host
            .device_name(&gremlin_core::event::UUID_KEYBOARD.to_uppercase(), ""),
        "Keyboard"
    );
    assert_eq!(w.host.device_name(&STICK.to_uppercase(), ""), "Test Stick");
    let unknown = "11111111-2222-3333-4444-555555555555";
    assert_eq!(
        w.host.device_name(&unknown.replace('-', ""), ""),
        "Unnamed device"
    );
}

/// 02 S151 (user 10a): the stored step is the name the profile HOLDING the binding stored,
/// else the open profile's: a held name wins over the open profile's stored name (trimmed),
/// and an empty held name falls back to the open profile's.
#[test]
fn the_holding_profiles_stored_name_wins_over_the_open_profiles() {
    let w = open_with_gone("rule-held", "Open Profile Name");
    assert_eq!(w.host.device_name(GONE, "  Held Name "), "Held Name");
    assert_eq!(w.host.device_name(GONE, "  "), "Open Profile Name");
    // A connected device's name comes before the stored step: held does not replace it.
    assert_eq!(w.host.device_name(STICK, "Held Name"), "Test Stick");
}

/// 02 S151 (user 11a): "Virtual button" is a built-in name, the rule's first step, from any
/// spelling of its id.
#[test]
fn the_virtual_button_is_a_built_in_name() {
    let w = open_with_gone("rule-virtual", "Stored Name");
    let virtual_id = gremlin_core::event::UUID_VIRTUAL;
    assert_eq!(w.host.device_name(virtual_id, ""), "Virtual button");
    assert_eq!(
        w.host
            .device_name(&virtual_id.to_uppercase().replace('-', ""), "Held"),
        "Virtual button"
    );
}

/// F-EXPORTHANG: a name asked while this thread has the open profile lent (the search index
/// builds its rows inside a lend) comes from the lend, without taking the lock again.
#[test]
fn a_name_asked_inside_a_lend_takes_no_lock_again() {
    let w = open_with_gone("rule-lent", "Lent Stick");
    let host = Arc::clone(&w.host);
    let joiner = spawn("name inside a lend", move || {
        host.with_open(|_| host.device_name(GONE, ""))
    });
    assert_eq!(joiner.join(), "Lent Stick");
}

// ---- races ---------------------------------------------------------------------------

/// Runs `f` on a program thread; `join` waits for its answer (bounded).
pub(crate) struct Joiner<R>(std::sync::mpsc::Receiver<R>, threads::ThreadHandle);

impl<R> Joiner<R> {
    pub(crate) fn join(self) -> R {
        let answer = self
            .0
            .recv_timeout(Duration::from_secs(30))
            .expect("the thread answered within 30 s");
        assert!(self.1.wait(Duration::from_secs(5)));
        answer
    }
}

pub(crate) fn spawn<R: Send + 'static>(
    name: &str,
    f: impl FnOnce() -> R + Send + 'static,
) -> Joiner<R> {
    let (tx, rx) = std::sync::mpsc::channel();
    let handle = threads::start(
        name,
        move || {
            let _ = tx.send(f());
        },
        None,
    )
    .unwrap();
    Joiner(rx, handle)
}

/// A save while a load runs on another thread: each waits for the other, so the file
/// written is the profile open at that moment, whole, and the profile left open is the
/// one loaded or the one saved, never a mix.
#[test]
fn a_save_during_a_load_writes_one_whole_profile() {
    let w = world("save-load", 0);
    let source = w.dir.0.join("source.xml");
    std::fs::write(
        &source,
        include_str!("../../../core/src/profile_model/testdata/ops_in.xml"),
    )
    .unwrap();
    w.host
        .with_open(|m| m.edit_settings(|s| s.macro_default_delay = Some(0.2)));
    let before = w.host.with_open(|m| m.xml_text());
    let host = Arc::clone(&w.host);
    let src = source.clone();
    let loader = spawn("profile load", move || host.load(&src).map(|_| ()));
    let target = w.dir.0.join("saved.xml");
    let saved = w.host.save(&target);
    loader.join().unwrap();
    assert!(saved.is_ok(), "{saved:?}");
    let written = std::fs::read_to_string(&target).unwrap();
    let written = written.trim_start_matches('\u{feff}');
    // The file is the new profile's text or the loaded one's (pruned), never a mix.
    let loaded = ProfileModel::load(
        &std::fs::read_to_string(&source).unwrap(),
        None,
        &w.host.load_context(),
    )
    .unwrap();
    let mut pruned = loaded;
    pruned.prune_for_save();
    assert!(
        written == before || written == pruned.xml_text(),
        "a mixed file was written"
    );
}

/// An outside edit (the Logical Device, OSC: the world's `OutsideEdits`) while a save runs: the
/// count moves after or before the save, never lost; the "*" is worked out again.
#[test]
fn an_outside_edit_while_saving_is_not_lost() {
    let w = world("outside", 0);
    w.host
        .with_open(|m| m.edit_settings(|s| s.macro_default_delay = Some(0.2)));
    let edits = Arc::new(AtomicUsize::new(0));
    let e = Arc::clone(&edits);
    let outside = Arc::clone(&w.env.outside);
    let count_before = w.host.with_open(|m| m.edit_count());
    let editor = spawn("outside edits", move || {
        for _ in 0..50 {
            outside.note();
            e.fetch_add(1, Ordering::SeqCst);
        }
    });
    let path = w.dir.0.join("out.xml");
    w.host.save(&path).unwrap();
    editor.join();
    let count_after = w.host.with_open(|m| m.edit_count());
    assert!(count_after >= count_before + 50);
    // The profile itself is saved: only the outside files could make it unsaved, and
    // they say they have nothing.
    assert!(!w.host.has_unsaved_changes());
    assert!(!w.host.looks_unsaved());
}

/// The recovery timer firing during a save: the tick waits for the save, then sees the
/// profile saved and keeps no copy (or removes the one this session wrote).
#[test]
fn a_recovery_tick_during_a_save_keeps_no_stale_copy() {
    let w = world("tick-save", 0);
    w.host
        .with_open(|m| m.edit_settings(|s| s.macro_default_delay = Some(0.2)));
    w.host.keep_recovery_copy();
    assert_eq!(copies(&w).len(), 1);
    w.host.start_recovery_timer();
    let host = Arc::clone(&w.host);
    let path = w.dir.0.join("tick.xml");
    let p = path.clone();
    let saver = spawn("save", move || {
        host.save(&p).unwrap();
        host.recovery_saved(Some(&p.to_string_lossy()));
    });
    // The timer fires on the clock's own thread while the save runs.
    w.clock.step(gremlin_core::recovery::INTERVAL);
    saver.join();
    w.host.keep_recovery_copy();
    w.host.stop_recovery_timer();
    assert!(copies(&w).is_empty(), "{:?}", copies(&w));
    assert!(!w.host.has_unsaved_changes());
}

#[test]
fn quit_stops_the_timer_and_forgets_this_sessions_copies() {
    let w = world("quit", 0);
    w.host.start_recovery_timer();
    w.host
        .with_open(|m| m.edit_settings(|s| s.macro_default_delay = Some(0.2)));
    w.clock.step(gremlin_core::recovery::INTERVAL);
    assert_eq!(copies(&w).len(), 1);
    w.host.quit();
    assert!(copies(&w).is_empty());
    w.host
        .with_open(|m| m.edit_settings(|s| s.macro_default_delay = Some(0.3)));
    w.clock.step(gremlin_core::recovery::INTERVAL * 2);
    assert!(copies(&w).is_empty(), "the timer kept a copy after quit");
}

#[test]
fn files_write_through_the_python_safe_write() {
    let dir = TempDir::new("files");
    let clock: Arc<dyn Clock> = Arc::new(VirtualClock::starting_now());
    let files = AppProfileFiles::new(dir.0.clone(), Vec::new(), clock);
    let path = dir.0.join("deep/p.xml");
    files.write(&path.to_string_lossy(), b"abc").unwrap();
    assert_eq!(std::fs::read(&path).unwrap(), b"abc");
    // No temporary file is left behind.
    let left: Vec<_> = std::fs::read_dir(dir.0.join("deep")).unwrap().collect();
    assert_eq!(left.len(), 1);
}

// ---- the device list's hooks, the binding fixes' env, new actions --------------------

mod hooks {
    use std::collections::BTreeSet;

    use gremlin_core::burst::{Job, Turns};
    use gremlin_core::config::Config;
    use gremlin_core::device_aliases::AliasPort;
    use gremlin_core::device_aliases::Level;
    use gremlin_core::error::Result as GResult;
    use gremlin_core::event::InputType;
    use gremlin_core::health::Facts;
    use gremlin_core::modules::{Claim, Kind};
    use gremlin_core::profile_xml::Element;
    use gremlin_core::usages::UsageFacts;
    use gremlin_core::wiring::LogicalDevice;
    use serde_json::Value as Json;

    use super::*;
    use crate::runtime::device_env::AppDeviceEnv;
    use crate::runtime::devices::{DeviceDriver, DeviceEnv, DeviceInfo};

    struct NoDevices;

    impl DeviceDriver for NoDevices {
        fn devices(&self) -> Vec<DeviceInfo> {
            Vec::new()
        }
    }

    struct Aliases(Mutex<Json>);

    impl AliasPort for Aliases {
        fn exists(&self) -> GResult<bool> {
            Ok(true)
        }
        fn register(&self) -> GResult<()> {
            Ok(())
        }
        fn value(&self) -> GResult<Json> {
            Ok(lock(&self.0).clone())
        }
        fn set(&self, rows: &Json) -> GResult<()> {
            *lock(&self.0) = rows.clone();
            Ok(())
        }
        fn input_names(&self) -> Json {
            Json::Null
        }
        fn shown_name(&self, _uid: &str) -> GResult<String> {
            Ok(String::new())
        }
        fn device_name(&self, _uid: &str) -> GResult<String> {
            Ok(String::new())
        }
        fn is_virtual(&self, _uid: &str) -> GResult<Option<bool>> {
            Ok(None)
        }
        fn is_fixed_id(&self, _uid: &str) -> GResult<bool> {
            Ok(false)
        }
        fn joystick_uids(&self) -> GResult<Vec<String>> {
            Ok(Vec::new())
        }
        fn rename_device_dir(
            &self,
            _device_name: &str,
            _uid: &str,
            _shown: &str,
        ) -> GResult<std::result::Result<(bool, String), String>> {
            Ok(Ok((false, String::new())))
        }
        fn sync_dir_name(&self, _n: &str, _u: &str) -> GResult<std::result::Result<(), String>> {
            Ok(Ok(()))
        }
        fn connect_device_change(&self) -> std::result::Result<(), String> {
            Err("no listener".into())
        }
        fn log(&self, _level: Level, _text: &str) {}
    }

    struct NoApp;

    impl Turns for NoApp {
        fn has_app(&self) -> bool {
            false
        }
        fn is_main(&self) -> bool {
            true
        }
        fn next_turn(&self, job: Job) {
            job();
        }
        fn to_main(&self, job: Job) {
            job();
        }
    }

    const GONE: &str = "22222222-2222-4222-8222-222222222222";

    /// `_profile_names` and `device_aliases.forget(device_gone)`: the device list reads the
    /// open profile's names through the hook and forgets the aliases of devices gone.
    #[test]
    fn the_device_list_hooks_read_names_and_forget_aliases() {
        let w = world("hooks", 0);
        let config: Arc<dyn gremlin_core::owners::ConfigOwner> = Arc::new(Config::open(
            w.dir.0.join("configuration.json"),
            Arc::new(w.clock.clone()),
        ));
        let env = AppDeviceEnv::new(
            config,
            Arc::new(w.clock.clone()),
            Arc::new(NoDevices),
            w.dir.0.join("modules"),
            None,
        );
        let aliases = gremlin_core::device_aliases::DeviceAliases::new(
            Arc::new(Aliases(Mutex::new(serde_json::json!([
                [STICK.to_uppercase(), "Mine"],
                [GONE, "Old"]
            ])))),
            Arc::clone(&w.hub) as Arc<dyn NoticeHub>,
            Arc::new(NoApp),
        );
        ProfileHost::set_device_hooks(
            &env,
            Arc::downgrade(&w.host),
            Some(Arc::downgrade(&aliases)),
        );
        w.host
            .with_open(|m| m.remember_device(STICK, "Stick In Profile"));
        assert_eq!(
            env.profile_names(),
            BTreeMap::from([(STICK.to_uppercase(), "Stick In Profile".to_owned())])
        );
        env.forget_aliases(&|uid: &str| uid.eq_ignore_ascii_case(GONE));
        let kept: BTreeSet<String> = aliases
            .load()
            .unwrap()
            .into_iter()
            .map(|(k, _)| k)
            .collect();
        assert_eq!(kept, BTreeSet::from([STICK.to_uppercase()]));
    }

    struct Facts1;

    impl Facts for Facts1 {
        fn plugged(&self, _guid: &str, _name: &str) -> bool {
            true
        }
        fn device_name(&self, _guid: &str, _held: &str) -> String {
            "Named Stick".to_owned()
        }
        fn vjoy_off(&self, _vjoy_id: u32) -> bool {
            false
        }
        fn vjoy_claim(&self, _vjoy_id: u32) -> Claim {
            Claim::default()
        }
        fn vjoy_driver_ids(&self, _vjoy_id: u32, _kind: Kind) -> BTreeSet<u32> {
            (1..=8).collect()
        }
        fn xbox_pad_count(&self) -> u32 {
            1
        }
        fn xbox_pad_label(&self, _pad: u32) -> String {
            String::new()
        }
        fn xbox_available(&self) -> bool {
            true
        }
        fn osc_target_ids(&self) -> Vec<String> {
            Vec::new()
        }
        fn osc_output_enabled(&self) -> bool {
            false
        }
        fn osc_input(&self, _uid: &str) -> Option<(InputType, i64)> {
            None
        }
        fn file_accessible(&self, _path: &str) -> bool {
            true
        }
        fn logical(&self) -> LogicalDevice {
            LogicalDevice::new(Vec::new())
        }
        fn key_name(&self, _scan_code: u32, _extended: bool) -> String {
            String::new()
        }
    }

    impl UsageFacts for Facts1 {}

    /// The binding fixes and Search read the program through the owner's env: an action's
    /// targets as `str(part)` tuples, an input's label, the actionsChanged notice.
    #[test]
    fn the_edit_env_reads_the_program_through_the_owner() {
        struct WithFacts(Arc<TestEnv>, Arc<AtomicBool>);
        impl ProfileEnv for WithFacts {
            fn options_macro_delay(&self) -> f64 {
                0.05
            }
            fn facts(&self) -> Option<Arc<dyn UsageFacts + Send + Sync>> {
                Some(Arc::new(Facts1))
            }
            fn editing_locked(&self) -> bool {
                self.1.load(Ordering::SeqCst)
            }
            fn alias_name(&self, _uid: &str) -> String {
                "Alias".into()
            }
            fn module_name(&self, _uid: &str) -> String {
                "Module".into()
            }
            fn driver_name(&self, _uid: &str) -> String {
                "Driver".into()
            }
            fn internal_name(&self, _uid: &str) -> Option<String> {
                Some("Keyboard".into())
            }
            fn osc_first_target(&self) -> Option<(String, String)> {
                Some(("t1".into(), "Mixer".into()))
            }
            fn logical_first(&self, _kind: InputType) -> Option<(i64, String)> {
                Some((2, "u2".into()))
            }
            fn vjoy_first(&self) -> Option<(i64, Option<i64>)> {
                Some((1, Some(3)))
            }
            fn trace(&self, a: &str, w: &str, f: &str, p: &Path, r: &str) {
                self.0.trace(a, w, f, p, r);
            }
        }
        let base = world("edit-env", 0);
        let locked = Arc::new(AtomicBool::new(true));
        let host = ProfileHost::new(
            Arc::new(WithFacts(Arc::clone(&base.env), Arc::clone(&locked))),
            Arc::new(TestHistory(Arc::clone(&base.env))),
            Arc::new(AppProfileFiles::new(
                base.dir.0.clone(),
                Vec::new(),
                Arc::new(base.clock.clone()),
            )),
            Arc::clone(&base.hub) as Arc<dyn NoticeHub>,
            Arc::new(base.clock.clone()),
            ProfileRecovery::new(
                base.dir.0.join("recovery"),
                Box::new(StdFs),
                Arc::new(base.clock.clone()),
                &cwd(),
            ),
            &cwd(),
        );
        assert!(
            HostEditEnv::new(&base.host).is_none(),
            "no facts: no edit env"
        );
        let edit = HostEditEnv::new(&host).unwrap();
        let mut action = Element::new("action");
        action.set_attribute("id", "aaaaaaaa-0000-4000-8000-000000000001");
        action.set_attribute("type", "map-to-vjoy");
        for (name, kind, value) in [
            ("vjoy-device-id", "int", "1"),
            ("vjoy-input-id", "int", "3"),
            ("vjoy-input-type", "input_type", "button"),
        ] {
            let mut p = Element::new("property");
            p.set_attribute("type", kind);
            p.children.push(gremlin_core::profile_xml::Node::Element(
                Element::with_text("name", name),
            ));
            p.children.push(gremlin_core::profile_xml::Node::Element(
                Element::with_text("value", value),
            ));
            action
                .children
                .push(gremlin_core::profile_xml::Node::Element(p));
        }
        assert_eq!(edit.targets(&action), vec![vec!["vjoy", "1", "3", "3"]]);
        assert!(edit.editing_locked());
        assert_eq!(
            edit.input_label(InputType::JoystickButton, &InputId::Number(4)),
            "Button 4"
        );
        assert_eq!(edit.alias_name("x"), "Alias");
        assert_eq!(edit.module_name("x"), "Module");
        assert_eq!(edit.driver_name("x"), "Driver");
        assert_eq!(edit.internal_name("x").as_deref(), Some("Keyboard"));
        assert_eq!(edit.connected_name("x"), "");
        let heard = Arc::new(AtomicUsize::new(0));
        let h = Arc::clone(&heard);
        base.hub.subscribe(
            Topic::ActionsChanged,
            Delivery::Direct,
            Arc::new(move |_| {
                h.fetch_add(1, Ordering::SeqCst);
            }),
        );
        edit.actions_changed();
        assert_eq!(heard.load(Ordering::SeqCst), 1);
        assert_eq!(
            gremlin_core::search_query::Labels::input_label(
                &edit.labels(),
                3,
                &serde_json::json!(4)
            )
            .as_deref(),
            Some("Button 4")
        );
        // A new action reads the program's firsts (CreateEnv).
        let env = host.create_env(InputType::JoystickButton);
        assert_eq!(env.osc_target, Some(("t1".into(), "Mixer".into())));
        assert_eq!(env.logical_first, Some((2, "u2".into())));
        assert_eq!(env.vjoy_first, Some((1, Some(3))));
        // A new box is an edit: refused while a Run goes (04 S49), made once it stops.
        assert_eq!(
            made_box(&host, "map-to-vjoy", InputType::JoystickButton),
            None
        );
        locked.store(false, Ordering::SeqCst);
        let id = made_box(&host, "map-to-vjoy", InputType::JoystickButton).unwrap();
        let made = host.with_open(|m| m.action(&id).cloned()).unwrap();
        assert_eq!(made.attribute("type"), Some("map-to-vjoy"));
        host.mark_clean();
        assert!(host.load_warnings().is_empty());
    }
}

/// Builds, in the open profile, a start that reaches a box whose connection leads to a box the
/// library lacks, after the load (the load leaves such a connection out, and the model's own
/// operations cannot make it: deleting a box takes the connections into it); the lost box's id.
/// The rule checks (`PROFILE-DANGLING`) must name it.
fn dangling_profile(w: &World) -> String {
    let key = gremlin_core::profile_model::InputKey::new(
        STICK,
        gremlin_core::event::InputType::JoystickButton,
        1,
        "Default",
    );
    w.host.with_open(|model| {
        let mut held = gremlin_core::profile_xml::Element::new("action");
        held.set_attribute("id", "held-box");
        held.set_attribute("type", "smart-toggle");
        gremlin_core::flow::add_connection(&mut held, "c-lost", "out", "lost-box", None);
        model.add_action(held);
        let start = model
            .add_start(&key, gremlin_core::event::InputType::JoystickButton)
            .unwrap();
        model.connect(&start, "out", "held-box").unwrap();
    });
    "lost-box".to_owned()
}

/// The rule for hub subscribers during a Library change (page 14): a subscriber that
/// reads the open profile subscribes with `Delivery::Queued`; it runs after the change has
/// let go of the profile and reads the finished state. A notice sent from inside the change
/// (as a Device Pack import may) reaches it the same way, never while the profile is held.
#[test]
fn a_queued_subscriber_reads_the_finished_change() {
    let w = world("queued", 0);
    let seen = Arc::new(Mutex::new(Vec::new()));
    let (host, s) = (Arc::downgrade(&w.host), Arc::clone(&seen));
    w.hub.subscribe(
        Topic::ProfileChanged,
        Delivery::Queued,
        Arc::new(move |_| {
            if let Some(host) = host.upgrade() {
                let delay = host.with_open(|m| m.settings().macro_default_delay);
                lock(&s).push(delay);
            }
        }),
    );
    let open: &dyn OpenProfile = w.host.as_ref();
    let hub = Arc::clone(&w.hub);
    open.with(&mut |profile| {
        let profile = profile.unwrap();
        profile.edit_settings(|s| s.macro_default_delay = Some(0.5));
        // Sent while the change holds the profile: queued, so nothing reads it yet.
        hub.send(
            Notice::Plain(Topic::ProfileChanged),
            gremlin_core::notices::Origin::Rust,
        );
        profile.edit_settings(|s| s.macro_default_delay = Some(0.9));
    });
    open.announce();
    assert!(
        lock(&seen).is_empty(),
        "nothing ran while the change held the profile"
    );
    w.main.run_pending();
    assert_eq!(*lock(&seen), vec![Some(0.9)]);
}

/// TEST-RULES: the profile world's checks name what a test left broken: a library action an
/// input still uses, deleted (04 S14, S71). The world ends damaged on purpose, so it is
/// switched off.
#[test]
fn the_rule_checks_name_an_action_an_input_uses_that_the_library_lost() {
    let w = world("rules", 0);
    assert!(w.rules_problems().is_empty());
    let root = dangling_profile(&w);
    let found = w.rules_problems();
    assert!(
        found
            .iter()
            .any(|p| p.starts_with("PROFILE-DANGLING:") && p.contains(&root)),
        "{found:?}"
    );
    w.rules_off();
}

/// TEST-RULES: the same damage, left in a world whose checks are on, fails the test.
#[test]
#[should_panic(expected = "PROFILE-DANGLING")]
fn a_profile_world_left_damaged_fails_at_its_end() {
    let w = world("rules-fail", 0);
    dangling_profile(&w);
}

/// A new box of `tag` in the open profile's Default lane, made with the program's create
/// environment for `tag` (the old `create_action` wrapper made the library action the same way);
/// its id.
fn made_box(host: &ProfileHost, tag: &str, input: InputType) -> Option<String> {
    let env = host.create_env_for(tag, input);
    let lane = gremlin_core::flow::Lane {
        mode: "Default".to_owned(),
        binding: None,
    };
    host.with_open(|open| open.add_box(tag, input, lane, None, &env))
        .ok()
}

/// 05 (Map to Logical Device create): a new Map to Logical Device asks the program to make
/// the Logical Device's control of its type first (a key drives a button); no other action
/// type does. The old host never asked, so an empty Logical Device got no control.
#[test]
fn a_new_map_to_logical_device_has_the_logical_device_make_its_control() {
    let w = world("ensure-logical", 0);
    made_box(&w.host, "map-to-logical-device", InputType::JoystickAxis).unwrap();
    made_box(&w.host, "map-to-logical-device", InputType::Keyboard).unwrap();
    made_box(&w.host, "play-sound", InputType::JoystickButton).unwrap();
    assert_eq!(
        *lock(&w.env.ensured),
        [InputType::JoystickAxis, InputType::JoystickButton]
    );
}

/// Question 22 a: a file error in the Save's "not written" line is the plain reason with the
/// file's name once, never doubled text. Fails on the old code: the line
/// carried "<context>: <context>: [WinError ...]".
#[test]
fn a_not_written_file_is_said_in_plain_words() {
    let error = gremlin_core::error::GremlinError::Io {
        context: "Couldn't write logical.json".into(),
        source: std::io::Error::from_raw_os_error(5),
    };
    let said = failed_file(
        "the Logical Device's file",
        Some(Path::new("C:/m/Logical/module.json")),
        &StepFailure::from_error(&error),
    );
    assert!(
        said.starts_with("the Logical Device's file (module.json): "),
        "{said}"
    );
    assert!(!said.contains("Couldn't write"), "{said}");
    assert!(
        !said.contains("WinError") && !said.contains("Errno"),
        "{said}"
    );
}

/// A version 17 profile with one placed box (`description`, which takes any input) reached from a
/// button's start.
fn placed_profile() -> String {
    format!(
        "<?xml version=\"1.0\" ?><profile version=\"17\"><inputs><input><device-id>{STICK}</device-id>\
         <input-type>button</input-type><mode>Default</mode><input-id>1</input-id>\
         <binding id=\"s1\"><behavior>button</behavior><connect id=\"c1\" to=\"b1\"/></binding>\
         </input></inputs><settings><startup-mode>Last Active</startup-mode>\
         <macro-default-delay>0.05</macro-default-delay></settings><library>\
         <action id=\"b1\" type=\"description\"><property type=\"string\"><name>action-label</name>\
         <value>Note</value></property><place x=\"10\" y=\"10\"/></action></library>\
         <modes><mode>Default</mode></modes><scripts/></profile>"
    )
}

/// 04 S104, 08 S141: a move of boxes alone writes no recovery copy and a save of it records
/// nothing in History; a real change after it records as usual. Fails today: the unsaved text
/// differed by the place, so the tick kept a copy and the save recorded an entry.
#[test]
fn a_move_alone_writes_no_recovery_copy_and_no_history_entry() {
    let w = world("move-only", 0);
    let path = w.dir.0.join("moved.xml");
    std::fs::write(&path, placed_profile()).unwrap();
    w.host.load(&path).unwrap();
    // A first save puts the hand-written file in the program's own form, so the saves below
    // differ from the file on disk only by what the test changes.
    w.host.save(&path).unwrap();
    w.host.keep_recovery_copy();
    assert!(copies(&w).is_empty());
    w.host
        .with_open(|m| m.move_boxes(&[("b1", gremlin_core::flow::Place { x: 900, y: 40 })]))
        .unwrap();
    w.host.keep_recovery_copy();
    assert!(copies(&w).is_empty(), "{:?}", copies(&w));
    lock(&w.env.events).clear();
    w.host.save(&path).unwrap();
    let recorded = |w: &World| {
        lock(&w.env.events)
            .iter()
            .filter(|e| e[0] == "record_save")
            .count()
    };
    assert_eq!(recorded(&w), 0, "a places-only save is recorded");
    w.host
        .with_open(|m| m.edit_settings(|s| s.macro_default_delay = Some(0.2)));
    w.host.save(&path).unwrap();
    assert_eq!(recorded(&w), 1);
}
