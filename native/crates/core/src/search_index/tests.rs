// SPDX-License-Identifier: GPL-3.0-only

//! The Search index against the old program (saved answers, kept by hand, in
//! `testdata/expected.json`: `search_index.profile_rows` over the profile fixtures, and one
//! `SearchIndex` over a profiles folder, an open profile, two sources, a re-read and the
//! open profile closed), then its threads: each race made to happen with gates and the
//! fake clock. The rows the conversion changed were given again by this program and checked to
//! differ only in the layout (U1 a): a binding's text names a shared box once (06 S200) and every
//! box its connections reach, a row's path holds the boxes before it on the way (16 S290), and a
//! box copied for a second place has its own rows (16 S307).

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicUsize};
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime};

use serde_json::Value;

use super::library_rows::missing_pack_text;
use super::profile_rows::plain;
use super::*;
use crate::clock::VirtualClock;
use crate::event::InputType;
use crate::health::Facts;
use crate::modules::{Claim, Kind};
use crate::profile_model::{InputKey, LoadContext, ProfileModel};
use crate::usages::tests::{fake_from, repo_file, Fake};
use crate::wiring::LogicalDevice;

const EXPECTED: &str = include_str!("testdata/expected.json");
const LONG: Duration = Duration::from_secs(30);

fn expected() -> Value {
    serde_json::from_str(EXPECTED).unwrap()
}

/// The usages tests' fake program state, with a hook run on every device-name lookup (a
/// profile's rows ask once per device): the tests' way to stop a read half way.
struct Hooked {
    inner: Fake,
    hook: Mutex<Option<Callback>>,
    /// Vendor and product ids of the devices "plugged in", by guid key.
    ids: Mutex<HashMap<String, (u16, u16)>>,
}

impl Hooked {
    fn new(scenario: &str) -> Arc<Self> {
        let all = expected();
        Arc::new(Self {
            inner: fake_from(&all["scenarios"][scenario], &all["key_names"]),
            hook: Mutex::new(None),
            ids: Mutex::new(HashMap::new()),
        })
    }

    fn set_ids(&self, guid: &str, ids: (u16, u16)) {
        lock(&self.ids).insert(guid_key(guid), ids);
    }

    fn set_hook(&self, hook: Option<Callback>) {
        *lock(&self.hook) = hook;
    }
}

impl Facts for Hooked {
    fn plugged(&self, guid: &str, name: &str) -> bool {
        self.inner.plugged(guid, name)
    }
    fn device_name(&self, guid: &str, held: &str) -> String {
        let hook = lock(&self.hook).clone();
        if let Some(hook) = hook {
            hook();
        }
        self.inner.device_name(guid, held)
    }
    fn vjoy_off(&self, vjoy_id: u32) -> bool {
        self.inner.vjoy_off(vjoy_id)
    }
    fn vjoy_claim(&self, vjoy_id: u32) -> Claim {
        self.inner.vjoy_claim(vjoy_id)
    }
    fn vjoy_driver_ids(&self, vjoy_id: u32, kind: Kind) -> BTreeSet<u32> {
        self.inner.vjoy_driver_ids(vjoy_id, kind)
    }
    fn xbox_pad_count(&self) -> u32 {
        self.inner.xbox_pad_count()
    }
    fn xbox_pad_label(&self, pad: u32) -> String {
        self.inner.xbox_pad_label(pad)
    }
    fn xbox_available(&self) -> bool {
        self.inner.xbox_available()
    }
    fn osc_target_ids(&self) -> Vec<String> {
        self.inner.osc_target_ids()
    }
    fn osc_output_enabled(&self) -> bool {
        self.inner.osc_output_enabled()
    }
    fn osc_input(&self, uid: &str) -> Option<(InputType, i64)> {
        self.inner.osc_input(uid)
    }
    fn file_accessible(&self, path: &str) -> bool {
        self.inner.file_accessible(path)
    }
    fn logical(&self) -> LogicalDevice {
        self.inner.logical()
    }
    fn key_name(&self, scan_code: u32, extended: bool) -> String {
        self.inner.key_name(scan_code, extended)
    }
}

impl UsageFacts for Hooked {
    fn vjoy_module_name(&self, vjoy_id: u32) -> String {
        self.inner.vjoy_module_name(vjoy_id)
    }
    fn device_ids(&self, guid: &str) -> Option<(u16, u16)> {
        lock(&self.ids).get(&guid_key(guid)).copied()
    }
}

/// A folder of its own under the system's temporary folder, removed when dropped.
struct TempFolder(PathBuf);

impl TempFolder {
    fn new(name: &str) -> Self {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let n = NEXT.fetch_add(1, Ordering::SeqCst);
        let path = std::env::temp_dir()
            .join(format!("gp-search-index-{}-{name}-{n}", std::process::id()))
            .join("Profiles");
        let _ = fs::remove_dir_all(&path);
        fs::create_dir_all(&path).unwrap();
        Self(path)
    }
}

impl Drop for TempFolder {
    fn drop(&mut self) {
        if let Some(parent) = self.0.parent() {
            let _ = fs::remove_dir_all(parent);
        }
    }
}

fn copy_fixture(relative: &str, to: &Path) {
    if let Some(parent) = to.parent() {
        fs::create_dir_all(parent).unwrap();
    }
    fs::write(to, repo_file(relative)).unwrap();
}

fn registry() -> &'static Registry {
    Box::leak(Box::new(Registry::new()))
}

fn index_over(folder: &Path, facts: Arc<Hooked>, clock: Arc<dyn Clock>) -> Arc<SearchIndex> {
    let folder = folder.to_path_buf();
    let mut config = IndexConfig::new(move || folder.clone(), facts);
    config.clock = clock;
    config.registry = registry();
    SearchIndex::new(config)
}

fn values(rows: &Rows, folder: &Path) -> Vec<Value> {
    let shown = serde_json::to_string(&py_path(folder)).unwrap();
    let shown = &shown[1..shown.len() - 1];
    rows.iter()
        .map(|r| {
            let text = serde_json::to_string(&r.to_value()).unwrap();
            serde_json::from_str(&text.replace(shown, "<FOLDER>")).unwrap()
        })
        .collect()
}

fn check_rows(got: &[Value], want: &Value, name: &str) {
    let want = want.as_array().unwrap();
    for (i, (g, w)) in got.iter().zip(want).enumerate() {
        assert_eq!(g, w, "{name}: row {i}");
    }
    assert_eq!(got.len(), want.len(), "{name}: number of rows");
}

