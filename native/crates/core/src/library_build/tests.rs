// SPDX-License-Identifier: GPL-3.0-only

//! End to end over a temporary folder: the Device Library, the `.gmap` build chain and
//! `LibraryBuild`. The expected entries are the old program's (`device_zip/testdata`, made by
//! saved answers, kept by hand).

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

/// A `.gmap` file's entries, each name with its contents, in order: what two exports are
/// compared by. Their bytes also hold each entry's DOS time stamp (the second it was written,
/// `PackMembers::write`), so two writes of the same entries in different seconds differ.
fn entries(zip: &[u8]) -> Members {
    PackMembers::read(zip).unwrap().members
}

/// The same entries written again with another time stamp (1980-01-01 00:00): the expected file
/// never shares the export's stamp, so the compare can only pass on the entries, whatever the
/// second each was written in.
fn restamped(zip: &[u8]) -> Vec<u8> {
    PackMembers::read(zip)
        .unwrap()
        .write_at(zip::DateTime::default())
        .unwrap()
}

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

/// The module store: the left stick's folder from the old run.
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
                busy: false,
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
    // The "Autosave:" prefix once (full check B); the old code made "Autosave: Autosave: ...".
    assert_eq!(out.titles, ["Autosave: before Copy"]);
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
    // Entries are the ones the old program's `_build` makes for an autosave of this stick.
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
    // The profile paths are ignored for module_file.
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
        "The autosave couldn't be kept: missing.xml could not be read."
    );
    let out = build.autosave("", "", "copy", "x", &[]);
    assert_eq!(out.error, "The autosave couldn't be kept: Choose a device.");
    assert!(lib.devices().iter().all(|d| d.setups.is_empty()));
}

#[test]
fn a_user_save_has_the_name_and_description_typed_and_keeps_no_exact_folder() {
    let dir = Dir::new("user");
    let lib = library(&dir, true, true);
    let store = Store;
    let build = LibraryBuild {
        lib: &lib,
        env: &store,
        profiles: &Profiles,
    };
    let path = Some("C:/profiles/Flight Profile.xml");
    // A draft is the same thing, not kept.
    let draft = build
        .draft(LEFT, BRACED, path, "Combat", "For the F-16")
        .unwrap();
    assert_eq!(draft.name, "Combat");
    assert!(lib.devices().iter().all(|d| d.setups.is_empty()));
    let out = build.save_configuration(LEFT, BRACED, path, "Combat", "For the F-16");
    assert!(out.ok, "{}", out.error);
    assert_eq!(out.titles, ["Saved Left stick to the Device Library"]);
    let row = &out.setups[0];
    assert_eq!(row.name, "Combat");
    assert_eq!(row.description, "For the F-16");
    assert_eq!(row.holds, draft.holds);
    assert_eq!(row.profiles[0]["name"], "Flight Profile");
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
    // No profile: the module file only. No name: none is made up (S73).
    let out = build.save_configuration(LEFT, BRACED, None, "", "");
    assert!(out.ok, "{}", out.error);
    assert_eq!(out.setups[0].name, "");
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
    // Not set up and not plugged in: a configuration is all that is left.
    let out = build.save_configuration(LEFT, BRACED, None, "", "");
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
            "{} has no settings here now: copy one of its configurations instead.",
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
        description: "",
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
            .ends_with(" was written but couldn't be read back."),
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
    let out = build.save_configuration(LEFT, BRACED, Some("missing.xml"), "", "");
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
        .starts_with("The autosave couldn't be kept: The Device Library list can't be read: "));
}

// ---- Export ----------

