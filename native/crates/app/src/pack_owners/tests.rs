// SPDX-License-Identifier: GPL-3.0-only

//! Export / Import Device's Rust backend over the app's real owners (the module store on a
//! temporary modules folder, the open profile owner), replayed against what the old program's own
//! backend class answered for the same layout and calls
//! (`pack_backend_expected.json`, saved answers kept by hand): the
//! reads, an export both ways, a describe and a preview, an import with its Restore Import,
//! an import as a new device and the refusals, each with the files it leaves (sha1). The
//! packs the old program made are what the import side reads; the packs Rust made are checked by size.
//! Races: two imports at once, an import while the export thread writes.

#![allow(clippy::unwrap_used, clippy::expect_used, reason = "test code")]

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use gremlin_core::fingerprint::sha1_hex;
use gremlin_ui::backends::device_pack::{Changed, RustPackBackend};
use gremlin_ui::device_pack_window::{Assembled, PackBackend};
use serde_json::{json, Map, Value};

use super::*;
use crate::library_store::tests::{row_now, shared_store, write_layout};
use crate::profile_host::tests::world;

const GOLDEN: &str = include_str!("../../../../../test/golden_files/pack_backend_expected.json");

#[derive(Default)]
struct Os {
    announced: Mutex<Vec<Changed>>,
    folders: Mutex<Vec<String>>,
}

impl PackOs for Os {
    fn autosave(&self, _name: &str, _guid: &str, _label: &str) -> String {
        String::new()
    }
    fn show_folder(&self, folder_url: &str) {
        self.folders.lock().unwrap().push(folder_url.to_owned());
    }
    fn announce(&self, changed: Changed) {
        self.announced.lock().unwrap().push(changed);
    }
    fn trace_save(&self, _function: &str, _path: &Path, _result: &str) {}
}

struct Rig {
    root: PathBuf,
    modules: PathBuf,
    exports: PathBuf,
    os: Arc<Os>,
    backend: Arc<RustPackBackend>,
    // Kept alive: the profile owner's temporary folder.
    _world: crate::profile_host::tests::World,
}

impl Rig {
    fn new() -> Rig {
        static NEXT: AtomicU64 = AtomicU64::new(0);
        let root = std::env::temp_dir().join(format!(
            "gremlin-packbe-test-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        let modules = root.join("modules");
        let exports = root.join("exports");
        std::fs::create_dir_all(&modules).unwrap();
        std::fs::create_dir_all(&exports).unwrap();
        write_layout(&modules);
        let store = shared_store(modules.clone());
        let w = world("packbe", 0);
        let os = Arc::new(Os::default());
        let owners = Arc::new(AppPackOwners::new(
            store,
            Arc::clone(&w.host),
            modules.clone(),
            exports.clone(),
            root.join("install"),
            Arc::clone(&os) as Arc<dyn PackOs>,
        ));
        Rig {
            root,
            modules,
            exports,
            os,
            backend: RustPackBackend::new(owners),
            _world: w,
        }
    }

    /// A placeholder path of the golden as a real one.
    fn real(&self, text: &str) -> String {
        for (name, dir) in [("<modules>/", &self.modules), ("<exports>/", &self.exports)] {
            if let Some(rest) = text.strip_prefix(name) {
                return format!("{}\\{rest}", dir.display());
            }
        }
        text.to_owned()
    }

    /// The text with the temporary folders as the golden names them (the same replacements
    /// the generator makes on its JSON text).
    fn norm(&self, value: &Value) -> Value {
        let mut text = serde_json::to_string(value).unwrap();
        for (real, name) in [
            (&self.modules, "<modules>"),
            (&self.exports, "<exports>"),
            (&self.root, "<root>"),
        ] {
            let real = real.display().to_string();
            let forms = [
                real.replace('\\', "\\\\\\\\"),
                real.replace('\\', "\\\\"),
                real.clone(),
                real.replace('\\', "/"),
            ];
            for form in forms {
                text = text.replace(&form, name);
            }
        }
        let text = text
            .replace("<modules>\\\\", "<modules>/")
            .replace("<exports>\\\\", "<exports>/");
        serde_json::from_str(&stamps(&text)).unwrap()
    }

    /// Every file under the modules folder but `device.json`: path (stamps blanked) -> sha1.
    fn tree(&self) -> Value {
        fn walk(dir: &Path, out: &mut Vec<PathBuf>) {
            for entry in std::fs::read_dir(dir).unwrap().flatten() {
                let path = entry.path();
                if path.is_dir() {
                    walk(&path, out);
                } else {
                    out.push(path);
                }
            }
        }
        let mut files = Vec::new();
        walk(&self.modules, &mut files);
        let mut map = Map::new();
        let mut entries: Vec<(String, String)> = files
            .into_iter()
            .filter(|p| p.file_name().is_some_and(|n| n != "device.json"))
            .map(|p| {
                let rel = p
                    .strip_prefix(&self.modules)
                    .unwrap()
                    .to_string_lossy()
                    .replace('\\', "/");
                (stamps(&rel), sha1_hex(&std::fs::read(&p).unwrap(), 40))
            })
            .collect();
        entries.sort();
        for (k, v) in entries {
            map.insert(k, v.into());
        }
        Value::Object(map)
    }
}

impl Drop for Rig {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.root);
    }
}

