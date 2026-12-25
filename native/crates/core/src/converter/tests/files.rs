// SPDX-License-Identifier: GPL-3.0-only

//! ONE-TIME (OT-8): the start scan, Save Zip and Convert, and the clean-up on a temporary data
//! folder (16 S277-S301, S303). The Recycle Bin is a fake that records what it was given.

use std::sync::Arc;

use serde_json::Map;

use super::*;
use crate::clock::SystemClock;
use crate::config::{Config, PropertyType, Value};
use crate::converter::{
    delete_old, is_old_layout_profile, run, scan, zip_outside_test_home, zip_problem, ConvertPlan,
    Progress, Report, OLD_FOLDER,
};
use crate::data_folder::DataFolders;
use crate::device_zip::WIRES_ENTRY;
use crate::profile_model::{LoadContext, ProfileModel};
use crate::stores::{PackMembers, RecoveryCopy};

/// An old profile with the settings the program needs to open it once converted (H9): the
/// builder's `<settings/>` is itself one the program refuses ("Element settings has no
/// subelement with name startup-mode").
fn profile_that_opens(version: u32, inputs: &[String], actions: &[String]) -> String {
    profile(version, inputs, actions).replacen(
        "<settings/>",
        "<settings><startup-mode>Last Active</startup-mode>\
         <macro-default-delay>0.05</macro-default-delay></settings>",
        1,
    )
}

fn good_profile() -> String {
    profile_that_opens(
        16,
        &[input("button", "1", "Default", &["r1"])],
        &[
            root("r1", "", &["t1"]),
            tempo("t1", &["v1"], &[]),
            vjoy("v1", 1),
        ],
    )
}

