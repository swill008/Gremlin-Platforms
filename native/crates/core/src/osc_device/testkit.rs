// SPDX-License-Identifier: GPL-3.0-only

//! Fakes for the rows owner's tests: OSC's file over a document in memory (the real
//! `OscFiles` over a fake module store), a hub that keeps what it was told, and the ports.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use serde_json::{json, Value};

use super::*;
use crate::clock::VirtualClock;
use crate::error::Result as CoreResult;
use crate::notices::{Delivery, Handler, SubscriptionId};
use crate::osc_files::{OscFiles, OscFilesHooks};
use crate::owners::{FileOwner, ModuleStoreOwner};
use crate::trace::OscArea;

/// The golden file Python's `make_osc_rows_expected.py` wrote.
pub fn golden() -> Value {
    crate::pyjson::parse(include_str!(
        "../../../../../test/golden_files/osc_rows_expected.json"
    ))
    .expect("the golden file reads")
}

/// The golden file Python's `make_osc_tosc_bulk_expected.py` wrote (TouchOSC import, Bulk
/// capture).
pub fn golden_tosc_bulk() -> Value {
    crate::pyjson::parse(include_str!(
        "../../../../../test/golden_files/osc_tosc_bulk_expected.json"
    ))
    .expect("the golden file reads")
}

/// `uuid.uuid4().hex` of the generator: 32 hex digits counting from 1.
pub fn counting_ids() -> IdSource {
    let n = Arc::new(AtomicU64::new(0));
    Arc::new(move || format!("{:032x}", n.fetch_add(1, Ordering::SeqCst) + 1))
}

/// The error lines this thread logged since the last call.
pub fn take_logs() -> Vec<String> {
    crate::osc_rows::LOGGED.with(|l| std::mem::take(&mut *l.borrow_mut()))
}

/// What the golden shows of a notice.
fn notice_json(notice: &Notice) -> Value {
    match notice {
        Notice::Plain(topic) => json!([topic.python_name()]),
        Notice::ShowError { message, details } => json!(["showError", message, details]),
        Notice::ShowNotification { title, text } => json!(["showNotification", title, text]),
        other => json!([format!("{other:?}")]),
    }
}

/// A hub that keeps the notices sent, in order.
#[derive(Default)]
pub struct FakeHub {
    pub sent: Mutex<Vec<Value>>,
}

impl FakeHub {
    pub fn take(&self) -> Vec<Value> {
        std::mem::take(&mut *lock(&self.sent))
    }
}

impl NoticeHub for FakeHub {
    fn subscribe(&self, _: Topic, _: Delivery, _: Handler) -> SubscriptionId {
        SubscriptionId(0)
    }
    fn unsubscribe(&self, _: SubscriptionId) {}
    fn send(&self, notice: Notice, origin: Origin) {
        assert_eq!(origin, Origin::Rust);
        lock(&self.sent).push(notice_json(&notice));
    }
}

/// The module store: one document in memory; a write also makes the file, so "missing" reads
/// as the real file system says.
pub struct FakeStore {
    pub doc: Mutex<Option<Doc>>,
}

impl FileOwner for FakeStore {
    fn owner_name(&self) -> &'static str {
        "fake store"
    }
    fn owned_paths(&self) -> Vec<PathBuf> {
        Vec::new()
    }
    fn flush(&self) {}
}

impl ModuleStoreOwner for FakeStore {
    fn read_path(&self, _path: &Path) -> Doc {
        lock(&self.doc).clone().unwrap_or_default()
    }
    fn update_path(
        &self,
        path: &Path,
        change: &mut dyn FnMut(&mut Doc) -> bool,
        _who: &str,
        _report: bool,
    ) -> CoreResult<bool> {
        let mut held = lock(&self.doc);
        let mut doc = held.clone().unwrap_or_default();
        if !change(&mut doc) {
            return Ok(false);
        }
        *held = Some(doc);
        if let Some(parent) = path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        let _ = std::fs::write(path, "{}");
        Ok(true)
    }
    // Not used by the OSC device tests (the store owner grew these in the module store finish).
    fn delete_path(&self, _path: &Path, _who: &str) -> CoreResult<()> {
        Ok(())
    }
    fn delete(&self, _name: &str, _guid: &str, _pictures: bool, _who: &str) -> String {
        String::new()
    }
    fn ensure_device_dir(&self, _name: &str, _guid: &str) -> CoreResult<PathBuf> {
        Ok(PathBuf::new())
    }
    fn sync_dir_name(&self, _name: &str, _guid: &str) {}
}

/// Hooks: a real path in a temporary folder, traces kept as the golden shows them.
pub struct FakeHooks {
    pub path: PathBuf,
    pub traces: Mutex<Vec<Value>>,
    pub ids: AtomicU64,
}

impl FakeHooks {
    pub fn take_traces(&self) -> Vec<Value> {
        std::mem::take(&mut *lock(&self.traces))
    }
}

impl OscFilesHooks for FakeHooks {
    fn path(&self) -> OscResult<PathBuf> {
        Ok(self.path.clone())
    }
    fn write_path(&self) -> OscResult<PathBuf> {
        Ok(self.path.clone())
    }
    fn trace_on(&self) -> OscResult<bool> {
        Ok(false)
    }
    fn trace(&self, text: &str, warning: Option<bool>) -> OscResult<()> {
        lock(&self.traces).push(json!(["setup", text, warning.unwrap_or(false)]));
        Ok(())
    }
    fn new_id(&self) -> OscResult<String> {
        Ok(format!(
            "{:032x}",
            self.ids.fetch_add(1, Ordering::SeqCst) + 1
        ))
    }
}

