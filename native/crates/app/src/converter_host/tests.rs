// SPDX-License-Identifier: GPL-3.0-only

//! The converter host over a temporary data folder and a fake Recycle Bin (16 S277, S289, S299,
//! S303; 01 S264). Nothing here reaches the user's own folders, the real Recycle Bin or File
//! Explorer. Every test fails on the old code: there is no converter host.

use std::sync::Mutex;

use gremlin_core::converter::{ConvertPlan, OLD_FOLDER};

use super::*;

/// An old-layout profile (version 16) the converter keeps.
const OLD_PROFILE: &str = include_str!("../../../core/src/converter/testdata/raw_xml_v16.xml");

/// Real files, a Recycle Bin that records what it was given.
struct FakeBin {
    fs: RealFs,
    sent: Mutex<Vec<PathBuf>>,
}

impl FakeBin {
    fn new() -> Self {
        Self::with_clock(Arc::new(gremlin_core::clock::SystemClock))
    }

    fn with_clock(clock: Arc<dyn Clock>) -> Self {
        Self {
            fs: RealFs::new(clock),
            sent: Mutex::new(Vec::new()),
        }
    }
}

impl ConvertPorts for FakeBin {
    fn fs(&self) -> &dyn ConvertFs {
        &self.fs
    }
    fn trash(&self, folder: &Path) -> Result<(), String> {
        self.sent.lock().unwrap().push(folder.to_path_buf());
        Ok(())
    }
    fn now(&self) -> SystemTime {
        SystemTime::UNIX_EPOCH + std::time::Duration::from_secs(1_800_000_000)
    }
}

struct Rig {
    dir: PathBuf,
    bin: Arc<FakeBin>,
    host: Arc<ConverterHost>,
    shown: Arc<Mutex<Vec<PathBuf>>>,
    /// Every tip the host asked the tray for (true: "Your files need updating.").
    tips: Arc<Mutex<Vec<bool>>>,
}