/// An old profile the converter can't keep (a value changer inside a Condition acting on press
/// only, with an action after the Condition: 16 S314, S296).
pub(super) fn failing_profile() -> String {
    let condition = action(
        "k1",
        "condition",
        &format!(
            "{}{}{}",
            list("true-actions", &["rc"]),
            list("false-actions", &[]),
            prop("activation-mode", "activation-mode", "press")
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

/// 16 S291, S280: an original moved into the Old layout folder whose place is still empty and
/// whose part file is still there (a run that stopped) is listed again and converted into its
/// place.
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
    // The part file is written before the original moves, so a stopped run leaves it (E-8).
    write(&profiles.join("good.xml.part"), "half a file");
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

/// 16 S289, S291: a second conversion of the same place (the person put an old-layout file back
/// where a converted one was) keeps the earlier original in the Old layout folder as
/// `<name> (earlier 1).xml`; this run's original takes the place's name, so Delete Old Files
/// checks the file now in place against its own original and goes ahead. Fails on the old code:
/// the move replaced the earlier original, which was then only in the first zip.
#[test]
fn a_second_conversion_of_the_same_place_keeps_the_earlier_original() {
    let world = World::new();
    let ports = TestPorts::default();
    let plan = scan(&world.data, &ports);
    let (first, _) = world.run(&plan, &ports);
    assert!(first.converted.iter().any(|(i, _)| i.shown == "good.xml"));
    // Another old copy of good.xml (its button maps to vJoy button 2) put back in its place.
    let older = profile_that_opens(
        16,
        &[input("button", "1", "Default", &["r1"])],
        &[
            root("r1", "", &["t1"]),
            tempo("t1", &["v1"], &[]),
            vjoy("v1", 2),
        ],
    );
    let profiles = world.data.profiles_dir();
    write(&profiles.join("good.xml"), &older);
    let again = scan(&world.data, &ports);
    assert!(again.profiles.iter().any(|i| i.shown == "good.xml"));
    let (second, _) = world.run(&again, &ports);
    assert!(
        second.converted.iter().any(|(i, _)| i.shown == "good.xml"),
        "{:?}",
        second.failed
    );
    let kept = world.root.join(OLD_FOLDER).join("profiles");
    assert_eq!(
        read(&kept.join("good (earlier 1).xml")),
        good_profile(),
        "the earlier original is kept"
    );
    assert_eq!(
        read(&kept.join("good.xml")),
        older,
        "this run's original under the place's name"
    );
    assert!(!is_old_layout_profile(&read(&profiles.join("good.xml"))));
    // The next start lists neither original: the place is converted.
    let third = scan(&world.data, &ports);
    assert!(third.profiles.iter().all(|i| i.shown != "good.xml"));
    delete_old(&second, &ports).expect("checked against its own original, and sent");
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

/// 13 S137, 16 S283, S284: in test mode a zip outside the test home is refused with one line;
/// the same place is fine outside test mode, and a zip inside the home is fine in both. Fails on
/// the old code, which answered None for the outside zip in test mode.
#[test]
fn a_test_copy_refuses_a_zip_outside_its_home() {
    let world = World::new();
    let plan = scan(&world.data, &TestPorts::default());
    let home = world.dir.0.join("home");
    let fenced = DataFolders::new(home.clone(), None).with_test_home(home);
    let outside = world.dir.0.join("elsewhere.zip");
    assert_eq!(
        zip_problem(&plan, &outside, &fenced).as_deref(),
        Some("In a test copy the zip must be inside the test home.")
    );
    assert_eq!(zip_problem(&plan, &outside, &world.data), None);
    assert_eq!(
        zip_problem(&plan, &world.root.join("old.zip"), &fenced),
        None
    );
    assert!(zip_outside_test_home(&outside, &fenced).is_some());
    assert!(zip_outside_test_home(&outside, &world.data).is_none());
}

fn part_files(folder: &Path) -> Vec<PathBuf> {
    TestFs::default()
        .list(folder)
        .unwrap_or_default()
        .into_iter()
        .filter(|p| p.to_string_lossy().ends_with(".part"))
        .collect()
}

/// E-3, 16 S296: when the last rename fails, the original goes back in its place, so the place
/// is never empty; the file is reported failed and no part file is left.
#[test]
fn a_failed_last_rename_puts_the_original_back() {
    let world = World::new();
    let good = world.data.profiles_dir().join("good.xml");
    let ports = TestPorts {
        fs: TestFs {
            refuse_renames_to: Some(good.clone()),
            ..TestFs::default()
        },
        ..TestPorts::default()
    };
    let plan = scan(&world.data, &ports);
    let (report, _) = world.run(&plan, &ports);
    assert!(report.failed.iter().any(|(i, _)| i.shown == "good.xml"));
    assert_eq!(read(&good), good_profile(), "the original is in its place");
    assert!(!world
        .root
        .join(OLD_FOLDER)
        .join("profiles")
        .join("good.xml")
        .exists());
    assert!(part_files(&world.data.profiles_dir()).is_empty());
}

/// E-9, 16 S296: a part file that can't be written leaves the file in its place, unchanged.
#[test]
fn a_failed_part_write_leaves_the_file_in_its_place() {
    let world = World::new();
    let good = world.data.profiles_dir().join("good.xml");
    let ports = TestPorts {
        fs: TestFs {
            refuse_writes_to: Some(PathBuf::from(format!("{}.part", good.display()))),
            ..TestFs::default()
        },
        ..TestPorts::default()
    };
    let plan = scan(&world.data, &ports);
    let (report, _) = world.run(&plan, &ports);
    let (_, why) = report
        .failed
        .iter()
        .find(|(i, _)| i.shown == "good.xml")
        .expect("good.xml failed");
    assert!(why.contains("no space left"), "{why}");
    assert_eq!(read(&good), good_profile());
    assert!(part_files(&world.data.profiles_dir()).is_empty());
}

/// H9 (Q3), 16 S292, S296: the smallest old files whose conversion passed the check but which the
/// program then refused to open, kept as found in `converter/testdata/`: an old action with no
/// type (`cases/hand/H9-old-action-with-no-type.xml`) and old settings with nothing in them
/// (`cases/conv_refused-output-002.xml`).
const H9_NO_TYPE: &str = "h9_action_no_type_v16.xml";
const H9_EMPTY_SETTINGS: &str = "h9_empty_settings_v16.xml";

/// A data folder with the two H9 profiles and one good profile, run through Save Zip and Convert.
fn h9_run(ports: &TestPorts) -> (Dir, DataFolders, Report) {
    let dir = Dir::new();
    let data = DataFolders::new(dir.0.join("home"), None);
    let profiles = data.profiles_dir();
    std::fs::create_dir_all(&profiles).expect("folder");
    std::fs::write(profiles.join("no type.xml"), fixture(H9_NO_TYPE)).expect("written");
    std::fs::write(profiles.join("no settings.xml"), fixture(H9_EMPTY_SETTINGS)).expect("written");
    write(&profiles.join("good.xml"), &good_profile());
    let plan = scan(&data, ports);
    let shown: Vec<&str> = plan.profiles.iter().map(|i| i.shown.as_str()).collect();
    assert_eq!(shown, ["good.xml", "no settings.xml", "no type.xml"]);
    let out = dir.0.join("Documents");
    std::fs::create_dir_all(&out).expect("folder");
    let report = run(&plan, &out.join("old layout.zip"), ports, &|_| {});
    assert_eq!(report.zip_problem, None);
    (dir, data, report)
}

fn opens(text: &str) -> Result<(), String> {
    ProfileModel::load_python(text, None, &LoadContext::default())
        .map(|_| ())
        .map_err(|e| e.to_string())
}

/// H9, 16 S296: a converted file the program's own reader refuses is not swapped in: the original
/// stays in its place byte for byte, nothing of it goes to the Old layout folder, no part file is
/// left, and the report lists it with the reader's reason. The good file is still swapped in.
#[test]
fn a_converted_file_the_program_wont_open_is_not_swapped_in() {
    let ports = TestPorts::default();
    let (_dir, data, report) = h9_run(&ports);
    let profiles = data.profiles_dir();
    let why = |shown: &str| {
        report
            .failed
            .iter()
            .find(|(i, _)| i.shown == shown)
            .map(|(_, why)| why.clone())
            .unwrap_or_else(|| panic!("{shown} is listed as failed: {report:?}"))
    };
    let no_type = why("no type.xml");
    assert!(
        no_type.contains("Incomplete library action specification"),
        "the reader's reason: {no_type}"
    );
    let no_settings = why("no settings.xml");
    assert!(
        no_settings.contains("Element settings has no subelement with name startup-mode"),
        "the reader's reason: {no_settings}"
    );
    assert_eq!(
        std::fs::read(profiles.join("no type.xml")).expect("in its place"),
        fixture(H9_NO_TYPE),
        "the original stays byte for byte"
    );
    assert_eq!(
        std::fs::read(profiles.join("no settings.xml")).expect("in its place"),
        fixture(H9_EMPTY_SETTINGS),
        "the original stays byte for byte"
    );
    let kept = PathBuf::from(data.data_folder())
        .join(OLD_FOLDER)
        .join("profiles");
    assert!(!kept.join("no type.xml").exists());
    assert!(!kept.join("no settings.xml").exists());
    assert!(part_files(&profiles).is_empty());

    let converted: Vec<&str> = report
        .converted
        .iter()
        .map(|(i, _)| i.shown.as_str())
        .collect();
    assert_eq!(converted, ["good.xml"]);
    let good = read(&profiles.join("good.xml"));
    assert!(!is_old_layout_profile(&good));
    opens(&good).expect("the good file is swapped in and opens");
    assert_eq!(read(&kept.join("good.xml")), good_profile());
}

/// H9: the old fixtures (the app's converter tests use `raw_xml_v16.xml`) are still converted and
/// swapped in, and each opens with the program's own reader. The two whose converted profile gets
/// the box-type note ("... is used by inputs of different types ...", a note: nothing repaired or
/// left out) have it copied into the report (the lead, 2026-12-24).
#[test]
fn the_old_fixtures_are_still_swapped_in_and_open() {
    let names = [
        "actions_all_v16.xml",
        "devices_mixed_v16.xml",
        "empty_v16.xml",
        "raw_xml_v16.xml",
    ];
    let dir = Dir::new();
    let data = DataFolders::new(dir.0.join("home"), None);
    let profiles = data.profiles_dir();
    std::fs::create_dir_all(&profiles).expect("folder");
    for name in names {
        std::fs::write(profiles.join(name), fixture(name)).expect("written");
    }
    let ports = TestPorts::default();
    let plan = scan(&data, &ports);
    let out = dir.0.join("Documents");
    std::fs::create_dir_all(&out).expect("folder");
    let report = run(&plan, &out.join("old layout.zip"), &ports, &|_| {});
    assert!(report.failed.is_empty(), "{:?}", report.failed);
    assert_eq!(report.converted.len(), names.len());
    for name in names {
        let text = read(&profiles.join(name));
        assert!(!is_old_layout_profile(&text), "{name} is swapped in");
        opens(&text).unwrap_or_else(|e| panic!("{name} opens: {e}"));
    }
    let noted: Vec<&str> = report
        .unused
        .iter()
        .filter(|(_, u)| {
            !u.notes.is_empty()
                && u.notes
                    .iter()
                    .all(|n| n.contains("is used by inputs of different types"))
        })
        .map(|(i, _)| i.shown.as_str())
        .collect();
    assert_eq!(noted, ["actions_all_v16.xml", "devices_mixed_v16.xml"]);
}

/// H9, 16 S296: the next start lists the refused files again, still old, and only them.
#[test]
fn a_refused_file_is_listed_again_at_the_next_start() {
    let ports = TestPorts::default();
    let (_dir, data, _) = h9_run(&ports);
    let again = scan(&data, &ports);
    let shown: Vec<&str> = again.profiles.iter().map(|i| i.shown.as_str()).collect();
    assert_eq!(shown, ["no settings.xml", "no type.xml"]);
}

/// H9, 16 S296: a recovery copy whose profile the program's reader refuses (Restore reads it as a
/// profile) is not swapped in either, with the reader's reason.
#[test]
fn a_recovery_copy_the_program_wont_open_is_not_swapped_in() {
    let dir = Dir::new();
    let data = DataFolders::new(dir.0.join("home"), None);
    let root = PathBuf::from(data.data_folder());
    let copy = RecoveryCopy {
        path: data
            .profiles_dir()
            .join("no type.xml")
            .display()
            .to_string(),
        saved_at: "2026-12-23T10:00:00".to_owned(),
        xml: String::from_utf8(fixture(H9_NO_TYPE)).expect("text"),
    };
    let at = root.join("recovery").join("one.json");
    write(&at, &copy.write());
    let before = std::fs::read(&at).expect("written");
    let ports = TestPorts::default();
    let plan = scan(&data, &ports);
    assert_eq!(plan.recovery.len(), 1);
    let out = dir.0.join("Documents");
    std::fs::create_dir_all(&out).expect("folder");
    let report = run(&plan, &out.join("old layout.zip"), &ports, &|_| {});
    assert!(report.converted.is_empty(), "{report:?}");
    let (_, why) = report.failed.first().expect("listed as failed");
    assert!(
        why.contains("Incomplete library action specification"),
        "the reader's reason: {why}"
    );
    assert_eq!(std::fs::read(&at).expect("in its place"), before);
    assert!(part_files(&root.join("recovery")).is_empty());
}

/// Save Zip and Convert over a data folder holding `files` (name, old text).
fn run_files(files: &[(&str, &str)]) -> (Dir, DataFolders, Report) {
    let dir = Dir::new();
    let data = DataFolders::new(dir.0.join("home"), None);
    let profiles = data.profiles_dir();
    for (name, text) in files {
        write(&profiles.join(name), text);
    }
    let ports = TestPorts::default();
    let plan = scan(&data, &ports);
    assert_eq!(plan.profiles.len(), files.len());
    let out = dir.0.join("Documents");
    std::fs::create_dir_all(&out).expect("folder");
    let report = run(&plan, &out.join("old layout.zip"), &ports, &|_| {});
    (dir, data, report)
}

/// H9 (the lead, post-C review N2, 2026-12-24), 16 S296: a converted file the reader opens only
/// by repairing it (here a Startup Mode that isn't a mode, read as Last Active: a Repaired
/// warning) is a failed check: not swapped in, the original byte for byte in its place, named in
/// the report with the warning's text. Nothing changes silently. The good file is still swapped in.
#[test]
fn a_converted_file_the_reader_repairs_is_not_swapped_in() {
    let repaired = good_profile().replacen(
        "<startup-mode>Last Active</startup-mode>",
        "<startup-mode>Nowhere</startup-mode>",
        1,
    );
    assert_ne!(repaired, good_profile());
    let (_dir, data, report) =
        run_files(&[("repaired.xml", &repaired), ("good.xml", &good_profile())]);
    let profiles = data.profiles_dir();
    let (_, why) = report
        .failed
        .iter()
        .find(|(i, _)| i.shown == "repaired.xml")
        .unwrap_or_else(|| panic!("repaired.xml is listed as failed: {report:?}"));
    assert!(
        why.contains("Startup Mode 'Nowhere' isn't a mode of this profile"),
        "the warning's text: {why}"
    );
    assert_eq!(
        read(&profiles.join("repaired.xml")),
        repaired,
        "the original stays"
    );
    let kept = PathBuf::from(data.data_folder())
        .join(OLD_FOLDER)
        .join("profiles");
    assert!(!kept.join("repaired.xml").exists());
    assert!(part_files(&profiles).is_empty());
    let converted: Vec<&str> = report
        .converted
        .iter()
        .map(|(i, _)| i.shown.as_str())
        .collect();
    assert_eq!(converted, ["good.xml"]);
}

/// H9 (the lead, 2026-12-24): a reader's note (here a binding in a mode the profile doesn't
/// list: kept as it is, it doesn't show or run) passes; the file is swapped in and the note is
/// copied into its line of the report.
#[test]
fn a_reader_note_passes_and_is_copied_into_the_report() {
    let noted = profile_that_opens(
        16,
        &[input("button", "1", "Ghost", &["r1"])],
        &[root("r1", "", &["v1"]), vjoy("v1", 1)],
    );
    let (_dir, data, report) = run_files(&[("noted.xml", &noted)]);
    assert!(report.failed.is_empty(), "{:?}", report.failed);
    assert!(!is_old_layout_profile(&read(
        &data.profiles_dir().join("noted.xml")
    )));
    let (_, unused) = report
        .unused
        .iter()
        .find(|(i, _)| i.shown == "noted.xml")
        .unwrap_or_else(|| panic!("noted.xml has its note: {report:?}"));
    assert_eq!(unused.notes.len(), 1, "{:?}", unused.notes);
    assert!(
        unused.notes[0].contains("Some bindings are in modes this profile doesn't list")
            && unused.notes[0].contains("Ghost"),
        "{:?}",
        unused.notes
    );
}

/// The old pack fixture with the H9 case's blocks added to its Default mode: an input, its root,
/// and an old action with no type (as in `h9_action_no_type_v16.xml`).
fn pack_with_an_action_with_no_type() -> Vec<u8> {
    let mut pack = PackMembers::read(&fixture("imp1_pack_v1.gmap")).expect("a pack");
    let (_, wires) = pack
        .members
        .iter_mut()
        .find(|(name, _)| name == WIRES_ENTRY)
        .expect("its wires");
    let mut doc: serde_json::Value = serde_json::from_slice(wires).expect("json");
    let mode = doc["modes"]
        .as_array_mut()
        .expect("modes")
        .iter_mut()
        .find(|m| m["name"] == "Default")
        .expect("the Default mode");
    mode["inputs"].as_array_mut().expect("inputs").push(
        "<input><device-id>97b77b40-07d8-11f0-8028-444553540000</device-id><input-type>button\
         </input-type><mode>Default</mode><input-id>9</input-id><action-configuration>\
         <root-action>eeeeeeee-0000-4000-8000-000000000001</root-action><behavior>button\
         </behavior></action-configuration></input>"
            .into(),
    );
    let actions = doc["actions"].as_array_mut().expect("actions");
    actions.push(
        "<action id=\"bbbbbbbb-0000-4000-8000-00000000000a\"><property type=\"string\"><name>\
         action-label</name><value>x</value></property><property type=\"activation-mode\"><name>\
         activation-mode</name><value>both</value></property></action>"
            .into(),
    );
    actions.push(
        "<action id=\"eeeeeeee-0000-4000-8000-000000000001\" type=\"root\"><actions><action-id>\
         bbbbbbbb-0000-4000-8000-00000000000a</action-id></actions><property type=\"string\">\
         <name>action-label</name><value/></property><property type=\"activation-mode\"><name>\
         activation-mode</name><value>disallowed</value></property></action>"
            .into(),
    );
    *wires = serde_json::to_vec_pretty(&doc).expect("json");
    pack.write().expect("written")
}

/// H9 (lead 2026-12-24, second commit), 16 S296: the read-back opens the profile inside a
/// converted pack with the profile reader too; a pack whose profile wouldn't open is refused like
/// a profile: not swapped in, its original byte for byte in its place, listed with the reason.
#[test]
fn a_pack_whose_profile_the_program_wont_open_is_not_swapped_in() {
    let dir = Dir::new();
    let data = DataFolders::new(dir.0.join("home"), None);
    let library = data.library_dir();
    let setup = serde_json::json!({
        "format": 1,
        "devices": [{"key": "dev-1", "name": "Left stick", "setups": [
            {"key": "set-1", "name": "Before Copy", "origin": "autosave", "file": "Left stick/a.gmap"}
        ]}],
    });
    write(&library.join("library.json"), &setup.to_string());
    std::fs::create_dir_all(library.join("Left stick")).expect("folder");
    let at = library.join("Left stick").join("a.gmap");
    let before = pack_with_an_action_with_no_type();
    std::fs::write(&at, &before).expect("written");
    let ports = TestPorts::default();
    let plan = scan(&data, &ports);
    assert_eq!(plan.configurations.len(), 1, "the pack is listed");
    let out = dir.0.join("Documents");
    std::fs::create_dir_all(&out).expect("folder");
    let report = run(&plan, &out.join("old layout.zip"), &ports, &|_| {});
    assert!(report.converted.is_empty(), "{report:?}");
    let (_, why) = report.failed.first().expect("listed as failed");
    assert!(
        why.contains("Incomplete library action specification"),
        "the reader's reason: {why}"
    );
    assert_eq!(std::fs::read(&at).expect("in its place"), before);
    assert!(part_files(&library).is_empty());
}

/// E-2, 16 S291: every part file, the zip's too, is flushed to the disk before it is renamed.
#[test]
fn every_part_file_is_flushed_before_its_rename() {
    let world = World::new();
    let ports = TestPorts::default();
    let plan = scan(&world.data, &ports);
    world.run(&plan, &ports);
    let done = ports.fs.done.borrow();
    let renames: Vec<(usize, &str)> = done
        .iter()
        .enumerate()
        .filter_map(|(n, line)| {
            let from = line.strip_prefix("rename ")?.split(" -> ").next()?;
            from.ends_with(".part").then_some((n, from))
        })
        .collect();
    assert_eq!(
        renames.len(),
        4,
        "the zip and three converted files: {done:?}"
    );
    for (n, part) in renames {
        let wrote = done[..n]
            .iter()
            .rposition(|l| *l == format!("write {part}"))
            .expect("written first");
        assert!(
            done[wrote..n].contains(&format!("sync {part}")),
            "{part} is flushed between its write and its rename: {done:?}"
        );
    }
}

/// E-2, 16 S299: Delete Old Files sends nothing to the Recycle Bin when a converted file no
/// longer reads back and passes the check.
#[test]
fn delete_old_files_checks_each_converted_file_first() {
    let world = World::new();
    let ports = TestPorts::default();
    let plan = scan(&world.data, &ports);
    let (report, _) = world.run(&plan, &ports);
    let good = world.data.profiles_dir().join("good.xml");
    std::fs::write(&good, "<profile version=\"17\"><inputs>").expect("damaged");
    let why = delete_old(&report, &ports).expect_err("not sent");
    assert!(why.contains("good.xml"), "{why}");
    assert!(ports.trashed.borrow().is_empty());
    std::fs::remove_file(&good).expect("removed");
    assert!(delete_old(&report, &ports).is_err(), "a missing file too");
    assert!(ports.trashed.borrow().is_empty());
}

/// H9 (lead 2026-12-24, second commit), 16 S299: Delete Old Files' re-check runs the program's
/// own reader on each converted file before its original goes: a converted file that still
/// passes the S292 check but wouldn't open (here its Startup Mode taken out) keeps its original,
/// with the reader's reason. An original goes only when its converted file opens.
#[test]
fn delete_old_files_keeps_the_original_of_a_converted_file_that_wont_open() {
    let world = World::new();
    let ports = TestPorts::default();
    let plan = scan(&world.data, &ports);
    let (report, _) = world.run(&plan, &ports);
    let good = world.data.profiles_dir().join("good.xml");
    let converted = read(&good);
    let wont_open = converted.replacen("<startup-mode>Last Active</startup-mode>", "", 1);
    assert_ne!(wont_open, converted, "the Startup Mode is taken out");
    std::fs::write(&good, &wont_open).expect("written");
    let why = delete_old(&report, &ports).expect_err("not sent");
    assert!(why.contains("good.xml"), "{why}");
    assert!(
        why.contains("Element settings has no subelement with name startup-mode"),
        "the reader's reason: {why}"
    );
    assert!(ports.trashed.borrow().is_empty(), "nothing went to the bin");
    let kept = world
        .root
        .join(OLD_FOLDER)
        .join("profiles")
        .join("good.xml");
    assert_eq!(read(&kept), good_profile(), "the original is still there");
    std::fs::write(&good, &converted).expect("put back");
    delete_old(&report, &ports).expect("sent once it opens");
    assert_eq!(ports.trashed.borrow().len(), 1);
}

/// H9 (the lead, post-C review N2), 16 S299: Delete Old Files' re-check counts a warning of a
/// repair as a failed check too (here a Startup Mode that isn't a mode, which the reader repairs
/// to Last Active): the original stays, named with the warning's text, and nothing goes to the bin.
#[test]
fn delete_old_files_keeps_the_original_of_a_converted_file_that_opens_with_a_warning() {
    let world = World::new();
    let ports = TestPorts::default();
    let plan = scan(&world.data, &ports);
    let (report, _) = world.run(&plan, &ports);
    let good = world.data.profiles_dir().join("good.xml");
    let converted = read(&good);
    let warned = converted.replacen(
        "<startup-mode>Last Active</startup-mode>",
        "<startup-mode>Nowhere</startup-mode>",
        1,
    );
    assert_ne!(warned, converted, "the Startup Mode is changed");
    std::fs::write(&good, &warned).expect("written");
    let why = delete_old(&report, &ports).expect_err("not sent");
    assert!(
        why.contains("good.xml") && why.contains("Startup Mode 'Nowhere' isn't a mode"),
        "the warning's text: {why}"
    );
    assert!(ports.trashed.borrow().is_empty(), "nothing went to the bin");
    let kept = world
        .root
        .join(OLD_FOLDER)
        .join("profiles")
        .join("good.xml");
    assert_eq!(read(&kept), good_profile(), "the original is still there");
}

/// E-8, 16 S280: a converted profile renamed or deleted after the run doesn't bring its
/// original back from the Old layout folder at the next start.
#[test]
fn a_converted_file_renamed_or_deleted_doesnt_bring_its_original_back() {
    let world = World::new();
    let ports = TestPorts::default();
    let plan = scan(&world.data, &ports);
    world.run(&plan, &ports);
    let profiles = world.data.profiles_dir();
    std::fs::rename(profiles.join("good.xml"), profiles.join("flight.xml")).expect("renamed");
    let again = scan(&world.data, &ports);
    let shown: Vec<&str> = again.profiles.iter().map(|i| i.shown.as_str()).collect();
    assert_eq!(shown, ["Games/bad.xml"]);
    std::fs::remove_file(profiles.join("flight.xml")).expect("deleted");
    std::fs::remove_file(world.root.join("recovery").join("one.json")).expect("deleted");
    let again = scan(&world.data, &ports);
    let shown: Vec<&str> = again.profiles.iter().map(|i| i.shown.as_str()).collect();
    assert_eq!(shown, ["Games/bad.xml"]);
    assert!(again.recovery.is_empty());
}

/// Two old profiles sharing one Tempo t1 between two buttons (a duplicated profile: the same
/// old ids), and OSC's file with a Feedback row naming t1.
fn osc_world() -> (World, PathBuf) {
    let world = World::new();
    let profiles = world.data.profiles_dir();
    for (name, button) in [("shared.xml", 1), ("shared copy.xml", 5)] {
        let text = profile_that_opens(
            16,
            &[
                input("button", "1", "Default", &["r1"]),
                input("button", "2", "Default", &["r2"]),
            ],
            &[
                root("r1", "", &["t1"]),
                root("r2", "", &["t1"]),
                tempo("t1", &["v1"], &[]),
                vjoy("v1", button),
            ],
        );
        write(&profiles.join(name), &text);
    }
    let osc = world.data.modules_dir().join("OSC").join("module.json");
    let file = serde_json::json!({
        "server": {"port": 9000},
        "feedback": [
            {"name": "Tempo light", "source": {"kind": "action_state", "device": "d", "input": "i", "action": "t1"}},
        ],
    });
    write(&osc, &file.to_string());
    (world, osc)
}

/// The ids of each converted profile's Tempo boxes, in the order of the profiles.
fn tempo_ids(world: &World) -> Vec<Vec<String>> {
    ["shared.xml", "shared copy.xml"]
        .iter()
        .map(|name| {
            let text = read(&world.data.profiles_dir().join(name));
            let profile = profile_xml::read(&text).expect("the version 17 reader reads it");
            boxes_of_kind(&profile, "tempo")
                .iter()
                .filter_map(|b| b.attribute("id").map(str::to_owned))
                .collect()
        })
        .collect()
}

/// Round 6, 16 S311-S313: each converted profile holds t1 and one copy of it, two ids within
/// the file (the copy's id comes from its own place, D-1 b), and the row names exactly those. The
/// duplicated profile has the same old content, so its copy has the same id: one row of two ids
/// covers every copy of every profile.
fn assert_the_row_names_every_copy(world: &World, ids: &[String]) {
    for (n, in_file) in tempo_ids(world).iter().enumerate() {
        assert_eq!(
            in_file.len(),
            2,
            "profile {n}: t1 and its copy: {in_file:?}"
        );
        assert_ne!(
            in_file[0], in_file[1],
            "profile {n}: two ids within one file"
        );
        let mut named = ids.to_vec();
        let mut held = in_file.clone();
        named.sort();
        held.sort();
        assert_eq!(named, held, "profile {n}: the row names its copies");
    }
    assert_eq!(
        ids.len(),
        2,
        "t1 and its copy, the same in both profiles: {ids:?}"
    );
    assert_eq!(ids[0], "t1");
}

fn row_ids(osc: &Path) -> Vec<String> {
    let doc: serde_json::Value = serde_json::from_str(&read(osc)).expect("JSON");
    let source = &doc["feedback"][0]["source"];
    assert!(source.get("action").is_none(), "never both");
    source["actions"]
        .as_array()
        .map(|a| {
            a.iter()
                .filter_map(|v| v.as_str().map(str::to_owned))
                .collect()
        })
        .unwrap_or_default()
}

/// E-10, E-13, 16 S311-S313: the scan lists OSC's file when a profile's conversion splits an
/// action its row names; the run rewrites the row to name every copy of every profile (the
/// duplicated profile's copy has the same id, Round 6).
#[test]
fn a_full_run_rewrites_osc_rows_to_name_every_copy() {
    let (world, osc) = osc_world();
    let ports = TestPorts::default();
    let plan = scan(&world.data, &ports);
    assert!(plan.osc.is_some(), "OSC (1) is listed");
    let (report, _) = world.run(&plan, &ports);
    assert!(
        report.failed.iter().all(|(i, _)| i.shown != "OSC"),
        "{:?}",
        report.failed
    );
    assert_the_row_names_every_copy(&world, &row_ids(&osc));
}

/// E-13: after a run that stopped before OSC's file, the next start still lists it and the
/// row names every copy made in the earlier run.
#[test]
fn osc_rows_keep_their_copies_after_a_run_that_stopped_partway() {
    let (world, osc) = osc_world();
    let ports = TestPorts {
        fs: TestFs {
            refuse_writes_to: Some(PathBuf::from(format!("{}.part", osc.display()))),
            ..TestFs::default()
        },
        ..TestPorts::default()
    };
    let plan = scan(&world.data, &ports);
    let (report, _) = world.run(&plan, &ports);
    assert!(report.failed.iter().any(|(i, _)| i.shown == "OSC"));
    let ports = TestPorts::default();
    let again = scan(&world.data, &ports);
    assert!(again.osc.is_some(), "OSC is listed again");
    assert!(again
        .profiles
        .iter()
        .all(|i| !i.shown.starts_with("shared")));
    world.run(&again, &ports);
    assert_the_row_names_every_copy(&world, &row_ids(&osc));
}
