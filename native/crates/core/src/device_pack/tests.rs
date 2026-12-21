// SPDX-License-Identifier: GPL-3.0-only

//! Mirrors `test/unit/test_device_pack_import.py` (a ticked mode replaces the device's
//! wires, other devices keep theirs, a failed picture puts everything back, the notes),
//! `test_library_pack_robust.py` (a pack read refuses what it can't read) and
//! `test_device_zip.py` (`read_gmap`'s refusals), and compares the module files and
//! the profile Python writes for the same import (`testdata/imp*`, made by
//! `test/golden_files/make_pack_import_expected.py`).

use std::fs;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use base64::Engine;

use super::*;
use crate::library_copy::{Choices, Onto, PackPort};
use crate::profile_model::Controls;
use crate::profile_model::LoadContext;
use crate::stores::PackMembers;

const RIGHT: &str = "{12345678-1234-1234-1234-1234567890AB}";
const THIRD: &str = "{22222222-2222-2222-2222-222222222222}";
const VJOY: &str = "{33333333-3333-3333-3333-333333333333}";

fn lock<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// A scratch folder, removed on drop.
pub(super) struct Dir(pub(super) PathBuf);

impl Dir {
    pub(super) fn new() -> Dir {
        static NEXT: AtomicU64 = AtomicU64::new(0);
        let path = std::env::temp_dir().join(format!(
            "gremlin-device-pack-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir_all(&path).unwrap();
        Dir(path)
    }
}

impl Drop for Dir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// The module store over a folder, with the failures a test asks for.
pub(super) struct FakeStore {
    root: PathBuf,
    /// What `damage_of` says of a file that is not JSON.
    pub(super) damage_text: String,
    live: Vec<LiveDevice>,
    known: Vec<KnownDevice>,
    /// The whole control lists of sticks that aren't plugged in (the owner's `complete` ones).
    pub(super) unplugged: Vec<(String, Controls)>,
    kinds: HashMap<String, String>,
    fail_replace: Mutex<Vec<String>>,
    pub(super) fail_pictures: Mutex<Vec<String>>,
    history: Mutex<Vec<String>>,
}

impl FakeStore {
    pub(super) fn new(root: &Path) -> FakeStore {
        let live = |guid: &str, b, axes: &[i64], h, virt, vjoy| LiveDevice {
            guid: guid.to_owned(),
            button_count: b,
            hat_count: h,
            axis_count: axes.len() as i64,
            axis_indices: axes.to_vec(),
            is_virtual: virt,
            vjoy_id: vjoy,
        };
        let known = |name: &str, guid: &str| KnownDevice {
            name: name.to_owned(),
            guid: guid.to_owned(),
            connected: true,
        };
        FakeStore {
            root: root.to_path_buf(),
            damage_text: "not valid JSON".into(),
            live: vec![
                live(RIGHT, 4, &[1, 2], 1, false, 0),
                live(THIRD, 8, &[1, 2, 3], 1, false, 0),
                live(VJOY, 3, &[1], 0, true, 2),
            ],
            known: vec![known("Right stick", RIGHT), known("Third stick", THIRD)],
            unplugged: Vec::new(),
            kinds: HashMap::new(),
            fail_replace: Mutex::new(Vec::new()),
            fail_pictures: Mutex::new(Vec::new()),
            history: Mutex::new(Vec::new()),
        }
    }

    fn rel(&self, path: &Path) -> String {
        path.strip_prefix(&self.root)
            .unwrap_or(path)
            .to_string_lossy()
            .replace('\\', "/")
    }
}

impl PackStore for FakeStore {
    fn match_known_device(&self, name: &str, guid: &str) -> Option<KnownDevice> {
        let key = guid_key(guid);
        if !key.is_empty() {
            return self
                .known
                .iter()
                .find(|k| guid_key(&k.guid) == key)
                .cloned();
        }
        self.known
            .iter()
            .find(|k| collapse(&k.name).to_lowercase() == collapse(name).to_lowercase())
            .cloned()
    }
    fn live_devices(&self) -> Vec<LiveDevice> {
        self.live.clone()
    }
    fn unplugged_limits(&self, guid: &str) -> Option<Controls> {
        self.unplugged
            .iter()
            .find(|(g, _)| guid_key(g) == guid_key(guid))
            .map(|(_, c)| c.clone())
    }
    fn module_file(&self, name: &str, guid: &str) -> PathBuf {
        if guid.trim().is_empty() {
            return self
                .root
                .join(self.folder_name_for(name))
                .join("module.json");
        }
        self.device_dir(name, guid).join("module.json")
    }
    fn ensure_device_dir(&self, name: &str, guid: &str) -> io::Result<PathBuf> {
        let dir = if guid.trim().is_empty() {
            self.root.join(self.folder_name_for(name))
        } else {
            self.device_dir(name, guid)
        };
        fs::create_dir_all(&dir)?;
        Ok(dir)
    }
    fn damage_of(&self, path: &Path) -> String {
        match fs::read_to_string(path) {
            Ok(text) if serde_json::from_str::<Value>(&text).is_err() => self.damage_text.clone(),
            _ => String::new(),
        }
    }
    fn replace(&self, path: &Path, data: &[u8], who: &str, force: bool) -> io::Result<()> {
        let rel = self.rel(path);
        if lock(&self.fail_replace)
            .iter()
            .any(|f| rel.contains(f.as_str()))
            && !force
        {
            return Err(io::Error::other("disk full"));
        }
        fs::create_dir_all(path.parent().unwrap())?;
        fs::write(path, data)?;
        lock(&self.history).push(format!("replace {rel} by {who}"));
        Ok(())
    }
    fn delete_path(&self, path: &Path) -> io::Result<()> {
        lock(&self.history).push(format!("delete {}", self.rel(path)));
        fs::remove_file(path)
    }
    fn put_picture_at(&self, dest: &Path, data: &[u8]) -> io::Result<()> {
        let rel = self.rel(dest);
        if lock(&self.fail_pictures)
            .iter()
            .any(|f| rel.contains(f.as_str()))
        {
            return Err(io::Error::other("no space"));
        }
        fs::create_dir_all(dest.parent().unwrap())?;
        fs::write(dest, data)
    }
    fn archive_stamp(&self) -> String {
        "2026-01-JAN_00_00_00".into()
    }
    fn folder_name_for(&self, shown: &str) -> String {
        collapse(shown)
            .chars()
            .map(|c| if "\\/:*?\"<>|".contains(c) { '_' } else { c })
            .collect()
    }
    fn device_kind(&self, guid: &str, _name: &str) -> String {
        self.kinds.get(guid).cloned().unwrap_or_default()
    }
    fn photo_key_matches(&self, _data: &[u8], _doc: &Doc, _base: &Path) -> bool {
        false
    }
    fn write_device_photo(&self, _base: &Path, _data: &[u8]) -> io::Result<()> {
        Ok(())
    }
    fn known_devices(&self) -> Vec<KnownDevice> {
        self.known.clone()
    }
    fn makes_device_photo(&self, doc: &Doc) -> bool {
        doc.get("direction").and_then(Value::as_str) != Some("dest")
    }
    fn stage_images(&self, files: &Pictures) -> HashMap<String, String> {
        files
            .keys()
            .map(|n| (n.clone(), format!("file:///stage/{n}")))
            .collect()
    }
    fn id_key(&self, name: &str, guid: &str) -> String {
        let plain = guid.to_uppercase().replace(['{', '}', '-'], "");
        if !plain.is_empty() {
            return plain;
        }
        let mut slug = String::new();
        for c in name.trim().to_lowercase().chars() {
            if c.is_alphanumeric() {
                slug.push(c);
            } else if !slug.is_empty() && !slug.ends_with('_') {
                slug.push('_');
            }
        }
        format!("name:{}", slug.trim_matches('_'))
    }
    fn dir_of_id(&self, key: &str) -> Option<PathBuf> {
        let want = key.to_lowercase();
        fs::read_dir(&self.root).ok()?.flatten().find_map(|e| {
            let text = fs::read_to_string(e.path().join("device.json")).ok()?;
            let doc: Value = serde_json::from_str(&text).ok()?;
            (doc.get("id")?.as_str()?.to_lowercase() == want).then(|| e.path())
        })
    }
    fn device_dir(&self, name: &str, guid: &str) -> PathBuf {
        let key = self.id_key(name, guid);
        self.dir_of_id(&key)
            .unwrap_or_else(|| self.root.join(self.folder_name_for(name)))
    }
    fn shown_name_of(&self, name: &str, _guid: &str) -> String {
        collapse(name)
    }
    fn existing_device_folder(&self, name: &str, guid: &str, key: &str) -> Option<PathBuf> {
        if !guid.trim().is_empty() {
            self.dir_of_id(key)
        } else {
            Some(self.device_dir(name, guid))
        }
    }
    fn new_device_folder(
        &self,
        name: &str,
        guid: &str,
        key: &str,
        existing: Option<&Path>,
    ) -> io::Result<(PathBuf, Option<PathBuf>)> {
        if let Some(found) = existing.filter(|p| p.is_dir()) {
            return Ok((found.to_path_buf(), None));
        }
        let write_id = |base: &Path| -> io::Result<()> {
            let text = format!(
                "{{
  \"format\": 1,
  \"id\": {},
  \"name\": {}
}}
",
                Value::from(key),
                Value::from(name)
            );
            fs::write(base.join("device.json"), text)
        };
        if guid.trim().is_empty() {
            let base = existing.map_or_else(
                || self.root.join(self.folder_name_for(name)),
                Path::to_path_buf,
            );
            fs::create_dir_all(&base)?;
            write_id(&base)?;
            return Ok((base.clone(), Some(base)));
        }
        let plain = self.folder_name_for(name);
        let mut found = plain.clone();
        let mut number = 1;
        while self.root.join(&found).is_dir() {
            number += 1;
            found = format!("{plain} ({number})");
        }
        let base = self.root.join(found);
        fs::create_dir_all(&base)?;
        write_id(&base)?;
        Ok((base.clone(), Some(base)))
    }
    fn write_file(&self, path: &Path, data: &[u8]) -> io::Result<()> {
        fs::create_dir_all(path.parent().unwrap())?;
        fs::write(path, data)
    }
    fn dirs_changed(&self) {}
}

/// A Logical Device with a few inputs, and a log of what was made.
#[derive(Default)]
struct FakeWorld {
    have: Vec<(String, i64)>,
    made: Mutex<Vec<(String, i64, Option<String>)>>,
    deleted: Mutex<Vec<i64>>,
    vjoy_problem: (String, String),
    vjoy_absent: Vec<i64>,
    xbox_problem: (String, String),
}

impl PackWorld for FakeWorld {
    fn logical_by_uid(&self, _uid: &str) -> bool {
        false
    }
    fn logical_exists(&self, kind: InputType, number: i64) -> bool {
        self.have
            .iter()
            .any(|(k, n)| k == kind.name() && *n == number)
    }
    fn logical_create(
        &self,
        kind: InputType,
        number: i64,
        uid: Option<&str>,
    ) -> Result<(String, i64), String> {
        lock(&self.made).push((kind.name().to_owned(), number, uid.map(str::to_owned)));
        Ok((format!("uid-{number}"), number))
    }
    fn logical_remove(&self, _uid: &str) {}
    fn logical_save(&self) -> Result<(), String> {
        Ok(())
    }
    fn osc_resolve(
        &self,
        _uid: Option<&str>,
        _kind: InputType,
        _number: i64,
    ) -> (Option<OscIdent>, Option<String>) {
        (None, None)
    }
    fn osc_create(&self, _row: &Doc) -> Option<String> {
        None
    }
    fn osc_save(&self) -> Result<(), String> {
        Ok(())
    }
    fn logical_ident_of_uid(&self, uid: &str) -> Option<(InputType, i64)> {
        let number: i64 = uid.strip_prefix("uid-")?.parse().ok()?;
        if lock(&self.deleted).contains(&number) {
            return None;
        }
        let made = lock(&self.made);
        let (kind, _, _) = made.iter().find(|(_, n, _)| *n == number)?;
        Some((InputType::from_name(kind).ok()?, number))
    }
    fn logical_delete(&self, _kind: InputType, number: i64) {
        lock(&self.deleted).push(number);
    }
    fn osc_row_of_uid(&self, _uid: &str) -> Option<(OscIdent, String)> {
        None
    }
    fn osc_delete(&self, _uid: &str) {}
    fn osc_targets(&self) -> Vec<Doc> {
        Vec::new()
    }
    fn osc_target_add(&self, _: &Doc) -> Result<(), String> {
        Err("no".into())
    }
    fn osc_target_remove(&self, _: &str) {}
    fn vjoy_driver_problem(&self) -> (String, String) {
        self.vjoy_problem.clone()
    }
    fn vjoy_exists(&self, number: i64) -> bool {
        !self.vjoy_absent.contains(&number)
    }
    fn xbox_driver_problem(&self) -> (String, String) {
        self.xbox_problem.clone()
    }
    fn key_label(&self, ident: &str) -> String {
        format!("Key {ident}")
    }
}

fn counter() -> (Arc<AtomicU64>, impl Fn() -> String + Clone) {
    let n = Arc::new(AtomicU64::new(0));
    let c = Arc::clone(&n);
    (n, move || {
        format!(
            "00000000-0000-4000-8000-{:012}",
            c.fetch_add(1, Ordering::Relaxed) + 1
        )
    })
}

fn load_profile(text: &[u8], ids: impl Fn() -> String + Send + 'static) -> ProfileModel {
    let text = String::from_utf8_lossy(text);
    let mut model = ProfileModel::load(
        text.trim_start_matches('\u{feff}'),
        None,
        &LoadContext::default(),
    )
    .unwrap();
    model.set_id_source(ids);
    model
}

fn saved_bytes(model: &mut ProfileModel) -> Vec<u8> {
    let out = Mutex::new(Vec::new());
    model
        .save(
            Path::new("target.xml"),
            |_| None,
            |_, bytes| {
                *lock(&out) = bytes.to_vec();
                Ok(())
            },
        )
        .unwrap();
    let bytes = lock(&out).clone();
    bytes
}

fn same_text(name: &str, got: &[u8], want: &[u8]) {
    if got == want {
        return;
    }
    let (got, want) = (String::from_utf8_lossy(got), String::from_utf8_lossy(want));
    let at = got
        .lines()
        .zip(want.lines())
        .position(|(a, b)| a != b)
        .unwrap_or_else(|| got.lines().count().min(want.lines().count()));
    panic!(
        "{name}: line {} differs\n got: {:?}\nwant: {:?}",
        at + 1,
        got.lines().nth(at),
        want.lines().nth(at)
    );
}

