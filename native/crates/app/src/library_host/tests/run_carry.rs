// SPDX-License-Identifier: GPL-3.0-only

//! RUN-E2E carry-through: the window's one open profile (`ProfileHost`), as the Library, Export /
//! Device Pack, Restore, Reset Devices and History read and change it, while the main window's
//! Run is going and after Stop (06 S104: the Run is a copy taken at Start, so none of them is
//! disturbed by it and it is not disturbed by them). Fakes only: the Run is the main window's
//! `MainRun` over the engine on its fake drivers (`main_run::tests::World`), real mode stays
//! refusing. Every wait is bounded.

#![allow(clippy::unwrap_used, clippy::expect_used, reason = "test code")]

use std::path::PathBuf;
use std::sync::atomic::AtomicU64;
use std::sync::Mutex;

use gremlin_ui::backends::device_pack::{Changed, PackOwners};
use gremlin_ui::backends::main_backend::RunPort;
use gremlin_ui::main_window::backend::InputCommand;

use super::*;
use crate::main_run::tests::World as RunWorld;
use crate::pack_owners::{AppPackOwners, PackOs};

const PROFILE: &str =
    include_str!("../../../../../../test/behaviour/profiles/avjoy_map_to_vjoy.xml");

#[derive(Default)]
struct Os {
    announced: Mutex<Vec<Changed>>,
}

impl PackOs for Os {
    fn autosave(&self, _name: &str, _guid: &str, _label: &str) -> String {
        String::new()
    }
    fn show_folder(&self, _folder_url: &str) {}
    fn announce(&self, changed: Changed) {
        self.announced.lock().unwrap().push(changed);
    }
    fn trace_save(&self, _function: &str, _path: &std::path::Path, _result: &str) {}
}

/// What each owner reads of the open profile.
#[derive(Debug, PartialEq)]
struct Reads {
    path: Option<PathBuf>,
    modes: Vec<String>,
    text: String,
    unsaved: bool,
    /// Export / Device Pack: the token and the document it was handed.
    pack: Option<(String, String)>,
    /// Reset Devices: (device id, has a binding) per input, and the device names.
    reset_inputs: Vec<(String, bool)>,
    reset_names: Vec<(String, String)>,
    /// Library: the open profile it edits is the window's.
    library_is_the_window: bool,
}

struct Rig {
    run: RunWorld,
    pack: AppPackOwners,
    library: LibraryHost,
    history: Arc<History>,
    modules: PathBuf,
    path: PathBuf,
}

impl Rig {
    fn new(tag: &str) -> Self {
        static NEXT: AtomicU64 = AtomicU64::new(0);
        let run = RunWorld::new(&format!("carry-{tag}"));
        let host = &run.host;
        let path = host.dir.0.join("open.xml");
        std::fs::write(&path, PROFILE).unwrap();
        host.host.load(&path).unwrap();
        run.engine
            .follow_open_profile(host.host.snapshot_text().unwrap(), host.host.profile_path());
        let modules = host.dir.0.join(format!(
            "modules-{}",
            NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
        ));
        std::fs::create_dir_all(&modules).unwrap();
        crate::library_store::tests::write_layout(&modules);
        let pack = AppPackOwners::new(
            crate::library_store::tests::shared_store(modules.clone()),
            Arc::clone(&host.host),
            modules.clone(),
            host.dir.0.join("exports"),
            host.dir.0.join("install"),
            Arc::new(Os::default()),
        );
        let clock: Arc<dyn Clock> = Arc::new(host.clock.clone());
        let history = history(&host.dir.0.join("history"), Arc::clone(&clock));
        let library = LibraryHost::new(
            Box::new(DiskFs::new(host.dir.0.join("library"))),
            Box::new(NoEnv),
            Arc::clone(&clock),
            Arc::clone(&host.host),
            Arc::new(AppProfileFiles::new(host.dir.0.clone(), Vec::new(), clock)),
            Arc::new(TestHistory(Arc::clone(&host.env))),
            Arc::new(HistorySteps::new(Arc::clone(&history))),
            None,
        );
        Self {
            run,
            pack,
            library,
            history,
            modules,
            path,
        }
    }

    fn host(&self) -> &Arc<crate::profile_host::ProfileHost> {
        &self.run.host.host
    }

