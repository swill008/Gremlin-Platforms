// SPDX-License-Identifier: GPL-3.0-only

//! The pictures and staged edits against the old program store's own results
//! (saved answers, kept by hand): each case's results, the events
//! in order (trace lines, History's calls, log lines, claims refresh, refused-save dialog,
//! folder index resets) and the files afterwards (real PNGs, as SHA-1 and size); then the
//! races: a commit while a reader reads, two staged edits on one device, a recovery after a
//! crash in the middle of a Save, an unused-picture clean-up while a picture is staged.

use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use serde_json::{json, Value};
use sha1::{Digest, Sha1};

use super::*;
use crate::clock::VirtualClock;
use crate::module_file_io::ModuleFileDamaged;
use crate::module_store::{ModuleHistoryPort, ModuleStoreHooks};
use crate::modules::{DeviceContext, RESERVED};
use crate::store_host::StoreHost;

type Events = Arc<Mutex<Vec<Value>>>;

/// Paths as the golden file shows them.
#[derive(Clone)]
struct Shown {
    root: String,
    ext: String,
}

impl Shown {
    fn text(&self, text: &str) -> String {
        let text = text.replace('\\', "/");
        text.replace(&self.root, "<root>")
            .replace(&self.ext, "<ext>")
    }
}

fn posix(path: &Path) -> String {
    path.to_string_lossy().replace('\\', "/")
}

/// The hooks the store calls, recording what the old program run recorded.
struct Hooks {
    events: Events,
    shown: Shown,
}

impl Hooks {
    fn push(&self, event: Value) {
        self.events.lock().unwrap().push(event);
    }
}

impl ModuleStoreHooks for Hooks {
    fn trace(&self, action: &str, who: &str, function: &str, path: &Path, result: &str) {
        self.push(json!([
            "trace",
            action,
            who,
            function,
            self.shown.text(&path.to_string_lossy()),
            result
        ]));
    }
    fn report_refused(&self, error: &ModuleFileDamaged) {
        self.push(json!([
            "refused",
            self.shown.text(&error.path.to_string_lossy()),
            self.shown.text(&error.reason)
        ]));
    }
    fn saved(&self) {
        self.push(json!(["saved"]));
    }
    fn dirs_changed(&self) {
        self.push(json!(["dirs_changed"]));
    }
    fn warn(&self, message: &str) {
        self.push(json!(["log", "WARNING", self.shown.text(message)]));
    }
    fn error(&self, message: &str) {
        self.push(json!(["log", "ERROR", self.shown.text(message)]));
    }
    fn reload_internal(&self, path: &Path) {
        self.push(json!([
            "reload_internal",
            self.shown.text(&path.to_string_lossy())
        ]));
    }
}

/// What `StoreEnv` asks of the app: only the warnings of `read_doc` are events here.
struct Env {
    events: Events,
    shown: Shown,
}

impl StoreEnv for Env {
    fn warn(&self, message: &str) {
        self.events
            .lock()
            .unwrap()
            .push(json!(["log", "WARNING", self.shown.text(message)]));
    }
    fn notify_module_files(&self) {}
    fn devices(&self) -> DeviceContext {
        DeviceContext::default()
    }
}

/// History as the golden run saw it: every call is an event.
struct History {
    root: PathBuf,
    events: Option<(Events, Shown)>,
}

impl History {
    fn push(&self, event: impl FnOnce(&Shown) -> Value) {
        if let Some((events, shown)) = &self.events {
            events.lock().unwrap().push(event(shown));
        }
    }
}

impl ModuleHistoryPort for History {
    fn is_module_file(&self, path: &Path) -> bool {
        let Some(folder) = path.parent() else {
            return false;
        };
        path.file_name().is_some_and(|n| n == MODULE_FILE)
            && folder.parent().map(|p| posix(p).to_lowercase())
                == Some(posix(&self.root).to_lowercase())
            && !RESERVED.contains(
                &folder
                    .file_name()
                    .unwrap_or_default()
                    .to_string_lossy()
                    .to_lowercase()
                    .as_str(),
            )
    }
    fn text_before(&self, path: &Path) -> Option<String> {
        if !self.is_module_file(path) || !path.is_file() {
            return None;
        }
        std::fs::read_to_string(path)
            .ok()
            .map(|t| t.replace("\r\n", "\n"))
    }
    fn before_change(&self, path: &Path) {
        self.push(|s| json!(["history", "before_change", s.text(&path.to_string_lossy())]));
    }
    fn note_write(&self, path: &Path, text: &str, old: Option<&str>) {
        self.push(|s| {
            json!([
                "history",
                "note_write",
                s.text(&path.to_string_lossy()),
                text,
                old
            ])
        });
    }
    fn deleting(
        &self,
        path: &Path,
        moved_to: Option<&Path>,
        delete: &mut dyn FnMut() -> std::io::Result<()>,
    ) -> std::io::Result<()> {
        self.push(|s| {
            json!([
                "history",
                "deleting",
                s.text(&path.to_string_lossy()),
                moved_to.map(|m| s.text(&m.to_string_lossy()))
            ])
        });
        delete()
    }
}

