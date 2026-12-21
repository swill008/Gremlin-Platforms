// SPDX-License-Identifier: GPL-3.0-only

//! The Logical Device page's Rust backend: its store calls against what the old program's
//! `_LogicalPageBackend` answered (`test/golden_files/logical_page_backend_expected.json`, saved answers
//! kept by hand), the page's rules over the real rows' owner
//! (journey j11's random walk), and a race of the page's edits against the Run.

use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use gremlin_core::burst::{Job, Turns};
use gremlin_core::error::Result as CoreResult;
use gremlin_core::logical_store::{LogicalFile, LogicalFileHooks};
use gremlin_core::notices::{Delivery, Handler, SubscriptionId};
use gremlin_core::osc_files::OscResult;
use gremlin_core::owners::{Doc, FileOwner, ModuleStoreOwner};
use serde_json::json;

use super::*;
use crate::binding_pages::control_layout::ControlLayout;
use crate::binding_pages::logical_layout::LogicalPage;
use crate::binding_pages::random_walk::{run_all, writers_by_count};
use crate::binding_pages::testkit::{FakePage, Log};

// -- fakes -------------------------------------------------------------------------------

/// The module store: one document in memory.
#[derive(Default)]
struct MemStore(Mutex<Doc>);

impl FileOwner for MemStore {
    fn owner_name(&self) -> &'static str {
        "memory store"
    }
    fn owned_paths(&self) -> Vec<PathBuf> {
        Vec::new()
    }
    fn flush(&self) {}
}

