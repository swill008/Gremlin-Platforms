// SPDX-License-Identifier: GPL-3.0-only

//! The host's file writer (15 S27) over folders in the test temp folder only: no real
//! Elite folder, no Recycle Bin (the fake world deletes), History in a temp folder.
//! Every test fails on the old code: there was no file writer (`files.rs` is new).

use std::io;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock, Weak};

use gremlin_core::clock::SystemClock;
use gremlin_core::history::{
    Entry, FolderFiles, History, HistoryHost, KeptFiles, PLUGIN_FILE_KIND,
};
use gremlin_core::plugins::PluginLibrary;
use gremlin_core::sync::lock;
use serde_json::{json, Value};

use super::*;
use crate::plugin_host::{HostSetup, HostWorld, Loader, PluginHost};
use crate::profile_host::tests::TempDir;

// ---- fakes --------------------------------------------------------------------------------

struct NoLoader;

impl Loader for NoLoader {
    fn load(&self, _dll: &Path) -> Result<Box<dyn PluginLibrary>, String> {
        Err("no DLL in these tests".into())
    }
}

#[derive(Default)]
struct World {
    /// The Recycle Bin refuses (a removal that fails).
    bin_fails: bool,
    binned: Mutex<Vec<PathBuf>>,
}

impl HostWorld for World {
    fn switched(&self, _id: &str, _name: &str, _on: bool) {}
    fn to_recycle_bin(&self, path: &Path) -> Result<(), String> {
        if self.bin_fails {
            return Err("the Recycle Bin said no".into());
        }
        lock(&self.binned).push(path.to_path_buf());
        std::fs::remove_file(path).map_err(|e| e.to_string())
    }
    fn say(&self, _text: &str) {}
    fn open_folder(&self, _folder: &Path) {}
    fn open_window(&self, _id: &str, _name: &str, _qml: &Path) -> Result<(), String> {
        Ok(())
    }
    fn profile_running(&self) -> bool {
        false
    }
    fn modes(&self) -> Value {
        json!({})
    }
    fn devices(&self) -> Value {
        json!([])
    }
    fn device_ids(&self, _guid: &str) -> Option<(u16, u16)> {
        None
    }
    fn go_to_binding(&self, _json: &str) {}
    fn event(&self, _topic: &str, _data: Value) {}
    fn vjoy_devices(&self) -> Value {
        json!([])
    }
    fn device_name(&self, _guid: &str) -> String {
        String::new()
    }
    fn vjoy_number(&self, _guid: &str) -> Option<u32> {
        None
    }
}

const ID: &str = "files-test";

struct Rig {
    dir: TempDir,
    host: Arc<PluginHost>,
    /// A stand-in for the game's Bindings folder, in the temp folder.
    binds: PathBuf,
}

fn rig_with(world: World, test_mode: bool, writes: &[&str]) -> Rig {
    rig_manifest(world, test_mode, json!({ "writes": writes }))
}

/// A rig whose manifest also holds `extra` (`writes`, `writesTyped`).
fn rig_manifest(world: World, test_mode: bool, extra: Value) -> Rig {
    let dir = TempDir::new("plugin-files");
    let user = dir.0.join("user");
    let folder = user.join(ID);
    std::fs::create_dir_all(folder.join("ui")).unwrap();
    let mut manifest = json!({
        "interface": 1, "id": ID, "name": "Files Test", "version": "1.0.0",
        "dll": "p.dll", "qml": "ui/Main.qml",
    });
    manifest
        .as_object_mut()
        .unwrap()
        .extend(extra.as_object().unwrap().clone());
    std::fs::write(folder.join("plugin.json"), manifest.to_string()).unwrap();
    std::fs::write(folder.join("p.dll"), b"not a dll").unwrap();
    std::fs::write(
        folder.join("ui").join("Main.qml"),
        b"import QtQuick\nItem {}\n",
    )
    .unwrap();
    let binds = dir.0.join("Bindings");
    std::fs::create_dir_all(&binds).unwrap();
    let host = PluginHost::new(HostSetup {
        shipped: dir.0.join("shipped"),
        user,
        test_mode,
        program_version: "2.0.0".into(),
        loader: Arc::new(NoLoader),
        clock: Arc::new(SystemClock),
        world: Arc::new(world),
    });
    host.refresh();
    assert!(host.found(ID).is_some(), "the test plugin is found");
    Rig { dir, host, binds }
}

