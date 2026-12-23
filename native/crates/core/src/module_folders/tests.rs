// SPDX-License-Identifier: GPL-3.0-only

//! The device-folder writers against the old program store's own results
//! (saved answers, kept by hand, made by 4cb9187a's the old program): each
//! case's result, the events in order (trace line, folder index reset, burst notice, claims
//! refresh) and the folder's files afterwards.

use std::path::Path;
use std::sync::{Arc, Mutex};

use serde_json::{json, Value};

use super::*;
use crate::clock::VirtualClock;
use crate::module_store::{ModuleHistoryPort, ModuleStoreHooks, NoHooks};
use crate::modules::DeviceContext;

type Events = Arc<Mutex<Vec<Value>>>;

struct Hooks {
    events: Events,
    root: PathBuf,
}

impl Hooks {
    fn shown(&self, path: &Path) -> String {
        path.to_string_lossy()
            .replace(self.root.to_string_lossy().as_ref(), "<root>")
            .replace('\\', "/")
    }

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
            self.shown(path),
            result
        ]));
    }
    fn saved(&self) {
        self.push(json!(["saved"]));
    }
    fn dirs_changed(&self) {
        self.push(json!(["dirs_changed"]));
    }
    fn notify_module_files(&self) {
        self.push(json!(["notify"]));
    }
    fn warn(&self, message: &str) {
        self.push(json!(["log", "WARNING", self.shown(Path::new(message))]));
    }
}

/// History as the golden run saw it: a module file is `<root>/<Folder>/module.json`.
struct History(PathBuf);

impl ModuleHistoryPort for History {
    fn is_module_file(&self, path: &Path) -> bool {
        path.file_name().is_some_and(|n| n == "module.json")
            && path.parent().and_then(Path::parent) == Some(self.0.as_path())
    }
    fn text_before(&self, _path: &Path) -> Option<String> {
        None
    }
    fn before_change(&self, _path: &Path) {}
    fn note_write(&self, _path: &Path, _text: &str, _old: Option<&str>) {}
    fn deleting(
        &self,
        _path: &Path,
        _moved_to: Option<&Path>,
        delete: &mut dyn FnMut() -> std::io::Result<()>,
    ) -> std::io::Result<()> {
        delete()
    }
}

fn tree(root: &Path) -> serde_json::Map<String, Value> {
    fn walk(dir: &Path, root: &Path, out: &mut Vec<(String, String)>) {
        let mut entries: Vec<_> = std::fs::read_dir(dir)
            .unwrap()
            .map(|e| e.unwrap().path())
            .collect();
        entries.sort();
        for path in entries {
            let rel = path
                .strip_prefix(root)
                .unwrap()
                .to_string_lossy()
                .replace('\\', "/");
            if path.is_dir() {
                out.push((rel, "<dir>".to_owned()));
                walk(&path, root, out);
            } else {
                out.push((rel, std::fs::read_to_string(&path).unwrap()));
            }
        }
    }
    let mut found = Vec::new();
    walk(root, root, &mut found);
    found.sort();
    found.into_iter().map(|(k, v)| (k, json!(v))).collect()
}

