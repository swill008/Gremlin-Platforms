use super::*;
use crate::clock::VirtualClock;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::time::{Duration, UNIX_EPOCH};

const GMAP: &[u8] =
    include_bytes!("../../../../../test/golden_files/stores/samples/library/setup1.gmap");
const GOLDEN_LIST: &str =
    include_str!("../../../../../test/golden_files/stores/samples/library/library.json");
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

/// R7 (J2W8-LIB-IMPORT-TEXT): a file the Library can't read is refused in
/// `_read_pack`'s own words (and `_too_new`'s), for every kind of unreadable pack.
#[test]
fn an_unreadable_pack_is_refused_in_pythons_words() {
    let cases: Vec<serde_json::Value> = serde_json::from_str(include_str!(
        "../../../../../test/golden_files/library_import_text_expected.json"
    ))
    .unwrap();
    assert!(cases.len() >= 19);
    let mut bad = Vec::new();
    for case in &cases {
        let hex = case["hex"].as_str().unwrap();
        let data: Vec<u8> = (0..hex.len() / 2)
            .map(|i| u8::from_str_radix(&hex[2 * i..2 * i + 2], 16).unwrap())
            .collect();
        let got = fx()
            .lib
            .import_pack("case.gmap", "case", &data, &ImportTexts::default());
        // Gripe 92: this golden pins Python's words; the plain sentence stands in for the
        // part after "it can read." (a too-big file keeps its own sentence).
        let python = case["error"].as_str().unwrap();
        let want = match python.strip_prefix("case.gmap is not a device file (.gmap) it can read. ")
        {
            Some(rest) if rest.starts_with("This file is too big to read") => rest.to_owned(),
            Some(rest) => plain_read_reason(FileKind::DeviceFile, rest),
            None => python.to_owned(),
        };
        let want = want.as_str();
        if got.ok || got.error != want {
            bad.push(format!(
                "{}\n  Python {want}\n  Rust   {} (ok {})",
                case["name"], got.error, got.ok
            ));
        }
    }
    assert!(bad.is_empty(), "{} differ:\n{}", bad.len(), bad.join("\n"));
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

/// Imported as the file says it, with no stick chosen.
fn import(fx: &Fx, file: &str, data: &[u8]) -> LibResult {
    let look = fx.lib.look_at_pack(file, "file", data).unwrap();
    let texts = ImportTexts {
        name: look.name,
        made_by: look.made_by,
        description: look.description,
        onto: None,
    };
    fx.lib.import_pack(file, "file", data, &texts)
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

// ---- LIB-BG-PACKS (10 section 6): pack file work runs while the event loop turns ----

/// The Library's folder with each `.gmap` write noting the thread it ran on and waiting
/// (bounded) for the event loop's probe to turn (a slow disk).
struct SlowPacks {
    inner: DiskFs,
    release: Arc<crate::sync::Event>,
    packs_on: Arc<Mutex<Vec<std::thread::ThreadId>>>,
}

impl LibraryFs for SlowPacks {
    fn read(&self, rel: &str) -> io::Result<Option<Vec<u8>>> {
        self.inner.read(rel)
    }
    fn write(&self, rel: &str, data: &[u8]) -> io::Result<()> {
        if rel.ends_with(GMAP_EXT) {
            lock(&self.packs_on).push(std::thread::current().id());
            // Bounded: when nothing turns the event loop meanwhile, the write goes on.
            self.release.wait_timeout(Duration::from_secs(2));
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

struct Pumped<T> {
    out: T,
    /// Event-loop turns while the change ran (each read the list, as a refresh does).
    turns: u32,
    /// The thread the change was called on (the one that turns the loop).
    caller: std::thread::ThreadId,
}

/// Runs `change` on a thread of its own that has the event-loop pump installed, inside
/// responsive() (the Device Library window's change on the Qt thread). Each turn of the
/// loop reads the list (`devices()`, which takes the Library's lock: a list refresh or a
/// plan timer) and lets a waiting pack write go on. Bounded: a change that hangs (a turn
/// waiting for the lock its own thread holds) fails the test after 20 s.
fn pumped<T: Send + 'static>(
    lib: Arc<Library>,
    release: Arc<crate::sync::Event>,
    change: impl FnOnce(&Library) -> T + Send + 'static,
) -> Pumped<T> {
    use crate::library_profiles::{responsive_enter, responsive_exit, set_pump, PUMP_TESTS};
    let _turn = lock(&PUMP_TESTS);
    let (tx, rx) = std::sync::mpsc::channel();
    crate::threads::start(
        "Pump test change",
        move || {
            let turns = Arc::new(AtomicU32::new(0));
            let (refresh, counted) = (Arc::clone(&lib), Arc::clone(&turns));
            set_pump(Some(Arc::new(move || {
                let _ = refresh.devices();
                counted.fetch_add(1, Ordering::SeqCst);
                release.set();
                true
            })));
            responsive_enter();
            let out = change(&lib);
            responsive_exit();
            set_pump(None);
            let _ = tx.send(Pumped {
                out,
                turns: turns.load(Ordering::SeqCst),
                caller: std::thread::current().id(),
            });
        },
        None,
    )
    .expect("the change's thread starts");
    rx.recv_timeout(Duration::from_secs(20))
        .expect("the change hung: a turn of the event loop waited for the Library's lock")
}

/// A Library over `dir` whose pack writes are [`SlowPacks`].
fn slow_library(
    dir: &Dir,
) -> (
    Arc<Library>,
    Arc<crate::sync::Event>,
    Arc<Mutex<Vec<std::thread::ThreadId>>>,
) {
    let release = Arc::new(crate::sync::Event::new());
    let packs_on = Arc::new(Mutex::new(Vec::new()));
    let lib = Library::new(
        Box::new(SlowPacks {
            inner: DiskFs::new(dir.0.clone()),
            release: Arc::clone(&release),
            packs_on: Arc::clone(&packs_on),
        }),
        Box::new(FakeEnv(Arc::new(Mutex::new(EnvState::default())))),
        Arc::new(VirtualClock::new(
            UNIX_EPOCH + Duration::from_secs(START),
            Duration::ZERO,
        )) as Arc<dyn Clock>,
    )
    .with_offset(UtcOffset::UTC);
    (Arc::new(lib), release, packs_on)
}

// LIB-BG-PACKS (F-PACKBG, 2026-12-13; 10 section 6): Save to Device Library and Import
// Device write the new `.gmap` and read it back on a program thread while the calling
// thread turns its event loop, and a turn that reads the list does not wait for the
// change. The old code wrote inline while it held the Library's lock: the loop never
// turned (turns 0) and every pack write ran on the calling thread.
#[test]
fn a_pack_save_and_import_write_off_the_calling_thread_while_the_loop_turns() {
    let dir = Dir::new();
    let (lib, release, packs_on) = slow_library(&dir);

    let saved = pumped(Arc::clone(&lib), Arc::clone(&release), |lib| {
        lib.keep_setups(
            NAME,
            GUID,
            &[draft("Mine", "user", true, "")],
            false,
            "Saved",
        )
    });
    assert!(saved.out.ok, "{}", saved.out.error);
    assert_eq!(saved.out.setups.len(), 1);
    assert!(
        saved.turns >= 1,
        "the event loop didn't turn while the pack was written"
    );
    {
        let on = lock(&packs_on);
        assert_eq!(on.len(), 1, "one pack written");
        assert!(
            on.iter().all(|t| *t != saved.caller),
            "the pack was written on the calling thread"
        );
    }
    lock(&packs_on).clear();
    release.clear();

    let imported = pumped(Arc::clone(&lib), Arc::clone(&release), |lib| {
        lib.import_pack("shared.gmap", "shared", GMAP, &ImportTexts::default())
    });
    assert!(imported.out.ok, "{}", imported.out.error);
    assert_eq!(imported.out.setups.len(), 1);
    assert!(
        imported.turns >= 1,
        "the event loop didn't turn while the pack was written"
    );
    let on = lock(&packs_on).clone();
    assert_eq!(on.len(), 1, "one pack written");
    assert!(
        on.iter().all(|t| *t != imported.caller),
        "the pack was written on the calling thread"
    );
    // Both are in the list, read back.
    let setups: usize = lib.devices().iter().map(|d| d.setups.len()).sum();
    assert_eq!(setups, 2);
}

// LIB-BG-PACKS (F-PACKBG; 10 S36, section 6): Move...'s copy of the Library folder runs on a
// program thread while the calling thread turns its event loop (each turn reading the
// list), and the folder is switched. The old code copied inline: the loop never turned.
#[test]
fn move_copies_the_library_off_the_calling_thread_while_the_loop_turns() {
    let dir = Dir::new();
    let (lib, release, _) = slow_library(&dir);
    release.set();
    // Enough packs that the copy outlasts the first look at it.
    for n in 0..40 {
        let kept = [draft(&format!("Set {n}"), "user", true, "")];
        let out = lib.keep_setups(NAME, GUID, &kept, false, "Saved");
        assert!(out.ok, "{}", out.error);
    }
    let root = LibraryRoot::new(dir.0.clone());
    let target = dir.0.with_file_name(format!(
        "{}-moved",
        dir.0.file_name().unwrap().to_string_lossy()
    ));
    let _ = std::fs::remove_dir_all(&target);
    let (to, shared_root) = (target.clone(), root.clone());
    let moved = pumped(Arc::clone(&lib), release, move |lib| {
        lib.move_to(&shared_root, &to, &|_: &Path| Ok(()))
    });
    assert!(moved.out.is_ok(), "{:?}", moved.out);
    assert!(
        moved.turns >= 1,
        "the event loop didn't turn while the Library was copied"
    );
    assert_eq!(root.get(), target);
    assert!(target.join(LIST_NAME).is_file());
    let _ = std::fs::remove_dir_all(&target);
}

// ---- keys and names (fingerprint recipes) ----

#[test]
fn keys_follow_the_fingerprint_recipes() {
    // test_golden_stores.py "FINGERPRINTS": the golden list's key is the
    // recipe's key for its device.
    let list = LibraryFile::read(GOLDEN_LIST).unwrap();
    let rec = &list.devices()[0];
    assert_eq!(
        st(rec, "key"),
        library_device_key(&st(rec, "name"), &st(rec, "guid"))
    );
    assert_eq!(st(rec, "key"), "dev-6d30b8b5");
    // A device the list doesn't hold gets that key from record().
    let f = fx();
    let mut doc = empty_doc();
    let at = f.lib.record(&mut doc, "  Some   Stick ", "");
    assert_eq!(
        st(&devices_of(&doc)[at], "key"),
        library_device_key("Some Stick", "")
    );
    let at = f.lib.record(&mut doc, NAME, GUID);
    assert_eq!(
        st(&devices_of(&doc)[at], "key"),
        library_device_key(NAME, GUID)
    );
    // Asked again, by name or by id, the same record.
    assert_eq!(f.lib.record(&mut doc, "stick  a", ""), at);
    assert_eq!(f.lib.record(&mut doc, "other", GUID), at);
    assert_eq!(devices_of(&doc).len(), 2);
}

#[test]
fn a_taken_key_gets_a_new_dev_key() {
    let f = fx();
    let mut doc = empty_doc();
    let key = library_device_key("Stick A", "");
    devices_mut(&mut doc).push(json!({"key": key, "name": "Elsewhere", "guid": ""}));
    let at = f.lib.record(&mut doc, "Stick A", "");
    assert_ne!(st(&devices_of(&doc)[at], "key"), key);
    assert!(st(&devices_of(&doc)[at], "key").starts_with("dev-"));
}

#[test]
fn file_names_are_cut_to_80_characters() {
    // test_store_folders.py::test_folder_name_is_cut_to_80_characters
    let long = "x".repeat(200);
    assert_eq!(file_name(&long).chars().count(), 80);
    assert_eq!(file_name("A<B>:C"), "A B C");
    assert_eq!(file_name("  . "), "device");
    assert_eq!(file_name(&format!("{} .", "y".repeat(79))), "y".repeat(79));
}

#[test]
fn short_id_tells_twins_apart() {
    assert_eq!(short_id(TWIN_2), "EEEEEEEE");
    assert_eq!(short_id("{ab-12}"), "AB12");
}

// ---- the list on disk ----

#[test]
fn the_golden_list_reads_into_rows_newest_first() {
    // test_device_library_LS_store.py::test_set_up_connected_and_deleted_devices_are_listed
    let f = fx();
    f.write_list(GOLDEN_LIST);
    let rows = f.lib.devices();
    let row = rows.iter().find(|r| !r.built_in).unwrap();
    assert_eq!(row.key, "dev-6d30b8b5");
    assert_eq!(row.state, "not_connected");
    assert_eq!(row.seen, "2026-12-11T10:30:00");
    // Both were made in the same second: the later one first.
    let keys: Vec<&str> = row.setups.iter().map(|s| s.key.as_str()).collect();
    assert_eq!(keys, ["set-00000002", "set-00000001"]);
    let auto = &row.setups[0];
    assert_eq!(auto.origin, "autosave");
    assert_eq!(auto.covers.as_ref().unwrap().len(), 5);
    assert_eq!(auto.module_file, "module.json");
    assert_eq!(row.setups[1].holds, ["setup", "device_map", "calibration"]);
    assert!(row.setups[1].covers.is_none());
    assert!(row.setups[1].pack.ends_with("2026-12-11 103000.gmap"));
    // Reading and writing the list again keeps its meaning.
    let doc = f.lib.load().ok().unwrap();
    let again = LibraryFile::read(&LibraryFile { doc }.write()).unwrap();
    assert_eq!(
        crate::stores::same_json(
            &serde_json::from_str(GOLDEN_LIST).unwrap(),
            &Value::Object(again.doc)
        ),
        Vec::<String>::new()
    );
}

#[test]
fn a_damaged_list_is_never_written_over() {
    // test_device_library_LS_store.py::test_a_damaged_library_list_is_never_written_over
    let f = fx();
    f.module(NAME, GUID);
    f.write_list("{ broken");
    let out = autosave(&f, "before Copy");
    assert!(!out.ok);
    assert!(out.error.contains("can't be read"), "{}", out.error);
    assert_eq!(
        f.lib.fs.read(LIST_NAME).unwrap().unwrap(),
        b"{ broken".to_vec()
    );
    assert_eq!(f.gmaps(), 0);
    assert!(!f.lib.rename("x", "Name").ok);
}

#[test]
fn rows_that_cant_be_read_are_left_out_and_kept() {
    // S57: an unreadable library.json row is left out, kept in the file.
    let f = fx();
    f.write_list(
        r#"{"format":1,"devices":[
            {"key":"dev-ok","name":"Fine","guid":"","kind":"setup","setups":[
                {"key":"set-1","file":"x/a.gmap"},
                {"key":"","file":"x/b.gmap"},
                {"key":"set-3","holds":"nope"}]},
            {"key":"","name":"No key"},
            {"key":"dev-bad","name":["list"]},
            "not an object"]}"#,
    );
    let rows = f.lib.devices();
    let rows: Vec<&DeviceRow> = rows.iter().filter(|r| !r.built_in).collect();
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].setups.len(), 1);
    assert_eq!(rows[0].setups[0].key, "set-1");
    assert_eq!(f.lib.read()["devices"].as_array().unwrap().len(), 4);
}

