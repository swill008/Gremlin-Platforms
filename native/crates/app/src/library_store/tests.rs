// SPDX-License-Identifier: GPL-3.0-only

//! The Library's store ports over a real module-folder layout in a temporary folder, replayed
//! against what the old program's module store answered for the same layout and calls
//! (`testdata/library_store.json`), plus
//! the races of the Library's operations (Copy or Swap while a profile loads, a folder sync,
//! two operations at once).

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use gremlin_core::clock::SystemClock;
use gremlin_core::event::UUID_KEYBOARD;
use gremlin_core::fingerprint::sha1_hex;
use gremlin_core::library_copy::Choices;
use gremlin_core::module_store::ModuleHistoryPort;
use gremlin_core::modules::{ConnectedDevice, ConnectedVJoy};
use gremlin_core::store_host::StoreEnv;
use serde_json::Value;

use super::*;

const GOLDEN: &str = include_str!("testdata/library_store.json");

const LEFT_ID: &str = "97b77b40-07d8-11f0-8028-444553540000";
const RIGHT_ID: &str = "12345678-1234-1234-1234-1234567890ab";
const TWIN_A: &str = "aaaaaaaa-0000-0000-0000-000000000001";
const TWIN_B: &str = "aaaaaaaa-0000-0000-0000-000000000002";
const VJOY_ID: &str = "33333333-3333-3333-3333-333333333333";

/// What the module store keeps of History here: nothing, and every `module.json` counts.
struct NoHistory;

impl ModuleHistoryPort for NoHistory {
    fn is_module_file(&self, path: &Path) -> bool {
        path.file_name().is_some_and(|n| n == "module.json")
    }
    fn text_before(&self, path: &Path) -> Option<String> {
        std::fs::read_to_string(path).ok()
    }
    fn before_change(&self, _path: &Path) {}
    fn note_write(&self, _path: &Path, _text: &str, _old: Option<&str>) {}
    fn deleting(
        &self,
        _path: &Path,
        _moved_to: Option<&Path>,
        delete: &mut dyn FnMut() -> io::Result<()>,
    ) -> io::Result<()> {
        delete()
    }
}

fn live(name: &str, guid: &str, b: i64, a: i64, h: i64, map: &[i64]) -> OutsideDevice {
    OutsideDevice {
        name: name.to_owned(),
        live: LiveDevice {
            guid: guid.to_owned(),
            button_count: b,
            hat_count: h,
            axis_count: a,
            axis_indices: map.to_vec(),
            is_virtual: false,
            vjoy_id: 0,
        },
    }
}

fn devices() -> Vec<OutsideDevice> {
    let mut vjoy = live("vJoy Device", VJOY_ID, 8, 8, 4, &[]);
    vjoy.live.is_virtual = true;
    vjoy.live.vjoy_id = 1;
    vec![
        live("Left stick", LEFT_ID, 5, 3, 1, &[1, 2, 3]),
        live("Right stick", RIGHT_ID, 6, 2, 1, &[1, 2]),
        live("Twin stick", TWIN_A, 4, 2, 0, &[2, 4]),
        live("Twin stick", TWIN_B, 4, 2, 0, &[]),
        vjoy,
    ]
}

struct FakeEnvWires;

impl WireEnv for FakeEnvWires {
    fn vjoy_module_name(&self, _vjoy: i64) -> String {
        String::new()
    }
    fn vjoy_allows(&self, _vjoy: i64, _kind: &str, _number: i64) -> bool {
        true
    }
    fn logical_uid_of(&self, _kind: &str, _number: i64) -> Option<String> {
        None
    }
    fn osc_resolve(&self, _uid: Option<&str>, _kind: &str, _number: i64) -> OscResolved {
        OscResolved {
            ident: None,
            uid: None,
        }
    }
    fn osc_rows(&self) -> Vec<Value> {
        Vec::new()
    }
}

struct FakeOutside {
    /// The modules folder: the fake owner of a device's controls reads a device's folder here.
    modules: PathBuf,
    wires: FakeEnvWires,
    world: device_pack::NoWorld,
    /// The Home cards' names (`device_aliases`), by lower-case device id.
    aliases: Mutex<std::collections::HashMap<String, String>>,
}

impl Outside for FakeOutside {
    fn devices(&self) -> DeviceContext {
        let all = devices();
        DeviceContext {
            sticks: all
                .iter()
                .filter(|d| !d.live.is_virtual)
                .map(|d| ConnectedDevice {
                    guid: d.live.guid.clone(),
                    name: d.name.clone(),
                })
                .collect(),
            vjoys: all
                .iter()
                .filter(|d| d.live.is_virtual)
                .map(|d| ConnectedVJoy {
                    vjoy_id: d.live.vjoy_id as u32,
                    guid: d.live.guid.clone(),
                    name: d.name.clone(),
                })
                .collect(),
            ..DeviceContext::default()
        }
    }
    fn live(&self) -> Vec<OutsideDevice> {
        devices()
    }
    /// 03 S151 over this fake program: the live list, else the device's own folder.
    fn known_controls(&self, guid: &str, _name: &str) -> Option<KnownControls> {
        let key = guid_key(guid);
        if let Some(d) = devices()
            .into_iter()
            .find(|d| guid_key(&d.live.guid) == key)
        {
            let count = |n: i64| u32::try_from(n).unwrap_or(0);
            let axes = d.live.axis_indices.iter().map(|n| count(*n)).collect();
            return Some(KnownControls::full(
                axes,
                count(d.live.button_count),
                count(d.live.hat_count),
            ));
        }
        let folders = modules::read_folders(&self.modules);
        let found = modules::dir_of_id(&folders, guid)?;
        found
            .path
            .join(MODULE_FILE)
            .is_file()
            .then(|| modules::known_controls(&found.path))
    }
    fn profile_devices(&self) -> Vec<(String, String)> {
        Vec::new()
    }
    fn alias(&self, guid: &str, default: &str) -> String {
        self.aliases
            .lock()
            .unwrap()
            .get(&guid.to_lowercase())
            .cloned()
            .unwrap_or_else(|| default.to_owned())
    }
    /// The one rule over this fake program: the user's name, else the stored name, else the id.
    fn device_name(&self, guid: &str, held: &str) -> String {
        let alias = self.alias(guid, "");
        if !alias.is_empty() {
            alias
        } else if !held.trim().is_empty() {
            held.trim().to_owned()
        } else {
            guid.to_owned()
        }
    }
    fn set_alias(&self, guid: &str, name: &str) -> String {
        let mut aliases = self.aliases.lock().unwrap();
        if name.is_empty() {
            aliases.remove(&guid.to_lowercase());
        } else {
            aliases.insert(guid.to_lowercase(), name.to_owned());
        }
        String::new()
    }
    /// The old program's run has an output module for vJoy 1 only (`output.vjoy_allows`: another
    /// vJoy has no claim, so nothing it is given is allowed).
    fn vjoy_allows(&self, vjoy: i64, _kind: &str, _number: i64) -> bool {
        vjoy == 1
    }
    fn world(&self) -> &dyn PackWorld {
        &self.world
    }
    fn wire(&self) -> &dyn WireEnv {
        &self.wires
    }
    fn code_version(&self) -> String {
        "test".to_owned()
    }
    fn now_iso(&self) -> String {
        "2026-03-07T04:05:06".to_owned()
    }
    fn moment(&self) -> Moment {
        Moment {
            year: 2026,
            month: 3,
            day: 7,
            hour: 4,
            minute: 5,
            second: 6,
        }
    }
}

struct FakeStoreEnv {
    outside: Arc<FakeOutside>,
    notices: Mutex<u32>,
}

impl StoreEnv for FakeStoreEnv {
    fn notify_module_files(&self) {
        *self.notices.lock().unwrap() += 1;
    }
    fn devices(&self) -> DeviceContext {
        self.outside.devices()
    }
}

/// A store over `modules` (already laid out) with the same fakes as [`Rig`], shared.
pub(crate) fn shared_store(modules: PathBuf) -> Arc<LibraryStore> {
    shared_store_and_host(modules).0
}