/// A temporary modules folder with its sibling `ext/` folder.
struct Rig {
    top: PathBuf,
    root: PathBuf,
    events: Events,
    shown: Shown,
}

impl Rig {
    fn new(name: &str) -> Self {
        let made = std::env::temp_dir().join(format!("gp-pictures-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&made);
        std::fs::create_dir_all(made.join("modules")).unwrap();
        std::fs::create_dir_all(made.join("ext")).unwrap();
        let top = std::fs::canonicalize(&made).unwrap();
        let top = PathBuf::from(top.to_string_lossy().trim_start_matches(r"\\?\"));
        let root = top.join("modules");
        let shown = Shown {
            root: posix(&root),
            ext: posix(&top.join("ext")),
        };
        Rig {
            top,
            root,
            events: Arc::default(),
            shown,
        }
    }

    fn abs(&self, rel: &str) -> PathBuf {
        if rel.starts_with("ext/") {
            self.top.join(rel)
        } else {
            self.root.join(rel)
        }
    }

    fn history(&self, recording: bool) -> History {
        History {
            root: self.root.clone(),
            events: recording.then(|| (Arc::clone(&self.events), self.shown.clone())),
        }
    }

    fn store(&self) -> ModuleStore {
        ModuleStore::with_history(
            Arc::new(self.history(true)),
            Arc::new(VirtualClock::starting_now()),
            Arc::new(Hooks {
                events: Arc::clone(&self.events),
                shown: self.shown.clone(),
            }),
        )
    }

    fn env(&self) -> Env {
        Env {
            events: Arc::clone(&self.events),
            shown: self.shown.clone(),
        }
    }

    fn host(&self) -> StoreHost {
        StoreHost::new(
            self.root.clone(),
            Arc::new(self.history(false)),
            Arc::new(VirtualClock::starting_now()),
            Arc::new(self.env()),
        )
    }

    fn write(&self, rel: &str, data: &[u8]) {
        let path = self.abs(rel);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, data).unwrap();
    }
}

impl Drop for Rig {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.top);
    }
}

fn fill(value: &Value, ext: &str) -> Value {
    match value {
        Value::String(s) => Value::String(s.replace("{EXT}", ext)),
        Value::Array(items) => Value::Array(items.iter().map(|v| fill(v, ext)).collect()),
        Value::Object(map) => {
            Value::Object(map.iter().map(|(k, v)| (k.clone(), fill(v, ext))).collect())
        }
        other => other.clone(),
    }
}

fn bytes_of(blob: &Value) -> Vec<u8> {
    hex::decode(blob["hex"].as_str().unwrap()).unwrap()
}

fn tree(top: &Path) -> serde_json::Map<String, Value> {
    fn walk(dir: &Path, top: &Path, out: &mut Vec<(String, String)>) {
        for entry in std::fs::read_dir(dir).unwrap() {
            let path = entry.unwrap().path();
            let rel = posix(path.strip_prefix(top).unwrap());
            if path.is_dir() {
                out.push((rel, "<dir>".to_owned()));
                walk(&path, top, out);
                continue;
            }
            let name = path.file_name().unwrap().to_string_lossy().to_lowercase();
            let data = std::fs::read(&path).unwrap();
            let text = if name.ends_with(".png") || name.ends_with(".jpg") || !name.contains('.') {
                let sum = Sha1::digest(&data);
                format!("sha1:{}:{}", &hex::encode(sum)[..16], data.len())
            } else {
                String::from_utf8(data).unwrap()
            };
            out.push((rel, text));
        }
    }
    let mut found = Vec::new();
    walk(top, top, &mut found);
    found.sort_by_key(|(rel, _)| rel.to_lowercase());
    found.into_iter().map(|(k, v)| (k, json!(v))).collect()
}

fn s(op: &Value, i: usize) -> &str {
    op[i].as_str().unwrap()
}

fn io_text(result: Result<String, WriteError>) -> Value {
    json!(result.unwrap())
}

/// One op of a case, as the generator's `_do` runs it. `produced` collects what the old program
/// run recorded for ops whose bytes it made (the background picture written for a key).
fn run_op(rig: &Rig, world: &PictureWorld<'_>, op: &Value, recorded: &Value) -> Value {
    let shown = |p: &Path| json!(rig.shown.text(&p.to_string_lossy()));
    match s(op, 0) {
        "put" => io_text(world.put_picture(
            s(op, 1),
            s(op, 2),
            &PictureSrc::Bytes(bytes_of(&op[4])),
            s(op, 3),
        )),
        "put_path" => match world.put_picture(
            s(op, 1),
            s(op, 2),
            &PictureSrc::Path(rig.abs(s(op, 4))),
            s(op, 3),
        ) {
            Ok(reference) => json!(reference),
            Err(_) => json!("OSError"),
        },
        "find" => {
            let staged = op[3].as_str().map(|r| rig.abs(r));
            match find_picture(&rig.abs(s(op, 1)), s(op, 2), staged.as_deref()) {
                Some(found) => shown(&found),
                None => Value::Null,
            }
        }
        "size" => {
            let folder = op[1].as_str().map(|r| rig.abs(r));
            let (w, h) = world.picture_size(folder.as_deref(), s(op, 2));
            json!([w, h])
        }
        "dirs" => Value::Array(
            world
                .device_dirs()
                .into_iter()
                .map(|(k, p)| json!([k, rig.shown.text(&p.to_string_lossy())]))
                .collect(),
        ),
        "bkey" => {
            let folder = op[2].as_str().map(|r| rig.abs(r));
            json!(world.background_key(&op[1], folder.as_deref()))
        }
        "makes" => {
            let folder = op[2].as_str().map(|r| rig.abs(r));
            let doc = (!op[1].is_null()).then_some(&op[1]);
            json!(world.makes_device_photo(doc, folder.as_deref()))
        }
        "pkey" => json!(world.device_photo_key(&rig.abs(s(op, 1)))),
        "wphoto" => {
            world
                .write_device_photo(&rig.abs(s(op, 1)), &bytes_of(&op[2]))
                .unwrap();
            Value::Null
        }
        "current" => json!(world.device_photo_current(&rig.abs(s(op, 1)), None)),
        "write_current_photo" => {
            // The PNG the old program run wrote carries the key it computed: Rust computes the
            // same key and writes the recorded bytes.
            let folder = rig.abs(s(op, 1));
            let doc = Value::Object(world.read_path(&module_file_in(&folder)));
            let key = world.background_key(&doc, Some(&folder));
            let data = bytes_of(recorded);
            assert_eq!(png_text(&data, DEVICE_PHOTO_KEY), key);
            world.write_device_photo(&folder, &data).unwrap();
            recorded.clone()
        }
        "stage" => io_text(world.stage_picture(
            s(op, 1),
            s(op, 2),
            &PictureSrc::Bytes(bytes_of(&op[4])),
            s(op, 3),
            s(op, 5),
        )),
        "stage_path" => io_text(world.stage_picture(
            s(op, 1),
            s(op, 2),
            &PictureSrc::Path(rig.abs(s(op, 4))),
            s(op, 3),
            s(op, 5),
        )),
        "stage_copied" => {
            let refs: Vec<String> = op[4]
                .as_array()
                .unwrap()
                .iter()
                .map(|r| r.as_str().unwrap().to_owned())
                .collect();
            let moved = world
                .stage_copied(s(op, 1), s(op, 2), &rig.abs(s(op, 3)), &refs, s(op, 5))
                .unwrap();
            json!(moved)
        }
        "begin" => shown(&world.begin_edit(s(op, 1), s(op, 2), s(op, 3)).unwrap()),
        "commit" => {
            let change = op[5].clone();
            let mut make = |doc: &mut Doc| {
                if change.get("nochange").is_some() {
                    return false;
                }
                let updates = change.get("set").unwrap_or(&change);
                for (k, v) in updates.as_object().unwrap() {
                    doc.insert(k.clone(), v.clone());
                }
                true
            };
            io_text(world.commit_edit(s(op, 1), s(op, 2), &mut make, s(op, 3), s(op, 4)))
        }
        "cancel" => {
            world.cancel_edit(s(op, 1), s(op, 2), s(op, 3));
            Value::Null
        }
        "recover" => json!(world.recover_edit(s(op, 1), s(op, 2), s(op, 3))),
        "unused" => {
            let used: Option<Vec<String>> = op[3]
                .as_array()
                .map(|a| a.iter().map(|r| r.as_str().unwrap().to_owned()).collect());
            Value::Array(
                world
                    .remove_unused_pictures(s(op, 1), s(op, 2), used.as_deref())
                    .iter()
                    .map(|p| shown(p))
                    .collect(),
            )
        }
        "state" => {
            let path = world
                .edit_temp_dir(s(op, 1), s(op, 2), s(op, 3))
                .join(STATE_FILE);
            std::fs::read_to_string(path).map_or(Value::Null, |t| json!(t))
        }
        "set_state" => {
            let temp = world.edit_temp_dir(s(op, 1), s(op, 2), s(op, 3));
            if s(op, 4) == "finished" {
                let _ = std::fs::remove_file(temp.join(STATE_FILE));
            } else {
                let text = format!("{{\"phase\": \"{}\"}}\n", s(op, 4));
                std::fs::write(temp.join(STATE_FILE), text).unwrap();
            }
            Value::Null
        }
        "write_text" => {
            rig.write(s(op, 1), s(op, 2).as_bytes());
            Value::Null
        }
        "delete_file" => {
            std::fs::remove_file(rig.abs(s(op, 1))).unwrap();
            Value::Null
        }
        other => panic!("{other}"),
    }
}

#[test]
fn every_case_ends_as_the_python_store_ended_it() {
    let cases: Vec<Value> = serde_json::from_str(include_str!("testdata/expected.json")).unwrap();
    assert_eq!(cases.len(), 27);
    for case in cases {
        let name = case["name"].as_str().unwrap().to_owned();
        let rig = Rig::new(&name[..name.len().min(24)]);
        let ext = rig.shown.ext.clone();
        for (rel, data) in fill(&case["setup"], &ext).as_object().unwrap() {
            match data {
                Value::String(text) => rig.write(rel, text.as_bytes()),
                blob => rig.write(rel, &bytes_of(blob)),
            }
        }
        let store = rig.store();
        let env = rig.env();
        let world = PictureWorld::new(&store, &rig.root, &env);
        let ops = fill(&case["ops"], &ext);
        let recorded = case["results"].as_array().unwrap();
        let mut results = Vec::new();
        for (n, op) in ops.as_array().unwrap().iter().enumerate() {
            results.push(run_op(&rig, &world, op, &recorded[n]));
        }
        assert_eq!(Value::Array(results), case["results"], "{name}: results");
        assert_eq!(
            Value::Array(rig.events.lock().unwrap().clone()),
            case["events"],
            "{name}: events"
        );
        assert_eq!(Value::Object(tree(&rig.top)), case["tree"], "{name}: files");
    }
}

// ---- small rules ------------------------------------------------------------------------

fn png_1x1() -> Vec<u8> {
    hex::decode(
        "89504e470d0a1a0a0000000d49484452000000010000000108060000001f15c4\
         890000000d49444154789c6360f8cfc0f01f0005000201a5f645400000000049454e44ae426082",
    )
    .unwrap()
}

#[test]
fn the_header_reader_gives_the_sizes_qt_gives() {
    assert_eq!(size_of(&png_1x1()), Some((1, 1)));
    // BMP header: 'BM', size, reserved, offset, header size 40, 3 x -2 (top-down).
    let mut bmp = vec![0u8; 30];
    bmp[0] = b'B';
    bmp[1] = b'M';
    bmp[14] = 40;
    bmp[18] = 3;
    bmp[22..26].copy_from_slice(&(-2i32).to_le_bytes());
    assert_eq!(size_of(&bmp), Some((3, 2)));
    // JPEG: SOI, APP0 (len 4), SOF0: height 5, width 9.
    let jpeg = [
        0xFF, 0xD8, 0xFF, 0xE0, 0, 4, 0, 0, 0xFF, 0xC0, 0, 11, 8, 0, 5, 0, 9, 3,
    ];
    assert_eq!(size_of(&jpeg), Some((9, 5)));
    assert_eq!(size_of(b"nothing"), None);
}

/// A PNG with the given chunks between the signature and IEND (the reader ignores CRCs).
fn png_with(chunks: &[(&[u8; 4], Vec<u8>)]) -> Vec<u8> {
    let mut out = vec![0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A];
    for (kind, body) in chunks
        .iter()
        .map(|(k, b)| (*k, b.as_slice()))
        .chain([(b"IEND", &[][..])])
    {
        out.extend((body.len() as u32).to_be_bytes());
        out.extend(kind);
        out.extend(body);
        out.extend([0u8; 4]);
    }
    out
}

fn zlib(data: &[u8]) -> Vec<u8> {
    use std::io::Write;
    let mut enc = flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::default());
    enc.write_all(data).unwrap();
    enc.finish().unwrap()
}

