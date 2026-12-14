// SPDX-License-Identifier: GPL-3.0-only

//! Fakes the J2 backend tests share (W1A and W1B, one copy): a settings owner over a map, a
//! main thread that is the test's own thread, a recording History, an open profile, a search
//! index over a few rows, and an ordered event log.

use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::{self, ThreadId};
use std::time::Duration;

use gremlin_core::binding_edit::{EditEnv, InputId};
use gremlin_core::config::{PropertyType, Value};
use gremlin_core::error::{ErrorText, GremlinError, Result};
use gremlin_core::event::InputType;
use gremlin_core::health::Facts;
use gremlin_core::history::Entry;
use gremlin_core::modules::{Claim, Kind};
use gremlin_core::notices::hub::Hub;
use gremlin_core::notices::MainThread;
use gremlin_core::owners::{ConfigOwner, FileOwner, HistoryOwner};
use gremlin_core::profile_model::{LoadContext, ProfileModel};
use gremlin_core::search_index::{profile_rows, IndexConfig, SearchIndex, SearchRow};
use gremlin_core::sync::lock;
use gremlin_core::threads::Registry;
use gremlin_core::usages::UsageFacts;
use gremlin_core::wiring::LogicalDevice;

use crate::backends::binding_edits::EditHost;

pub type Key = (String, String, String);

/// A settings owner over a map; only registered keys can be set, as `Configuration.set`.
#[derive(Default)]
pub struct FakeConfig {
    pub data: Mutex<BTreeMap<Key, (PropertyType, Value)>>,
    /// Every successful `set`, in order.
    pub sets: Mutex<Vec<(Key, Value)>>,
    /// When set, every `set` is refused (a settings file that cannot be written).
    pub refuse: AtomicBool,
}

pub fn key(s: &str, g: &str, n: &str) -> Key {
    (s.to_owned(), g.to_owned(), n.to_owned())
}

impl FakeConfig {
    pub fn with(entries: &[((&str, &str, &str), PropertyType, Value)]) -> Arc<Self> {
        let config = Self::default();
        for ((s, g, n), data_type, value) in entries {
            lock(&config.data).insert(key(s, g, n), (*data_type, value.clone()));
        }
        Arc::new(config)
    }

    pub fn get(&self, s: &str, g: &str, n: &str) -> Option<Value> {
        lock(&self.data).get(&key(s, g, n)).map(|e| e.1.clone())
    }

    pub fn set_count(&self) -> usize {
        lock(&self.sets).len()
    }
}

impl FileOwner for FakeConfig {
    fn owner_name(&self) -> &'static str {
        "config"
    }
    fn owned_paths(&self) -> Vec<PathBuf> {
        Vec::new()
    }
    fn flush(&self) {}
}

impl ConfigOwner for FakeConfig {
    fn value(&self, s: &str, g: &str, n: &str) -> Result<Value> {
        self.get(s, g, n).ok_or_else(|| {
            // UNLOGGED: Python's config raises a KeyError for a missing key, not a GremlinError.
            GremlinError::Gremlin(ErrorText::unlogged(format!(
                "No parameter with key ('{s}', '{g}', '{n}') exists."
            )))
        })
    }

    fn set(&self, s: &str, g: &str, n: &str, value: Value) -> Result<()> {
        if self.refuse.load(Ordering::SeqCst) {
            // UNLOGGED: the fake's refusal has no Python GremlinError behind it.
            return Err(GremlinError::Gremlin(ErrorText::unlogged("refused")));
        }
        let mut data = lock(&self.data);
        let Some(entry) = data.get_mut(&key(s, g, n)) else {
            // UNLOGGED: Python's config raises a KeyError for a missing key, not a GremlinError.
            return Err(GremlinError::Gremlin(ErrorText::unlogged(format!(
                "No parameter with key ('{s}', '{g}', '{n}') exists."
            ))));
        };
        entry.1 = value.clone();
        lock(&self.sets).push((key(s, g, n), value));
        Ok(())
    }

    fn exists(&self, s: &str, g: &str, n: &str) -> bool {
        lock(&self.data).contains_key(&key(s, g, n))
    }

