// SPDX-License-Identifier: GPL-3.0-only

//! ONE-TIME (OT-8): the start scan, Save Zip and Convert, and the clean-up on a temporary data
//! folder (16 S277-S301, S303). The Recycle Bin is a fake that records what it was given.

use std::sync::Arc;

use serde_json::Map;

use super::*;
use crate::clock::SystemClock;
use crate::config::{Config, PropertyType, Value};
use crate::converter::{
    delete_old, is_old_layout_profile, run, scan, zip_problem, ConvertPlan, Progress, Report,
    OLD_FOLDER,
};
use crate::data_folder::DataFolders;
use crate::stores::RecoveryCopy;

fn good_profile() -> String {
    profile(
        16,
        &[input("button", "1", "Default", &["r1"])],
        &[
            root("r1", "", &["t1"]),
            tempo("t1", &["v1"], &[]),
            vjoy("v1", 1),
        ],
    )
}

/// An old profile the converter can't keep (a value changer inside a Condition).
fn failing_profile() -> String {
    let condition = action(
        "k1",
        "condition",
        &format!(
            "{}{}",
            list("true-actions", &["rc"]),
            list("false-actions", &[])
        ),
    );
    profile(
        16,
        &[input("axis", "1", "Default", &["r1"])],
        &[
            root("r1", "", &["k1", "v1"]),
            condition,
            curve("rc"),
            vjoy("v1", 1),
        ],
    )
}

fn write(path: &Path, text: &str) {
    std::fs::create_dir_all(path.parent().expect("a folder")).expect("folder");
    std::fs::write(path, text).expect("written");
}

fn read(path: &Path) -> String {
    std::fs::read_to_string(path).unwrap_or_default()
}

/// A data folder with an old profile that converts, one that fails, a new one, an old recovery
/// copy and an old Library configuration.
struct World {
    dir: Dir,
    data: DataFolders,
    root: PathBuf,
}

impl World {
    fn new() -> Self {
        let dir = Dir::new();
        let data = DataFolders::new(dir.0.join("home"), None);
        let root = PathBuf::from(data.data_folder());
        let profiles = data.profiles_dir();
        write(&profiles.join("good.xml"), &good_profile());
        write(&profiles.join("Games").join("bad.xml"), &failing_profile());
        let (fresh, _) = converted(&good_profile());
        write(&profiles.join("new.xml"), &fresh.text);
        let copy = RecoveryCopy {
            path: profiles.join("good.xml").display().to_string(),
            saved_at: "2026-12-23T10:00:00".to_owned(),
            xml: good_profile(),
        };
        write(&root.join("recovery").join("one.json"), &copy.write());
        let library = data.library_dir();
        let setup = serde_json::json!({
            "format": 1,
            "devices": [{"key": "dev-1", "name": "Left  stick", "setups": [
                {"key": "set-1", "name": "Before Copy", "origin": "autosave", "file": "Left stick/a.gmap"}
            ]}],
        });
        write(&library.join("library.json"), &setup.to_string());
        std::fs::create_dir_all(library.join("Left stick")).expect("folder");
        std::fs::write(
            library.join("Left stick").join("a.gmap"),
            fixture("imp1_pack_v1.gmap"),
        )
        .expect("written");
        Self { dir, data, root }
    }

    fn zip(&self) -> PathBuf {
        let out = self.dir.0.join("Documents");
        std::fs::create_dir_all(&out).expect("folder");
        out.join("Gremlin Platforms old layout 2026-12-23.zip")
    }

    fn run(&self, plan: &ConvertPlan, ports: &TestPorts) -> (Report, Vec<Progress>) {
        let seen = RefCell::new(Vec::new());
        let report = run(plan, &self.zip(), ports, &|p| seen.borrow_mut().push(p));
        (report, seen.into_inner())
    }
}

/// 16 S277, S279: the start scan lists the old files under their headings, each with its name;
/// a file already in the new layout is never listed.
#[test]
fn the_scan_lists_old_files_under_their_headings() {
    let world = World::new();
    let plan = scan(&world.data, &TestPorts::default());
    let shown: Vec<&str> = plan.profiles.iter().map(|i| i.shown.as_str()).collect();
    assert_eq!(shown, ["Games/bad.xml", "good.xml"]);
    assert_eq!(plan.configurations.len(), 1);
    assert_eq!(
        plan.configurations[0].shown,
        "Left stick · Before Copy (autosaved)"
    );
    assert_eq!(plan.recovery.len(), 1);
    assert_eq!(plan.recovery[0].shown, "good.xml");
    assert!(plan.osc.is_none(), "no OSC file");
    assert_eq!(plan.profiles[1].zip_name, "profiles/good.xml");
    assert!(!plan.profiles[1].in_place);
}