#[test]
fn the_png_text_reader_reads_every_chunk_kind_qt_reads() {
    // Qt's libpng reader hands back tEXt, zTXt and iTXt (plain or compressed) text alike;
    // Qt itself writes a long value as zTXt.
    let key = "GremlinBackgroundKey";
    let value = "0123456789abcdef-the-background-key-value-0123456789";
    let mut ztxt = [key.as_bytes(), &[0, 0]].concat();
    ztxt.extend(zlib(value.as_bytes()));
    let mut itxt_plain = [key.as_bytes(), &[0, 0, 0, 0, 0]].concat();
    itxt_plain.extend(value.as_bytes());
    let mut itxt_zip = [key.as_bytes(), &[0, 1, 0, 0, 0]].concat();
    itxt_zip.extend(zlib(value.as_bytes()));
    let mut text = [key.as_bytes(), &[0]].concat();
    text.extend(value.as_bytes());
    for body in [
        (b"zTXt", ztxt),
        (b"iTXt", itxt_plain),
        (b"iTXt", itxt_zip),
        (b"tEXt", text),
    ] {
        let data = png_with(&[(b"tEXt", b"Other\0x".to_vec()), (body.0, body.1)]);
        assert_eq!(
            png_text(&data, key),
            value,
            "{}",
            String::from_utf8_lossy(body.0)
        );
        assert_eq!(png_text(&data, "Missing"), "");
    }
    // A zTXt that is not valid zlib reads as no key.
    let bad = png_with(&[(b"zTXt", [key.as_bytes(), &[0, 0, 1, 2, 3]].concat())]);
    assert_eq!(png_text(&bad, key), "");
}