/// `2026-12-DEC_14_34_46` (the archive stamp) as `<stamp>`.
fn stamps(text: &str) -> String {
    let bytes = text.as_bytes();
    let digit = |i: usize| bytes.get(i).is_some_and(u8::is_ascii_digit);
    let upper = |i: usize| bytes.get(i).is_some_and(u8::is_ascii_uppercase);
    let at = |i: usize, c: u8| bytes.get(i) == Some(&c);
    let mut out = String::new();
    let mut i = 0;
    while i < bytes.len() {
        let found = digit(i)
            && digit(i + 1)
            && digit(i + 2)
            && digit(i + 3)
            && at(i + 4, b'-')
            && digit(i + 5)
            && digit(i + 6)
            && at(i + 7, b'-')
            && upper(i + 8)
            && upper(i + 9)
            && upper(i + 10)
            && at(i + 11, b'_')
            && digit(i + 12)
            && digit(i + 13)
            && at(i + 14, b'_')
            && digit(i + 15)
            && digit(i + 16)
            && at(i + 17, b'_')
            && digit(i + 18)
            && digit(i + 19);
        // The program's own stamp since the full check 2026-12-14: `2026-03-07_04_05_06`.
        let numbered = digit(i)
            && digit(i + 1)
            && digit(i + 2)
            && digit(i + 3)
            && at(i + 4, b'-')
            && digit(i + 5)
            && digit(i + 6)
            && at(i + 7, b'-')
            && digit(i + 8)
            && digit(i + 9)
            && at(i + 10, b'_')
            && digit(i + 11)
            && digit(i + 12)
            && at(i + 13, b'_')
            && digit(i + 14)
            && digit(i + 15)
            && at(i + 16, b'_')
            && digit(i + 17)
            && digit(i + 18);
        if found || numbered {
            out.push_str("<stamp>");
            i += if found { 20 } else { 19 };
        } else {
            let c = text[i..].chars().next().unwrap();
            out.push(c);
            i += c.len_utf8();
        }
    }
    out
}

fn unhex(text: &str) -> Vec<u8> {
    (0..text.len() / 2)
        .map(|i| u8::from_str_radix(&text[2 * i..2 * i + 2], 16).unwrap())
        .collect()
}

fn doc_of(text: &Value) -> Map<String, Value> {
    serde_json::from_str::<Value>(text.as_str().unwrap())
        .unwrap()
        .as_object()
        .cloned()
        .unwrap_or_default()
}

/// The staged picture folder's paths differ per run: dropped before comparing.
fn without_urls(value: &Value) -> Value {
    match value {
        Value::Object(m) => Value::Object(
            m.iter()
                .filter(|(k, _)| !matches!(k.as_str(), "photoUrl" | "url"))
                .map(|(k, v)| (k.clone(), without_urls(v)))
                .collect(),
        ),
        Value::Array(a) => Value::Array(a.iter().map(without_urls).collect()),
        other => other.clone(),
    }
}

fn sorted(value: &Value) -> Value {
    let mut items = value.as_array().cloned().unwrap_or_default();
    items.sort_by_key(ToString::to_string);
    Value::Array(items)
}

/// The files a golden names without the copies of images an import would have replaced: an
/// import never replaces one now (the same image is kept, another gets a free name).
fn without_kept_images(tree: &Value) -> Value {
    let mut tree = tree.clone();
    if let Some(files) = tree.as_object_mut() {
        files.retain(|path, _| !path.contains("/imported/pictures/"));
    }
    tree
}