fn tree_files(root: &Path) -> BTreeMap<String, Vec<u8>> {
    fn walk(dir: &Path, root: &Path, out: &mut BTreeMap<String, Vec<u8>>) {
        for entry in fs::read_dir(dir).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                walk(&path, root, out);
            } else if path.file_name().is_some_and(|n| n != "device.json") {
                let rel = path
                    .strip_prefix(root)
                    .unwrap()
                    .to_string_lossy()
                    .replace('\\', "/");
                out.insert(rel, fs::read(&path).unwrap());
            }
        }
    }
    let mut out = BTreeMap::new();
    walk(root, root, &mut out);
    out
}

fn b64(map: &Value) -> BTreeMap<String, Vec<u8>> {
    map.as_object()
        .unwrap()
        .iter()
        .map(|(k, v)| {
            (
                k.clone(),
                base64::engine::general_purpose::STANDARD
                    .decode(v.as_str().unwrap())
                    .unwrap(),
            )
        })
        .collect()
}

fn strings(v: &Value) -> Vec<String> {
    v.as_array()
        .unwrap()
        .iter()
        .map(|s| s.as_str().unwrap().to_owned())
        .collect()
}

struct Golden {
    name: &'static str,
    pack: &'static [u8],
    input: &'static [u8],
    profile: &'static [u8],
    json: &'static str,
}

macro_rules! golden {
    ($n:literal) => {
        Golden {
            name: $n,
            pack: include_bytes!(concat!("testdata/", $n, "_pack.gmap")),
            input: include_bytes!(concat!("testdata/", $n, "_in.xml")),
            profile: include_bytes!(concat!("testdata/", $n, "_profile.xml")),
            json: include_str!(concat!("testdata/", $n, ".json")),
        }
    };
}

/// Runs one generator scenario and compares everything Python wrote.
fn run_golden(
    g: &Golden,
    target: &str,
    guid: &str,
    items: &[&str],
    fresh: bool,
    outputs: &[(&str, &str)],
) {
    let want: Value = serde_json::from_str(g.json).unwrap();
    let dir = Dir::new();
    for (rel, bytes) in b64(&want["files_before"]) {
        let path = dir.0.join(&rel);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, bytes).unwrap();
    }
    let store = FakeStore::new(&dir.0);
    let (_n, next) = counter();
    let mut profile = load_profile(g.input, next.clone());
    let importer = PackImport {
        store: &store,
        world: &NoWorld,
        new_id: &next,
        places: Places::default(),
    };
    // item_ids, device_limits and plan_wires agree with Python on the same pack.
    let loaded = read_zip(g.pack).unwrap();
    let ids = item_ids(&loaded).unwrap();
    assert_eq!(
        ids.input,
        strings(&want["ids"]["input"]),
        "{}: item ids",
        g.name
    );
    assert_eq!(ids.modes, strings(&want["ids"]["modes"]));
    let limits = device_limits(&store.live, guid);
    match want["limits"].as_object() {
        None => assert!(limits.is_none()),
        Some(o) => {
            let limits = limits.unwrap();
            for (kind, nums) in o {
                let mut got: Vec<i64> = limits[kind].iter().copied().collect();
                got.sort_unstable();
                let have: Vec<i64> = nums
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|n| n.as_i64().unwrap())
                    .collect();
                assert_eq!(got, have, "{}: limits {kind}", g.name);
            }
        }
    }
    let chosen: HashSet<String> = items
        .iter()
        .filter(|i| i.starts_with("wire:"))
        .map(|i| (*i).to_owned())
        .collect();
    let plan = importer.plan_wires(&loaded, &chosen, device_limits(&store.live, guid).as_ref());
    let p = &want["plan"];
    assert_eq!(plan.modes, strings(&p["modes"]), "{}: plan modes", g.name);
    assert_eq!(plan.left_out, strings(&p["leftOut"]));
    for (mode, count) in p["counts"].as_object().unwrap() {
        assert_eq!(
            plan.count(mode),
            count.as_i64().unwrap(),
            "{}: count {mode}",
            g.name
        );
    }
    assert_eq!(plan.inputs.len() as u64, p["inputs"].as_u64().unwrap());
    assert_eq!(plan.actions.len() as u64, p["actions"].as_u64().unwrap());
    let selection = Selection {
        items: items.iter().map(|s| (*s).to_owned()).collect(),
        outputs: outputs
            .iter()
            .map(|(a, b)| ((*a).to_owned(), (*b).to_owned()))
            .collect(),
        ..Selection::default()
    };
    let out = importer.apply_zip(g.pack, target, &selection, Some(&mut profile), fresh, guid);
    let ans = &want["answer"];
    assert_eq!(
        out.ok,
        ans["ok"].as_bool().unwrap(),
        "{}: {}",
        g.name,
        out.error
    );
    assert_eq!(
        out.report,
        ans["report"].as_str().unwrap(),
        "{}: report",
        g.name
    );
    assert_eq!(out.device, ans["device"].as_str().unwrap());
    let got = tree_files(&dir.0);
    let wanted = b64(&want["files_after"]);
    assert_eq!(
        got.keys().collect::<Vec<_>>(),
        wanted.keys().collect::<Vec<_>>(),
        "{}: files",
        g.name
    );
    for (rel, bytes) in &wanted {
        same_text(&format!("{} {rel}", g.name), &got[rel], bytes);
    }
    same_text(
        &format!("{} profile", g.name),
        &saved_bytes(&mut profile),
        g.profile,
    );
}

#[test]
fn golden_every_piece_onto_a_stick_with_a_file() {
    // Python: apply_zip of imp1 (limits cut Button 5 and Axis 3, Combat is made, the
    // other device's actions keep their ids).
    run_golden(
        &golden!("imp1"),
        "Right stick",
        RIGHT,
        &[
            "in.checks",
            "in.names",
            "in.calibration",
            "in.view",
            "in.groups",
            "in.layout",
            "in.mapview",
            "in.print",
            "in.image",
            "pic:map.png",
            "pic:bg.png",
            "wire:Default",
            "wire:Combat",
        ],
        false,
        &[],
    );
}

#[test]
fn golden_fresh_module_file_and_one_mode() {
    run_golden(
        &golden!("imp2"),
        "Third stick",
        THIRD,
        &["in.checks", "in.names", "wire:Default"],
        true,
        &[],
    );
}

#[test]
fn golden_output_module_put_on_another_vjoy() {
    // Wires to vJoy 1 follow the output put on vJoy 2 (test_wires_follow_the_output...).
    run_golden(
        &golden!("imp3"),
        "Right stick",
        RIGHT,
        &["in.checks", "out:vJoy 1.checks", "wire:Default"],
        false,
        &[("vJoy 1", "vJoy 2")],
    );
}

// ---- reading a pack (test_device_zip.py, test_library_pack_robust.py) -------------

fn pack_bytes(members: &[(&str, &str)]) -> Vec<u8> {
    PackMembers {
        members: members
            .iter()
            .map(|(n, d)| ((*n).to_owned(), d.as_bytes().to_vec()))
            .collect(),
    }
    .write()
    .unwrap()
}

const LABEL: &str = r#"{"format":"gremlin-device","version":1,"device":"Left stick","deviceName":"Left stick","id":"97B77B4007D811F08028444553540000","parts":["folder","bindings"]}"#;

#[test]
fn a_file_that_is_not_a_pack_is_refused() {
    assert_eq!(
        read_zip(b"not a zip").unwrap_err(),
        "This isn't a device file."
    );
    assert_eq!(
        read_zip(&pack_bytes(&[("x.txt", "1")])).unwrap_err(),
        "This isn't a device file."
    );
    assert_eq!(
        read_zip(&pack_bytes(&[("gmap.json", "{\"format\":\"other\"}")])).unwrap_err(),
        "This isn't a device file."
    );
    assert_eq!(
        read_zip(&pack_bytes(&[("gmap.json", LABEL)])).unwrap_err(),
        "This file can't be read. Check that it's the right file and try again."
    );
    let newer = LABEL.replace("\"version\":1", "\"version\":9,\"app\":\"2.0\"");
    assert_eq!(
        read_zip(&pack_bytes(&[("gmap.json", &newer), ("module.json", "{}")])).unwrap_err(),
        "This file was made by a newer Gremlin-Platforms (version 2.0). Update the program to import it."
    );
}

#[test]
fn bad_wires_are_named_with_their_path() {
    let bad = pack_bytes(&[
        ("gmap.json", LABEL),
        ("module.json", "{}"),
        (
            "bindings/wires.json",
            r#"{"modes":[{"name":"A","inputs":["<x"]}]}"#,
        ),
    ]);
    assert_eq!(
        read_zip(&bad).unwrap_err(),
        "This file can't be read. Check that it's the right file and try again."
    );
    assert_eq!(
        wires_problem(&serde_json::json!({"modes": 3})),
        "Its wires.json has modes that aren't a list."
    );
    assert_eq!(
        wires_problem(&serde_json::json!({"tree": {"A": 1}})),
        "Its wires.json has a mode tree that isn't a document."
    );
    assert_eq!(
        wires_problem(&serde_json::json!([])),
        "Its wires.json isn't a document."
    );
    assert_eq!(
        wires_problem(&serde_json::json!({"osc": {}})),
        "Its wires.json has OSC rows that aren't a list."
    );
    assert_eq!(
        wires_problem(&serde_json::json!({"modes": [{"name": "A"}], "actions": []})),
        ""
    );
}

#[test]
fn a_damaged_module_file_still_brings_its_bindings() {
    // 10 S20a: the module part is never read as a document.
    let label = LABEL.replace("\"parts\"", "\"damaged\":\"cut off\",\"parts\"");
    let loaded = read_zip(&pack_bytes(&[
        ("gmap.json", &label),
        ("module.json", "{ not json"),
        (
            "bindings/wires.json",
            r#"{"modes":[{"name":"Default","inputs":[]}]}"#,
        ),
    ]))
    .unwrap();
    assert_eq!(loaded.doc["damaged"]["reason"], "cut off");
    assert_eq!(loaded.doc["device"], "Left stick");
    assert_eq!(
        loaded.doc["pack"]["exportedGuid"],
        "{97B77B40-07D8-11F0-8028-444553540000}"
    );
    assert_eq!(loaded.doc["pack"]["exportedName"], "Left stick");
}

#[test]
fn the_label_and_pictures_come_by_plain_name() {
    let module = r#"{"device":"Left stick","nodes":[{"kind":"image","src":"pictures/a.png"},{"kind":"btn","hwId":1}],"deviceImage":"pictures/d.png"}"#;
    let label = LABEL.replace("\"parts\"", "\"madeBy\":\" Sam   S \",\"note\":\" hi \",\"exportedAt\":\"2026-01-02T03:04:05\",\"app\":\"1.2\",\"parts\"");
    let out = r#"{"device":"vJoy 1","direction":"dest","nodes":[{"kind":"image","src":"pictures/o.png"}]}"#;
    let loaded = read_zip(&pack_bytes(&[
        ("gmap.json", &label),
        ("module.json", module),
        ("pictures/a.png", "A"),
        ("pictures/d.png", "D"),
        ("bindings/outputs/vJoy 1.json", out),
        ("bindings/outputs/vJoy 1/pictures/o.png", "O"),
        ("bindings/outputs/ghost/pictures/g.png", "G"),
    ]))
    .unwrap();
    assert_eq!(loaded.doc["nodes"][0]["src"], "a.png");
    assert_eq!(loaded.doc["deviceImage"], "d.png");
    let pack = &loaded.doc["pack"];
    assert_eq!(pack["author"], "Sam S");
    assert_eq!(pack["note"], "hi");
    assert_eq!(pack["exportedOn"], "2026-01-02");
    assert_eq!(pack["program"], "1.2");
    assert_eq!(pack["format"], 1);
    assert_eq!(loaded.outputs.len(), 1);
    assert_eq!(loaded.outputs[0]["nodes"][0]["src"], "o.png");
    assert_eq!(loaded.outputs[0]["pack"]["slug"], "vJoy 1");
    let files: Vec<&String> = loaded.files.keys().collect();
    assert_eq!(files, ["a.png", "d.png", "o.png"]);
}

#[test]
fn a_newer_pack_label_is_refused() {
    // test_a_newer_pack_is_refused.
    let doc = serde_json::json!({"pack": {"format": 3, "program": "9.0"}});
    assert_eq!(
        too_new(doc.as_object().unwrap()),
        "This file was made by a newer Gremlin-Platforms (version 9.0). Update the program to import it."
    );
    let doc = serde_json::json!({"pack": {"format": 3}});
    assert_eq!(
        too_new(doc.as_object().unwrap()),
        "This file was made by a newer Gremlin-Platforms. Update the program to import it."
    );
    assert_eq!(
        too_new(
            serde_json::json!({"pack": {"format": 2}})
                .as_object()
                .unwrap()
        ),
        ""
    );
    assert_eq!(too_new(&Doc::new()), "");
}

// ---- small pieces -----------------------------------------------------------------

#[test]
fn module_text_is_python_json() {
    let doc = serde_json::json!({"a": "é𝄞", "b": [1, 2]});
    assert_eq!(
        module_text(doc.as_object().unwrap()),
        "{\n  \"a\": \"\\u00e9\\ud834\\udd1e\",\n  \"b\": [\n    1,\n    2\n  ]\n}\n"
    );
}

#[test]
fn picture_names_and_refs() {
    assert_eq!(normal_ref(" pictures\\a.png "), "pictures/a.png");
    assert_eq!(normal_ref("qml/maps/b.png"), "pictures/b.png");
    assert_eq!(normal_ref("file:///x/c.png"), "file:///x/c.png");
    assert_eq!(normal_ref("C:\\x\\c.png"), "C:\\x\\c.png");
    assert_eq!(normal_ref(""), "");
    assert_eq!(gmap_ref("pictures\\a.png"), "a.png");
    assert_eq!(gmap_ref("other/a.png"), "other/a.png");
    assert_eq!(safe_picture_name("my pic!.PNG", "x.jpg"), "my_pic_.PNG");
    assert_eq!(safe_picture_name("..hidden", "x.jpg"), "hidden.jpg");
    assert_eq!(safe_picture_name("", "fallback.png"), "fallback.png");
    assert_eq!(safe_picture_name("a.txt", "x.jpg"), "a.txt.jpg");
}

#[test]
fn action_ids_are_swapped_whatever_their_case() {
    let moves = vec![(
        "aaaaaaaa-0000-4000-8000-000000000001".to_owned(),
        "NEW".to_owned(),
    )];
    let blocks = vec![
        "<a id=\"AAAAAAAA-0000-4000-8000-000000000001\"/>".to_owned(),
        "<b>aaaaaaaa-0000-4000-8000-000000000002</b>".to_owned(),
    ];
    assert_eq!(
        swap_ids(&blocks, &moves),
        [
            "<a id=\"NEW\"/>",
            "<b>aaaaaaaa-0000-4000-8000-000000000002</b>"
        ]
    );
}