    fn sections(&self) -> Vec<String> {
        let mut names: Vec<String> = lock(&self.data).keys().map(|k| k.0.clone()).collect();
        names.dedup();
        names
    }

    fn groups(&self, s: &str) -> Vec<String> {
        let mut names: Vec<String> = lock(&self.data)
            .keys()
            .filter(|k| k.0 == s)
            .map(|k| k.1.clone())
            .collect();
        names.dedup();
        names
    }

    fn entries(&self, s: &str, g: &str) -> Vec<String> {
        lock(&self.data)
            .keys()
            .filter(|k| k.0 == s && k.1 == g)
            .map(|k| k.2.clone())
            .collect()
    }

    fn description(&self, _s: &str, _g: &str, _n: &str) -> Result<String> {
        Ok(String::new())
    }

    fn properties(&self, _s: &str, _g: &str, _n: &str) -> Result<gremlin_core::owners::Doc> {
        Ok(gremlin_core::owners::Doc::new())
    }

    fn data_type(&self, s: &str, g: &str, n: &str) -> Result<PropertyType> {
        lock(&self.data)
            .get(&key(s, g, n))
            .map(|e| e.0)
            // UNLOGGED: a missing key is a KeyError in Python's config, not a GremlinError.
            .ok_or_else(|| GremlinError::Gremlin(ErrorText::unlogged("no such key")))
    }
}

/// The main thread of a test: the test's own thread; posted jobs run when asked.
pub struct TestMain {
    main: ThreadId,
    jobs: Mutex<Vec<Box<dyn FnOnce() + Send>>>,
}

impl TestMain {
    pub fn new() -> Arc<Self> {
        Arc::new(Self {
            main: thread::current().id(),
            jobs: Mutex::new(Vec::new()),
        })
    }

    /// Runs the queued jobs in order, as the Qt event loop does; how many ran.
    pub fn run_pending(&self) -> usize {
        let mut ran = 0;
        loop {
            let jobs: Vec<_> = std::mem::take(&mut *lock(&self.jobs));
            if jobs.is_empty() {
                return ran;
            }
            for job in jobs {
                job();
                ran += 1;
            }
        }
    }
}

impl MainThread for TestMain {
    fn is_main(&self) -> bool {
        thread::current().id() == self.main
    }
    fn post(&self, job: Box<dyn FnOnce() + Send>) {
        lock(&self.jobs).push(job);
    }
}

/// A real hub over a test main thread.
pub fn hub() -> (Arc<Hub>, Arc<TestMain>) {
    let main = TestMain::new();
    (Arc::new(Hub::new(main.clone())), main)
}

/// An ordered list of what happened, shared by the fakes of one test.
#[derive(Clone, Default)]
pub struct Events(Arc<Mutex<Vec<String>>>);

impl Events {
    pub fn push(&self, text: impl Into<String>) {
        lock(&self.0).push(text.into());
    }

    pub fn all(&self) -> Vec<String> {
        lock(&self.0).clone()
    }
}

/// A History that records `begin_group` / `end_group` in an [`Events`] list.
pub struct FakeHistory {
    pub events: Events,
}

impl FileOwner for FakeHistory {
    fn owner_name(&self) -> &'static str {
        "history"
    }
    fn owned_paths(&self) -> Vec<PathBuf> {
        Vec::new()
    }
    fn flush(&self) {}
}

impl HistoryOwner for FakeHistory {
    fn entries(&self, _area: Option<&str>) -> Vec<Entry> {
        Vec::new()
    }
    fn summary(&self) -> (u64, u64) {
        (0, 0)
    }
    fn clear_all(&self) -> (bool, String, u64, u64) {
        (true, String::new(), 0, 0)
    }
    fn begin_group(&self, title: &str, area: &str, _extra: Option<Entry>) -> String {
        self.events.push(format!("begin {title} ({area})"));
        "token".to_owned()
    }
    fn end_group(&self, token: &str) {
        self.events.push(format!("end {token}"));
    }
    fn add_written_listener(&self, _listener: Box<dyn Fn() + Send>) {}
    fn add_cleared_listener(&self, _listener: Box<dyn Fn() + Send>) {}
    fn close(&self) {}
}