fn rig(tag: &str) -> Rig {
    let dir = std::env::temp_dir().join(format!("converter-host-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let folders = Arc::new(DataFolders::new(dir.join("home"), None));
    folders.ensure_data_folders();
    let bin = Arc::new(FakeBin::new());
    let shown = Arc::new(Mutex::new(Vec::new()));
    let seen = Arc::clone(&shown);
    let tips = Arc::new(Mutex::new(Vec::new()));
    let tip_log = Arc::clone(&tips);
    let documents = dir.join("Documents elsewhere");
    let host = ConverterHost::with_ports(
        folders,
        Arc::clone(&bin) as Arc<dyn ConvertPorts + Send + Sync>,
        Arc::new(move |path: &Path| seen.lock().unwrap().push(path.to_path_buf())),
        Arc::new(move || Some(documents.clone())),
        Arc::new(move |on| tip_log.lock().unwrap().push(on)),
        // The window model has a gate that takes the open and the wait.
        Arc::new(|| true),
        Arc::new(|| true),
    );
    Rig {
        dir,
        bin,
        host,
        shown,
        tips,
    }
}

fn data(rig: &Rig) -> PathBuf {
    PathBuf::from(rig.host.folders.data_folder())
}

fn done(report: &Report) -> usize {
    report.converted.len()
}

/// 16 S299: Delete sends the Old layout folder, and nothing else, to the Recycle Bin; the
/// converted file stays in its place and the zip stays where it was saved.
#[test]
fn delete_sends_only_the_old_layout_folder_to_the_fake_recycle_bin() {
    let rig = rig("delete");
    let profile = rig.host.folders.profiles_dir().join("old one.xml");
    std::fs::create_dir_all(profile.parent().unwrap()).unwrap();
    std::fs::write(&profile, OLD_PROFILE).unwrap();
    let plan = rig.host.plan(None);
    assert_eq!(
        plan.profiles.len(),
        1,
        "the start scan finds the old profile"
    );
    let zip = rig.dir.join("old layout.zip");
    let report = rig.host.run(&plan, &zip, &|_| {});
    assert_eq!(done(&report), 1, "{:?}", report.failed);
    assert!(zip.is_file());
    assert!(
        rig.bin.sent.lock().unwrap().is_empty(),
        "nothing goes before Delete"
    );
    rig.host.delete_old(&report).expect("sent");
    let sent = rig.bin.sent.lock().unwrap().clone();
    assert_eq!(
        sent,
        vec![data(&rig).join(OLD_FOLDER)],
        "only the Old layout folder"
    );
    assert!(profile.is_file(), "the converted file stays in its place");
    assert!(zip.is_file(), "the zip stays");
    assert!(
        rig.host.plan(None).is_empty(),
        "converted: nothing to update at the next start"
    );
    let _ = std::fs::remove_dir_all(&rig.dir);
}

/// 16 S303: a file outside the data folder is converted in its own place: no Old layout folder
/// is made and Delete has nothing to send.
#[test]
fn a_file_outside_the_data_folder_has_no_old_folder() {
    let rig = rig("elsewhere");
    let file = rig.dir.join("desktop").join("sent to me.xml");
    std::fs::create_dir_all(file.parent().unwrap()).unwrap();
    std::fs::write(&file, OLD_PROFILE).unwrap();
    let plan = rig.host.plan(Some(&file));
    assert_eq!(plan.count(), 1);
    let report = rig.host.run(&plan, &rig.dir.join("zip.zip"), &|_| {});
    assert_eq!(done(&report), 1, "{:?}", report.failed);
    assert!(report.old_folder.is_none());
    assert!(!data(&rig).join(OLD_FOLDER).exists());
    rig.host.delete_old(&report).expect("nothing to send");
    assert!(rig.bin.sent.lock().unwrap().is_empty());
    assert!(
        rig.host.plan(Some(&file)).is_empty(),
        "converted: no longer old"
    );
    let _ = std::fs::remove_dir_all(&rig.dir);
}

/// 16 S277: a data folder with no old file has nothing to update, so the window never opens.
#[test]
fn a_data_folder_without_old_files_has_nothing_to_update() {
    let rig = rig("clear");
    let mut gate = StartGate {
        host: Arc::clone(&rig.host),
        last_profile: String::new(),
    };
    assert!(!gate.files_to_update());
    assert_eq!(ConvertPlan::default().count(), 0);
    let _ = std::fs::remove_dir_all(&rig.dir);
}

/// 16 S303: the last profile anywhere else is listed too, so the gate catches it.
#[test]
fn the_last_profile_outside_the_data_folder_counts() {
    let rig = rig("last");
    let file = rig.dir.join("elsewhere").join("last.xml");
    std::fs::create_dir_all(file.parent().unwrap()).unwrap();
    std::fs::write(&file, OLD_PROFILE).unwrap();
    let mut gate = StartGate {
        host: Arc::clone(&rig.host),
        last_profile: file.display().to_string(),
    };
    assert!(gate.files_to_update());
    let _ = std::fs::remove_dir_all(&rig.dir);
}

/// 01 S266: what runs when the window closes hears Done after a conversion and NotNow without
/// one, once; a window for one file a person opened never runs it.
#[test]
fn closing_the_window_runs_the_held_start_once() {
    let rig = rig("closed");
    let heard = Arc::new(Mutex::new(Vec::new()));
    for (ran, one_file, expect) in [
        (true, true, None),
        (true, false, Some(Closed::Done)),
        (false, false, Some(Closed::NotNow)),
    ] {
        let sink = Arc::clone(&heard);
        *ConverterHost::lock(&rig.host.held) =
            Some(Box::new(move |c| sink.lock().unwrap().push(c)));
        rig.host.closed(ran, one_file);
        let got = heard.lock().unwrap().pop();
        assert_eq!(got, expect, "ran {ran} one file {one_file}");
        ConverterHost::lock(&rig.host.held).take();
    }
    // The held start runs only once.
    let sink = Arc::clone(&heard);
    *ConverterHost::lock(&rig.host.held) = Some(Box::new(move |c| sink.lock().unwrap().push(c)));
    rig.host.closed(true, false);
    rig.host.closed(true, false);
    assert_eq!(heard.lock().unwrap().len(), 1);
    let _ = std::fs::remove_dir_all(&rig.dir);
}

/// 16 S283: the suggested zip is `Gremlin Platforms old layout <date>.zip` in the person's own
/// Documents folder (the one Windows names, not a folder under the data folder); with no
/// Documents folder the box stays empty. Show Zip File asks File Explorer for exactly that file.
#[test]
fn the_suggested_zip_is_in_documents_and_show_goes_to_explorer() {
    let rig = rig("name");
    let suggested = PathBuf::from(rig.host.suggested_zip());
    assert_eq!(
        suggested.parent().unwrap(),
        rig.dir.join("Documents elsewhere")
    );
    assert!(
        !suggested.starts_with(rig.host.folders.userprofile_path()),
        "{suggested:?} is under the data folder"
    );
    let name = suggested
        .file_name()
        .unwrap()
        .to_string_lossy()
        .into_owned();
    assert!(
        name.starts_with("Gremlin Platforms old layout 20") && name.ends_with(".zip"),
        "{name}"
    );
    rig.host.show(&suggested);
    assert_eq!(rig.shown.lock().unwrap().clone(), vec![suggested]);
    let none = ConverterHost::with_ports(
        Arc::clone(&rig.host.folders),
        Arc::clone(&rig.bin) as Arc<dyn ConvertPorts + Send + Sync>,
        Arc::new(|_: &Path| {}),
        Arc::new(|| None),
        Arc::new(|_| {}),
        Arc::new(|| true),
        Arc::new(|| true),
    );
    assert_eq!(none.suggested_zip(), "");
    let _ = std::fs::remove_dir_all(&rig.dir);
}

/// 01 S264, 16 S281: a start that waits sets the tray's tip, the window's own scan takes it back,
/// and so does closing; a start that never waited asks for no tip. Fails on the old code: no
/// path set or cleared a tip.
#[test]
fn waiting_sets_the_tip_and_opening_or_closing_takes_it_back() {
    let rig = rig("tip");
    let mut gate = StartGate {
        host: Arc::clone(&rig.host),
        last_profile: String::new(),
    };
    gate.wait_for_main_window(Box::new(|_| {}));
    assert_eq!(rig.tips.lock().unwrap().clone(), vec![true]);
    // The window opens and lists its files: the tip goes back to the program's name, once.
    rig.host.plan(None);
    rig.host.plan(None);
    assert_eq!(rig.tips.lock().unwrap().clone(), vec![true, false]);
    // A wait that ends by closing without ever opening.
    gate.wait_for_main_window(Box::new(|_| {}));
    rig.host.closed(false, false);
    assert_eq!(
        rig.tips.lock().unwrap().clone(),
        vec![true, false, true, false]
    );
    let _ = std::fs::remove_dir_all(&rig.dir);
}

/// 16 S280: Not Now changes no file, so the next start's scan lists the same file again.
/// (The earlier test of the gate could only say what its fake said.)
#[test]
fn not_now_leaves_the_file_listed_for_the_next_start() {
    let rig = rig("again");
    let profile = rig.host.folders.profiles_dir().join("old one.xml");
    std::fs::create_dir_all(profile.parent().unwrap()).unwrap();
    std::fs::write(&profile, OLD_PROFILE).unwrap();
    let mut gate = StartGate {
        host: Arc::clone(&rig.host),
        last_profile: String::new(),
    };
    assert!(gate.files_to_update());
    rig.host.closed(false, false);
    assert_eq!(std::fs::read_to_string(&profile).unwrap(), OLD_PROFILE);
    assert!(gate.files_to_update(), "the next start lists it again");
    let _ = std::fs::remove_dir_all(&rig.dir);
}

/// 01 S264: a wait the main window can't take (no gate) sets no tip, and the start goes on at
/// once (`Closed::Clear`) instead of hanging. Fails on the old code: the tip was set and cleared
/// again in the same step.
#[test]
fn a_wait_that_cannot_open_sets_no_tip_and_the_start_goes_on() {
    let rig = rig("nowait");
    let tips = Arc::clone(&rig.tips);
    let refused = ConverterHost::with_ports(
        Arc::clone(&rig.host.folders),
        Arc::clone(&rig.bin) as Arc<dyn ConvertPorts + Send + Sync>,
        Arc::new(|_: &Path| {}),
        Arc::new(|| None),
        Arc::new(move |on| tips.lock().unwrap().push(on)),
        Arc::new(|| false),
        Arc::new(|| false),
    );
    let heard = Arc::new(Mutex::new(Vec::new()));
    let sink = Arc::clone(&heard);
    let mut gate = StartGate {
        host: refused,
        last_profile: String::new(),
    };
    gate.wait_for_main_window(Box::new(move |c| sink.lock().unwrap().push(c)));
    assert!(
        rig.tips.lock().unwrap().is_empty(),
        "no tip was set or cleared"
    );
    assert_eq!(heard.lock().unwrap().clone(), vec![Closed::Clear]);
    let _ = std::fs::remove_dir_all(&rig.dir);
}

/// W-13, 16 S299: in test mode **Delete Old Files…** over the program's own ports
/// ([`RealPorts`], what `install` gives the window) sends exactly the Old layout folder to test
/// mode's Recycle Bin, which records it and moves it into the test home's Recycle Bin folder; the
/// real Recycle Bin is never reached. Fails on 3c6f96331: test mode's Recycle Bin was the real
/// port, so Delete ended with "real ports are off ...".
#[test]
fn in_test_mode_delete_old_files_sends_the_old_layout_folder_to_the_test_bin() {
    let bin = crate::test_mode::fake_bin::test_bin();
    let dir = bin.folder().parent().unwrap().join("converter-delete");
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let folders = Arc::new(DataFolders::new(dir.join("home"), None));
    folders.ensure_data_folders();
    let host = ConverterHost::with_ports(
        Arc::clone(&folders),
        Arc::new(RealPorts::new(Arc::new(gremlin_core::clock::SystemClock))),
        Arc::new(|_: &Path| {}),
        Arc::new(|| None),
        Arc::new(|_| {}),
        // The window model has a gate that takes the open and the wait.
        Arc::new(|| true),
        Arc::new(|| true),
    );
    let profile = folders.profiles_dir().join("old one.xml");
    std::fs::create_dir_all(profile.parent().unwrap()).unwrap();
    std::fs::write(&profile, OLD_PROFILE).unwrap();
    let plan = host.plan(None);
    assert_eq!(plan.profiles.len(), 1);
    let report = host.run(&plan, &dir.join("old layout.zip"), &|_| {});
    assert_eq!(done(&report), 1, "{:?}", report.failed);
    let old = PathBuf::from(folders.data_folder()).join(OLD_FOLDER);
    assert_eq!(report.old_folder.as_deref(), Some(old.as_path()));
    assert!(old.is_dir());
    host.delete_old(&report)
        .expect("the test's Recycle Bin took it");
    let sent: Vec<PathBuf> = bin
        .sent()
        .into_iter()
        .map(|s| s.path)
        .filter(|p| p.starts_with(&dir))
        .collect();
    assert_eq!(sent, vec![old.clone()], "exactly the Old layout folder");
    assert!(!old.exists(), "the folder went to the test's Recycle Bin");
    assert!(profile.is_file(), "the converted file stays in its place");
    let _ = std::fs::remove_dir_all(&dir);
}

/// 13 S137, 16 S283 (contract 10 item 9): in test mode the suggested zip is in the test home's own
/// Documents folder, which is made, so Save Zip and Convert works at the default; Windows' own
/// Documents folder (what `install` asks, [`real_documents`]) is never suggested, though Windows
/// names it whatever USERPROFILE says. Fails on a022898f3: the box held the user's real Documents
/// folder in a test copy (picture compare 2026-12-24, SAFETY).
#[test]
fn a_test_copy_never_suggests_a_zip_outside_its_home() {
    let dir = std::env::temp_dir().join(format!("converter-host-fence-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let home = dir.join("home");
    std::fs::create_dir_all(&home).unwrap();
    let folders = Arc::new(DataFolders::new(home.clone(), None).with_test_home(home.clone()));
    folders.ensure_data_folders();
    let host = ConverterHost::with_ports(
        Arc::clone(&folders),
        Arc::new(FakeBin::new()),
        Arc::new(|_: &Path| {}),
        Arc::new(real_documents),
        Arc::new(|_| {}),
        Arc::new(|| true),
        Arc::new(|| true),
    );
    let suggested = PathBuf::from(host.suggested_zip());
    let fenced = folders.test_home().unwrap().to_path_buf();
    assert!(
        folders.allows(&suggested),
        "{suggested:?} is outside the test home {fenced:?}"
    );
    assert_eq!(suggested.parent().unwrap(), fenced.join("Documents"));
    if let Some(real) = real_documents() {
        assert!(
            !suggested.starts_with(&real),
            "{suggested:?} is in {real:?}"
        );
    }
    assert!(
        host.zip_problem(&ConvertPlan::default(), &suggested)
            .is_none(),
        "the suggested folder is there, so the default can be saved"
    );
    // A Documents folder given from outside the home is not used either.
    let outside = dir.join("Documents elsewhere");
    let given = ConverterHost::with_ports(
        Arc::clone(&folders),
        Arc::new(FakeBin::new()),
        Arc::new(|_: &Path| {}),
        Arc::new(move || Some(outside.clone())),
        Arc::new(|_| {}),
        Arc::new(|| true),
        Arc::new(|| true),
    );
    let suggested = PathBuf::from(given.suggested_zip());
    assert!(folders.allows(&suggested), "{suggested:?}");
    let _ = std::fs::remove_dir_all(&dir);
}

/// 13 S137, 16 S283: the convert call reached another way (the control API) also refuses a zip
/// outside the test home, says why, and writes nothing. Fails on the old code, which ran.
#[test]
fn a_test_copy_refuses_to_convert_into_a_zip_outside_its_home() {
    let dir = std::env::temp_dir().join(format!("converter-host-run-fence-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let home = dir.join("home");
    std::fs::create_dir_all(&home).unwrap();
    let folders = Arc::new(DataFolders::new(home.clone(), None).with_test_home(home));
    folders.ensure_data_folders();
    let host = ConverterHost::with_ports(
        Arc::clone(&folders),
        Arc::new(FakeBin::new()),
        Arc::new(|_: &Path| {}),
        Arc::new(real_documents),
        Arc::new(|_| {}),
        Arc::new(|| true),
        Arc::new(|| true),
    );
    let zip = dir.join("elsewhere.zip");
    let report = host.run(&ConvertPlan::default(), &zip, &|_| {});
    assert_eq!(
        report.zip_problem.as_deref(),
        Some("In a test copy the zip must be inside the test home.")
    );
    assert!(report.converted.is_empty() && report.failed.is_empty());
    assert!(!zip.exists(), "no zip was written");
    let _ = std::fs::remove_dir_all(&dir);
}

/// A clock over real time whose first wait lets go of a file another program held: the waits are
/// noted, not slept.
struct LetsGo {
    held: Mutex<Option<std::fs::File>>,
    waits: Mutex<Vec<std::time::Duration>>,
}

impl Clock for LetsGo {
    fn now(&self) -> SystemTime {
        gremlin_core::clock::SystemClock.now()
    }
    fn monotonic(&self) -> std::time::Duration {
        gremlin_core::clock::SystemClock.monotonic()
    }
    fn sleep(&self, duration: std::time::Duration) {
        self.waits.lock().unwrap().push(duration);
        self.held.lock().unwrap().take();
    }
    fn wait_timeout(
        &self,
        event: &gremlin_core::sync::Event,
        duration: std::time::Duration,
    ) -> bool {
        gremlin_core::clock::SystemClock.wait_timeout(event, duration)
    }
    fn call_after(
        &self,
        name: &str,
        delay: std::time::Duration,
        f: gremlin_core::clock::TimerFn,
    ) -> gremlin_core::threads::TimerHandle {
        gremlin_core::clock::SystemClock.call_after(name, delay, f)
    }
}

/// 01 S242, 16 S291: the conversion's real files go through the shared save's owner. An original
/// another program holds for a moment (an antivirus scan: it may be read, not moved) is moved
/// into the Old layout folder once it lets go, after one wait, and the file converts. Fails on the
/// old code (its RealFs over this test's clock): `std::fs::rename` was tried once, so the file
/// failed with "The converted file couldn't be saved" and stayed in the old layout.
#[cfg(windows)]
#[test]
fn an_original_held_for_a_moment_is_waited_out_and_converted() {
    use std::os::windows::fs::OpenOptionsExt;
    const SHARE_READ: u32 = 1;
    let dir = std::env::temp_dir().join(format!("converter-host-held-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let folders = Arc::new(DataFolders::new(dir.join("home"), None));
    folders.ensure_data_folders();
    let profile = folders.profiles_dir().join("held.xml");
    std::fs::create_dir_all(profile.parent().unwrap()).unwrap();
    std::fs::write(&profile, OLD_PROFILE).unwrap();
    let held = std::fs::OpenOptions::new()
        .read(true)
        .share_mode(SHARE_READ)
        .open(&profile)
        .unwrap();
    let clock = Arc::new(LetsGo {
        held: Mutex::new(Some(held)),
        waits: Mutex::new(Vec::new()),
    });
    let host = ConverterHost::with_ports(
        Arc::clone(&folders),
        Arc::new(FakeBin::with_clock(Arc::clone(&clock) as Arc<dyn Clock>)),
        Arc::new(|_: &Path| {}),
        Arc::new(|| None),
        Arc::new(|_| {}),
        Arc::new(|| true),
        Arc::new(|| true),
    );
    let plan = host.plan(None);
    assert_eq!(plan.profiles.len(), 1, "the held file reads");
    let report = host.run(&plan, &dir.join("old layout.zip"), &|_| {});
    assert_eq!(done(&report), 1, "{:?}", report.failed);
    assert_eq!(
        *clock.waits.lock().unwrap(),
        [gremlin_core::module_file_io::SWAP_WAITS[0]],
        "one wait, then the move went through"
    );
    let kept = PathBuf::from(folders.data_folder())
        .join(OLD_FOLDER)
        .join("profiles")
        .join("held.xml");
    assert_eq!(std::fs::read_to_string(&kept).unwrap(), OLD_PROFILE);
    let now = std::fs::read_to_string(&profile).unwrap();
    assert!(!gremlin_core::converter::is_old_layout_profile(&now));
    let _ = std::fs::remove_dir_all(&dir);
}