#[test]
fn every_call_of_the_python_backend_gives_the_same_answer_and_leaves_the_same_files() {
    let rig = Rig::new();
    let golden: Value = serde_json::from_str(GOLDEN).unwrap();
    let packs = golden["packs"].as_object().unwrap();
    // A pack made from the Left stick's with another name and id exists before the calls.
    std::fs::write(
        rig.exports.join("fresh.gmap"),
        unhex(packs["fresh"].as_str().unwrap()),
    )
    .unwrap();
    let b = &rig.backend;
    let mut bad: Vec<String> = Vec::new();
    for call in golden["calls"].as_array().unwrap() {
        let method = call["method"].as_str().unwrap();
        let args = call["args"].as_array().unwrap();
        let py = &call["out"];
        let s = |i: usize| rig.real(args[i].as_str().unwrap_or_default());
        let rust: Value = match method {
            "_items" => continue,
            "shown_name_of" => json!(b.shown_name_of(&s(0), &s(1)).unwrap()),
            "module_file" => json!(b.module_file(&s(0), &s(1)).unwrap()),
            "direction_for" => json!(b.direction_for(&s(0), &s(1)).unwrap()),
            "match_device" => json!(b.match_device(&s(0), args[1].as_str()).unwrap()),
            "known_devices" => json!(b.known_devices().unwrap()),
            "folder_name_for" => json!(b.folder_name_for(&s(0)).unwrap()),
            "damage_of" => json!(b.damage_of(&s(0)).unwrap()),
            "is_file" => json!(b.is_file(&s(0)).unwrap()),
            "is_inside" => json!(b.is_inside(&s(0)).unwrap()),
            "file_size" => match b.file_size(&s(0)) {
                Ok(n) => json!(n),
                Err(e) => json!({"raised": format!("FileNotFoundError: {}", e.detail())}),
            },
            "export_refusal" => json!(b.export_refusal(&s(0)).unwrap()),
            "read_module" => json!(b.read_module(&s(0)).unwrap()),
            "named_refs" => {
                let refs = b.named_refs(&doc_of(&args[0])).unwrap();
                if sorted(&json!(refs)) != sorted(py) {
                    bad.push(format!("named_refs: Python {py} Rust {refs:?}"));
                }
                continue;
            }
            "shown_photo_ref" => json!(b.shown_photo_ref(&s(0), &s(1), &doc_of(&args[2])).unwrap()),
            "resolve" => json!(b.resolve(&s(0), &s(1), &s(2)).unwrap()),
            "profile_inputs" => {
                // The profile owner always has a profile open: no inputs, not "no profile".
                let got = b.profile_inputs(&s(0)).unwrap();
                assert!(py.is_null() && got.as_ref().is_none_or(Vec::is_empty));
                continue;
            }
            "can_undo_import" => json!(b.can_undo_import().unwrap()),
            "drop_import_undo" => {
                b.drop_import_undo().unwrap();
                Value::Null
            }
            "assemble" | "plan_pack" => {
                let modes: Option<Vec<String>> = args[1]
                    .as_str()
                    .map(|m| serde_json::from_str::<Vec<String>>(m).unwrap());
                let notes = doc_of(&args[2]);
                let got = if method == "assemble" {
                    b.assemble(&s(0), modes.as_deref(), &notes, &s(3))
                } else {
                    b.plan_pack(&s(0), modes.as_deref(), &notes, &s(3))
                }
                .unwrap();
                match got {
                    Assembled::Refused(text) => json!([text, 0]),
                    Assembled::Built(n) => json!([null, n]),
                }
            }
            "save_pack" | "write_pack" => {
                let dest = s(1);
                let handle = args[0].as_u64().unwrap();
                let got = if method == "save_pack" {
                    b.save_pack(handle, &dest)
                } else {
                    b.write_pack(handle, &dest)
                }
                .unwrap();
                // What the later calls read is the pack the old program made.
                if let Some(name) = Path::new(&dest).file_stem().and_then(|n| n.to_str()) {
                    if let Some(hex) = packs.get(name) {
                        std::fs::write(&dest, unhex(hex.as_str().unwrap())).unwrap();
                    }
                }
                got
            }
            "export_failure" => json!(b.export_failure(&s(0), &s(1)).unwrap()),
            "describe_zip" => b.describe_zip(&s(0)).unwrap(),
            "preview_import" => b
                .preview_import(&s(0), &s(1), &doc_of(&args[2]), &s(3))
                .unwrap(),
            "preview_new" => b.preview_new(&s(0), &s(1), &doc_of(&args[2])).unwrap(),
            "apply_zip" => b.apply_zip(&s(0), &s(1), &doc_of(&args[2]), &s(3)).unwrap(),
            "import_as_new" => b.import_as_new(&s(0), &s(1), &doc_of(&args[2])).unwrap(),
            "undo_import" => b.undo_import(args[0].as_bool().unwrap()).unwrap(),
            other => panic!("unknown call {other}"),
        };
        if method == "known_devices" || method == "match_device" {
            // `label` is on the rows of known_devices() only; compared as the old program gave it.
        }
        // The rows the store answers otherwise on purpose now (`row_now` says which and why).
        let py = &match method {
            "known_devices" => py.as_array().unwrap().iter().filter_map(row_now).collect(),
            "match_device" if py.is_object() => row_now(py).unwrap(),
            // A file that is no zip: "This isn't a device file." (08 S79a).
            "describe_zip" if s(0).ends_with("module.json") => {
                json!("This isn't a device file.")
            }
            _ => py.clone(),
        };
        let (mut mine, mut theirs) = (without_urls(&rig.norm(&rust)), without_urls(py));
        // The owner always has a profile open (the old program's harness had none); and the `.gmap`
        // written here has the rig's `app` and `exportedAt` ("test", a fixed time), not
        // the golden's real ones, so its size text differs; the bytes are proven against
        // The old program's in core `stores::pack_bytes_tests`.
        for doc in [&mut mine, &mut theirs] {
            if let Some(map) = doc.as_object_mut() {
                map.remove("profileOpen");
                // Gripe 11 (08 S116): the old program's answers have no "unchanged"; none of these
                // imports is one that changes nothing (checked below).
                map.remove("unchanged");
                // Not in the old program's answers: what the window asks before and after (D-XI-FIXES).
                for key in [
                    "refused",
                    "missingOsc",
                    "oscTargets",
                    "otherDevices",
                    "wrongModes",
                    "facts",
                    "match",
                    "deviceHasFolder",
                    "wireLines",
                ] {
                    map.remove(key);
                }
                if matches!(method, "save_pack" | "write_pack") {
                    map.remove("sizeText");
                }
            }
        }
        if matches!(method, "preview_import" | "preview_new") {
            assert_eq!(rust["profileOpen"], json!(true));
            assert_eq!(rust["unchanged"], json!(false));
        }
        if mine != theirs {
            bad.push(format!(
                "{method} {args:?}\n  Python {theirs}\n  Rust   {mine}"
            ));
        }
        if !call["tree"].is_null() {
            let (mine, theirs) = (rig.tree(), without_kept_images(&call["tree"]));
            if mine != theirs {
                bad.push(format!(
                    "{method} {args:?}: files differ\n  Python {theirs}\n  Rust   {mine}"
                ));
            }
        }
    }
    assert!(
        bad.is_empty(),
        "{} calls differ:\n{}",
        bad.len(),
        bad.iter().take(8).cloned().collect::<Vec<_>>().join("\n")
    );
    // The signals the window's owners send: an import, a Restore Import, and so on.
    assert!(!rig.os.announced.lock().unwrap().is_empty());
}