fn load(path: &Path) -> ProfileModel {
    let text = fs::read_to_string(path).unwrap();
    let text = text.strip_prefix('\u{feff}').unwrap_or(&text);
    ProfileModel::load(text, Some(path.to_path_buf()), &LoadContext::default()).unwrap()
}

fn fixture_rows(relative: &str, facts: &dyn UsageFacts, name: &str) -> Vec<SearchRow> {
    let profile = crate::profile_xml::read(&repo_file(relative)).unwrap();
    profile_rows(&profile, facts, "library", name, "", "")
}

// ---- against the old program -------------------------------------------------------------------

#[test]
fn profile_rows_match_the_saved_answers() {
    let all = expected();
    let mut total = 0;
    for run in all["runs"].as_array().unwrap() {
        let rel = run["profile"].as_str().unwrap();
        let name = format!("{rel} / {}", run["scenario"]);
        let facts = Hooked::new(run["scenario"].as_str().unwrap());
        let profile = crate::profile_xml::read(&repo_file(rel)).unwrap();
        let got: Vec<Value> = profile_rows(&profile, &*facts, "profile", &stem(rel), rel, "")
            .iter()
            .map(SearchRow::to_value)
            .collect();
        check_rows(&got, &run["rows"], &name);
        total += got.len();
    }
    assert!(total > 900, "{total} rows");
}

#[test]
fn setup_uids_match_python() {
    for case in expected()["setup_uids"].as_array().unwrap() {
        let [guid, name, want] = [0, 1, 2].map(|i| case[i].as_str().unwrap());
        assert_eq!(setup_uid(guid, name), want, "{guid:?} {name:?}");
    }
}

#[test]
fn index_matches_the_saved_answers() {
    let all = expected();
    let spec = &all["index"];
    let facts = Hooked::new(spec["scenario"].as_str().unwrap());
    let temp = TempFolder::new("golden");
    let folder = temp.0.clone();
    for (name, rel) in spec["files"].as_object().unwrap() {
        copy_fixture(rel.as_str().unwrap(), &folder.join(name));
    }
    for (name, text) in [
        ("broken.xml", "<profile version=".as_bytes()),
        ("empty.xml", b""),
        ("mismatch.xml", b"<profile version='16'><inputs></profile>"),
        ("accent.xml", "<profile>\u{e9}t\u{e9}</prof>".as_bytes()),
        (
            "bom_junk.xml",
            b"\xef\xbb\xbf<profile>\n  <a>&bad;</a>\n</profile>",
        ),
        ("two_roots.xml", b"<profile/><profile/>"),
        ("too_new.xml", b"<profile version='99'/>"),
    ] {
        fs::write(folder.join(name), text).unwrap();
    }
    fs::write(folder.join("notes.txt"), "not a profile").unwrap();
    let mut opened = load(&folder.join("extra.xml"));
    let first = opened
        .document()
        .inputs
        .iter()
        .find(|i| !i.bindings.is_empty())
        .map(InputKey::of)
        .unwrap();
    opened
        .set_action_name(&first, spec["custom_name"].as_str().unwrap())
        .unwrap();

    let index = index_over(&folder, Arc::clone(&facts), Arc::new(SystemClock));
    let setups = spec["setups"].as_array().unwrap().clone();
    let setup_facts = Arc::clone(&facts);
    index.register_source(
        "Configurations",
        Arc::new(move || {
            let mut rows = Vec::new();
            for s in &setups {
                let text = |i: usize| s[i].as_str().unwrap().to_owned();
                let (guid, name, setup_name, pack) = (text(0), text(1), text(2), text(3));
                let made = setup_profile(&s[4], &setup_uid(&guid, &name))?;
                let shown = if setup_name.is_empty() {
                    &name
                } else {
                    &setup_name
                };
                rows.extend(profile_rows(
                    made.document(),
                    &*setup_facts,
                    "library",
                    shown,
                    &pack,
                    &name,
                ));
            }
            Ok(rows)
        }),
    );
    index.register_source("Broken", Arc::new(|| Err("the store is gone".to_owned())));

    let check = |stage: &str| {
        let want = &spec[stage];
        let status = index.status();
        assert_eq!(status.state, want["state"], "{stage}: state");
        assert_eq!(
            status.done,
            want["done"].as_u64().unwrap() as usize,
            "{stage}"
        );
        assert_eq!(
            status.total,
            want["total"].as_u64().unwrap() as usize,
            "{stage}"
        );
        let unreadable = want["unreadable"].as_array().unwrap();
        assert_eq!(
            status.unreadable.len(),
            unreadable.len(),
            "{stage}: unreadable"
        );
        let shown = py_path(&folder);
        for ((path, why), w) in status.unreadable.iter().zip(unreadable) {
            assert_eq!(path.replace(&shown, "<FOLDER>"), w[0], "{stage}");
            assert_eq!(why, w[1].as_str().unwrap(), "{stage}");
        }
        check_rows(&values(&index.rows(), &folder), &want["rows"], stage);
    };

    index.build_with(Some(&opened));
    assert!(index.wait(LONG));
    check("built");

    let [later, rel] = [0, 1].map(|i| spec["saved_later"][i].as_str().unwrap());
    copy_fixture(rel, &folder.join(later));
    let outside = index.file_saved(&folder.parent().unwrap().join("elsewhere.xml"));
    assert_eq!(
        outside.is_none(),
        spec["outside_is_none"].as_bool().unwrap()
    );
    assert!(index.file_saved(&folder.join(later)).unwrap().wait(LONG));
    check("saved");

    index.rebuild_open(None);
    check("closed");
}

// ---- threads and races -----------------------------------------------------------------

/// A gate a thread waits at (bounded) until the test opens it; `entered` says it got there.
#[derive(Default)]
struct Gate {
    entered: Event,
    open: Event,
}

impl Gate {
    fn pass(&self) {
        self.entered.set();
        assert!(self.open.wait_timeout(LONG), "the gate was never opened");
    }
}

fn counter(index: &SearchIndex) -> Arc<AtomicUsize> {
    let count = Arc::new(AtomicUsize::new(0));
    let seen = Arc::clone(&count);
    index.add_listener(Arc::new(move || {
        seen.fetch_add(1, Ordering::SeqCst);
    }));
    count
}

fn names(rows: &Rows) -> BTreeSet<String> {
    rows.iter().map(|r| r.source_name.clone()).collect()
}