#[test]
fn a_free_name_follows_the_python_numbering() {
    let rig = Rig::new("free-name");
    let places = [rig.abs("one"), rig.abs("two")];
    rig.write("one/a.png", b"first");
    rig.write("two/a_1.png", b"other");
    assert_eq!(
        free_picture_name("a.png", b"first", &places, true),
        ("a.png".into(), true)
    );
    assert_eq!(
        free_picture_name("a.png", b"first", &places, false),
        ("a_2.png".into(), false)
    );
    assert_eq!(
        free_picture_name("a.png", b"new", &places, true),
        ("a_2.png".into(), false)
    );
    assert_eq!(
        free_picture_name("Device-Photo.png", b"x", &places, true),
        ("Device-Photo_1.png".into(), false)
    );
}

#[test]
fn the_mapping_editors_save_keeps_a_picture_the_map_no_longer_names_until_the_edit_ends() {
    let rig = device_rig("keep-unused");
    rig.write("Stick A/pictures/old.png", b"old");
    let host = rig.host();
    let error = host
        .commit_edit_keeping_pictures("Stick A", GUID, &mut |_| true, "", "Tester")
        .unwrap();
    assert_eq!(error, "");
    // Undo after the Save needs the file again.
    assert!(rig.abs("Stick A/pictures/old.png").is_file());
    // The mapping edit ends; Module Setup's Save then removes the unused picture.
    host.cancel_edit("Stick A", GUID, "");
    host.commit_edit("Stick A", GUID, &mut |_| true, "setup", "Tester")
        .unwrap();
    assert!(!rig.abs("Stick A/pictures/old.png").exists());
}