/// The golden's pack of the Left stick, written where the races import from.
fn left_pack(rig: &Rig) -> String {
    let golden: Value = serde_json::from_str(GOLDEN).unwrap();
    let path = rig.exports.join("left-race.gmap");
    std::fs::write(&path, unhex(golden["packs"]["left"].as_str().unwrap())).unwrap();
    path.display().to_string()
}

fn everything() -> Map<String, Value> {
    doc_of(&json!(
        r#"{"items": ["in.checks", "in.layout", "pic:photo.jpg"], "outputs": {}, "createLogical": false}"#
    ))
}

#[test]
fn two_imports_at_once_both_finish_and_the_last_can_be_restored() {
    let rig = Rig::new();
    let pack = left_pack(&rig);
    let backend = Arc::clone(&rig.backend);
    let results: Vec<Value> = std::thread::scope(|scope| {
        let handles: Vec<_> = (0..2)
            .map(|_| {
                let (backend, pack) = (Arc::clone(&backend), pack.clone());
                scope.spawn(move || {
                    backend
                        .apply_zip(&pack, "Right stick", &everything(), "")
                        .unwrap()
                })
            })
            .collect();
        handles.into_iter().map(|h| h.join().unwrap()).collect()
    });
    assert!(
        results.iter().all(|r| r["ok"] == json!(true)),
        "{results:?}"
    );
    assert!(backend.can_undo_import().unwrap());
    let undone = backend.undo_import(false).unwrap();
    assert_eq!(undone["ok"], json!(true), "{undone}");
    // Only the last import was kept for Undo.
    assert!(!backend.can_undo_import().unwrap());
}