fn rig() -> Rig {
    rig_with(World::default(), true, &[])
}

fn b64(bytes: &[u8]) -> String {
    base64::engine::general_purpose::STANDARD.encode(bytes)
}

fn file(path: &Path, bytes: &[u8], hash: &str) -> Value {
    json!({"path": path.display().to_string(), "bytes_b64": b64(bytes), "expectHash": hash})
}

fn plan(files: Vec<Value>, label: &str) -> String {
    json!({"files": files, "label": label}).to_string()
}

fn parsed(text: &str) -> Value {
    serde_json::from_str(text).unwrap()
}

fn backups(rig: &Rig) -> Vec<PathBuf> {
    let folder = data_folder(&rig.host.setup.user, ID).join(BACKUPS);
    let mut found: Vec<PathBuf> = std::fs::read_dir(folder)
        .map(|r| r.filter_map(Result::ok).map(|e| e.path()).collect())
        .unwrap_or_default();
    found.sort();
    found
}

// ---- History over a temp folder, its Restore through the writer -----------------------------

#[derive(Default)]
struct Hist {
    host: OnceLock<Weak<PluginHost>>,
}

impl HistoryHost for Hist {
    fn local_offset(&self, _at: f64) -> i64 {
        0
    }
    fn module_text(&self, _doc: &Entry, _shown: Option<&[String]>) -> String {
        String::new()
    }
    fn entry_title(&self, name: &str, _key: &str) -> String {
        name.into()
    }
    fn shown_choice(&self, _s: &str, _g: &str, _n: &str, _v: &Value) -> String {
        String::new()
    }
    fn settings_history_title(&self, _keys: &[String]) -> String {
        String::new()
    }
    fn library_text(&self, _side: Option<&Entry>) -> String {
        String::new()
    }
    fn restore_library(&self, _e: &Entry, _s: Option<&Entry>) -> (bool, String) {
        (false, String::new())
    }
    fn restore_plugin_files(
        &self,
        entry: &Entry,
        which: &str,
        kept: &dyn KeptFiles,
    ) -> (bool, String) {
        match self.host.get().and_then(Weak::upgrade) {
            Some(host) => restore_entry(&host, entry, which, kept),
            None => (false, "no host".into()),
        }
    }
    fn restore_input(&self, _e: &Entry, _s: Option<&Entry>) -> (bool, String) {
        (false, String::new())
    }
    fn restore_module(&self, _e: &Entry, _s: &Entry, _k: &dyn KeptFiles) -> (bool, String) {
        (false, String::new())
    }
    fn settings_values(
        &self,
        _side: Option<&Entry>,
    ) -> Result<Vec<(String, String, String, Value)>, String> {
        Ok(Vec::new())
    }
    fn set_setting(&self, _s: &str, _g: &str, _n: &str, _v: &Value) {}
    fn file_exists(&self, path: &Path) -> bool {
        path.exists()
    }
    fn inside_profiles_dir(&self, _folder: &Path) -> bool {
        true
    }
    fn write_profile_copy(&self, _path: &Path, _text: &str) -> io::Result<()> {
        Ok(())
    }
}

fn with_history(rig: &Rig) -> Arc<History> {
    let hist = Arc::new(Hist::default());
    let _ = hist.host.set(Arc::downgrade(&rig.host));
    let history = Arc::new(History::new(
        Box::new(FolderFiles::new(rig.dir.0.join("history"))),
        hist,
        Arc::new(SystemClock),
    ));
    install(&rig.host, Some(Arc::clone(&history)));
    history
}

fn plugin_entries(history: &History) -> Vec<Entry> {
    history.flush();
    history
        .entries(None)
        .into_iter()
        .filter(|e| e.get("kind").and_then(Value::as_str) == Some(PLUGIN_FILE_KIND))
        .collect()
}

// ---- tests --------------------------------------------------------------------------------

