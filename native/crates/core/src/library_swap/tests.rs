// SPDX-License-Identifier: GPL-3.0-only

//! Mirrors `test_device_library_LW_swap.py`. The module files and the profile in
//! `library_copy/testdata/` are what Python's `library_swap.swap` wrote for the same two
//! sticks and the same profile.

use super::*;
use crate::library_copy::support::*;
use crate::library_copy::DiskProfiles;
use crate::sync::lock;
use std::collections::HashSet;
use std::fs;
use std::path::PathBuf;
use std::sync::Mutex;

const LEFT_IN: &str = include_str!("../library_copy/testdata/swap_left_in.json");
const RIGHT_IN: &str = include_str!("../library_copy/testdata/swap_right_in.json");
const LEFT_OUT: &str = include_str!("../library_copy/testdata/swap_left_out.json");
const RIGHT_OUT: &str = include_str!("../library_copy/testdata/swap_right_out.json");
const PROFILE_IN: &[u8] = include_bytes!("../library_copy/testdata/swap_in.xml");
const PROFILE_OUT: &[u8] = include_bytes!("../library_copy/testdata/swap_profile.xml");
const SWAP_JSON: &str = include_str!("../library_copy/testdata/swap.json");

const LEFT: (&str, &str) = ("Left stick", LEFT_ID);
const RIGHT: (&str, &str) = ("Right stick", RIGHT_ID);

fn stick(s: (&str, &str)) -> Stick {
    (s.0.to_owned(), s.1.to_owned())
}

fn all() -> Vec<String> {
    [
        "setup",
        "device_map",
        "appearance",
        "calibration",
        "bindings",
    ]
    .iter()
    .map(|s| (*s).to_owned())
    .collect()
}

fn controls(buttons: &[i64], axes: &[i64], hats: &[i64]) -> Controls {
    Controls::from([
        ("button".to_owned(), buttons.iter().copied().collect()),
        ("axis".to_owned(), axes.iter().copied().collect()),
        ("hat".to_owned(), hats.iter().copied().collect()),
    ])
}

/// The module store over a folder: `<root>/<stick name>/module.json` and `pictures/`.
struct FakeStore {
    root: PathBuf,
    has: Vec<(String, Controls)>,
    refs: Vec<DeviceRef>,
    cant_swap: HashSet<String>,
    fail_second_write: Mutex<bool>,
    writes: Mutex<usize>,
}

impl FakeStore {
    fn new(dir: &Dir) -> FakeStore {
        FakeStore {
            root: dir.0.join("modules"),
            has: vec![
                (
                    LEFT_ID.to_owned(),
                    controls(&[1, 2, 3, 4, 5], &[1, 2, 3], &[1]),
                ),
                (
                    RIGHT_ID.to_owned(),
                    controls(&[1, 2, 3, 4, 5, 6], &[1, 2], &[1]),
                ),
            ],
            refs: Vec::new(),
            cant_swap: HashSet::new(),
            fail_second_write: Mutex::new(false),
            writes: Mutex::new(0),
        }
    }
    fn file(&self, name: &str) -> PathBuf {
        self.root.join(name).join("module.json")
    }
    fn put(&self, name: &str, text: &str) {
        let p = self.file(name);
        fs::create_dir_all(p.parent().unwrap()).unwrap();
        fs::write(p, text).unwrap();
    }
    fn picture(&self, name: &str, file: &str, data: &[u8]) {
        let dir = self.root.join(name).join("pictures");
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join(file), data).unwrap();
    }
    fn read(&self, name: &str) -> String {
        fs::read_to_string(self.file(name)).unwrap()
    }
}