// ---- a program state with nothing in it, an index over a few rows, an open profile ----------

/// The fixture profile: one button input in the Default mode (`test/unit/xml/profile_simple.xml`).
pub const PROFILE_XML: &str = include_str!("../../../../../test/unit/xml/profile_simple.xml");

/// The program's facts with nothing plugged in unless told, counting how often each device
/// is asked about.
pub struct QuietFacts {
    pub plugged: AtomicBool,
    pub asked: AtomicUsize,
    /// Runs on each plugged-in question: where a test makes something happen while the rules
    /// are being worked out (a race made to happen without threads).
    pub hook: Mutex<Option<Arc<dyn Fn() + Send + Sync>>>,
}

impl QuietFacts {
    pub fn new(plugged: bool) -> Arc<Self> {
        Arc::new(Self {
            plugged: AtomicBool::new(plugged),
            asked: AtomicUsize::new(0),
            hook: Mutex::new(None),
        })
    }
}

impl Facts for QuietFacts {
    fn plugged(&self, _guid: &str, _name: &str) -> bool {
        self.asked.fetch_add(1, Ordering::SeqCst);
        let hook = lock(&self.hook).clone();
        if let Some(hook) = hook {
            hook();
        }
        self.plugged.load(Ordering::SeqCst)
    }
    fn device_name(&self, _guid: &str, _held: &str) -> String {
        "Test Stick".to_owned()
    }
    fn vjoy_off(&self, _vjoy_id: u32) -> bool {
        false
    }
    fn vjoy_claim(&self, _vjoy_id: u32) -> Claim {
        Claim::default()
    }
    fn vjoy_driver_ids(&self, _vjoy_id: u32, _kind: Kind) -> BTreeSet<u32> {
        BTreeSet::new()
    }
    fn xbox_pad_count(&self) -> u32 {
        1
    }
    fn xbox_pad_label(&self, _pad: u32) -> String {
        "Xbox 360 Controller".to_owned()
    }
    fn xbox_available(&self) -> bool {
        true
    }
    fn osc_target_ids(&self) -> Vec<String> {
        Vec::new()
    }
    fn osc_output_enabled(&self) -> bool {
        true
    }
    fn osc_input(&self, _uid: &str) -> Option<(InputType, i64)> {
        None
    }
    fn file_accessible(&self, _path: &str) -> bool {
        true
    }
    fn logical(&self) -> LogicalDevice {
        LogicalDevice::default()
    }
    fn key_name(&self, _scan_code: u32, _extended: bool) -> String {
        String::new()
    }
}

impl UsageFacts for QuietFacts {}

/// The fixture profile's rows as a source named `source`.
pub fn fixture_rows(source: &str, facts: &dyn UsageFacts) -> Vec<SearchRow> {
    let profile = gremlin_core::profile_xml::read(PROFILE_XML).expect("fixture profile");
    profile_rows(&profile, facts, source, "Fixture", "fixture.xml", "")
}

/// An index with one source, "Test", listing `rows`; built (the wait is bounded).
pub fn index_over(facts: Arc<QuietFacts>, rows: Vec<SearchRow>) -> Arc<SearchIndex> {
    index_over_in(facts, rows).0
}

/// [`index_over`] that also hands back the index's thread registry, so a test can wait
/// for the index's own threads (the window-open source read) to end.
pub fn index_over_in(
    facts: Arc<QuietFacts>,
    rows: Vec<SearchRow>,
) -> (Arc<SearchIndex>, &'static Registry) {
    static NEXT: AtomicUsize = AtomicUsize::new(0);
    let folder = std::env::temp_dir().join(format!(
        "gp-j2-index-{}-{}",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::SeqCst)
    ));
    std::fs::create_dir_all(&folder).expect("temporary profiles folder");
    let mut config = IndexConfig::new(move || folder.clone(), facts);
    let registry: &'static Registry = Box::leak(Box::new(Registry::new()));
    config.registry = registry;
    let index = SearchIndex::new(config);
    let rows = Arc::new(Mutex::new(rows));
    index.register_source("Test", Arc::new(move || Ok(lock(&rows).clone())));
    index.build_with(None);
    assert!(index.wait(Duration::from_secs(30)), "the index built");
    (index, registry)
}

