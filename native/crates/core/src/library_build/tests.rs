// SPDX-License-Identifier: GPL-3.0-only

//! End to end over a temporary folder: the Device Library, the `.gmap` build chain and
//! `LibraryBuild`. The expected entries are Python's (`device_zip/testdata`, made by
//! `test/golden_files/make_gmap_expected.py`).

use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, UNIX_EPOCH};

use serde_json::{json, Value};

use super::*;
use crate::clock::VirtualClock;
use crate::device_zip::{ModuleSource, OscResolved, OutputModule, WireEnv};
use crate::library::{DiskFs, InternalInput, LibraryEnv, SetUp};
use crate::library_copy::{BatchResult, ChangeFn};
use crate::profile_model::LoadContext;
use crate::stores::PackMembers;

const LEFT: &str = "Left stick";
const BRACED: &str = "{97B77B40-07D8-11F0-8028-444553540000}";
const LEFT_ID: &str = "97b77b40-07d8-11f0-8028-444553540000";

type Members = Vec<(String, Vec<u8>)>;

struct Dir(PathBuf);

impl Dir {
    fn new(tag: &str) -> Dir {
        let p = std::env::temp_dir().join(format!(
            "gremlin-libbuild-test-{}-{tag}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&p);
        std::fs::create_dir_all(&p).unwrap();
        Dir(p)
    }
}

impl Drop for Dir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// The program as the library sees it: the left stick set up and plugged in.
struct LibEnv {
    plugged: bool,
    set_up: bool,
}

impl LibraryEnv for LibEnv {
    fn connected(&self) -> Vec<(String, String)> {
        if self.plugged {
            vec![(LEFT.to_owned(), BRACED.to_owned())]
        } else {
            Vec::new()
        }
    }
    fn set_up(&self) -> Vec<SetUp> {
        if self.set_up {
            vec![SetUp {
                name: LEFT.to_owned(),
                guid: BRACED.to_owned(),
                slug: LEFT.to_owned(),
                built_in: false,
            }]
        } else {
            Vec::new()
        }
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

/// The module store: the left stick's folder from the Python run.
struct Store;

impl WireEnv for Store {
    fn vjoy_module_name(&self, vjoy: i64) -> String {
        if vjoy == 1 { "vJoy 1" } else { "" }.to_owned()
    }
    fn vjoy_allows(&self, vjoy: i64, _kind: &str, number: i64) -> bool {
        !(vjoy == 1 && number == 4)
    }
    fn logical_uid_of(&self, _kind: &str, _number: i64) -> Option<String> {
        None
    }
    fn osc_resolve(&self, _uid: Option<&str>, _kind: &str, _number: i64) -> OscResolved {
        OscResolved::default()
    }
    fn osc_rows(&self) -> Vec<Value> {
        Vec::new()
    }
}

impl GmapEnv for Store {
    fn shown_name_of(&self, name: &str, _guid: &str) -> String {
        name.to_owned()
    }
    fn id_key(&self, _name: &str, _guid: &str) -> String {
        "97B77B4007D811F08028444553540000".to_owned()
    }
    fn direction_for(&self, _name: &str, _guid: &str) -> String {
        "source".to_owned()
    }
    fn code_version(&self) -> String {
        "9.9.9-test".into()
    }
    fn now_iso(&self) -> String {
        "2026-01-02T03:04:05".into()
    }
    fn folder_name(&self, name: &str, _guid: &str) -> String {
        name.to_owned()
    }
    fn module_source(&self, name: &str, _guid: &str) -> Option<ModuleSource> {
        (name == LEFT).then(|| {
            let bytes = include_bytes!("../device_zip/testdata/inputs_left/module.json").to_vec();
            let doc = serde_json::from_slice(&bytes).unwrap();
            ModuleSource {
                bytes,
                doc,
                damaged: String::new(),
            }
        })
    }
    fn picture(&self, name: &str, _guid: &str, rel: &str) -> Option<Vec<u8>> {
        if name != LEFT {
            return None;
        }
        Some(match rel {
            "pictures/photo.png" => {
                include_bytes!("../device_zip/testdata/inputs_left/pictures/photo.png").to_vec()
            }
            "pictures/chip.png" => {
                include_bytes!("../device_zip/testdata/inputs_left/pictures/chip.png").to_vec()
            }
            "pictures/device-image.png" => {
                include_bytes!("../device_zip/testdata/inputs_left/pictures/device-image.png")
                    .to_vec()
            }
            _ => return None,
        })
    }
    fn folder_files(&self, name: &str, _guid: &str) -> Result<Members, String> {
        if name != LEFT {
            return Ok(Vec::new());
        }
        Ok(vec![
            (
                "pictures/unused.png".into(),
                include_bytes!("../device_zip/testdata/inputs_left/pictures/unused.png").to_vec(),
            ),
            (
                "pictures/photo.png".into(),
                include_bytes!("../device_zip/testdata/inputs_left/pictures/photo.png").to_vec(),
            ),
            (
                "pictures/device-image.png".into(),
                include_bytes!("../device_zip/testdata/inputs_left/pictures/device-image.png")
                    .to_vec(),
            ),
            (
                "pictures/chip.png".into(),
                include_bytes!("../device_zip/testdata/inputs_left/pictures/chip.png").to_vec(),
            ),
            (
                "module.json".into(),
                include_bytes!("../device_zip/testdata/inputs_left/module.json").to_vec(),
            ),
            (
                "device.json".into(),
                include_bytes!("../device_zip/testdata/inputs_left/device.json").to_vec(),
            ),
        ])
    }
    fn is_output_name(&self, name: &str) -> bool {
        name.to_lowercase().starts_with("vjoy")
    }
    fn makes_device_photo(&self, doc: &Value) -> bool {
        doc.get("direction").and_then(Value::as_str) != Some("dest")
    }
    fn output_module(&self, name: &str) -> Option<OutputModule> {
        (name == "vJoy 1").then(|| OutputModule {
            guid: String::new(),
            slug: "vJoy 1".into(),
            doc: serde_json::from_str(include_str!(
                "../device_zip/testdata/inputs_vjoy1/module.json"
            ))
            .unwrap(),
        })
    }
    fn output_picture(&self, name: &str, rel: &str) -> Option<Vec<u8>> {
        (name == "vJoy 1" && rel == "pictures/vj.png")
            .then(|| include_bytes!("../device_zip/testdata/inputs_vjoy1/pictures/vj.png").to_vec())
    }
}

fn profile() -> ProfileModel {
    ProfileModel::load(
        include_str!("../device_zip/testdata/profile.xml"),
        Some(PathBuf::from("profile.xml")),
        &LoadContext::default(),
    )
    .unwrap()
}

struct Profiles;

impl ProfilePort for Profiles {
    fn read(&self, path: &str, f: &mut dyn FnMut(&ProfileModel)) -> Result<(), String> {
        if path == "missing.xml" {
            return Err("missing.xml could not be read.".into());
        }
        f(&profile());
        Ok(())
    }
    fn batch(&self, _paths: &[String], _label: &str, _change: &mut ChangeFn<'_>) -> BatchResult {
        unimplemented!()
    }
    fn exists(&self, _stored: &str) -> bool {
        true
    }
}

fn library(dir: &Dir, plugged: bool, set_up: bool) -> Library {
    let clock = Arc::new(VirtualClock::new(
        UNIX_EPOCH + Duration::from_secs(1_796_985_000),
        Duration::ZERO,
    ));
    let n = std::sync::atomic::AtomicU32::new(1);
    Library::new(
        Box::new(DiskFs::new(dir.0.join("library"))),
        Box::new(LibEnv { plugged, set_up }),
        clock,
    )
    .with_offset(time::UtcOffset::UTC)
    .with_keys(move |p| {
        format!(
            "{p}-{:08x}",
            n.fetch_add(1, std::sync::atomic::Ordering::SeqCst)
        )
    })
}

fn expected_files(case: &str) -> Value {
    let doc: Value = serde_json::from_str(match case {
        "setup_exact" => include_str!("../device_zip/testdata/setup_exact.json"),
        "setup_wires" => include_str!("../device_zip/testdata/setup_wires.json"),
        other => panic!("{other}"),
    })
    .unwrap();
    doc["files"].clone()
}

fn pack_of(dir: &Dir, row: &crate::library::SetupRow) -> PackMembers {
    let bytes = std::fs::read(dir.0.join("library").join(&row.pack)).unwrap();
    PackMembers::read(&bytes).unwrap()
}

#[test]
fn an_autosave_is_kept_through_the_port_and_read_back_as_python_writes_it() {
    let dir = Dir::new("auto");
    let lib = library(&dir, true, true);
    let store = Store;
    let build = LibraryBuild {
        lib: &lib,
        env: &store,
        profiles: &Profiles,
    };
    let paths = vec!["C:/profiles/Flight Profile.xml".to_owned()];
    let out = build.autosave(LEFT, BRACED, "copy", "  Autosave:  before  Copy ", &paths);
    assert!(out.ok, "{}", out.error);
    assert_eq!(out.titles, ["Autosave: Autosave: before Copy"]);
    assert_eq!(out.setups.len(), 1);
    let row = &out.setups[0];
    assert_eq!(row.origin, "autosave");
    assert!(!row.own);
    assert_eq!(row.reason, "Autosave: before Copy");
    assert_eq!(row.name, "Autosave: before Copy");
    assert_eq!(row.module_file, "module.json");
    assert_eq!(
        row.covers.as_ref().map(Vec::len),
        Some(crate::library::PARTS.len())
    );
    assert_eq!(row.holds, ["setup", "device_map", "appearance", "bindings"]);
    assert_eq!(row.profiles[0]["name"], "Flight Profile");
    assert_eq!(row.vjoys.get("1"), Some(&json!(13)));
    // Entries are the ones Python's `_build` makes for an autosave of this stick.
    let pack = pack_of(&dir, row);
    let want = expected_files("setup_exact");
    for (name, text) in want.as_object().unwrap() {
        let got = pack
            .get(name)
            .unwrap_or_else(|| panic!("missing entry {name}"));
        assert_eq!(got, text.as_str().unwrap().as_bytes(), "{name}");
    }
    assert_eq!(pack.names().len(), want.as_object().unwrap().len());
    // The device record is kept, with its own name.
    assert_eq!(lib.device(&out.device).unwrap().own_name, LEFT);
}

#[test]
fn a_module_file_autosave_keeps_only_the_setup_and_marks_the_device_deleted() {
    let dir = Dir::new("module");
    let lib = library(&dir, false, false);
    let store = Store;
    let build = LibraryBuild {
        lib: &lib,
        env: &store,
        profiles: &Profiles,
    };
    // The profile paths are ignored for module_file (Python passes none).
    let out = build.autosave(
        LEFT,
        BRACED,
        "module_file",
        "Module file deleted",
        &["missing.xml".to_owned()],
    );
    assert!(out.ok, "{}", out.error);
    let row = &out.setups[0];
    assert!(row.profiles.is_empty());
    assert_eq!(row.covers.as_deref(), Some(&["setup".to_owned()][..]));
    assert_eq!(row.holds, ["setup"]);
    assert_eq!(lib.device(&out.device).unwrap().state, "deleted");
}

#[test]
fn the_autosave_answers_as_python_when_it_cannot_go_on() {
    let dir = Dir::new("refuse");
    let lib = library(&dir, true, true);
    let store = Store;
    let build = LibraryBuild {
        lib: &lib,
        env: &store,
        profiles: &Profiles,
    };
    assert_eq!(
        build.autosave(LEFT, BRACED, "nonsense", "x", &[]).error,
        "Unknown autosave trigger \"nonsense\"."
    );
    let out = build.autosave(LEFT, BRACED, "copy", "x", &["missing.xml".to_owned()]);
    assert!(!out.ok);
    assert_eq!(
        out.error,
        "The autosave could not be kept: missing.xml could not be read."
    );
    let out = build.autosave("", "", "copy", "x", &[]);
    assert_eq!(
        out.error,
        "The autosave could not be kept: Choose a device."
    );
    assert!(lib.devices().iter().all(|d| d.setups.is_empty()));
}

#[test]
fn a_user_save_names_the_setup_after_the_profile_and_keeps_no_exact_folder() {
    let dir = Dir::new("user");
    let lib = library(&dir, true, true);
    let store = Store;
    let build = LibraryBuild {
        lib: &lib,
        env: &store,
        profiles: &Profiles,
    };
    let paths = vec!["C:/profiles/Flight Profile.xml".to_owned()];
    let out = build.save_setup(LEFT, BRACED, &paths, true, "", None);
    assert!(out.ok, "{}", out.error);
    assert_eq!(out.titles, ["Saved Left stick to the Device Library"]);
    let row = &out.setups[0];
    assert_eq!(row.name, "Flight Profile");
    assert_eq!(row.origin, "user");
    assert!(row.own);
    assert_eq!(row.covers, None);
    let pack = pack_of(&dir, row);
    assert!(pack.names().iter().all(|n| !n.starts_with("exact/")));
    let want = expected_files("setup_wires");
    for (name, text) in want.as_object().unwrap() {
        assert_eq!(
            pack.get(name).unwrap_or_default(),
            text.as_str().unwrap().as_bytes(),
            "{name}"
        );
    }
    // No profile: the module file only, named after the device.
    let out = build.save_setup(LEFT, BRACED, &[], true, "", None);
    assert!(out.ok, "{}", out.error);
    assert_eq!(out.setups[0].name, "Left stick");
    assert!(out.setups[0].profiles.is_empty());
}

#[test]
fn current_pack_checks_the_device_then_builds_its_settings() {
    let dir = Dir::new("current");
    let lib = library(&dir, true, true);
    let store = Store;
    let build = LibraryBuild {
        lib: &lib,
        env: &store,
        profiles: &Profiles,
    };
    let key = lib.devices().into_iter().next().unwrap().key;
    let got = build.current_pack(&key, Some(&profile())).unwrap();
    assert_eq!(got.holds, ["setup", "device_map", "appearance", "bindings"]);
    assert_eq!(got.modes, ["Default", "Flight"]);
    assert!(PackMembers::read(&got.data)
        .unwrap()
        .get("exact/module.json")
        .is_some());
    assert_eq!(
        build.current_pack("dev-nope", None).unwrap_err(),
        "That device is no longer in the Device Library."
    );
    // Not set up and not plugged in: a saved setup is all that is left.
    let out = build.save_setup(LEFT, BRACED, &[], true, "", None);
    assert!(out.ok);
    let gone = library(&dir, false, false);
    let build = LibraryBuild {
        lib: &gone,
        env: &store,
        profiles: &Profiles,
    };
    let rows = gone.devices();
    assert_eq!(
        build.current_pack(&rows[0].key, None).unwrap_err(),
        format!(
            "{} has no settings here now: copy one of its saved setups instead.",
            rows[0].name
        )
    );
}

#[test]
fn a_pack_whose_module_entry_differs_from_the_one_built_is_refused_and_removed() {
    let dir = Dir::new("readback");
    let lib = library(&dir, true, true);
    let store = Store;
    let req = KeepRequest {
        origin: "autosave",
        own: false,
        reason: "x",
        parts: None,
        name: "",
        keep_damaged: true,
    };
    let mut drafts = device_zip::keep_drafts(&store, &Profiles, LEFT, BRACED, &[], &req).unwrap();
    // The entry to check is the module file as built; a different one fails the read-back.
    let (entry, bytes) = drafts[0].entry.clone().unwrap();
    assert_eq!(entry, "exact/module.json");
    let mut other = bytes.clone();
    other.push(b' ');
    drafts[0].entry = Some((entry.clone(), other));
    let out = lib.keep_setups(LEFT, BRACED, &drafts, false, "t");
    assert!(!out.ok);
    assert!(
        out.error
            .ends_with(" was written but could not be read back."),
        "{}",
        out.error
    );
    let folder = dir.0.join("library").join(LEFT);
    let left: Vec<_> = std::fs::read_dir(&folder)
        .map(|d| d.flatten().map(|e| e.file_name()).collect())
        .unwrap_or_default();
    assert!(left.is_empty(), "the unreadable pack was removed: {left:?}");
    assert!(lib.devices().iter().all(|d| d.setups.is_empty()));
    // The same pack with the right entry is kept.
    drafts[0].entry = Some((entry, bytes));
    let out = lib.keep_setups(LEFT, BRACED, &drafts, false, "t");
    assert!(out.ok, "{}", out.error);
    let _ = LEFT_ID;
}

#[test]
fn a_damaged_list_is_reported_before_a_profile_that_cant_be_read() {
    let dir = Dir::new("damaged-list");
    let lib = library(&dir, true, true);
    std::fs::create_dir_all(dir.0.join("library")).unwrap();
    std::fs::write(dir.0.join("library").join("library.json"), b"{ not json").unwrap();
    let store = Store;
    let build = LibraryBuild {
        lib: &lib,
        env: &store,
        profiles: &Profiles,
    };
    let bad = vec!["missing.xml".to_owned()];
    let out = build.save_setup(LEFT, BRACED, &bad, true, "", None);
    assert!(!out.ok);
    assert!(
        out.error
            .starts_with("The Device Library list can't be read: "),
        "{}",
        out.error
    );
    let out = build.autosave(LEFT, BRACED, "copy", "x", &bad);
    assert!(out
        .error
        .starts_with("The autosave could not be kept: The Device Library list can't be read: "));
}