impl ModuleStoreOwner for MemStore {
    fn read_path(&self, _path: &Path) -> Doc {
        self.0.lock().unwrap().clone()
    }
    fn update_path(
        &self,
        _path: &Path,
        change: &mut dyn FnMut(&mut Doc) -> bool,
        _who: &str,
        _report: bool,
    ) -> CoreResult<bool> {
        let mut doc = self.0.lock().unwrap();
        Ok(change(&mut doc))
    }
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

struct NoPath;

impl LogicalFileHooks for NoPath {
    fn path(&self) -> OscResult<PathBuf> {
        Ok(PathBuf::from("logical-test-module.json"))
    }
    fn write_path(&self) -> OscResult<PathBuf> {
        self.path()
    }
}

/// No application: a notice goes out at once (the page tests count none of them).
struct NoApp;

impl Turns for NoApp {
    fn has_app(&self) -> bool {
        false
    }
    fn is_main(&self) -> bool {
        true
    }
    fn next_turn(&self, job: Job) {
        job();
    }
    fn to_main(&self, job: Job) {
        job();
    }
}

/// A hub that counts what was sent.
#[derive(Default)]
struct CountHub(AtomicU64);

impl NoticeHub for CountHub {
    fn subscribe(&self, _: Topic, _: Delivery, _: Handler) -> SubscriptionId {
        SubscriptionId(0)
    }
    fn unsubscribe(&self, _: SubscriptionId) {}
    fn send(&self, _notice: Notice, _origin: Origin) {
        self.0.fetch_add(1, Ordering::SeqCst);
    }
}

fn counting_ids() -> gremlin_core::osc_rows::IdSource {
    let n = Arc::new(AtomicU64::new(0));
    Arc::new(move || format!("{:032x}", n.fetch_add(1, Ordering::SeqCst) + 1))
}

fn owner(hub: &Arc<dyn NoticeHub>) -> Arc<LogicalDeviceRows> {
    let file = Arc::new(LogicalFile::new(
        Arc::new(MemStore::default()),
        Arc::clone(hub),
        Arc::new(NoPath),
    ));
    LogicalDeviceRows::new(counting_ids(), file, Arc::clone(hub), Arc::new(NoApp))
}

/// No links (the store and walk tests don't use them).
struct NoLinks;

impl LogicalLinks for NoLinks {
    fn links_for(&self, _: InputType, _: i64) -> Vec<LinkSource> {
        Vec::new()
    }
    fn link_record(&self, _: usize, _: &str) -> Value {
        Value::Null
    }
    fn add_link(&mut self, _: &Value) -> bool {
        false
    }
    fn remove_link(&mut self, _: &Value) -> bool {
        false
    }
    fn detach_links(&mut self, _: InputType, _: i64) -> Vec<Value> {
        Vec::new()
    }
    fn action_exists(&self, _: &str) -> bool {
        false
    }
    fn set_axis_mode(&mut self, _: &str, _: &str) -> Res<()> {
        Ok(())
    }
    fn set_axis_scaling(&mut self, _: &str, _: f64) {}
    fn set_button_inverted(&mut self, _: &str, _: bool) {}
}

struct Env;

impl LogicalPageEnv for Env {
    fn device_name(&self, _: &str) -> String {
        "Device".into()
    }
    fn key_name(&self, _: i64, _: bool) -> Option<String> {
        None
    }
    fn assign_modules(&self) -> Vec<AssignModule> {
        Vec::new()
    }
    fn keyboard_keys(&self) -> Vec<KeyInfo> {
        Vec::new()
    }
    fn osc_rows(&self) -> Vec<OscRow> {
        Vec::new()
    }
    fn osc_uid_of(&self, _: InputType, _: &SrcId) -> Option<String> {
        None
    }
    fn follow_state(&self) -> FollowState {
        FollowState {
            input_highlighting: true,
            suspended: false,
            runtime_active: false,
        }
    }
}

fn backend(rows: Arc<LogicalDeviceRows>, hub: Arc<dyn NoticeHub>) -> RustLogicalBackend<FakePage> {
    let log: Log = Rc::new(RefCell::new(Vec::new()));
    let profile = FakePage::new(
        &json!({"guid": gremlin_core::event::UUID_LOGICAL_DEVICE}),
        log,
    );
    RustLogicalBackend::new(
        rows,
        profile,
        Box::new(NoLinks),
        Rc::new(Env),
        hub,
        EventQueue::new(),
    )
}

// -- the store calls against the old program ------------------------------------------------------

fn golden() -> Value {
    gremlin_core::pyjson::parse(include_str!(
        "../../../../../../test/golden_files/logical_page_backend_expected.json"
    ))
    .expect("the golden file reads")
}

/// `_item_tuple`.
fn tuple(item: &Item) -> Value {
    json!([
        item.kind.name(),
        item.id,
        item.group,
        item.system_name,
        item.second_name,
        item.label,
        item.row_title,
        item.choice_label,
        item.hide_system.unwrap_or(false),
    ])
}

fn res(result: Res<()>) -> Value {
    match result {
        Ok(()) => json!({"ok": null}),
        Err(e) => json!({"error": e.to_string()}),
    }
}

fn opt(v: &Value) -> Option<&str> {
    v.as_str()
}

#[test]
fn every_store_call_gives_python_s_answer_and_rows() {
    crate::test_log::capture_logs();
    let golden = golden();
    let mut checked = 0;
    for (walk, steps) in golden.as_object().unwrap() {
        let hub: Arc<dyn NoticeHub> = Arc::new(CountHub::default());
        let mut b = backend(owner(&hub), hub);
        for (n, step) in steps.as_array().unwrap().iter().enumerate() {
            let call = &step["call"];
            let at = format!("{walk} #{n} {call}");
            let text = |i: usize| call[i].as_str().unwrap_or_default().to_owned();
            let want = if step.get("error").is_some() {
                json!({"error": step["error"]})
            } else {
                json!({"ok": step["ok"]})
            };
            let raised = step.get("error").is_some();
            let got = match call[0].as_str().unwrap() {
                "create_many" => {
                    let kind = gremlin_core::logical_rows::kind_of(&text(1)).unwrap();
                    res(b.create_many(kind, call[2].as_i64().unwrap(), &text(3), &text(4)))
                }
                "store_items" => json!({"ok": b.ordered().iter().map(tuple).collect::<Vec<_>>()}),
                // The old program's model logged what these raised and read nothing.
                "store_item" => {
                    let item = b.item(&text(1)).as_ref().map_or(Value::Null, tuple);
                    if raised {
                        assert_eq!(item, Value::Null, "{at}");
                        want.clone()
                    } else {
                        json!({"ok": item})
                    }
                }
                "store_exists" => {
                    let found = b.exists(&text(1));
                    if raised {
                        assert!(!found, "{at}");
                        want.clone()
                    } else {
                        json!({"ok": found})
                    }
                }
                "store_set_hide_system" => {
                    b.set_hide_system(&text(1), call[2].as_bool().unwrap());
                    want.clone()
                }
                "store_ensure_group" => res(b.ensure_group(&text(1))),
                "store_rename_group" => res(b.rename_group(&text(1), &text(2))),
                "store_delete_group" => res(b.delete_group(&text(1))),
                "store_place" => res(b.place(&text(1), opt(&call[2]), opt(&call[3]))),
                "store_move_group_before" => res(b.move_group_before(&text(1), opt(&call[2]))),
                "store_sort_within" => res(b.sort_within(&text(1))),
                "store_sort_groups" => res(b.sort_groups()),
                "store_set_user_label" => res(b.set_user_label(&text(1), &text(2))),
                "store_delete" => res(b.delete(&text(1))),
                "store_memento" => {
                    let want_memo =
                        gremlin_core::pyjson::parse(step["ok"].as_str().unwrap()).unwrap();
                    assert_eq!(b.memento(), want_memo, "{at}: memento");
                    want.clone()
                }
                "store_restore" => {
                    let memo = gremlin_core::pyjson::parse(&text(1)).unwrap();
                    res(b.restore_memento(&memo))
                }
                other => panic!("unknown call {other}"),
            };
            assert_eq!(got, want, "{at}: answer");
            assert_eq!(b.rows().to_dict(), step["dict"], "{at}: rows");
            for line in step["logs"].as_array().unwrap() {
                let line = line.as_str().unwrap();
                assert!(crate::test_log::logged(line), "{at}: {line} not logged");
            }
            checked += 1;
        }
    }
    assert!(checked >= 480, "{checked}");
}

#[test]
fn the_page_says_its_change_and_names_its_device_and_controls() {
    let counts = Arc::new(CountHub::default());
    let hub: Arc<dyn NoticeHub> = counts.clone();
    let mut b = backend(owner(&hub), Arc::clone(&hub));
    let before = counts.0.load(Ordering::SeqCst);
    b.emit_store_changed();
    assert_eq!(
        counts.0.load(Ordering::SeqCst),
        before + 1,
        "logicalDeviceModified, at once"
    );
    assert_eq!(b.device_guid(), gremlin_core::event::UUID_LOGICAL_DEVICE);
    assert_eq!(b.identifier(InputType::JoystickHat, 2), "hat-2");
    assert!(b.is_osc("{A7C3E91B-4D2F-4E18-9B06-2F8C1D5A6E70}"));
    assert!(!b.is_osc(KEYBOARD_GUID));
    assert_eq!(b.keyboard_guid(), KEYBOARD_GUID);
}

// -- journey j11 over the real rows' owner ----------------------------------------------

/// The page's rules over the Rust backend and the real Logical Device rows: every step keeps
/// the rows, groups, Undo and Redo as the random walk checks them.
#[test]
fn random_walk_over_the_real_rows() {
    let counts = run_all(
        "Logical Device (Rust backend)",
        || {
            let hub: Arc<dyn NoticeHub> = Arc::new(CountHub::default());
            let rows = owner(&hub);
            rows.edit(|r| {
                r.create_many(InputType::JoystickButton, 3, "Stick", "")
                    .unwrap();
                r.create_many(InputType::JoystickAxis, 2, "", "Roll")
                    .unwrap();
            });
            let mut b = backend(rows, hub);
            b.profile_mut().state.strict_library = true;
            let mut m = ControlLayout::new(LogicalPage::new(b));
            m.rebuild();
            m
        },
        |m, rng| {
            let kind = ["button", "axis", "hat"][rng.below(3)];
            let n = 1 + rng.below(3) as i64;
            m.add_many(kind, n, "", "")
        },
        writers_by_count,
    );
    assert!(
        counts.by_op.get("add").copied().unwrap_or(0) > 0,
        "{counts:?}"
    );
}

// -- the links against the old program ------------------------------------------------------------

mod links_golden {
    use std::collections::HashMap;