/// A write backs up only the file it changes (with backup.json), writes and reads back,
/// records one History entry, and the window's Undo puts the old bytes back.
#[test]
fn apply_backs_up_writes_records_and_undoes() {
    let rig = rig();
    let history = with_history(&rig);
    let custom = rig.binds.join("Custom.4.2.binds");
    let other = rig.binds.join("Other.4.2.binds");
    std::fs::write(&custom, b"\xEF\xBB\xBFold\r\n").unwrap();
    std::fs::write(&other, b"untouched").unwrap();
    let reply = parsed(&apply_files(
        &rig.host,
        ID,
        &plan(
            vec![file(
                &custom,
                b"new\r\n",
                &sha256_hex(b"\xEF\xBB\xBFold\r\n"),
            )],
            "Rebind Landing Gear in Elite",
        ),
    ));
    assert_eq!(reply["ok"], true, "{reply}");
    assert_eq!(std::fs::read(&custom).unwrap(), b"new\r\n");
    let made = backups(&rig);
    assert_eq!(made.len(), 1);
    assert!(is_backup_name(
        &made[0].file_name().unwrap().to_string_lossy()
    ));
    assert_eq!(reply["backup"], made[0].display().to_string());
    assert_eq!(
        std::fs::read(made[0].join("Custom.4.2.binds")).unwrap(),
        b"\xEF\xBB\xBFold\r\n"
    );
    assert!(
        !made[0].join("Other.4.2.binds").exists(),
        "only the changed file is copied"
    );
    let info = parsed(&std::fs::read_to_string(made[0].join(BACKUP_JSON)).unwrap());
    assert_eq!(info["label"], "Rebind Landing Gear in Elite");
    assert_eq!(info["files"][0]["sha256After"], sha256_hex(b"new\r\n"));
    let entries = plugin_entries(&history);
    assert_eq!(entries.len(), 1, "one History entry");
    assert_eq!(entries[0]["title"], "Rebind Landing Gear in Elite");
    assert!(can_undo(&rig.host, ID));

    let reply = parsed(&undo_files(&rig.host, ID));
    assert_eq!(reply["ok"], true, "{reply}");
    assert_eq!(std::fs::read(&custom).unwrap(), b"\xEF\xBB\xBFold\r\n");
    assert_eq!(std::fs::read(&other).unwrap(), b"untouched");
    assert!(!can_undo(&rig.host, ID));
    assert_eq!(parsed(&undo_files(&rig.host, ID))["ok"], false);
}

/// A file that changed since the plugin read it is not written, and no backup is made.
#[test]
fn a_stale_hash_writes_nothing() {
    let rig = rig();
    let custom = rig.binds.join("Custom.4.2.binds");
    std::fs::write(&custom, b"changed by the game").unwrap();
    let reply = parsed(&apply_files(
        &rig.host,
        ID,
        &plan(
            vec![file(&custom, b"new", &sha256_hex(b"what the plugin read"))],
            "Rebind",
        ),
    ));
    assert_eq!(reply["ok"], false);
    assert!(reply["error"]
        .as_str()
        .unwrap()
        .contains("changed since it was read"));
    assert_eq!(std::fs::read(&custom).unwrap(), b"changed by the game");
    assert!(backups(&rig).is_empty());
    assert!(!can_undo(&rig.host, ID));
}

/// Paths are checked before anything is written: no `..`, no relative path, a missing
/// folder, a folder the manifest lists as a real `writes` folder (test mode never writes
/// there), and with real mode off outside test mode nothing at all.
#[test]
fn paths_outside_the_allowed_folders_are_refused() {
    let dir = TempDir::new("plugin-files-real");
    let real = dir.0.join("RealBindings");
    std::fs::create_dir_all(&real).unwrap();
    let real_text = real.display().to_string();
    let rig = rig_with(World::default(), true, &[real_text.as_str()]);
    let refuse = |path: &Path| {
        let reply = parsed(&apply_files(
            &rig.host,
            ID,
            &plan(vec![file(path, b"x", "")], "x"),
        ));
        assert_eq!(reply["ok"], false, "{} must be refused", path.display());
        assert!(!path.exists() || path.is_dir());
    };
    refuse(real.join("Custom.4.2.binds").as_path());
    refuse(rig.binds.join("..").join("escape.binds").as_path());
    refuse(Path::new("relative.binds"));
    refuse(rig.binds.join("missing").join("a.binds").as_path());
    refuse(rig.binds.join("x.binds:stream").as_path());
    assert!(backups(&rig).is_empty());

    let real_off = rig_with(World::default(), false, &[real_text.as_str()]);
    let path = real_off.binds.join("a.binds");
    let reply = parsed(&apply_files(
        &real_off.host,
        ID,
        &plan(vec![file(&path, b"x", "")], "x"),
    ));
    assert_eq!(reply["ok"], false);
    assert!(!path.exists());
}