// ---- states (test_library_plugged_in.py, test_device_library_DD_delete.py) ----

#[test]
fn twin_sticks_one_unplugged_only_the_plugged_one_is_connected() {
    let f = fx();
    f.plug("Twin Stick", TWIN_1);
    f.add_records(vec![json!({
        "key": "dev-twin2", "name": "Twin Stick", "ownName": "Twin Stick",
        "guid": TWIN_2, "kind": "setup", "seen": "", "setups": []})]);
    let rows = f.lib.devices();
    let by = |g: &str| {
        rows.iter()
            .find(|r| stored_guid_key(&r.guid) == stored_guid_key(g))
            .unwrap()
            .clone()
    };
    assert_eq!(by(TWIN_1).state, "connected");
    assert_eq!(by(TWIN_1).seen, "now");
    let gone = by(TWIN_2);
    assert_eq!(gone.state, "not_connected");
    // Remove is refused only for the plugged-in twin.
    let refused = f.lib.remove_device(&by(TWIN_1).key);
    assert!(
        !refused.ok && refused.error.contains("plugged in"),
        "{}",
        refused.error
    );
    assert!(!f.lib.removal_plan(&gone.key).removal.unwrap().connected);
    assert!(f.lib.remove_device(&gone.key).ok);
    assert!(f
        .lib
        .devices()
        .iter()
        .all(|r| stored_guid_key(&r.guid) != stored_guid_key(TWIN_2)));
    // A twin with another id: the short id tells them apart in names.
    f.add_records(vec![
        json!({"key": "dev-twin3", "name": "Twin Stick", "guid": TWIN_2, "kind": "setup"}),
    ]);
    assert_eq!(f.lib.shown("Twin Stick", TWIN_1), "Twin Stick [EEEEEEEE]");
    assert_eq!(f.lib.shown("Stick A", ""), "Stick A");
}

#[test]
fn a_name_with_double_spaces_is_connected_by_its_id() {
    let f = fx();
    f.module("Saitek  X52  Pro", GUID);
    f.plug("Saitek  X52  Pro", GUID);
    let row = f.first();
    assert_eq!(row.state, "connected");
    assert_eq!(row.module, "Saitek  X52  Pro");
    assert!(f.lib.removal_plan(&row.key).removal.unwrap().connected);
    // Unplugged: Not connected, same name.
    f.unplug_all();
    assert_eq!(f.first().state, "not_connected");
}

