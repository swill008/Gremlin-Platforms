// SPDX-License-Identifier: GPL-3.0-only

//! The Search backend over a real search index, with fakes for the settings, the open profile,
//! the names, the clipboard and Listen: the rows and their handles, the status, the
//! remembered state, the device facts, the edits (each one Undo step) and the notices.

use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::Mutex;

use gremlin_core::config::{PropertyType, Value as ConfigValue};
use gremlin_core::notices::{Notice, Origin};
use gremlin_core::owners::ConfigOwner;
use gremlin_core::sync::lock;

use super::*;
use crate::backends::test_support::{
    fixture_rows, hub, index_over, replace_rows, FakeClipboard, FakeConfig, FakeProfile, QuietFacts,
};

struct Names;

impl Labels for Names {
    fn input_label(&self, input_type: i64, input_id: &Value) -> Option<String> {
        Some(format!("control {input_type} {input_id}"))
    }
    fn device_name(&self, guid: &Value) -> String {
        gremlin_core::search_query::value_str(guid)
    }
}

#[derive(Default)]
struct Plugged(AtomicBool, Mutex<Vec<(String, String)>>);

impl OpenablePages for Plugged {
    fn can_open(&self, guid: &str, name: &str) -> bool {
        lock(&self.1).push((guid.to_owned(), name.to_owned()));
        self.0.load(Ordering::SeqCst)
    }
}

#[derive(Default)]
struct Listen {
    started: AtomicUsize,
    stopped: Mutex<Vec<bool>>,
    osc_on: AtomicBool,
}

impl ListenPort for Listen {
    fn start(&self) -> bool {
        self.started.fetch_add(1, Ordering::SeqCst);
        self.osc_on.load(Ordering::SeqCst)
    }
    fn stop(&self, unhook_osc: bool) {
        lock(&self.stopped).push(unhook_osc);
    }
}

#[derive(Default)]
struct Sink {
    index: AtomicUsize,
    notices: AtomicUsize,
    heard: Mutex<Vec<Vec<Heard>>>,
    osc: Mutex<Vec<String>>,
}

impl SearchSink for Sink {
    fn index_changed(&self) {
        self.index.fetch_add(1, Ordering::SeqCst);
    }
    fn notice(&self) {
        self.notices.fetch_add(1, Ordering::SeqCst);
    }
    fn listened(&self, inputs: Vec<Heard>) {
        lock(&self.heard).push(inputs);
    }
    fn osc(&self, address: &str) {
        lock(&self.osc).push(address.to_owned());
    }
}

struct Made {
    backend: RustSearchBackend,
    index: Arc<SearchIndex>,
    facts: Arc<QuietFacts>,
    profile: Arc<FakeProfile>,
    config: Arc<FakeConfig>,
    plugged: Arc<Plugged>,
    clipboard: Arc<FakeClipboard>,
    listen: Arc<Listen>,
}

fn made_with(profile: Arc<FakeProfile>, source: &str) -> Made {
    let facts = QuietFacts::new(true);
    let index = index_over(facts.clone(), fixture_rows(source, facts.as_ref()));
    let config = FakeConfig::with(&[(
        ("global", "internal", "tool-rows"),
        PropertyType::String,
        ConfigValue::Text(String::new()),
    )]);
    let plugged = Arc::new(Plugged::default());
    let clipboard = Arc::new(FakeClipboard::default());
    let listen = Arc::new(Listen::default());
    let backend = RustSearchBackend::new(
        index.clone(),
        profile.clone(),
        Arc::new(Names),
        config.clone(),
        plugged.clone(),
        clipboard.clone(),
        listen.clone(),
    );
    Made {
        backend,
        index,
        facts,
        profile,
        config,
        plugged,
        clipboard,
        listen,
    }
}

fn made() -> Made {
    made_with(FakeProfile::open(), "open")
}

fn set_rows(m: &Made, text: &str) {
    m.config
        .set(
            "global",
            "internal",
            "tool-rows",
            ConfigValue::Text(text.into()),
        )
        .expect("the setting is registered");
}

fn open_row(m: &Made) -> Arc<WindowRow> {
    m.backend
        .rows()
        .into_iter()
        .find(|r| r.source == "open")
        .expect("an open profile row")
}