#[test]
fn two_builds_overlapping_keep_only_the_newer() {
    let facts = Hooked::new("partly");
    let temp = TempFolder::new("overlap");
    let index = index_over(&temp.0, Arc::clone(&facts), Arc::new(SystemClock));
    let gate = Arc::new(Gate::default());
    let calls = Arc::new(AtomicUsize::new(0));
    let (g, c, f) = (Arc::clone(&gate), Arc::clone(&calls), Arc::clone(&facts));
    index.register_source(
        "Calls",
        Arc::new(move || {
            let call = c.fetch_add(1, Ordering::SeqCst) + 1;
            if call == 1 {
                g.pass();
            }
            let rows = fixture_rows(
                "test/unit/xml/profile_simple.xml",
                &*f,
                &format!("call {call}"),
            );
            Ok(rows)
        }),
    );
    index.build_with(None);
    assert!(gate.entered.wait_timeout(LONG));
    assert_eq!(index.status().state, "building");
    index.build_with(None);
    // The second build ends while the first is still held in its source.
    assert!(index.wait(LONG));
    assert_eq!(names(&index.rows()), BTreeSet::from(["call 2".to_owned()]));
    gate.open.set();
    assert!(index.registry.shutdown(LONG).is_empty());
    let status = index.status();
    assert_eq!((status.state, status.done, status.total), ("ready", 1, 1));
    assert_eq!(names(&index.rows()), BTreeSet::from(["call 2".to_owned()]));
}

#[test]
fn stopping_mid_build_reads_nothing_more() {
    let facts = Hooked::new("partly");
    let temp = TempFolder::new("stop");
    let index = index_over(&temp.0, Arc::clone(&facts), Arc::new(SystemClock));
    let gate = Arc::new(Gate::default());
    let later = Arc::new(AtomicBool::new(false));
    let g = Arc::clone(&gate);
    index.register_source(
        "First",
        Arc::new(move || {
            g.pass();
            Ok(Vec::new())
        }),
    );
    let l = Arc::clone(&later);
    index.register_source(
        "Second",
        Arc::new(move || {
            l.store(true, Ordering::SeqCst);
            Ok(Vec::new())
        }),
    );
    index.build_with(None);
    assert!(gate.entered.wait_timeout(LONG));
    let running = index.registry.running();
    assert!(
        running.iter().any(|n| n.ends_with("Search index")),
        "{running:?}"
    );
    // What the program's shutdown does: the build's stop request, then the wait.
    index.stop();
    gate.open.set();
    assert!(index.registry.shutdown(LONG).is_empty());
    assert!(
        !later.load(Ordering::SeqCst),
        "a source was read after the stop"
    );
    // As the old program's `finally`: the build that was stopped reports ready.
    assert_eq!(index.status().state, "ready");
    assert!(index.wait(Duration::ZERO));
}

#[test]
fn a_held_snapshot_never_changes_and_rows_only_grow_during_a_build() {
    let facts = Hooked::new("partly");
    let temp = TempFolder::new("snapshot");
    for n in 0..3 {
        copy_fixture(
            "test/unit/xml/profile_simple.xml",
            &temp.0.join(format!("p{n}.xml")),
        );
    }
    let index = index_over(&temp.0, Arc::clone(&facts), Arc::new(SystemClock));
    index.build_with(None);
    assert!(index.wait(LONG));
    let before = index.rows();
    let held: Vec<Value> = before.iter().map(|r| r.to_value()).collect();
    assert_eq!(before.len(), 9);

    let sizes = Arc::new(Mutex::new(Vec::new()));
    let (s, reader) = (Arc::clone(&sizes), Arc::downgrade(&index));
    index.add_listener(Arc::new(move || {
        if let Some(index) = reader.upgrade() {
            lock(&s).push(index.rows().len());
        }
    }));
    let opened = load(&temp.0.join("p0.xml"));
    index.build_with(Some(&opened));
    assert!(index.wait(LONG));
    let sizes = lock(&sizes).clone();
    assert!(sizes.windows(2).all(|w| w[0] <= w[1]), "{sizes:?}");
    assert_eq!(sizes.first(), Some(&3), "the open rows first: {sizes:?}");
    assert_eq!(
        index.rows().len(),
        9,
        "p0's file rows hidden by the open ones"
    );
    let after: Vec<Value> = before.iter().map(|r| r.to_value()).collect();
    assert_eq!(held, after);
}

/// An open-profile holder that stops after handing out the profile, until opened.
struct SlowHolder {
    slot: OpenSlot,
    gate: Mutex<Option<Arc<Gate>>>,
}

impl OpenProfile for SlowHolder {
    fn with(&self, f: &mut dyn FnMut(Option<&mut ProfileModel>)) {
        self.slot.with(f);
        let gate = lock(&self.gate).take();
        if let Some(gate) = gate {
            gate.pass();
        }
    }
}

#[test]
fn an_older_open_profile_read_never_replaces_a_newer_one() {
    let facts = Hooked::new("partly");
    let temp = TempFolder::new("open-race");
    let path = temp.0.join("open.xml");
    copy_fixture("test/unit/xml/profile_simple.xml", &path);
    let mut old = load(&path);
    let key = old
        .document()
        .inputs
        .iter()
        .find(|i| !i.bindings.is_empty())
        .map(InputKey::of)
        .unwrap();
    old.set_action_name(&key, "Old").unwrap();
    let mut new = load(&path);
    new.set_action_name(&key, "New").unwrap();
    let gate = Arc::new(Gate::default());
    let holder = Arc::new(SlowHolder {
        slot: OpenSlot::new(Some(old)),
        gate: Mutex::new(Some(Arc::clone(&gate))),
    });
    let folder = temp.0.clone();
    let mut config = IndexConfig::new(move || folder.clone(), facts);
    config.registry = registry();
    config.open = Some(holder);
    let index = SearchIndex::new(config);

    // The debounced rebuild reads the old profile, then is held before it shows it.
    let slow = Arc::clone(&index);
    let handle = index
        .registry
        .start(
            "test slow rebuild",
            move || slow.rebuild_open_from_holder(),
            None,
        )
        .unwrap();
    assert!(gate.entered.wait_timeout(LONG));
    // Meanwhile the profile changed and its owner rebuilt the rows.
    index.rebuild_open(Some(&new));
    gate.open.set();
    assert!(handle.wait(LONG));
    let customs: BTreeSet<String> = index.rows().iter().map(|r| r.custom_name.clone()).collect();
    assert!(
        customs.contains("New") && !customs.contains("Old"),
        "{customs:?}"
    );
}