#[test]
fn vjoy_names_and_moves() {
    assert_eq!(vjoy_number(" VJoy 2 "), 2);
    assert_eq!(vjoy_number("vJoy"), 0);
    assert_eq!(vjoy_number("vJoy 2b"), 0);
    let output = serde_json::json!({"device": "vJoy 1", "pack": {"slug": "vJoy 1", "exportedName": "vJoy 1"}});
    let targets = BTreeMap::from([("vJoy 1".to_owned(), "vJoy 3".to_owned())]);
    let moves = vjoy_moves(&[output.as_object().unwrap().clone()], &targets, &|n| {
        n.to_owned()
    });
    assert_eq!(moves, BTreeMap::from([(1, 3)]));
    let xml = vec![
        "<action id=\"x\" type=\"map-to-vjoy\"><property type=\"int\"><name>vjoy-device-id</name><value>1</value></property></action>"
            .to_owned(),
    ];
    let moves = RefMoves {
        vjoys: moves,
        ..RefMoves::default()
    };
    let out = moved_blocks(&xml, &moves);
    assert!(out[0].contains("<value>3</value>"), "{}", out[0]);
}

#[test]
fn device_limits_use_the_axis_map_or_the_count() {
    let mut dev = LiveDevice {
        guid: "{AB}".into(),
        button_count: 2,
        hat_count: 1,
        axis_count: 3,
        axis_indices: vec![1, 0, 5],
        ..LiveDevice::default()
    };
    // An axis map with a 0 (unknown) falls back to 1..=count.
    let l = device_limits(std::slice::from_ref(&dev), "{ab}").unwrap();
    assert_eq!(l["axis"], HashSet::from([1, 2, 3]));
    assert_eq!(l["button"], HashSet::from([1, 2]));
    assert_eq!(l["hat"], HashSet::from([1]));
    dev.axis_indices = vec![1, 4, 5];
    let l = device_limits(std::slice::from_ref(&dev), " {AB} ").unwrap();
    assert_eq!(l["axis"], HashSet::from([1, 4, 5]));
    assert!(device_limits(std::slice::from_ref(&dev), "").is_none());
    assert!(device_limits(std::slice::from_ref(&dev), "{other}").is_none());
}

/// D-OFFLINE-EDIT: a stick that isn't plugged in has the owner's whole stored list as its
/// limits (so the "doesn't have these controls" note also comes for it); a plugged-in stick
/// keeps its live list; a stick with no whole list has none (no note). On the old code the live
/// list alone answered, so an unplugged stick always had no limits.
#[test]
fn the_target_limits_of_an_unplugged_stick_are_its_whole_stored_list() {
    let dir = Dir::new();
    let mut store = FakeStore::new(&dir.0);
    let away = "{44444444-4444-4444-4444-444444444444}";
    let stored = Controls::from([
        ("button".to_owned(), HashSet::from([1, 2, 3])),
        ("axis".to_owned(), HashSet::from([1, 7])),
        ("hat".to_owned(), HashSet::from([1])),
    ]);
    store.unplugged.push((away.to_owned(), stored.clone()));
    let imp = PackImport::new(&store, &NoWorld);
    assert_eq!(imp.target_limits(away), Some(stored.clone()));
    assert_eq!(
        imp.target_limits(&away.to_lowercase().replace(['{', '}'], "")),
        Some(stored)
    );
    assert!(imp
        .target_limits("{55555555-5555-5555-5555-555555555555}")
        .is_none());
    // Plugged in: the live list, unchanged.
    assert_eq!(
        imp.target_limits(RIGHT).unwrap()["button"],
        HashSet::from([1, 2, 3, 4])
    );
    assert_eq!(
        PackPort::device_limits(&imp, away).unwrap()["axis"],
        HashSet::from([1, 7])
    );
}

/// Gripe 37: the copy preview said "What X has isn't known" for a plugged-in stick, because the
/// live list's id has dashes and braces and the Library's has neither (only case and spaces
/// were ignored).
#[test]
fn device_limits_find_the_stick_whatever_the_id_is_spelled_like() {
    let dev = LiveDevice {
        guid: "{ABCD1234-0000-1111-2222-333344445555}".into(),
        button_count: 2,
        axis_count: 1,
        axis_indices: vec![1],
        ..LiveDevice::default()
    };
    for spelled in [
        "ABCD1234000011112222333344445555",
        "abcd1234-0000-1111-2222-333344445555",
    ] {
        assert!(
            device_limits(std::slice::from_ref(&dev), spelled).is_some(),
            "{spelled}"
        );
    }
}

// ---- apply_zip's refusals and failures (test_device_pack_import.py) ---------------

const WIRE_ACTION: &str = "<action id=\"11111111-1111-4111-8111-111111111111\" type=\"root\"><property type=\"string\"><name>action-label</name><value>root</value></property><action-id>22222222-2222-4222-8222-222222222222</action-id></action>";
const WIRE_CHILD: &str = "<action id=\"22222222-2222-4222-8222-222222222222\" type=\"map-to-vjoy\"><property type=\"int\"><name>vjoy-device-id</name><value>2</value></property></action>";

fn input_block(kind: &str, number: i64, mode: &str, device: &str) -> String {
    format!(
        "<input><device-id>{device}</device-id><input-type>{kind}</input-type><mode>{mode}</mode><input-id>{number}</input-id><action-configuration><root-action>11111111-1111-4111-8111-111111111111</root-action><behavior>button</behavior></action-configuration></input>"
    )
}

fn simple_pack(module: &str, wires: &str) -> Vec<u8> {
    pack_bytes(&[
        ("gmap.json", LABEL),
        ("module.json", module),
        ("pictures/pic.png", "PNG"),
        ("bindings/wires.json", wires),
    ])
}

fn simple_wires() -> String {
    let default = serde_json::json!({
        "name": "Default",
        "inputs": [
            input_block("button", 1, "Default", "97b77b40-07d8-11f0-8028-444553540000"),
            input_block("button", 99, "Default", "97b77b40-07d8-11f0-8028-444553540000"),
        ],
    });
    serde_json::json!({
        "modes": [default],
        "actions": [WIRE_ACTION, WIRE_CHILD],
        "tree": {"Default": ""},
    })
    .to_string()
}

const SIMPLE_MODULE: &str = r#"{"kind":"control.hardware","device":"Left stick","claim":{"buttons":[1,2],"axes":[],"hats":[],"keys":[],"friendly":{"button:1":"Fire"}},"nodes":[{"kind":"image","src":"pictures/pic.png"}]}"#;

fn empty_profile() -> ProfileModel {
    ProfileModel::load(
        "<profile version=\"16\"><settings><startup-mode>Last Active</startup-mode><macro-default-delay>0.05</macro-default-delay></settings><devices/><modes><mode>Default</mode></modes><library/><inputs/></profile>",
        None,
        &LoadContext::default(),
    )
    .unwrap_or_else(|e| panic!("{e}"))
}

fn selection(items: &[&str]) -> Selection {
    Selection {
        items: items.iter().map(|s| (*s).to_owned()).collect(),
        ..Selection::default()
    }
}

#[test]
fn the_refusals_say_what_is_wrong() {
    let dir = Dir::new();
    let store = FakeStore::new(&dir.0);
    let world = NoWorld;
    let imp = PackImport::new(&store, &world);
    let pack = simple_pack(SIMPLE_MODULE, &simple_wires());
    let go = |name: &str, items: &[&str], bytes: &[u8]| {
        imp.apply_zip(bytes, name, &selection(items), None, false, "")
    };
    assert_eq!(
        go("", &["in.checks"], &pack).error,
        "Choose the device this file is for."
    );
    assert_eq!(
        go("Right stick", &[], &pack).error,
        "Tick at least one piece to import."
    );
    assert_eq!(
        go("Right stick", &["in.checks"], b"junk").error,
        "This isn't a device file."
    );
    // A stick file onto a vJoy and back (08 S72).
    assert_eq!(
        go("vJoy 1", &["in.checks"], &pack).error,
        "This file is for a stick, so it can't be imported onto a vJoy."
    );
    let dest = SIMPLE_MODULE.replace("\"kind\"", "\"direction\":\"dest\",\"kind\"");
    assert_eq!(
        go("Right stick", &["in.checks"], &simple_pack(&dest, "{}")).error,
        "This file is for a vJoy, so it can't be imported onto a stick."
    );
    // Nothing the ticks name is in the pack.
    assert_eq!(
        go("Right stick", &["wire:Nowhere"], &pack).error,
        "Nothing in the file matches the pieces you ticked. Tick other pieces, then try again."
    );
    // The named device has no name in the file.
    let unnamed = pack_bytes(&[
        ("gmap.json", &LABEL.replace("Left stick", "")),
        ("module.json", "{}"),
    ]);
    assert_eq!(
        go("Right stick", &["in.checks"], &unnamed).error,
        "This file has no device name, so it can't be imported."
    );
}

#[test]
fn an_import_onto_a_damaged_module_file_is_refused() {
    // test_an_import_onto_a_damaged_module_file_is_refused.
    let dir = Dir::new();
    let store = FakeStore::new(&dir.0);
    let path = store.module_file("Right stick", "");
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(&path, "{ half").unwrap();
    let imp = PackImport::new(&store, &NoWorld);
    let out = imp.apply_zip(
        &simple_pack(SIMPLE_MODULE, &simple_wires()),
        "Right stick",
        &selection(&["in.checks", "wire:Default"]),
        None,
        false,
        RIGHT,
    );
    assert!(!out.ok);
    assert_eq!(
        out.error,
        "Nothing was imported because the module file Right stick\\module.json is damaged. \
         To go on, choose Start Fresh on the device's card. The program keeps the damaged file."
    );
    assert_eq!(fs::read_to_string(&path).unwrap(), "{ half");
}

#[test]
fn wires_without_a_profile_are_reported_not_written() {
    let dir = Dir::new();
    let store = FakeStore::new(&dir.0);
    let imp = PackImport::new(&store, &NoWorld);
    let out = imp.apply_zip(
        &simple_pack(SIMPLE_MODULE, &simple_wires()),
        "Right stick",
        &selection(&["wire:Default"]),
        None,
        false,
        RIGHT,
    );
    assert!(!out.ok);
    assert_eq!(out.error, "The actions weren't imported because no profile is open. Open a profile first if you want them.");
    // And with no device id at all.
    let out = imp.apply_zip(
        &simple_pack(SIMPLE_MODULE, &simple_wires()),
        "Nobody",
        &selection(&["wire:Default"]),
        None,
        false,
        "",
    );
    assert_eq!(
        out.error,
        "The actions weren't imported because this device has no device id."
    );
}

#[test]
fn a_ticked_mode_replaces_only_that_devices_wires() {
    // test_other_devices_keep_their_actions, test_a_ticked_mode_is_replaced_and_others_stay.
    let dir = Dir::new();
    let store = FakeStore::new(&dir.0);
    let imp = PackImport::new(&store, &NoWorld);
    let mut profile = empty_profile();
    let mine = "12345678-1234-1234-1234-1234567890ab";
    let other = "11111111-2222-3333-4444-555555555555";
    profile
        .add_inputs(
            other,
            &[input_block("button", 5, "Default", other)],
            &[WIRE_ACTION.into(), WIRE_CHILD.into()],
            false,
        )
        .unwrap();
    profile
        .add_inputs(
            mine,
            &[input_block("button", 3, "Default", mine)],
            &[
                WIRE_ACTION
                    .replace("1111", "3333")
                    .replace("2222-4222-8222-222222222222", "2222-4222-8222-333333333333"),
                WIRE_CHILD.replace("2222-4222-8222-222222222222", "2222-4222-8222-333333333333"),
            ],
            false,
        )
        .unwrap();
    let out = imp.apply_zip(
        &simple_pack(SIMPLE_MODULE, &simple_wires()),
        "Right stick",
        &selection(&["wire:Default"]),
        Some(&mut profile),
        false,
        RIGHT,
    );
    assert!(out.ok, "{}", out.error);
    assert!(out.report.starts_with(
        "Replaced the actions of Right stick in Default. 1 control had actions there before. Save the profile to keep the new ones.\nDefault: 1 action from the file."
    ), "{}", out.report);
    // The stick has 4 buttons: Button 99 is left out; the other device keeps its input.
    assert!(out
        .report
        .contains("Left out actions for controls that Right stick doesn't have: Button 99."));
    let mine_inputs: Vec<i64> = profile
        .inputs()
        .filter(|i| i.device_id == mine)
        .map(|i| i.input_id.parse().unwrap())
        .collect();
    assert_eq!(mine_inputs, [1]);
    assert_eq!(profile.inputs().filter(|i| i.device_id == other).count(), 1);
    assert!(profile
        .document()
        .devices
        .iter()
        .any(|d| d.device_id == mine));
    // The replaced input's action left with it; the pack's came (new ids: the other
    // device holds the same ones).
    let undo = out.wires.unwrap();
    assert_eq!(undo.restore.len(), 1);
    assert_eq!(undo.added.len(), 1);
    assert!(undo.modes.is_empty());
    // Undo Import's wires half puts the replaced input back.
    put_inputs_back(&mut profile, &undo.uid, &undo.restore, &undo.added);
    let back: Vec<i64> = profile
        .inputs()
        .filter(|i| i.device_id == mine)
        .map(|i| i.input_id.parse().unwrap())
        .collect();
    assert_eq!(back, [3]);
}

