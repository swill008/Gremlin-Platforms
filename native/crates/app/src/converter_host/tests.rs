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
    sent: Mutex<Vec<PathBuf>>,
}

impl ConvertPorts for FakeBin {
    fn fs(&self) -> &dyn ConvertFs {
        &RealFs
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
}

fn rig(tag: &str) -> Rig {
    let dir = std::env::temp_dir().join(format!("converter-host-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let folders = Arc::new(DataFolders::new(dir.join("home"), None));
    folders.ensure_data_folders();
    let bin = Arc::new(FakeBin {
        sent: Mutex::new(Vec::new()),
    });
    let shown = Arc::new(Mutex::new(Vec::new()));
    let seen = Arc::clone(&shown);
    let host = ConverterHost::with_ports(
        folders,
        Arc::clone(&bin) as Arc<dyn ConvertPorts + Send + Sync>,
        Arc::new(move |path: &Path| seen.lock().unwrap().push(path.to_path_buf())),
    );
    Rig {
        dir,
        bin,
        host,
        shown,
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

/// 16 S283: the suggested zip is `Gremlin Platforms old layout <date>.zip` in Documents; Show Zip
/// File asks File Explorer for exactly that file.
#[test]
fn the_suggested_zip_is_in_documents_and_show_goes_to_explorer() {
    let rig = rig("name");
    let suggested = PathBuf::from(rig.host.suggested_zip());
    assert_eq!(
        suggested.parent().unwrap(),
        rig.host.folders.userprofile_path().join("Documents")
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
    let _ = std::fs::remove_dir_all(&rig.dir);
}