#[test]
fn an_older_file_read_never_replaces_a_newer_save() {
    let facts = Hooked::new("partly");
    let temp = TempFolder::new("save-race");
    let path = temp.0.join("saved.xml");
    copy_fixture("test/unit/xml/profile_simple.xml", &path);
    let index = index_over(&temp.0, Arc::clone(&facts), Arc::new(SystemClock));
    index.build_with(None);
    assert!(index.wait(LONG));
    assert_eq!(index.rows().len(), 3);

    // The first save's re-read is held half way through reading the file...
    let gate = Arc::new(Gate::default());
    let once = Arc::new(AtomicBool::new(true));
    let (g, o) = (Arc::clone(&gate), Arc::clone(&once));
    facts.set_hook(Some(Arc::new(move || {
        if o.swap(false, Ordering::SeqCst) {
            g.pass();
        }
    })));
    let first = index.file_saved(&path).unwrap();
    assert!(gate.entered.wait_timeout(LONG));
    // ...the file is saved again (no bindings now) and re-read at once.
    copy_fixture("test/golden_files/profile/empty.xml", &path);
    assert!(index.file_saved(&path).unwrap().wait(LONG));
    assert_eq!(index.rows().len(), 0);
    gate.open.set();
    assert!(first.wait(LONG));
    facts.set_hook(None);
    assert_eq!(index.rows().len(), 0, "the older read came back");
}

#[test]
fn a_source_refresh_from_before_a_build_is_dropped() {
    let facts = Hooked::new("partly");
    let temp = TempFolder::new("refresh");
    let index = index_over(&temp.0, Arc::clone(&facts), Arc::new(SystemClock));
    let calls = Arc::new(AtomicUsize::new(0));
    let gate = Arc::new(Gate::default());
    let (c, g, f) = (Arc::clone(&calls), Arc::clone(&gate), Arc::clone(&facts));
    index.register_source(
        "Calls",
        Arc::new(move || {
            let call = c.fetch_add(1, Ordering::SeqCst) + 1;
            if call == 2 {
                g.pass();
            }
            Ok(fixture_rows(
                "test/unit/xml/profile_simple.xml",
                &*f,
                &format!("call {call}"),
            ))
        }),
    );
    index.build_with(None);
    assert!(index.wait(LONG));
    // A refresh is held in the source while a new build runs to the end.
    let refresh = index.refresh_sources().unwrap();
    assert!(gate.entered.wait_timeout(LONG));
    index.build_with(None);
    // The build reads the source itself: no refresh while it runs.
    assert!(index.wait(LONG));
    assert_eq!(names(&index.rows()), BTreeSet::from(["call 3".to_owned()]));
    gate.open.set();
    assert!(refresh.wait(LONG));
    assert_eq!(names(&index.rows()), BTreeSet::from(["call 3".to_owned()]));
}

#[test]
fn wait_returns_only_after_the_last_change_notice_was_sent() {
    let facts = Hooked::new("partly");
    let temp = TempFolder::new("idle-after-notice");
    let index = index_over(&temp.0, facts, Arc::new(SystemClock));
    let test_thread = std::thread::current().id();
    let gate = Arc::new(Gate::default());
    let (g, watched) = (Arc::clone(&gate), Arc::downgrade(&index));
    // The build thread's notice that says "ready" is held inside the listener.
    index.add_listener(Arc::new(move || {
        let ready = watched
            .upgrade()
            .is_some_and(|i| i.status().state == "ready");
        if ready && std::thread::current().id() != test_thread {
            g.pass();
        }
    }));
    index.build_with(None);
    assert!(gate.entered.wait_timeout(LONG));
    // Old code set idle before this notice: wait() returned while the listener still ran.
    assert!(!index.wait(Duration::from_millis(100)));
    gate.open.set();
    assert!(index.wait(LONG));
}

#[test]
fn refresh_reads_the_sources_again_and_not_while_building() {
    let facts = Hooked::new("partly");
    let temp = TempFolder::new("refresh2");
    let index = index_over(&temp.0, Arc::clone(&facts), Arc::new(SystemClock));
    let gate = Arc::new(Gate::default());
    let calls = Arc::new(AtomicUsize::new(0));
    let (c, g, f) = (Arc::clone(&calls), Arc::clone(&gate), Arc::clone(&facts));
    index.register_source(
        "Calls",
        Arc::new(move || {
            let call = c.fetch_add(1, Ordering::SeqCst) + 1;
            if call == 1 {
                g.pass();
            }
            Ok(fixture_rows(
                "test/unit/xml/profile_simple.xml",
                &*f,
                &format!("call {call}"),
            ))
        }),
    );
    index.build_with(None);
    assert!(gate.entered.wait_timeout(LONG));
    assert!(index.refresh_sources().is_none());
    gate.open.set();
    assert!(index.wait(LONG));
    assert!(index.refresh_sources().unwrap().wait(LONG));
    assert_eq!(names(&index.rows()), BTreeSet::from(["call 2".to_owned()]));
}

#[test]
fn the_open_profile_follows_notices_after_the_last_one() {
    let facts = Hooked::new("partly");
    let temp = TempFolder::new("follow");
    let path = temp.0.join("open.xml");
    copy_fixture("test/unit/xml/profile_simple.xml", &path);
    let clock = VirtualClock::new(SystemTime::UNIX_EPOCH, Duration::ZERO);
    let holder = Arc::new(OpenSlot::new(Some(load(&path))));
    let folder = temp.0.clone();
    let mut config = IndexConfig::new(move || folder.clone(), facts);
    config.registry = registry();
    config.clock = Arc::new(clock.clone());
    config.open = Some(Arc::clone(&holder) as Arc<dyn OpenProfile>);
    let index = SearchIndex::new(config);
    index.build();
    assert!(index.wait(LONG));
    let count = counter(&index);
    let key = lock(&holder.profile)
        .as_ref()
        .unwrap()
        .document()
        .inputs
        .iter()
        .find(|i| !i.bindings.is_empty())
        .map(InputKey::of)
        .unwrap();
    lock(&holder.profile)
        .as_mut()
        .unwrap()
        .set_action_name(&key, "Renamed")
        .unwrap();
    for _ in 0..3 {
        index.profile_notice();
        clock.step(Duration::from_millis(100));
    }
    // 300 ms after the last notice, not the first.
    assert_eq!(clock.step(Duration::from_millis(199)).fired, 0);
    assert_eq!(count.load(Ordering::SeqCst), 0);
    assert_eq!(clock.step(Duration::from_millis(1)).fired, 1);
    assert_eq!(count.load(Ordering::SeqCst), 1);
    assert!(index.rows().iter().any(|r| r.custom_name == "Renamed"));
    assert_eq!(clock.timers(), 0);
}