#[test]
fn modes_are_made_under_their_parent_and_look_alikes_are_matched() {
    // test_modes_keep_their_parent; 04 S40 (capitals and spacing don't count).
    let dir = Dir::new();
    let store = FakeStore::new(&dir.0);
    let imp = PackImport::new(&store, &NoWorld);
    let wires = serde_json::json!({
        "modes": [
            {"name": "test mode", "inputs": [input_block("button", 1, "test mode", "97b77b40-07d8-11f0-8028-444553540000")]},
            {"name": "Landing", "inputs": [input_block("button", 2, "Landing", "97b77b40-07d8-11f0-8028-444553540000")]},
        ],
        "actions": [WIRE_ACTION, WIRE_CHILD],
        "tree": {"test mode": "Default", "Landing": "Gear"},
    })
    .to_string();
    let mut profile = ProfileModel::load(
        "<profile version=\"16\"><settings><startup-mode>Last Active</startup-mode><macro-default-delay>0.05</macro-default-delay></settings><devices/><modes><mode>Default</mode><mode parent=\"Default\">Test Mode</mode></modes><library/><inputs/></profile>",
        None,
        &LoadContext::default(),
    )
    .unwrap();
    let out = imp.apply_zip(
        &simple_pack(SIMPLE_MODULE, &wires),
        "Right stick",
        &selection(&["wire:test mode", "wire:Landing"]),
        Some(&mut profile),
        false,
        RIGHT,
    );
    assert!(out.ok, "{}", out.error);
    // The look-alike took the wires; Landing was made, and "Gear" isn't here, so it went
    // under Default.
    let modes: Vec<(String, i64)> = profile
        .inputs()
        .map(|i| (i.mode.clone(), i.input_id.parse().unwrap()))
        .collect();
    assert_eq!(
        modes,
        [("Test Mode".to_owned(), 1), ("Landing".to_owned(), 2)]
    );
    assert!(out
        .report
        .contains("Gear isn't in this profile, so Landing was added under Default."));
    assert!(out
        .report
        .contains("Added these modes to the profile: Landing."));
    let landing = profile
        .mode_list()
        .iter()
        .find(|m| m.name == "Landing")
        .unwrap();
    assert_eq!(landing.parent.as_deref(), Some("Default"));
    assert_eq!(out.wires.unwrap().modes, ["Landing"]);
}

#[test]
fn a_picture_that_cannot_be_written_puts_everything_back() {
    // test_a_picture_that_cannot_be_written_puts_everything_back: the module file and
    // pictures written before it go back, and the answer says nothing was replaced.
    let dir = Dir::new();
    let store = FakeStore::new(&dir.0);
    let path = store.module_file("Right stick", "");
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(
        &path,
        r#"{"kind":"control.hardware","device":"Right stick","nodes":[]}"#,
    )
    .unwrap();
    let before = tree_files(&dir.0);
    *lock(&store.fail_pictures) = vec!["pic.png".into()];
    let imp = PackImport::new(&store, &NoWorld);
    let out = imp.apply_zip(
        &simple_pack(SIMPLE_MODULE, &simple_wires()),
        "Right stick",
        &selection(&["in.checks", "in.layout", "pic:pic.png"]),
        None,
        false,
        RIGHT,
    );
    assert!(!out.ok);
    assert_eq!(
        out.error,
        "The module file or its images couldn't be written, so nothing was replaced. Check that no other program has them open, then try again."
    );
    assert_eq!(tree_files(&dir.0), before);
}

#[test]
fn a_module_file_that_cannot_be_written_puts_the_pictures_back() {
    let dir = Dir::new();
    let store = FakeStore::new(&dir.0);
    *lock(&store.fail_replace) = vec!["Right stick/module.json".into()];
    let imp = PackImport::new(&store, &NoWorld);
    let out = imp.apply_zip(
        &simple_pack(SIMPLE_MODULE, &simple_wires()),
        "Right stick",
        &selection(&["in.checks", "in.layout", "pic:pic.png"]),
        None,
        false,
        RIGHT,
    );
    assert!(!out.ok);
    assert!(out
        .error
        .starts_with("The module file or its images couldn't be written"));
    // The picture it had written is gone again (History records the removal).
    assert!(!tree_files(&dir.0).contains_key("Right stick/pictures/pic.png"));
    assert!(lock(&store.history).contains(&"delete Right stick/pictures/pic.png".to_owned()));
}

#[test]
fn an_output_that_cannot_be_written_is_reported_and_the_rest_stays() {
    // test_an_output_picture_that_cannot_be_written_is_reported.
    let dir = Dir::new();
    let store = FakeStore::new(&dir.0);
    *lock(&store.fail_replace) = vec!["vJoy 1/module.json".into()];
    let out_doc = r#"{"device":"vJoy 1","direction":"dest","claim":{"buttons":[1],"axes":[],"hats":[]},"nodes":[]}"#;
    let pack = pack_bytes(&[
        ("gmap.json", LABEL),
        ("module.json", SIMPLE_MODULE),
        ("bindings/outputs/vJoy 1.json", out_doc),
    ]);
    let imp = PackImport::new(&store, &NoWorld);
    let out = imp.apply_zip(
        &pack,
        "Right stick",
        &selection(&["in.checks", "out:vJoy 1.checks"]),
        None,
        false,
        RIGHT,
    );
    assert!(out.ok, "{}", out.error);
    assert!(out
        .report
        .contains("The file or images for vJoy 1 couldn't be written, so vJoy 1 wasn't changed."));
    assert!(tree_files(&dir.0).contains_key("Right stick/module.json"));
    assert!(!tree_files(&dir.0).contains_key("vJoy 1/module.json"));
}

#[test]
fn a_damaged_output_module_file_is_left_alone() {
    // test_a_damaged_output_module_file_is_left_alone.
    let dir = Dir::new();
    let store = FakeStore::new(&dir.0);
    let path = store.module_file("vJoy 1", "");
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(&path, "}{").unwrap();
    let out_doc = r#"{"device":"vJoy 1","direction":"dest","claim":{"buttons":[1],"axes":[],"hats":[]},"nodes":[]}"#;
    let pack = pack_bytes(&[
        ("gmap.json", LABEL),
        ("module.json", SIMPLE_MODULE),
        ("bindings/outputs/vJoy 1.json", out_doc),
    ]);
    let imp = PackImport::new(&store, &NoWorld);
    let out = imp.apply_zip(
        &pack,
        "Right stick",
        &selection(&["out:vJoy 1.checks"]),
        None,
        false,
        RIGHT,
    );
    assert!(!out.ok);
    assert!(out.error.contains(
        "vJoy 1 was skipped because its module file vJoy 1\\module.json is damaged. Choose Start Fresh… on its card first."
    ), "{}", out.error);
    assert_eq!(fs::read_to_string(&path).unwrap(), "}{");
}

#[test]
fn missing_logical_inputs_are_named_or_created() {
    // test_missing_logical_inputs_can_be_created (08 S64).
    let logical_child = WIRE_CHILD
        .replace("map-to-vjoy", "map-to-logical-device")
        .replace(
            "<property type=\"int\"><name>vjoy-device-id</name><value>2</value></property>",
            "<property type=\"string\"><name>logical-input-type</name><value>Button</value></property><property type=\"int\"><name>logical-input-id</name><value>7</value></property>",
        );
    let wires = serde_json::json!({
        "modes": [{"name": "Default", "inputs": [input_block("button", 1, "Default", "97b77b40-07d8-11f0-8028-444553540000")]}],
        "actions": [WIRE_ACTION, logical_child],
        "tree": {},
    })
    .to_string();
    let pack = simple_pack(SIMPLE_MODULE, &wires);
    let dir = Dir::new();
    let store = FakeStore::new(&dir.0);
    let world = FakeWorld::default();
    let imp = PackImport::new(&store, &world);
    let loaded = read_zip(&pack).unwrap();
    let plan = imp.plan_wires(&loaded, &HashSet::from(["wire:Default".to_owned()]), None);
    assert_eq!(
        plan.missing_logical,
        [("button".to_owned(), 7, String::new())]
    );
    // Not created: the notes name them.
    let mut profile = empty_profile();
    let out = imp.apply_zip(
        &pack,
        "Right stick",
        &selection(&["wire:Default"]),
        Some(&mut profile),
        false,
        RIGHT,
    );
    assert!(out.ok, "{}", out.error);
    assert!(out.report.contains(
        "These actions send to Logical Device inputs that aren't here yet, so they do nothing until you add those inputs: Button 7."
    ));
    // Created when asked.
    let mut profile = empty_profile();
    let mut sel = selection(&["wire:Default"]);
    sel.create_logical = true;
    let out = imp.apply_zip(&pack, "Right stick", &sel, Some(&mut profile), false, RIGHT);
    assert!(out.ok, "{}", out.error);
    assert!(
        out.report
            .contains("Added to the Logical Device: Button 7."),
        "{}",
        out.report
    );
    assert_eq!(
        lock(&world.made).as_slice(),
        [("button".to_owned(), 7, None)]
    );
    assert_eq!(out.wires.unwrap().logical, ["uid-7"]);
}

// ---- the Library's port -------------------------------------------------------------

#[test]
fn the_library_port_reads_a_pack_file() {
    let dir = Dir::new();
    let store = FakeStore::new(&dir.0);
    let world = NoWorld;
    let imp = PackImport::new(&store, &world);
    let port: &dyn PackPort = &imp;
    let file = dir.0.join("pack.gmap");
    fs::write(&file, simple_pack(SIMPLE_MODULE, &simple_wires())).unwrap();
    let pack = file.to_string_lossy().into_owned();
    assert!(port.readable(&pack).is_ok());
    let ids = port.item_ids(&pack).unwrap();
    assert_eq!(
        ids.input,
        ["in.checks", "in.names", "in.layout", "pic:pic.png"]
    );
    assert_eq!(ids.modes, ["Default"]);
    let checked = port.checked_ids(&pack).unwrap();
    assert_eq!(checked["button"], HashSet::from([1, 2]));
    assert!(checked["axis"].is_empty());
    let limits = port.device_limits(RIGHT).unwrap();
    assert_eq!(limits["button"], HashSet::from([1, 2, 3, 4]));
    let choices = Choices::default();
    let onto = Onto {
        guid: RIGHT,
        choices: &choices,
        keep_links: true,
    };
    let plan = port
        .plan_wires(
            &pack,
            &["wire:Default".to_owned()],
            Some(&limits),
            &onto,
            None,
        )
        .unwrap();
    assert_eq!(plan.modes, ["Default"]);
    assert_eq!(plan.counts["Default"], 1);
    assert_eq!(plan.left_out, ["Button 99"]);
    let missing = dir.0.join("none.gmap").to_string_lossy().into_owned();
    assert_eq!(
        port.readable(&missing).unwrap_err(),
        "This file can't be read. Check that it's the right file and try again."
    );
    let applied = port.apply(
        &pack,
        "Right stick",
        &["in.checks".to_owned()],
        None,
        false,
        &onto,
    );
    assert!(applied.ok, "{}", applied.error);
    assert!(applied
        .report
        .starts_with("Saved Right stick\\module.json for Right stick."));
    let doc: Value =
        serde_json::from_str(&fs::read_to_string(store.module_file("Right stick", "")).unwrap())
            .unwrap();
    assert_eq!(doc["claim"]["buttons"], serde_json::json!([1, 2]));
    assert_eq!(doc["boundGuidLocal"], RIGHT);
}

#[test]
fn a_calibration_that_cannot_be_used_is_left_out() {
    // device_pack._merge_module: a curve loading would throw away doesn't replace a good one.
    let dir = Dir::new();
    let store = FakeStore::new(&dir.0);
    let imp = PackImport::new(&store, &NoWorld);
    let incoming = serde_json::json!({
        "device": "Left stick",
        "pack": {"exportedName": "Left stick"},
        "claim": {"buttons": [], "axes": [1, 2], "hats": [], "friendly": {}},
        "calibration": {"1": [10, 5, 5, 5, true], "2": [-5, 0, 0, 5, true], "9": [0, 0, 0, 1, true]},
        "view": {"padAX": 2, "padAY": 7, "meters": [1, 8]},
    });
    let chosen: HashSet<String> = ["in.checks", "in.calibration", "in.view"]
        .iter()
        .map(|s| (*s).to_owned())
        .collect();
    let (merged, notes) = imp
        .merge_module(
            None,
            incoming.as_object().unwrap(),
            &chosen,
            "in.",
            "Right stick",
            "",
            None,
        )
        .unwrap();
    assert_eq!(
        merged["calibration"],
        serde_json::json!({"2": [-5, 0, 0, 5, true]})
    );
    assert_eq!(
        notes,
        [
            "Calibration for axes you didn't tick was left out: Axis 9.",
            "Calibration that can't be used was left out: X Axis.",
            "The Output View Appearance uses Slider 1, Slider 2, but you didn't tick those axes.",
        ]
    );
    assert!(merged.get("pack").is_none());
}