#[test]
fn export_helpers_answer_as_python_does() {
    // device_pack.size_text, library._export_name and Path.as_uri, run in the old program.
    for (n, want) in [
        (0, "0 bytes"),
        (1, "1 byte"),
        (2, "2 bytes"),
        (1023, "1023 bytes"),
        (1024, "1.0 KB"),
        (1536, "1.5 KB"),
        (10239, "10.0 KB"),
        (10240, "10 KB"),
        (10752, "10 KB"),
        (1_048_575, "1024 KB"),
        (1_048_576, "1.0 MB"),
        (10 * 1_048_576, "10 MB"),
        (15 * 1_048_576 + 524_288, "16 MB"),
    ] {
        assert_eq!(size_text(n), want, "{n}");
    }
    for (given, want) in [
        ("a", "a.gmap"),
        ("a.gmap", "a.gmap"),
        ("a.GMAP", "a.GMAP"),
        (".gmap", ".gmap.gmap"),
        ("x.tar", "x.tar.gmap"),
    ] {
        assert_eq!(export_name(Path::new(given)), Path::new(want), "{given}");
    }
    assert_eq!(
        as_uri(Path::new("C:\\Users\\Me\\My Docs\\\u{fc}")),
        "file:///C:/Users/Me/My%20Docs/%C3%BC"
    );
    assert_eq!(as_uri(Path::new("C:\\a")), "file:///C:/a");
}

fn exporter(dir: &Dir) -> DiskExport {
    std::fs::create_dir_all(dir.0.join("modules")).unwrap();
    std::fs::create_dir_all(dir.0.join("out")).unwrap();
    DiskExport {
        modules: dir.0.join("modules"),
        ..DiskExport::default()
    }
}

#[test]
fn export_setup_writes_the_pack_where_picked_and_logs_it() {
    let dir = Dir::new("export-setup");
    let lib = library(&dir, true, true);
    let store = Store;
    let build = LibraryBuild {
        lib: &lib,
        env: &store,
        profiles: &Profiles,
    };
    let port = exporter(&dir);
    let saved = build.save_configuration(LEFT, BRACED, None, "", "");
    assert!(saved.ok, "{}", saved.error);
    let key = saved.setups[0].key.clone();
    // The file says when it was saved (S73); the Library's own copy stays as it was.
    let want = labelled(&lib.pack_bytes(&key).unwrap(), &saved.setups[0]).unwrap();
    // ".gmap" is added when missing (S60).
    let out = build.export_setup(&key, &dir.0.join("out").join("shared"), &port);
    assert!(out.ok, "{}", out.error);
    let file = dir.0.join("out").join("shared.gmap");
    assert_eq!(
        entries(&std::fs::read(&file).unwrap()),
        entries(&restamped(&want))
    );
    assert_eq!(out.path, file.display().to_string());
    assert_eq!(out.device, "Left stick");
    assert_eq!(out.size_text, size_text(want.len()));
    assert!(out.folder_url.starts_with("file:///"), "{}", out.folder_url);
    let row = lib.devices().into_iter().next().unwrap();
    let log = &row.setups[0].history;
    assert_eq!(log.last().unwrap()["text"], "Exported to shared.gmap");
    // Not inside the modules folder (08 S57); and the configuration must exist.
    let inside = build.export_setup(&key, &dir.0.join("modules").join("x.gmap"), &port);
    assert_eq!(
        (inside.ok, inside.error.as_str()),
        (
            false,
            "A device file can't be saved inside the modules folder. Choose a different folder."
        )
    );
    assert!(!dir.0.join("modules").join("x.gmap").exists());
    let gone = build.export_setup("set-nope", &dir.0.join("out").join("y.gmap"), &port);
    assert_eq!(
        gone.error,
        "That configuration is no longer in the Device Library."
    );
}

#[test]
fn export_says_which_file_which_folder_and_why_when_it_cannot_write() {
    let dir = Dir::new("export-fail");
    let lib = library(&dir, true, true);
    let store = Store;
    let build = LibraryBuild {
        lib: &lib,
        env: &store,
        profiles: &Profiles,
    };
    let port = exporter(&dir);
    let saved = build.save_configuration(LEFT, BRACED, None, "", "");
    let key = saved.setups[0].key.clone();
    // The folder is made when missing, as `module_file.write_bytes` does.
    let made = dir.0.join("made").join("x.gmap");
    assert!(build.export_setup(&key, &made, &port).ok);
    assert!(made.is_file());
    // A folder with that name.
    std::fs::create_dir_all(dir.0.join("out").join("taken.gmap")).unwrap();
    let out = build.export_setup(&key, &dir.0.join("out").join("taken.gmap"), &port);
    assert!(
        out.error.ends_with("a folder has that name."),
        "{}",
        out.error
    );
}

