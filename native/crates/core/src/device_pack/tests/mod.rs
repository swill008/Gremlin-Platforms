// SPDX-License-Identifier: GPL-3.0-only

//! Mirrors `test/unit/test_device_pack_import` (a selected mode replaces the device's
//! wires, other devices keep theirs, a failed picture puts everything back, the notes),
//! `test_library_pack_robust` (a pack read refuses what it can't read) and
//! `test_device_zip` (`read_gmap`'s refusals), and compares the module files and
//! the profile the old program writes for the same import (`testdata/imp*`, made by
//! saved answers, kept by hand).

use super::*;
use crate::profile_model::Controls;
use crate::profile_model::LoadContext;
use crate::stores::PackMembers;
use base64::Engine;
use std::fs;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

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
    /// Whether that damage is the disk's (the file is locked), as the real store reads it from
    /// the I/O error.
    pub(super) damage_busy: bool,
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
            damage_busy: false,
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
    fn damage_state(&self, path: &Path) -> crate::module_file_io::DamageState {
        let reason = self.damage_of(path);
        crate::module_file_io::DamageState {
            busy: self.damage_busy && !reason.is_empty(),
            reason,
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
    /// What the Logical Device's save says when it isn't saved (None: it is).
    logical_save_fails: Option<String>,
    /// The inputs taken back out, by uid.
    removed: Mutex<Vec<String>>,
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
    fn logical_remove(&self, uid: &str) {
        lock(&self.removed).push(uid.to_owned());
    }
    fn logical_save(&self) -> Result<(), String> {
        self.logical_save_fails.clone().map_or(Ok(()), Err)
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
            pack: include_bytes!(concat!("../testdata/", $n, "_pack.gmap")),
            input: include_bytes!(concat!("../testdata/", $n, "_in.xml")),
            profile: include_bytes!(concat!("../testdata/", $n, "_profile.xml")),
            json: include_str!(concat!("../testdata/", $n, ".json")),
        }
    };
}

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

/// The box every `input_block` start connects to: a Smart Toggle, placed, whose one connection
/// goes on to [`WIRE_CHILD`].
const WIRE_ACTION: &str = "<action id=\"11111111-1111-4111-8111-111111111111\" type=\"smart-toggle\"><property type=\"string\"><name>action-label</name><value>toggle</value></property><place x=\"40\" y=\"120\"/><connect id=\"c0c0c0c0-0000-4000-8000-00000000c001\" point=\"out\" to=\"22222222-2222-4222-8222-222222222222\"/></action>";
const WIRE_CHILD: &str = "<action id=\"22222222-2222-4222-8222-222222222222\" type=\"map-to-vjoy\"><property type=\"int\"><name>vjoy-device-id</name><value>2</value></property></action>";

/// An id of the shape `<first>xxxxxxx-xxxx-4000-8000-xxxxxxxxxxxx` made from the input's number,
/// mode and device, so every input block has its own start and connection ids, the same each
/// time.
fn test_id(first: char, number: i64, mode: &str, device: &str) -> String {
    let sum = |text: &str| text.bytes().map(u64::from).sum::<u64>();
    format!(
        "{first}{:07x}-{:04x}-4000-8000-{:012x}",
        number & 0x0fff_ffff,
        sum(mode) & 0xffff,
        sum(device)
    )
}

/// An input with one binding start whose connection goes to [`WIRE_ACTION`].
fn input_block(kind: &str, number: i64, mode: &str, device: &str) -> String {
    let start = test_id('5', number, mode, device);
    let connection = test_id('c', number, mode, device);
    format!(
        "<input><device-id>{device}</device-id><input-type>{kind}</input-type><mode>{mode}</mode><input-id>{number}</input-id><binding id=\"{start}\"><behavior>button</behavior><connect id=\"{connection}\" to=\"11111111-1111-4111-8111-111111111111\"/></binding></input>"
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
        "<profile version=\"17\"><settings><startup-mode>Last Active</startup-mode><macro-default-delay>0.05</macro-default-delay></settings><devices/><modes><mode>Default</mode></modes><library/><inputs/></profile>",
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

/// The old program's answers have none of the keys the Export / Import fixes added to the preview.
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

/// The old program's text with the two things this program words differently (D-XI-FIXES 16,
/// G11): the importing PC works the wire sentences out itself, without the exporting PC's
/// "(no output module)" and "(not claimed)", and the zoom is a whole percent of the shown zoom
/// (a stored 80 is "8000%").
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

mod arrival;
mod connections;
mod damaged;
mod flow_import;
mod golden;
mod import_core_fixes;
mod imported_action_refs;
mod library_port;
mod library_port_import_undo;
mod library_port_undo_rules;
mod module_without_claim;
mod module_written_last;
mod new_device;
mod pack_id_forms;
mod pack_reading;
mod refusals;
mod same_file;
mod share_in;
mod small_pieces;
mod undo;
mod window;

/// The old program's profile after Restore Import (the saved answers: und1, und2, new1, new2)
/// kept the device entry the import added; this program takes it out when nothing added since
/// uses it (W3f, the lead's call; 08 S80), so the device list is as before the import. The
/// recorded files stay as they are (frozen references): the comparison takes out their device
/// list, which each profile before the import didn't have (`<devices/>`). They differ from
/// their goldens on purpose.
fn without_added_device(golden: &[u8]) -> Vec<u8> {
    let text = String::from_utf8_lossy(golden);
    let (Some(start), Some(end)) = (text.find("    <devices>\n"), text.find("    </devices>\n"))
    else {
        return golden.to_vec();
    };
    let end = end + "    </devices>\n".len();
    format!("{}    <devices/>\n{}", &text[..start], &text[end..]).into_bytes()
}
