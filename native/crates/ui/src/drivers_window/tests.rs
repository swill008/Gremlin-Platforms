// SPDX-License-Identifier: GPL-3.0-only

//! The Drivers window's rules (06 S185-S188), against a fake backend and a `VirtualClock`.
//! They hold the old model's rules and end-to-end flows: no real registry, vJoyConfig, elevation or Windows
//! restart is touched; the job, results and pending files are real files in a temp folder.

use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use gremlin_core::clock::VirtualClock;
use gremlin_helper::drivers::{self as hd, JobResult};

use super::*;

static FOLDERS: AtomicUsize = AtomicUsize::new(0);

/// A temp folder that goes with the test.
struct Folder(PathBuf);

impl Folder {
    fn new() -> Self {
        let n = FOLDERS.fetch_add(1, Ordering::SeqCst);
        let path = std::env::temp_dir().join(format!("gremlin-h8-{}-{n}", std::process::id()));
        std::fs::create_dir_all(path.join("drivers")).unwrap();
        Self(path)
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

struct FakeProcess {
    running: Arc<AtomicBool>,
    closed: Arc<AtomicBool>,
}

impl Process for FakeProcess {
    fn running(&mut self) -> bool {
        self.running.load(Ordering::SeqCst)
    }
    fn close(&mut self) {
        self.closed.store(true, Ordering::SeqCst);
    }
}

struct Fake {
    folder: Folder,
    has_app: bool,
    versions: Mutex<Vec<(String, String)>>,
    devices: Mutex<Option<Vec<VJoyDevice>>>,
    busy: Mutex<Vec<i64>>,
    launched: Mutex<Vec<(String, String)>>,
    launch_error: Mutex<Option<LaunchError>>,
    fail: Mutex<Option<(&'static str, BackendError)>>,
    running: Arc<AtomicBool>,
    closed: Arc<AtomicBool>,
    restarts: AtomicUsize,
}

impl Fake {
    fn new(versions: &[(&str, &str)]) -> Self {
        Self {
            folder: Folder::new(),
            has_app: true,
            versions: Mutex::new(
                versions
                    .iter()
                    .map(|(k, v)| ((*k).to_owned(), (*v).to_owned()))
                    .collect(),
            ),
            devices: Mutex::new(Some(Vec::new())),
            busy: Mutex::new(Vec::new()),
            launched: Mutex::new(Vec::new()),
            launch_error: Mutex::new(None),
            fail: Mutex::new(None),
            running: Arc::new(AtomicBool::new(true)),
            closed: Arc::new(AtomicBool::new(false)),
            restarts: AtomicUsize::new(0),
        }
    }

    /// The next calls of `name` raise this.
    fn fail_with(&self, name: &'static str, error: BackendError) {
        *self.fail.lock().unwrap() = Some((name, error));
    }

    fn failure(&self, name: &str) -> Result<(), BackendError> {
        match &*self.fail.lock().unwrap() {
            Some((n, e)) if *n == name => Err(e.clone()),
            _ => Ok(()),
        }
    }

    fn set_version(&self, key: &str, version: &str) {
        let mut all = self.versions.lock().unwrap();
        for entry in all.iter_mut().filter(|(k, _)| k == key) {
            entry.1 = version.to_owned();
        }
    }

    /// The results file of the last launch.
    fn results_path(&self) -> PathBuf {
        let params = self.launched.lock().unwrap().last().unwrap().1.clone();
        let rest = params.split("--results \"").nth(1).unwrap();
        PathBuf::from(rest.split('"').next().unwrap())
    }

    fn jobs_path(&self) -> PathBuf {
        let params = self.launched.lock().unwrap().last().unwrap().1.clone();
        let rest = params.split("--jobs \"").nth(1).unwrap();
        PathBuf::from(rest.split('"').next().unwrap())
    }

    fn write_results(&self, results: &[JobResult], finished: bool) {
        hd::write_results(&self.results_path(), results, finished).unwrap();
    }
}

impl DriversBackend for Fake {
    fn installed_versions(&self) -> Result<Vec<(String, String)>, BackendError> {
        self.failure("installed_versions")?;
        Ok(self.versions.lock().unwrap().clone())
    }
    fn app_dir(&self) -> Option<PathBuf> {
        self.has_app.then(|| self.folder.0.clone())
    }
    fn temp_dir(&self) -> PathBuf {
        self.folder.0.clone()
    }
    fn lost_path(&self) -> PathBuf {
        self.folder.0.join("vjoy_lost.json")
    }
    fn vjoy_devices(&self) -> Result<Vec<VJoyDevice>, BackendError> {
        self.failure("vjoy_devices")?;
        self.devices
            .lock()
            .unwrap()
            .clone()
            .ok_or_else(|| BackendError::new("unreadable"))
    }
    fn busy_ids(&self) -> Result<Vec<i64>, BackendError> {
        self.failure("busy_ids")?;
        Ok(self.busy.lock().unwrap().clone())
    }
    fn launch(&self, file: &str, params: &str) -> Result<Box<dyn Process>, LaunchError> {
        let launch_error = self.launch_error.lock().unwrap().clone();
        if let Some(e) = launch_error {
            return Err(e);
        }
        self.launched
            .lock()
            .unwrap()
            .push((file.to_owned(), params.to_owned()));
        Ok(Box::new(FakeProcess {
            running: Arc::clone(&self.running),
            closed: Arc::clone(&self.closed),
        }))
    }
    fn restart(&self) -> Result<(), BackendError> {
        self.failure("restart")?;
        self.restarts.fetch_add(1, Ordering::SeqCst);
        Ok(())
    }
}

fn dev(id: i64, axes: &[&str], buttons: i64, hats: i64) -> VJoyDevice {
    let axes: Vec<String> = axes.iter().map(|a| (*a).to_owned()).collect();
    VJoyDevice::new(id, &axes, buttons, hats)
}

/// A window that has read the fake and taken what vJoy has (the worker's job).
fn window(fake: &Fake) -> (DriversWindow, VirtualClock) {
    let clock = VirtualClock::starting_now();
    let mut w = DriversWindow::new(Arc::new(clock.clone()));
    w.reload(fake);
    read_vjoy(&mut w, fake);
    (w, clock)
}

fn read_vjoy(w: &mut DriversWindow, fake: &Fake) {
    let fx = w.take_effects();
    if fx.read_vjoy {
        w.got_current(fake, read_layout(fake));
    }
}

use crate::test_log::{capture_logs, logged};

const ALL: [&str; 8] = ["x", "y", "z", "rx", "ry", "rz", "sl0", "sl1"];

fn keys(w: &DriversWindow) -> Vec<(String, String, bool, bool)> {
    w.rows()
        .into_iter()
        .map(|r| (r.status.key, r.label, r.selected, r.selectable))
        .collect()
}

#[test]
fn rows_select_missing_and_leave_older_cleared() {
    let fake = Fake::new(&[
        ("vjoy", ""),
        ("vigembus", "1.21.442.0"),
        ("hidhide", "1.5.230"),
    ]);
    let (w, _) = window(&fake);
    assert_eq!(
        keys(&w),
        vec![
            ("vjoy".into(), "not installed".into(), true, true),
            (
                "vigembus".into(),
                "update available: 1.21.442.0 \u{2192} 1.22.0".into(),
                false,
                true
            ),
            ("hidhide".into(), "1.5.230".into(), false, false),
        ]
    );
}

#[test]
fn a_reload_keeps_what_the_user_ticked() {
    let fake = Fake::new(&[
        ("vjoy", ""),
        ("vigembus", "1.21.0.0"),
        ("hidhide", "1.5.230"),
    ]);
    let (mut w, _) = window(&fake);
    w.set_selected("vjoy", false);
    w.set_selected("vigembus", true);
    w.set_selected("hidhide", true); // not selectable: ignored
    w.reload(&fake);
    let picks: Vec<bool> = keys(&w).iter().map(|k| k.2).collect();
    assert_eq!(picks, vec![false, true, false]);
}

#[test]
fn describe_lists_the_steps_in_order_and_the_restart_line() {
    let fake = Fake::new(&[
        ("vjoy", ""),
        ("vigembus", "1.21.0.0"),
        ("hidhide", "1.5.230"),
    ]);
    let (mut w, _) = window(&fake);
    w.set_selected("vigembus", true);
    let text = w.describe(&fake);
    assert_eq!(
        text,
        "The program will do these steps, in this order:\n\
         1. Install vJoy 2.2.2.0.\n\
         2. Set up 1 vJoy device.\n\
         3. Update ViGEmBus 1.21.0.0 to 1.22.0.\n\
         \n\
         Windows asks for administrator permission once, before the first step.\n\
         If a driver needs a restart, you'll see a message when the steps end."
    );
}

#[test]
fn nothing_selected_describes_nothing_and_apply_does_nothing() {
    let fake = Fake::new(&[
        ("vjoy", "2.2.2.0"),
        ("vigembus", "1.22.0"),
        ("hidhide", "1.5.230"),
    ]);
    let (mut w, _) = window(&fake);
    assert_eq!(w.describe(&fake), "");
    assert!(!w.apply(&fake));
    assert!(fake.launched.lock().unwrap().is_empty());
}

#[test]
fn the_hidhide_update_is_a_two_step_text_with_a_remove_job() {
    let fake = Fake::new(&[
        ("vjoy", "2.2.2.0"),
        ("vigembus", "1.22.0"),
        ("hidhide", "1.4.0"),
    ]);
    let (mut w, _) = window(&fake);
    w.set_selected("hidhide", true);
    let text = w.describe(&fake);
    assert!(text.contains("1. Remove HidHide 1.4.0."));
    assert!(text.contains(
        "HidHide update, step 1 of 2: Windows needs a restart. After it, the program installs \
         HidHide 1.5.230 and asks for one more restart. Your devices aren't hidden until then."
    ));
    assert!(!text.contains("If a driver needs a restart"));
}

#[test]
fn a_vjoy_update_carries_the_current_devices_and_has_an_info_text() {
    let fake = Fake::new(&[
        ("vjoy", "2.1.9.1"),
        ("vigembus", "1.22.0"),
        ("hidhide", "1.5.230"),
    ]);
    *fake.devices.lock().unwrap() = Some(vec![dev(1, &["x", "y"], 8, 0), dev(3, &["x"], 2, 1)]);
    let (mut w, _) = window(&fake);
    assert!(w.rows()[0].selectable && !w.rows()[0].selected);
    assert_eq!(w.update_info(&fake), "");
    w.set_selected("vjoy", true);
    assert_eq!(
        w.update_info(&fake),
        hd::update_info_text(&[dev(1, &["x", "y"], 8, 0), dev(3, &["x"], 2, 1)])
    );
    assert!(w.update_info(&fake).contains("(vJoy 1, vJoy 3)"));
    assert!(w.changes_vjoy(&fake));
    assert!(w.apply(&fake));
    let jobs = hd::read_jobs(&fake.jobs_path()).unwrap();
    assert_eq!(jobs.len(), 1);
    assert_eq!(jobs[0].op, "update");
    assert_eq!(jobs[0].devices.len(), 2);
    assert!(jobs[0].files[0]
        .path
        .ends_with("vJoySetup_v2.2.2.0_Win10_Win11.exe"));
    assert_eq!(jobs[0].files[0].kind, "bundled");
}

#[test]
fn the_window_shows_what_vjoy_has_until_the_user_edits() {
    let fake = Fake::new(&[("vjoy", "2.2.2.0")]);
    *fake.devices.lock().unwrap() = Some(vec![dev(1, &["x", "y", "z"], 32, 1)]);
    let (mut w, _) = window(&fake);
    assert_eq!(w.preset(), CUSTOM);
    assert_eq!(w.device_rows()[0].device, dev(1, &["x", "y", "z"], 32, 1));
    assert!(!w.edited_now());
    assert_eq!(w.warning(), "");
    w.set_device(0, &["x".into(), "y".into()], 32, 1);
    assert!(w.edited_now());
    assert_eq!(w.warning(), VJOY_WARNING);
    // Edited layouts survive a read of what vJoy has.
    w.reload(&fake);
    read_vjoy(&mut w, &fake);
    assert_eq!(w.device_rows()[0].device.axes, vec!["x", "y"]);
    let text = w.describe(&fake);
    assert!(text.contains("1. Set up 1 vJoy device."));
    assert!(text.ends_with(VJOY_WARNING));
}

#[test]
fn device_count_follows_the_lowest_free_id_and_the_countdown() {
    let fake = Fake::new(&[("vjoy", "2.2.2.0")]);
    *fake.devices.lock().unwrap() = Some(vec![dev(1, &ALL, 128, 4), dev(3, &ALL, 126, 4)]);
    let (mut w, _) = window(&fake);
    assert_eq!(w.add_preview(), "vJoy 2 \u{b7} 127 buttons");
    w.set_device_count(3);
    let ids: Vec<i64> = w.device_rows().iter().map(|r| r.device.id).collect();
    assert_eq!(ids, vec![1, 2, 3]);
    assert_eq!(w.device_rows()[1].device.buttons, 127);
    assert_eq!(w.preset(), CUSTOM);
    // Lowering removes the highest ids; 0 and 99 are clamped to 1..16.
    w.set_device_count(0);
    assert_eq!(w.device_rows().len(), 1);
    w.set_device_count(99);
    assert_eq!(w.device_rows().len(), 16);
    assert_eq!(w.add_preview(), "");
    w.add_device();
    assert_eq!(w.device_rows().len(), 16);
}

#[test]
fn presets_set_the_list_and_are_found_again() {
    let fake = Fake::new(&[("vjoy", "")]);
    let (mut w, _) = window(&fake);
    assert_eq!(w.preset(), DEFAULT_PRESET);
    assert_eq!(
        w.presets(),
        vec!["1 device, full", "2 devices, full", "Custom"]
    );
    w.set_preset("2 devices, full");
    assert_eq!(w.device_rows().len(), 2);
    assert_eq!(w.preset(), "2 devices, full");
    w.set_preset("No such preset");
    assert_eq!(w.preset(), "2 devices, full");
    w.set_preset(CUSTOM);
    assert_eq!(w.preset(), CUSTOM);
    // Back to the layout of a preset by editing.
    w.set_preset("2 devices, full");
    w.remove_device(1);
    assert_eq!(w.preset(), CUSTOM);
    assert_eq!(w.device_rows().len(), 1);
    w.remove_device(0); // the last device stays
    assert_eq!(w.device_rows().len(), 1);
    w.remove_device(7);
    assert_eq!(w.device_rows().len(), 1);
}

#[test]
fn axes_clear_one_by_one_but_the_last_stays() {
    let fake = Fake::new(&[("vjoy", "")]);
    let (mut w, _) = window(&fake);
    w.set_device(0, &["X".into(), "nonsense".into(), "sl0".into()], 500, 9);
    let d = w.device_rows()[0].device.clone();
    assert_eq!(
        (d.axes.clone(), d.buttons, d.hats),
        (vec!["x".to_owned(), "sl0".to_owned()], 128, 4)
    );
    w.set_device(0, &["nonsense".into()], 4, 1);
    assert_eq!(w.device_rows()[0].device.axes, vec!["x", "sl0"]); // none known: kept
    w.set_axis(0, "SL0", false);
    assert_eq!(w.device_rows()[0].device.axes, vec!["x"]);
    assert_eq!(w.device_rows()[0].locked, vec!["x"]);
    w.set_axis(0, "x", false); // the last one stays
    assert_eq!(w.device_rows()[0].device.axes, vec!["x"]);
    w.set_axis(0, "rz", true);
    assert_eq!(w.device_rows()[0].device.axes, vec!["x", "rz"]);
    w.set_axis(0, "bogus", true);
    w.set_axis(5, "x", true);
    assert_eq!(w.device_rows()[0].device.axes, vec!["x", "rz"]);
    assert_eq!(
        DriversWindow::device_summary(&["x".into(), "y".into(), "sl0".into()], 8, 0),
        "3 axes (X, Y, S1), 8 buttons, 0 hats"
    );
}

#[test]
fn the_line_under_the_list_names_the_rows_in_view() {
    let fake = Fake::new(&[("vjoy", "")]);
    let (mut w, _) = window(&fake);
    assert_eq!(w.showing_text(0, 5), "Showing 1 device");
    w.set_device_count(10);
    assert_eq!(w.showing_text(0, 10), "Showing all 10 devices");
    assert_eq!(w.showing_text(0, 0), "Showing all 10 devices");
    assert_eq!(w.showing_text(2, 4), "Showing 3-6 of 10 devices");
    assert_eq!(w.showing_text(8, 4), "Showing 9-10 of 10 devices");
    assert_eq!(w.showing_text(-3, 4), "Showing 1-4 of 10 devices");
}

#[test]
fn deleted_devices_are_named_in_the_prompt() {
    let fake = Fake::new(&[("vjoy", "2.2.2.0")]);
    *fake.devices.lock().unwrap() = Some(vec![
        dev(1, &ALL, 128, 4),
        dev(2, &ALL, 127, 4),
        dev(3, &ALL, 126, 4),
    ]);
    let (mut w, _) = window(&fake);
    w.remove_device(2);
    let text = w.describe(&fake);
    assert!(text.contains("1. Set up 2 vJoy devices."));
    assert!(text.contains("vJoy device 3 will be deleted."));
}

#[test]
fn alike_devices_ask_before_apply() {
    let fake = Fake::new(&[("vjoy", "2.2.2.0")]);
    *fake.devices.lock().unwrap() = Some(vec![dev(1, &ALL, 128, 4)]);
    let (mut w, _) = window(&fake);
    assert_eq!(w.alike_warning(&fake), "");
    w.set_device_count(2);
    w.set_device(0, &ALL.map(String::from), 50, 4);
    w.set_device(1, &ALL.map(String::from), 50, 4);
    assert_eq!(
        w.alike_warning(&fake),
        "vJoy 1 and vJoy 2 have the same number of axes, buttons and hats, so \
         Gremlin-Platforms can't tell them apart and won't use them. Continue anyway?"
    );
}

#[test]
fn busy_devices_ask_only_when_they_change_and_not_during_our_own_run() {
    let fake = Fake::new(&[("vjoy", "2.2.2.0")]);
    *fake.devices.lock().unwrap() = Some(vec![dev(1, &ALL, 128, 4), dev(2, &ALL, 127, 4)]);
    *fake.busy.lock().unwrap() = vec![2, 1, 2];
    let (mut w, _) = window(&fake);
    assert_eq!(w.in_use(), vec![1, 2]);
    assert!(w.device_rows().iter().all(|r| r.in_use));
    assert_eq!(w.in_use_warning(&fake), ""); // nothing edited: no setup job
    w.set_device(1, &["x".into()], 5, 0);
    assert_eq!(
        w.in_use_warning(&fake),
        "vJoy 2 is in use by another program. Changing it can stop that program's \
         controls working until it restarts. Change it anyway?"
    );
    // Our own Run holds them: none shown, none asked about, and read again after Stop.
    assert!(w.set_run_active(true));
    assert!(w.in_use().is_empty());
    assert_eq!(w.in_use_warning(&fake), "");
    assert!(!w.set_run_active(true));
    let _ = w.take_effects();
    assert!(w.set_run_active(false));
    assert!(w.take_effects().read_busy);
    w.got_in_use(vec![2]);
    assert!(w.take_effects().in_use_read);
    assert_eq!(w.in_use(), vec![2]);
}

#[test]
fn apply_writes_the_job_file_and_starts_the_helper() {
    let fake = Fake::new(&[("vjoy", ""), ("vigembus", "1.22.0"), ("hidhide", "1.5.230")]);
    let (mut w, _) = window(&fake);
    assert!(w.apply(&fake));
    assert!(w.busy());
    assert_eq!(w.progress(), WAITING_TEXT);
    assert!(w.take_effects().poll);
    assert!(w.polling());
    assert!(!w.apply(&fake)); // busy
    let launched = fake.launched.lock().unwrap().clone();
    assert_eq!(launched.len(), 1);
    assert!(launched[0].0.ends_with("Gremlin Device Helper.exe"));
    assert!(launched[0]
        .1
        .contains(&format!("--parent {}", std::process::id())));
    let jobs = hd::read_jobs(&fake.jobs_path()).unwrap();
    let ops: Vec<(&str, &str)> = jobs
        .iter()
        .map(|j| (j.op.as_str(), j.driver.as_str()))
        .collect();
    assert_eq!(ops, vec![("install", "vjoy"), ("vjoy_setup", "vjoy")]);
    assert_eq!(jobs[1].devices.len(), 1);
}

#[test]
fn a_run_shows_each_step_and_ends_with_a_row_per_job() {
    let fake = Fake::new(&[
        ("vjoy", ""),
        ("vigembus", "1.21.0.0"),
        ("hidhide", "1.5.230"),
    ]);
    let (mut w, _) = window(&fake);
    w.set_selected("vigembus", true);
    assert!(w.apply(&fake));
    let _ = w.take_effects();
    // Nothing written yet: still waiting.
    w.poll(&fake);
    assert_eq!(w.progress(), WAITING_TEXT);
    fake.write_results(
        &[
            JobResult::state_only("running"),
            JobResult::state_only("waiting"),
            JobResult::state_only("waiting"),
        ],
        false,
    );
    w.poll(&fake);
    assert_eq!(w.progress(), "Installing vJoy 2.2.2.0\u{2026}");
    fake.set_version("vjoy", "2.2.2.0");
    fake.write_results(
        &[
            JobResult::new("done", "vJoy installed", false, "bundled"),
            JobResult::state_only("running"),
            JobResult::state_only("waiting"),
        ],
        false,
    );
    w.poll(&fake);
    assert_eq!(w.progress(), "Setting up the vJoy devices\u{2026}");
    fake.set_version("vigembus", "1.22.0");
    fake.write_results(
        &[
            JobResult::new("done", "vJoy installed", false, "bundled"),
            JobResult::new("done", "", false, ""),
            JobResult::new("failed", "Installer exit code 5", true, ""),
        ],
        true,
    );
    w.poll(&fake);
    assert!(!w.busy());
    assert!(!w.polling());
    assert_eq!(w.progress(), "");
    assert!(fake.closed.load(Ordering::SeqCst));
    let fx = w.take_effects();
    assert!(fx.finished && fx.read_vjoy);
    assert_eq!(
        w.results().to_vec(),
        vec![
            ResultRow {
                driver: "vJoy".into(),
                state: "done".into(),
                message: "vJoy installed".into()
            },
            ResultRow {
                driver: "vJoy devices".into(),
                state: "done".into(),
                message: "Done.".into()
            },
            ResultRow {
                driver: "ViGEmBus".into(),
                state: "failed".into(),
                message: "Installer exit code 5".into()
            },
        ]
    );
    assert!(w.restart_needed());
    // The list was read again: vJoy and ViGEmBus are as installed now.
    assert_eq!(w.rows()[0].status.state, "same");
}

#[test]
fn a_helper_that_ended_without_finishing_fails_every_row() {
    let fake = Fake::new(&[("vjoy", ""), ("vigembus", "1.22.0"), ("hidhide", "1.5.230")]);
    let (mut w, _) = window(&fake);
    assert!(w.apply(&fake));
    fake.running.store(false, Ordering::SeqCst);
    w.poll(&fake);
    assert!(!w.busy());
    assert_eq!(w.progress(), ENDED_TEXT);
    assert!(w
        .results()
        .iter()
        .all(|r| r.state == "failed" && r.message == ENDED_TEXT));
}

#[test]
fn a_helper_that_never_finishes_is_given_up_on_after_30_minutes() {
    let fake = Fake::new(&[("vjoy", ""), ("vigembus", "1.22.0"), ("hidhide", "1.5.230")]);
    let (mut w, clock) = window(&fake);
    assert!(w.apply(&fake));
    clock.step(Duration::from_secs(29 * 60));
    w.poll(&fake);
    assert!(w.busy());
    clock.step(Duration::from_secs(2 * 60));
    w.poll(&fake);
    assert!(!w.busy());
    assert_eq!(w.progress(), GAVE_UP_TEXT);
    assert_eq!(w.results()[0].message, GAVE_UP_TEXT);
}

#[test]
fn a_declined_prompt_a_failed_start_and_no_app_say_so() {
    let fake = Fake::new(&[("vjoy", ""), ("vigembus", "1.22.0"), ("hidhide", "1.5.230")]);
    let (mut w, _) = window(&fake);
    *fake.launch_error.lock().unwrap() = Some(LaunchError::Refused);
    assert!(!w.apply(&fake));
    assert_eq!(w.progress(), REFUSED_TEXT);
    assert!(!w.busy());
    *fake.launch_error.lock().unwrap() = Some(LaunchError::Failed("boom".into()));
    assert!(!w.apply(&fake));
    assert_eq!(
        w.progress(),
        "Gremlin Device Helper didn't start: boom. Try again."
    );
    let mut none = Fake::new(&[("vjoy", "")]);
    none.has_app = false;
    let (mut w, _) = window(&none);
    assert!(!w.apply(&none));
    assert_eq!(w.progress(), NO_APP_TEXT);
    assert!(!w.repair_now(&none)); // nothing lost: nothing to put back
}

#[test]
fn the_hidhide_update_leaves_pending_and_finishes_after_the_restart() {
    let fake = Fake::new(&[
        ("vjoy", "2.2.2.0"),
        ("vigembus", "1.22.0"),
        ("hidhide", "1.4.0"),
    ]);
    let (mut w, _) = window(&fake);
    assert!(!w.pending_hidhide());
    w.set_selected("hidhide", true);
    assert!(w.apply(&fake));
    fake.write_results(
        &[JobResult::new("done", "HidHide removed", false, "")],
        true,
    );
    w.poll(&fake);
    // Step 1 done: a restart is needed and the second half waits in pending.json.
    assert!(w.restart_needed());
    assert!(w.pending_hidhide());
    assert_eq!(w.pending_version(), "1.5.230");
    let pending = hd::read_pending(&fake.folder.0).unwrap();
    assert_eq!(pending["hidhide"]["kind"], "bundled");
    assert!(pending["hidhide"]["file"]
        .as_str()
        .unwrap()
        .ends_with("HidHide_1.5.230_x64.exe"));
    // After the restart: step 2 installs from it and clears it.
    fake.set_version("hidhide", "");
    w.reload(&fake);
    assert!(w.finish_hidhide(&fake));
    assert!(w.describe(&fake).contains("Install HidHide"));
    assert_eq!(w.progress(), WAITING_TEXT);
    assert!(!w.finish_hidhide(&fake)); // busy
    let jobs = hd::read_jobs(&fake.jobs_path()).unwrap();
    assert_eq!(
        (jobs[0].op.as_str(), jobs[0].driver.as_str()),
        ("install", "hidhide")
    );
    fake.write_results(&[JobResult::new("done", "", false, "")], false);
    w.poll(&fake);
    assert_eq!(w.progress(), "Waiting for Gremlin Device Helper\u{2026}");
    fake.set_version("hidhide", "1.5.230");
    fake.write_results(
        &[JobResult::new("done", "HidHide installed", false, "")],
        true,
    );
    w.poll(&fake);
    assert!(w.restart_needed());
    assert!(!w.pending_hidhide());
    assert!(hd::read_pending(&fake.folder.0).is_none());
    // Without a pending file there is no step 2.
    assert!(!w.finish_hidhide(&fake));
}

#[test]
fn a_vjoy_update_that_loses_a_device_offers_to_put_it_back() {
    let fake = Fake::new(&[
        ("vjoy", "2.1.9.1"),
        ("vigembus", "1.22.0"),
        ("hidhide", "1.5.230"),
    ]);
    *fake.devices.lock().unwrap() = Some(vec![dev(1, &ALL, 128, 4), dev(4, &["x", "y"], 8, 0)]);
    let (mut w, _) = window(&fake);
    w.set_selected("vjoy", true);
    assert!(w.apply(&fake));
    let lost = dev(4, &["x", "y"], 8, 0);
    let mut result = JobResult::new("done", "vJoy updated", false, "bundled");
    result.lost = vec![lost.clone()];
    result.added = vec![1];
    fake.set_version("vjoy", "2.2.2.0");
    fake.write_results(&[result], true);
    w.poll(&fake);
    assert_eq!(
        w.results()[0].message,
        "vJoy updated vJoy 1 was added by the vJoy update."
    );
    assert_eq!(w.lost_text(), hd::lost_text(std::slice::from_ref(&lost)));
    // Repair Later keeps them in the file only; Repair Now is a vjoy_restore job.
    w.repair_later();
    assert_eq!(w.lost_text(), "");
    hd::write_lost(&fake.lost_path(), std::slice::from_ref(&lost)).unwrap();
    *fake.devices.lock().unwrap() = Some(vec![dev(1, &ALL, 128, 4)]);
    w.reload(&fake);
    read_vjoy(&mut w, &fake);
    let rows = w.lost_rows();
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].summary, "2 axes (X, Y), 8 buttons, 0 hats");
    assert!(!w.repair_device(&fake, 9));
    assert!(w.repair_device(&fake, 4));
    let jobs = hd::read_jobs(&fake.jobs_path()).unwrap();
    assert_eq!(
        (jobs[0].op.as_str(), jobs[0].devices.len()),
        ("vjoy_restore", 1)
    );
    assert_eq!(w.progress(), WAITING_TEXT);
    // Back again: the remembered one leaves the file and the list.
    fake.write_results(&[JobResult::new("done", "vJoy repaired", false, "")], true);
    *fake.devices.lock().unwrap() = Some(vec![dev(1, &ALL, 128, 4), lost]);
    w.poll(&fake);
    read_vjoy(&mut w, &fake);
    assert!(w.lost_rows().is_empty());
    assert!(hd::read_lost(&fake.lost_path()).is_empty());
}

#[test]
fn a_result_only_an_unreadable_vjoy_read_changes_nothing() {
    let fake = Fake::new(&[("vjoy", "2.2.2.0")]);
    *fake.devices.lock().unwrap() = None;
    let (w, _) = window(&fake);
    assert!(w.current().is_empty());
    assert_eq!(w.preset(), DEFAULT_PRESET);
    assert_eq!(w.device_rows().len(), 1);
}

#[test]
fn the_axis_list_pairs_names_with_labels() {
    let axes = DriversWindow::axis_names();
    assert_eq!(axes.len(), 8);
    assert_eq!(axes[0], ("x", "X"));
    assert_eq!(axes[6], ("sl0", "S1"));
}

#[test]
fn versions_compare_like_python() {
    assert_eq!(hd::compare_versions("1.5.230", "1.5.230.0"), 0);
    assert_eq!(hd::compare_versions("2.1.9.1", "2.2.2.0"), -1);
    assert_eq!(hd::compare_versions("1.22", "1.21.442.0"), 1);
    assert_eq!(hd::compare_versions("v1.2", "1.2"), 0);
    assert_eq!(hd::version_tuple("2.2.2.0 beta 7"), vec![2, 2, 2, 0, 7]);
}

// -- what the old program's DriversModel did with a failing read (H8-FIX) --------------------------

#[test]
fn a_failing_status_read_is_logged_as_python_logged_it() {
    capture_logs();
    let fake = Fake::new(&[("vjoy", "")]);
    fake.fail_with("installed_versions", BackendError::new("registry gone"));
    let (w, _) = window(&fake);
    assert!(w.rows().is_empty());
    assert!(logged(
        "WARN: Driver status could not be read: registry gone"
    ));
}

#[test]
fn a_failing_layout_read_and_busy_read_are_logged_as_python_logged_them() {
    capture_logs();
    let fake = Fake::new(&[("vjoy", "2.2.2.0")]);
    fake.fail_with("vjoy_devices", BackendError::new("vJoyConfig broke"));
    let (w, _) = window(&fake);
    assert!(w.current().is_empty());
    assert!(logged("WARN: vJoy layout read failed: vJoyConfig broke"));
    let fake = Fake::new(&[("vjoy", "2.2.2.0")]);
    *fake.devices.lock().unwrap() = Some(vec![dev(1, &ALL, 8, 0)]);
    fake.fail_with("busy_ids", BackendError::new("no busy list"));
    let (w, _) = window(&fake);
    // The old program kept the layout and read the busy ids as none.
    assert_eq!(w.current().len(), 1);
    assert!(logged(
        "WARN: vJoy busy devices could not be read: no busy list"
    ));
}

#[test]
#[should_panic(expected = "drivers guard")]
fn a_test_guard_in_the_layout_read_is_not_swallowed() {
    let fake = Fake::new(&[("vjoy", "2.2.2.0")]);
    fake.fail_with("busy_ids", BackendError::guard("drivers guard"));
    set_test_hooks(5, true);
    let _ = window(&fake);
}

#[test]
fn a_failing_restart_is_logged_and_a_guard_is_not_swallowed() {
    capture_logs();
    let fake = Fake::new(&[("vjoy", "")]);
    fake.fail_with("restart", BackendError::new("shutdown failed"));
    restart_now(&fake);
    assert!(logged("WARN: Windows restart failed: shutdown failed"));
    let guarded = std::panic::catch_unwind(|| {
        let fake = Fake::new(&[("vjoy", "")]);
        fake.fail_with("restart", BackendError::guard("restart guard"));
        restart_now(&fake);
    });
    assert!(guarded.is_err());
}

#[test]
fn a_pending_entry_without_a_file_raises_as_python_did() {
    capture_logs();
    let fake = Fake::new(&[("vjoy", "2.2.2.0"), ("hidhide", "")]);
    let (mut w, _) = window(&fake);
    hd::write_pending(
        &fake.folder.0,
        &serde_json::json!({"hidhide": {"version": "1.5.230"}}),
    )
    .unwrap();
    assert!(!w.finish_hidhide(&fake));
    assert!(logged("ERROR: finishHidHide raised: not found: 'file'"));
    // The old program had set the step before the entry failed.
    assert_eq!(w.hidhide_step, "install");
    assert!(fake.launched.lock().unwrap().is_empty());
}

#[test]
fn the_job_file_error_reads_in_plain_words() {
    let mut fake = Fake::new(&[("vjoy", ""), ("vigembus", "1.22.0"), ("hidhide", "1.5.230")]);
    let blocker = fake.folder.0.join("blocker");
    std::fs::write(&blocker, b"a file").unwrap();
    fake.folder.0 = blocker.clone();
    let (mut w, _) = window(&fake);
    // The folder is a file: the window says why in plain words and names it (question 22 a).
    assert!(!w.apply(&fake));
    let text = w.progress();
    assert!(
        text.starts_with("The program couldn't prepare the steps for Gremlin Device Helper: "),
        "{text}"
    );
    assert!(text.ends_with(" (blocker). Try again."), "{text}");
    assert!(
        !text.contains("WinError") && !text.contains("Errno"),
        "{text}"
    );
}

// -- the file errors the Drivers window logs read as the old program's OSError (ERR-TEXT) -----------

/// `str(OSError)` of a path as the old program repr shows it in the text.
fn shown(path: &std::path::Path) -> String {
    gremlin_core::py_repr::str_repr(&path.to_string_lossy())
}

/// the old program's Drivers model got current: `_log.warning(f"vjoy_lost.json could not be pruned:
/// {exc}")`. The old program's `open(tmp, "w")` on a folder says `[Errno 13] Permission denied: 'p'`.
#[test]
fn a_prune_that_cannot_write_logs_pythons_oserror_text() {
    capture_logs();
    let fake = Fake::new(&[("vjoy", "2.2.2.0")]);
    let (mut w, _) = window(&fake);
    let (a, b) = (dev(1, &ALL, 8, 0), dev(2, &ALL, 8, 0));
    hd::write_lost(&fake.lost_path(), &[a.clone(), b]).unwrap();
    let tmp = fake.folder.0.join("vjoy_lost.json.tmp");
    std::fs::create_dir(&tmp).unwrap();
    // `a` is back with its layout, `b` is still lost: the file is rewritten, and cannot be.
    w.got_current(&fake, Some((vec![a], vec![])));
    assert!(logged(&format!(
        "WARN: vjoy_lost.json could not be pruned: [Errno 13] Permission denied: {}",
        shown(&tmp)
    )));
}

/// the old program's Drivers model hidhide done: `_log.warning(f"pending.json could not be written:
/// {exc}")` for the write (atomic write json) and for the clear (`Path.unlink`, a Windows
/// call: `[WinError 5] Access is denied: 'p'`).
#[test]
fn a_pending_file_that_cannot_be_written_or_cleared_logs_pythons_oserror_text() {
    capture_logs();
    let fake = Fake::new(&[("vjoy", ""), ("hidhide", "1.5.230")]);
    let (mut w, _) = window(&fake);
    let drivers = fake.folder.0.join("drivers");
    std::fs::create_dir_all(&drivers).unwrap();
    let tmp = drivers.join("pending.json.tmp");
    std::fs::create_dir(&tmp).unwrap();
    let job = |op: &str| hd::Job {
        op: op.to_owned(),
        driver: "hidhide".to_owned(),
        files: Vec::new(),
        devices: Vec::new(),
    };
    assert!(!w.hidhide_done(&fake, &job("remove")));
    assert!(logged(&format!(
        "WARN: pending.json could not be written: [Errno 13] Permission denied: {}",
        shown(&tmp)
    )));
    // The clear: a folder in the place of the file cannot be unlinked.
    let pending = drivers.join("pending.json");
    std::fs::create_dir(&pending).unwrap();
    std::fs::write(pending.join("keep"), b"x").unwrap();
    w.hidhide_step = "install";
    assert!(!w.hidhide_done(&fake, &job("install")));
    assert!(logged(&format!(
        "WARN: pending.json could not be written: [WinError 5] Access is denied: {}",
        shown(&pending)
    )));
}
