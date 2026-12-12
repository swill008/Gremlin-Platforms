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
use crate::profile_model::LoadContext;
use crate::stores::PackMembers;

const RIGHT: &str = "{12345678-1234-1234-1234-1234567890AB}";
const THIRD: &str = "{22222222-2222-2222-2222-222222222222}";
const VJOY: &str = "{33333333-3333-3333-3333-333333333333}";

fn lock<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// A scratch folder, removed on drop.
struct Dir(PathBuf);

impl Dir {
    fn new() -> Dir {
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
struct FakeStore {
    root: PathBuf,
    live: Vec<LiveDevice>,
    known: Vec<KnownDevice>,
    kinds: HashMap<String, String>,
    fail_replace: Mutex<Vec<String>>,
    fail_pictures: Mutex<Vec<String>>,
    history: Mutex<Vec<String>>,
}

impl FakeStore {
    fn new(root: &Path) -> FakeStore {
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
            live: vec![
                live(RIGHT, 4, &[1, 2], 1, false, 0),
                live(THIRD, 8, &[1, 2, 3], 1, false, 0),
                live(VJOY, 3, &[1], 0, true, 2),
            ],
            known: vec![known("Right stick", RIGHT), known("Third stick", THIRD)],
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
    fn module_file(&self, name: &str, _guid: &str) -> PathBuf {
        self.root
            .join(self.folder_name_for(name))
            .join("module.json")
    }
    fn ensure_device_dir(&self, name: &str, _guid: &str) -> io::Result<PathBuf> {
        let dir = self.root.join(self.folder_name_for(name));
        fs::create_dir_all(&dir)?;
        Ok(dir)
    }
    fn damage_of(&self, path: &Path) -> String {
        match fs::read_to_string(path) {
            Ok(text) if serde_json::from_str::<Value>(&text).is_err() => "not valid JSON".into(),
            _ => String::new(),
        }
    }
    fn replace(&self, path: &Path, data: &[u8], force: bool) -> io::Result<()> {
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
        lock(&self.history).push(format!("replace {rel}"));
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
}

/// A Logical Device with a few inputs, and a log of what was made.
#[derive(Default)]
struct FakeWorld {
    have: Vec<(String, i64)>,
    made: Mutex<Vec<(String, i64, Option<String>)>>,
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
    let plan = importer.plan_wires(
        &loaded.wires,
        &chosen,
        device_limits(&store.live, guid).as_ref(),
    );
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
    assert_eq!(read_zip(b"not a zip").unwrap_err(), "Not a valid zip.");
    assert_eq!(
        read_zip(&pack_bytes(&[("x.txt", "1")])).unwrap_err(),
        "This is not a device folder file: it has no gmap.json."
    );
    assert_eq!(
        read_zip(&pack_bytes(&[("gmap.json", "{\"format\":\"other\"}")])).unwrap_err(),
        "This is not a device folder file: its gmap.json is not one."
    );
    assert_eq!(
        read_zip(&pack_bytes(&[("gmap.json", LABEL)])).unwrap_err(),
        "This file can't be read. It has no module.json."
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
        "This file can't be read. Its bindings/wires.json has inputs in mode \"A\" that can't be read."
    );
    assert_eq!(
        wires_problem(&serde_json::json!({"modes": 3})),
        "Its wires.json has modes that are not a list."
    );
    assert_eq!(
        wires_problem(&serde_json::json!({"tree": {"A": 1}})),
        "Its wires.json has a mode tree that is not a document."
    );
    assert_eq!(
        wires_problem(&serde_json::json!([])),
        "Its wires.json is not a document."
    );
    assert_eq!(
        wires_problem(&serde_json::json!({"osc": {}})),
        "Its wires.json has OSC rows that are not a list."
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
    let out = retarget_vjoy(&xml, &moves);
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
        "<profile version=\"16\"><devices/><modes><mode>Default</mode></modes><library/><inputs/></profile>",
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
        "Choose at least one piece to import."
    );
    assert_eq!(
        go("Right stick", &["in.checks"], b"junk").error,
        "Not a valid zip."
    );
    // A stick file onto a vJoy and back (08 S72).
    assert_eq!(
        go("vJoy 1", &["in.checks"], &pack).error,
        "A stick file cannot be copied onto a vJoy."
    );
    let dest = SIMPLE_MODULE.replace("\"kind\"", "\"direction\":\"dest\",\"kind\"");
    assert_eq!(
        go("Right stick", &["in.checks"], &simple_pack(&dest, "{}")).error,
        "A vJoy file cannot be copied onto a stick."
    );
    // Nothing the ticks name is in the pack.
    assert_eq!(
        go("Right stick", &["wire:Nowhere"], &pack).error,
        "Nothing in the file matched the pieces you ticked."
    );
    // The named device has no name in the file.
    let unnamed = pack_bytes(&[
        ("gmap.json", &LABEL.replace("Left stick", "")),
        ("module.json", "{}"),
    ]);
    assert_eq!(
        go("Right stick", &["in.checks"], &unnamed).error,
        "This file has no device name."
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
        "Nothing was imported: the module file Right stick\\module.json is damaged (not valid \
         JSON). Choose Start Fresh on the device's card first (the damaged file is kept)."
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
    assert_eq!(out.error, "The wires were not written. No profile is open.");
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
        "The wires were not written. This name has no device id."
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
        "Replaced the wires of Right stick in Default (1 control had actions here). Save the profile to keep them.\nDefault: 1 wire from the file."
    ), "{}", out.report);
    // The stick has 4 buttons: Button 99 is left out; the other device keeps its input.
    assert!(out
        .report
        .contains("Left out wires for controls Right stick doesn't have: Button 99."));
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
        "<profile version=\"16\"><devices/><modes><mode>Default</mode><mode parent=\"Default\">Test Mode</mode></modes><library/><inputs/></profile>",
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
        .contains("Gear isn't in this profile, so Landing was put under Default."));
    assert!(out.report.contains("Created Landing."));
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
        "The module file or its pictures could not be written, so nothing was replaced."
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
        .starts_with("The module file or its pictures could not be written"));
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
        .contains("The file or pictures for vJoy 1 could not be written, so it was not changed."));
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
        "vJoy 1 was skipped because its module file vJoy 1\\module.json is damaged. Choose Start Fresh on its card first."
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
    let plan = imp.plan_wires(
        &loaded.wires,
        &HashSet::from(["wire:Default".to_owned()]),
        None,
    );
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
        "These wires send to Logical Device inputs that don't exist here, so they do nothing until you add them: Button 7."
    ));
    // Created when asked.
    let mut profile = empty_profile();
    let mut sel = selection(&["wire:Default"]);
    sel.create_logical = true;
    let out = imp.apply_zip(&pack, "Right stick", &sel, Some(&mut profile), false, RIGHT);
    assert!(out.ok, "{}", out.error);
    assert!(
        out.report
            .contains("Created on the Logical Device: Button 7."),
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
    let plan = port
        .plan_wires(&pack, &["wire:Default".to_owned()], Some(&limits))
        .unwrap();
    assert_eq!(plan.modes, ["Default"]);
    assert_eq!(plan.counts["Default"], 1);
    assert_eq!(plan.left_out, ["Button 99"]);
    let missing = dir.0.join("none.gmap").to_string_lossy().into_owned();
    assert!(port
        .readable(&missing)
        .unwrap_err()
        .starts_with("This file can't be read ("));
    let applied = port.apply(
        &pack,
        "Right stick",
        &["in.checks".to_owned()],
        None,
        false,
        RIGHT,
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
            "Calibration that can't be used was left out: Axis 1.",
            "The Output View Appearance points at Axis 7, Axis 8, and those axes are not checked.",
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