    use gremlin_core::profile_model::{LoadContext, ProfileModel};

    use super::*;

    fn golden() -> Value {
        gremlin_core::pyjson::parse(include_str!(
            "../../../../../../test/golden_files/logical_page_links_expected.json"
        ))
        .expect("the golden file reads")
    }

    struct Open(RefCell<ProfileModel>);

    impl ProfileModels for Open {
        fn with_profile(&self, f: &mut dyn FnMut(Option<&mut ProfileModel>)) {
            f(Some(&mut self.0.borrow_mut()));
        }
    }

    struct NoOsc;

    impl OscRefs for NoOsc {
        fn resolve(
            &self,
            _: Option<&str>,
            _: InputType,
            _: i64,
        ) -> Option<(InputType, i64, String)> {
            None
        }
        fn uid_of(&self, _: InputType, _: i64) -> Option<String> {
            None
        }
    }

    const FIXED: [&str; 3] = [
        "11111111-2222-3333-4444-555555555555",
        "6f1d2b61-d5a0-11cf-bfc7-444553540000",
        "f0af472f-8e17-493b-a1eb-7333ee8543f2",
    ];

    /// Every action id (a uuid other than the devices') as `A<n>`, by first appearance.
    fn canon(text: &str) -> String {
        let re =
            fancy_regex::Regex::new("[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}")
                .unwrap();
        let mut seen: Vec<String> = Vec::new();
        let mut out = String::new();
        let mut last = 0;
        for m in re.find_iter(text) {
            let m = m.unwrap();
            out.push_str(&text[last..m.start()]);
            let id = m.as_str();
            if FIXED.contains(&id) {
                out.push_str(id);
            } else {
                let n = seen.iter().position(|s| s == id).unwrap_or_else(|| {
                    seen.push(id.to_owned());
                    seen.len() - 1
                });
                out.push_str(&format!("A{n}"));
            }
            last = m.end();
        }
        out.push_str(&text[last..]);
        out
    }

