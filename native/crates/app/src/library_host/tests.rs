// SPDX-License-Identifier: GPL-3.0-only

//! The Device Library's owner over the Rust owners: History's Undo steps (one group for
//! several entries put back, as `library_undo.put_back`), and a Library change to the
//! profiles while a profile loads on another thread.

use std::path::Path;
use std::sync::Arc;

use gremlin_core::clock::Clock;
use gremlin_core::history::FolderFiles;
use gremlin_core::history::{Entry, History, HistoryHost, KeptFiles};
use gremlin_core::library::{DiskFs, HistoryPort, InternalInput, LibraryEnv, SetUp};
use gremlin_core::library_copy::{BatchAnswer, ProfilePort};
use gremlin_core::profile_model::LoadContext;
use serde_json::{json, Value};

use super::*;
use crate::profile_host::tests::{spawn, world, TestHistory};
use crate::profile_host::AppProfileFiles;
use gremlin_core::profile_model::ProfileModel;

struct NoEnv;

impl LibraryEnv for NoEnv {
    fn connected(&self) -> Vec<(String, String)> {
        Vec::new()
    }
    fn set_up(&self) -> Vec<SetUp> {
        Vec::new()
    }
    fn is_built_in_guid(&self, _guid: &str) -> bool {
        false
    }
    fn internal_inputs(&self) -> Vec<InternalInput> {
        Vec::new()
    }
    fn device_kind(&self, _guid: &str, _own_name: &str) -> String {
        String::new()
    }
    fn alias(&self, _guid: &str, default: &str) -> String {
        default.to_owned()
    }
    fn set_alias(&self, _guid: &str, _name: &str) -> String {
        String::new()
    }
    fn remove_device_folder(&self, _name: &str, _guid: &str) -> String {
        String::new()
    }
}

/// History's host for these tests: nothing is restored into the program.
struct Host;

impl HistoryHost for Host {
    fn local_offset(&self, _at: f64) -> i64 {
        0
    }
    fn module_text(&self, _doc: &Entry, _shown: Option<&[String]>) -> String {
        String::new()
    }
    fn entry_title(&self, name: &str, _key: &str) -> String {
        name.to_owned()
    }
    fn shown_choice(&self, _s: &str, _g: &str, _n: &str, value: &Value) -> String {
        value.to_string()
    }
    fn settings_history_title(&self, keys: &[String]) -> String {
        keys.join(", ")
    }
    fn library_text(&self, _side: Option<&Entry>) -> String {
        String::new()
    }
    fn restore_library(&self, _entry: &Entry, _side: Option<&Entry>) -> (bool, String) {
        (true, String::new())
    }
    fn restore_input(&self, _entry: &Entry, _side: Option<&Entry>) -> (bool, String) {
        (true, String::new())
    }
    fn restore_module(&self, _e: &Entry, _s: &Entry, _k: &dyn KeptFiles) -> (bool, String) {
        (true, String::new())
    }
    fn settings_values(
        &self,
        _side: Option<&Entry>,
    ) -> Result<Vec<(String, String, String, Value)>, String> {
        Ok(Vec::new())
    }
    fn set_setting(&self, _s: &str, _g: &str, _n: &str, _v: &Value) {}
    fn file_exists(&self, path: &Path) -> bool {
        path.exists()
    }
    fn inside_profiles_dir(&self, _folder: &Path) -> bool {
        true
    }
    fn write_profile_copy(&self, path: &Path, text: &str) -> std::io::Result<()> {
        std::fs::write(path, text)
    }
}

/// A History in `folder` over the test host (also the control API's tests, 13 S7).
pub(crate) fn history(folder: &Path, clock: Arc<dyn Clock>) -> Arc<History> {
    History::shared(Box::new(FolderFiles::new(folder)), Arc::new(Host), clock)
}

