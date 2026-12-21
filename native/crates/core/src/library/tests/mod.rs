// SPDX-License-Identifier: GPL-3.0-only

//! The Library's tests, by subject; the helpers they share are here.

mod bg_packs;
mod configurations;
mod delete_remove;
mod keeping_autosave;
mod keys;
mod list_disk;
mod list_merge;
mod move_plain_text;
mod names;
mod pack_read_plain;
mod restore_history;
mod search_misc;
mod states;
mod undo_steps;

use super::*;
use crate::clock::VirtualClock;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::time::{Duration, UNIX_EPOCH};

const GMAP: &[u8] =
    include_bytes!("../../../../../../test/golden_files/stores/samples/library/setup1.gmap");

const GOLDEN_LIST: &str =
    include_str!("../../../../../../test/golden_files/stores/samples/library/library.json");

/// 2026-12-11 10:30:00 UTC, the moment the golden list was made at.
const START: u64 = 1_796_985_000;

const NAME: &str = "Stick A";

const GUID: &str = "{AAAAAAAA-1111-2222-3333-444455556666}";

const TWIN_1: &str = "{EEEEEEEE-0001-2222-3333-444455556666}";

const TWIN_2: &str = "{EEEEEEEE-0006-2222-3333-444455556666}";

static COUNTER: AtomicU32 = AtomicU32::new(0);

/// A fresh temporary folder, removed at the end of the test.
struct Dir(PathBuf);