#[test]
fn the_rows_are_the_indexs_with_handles_and_the_status_says_where_it_stands() {
    let m = made();
    let rows = m.backend.rows();
    assert!(!rows.is_empty());
    assert!(rows.iter().all(|r| r.handle >> 24 == rows[0].handle >> 24));
    assert!(rows.iter().any(|r| r.action_tag == "map-to-vjoy"));
    let status = m.backend.status().expect("a status");
    assert_eq!(status.state, "ready");
    assert_eq!(status.unreadable, Vec::<(String, String)>::new());
    assert_eq!(status.done, status.total);
}

#[test]
fn the_names_come_from_the_program() {
    let m = made();
    assert_eq!(
        m.backend.labels().input_label(2, &Value::from(3)),
        Some("control 2 3".to_owned())
    );
}

#[test]
fn the_remembered_state_is_kept_in_the_settings_as_window_placement_keeps_it() {
    let m = made();
    // Nothing saved, or the key not there at all: an empty state.
    assert_eq!(m.backend.load_state(), serde_json::json!({}));
    m.backend
        .save_state(&serde_json::json!({"matchCase": true, "recent": ["a", "b"]}));
    assert_eq!(
        m.backend.load_state(),
        serde_json::json!({"matchCase": true, "recent": ["a", "b"]})
    );
    // Other tool rows' states sit beside it in the one setting, keys sorted.
    let stored = m
        .config
        .get("global", "internal", "tool-rows")
        .expect("the setting");
    assert_eq!(
        stored,
        ConfigValue::Text(r#"{"search": {"matchCase": true, "recent": ["a", "b"]}}"#.into())
    );
    // A setting that refuses the write is not an error for the window.
    m.config.refuse.store(true, Ordering::SeqCst);
    m.backend
        .save_state(&serde_json::json!({"matchCase": false}));
    assert_eq!(m.backend.load_state()["matchCase"], true);
}

#[test]
fn a_saved_state_that_is_not_an_object_reads_as_empty() {
    let m = made();
    set_rows(&m, r#"{"search": [1]}"#);
    assert_eq!(m.backend.load_state(), serde_json::json!({}));
    set_rows(&m, "not json");
    assert_eq!(m.backend.load_state(), serde_json::json!({}));
}

#[test]
fn clipboard_and_can_open_are_passed_on() {
    let m = made();
    m.backend.set_clipboard("copied");
    assert_eq!(*lock(&m.clipboard.0), ["copied"]);
    let row = open_row(&m);
    assert!(!m.backend.can_open(&row));
    m.plugged.0.store(true, Ordering::SeqCst);
    assert!(m.backend.can_open(&row));
    assert_eq!(
        lock(&m.plugged.1)[0],
        (row.device_guid.clone(), row.device_name.clone())
    );
}

#[test]
fn the_parent_modes_are_the_open_profiles_nearest_first() {
    let xml = include_str!("../../../../../../test/unit/xml/profile_mode_hierarchy.xml");
    let m = made_with(FakeProfile::with_xml(xml), "open");
    assert_eq!(m.backend.parent_modes("Deep"), ["Levels", "Three"]);
    assert_eq!(m.backend.parent_modes("Child"), ["Default"]);
    assert!(m.backend.parent_modes("Default").is_empty());
    assert!(m.backend.parent_modes("No such mode").is_empty());
    // No open profile: none.
    assert!(made_with(FakeProfile::closed(), "open")
        .backend
        .parent_modes("Deep")
        .is_empty());
}

#[test]
fn the_parent_modes_are_the_core_mode_chain_without_the_mode_itself() {
    // 01; 07 G12: one inheritance rule. A loaded profile has no loop or missing parent
    // (the loader repairs them), so every mode is checked against the core chain.
    let xml = include_str!("../../../../../../test/unit/xml/profile_mode_hierarchy.xml");
    let m = made_with(FakeProfile::with_xml(xml), "open");
    let mut modes = Vec::new();
    {
        let model = lock(&m.profile.model);
        let doc = model.as_ref().expect("open").document();
        for mode in &doc.modes {
            let chain = doc.mode_chain(&mode.name);
            modes.push((mode.name.clone(), chain[1..].join("|")));
        }
    }
    assert!(modes.len() > 3);
    for (mode, parents) in modes {
        assert_eq!(m.backend.parent_modes(&mode).join("|"), parents, "{mode}");
    }
}

#[test]
fn each_edit_is_its_own_undo_step_and_undo_goes_back_one() {
    let m = made();
    m.backend.follow();
    let row = open_row(&m);
    assert!(!m.backend.can_undo());
    assert!(m.backend.describe(&row).contains("Default mode"));
    assert_eq!(m.backend.remove_binding(&row), Ok(()));
    assert!(m.backend.can_undo());
    assert_eq!(m.backend.undo(), UndoOutcome::Done);
    assert!(!m.backend.can_undo());
    assert_eq!(m.backend.undo(), UndoOutcome::Nothing { ended: false });
}

#[test]
fn a_refused_edit_leaves_no_undo_step() {
    let m = made();
    m.backend.follow();
    let row = open_row(&m);
    m.profile.locked.store(true, Ordering::SeqCst);
    let refused = m.backend.remove_binding(&row).unwrap_err();
    assert!(refused.is_some_and(|t| t.contains("running")));
    assert!(!m.backend.can_undo());
    // A different profile than the one the step was made on: Undo has ended.
    m.profile.locked.store(false, Ordering::SeqCst);
    assert_eq!(m.backend.remove_binding(&row), Ok(()));
    m.profile.serial.store(5, Ordering::SeqCst);
    assert_eq!(m.backend.undo(), UndoOutcome::Nothing { ended: true });
}

#[test]
fn a_row_of_an_older_snapshot_is_refused_without_a_reason() {
    let m = made();
    let row = open_row(&m);
    replace_rows(&m.index, fixture_rows("open", m.facts.as_ref()));
    let _ = m.backend.rows();
    assert_eq!(m.backend.remove_binding(&row), Err(None));
    assert_eq!(m.backend.change_vjoy_target(&row, 1, "axis", 1), Err(None));
    assert!(!m.backend.can_undo());
}

#[test]
fn the_device_name_is_the_programs_and_empty_says_nothing() {
    let m = made();
    // The fixture's device id is not connected, in the Library or named: its own id.
    let name = m
        .backend
        .device_name("1ddcef70-0108-11f0-8004-444553540000");
    assert!(name.is_some());
}

#[test]
fn opening_a_window_indexes_the_open_profile_again() {
    let m = made();
    let before = m.index.rows();
    m.backend.follow();
    assert!(!Arc::ptr_eq(&before, &m.index.rows()));
    assert!(m.index.rows().iter().any(|r| r.source == "open"));
}

#[test]
fn listen_is_started_and_stopped_through_the_port() {
    let m = made();
    assert!(!m.backend.listen_start());
    m.listen.osc_on.store(true, Ordering::SeqCst);
    assert!(m.backend.listen_start());
    m.backend.listen_stop(true);
    m.backend.listen_stop(false);
    assert_eq!(m.listen.started.load(Ordering::SeqCst), 2);
    assert_eq!(*lock(&m.listen.stopped), [true, false]);
}

#[test]
fn the_model_hears_the_index_and_the_four_notices() {
    let m = made();
    let (hub, _main) = hub();
    let sink = Arc::new(Sink::default());
    follow_index(&m.index, sink.clone());
    let before = sink.index.load(Ordering::SeqCst);
    replace_rows(&m.index, fixture_rows("open", m.facts.as_ref()));
    assert!(sink.index.load(Ordering::SeqCst) > before);
    let ids = follow(hub.as_ref(), sink.clone());
    assert_eq!(ids.len(), 4);
    for topic in [
        Topic::ProfileChanged,
        Topic::BindingsChanged,
        Topic::ActionsChanged,
        Topic::ModesChanged,
    ] {
        hub.send(Notice::Plain(topic), Origin::Rust);
    }
    assert_eq!(sink.notices.load(Ordering::SeqCst), 4);
    for topic in [Topic::ConfigChanged, Topic::LogicalDeviceModified] {
        hub.send(Notice::Plain(topic), Origin::Rust);
    }
    assert_eq!(sink.notices.load(Ordering::SeqCst), 4);
    for id in ids {
        hub.unsubscribe(id);
    }
    hub.send(Notice::Plain(Topic::ProfileChanged), Origin::Rust);
    assert_eq!(sink.notices.load(Ordering::SeqCst), 4);
}