#[test]
fn the_steps_read_historys_entries_newest_first_from_a_time_on() {
    let w = world("lib-steps", 0);
    let clock: Arc<dyn Clock> = Arc::new(w.clock.clone());
    let h = history(&w.dir.0.join("history"), Arc::clone(&clock));
    let at = clock
        .now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_secs_f64();
    h.write_now(
        "modules",
        "Saved A",
        json!({}),
        json!(null),
        json!(null),
        "library",
    );
    w.clock.step(std::time::Duration::from_secs(5));
    h.write_now(
        "modules",
        "Deleted B",
        json!({}),
        json!(null),
        json!(null),
        "library",
    );
    let steps = HistorySteps::new(Arc::clone(&h));
    let all = steps.recorded_since(at);
    let titles: Vec<&str> = all.iter().map(|r| r.title.as_str()).collect();
    assert_eq!(titles, ["Deleted B", "Saved A"]);
    let later = steps.recorded_since(at + 1.0);
    assert_eq!(later.len(), 1);
    assert_eq!(later[0].kind, "library");
    // Several put back: one group, named as History names a restore.
    let token = steps.begin_group("Deleted B", "before", &[later[0].id.clone()]);
    assert!(!token.is_empty());
    steps.end_group(&token);
    h.flush();
    let groups: Vec<Value> = h
        .entries(None)
        .into_iter()
        .filter(|e| e.get("kind") == Some(&json!(gremlin_core::history::GROUP_KIND)))
        .map(Value::Object)
        .collect();
    let mut named = serde_json::Map::new();
    named.insert("title".into(), json!("Deleted B"));
    assert!(
        groups
            .iter()
            .all(|g| g["title"] == json!(h.restore_title(&named, "before"))),
        "{groups:?}"
    );
    // A restore History can't make says why.
    assert!(steps.restore("no-such-entry", "before").is_err());
}

/// A Library change to the profiles (Copy, Restore, Swap edit them through one batch)
/// while another thread opens a profile: one waits for the other, so the change lands on
/// the profile open at that moment (in memory) or, when the other one is open by then, on
/// its file, written whole; the profile opened stays as its file says.
#[test]
fn a_library_change_while_a_profile_loads_lands_on_one_profile_whole() {
    crate::test_registry::ensure_registry();
    for round in 0..8 {
        let w = world(&format!("lib-race-{round}"), 0);
        let source = include_str!("../../../core/src/profile_model/testdata/ops_in.xml");
        let first = w.dir.0.join("first.xml");
        let second = w.dir.0.join("second.xml");
        std::fs::write(&second, source).unwrap();
        w.host.load(&second).unwrap();
        w.host.save(&first).unwrap();
        w.host.set_profile_path(Some(first.clone()));
        let clock: Arc<dyn Clock> = Arc::new(w.clock.clone());
        let library = LibraryHost::new(
            Box::new(DiskFs::new(w.dir.0.join("library"))),
            Box::new(NoEnv),
            Arc::clone(&clock),
            Arc::clone(&w.host),
            Arc::new(AppProfileFiles::new(w.dir.0.clone(), Vec::new(), clock)),
            Arc::new(TestHistory(Arc::clone(&w.env))),
            Arc::new(HistorySteps::new(history(
                &w.dir.0.join("history"),
                Arc::new(w.clock.clone()),
            ))),
            None,
        );
        let host = Arc::clone(&w.host);
        let src = second.clone();
        let loader = spawn("profile load", move || host.load(&src).map(|_| ()));
        let paths = vec![first.to_string_lossy().into_owned()];
        let result = library
            .profiles()
            .batch(&paths, "Copy", &mut |profile, _open| {
                profile.edit_settings(|s| s.macro_default_delay = Some(0.75));
                BatchAnswer::done()
            });
        loader.join().unwrap();
        assert!(result.ok, "{result:?}");
        assert!(Arc::ptr_eq(library.profile(), &w.host));
        assert_eq!(library.steps().undo_text(), "");
        assert_eq!(
            library.library().size_bytes(),
            0,
            "the Library's folder is untouched"
        );
        // The profile open now is the one loaded, as its file says.
        assert_eq!(w.host.profile_path(), Some(second.clone()));
        assert!(!w.host.has_unsaved_changes());
        // The first profile's file is whole: changed on disk when the change came after
        // the load, as saved before it otherwise (the change was in memory, then replaced).
        let text = std::fs::read_to_string(&first).unwrap();
        let model = ProfileModel::load(
            text.trim_start_matches('\u{feff}'),
            None,
            &LoadContext::default(),
        )
        .unwrap();
        let delay = model.settings().macro_default_delay;
        assert!(delay == Some(0.75) || delay.is_none(), "{delay:?}");
    }
}