impl SwapStore for FakeStore {
    fn controls(&self, guid: &str) -> Option<Controls> {
        self.has
            .iter()
            .find(|(g, _)| g == guid)
            .map(|(_, c)| c.clone())
    }
    fn can_swap(&self, uid: &str) -> bool {
        !self.cant_swap.contains(uid)
    }
    fn refused_word(&self, _uid: &str) -> String {
        "the Keyboard".to_owned()
    }
    fn module_path(&self, name: &str, _guid: &str) -> String {
        self.file(name).to_string_lossy().into_owned()
    }
    fn read_module(&self, name: &str, _guid: &str) -> Option<Vec<u8>> {
        fs::read(self.file(name)).ok()
    }
    fn damage_of(&self, name: &str, _guid: &str) -> String {
        match fs::read_to_string(self.file(name)) {
            Ok(t) if serde_json::from_str::<Value>(&t).is_err() => "not JSON".to_owned(),
            _ => String::new(),
        }
    }
    fn write_module(&self, name: &str, _guid: &str, doc: &Map<String, Value>) -> io::Result<()> {
        let mut n = lock(&self.writes);
        *n += 1;
        if *n == 2 && *lock(&self.fail_second_write) {
            return Err(io::Error::other("disk full"));
        }
        self.put(name, &serde_json::to_string_pretty(doc).unwrap());
        Ok(())
    }
    fn restore_module(&self, name: &str, _guid: &str, data: Option<&[u8]>) -> io::Result<()> {
        match data {
            Some(bytes) => fs::write(self.file(name), bytes),
            None => fs::remove_file(self.file(name)).or(Ok(())),
        }
    }
    fn pictures(&self, name: &str, _guid: &str) -> Vec<String> {
        let mut v: Vec<String> = fs::read_dir(self.root.join(name).join("pictures"))
            .map(|d| {
                d.flatten()
                    .map(|e| format!("pictures/{}", e.file_name().to_string_lossy()))
                    .collect()
            })
            .unwrap_or_default();
        v.sort();
        v
    }
    fn picture_exists(&self, name: &str, _guid: &str, rel: &str) -> bool {
        self.root.join(name).join(rel).is_file()
    }
    fn copy_pictures(
        &self,
        from: (&str, &str),
        refs: &[String],
        to: (&str, &str),
    ) -> io::Result<BTreeMap<String, String>> {
        let mut moved = BTreeMap::new();
        let dest = self.root.join(to.0).join("pictures");
        fs::create_dir_all(&dest)?;
        for r in refs {
            let data = fs::read(self.root.join(from.0).join(r))?;
            let file = r.rsplit('/').next().unwrap().to_owned();
            let (stem, ext) = file.rsplit_once('.').unwrap_or((&file, ""));
            let mut name = file.clone();
            let mut n = 1;
            loop {
                match fs::read(dest.join(&name)) {
                    Ok(there) if there == data => break,
                    Ok(_) => {
                        n += 1;
                        name = format!("{stem}_{n}.{ext}");
                    }
                    Err(_) => {
                        fs::write(dest.join(&name), &data)?;
                        break;
                    }
                }
            }
            moved.insert(r.clone(), format!("pictures/{name}"));
        }
        Ok(moved)
    }
    fn remove_picture(&self, name: &str, _guid: &str, rel: &str) -> io::Result<()> {
        fs::remove_file(self.root.join(name).join(rel))
    }
    fn device_references(&self, _profile: &ProfileModel) -> Vec<DeviceRef> {
        self.refs.clone()
    }
}

struct Rig<'a> {
    lib: &'a Library,
    profiles: DiskProfiles,
    build: FakeBuild<'a>,
    store: FakeStore,
}

impl<'a> Rig<'a> {
    fn new(lib: &'a Library, dir: &Dir) -> Rig<'a> {
        let store = FakeStore::new(dir);
        store.put("Left stick", LEFT_IN);
        store.put("Right stick", RIGHT_IN);
        store.picture("Left stick", "photo.jpg", b"left photo");
        store.picture("Right stick", "map.png", b"right map");
        Rig {
            lib,
            profiles: DiskProfiles::default(),
            build: FakeBuild::new(lib),
            store,
        }
    }
    fn swapper(&self) -> Swapper<'_> {
        Swapper {
            lib: self.lib,
            profiles: &self.profiles,
            build: &self.build,
            store: &self.store,
        }
    }
}

fn as_json(text: &str) -> String {
    serde_json::to_string(&serde_json::from_str::<Value>(text).unwrap()).unwrap()
}