/// 16 S286-S297: the zip holds every original under its place; a converted file is in the new
/// layout under its old name, its original in the Old layout folder; a failed file stays in its
/// place in the old layout, with its reason; progress names each file, n of m.
#[test]
fn save_zip_and_convert_moves_converted_originals_and_leaves_a_failed_file() {
    let world = World::new();
    let ports = TestPorts::default();
    let plan = scan(&world.data, &ports);
    let (report, progress) = world.run(&plan, &ports);
    assert_eq!(report.zip_problem, None);
    assert!(report.zip_bytes > 0);
    assert_eq!(report.converted.len(), 3, "{:?}", report.failed);
    assert_eq!(report.failed.len(), 1);
    assert!(
        report.failed[0].1.contains("Condition"),
        "{}",
        report.failed[0].1
    );
    assert_eq!(progress.len(), 4);
    assert_eq!((progress[3].n, progress[3].of), (4, 4));

    let profiles = world.data.profiles_dir();
    assert!(!is_old_layout_profile(&read(&profiles.join("good.xml"))));
    let old_folder = world.root.join(OLD_FOLDER);
    assert_eq!(report.old_folder.as_deref(), Some(old_folder.as_path()));
    assert_eq!(
        read(&old_folder.join("profiles").join("good.xml")),
        good_profile()
    );
    assert_eq!(
        read(&profiles.join("Games").join("bad.xml")),
        failing_profile(),
        "a failed file stays in its place in the old layout (16 S296)"
    );
    assert!(!old_folder.join("profiles").join("Games").exists());
    let leftovers: Vec<PathBuf> = TestFs::default()
        .list(&profiles)
        .expect("listed")
        .into_iter()
        .filter(|p| p.to_string_lossy().ends_with(".part"))
        .collect();
    assert!(leftovers.is_empty(), "no part file is left: {leftovers:?}");

    let zip = std::fs::read(world.zip()).expect("the zip");
    let mut archive = zip::ZipArchive::new(std::io::Cursor::new(zip)).expect("a zip");
    let mut names: Vec<String> = (0..archive.len())
        .map(|i| {
            archive
                .by_index(i)
                .expect("entry")
                .name()
                .expect("name")
                .into_owned()
        })
        .collect();
    names.sort();
    assert_eq!(
        names,
        [
            "device library/Left stick/a.gmap",
            "profiles/Games/bad.xml",
            "profiles/good.xml",
            "recovery/one.json",
        ],
        "the failed file's original is in the zip too"
    );

    // 16 S280: the next start lists only what is still old.
    let again = scan(&world.data, &ports);
    let shown: Vec<&str> = again.profiles.iter().map(|i| i.shown.as_str()).collect();
    assert_eq!(shown, ["Games/bad.xml"]);
    assert!(again.configurations.is_empty() && again.recovery.is_empty());
}

/// 16 S287: a zip that doesn't read back whole stops before anything is moved or converted.
#[test]
fn a_damaged_zip_stops_before_any_move() {
    let world = World::new();
    let ports = TestPorts {
        fs: TestFs {
            damage_zips: true,
            ..TestFs::default()
        },
        ..TestPorts::default()
    };
    let plan = scan(&world.data, &ports);
    let (report, progress) = world.run(&plan, &ports);
    assert!(report.zip_problem.is_some_and(|p| p.contains("damaged")));
    assert!(report.converted.is_empty() && progress.is_empty());
    assert_eq!(
        read(&world.data.profiles_dir().join("good.xml")),
        good_profile()
    );
    assert!(!world.root.join(OLD_FOLDER).exists());
}

/// 16 S288: a zip that can't be written changes nothing.
#[test]
fn a_zip_that_cant_be_written_changes_nothing() {
    let world = World::new();
    let mut part = world.zip().into_os_string();
    part.push(".part");
    let ports = TestPorts {
        fs: TestFs {
            refuse_writes_to: Some(PathBuf::from(part)),
            ..TestFs::default()
        },
        ..TestPorts::default()
    };
    let plan = scan(&world.data, &ports);
    let (report, _) = world.run(&plan, &ports);
    assert!(report
        .zip_problem
        .is_some_and(|p| p.contains("no space left")));
    assert!(!world.zip().exists());
    assert_eq!(
        read(&world.data.profiles_dir().join("good.xml")),
        good_profile()
    );
}