/// The program's open profile, with a profile load (Open Profile on another thread) landing
/// right after the batch's `after`-th look at it: the slow order of the race above, made
/// certain.
struct LoadAfterLook {
    host: Arc<ProfileHost>,
    load: std::path::PathBuf,
    looks: std::sync::Mutex<usize>,
    after: usize,
}

impl OpenProfile for LoadAfterLook {
    fn with(&self, f: &mut dyn FnMut(Option<&mut ProfileModel>)) {
        OpenProfile::with(self.host.as_ref(), f);
        let look = {
            let mut looks = gremlin_core::sync::lock(&self.looks);
            *looks += 1;
            *looks
        };
        if look == self.after {
            self.host.load(&self.load).unwrap();
        }
    }

    fn announce(&self) {
        OpenProfile::announce(self.host.as_ref());
    }
}

/// The race above in its slow order: second.xml opened between the batch's "is first.xml
/// open?" and its change. The change goes to first.xml's file, whole; second.xml stays as
/// its file says. Fails on the old code: the change was made in second.xml in memory (it
/// had unsaved changes) and first.xml kept nothing.
#[test]
fn a_profile_loaded_between_the_check_and_the_change_never_gets_it() {
    crate::test_registry::ensure_registry();
    let w = world("lib-race-slow", 0);
    let source = include_str!("../../../core/src/profile_model/testdata/ops_in.xml");
    let first = w.dir.0.join("first.xml");
    let second = w.dir.0.join("second.xml");
    std::fs::write(&second, source).unwrap();
    w.host.load(&second).unwrap();
    w.host.save(&first).unwrap();
    w.host.set_profile_path(Some(first.clone()));
    let clock: Arc<dyn Clock> = Arc::new(w.clock.clone());
    let mut profiles = Profiles::new(
        Arc::new(AppProfileFiles::new(w.dir.0.clone(), Vec::new(), clock)),
        Arc::new(LoadAfterLook {
            host: Arc::clone(&w.host),
            load: second.clone(),
            looks: std::sync::Mutex::new(0),
            // The batch's own look (each path once), then apply's "is it open?".
            after: 2,
        }),
        Arc::new(TestHistory(Arc::clone(&w.env))),
    );
    profiles.ctx = w.host.load_context();
    let paths = vec![first.to_string_lossy().into_owned()];
    let result = profiles.batch(&paths, "Copy", &mut |profile, _open| {
        profile.edit_settings(|s| s.macro_default_delay = Some(0.75));
        BatchAnswer::done()
    });
    assert!(result.ok, "{result:?}");
    assert_eq!(w.host.profile_path(), Some(second.clone()));
    assert!(!w.host.has_unsaved_changes(), "second.xml got the change");
    let text = std::fs::read_to_string(&first).unwrap();
    let model = ProfileModel::load(
        text.trim_start_matches('\u{feff}'),
        None,
        &LoadContext::default(),
    )
    .unwrap();
    assert_eq!(
        model.settings().macro_default_delay,
        Some(0.75),
        "first.xml's file"
    );
}