fn write(dir: &Dir, name: &str, bytes: &[u8]) -> String {
    let p = dir.path(name);
    fs::write(&p, bytes).unwrap();
    p
}

fn strings(v: &Value) -> Vec<String> {
    v.as_array()
        .unwrap()
        .iter()
        .map(|s| s.as_str().unwrap().to_owned())
        .collect()
}

fn not_references(list: Vec<String>) -> Vec<String> {
    list.into_iter()
        .filter(|w| !w.contains(" refers to "))
        .collect()
}

// ---- the swap, as Python does it (test_swap_exchanges_parts_and_bindings) ----

#[test]
fn swap_exchanges_parts_and_bindings_as_python_does() {
    let dir = Dir::new();
    let lib = library(&dir, &[]);
    let rig = Rig::new(&lib, &dir);
    let path = write(&dir, "sw1.xml", PROFILE_IN);
    let want: Value = serde_json::from_str(SWAP_JSON).unwrap();
    let plan = rig.swapper().plan_swap(
        &stick(LEFT),
        &stick(RIGHT),
        &all(),
        std::slice::from_ref(&path),
    );
    assert!(plan.ok);
    assert_eq!(
        plan.warnings,
        not_references(strings(&want["plan_warnings"]))
    );
    assert!(rig.build.calls().is_empty(), "a plan changes nothing");
    let r = rig.swapper().swap(
        &stick(LEFT),
        &stick(RIGHT),
        &all(),
        std::slice::from_ref(&path),
    );
    assert!(r.ok, "{}", r.error);
    // Both autosaved first, each naming the other (S17, S28).
    let calls = rig.build.calls();
    assert_eq!(
        calls.iter().map(|c| c.reason.as_str()).collect::<Vec<_>>(),
        vec![
            "Autosave: before Swap with Right stick",
            "Autosave: before Swap with Left stick"
        ]
    );
    assert!(calls
        .iter()
        .all(|c| c.trigger == "swap" && c.profiles == vec![path.clone()]));
    assert_eq!(r.autosaves.len(), 2);
    // The module files, the pictures and the profile are Python's.
    assert_eq!(as_json(&rig.store.read("Left stick")), as_json(LEFT_OUT));
    assert_eq!(as_json(&rig.store.read("Right stick")), as_json(RIGHT_OUT));
    assert_eq!(
        rig.store.pictures("Left stick", LEFT_ID),
        strings(&want["left_pictures"])
            .iter()
            .map(|f| format!("pictures/{f}"))
            .collect::<Vec<_>>()
    );
    assert_eq!(
        rig.store.pictures("Right stick", RIGHT_ID),
        strings(&want["right_pictures"])
            .iter()
            .map(|f| format!("pictures/{f}"))
            .collect::<Vec<_>>()
    );
    assert_eq!(
        fs::read(rig.store.root.join("Right stick/pictures/photo.jpg")).unwrap(),
        b"left photo"
    );
    assert_eq!(
        fs::read(rig.store.root.join("Left stick/pictures/map.png")).unwrap(),
        b"right map"
    );
    assert_eq!(fs::read(&path).unwrap(), PROFILE_OUT);
    assert_eq!(
        not_references(r.warnings.clone()),
        not_references(strings(&want["result"]["warnings"]))
    );
    assert_eq!(r.notes, strings(&want["result"]["notes"]));
    assert_eq!(r.label, "Swap Left stick with Right stick");
    assert_eq!(
        r.changed.len() + r.failed.len(),
        0,
        "Swap reports through notes, not changed"
    );
    // What Undo needs.
    let last = lib.last_change().unwrap();
    assert_eq!(last["op"], "swap");
    assert_eq!(last["label"], want["last"][0][2]);
    let detail = &last["detail"];
    assert_eq!(detail["first"], serde_json::json!(["Left stick", LEFT_ID]));
    assert_eq!(
        detail["second"],
        serde_json::json!(["Right stick", RIGHT_ID])
    );
    assert_eq!(detail["parts"], want["last"][0][3]["parts"]);
    assert_eq!(detail["profiles"], serde_json::json!([path]));
    assert_eq!(detail["has"], want["last"][0][3]["has"]);
}