/// `settle_open` rebuilds a waiting follow at once: a read right after a notice (`health.list`
/// after `profile.load`) sees the new profile, not the one before. Fails on the old code: there
/// was no way to read before the 300 ms, so the open rows were the old profile's.
#[test]
fn settling_the_open_profile_does_not_wait_for_the_delay() {
    let facts = Hooked::new("partly");
    let temp = TempFolder::new("settle");
    let path = temp.0.join("open.xml");
    copy_fixture("test/unit/xml/profile_simple.xml", &path);
    let clock = VirtualClock::new(SystemTime::UNIX_EPOCH, Duration::ZERO);
    let holder = Arc::new(OpenSlot::new(Some(load(&path))));
    let folder = temp.0.clone();
    let mut config = IndexConfig::new(move || folder.clone(), facts);
    config.registry = registry();
    config.clock = Arc::new(clock.clone());
    config.open = Some(Arc::clone(&holder) as Arc<dyn OpenProfile>);
    let index = SearchIndex::new(config);
    index.build();
    assert!(index.wait(LONG));
    let key = lock(&holder.profile)
        .as_ref()
        .unwrap()
        .document()
        .inputs
        .iter()
        .find(|i| !i.bindings.is_empty())
        .map(InputKey::of)
        .unwrap();
    lock(&holder.profile)
        .as_mut()
        .unwrap()
        .set_action_name(&key, "Renamed")
        .unwrap();
    index.profile_notice();
    assert!(!index.rows().iter().any(|r| r.custom_name == "Renamed"));
    index.settle_open();
    assert!(index.rows().iter().any(|r| r.custom_name == "Renamed"));
    assert_eq!(clock.timers(), 0);
}

#[test]
fn progress_is_announced_at_most_every_quarter_second() {
    for (step, want) in [(Duration::ZERO, 2), (Duration::from_millis(300), 5)] {
        let facts = Hooked::new("partly");
        let temp = TempFolder::new("progress");
        for n in 0..3 {
            copy_fixture(
                "test/unit/xml/profile_simple.xml",
                &temp.0.join(format!("p{n}.xml")),
            );
        }
        let clock = VirtualClock::new(SystemTime::UNIX_EPOCH, Duration::ZERO);
        let index = index_over(&temp.0, Arc::clone(&facts), Arc::new(clock.clone()));
        let count = counter(&index);
        // Each file read takes `step` of the fake clock.
        let stepper = clock.clone();
        facts.set_hook(Some(Arc::new(move || {
            stepper.step(step);
        })));
        index.build_with(None);
        assert!(index.wait(LONG));
        assert!(index.registry.shutdown(LONG).is_empty());
        // The open rows, then one per file read after 250 ms, then the end.
        assert_eq!(count.load(Ordering::SeqCst), want, "step {step:?}");
    }
}

#[test]
fn listeners_and_the_change_callback() {
    let facts = Hooked::new("partly");
    let temp = TempFolder::new("listeners");
    let index = index_over(&temp.0, facts, Arc::new(SystemClock));
    let count = Arc::new(AtomicUsize::new(0));
    let c = Arc::clone(&count);
    let callback: Callback = Arc::new(move || {
        c.fetch_add(1, Ordering::SeqCst);
    });
    index.set_on_change(Some(Arc::clone(&callback)));
    index.add_listener(Arc::clone(&callback));
    index.add_listener(Arc::clone(&callback));
    index.add_listener(Arc::new(|| panic!("a listener's own error")));
    index.rebuild_open(None);
    assert_eq!(
        count.load(Ordering::SeqCst),
        2,
        "on_change and one listener"
    );
    index.remove_listener(&callback);
    let other: Callback = Arc::new(|| {});
    index.clear_on_change(&other);
    index.rebuild_open(None);
    assert_eq!(count.load(Ordering::SeqCst), 3);
    index.clear_on_change(&callback);
    index.rebuild_open(None);
    assert_eq!(count.load(Ordering::SeqCst), 3);
}

#[test]
fn a_missing_saved_file_drops_its_rows_and_problem() {
    let facts = Hooked::new("partly");
    let temp = TempFolder::new("missing");
    let path = temp.0.join("gone.xml");
    fs::write(&path, "<profile version=").unwrap();
    let index = index_over(&temp.0, facts, Arc::new(SystemClock));
    index.build_with(None);
    assert!(index.wait(LONG));
    assert_eq!(index.status().unreadable.len(), 1);
    fs::remove_file(&path).unwrap();
    assert!(index.file_saved(&path).unwrap().wait(LONG));
    assert!(index.status().unreadable.is_empty());
    // A second build after a re-read lists a problem once.
    fs::write(&path, "<profile version=").unwrap();
    assert!(index.file_saved(&path).unwrap().wait(LONG));
    index.build_with(None);
    assert!(index.wait(LONG));
    assert_eq!(index.status().unreadable.len(), 1);
}

#[test]
fn the_program_index_is_made_and_built_once() {
    forget_default();
    let facts = Hooked::new("partly");
    let temp = TempFolder::new("default");
    copy_fixture("test/unit/xml/profile_simple.xml", &temp.0.join("a.xml"));
    let made = Arc::new(AtomicUsize::new(0));
    let make = || {
        made.fetch_add(1, Ordering::SeqCst);
        index_over(&temp.0, Arc::clone(&facts), Arc::new(SystemClock))
    };
    let index = default_index(make);
    let again = default_index(|| unreachable!("made twice"));
    assert!(Arc::ptr_eq(&index, &again));
    assert_eq!(made.load(Ordering::SeqCst), 1);
    assert!(index.wait(LONG));
    assert_eq!(index.rows().len(), 3);
    copy_fixture("test/golden_files/profile/empty.xml", &temp.0.join("a.xml"));
    note_saved(&temp.0.join("a.xml"));
    assert!(index.registry.shutdown(LONG).is_empty());
    assert_eq!(index.rows().len(), 0);
    forget_default();
}