/// A port whose file reads back as something else.
#[derive(Clone)]
struct Garbled(DiskExport);

impl ExportPort for Garbled {
    fn is_inside_modules(&self, dest: &Path) -> bool {
        self.0.is_inside_modules(dest)
    }
    fn write_checked(
        &self,
        dest: &Path,
        data: &[u8],
        check: &dyn Fn(&[u8]) -> Result<(), String>,
    ) -> Result<(), SaveFailure> {
        // What the temporary file reads back as is something else.
        check(b"not a zip").map_err(SaveFailure::Unreadable)?;
        self.0.write_checked(dest, data, check)
    }
    fn write_problem(&self, dest: &Path, fallback: &str) -> String {
        self.0.write_problem(dest, fallback)
    }
    fn places(&self) -> crate::file_refs::Places {
        self.0.places()
    }
}

#[test]
fn export_current_builds_the_current_settings_and_keeps_no_saved_setup() {
    let dir = Dir::new("export-current");
    let lib = library(&dir, true, true);
    let store = Store;
    let build = LibraryBuild {
        lib: &lib,
        env: &store,
        profiles: &Profiles,
    };
    let port = exporter(&dir);
    let key = lib.devices().into_iter().next().unwrap().key;
    let dest = dir.0.join("out").join("now");
    let out = build.export_current(
        &key,
        &dest,
        build.current_pack(&key, Some(&profile())),
        &port,
    );
    assert!(out.ok, "{}", out.error);
    assert_eq!(out.device, "Left stick");
    let written = std::fs::read(dir.0.join("out").join("now.gmap")).unwrap();
    let want = build.current_pack(&key, Some(&profile())).unwrap().data;
    // What goes out has no exact copy of the folder (10 S14).
    let want = crate::share_file::clean(&want, &port.places()).unwrap();
    assert_eq!(entries(&written), entries(&restamped(&want)));
    assert_eq!(out.size_text, size_text(written.len()));
    assert!(
        lib.devices().into_iter().next().unwrap().setups.is_empty(),
        "no configuration is kept"
    );
    // The device checks come first; the modules folder is refused.
    let none = build.export_current(
        "dev-nope",
        &dest,
        build.current_pack("dev-nope", None),
        &port,
    );
    assert_eq!(
        none.error,
        "That device is no longer in the Device Library."
    );
    let inside = build.export_current(
        &key,
        &dir.0.join("modules").join("a"),
        build.current_pack(&key, None),
        &port,
    );
    assert_eq!(
        inside.error,
        "A device file can't be saved inside the modules folder. Choose a different folder."
    );
    // A file that does not read back is said so (the old file is not replaced).
    let out = build.export_current(
        &key,
        &dir.0.join("out").join("bad"),
        build.current_pack(&key, None),
        &Garbled(port),
    );
    assert!(!out.ok);
    assert!(
        out.error
            .starts_with("Export failed. bad.gmap couldn't be written to ")
            && out
                .error
                .ends_with(": the new file couldn't be read back, so nothing was saved."),
        "{}",
        out.error
    );
}

/// 08 S138: an export leaves the Library's exact copy of the folder behind. On the old code
/// the exported file held `exact/`.
#[test]
fn an_exported_setup_has_no_exact_copy_and_the_autosave_keeps_it() {
    let dir = Dir::new("export-exact");
    let lib = library(&dir, true, true);
    let store = Store;
    let build = LibraryBuild {
        lib: &lib,
        env: &store,
        profiles: &Profiles,
    };
    let paths = vec!["C:/profiles/Flight Profile.xml".to_owned()];
    let made = build.autosave(LEFT, BRACED, "copy", "before Copy", &paths);
    assert!(made.ok, "{}", made.error);
    let key = made.setups[0].key.clone();
    let stored = lib.pack_bytes(&key).unwrap();
    assert!(PackMembers::read(&stored)
        .unwrap()
        .names()
        .iter()
        .any(|n| n.starts_with("exact/")));
    let file = dir.0.join("out").join("shared.gmap");
    let out = build.export_setup(&key, &file, &exporter(&dir));
    assert!(out.ok, "{}", out.error);
    let sent = PackMembers::read(&std::fs::read(&file).unwrap()).unwrap();
    assert!(sent.names().iter().all(|n| !n.starts_with("exact/")));
    assert!(sent.names().contains(&"gmap.json"));
    assert!(sent.names().contains(&"module.json"));
    assert_eq!(
        lib.pack_bytes(&key).unwrap(),
        stored,
        "the Library's copy stays"
    );
}