    /// A record with its action XML's ids made canonical.
    fn canon_record(record: &Value) -> Value {
        let mut r = record.clone();
        if let Some(text) = r.get("action").and_then(Value::as_str) {
            r["action"] = json!(canon(text));
        }
        r
    }

    fn row_json(row: &LinkSource) -> Value {
        let (id, ext) = match row.id {
            SrcId::Num(n) => (json!(n), Value::Null),
            SrcId::Key(scan, ext) => (json!(scan), json!(ext)),
        };
        json!([
            row.handle,
            row.device_id,
            row.kind.name(),
            id,
            ext,
            row.mode,
            row.action_id,
            row.axis_mode,
            row.axis_scaling,
            row.button_inverted
        ])
    }

    #[test]
    fn every_link_call_gives_python_s_answer_and_profile() {
        crate::test_log::capture_logs();
        let golden = golden();
        let hub: Arc<dyn NoticeHub> = Arc::new(CountHub::default());
        let rows = owner(&hub);
        rows.edit(|r| r.load_dict(&golden["rows"], false));
        let ctx = LoadContext {
            rules: Some(Arc::new(gremlin_actions::validity::rules())),
            ..LoadContext::default()
        };
        let mut model =
            ProfileModel::load_python(golden["profile"].as_str().unwrap(), None, &ctx).unwrap();
        let n = Arc::new(AtomicU64::new(0));
        model.set_id_source(move || {
            let v = n.fetch_add(1, Ordering::SeqCst) + 1;
            format!("{v:08x}-0000-4000-8000-{v:012x}")
        });
        let open = Rc::new(Open(RefCell::new(model)));
        let mut links = ProfileLinks::new(open.clone(), Arc::clone(&rows), Rc::new(NoOsc));
        assert_eq!(
            canon(&open.0.borrow().xml_text()),
            canon(golden["profile"].as_str().unwrap()),
            "the profile reads back as Python wrote it"
        );
        let mut ids: HashMap<String, String> = HashMap::new();
        let mut records: HashMap<String, Value> = HashMap::new();
        for (n, step) in golden["steps"].as_array().unwrap().iter().enumerate() {
            let call = &step["call"];
            let name = call[0].as_str().unwrap();
            let at = format!("#{n} {name}");
            let id_arg = |i: usize| {
                let py = call[i].as_str().unwrap_or_default();
                ids.get(py).cloned().unwrap_or_else(|| py.to_owned())
            };
            let record_arg = |i: usize| {
                let text = call[i].as_str().unwrap();
                records
                    .get(text)
                    .cloned()
                    .unwrap_or_else(|| gremlin_core::pyjson::parse(text).unwrap())
            };
            let kind =
                |i: usize| gremlin_core::logical_rows::kind_of(call[i].as_str().unwrap()).unwrap();
            match name {
                "links_for" => {
                    let got = links.links_for(kind(1), call[2].as_i64().unwrap());
                    let want = step["ok"].as_array().unwrap();
                    assert_eq!(got.len(), want.len(), "{at}: {got:?}");
                    for (row, want) in got.iter().zip(want) {
                        let mut row = row_json(row);
                        let py_id = want[6].as_str().unwrap().to_owned();
                        ids.insert(py_id.clone(), row[6].as_str().unwrap().to_owned());
                        row[6] = json!(py_id);
                        assert_eq!(&row, want, "{at}");
                    }
                }
                "link_record" => {
                    let got = links.link_record(
                        call[1].as_u64().unwrap() as usize,
                        call[2].as_str().unwrap(),
                    );
                    let want = gremlin_core::pyjson::parse(step["ok"].as_str().unwrap()).unwrap();
                    assert_eq!(canon_record(&got), canon_record(&want), "{at}");
                }
                "detach_links" => {
                    let got = links.detach_links(kind(1), call[2].as_i64().unwrap());
                    let want = step["ok"].as_array().unwrap();
                    assert_eq!(got.len(), want.len(), "{at}");
                    for (record, text) in got.iter().zip(want) {
                        let parsed = gremlin_core::pyjson::parse(text.as_str().unwrap()).unwrap();
                        assert_eq!(canon_record(record), canon_record(&parsed), "{at}");
                        records.insert(text.as_str().unwrap().to_owned(), record.clone());
                    }
                }
                "add_link" => {
                    let got = links.add_link(&record_arg(1));
                    assert_eq!(json!(got), step["ok"], "{at}");
                }
                "remove_link" => {
                    let got = links.remove_link(&record_arg(1));
                    assert_eq!(json!(got), step["ok"], "{at}");
                }
                "action_exists" => {
                    assert_eq!(json!(links.action_exists(&id_arg(1))), step["ok"], "{at}");
                }
                "set_axis_mode" => {
                    let got = match links.set_axis_mode(&id_arg(1), call[2].as_str().unwrap()) {
                        Ok(()) => json!({"ok": null}),
                        Err(e) => json!({"error": e.to_string()}),
                    };
                    let want = if step.get("error").is_some() {
                        json!({"error": step["error"]})
                    } else {
                        json!({"ok": step["ok"]})
                    };
                    assert_eq!(got, want, "{at}");
                }
                "set_axis_scaling" => links.set_axis_scaling(&id_arg(1), call[2].as_f64().unwrap()),
                "set_button_inverted" => {
                    links.set_button_inverted(&id_arg(1), call[2].as_bool().unwrap());
                }
                other => panic!("unknown call {other}"),
            }
            if let Some(text) = step["profile"].as_str() {
                assert_eq!(
                    canon(&open.0.borrow().xml_text()),
                    canon(text),
                    "{at}: profile"
                );
            }
            for line in step["logs"].as_array().unwrap() {
                let line = line.as_str().unwrap();
                assert!(crate::test_log::logged(line), "{at}: {line} not logged");
            }
        }
    }
}

/// An Assign Hardware link from an OSC input sets the input's `osc_uid` at once, as the old program's
/// `_add_link` did (`item.osc_uid = osc_uid`), not only when the profile is saved.
#[test]
fn a_link_from_an_osc_input_sets_its_uid_at_once() {
    use gremlin_core::profile_model::{InputKey, LoadContext, ProfileModel};

    struct Open(RefCell<ProfileModel>);
    impl ProfileModels for Open {
        fn with_profile(&self, f: &mut dyn FnMut(Option<&mut ProfileModel>)) {
            f(Some(&mut self.0.borrow_mut()));
        }
    }
    struct Osc;
    impl OscRefs for Osc {
        fn resolve(
            &self,
            uid: Option<&str>,
            kind: InputType,
            id: i64,
        ) -> Option<(InputType, i64, String)> {
            Some((
                kind,
                id,
                uid.unwrap_or("0123456789abcdef0123456789abcdef").to_owned(),
            ))
        }
        fn uid_of(&self, _: InputType, _: i64) -> Option<String> {
            None
        }
    }
    crate::test_log::capture_logs();
    let hub: Arc<dyn NoticeHub> = Arc::new(CountHub::default());
    let rows = owner(&hub);
    rows.edit(|r| {
        r.load_dict(&json!({}), false);
    });
    let model = ProfileModel::load_python(
        "<?xml version=\"1.0\" ?><profile version=\"16\"><inputs/><settings><startup-mode>Last Active</startup-mode><macro-default-delay>0.05</macro-default-delay><macro-delay-source>options</macro-delay-source></settings><library/><modes><mode>Default</mode></modes><scripts/><devices/></profile>",
        None,
        &LoadContext {
            rules: Some(Arc::new(gremlin_actions::validity::rules())),
            ..LoadContext::default()
        },
    )
    .unwrap();
    let open = Rc::new(Open(RefCell::new(model)));
    let mut links = ProfileLinks::new(open.clone(), Arc::clone(&rows), Rc::new(Osc));
    let record = json!({
        "guid": OSC_GUID, "src_type": 3, "src_id": 4, "mode": "Default",
        "logical_type": 3, "logical_id": 1, "behavior": 3,
    });
    let _ = links.add_link(&record);
    let key = InputKey::new(OSC_GUID, InputType::JoystickButton, 4, "Default");
    let uid = open.0.borrow().input(&key).and_then(|i| i.osc_uid.clone());
    assert_eq!(uid.as_deref(), Some("0123456789abcdef0123456789abcdef"));
}

// -- races -------------------------------------------------------------------------------

/// The page's edits (Add, rename, move, delete, Undo) on the main thread while the Run's
/// threads write the controls' values and read the Run device: every read sees whole rows,
/// and the page's Undo gives back exactly the rows it took.
#[test]
fn race_page_edits_against_the_run() {
    use std::sync::atomic::AtomicBool;
    use std::time::Duration;

    let hub: Arc<dyn NoticeHub> = Arc::new(CountHub::default());
    let rows = owner(&hub);
    let mut b = backend(Arc::clone(&rows), hub);
    b.create_many(InputType::JoystickAxis, 3, "Stick", "")
        .unwrap();
    let stop = Arc::new(AtomicBool::new(false));
    let torn = Arc::new(Mutex::new(Vec::<String>::new()));
    let reads = Arc::new(AtomicU64::new(0));
    let mut runs = Vec::new();
    for n in 0..2 {
        let (rows, stop, torn, reads) = (
            Arc::clone(&rows),
            Arc::clone(&stop),
            Arc::clone(&torn),
            Arc::clone(&reads),
        );
        runs.push(
            gremlin_core::threads::start(
                &format!("ld-page-run-{n}"),
                move || {
                    while !stop.load(Ordering::SeqCst) {
                        let device = rows.run_device();
                        for c in device.controls() {
                            device.update(
                                c.input_type,
                                c.id,
                                gremlin_core::event::InputValue::Axis(0.5),
                            );
                        }
                        let dict = rows.to_dict();
                        let controls = dict["controls"].as_array().unwrap();
                        let mut uids: Vec<&str> = controls
                            .iter()
                            .map(|c| c["uid"].as_str().unwrap())
                            .collect();
                        uids.sort_unstable();
                        uids.dedup();
                        if uids.len() != controls.len() {
                            torn.lock().unwrap().push(dict.to_string());
                        }
                        reads.fetch_add(1, Ordering::SeqCst);
                    }
                },
                None,
            )
            .expect("a thread"),
        );
    }
    for round in 0..60 {
        let before = b.memento();
        b.create_many(InputType::JoystickButton, 2, "Group", "Fire")
            .unwrap();
        b.set_user_label("button-1", &format!("Fire {round}"))
            .unwrap();
        b.place("button-2", Some("Stick"), Some("axis-1")).unwrap();
        let _ = b.delete("axis-3");
        b.restore_memento(&before).unwrap();
        let mut after = b.memento();
        // The uids of controls made again by the restore are new (the old program's too).
        for memo in [&mut after] {
            if let Some(Value::Array(inputs)) = memo.get_mut("inputs") {
                for e in inputs {
                    e["uid"] = Value::Null;
                }
            }
        }
        let mut want = before.clone();
        if let Some(Value::Array(inputs)) = want.get_mut("inputs") {
            for e in inputs {
                e["uid"] = Value::Null;
            }
        }
        assert_eq!(after, want, "round {round}: Undo gives back the rows");
    }
    while reads.load(Ordering::SeqCst) < 20 {
        std::thread::yield_now();
    }
    stop.store(true, Ordering::SeqCst);
    for run in runs {
        assert!(run.wait(Duration::from_secs(20)), "the Run thread stopped");
    }
    assert!(torn.lock().unwrap().is_empty());
}