#[test]
fn pictures_keep_the_zip_order() {
    // Python's dicts keep the zip's order: the pictures, then each output's, and the
    // output modules themselves (so the recorded file list is the same).
    let out = |n: &str| format!(r#"{{"device":"{n}","direction":"dest","nodes":[]}}"#);
    let (b, a) = (out("vJoy 2"), out("vJoy 1"));
    let loaded = read_zip(&pack_bytes(&[
        ("gmap.json", LABEL),
        ("module.json", "{}"),
        ("pictures/z.png", "Z1"),
        ("bindings/outputs/vJoy 2.json", &b),
        ("bindings/outputs/vJoy 2/pictures/m.png", "M"),
        ("pictures/b.png", "B"),
        ("bindings/outputs/vJoy 1.json", &a),
        ("bindings/outputs/vJoy 1/pictures/c.png", "C"),
        ("bindings/outputs/vJoy 1/pictures/z.png", "Z2"),
    ]))
    .unwrap();
    let names: Vec<&String> = loaded.files.keys().collect();
    assert_eq!(names, ["z.png", "b.png", "m.png", "c.png"]);
    // An output's picture of a name the pack has never replaces the pack's (setdefault).
    assert_eq!(loaded.files.get("z.png").unwrap(), b"Z1");
    let devices: Vec<&str> = loaded
        .outputs
        .iter()
        .map(|o| o["device"].as_str().unwrap())
        .collect();
    assert_eq!(devices, ["vJoy 2", "vJoy 1"]);
}

#[test]
fn a_hwid_that_is_not_a_number_fails_the_import_as_python_raises() {
    // device_pack._copy_names_onto_nodes: int(node["hwId"]) raises ValueError, which
    // apply_zip doesn't catch, so nothing is imported.
    let dir = Dir::new();
    let store = FakeStore::new(&dir.0);
    let imp = PackImport::new(&store, &NoWorld);
    let module = r#"{"device":"Left stick","claim":{"buttons":[1],"friendly":{"button:1":"Fire"}},"nodes":[{"kind":"btn","hwId":"x1"}]}"#;
    let out = imp.apply_zip(
        &simple_pack(module, "{}"),
        "Right stick",
        &selection(&["in.checks", "in.names", "in.layout"]),
        None,
        false,
        RIGHT,
    );
    assert!(!out.ok);
    assert_eq!(out.error, "invalid literal for int() with base 10: 'x1'");
    assert!(tree_files(&dir.0).is_empty());
    // A member's hwId raises the same; a missing or null one is skipped.
    let member = module.replace(
        r#"{"kind":"btn","hwId":"x1"}"#,
        r#"{"kind":"btn","hwId":null},{"kind":"stack","members":[{"kind":"btn","hwId":"7z"}]}"#,
    );
    let out = imp.apply_zip(
        &simple_pack(&member, "{}"),
        "Right stick",
        &selection(&["in.checks", "in.names", "in.layout"]),
        None,
        false,
        RIGHT,
    );
    assert_eq!(out.error, "invalid literal for int() with base 10: '7z'");
}

// ---- the rest of the import: window rows, warning, drivers, Undo Import, new device ---
// Mirrors `test_device_pack_import.py` (test_the_warning_says_what_is_replaced,
// test_the_rows_and_notes, test_opening_a_pack_says_the_vjoy_driver_is_missing,
// test_the_warning_names_a_vjoy_device_that_is_not_set_up,
// test_the_xbox_driver_is_checked_when_wires_send_to_xbox, test_undo_import_puts_everything_back,
// test_a_failed_import_leaves_the_last_one_undoable), `test_batch2_b7.py`
// (test_undo_import_asks_before_losing_a_later_save, ..._does_not_ask,
// ..._keeps_a_logical_input_that_has_actions), `test_audit3_modes.py`
// (test_undo_import_deletes_a_mode_everywhere), `test_audit3_saving.py`
// (test_an_import_that_wrote_nothing_keeps_undo_import), `test_b2_PACK.py`
// (test_import_as_new_device_and_undo, ..._refused_when_its_id_has_a_folder,
// test_peek_says_whether_the_device_has_a_folder) and `test_testlist_packpy.py`
// (test_the_changed_after_message_names_restore_import); every answer is compared with
// the one Python gave for the same pack (`testdata/{imp,und,new}*.json`).

/// Picture URLs are temp paths: only the file name is compared.
fn norm_urls(v: &Value) -> Value {
    match v {
        Value::Object(o) => Value::Object(
            o.iter()
                .map(|(k, v)| {
                    let n = match (k.as_str(), v) {
                        ("url" | "photoUrl", Value::String(s)) => {
                            Value::String(s.rsplit('/').next().unwrap_or("").to_owned())
                        }
                        _ => norm_urls(v),
                    };
                    (k.clone(), n)
                })
                .collect(),
        ),
        Value::Array(a) => Value::Array(a.iter().map(norm_urls).collect()),
        other => other.clone(),
    }
}

/// Python's answers have none of the keys the Export / Import fixes added to the preview.
fn without_new_keys(value: &Value) -> Value {
    let mut value = value.clone();
    if let Some(map) = value.as_object_mut() {
        for key in [
            "refused",
            "missingOsc",
            "oscTargets",
            "otherDevices",
            "facts",
            "match",
            "wrongModes",
            "wireLines",
        ] {
            map.remove(key);
        }
    }
    value
}

/// Python's text with the two things this program words differently (D-XI-FIXES 16, G11): the
/// importing PC works the wire sentences out itself, without the exporting PC's "(no output
/// module)" and "(not claimed)", and the zoom is a whole percent of the shown zoom (a stored
/// 80 is "8000%").
fn in_this_programs_words(value: &Value) -> Value {
    match value {
        Value::String(text) => Value::String(
            text.replace(" (no output module)", "")
                .replace(" (not claimed)", "")
                .replace("Zoom: 80%", "Zoom: 8000%"),
        ),
        Value::Array(items) => Value::Array(items.iter().map(in_this_programs_words).collect()),
        Value::Object(map) => Value::Object(
            map.iter()
                .map(|(k, v)| (k.clone(), in_this_programs_words(v)))
                .collect(),
        ),
        other => other.clone(),
    }
}

fn same_json(name: &str, got: &Value, want: &Value) {
    let mut want = in_this_programs_words(want);
    if let Some(map) = want.as_object_mut() {
        // The device the file goes onto at first is in "match" (08 S59a).
        map.remove("deviceHasFolder");
    }
    let (got, want) = (&without_new_keys(got), &want);
    if got != want {
        panic!(
            "{name}: differs\n got: {}\nwant: {}",
            serde_json::to_string_pretty(got).unwrap(),
            serde_json::to_string_pretty(want).unwrap()
        );
    }
}

/// Python's driver words (`output.vjoy_driver_problem` / `xbox_driver_problem`) under a
/// state the generator set.
fn world_for(case: &Value) -> FakeWorld {
    let pair = |v: &Value| {
        let a = strings(v);
        (a[0].clone(), a[1].clone())
    };
    let present: Vec<i64> = case["devices"]
        .as_array()
        .unwrap()
        .iter()
        .map(|n| n.as_i64().unwrap())
        .collect();
    FakeWorld {
        vjoy_problem: pair(&case["vjoy_problem"]),
        xbox_problem: pair(&case["xbox_problem"]),
        vjoy_absent: (1..=16).filter(|n| !present.contains(n)).collect(),
        ..FakeWorld::default()
    }
}

fn write_pack_file(bytes: &[u8]) -> (Dir, String) {
    let dir = Dir::new();
    let path = dir.0.join("pack.gmap");
    fs::write(&path, bytes).unwrap();
    let text = path.to_string_lossy().into_owned();
    (dir, text)
}

fn selection_for(items: &[&str], outputs: &[(&str, &str)]) -> Selection {
    Selection {
        items: items.iter().map(|s| (*s).to_owned()).collect(),
        outputs: outputs
            .iter()
            .map(|(a, b)| ((*a).to_owned(), (*b).to_owned()))
            .collect(),
        ..Selection::default()
    }
}

/// The window's rows, the warning, the new-device warning and the driver notes of one
/// scenario against Python's.
fn run_window(g: &Golden, target: &str, guid: &str, items: &[&str], outputs: &[(&str, &str)]) {
    let want: Value = serde_json::from_str(g.json).unwrap();
    let dir = Dir::new();
    for (rel, bytes) in b64(&want["files_before"]) {
        let path = dir.0.join(&rel);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, bytes).unwrap();
    }
    let store = FakeStore::new(&dir.0);
    let world = FakeWorld::default();
    let importer = PackImport::new(&store, &world);
    let (_pd, pack) = write_pack_file(g.pack);
    let (_n, next) = counter();
    let profile = load_profile(g.input, next);
    let sel = selection_for(items, outputs);
    let w = &want["window"];
    let described = importer.describe(&pack).unwrap();
    same_json(
        &format!("{} describe", g.name),
        &norm_urls(&Value::Object(described)),
        &w["describe"],
    );
    let preview = importer
        .preview_import(&pack, target, &sel, guid, Some(&profile))
        .unwrap();
    same_json(
        &format!("{} preview", g.name),
        &Value::Object(preview),
        &w["preview"],
    );
    let new = importer
        .preview_new(&pack, target, &sel, Some(&profile))
        .unwrap();
    same_json(
        &format!("{} preview_new", g.name),
        &Value::Object(new),
        &w["preview_new"],
    );
    for case in w["drivers"].as_array().unwrap() {
        let world = world_for(case);
        let importer = PackImport::new(&store, &world);
        let described = importer.describe(&pack).unwrap();
        assert_eq!(
            strings(&Value::Array(
                described["drivers"].as_array().unwrap().clone()
            )),
            strings(&case["describe"]),
            "{} drivers (describe) {case}",
            g.name
        );
        let preview = importer
            .preview_import(&pack, target, &sel, guid, Some(&profile))
            .unwrap();
        assert_eq!(
            strings(&preview["drivers"]),
            strings(&case["preview"]),
            "{} drivers (preview) {case}",
            g.name
        );
    }
}

const ALL_ITEMS: [&str; 13] = [
    "in.checks",
    "in.names",
    "in.calibration",
    "in.view",
    "in.groups",
    "in.layout",
    "in.mapview",
    "in.print",
    "in.image",
    "pic:map.png",
    "pic:bg.png",
    "wire:Default",
    "wire:Combat",
];

#[test]
fn the_window_shows_what_python_shows_for_every_piece() {
    // test_the_rows_and_notes, test_the_warning_says_what_is_replaced.
    run_window(&golden!("imp1"), "Right stick", RIGHT, &ALL_ITEMS, &[]);
}

#[test]
fn the_window_for_a_fresh_stick_and_a_few_pieces() {
    run_window(
        &golden!("imp2"),
        "Third stick",
        THIRD,
        &["in.checks", "in.names", "wire:Default"],
        &[],
    );
}

#[test]
fn the_window_lists_an_output_module_and_its_move() {
    run_window(
        &golden!("imp3"),
        "Right stick",
        RIGHT,
        &["in.checks", "out:vJoy 1.checks", "wire:Default"],
        &[("vJoy 1", "vJoy 2")],
    );
}

/// What a module file changed on disk, as the Device Mapping Editor would save it.
fn touch(path: &Path) {
    let mut bytes = fs::read(path).unwrap();
    bytes.push(b' ');
    fs::write(path, bytes).unwrap();
}

/// Applies one recorded import, then Restore Import, and compares each step with Python.
fn run_undo(
    g: &Golden,
    target: &str,
    guid: &str,
    items: &[&str],
    outputs: &[(&str, &str)],
    asks: bool,
) {
    let want: Value = serde_json::from_str(g.json).unwrap();
    let u = &want["undo"];
    let dir = Dir::new();
    for (rel, bytes) in b64(&want["files_before"]) {
        let path = dir.0.join(&rel);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, bytes).unwrap();
    }
    let store = FakeStore::new(&dir.0);
    let world = FakeWorld::default();
    let (_n, next) = counter();
    let mut profile = load_profile(g.input, next.clone());
    let importer = PackImport {
        store: &store,
        world: &world,
        new_id: &next,
        places: Places::default(),
    };
    let mut undo = ImportUndo::new();
    assert!(!undo.can_undo());
    let sel = selection_for(items, outputs);
    let (out, can) = importer.apply_recorded(
        &mut undo,
        "profile-1",
        g.pack,
        target,
        &sel,
        Some(&mut profile),
        false,
        guid,
    );
    assert!(out.ok, "{}: {}", g.name, out.error);
    assert_eq!(can, want["answer"]["ok"].as_bool().unwrap());
    assert_eq!(undo.can_undo(), u["can_undo"].as_bool().unwrap());
    let after_import = tree_files(&dir.0);
    let wanted = b64(&u["files_after_import"]);
    assert_eq!(
        after_import.keys().collect::<Vec<_>>(),
        wanted.keys().collect::<Vec<_>>(),
        "{}: files after the import",
        g.name
    );
    let module = store.module_file(target, "");
    if asks {
        touch(&module);
        let shown = shown_path(&module);
        assert_eq!(undo.changed_since_import(&store), strings(&u["changed"]));
        assert_eq!(undo.changed_since_import(&store), vec![shown]);
        let asked = undo.undo_import(false, &store, &world, Some(("profile-1", &mut profile)));
        assert!(!asked.ok && asked.ask);
        assert_eq!(asked.changed, strings(&u["asked"]["changed"]));
        assert_eq!(asked.error, u["asked"]["error"].as_str().unwrap());
        assert_eq!(undo.can_undo(), u["still_can_undo"].as_bool().unwrap());
        let forced = undo.undo_import(true, &store, &world, Some(("profile-1", &mut profile)));
        assert!(forced.ok);
        assert_eq!(forced.report, u["forced"]["report"].as_str().unwrap());
    } else {
        assert!(undo.changed_since_import(&store).is_empty());
        let done = undo.undo_import(false, &store, &world, Some(("profile-1", &mut profile)));
        assert!(done.ok);
        assert_eq!(done.report, u["done"]["report"].as_str().unwrap());
    }
    assert_eq!(undo.can_undo(), u["can_undo_after"].as_bool().unwrap());
    let again = undo.undo_import(false, &store, &world, Some(("profile-1", &mut profile)));
    assert!(!again.ok && !again.ask);
    assert_eq!(again.error, u["again"]["error"].as_str().unwrap());
    let got = tree_files(&dir.0);
    let wanted = b64(&u["files_after_undo"]);
    assert_eq!(
        got.keys().collect::<Vec<_>>(),
        wanted.keys().collect::<Vec<_>>(),
        "{}: files after the undo",
        g.name
    );
    for (rel, bytes) in &wanted {
        same_text(&format!("{} undone {rel}", g.name), &got[rel], bytes);
    }
    let undone: &'static [u8] = match g.name {
        "und1" => include_bytes!("testdata/und1_undone.xml"),
        _ => include_bytes!("testdata/und2_undone.xml"),
    };
    same_text(
        &format!("{} profile undone", g.name),
        &saved_bytes(&mut profile),
        undone,
    );
}

/// 04 S49, S47 (D-04-NO-PROFILE-EDITS-RUNNING): while a Run goes, an import that would add a mode
/// is refused and writes nothing, and Restore Import (which would delete the modes the import
/// made) does nothing at all, not even the files; after Stop both work.
#[test]
fn an_import_and_a_restore_that_edit_modes_are_refused_while_a_run_goes() {
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::Arc;
    let g = golden!("und1");
    let want: Value = serde_json::from_str(g.json).unwrap();
    let dir = Dir::new();
    for (rel, bytes) in b64(&want["files_before"]) {
        let path = dir.0.join(&rel);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, bytes).unwrap();
    }
    let store = FakeStore::new(&dir.0);
    let world = FakeWorld::default();
    let (_n, next) = counter();
    let mut profile = load_profile(g.input, next.clone());
    let running = Arc::new(AtomicBool::new(true));
    let flag = Arc::clone(&running);
    profile.set_edit_lock(Some(Box::new(move || flag.load(Ordering::SeqCst))));
    let importer = PackImport {
        store: &store,
        world: &world,
        new_id: &next,
        places: Places::default(),
    };
    let mut undo = ImportUndo::new();
    let sel = selection_for(&ALL_ITEMS, &[]);
    let files_before = tree_files(&dir.0);
    let names_before = profile.mode_names();
    let (out, _) = importer.apply_recorded(
        &mut undo,
        "profile-1",
        g.pack,
        "Right stick",
        &sel,
        Some(&mut profile),
        false,
        RIGHT,
    );
    assert!(
        !out.ok,
        "an import that adds a mode is refused while running"
    );
    assert_eq!(
        out.error, "The profile is running.",
        "the window says why (D-XI-FIXES 2)"
    );
    assert_eq!(profile.mode_names(), names_before);
    assert_eq!(tree_files(&dir.0), files_before, "nothing written");
    assert!(!undo.can_undo());

    // After Stop it imports; running again, Restore Import does nothing.
    running.store(false, Ordering::SeqCst);
    let (out, _) = importer.apply_recorded(
        &mut undo,
        "profile-1",
        g.pack,
        "Right stick",
        &sel,
        Some(&mut profile),
        false,
        RIGHT,
    );
    assert!(out.ok, "{}", out.error);
    assert!(profile.mode_exists("Combat"));
    let files_imported = tree_files(&dir.0);
    running.store(true, Ordering::SeqCst);
    let refused = undo.undo_import(true, &store, &world, Some(("profile-1", &mut profile)));
    assert!(!refused.ok && !refused.ask);
    assert!(refused.error.is_empty(), "the window says nothing");
    assert!(undo.can_undo(), "the import can still be restored");
    assert!(profile.mode_exists("Combat"));
    assert_eq!(tree_files(&dir.0), files_imported, "not even the files");
    running.store(false, Ordering::SeqCst);
    let done = undo.undo_import(true, &store, &world, Some(("profile-1", &mut profile)));
    assert!(done.ok, "{}", done.error);
    assert!(!profile.mode_exists("Combat"));
}