#[test]
fn a_pack_device_not_on_this_pc_stays_not_connected() {
    let f = fx();
    f.plug("Twin Stick", TWIN_1);
    f.add_records(vec![
        json!({"key": "dev-pack", "name": "Twin Stick", "ownName": "Twin Stick",
               "guid": "", "kind": "pack", "seen": "", "setups": []}),
        json!({"key": "dev-foreign", "name": "Twin Stick", "ownName": "Twin Stick",
               "guid": "{FFFFFFFF-0000-0000-0000-000000000000}", "kind": "pack",
               "seen": "", "setups": []}),
    ]);
    let rows = f.lib.devices();
    let state = |k: &str| rows.iter().find(|r| r.key == k).unwrap().state.clone();
    assert_eq!(state("dev-pack"), "not_connected");
    assert_eq!(state("dev-foreign"), "not_connected");
    let plugged = rows
        .iter()
        .find(|r| stored_guid_key(&r.guid) == stored_guid_key(TWIN_1))
        .unwrap();
    assert_eq!(plugged.state, "connected");
    assert!(plugged.key != "dev-pack" && plugged.key != "dev-foreign");
    assert!(!f.lib.removal_plan("dev-pack").removal.unwrap().connected);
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

/// S70. Old code: the record kept no id, so two people's files fell together, and the
/// user's own stick of that name took the record over once it was set up.
#[test]
fn device_files_of_two_people_and_the_users_own_stick_stay_apart() {
    let f = fx();
    let mut records = Vec::new();
    for (file, id) in [
        ("no id.gmap", "name:stick_a"),
        ("sam.gmap", TWIN_1),
        ("kim.gmap", TWIN_2),
    ] {
        let out = import(&f, file, &device_file(id));
        assert!(out.ok, "{}", out.error);
        records.push(out.device);
    }
    f.module(NAME, GUID);
    f.plug(NAME, GUID);
    let rows = f.lib.devices();
    let ids: Vec<(String, usize)> = rows
        .iter()
        .filter(|r| r.name == NAME)
        .map(|r| (stored_guid_key(&r.guid), r.setups.len()))
        .collect();
    assert_eq!(ids.len(), 4, "{ids:?}");
    for guid in [TWIN_1, TWIN_2] {
        assert!(ids.contains(&(stored_guid_key(guid), 1)), "{ids:?}");
    }
    assert!(ids.contains(&(stored_guid_key(GUID), 0)), "{ids:?}");
    assert_eq!(f.row(&records[0]).state, "not_connected");
    // Saving the own stick's setup makes its own record.
    let saved = save(&f, "Mine");
    assert_eq!(
        stored_guid_key(&f.row(&saved.device).guid),
        stored_guid_key(GUID)
    );
    // A file of a stick that is here goes under it.
    let out = import(&f, "mine.gmap", &device_file(GUID));
    assert_eq!(out.device, saved.device);
}

/// S70. Once the stick itself is here, its id finds the record.
#[test]
fn a_device_files_device_becomes_connected_by_its_id() {
    let f = fx();
    let out = import(&f, "sam.gmap", &device_file(TWIN_1));
    assert_eq!(f.row(&out.device).state, "not_connected");
    f.plug("Stick A (Sam)", TWIN_1);
    let row = f.row(&out.device);
    assert_eq!((row.state.as_str(), row.setups.len()), ("connected", 1));
}

#[test]
fn a_deleted_stick_shows_as_deleted() {
    let f = fx();
    f.module(NAME, GUID);
    let out = f.lib.keep_setups(
        NAME,
        GUID,
        &[draft("stick deleted", "autosave", false, "stick deleted")],
        true,
        "Autosave: stick deleted",
    );
    assert!(out.ok, "{}", out.error);
    // Its module file goes: the list says Deleted.
    lock(&f.env).set_up.clear();
    let row = f.first();
    assert_eq!(row.state, "deleted");
    assert_eq!(row.setups.len(), 1);
    assert_eq!(row.setups[0].reason, "stick deleted");
}

#[test]
fn internal_inputs_are_always_listed_after_the_devices() {
    let f = fx();
    {
        let mut s = lock(&f.env);
        s.internal = vec![InternalInput {
            guid: "kbd-guid".into(),
            name: "Keyboard".into(),
            kind: "keyboard".into(),
        }];
        s.built_in = vec!["{KBD-GUID}".into()];
    }
    f.plug("Stick A", GUID);
    let rows = f.lib.devices();
    assert_eq!(rows.len(), 2);
    assert!(!rows[0].built_in && rows[1].built_in);
    assert_eq!(rows[1].state, "builtin");
    assert_eq!(rows[1].name, "Keyboard");
    assert_eq!(rows[1].guid, "{KBD-GUID}");
    // Listing is display only: nothing was written.
    assert!(f.lib.fs.read(LIST_NAME).unwrap().is_none());
    // Never offered Remove from Library.
    let out = f.lib.remove_device(&rows[1].key);
    assert!(
        !out.ok && out.error.contains("internal input"),
        "{}",
        out.error
    );
    assert_eq!(
        built_in_refusal("", "X"),
        "This is an internal input, so X isn't available for it."
    );
}

// ---- keeping configurations and autosaves ----

#[test]
fn keeping_writes_the_pack_and_lists_it() {
    let f = fx();
    f.module(NAME, GUID);
    let out = save(&f, "My setup");
    assert!(out.ok, "{}", out.error);
    assert_eq!(out.keys, ["set-00000001"]);
    assert_eq!(out.titles, ["Saved"]);
    let row = f.first();
    assert_eq!(out.device, row.key);
    assert_eq!(row.key, library_device_key(NAME, GUID));
    let setup = &row.setups[0];
    assert_eq!(setup.name, "My setup");
    assert!(setup.own);
    assert_eq!(setup.history[0]["text"], "Saved");
    assert_eq!(setup.created, "2026-12-11T10:30:00");
    // "<device folder>/<name> <time>.gmap", written whole and readable.
    let rel = "Stick A/My setup 2026-12-11 103000.gmap";
    assert_eq!(f.lib.fs.read(rel).unwrap().unwrap(), GMAP);
    assert!(out.paths[0].ends_with("My setup 2026-12-11 103000.gmap"));
    // Saved in the same second again: numbered, never overwritten.
    assert!(save(&f, "My setup").ok);
    assert!(f.lib.fs.exists("Stick A/My setup 2026-12-11 103000 2.gmap"));
}

#[test]
fn an_autosave_file_is_named_autosave_and_keeps_its_covers() {
    let f = fx();
    f.module(NAME, GUID);
    let out = autosave(&f, &"a very long reason ".repeat(20));
    assert!(out.ok, "{}", out.error);
    assert!(out.paths[0].ends_with("Autosave 2026-12-11 103000.gmap"));
    let setup = &f.first().setups[0];
    assert_eq!(setup.origin, "autosave");
    assert!(!setup.own);
    assert_eq!(setup.reason, setup.name);
    assert_eq!(setup.covers.as_ref().unwrap(), &["setup", "bindings"]);
    assert_eq!(setup.module_file, "module.json");
}

#[test]
fn the_limit_keeps_the_newest_autosaves_and_never_the_users_own() {
    // test_device_library_LS_store.py::test_the_limit_keeps_the_newest_autosaves_and_never_the_users_own
    let f = fx();
    f.module(NAME, GUID);
    let own = save(&f, "Mine").keys[0].clone();
    let mut keys = Vec::new();
    for n in 0..12 {
        f.clock.step(Duration::from_secs(1));
        let out = autosave(&f, &format!("Autosave: {n}"));
        assert!(out.ok, "{}", out.error);
        keys.push(out.keys[0].clone());
    }
    let setups = f.first().setups;
    let autos: Vec<&str> = setups
        .iter()
        .filter(|s| s.origin == "autosave")
        .map(|s| s.key.as_str())
        .collect();
    let want: Vec<&str> = keys.iter().rev().take(10).map(String::as_str).collect();
    assert_eq!(autos, want);
    assert!(setups.iter().any(|s| s.key == own));
    // The removed autosaves' packs are gone from the folder too.
    assert_eq!(f.gmaps(), 11);
}

#[test]
fn lowering_the_limit_removes_the_dropped_autosaves_files() {
    let f = fx();
    f.module(NAME, GUID);
    assert!(f.lib.set_settings(Some(3), None).ok);
    for n in 0..3 {
        autosave(&f, &format!("a{n}"));
        f.clock.step(Duration::from_secs(1));
    }
    let before = f.gmaps();
    assert!(f.lib.set_settings(Some(1), None).ok);
    assert_eq!(
        f.first()
            .setups
            .iter()
            .filter(|s| s.origin == "autosave")
            .count(),
        1
    );
    assert_eq!(f.gmaps(), before - 2);
}

#[test]
fn the_last_changes_autosaves_survive_the_limit() {
    let f = fx();
    f.module(NAME, GUID);
    assert!(f.lib.set_settings(Some(1), None).ok);
    let first = autosave(&f, "one").keys[0].clone();
    f.lib
        .set_last_change("copy", std::slice::from_ref(&first), "Copy x", None, false);
    f.clock.step(Duration::from_secs(1));
    let second = autosave(&f, "two").keys[0].clone();
    f.clock.step(Duration::from_secs(1));
    let third = autosave(&f, "three").keys[0].clone();
    let keys: Vec<String> = f.first().setups.iter().map(|s| s.key.clone()).collect();
    assert_eq!(keys, [third, first]);
    assert!(!keys.contains(&second));
}

#[test]
fn a_change_that_failed_leaves_the_list_the_files_and_the_history_as_they_were() {
    // 03 S63: a failed Delete File. The autosave it took also changed the record (seen,
    // ownName) and pruned the older autosave; all of it goes back, with no History line.
    let f = fx();
    f.module(NAME, GUID);
    assert!(f.lib.set_settings(Some(1), None).ok);
    let old = autosave(&f, "a0").keys[0].clone();
    f.clock.step(Duration::from_secs(60));
    let rec = Arc::new(Entries::default());
    f.lib
        .fs
        .set_recorder(Some(Arc::clone(&rec) as Arc<dyn LibraryRecorder>));
    let (list, packs) = (list_text(&f), f.gmaps());
    let answer = f.lib.changing_together(|| {
        let made = autosave(&f, "a1");
        assert!(made.ok);
        assert!(
            !setup_keys(&f).contains(&old),
            "the older autosave was pruned"
        );
        "The module file couldn't be deleted.".to_owned()
    });
    assert_eq!(answer, "The module file couldn't be deleted.");
    assert_eq!(list_text(&f), list);
    assert_eq!(f.gmaps(), packs);
    assert_eq!(setup_keys(&f), std::slice::from_ref(&old));
    assert!(lock(&rec.0).is_empty(), "no History line");
    // A change that went keeps its one line.
    f.lib.changing_together(|| {
        autosave(&f, "a2");
        String::new()
    });
    assert_eq!(lock(&rec.0).len(), 1);
    assert!(!setup_keys(&f).contains(&old));
}

#[test]
fn a_renamed_or_described_autosave_becomes_own_and_stays() {
    // test_device_library_LS_store.py::test_a_renamed_or_described_autosave_becomes_own_and_stays
    let f = fx();
    f.module(NAME, GUID);
    assert!(f.lib.set_settings(Some(2), None).ok);
    let first = autosave(&f, "before Swap").keys[0].clone();
    f.clock.step(Duration::from_secs(1));
    let second = autosave(&f, "before Swap").keys[0].clone();
    let renamed = f.lib.rename(&first, "Good bindings");
    assert!(renamed.ok, "{}", renamed.error);
    assert!(renamed.titles[0].starts_with("Renamed configuration "));
    assert!(f.lib.describe(&second, "Before the trip").ok);
    for n in 0..3 {
        f.clock.step(Duration::from_secs(1));
        autosave(&f, &format!("before Change {n}"));
    }
    let setups = f.first().setups;
    let by = |k: &str| setups.iter().find(|s| s.key == k).unwrap();
    assert!(by(&first).own);
    assert_eq!(by(&first).name, "Good bindings");
    assert_eq!(by(&second).description, "Before the trip");
    assert_eq!(setups.iter().filter(|s| !s.own).count(), 2);
    let history: Vec<String> = by(&second).history.iter().map(|h| st(h, "text")).collect();
    assert!(history.contains(&"Description edited".to_owned()));
    // Saved by its button: one step; a user's own one is refused.
    let third = setups.iter().find(|s| !s.own).unwrap().key.clone();
    assert!(f.lib.keep(&third, "", "").ok);
    assert!(
        f.first()
            .setups
            .iter()
            .find(|s| s.key == third)
            .unwrap()
            .own
    );
    let own_row = f.lib.keep(&save(&f, "Plain").keys[0], "", "");
    assert!(!own_row.ok && own_row.error.contains("Only an autosave"));
    assert!(!f.lib.keep("set-nope", "", "").ok);
}

#[test]
fn a_failed_write_refuses_the_autosave() {
    // test_a_failed_write_refuses_the_autosave
    let f = fx();
    f.module(NAME, GUID);
    f.fail.store(true, Ordering::SeqCst);
    let out = autosave(&f, "stick deleted");
    assert!(!out.ok);
    assert!(out.error.contains("couldn't be written"), "{}", out.error);
    assert!(f.lib.devices().iter().all(|r| r.setups.is_empty()));
    assert_eq!(f.gmaps(), 0);
}

#[test]
fn a_pack_that_cant_be_read_back_refuses_the_autosave() {
    // test_a_pack_that_cant_be_read_back_refuses_the_autosave
    let f = fx();
    f.module(NAME, GUID);
    f.garble.store(true, Ordering::SeqCst);
    let out = autosave(&f, "before Copy");
    assert!(!out.ok);
    assert!(out.error.contains("couldn't be read back"), "{}", out.error);
    assert!(f.first().setups.is_empty());
    assert_eq!(f.gmaps(), 0);
    // The second of two profiles failing leaves none of the first.
    f.garble.store(false, Ordering::SeqCst);
    let good = draft("a", "user", true, "");
    let mut bad = draft("b", "user", true, "");
    bad.pack = b"not a zip".to_vec();
    let out = f.lib.keep_setups(NAME, GUID, &[good, bad], false, "Saved");
    assert!(!out.ok);
    assert_eq!(f.gmaps(), 0);
}

#[test]
fn an_unknown_trigger_is_refused_and_the_plan_follows_the_trigger() {
    // test_an_unknown_trigger_is_refused, S16, S20a
    assert!(Library::autosave_plan("nonsense", "x").is_err());
    let plan = Library::autosave_plan("module_file", "  ").unwrap();
    assert_eq!(plan.parts.as_deref(), Some(&["setup".to_owned()][..]));
    assert_eq!(plan.reason, "Autosave");
    assert!(!plan.with_profiles && plan.mark_deleted);
    let plan = Library::autosave_plan("copy", "Autosave:  before   Copy").unwrap();
    assert!(plan.parts.is_none() && plan.with_profiles && !plan.mark_deleted);
    assert_eq!(plan.reason, "Autosave: before Copy");
}

// ---- names (S7) ----

#[test]
fn renaming_a_set_up_device_renames_its_home_card() {
    // test_renaming_a_set_up_device_renames_its_home_card
    let f = fx();
    f.module(NAME, GUID);
    let key = f.first().key;
    assert!(f.lib.rename(&key, "Left Stick").ok);
    assert_eq!(
        lock(&f.env).aliases.get(&stored_guid_key(GUID)).unwrap(),
        "Left Stick"
    );
    assert_eq!(f.row(&key).name, "Left Stick");
    assert!(f.lib.describe(&key, "  The old one ").ok);
    assert_eq!(f.row(&key).description, "The old one");
    // A refused alias changes nothing.
    lock(&f.env).alias_refusal = "A file is open elsewhere.".into();
    let out = f.lib.rename(&key, "Other");
    assert_eq!(
        (out.ok, out.error.as_str()),
        (false, "A file is open elsewhere.")
    );
    assert_eq!(f.row(&key).name, "Left Stick");
}

#[test]
fn renaming_a_set_up_device_titles_history_with_the_old_name() {
    // Full check 2026-12-14 (3a): the alias was saved first, so the title read
    // "Renamed Ace Stick to Ace Stick".
    let f = fx();
    f.module("Test Stick", GUID);
    let key = f.first().key;
    let out = f.lib.rename(&key, "Ace Stick");
    assert!(out.ok, "{}", out.error);
    assert_eq!(
        out.titles,
        ["Renamed Test Stick to Ace Stick in the Device Library"]
    );
}

#[test]
fn a_record_made_by_a_rename_holds_the_id_in_the_one_stored_form() {
    // Full check 2026-12-14 (5a): the list held "7E57...01" and
    // "7E570002-0002-...". One form: upper case, no braces, no dashes.
    let f = fx();
    f.module(NAME, "7E570002-0002-7E57-7E57-000000000002");
    let key = f.first().key;
    assert!(f.lib.rename(&key, "Ace Stick").ok);
    let doc = f.lib.read();
    let guids: Vec<String> = devices_of(&doc).iter().map(|r| st(r, "guid")).collect();
    assert_eq!(guids, ["7E57000200027E577E57000000000002"]);
    assert_eq!(f.row(&key).guid, "7E57000200027E577E57000000000002");
}

#[test]
fn an_empty_name_is_refused() {
    // test_an_empty_name_is_refused
    let f = fx();
    f.module(NAME, GUID);
    let out = f.lib.rename(&f.first().key, "  ");
    assert_eq!((out.ok, out.error.as_str()), (false, "Type a name."));
}

#[test]
fn renaming_a_device_with_no_card_changes_its_record() {
    let f = fx();
    f.write_list(GOLDEN_LIST);
    let key = f.first().key;
    let out = f.lib.rename(&key, "  Big   Stick ");
    assert!(out.ok, "{}", out.error);
    assert_eq!(f.row(&key).name, "Big Stick");
    assert_eq!(
        out.titles,
        ["Renamed Stick Größe 日本 to Big Stick in the Device Library"]
    );
    let gone = f.lib.rename("dev-nope", "X");
    assert!(!gone.ok);
    assert_eq!(gone.error, "That's no longer in the Device Library.");
}

#[test]
fn renaming_a_library_only_device_saves_the_users_name() {
    // Spec 10 S7/S67, gap RENAME-LIBRARY-ONLY. The golden list's device is only in
    // the Library: not connected, no module file. Old code called set_alias only
    // for a connected device or one with a module, so no alias was saved and Home,
    // Search and Health kept the old name.
    let f = fx();
    f.write_list(GOLDEN_LIST);
    let key = f.first().key;
    let guid = f.first().guid;
    assert!(!guid.is_empty());
    assert!(lock(&f.env).aliases.is_empty());
    assert!(f.lib.rename(&key, "Big Stick").ok);
    assert_eq!(
        lock(&f.env).aliases.get(&stored_guid_key(&guid)).unwrap(),
        "Big Stick"
    );
    // A refused alias changes nothing, here too.
    lock(&f.env).alias_refusal = "A file is open elsewhere.".into();
    let out = f.lib.rename(&key, "Other");
    assert_eq!(
        (out.ok, out.error.as_str()),
        (false, "A file is open elsewhere.")
    );
    assert_eq!(f.row(&key).name, "Big Stick");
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

#[test]
fn undo_of_a_rename_puts_the_old_name_back_and_redo_renames_again() {
    // Spec 10 S67a (D-UNDO-RENAME). Old code: the rename's History entry held only the
    // list, so its Restore ("before", as Edit > Undo runs it) took the record back and
    // left the user's name (and with it the folder and device.json) on the new name.
    let f = fx();
    let rec = Arc::new(Entries::default());
    f.lib
        .fs
        .set_recorder(Some(Arc::clone(&rec) as Arc<dyn LibraryRecorder>));
    f.write_list(GOLDEN_LIST);
    let key = f.first().key;
    let guid = f.first().guid;
    let old = f.first().name;
    assert!(!guid.is_empty());
    let alias = || lock(&f.env).aliases.get(&stored_guid_key(&guid)).cloned();
    assert!(f.lib.rename(&key, "Epsilon Stick").ok);
    let entry = lock(&rec.0).last().cloned().unwrap();
    assert_eq!(alias().as_deref(), Some("Epsilon Stick"));
    lock(&f.env).alias_calls.clear();
    let kept = KeptMap(HashMap::new());
    let (ok, text) = f.lib.restore_history(&entry, "before", &kept);
    assert!(ok, "{text}");
    // The old name first (the folder and device.json follow it through the one
    // rename owner), then the user's name removed: there was none.
    assert_eq!(
        lock(&f.env).alias_calls,
        [(guid.clone(), old.clone()), (guid.clone(), String::new())]
    );
    assert_eq!(alias(), None);
    assert_eq!(f.row(&key).name, old);
    // The undo's own entry carries the name too.
    let undone = lock(&rec.0).last().cloned().unwrap();
    assert_eq!(undone["after"]["name"]["name"], json!(old));
    // Redo renames again.
    let (ok, text) = f.lib.restore_history(&entry, "after", &kept);
    assert!(ok, "{text}");
    assert_eq!(alias().as_deref(), Some("Epsilon Stick"));
    assert_eq!(f.row(&key).name, "Epsilon Stick");
    // A refused folder rename puts nothing back, in the rename's own words.
    lock(&f.env).alias_refusal = "The folder X could not be renamed to Y.".into();
    let (ok, text) = f.lib.restore_history(&entry, "before", &kept);
    assert_eq!(
        (ok, text.as_str()),
        (false, "The folder X could not be renamed to Y.")
    );
    assert_eq!(f.row(&key).name, "Epsilon Stick");
}

#[test]
fn undo_of_a_rename_gives_back_the_users_old_name() {
    // Spec 10 S67a: a device that had a user's name gets it back.
    let f = fx();
    let rec = Arc::new(Entries::default());
    f.lib
        .fs
        .set_recorder(Some(Arc::clone(&rec) as Arc<dyn LibraryRecorder>));
    f.write_list(GOLDEN_LIST);
    let key = f.first().key;
    let guid = f.first().guid;
    assert!(f.lib.rename(&key, "Big Stick").ok);
    assert!(f.lib.rename(&key, "Epsilon Stick").ok);
    let entry = lock(&rec.0).last().cloned().unwrap();
    let (ok, text) = f
        .lib
        .restore_history(&entry, "before", &KeptMap(HashMap::new()));
    assert!(ok, "{text}");
    let alias = lock(&f.env).aliases.get(&stored_guid_key(&guid)).cloned();
    assert_eq!(alias.as_deref(), Some("Big Stick"));
    assert_eq!(f.row(&key).name, "Big Stick");
}

#[test]
fn reset_name_takes_the_users_name_off_a_plugged_in_device() {
    // Spec 10 S68 (D-NEW-RESET-NAME). Old code: no `reset_name`; the only way back
    // was typing the original name, which kept the user's name saved.
    let f = fx();
    f.plug("Ace Stick", GUID);
    let key = f.first().key;
    assert!(f.lib.rename(&key, "Big Stick").ok);
    assert_eq!(f.row(&key).name, "Big Stick");
    let out = f.lib.reset_name(&key);
    assert!(out.ok, "{}", out.error);
    // The user's name is gone, the device and its Library record read its own name,
    // and History gets a line in the rename's style.
    assert!(lock(&f.env).aliases.is_empty());
    assert_eq!(f.row(&key).name, "Ace Stick");
    let doc = f.lib.read();
    assert_eq!(st(&devices_of(&doc)[0], "name"), "Ace Stick");
    assert_eq!(
        out.titles,
        ["Reset the name of Big Stick to Ace Stick in the Device Library"]
    );
    // The same path as a rename: the empty name went through `set_alias`.
    assert_eq!(
        lock(&f.env).alias_calls.last().cloned(),
        Some((stored_guid_key(GUID), String::new()))
    );
}

#[test]
fn reset_name_refused_by_the_folder_changes_nothing() {
    // Spec 10 S68 with S67 step 2 (03 S131). Old code: no `reset_name`.
    let f = fx();
    f.plug("Ace Stick", GUID);
    let key = f.first().key;
    assert!(f.lib.rename(&key, "Big Stick").ok);
    lock(&f.env).alias_refusal = "The folder X could not be renamed to Y.".into();
    let out = f.lib.reset_name(&key);
    assert_eq!(
        (out.ok, out.error.as_str()),
        (false, "The folder X could not be renamed to Y.")
    );
    assert_eq!(
        lock(&f.env).aliases.get(&stored_guid_key(GUID)).unwrap(),
        "Big Stick"
    );
    assert_eq!(f.row(&key).name, "Big Stick");
    assert!(f.row(&key).renamed);
}

#[test]
fn reset_name_of_a_device_with_no_name_of_the_users_is_refused() {
    // Spec 10 S68: the menu shows it only for a renamed device; the owner agrees.
    let f = fx();
    f.plug("Ace Stick", GUID);
    let key = f.first().key;
    let out = f.lib.reset_name(&key);
    assert!(!out.ok);
    assert_eq!(f.row(&key).name, "Ace Stick");
}

#[test]
fn reset_name_of_an_unplugged_device_takes_the_next_name_the_rule_finds() {
    // Spec 10 S68. The golden list's device is only in the Library: its own name
    // is the record's. Old code: no `reset_name`.
    let f = fx();
    f.write_list(GOLDEN_LIST);
    let key = f.first().key;
    let own = f.first().name;
    assert!(f.lib.rename(&key, "Big Stick").ok);
    assert_eq!(f.row(&key).name, "Big Stick");
    let out = f.lib.reset_name(&key);
    assert!(out.ok, "{}", out.error);
    assert!(lock(&f.env).aliases.is_empty());
    assert_eq!(f.row(&key).name, own);
    // Its folder has only the user's name left, so it takes its own name first.
    let calls: Vec<String> = lock(&f.env)
        .alias_calls
        .iter()
        .map(|(_, name)| name.clone())
        .collect();
    assert_eq!(calls, ["Big Stick", own.as_str(), ""]);
}

#[test]
fn undo_of_a_reset_gives_the_users_name_back() {
    // Spec 10 S68 with S67a: Undo works as a rename's does. Old code: no entry.
    let f = fx();
    let rec = Arc::new(Entries::default());
    f.lib
        .fs
        .set_recorder(Some(Arc::clone(&rec) as Arc<dyn LibraryRecorder>));
    f.write_list(GOLDEN_LIST);
    let key = f.first().key;
    let guid = f.first().guid;
    let own = f.first().name;
    assert!(f.lib.rename(&key, "Big Stick").ok);
    assert!(f.lib.reset_name(&key).ok);
    let entry = lock(&rec.0).last().cloned().unwrap();
    let alias = || lock(&f.env).aliases.get(&stored_guid_key(&guid)).cloned();
    assert_eq!(alias(), None);
    let kept = KeptMap(HashMap::new());
    let (ok, text) = f.lib.restore_history(&entry, "before", &kept);
    assert!(ok, "{text}");
    assert_eq!(alias().as_deref(), Some("Big Stick"));
    assert_eq!(f.row(&key).name, "Big Stick");
    // Redo resets again.
    let (ok, text) = f.lib.restore_history(&entry, "after", &kept);
    assert!(ok, "{text}");
    assert_eq!(alias(), None);
    assert_eq!(f.row(&key).name, own);
}

#[test]
fn the_row_says_renamed_only_for_a_device_with_the_users_name() {
    // Spec 10 S68: the menu entry's flag comes from the one owner of aliases.
    // Old code: `DeviceRow` had no such flag.
    let f = fx();
    f.plug("Ace Stick", GUID);
    let key = f.first().key;
    assert!(!f.row(&key).renamed);
    assert_eq!(
        crate::library_json::device_json(&f.row(&key))["renamed"],
        json!(false)
    );
    assert!(f.lib.rename(&key, "Big Stick").ok);
    assert!(f.row(&key).renamed);
    assert_eq!(
        crate::library_json::device_json(&f.row(&key))["renamed"],
        json!(true)
    );
    assert!(f.lib.reset_name(&key).ok);
    assert!(!f.row(&key).renamed);
}

#[test]
fn own_name_finds_the_module_files_name_by_id() {
    let f = fx();
    assert_eq!(f.lib.own_name("  Home   Name ", ""), "Home Name");
    assert_eq!(f.lib.own_name("Alias", GUID), "Alias");
    f.write_list(GOLDEN_LIST);
    let golden = "{6C3D1E20-1111-2222-3333-444455556666}";
    assert_eq!(f.lib.own_name("Alias", golden), "Stick Größe 日本");
    f.plug("Plugged Name", GUID);
    assert_eq!(f.lib.own_name("Alias", GUID), "Plugged Name");
    f.module("Module Name", GUID);
    assert_eq!(f.lib.own_name("Alias", GUID), "Module Name");
}

// ---- delete and remove (S15, S52) ----

#[test]
fn delete_keeps_a_set_up_device_and_removes_its_setups() {
    // test_delete_keeps_a_set_up_device_and_removes_its_setups
    let f = fx();
    f.module(NAME, GUID);
    save(&f, "One");
    let key = f.first().key;
    let out = f.lib.delete(&key);
    assert!(out.ok && !out.notes.is_empty(), "{}", out.error);
    assert!(f.lib.device(&key).is_some());
    assert!(f.row(&key).setups.is_empty());
    assert_eq!(f.gmaps(), 0);
    // Its folder, left empty, is dropped too.
    assert!(f.lib.fs.dirs().is_empty());
}

#[test]
fn delete_removes_a_deleted_device_and_a_single_setup() {
    // test_delete_removes_a_deleted_device_and_a_single_setup
    let f = fx();
    f.module(NAME, GUID);
    let mk = |n: &str| {
        f.lib.keep_setups(
            NAME,
            GUID,
            &[draft(n, "autosave", false, "stick deleted")],
            true,
            "t",
        )
    };
    let one = mk("x");
    f.clock.step(Duration::from_secs(1));
    let two = mk("y");
    lock(&f.env).set_up.clear();
    let out = f.lib.delete(&one.keys[0]);
    assert!(out.ok);
    assert_eq!(out.titles, ["Deleted configuration x"]);
    let setups: Vec<String> = f.first().setups.iter().map(|s| s.key.clone()).collect();
    assert_eq!(setups, two.keys);
    // A deleted device goes with its record and its folder.
    let key = f.first().key;
    let out = f.lib.delete(&key);
    assert!(out.ok);
    assert!(out.titles[0].starts_with("Removed "), "{:?}", out.titles);
    assert!(f.lib.devices().iter().all(|r| r.built_in));
    assert!(f.lib.fs.dirs().is_empty());
}

#[test]
fn a_connected_device_is_refused_and_delete_saved_setups_works_for_it() {
    let f = fx();
    f.module(NAME, GUID);
    f.plug(NAME, GUID);
    save(&f, "One");
    save(&f, "Two");
    let key = f.first().key;
    let refused = f.lib.delete(&key);
    assert!(!refused.ok && refused.error.contains("plugged in"));
    let out = f.lib.delete_saved_setups(&key);
    assert!(out.ok, "{}", out.error);
    assert_eq!(out.titles, ["Deleted the configurations of Stick A"]);
    assert!(f.row(&key).setups.is_empty());
    assert_eq!(f.row(&key).state, "connected");
    // Not plugged in and not set up: Remove from Library is the way.
    let f = fx();
    f.write_list(GOLDEN_LIST);
    let out = f.lib.delete_saved_setups(&f.first().key);
    assert!(
        !out.ok && out.error.contains("Remove from Library"),
        "{}",
        out.error
    );
}

#[test]
fn remove_device_waits_for_delete_device_and_removes_the_folder() {
    // test_library_device_folders.py::test_remove_from_library_waits_for_delete_device
    let f = fx();
    f.module(NAME, GUID);
    save(&f, "One");
    let key = f.first().key;
    let out = f.lib.remove_device(&key);
    assert!(!out.ok && out.module_file);
    assert!(out.error.contains("Delete Device removes it first"));
    // The module file is gone (Delete Device ran); its folder can't be removed.
    lock(&f.env).set_up.clear();
    lock(&f.env).folder_refusal = "Stick A's folder could not be removed (in use).".into();
    let out = f.lib.remove_device(&key);
    assert!(
        !out.ok && out.error.contains("could not be removed"),
        "{}",
        out.error
    );
    assert_eq!(f.row(&key).setups.len(), 1);
    lock(&f.env).folder_refusal.clear();
    let out = f.lib.remove_device(&key);
    assert!(out.ok, "{}", out.error);
    assert_eq!(lock(&f.env).removed_folders, ["Stick A"]);
    assert!(f.lib.devices().iter().all(|r| r.built_in));
    assert_eq!(f.gmaps(), 0);
}

#[test]
fn delete_many_takes_setups_first_and_names_the_refused() {
    let f = fx();
    f.module(NAME, GUID);
    f.plug(NAME, GUID);
    let a = save(&f, "A").keys[0].clone();
    f.add_records(vec![
        json!({"key": "dev-gone", "name": "Gone", "guid": "", "kind": "deleted", "setups": []}),
    ]);
    let device = f
        .lib
        .devices()
        .into_iter()
        .find(|r| r.state == "connected")
        .unwrap()
        .key;
    let out = f
        .lib
        .delete_many(&[device.clone(), "dev-gone".into(), a.clone(), a.clone()]);
    assert!(out.ok);
    assert_eq!(out.removed, [a, "dev-gone".to_owned()]);
    assert_eq!(out.refused.len(), 1);
    assert_eq!(out.refused[0].0, device);
    assert_eq!(out.warnings.len(), 1);
    let none = f.lib.delete_many(&[device]);
    assert!(!none.ok && none.error.contains("plugged in"));
    assert_eq!(f.lib.delete_many(&[]).error, "Nothing was chosen.");
}

// ---- search, tidy, size, settings, seen, last change ----

#[test]
fn search_matches_names_contents_profiles_modes_vjoy_and_reasons() {
    // test_device_library_LS_store.py::test_search_matches_names_contents_profiles_modes_vjoy_and_reasons
    let f = fx();
    f.module(NAME, GUID);
    let mut saved = draft("Flight", "user", true, "");
    saved.holds = vec!["setup".into(), "bindings".into(), "calibration".into()];
    saved.profiles =
        vec![json!({"name": "Default", "path": "p.xml", "modes": ["Combat"], "actions": 3})];
    saved.vjoys = serde_json::from_str(r#"{"2": 5}"#).unwrap();
    let saved = f.lib.keep_setups(NAME, GUID, &[saved], false, "Saved");
    f.clock.step(Duration::from_secs(1));
    let auto = f.lib.keep_setups(
        NAME,
        GUID,
        &[draft(
            "Autosave: before Swap with Bob",
            "autosave",
            false,
            "Autosave: before Swap with Bob",
        )],
        false,
        "t",
    );
    let device = f.first().key;
    let (s, a) = (saved.keys[0].clone(), auto.keys[0].clone());
    assert_eq!(f.lib.search("stick a"), std::slice::from_ref(&device));
    assert_eq!(f.lib.search("flight"), [device.clone(), s.clone()]);
    assert_eq!(f.lib.search("vjoy 2"), [device.clone(), s.clone()]);
    assert_eq!(f.lib.search("default"), [device.clone(), s.clone()]);
    assert_eq!(f.lib.search("combat"), [device.clone(), s.clone()]);
    // The autosave is newest, so it lists first.
    assert_eq!(
        f.lib.search("calibration"),
        [device.clone(), a.clone(), s.clone()]
    );
    assert_eq!(f.lib.search("swap with bob"), [device.clone(), a.clone()]);
    // Tags (01 S141): exactly what they say, all of them; the device may hold one and
    // its setup another.
    assert_eq!(f.lib.search("Combat\u{1}"), [device.clone(), s.clone()]);
    assert!(f.lib.search("Comba\u{1}").is_empty());
    assert_eq!(
        f.lib.search("Stick A\u{1}Combat\u{1}"),
        [device.clone(), s.clone()]
    );
    assert_eq!(f.lib.search("Stick A\u{1}swap"), [device, a]);
    assert!(f.lib.search("Combat\u{1}swap").is_empty());
    assert!(f.lib.search("nothing like it").is_empty());
    assert!(f.lib.search("   ").is_empty());
}

#[test]
fn tidy_lists_old_autosaves_and_empty_deleted_devices() {
    // test_device_library_LS_store.py::test_tidy_lists_old_autosaves_and_empty_deleted_devices
    let f = fx();
    f.module(NAME, GUID);
    let old = autosave(&f, "before Copy");
    let own = save(&f, "Mine");
    // Six months later.
    f.clock.step(Duration::from_secs(183 * 86_400));
    let new = autosave(&f, "before Copy");
    let preview = f.lib.tidy_preview(3);
    assert_eq!(preview.len(), 1);
    assert_eq!(preview[0].0, old.keys[0]);
    assert_eq!(preview[0].1, "Stick A › before Copy (2026-12-11)");
    assert_eq!(preview[0].2, u64::try_from(GMAP.len()).unwrap());
    assert!(f.lib.tidy_preview(12).is_empty());
    // The user's own setup is never tidied.
    let out = f.lib.tidy(&[old.keys[0].clone(), own.keys[0].clone()]);
    assert!(!out.warnings.is_empty());
    let keys: Vec<String> = f.first().setups.iter().map(|s| s.key.clone()).collect();
    assert_eq!(keys, [new.keys[0].clone(), own.keys[0].clone()]);
    // A deleted device with no configurations is listed too.
    lock(&f.env).set_up.clear();
    f.lib.delete(&new.keys[0]);
    f.lib.delete(&own.keys[0]);
    let mut doc = f.lib.read();
    devices_mut(&mut doc)[0]["kind"] = json!("deleted");
    f.lib.save(&doc).ok().unwrap();
    let preview = f.lib.tidy_preview(3);
    assert_eq!(preview.len(), 1);
    assert_eq!(preview[0].0, f.first().key);
    let out = f.lib.tidy(&[preview[0].0.clone()]);
    assert_eq!(out.notes, ["1"]);
    assert!(f.lib.devices().iter().all(|r| r.built_in));
}

#[test]
fn size_counts_only_the_librarys_own_files() {
    // test_size_counts_the_library_folder
    let f = fx();
    assert_eq!(f.lib.size_bytes(), 0);
    f.module(NAME, GUID);
    save(&f, "One");
    // Something else in the folder is not counted (Move… into Documents).
    f.lib
        .fs
        .write("Other things/notes.txt", b"hello hello")
        .unwrap();
    let own: u64 = f.lib.fs.size(LIST_NAME) + f.lib.fs.size("Stick A/One 2026-12-11 103000.gmap");
    assert!(own > u64::try_from(GMAP.len()).unwrap());
    assert_eq!(f.lib.size_bytes(), own);
}

#[test]
fn settings_default_and_change() {
    // test_settings_default_and_change
    let f = fx();
    let s = f.lib.settings();
    assert_eq!(s.keep, 10);
    assert_eq!(
        s.default_parts,
        ["setup", "device_map", "appearance", "bindings"]
    );
    let parts = vec![
        "bindings".to_owned(),
        "calibration".to_owned(),
        "nonsense".to_owned(),
    ];
    assert!(f.lib.set_settings(Some(4), Some(&parts)).ok);
    let s = f.lib.settings();
    assert_eq!(s.keep, 4);
    assert_eq!(s.default_parts, ["calibration", "bindings"]);
    assert!(f.lib.set_settings(Some(0), None).ok);
    assert_eq!(f.lib.settings().keep, 1);
    // A stored text number or a bad value reads as Python's int() does.
    f.write_list(r#"{"settings": {"keep": "7"}, "devices": []}"#);
    assert_eq!(f.lib.settings().keep, 7);
    f.write_list(r#"{"settings": {"keep": "x", "default_parts": "no"}, "devices": []}"#);
    assert_eq!(f.lib.settings().keep, DEFAULT_KEEP);
    assert_eq!(f.lib.settings().default_parts.len(), 4);
}

#[test]
fn last_change_survives_a_reload() {
    // test_last_change_survives_a_reload
    let f = fx();
    assert!(f.lib.last_change().is_none());
    let keys = vec!["set-1".to_owned(), "set-2".to_owned()];
    f.lib.set_last_change(
        "swap",
        &keys,
        "Swap Stick A and Stick B",
        Some(json!({"a": [1, 2]})),
        false,
    );
    let doc: Value = serde_json::from_slice(&f.lib.fs.read(LIST_NAME).unwrap().unwrap()).unwrap();
    assert_eq!(doc["lastChange"]["autosaves"], json!(["set-1", "set-2"]));
    let change = f.lib.last_change().unwrap();
    assert_eq!(change["op"], "swap");
    assert_eq!(change["label"], "Swap Stick A and Stick B");
    assert_eq!(change["at"], "2026-12-11T10:30:00");
    assert_eq!(change["undone"], false);
    assert_eq!(change["detail"], json!({"a": [1, 2]}));
}

#[test]
fn profile_renames_keep_the_newest_fifty_and_can_be_read_from_a_time() {
    // 10 S41: Undo follows a profile saved under another path.
    let f = fx();
    f.lib.note_profile_renamed("a", "a", "");
    assert!(
        f.lib.profile_renames_since("").is_empty(),
        "same path: no record"
    );
    for n in 0..MAX_PROFILE_RENAMES + 5 {
        f.lib
            .note_profile_renamed(&format!("a{n}"), &format!("a{}", n + 1), "");
    }
    let all = f.lib.profile_renames_since("");
    assert_eq!(all.len(), MAX_PROFILE_RENAMES);
    assert_eq!(all[0].from, "a5", "the oldest were dropped");
    f.clock.step(Duration::from_secs(60));
    f.lib.note_profile_renamed("x", "y", "");
    assert_eq!(
        f.lib.profile_renames_since("2026-12-11T10:30:30"),
        vec![ProfileRename {
            from: "x".to_owned(),
            to: "y".to_owned(),
            model: String::new(),
        }]
    );
    let doc: Value = serde_json::from_slice(&f.lib.fs.read(LIST_NAME).unwrap().unwrap()).unwrap();
    assert_eq!(
        doc["profileRenames"].as_array().unwrap().len(),
        MAX_PROFILE_RENAMES
    );
    assert_eq!(
        doc["profileRenames"][MAX_PROFILE_RENAMES - 1]["at"],
        "2026-12-11T10:31:00"
    );
}

#[test]
fn note_seen_keeps_when_without_adding_a_device() {
    let f = fx();
    f.lib.note_seen(&[
        "{aaaa-bbbb}".to_owned(),
        "AAAABBBB".to_owned(),
        String::new(),
    ]);
    let doc = f.lib.read();
    assert_eq!(doc["seen"], json!({"AAAABBBB": "2026-12-11T10:30:00"}));
    assert!(devices_of(&doc).is_empty());
    f.clock.step(Duration::from_secs(60));
    // A stick unplugged now: a record with that id shows when it was seen.
    f.add_records(vec![
        json!({"key": "dev-1", "name": "S", "guid": "{AAAABBBB}",
        "kind": "setup", "seen": "2020-01-01T00:00:00"}),
    ]);
    assert_eq!(f.row("dev-1").seen, "2026-12-11T10:30:00");
}

// ---- several configurations of one device (S72-S82) ----

fn active(setup: &str, profile: &str, bindings: &str) -> Active {
    Active {
        setup: setup.to_owned(),
        profile: profile.to_owned(),
        module: "m1".to_owned(),
        bindings: bindings.to_owned(),
        model: String::new(),
    }
}

/// A device file of "Stick A" with a name, a note, Made by and the date it was saved.
fn named_file(guid: &str) -> Vec<u8> {
    let mut pack = PackMembers::read(&device_file(guid)).unwrap();
    let mut head: Value = serde_json::from_slice(pack.get("gmap.json").unwrap()).unwrap();
    head["device"] = json!("Sam's stick");
    head["name"] = json!("  Combat   flight ");
    head["note"] = json!(" For the F-16.\n");
    head["madeBy"] = json!("Sam  W");
    head["savedAt"] = json!("2026-12-02T08:00:00");
    head["exportedAt"] = json!("2026-12-05T09:00:00");
    pack.members[0].1 = head.to_string().into_bytes();
    pack.write().unwrap()
}

/// S73. Old code refused "" and had no limit.
#[test]
fn a_configuration_can_go_without_a_name_and_a_long_one_is_cut() {
    let f = fx();
    f.module(NAME, GUID);
    let mut unnamed = draft("", "user", true, "");
    unnamed.description = " Two lines\nof text ".to_owned();
    unnamed.made_by = "Alex".to_owned();
    unnamed.made = "2026-12-05T08:00:00".to_owned();
    let out = f.lib.keep_setups(NAME, GUID, &[unnamed], false, "Saved");
    assert!(out.ok, "{}", out.error);
    assert!(out.paths[0].ends_with("Configuration 2026-12-11 103000.gmap"));
    let key = out.keys[0].clone();
    let row = f.first().setups[0].clone();
    assert_eq!((row.name.as_str(), row.made_by.as_str()), ("", "Alex"));
    assert_eq!(row.description, "Two lines\nof text");
    assert_eq!(row.created, "2026-12-11T10:30:00");
    assert_eq!(setup_title(&row), "2026-12-05");
    assert_eq!(f.lib.search("2026-12-05").last(), Some(&key));
    assert_eq!(f.lib.search("alex").last(), Some(&key));

    let out = f.lib.rename(&key, &"y".repeat(60));
    assert!(out.titles[0].starts_with("Renamed configuration 2026-12-05 to y"));
    assert_eq!(f.first().setups[0].name, "y".repeat(NAME_LIMIT));
    let out = f.lib.rename(&key, "  ");
    assert!(out.ok, "{}", out.error);
    assert!(out.titles[0].starts_with("Removed the name of configuration yyy"));
    assert_eq!(setup_title(&f.first().setups[0]), "2026-12-05");
    // A device always has a name.
    assert_eq!(f.lib.rename(&f.first().key, " ").error, "Type a name.");
}

/// S75. Old code took no name or description.
#[test]
fn an_autosaved_configuration_is_kept_under_the_name_and_description_typed() {
    let f = fx();
    f.module(NAME, GUID);
    let key = autosave(&f, "Autosave: before Swap").keys[0].clone();
    let out = f.lib.keep(&key, "Combat", "Works well");
    assert!(out.ok, "{}", out.error);
    let row = f.first().setups[0].clone();
    assert!(row.own);
    assert_eq!(row.name, "Combat");
    assert_eq!(row.description, "Works well");
    assert_eq!(st(row.history.last().unwrap(), "text"), "Kept as your own");
}

/// S81, S82. Old code had no active configuration: the limit, Tidy and Delete took it.
#[test]
fn the_active_configuration_is_marked_kept_by_the_limit_and_cleared_by_its_delete() {
    let f = fx();
    f.module(NAME, GUID);
    assert!(f.lib.set_settings(Some(1), None).ok);
    let first = autosave(&f, "one").keys[0].clone();
    let device = f.first().key;
    assert_eq!(f.first().active, None);
    let mark = active(&first, "C:/p/a.xml", "b1");
    assert!(f.lib.set_active(&device, Some(&mark)).ok);
    assert_eq!(f.first().active, Some(mark.clone()));
    // Nothing to change: nothing is written.
    f.fail_list.store(true, Ordering::SeqCst);
    assert!(f.lib.set_active(&device, Some(&mark)).ok);
    f.fail_list.store(false, Ordering::SeqCst);
    assert!(
        !f.lib
            .set_active(&device, Some(&active("set-nope", "", "")))
            .ok
    );
    assert!(f.lib.set_active("dev-nope", None).ok);

    f.clock.step(Duration::from_secs(183 * 86_400));
    autosave(&f, "two");
    f.clock.step(Duration::from_secs(1));
    let third = autosave(&f, "three").keys[0].clone();
    assert_eq!(setup_keys(&f), [third.clone(), first.clone()]);
    assert!(f.lib.tidy_preview(3).is_empty());
    assert!(!f.lib.tidy(std::slice::from_ref(&first)).warnings.is_empty());

    // Another one's delete leaves it; its own clears it; so does deleting them all.
    assert!(f.lib.delete(&third).ok);
    assert_eq!(f.first().active, Some(mark));
    assert!(f.lib.delete(&first).ok);
    assert!(!list_text(&f).contains("\"active\""));
    let again = save(&f, "Mine").keys[0].clone();
    assert!(f.lib.set_active(&device, Some(&active(&again, "", ""))).ok);
    assert!(f.lib.delete_saved_setups(&device).ok);
    assert!(!list_text(&f).contains("\"active\""));
}

/// S82. Old code left the stick's configuration active after its setup was deleted. The mark
/// goes in the same action, so History brings it back.
#[test]
fn deleting_a_sticks_setup_clears_the_active_one_and_history_brings_it_back() {
    let f = fx();
    f.module(NAME, GUID);
    let key = save(&f, "Mine").keys[0].clone();
    let mark = active(&key, "C:/p/a.xml", "b1");
    assert!(f.lib.set_active(&f.first().key, Some(&mark)).ok);
    let before = list_text(&f);
    let gone = draft("Autosave: stick deleted", "autosave", false, "");
    assert!(f.lib.keep_setups(NAME, GUID, &[gone], true, "Deleted").ok);
    assert_eq!(f.first().active, None);
    let mut entry = Map::new();
    entry.insert("before".into(), json!({"text": before, "files": []}));
    entry.insert("after".into(), json!({"text": list_text(&f), "files": []}));
    let kept = KeptMap(HashMap::new());
    assert!(f.lib.restore_history(&entry, "before", &kept).0);
    assert_eq!(f.first().active, Some(mark));
}

/// S82. Old code kept no profile of an active configuration, so it was not followed.
#[test]
fn the_active_configurations_profile_follows_a_save_under_another_name() {
    let f = fx();
    f.module(NAME, GUID);
    let key = save(&f, "Mine").keys[0].clone();
    let device = f.first().key;
    let profile = |f: &Fx| f.first().active.unwrap().profile;
    // A first save: the profile was never saved.
    assert!(f.lib.set_active(&device, Some(&active(&key, ".", "b1"))).ok);
    assert!(
        f.lib
            .note_profile_renamed("C:/p/other.xml", "C:/p/no.xml", "")
            .ok
    );
    assert_eq!(profile(&f), ".");
    assert!(f.lib.note_profile_renamed("", "C:/p/One.xml", "").ok);
    assert_eq!(profile(&f), "C:/p/One.xml");
    assert!(
        f.lib
            .note_profile_renamed("c:/P/one.xml", "C:/p/Two.xml", "")
            .ok
    );
    assert_eq!(profile(&f), "C:/p/Two.xml");
    // No bindings: it has no profile.
    assert!(f.lib.set_active(&device, Some(&active(&key, "", ""))).ok);
    assert!(f.lib.note_profile_renamed("", "C:/p/Three.xml", "").ok);
    assert_eq!(profile(&f), "");
}

/// S82. Old code took any first save for the never-saved profile of the mark: after File >
/// New, saving the new profile moved the active configuration's bindings onto it.
#[test]
fn only_the_never_saved_profile_the_mark_was_taken_in_follows_its_first_save() {
    let f = fx();
    f.module(NAME, GUID);
    let key = save(&f, "Mine").keys[0].clone();
    let device = f.first().key;
    let mark = Active {
        model: "run-1".to_owned(),
        ..active(&key, ".", "b1")
    };
    assert!(f.lib.set_active(&device, Some(&mark)).ok);
    assert_eq!(
        f.first().active.unwrap().model,
        "run-1",
        "kept in library.json"
    );
    assert!(f.lib.note_profile_renamed("", "C:/p/Other.xml", "run-2").ok);
    assert_eq!(f.first().active.unwrap().profile, ".");
    assert!(f.lib.note_profile_renamed("", "C:/p/Mine.xml", "run-1").ok);
    let now = f.first().active.unwrap();
    assert_eq!(
        (now.profile.as_str(), now.model.as_str()),
        ("C:/p/Mine.xml", "")
    );
}

/// S81. Old code had no way to change what a configuration holds.
#[test]
fn replacing_a_configuration_keeps_its_name_and_place_and_undo_brings_the_old_one_back() {
    let f = fx();
    f.module(NAME, GUID);
    let mut imported = draft("Combat", "pack", true, "");
    imported.description = "For the F-16".to_owned();
    imported.made_by = "Sam".to_owned();
    let key = f
        .lib
        .keep_setups(NAME, GUID, &[imported], false, "Saved")
        .keys[0]
        .clone();
    let before = f.first().setups[0].clone();
    let (text, rel) = (list_text(&f), rel_of(&f, &key));
    f.clock.step(Duration::from_secs(60));

    // A pack that can't be written leaves it as it was.
    let mut edits = draft("ignored", "user", true, "");
    edits.holds = vec!["setup".to_owned(), "bindings".to_owned()];
    edits.profiles = vec![json!({"name": "P", "path": "C:/p.xml", "modes": ["Default"]})];
    f.fail.store(true, Ordering::SeqCst);
    assert!(!f.lib.replace_setup(&key, &edits).ok);
    f.fail.store(false, Ordering::SeqCst);
    assert_eq!(list_text(&f), text);

    let out = f.lib.replace_setup(&key, &edits);
    assert!(out.ok, "{}", out.error);
    assert_eq!(
        out.titles,
        ["Replaced configuration Combat with your edits"]
    );
    let row_of = |key: &str| {
        let rows = f.first().setups;
        rows.into_iter().find(|s| s.key == key).unwrap()
    };
    let row = row_of(&key);
    assert_eq!(out.setups, std::slice::from_ref(&row));
    assert_eq!((&row.key, &row.name), (&before.key, &before.name));
    assert_eq!(row.description, before.description);
    assert_eq!(row.made_by, before.made_by);
    assert_eq!(row.created, before.created);
    assert_eq!(row.made, "2026-12-11T10:31:00");
    assert_eq!(row.holds, ["setup", "bindings"]);
    assert_eq!(row.profiles, edits.profiles);
    assert_eq!(row.origin, "user", "an export hides the user's paths again");
    assert_eq!(
        st(row.history.last().unwrap(), "text"),
        "Replaced with your edits"
    );
    // What it held is an autosaved configuration now, with the same file, and Undo puts
    // all of it back: no row and no file is left over.
    let held = row_of(&out.keys[1]);
    assert_eq!(
        held.name,
        "Autosave: before replacing \u{201c}Combat\u{201d}"
    );
    assert_eq!((&held.origin[..], held.own), ("autosave", false));
    assert!(held.from_file, "its programs still wait for a link");
    assert_eq!((&held.pack, &held.holds), (&before.pack, &before.holds));
    assert_eq!(f.gmaps(), 2);
    let back = f.lib.put_replaced_back(&key, &held.key);
    assert!(back.ok, "{}", back.error);
    let mut row = row_of(&key);
    assert_eq!(row.history.pop().unwrap()["text"], "Put back by Undo");
    row.history.pop();
    assert_eq!(row, before);
    assert_eq!((f.first().setups.len(), f.gmaps()), (1, 1));
    assert!(f.lib.fs.exists(&rel));
    // Once: there is nothing to put back any more.
    assert!(!f.lib.put_replaced_back(&key, &held.key).ok);

    // Tools > History takes a replace back too.
    assert!(f.lib.replace_setup(&key, &edits).ok);
    let mut entry = Map::new();
    entry.insert(
        "before".into(),
        json!({"text": text, "files": [{"file": rel, "exists": true, "keptFile": "k"}]}),
    );
    entry.insert("after".into(), json!({"text": list_text(&f), "files": []}));
    let kept = KeptMap(HashMap::from([("k".to_owned(), GMAP.to_vec())]));
    assert!(f.lib.restore_history(&entry, "before", &kept).0);
    assert_eq!(f.first().setups.len(), 1);
    assert_eq!(row_of(&key).holds, before.holds);
    assert!(f.lib.fs.exists(&rel));
    assert!(!f.lib.replace_setup("set-nope", &edits).ok);
}

/// S76. Old code named it by the file, took today as its date and chose the device alone.
#[test]
fn a_device_file_is_looked_at_and_imported_onto_the_stick_chosen() {
    let f = fx();
    f.module(NAME, GUID);
    let file = named_file(TWIN_1);
    let look = f.lib.look_at_pack("combat.gmap", "combat", &file).unwrap();
    assert_eq!(look.name, "Combat flight");
    assert_eq!(look.made_by, "Sam W");
    assert_eq!(look.description, "For the F-16.");
    assert_eq!(look.made, "2026-12-02T08:00:00");
    assert_eq!(look.device, "Sam's stick");
    assert_eq!(look.guid, stored_guid_key(TWIN_1));
    let own = f.first().key;
    assert_eq!(look.suggested, own, "the one stick of that model");
    assert!(
        f.lib.fs.read(LIST_NAME).unwrap().is_none(),
        "nothing is kept"
    );

    let mut texts = ImportTexts {
        name: "Mine now".to_owned(),
        made_by: " Alex  B ".to_owned(),
        description: "Edited\n".to_owned(),
        onto: Some((NAME.to_owned(), GUID.to_owned())),
    };
    let out = f.lib.import_pack("combat.gmap", "combat", &file, &texts);
    assert!(out.ok, "{}", out.error);
    assert_eq!(out.device, own);
    let row = &f.row(&own).setups[0];
    assert_eq!(row.name, "Mine now");
    assert_eq!(row.made_by, "Alex B");
    assert_eq!(row.description, "Edited");
    assert_eq!(row.made, "2026-12-02T08:00:00");
    assert_eq!(row.created, "2026-12-11T10:30:00");
    assert_eq!(f.row(&own).active, None);

    // A separate device, also when the file has no id and the user's stick that name; a
    // file of the user's own stick goes under it.
    texts.onto = None;
    for id in [TWIN_1, "name:stick_a"] {
        let out = f.lib.import_pack("x.gmap", "x", &named_file(id), &texts);
        assert_ne!(out.device, own, "{id}");
    }
    let out = f.lib.import_pack("x.gmap", "x", &named_file(GUID), &texts);
    assert_eq!(out.device, own);

    // Two sticks of the model: none is suggested, but for the one with the id.
    f.module(NAME, TWIN_2);
    let look = |id: &str| f.lib.look_at_pack("x.gmap", "x", &named_file(id)).unwrap();
    assert_eq!(look(TWIN_1).suggested, "");
    assert_eq!(look(GUID).suggested, own);
    // No name, no date of its own: the date it was exported, else none.
    let bare = f
        .lib
        .look_at_pack("x.gmap", "x", &device_file(TWIN_1))
        .unwrap();
    assert_eq!((bare.name.as_str(), bare.made.as_str()), ("", ""));
    let exported = json!({"exportedAt": "2026-12-05T09:00:00"});
    assert_eq!(LabelTexts::of(&exported).made, "2026-12-05T09:00:00");
    assert_eq!(LabelTexts::of(&json!({"savedAt": "soon"})).made, "");
}

/// The old code removed the folder first: a list that couldn't be saved kept the device,
/// but its folder was gone.
#[test]
fn a_device_keeps_its_folder_when_the_list_cant_be_saved() {
    let f = fx();
    f.module(NAME, GUID);
    save(&f, "One");
    lock(&f.env).set_up.clear();
    f.fail_list.store(true, Ordering::SeqCst);
    let out = f.lib.remove_device(&f.first().key);
    assert!(!out.ok && out.error.contains("couldn't be saved"));
    assert!(lock(&f.env).removed_folders.is_empty());
    assert_eq!(f.gmaps(), 1);
}

// ---- restoring one change of the list (_merge) ----

fn list_with(setups: &[&str]) -> String {
    let setups: Vec<Value> = setups
        .iter()
        .map(|k| json!({"key": k, "file": format!("D/{k}.gmap")}))
        .collect();
    let mut doc = empty_doc();
    doc.insert(
        "devices".into(),
        json!([{"key": "dev-1", "name": "D", "setups": setups}]),
    );
    LibraryFile { doc }.write()
}

fn keys_of(text: &str) -> Vec<String> {
    let doc: Value = serde_json::from_str(text).unwrap();
    doc["devices"][0]["setups"]
        .as_array()
        .map(|a| a.iter().map(key_of).collect())
        .unwrap_or_default()
}

#[test]
fn restoring_an_older_delete_brings_back_only_that_setup() {
    // test_library_restore_one_change.py: test1 then test2 deleted;
    // restoring the first delete ("before" = to -> was reversed) brings
    // back test1 only.
    let both = list_with(&["test1", "test2"]);
    let only2 = list_with(&["test2"]);
    let none = list_with(&[]);
    let merged = merged_list(Some(&none), Some(&only2), Some(&both))
        .unwrap()
        .unwrap();
    assert_eq!(keys_of(&merged), ["test1"]);
}

#[test]
fn a_later_save_stays_when_an_older_delete_is_restored() {
    let before = list_with(&["test1"]);
    let after = list_with(&[]);
    let now = list_with(&["test3"]);
    let merged = merged_list(Some(&now), Some(&after), Some(&before))
        .unwrap()
        .unwrap();
    assert_eq!(keys_of(&merged), ["test1", "test3"]);
}

#[test]
fn reapply_deletes_only_that_setup_again() {
    let before = list_with(&["test1", "test2"]);
    let after = list_with(&["test2"]);
    let merged = merged_list(Some(&before), Some(&before), Some(&after))
        .unwrap()
        .unwrap();
    assert_eq!(keys_of(&merged), ["test2"]);
    // A test3 saved since stays.
    let now = list_with(&["test1", "test2", "test3"]);
    let merged = merged_list(Some(&now), Some(&before), Some(&after))
        .unwrap()
        .unwrap();
    assert_eq!(keys_of(&merged), ["test2", "test3"]);
}

#[test]
fn a_removed_device_comes_back_with_only_the_restored_setup() {
    let was = list_with(&["test1", "test2"]);
    let to = list_with(&["test2"]);
    // Later the device went too.
    let mut gone = empty_doc();
    gone.insert("devices".into(), json!([]));
    let now = LibraryFile { doc: gone }.write();
    let merged = merged_list(Some(&now), Some(&to), Some(&was))
        .unwrap()
        .unwrap();
    assert_eq!(keys_of(&merged), ["test1"]);
}

#[test]
fn a_list_the_entry_made_goes_when_nothing_changed_since() {
    let first = list_with(&["a"]);
    assert_eq!(merged_list(Some(&first), Some(&first), None).unwrap(), None);
    assert!(merged_list(Some("{ no"), Some(&first), Some(&first)).is_err());
    assert!(merged_list(Some(&first), Some("[1]"), Some(&first)).is_err());
}

// ---- Undo and Redo steps ----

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

fn record_entry(h: &FakeHistory, id: &str, kind: &str, title: &str, at: f64) {
    lock(&h.entries).push(HistoryRef {
        id: id.into(),
        kind: kind.into(),
        title: title.into(),
        at,
    });
}

#[test]
fn steps_alone() {
    // test_steps_alone
    let steps = Steps::new(history());
    assert_eq!(steps.undo_text(), "");
    assert!(!steps.undo().ok);
    assert!(!steps.redo().ok);
    assert!(
        !steps.note(0.0, "", None, None),
        "nothing recorded: no step"
    );
}

#[test]
fn several_steps_undo_redo_and_titles() {
    // test_library_undo_redo.py::test_several_steps_undo_redo_and_titles
    let h = history();
    let steps = Steps::new(h.clone());
    record_entry(
        &h,
        "e1",
        "library",
        "Saved Stick A to the Device Library",
        1.0,
    );
    assert!(steps.note(1.0, "", None, None));
    record_entry(&h, "e2", "library", "Deleted configuration X", 2.0);
    record_entry(&h, "e3", "files", "A file", 2.0);
    assert!(steps.note(2.0, "", None, None));
    assert_eq!(steps.undo_text(), "Undo Deleted configuration X");
    assert_eq!(steps.redo_text(), "");
    // Undo: History's Restore of "before", newest entry first.
    assert!(steps.undo().ok);
    assert_eq!(
        *lock(&h.restored),
        [
            ("e3".into(), "before".into()),
            ("e2".into(), "before".into())
        ]
    );
    assert_eq!(steps.redo_text(), "Redo Deleted configuration X");
    assert_eq!(
        steps.undo_text(),
        "Undo Saved Stick A to the Device Library"
    );
    // Redo: "after", oldest first.
    lock(&h.restored).clear();
    assert!(steps.redo().ok);
    assert_eq!(
        *lock(&h.restored),
        [("e2".into(), "after".into()), ("e3".into(), "after".into())]
    );
    assert_eq!(steps.redo_text(), "");
    // Walk back through both, then nothing.
    assert!(steps.undo().ok && steps.undo().ok);
    assert_eq!(steps.undo_text(), "");
    assert!(!steps.undo().ok);
    // A new action clears Redo.
    record_entry(&h, "e4", "library", "Saved again", 4.0);
    assert!(steps.note(4.0, "", None, None));
    assert_eq!(steps.redo_text(), "");
    steps.clear();
    assert_eq!(steps.undo_text(), "");
}

/// `library_undo.put_back`: several entries put back are one History entry (a group
/// begun before the first and ended after the last, also when one fails); one entry
/// alone is no group.
#[test]
fn several_entries_put_back_are_one_history_group() {
    let h = history();
    let steps = Steps::new(h.clone());
    record_entry(&h, "e1", "library", "Deleted A", 1.0);
    record_entry(&h, "e2", "files", "A file", 1.0);
    assert!(steps.note(1.0, "", None, None));
    assert!(steps.undo().ok);
    assert_eq!(*lock(&h.groups), ["begin Deleted A before e2,e1", "end t1"]);
    lock(&h.groups).clear();
    *lock(&h.fail_on) = Some("e1".into());
    assert!(!steps.redo().ok);
    assert_eq!(*lock(&h.groups), ["begin Deleted A after e2,e1", "end t1"]);
    // One entry: no group.
    let one = history();
    let steps = Steps::new(one.clone());
    record_entry(&one, "e9", "library", "Renamed", 2.0);
    assert!(steps.note(2.0, "", None, None));
    assert!(steps.undo().ok);
    assert_eq!(*lock(&one.groups), ["end "].map(str::to_owned));
}

#[test]
fn a_step_with_its_own_undo_and_a_failed_restore_stays_put() {
    let h = history();
    let steps = Steps::new(h.clone());
    let ran = Arc::new(Mutex::new(Vec::<&'static str>::new()));
    let (u, r) = (Arc::clone(&ran), Arc::clone(&ran));
    assert!(steps.note(
        0.0,
        "Copy A to B",
        Some(Box::new(move || {
            lock(&u).push("undo");
            LibResult::good()
        })),
        Some(Box::new(move || {
            lock(&r).push("redo");
            LibResult::good()
        })),
    ));
    assert_eq!(steps.undo_text(), "Undo Copy A to B");
    assert!(steps.undo().ok && steps.redo().ok);
    assert_eq!(*lock(&ran), ["undo", "redo"]);
    assert!(lock(&h.restored).is_empty());
    // A restore that fails leaves the step where it was.
    record_entry(&h, "e1", "library", "Deleted", 5.0);
    steps.note(5.0, "", None, None);
    *lock(&h.fail_on) = Some("e1".into());
    let out = steps.undo();
    assert!(!out.ok);
    assert_eq!(out.error, "It can't be put back.");
    assert_eq!(steps.undo_text(), "Undo Deleted");
    // A step with an undo but no entries can't be redone.
    let empty = Steps::new(history());
    empty.note(0.0, "x", Some(Box::new(LibResult::good)), None);
    assert!(empty.undo().ok);
    assert_eq!(empty.redo_text(), "Redo x");
    assert_eq!(empty.redo().error, "That change can't be put back.");
}

// ---- restore_history (test_library_restore_one_change.py) ----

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

/// The History entry `_finish` makes for deleting setup `rel`.
fn delete_entry(before: &str, after: &str, rel: &str, kept: &str) -> Map<String, Value> {
    let mut e = Map::new();
    e.insert(
        "before".into(),
        json!({"text": before, "files": [{"file": rel, "exists": true, "keptFile": kept}]}),
    );
    e.insert(
        "after".into(),
        json!({"text": after, "files": [{"file": rel, "exists": false, "keptFile": ""}]}),
    );
    e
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

fn two_setups(f: &Fx) -> (String, String, String, String) {
    let one = save(f, "test1");
    let key1 = one.keys[0].clone();
    let two = save(f, "test2");
    let key2 = two.keys[0].clone();
    let rel1 = rel_of(f, &key1);
    let rel2 = rel_of(f, &key2);
    (key1, key2, rel1, rel2)
}

#[test]
fn files_and_list_restoring_an_older_delete_brings_back_only_that_setup() {
    let f = fx();
    f.module(NAME, GUID);
    let (key1, key2, rel1, rel2) = two_setups(&f);
    let both = list_text(&f);
    assert!(f.lib.delete(&key1).ok);
    let after_first = list_text(&f);
    let entry = delete_entry(&both, &after_first, &rel1, "k1");
    assert!(f.lib.delete(&key2).ok);
    assert!(!f.lib.fs.exists(&rel1) && !f.lib.fs.exists(&rel2));
    let kept = KeptMap(HashMap::from([("k1".to_owned(), GMAP.to_vec())]));
    let (ok, text) = f.lib.restore_history(&entry, "before", &kept);
    assert!(ok, "{text}");
    assert_eq!(
        text,
        "Restored the Device Library change; later changes stay."
    );
    assert_eq!(
        setup_keys(&f),
        [key1],
        "test2 stays deleted (a later change)"
    );
    assert_eq!(f.lib.fs.read(&rel1).unwrap().unwrap(), GMAP);
    assert!(!f.lib.fs.exists(&rel2));
    // Done again: only that setup goes again.
    let (ok, text) = f.lib.restore_history(&entry, "after", &kept);
    assert!(
        ok && text.starts_with("Reapplied the Device Library change"),
        "{text}"
    );
    assert!(setup_keys(&f).is_empty());
    assert!(!f.lib.fs.exists(&rel1));
}

#[test]
fn files_and_list_a_later_save_stays_when_an_older_delete_is_restored() {
    let f = fx();
    f.module(NAME, GUID);
    let one = save(&f, "test1");
    let key1 = one.keys[0].clone();
    let rel1 = rel_of(&f, &key1);
    let before = list_text(&f);
    assert!(f.lib.delete(&key1).ok);
    let entry = delete_entry(&before, &list_text(&f), &rel1, "k1");
    let three = save(&f, "test3");
    let key3 = three.keys[0].clone();
    let kept = KeptMap(HashMap::from([("k1".to_owned(), GMAP.to_vec())]));
    assert!(f.lib.restore_history(&entry, "before", &kept).0);
    let mut keys = setup_keys(&f);
    keys.sort();
    let mut want = vec![key1, key3];
    want.sort();
    assert_eq!(keys, want);
}

#[test]
fn a_pack_with_no_kept_copy_is_named_and_the_rest_goes_on() {
    let f = fx();
    f.module(NAME, GUID);
    let one = save(&f, "test1");
    let key1 = one.keys[0].clone();
    let rel1 = rel_of(&f, &key1);
    let before = list_text(&f);
    assert!(f.lib.delete(&key1).ok);
    let entry = delete_entry(&before, &list_text(&f), &rel1, "gone");
    let (ok, text) = f
        .lib
        .restore_history(&entry, "before", &KeptMap(HashMap::new()));
    assert!(ok);
    assert_eq!(
        text,
        format!(
            "Restored the Device Library change, without these configurations (no copy was kept): {rel1}."
        )
    );
    // The list is back, the pack file is not.
    assert_eq!(setup_keys(&f), [key1]);
    assert!(!f.lib.fs.exists(&rel1));
}

#[test]
fn nothing_to_put_back_and_paths_outside_the_library_are_left_alone() {
    let f = fx();
    let mut entry = Map::new();
    entry.insert("before".into(), json!({}));
    entry.insert(
        "after".into(),
        json!({"files": [
            {"file": "../escape.gmap", "exists": true, "keptFile": "k"},
            {"file": "library.json", "exists": true, "keptFile": "k"},
            {"file": "", "exists": true, "keptFile": "k"},
        ]}),
    );
    let kept = KeptMap(HashMap::from([("k".to_owned(), b"x".to_vec())]));
    assert_eq!(
        f.lib.restore_history(&entry, "before", &kept),
        (false, "There's nothing to put back.".to_owned())
    );
    let (ok, _) = f.lib.restore_history(&entry, "after", &kept);
    assert!(ok);
    assert!(!f.lib.fs.exists("../escape.gmap"));
    assert!(
        !f.lib.fs.exists(LIST_NAME),
        "library.json is only put back as the list"
    );
}

#[test]
fn a_list_the_entry_made_goes_when_the_entry_is_restored_and_nothing_changed_since() {
    let f = fx();
    f.module(NAME, GUID);
    let one = save(&f, "test1");
    let _ = one;
    let made = list_text(&f);
    let mut entry = Map::new();
    entry.insert("before".into(), json!({"text": null, "files": []}));
    entry.insert("after".into(), json!({"text": made, "files": []}));
    let (ok, _) = f
        .lib
        .restore_history(&entry, "before", &KeptMap(HashMap::new()));
    assert!(ok);
    assert!(!f.lib.fs.exists(LIST_NAME));
}

// ---- OS error texts as Python's OSError gives them ----

#[test]
fn os_errors_read_as_python_words_them() {
    // str(OSError) from open() / os.unlink on Windows, run in Python (make_os_error_table.py).
    let path = r"C:\x\a.gmap";
    let err = |code| io::Error::from_raw_os_error(code);
    assert_eq!(
        os_error_text(&err(5), path, OsStyle::Errno),
        r"[Errno 13] Permission denied: 'C:\\x\\a.gmap'"
    );
    assert_eq!(
        os_error_text(&err(5), path, OsStyle::WinError),
        r"[WinError 5] Access is denied: 'C:\\x\\a.gmap'"
    );
    assert_eq!(
        os_strerror(&err(2), OsStyle::Errno),
        "No such file or directory"
    );
    assert_eq!(
        os_strerror(&err(2), OsStyle::WinError),
        "The system cannot find the file specified"
    );
    assert_eq!(
        os_strerror(&err(112), OsStyle::Errno),
        "No space left on device"
    );
    assert_eq!(
        os_strerror(&err(32), OsStyle::WinError),
        "The process cannot access the file because it is being used by another process"
    );
    assert_eq!(
        os_strerror(&err(206), OsStyle::Errno),
        "No such file or directory"
    );
    // The class Python's OSError takes for the code (by its errno).
    assert_eq!(os_error_class(&err(2)), "FileNotFoundError");
    assert_eq!(os_error_class(&err(5)), "PermissionError");
    assert_eq!(os_error_class(&err(183)), "FileExistsError");
    assert_eq!(os_error_class(&err(267)), "NotADirectoryError");
    assert_eq!(os_error_class(&err(112)), "OSError");
    // A code with no entry of its own: EINVAL for the errno, "Windows Error 0x..." as
    // Python words a code Windows has no text for (every code: `os_errors` tests).
    assert_eq!(
        os_error_text(&err(9999), path, OsStyle::Errno),
        r"[Errno 22] Invalid argument: 'C:\\x\\a.gmap'"
    );
    assert_eq!(
        os_error_text(&err(9999), path, OsStyle::WinError),
        r"[WinError 9999] Windows Error 0x270f: 'C:\\x\\a.gmap'"
    );
    // `repr` picks double quotes for a path with an apostrophe.
    assert_eq!(
        os_error_text(&err(5), r"C:\O'Brien", OsStyle::WinError),
        r#"[WinError 5] Access is denied: "C:\\O'Brien""#
    );
}