#[test]
fn no_save_removes_the_unused_pictures_of_a_device_while_its_mapping_edit_is_open() {
    let rig = device_rig("map-edit-open");
    rig.write("Stick A/pictures/old.png", b"old");
    let host = rig.host();
    host.begin_edit("Stick A", GUID, "").unwrap();
    host.commit_edit_keeping_pictures("Stick A", GUID, &mut |_| true, "", "Tester")
        .unwrap();
    // Module Setup's Save and its clean-up, and a plain clean-up, leave the picture alone.
    host.begin_edit("Stick A", GUID, "setup").unwrap();
    host.commit_edit("Stick A", GUID, &mut |_| true, "setup", "Tester")
        .unwrap();
    host.remove_unused_pictures("Stick A", GUID, None);
    assert!(rig.abs("Stick A/pictures/old.png").is_file());
    // The edit ends: the clean-up works again.
    host.cancel_edit("Stick A", GUID, "");
    host.remove_unused_pictures("Stick A", GUID, None);
    assert!(!rig.abs("Stick A/pictures/old.png").exists());
}

/// The mark is kept by the device's id, not its folder path: a rename during the edit moves the
/// folder, and the mark still holds, then clears for the same device. Fails on the old code,
/// which keyed the mark by the old folder path.
#[test]
fn a_rename_during_a_mapping_edit_keeps_its_mark_and_clears_it() {
    let rig = device_rig("map-edit-rename");
    rig.write("Stick A/pictures/old.png", b"old");
    let host = rig.host();
    host.begin_edit("Stick A", GUID, "").unwrap();
    std::fs::rename(rig.abs("Stick A"), rig.abs("Stick B")).unwrap();
    host.remove_unused_pictures("Stick A", GUID, None);
    assert!(rig.abs("Stick B/pictures/old.png").is_file());
    host.cancel_edit("Stick A", GUID, "");
    host.remove_unused_pictures("Stick A", GUID, None);
    assert!(!rig.abs("Stick B/pictures/old.png").exists());
}