    fn reads(&self) -> Reads {
        let mut pack = None;
        self.pack.with_profile(&mut |open| {
            pack = open.map(|(token, model)| (token.to_owned(), model.xml_text()));
        });
        let devices = crate::tool_hosts::OpenProfile::open_devices(&**self.host());
        Reads {
            path: self.host().profile_path(),
            modes: self.host().mode_names(),
            text: self.host().snapshot_text().unwrap(),
            unsaved: self.host().has_unsaved_changes(),
            pack,
            reset_inputs: devices.inputs,
            reset_names: devices.names,
            library_is_the_window: Arc::ptr_eq(self.library.profile(), self.host()),
        }
    }

    /// A Library change to the open profile (in memory), as Copy / Restore / Swap make it.
    fn library_change(&self, delay: f64) {
        let paths = vec![self.path.to_string_lossy().into_owned()];
        let result = self
            .library
            .profiles()
            .batch(&paths, "Copy", &mut |profile, _open| {
                profile.edit_settings(|s| s.macro_default_delay = Some(delay));
                BatchAnswer::done()
            });
        assert!(result.ok, "{result:?}");
    }

    fn delay(&self) -> Option<f64> {
        self.host().with_open(|m| m.settings().macro_default_delay)
    }

    /// `Backend.activate_gremlin(True)`: the window's copy, the toolbar's mode.
    fn start(&self) {
        self.run.start(&self.run.run.current_mode()).unwrap();
        self.run.heard();
    }

    fn stop(&self) {
        self.run.run.input_call(&InputCommand::Stop).unwrap();
        self.run.heard();
    }
}

impl Drop for Rig {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.modules);
    }
}

/// Every owner reads the same open profile before the Run, while it goes and after Stop: the
/// Run changes nothing in it (path, modes, text, unsaved state), the pack and Reset Devices
/// reads are the same, and the Library works on the window's own profile.
#[test]
fn every_owner_reads_the_same_open_profile_before_during_and_after_a_run() {
    let rig = Rig::new("reads");
    let before = rig.reads();
    assert!(before.library_is_the_window);
    assert_eq!(
        before.pack.as_ref().map(|p| p.0.as_str()),
        Some(rig.host().with_open(|m| m.id().to_string()).as_str()),
        "the profile by its own number, not its path (08 S129)"
    );
    assert!(!before.reset_inputs.is_empty(), "the profile has inputs");
    assert!(!before.unsaved);
    rig.start();
    assert!(rig.run.run.is_running());
    assert_eq!(rig.reads(), before, "while the Run goes");
    rig.stop();
    assert!(!rig.run.run.is_running());
    assert_eq!(rig.reads(), before, "after Stop");
}

/// Library: a change made to the open profile while the Run goes lands on the window's profile
/// (unsaved), every other owner sees it at once, and the Run keeps its own copy (06 S104; the
/// change applies at the next Run); Stop leaves the change where it is.
#[test]
fn a_library_change_while_running_reaches_every_owner_and_not_the_run() {
    let rig = Rig::new("library");
    rig.start();
    assert_eq!(rig.delay(), Some(0.05), "the file's own delay");
    rig.library_change(0.75);
    assert_eq!(rig.delay(), Some(0.75));
    assert!(rig.host().has_unsaved_changes());
    let after = rig.reads();
    assert!(
        after.text.contains("0.75"),
        "the window's copy has the change"
    );
    let pack = after.pack.as_ref().unwrap();
    assert_eq!(
        pack.1,
        rig.host().with_open(|m| m.xml_text()),
        "Export reads the same"
    );
    assert!(rig.run.run.is_running(), "the change did not stop the Run");
    assert_eq!(
        rig.run.engine.state()["run"],
        "running",
        "and the engine is still on its copy"
    );
    rig.stop();
    assert_eq!(rig.reads(), after, "Stop changes nothing in the profile");
    // The next Run takes the window's copy, change included.
    rig.start();
    assert_eq!(rig.reads(), after);
    rig.stop();
}