#[test]
fn unreadable_saved_setups_say_why_as_python_does() {
    use base64::Engine;
    let all = expected();
    let packs = &all["packs"];
    for (name, case) in packs["cases"].as_object().unwrap() {
        let data = base64::engine::general_purpose::STANDARD
            .decode(case["zip"].as_str().unwrap())
            .unwrap();
        let got = match pack_wires(&data) {
            Ok(wires) => serde_json::json!({ "wires": wires }),
            Err(why) => Value::String(why),
        };
        assert_eq!(got, case["result"], "{name}");
    }
    let temp = TempFolder::new("pack");
    let gone = temp.0.join("gone.gmap");
    let shown = py_path(&gone);
    let error = fs::read(&gone).unwrap_err();
    let quoted = crate::py_repr::str_repr(&shown);
    assert_eq!(
        missing_pack_text(&error, &shown).replace(&quoted[1..quoted.len() - 1], "<PATH>"),
        packs["missing"].as_str().unwrap()
    );
}

#[test]
fn paths_read_as_python_writes_them() {
    assert_eq!(py_path(Path::new("C:/A//b/./c/")), "C:\\A\\b\\c");
    assert_eq!(py_path(Path::new("C:\\")), "C:\\");
    assert_eq!(py_path(Path::new("\\\\srv\\share\\x")), "\\\\srv\\share\\x");
    assert_eq!(py_path(Path::new("a/../b")), "a\\..\\b");
    assert_eq!(stem("C:\\x\\My.Profile.xml"), "My.Profile");
    assert_eq!(stem(".xml"), ".xml");
    assert!(is_inside("C:/P/sub/a.xml", "c:\\p"));
    assert!(is_inside("C:/P/a.xml", "C:/P/"));
    assert!(!is_inside("C:/Pa/a.xml", "C:/P"));
    assert!(!is_inside("C:/a.xml", ""));
    assert_eq!(plain("\u{26a0} vJoy 1; \u{26a0}x"), "vJoy 1; x");
}

/// 43: a profile copied into the folder while the program runs is found when a window
/// opens (`refresh_sources`), a file taken out goes, and a file left alone is not read again.
/// On the old code `refresh_sources` read only the sources, so the copied file stayed unseen.
#[test]
fn a_window_opening_finds_profiles_copied_into_the_folder() {
    let facts = Hooked::new("partly");
    let temp = TempFolder::new("copied-in");
    let first = temp.0.join("first.xml");
    copy_fixture("test/unit/xml/profile_simple.xml", &first);
    let index = index_over(&temp.0, Arc::clone(&facts), Arc::new(SystemClock));
    index.build_with(None);
    assert!(index.wait(LONG));
    assert_eq!(index.rows().len(), 3);

    // Copied in while the program runs: found by the next refresh.
    let copied = temp.0.join("sub").join("copied.xml");
    copy_fixture("test/unit/xml/profile_simple.xml", &copied);
    assert!(index.refresh_sources().unwrap().wait(LONG));
    assert_eq!(index.rows().len(), 6, "the copied profile was not found");

    // Nothing changed: the files are not read again (no device name is asked for).
    let asked = Arc::new(AtomicBool::new(false));
    let seen = Arc::clone(&asked);
    facts.set_hook(Some(Arc::new(move || seen.store(true, Ordering::SeqCst))));
    assert!(index.refresh_sources().unwrap().wait(LONG));
    facts.set_hook(None);
    assert!(
        !asked.load(Ordering::SeqCst),
        "an unchanged folder was read again"
    );
    assert_eq!(index.rows().len(), 6);

    // Taken out again: its rows go.
    fs::remove_file(&copied).unwrap();
    assert!(index.refresh_sources().unwrap().wait(LONG));
    assert_eq!(index.rows().len(), 3);
}

/// An open Search window becoming active again (`refresh_files`): a profile copied in
/// meanwhile is found; with nothing new the listeners are not told, so the window keeps its
/// list and the picked result. The old window did not look at all.
#[test]
fn a_window_becoming_active_finds_copied_profiles_and_else_stays_quiet() {
    let facts = Hooked::new("partly");
    let temp = TempFolder::new("active-again");
    copy_fixture(
        "test/unit/xml/profile_simple.xml",
        &temp.0.join("first.xml"),
    );
    let index = index_over(&temp.0, facts, Arc::new(SystemClock));
    index.build_with(None);
    assert!(index.wait(LONG));
    let told = Arc::new(AtomicUsize::new(0));
    let count = Arc::clone(&told);
    index.add_listener(Arc::new(move || {
        count.fetch_add(1, Ordering::SeqCst);
    }));

    assert!(index.refresh_files().unwrap().wait(LONG));
    assert_eq!(told.load(Ordering::SeqCst), 0, "told with nothing new");

    copy_fixture(
        "test/unit/xml/profile_simple.xml",
        &temp.0.join("copied.xml"),
    );
    assert!(index.refresh_files().unwrap().wait(LONG));
    assert_eq!(index.rows().len(), 6);
    assert_eq!(told.load(Ordering::SeqCst), 1);
}

// ---- the plugin link, the stick's ids and the file's time on each row (15 S24) -------------

const STICK: &str = "11111111-2222-3333-4444-555555555555";
const OTHER: &str = "66666666-7777-8888-9999-000000000000";

fn link_property(value: &str) -> String {
    format!(" plugin-command=\"{value}\"")
}

/// One start bound to a button, with `link` as its `plugin-command` attribute when given, and
/// one Map to Keyboard (Left Control) or Map to vJoy (vJoy 1 button 7) after it.
fn bound(
    id: &str,
    device: &str,
    button: u32,
    mode: &str,
    link: &str,
    vjoy: bool,
) -> (String, String) {
    let child = format!("{id}-child");
    let input = format!(
        "<input><device-id>{device}</device-id><input-type>button</input-type><mode>{mode}</mode>\
<input-id>{button}</input-id><binding id=\"{id}\"{link}><behavior>button</behavior>\
<connect id=\"{id}-link\" to=\"{child}\"/></binding></input>"
    );
    let output = if vjoy {
        format!(
            "<action id=\"{child}\" type=\"map-to-vjoy\">\
<property type=\"int\"><name>vjoy-device-id</name><value>1</value></property>\
<property type=\"input-type\"><name>vjoy-input-type</name><value>button</value></property>\
<property type=\"int\"><name>vjoy-input-id</name><value>7</value></property></action>"
        )
    } else {
        format!(
            "<action id=\"{child}\" type=\"map-to-keyboard\"><input>\
<property type=\"int\"><name>scan-code</name><value>29</value></property>\
<property type=\"bool\"><name>is-extended</name><value>False</value></property></input></action>"
        )
    };
    (input, output)
}