/// 04 S44, S48: Restore Import puts a replaced input back under its mode's new name after a
/// rename (it went to the old name, which no longer exists, and the error was swallowed), and
/// never into a mode that is gone: that one is named, once.
#[test]
fn restore_import_follows_a_renamed_mode_and_leaves_out_a_deleted_one() {
    let g = golden!("und1");
    let (_n, next) = counter();
    let mut profile = load_profile(g.input, next);
    let first = profile
        .inputs()
        .find(|i| !i.bindings.is_empty())
        .map(key_of)
        .expect("an input with actions");
    let uid = first.device_id.clone();
    let before = profile.input_snapshot_keeping_empty(&first).unwrap();
    let restore = vec![InputBack {
        key: first.clone(),
        snapshot: before.clone(),
    }];
    profile.add_mode("Spare").unwrap();

    // Renamed since the import: it comes back under the new name.
    profile.drop_inputs(&uid, std::slice::from_ref(&first));
    profile.rename_mode(&first.mode, "Renamed").unwrap();
    let left_out = put_inputs_back(&mut profile, &uid, &restore, &[]);
    assert!(left_out.is_empty(), "{left_out:?}");
    let renamed = InputKey {
        mode: "Renamed".into(),
        ..first.clone()
    };
    let back = profile
        .input_snapshot_keeping_empty(&renamed)
        .expect("put back");
    assert_eq!(back.actions, before.actions);
    assert!(
        profile.input(&first).is_none(),
        "nothing under the old name"
    );

    // The mode is gone: nothing is put back, and the message names it once.
    profile.drop_inputs(&uid, std::slice::from_ref(&renamed));
    profile.delete_mode("Renamed").unwrap();
    let two = vec![restore[0].clone(), restore[0].clone()];
    let left_out = put_inputs_back(&mut profile, &uid, &two, &[]);
    assert_eq!(left_out, vec!["Renamed".to_owned()]);
    assert!(profile.inputs().all(|i| i.mode != "Renamed"));
    assert!(!profile.mode_exists("Renamed"));
}

#[test]
fn undo_import_asks_about_a_later_save_then_puts_everything_back() {
    // test_undo_import_puts_everything_back, test_undo_import_asks_before_losing_a_later_save,
    // test_undo_import_deletes_a_mode_everywhere: Combat, made by the import, goes again.
    run_undo(
        &golden!("und1"),
        "Right stick",
        RIGHT,
        &ALL_ITEMS,
        &[],
        true,
    );
}

#[test]
fn undo_import_without_later_saves_does_not_ask() {
    // test_undo_import_without_later_saves_does_not_ask, with an output module put on
    // another vJoy.
    run_undo(
        &golden!("und2"),
        "Right stick",
        RIGHT,
        &["in.checks", "out:vJoy 1.checks", "wire:Default"],
        &[("vJoy 1", "vJoy 2")],
        false,
    );
}

#[test]
fn a_failed_import_leaves_the_last_one_undoable_and_a_new_one_replaces_it() {
    // test_a_failed_import_leaves_the_last_one_undoable and
    // test_an_import_that_wrote_nothing_keeps_undo_import.
    let dir = Dir::new();
    let store = FakeStore::new(&dir.0);
    let importer = PackImport::new(&store, &NoWorld);
    let pack = simple_pack(SIMPLE_MODULE, &simple_wires());
    let mut undo = ImportUndo::new();
    let (first, can) = importer.apply_recorded(
        &mut undo,
        "p",
        &pack,
        "Right stick",
        &selection(&["in.checks"]),
        None,
        false,
        "",
    );
    assert!(first.ok && can && undo.can_undo());
    let kept = undo.last().unwrap().files.clone();
    // The disk now refuses the module file: nothing is written, the last import stays.
    lock(&store.fail_replace).push("module.json".into());
    let (second, can) = importer.apply_recorded(
        &mut undo,
        "p",
        &pack,
        "Right stick",
        &selection(&["in.checks"]),
        None,
        false,
        "",
    );
    assert!(!second.ok && !can);
    assert_eq!(undo.last().unwrap().files, kept);
    lock(&store.fail_replace).clear();
    // A new import that changed something replaces the record.
    let (third, _) = importer.apply_recorded(
        &mut undo,
        "p",
        &pack,
        "Right stick",
        &selection(&["in.names"]),
        None,
        false,
        "",
    );
    assert!(third.ok);
    assert_ne!(undo.last().unwrap().files, kept);
    // `drop_import_undo` keeps the import and stops offering Restore Import.
    undo.drop_import_undo();
    assert!(!undo.can_undo());
}

#[test]
fn an_undo_that_cannot_put_a_file_back_says_which() {
    // test_undo_import_of_a_locked_new_file_isnt_recorded_as_deleted: the file stays and
    // the answer names it; the rest is put back.
    let dir = Dir::new();
    let store = FakeStore::new(&dir.0);
    let importer = PackImport::new(&store, &NoWorld);
    let pack = simple_pack(SIMPLE_MODULE, &simple_wires());
    let mut undo = ImportUndo::new();
    let (first, _) = importer.apply_recorded(
        &mut undo,
        "p",
        &pack,
        "Right stick",
        &selection(&["in.checks"]),
        None,
        false,
        "",
    );
    assert!(first.ok);
    let module = store.module_file("Right stick", "");
    // Held open elsewhere: the file is a folder now, so deleting it fails.
    fs::remove_file(&module).unwrap();
    fs::create_dir_all(module.join("held")).unwrap();
    let outcome = undo.undo_import(true, &store, &NoWorld, None);
    assert!(outcome.ok);
    assert!(outcome
        .report
        .contains(&format!("{} couldn't be restored.", shown_path(&module))));
}

#[test]
fn the_wires_are_not_put_back_into_another_profile() {
    let dir = Dir::new();
    let store = FakeStore::new(&dir.0);
    let importer = PackImport::new(&store, &NoWorld);
    let pack = simple_pack(SIMPLE_MODULE, &simple_wires());
    let mut profile = empty_profile();
    let mut undo = ImportUndo::new();
    let uid = "97b77b40-07d8-11f0-8028-444553540000";
    let (done, _) = importer.apply_recorded(
        &mut undo,
        "mine",
        &pack,
        "Right stick",
        &selection(&["wire:Default"]),
        Some(&mut profile),
        false,
        uid,
    );
    assert!(done.ok, "{}", done.error);
    assert!(profile.inputs().count() > 0);
    let mut other = empty_profile();
    let out = undo.undo_import(false, &store, &NoWorld, Some(("theirs", &mut other)));
    assert!(out.ok);
    assert_eq!(
        out.report,
        "Restored the device as it was before the import.\nA different profile is open now, so the \
         actions weren't restored."
    );
    // The profile that was imported into keeps its wires: nothing was put back there.
    assert!(profile.inputs().count() > 0);
}

#[test]
fn undo_import_keeps_a_logical_input_that_has_actions() {
    // test_undo_import_keeps_a_logical_input_that_has_actions: a made Logical Device input
    // that has actions now stays, and the answer says so; one without actions goes and its
    // file is saved.
    struct Logical {
        gone: Mutex<Vec<i64>>,
        saved: Mutex<u32>,
    }
    impl PackWorld for Logical {
        fn logical_by_uid(&self, _: &str) -> bool {
            false
        }
        fn logical_exists(&self, _: InputType, _: i64) -> bool {
            false
        }
        fn logical_create(
            &self,
            _: InputType,
            _: i64,
            _: Option<&str>,
        ) -> Result<(String, i64), String> {
            Err("no".into())
        }
        fn logical_remove(&self, _: &str) {}
        fn logical_save(&self) -> Result<(), String> {
            *lock(&self.saved) += 1;
            Ok(())
        }
        fn osc_resolve(
            &self,
            _: Option<&str>,
            _: InputType,
            _: i64,
        ) -> (Option<OscIdent>, Option<String>) {
            (None, None)
        }
        fn osc_create(&self, _: &Doc) -> Option<String> {
            None
        }
        fn osc_save(&self) -> Result<(), String> {
            Ok(())
        }
        fn logical_ident_of_uid(&self, uid: &str) -> Option<(InputType, i64)> {
            let n: i64 = uid.strip_prefix("L")?.parse().ok()?;
            Some((InputType::JoystickButton, n))
        }
        fn logical_delete(&self, _: InputType, number: i64) {
            lock(&self.gone).push(number);
        }
        fn osc_row_of_uid(&self, _: &str) -> Option<(OscIdent, String)> {
            None
        }
        fn osc_delete(&self, _: &str) {}
        fn osc_targets(&self) -> Vec<Doc> {
            Vec::new()
        }
        fn osc_target_add(&self, _: &Doc) -> Result<(), String> {
            Err("no".into())
        }
        fn osc_target_remove(&self, _: &str) {}
        fn vjoy_driver_problem(&self) -> (String, String) {
            (String::new(), String::new())
        }
        fn vjoy_exists(&self, _: i64) -> bool {
            true
        }
        fn xbox_driver_problem(&self) -> (String, String) {
            (String::new(), String::new())
        }
        fn key_label(&self, ident: &str) -> String {
            ident.to_owned()
        }
    }
    let logical_device = "f0af472f-8e17-493b-a1eb-7333ee8543f2";
    let text = format!(
        "<profile version=\"16\"><settings><startup-mode>Last Active</startup-mode><macro-default-delay>0.05</macro-default-delay></settings><devices/><modes><mode>Default</mode></modes><library>{WIRE_ACTION}{WIRE_CHILD}</library><inputs>{}</inputs></profile>",
        input_block("button", 7, "Default", logical_device)
    );
    let mut profile = ProfileModel::load(&text, None, &LoadContext::default()).unwrap();
    let dir = Dir::new();
    let store = FakeStore::new(&dir.0);
    let world = Logical {
        gone: Mutex::new(Vec::new()),
        saved: Mutex::new(0),
    };
    let mut undo = ImportUndo::new();
    undo.record(
        Vec::new(),
        Some(WiresUndo {
            uid: "97b77b40-07d8-11f0-8028-444553540000".into(),
            logical: vec!["L7".into(), "L8".into()],
            ..WiresUndo::default()
        }),
        "p",
    );
    // Button 7 has actions now: it stays and is named; Button 8 has none: it goes, and
    // the Logical Device's file is saved.
    let out = undo.undo_import(false, &store, &world, Some(("p", &mut profile)));
    assert!(out.ok && out.logical_changed);
    assert_eq!(*lock(&world.gone), vec![8]);
    assert_eq!(*lock(&world.saved), 1);
    assert_eq!(
        out.report,
        "Restored the device as it was before the import.\nThese stay on the Logical Device because they have actions now: Button 7."
    );
}

#[test]
fn driver_notes_use_the_output_modules_words() {
    // test_the_xbox_driver_is_checked_when_wires_send_to_xbox.
    let world = FakeWorld {
        xbox_problem: ("ViGEmBus isn't installed.".into(), "Install it.".into()),
        ..FakeWorld::default()
    };
    let xbox = r#"<action id="a" type="map-to-xbox"></action>"#.to_owned();
    let vjoy = r#"<action id="b" type="map-to-vjoy"><property type="int"><name>vjoy-device-id</name><value>1</value></property></action>"#.to_owned();
    let (devices, uses_xbox) = needs(&[xbox, vjoy]).unwrap();
    assert_eq!(devices, BTreeSet::from([1]));
    assert!(uses_xbox);
    assert_eq!(
        driver_notes(&world, &devices, true),
        vec!["ViGEmBus isn't installed. Actions that send to Xbox won't work. Install it."]
    );
    assert!(driver_notes(&world, &BTreeSet::new(), false).is_empty());
    // Several vJoy devices missing: plural verb, names in order.
    let world = FakeWorld {
        vjoy_absent: vec![2, 3],
        ..FakeWorld::default()
    };
    assert_eq!(
        driver_notes(&world, &BTreeSet::from([1, 2, 3]), false),
        vec![
            "vJoy 2, vJoy 3 aren't set up in the vJoy driver, so actions that send to it won't \
             work. Add it in Tools › Drivers."
        ]
    );
    // A block that is not XML is an error (Python raises; describe says it can't read it).
    assert!(needs(&["<oops".to_owned()]).is_err());
}

#[test]
fn a_pack_that_cannot_be_described_says_why() {
    // test_a_newer_pack_is_refused (describe side) and test_old_zip_pack_is_not_read.
    let dir = Dir::new();
    let store = FakeStore::new(&dir.0);
    let importer = PackImport::new(&store, &NoWorld);
    let newer = pack_bytes(&[
        (
            "gmap.json",
            &LABEL.replace("\"version\":1", "\"version\":9,\"app\":\"9.0.0\""),
        ),
        ("module.json", "{}"),
    ]);
    let (_d, path) = write_pack_file(&newer);
    assert_eq!(
        importer.describe(&path).unwrap_err(),
        "This file was made by a newer Gremlin-Platforms (version 9.0.0). Update the program \
         to import it."
    );
    let preview = importer
        .preview_import(&path, "Right stick", &selection(&["in.checks"]), "", None)
        .unwrap();
    assert_eq!(preview["ok"], Value::Bool(false));
    let (_d2, junk) = write_pack_file(b"not a zip");
    assert_eq!(
        importer.describe(&junk).unwrap_err(),
        "This isn't a device file."
    );
    let missing = importer.describe("no/such/file.gmap").unwrap_err();
    assert_eq!(
        missing,
        "This file can't be read. Check that it's the right file and try again."
    );
}