#[test]
fn swap_bindings_only_leaves_the_module_files() {
    let dir = Dir::new();
    let lib = library(&dir, &[]);
    let rig = Rig::new(&lib, &dir);
    let path = write(&dir, "sw1.xml", PROFILE_IN);
    let before = (rig.store.read("Left stick"), rig.store.read("Right stick"));
    let r = rig.swapper().swap(
        &stick(LEFT),
        &stick(RIGHT),
        &["bindings".to_owned()],
        std::slice::from_ref(&path),
    );
    assert!(r.ok, "{}", r.error);
    assert_eq!(
        (rig.store.read("Left stick"), rig.store.read("Right stick")),
        before
    );
    assert_eq!(fs::read(&path).unwrap(), PROFILE_OUT);
}

#[test]
fn a_profile_that_cant_be_read_is_named_and_the_others_still_change() {
    let dir = Dir::new();
    let lib = library(&dir, &[]);
    let rig = Rig::new(&lib, &dir);
    let saved = write(&dir, "saved.xml", PROFILE_IN);
    let missing = dir.path("missing.xml");
    let r = rig.swapper().swap(
        &stick(LEFT),
        &stick(RIGHT),
        &["bindings".to_owned()],
        &[saved.clone(), missing.clone()],
    );
    assert!(r.ok);
    assert!(
        r.warnings.iter().any(|w| w.contains("missing.xml")),
        "{:?}",
        r.warnings
    );
    assert!(!std::path::Path::new(&missing).exists());
    assert_eq!(fs::read(&saved).unwrap(), PROFILE_OUT);
    let last = lib.last_change().unwrap();
    assert_eq!(last["detail"]["profiles"], serde_json::json!([saved]));
}

#[test]
fn swap_refuses_what_is_not_two_connected_sticks() {
    let dir = Dir::new();
    let lib = library(&dir, &[]);
    let mut rig = Rig::new(&lib, &dir);
    let keyboard = "00000000-0000-0000-0000-000000000001";
    rig.store.cant_swap.insert(keyboard.to_owned());
    let unplugged = (
        "Unplugged".to_owned(),
        "99999999-9999-9999-9999-999999999999".to_owned(),
    );
    let cases: Vec<(Stick, &str)> = vec![
        (
            ("Keyboard".to_owned(), keyboard.to_owned()),
            "You can't swap the Keyboard.",
        ),
        (stick(LEFT), "Pick two different sticks to swap."),
        (
            unplugged,
            "Unplugged isn't connected: both sticks must be plugged in to swap.",
        ),
        (
            ("Nameless".to_owned(), "nope".to_owned()),
            "Nameless has no device id, so only a stick that's plugged in right now can be swapped.",
        ),
    ];
    for (other, error) in cases {
        let r = rig.swapper().swap(&stick(LEFT), &other, &all(), &[]);
        assert!(!r.ok);
        assert_eq!(r.error, error);
        assert!(rig.build.calls().is_empty());
        assert!(
            !rig.swapper()
                .plan_swap(&stick(LEFT), &other, &all(), &[])
                .ok
        );
    }
    let r = rig
        .swapper()
        .swap(&("".to_owned(), "".to_owned()), &stick(RIGHT), &all(), &[]);
    assert_eq!(
        r.error,
        "This device has no device id, so only a stick that's plugged in right now can be swapped."
    );
}