impl Dir {
    fn new() -> Dir {
        let n = COUNTER.fetch_add(1, Ordering::SeqCst);
        let p =
            std::env::temp_dir().join(format!("gremlin-library-test-{}-{n}", std::process::id()));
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

#[derive(Default)]
struct EnvState {
    connected: Vec<(String, String)>,
    set_up: Vec<SetUp>,
    internal: Vec<InternalInput>,
    built_in: Vec<String>,
    aliases: HashMap<String, String>,
    removed_folders: Vec<String>,
    folder_refusal: String,
    alias_refusal: String,
    /// Each `set_alias(guid, name)` asked for, in order.
    alias_calls: Vec<(String, String)>,
}

struct FakeEnv(Arc<Mutex<EnvState>>);

impl LibraryEnv for FakeEnv {
    fn connected(&self) -> Vec<(String, String)> {
        lock(&self.0).connected.clone()
    }
    fn set_up(&self) -> Vec<SetUp> {
        lock(&self.0).set_up.clone()
    }
    fn is_built_in_guid(&self, guid: &str) -> bool {
        let want = stored_guid_key(guid);
        !want.is_empty()
            && lock(&self.0)
                .built_in
                .iter()
                .any(|g| stored_guid_key(g) == want)
    }
    fn internal_inputs(&self) -> Vec<InternalInput> {
        lock(&self.0).internal.clone()
    }
    fn device_kind(&self, guid: &str, _own_name: &str) -> String {
        lock(&self.0)
            .internal
            .iter()
            .find(|i| stored_guid_key(&i.guid) == stored_guid_key(guid))
            .map(|i| i.kind.clone())
            .unwrap_or_default()
    }
    fn alias(&self, guid: &str, default: &str) -> String {
        lock(&self.0)
            .aliases
            .get(&stored_guid_key(guid))
            .cloned()
            .unwrap_or_else(|| default.to_owned())
    }
    fn set_alias(&self, guid: &str, name: &str) -> String {
        let mut s = lock(&self.0);
        if !s.alias_refusal.is_empty() {
            return s.alias_refusal.clone();
        }
        s.alias_calls.push((guid.to_owned(), name.to_owned()));
        // An empty value removes the user's name (S67 step 4).
        if name.is_empty() {
            s.aliases.remove(&stored_guid_key(guid));
        } else {
            s.aliases.insert(stored_guid_key(guid), name.to_owned());
        }
        String::new()
    }
    fn remove_device_folder(&self, name: &str, _guid: &str) -> String {
        let mut s = lock(&self.0);
        if !s.folder_refusal.is_empty() {
            return s.folder_refusal.clone();
        }
        s.removed_folders.push(name.to_owned());
        String::new()
    }
}

/// Writes of `.gmap` files fail (a full disk) or are garbled (can't be
/// read back), as the tests ask.
struct FlakyFs {
    inner: DiskFs,
    fail: Arc<AtomicBool>,
    garble: Arc<AtomicBool>,
    fail_list: Arc<AtomicBool>,
}

impl LibraryFs for FlakyFs {
    fn read(&self, rel: &str) -> io::Result<Option<Vec<u8>>> {
        self.inner.read(rel)
    }
    fn write(&self, rel: &str, data: &[u8]) -> io::Result<()> {
        if rel.ends_with(GMAP_EXT) {
            if self.fail.load(Ordering::SeqCst) {
                return Err(io::Error::other("No space left on device"));
            }
            if self.garble.load(Ordering::SeqCst) {
                return self.inner.write(rel, b"not a zip");
            }
        } else if self.fail_list.load(Ordering::SeqCst) {
            return Err(io::Error::other("No space left on device"));
        }
        self.inner.write(rel, data)
    }
    fn remove_file(&self, rel: &str) -> io::Result<()> {
        self.inner.remove_file(rel)
    }
    fn exists(&self, rel: &str) -> bool {
        self.inner.exists(rel)
    }
    fn size(&self, rel: &str) -> u64 {
        self.inner.size(rel)
    }
    fn dirs(&self) -> Vec<String> {
        self.inner.dirs()
    }
    fn files_below(&self, dir: &str) -> Vec<String> {
        self.inner.files_below(dir)
    }
    fn remove_dir_if_empty(&self, dir: &str) {
        self.inner.remove_dir_if_empty(dir);
    }
    fn display(&self, rel: &str) -> String {
        self.inner.display(rel)
    }
}

struct Fx {
    lib: Library,
    _dir: Dir,
    env: Arc<Mutex<EnvState>>,
    clock: Arc<VirtualClock>,
    fail: Arc<AtomicBool>,
    garble: Arc<AtomicBool>,
    fail_list: Arc<AtomicBool>,
}

fn fx() -> Fx {
    let dir = Dir::new();
    let env = Arc::new(Mutex::new(EnvState::default()));
    let clock = Arc::new(VirtualClock::new(
        UNIX_EPOCH + Duration::from_secs(START),
        Duration::ZERO,
    ));
    let fail = Arc::new(AtomicBool::new(false));
    let garble = Arc::new(AtomicBool::new(false));
    let fail_list = Arc::new(AtomicBool::new(false));
    let counter = Arc::new(AtomicU32::new(1));
    let lib = Library::new(
        Box::new(FlakyFs {
            inner: DiskFs::new(dir.0.clone()),
            fail: Arc::clone(&fail),
            garble: Arc::clone(&garble),
            fail_list: Arc::clone(&fail_list),
        }),
        Box::new(FakeEnv(Arc::clone(&env))),
        Arc::clone(&clock) as Arc<dyn Clock>,
    )
    .with_offset(UtcOffset::UTC)
    .with_keys(move |prefix| format!("{prefix}-{:08x}", counter.fetch_add(1, Ordering::SeqCst)));
    Fx {
        lib,
        _dir: dir,
        env,
        clock,
        fail,
        garble,
        fail_list,
    }
}

impl Fx {
    fn module(&self, name: &str, guid: &str) {
        lock(&self.env).set_up.push(SetUp {
            name: name.to_owned(),
            guid: guid.to_owned(),
            slug: name.to_owned(),
            built_in: false,
        });
    }
    fn plug(&self, name: &str, guid: &str) {
        lock(&self.env)
            .connected
            .push((name.to_owned(), guid.to_owned()));
    }
    fn unplug_all(&self) {
        lock(&self.env).connected.clear();
    }
    fn row(&self, key: &str) -> DeviceRow {
        self.lib.device(key).expect("device row")
    }
    fn first(&self) -> DeviceRow {
        self.lib
            .devices()
            .into_iter()
            .find(|r| !r.built_in)
            .expect("a device")
    }
    fn write_list(&self, text: &str) {
        self.lib.fs.write(LIST_NAME, text.as_bytes()).unwrap();
    }
    fn gmaps(&self) -> usize {
        self.lib
            .fs
            .dirs()
            .iter()
            .flat_map(|d| self.lib.fs.files_below(d))
            .filter(|f| f.ends_with(GMAP_EXT))
            .count()
    }
    fn add_records(&self, records: Vec<Value>) {
        let mut doc = self.lib.read();
        devices_mut(&mut doc).extend(records);
        self.lib.save(&doc).ok().unwrap();
    }
}

fn draft(name: &str, origin: &str, own: bool, reason: &str) -> SetupDraft {
    SetupDraft {
        name: name.to_owned(),
        origin: origin.to_owned(),
        own,
        reason: reason.to_owned(),
        holds: vec!["setup".to_owned(), "calibration".to_owned()],
        profiles: Vec::new(),
        vjoys: Map::new(),
        covers: (origin == "autosave").then(|| vec!["setup".to_owned(), "bindings".to_owned()]),
        module_file: if origin == "autosave" {
            "module.json".to_owned()
        } else {
            String::new()
        },
        pack: GMAP.to_vec(),
        ..SetupDraft::default()
    }
}

fn autosave(fx: &Fx, reason: &str) -> LibResult {
    fx.lib.keep_setups(
        NAME,
        GUID,
        &[draft(reason, "autosave", false, reason)],
        false,
        &format!("Autosave: {reason}"),
    )
}

fn save(fx: &Fx, name: &str) -> LibResult {
    fx.lib
        .keep_setups(NAME, GUID, &[draft(name, "user", true, "")], false, "Saved")
}

/// A device file of "Stick A" made on another PC, where the stick has the id `guid`.
fn device_file(guid: &str) -> Vec<u8> {
    crate::stores::PackMembers {
        members: vec![
            (
                "gmap.json".to_owned(),
                json!({"format": "gremlin-device", "version": 1, "device": NAME,
                       "deviceName": NAME, "id": guid, "parts": ["folder"]})
                .to_string()
                .into_bytes(),
            ),
            (
                "module.json".to_owned(),
                json!({"device": NAME}).to_string().into_bytes(),
            ),
        ],
    }
    .write()
    .unwrap()
}

/// Each History entry the Library writes, as History holds it.
#[derive(Default)]
struct Entries(Mutex<Vec<Map<String, Value>>>);

impl LibraryRecorder for Entries {
    fn keep_file(&self, _content: &[u8], _file_name: &str) -> String {
        String::new()
    }
    fn record(&self, title: &str, _subject: Value, before: Value, after: Value) {
        let mut e = Map::new();
        e.insert("title".into(), json!(title));
        e.insert("before".into(), before);
        e.insert("after".into(), after);
        lock(&self.0).push(e);
    }
    fn restore_title(&self, entry: &Map<String, Value>, which: &str) -> String {
        format!("{which}: {}", entry["title"].as_str().unwrap_or(""))
    }
}

struct FakeHistory {
    entries: Mutex<Vec<HistoryRef>>,
    restored: Mutex<Vec<(String, String)>>,
    fail_on: Mutex<Option<String>>,
    groups: Mutex<Vec<String>>,
}

impl HistoryPort for FakeHistory {
    fn recorded_since(&self, since: f64) -> Vec<HistoryRef> {
        let mut v: Vec<HistoryRef> = lock(&self.entries)
            .iter()
            .filter(|e| e.at >= since)
            .cloned()
            .collect();
        v.reverse();
        v
    }
    fn restore(&self, id: &str, which: &str) -> Result<String, String> {
        if lock(&self.fail_on).as_deref() == Some(id) {
            return Err("It can't be put back.".to_owned());
        }
        lock(&self.restored).push((id.to_owned(), which.to_owned()));
        Ok(String::new())
    }
    fn begin_group(&self, title: &str, which: &str, ids: &[String]) -> String {
        lock(&self.groups).push(format!("begin {title} {which} {}", ids.join(",")));
        "t1".to_owned()
    }
    fn end_group(&self, token: &str) {
        lock(&self.groups).push(format!("end {token}"));
    }
}

fn history() -> Arc<FakeHistory> {
    Arc::new(FakeHistory {
        entries: Mutex::new(Vec::new()),
        restored: Mutex::new(Vec::new()),
        fail_on: Mutex::new(None),
        groups: Mutex::new(Vec::new()),
    })
}

struct KeptMap(HashMap<String, Vec<u8>>);

impl KeptFiles for KeptMap {
    fn kept_file(&self, name: &str) -> Option<Vec<u8>> {
        self.0.get(name).cloned()
    }
}

fn list_text(f: &Fx) -> String {
    String::from_utf8(f.lib.fs.read(LIST_NAME).unwrap().unwrap()).unwrap()
}

fn setup_keys(f: &Fx) -> Vec<String> {
    f.first().setups.iter().map(|s| s.key.clone()).collect()
}

/// The pack's file name in the list (`setups[].file`), as History notes it.
fn rel_of(f: &Fx, key: &str) -> String {
    let doc: Value = serde_json::from_str(&list_text(f)).unwrap();
    doc["devices"][0]["setups"]
        .as_array()
        .unwrap()
        .iter()
        .find(|s| key_of(s) == key)
        .map(|s| s["file"].as_str().unwrap().to_owned())
        .unwrap()
}