/// 16 S291, S280: an original moved into the Old layout folder whose place is still empty (a run
/// that stopped) is listed again and converted into its place.
#[test]
fn a_file_left_moved_by_a_stopped_run_is_listed_and_converted() {
    let world = World::new();
    let ports = TestPorts::default();
    let profiles = world.data.profiles_dir();
    let kept = world
        .root
        .join(OLD_FOLDER)
        .join("profiles")
        .join("good.xml");
    std::fs::create_dir_all(kept.parent().expect("folder")).expect("folder");
    std::fs::rename(profiles.join("good.xml"), &kept).expect("moved");
    let plan = scan(&world.data, &ports);
    assert!(plan
        .profiles
        .iter()
        .any(|i| i.path == profiles.join("good.xml")));
    let (report, _) = world.run(&plan, &ports);
    assert!(report.failed.iter().all(|(i, _)| i.shown != "good.xml"));
    assert!(!is_old_layout_profile(&read(&profiles.join("good.xml"))));
    assert_eq!(
        read(&kept),
        good_profile(),
        "the original stays in the Old layout folder"
    );
}

/// 16 S299, S301: Delete Old Files sends the Old layout folder, and nothing else, to the Recycle
/// Bin; the failed file is not in it.
#[test]
fn delete_old_files_sends_only_the_old_layout_folder() {
    let world = World::new();
    let ports = TestPorts::default();
    let plan = scan(&world.data, &ports);
    let (report, _) = world.run(&plan, &ports);
    delete_old(&report, &ports).expect("sent");
    assert_eq!(*ports.trashed.borrow(), [world.root.join(OLD_FOLDER)]);
    assert!(world
        .data
        .profiles_dir()
        .join("Games")
        .join("bad.xml")
        .exists());
}

/// 16 S286, S289, S303 (question 7 a): a profile in a Profiles folder set outside the data
/// folder is converted in its own place, its original in the zip under `Profiles/`, with no Old
/// layout folder.
#[test]
fn a_profile_in_a_folder_set_outside_the_data_folder_is_converted_in_place() {
    let dir = Dir::new();
    let outside = dir.0.join("elsewhere").join("My Profiles");
    std::fs::create_dir_all(&outside).expect("folder");
    let config = Arc::new(Config::open(dir.0.join("c.json"), Arc::new(SystemClock)));
    config
        .register(
            "global",
            "files",
            "profiles-folder",
            PropertyType::String,
            Value::Text(String::new()),
            "",
            Map::new(),
            false,
        )
        .expect("registered");
    config
        .set(
            "global",
            "files",
            "profiles-folder",
            Value::Text(outside.display().to_string()),
        )
        .expect("set");
    let data = DataFolders::new(dir.0.join("home"), Some(config));
    write(&outside.join("flight.xml"), &good_profile());
    let ports = TestPorts::default();
    let plan = scan(&data, &ports);
    assert_eq!(plan.profiles.len(), 1);
    assert!(plan.profiles[0].in_place);
    assert_eq!(plan.profiles[0].zip_name, "Profiles/flight.xml");
    let zip = dir.0.join("old.zip");
    let report = run(&plan, &zip, &ports, &|_| {});
    assert_eq!(report.converted.len(), 1, "{:?}", report.failed);
    assert!(!is_old_layout_profile(&read(&outside.join("flight.xml"))));
    assert_eq!(report.old_folder, None);
    assert!(!PathBuf::from(data.data_folder()).join(OLD_FOLDER).exists());
    let bytes = std::fs::read(&zip).expect("the zip");
    let mut archive = zip::ZipArchive::new(std::io::Cursor::new(bytes)).expect("a zip");
    let name = archive
        .by_index(0)
        .expect("entry")
        .name()
        .expect("name")
        .into_owned();
    assert_eq!(name, "Profiles/flight.xml");
}

/// 16 S284, S285: Save Zip and Convert is greyed out, with one line, for an empty path, a zip in
/// the Old layout folder and a folder that doesn't exist; a zip elsewhere in the data folder is
/// allowed.
#[test]
fn the_zip_place_is_checked() {
    let world = World::new();
    let plan = scan(&world.data, &TestPorts::default());
    let problem = |zip: &Path| zip_problem(&plan, zip, &world.data);
    assert!(problem(Path::new("")).is_some());
    let old = world.root.join(OLD_FOLDER).join("old.zip");
    assert!(problem(&old).is_some_and(|p| p.contains(OLD_FOLDER)));
    assert!(problem(&world.dir.0.join("no such folder").join("a.zip")).is_some());
    assert_eq!(problem(&world.root.join("old.zip")), None);
    assert_eq!(problem(&world.zip()), None);
}