/// Make Active's shape: a new file first, the switch last; Undo puts the switch back first
/// and removes the added file (to the Recycle Bin).
#[test]
fn an_added_file_is_removed_by_undo() {
    let rig = rig();
    let added = rig.binds.join("Mining.4.2.binds");
    let start = rig.binds.join("StartPreset.4.start");
    std::fs::write(&start, b"Custom\nCustom\nCustom\nCustom").unwrap();
    let reply = parsed(&apply_files(
        &rig.host,
        ID,
        &plan(
            vec![
                file(&added, b"<Root PresetName=\"Mining\"/>", ""),
                file(
                    &start,
                    b"Mining\nMining\nMining\nCustom",
                    &sha256_hex(b"Custom\nCustom\nCustom\nCustom"),
                ),
            ],
            "Make Mining active in Elite",
        ),
    ));
    assert_eq!(reply["ok"], true, "{reply}");
    assert!(added.exists());
    // Nothing of the added file in the backup: it was not there.
    let made = backups(&rig);
    assert!(!made[0].join("Mining.4.2.binds").exists());
    assert!(made[0].join("StartPreset.4.start").exists());
    let reply = parsed(&undo_files(&rig.host, ID));
    assert_eq!(reply["ok"], true, "{reply}");
    assert!(!added.exists());
    assert_eq!(
        std::fs::read(&start).unwrap(),
        b"Custom\nCustom\nCustom\nCustom"
    );
}

/// Undo leaves a file the game changed after the write alone, and keeps the step.
#[test]
fn undo_refuses_a_file_changed_since() {
    let rig = rig();
    let custom = rig.binds.join("Custom.4.2.binds");
    std::fs::write(&custom, b"old").unwrap();
    let reply = parsed(&apply_files(
        &rig.host,
        ID,
        &plan(vec![file(&custom, b"new", &sha256_hex(b"old"))], "R"),
    ));
    assert_eq!(reply["ok"], true);
    std::fs::write(&custom, b"saved by the game").unwrap();
    let reply = parsed(&undo_files(&rig.host, ID));
    assert_eq!(reply["ok"], false);
    assert!(reply["text"].as_str().unwrap().contains("Tools › History"));
    assert_eq!(std::fs::read(&custom).unwrap(), b"saved by the game");
    assert!(can_undo(&rig.host, ID));
}

/// History's Restore puts the files back both ways through the writer, with a backup of
/// what is there first, and records the restore.
#[test]
fn history_restore_goes_both_ways() {
    let rig = rig();
    let history = with_history(&rig);
    let custom = rig.binds.join("Custom.4.2.binds");
    std::fs::write(&custom, b"old").unwrap();
    let reply = parsed(&apply_files(
        &rig.host,
        ID,
        &plan(vec![file(&custom, b"new", &sha256_hex(b"old"))], "R"),
    ));
    assert_eq!(reply["ok"], true);
    let id = plugin_entries(&history)[0]["id"]
        .as_str()
        .unwrap()
        .to_owned();
    let r = history.restore(&id, "before", false);
    assert!(r.ok, "{r:?}");
    assert_eq!(std::fs::read(&custom).unwrap(), b"old");
    let r = history.restore(&id, "after", false);
    assert!(r.ok, "{r:?}");
    assert_eq!(std::fs::read(&custom).unwrap(), b"new");
    assert!(backups(&rig).len() >= 3, "every restore backs up first");
}