#[test]
fn a_program_that_crashed_in_a_mapping_edit_leaves_no_mark_behind() {
    let rig = device_rig("map-edit-crash");
    rig.write("Stick A/pictures/old.png", b"old");
    rig.host().begin_edit("Stick A", GUID, "").unwrap();
    // A new program (a new host) knows of no open edit.
    rig.host().remove_unused_pictures("Stick A", GUID, None);
    assert!(!rig.abs("Stick A/pictures/old.png").exists());
}

#[test]
fn a_picture_that_cannot_be_written_says_so_and_a_failed_save_keeps_the_edit() {
    let rig = Rig::new("write-fails");
    rig.write(
        "Stick A/device.json",
        br#"{"format": 1, "id": "AAAAAAAA-0000-4000-8000-000000000001", "name": "Stick A"}"#,
    );
    rig.write("Stick A/module.json", b"{\n  \"device\": \"Stick A\"\n}\n");
    let store = rig.store();
    let env = rig.env();
    let world = PictureWorld::new(&store, &rig.root, &env);
    let guid = "{AAAAAAAA-0000-4000-8000-000000000001}";
    world
        .stage_picture(
            "Stick A",
            guid,
            &PictureSrc::Bytes(b"png".to_vec()),
            "x.png",
            "",
        )
        .unwrap();
    // A folder where the picture must go.
    std::fs::create_dir_all(rig.abs("Stick A/pictures/x.png")).unwrap();
    // The folder is a directory, so Save finds `dest.is_file()` false and tries to write.
    let text = world
        .commit_edit("Stick A", guid, &mut |_| true, "", "Tester")
        .unwrap();
    assert!(text.starts_with("The images couldn't be saved. "), "{text}");
    let state =
        std::fs::read_to_string(world.edit_temp_dir("Stick A", guid, "").join(STATE_FILE)).unwrap();
    assert_eq!(state, "{\"phase\": \"editing\"}\n");
}

// ---- races ------------------------------------------------------------------------------

const GUID: &str = "{AAAAAAAA-0000-4000-8000-000000000001}";

fn device_rig(name: &str) -> Rig {
    let rig = Rig::new(name);
    rig.write(
        "Stick A/device.json",
        br#"{"format": 1, "id": "AAAAAAAA-0000-4000-8000-000000000001", "name": "Stick A"}"#,
    );
    rig.write(
        "Stick A/module.json",
        b"{\n  \"device\": \"Stick A\",\n  \"boundGuidLocal\": \"AAAAAAAA-0000-4000-8000-000000000001\",\n  \"stage\": \"old\",\n  \"nodes\": []\n}\n",
    );
    rig
}

#[test]
fn a_commit_while_a_reader_reads_gives_the_reader_the_old_or_the_new_file_whole() {
    let rig = device_rig("commit-read");
    let host = rig.host();
    for n in 0..30u8 {
        host.stage_picture(
            "Stick A",
            GUID,
            &PictureSrc::Bytes(vec![n; 64]),
            &format!("p{n}.png"),
            "",
        )
        .unwrap();
    }
    let done = AtomicBool::new(false);
    // Reads the reader has finished: under load it may not have started before the commit is
    // done, so the test waits for its first read (a bounded number of turns).
    let first_read = AtomicBool::new(false);
    let path = rig.abs("Stick A/module.json");
    let reads = std::thread::scope(|scope| {
        let reader = scope.spawn(|| {
            let mut seen = 0u32;
            while !done.load(Ordering::SeqCst) {
                let doc = host.read_path(&path);
                let stage = doc.get("stage").and_then(Value::as_str).unwrap();
                assert!(stage == "old" || stage == "new", "{stage}");
                seen += 1;
                first_read.store(true, Ordering::SeqCst);
            }
            seen
        });
        let refs: Vec<Value> = (0..30)
            .map(|n| json!({"shape": "image", "kind": "draw", "src": format!("pictures/p{n}.png")}))
            .collect();
        let error = host
            .commit_edit(
                "Stick A",
                GUID,
                &mut |doc| {
                    doc.insert("stage".into(), json!("new"));
                    doc.insert("nodes".into(), Value::Array(refs.clone()));
                    true
                },
                "",
                "Tester",
            )
            .unwrap();
        assert_eq!(error, "");
        let read_once = (0..20_000_000).any(|_| {
            std::thread::yield_now();
            first_read.load(Ordering::SeqCst)
        });
        done.store(true, Ordering::SeqCst);
        assert!(read_once, "the reader read once");
        reader.join().unwrap()
    });
    assert!(reads > 0);
    assert_eq!(host.read_path(&path)["stage"], "new");
    assert_eq!(
        std::fs::read_dir(rig.abs("Stick A/pictures"))
            .unwrap()
            .count(),
        30
    );
    assert!(!rig
        .abs("cache/edit/AAAAAAAA000040008000000000000001")
        .exists());
}