/// The ports with what a scenario says.
#[derive(Default)]
pub struct FakePorts {
    pub actions: Mutex<Vec<(InputType, i64)>>,
    pub traffic: Mutex<Vec<(String, String)>>,
    pub pc: Mutex<Vec<String>>,
}

impl DevicePorts for FakePorts {
    fn has_actions(&self, input_type: InputType, input_id: i64) -> bool {
        lock(&self.actions).contains(&(input_type, input_id))
    }
    fn traffic(&self) -> Vec<(String, String)> {
        lock(&self.traffic).clone()
    }
    fn pc_addresses(&self) -> Vec<String> {
        lock(&self.pc).clone()
    }
}

/// OSC's file owner that only answers the server settings it was given, as the golden's
/// patched `read_server` did.
pub struct ServerFiles(pub Arc<Mutex<Doc>>);

impl FileOwner for ServerFiles {
    fn owner_name(&self) -> &'static str {
        "server only"
    }
    fn owned_paths(&self) -> Vec<PathBuf> {
        Vec::new()
    }
    fn flush(&self) {}
}

impl OscFilesOwner for ServerFiles {
    fn read_server(&self) -> OscResult<Doc> {
        Ok(lock(&self.0).clone())
    }
    fn read_targets(&self) -> OscResult<Vec<Doc>> {
        Ok(Vec::new())
    }
    fn read_feedback(&self) -> OscResult<Vec<Doc>> {
        Ok(Vec::new())
    }
    fn read_inputs(&self) -> OscResult<Vec<Doc>> {
        Ok(Vec::new())
    }
    fn write_server(&self, _: &Doc, _: &str) -> OscResult<bool> {
        Ok(false)
    }
    fn write_targets(&self, _: &[Doc], _: &str) -> OscResult<bool> {
        Ok(false)
    }
    fn write_feedback(&self, _: &[Doc], _: &str) -> OscResult<bool> {
        Ok(false)
    }
    fn save_if_dirty(&self, _: &str) -> OscResult<bool> {
        Ok(false)
    }
    fn new_id(&self) -> OscResult<String> {
        Ok(String::new())
    }
}

/// Everything a test holds.
pub struct Fixture {
    pub device: Arc<OscDevice>,
    pub store: Arc<FakeStore>,
    pub hub: Arc<FakeHub>,
    pub hooks: Arc<FakeHooks>,
    pub ports: Arc<FakePorts>,
    pub tracer: Tracer,
    pub server: Arc<Mutex<Doc>>,
}

impl Fixture {
    /// The server settings the file's owner reads for `companion_text`.
    pub fn set_server(&self, server: Doc) {
        *lock(&self.server) = server;
    }
}

static FOLDERS: AtomicU64 = AtomicU64::new(0);

/// A device over the real `OscFiles` (a fake store), rows with counting ids.
pub fn fixture(doc: Option<Doc>, file_exists: bool) -> Fixture {
    build(doc, file_exists, false)
}

/// A device whose file owner only knows the server settings (`set_server`).
pub fn model_fixture() -> Fixture {
    build(None, false, true)
}

fn build(doc: Option<Doc>, file_exists: bool, server_only: bool) -> Fixture {
    let folder = std::env::temp_dir().join(format!(
        "gremlin-osc-rows-{}-{}",
        std::process::id(),
        FOLDERS.fetch_add(1, Ordering::SeqCst)
    ));
    let _ = std::fs::remove_dir_all(&folder);
    let path = folder.join("OSC").join("module.json");
    if file_exists {
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, "{}").unwrap();
    }
    let store = Arc::new(FakeStore {
        doc: Mutex::new(doc),
    });
    let hub = Arc::new(FakeHub::default());
    let hooks = Arc::new(FakeHooks {
        path,
        traces: Mutex::new(Vec::new()),
        ids: AtomicU64::new(0),
    });
    let state = DeviceState::new(counting_ids());
    let server: Arc<Mutex<Doc>> = Arc::default();
    let files: Arc<dyn OscFilesOwner> = if server_only {
        Arc::new(ServerFiles(server.clone()))
    } else {
        Arc::new(OscFiles::new(store.clone(), hub.clone(), hooks.clone()).with_rows(state.clone()))
    };
    let tracer = Tracer::new(Arc::new(VirtualClock::starting_now()), None);
    tracer.set_enabled(true);
    tracer.set_osc(OscArea::Setup, true);
    let ports = Arc::new(FakePorts::default());
    let device = Arc::new(OscDevice::new(
        state,
        files.clone(),
        hub.clone(),
        tracer.clone(),
        ports.clone(),
    ));
    Fixture {
        device,
        store,
        hub,
        hooks,
        ports,
        tracer,
        server,
    }
}

/// The Setup lines the tracer kept, as the golden shows them: (text, blocked, warning).
pub fn traced(tracer: &Tracer) -> Vec<Value> {
    let lines = tracer.lines();
    tracer.clear_view();
    lines
        .into_iter()
        .map(|l| {
            json!([
                "setup",
                l.detail,
                l.point == crate::trace::BLOCKED,
                l.warning
            ])
        })
        .collect()
}