fn profile_text(parts: &[(String, String)]) -> String {
    let inputs: String = parts.iter().map(|p| p.0.as_str()).collect();
    let library: String = parts.iter().map(|p| p.1.as_str()).collect();
    format!(
        "<profile version=\"17\"><inputs>{inputs}</inputs>\
<settings><startup-mode>Default</startup-mode><macro-default-delay>0.05</macro-default-delay></settings><library>{library}</library>\
<modes><mode>Default</mode><mode parent=\"Default\">Combat</mode></modes><devices/></profile>"
    )
}

/// Three bindings: stick button 5 in Default linked to a command and sending vJoy, stick
/// button 6 with no link sending a key, other stick's button 5 with a value that is no link.
fn linked_profile() -> String {
    profile_text(&[
        bound(
            "aaaaaaaa-aaaa-aaaa-aaaa-aaaaaaaaaaaa",
            STICK,
            5,
            "Default",
            &link_property("elite-dangerous:HeatSink"),
            true,
        ),
        bound(
            "bbbbbbbb-bbbb-bbbb-bbbb-bbbbbbbbbbbb",
            STICK,
            6,
            "Default",
            "",
            false,
        ),
        bound(
            "cccccccc-cccc-cccc-cccc-cccccccccccc",
            OTHER,
            5,
            "Default",
            &link_property("not a link"),
            false,
        ),
    ])
}

fn rows_of(text: &str, facts: &dyn UsageFacts) -> Vec<SearchRow> {
    let profile = crate::profile_xml::read(text).unwrap();
    profile_rows(&profile, facts, "profile", "linked", "linked.xml", "")
}

fn is_button(row: &SearchRow, id: i64) -> bool {
    row.input_id == IdKey::Num(id) && row.role == "sends-output"
}

#[test]
fn a_row_carries_its_bindings_plugin_link() {
    let facts = Hooked::new("partly");
    let rows = rows_of(&linked_profile(), &*facts);
    let own = |button: i64, mode: &str, device: &str| {
        rows.iter()
            .find(|r| {
                is_button(r, button)
                    && r.mode == mode
                    && guid_key(&r.device_guid) == guid_key(device)
            })
            .unwrap_or_else(|| panic!("no row for button {button} in {mode}"))
    };
    let linked = own(5, "Default", STICK);
    assert_eq!(
        linked.link,
        Some(Link {
            plugin: "elite-dangerous".to_owned(),
            command: "HeatSink".to_owned()
        })
    );
    assert_eq!(own(6, "Default", STICK).link, None, "no property, no link");
    assert_eq!(
        own(5, "Default", OTHER).link,
        None,
        "a value that is no plugin:command is no link"
    );
    // The same binding seen from the child mode that inherits it keeps the link.
    let inherited = own(5, "Combat", STICK);
    assert_eq!(inherited.inherited_from, "Default");
    assert_eq!(inherited.link, linked.link);
    // The old program has no such field: the golden JSON form is unchanged.
    let value = linked.to_value();
    for name in ["link", "vid_pid", "stamp_ms"] {
        assert!(value.get(name).is_none(), "{name} is not in to_value");
    }
}

#[test]
fn a_row_carries_the_sticks_vendor_and_product_id_when_the_program_knew_them() {
    let facts = Hooked::new("partly");
    facts.set_ids(STICK, (0x231D, 0x0200));
    let rows = rows_of(&linked_profile(), &*facts);
    let stick: Vec<_> = rows
        .iter()
        .filter(|r| guid_key(&r.device_guid) == guid_key(STICK))
        .collect();
    assert!(!stick.is_empty());
    assert!(stick.iter().all(|r| r.vid_pid == Some((0x231D, 0x0200))));
    let other: Vec<_> = rows
        .iter()
        .filter(|r| guid_key(&r.device_guid) == guid_key(OTHER))
        .collect();
    assert!(!other.is_empty());
    assert!(
        other.iter().all(|r| r.vid_pid.is_none()),
        "unknown stays None"
    );
}

#[test]
fn rows_from_a_file_carry_its_modified_time_and_the_open_profile_none() {
    let facts = Hooked::new("partly");
    let temp = TempFolder::new("stamp");
    let file = temp.0.join("linked.xml");
    fs::write(&file, linked_profile()).unwrap();
    let modified = fs::metadata(&file)
        .unwrap()
        .modified()
        .unwrap()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_millis() as u64;
    let index = index_over(&temp.0, facts, Arc::new(SystemClock));
    index.build_with(None);
    assert!(index.wait(LONG));
    let rows = index.rows();
    assert!(!rows.is_empty());
    assert!(
        rows.iter().all(|r| r.stamp_ms == Some(modified)),
        "{rows:?}"
    );
    assert!(
        rows.iter().any(|r| r.link.is_some()),
        "the file's rows carry the link too"
    );

    // An open profile that was never saved has no file, so no time.
    let unsaved = ProfileModel::load(&linked_profile(), None, &LoadContext::default()).unwrap();
    index.rebuild_open(Some(&unsaved));
    let open: Vec<_> = index
        .rows()
        .iter()
        .filter(|r| r.source == "open")
        .cloned()
        .collect();
    assert!(!open.is_empty());
    assert!(open.iter().all(|r| r.stamp_ms.is_none()));
    assert!(open.iter().any(|r| r.link.is_some()));
}

// ---- the neutral facts for a plugin's recommendations (control_facts) -----------------------

use super::control_facts::{control_facts, parse_vid_pid, vid_pid_text};

fn arc_rows(rows: Vec<SearchRow>) -> Vec<Arc<SearchRow>> {
    rows.into_iter().map(Arc::new).collect()
}

fn with_stamp(rows: Vec<SearchRow>, source: &str, name: &str, stamp: u64) -> Vec<SearchRow> {
    rows.into_iter()
        .map(|mut r| {
            r.source = source.to_owned();
            r.source_name = name.to_owned();
            r.stamp_ms = Some(stamp);
            r
        })
        .collect()
}

#[test]
fn vendor_and_product_ids_read_as_eight_hex_digits_vendor_first() {
    assert_eq!(parse_vid_pid("231D0200"), Some((0x231D, 0x0200)));
    assert_eq!(parse_vid_pid(" 231d:0200 "), Some((0x231D, 0x0200)));
    assert_eq!(parse_vid_pid("231D/0200"), Some((0x231D, 0x0200)));
    for bad in ["", "231D", "231D02001", "23GD0200"] {
        assert_eq!(parse_vid_pid(bad), None, "{bad:?}");
    }
    assert_eq!(vid_pid_text((0x44F, 0x402)), "044F0402");
}