/// Imports a pack as a new device and compares everything with Python's.
fn run_new(name: &'static str, items: &[&str], taken: bool, json: &str, pack: &[u8], input: &[u8]) {
    let want: Value = serde_json::from_str(json).unwrap();
    let dir = Dir::new();
    if taken {
        let other = dir.0.join("Left stick");
        fs::create_dir_all(&other).unwrap();
        fs::write(
            other.join("device.json"),
            "{\n  \"format\": 1,\n  \"id\": \"name:other\",\n  \"name\": \"Other\"\n}\n",
        )
        .unwrap();
    }
    let store = FakeStore::new(&dir.0);
    let world = FakeWorld::default();
    let (_n, next) = counter();
    let mut profile = load_profile(input, next.clone());
    let importer = PackImport {
        store: &store,
        world: &world,
        new_id: &next,
        places: Places::default(),
    };
    let (_pd, path) = write_pack_file(pack);
    let sel = selection_for(items, &[]);
    let w = &want["window"];
    same_json(
        &format!("{name} preview_new"),
        &Value::Object(
            importer
                .preview_new(&path, "", &sel, Some(&profile))
                .unwrap(),
        ),
        &w["preview_new"],
    );
    same_json(
        &format!("{name} describe"),
        &norm_urls(&Value::Object(importer.describe(&path).unwrap())),
        &w["describe"],
    );
    let mut undo = ImportUndo::new();
    let (out, folder) = importer.import_as_new(&mut undo, "p", &path, "", &sel, Some(&mut profile));
    let ans = &want["answer"];
    assert_eq!(
        out.ok,
        ans["ok"].as_bool().unwrap(),
        "{name}: {}",
        out.error
    );
    assert_eq!(out.report, ans["report"].as_str().unwrap());
    assert_eq!(out.device, ans["device"].as_str().unwrap());
    assert_eq!(folder, ans["folder"].as_str().unwrap());
    let got = tree_files(&dir.0);
    let wanted = b64(&want["files_after"]);
    assert_eq!(
        got.keys().collect::<Vec<_>>(),
        wanted.keys().collect::<Vec<_>>(),
        "{name}: files"
    );
    for (rel, bytes) in &wanted {
        same_text(&format!("{name} {rel}"), &got[rel], bytes);
    }
    let folders = |root: &Path| -> Vec<String> {
        let mut names: Vec<String> = fs::read_dir(root)
            .unwrap()
            .flatten()
            .filter(|e| e.path().is_dir())
            .map(|e| e.file_name().to_string_lossy().into_owned())
            .collect();
        names.sort();
        names
    };
    assert_eq!(folders(&dir.0), strings(&want["folders_after"]));
    assert_eq!(undo.can_undo(), want["can_undo"].as_bool().unwrap());
    // Restore Import removes the folder it made, the files and the wires.
    let undone = undo.undo_import(false, &store, &world, Some(("p", &mut profile)));
    assert!(undone.ok, "{name}: {}", undone.report);
    assert_eq!(undone.report, want["undone"]["report"].as_str().unwrap());
    let after = tree_files(&dir.0);
    let wanted = b64(&want["files_after_undo"]);
    assert_eq!(
        after.keys().collect::<Vec<_>>(),
        wanted.keys().collect::<Vec<_>>(),
        "{name}: files after the undo"
    );
    assert_eq!(
        folders(&dir.0),
        strings(&want["folders_after_undo"]),
        "{name}: folders after the undo"
    );
    // The import again, then once more: the device has a folder by its id now.
    let (again, _) = importer.import_as_new(&mut undo, "p", &path, "", &sel, Some(&mut profile));
    assert!(again.ok, "{name}: {}", again.error);
    let (refused, none) =
        importer.import_as_new(&mut undo, "p", &path, "", &sel, Some(&mut profile));
    assert!(!refused.ok && none.is_empty());
    assert_eq!(refused.error, want["refused"]["error"].as_str().unwrap());
    assert_eq!(folders(&dir.0), strings(&want["folders_final"]));
}

#[test]
fn a_pack_imported_as_a_new_device_and_undone() {
    // test_import_as_new_device_and_undo, test_import_as_new_device_refused_when_its_id_has_a_folder.
    run_new(
        "new1",
        &["in.checks", "in.names", "in.calibration", "wire:Default"],
        false,
        include_str!("testdata/new1.json"),
        include_bytes!("testdata/new1_pack.gmap"),
        include_bytes!("testdata/new1_in.xml"),
    );
}

#[test]
fn a_new_device_whose_name_is_taken_gets_a_number() {
    // 03 S132: another device's folder holds the name, so the new one is "Left stick (2)".
    run_new(
        "new2",
        &["in.checks", "wire:Default"],
        true,
        include_str!("testdata/new2.json"),
        include_bytes!("testdata/new2_pack.gmap"),
        include_bytes!("testdata/new2_in.xml"),
    );
}

#[test]
fn a_pack_of_only_bindings_makes_no_folder_and_a_nothing_ticked_is_refused() {
    // device_zip.import_device: no "folder" part means no device folder; import_as_new
    // refuses an empty selection before it makes one.
    let dir = Dir::new();
    let store = FakeStore::new(&dir.0);
    let importer = PackImport::new(&store, &NoWorld);
    let label = LABEL.replace(
        "\"parts\":[\"folder\",\"bindings\"]",
        "\"parts\":[\"bindings\"]",
    );
    let pack = pack_bytes(&[
        ("gmap.json", &label),
        ("bindings/wires.json", &simple_wires()),
    ]);
    let made = importer.import_device(
        &pack,
        "Left stick",
        "{97B77B40-07D8-11F0-8028-444553540000}",
        None,
    );
    assert_eq!(made.error, "");
    assert_eq!(made.key, "97B77B4007D811F08028444553540000");
    assert!(made.folder.is_none() && made.written.is_empty());
    assert!(tree_files(&dir.0).is_empty());
    let (_d, path) = write_pack_file(&simple_pack(SIMPLE_MODULE, &simple_wires()));
    let mut undo = ImportUndo::new();
    let (out, folder) = importer.import_as_new(&mut undo, "p", &path, "", &selection(&[]), None);
    assert_eq!(out.error, "Tick at least one piece to import.");
    assert!(folder.is_empty() && !undo.can_undo());
    // No name in the file and none given.
    let (_d2, unnamed) = write_pack_file(&pack_bytes(&[
        ("gmap.json", &LABEL.replace("Left stick", "")),
        ("module.json", "{}"),
    ]));
    let (out, _) = importer.import_as_new(
        &mut undo,
        "p",
        &unnamed,
        "",
        &selection(&["in.checks"]),
        None,
    );
    assert_eq!(
        out.error,
        "This file has no device name, so it can't be imported."
    );
}

/// 03 S153: the new folder of a stick that isn't here waits for one of its kind: who made the
/// file, its name and the day. Not for a stick plugged in now, nor a device of the program.
/// Fails on the old code: `device.json` said nothing of the import.
#[test]
fn an_import_as_new_marks_the_folder_of_a_stick_that_is_not_here() {
    let label = LABEL.replace("\"parts\"", "\"madeBy\":\"Sam\",\"parts\"");
    let pack = pack_bytes(&[
        ("gmap.json", &label),
        ("module.json", SIMPLE_MODULE),
        ("bindings/wires.json", &simple_wires()),
    ]);
    let (_d, path) = write_pack_file(&pack);
    let import = |here: bool, kind: &str| -> Option<crate::imported_setup::Mark> {
        let dir = Dir::new();
        let mut store = FakeStore::new(&dir.0);
        let own = "97B77B40-07D8-11F0-8028-444553540000";
        if here {
            store.live[0].guid = own.to_owned();
        }
        store.kinds = [own.to_owned(), format!("{{{own}}}")]
            .map(|id| (id, kind.to_owned()))
            .into();
        let importer = PackImport::new(&store, &NoWorld);
        let mut undo = ImportUndo::new();
        let (out, folder) =
            importer.import_as_new(&mut undo, "p", &path, "", &selection(&["in.checks"]), None);
        assert!(out.ok, "{}", out.error);
        let home = dir.0.join(folder);
        let mark = crate::imported_setup::mark_of(&home);
        assert!(undo.undo_import(false, &store, &NoWorld, None).ok);
        assert!(!home.exists(), "Restore Import takes it with the folder");
        mark
    };
    let mark = import(false, "").expect("the mark");
    assert_eq!(
        (mark.from.as_str(), mark.file.as_str(), mark.at.as_str()),
        ("Sam", "pack.gmap", "2026-01-JAN")
    );
    assert_eq!(import(true, ""), None, "the stick is plugged in");
    assert_eq!(import(false, "keyboard"), None, "a device of the program");
}

#[test]
fn peek_says_which_device_the_file_goes_onto_at_first() {
    // 08 S59a: the file's own device when its id has a folder here, else the one device of its
    // name. Fails on the old code: it answered only whether the id has a folder, so a file from
    // another PC never found the stick here.
    let dir = Dir::new();
    let mut store = FakeStore::new(&dir.0);
    let (_d, path) = write_pack_file(&simple_pack(SIMPLE_MODULE, &simple_wires()));
    let matched = |store: &FakeStore| {
        let importer = PackImport::new(store, &NoWorld);
        importer.describe(&path).unwrap()["match"].clone()
    };
    let row = |name: &str, guid: &str| serde_json::json!({"name": name, "guid": guid});
    assert_eq!(matched(&store), Value::Null, "no device of that name");
    // One plugged in and never set up; the spaces and the case of its name don't matter.
    let twin = |guid: &str, connected: bool| KnownDevice {
        name: "left  Stick".into(),
        guid: guid.into(),
        connected,
    };
    store.known = vec![twin(RIGHT, true)];
    assert_eq!(matched(&store), row("left  Stick", RIGHT));
    // One only the open profile remembers isn't here.
    store.known.push(twin(THIRD, false));
    assert_eq!(matched(&store), row("left  Stick", RIGHT));
    // Two of the name: the user picks.
    store.known[1].connected = true;
    assert_eq!(matched(&store), Value::Null);
    // The file's own id with a folder here wins, by its id.
    let folder = dir.0.join("Left stick");
    fs::create_dir_all(&folder).unwrap();
    fs::write(folder.join("module.json"), "{}").unwrap();
    assert_eq!(
        matched(&store),
        Value::Null,
        "a folder without the id isn't it"
    );
    fs::write(
        folder.join("device.json"),
        "{\"format\":1,\"id\":\"97B77B4007D811F08028444553540000\",\"name\":\"Left stick\"}",
    )
    .unwrap();
    assert_eq!(
        matched(&store),
        row("Left stick", "{97B77B40-07D8-11F0-8028-444553540000}")
    );
}

#[test]
fn xml_errors_are_worded_as_elementtree_words_them() {
    // `_needs` raises ElementTree's ParseError for a wire action that is not XML, and the
    // window says "This file can't be read (<that text>)."
    let cases: Vec<Value> = serde_json::from_str(include_str!("testdata/xml_errors.json")).unwrap();
    for case in cases {
        let text = case["text"].as_str().unwrap();
        let got = xml_error::parse_error_text(text);
        assert_eq!(got.as_deref(), case["error"].as_str(), "{text:?}");
    }
    let err = needs(&["<a></b>".to_owned()]).unwrap_err();
    assert_eq!(err, "mismatched tag: line 1, column 5");
}

#[test]
fn the_new_device_files_are_written_as_device_export() {
    // `device_zip.import_device` names "Device Export" in History (the apply after it
    // names the Device Pack's own, covered by the golden imports).
    let dir = Dir::new();
    let store = FakeStore::new(&dir.0);
    let importer = PackImport::new(&store, &NoWorld);
    let made = importer.import_device(
        &simple_pack(SIMPLE_MODULE, &simple_wires()),
        "Left stick",
        "{97B77B40-07D8-11F0-8028-444553540000}",
        None,
    );
    assert_eq!(made.error, "");
    assert!(lock(&store.history)
        .iter()
        .any(|h| h.ends_with("module.json by Device Export")));
}

#[test]
fn a_later_apply_records_the_device_packs_who() {
    // `import_as_new` writes the folder as "Device Export" (import_device) and the ticked
    // pieces as "Export / Import Device" (apply_zip).
    let dir = Dir::new();
    let store = FakeStore::new(&dir.0);
    let importer = PackImport::new(&store, &NoWorld);
    let (_d, path) = write_pack_file(&simple_pack(SIMPLE_MODULE, &simple_wires()));
    let mut sel = selection(&["in.checks", "in.names"]);
    sel.target_guid = "{97B77B40-07D8-11F0-8028-444553540000}".into();
    let mut undo = ImportUndo::new();
    let (out, folder) = importer.import_as_new(&mut undo, "p", &path, "", &sel, None);
    assert!(out.ok, "{}", out.error);
    assert_eq!(folder, "Left stick");
    let history = lock(&store.history).clone();
    assert!(
        history.contains(&"replace Left stick/module.json by Export / Import Device".to_owned()),
        "{history:?}"
    );
}

#[test]
fn preview_fails_where_python_raises_and_answers_where_python_answers() {
    // A pack that can't be read is an `{ok: false}` answer; only an exception (an action
    // block that is not XML, from `_needs`) is an `Err`, with the exception's text.
    let dir = Dir::new();
    let store = FakeStore::new(&dir.0);
    let importer = PackImport::new(&store, &NoWorld);
    let (_d, junk) = write_pack_file(b"not a zip");
    let answer = importer
        .preview_import(&junk, "Right stick", &selection(&["in.checks"]), "", None)
        .unwrap();
    assert_eq!(answer["ok"], Value::Bool(false));
    assert_eq!(answer["error"], Value::from("This isn't a device file."));
    assert_eq!(
        needs(&["<a></b>".to_owned()]).unwrap_err(),
        "mismatched tag: line 1, column 5"
    );
}

#[test]
fn an_import_that_changes_nothing_is_found_before_it_is_asked() {
    // Gripe 11: the file's ticked pieces already are on the device, whatever the file's
    // name; the window then shows "Import Ignored" instead of the Replace question.
    let dir = Dir::new();
    let store = FakeStore::new(&dir.0);
    let imp = PackImport::new(&store, &NoWorld);
    let module = r#"{"kind":"control.hardware","device":"Left stick","claim":{"buttons":[1,2],"axes":[],"hats":[],"keys":[],"friendly":{"button:1":"Fire"}}}"#;
    let bytes = pack_bytes(&[("gmap.json", LABEL), ("module.json", module)]);
    let (_d, path) = write_pack_file(&bytes);
    let sel = selection(&["in.checks"]);
    let first = imp
        .preview_import(&path, "Right stick", &sel, RIGHT, None)
        .unwrap();
    assert_eq!(first["unchanged"], Value::Bool(false), "{first:?}");
    let out = imp.apply_zip(&bytes, "Right stick", &sel, None, false, RIGHT);
    assert!(out.ok, "{}", out.error);
    // The same file again, and a copy of it under another name: nothing would change.
    let again = imp
        .preview_import(&path, "Right stick", &sel, RIGHT, None)
        .unwrap();
    assert_eq!(again["unchanged"], Value::Bool(true), "{again:?}");
    let (_d2, copy) = write_pack_file(&bytes);
    let other = imp
        .preview_import(&copy, "Right stick", &sel, RIGHT, None)
        .unwrap();
    assert_eq!(other["unchanged"], Value::Bool(true), "{other:?}");
    // A file that ticks a button the device doesn't have yet is a change.
    let wider = module.replace("[1,2]", "[1,2,3]");
    let (_d3, wide) = write_pack_file(&pack_bytes(&[
        ("gmap.json", LABEL),
        ("module.json", &wider),
    ]));
    let changed = imp
        .preview_import(&wide, "Right stick", &sel, RIGHT, None)
        .unwrap();
    assert_eq!(changed["unchanged"], Value::Bool(false), "{changed:?}");
}