#[test]
fn two_staged_edits_on_one_device_lose_nothing() {
    let rig = device_rig("two-stages");
    let host = rig.host();
    let refs: Vec<Vec<String>> = std::thread::scope(|scope| {
        let work = |tag: u8| {
            let host = &host;
            move || {
                (0..15u8)
                    .map(|n| {
                        host.stage_picture(
                            "Stick A",
                            GUID,
                            &PictureSrc::Bytes(vec![tag, n]),
                            "pasted.png",
                            "",
                        )
                        .unwrap()
                    })
                    .collect::<Vec<String>>()
            }
        };
        let a = scope.spawn(work(1));
        let b = scope.spawn(work(2));
        vec![a.join().unwrap(), b.join().unwrap()]
    });
    let mut all: Vec<String> = refs.into_iter().flatten().collect();
    all.sort();
    all.dedup();
    assert_eq!(all.len(), 30, "every staged picture got its own name");
    let added = std::fs::read_dir(rig.abs("cache/edit/AAAAAAAA000040008000000000000001/added"))
        .unwrap()
        .count();
    assert_eq!(added, 30, "every staged picture is on disk");
}

#[test]
fn a_recovery_after_a_crash_in_the_middle_of_a_save_puts_the_old_state_back() {
    let rig = device_rig("crash-mid-commit");
    rig.write("Stick A/pictures/old.png", b"old picture");
    rig.write(
        "Stick A/module.json",
        b"{\n  \"device\": \"Stick A\",\n  \"boundGuidLocal\": \"AAAAAAAA-0000-4000-8000-000000000001\",\n  \"stage\": \"old\",\n  \"nodes\": [{\"kind\": \"draw\", \"shape\": \"image\", \"src\": \"pictures/old.png\"}]\n}\n",
    );
    let host = rig.host();
    host.begin_edit("Stick A", GUID, "").unwrap();
    host.stage_picture(
        "Stick A",
        GUID,
        &PictureSrc::Bytes(b"new".to_vec()),
        "new.png",
        "",
    )
    .unwrap();
    // The crash: the state says "committing", the new picture moved, the old one was
    // dropped, the module file still the old one.
    let temp = rig.abs("cache/edit/AAAAAAAA000040008000000000000001");
    std::fs::write(temp.join(STATE_FILE), "{\"phase\": \"committing\"}\n").unwrap();
    std::fs::copy(
        temp.join("added/new.png"),
        rig.abs("Stick A/pictures/new.png"),
    )
    .unwrap();
    std::fs::remove_file(rig.abs("Stick A/pictures/old.png")).unwrap();
    assert_eq!(host.recover_edit("Stick A", GUID, ""), "restored");
    assert_eq!(
        std::fs::read(rig.abs("Stick A/pictures/old.png")).unwrap(),
        b"old picture"
    );
    assert!(!rig.abs("Stick A/pictures/new.png").exists());
    assert_eq!(
        host.read_path(&rig.abs("Stick A/module.json"))["stage"],
        "old"
    );
    assert!(!temp.exists());
    assert_eq!(host.recover_edit("Stick A", GUID, ""), "");
}

#[test]
fn removing_unused_pictures_while_one_is_staged_keeps_the_staged_picture() {
    let rig = device_rig("unused-vs-stage");
    rig.write("Stick A/pictures/dead.png", b"nothing names me");
    let host = rig.host();
    host.begin_edit("Stick A", GUID, "setup").unwrap();
    let done = AtomicBool::new(false);
    std::thread::scope(|scope| {
        let cleaner = scope.spawn(|| {
            let mut removed = 0;
            while !done.load(Ordering::SeqCst) {
                removed += host.remove_unused_pictures("Stick A", GUID, None).len();
            }
            removed += host.remove_unused_pictures("Stick A", GUID, None).len();
            removed
        });
        for n in 0..25u8 {
            host.stage_picture(
                "Stick A",
                GUID,
                &PictureSrc::Bytes(vec![n; 8]),
                &format!("s{n}.png"),
                "setup",
            )
            .unwrap();
        }
        done.store(true, Ordering::SeqCst);
        assert_eq!(cleaner.join().unwrap(), 1, "only the dead picture goes");
    });
    assert!(!rig.abs("Stick A/pictures/dead.png").exists());
    let added = rig.abs("cache/edit-setup/AAAAAAAA000040008000000000000001/added");
    assert_eq!(std::fs::read_dir(added).unwrap().count(), 25);
}