/// A file with no `exact/` is read back as any other, and a setup that came in from a file goes
/// out as it came (08 S138).
#[test]
fn a_cleaned_file_imports_as_a_setup_and_goes_out_as_it_came() {
    let dir = Dir::new("export-import");
    let lib = library(&dir, true, true);
    let store = Store;
    let build = LibraryBuild {
        lib: &lib,
        env: &store,
        profiles: &Profiles,
    };
    let made = build.autosave(LEFT, BRACED, "copy", "before Copy", &[]);
    assert!(made.ok, "{}", made.error);
    let file = dir.0.join("out").join("shared.gmap");
    assert!(
        build
            .export_setup(&made.setups[0].key, &file, &exporter(&dir))
            .ok
    );
    let sent = std::fs::read(&file).unwrap();
    let look = lib.look_at_pack("shared.gmap", "shared", &sent).unwrap();
    let texts = crate::library::ImportTexts {
        name: look.name,
        made_by: look.made_by,
        description: look.description,
        onto: None,
    };
    let came = lib.import_pack("shared.gmap", "shared", &sent, &texts);
    assert!(came.ok, "{}", came.error);
    let setup = &came.setups[0];
    assert_eq!(
        (setup.origin.as_str(), setup.module_file.as_str()),
        ("pack", "")
    );
    assert_eq!(lib.pack_bytes(&setup.key).unwrap(), sent);
    let again = dir.0.join("out").join("again.gmap");
    assert!(build.export_setup(&setup.key, &again, &exporter(&dir)).ok);
    assert_eq!(std::fs::read(&again).unwrap(), sent);
}

/// S73: name, description, Made by and the date travel in the file, as they are now. The old
/// code wrote none of them.
#[test]
fn an_exported_configuration_carries_its_name_description_maker_and_date() {
    let dir = Dir::new("export-label");
    let lib = library(&dir, true, true);
    let store = Store;
    let build = LibraryBuild {
        lib: &lib,
        env: &store,
        profiles: &Profiles,
    };
    let head = |file: &Path| -> Value {
        let pack = PackMembers::read(&std::fs::read(file).unwrap()).unwrap();
        serde_json::from_slice(pack.get("gmap.json").unwrap()).unwrap()
    };
    let saved = build.save_configuration(LEFT, BRACED, None, "Combat", "Two\nlines");
    let key = saved.setups[0].key.clone();
    assert!(lib.rename(&key, "Landing").ok);
    let file = dir.0.join("out").join("one.gmap");
    let out = build.export_setup(&key, &file, &exporter(&dir));
    assert!(out.ok, "{}", out.error);
    let one = head(&file);
    assert_eq!(one["name"], "Landing");
    assert_eq!(one["note"], "Two\nlines");
    assert_eq!(one["madeBy"], "");
    assert_eq!(one["savedAt"], json!(saved.setups[0].made));

    // One that came in from a file too, with what the user typed on the import page.
    let texts = crate::library::ImportTexts {
        name: String::new(),
        made_by: "Sam".to_owned(),
        description: "Edited".to_owned(),
        onto: None,
    };
    let came = lib.import_pack("one.gmap", "one", &std::fs::read(&file).unwrap(), &texts);
    assert!(came.ok, "{}", came.error);
    let again = dir.0.join("out").join("two.gmap");
    assert!(
        build
            .export_setup(&came.setups[0].key, &again, &exporter(&dir))
            .ok
    );
    let two = head(&again);
    assert_eq!(two["name"], "");
    assert_eq!(two["note"], "Edited");
    assert_eq!(two["madeBy"], "Sam");
    assert_eq!(
        two["savedAt"], one["savedAt"],
        "the date it was saved stays"
    );
}

mod active;