#[test]
fn every_case_ends_as_the_python_store_ended_it() {
    let cases: Vec<Value> = serde_json::from_str(include_str!("testdata/expected.json")).unwrap();
    assert_eq!(cases.len(), 15);
    for case in cases {
        let name = case["name"].as_str().unwrap();
        let dir = std::env::temp_dir().join(format!("gp-folders-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let root = dir.join("modules");
        std::fs::create_dir_all(&root).unwrap();
        for (rel, text) in case["setup"].as_object().unwrap() {
            let target = root.join(rel);
            std::fs::create_dir_all(target.parent().unwrap()).unwrap();
            std::fs::write(&target, text.as_str().unwrap()).unwrap();
        }
        let events: Events = Arc::default();
        let store = ModuleStore::with_history(
            Arc::new(History(root.clone())),
            Arc::new(VirtualClock::starting_now()),
            Arc::new(Hooks {
                events: Arc::clone(&events),
                root: root.clone(),
            }),
        );
        let hooks = Hooks {
            events: Arc::clone(&events),
            root: root.clone(),
        };
        let ctx = DeviceContext::default();
        let mut results = Vec::new();
        for op in case["ops"].as_array().unwrap() {
            let s = |i: usize| op[i].as_str().unwrap();
            let result = match s(0) {
                "ensure" => {
                    let path = ensure_device_dir(&store, &root, &ctx, s(1), s(2)).unwrap();
                    json!(hooks.shown(&path))
                }
                "sync" => {
                    sync_dir_name(&store, &root, &ctx, s(1), s(2));
                    Value::Null
                }
                "rename" => {
                    let (ok, why) = rename_device_dir(&store, &root, &ctx, s(1), s(2), s(3));
                    json!([ok, hooks.shown(Path::new(&why))])
                }
                "delete" => json!(delete(
                    &store,
                    &root,
                    &ctx,
                    s(1),
                    s(2),
                    op[3].as_bool().unwrap(),
                    s(4)
                )),
                other => panic!("{other}"),
            };
            results.push(result);
        }
        assert_eq!(Value::Array(results), case["results"], "{name}: results");
        assert_eq!(
            Value::Array(events.lock().unwrap().clone()),
            case["events"],
            "{name}: events"
        );
        assert_eq!(Value::Object(tree(&root)), case["tree"], "{name}: files");
        let _ = std::fs::remove_dir_all(&dir);
    }
}

#[test]
fn a_store_with_no_hooks_still_writes_the_id_file() {
    let dir = std::env::temp_dir().join(format!("gp-folders-nohooks-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let store = ModuleStore::with_history(
        Arc::new(History(dir.clone())),
        Arc::new(VirtualClock::starting_now()),
        Arc::new(NoHooks),
    );
    let path = ensure_device_dir(
        &store,
        &dir,
        &DeviceContext::default(),
        "Stick",
        "{AAAAAAAA-0000-4000-8000-000000000001}",
    )
    .unwrap();
    assert!(path.join("device.json").is_file());
    let _ = std::fs::remove_dir_all(&dir);
}

/// List 10 (03 S109): a plugged-in stick's real numbers of buttons, axes and hats go into its
/// folder's `device.json`, once: nothing is written when they are held already, a rewrite of
/// the id file keeps them, and the module file is not touched (no History line, nothing
/// unsaved).
#[test]
fn a_seen_stick_stores_its_control_numbers_once_and_only_in_the_id_file() {
    let dir = std::env::temp_dir().join(format!("gp-folders-controls-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let events: Events = Arc::default();
    let store = ModuleStore::with_history(
        Arc::new(History(dir.clone())),
        Arc::new(VirtualClock::starting_now()),
        Arc::new(Hooks {
            events: Arc::clone(&events),
            root: dir.clone(),
        }),
    );
    let guid = "{AAAAAAAA-0000-4000-8000-000000000001}";
    let mut ctx = DeviceContext::default();
    ctx.counts.insert(crate::modules::guid_key(guid), (4, 2, 1));
    let path = ensure_device_dir(&store, &dir, &ctx, "Stick", guid).unwrap();
    assert_eq!(crate::modules::stored_controls(&path), Some((4, 2, 1)));
    assert!(!path.join("module.json").exists(), "no module file written");
    let saved = |events: &Events| {
        events
            .lock()
            .unwrap()
            .iter()
            .filter(|e| e[0] == "saved")
            .count()
    };
    assert_eq!(saved(&events), 0, "not a module save");
    // Seen again with the same numbers: no write at all.
    events.lock().unwrap().clear();
    sync_dir_name(&store, &dir, &ctx, "Stick", guid);
    ensure_device_dir(&store, &dir, &ctx, "Stick", guid).unwrap();
    assert!(
        events.lock().unwrap().is_empty(),
        "{:?}",
        events.lock().unwrap()
    );
    // The id file rewritten (a rename) keeps them.
    store
        .write_id(&path, &crate::modules::stored_guid_key(guid), "Stick")
        .unwrap();
    assert_eq!(crate::modules::stored_controls(&path), Some((4, 2, 1)));
    // New numbers replace them, with which axes they are (03 S151), also when only those are new.
    ctx.counts.insert(crate::modules::guid_key(guid), (8, 2, 1));
    sync_dir_name(&store, &dir, &ctx, "Stick", guid);
    assert_eq!(crate::modules::stored_controls(&path), Some((8, 2, 1)));
    assert_eq!(crate::modules::stored_axis_ids(&path), None);
    ctx.axis_ids
        .insert(crate::modules::guid_key(guid), vec![2, 7]);
    sync_dir_name(&store, &dir, &ctx, "Stick", guid);
    assert_eq!(crate::modules::stored_controls(&path), Some((8, 2, 1)));
    assert_eq!(crate::modules::stored_axis_ids(&path), Some(vec![2, 7]));
    let _ = std::fs::remove_dir_all(&dir);
}

/// List 10 (gripe 10): the numbers of a stick are never written into a folder of another
/// stick (two sticks of one name), and a stick that gets a new folder although a folder of its
/// name exists says why in the system log. Fails on the old code, which wrote the numbers into
/// whatever folder it was handed and logged nothing.
#[test]
fn a_twin_never_writes_its_numbers_into_the_other_sticks_folder() {
    let dir = std::env::temp_dir().join(format!("gp-folders-twin-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let events: Events = Arc::default();
    let store = ModuleStore::with_history(
        Arc::new(History(dir.clone())),
        Arc::new(VirtualClock::starting_now()),
        Arc::new(Hooks {
            events: Arc::clone(&events),
            root: dir.clone(),
        }),
    );
    let first = "{AAAAAAAA-0000-4000-8000-000000000001}";
    let twin = "{BBBBBBBB-0000-4000-8000-000000000002}";
    let mut ctx = DeviceContext::default();
    ctx.counts
        .insert(crate::modules::guid_key(first), (4, 2, 1));
    let own = ensure_device_dir(&store, &dir, &ctx, "Stick", first).unwrap();
    assert_eq!(crate::modules::stored_controls(&own), Some((4, 2, 1)));
    // The twin, handed the first stick's folder (a stale id), leaves its numbers out.
    ctx.counts.insert(crate::modules::guid_key(twin), (8, 3, 2));
    note_controls(&store, &own, &ctx, "Stick", twin);
    assert_eq!(crate::modules::stored_controls(&own), Some((4, 2, 1)));
    // It gets a folder of its own, and the log says why it did not take the one of its name.
    let made = ensure_device_dir(&store, &dir, &ctx, "Stick", twin).unwrap();
    assert_ne!(made, own);
    assert_eq!(crate::modules::stored_controls(&made), Some((8, 3, 2)));
    assert!(events.lock().unwrap().iter().any(|e| e[0] == "log"
        && e[2]
            .as_str()
            .is_some_and(|t| t.contains("gets a new folder although the folder Stick exists"))));
    let _ = std::fs::remove_dir_all(&dir);
}

/// R9 (J1-E): a folder that can't be removed gives the text `shutil.rmtree` gives, naming
/// the inner file that failed, and leaves what `rmtree` leaves (a read-only file and a file
/// held open are refused; the files of folders walked before are gone).
#[cfg(windows)] // share_mode and the read-only refusal are Windows file behaviour
#[test]
fn a_failed_folder_delete_names_the_inner_file_as_rmtree_does() {
    use std::os::windows::fs::OpenOptionsExt;
    let cases: Vec<Value> =
        serde_json::from_str(include_str!("testdata/rmtree_expected.json")).unwrap();
    assert_eq!(cases.len(), 5);
    for case in cases {
        let name = case["name"].as_str().unwrap();
        let root = std::env::temp_dir().join(format!("gp-rmtree-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let base = root.join(name);
        std::fs::create_dir_all(&base).unwrap();
        for (rel, text) in case["setup"].as_object().unwrap() {
            let target = base.join(rel);
            std::fs::create_dir_all(target.parent().unwrap()).unwrap();
            std::fs::write(&target, text.as_str().unwrap()).unwrap();
        }
        for rel in case["readonly"].as_array().unwrap() {
            let file = base.join(rel.as_str().unwrap());
            let mut permissions = std::fs::metadata(&file).unwrap().permissions();
            permissions.set_readonly(true);
            std::fs::set_permissions(&file, permissions).unwrap();
        }
        // The old program's `open()` shares read and write, not delete.
        let held = case["held"].as_str().unwrap();
        let handle = (!held.is_empty()).then(|| {
            std::fs::OpenOptions::new()
                .read(true)
                .share_mode(3)
                .open(base.join(held))
                .unwrap()
        });
        let result = py_rmtree(&base.join(case["target"].as_str().unwrap()));
        drop(handle);
        let shown = |text: &str| {
            text.replace("\\\\", "/")
                .replace('\\', "/")
                .replace(&root.to_string_lossy().replace('\\', "/"), "<root>")
        };
        assert_eq!(
            shown(&result.err().map(|f| f.full).unwrap_or_default()),
            case["result"].as_str().unwrap(),
            "{name}: text"
        );
        let mut left: Vec<String> = Vec::new();
        if base.exists() {
            fn walk(dir: &Path, base: &Path, out: &mut Vec<String>) {
                let rel = dir
                    .strip_prefix(base)
                    .unwrap()
                    .to_string_lossy()
                    .replace('\\', "/");
                out.push(format!("{}/", if rel.is_empty() { "." } else { &rel }));
                for entry in std::fs::read_dir(dir).unwrap().flatten() {
                    let path = entry.path();
                    if path.is_dir() {
                        walk(&path, base, out);
                    } else {
                        out.push(
                            path.strip_prefix(base)
                                .unwrap()
                                .to_string_lossy()
                                .replace('\\', "/"),
                        );
                    }
                }
            }
            walk(&base, &base, &mut left);
            left.sort();
        }
        let want: Vec<String> = case["tree"]
            .as_array()
            .map(|a| a.iter().map(|v| v.as_str().unwrap().to_owned()).collect())
            .unwrap_or_default();
        assert_eq!(left, want, "{name}: what is left");
        // Remove the read-only file again before cleaning up.
        for rel in case["readonly"].as_array().unwrap() {
            let file = base.join(rel.as_str().unwrap());
            if let Ok(meta) = std::fs::metadata(&file) {
                let mut permissions = meta.permissions();
                // Windows only: this clears the read-only attribute, as intended.
                #[allow(clippy::permissions_set_readonly_false)]
                permissions.set_readonly(false);
                let _ = std::fs::set_permissions(&file, permissions);
            }
        }
        let _ = std::fs::remove_dir_all(&root);
    }
}

/// 03 S152: deleting a device (its whole folder) takes the sounds it keeps with it.
#[test]
fn deleting_a_device_folder_takes_its_sounds() {
    let base = std::env::temp_dir().join(format!("gremlin-rmtree-sounds-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&base);
    let sounds = base.join("Stick").join("sounds");
    std::fs::create_dir_all(&sounds).unwrap();
    std::fs::write(sounds.join("beep.wav"), b"RIFF").unwrap();
    py_rmtree(&base.join("Stick")).unwrap();
    assert!(!base.join("Stick").exists());
    let _ = std::fs::remove_dir_all(&base);
}