// ---- 32: a file that is not a picture is refused, judged by its content --------------------

#[test]
fn a_file_that_is_not_a_picture_is_refused_by_content_wherever_a_picture_is_added() {
    let rig = device_rig("not-a-picture");
    // A text file named like a picture, and a real picture named like text.
    rig.write("ext/notes.png", b"these are my notes, not pixels");
    rig.write("ext/real.txt", &png_1x1());
    let host = rig.host();
    let text = PictureSrc::Path(rig.abs("ext/notes.png"));

    let put = host.put_picture("Stick A", GUID, &text, "notes.png");
    assert!(put.unwrap_err().to_string().starts_with(NOT_A_PICTURE));
    assert!(!rig.abs("Stick A/pictures/notes.png").exists());

    let staged = host.stage_picture("Stick A", GUID, &text, "notes.png", "");
    assert!(staged.unwrap_err().to_string().starts_with(NOT_A_PICTURE));
    assert!(!rig
        .abs("cache/edit/AAAAAAAA000040008000000000000001/added/notes.png")
        .exists());

    assert_eq!(picture_refusal(&rig.abs("ext/notes.png")), NOT_A_PICTURE);
    assert_eq!(picture_refusal(&rig.abs("ext/missing.png")), NOT_A_PICTURE);
    assert_eq!(picture_refusal(&rig.abs("ext/real.txt")), "");

    // The name does not decide: the picture called .txt is kept.
    let real = PictureSrc::Path(rig.abs("ext/real.txt"));
    assert_eq!(
        host.put_picture("Stick A", GUID, &real, "real.png")
            .unwrap(),
        "pictures/real.png"
    );
    // Bytes the program made itself (Undo putting a picture back) are not judged.
    host.put_picture(
        "Stick A",
        GUID,
        &PictureSrc::Bytes(b"old".to_vec()),
        "back.png",
    )
    .unwrap();
}

/// 03 S152: the clean-up of unused pictures looks in `pictures` only; the sounds a device keeps
/// in its folder stay.
#[test]
fn removing_unused_pictures_leaves_the_kept_sounds_alone() {
    let rig = device_rig("unused-leaves-sounds");
    rig.write("Stick A/pictures/old.png", b"old");
    rig.write("Stick A/sounds/beep.wav", b"RIFF");
    rig.host().remove_unused_pictures("Stick A", GUID, None);
    assert!(!rig.abs("Stick A/pictures/old.png").exists());
    assert!(rig.abs("Stick A/sounds/beep.wav").is_file());
}

/// Remove Image tries a picture the card is still reading again, up to a second (03 #42). A
/// picture held open for a moment is gone after the call. Fails on the old code, which tried
/// once, skipped the file with a warning and left it behind (only Undo retried).
#[cfg(windows)]
#[test]
fn remove_image_retries_a_picture_that_is_held_open_for_a_moment() {
    use crate::clock::{Clock, SystemClock};
    use std::os::windows::fs::OpenOptionsExt;
    use std::time::Duration;

    let rig = device_rig("remove-image-locked");
    rig.write(
        "Stick A/module.json",
        b"{\n  \"device\": \"Stick A\",\n  \"boundGuidLocal\": \"AAAAAAAA-0000-4000-8000-000000000001\",\n  \"deviceImage\": \"pictures/old.png\",\n  \"nodes\": []\n}\n",
    );
    rig.write("Stick A/pictures/old.png", b"old");
    let held = std::fs::OpenOptions::new()
        .read(true)
        .share_mode(0)
        .open(rig.abs("Stick A/pictures/old.png"))
        .unwrap();
    crate::threads::start(
        "test-release-picture",
        move || {
            SystemClock.sleep(Duration::from_millis(200));
            drop(held);
        },
        None,
    )
    .unwrap();
    let host = StoreHost::new(
        rig.root.clone(),
        Arc::new(rig.history(false)),
        Arc::new(SystemClock),
        Arc::new(rig.env()),
    );
    assert!(host.remove_device_image("Stick A", GUID, "Tester").unwrap());
    assert!(!rig.abs("Stick A/pictures/old.png").exists());
}