/// 10 S41 (LIB-UNDO-SAVE-AS), the real path: the open profile saved under another path
/// (Save Profile As; also the first save, from "") is noted in the Library's file with the
/// old path, the new path and the time; the same path again notes nothing; and no History
/// entry is made. Old code: nothing was noted, so Undo of a Copy, Swap or Change vJoy
/// Output worked on the old file only.
#[test]
fn save_profile_as_notes_the_old_and_new_path_in_the_library_and_no_history_entry() {
    let w = world("save-as-record", 0);
    let source = include_str!("../../../core/src/profile_model/testdata/ops_in.xml");
    let second = w.dir.0.join("second.xml");
    std::fs::write(&second, source).unwrap();
    w.host.load(&second).unwrap();
    let clock: Arc<dyn Clock> = Arc::new(w.clock.clone());
    let h = history(&w.dir.0.join("history"), Arc::clone(&clock));
    let library = LibraryHost::new(
        Box::new(DiskFs::new(w.dir.0.join("library"))),
        Box::new(NoEnv),
        Arc::clone(&clock),
        Arc::clone(&w.host),
        Arc::new(AppProfileFiles::new(w.dir.0.clone(), Vec::new(), clock)),
        Arc::new(TestHistory(Arc::clone(&w.env))),
        Arc::new(HistorySteps::new(Arc::clone(&h))),
        Some(&h),
    );
    h.flush();
    let entries_before = h.entries(None).len();
    // Save Profile As: the file is written, then the path is set.
    let first = w.dir.0.join("first.xml");
    w.host.save(&first).unwrap();
    w.host.set_profile_path(Some(first.clone()));
    // A plain Save of the same file: the path stays, nothing is noted.
    w.host.save(&first).unwrap();
    w.host.set_profile_path(Some(first.clone()));
    let said = |p: &Path| p.to_string_lossy().into_owned();
    assert_eq!(
        paths(library.library().profile_renames_since("")),
        vec![(said(&second), said(&first))]
    );
    h.flush();
    assert_eq!(h.entries(None).len(), entries_before, "no History entry");
    // Then the next Save As adds a second record, in order.
    let third = w.dir.0.join("third.xml");
    w.host.save(&third).unwrap();
    w.host.set_profile_path(Some(third.clone()));
    assert_eq!(
        paths(library.library().profile_renames_since("")),
        vec![(said(&second), said(&first)), (said(&first), said(&third))]
    );
}

/// The first save of a never-saved profile is noted from "" (the Library's blank name for it).
#[test]
fn the_first_save_of_a_new_profile_is_noted_from_the_blank_name() {
    let w = world("first-save-record", 0);
    assert_eq!(w.host.profile_path(), None);
    let clock: Arc<dyn Clock> = Arc::new(w.clock.clone());
    let library = LibraryHost::new(
        Box::new(DiskFs::new(w.dir.0.join("library"))),
        Box::new(NoEnv),
        Arc::clone(&clock),
        Arc::clone(&w.host),
        Arc::new(AppProfileFiles::new(w.dir.0.clone(), Vec::new(), clock)),
        Arc::new(TestHistory(Arc::clone(&w.env))),
        Arc::new(HistorySteps::new(history(
            &w.dir.0.join("history"),
            Arc::new(w.clock.clone()),
        ))),
        None,
    );
    let file = w.dir.0.join("new.xml");
    w.host.save(&file).unwrap();
    w.host.set_profile_path(Some(file.clone()));
    assert_eq!(
        paths(library.library().profile_renames_since("")),
        vec![(String::new(), file.to_string_lossy().into_owned())]
    );
    // The Library sees "" no longer as the open profile.
    assert!(!library.profiles().is_open_path(""));
}

/// A profile save's History record runs on History's writer (`history.later`), as
/// `history_profile.record_save` does: one entry for the save, named after the file.
#[test]
fn a_profile_save_is_recorded_in_history() {
    let w = world("recorder", 0);
    let h = history(&w.dir.0.join("history"), Arc::new(w.clock.clone()));
    let recorder = crate::profile_host::HistoryRecorder::new(Arc::clone(&h), w.env.clone());
    let before = w.host.with_open(|m| m.xml_text());
    w.host
        .with_open(|m| m.edit_settings(|s| s.startup_mode = "Default".into()));
    gremlin_core::library_profiles::ProfileHistory::record_save(
        &recorder,
        "C:/p/one.xml",
        Some(&before),
        &w.host.with_open(|m| m.xml_text()),
        &[],
    );
    h.flush();
    let titles: Vec<String> = h
        .entries(None)
        .iter()
        .map(|e| e["title"].as_str().unwrap_or_default().to_owned())
        .collect();
    assert!(
        titles.iter().any(|t| t.starts_with("Saved one.xml")),
        "{titles:?}"
    );
}