#[test]
fn as_a_new_device_an_identical_file_is_never_ignored() {
    // Gripe 11: "As a new device" makes a new folder, so a file the existing device already
    // holds is not "Import Ignored" there (old code: preview_new answered unchanged = true).
    let dir = Dir::new();
    let store = FakeStore::new(&dir.0);
    let imp = PackImport::new(&store, &NoWorld);
    let module = r#"{"kind":"control.hardware","device":"Left stick","claim":{"buttons":[1,2],"axes":[],"hats":[],"keys":[],"friendly":{"button:1":"Fire"}}}"#;
    let bytes = pack_bytes(&[("gmap.json", LABEL), ("module.json", module)]);
    let (_d, path) = write_pack_file(&bytes);
    let sel = selection(&["in.checks"]);
    let out = imp.apply_zip(&bytes, "Right stick", &sel, None, false, RIGHT);
    assert!(out.ok, "{}", out.error);
    let existing = imp
        .preview_import(&path, "Right stick", &sel, RIGHT, None)
        .unwrap();
    assert_eq!(existing["unchanged"], Value::Bool(true), "{existing:?}");
    let mut as_new = selection(&["in.checks"]);
    as_new.target_guid = RIGHT.into();
    let new = imp
        .preview_new(&path, "Right stick", &as_new, None)
        .unwrap();
    assert_eq!(new["unchanged"], Value::Bool(false), "{new:?}");
}

#[test]
fn a_file_with_wires_imported_twice_changes_nothing_the_second_time() {
    // Gripe 11 with actions ticked: the profile after the import is what the file makes of
    // it, so the same file again changes nothing; a changed or an added action does.
    let dir = Dir::new();
    let store = FakeStore::new(&dir.0);
    let imp = PackImport::new(&store, &NoWorld);
    let mine = "12345678-1234-1234-1234-1234567890ab";
    let bytes = simple_pack(SIMPLE_MODULE, &simple_wires());
    let (_d, path) = write_pack_file(&bytes);
    let sel = selection(&["wire:Default"]);
    let mut profile = empty_profile();
    let first = imp
        .preview_import(&path, "Right stick", &sel, RIGHT, Some(&profile))
        .unwrap();
    assert_eq!(first["unchanged"], Value::Bool(false), "{first:?}");
    let out = imp.apply_zip(
        &bytes,
        "Right stick",
        &sel,
        Some(&mut profile),
        false,
        RIGHT,
    );
    assert!(out.ok, "{}", out.error);
    let again = imp
        .preview_import(&path, "Right stick", &sel, RIGHT, Some(&profile))
        .unwrap();
    assert_eq!(again["unchanged"], Value::Bool(true), "{again:?}");
    // The window opened from the menu passes the device's name only, no id.
    let by_name = imp
        .preview_import(&path, "Right stick", &sel, "", Some(&profile))
        .unwrap();
    assert_eq!(by_name["unchanged"], Value::Bool(true), "{by_name:?}");
    // The preview worked on a copy: the open profile is as it was.
    assert_eq!(profile.inputs().filter(|i| i.device_id == mine).count(), 1);
    // The user adds an action on another input of the device: the import would replace it.
    let extra = [
        WIRE_ACTION
            .replace("1111", "3333")
            .replace("2222-4222-8222-222222222222", "2222-4222-8222-333333333333"),
        WIRE_CHILD.replace("2222-4222-8222-222222222222", "2222-4222-8222-333333333333"),
    ];
    profile
        .add_inputs(
            mine,
            &[input_block("button", 2, "Default", mine)],
            &extra,
            false,
        )
        .unwrap();
    let added = imp
        .preview_import(&path, "Right stick", &sel, RIGHT, Some(&profile))
        .unwrap();
    assert_eq!(added["unchanged"], Value::Bool(false), "{added:?}");
}

#[test]
fn a_changed_action_makes_the_same_file_ask_again() {
    let dir = Dir::new();
    let store = FakeStore::new(&dir.0);
    let imp = PackImport::new(&store, &NoWorld);
    let mine = "12345678-1234-1234-1234-1234567890ab";
    let bytes = simple_pack(SIMPLE_MODULE, &simple_wires());
    let (_d, path) = write_pack_file(&bytes);
    let sel = selection(&["wire:Default"]);
    let mut profile = empty_profile();
    let out = imp.apply_zip(
        &bytes,
        "Right stick",
        &sel,
        Some(&mut profile),
        false,
        RIGHT,
    );
    assert!(out.ok, "{}", out.error);
    // The user replaces the imported input's action with another one.
    let key: Vec<_> = profile
        .inputs()
        .filter(|i| i.device_id == mine)
        .map(key_of)
        .collect();
    profile.drop_inputs(mine, &key);
    let other = [
        WIRE_ACTION.to_owned(),
        WIRE_CHILD.replace("<value>2</value>", "<value>3</value>"),
    ];
    profile
        .add_inputs(
            mine,
            &[input_block("button", 1, "Default", mine)],
            &other,
            false,
        )
        .unwrap();
    let changed = imp
        .preview_import(&path, "Right stick", &sel, RIGHT, Some(&profile))
        .unwrap();
    assert_eq!(changed["unchanged"], Value::Bool(false), "{changed:?}");
}

// ---- Gripe 11: the same file twice, on a profile that was saved and loaded again --------

const GUID_FILE: &str = "97b77b40-07d8-11f0-8028-444553540000";

fn export_action(id: &str, kind: &str, children: &[&str], props: &str) -> String {
    let kids: String = children
        .iter()
        .map(|c| format!("<action-id>{c}</action-id>"))
        .collect();
    let holds = if kids.is_empty() {
        String::new()
    } else {
        format!("<actions>{kids}</actions>")
    };
    format!(
        "<action id=\"{id}\" type=\"{kind}\">{holds}{props}<property type=\"string\"><name>action-label</name><value>{kind}</value></property></action>"
    )
}

fn export_input(kind: &str, number: i64, root: &str) -> String {
    format!(
        "<input><device-id>{GUID_FILE}</device-id><input-type>{kind}</input-type><mode>Default</mode><input-id>{number}</input-id><action-configuration><root-action>{root}</root-action><behavior>{kind}</behavior></action-configuration></input>"
    )
}

/// A file as the program's own export writes it: an axis, a button inside a container
/// action, and a hat; `value` is the Map to vJoy button number of the button.
fn export_pack(value: &str) -> Vec<u8> {
    let vjoy = |input: &str, kind: &str, number: &str| {
        format!(
            "<property type=\"int\"><name>vjoy-device-id</name><value>1</value></property><property type=\"int\"><name>vjoy-input-id</name><value>{number}</value></property><property type=\"input_type\"><name>vjoy-input-type</name><value>{kind}</value></property><property type=\"string\"><name>note</name><value>{input}</value></property>"
        )
    };
    let id = |n: u32| format!("aaaaaaaa-0000-4000-8000-{n:012x}");
    let actions = [
        export_action(&id(1), "root", &[&id(2)], ""),
        export_action(&id(2), "map-to-vjoy", &[], &vjoy("axis", "axis", "3")),
        export_action(&id(3), "root", &[&id(4)], ""),
        export_action(
            &id(4),
            "condition",
            &[&id(5)],
            "<property type=\"bool\"><name>invert</name><value>False</value></property>",
        ),
        export_action(&id(5), "map-to-vjoy", &[], &vjoy("button", "button", value)),
        export_action(&id(6), "root", &[&id(7)], ""),
        export_action(&id(7), "map-to-vjoy", &[], &vjoy("hat", "hat", "1")),
    ];
    let inputs = [
        export_input("axis", 1, &id(1)),
        export_input("button", 1, &id(3)),
        export_input("hat", 1, &id(6)),
    ];
    let wires = serde_json::json!({
        "modes": [{"name": "Default", "inputs": inputs}],
        "actions": actions,
        "tree": {"Default": ""},
    })
    .to_string();
    simple_pack(SIMPLE_MODULE, &wires)
}

/// The profile as a saved file gives it back: written pretty-printed, read again.
fn saved_and_loaded(profile: &ProfileModel) -> ProfileModel {
    let text = profile.xml_text();
    assert!(
        text.contains("\n    <"),
        "the saved text is indented: {text}"
    );
    ProfileModel::load(&text, None, &LoadContext::default()).unwrap_or_else(|e| panic!("{e}"))
}

#[test]
fn the_same_exported_file_twice_changes_nothing_on_a_profile_read_from_its_saved_text() {
    // Gripe 11 (found on the running program): the second import of a complete file asked
    // "Replace with This File?". The comparison now writes both profiles with the profile's
    // own writer and reads them again, so only what a Save would change counts.
    let dir = Dir::new();
    let store = FakeStore::new(&dir.0);
    let imp = PackImport::new(&store, &NoWorld);
    let mine = "12345678-1234-1234-1234-1234567890ab";
    let bytes = export_pack("5");
    let (_d, path) = write_pack_file(&bytes);
    let sel = selection(&["wire:Default"]);
    let mut profile = empty_profile();
    let out = imp.apply_zip(
        &bytes,
        "Right stick",
        &sel,
        Some(&mut profile),
        false,
        RIGHT,
    );
    assert!(out.ok, "{}", out.error);
    assert_eq!(profile.inputs().filter(|i| i.device_id == mine).count(), 3);
    let mut reloaded = saved_and_loaded(&profile);
    let again = imp
        .preview_import(&path, "Right stick", &sel, RIGHT, Some(&reloaded))
        .unwrap();
    assert_eq!(again["unchanged"], Value::Bool(true), "{again:?}");
    // Twice more, the second time on a profile that went through another save and load.
    let out = imp.apply_zip(
        &bytes,
        "Right stick",
        &sel,
        Some(&mut reloaded),
        false,
        RIGHT,
    );
    assert!(out.ok, "{}", out.error);
    let third = saved_and_loaded(&reloaded);
    let again = imp
        .preview_import(&path, "Right stick", &sel, RIGHT, Some(&third))
        .unwrap();
    assert_eq!(again["unchanged"], Value::Bool(true), "{again:?}");
}

#[test]
fn a_changed_value_inside_one_action_makes_the_exported_file_ask_again() {
    let dir = Dir::new();
    let store = FakeStore::new(&dir.0);
    let imp = PackImport::new(&store, &NoWorld);
    let bytes = export_pack("5");
    let (_d, path) = write_pack_file(&bytes);
    let sel = selection(&["wire:Default"]);
    let mut profile = empty_profile();
    let out = imp.apply_zip(
        &bytes,
        "Right stick",
        &sel,
        Some(&mut profile),
        false,
        RIGHT,
    );
    assert!(out.ok, "{}", out.error);
    // The user changes the button number inside the container, then saves and reloads.
    let text = profile.xml_text();
    let edited = text.replace("<value>5</value>", "<value>6</value>");
    assert_ne!(text, edited, "the value 5 is in the saved text");
    let reloaded = ProfileModel::load(&edited, None, &LoadContext::default())
        .unwrap_or_else(|e| panic!("{e}"));
    let changed = imp
        .preview_import(&path, "Right stick", &sel, RIGHT, Some(&reloaded))
        .unwrap();
    assert_eq!(changed["unchanged"], Value::Bool(false), "{changed:?}");
}

#[test]
fn a_device_photo_the_import_would_not_write_does_not_make_it_a_change() {
    // The import writes pictures/device-photo.png only for a visible background whose key
    // matches (08 S75); the store here never matches, so the photo isn't written, and the
    // file's photo must not make "would change nothing" false.
    let dir = Dir::new();
    let store = FakeStore::new(&dir.0);
    let imp = PackImport::new(&store, &NoWorld);
    let module = r#"{"kind":"control.hardware","device":"Left stick","claim":{"buttons":[1,2],"axes":[],"hats":[],"keys":[],"friendly":{"button:1":"Fire"}}}"#;
    let bytes = pack_bytes(&[
        ("gmap.json", LABEL),
        ("module.json", module),
        ("pictures/device-photo.png", "PHOTO"),
    ]);
    let (_d, path) = write_pack_file(&bytes);
    let sel = selection(&["in.checks"]);
    let out = imp.apply_zip(&bytes, "Right stick", &sel, None, false, RIGHT);
    assert!(out.ok, "{}", out.error);
    let again = imp
        .preview_import(&path, "Right stick", &sel, RIGHT, None)
        .unwrap();
    assert_eq!(again["unchanged"], Value::Bool(true), "{again:?}");
}

#[test]
fn file_problems_are_said_in_plain_words_gripe_92() {
    use xml_error::{
        plain_read_reason,
        FileKind::{DeviceFile, Profile},
    };
    let empty = xml_error::parse_error_text("").unwrap();
    assert_eq!(plain_read_reason(Profile, &empty), "The file is empty.");
    let junk = xml_error::parse_error_text("garbage").unwrap();
    assert_eq!(
        plain_read_reason(Profile, &junk),
        "This isn't a profile file."
    );
    let newer = "'This profile is of version 17; only versions 14 and 15 and 16 can be read.'";
    assert_eq!(
        plain_read_reason(Profile, newer),
        "This profile was made by a newer version of Gremlin-Platforms. Update the program to open it."
    );
    // An older version, or any other loader sentence, is "can't be read".
    let older = "'This profile is of version 3; only versions 14 and 15 and 16 can be read.'";
    assert_eq!(
        plain_read_reason(Profile, older),
        "This file can't be read. Check that it's the right file and try again."
    );
    assert_eq!(
        plain_read_reason(Profile, "invalid literal for int() with base 10: 'abc'"),
        "This file can't be read. Check that it's the right file and try again."
    );
    assert_eq!(
        plain_read_reason(DeviceFile, "it has no gmap.json"),
        "This isn't a device file."
    );
    assert_eq!(
        plain_read_reason(DeviceFile, "Not a valid zip."),
        "This isn't a device file."
    );
    for text in [
        "The file is empty.",
        "This isn't a profile file.",
        "This file can't be read. Check that it's the right file and try again.",
    ] {
        assert!(!text.contains("line ") && !text.contains("zip"));
    }
}

#[path = "xi_fix_x2_tests.rs"]
mod xi_fix_x2_tests;