/// A failure part-way puts back every file already written (here the Recycle Bin refuses
/// to remove the second file of a restore).
#[test]
fn a_failure_part_way_puts_the_first_file_back() {
    let rig = rig_with(
        World {
            bin_fails: true,
            ..World::default()
        },
        true,
        &[],
    );
    let first = rig.binds.join("A.binds");
    let second = rig.binds.join("B.binds");
    std::fs::write(&first, b"first before").unwrap();
    std::fs::write(&second, b"second").unwrap();
    struct Kept;
    impl KeptFiles for Kept {
        fn kept_file(&self, _name: &str) -> Option<Vec<u8>> {
            Some(b"first restored".to_vec())
        }
    }
    let mut entry = Entry::new();
    entry.insert("title".into(), "T".into());
    entry.insert("subject".into(), json!({"plugin": ID}));
    entry.insert(
        "after".into(),
        json!({"files": [
            {"path": first.display().to_string(), "exists": true, "keptFile": "k"},
            {"path": second.display().to_string(), "exists": false}
        ]}),
    );
    let (ok, text) = restore_entry(&rig.host, &entry, "after", &Kept);
    assert!(!ok);
    assert!(text.contains("put back from the backup"), "{text}");
    assert_eq!(std::fs::read(&first).unwrap(), b"first before");
    assert_eq!(std::fs::read(&second).unwrap(), b"second");
}

/// The newest 30 backups are kept; other folders in `backups` are left alone.
#[test]
fn old_backups_are_pruned_to_thirty() {
    let rig = rig();
    let folder = data_folder(&rig.host.setup.user, ID).join(BACKUPS);
    for day in 1..=32 {
        std::fs::create_dir_all(folder.join(format!("2000-01-{day:02}_00-00-00"))).unwrap();
    }
    std::fs::create_dir_all(folder.join("keep-me")).unwrap();
    let custom = rig.binds.join("Custom.4.2.binds");
    let reply = parsed(&apply_files(
        &rig.host,
        ID,
        &plan(vec![file(&custom, b"new", "")], "R"),
    ));
    assert_eq!(reply["ok"], true, "{reply}");
    let left = backups(&rig);
    let named: Vec<String> = left
        .iter()
        .map(|p| p.file_name().unwrap().to_string_lossy().into_owned())
        .filter(|n| is_backup_name(n))
        .collect();
    assert_eq!(named.len(), KEEP_BACKUPS);
    assert!(!named.contains(&"2000-01-01_00-00-00".to_owned()));
    assert!(!named.contains(&"2000-01-03_00-00-00".to_owned()));
    assert!(named.contains(&"2000-01-04_00-00-00".to_owned()));
    assert!(folder.join("keep-me").exists());
}

#[test]
fn stamps_and_names() {
    assert_eq!(civil(0), (1970, 1, 1));
    assert_eq!(civil(11_016), (2000, 2, 29));
    assert_eq!(civil(20_806), (2026, 12, 19));
    assert!(is_backup_name("2026-12-19_17-05-09"));
    assert!(is_backup_name("2026-12-19_17-05-09_2"));
    assert!(!is_backup_name("2026-12-19_17-05-09_"));
    assert!(!is_backup_name("keep-me"));
    assert!(!is_backup_name("2026-12-19 17-05-09"));
    let env = |name: &str| (name == "HOME").then(|| "E:\\h".to_owned());
    assert_eq!(expand("%HOME%\\B", &env).as_deref(), Some("E:\\h\\B"));
    assert_eq!(expand("%NOPE%\\B", &env), None);
    assert_eq!(expand("%HOME\\B", &env), None);
}