/// 10 S71. Old code: both module files were swapped and the open profile refused.
#[test]
fn swap_is_refused_while_the_profile_runs() {
    use crate::library_copy::{BatchResult, ChangeFn};
    struct Running(DiskProfiles);
    impl ProfilePort for Running {
        fn read(&self, path: &str, f: &mut dyn FnMut(&ProfileModel)) -> Result<(), String> {
            self.0.read(path, f)
        }
        fn batch(&self, p: &[String], label: &str, change: &mut ChangeFn<'_>) -> BatchResult {
            self.0.batch(p, label, change)
        }
        fn exists(&self, stored: &str) -> bool {
            self.0.exists(stored)
        }
        fn running(&self) -> bool {
            true
        }
    }
    let dir = Dir::new();
    let lib = library(&dir, &[]);
    let rig = Rig::new(&lib, &dir);
    let path = write(&dir, "sw1.xml", PROFILE_IN);
    let before = (rig.store.read("Left stick"), rig.store.read("Right stick"));
    let profiles = Running(DiskProfiles::default());
    let r = Swapper {
        lib: &lib,
        profiles: &profiles,
        build: &rig.build,
        store: &rig.store,
    }
    .swap(
        &stick(LEFT),
        &stick(RIGHT),
        &all(),
        std::slice::from_ref(&path),
    );
    assert_eq!((r.ok, r.error.as_str()), (false, "The profile is running."));
    assert!(rig.build.calls().is_empty(), "no autosave was kept");
    assert_eq!(
        (rig.store.read("Left stick"), rig.store.read("Right stick")),
        before
    );
    assert_eq!(fs::read(&path).unwrap(), PROFILE_IN);
}

#[test]
fn swap_is_refused_when_an_autosave_fails() {
    let dir = Dir::new();
    let lib = library(&dir, &[]);
    let rig = Rig::new(&lib, &dir);
    let path = write(&dir, "sw1.xml", PROFILE_IN);
    lock(&rig.build.fail).push("Right stick".to_owned());
    let before = (rig.store.read("Left stick"), rig.store.read("Right stick"));
    let r = rig.swapper().swap(
        &stick(LEFT),
        &stick(RIGHT),
        &all(),
        std::slice::from_ref(&path),
    );
    assert!(!r.ok);
    assert_eq!(
        r.error,
        "The autosave of Right stick couldn't be kept (disk full), so nothing was swapped."
    );
    assert_eq!(
        (rig.store.read("Left stick"), rig.store.read("Right stick")),
        before
    );
    assert_eq!(fs::read(&path).unwrap(), PROFILE_IN);
    assert!(lib.last_change().is_none());
}

#[test]
fn swap_is_refused_on_a_damaged_module_file() {
    let dir = Dir::new();
    let lib = library(&dir, &[]);
    let rig = Rig::new(&lib, &dir);
    let path = write(&dir, "sw1.xml", PROFILE_IN);
    rig.store.put("Right stick", "{ not json");
    let left = rig.store.read("Left stick");
    let r = rig.swapper().swap(
        &stick(LEFT),
        &stick(RIGHT),
        &all(),
        std::slice::from_ref(&path),
    );
    assert!(!r.ok);
    assert_eq!(
        r.error,
        "Right stick's module file is damaged and can't be read, so nothing was swapped."
    );
    assert_eq!(rig.store.read("Left stick"), left);
    assert_eq!(fs::read(&path).unwrap(), PROFILE_IN);
    assert!(lib.last_change().is_none());
}

#[test]
fn no_profile_changed_puts_the_module_files_back() {
    let dir = Dir::new();
    let lib = library(&dir, &[]);
    let rig = Rig::new(&lib, &dir);
    let before = (rig.store.read("Left stick"), rig.store.read("Right stick"));
    let missing = dir.path("missing.xml");
    let r = rig
        .swapper()
        .swap(&stick(LEFT), &stick(RIGHT), &all(), &[missing]);
    assert!(!r.ok);
    assert_eq!(
        r.error,
        "Swap Left stick with Right stick: no profile could be changed. missing.xml: the file \
         isn't there. It was left as it was. Nothing was swapped."
    );
    assert_eq!(
        (rig.store.read("Left stick"), rig.store.read("Right stick")),
        before
    );
    // The picture the swap copied in is taken out again.
    assert_eq!(
        rig.store.pictures("Left stick", LEFT_ID),
        vec!["pictures/photo.jpg"]
    );
    assert_eq!(
        rig.store.pictures("Right stick", RIGHT_ID),
        vec!["pictures/map.png"]
    );
    assert!(lib.last_change().is_none());
}