#[test]
fn the_export_thread_writes_while_an_import_runs() {
    let rig = Rig::new();
    let pack = left_pack(&rig);
    let notes = doc_of(&json!(r#"{"author": "Pat", "note": "race"}"#));
    let Assembled::Built(plan) = rig
        .backend
        .plan_pack(
            "Left stick",
            None,
            &notes,
            "97b77b40-07d8-11f0-8028-444553540000",
        )
        .unwrap()
    else {
        panic!("the plan was refused");
    };
    let (tx, rx) = std::sync::mpsc::channel();
    let dest = rig.exports.join("raced.gmap").display().to_string();
    rig.backend
        .start_export(
            plan,
            &dest,
            Box::new(move |_backend, written| {
                let _ = tx.send(written);
            }),
        )
        .unwrap();
    let imported = rig
        .backend
        .apply_zip(&pack, "Right stick", &everything(), "")
        .unwrap();
    assert_eq!(imported["ok"], json!(true), "{imported}");
    let written = rx
        .recv_timeout(std::time::Duration::from_secs(20))
        .expect("the export finished")
        .unwrap();
    assert_eq!(written["ok"], json!(true), "{written}");
    assert!(Path::new(&dest).is_file());
}

/// Export Device, then an Import preview, of a device known only by its module file (not
/// plugged in, not in the open profile; walk C's OSC device), over the program's own owners
/// (the module store over `ProgramOutside`, the one open profile). Fails (times out) on the
/// old code: the plan runs with the open profile lent out (`AppPackOwners::with_profile`),
/// asks the store for the device by name, and the store's known devices read the open
/// profile's device list through `ProfileHost::with_open` again on the same thread, which
/// waited forever on the lock it already held (F-EXPORTHANG; the Qt thread froze and every
/// other thread waited on it). The Import preview's target match took the same path. Over
/// the running program's owners, so built with the Qt program (feature qt).
#[cfg(feature = "qt")]
#[test]
fn a_device_known_only_by_its_module_file_exports_and_previews_without_hanging() {
    let w = crate::program_screens::tests::world("pack-unplugged");
    let library = w.install();
    let folder = w.dir.join("modules").join("OSC");
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::write(
        folder.join("module.json"),
        r#"{"kind": "control.hardware", "device": "OSC", "direction": "source", "inputs": []}"#,
    )
    .unwrap();
    // The device folder holds its id as the store writes it (rules check MODULES-NO-ID):
    // OSC's fixed id in the files' form (`store.id_key`), the key its folder is found by.
    let id = gremlin_core::modules::stored_guid_key(gremlin_core::modules::UUID_OSC);
    std::fs::write(folder.join("device.json"), json!({ "id": id }).to_string()).unwrap();
    let dest = w.dir.join("osc.gmap").display().to_string();
    let backend = RustPackBackend::new(Arc::clone(&library.pack_owners) as Arc<dyn PackOwners>);
    let (tx, rx) = std::sync::mpsc::channel();
    let worker = Arc::clone(&backend);
    let worker_dest = dest.clone();
    std::thread::spawn(move || {
        let planned = worker.plan_pack("OSC", None, &Map::new(), "");
        let written = match planned {
            Ok(Assembled::Built(plan)) => worker.write_pack(plan, &worker_dest),
            other => Err(gremlin_ui::device_pack_window::PackError::Internal(
                format!("the plan: {other:?}"),
            )),
        };
        let selection = doc_of(&json!(
            r#"{"items": [], "outputs": {}, "createLogical": false}"#
        ));
        let previewed = worker.preview_import(&worker_dest, "OSC", &selection, "");
        let _ = tx.send((written, previewed));
    });
    let (written, previewed) = rx
        .recv_timeout(std::time::Duration::from_secs(20))
        .expect("Export and the Import preview returned (not waiting on the lent profile)");
    let written = written.unwrap();
    assert_eq!(written["ok"], json!(true), "{written}");
    assert!(Path::new(&dest).is_file());
    assert!(previewed.is_ok(), "{previewed:?}");
    w.finish();
}