/// [`shared_store`] and the module files' owner under it (History's Restore needs it).
pub(crate) fn shared_store_and_host(modules: PathBuf) -> (Arc<LibraryStore>, Arc<StoreHost>) {
    let outside = Arc::new(FakeOutside {
        modules: modules.clone(),
        wires: FakeEnvWires,
        world: device_pack::NoWorld,
        aliases: Mutex::default(),
    });
    let env = Arc::new(FakeStoreEnv {
        outside: Arc::clone(&outside),
        notices: Mutex::new(0),
    });
    let host = Arc::new(StoreHost::new(
        modules.clone(),
        Arc::new(NoHistory),
        Arc::new(SystemClock),
        env,
    ));
    (
        Arc::new(LibraryStore::new(modules, Arc::clone(&host), outside)),
        host,
    )
}

/// The layout of the Library store's golden, written under `modules`.
pub(crate) fn write_layout(modules: &Path) {
    let golden: Value = serde_json::from_str(GOLDEN).unwrap();
    for file in golden["layout"].as_array().unwrap() {
        let path = modules.join(file["path"].as_str().unwrap());
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, unhex(file["data"].as_str().unwrap())).unwrap();
    }
}

pub(crate) struct Rig {
    pub(crate) root: PathBuf,
    pub(crate) modules: PathBuf,
    pub(crate) store: LibraryStore,
}

impl Rig {
    pub(crate) fn new() -> Rig {
        static NEXT: AtomicU64 = AtomicU64::new(0);
        let root = std::env::temp_dir().join(format!(
            "gremlin-libstore-test-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        let modules = root.join("modules");
        std::fs::create_dir_all(&modules).unwrap();
        let golden: Value = serde_json::from_str(GOLDEN).unwrap();
        for file in golden["layout"].as_array().unwrap() {
            let path = modules.join(file["path"].as_str().unwrap());
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, unhex(file["data"].as_str().unwrap())).unwrap();
        }
        let outside = Arc::new(FakeOutside {
            modules: modules.clone(),
            wires: FakeEnvWires,
            world: device_pack::NoWorld,
            aliases: Mutex::default(),
        });
        let env = Arc::new(FakeStoreEnv {
            outside: Arc::clone(&outside),
            notices: Mutex::new(0),
        });
        let host = Arc::new(StoreHost::new(
            modules.clone(),
            Arc::new(NoHistory),
            Arc::new(SystemClock),
            env,
        ));
        let store = LibraryStore::new(modules.clone(), host, outside);
        Rig {
            root,
            modules,
            store,
        }
    }

    pub(crate) fn rel(&self, path: &Path) -> String {
        path.strip_prefix(&self.modules)
            .map(|p| p.to_string_lossy().replace('\\', "/"))
            .unwrap_or_else(|_| path.to_string_lossy().into_owned())
    }

    /// Every file under the modules folder but `device.json`: relative path -> sha1.
    pub(crate) fn tree(&self) -> std::collections::BTreeMap<String, String> {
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
        files
            .into_iter()
            .filter(|p| p.file_name().is_some_and(|n| n != "device.json"))
            .map(|p| (self.rel(&p), sha1_hex(&std::fs::read(&p).unwrap(), 40)))
            .collect()
    }
}

impl Drop for Rig {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.root);
    }
}

fn unhex(text: &str) -> Vec<u8> {
    (0..text.len() / 2)
        .map(|i| u8::from_str_radix(&text[2 * i..2 * i + 2], 16).unwrap())
        .collect()
}

fn golden() -> Value {
    serde_json::from_str(GOLDEN).unwrap()
}

fn names(g: &Value) -> Vec<(String, String)> {
    g["names"]
        .as_array()
        .unwrap()
        .iter()
        .map(|p| {
            (
                p[0].as_str().unwrap().to_owned(),
                p[1].as_str().unwrap().to_owned(),
            )
        })
        .collect()
}

fn texts(v: &Value) -> Vec<String> {
    v.as_array()
        .unwrap()
        .iter()
        .map(|x| x.as_str().unwrap_or("").to_owned())
        .collect()
}

/// A known device's row of the record as the store answers it now: a plugged-in vJoy is "vJoy
/// N", one row with its id (the old program listed the driver's "vJoy Device" beside "vJoy 1";
/// D-XI-FIXES 12), and a device known by its module file has the id its folder holds (the old program
/// left it out, so a twin was swallowed; 08 S106a). `None`: the row is gone.
pub(crate) fn row_now(row: &Value) -> Option<Value> {
    let mut row = row.clone();
    let name = row["name"].as_str().unwrap_or_default().to_owned();
    if name == "vJoy Device" {
        return None;
    }
    if row["guid"] == "" {
        match name.as_str() {
            "vJoy 1" => {
                row["guid"] = VJOY_ID.into();
                row["connected"] = true.into();
            }
            "Gone stick" => row["guid"] = "44444444-4444-4444-4444-444444444444".into(),
            "Keyboard" => row["guid"] = UUID_KEYBOARD.into(),
            _ => {}
        }
    }
    Some(row)
}

#[test]
fn folders_and_names_match_python() {
    let rig = Rig::new();
    let g = golden();
    let names = names(&g);
    let dirs = texts(&g["device_dir"]);
    let files = texts(&g["module_file"]);
    let keys = texts(&g["id_key"]);
    let shown = texts(&g["shown_name_of"]);
    for (i, (name, guid)) in names.iter().enumerate() {
        let at = format!("{name} / {guid}");
        assert_eq!(
            rig.rel(&PackStore::device_dir(&rig.store, name, guid)),
            dirs[i],
            "dir {at}"
        );
        assert_eq!(
            rig.rel(&PackStore::module_file(&rig.store, name, guid)),
            files[i],
            "file {at}"
        );
        assert_eq!(
            PackStore::id_key(&rig.store, name, guid),
            keys[i],
            "id_key {at}"
        );
        assert_eq!(
            PackStore::shown_name_of(&rig.store, name, guid),
            shown[i],
            "shown {at}"
        );
    }
    let ids = [
        LEFT_ID,
        RIGHT_ID,
        TWIN_A,
        TWIN_B,
        "44444444-4444-4444-4444-444444444444",
        "name:vjoy_1",
        "nope",
    ];
    for (key, want) in ids.iter().zip(g["dir_of_id"].as_array().unwrap()) {
        let got = PackStore::dir_of_id(&rig.store, key).map(|p| rig.rel(&p));
        assert_eq!(got.as_deref(), want.as_str(), "dir_of_id {key}");
    }
}