/// 33b: a folder the user typed into the plugin's settings can be written only while the
/// plugin's allow setting is on and names that folder (the manifest's `writesTyped`). Fails
/// on the old code: only the manifest's `writes` folders were ever allowed, so a typed folder
/// could be read but never written, and there was no setting to allow it.
#[test]
fn a_typed_folder_is_written_only_when_allowed() {
    let rig = rig_manifest(
        World::default(),
        false,
        json!({"writesTyped": {"folder": "bindingsFolder", "allow": "allowWrite"}}),
    );
    let manifest = rig.host.found(ID).unwrap().manifest;
    assert!(manifest.writes_typed.is_some());
    let data = data_folder(&rig.host.setup.user, ID);
    std::fs::create_dir_all(&data).unwrap();
    let typed = rig.binds.join("Typed");
    std::fs::create_dir_all(&typed).unwrap();
    let canon = std::fs::canonicalize(&typed).unwrap();
    let write_settings = |settings: Value| {
        std::fs::write(data.join("settings.json"), settings.to_string()).unwrap();
    };
    let allowed = |folder: &Path| {
        let folders = allowed_write_folders(&manifest, &data);
        checked_path(&folder.join("A.binds"), &Rule::In(folders), &manifest)
    };
    let typed_text = typed.display().to_string();

    // No settings file, the folder typed but not allowed, allowed with no folder: refused.
    assert!(allowed(&typed).is_err());
    write_settings(json!({"bindingsFolder": typed_text}));
    let refused = allowed(&typed).unwrap_err();
    assert!(
        refused.contains("tick Allow writing to this folder"),
        "{refused}"
    );
    write_settings(json!({"allowWrite": true}));
    assert!(allowed(&typed).is_err());
    write_settings(json!({"bindingsFolder": typed_text, "allowWrite": "yes"}));
    assert!(allowed(&typed).is_err());

    // Allowed: that folder only, not its neighbour or its parent.
    write_settings(json!({"bindingsFolder": typed_text, "allowWrite": true}));
    assert_eq!(allowed(&typed).unwrap(), canon.join("A.binds"));
    assert!(allowed(&rig.binds).is_err());
    let other = rig.binds.join("Other");
    std::fs::create_dir_all(&other).unwrap();
    assert!(allowed(&other).is_err());

    // Turned off again: refused again.
    write_settings(json!({"bindingsFolder": typed_text, "allowWrite": false}));
    assert!(allowed(&typed).is_err());
}

/// A manifest without `writesTyped` never allows a typed folder, whatever its settings say.
#[test]
fn a_plugin_without_writes_typed_allows_no_typed_folder() {
    let rig = rig_manifest(World::default(), false, json!({}));
    let manifest = rig.host.found(ID).unwrap().manifest;
    let data = data_folder(&rig.host.setup.user, ID);
    std::fs::create_dir_all(&data).unwrap();
    std::fs::write(
        data.join("settings.json"),
        json!({"bindingsFolder": rig.binds.display().to_string(), "allowWrite": true}).to_string(),
    )
    .unwrap();
    assert!(allowed_write_folders(&manifest, &data).is_empty());
}

/// 15 S4 (question 42): the Plugins window's "Files it can change" shows the typed folder too,
/// while "Allow writing to this folder" is ticked, and only then. Fails on the old code: the
/// list was the manifest's `writes` lines alone.
#[test]
fn the_plugins_window_lists_the_typed_folder_only_while_allowed() {
    let rig = rig_manifest(
        World::default(),
        false,
        json!({
            "writes": ["The game's own folder"],
            "writesTyped": {"folder": "bindingsFolder", "allow": "allowWrite"},
        }),
    );
    let data = data_folder(&rig.host.setup.user, ID);
    std::fs::create_dir_all(&data).unwrap();
    let typed = rig.binds.join("Typed");
    std::fs::create_dir_all(&typed).unwrap();
    let canon = std::fs::canonicalize(&typed).unwrap().display().to_string();
    let canon = canon.strip_prefix(r"\\?\").unwrap_or(&canon).to_owned();
    let write_settings = |allow: bool| {
        let settings = json!({"bindingsFolder": typed.display().to_string(), "allowWrite": allow});
        std::fs::write(data.join("settings.json"), settings.to_string()).unwrap();
    };
    let shown = |rig: &Rig| {
        rig.host
            .rows()
            .into_iter()
            .find(|r| r.id == ID)
            .unwrap()
            .writes
    };

    write_settings(false);
    assert_eq!(shown(&rig), "The game's own folder");
    write_settings(true);
    assert_eq!(shown(&rig), format!("The game's own folder\n{canon}"));
}