/// Pins the words of `write_problem`, the one owner the Library, the Device Mapping Editor
/// and Save Diagnostics share since 2026-12-21; each case gave these same words in
/// all three copies before.
#[test]
fn write_problem_leaves_a_file_with_the_probe_name_alone() {
    let dir = Dir::new("write-problem-probe");
    let probe = dir
        .0
        .join(format!(".gremlin-probe-{}.tmp", std::process::id()));
    std::fs::write(&probe, b"keep me").unwrap();
    assert_eq!(write_problem(&dir.0.join("new.gmap"), "fb"), "fb");
    assert_eq!(std::fs::read(&probe).unwrap(), b"keep me");
}

#[test]
fn write_problem_words_are_the_shared_ones() {
    const FALLBACK: &str = "the file couldn't be written there";
    let dir = Dir::new("write-problem");
    assert_eq!(
        write_problem(Path::new(""), FALLBACK),
        "the folder doesn't exist"
    );
    assert_eq!(
        write_problem(&dir.0.join("missing").join("a.gmap"), FALLBACK),
        "the folder doesn't exist"
    );
    let sub = dir.0.join("taken.gmap");
    std::fs::create_dir(&sub).unwrap();
    assert_eq!(write_problem(&sub, FALLBACK), "a folder has that name");
    // A new file in a writable folder: nothing wrong, and the probe is gone again.
    assert_eq!(write_problem(&dir.0.join("new.gmap"), FALLBACK), FALLBACK);
    let left: Vec<_> = std::fs::read_dir(&dir.0)
        .unwrap()
        .filter_map(|e| e.ok())
        .map(|e| e.file_name())
        .collect();
    assert_eq!(left, vec![std::ffi::OsString::from("taken.gmap")]);
    let file = dir.0.join("old.gmap");
    std::fs::write(&file, b"x").unwrap();
    assert_eq!(write_problem(&file, FALLBACK), FALLBACK);
    let mut perms = std::fs::metadata(&file).unwrap().permissions();
    perms.set_readonly(true);
    std::fs::set_permissions(&file, perms.clone()).unwrap();
    let got = write_problem(&file, FALLBACK);
    #[allow(clippy::permissions_set_readonly_false)]
    perms.set_readonly(false);
    std::fs::set_permissions(&file, perms).unwrap();
    assert_eq!(
        got,
        "access was refused, because it's read-only or the program isn't allowed to write there"
    );
}

/// A device file whose gmap.json isn't UTF-8 is refused by Export with its own sentence and
/// nothing written (answer 13 a; 08 S155). Drives the real `export_setup`. Fails on the old
/// code: it read the label lossily, wrote U+FFFD into the exported file and said the shared
/// "wasn't changed" text. The typed `LabelError::Unreadable` carries the sentence, so the
/// caller cannot double it ("Export failed. Export failed: ...").
#[test]
fn export_refuses_a_pack_whose_label_has_bad_bytes() {
    let dir = Dir::new("export-bad-label");
    let lib = library(&dir, true, true);
    let store = Store;
    let build = LibraryBuild {
        lib: &lib,
        env: &store,
        profiles: &Profiles,
    };
    let port = exporter(&dir);
    let saved = build.save_configuration(LEFT, BRACED, None, "", "");
    assert!(saved.ok, "{}", saved.error);
    let setup = &saved.setups[0];
    let mut pack = PackMembers::read(&lib.pack_bytes(&setup.key).unwrap()).unwrap();
    let label = pack
        .members
        .iter_mut()
        .find(|(n, _)| n == GMAP_JSON)
        .unwrap();
    label.1 =
        b"{\"name\": \"caf\xE9\", \"note\": \"\", \"madeBy\": \"\", \"savedAt\": \"\"}".to_vec();
    let bad = pack.write().unwrap();
    assert_eq!(labelled(&bad, setup), Err(LabelError::Unreadable));
    std::fs::write(lib.pack_path(&setup.key).unwrap(), &bad).unwrap();
    let dest = dir.0.join("out").join("bad.gmap");
    let out = build.export_setup(&setup.key, &dest, &port);
    assert!(!out.ok);
    assert_eq!(
        out.error,
        "Export failed: some characters in the device file's gmap.json couldn't be read, so nothing was exported."
    );
    assert!(!dest.exists());
}