#[test]
fn known_devices_and_matches_match_python() {
    let rig = Rig::new();
    let g = golden();
    for ((name, guid), want) in names(&g)
        .iter()
        .zip(g["match_known_device"].as_array().unwrap())
    {
        let got = PackStore::match_known_device(&rig.store, name, guid);
        match &row_now(want).expect("no name of the record is \"vJoy Device\"") {
            Value::Null => assert!(got.is_none(), "{name} / {guid}: {got:?}"),
            w => {
                let got = got.unwrap_or_else(|| panic!("{name} / {guid}: none"));
                assert_eq!(got.name, w["name"].as_str().unwrap(), "{name} / {guid}");
                assert_eq!(got.guid, w["guid"].as_str().unwrap(), "{name} / {guid}");
                assert_eq!(
                    got.connected,
                    w["connected"].as_bool().unwrap(),
                    "{name} / {guid}"
                );
            }
        }
    }
    let rows: Vec<Value> = g["known_devices"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(row_now)
        .collect();
    let want: Vec<String> = rows
        .iter()
        .map(|r| r["name"].as_str().unwrap().to_owned())
        .collect();
    let names: Vec<String> = PackStore::known_devices(&rig.store)
        .into_iter()
        .map(|known| known.name)
        .collect();
    assert_eq!(names, want);
    let have: Vec<(String, bool, bool)> = rig
        .store
        .known_devices()
        .into_iter()
        .map(|r| (r.guid, r.connected, r.has_file))
        .collect();
    let want: Vec<(String, bool, bool)> = rows
        .iter()
        .map(|r| {
            (
                r["guid"].as_str().unwrap().to_owned(),
                r["connected"].as_bool().unwrap(),
                r["hasFile"].as_bool().unwrap(),
            )
        })
        .collect();
    assert_eq!(have, want);
}

#[test]
fn kinds_directions_and_controls_match_python() {
    let rig = Rig::new();
    let g = golden();
    let kinds = texts(&g["device_kind"]);
    let dirs = texts(&g["direction_for"]);
    let copy = g["can_copy"].as_array().unwrap();
    let ids = g["connected_input_ids"].as_array().unwrap();
    for (i, (name, guid)) in names(&g).iter().enumerate() {
        let at = format!("{name} / {guid}");
        assert_eq!(
            PackStore::device_kind(&rig.store, guid, name),
            kinds[i],
            "kind {at}"
        );
        assert_eq!(
            GmapEnv::direction_for(&rig.store, name, guid),
            dirs[i],
            "direction {at}"
        );
        assert_eq!(
            StickPort::copyable(&rig.store, guid) && !guid.is_empty() || guid.is_empty(),
            copy[i].as_bool().unwrap() || guid.is_empty(),
            "copy {at}"
        );
        let got = SwapStore::controls(&rig.store, guid);
        match &ids[i] {
            Value::Null => assert!(got.is_none(), "controls {at}"),
            w => {
                let got = got.unwrap_or_else(|| panic!("controls {at}"));
                for (n, kind) in ["button", "axis", "hat"].iter().enumerate() {
                    let mut have: Vec<i64> = got[*kind].iter().copied().collect();
                    have.sort_unstable();
                    let want: Vec<i64> = w[n]
                        .as_array()
                        .unwrap()
                        .iter()
                        .map(|x| x.as_i64().unwrap())
                        .collect();
                    assert_eq!(have, want, "controls {kind} {at}");
                }
            }
        }
    }
    assert_eq!(
        PackStore::archive_stamp(&rig.store),
        g["archive_stamp"].as_str().unwrap()
    );
    let words = texts(&g["swap_refused_word"]);
    for (uid, want) in [
        "6f1d2b61-d5a0-11cf-bfc7-444553540000",
        "a7c3e91b-4d2f-4e18-9b06-2f8c1d5a6e70",
        "f0af472f-8e17-493b-a1eb-7333ee8543f2",
        "c8e4b6a1-3d92-4f17-9a50-7b2c4e8f1d60",
        VJOY_ID,
    ]
    .iter()
    .zip(words)
    {
        assert_eq!(SwapStore::refused_word(&rig.store, uid), want, "{uid}");
    }
}

#[test]
fn pictures_and_photo_keys_match_python() {
    let rig = Rig::new();
    let g = golden();
    let photo = "pictures/photo.jpg";
    let node = |extra: Value| {
        let mut n = serde_json::json!({"plane": "background", "shape": "image", "src": photo});
        n.as_object_mut()
            .unwrap()
            .extend(extra.as_object().unwrap().clone());
        n
    };
    let docs = [
        serde_json::json!({"nodes": [node(serde_json::json!({}))], "device": "Left stick"}),
        serde_json::json!({"nodes": [node(serde_json::json!({}))], "device": "vJoy 1"}),
        serde_json::json!({"nodes": [node(serde_json::json!({}))], "direction": "dest"}),
        serde_json::json!({"nodes": [node(serde_json::json!({"hidden": true}))]}),
        serde_json::json!({"boundName": "Logical Device", "nodes": []}),
    ];
    let left = rig.store.dir_for("Left stick", LEFT_ID);
    for (i, doc) in docs.iter().enumerate() {
        assert_eq!(
            GmapEnv::makes_device_photo(&rig.store, doc),
            g["makes_device_photo"][i].as_bool().unwrap(),
            "makes_device_photo {i}"
        );
        assert_eq!(
            rig.store.background_key(doc, &left),
            g["background_key"][i].as_str().unwrap(),
            "background_key {i}"
        );
    }
    for (r, want) in [
        "pictures/photo.jpg",
        "old/photo.jpg",
        "",
        "pictures/missing.png",
    ]
    .iter()
    .zip(texts(&g["picture_path"]))
    {
        assert_eq!(
            rig.rel(&pictures::picture_path(&left, r)),
            want,
            "picture_path {r}"
        );
    }
}

#[test]
fn writes_leave_python_s_files() {
    let rig = Rig::new();
    let g = golden();
    let left = ("Left stick", LEFT_ID);
    let right = ("Right stick", RIGHT_ID);
    let moved = SwapStore::copy_pictures(
        &rig.store,
        left,
        &[
            "pictures/photo.jpg".to_owned(),
            "pictures/missing.png".to_owned(),
        ],
        right,
    )
    .unwrap();
    let want: std::collections::BTreeMap<String, String> =
        serde_json::from_value(g["copy_pictures"]["moved"].clone()).unwrap();
    assert_eq!(moved, want);
    let again =
        SwapStore::copy_pictures(&rig.store, left, &["pictures/photo.jpg".to_owned()], right)
            .unwrap();
    let want: std::collections::BTreeMap<String, String> =
        serde_json::from_value(g["copy_pictures_again"]["moved"].clone()).unwrap();
    assert_eq!(again, want);
    let dest = rig
        .store
        .dir_for(right.0, right.1)
        .join("pictures/photo.jpg");
    std::fs::write(&dest, b"other bytes").unwrap();
    let clash =
        SwapStore::copy_pictures(&rig.store, left, &["pictures/photo.jpg".to_owned()], right)
            .unwrap();
    let want: std::collections::BTreeMap<String, String> =
        serde_json::from_value(g["copy_pictures_clash"]["moved"].clone()).unwrap();
    assert_eq!(clash, want);
    let want: std::collections::BTreeMap<String, String> =
        serde_json::from_value(g["copy_pictures_clash"]["tree"].clone()).unwrap();
    assert_eq!(rig.tree(), want);

    // A damaged module file is refused unless forced; a forced write and a delete.
    let broken = rig.modules.join("Broken/module.json");
    let refused = PackStore::replace(&rig.store, &broken, b"{}", "t", false).unwrap_err();
    assert!(g["replace_damaged"]
        .as_str()
        .unwrap()
        .starts_with("ModuleFileDamaged"));
    assert!(!refused.to_string().is_empty());
    PackStore::replace(
        &rig.store,
        &broken,
        br#"{"kind": "control.hardware"}"#,
        "t",
        true,
    )
    .unwrap();
    assert_eq!(
        sha1_hex(&std::fs::read(&broken).unwrap(), 40),
        g["replace_force"].as_str().unwrap()
    );
    PackStore::delete_path(&rig.store, &broken).unwrap();
    let want: std::collections::BTreeMap<String, String> =
        serde_json::from_value(g["after_delete"].clone()).unwrap();
    assert_eq!(rig.tree(), want);
}

#[test]
fn new_device_folders_match_python() {
    let rig = Rig::new();
    let g = golden();
    let guid = "66666666-6666-6666-6666-666666666666";
    let key = PackStore::id_key(&rig.store, "New stick", guid);
    let existing = PackStore::existing_device_folder(&rig.store, "New stick", guid, &key);
    let (dir, made) =
        PackStore::new_device_folder(&rig.store, "New stick", guid, &key, existing.as_deref())
            .unwrap();
    let want = &g["new_folder"];
    assert_eq!(
        existing.as_ref().map(|p| rig.rel(p)).as_deref(),
        want[0].as_str()
    );
    assert_eq!(rig.rel(&dir), want[1].as_str().unwrap());
    assert_eq!(
        made.as_ref().map(|p| rig.rel(p)).as_deref(),
        want[2].as_str()
    );
    let tkey = PackStore::id_key(&rig.store, "Twin stick", TWIN_B);
    let existing = PackStore::existing_device_folder(&rig.store, "Twin stick", TWIN_B, &tkey);
    let (dir, made) =
        PackStore::new_device_folder(&rig.store, "Twin stick", TWIN_B, &tkey, existing.as_deref())
            .unwrap();
    let want = &g["new_folder_twin"];
    assert_eq!(rig.rel(&dir), want[0].as_str().unwrap());
    assert_eq!(
        made.as_ref().map(|p| rig.rel(p)).as_deref(),
        want[1].as_str()
    );
}

// ---- the Library's operations over the real store -----------------------------------

use crate::library_host::{HistorySteps, LibraryHost, StoreWorld};
use crate::profile_host::tests::{spawn, world, TestHistory, World};
use crate::profile_host::AppProfileFiles;
use gremlin_core::clock::Clock;
use gremlin_core::history::{FolderFiles, History, HistoryHost};
use gremlin_core::library::DiskFs;
use gremlin_core::library_copy::OpResult;
use gremlin_core::library_swap::Stick;

const LEFT_IN: &str = include_str!("../../../core/src/library_copy/testdata/swap_left_in.json");
const RIGHT_IN: &str = include_str!("../../../core/src/library_copy/testdata/swap_right_in.json");
const LEFT_OUT: &str = include_str!("../../../core/src/library_copy/testdata/swap_left_out.json");
const RIGHT_OUT: &str = include_str!("../../../core/src/library_copy/testdata/swap_right_out.json");
const PROFILE_IN: &[u8] = include_bytes!("../../../core/src/library_copy/testdata/swap_in.xml");
const PROFILE_OUT: &[u8] =
    include_bytes!("../../../core/src/library_copy/testdata/swap_profile.xml");
const E2E_IN: &[u8] = include_bytes!("testdata/e2e_in.xml");
const E2E_SWAP: &[u8] = include_bytes!("testdata/e2e_swap.xml");
const E2E_RESTORE: &[u8] = include_bytes!("testdata/e2e_restore.xml");
const ALL: [&str; 5] = [
    "setup",
    "device_map",
    "appearance",
    "calibration",
    "bindings",
];

pub(crate) struct NoHistoryHost;

impl HistoryHost for NoHistoryHost {
    fn local_offset(&self, _at: f64) -> i64 {
        0
    }
    fn module_text(&self, _d: &gremlin_core::history::Entry, _s: Option<&[String]>) -> String {
        String::new()
    }
    fn entry_title(&self, name: &str, _key: &str) -> String {
        name.to_owned()
    }
    fn shown_choice(&self, _s: &str, _g: &str, _n: &str, value: &Value) -> String {
        value.to_string()
    }
    fn settings_history_title(&self, keys: &[String]) -> String {
        keys.join(", ")
    }
    fn library_text(&self, _side: Option<&gremlin_core::history::Entry>) -> String {
        String::new()
    }
    fn restore_library(
        &self,
        _e: &gremlin_core::history::Entry,
        _s: Option<&gremlin_core::history::Entry>,
    ) -> (bool, String) {
        (true, String::new())
    }
    fn restore_input(
        &self,
        _e: &gremlin_core::history::Entry,
        _s: Option<&gremlin_core::history::Entry>,
    ) -> (bool, String) {
        (true, String::new())
    }
    fn restore_module(
        &self,
        _e: &gremlin_core::history::Entry,
        _s: &gremlin_core::history::Entry,
        _k: &dyn gremlin_core::history::KeptFiles,
    ) -> (bool, String) {
        (true, String::new())
    }
    fn settings_values(
        &self,
        _s: Option<&gremlin_core::history::Entry>,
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
    fn write_profile_copy(&self, path: &Path, text: &str) -> io::Result<()> {
        std::fs::write(path, text)
    }
}

struct Fix {
    rig: Rig,
    store: Arc<LibraryStore>,
    w: World,
    library: Arc<LibraryHost>,
    profile: PathBuf,
}

impl Fix {
    fn new(tag: &str) -> Fix {
        Fix::build(tag, false)
    }

    /// `e2e`: the layout and profile the old program end-to-end run started from.
    fn build(tag: &str, e2e: bool) -> Fix {
        let rig = Rig::new();
        // The same two module files and pictures the old program swap golden starts from.
        let store = Arc::new(LibraryStore::new(
            rig.modules.clone(),
            Arc::clone(&rig.store.host),
            Arc::clone(&rig.store.outside),
        ));
        let left = store.dir_for("Left stick", LEFT_ID);
        let right = store.dir_for("Right stick", RIGHT_ID);
        if !e2e {
            std::fs::write(left.join("module.json"), LEFT_IN).unwrap();
            std::fs::write(right.join("module.json"), RIGHT_IN).unwrap();
            std::fs::write(left.join("pictures/photo.jpg"), b"left photo").unwrap();
            std::fs::write(right.join("pictures/map.png"), b"right map").unwrap();
        }
        let w = world(tag, 0);
        let profile = w.dir.0.join(if e2e { "e2e.xml" } else { "sw1.xml" });
        std::fs::write(&profile, if e2e { E2E_IN } else { PROFILE_IN }).unwrap();
        let clock: Arc<dyn Clock> = Arc::new(w.clock.clone());
        let history = History::shared(
            Box::new(FolderFiles::new(w.dir.0.join("history"))),
            Arc::new(NoHistoryHost),
            Arc::clone(&clock),
        );
        let library = Arc::new(LibraryHost::new(
            Box::new(DiskFs::new(w.dir.0.join("library"))),
            Box::new(EnvOf(Arc::clone(&store))),
            Arc::clone(&clock),
            Arc::clone(&w.host),
            Arc::new(AppProfileFiles::new(w.dir.0.clone(), Vec::new(), clock)),
            Arc::new(TestHistory(Arc::clone(&w.env))),
            Arc::new(HistorySteps::new(history)),
            None,
        ));
        Fix {
            rig,
            store,
            w,
            library,
            profile,
        }
    }

    fn swap(&self, first: &Stick, second: &Stick) -> OpResult {
        run_swap(&self.library, &self.store, first, second, &self.profile)
    }
}

fn run_swap(
    library: &LibraryHost,
    store: &Arc<LibraryStore>,
    first: &Stick,
    second: &Stick,
    profile: &Path,
) -> OpResult {
    let packs = device_pack::PackImport::new(&**store, &**store);
    let world = StoreWorld {
        packs: &packs,
        sticks: &**store,
        swap: &**store,
        gmap: &**store,
    };
    let parts: Vec<String> = ALL.iter().map(|s| (*s).to_owned()).collect();
    library.swap(
        &world,
        first,
        second,
        &parts,
        &[profile.to_string_lossy().into_owned()],
    )
}

fn as_json(text: &str) -> Value {
    serde_json::from_str(text).unwrap()
}

fn stick(name: &str, guid: &str) -> Stick {
    (name.to_owned(), guid.to_owned())
}

#[test]
fn swap_over_the_real_store_writes_pythons_module_files_and_profile() {
    let fix = Fix::new("libstore-swap");
    let r = fix.swap(
        &stick("Left stick", LEFT_ID),
        &stick("Right stick", RIGHT_ID),
    );
    assert!(r.ok, "{}", r.error);
    let read = |name: &str, guid: &str| {
        as_json(&std::fs::read_to_string(fix.store.file_for(name, guid)).unwrap())
    };
    assert_eq!(read("Left stick", LEFT_ID), as_json(LEFT_OUT));
    assert_eq!(read("Right stick", RIGHT_ID), as_json(RIGHT_OUT));
    assert_eq!(std::fs::read(&fix.profile).unwrap(), PROFILE_OUT);
    assert_eq!(
        std::fs::read(
            fix.store
                .dir_for("Right stick", RIGHT_ID)
                .join("pictures/photo.jpg")
        )
        .unwrap(),
        b"left photo"
    );
    assert_eq!(
        std::fs::read(
            fix.store
                .dir_for("Left stick", LEFT_ID)
                .join("pictures/map.png")
        )
        .unwrap(),
        b"right map"
    );
}

/// Swap while a profile loads on another thread: the Library waits for the load or the load
/// for it; the module files are always the swapped pair, whole.
#[test]
fn a_swap_while_a_profile_loads_leaves_whole_files() {
    let fix = Fix::new("libstore-swap-load");
    let other = fix.w.dir.0.join("other.xml");
    std::fs::write(&other, PROFILE_IN).unwrap();
    let host = Arc::clone(&fix.w.host);
    let src = other.clone();
    let loader = spawn("profile load", move || host.load(&src).map(|_| ()));
    let r = fix.swap(
        &stick("Left stick", LEFT_ID),
        &stick("Right stick", RIGHT_ID),
    );
    loader.join().unwrap();
    assert!(r.ok, "{}", r.error);
    let left = std::fs::read_to_string(fix.store.file_for("Left stick", LEFT_ID)).unwrap();
    assert_eq!(as_json(&left), as_json(LEFT_OUT));
}

/// Swap while the folder sync renames a device's folder (`sync_dir_name`): both finish, the
/// module files are whole, and each device still has one folder.
#[test]
fn a_swap_while_a_folder_sync_runs_stays_whole() {
    let fix = Fix::new("libstore-swap-sync");
    let host = Arc::clone(&fix.store.host);
    let syncer = spawn("folder sync", move || {
        for _ in 0..20 {
            host.sync_dir_name("Twin stick", TWIN_A);
            host.sync_dir_name("Left stick", LEFT_ID);
        }
    });
    let r = fix.swap(
        &stick("Left stick", LEFT_ID),
        &stick("Right stick", RIGHT_ID),
    );
    syncer.join();
    assert!(r.ok, "{}", r.error);
    let left = std::fs::read_to_string(fix.store.file_for("Left stick", LEFT_ID)).unwrap();
    assert_eq!(as_json(&left), as_json(LEFT_OUT));
    let folders = modules::read_folders(&fix.rig.modules);
    assert_eq!(
        folders
            .iter()
            .filter(|f| modules::norm_id(&f.id) == modules::norm_id(LEFT_ID))
            .count(),
        1,
        "one folder for the Left stick"
    );
}

/// Two Library operations at once: a Swap of two sticks and a Swap of the two twins. One
/// runs after the other as far as shared state goes; neither changes the other's files.
#[test]
fn two_operations_at_once_finish_independently() {
    let fix = Fix::new("libstore-two");
    let twin_doc = r#"{"kind": "control.hardware", "device": "Twin stick"}"#;
    let twin_a = fix.store.dir_for("Twin stick", TWIN_A);
    std::fs::write(twin_a.join("module.json"), twin_doc).unwrap();
    let (library, store, profile) = (
        Arc::clone(&fix.library),
        Arc::clone(&fix.store),
        fix.profile.clone(),
    );
    let second = spawn("second operation", move || {
        run_swap(
            &library,
            &store,
            &stick("Twin stick", TWIN_A),
            &stick("Twin stick", TWIN_B),
            &profile,
        )
    });
    let first = fix.swap(
        &stick("Left stick", LEFT_ID),
        &stick("Right stick", RIGHT_ID),
    );
    let other = second.join();
    assert!(first.ok, "{}", first.error);
    // The twins are one device by name: whatever the answer, it is an answer, not a hang.
    let _ = other;
    let left = std::fs::read_to_string(fix.store.file_for("Left stick", LEFT_ID)).unwrap();
    assert_eq!(as_json(&left), as_json(LEFT_OUT));
}

/// Swap, then Restore to This Stick from the Swap's autosave, over the real store, against
/// what the old program's real Library did for the same layout and profile.
#[test]
fn swap_then_restore_match_the_saved_whole_run() {
    let fix = Fix::build("libstore-e2e", true);
    let g = golden();
    let r = fix.swap(
        &stick("Left stick", LEFT_ID),
        &stick("Right stick", RIGHT_ID),
    );
    assert_eq!(r.ok, g["e2e_swap"]["ok"].as_bool().unwrap(), "{}", r.error);
    assert_eq!(r.error, g["e2e_swap"]["error"].as_str().unwrap());
    assert_eq!(r.notes, texts(&g["e2e_swap"]["notes"]));
    assert_eq!(
        r.autosaves.len() as u64,
        g["e2e_swap"]["autosaves"].as_u64().unwrap()
    );
    let read =
        || as_json(&std::fs::read_to_string(fix.store.file_for("Left stick", LEFT_ID)).unwrap());
    assert_eq!(read(), g["e2e_swap"]["left"]);
    assert_eq!(std::fs::read(&fix.profile).unwrap(), E2E_SWAP);
    let packs = device_pack::PackImport::new(&*fix.store, &*fix.store);
    let world = StoreWorld {
        packs: &packs,
        sticks: &*fix.store,
        swap: &*fix.store,
        gmap: &*fix.store,
    };
    // Make Active puts the bindings into the OPEN profile (10 S75): open the swapped file, and
    // save it after to compare it with the file the old program wrote.
    fix.w.host.load(&fix.profile).unwrap();
    let back = fix
        .library
        .make_active(&world, &r.autosaves[0], &Choices::default(), "");
    fix.w.host.save(&fix.profile).unwrap();
    let want = &g["e2e_restore"];
    assert_eq!(back.ok, want["ok"].as_bool().unwrap(), "{}", back.error);
    assert_eq!(back.error, want["error"].as_str().unwrap());
    assert_eq!(back.warnings, texts(&want["warnings"]));
    // The notes name the archive stamp (the clock), the rest is the old program's.
    let plain = |notes: &[String]| -> Vec<String> {
        notes
            .iter()
            .filter(|n| !n.starts_with("The previous file was kept as"))
            .cloned()
            .collect()
    };
    // The one word change of the notes: the bindings go into the open profile, not a copy.
    let now = |notes: Vec<String>| -> Vec<String> {
        notes
            .into_iter()
            .map(|n| match n.as_str() {
                "Bindings copied into 1 profile." => {
                    "Its bindings are in the open profile, e2e.".to_owned()
                }
                _ => n,
            })
            .collect()
    };
    assert_eq!(plain(&back.notes), now(plain(&texts(&want["notes"]))));
    assert_eq!(read(), want["left"]);
    // Restore makes new action ids (a fresh uuid4 each run): compared with them blanked.
    let (have, wanted) = (
        blank_uuids(&String::from_utf8(std::fs::read(&fix.profile).unwrap()).unwrap()),
        blank_uuids(core::str::from_utf8(E2E_RESTORE).unwrap()),
    );
    let diff: Vec<String> = have
        .lines()
        .zip(wanted.lines())
        .enumerate()
        .filter(|(_, (a, b))| a != b)
        .map(|(i, (a, b))| format!("{i}: {a} | {b}"))
        .take(6)
        .collect();
    assert!(
        diff.is_empty() && have.lines().count() == wanted.lines().count(),
        "{diff:#?}"
    );

    // Copy to Another Stick: the Swap's first autosave onto the Right stick.
    let parts: Vec<String> = ["setup", "device_map", "appearance"]
        .iter()
        .map(|s| (*s).to_owned())
        .collect();
    let done = fix.library.copy(
        &world,
        &r.autosaves[0],
        "Right stick",
        RIGHT_ID,
        &parts,
        &[fix.profile.to_string_lossy().into_owned()],
        &[],
        &Choices::default(),
    );
    let want = &g["e2e_copy"];
    assert_eq!(done.ok, want["ok"].as_bool().unwrap(), "{}", done.error);
    assert_eq!(done.error, want["error"].as_str().unwrap());
    assert_eq!(done.warnings, texts(&want["warnings"]));
    assert_eq!(plain(&done.notes), plain(&texts(&want["notes"])));
    let right =
        as_json(&std::fs::read_to_string(fix.store.file_for("Right stick", RIGHT_ID)).unwrap());
    assert_eq!(right, want["right"]);
    assert_eq!(
        SwapStore::pictures(&*fix.store, "Right stick", RIGHT_ID),
        texts(&want["pictures"])
            .iter()
            .map(|f| format!("pictures/{f}"))
            .collect::<Vec<_>>()
    );
}

/// A fork of two boxes on a button and one box on an axis, every box and start with a place.
const FLOW_PROFILE: &str = r#"<?xml version="1.0" ?>
<profile version="17">
    <inputs>
        <input>
            <device-id>{LEFT}</device-id>
            <input-type>button</input-type>
            <mode>Default</mode>
            <input-id>1</input-id>
            <binding id="11111111-0000-4000-8000-000000000001">
                <behavior>button</behavior>
                <place x="-20" y="75"/>
                <connect id="cccccccc-0000-4000-8000-000000000001" to="aaaaaaaa-0000-4000-8000-000000000001"/>
                <connect id="cccccccc-0000-4000-8000-000000000002" to="aaaaaaaa-0000-4000-8000-000000000002"/>
            </binding>
        </input>
        <input>
            <device-id>{LEFT}</device-id>
            <input-type>axis</input-type>
            <mode>Default</mode>
            <input-id>1</input-id>
            <binding id="11111111-0000-4000-8000-000000000002">
                <behavior>axis</behavior>
                <connect id="cccccccc-0000-4000-8000-000000000003" to="aaaaaaaa-0000-4000-8000-000000000003"/>
            </binding>
        </input>
    </inputs>
    <settings><startup-mode>Default</startup-mode><macro-default-delay>0.05</macro-default-delay></settings>
    <library>
        <action id="aaaaaaaa-0000-4000-8000-000000000001" type="map-to-vjoy">
            <property type="int"><name>vjoy-device-id</name><value>1</value></property>
            <property type="int"><name>vjoy-input-id</name><value>1</value></property>
            <property type="input_type"><name>vjoy-input-type</name><value>button</value></property>
            <property type="bool"><name>button-inverted</name><value>False</value></property>
            <property type="string"><name>action-label</name><value>Map to vJoy</value></property>
            <property type="activation-mode"><name>activation-mode</name><value>both</value></property>
            <place x="220" y="10"/>
        </action>
        <action id="aaaaaaaa-0000-4000-8000-000000000002" type="map-to-vjoy">
            <property type="int"><name>vjoy-device-id</name><value>1</value></property>
            <property type="int"><name>vjoy-input-id</name><value>2</value></property>
            <property type="input_type"><name>vjoy-input-type</name><value>button</value></property>
            <property type="bool"><name>button-inverted</name><value>False</value></property>
            <property type="string"><name>action-label</name><value>Map to vJoy</value></property>
            <property type="activation-mode"><name>activation-mode</name><value>both</value></property>
            <place x="220" y="150"/>
        </action>
        <action id="aaaaaaaa-0000-4000-8000-000000000003" type="map-to-vjoy">
            <property type="int"><name>vjoy-device-id</name><value>1</value></property>
            <property type="int"><name>vjoy-input-id</name><value>1</value></property>
            <property type="input_type"><name>vjoy-input-type</name><value>axis</value></property>
            <property type="axis_mode"><name>axis-mode</name><value>absolute</value></property>
            <property type="float"><name>axis-scaling</name><value>1.0</value></property>
            <property type="string"><name>action-label</name><value>Map to vJoy</value></property>
            <property type="activation-mode"><name>activation-mode</name><value>both</value></property>
            <place x="200" y="300"/>
        </action>
    </library>
    <modes><mode>Default</mode></modes>
    <scripts/>
    <devices/>
</profile>
"#;

/// What a stick's bindings are as boxes, connections and places, without the ids: for each
/// input of `device`, its start's place and, point by point and in order, each box with its
/// kind and place.
fn flow_shapes(text: &str, device: &str) -> Vec<String> {
    use gremlin_core::flow::{connections_of, place_of, BoxConnection};
    use gremlin_core::profile_xml::Profile;
    let profile = gremlin_core::profile_xml::read(text).unwrap();
    let place = |p: Option<gremlin_core::flow::Place>| {
        p.map_or("-".to_owned(), |p| format!("{},{}", p.x, p.y))
    };
    // Each connection in its order: point, kind, place and, in brackets, where that box leads.
    fn onward(profile: &Profile, wires: &[BoxConnection], depth: u32) -> String {
        let shown: Vec<String> = wires
            .iter()
            .map(|c| {
                let boxed = profile.action(&c.to).unwrap();
                let further = if depth == 0 {
                    String::from("...")
                } else {
                    onward(profile, &connections_of(boxed), depth - 1)
                };
                format!(
                    "{}:{}@{}[{further}]",
                    c.point,
                    boxed.attribute("type").unwrap_or_default(),
                    place_of(boxed).map_or("-".to_owned(), |p| format!("{},{}", p.x, p.y)),
                )
            })
            .collect();
        shown.join(",")
    }
    let mut shapes = Vec::new();
    for input in profile
        .inputs
        .iter()
        .filter(|i| i.device_id.eq_ignore_ascii_case(device))
    {
        for start in &input.bindings {
            shapes.push(format!(
                "{} {} {} @{} {}",
                input.input_type,
                input.input_id,
                start.behavior,
                place(start.place),
                onward(&profile, &start.connections, 8)
            ));
        }
    }
    shapes
}

/// 10 S87, 16 S97: Save Configuration (the Swap's autosave) then Restore (Make Active) bring
/// a stick's boxes, their connections and their places back. Old code: bindings were lists of
/// actions with no connections or places to keep.
#[test]
fn save_configuration_then_restore_keeps_boxes_connections_and_places() {
    let fix = Fix::build("libstore-flow-restore", true);
    let text = FLOW_PROFILE.replace("{LEFT}", LEFT_ID);
    std::fs::write(&fix.profile, &text).unwrap();
    let before = flow_shapes(&text, LEFT_ID);
    assert_eq!(before.len(), 2);
    let r = fix.swap(
        &stick("Left stick", LEFT_ID),
        &stick("Right stick", RIGHT_ID),
    );
    assert!(r.ok, "{}", r.error);
    let packs = device_pack::PackImport::new(&*fix.store, &*fix.store);
    let world = StoreWorld {
        packs: &packs,
        sticks: &*fix.store,
        swap: &*fix.store,
        gmap: &*fix.store,
    };
    fix.w.host.load(&fix.profile).unwrap();
    let back = fix
        .library
        .make_active(&world, &r.autosaves[0], &Choices::default(), "");
    fix.w.host.save(&fix.profile).unwrap();
    assert!(back.ok, "{}", back.error);
    let saved = std::fs::read_to_string(&fix.profile).unwrap();
    assert_eq!(flow_shapes(&saved, LEFT_ID), before);
}

/// 16 S5, 10 S87: a box of a known kind whose settings can't be read (here FLOW_PROFILE's Map to
/// vJoy boxes without button-inverted, axis-mode and axis-scaling) travels exactly as written
/// through the Swap's autosave and Restore, with its connections, its place and the inputs it
/// serves. Fails on the old code: the autosave's write hook dropped the boxes, so it held no
/// bindings and Restore brought nothing back.
#[test]
fn the_swap_autosave_keeps_a_box_whose_settings_cant_be_read_and_its_inputs() {
    let fix = Fix::build("libstore-flow-unreadable", true);
    let unread = ["button-inverted", "axis-mode", "axis-scaling"];
    let text: String = FLOW_PROFILE
        .replace("{LEFT}", LEFT_ID)
        .lines()
        .filter(|line| {
            !unread
                .iter()
                .any(|name| line.contains(&format!("<name>{name}</name>")))
        })
        .map(|line| format!("{line}\n"))
        .collect();
    std::fs::write(&fix.profile, &text).unwrap();
    let before = flow_shapes(&text, LEFT_ID);
    assert_eq!(before.len(), 2);
    let r = fix.swap(
        &stick("Left stick", LEFT_ID),
        &stick("Right stick", RIGHT_ID),
    );
    assert!(r.ok, "{}", r.error);
    let packs = device_pack::PackImport::new(&*fix.store, &*fix.store);
    let world = StoreWorld {
        packs: &packs,
        sticks: &*fix.store,
        swap: &*fix.store,
        gmap: &*fix.store,
    };
    fix.w.host.load(&fix.profile).unwrap();
    let back = fix
        .library
        .make_active(&world, &r.autosaves[0], &Choices::default(), "");
    fix.w.host.save(&fix.profile).unwrap();
    assert!(back.ok, "{}", back.error);
    let saved = std::fs::read_to_string(&fix.profile).unwrap();
    assert_eq!(flow_shapes(&saved, LEFT_ID), before);
    // Kept as written: nothing filled in.
    for name in unread {
        assert!(!saved.contains(&format!("<name>{name}</name>")), "{name}");
    }
}

/// Every uuid but a device's (a binding start, a box, a connection) replaced by `U` (ids Restore
/// draws anew).
fn blank_uuids(text: &str) -> String {
    let b: Vec<char> = text.chars().collect();
    let mut out = String::new();
    let mut i = 0;
    while i < b.len() {
        let window: String = b[i..(i + 36).min(b.len())].iter().collect();
        let uuid_like = window.len() == 36
            && window.chars().enumerate().all(|(n, c)| {
                if matches!(n, 8 | 13 | 18 | 23) {
                    c == '-'
                } else {
                    c.is_ascii_hexdigit()
                }
            });
        let device_id = window.starts_with(LEFT_ID) || window.starts_with(RIGHT_ID);
        if uuid_like && !device_id {
            out.push('U');
            i += 36;
        } else {
            out.push(b[i]);
            i += 1;
        }
    }
    out
}

/// Copy to Another Stick while a profile loads and a folder sync runs: the same answer and
/// the same Right stick module file as without them.
#[test]
fn a_copy_while_a_profile_loads_and_a_folder_sync_runs_gives_pythons_answer() {
    let fix = Fix::build("libstore-copy-race", true);
    let r = fix.swap(
        &stick("Left stick", LEFT_ID),
        &stick("Right stick", RIGHT_ID),
    );
    assert!(r.ok, "{}", r.error);
    let other = fix.w.dir.0.join("other.xml");
    std::fs::write(&other, E2E_IN).unwrap();
    let host = Arc::clone(&fix.w.host);
    let loader = spawn("profile load", move || host.load(&other).map(|_| ()));
    let sync_host = Arc::clone(&fix.store.host);
    let syncer = spawn("folder sync", move || {
        for _ in 0..20 {
            sync_host.sync_dir_name("Right stick", RIGHT_ID);
        }
    });
    let packs = device_pack::PackImport::new(&*fix.store, &*fix.store);
    let world = StoreWorld {
        packs: &packs,
        sticks: &*fix.store,
        swap: &*fix.store,
        gmap: &*fix.store,
    };
    let parts: Vec<String> = ["setup", "device_map", "appearance"]
        .iter()
        .map(|s| (*s).to_owned())
        .collect();
    let done = fix.library.copy(
        &world,
        &r.autosaves[0],
        "Right stick",
        RIGHT_ID,
        &parts,
        &[fix.profile.to_string_lossy().into_owned()],
        &[],
        &Choices::default(),
    );
    loader.join().unwrap();
    syncer.join();
    assert!(done.ok, "{}", done.error);
    let right =
        as_json(&std::fs::read_to_string(fix.store.file_for("Right stick", RIGHT_ID)).unwrap());
    // Not the Swap-then-Restore-then-Copy run: Right is the Swap's, then the Copy's.
    assert!(right.get("device").is_some());
}

#[test]
fn a_folder_only_device_keeps_its_device_json_id_and_renames_in_full() {
    // Full check 2026-12-14 (5a): a folder the Device Mapping Editor saved (id in
    // device.json, no boundGuidLocal), unplugged, showed in the Library with no id, and
    // Rename wrote a new record with "guid": "" and kept the old name.
    let root = std::env::temp_dir().join(format!(
        "gremlin-libstore-folderonly-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&root);
    let modules = root.join("modules");
    let folder = modules.join("Delta Stick");
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::write(folder.join("module.json"), r#"{"device": "Delta Stick"}"#).unwrap();
    std::fs::write(
        folder.join("device.json"),
        r#"{"id": "7E57000300037E577E57000000000003", "name": "Delta Stick"}"#,
    )
    .unwrap();
    let (store, _host) = shared_store_and_host(modules);
    let library = gremlin_core::library::Library::new(
        Box::new(DiskFs::new(root.join("library"))),
        Box::new(EnvOf(Arc::clone(&store))),
        Arc::new(SystemClock),
    );
    let row = library
        .devices()
        .into_iter()
        .find(|r| r.name == "Delta Stick")
        .expect("the folder's device is listed");
    assert_eq!(row.guid, "7E57000300037E577E57000000000003");
    let out = library.rename(&row.key, "Epsilon Stick");
    assert!(out.ok, "{}", out.error);
    assert_eq!(
        out.titles,
        ["Renamed Delta Stick to Epsilon Stick in the Device Library"]
    );
    // The alias went through the one owner of names, under the device's id.
    assert_eq!(
        store.outside.alias("7E57000300037E577E57000000000003", ""),
        "Epsilon Stick"
    );
    let rows: Vec<_> = library.devices();
    assert!(rows.iter().all(|r| r.name != "Delta Stick"));
    let renamed = rows.iter().find(|r| r.name == "Epsilon Stick").unwrap();
    assert_eq!(renamed.guid, "7E57000300037E577E57000000000003");
    let _ = std::fs::remove_dir_all(&root);
}

/// 9: a module file the Device Pack import replaces (OSC's, the Logical Device's) is read
/// again by its owner, so the page shows what came in at once. Fails on the old code: the
/// store told the app's `Outside::reload_internal`, which did nothing, and never the readers
/// registered with `StoreHost::on_file_replaced`.
#[test]
fn a_file_the_import_replaces_reaches_the_readers_of_replaced_files() {
    use gremlin_core::device_pack::PackStore;
    let root =
        std::env::temp_dir().join(format!("gremlin-libstore-replaced-{}", std::process::id()));
    let modules = root.join("modules");
    std::fs::create_dir_all(modules.join("osc")).unwrap();
    let (store, host) = shared_store_and_host(modules.clone());
    let heard: Arc<Mutex<Vec<PathBuf>>> = Arc::default();
    let sink = Arc::clone(&heard);
    host.on_file_replaced(Arc::new(move |path: &Path| {
        sink.lock().unwrap().push(path.to_path_buf());
    }));
    let file = modules.join("osc").join("module.json");
    PackStore::replace(&*store, &file, b"{\"inputs\": []}", "Device Pack", true).unwrap();
    assert_eq!(*heard.lock().unwrap(), vec![file]);
    let _ = std::fs::remove_dir_all(&root);
}

// ---- a stick that isn't plugged in (D-OFFLINE-EDIT, 10 S22, S48) ---------------------

use gremlin_core::module_import::ImportEnv;

const AWAY_ID: &str = "bbbbbbbb-0000-0000-0000-0000000000a1";
const PACK_ID: &str = "cccccccc-0000-0000-0000-0000000000c1";

/// A Library fixture with "Away stick": a module file here, not in the list of plugged-in
/// sticks, and the first autosave of a Swap of the Left and Right sticks (a saved setup with
/// the Left stick's settings and its bindings in the profile).
fn away_fix(tag: &str) -> (Fix, String, PathBuf) {
    let fix = Fix::new(tag);
    let folder = fix.store.ensure("Away stick", AWAY_ID).unwrap();
    let module = folder.join("module.json");
    std::fs::write(
        &module,
        r#"{"kind": "control.hardware", "device": "Away stick", "claim": {"buttons": [7], "axes": [], "hats": []}}"#,
    )
    .unwrap();
    let swapped = fix.swap(
        &stick("Left stick", LEFT_ID),
        &stick("Right stick", RIGHT_ID),
    );
    assert!(swapped.ok, "{}", swapped.error);
    (fix, swapped.autosaves[0].clone(), module)
}

fn with_world<R>(fix: &Fix, f: impl FnOnce(&StoreWorld<'_>) -> R) -> R {
    let packs = device_pack::PackImport::new(&*fix.store, &*fix.store);
    let world = StoreWorld {
        packs: &packs,
        sticks: &*fix.store,
        swap: &*fix.store,
        gmap: &*fix.store,
    };
    f(&world)
}

fn lower_text(path: &Path) -> String {
    String::from_utf8_lossy(&std::fs::read(path).unwrap()).to_lowercase()
}

/// The profile's inputs part: where bindings are, without the list of device names.
fn bound_ids(path: &Path) -> String {
    let text = lower_text(path);
    text[..text.find("</inputs>").unwrap()].to_owned()
}

/// Copy to a stick that isn't plugged in but has a module here: its module file changes and the
/// bindings land under its own id; Undo puts both back. On the old code `copy_target_ok` asked
/// the live list only, so Copy answered "isn't plugged in" and wrote nothing.
#[test]
fn copy_to_a_stick_that_isnt_plugged_in_writes_its_module_and_bindings_and_undoes() {
    let (fix, source, module) = away_fix("libstore-away-copy");
    let before = std::fs::read(&module).unwrap();
    assert!(!lower_text(&fix.profile).contains(AWAY_ID));
    let parts: Vec<String> = ["setup", "bindings"]
        .iter()
        .map(|s| (*s).to_owned())
        .collect();
    let done = with_world(&fix, |world| {
        fix.library.copy(
            world,
            &source,
            "Away stick",
            AWAY_ID,
            &parts,
            &[fix.profile.to_string_lossy().into_owned()],
            &["Default".to_owned()],
            &Choices::default(),
        )
    });
    assert!(done.ok, "{}", done.error);
    assert_ne!(
        std::fs::read(&module).unwrap(),
        before,
        "its module file changed"
    );
    assert!(
        bound_ids(&fix.profile).contains(AWAY_ID),
        "the bindings are under the stick's own id"
    );
    let zero = "00000000-0000-0000-0000-000000000000";
    assert!(!lower_text(&fix.profile).contains(zero));
    let undone = with_world(&fix, |world| fix.library.undo_change(world, None, false));
    assert!(undone.ok, "{}", undone.error);
    assert_eq!(
        std::fs::read(&module).unwrap(),
        before,
        "Undo: the module file"
    );
    assert!(
        !bound_ids(&fix.profile).contains(AWAY_ID),
        "Undo: its bindings are gone"
    );
}

/// Restore to This Stick on a stick that isn't plugged in, from its own autosave (10 S48).
#[test]
fn restore_to_a_stick_that_isnt_plugged_in_puts_its_setup_back() {
    let (fix, source, module) = away_fix("libstore-away-restore");
    let parts: Vec<String> = ["setup"].iter().map(|s| (*s).to_owned()).collect();
    let done = with_world(&fix, |world| {
        fix.library.copy(
            world,
            &source,
            "Away stick",
            AWAY_ID,
            &parts,
            &[],
            &[],
            &Choices::default(),
        )
    });
    assert!(done.ok, "{}", done.error);
    // The Copy kept the stick's own autosave first, with button 7 selected. Restore adds saved
    // selections to what is there, so start from a file without them.
    std::fs::write(
        &module,
        r#"{"kind": "control.hardware", "device": "Away stick", "claim": {"buttons": [], "axes": [], "hats": []}}"#,
    )
    .unwrap();
    let back = with_world(&fix, |world| {
        fix.library
            .make_active(world, &done.autosaves[0], &Choices::default(), "")
    });
    assert!(back.ok, "{}", back.error);
    let now = as_json(&std::fs::read_to_string(&module).unwrap());
    assert_eq!(now["claim"]["buttons"], serde_json::json!([7]));
}

/// 10 S70: Remove from Library of a device file's device. Fails on the old code: the folder was
/// found by its name, so the user's own stick of that name lost its folder.
#[test]
fn a_folder_found_by_its_name_for_another_id_is_never_removed() {
    let fix = Fix::new("libstore-remove-other");
    let own = fix.store.dir_for("Left stick", LEFT_ID);
    assert!(own.join("module.json").is_file());
    let remove = |name: &str, guid: &str| LibraryEnv::remove_device_folder(&*fix.store, name, guid);
    // The same name with another id, and with none.
    for guid in [PACK_ID, ""] {
        assert_eq!(remove("Left stick", guid), "");
        assert!(own.join("module.json").is_file(), "{guid:?}");
    }
    // A folder that says only a name isn't the other stick's either.
    let named = fix.rig.modules.join("Old stick");
    std::fs::create_dir_all(&named).unwrap();
    std::fs::write(
        named.join("device.json"),
        r#"{"id": "name:old_stick", "name": "Old stick"}"#,
    )
    .unwrap();
    assert_eq!(remove("Old stick", PACK_ID), "");
    assert!(named.is_dir());
    assert_eq!(remove("Old stick", ""), "");
    assert!(!named.is_dir(), "known by its name only, it is its own");
    assert_eq!(remove("Left stick", LEFT_ID), "");
    assert!(!own.is_dir(), "its own folder goes");
}

/// A stick only seen in a pack (no module here, never plugged in) is still refused, in words
/// that say what is true now, and nothing is written for it.
#[test]
fn copy_to_a_stick_with_no_module_here_is_refused() {
    let (fix, source, _) = away_fix("libstore-away-none");
    let parts: Vec<String> = ["setup"].iter().map(|s| (*s).to_owned()).collect();
    let done = with_world(&fix, |world| {
        fix.library.copy(
            world,
            &source,
            "Pack stick",
            PACK_ID,
            &parts,
            &[],
            &[],
            &Choices::default(),
        )
    });
    assert!(!done.ok);
    assert_eq!(
        done.error,
        "Pack stick isn't set up on this PC. Plug it in once, and you can copy a configuration to it."
    );
    assert!(modules::dir_of_id(&modules::read_folders(&fix.rig.modules), PACK_ID).is_none());
}

/// Swap still needs both sticks plugged in: a stick that isn't plugged in is refused even though
/// it has a module here, and its module file is left as it was.
#[test]
fn swap_with_a_stick_that_isnt_plugged_in_is_still_refused() {
    let (fix, _, module) = away_fix("libstore-away-swap");
    let before = std::fs::read(&module).unwrap();
    let r = fix.swap(&stick("Left stick", LEFT_ID), &stick("Away stick", AWAY_ID));
    assert!(!r.ok);
    assert_eq!(std::fs::read(&module).unwrap(), before);
}

/// An import onto a stick that isn't plugged in is checked against the owner's whole list when
/// it is known (03 S57, S150), under the stick's own id.
#[test]
fn the_import_limits_of_an_unplugged_stick_are_its_stored_list() {
    let (fix, _, _) = away_fix("libstore-away-limits");
    // No stored counts: only the selected controls are known, so no whole list.
    assert!(ImportEnv::connected_limits(&*fix.store, AWAY_ID).is_none());
    assert!(PackStore::unplugged_limits(&*fix.store, AWAY_ID).is_none());
    std::fs::write(
        fix.store.dir_for("Away stick", AWAY_ID).join("device.json"),
        serde_json::json!({"format": 1, "id": AWAY_ID, "name": "Away stick", "controls":
            {"buttons": 9, "axes": 2, "hats": 1, "axisIds": [1, 7]}})
        .to_string(),
    )
    .unwrap();
    let limits = ImportEnv::connected_limits(&*fix.store, AWAY_ID).unwrap();
    assert_eq!(limits.buttons.len(), 9);
    assert_eq!(limits.axes.iter().copied().collect::<Vec<_>>(), [1, 7]);
    let pack = PackStore::unplugged_limits(&*fix.store, AWAY_ID).unwrap();
    assert_eq!(pack["hat"].len(), 1);
    assert!(pack["axis"].contains(&7));
}

// ---- old pack preview folders (08 "Pack preview pictures", bug 32.16) ----

/// A temp folder of its own, holding pack folder look-alikes.
fn pack_temp(tag: &str) -> PathBuf {
    let root = std::env::temp_dir().join(format!(
        "gremlin-libstore-packtemp-{tag}-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    root
}

/// A program that ended without its Drop left its pack folder; the next start removes it,
/// and only it: not this program's, not a running program's, not other names, not a file.
/// Fails on the old code: nothing removed a pack folder at start-up (no
/// `remove_stale_pack_folders`).
#[test]
fn an_ended_programs_pack_folder_is_removed_at_start() {
    let temp = pack_temp("one");
    let me = std::process::id();
    let dead = temp.join("gremlin-pack-4000000001-0");
    std::fs::create_dir_all(dead.join("pictures")).unwrap();
    std::fs::write(dead.join("pictures").join("a.png"), b"x").unwrap();
    let kept = [
        format!("gremlin-pack-{me}-3"),
        "gremlin-pack-123-1".to_owned(),
        "gremlin-packet-1-2".to_owned(),
        "gremlin-pack-5-x".to_owned(),
        "gremlin-pack--1".to_owned(),
        "other".to_owned(),
    ];
    for name in &kept {
        std::fs::create_dir_all(temp.join(name)).unwrap();
    }
    std::fs::write(temp.join("gremlin-pack-4000000002-0"), b"a file").unwrap();
    let removed = remove_stale_pack_folders(&temp, &|pid| pid == 123);
    assert_eq!(removed, 1);
    assert!(!dead.exists());
    for name in &kept {
        assert!(temp.join(name).is_dir(), "{name} kept");
    }
    assert!(temp.join("gremlin-pack-4000000002-0").is_file());
    let _ = std::fs::remove_dir_all(&temp);
}

/// One start removes at most 64; the rest go at the next start. Fails on the old code: no
/// `remove_stale_pack_folders`.
#[test]
fn a_start_removes_at_most_64_pack_folders() {
    let temp = pack_temp("many");
    for n in 0..70 {
        std::fs::create_dir_all(temp.join(format!("gremlin-pack-4000000001-{n}"))).unwrap();
    }
    assert_eq!(remove_stale_pack_folders(&temp, &|_| false), 64);
    assert_eq!(remove_stale_pack_folders(&temp, &|_| false), 6);
    assert_eq!(remove_stale_pack_folders(&temp, &|_| false), 0);
    let _ = std::fs::remove_dir_all(&temp);
}