#[test]
fn facts_group_a_sticks_controls_by_what_they_send_where_and_how_recently() {
    let facts = Hooked::new("partly");
    facts.set_ids(STICK, (0x231D, 0x0200));
    // The same linked profile found in two places, the second newer, plus a configuration
    // of the stick that is plugged in by now but was indexed when it was not.
    let mut rows = with_stamp(
        rows_of(&linked_profile(), &*facts),
        "profile",
        "Combat",
        1_000,
    );
    rows.extend(with_stamp(
        rows_of(&linked_profile(), &*facts),
        "profile",
        "Mining",
        5_000,
    ));
    let late = Hooked::new("partly");
    let mut config = with_stamp(
        rows_of(&linked_profile(), &*late),
        "library",
        "Stick configuration",
        3_000,
    );
    assert!(config.iter().all(|r| r.vid_pid.is_none()));
    config.retain(|r| guid_key(&r.device_guid) == guid_key(STICK));
    rows.extend(config);
    let rows = arc_rows(rows);

    let plugged = |guid: &str| (guid_key(guid) == guid_key(STICK)).then_some((0x231D, 0x0200));
    let got = control_facts(&rows, (0x231D, 0x0200), &plugged, &[]);
    assert_eq!(got["ok"], true);
    assert_eq!(got["vidPid"], "231D0200");

    let controls = got["controls"].as_array().unwrap();
    // Only the stick's own two buttons (5 and 6); the other device is not this model.
    let ids: Vec<(String, i64)> = controls
        .iter()
        .map(|c| {
            (
                c["control"]["kind"].as_str().unwrap().to_owned(),
                c["control"]["id"].as_i64().unwrap(),
            )
        })
        .collect();
    assert_eq!(
        ids,
        vec![("button".to_owned(), 5), ("button".to_owned(), 6)]
    );

    let five = &controls[0];
    assert_eq!(five["count"], 3);
    assert_eq!(five["newest"], 5_000);
    let uses = five["uses"].as_array().unwrap();
    let names: Vec<&str> = uses
        .iter()
        .map(|u| u["sourceName"].as_str().unwrap())
        .collect();
    assert_eq!(
        names,
        ["Mining", "Stick configuration", "Combat"],
        "newest first"
    );
    assert_eq!(uses[0]["link"], "elite-dangerous:HeatSink");
    assert_eq!(uses[0]["mode"], "Default");
    assert_eq!(uses[0]["stamp"], 5_000);
    assert_eq!(
        uses[0]["outputs"],
        serde_json::json!([{"type": "vjoy", "vjoy": 1, "kind": "button", "id": 7}])
    );

    let six = controls[1]["uses"].as_array().unwrap();
    assert_eq!(six[0]["link"], Value::Null);
    assert_eq!(
        six[0]["outputs"],
        serde_json::json!([{"type": "key", "scan": 29, "extended": false}])
    );
}

#[test]
fn facts_leave_out_other_models_inherited_copies_and_controls_that_send_nothing() {
    let facts = Hooked::new("partly");
    facts.set_ids(STICK, (0x231D, 0x0200));
    facts.set_ids(OTHER, (0x044F, 0x0402));
    let rows = arc_rows(rows_of(&linked_profile(), &*facts));
    let nobody = |_: &str| None;

    let other = control_facts(&rows, (0x044F, 0x0402), &nobody, &[]);
    let controls = other["controls"].as_array().unwrap();
    assert_eq!(controls.len(), 1, "{other}");
    assert_eq!(controls[0]["count"], 1);

    let stick = control_facts(&rows, (0x231D, 0x0200), &nobody, &[]);
    let seen: i64 = stick["controls"]
        .as_array()
        .unwrap()
        .iter()
        .map(|c| c["count"].as_i64().unwrap())
        .sum();
    // Button 5 and 6 once each: the Combat mode's inherited copy of button 5 isn't counted.
    assert_eq!(seen, 2);

    let nobody_here = control_facts(&rows, (0x1234, 0xBEAD), &nobody, &[]);
    assert_eq!(nobody_here["controls"], serde_json::json!([]));
}

#[test]
fn a_guid_the_caller_knows_is_the_model_is_enough_when_no_ids_were_known() {
    let facts = Hooked::new("partly");
    let rows = arc_rows(rows_of(&linked_profile(), &*facts));
    let nobody = |_: &str| None;
    let none = control_facts(&rows, (0x231D, 0x0200), &nobody, &[]);
    assert_eq!(none["controls"], serde_json::json!([]));
    let known = control_facts(&rows, (0x231D, 0x0200), &nobody, &[STICK.to_owned()]);
    assert_eq!(known["controls"].as_array().unwrap().len(), 2);
}

/// 16 S4, S27, 06 S200: Search's rows of a looped file finish and hold each box once, and each
/// row's binding text names the leaves once. Fails on the old code: the walks had no seen-set (and
/// read the old layout, so the rows were empty).
#[test]
fn a_looped_file_gives_one_row_per_box() {
    let text = format!(
        "<profile version=\"17\"><inputs><input><device-id>{STICK}</device-id>\
<input-type>button</input-type><mode>Default</mode><input-id>5</input-id>\
<binding id=\"s\"><behavior>button</behavior><connect id=\"k1\" to=\"t\"/></binding></input></inputs>\
<settings><startup-mode>Default</startup-mode></settings><library>\
<action id=\"t\" type=\"tempo\"><connect id=\"k2\" point=\"short\" to=\"d\"/><connect id=\"k3\" point=\"long\" to=\"d\"/></action>\
<action id=\"d\" type=\"smart-toggle\"><connect id=\"k4\" point=\"out\" to=\"t\"/><connect id=\"k5\" point=\"out\" to=\"m\"/></action>\
<action id=\"m\" type=\"map-to-keyboard\"/></library>\
<modes><mode>Default</mode></modes><devices/></profile>"
    );
    let facts = Hooked::new("partly");
    let rows = rows_of(&text, &*facts);
    let tags: Vec<&str> = rows.iter().map(|r| r.action_tag.as_str()).collect();
    assert_eq!(tags, ["tempo", "smart-toggle", "map-to-keyboard"]);
    assert!(rows.iter().all(|r| r.binding_index == 0));
}