/// Makes the index read the "Test" source again with `rows` (another snapshot).
pub fn replace_rows(index: &SearchIndex, rows: Vec<SearchRow>) {
    let rows = Arc::new(Mutex::new(rows));
    index.register_source("Test", Arc::new(move || Ok(lock(&rows).clone())));
    index.build_with(None);
    assert!(index.wait(Duration::from_secs(30)), "the index built again");
}

struct Env {
    locked: bool,
}

impl EditEnv for Env {
    fn editing_locked(&self) -> bool {
        self.locked
    }
    fn targets(&self, _action: &gremlin_core::profile_xml::Element) -> Vec<Vec<String>> {
        Vec::new()
    }
    fn input_label(&self, input_type: InputType, input_id: &InputId) -> String {
        format!("{} {input_id}", input_type.name())
    }
}

/// An open profile (or none) that edits run on.
pub struct FakeProfile {
    pub model: Mutex<Option<ProfileModel>>,
    pub serial: AtomicU64,
    pub locked: AtomicBool,
}

impl FakeProfile {
    pub fn open() -> Arc<Self> {
        Self::with_xml(PROFILE_XML)
    }

    pub fn with_xml(xml: &str) -> Arc<Self> {
        let model = ProfileModel::load(xml, None, &LoadContext::default()).expect("fixture");
        Arc::new(Self {
            model: Mutex::new(Some(model)),
            serial: AtomicU64::new(1),
            locked: AtomicBool::new(false),
        })
    }

    pub fn closed() -> Arc<Self> {
        let me = Self::open();
        *lock(&me.model) = None;
        me.serial.store(0, Ordering::SeqCst);
        me
    }
}

impl EditHost for FakeProfile {
    fn profile_serial(&self) -> Option<u64> {
        Some(self.serial.load(Ordering::SeqCst)).filter(|n| *n != 0)
    }

    fn with_profile(&self, f: &mut dyn FnMut(Option<&mut ProfileModel>, &dyn EditEnv)) {
        let env = Env {
            locked: self.locked.load(Ordering::SeqCst),
        };
        let mut model = lock(&self.model);
        f(model.as_mut(), &env);
    }
}

/// A clipboard that keeps the last text.
#[derive(Default)]
pub struct FakeClipboard(pub Mutex<Vec<String>>);

impl crate::backends::Clipboard for FakeClipboard {
    fn set_text(&self, text: &str) {
        lock(&self.0).push(text.to_owned());
    }
}

/// The program's facts with nothing in them (two Xbox pads, no vJoy, no OSC): for tests that
/// read a profile's uses and look at what they send, not at whether it works.
pub struct NoFacts;

impl Facts for NoFacts {
    fn plugged(&self, _: &str, _: &str) -> bool {
        true
    }
    fn device_name(&self, _: &str, _: &str) -> String {
        String::new()
    }
    fn vjoy_off(&self, _: u32) -> bool {
        true
    }
    fn vjoy_claim(&self, _: u32) -> Claim {
        Claim::default()
    }
    fn vjoy_driver_ids(&self, _: u32, _: Kind) -> BTreeSet<u32> {
        BTreeSet::new()
    }
    fn xbox_pad_count(&self) -> u32 {
        2
    }
    fn xbox_pad_label(&self, pad: u32) -> String {
        format!("Xbox 360 {pad}")
    }
    fn xbox_available(&self) -> bool {
        true
    }
    fn osc_target_ids(&self) -> Vec<String> {
        Vec::new()
    }
    fn osc_output_enabled(&self) -> bool {
        false
    }
    fn osc_input(&self, _: &str) -> Option<(gremlin_core::event::InputType, i64)> {
        None
    }
    fn file_accessible(&self, _: &str) -> bool {
        false
    }
    fn logical(&self) -> LogicalDevice {
        LogicalDevice::new(Vec::new())
    }
    fn key_name(&self, _: u32, _: bool) -> String {
        String::new()
    }
}

impl UsageFacts for NoFacts {}