#[test]
fn a_failed_module_write_puts_back_what_was_written() {
    let dir = Dir::new();
    let lib = library(&dir, &[]);
    let rig = Rig::new(&lib, &dir);
    *lock(&rig.store.fail_second_write) = true;
    let before = (rig.store.read("Left stick"), rig.store.read("Right stick"));
    let r = rig.swapper().swap(&stick(LEFT), &stick(RIGHT), &all(), &[]);
    assert!(!r.ok);
    assert_eq!(
        r.error,
        "The module files couldn't be written (disk full), so nothing was swapped."
    );
    assert_eq!(
        (rig.store.read("Left stick"), rig.store.read("Right stick")),
        before
    );
    assert_eq!(
        rig.store.pictures("Right stick", RIGHT_ID),
        vec!["pictures/map.png"]
    );
}

#[test]
fn controls_one_stick_lacks_stay_and_references_are_listed() {
    let dir = Dir::new();
    let lib = library(&dir, &[]);
    let mut rig = Rig::new(&lib, &dir);
    rig.store.refs = vec![
        DeviceRef {
            label: "Condition".into(),
            device: LEFT_ID.into(),
            kind: "button".into(),
            number: 12,
        },
        DeviceRef {
            label: "Condition".into(),
            device: LEFT_ID.into(),
            kind: "button".into(),
            number: 12,
        },
        DeviceRef {
            label: "Script mine".into(),
            device: RIGHT_ID.into(),
            kind: "button".into(),
            number: 3,
        },
    ];
    let path = write(&dir, "sw1.xml", PROFILE_IN);
    let plan = rig.swapper().plan_swap(
        &stick(LEFT),
        &stick(RIGHT),
        &["bindings".to_owned()],
        &[path],
    );
    // Left's Button 12 isn't on Right; Right's Button 3 is on Left: listed once, only the first.
    let refs: Vec<&String> = plan
        .warnings
        .iter()
        .filter(|w| w.contains(" refers to "))
        .collect();
    assert_eq!(
        refs,
        vec!["Condition in sw1 refers to Left stick Button 12; Right stick has no Button 12. The reference moves with the swap and isn't changed: check it."]
    );
}

#[test]
fn the_same_module_file_for_both_is_left_alone() {
    let dir = Dir::new();
    let lib = library(&dir, &[]);
    let rig = Rig::new(&lib, &dir);
    let same = |_: &str| -> String { String::new() };
    let _ = same;
    // One name for both sticks: one module file.
    rig.store.put("Left stick", LEFT_IN);
    let before = rig.store.read("Left stick");
    let r = rig.swapper().swap(
        &("Left stick".to_owned(), LEFT_ID.to_owned()),
        &("Left stick".to_owned(), RIGHT_ID.to_owned()),
        &["setup".to_owned()],
        &[],
    );
    assert!(r.ok, "{}", r.error);
    assert_eq!(rig.store.read("Left stick"), before);
    assert_eq!(*lock(&rig.store.writes), 0);
}

#[test]
fn normal_ref_and_the_picture_refs_follow_store() {
    assert_eq!(normal_ref("pictures/a.png"), "pictures/a.png");
    assert_eq!(normal_ref("old\\b.png"), "pictures/b.png");
    assert_eq!(normal_ref("file:///x/y.png"), "file:///x/y.png");
    assert_eq!(normal_ref("C:\\x\\y.png"), "C:\\x\\y.png");
    assert_eq!(normal_ref("  "), "");
    let doc: Map<String, Value> = serde_json::from_str(
        r#"{"nodes":[{"shape":"image","src":" pictures/a.png "},{"kind":"image","src":"pictures/b.png"},{"kind":"draw","src":"x"},{"group":[{"shape":"image","src":"pictures/a.png"}]}]}"#,
    )
    .unwrap();
    assert_eq!(named_refs(&doc), vec!["pictures/a.png", "pictures/b.png"]);
    let mut v = Value::Object(doc);
    rewrite_refs(
        &mut v,
        &BTreeMap::from([("pictures/a.png".to_owned(), "pictures/a_2.png".to_owned())]),
    );
    assert!(v.to_string().contains("pictures/a_2.png"));
    assert!(v.to_string().contains("pictures/b.png"));
}