/// Device Pack / Export: the pack's profile read while the Run goes and after Stop is the open
/// profile's text with its path as the token; an edit in the window shows in it at once.
#[test]
fn the_pack_owner_reads_the_open_profile_with_its_edits_during_the_run() {
    let rig = Rig::new("pack");
    rig.start();
    rig.host()
        .with_open(|m| m.edit_settings(|s| s.macro_default_delay = Some(0.5)));
    let mut seen = None;
    rig.pack.with_profile(&mut |open| {
        seen = open.map(|(token, model)| (token.to_owned(), model.xml_text()));
    });
    let (token, text) = seen.unwrap();
    assert_eq!(token, rig.host().with_open(|m| m.id().to_string()));
    assert!(
        text.contains("0.5"),
        "the unsaved edit is in the pack's read"
    );
    rig.stop();
    let mut after = None;
    rig.pack.with_profile(&mut |open| {
        after = open.map(|(_, model)| model.xml_text());
    });
    assert_eq!(after.as_deref(), Some(text.as_str()));
}

/// History: a Save made while the Run goes is recorded as one entry named after the file, the
/// profile is clean afterwards, the Run is still running, and a Save after Stop records again.
#[test]
fn a_save_while_running_is_recorded_in_history_and_the_run_goes_on() {
    let rig = Rig::new("history");
    let recorder = crate::profile_host::HistoryRecorder::new(
        Arc::clone(&rig.history),
        rig.run.host.env.clone(),
    );
    let titles = |rig: &Rig| -> Vec<String> {
        rig.history.flush();
        rig.history
            .entries(None)
            .iter()
            .map(|e| e["title"].as_str().unwrap_or_default().to_owned())
            .collect()
    };
    let save = |rig: &Rig, delay: f64| {
        let before = rig.host().with_open(|m| m.xml_text());
        rig.host()
            .with_open(|m| m.edit_settings(|s| s.macro_default_delay = Some(delay)));
        rig.host().save(&rig.path).unwrap();
        gremlin_core::library_profiles::ProfileHistory::record_save(
            &recorder,
            &rig.path.to_string_lossy(),
            Some(&before),
            &rig.host().with_open(|m| m.xml_text()),
            &[],
        );
    };
    rig.start();
    save(&rig, 0.4);
    assert!(rig.run.run.is_running());
    assert!(!rig.host().has_unsaved_changes());
    let first = titles(&rig);
    assert_eq!(
        first
            .iter()
            .filter(|t| t.starts_with("Saved open.xml"))
            .count(),
        1,
        "{first:?}"
    );
    rig.stop();
    save(&rig, 0.6);
    let second = titles(&rig);
    assert_eq!(
        second
            .iter()
            .filter(|t| t.starts_with("Saved open.xml"))
            .count(),
        2,
        "{second:?}"
    );
    assert!(!rig.host().has_unsaved_changes());
}

/// Restore: the recovery copy of the open profile's unsaved edits is kept while the Run goes and
/// read back while it goes (the Run is not touched by the read); Restore then stops the Run
/// before the copy becomes the open profile (`Backend.restoreRecovery`), and after it every
/// owner reads the restored, unsaved profile.
#[test]
fn restore_reads_during_the_run_and_replaces_the_profile_after_its_stop() {
    use crate::profile_host::RestoreOutcome;
    let rig = Rig::new("restore");
    rig.start();
    rig.host()
        .with_open(|m| m.edit_settings(|s| s.macro_default_delay = Some(0.45)));
    let edited = rig.host().snapshot_text().unwrap();
    rig.host().keep_recovery_copy();
    let at = rig.path.to_string_lossy().into_owned();
    // Restore reads the kept copy (`Backend._restore_recovery`).
    let outcome = rig.host().read_recovery(&at);
    assert_eq!(outcome, RestoreOutcome::Restored);
    assert!(
        rig.run.run.is_running(),
        "reading the copy does not stop the Run"
    );
    assert_eq!(rig.run.engine.state()["run"], "running");
    // The old program stops the Run between the read and `self.profile = restored`.
    rig.stop();
    rig.host().adopt_restored();
    let restored = rig.reads();
    assert_eq!(restored.text, edited, "the edits are back");
    assert!(restored.unsaved, "and still unsaved");
    assert_eq!(restored.path.as_deref(), Some(rig.path.as_path()));
    assert_eq!(
        restored.pack.as_ref().map(|p| p.1.clone()),
        Some(edited),
        "Export reads the restored profile"
    );
    assert!(!rig.run.run.is_running());
    // The engine follows the window's restored copy, and the next Run takes it.
    rig.run.engine.follow_open_profile(
        rig.host().snapshot_text().unwrap(),
        rig.host().profile_path(),
    );
    rig.start();
    assert!(rig.run.run.is_running());
    rig.stop();
}