/// History names a device by the one rule (02 S151) over the program's env: the user's name
/// first, else the name the saved profile stored, else the id; never a text of its own
/// ("A device", the old fallback for a device the profile didn't store).
#[test]
fn history_names_a_saved_device_by_the_one_rule() {
    struct Aliased;
    impl crate::profile_host::ProfileEnv for Aliased {
        fn options_macro_delay(&self) -> f64 {
            0.05
        }
        fn alias_name(&self, uid: &str) -> String {
            if uid == "22222222-2222-4222-8222-222222222222" {
                "My Pedals".into()
            } else {
                String::new()
            }
        }
    }
    let w = world("recorder-names", 0);
    let h = history(&w.dir.0.join("history"), Arc::new(w.clock.clone()));
    let recorder = crate::profile_host::HistoryRecorder::new(Arc::clone(&h), Arc::new(Aliased));
    let text = |id: &str| {
        format!(
            "<profile><inputs><input><device-id>{id}</device-id><input-type>button</input-type>\
             <input-id>1</input-id></input></inputs><devices/></profile>"
        )
    };
    for id in [
        "22222222-2222-4222-8222-222222222222",
        "33333333-3333-4333-8333-333333333333",
    ] {
        gremlin_core::library_profiles::ProfileHistory::record_save(
            &recorder,
            "C:/p/one.xml",
            None,
            &text(id),
            &[],
        );
    }
    h.flush();
    let titles: Vec<String> = h
        .entries(None)
        .iter()
        .map(|e| e["title"].as_str().unwrap_or_default().to_owned())
        .collect();
    for want in [
        "Added the actions of My Pedals Button 1 in Default",
        "Added the actions of Unnamed device Button 1 in Default",
    ] {
        assert!(titles.iter().any(|t| t == want), "{want}: {titles:?}");
    }
    assert!(!titles.iter().any(|t| t.contains("A device")), "{titles:?}");
}

/// 10 S82: an open Library follows the open profile and the bindings, but a burst of notices is
/// one read of the list per 300 ms. Fails on the old code: there was no bundling (and nothing
/// followed the profile).
#[test]
fn a_burst_of_profile_notices_is_one_refresh_per_300_ms() {
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::time::{Duration, SystemTime};

    use gremlin_core::clock::VirtualClock;

    let clock = VirtualClock::new(SystemTime::UNIX_EPOCH, Duration::from_secs(10));
    let reads = Arc::new(AtomicUsize::new(0));
    let counted = Arc::clone(&reads);
    let follow = bundled(
        Arc::new(clock.clone()),
        Arc::new(move || {
            counted.fetch_add(1, Ordering::SeqCst);
        }),
    );
    for _ in 0..10 {
        follow();
    }
    clock.step(Duration::from_millis(100));
    assert_eq!(reads.load(Ordering::SeqCst), 0, "it waits for the burst");
    clock.step(Duration::from_millis(250));
    assert_eq!(reads.load(Ordering::SeqCst), 1, "one read for ten notices");
    follow();
    clock.step(REFRESH_BUNDLE + Duration::from_millis(1));
    assert_eq!(
        reads.load(Ordering::SeqCst),
        2,
        "a later notice reads again"
    );
    clock.step(Duration::from_secs(5));
    assert_eq!(
        reads.load(Ordering::SeqCst),
        2,
        "and nothing runs by itself"
    );
}

#[cfg(feature = "qt")]
mod run_carry;

/// The renames as (from, to): the model of a first save is the program's own.
fn paths(renames: Vec<gremlin_core::library::ProfileRename>) -> Vec<(String, String)> {
    renames.into_iter().map(|r| (r.from, r.to)).collect()
}
