// SPDX-License-Identifier: GPL-3.0-only

//! Test fakes shared by the backends' tests: a main thread that runs posted jobs when the
//! test says, a History that records its groups, and an ordered event log.

use std::collections::VecDeque;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::thread::{self, ThreadId};

use gremlin_core::history::Entry;
use gremlin_core::notices::hub::Hub;
use gremlin_core::notices::MainThread;
use gremlin_core::owners::{FileOwner, HistoryOwner};
use gremlin_core::sync::lock;

type Job = Box<dyn FnOnce() + Send>;

/// The main thread in a test: the test's own thread; posted jobs wait for `run_pending`.
pub struct TestMain {
    main: ThreadId,
    jobs: Mutex<VecDeque<Job>>,
}

impl TestMain {
    pub fn new() -> Arc<Self> {
        Arc::new(Self {
            main: thread::current().id(),
            jobs: Mutex::new(VecDeque::new()),
        })
    }

    /// Runs the queued jobs in order, as the Qt event loop does.
    pub fn run_pending(&self) -> usize {
        let mut ran = 0;
        while ran < 100_000 {
            let Some(job) = lock(&self.jobs).pop_front() else {
                break;
            };
            job();
            ran += 1;
        }
        ran
    }
}

impl MainThread for TestMain {
    fn is_main(&self) -> bool {
        thread::current().id() == self.main
    }

    fn post(&self, job: Job) {
        lock(&self.jobs).push_back(job);
    }
}

/// A real hub over a [`TestMain`].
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

use std::collections::BTreeSet;
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::time::Duration;

use gremlin_core::binding_edit::{EditEnv, InputId};
use gremlin_core::event::InputType;
use gremlin_core::health::Facts;
use gremlin_core::modules::{Claim, Kind};
use gremlin_core::profile_model::{LoadContext, ProfileModel};
use gremlin_core::search_index::{profile_rows, IndexConfig, SearchIndex, SearchRow};
use gremlin_core::threads::Registry;
use gremlin_core::usages::UsageFacts;
use gremlin_core::wiring::LogicalDevice;

use crate::backends::binding_edits::EditHost;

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
    fn device_name(&self, _guid: &str) -> String {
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
    static NEXT: AtomicUsize = AtomicUsize::new(0);
    let folder = std::env::temp_dir().join(format!(
        "gp-j2-index-{}-{}",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::SeqCst)
    ));
    std::fs::create_dir_all(&folder).expect("temporary profiles folder");
    let mut config = IndexConfig::new(move || folder.clone(), facts);
    config.registry = Box::leak(Box::new(Registry::new()));
    let index = SearchIndex::new(config);
    let rows = Arc::new(Mutex::new(rows));
    index.register_source("Test", Arc::new(move || Ok(lock(&rows).clone())));
    index.build_with(None);
    assert!(index.wait(Duration::from_secs(30)), "the index built");
    index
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

/// The settings: a map of (section, group, name) to text, with `set` refused on request.
#[derive(Default)]
pub struct FakeConfig {
    pub values: Mutex<std::collections::BTreeMap<String, String>>,
    pub refuse: AtomicBool,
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

impl gremlin_core::owners::ConfigOwner for FakeConfig {
    fn value(
        &self,
        section: &str,
        group: &str,
        name: &str,
    ) -> gremlin_core::error::Result<gremlin_core::config::Value> {
        lock(&self.values)
            .get(&format!("{section}/{group}/{name}"))
            .map(|text| gremlin_core::config::Value::Text(text.clone()))
            .ok_or_else(|| gremlin_core::error::GremlinError::Gremlin("no such option".into()))
    }
    fn set(
        &self,
        section: &str,
        group: &str,
        name: &str,
        value: gremlin_core::config::Value,
    ) -> gremlin_core::error::Result<()> {
        if self.refuse.load(Ordering::SeqCst) {
            return Err(gremlin_core::error::GremlinError::Gremlin("refused".into()));
        }
        let gremlin_core::config::Value::Text(text) = value else {
            return Err(gremlin_core::error::GremlinError::Gremlin(
                "not text".into(),
            ));
        };
        lock(&self.values).insert(format!("{section}/{group}/{name}"), text);
        Ok(())
    }
    fn exists(&self, section: &str, group: &str, name: &str) -> bool {
        lock(&self.values).contains_key(&format!("{section}/{group}/{name}"))
    }
    fn data_type(
        &self,
        _section: &str,
        _group: &str,
        _name: &str,
    ) -> gremlin_core::error::Result<gremlin_core::config::PropertyType> {
        Ok(gremlin_core::config::PropertyType::String)
    }
}
