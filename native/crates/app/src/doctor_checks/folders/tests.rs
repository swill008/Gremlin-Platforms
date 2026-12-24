// SPDX-License-Identifier: GPL-3.0-only

//! The folder checks (01 S236) over a temporary profile folder and the program's own
//! registered settings. Every case fails on the old code: the doctor had no checks (the
//! module did not exist).

use std::sync::atomic::{AtomicUsize, Ordering};

use gremlin_core::clock::VirtualClock;
use gremlin_core::config::{Config, Value};
use gremlin_core::doctor::Doctor;

use super::*;
use crate::doctor_checks::access::PROBE_PREFIX;

/// A temporary folder with a user profile in it, removed at the end.
struct Home(PathBuf);

impl Home {
    fn new() -> Self {
        static N: AtomicUsize = AtomicUsize::new(0);
        let path = std::env::temp_dir().join(format!(
            "gremlin-doctor-folders-{}-{}",
            std::process::id(),
            N.fetch_add(1, Ordering::SeqCst)
        ));
        let _ = std::fs::remove_dir_all(&path);
        std::fs::create_dir_all(&path).unwrap();
        Self(path)
    }

    /// The program's settings, registered as at start, and the data folders over them.
    fn folders(&self) -> (Arc<DataFolders>, Arc<Config>) {
        let config = Arc::new(Config::open(
            self.0.join("configuration.json"),
            Arc::new(VirtualClock::starting_now()),
        ));
        // As `settings_registry::register_all` at a first start: the data folder is the
        // Gremlin Platforms folder in the user's profile.
        let profile = self.0.join("profile");
        let data = profile
            .join(gremlin_core::data_folder::USER_DATA_FOLDER)
            .display()
            .to_string();
        gremlin_core::settings_registry::register_with(&config, &data, &data).unwrap();
        let folders = Arc::new(DataFolders::new(profile, Some(Arc::clone(&config))));
        (folders, config)
    }
}

impl Drop for Home {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn run(folders: &Arc<DataFolders>, name: &str) -> Vec<CheckResult> {
    let doctor = Doctor::new();
    for c in checks(folders) {
        doctor.register(c);
    }
    doctor
        .run(Some(AREA), &Scope::FULL)
        .checks
        .into_iter()
        .filter(|c| c.check == name)
        .collect()
}

/// 01 S236: a data-folder setting outside the data folder gives a problem line naming the
/// folder; the default folders are ok.
#[test]
fn a_data_folder_outside_the_data_folder_is_a_problem() {
    let home = Home::new();
    let (folders, config) = home.folders();
    let ok = run(&folders, INSIDE);
    assert_eq!(ok.len(), 1);
    assert_eq!(ok[0].result, Outcome::Ok, "{}", ok[0].detail);

    let elsewhere = home.0.join("elsewhere").join("profiles");
    config
        .set(
            "global",
            "files",
            "profiles-folder",
            Value::path(&elsewhere.display().to_string()),
        )
        .unwrap();
    let lines = run(&folders, INSIDE);
    assert_eq!(lines.len(), 1, "{lines:?}");
    let line = &lines[0];
    assert_eq!(line.result, Outcome::Problem);
    assert_eq!(line.area, "folders");
    assert!(
        line.detail.starts_with("The profiles folder "),
        "{}",
        line.detail
    );
    assert!(line.detail.contains("is outside the data folder"));
    assert_eq!(line.fix, INSIDE_FIX);
    assert_eq!(line.source, SOURCE);
}

/// 01 S236: the data folders can be written: the check's file is made and removed, so none
/// is left behind.
#[test]
fn folders_that_can_be_written_are_ok_and_the_check_leaves_no_file() {
    let home = Home::new();
    let (folders, _) = home.folders();
    let lines = run(&folders, WRITTEN);
    assert_eq!(lines.len(), 1);
    assert_eq!(lines[0].result, Outcome::Ok, "{}", lines[0].detail);
    let data = PathBuf::from(folders.data_folder());
    let left: Vec<String> = std::fs::read_dir(&data)
        .unwrap()
        .filter_map(|e| e.ok().map(|e| e.file_name().to_string_lossy().into_owned()))
        .filter(|name| name.starts_with(PROBE_PREFIX))
        .collect();
    assert!(left.is_empty(), "{left:?}");
}

/// 01 S236: a folder that cannot be written gives its error (here the "folder" is a file).
#[test]
fn a_folder_that_cannot_be_written_gives_the_error() {
    let home = Home::new();
    let file = home.0.join("not a folder");
    std::fs::write(&file, "x").unwrap();
    assert!(matches!(folder_writable(&file), Writable::No(_)));
    assert_eq!(folder_writable(&home.0), Writable::Yes);
}

/// 01 S237 (A-DC-2): the logs folder's writing is the access check's line, so this check does
/// not try it again (an unwritable logs folder was two problems). Fails on the old code:
/// `written_kinds` does not exist, and the list held the logs folder.
#[test]
fn the_logs_folder_is_told_once() {
    let home = Home::new();
    let (folders, _) = home.folders();
    let kinds: Vec<&str> = written_kinds(&folders).iter().map(|(k, _)| *k).collect();
    assert_eq!(kinds[0], "data");
    assert!(!kinds.contains(&"logs"), "{kinds:?}");
    assert!(kinds.contains(&"profiles"), "{kinds:?}");
}

/// 01 S236 (A-DC-6): a folder reached through a junction is the folder behind it, also one that
/// does not exist yet. Fails on the old code if the junction case is real: the text of the two
/// paths differs, so the folder was reported "outside the data folder".
#[cfg(windows)]
#[test]
fn a_folder_reached_through_a_link_is_inside() {
    let home = Home::new();
    let real = home.0.join("real");
    let link = home.0.join("link");
    std::fs::create_dir_all(real.join("sub")).unwrap();
    let made = std::process::Command::new("cmd")
        .args(["/C", "mklink", "/J"])
        .arg(&link)
        .arg(&real)
        .output()
        .unwrap();
    assert!(made.status.success(), "{made:?}");
    assert!(is_inside(&real, &link.join("sub")));
    assert!(is_inside(&link, &real.join("sub")));
    assert!(is_inside(&real, &link.join("not-made-yet").join("deeper")));
    assert!(!is_inside(&real, &home.0.join("elsewhere")));
    std::fs::remove_dir(&link).unwrap();
}

/// Letter case and `..` do not hide a folder inside the data folder.
#[test]
fn inside_ignores_letter_case_and_dots() {
    let home = Path::new(r"C:\Users\Me\Gremlin Platforms");
    assert!(is_inside(
        home,
        Path::new(r"c:\users\me\gremlin platforms\profiles")
    ));
    assert!(is_inside(
        home,
        Path::new(r"C:\Users\Me\Other\..\Gremlin Platforms\logs")
    ));
    assert!(!is_inside(
        home,
        Path::new(r"C:\Users\Me\Gremlin Platforms Old\logs")
    ));
    assert!(!is_inside(home, Path::new(r"D:\Profiles")));
}
