// SPDX-License-Identifier: GPL-3.0-only

//! The Logical Device page's Rust backend: its store calls against what the old program's
//! LogicalPageBackend answered (`test/golden_files/logical_page_backend_expected.json`, saved answers
//! kept by hand), the page's rules over the real rows' owner
//! (journey j11's random walk), the links as boxes of the profile, and a race of the page's edits
//! against the Run.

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
    // The program's wiring (app install.rs): the place's restore is the backend's (B1).
    profile.keep_backend_restore(&super::restore_maker(
        Arc::clone(&rows),
        crate::binding_pages::page_restore::RedrawNotice::new(),
    ));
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

/// item tuple.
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

// -- the links over the profile's boxes --------------------------------------------------------------

mod links_boxes {
    use std::collections::HashMap;

    use gremlin_core::flow::{lane_of, FlowGraph, OUT};
    use gremlin_core::profile_model::{
        CreateEnv, InputKey, LoadContext, ProfileModel, StepKind, StepPlace,
    };

    use super::*;

    const TAG: &str = "map-to-logical-device";
    const STICK: &str = "11111111-2222-3333-4444-555555555555";
    const LABEL: &str = "Assign Hardware to Button 2";

    pub(super) struct Open(pub(super) RefCell<ProfileModel>);

    impl ProfileModels for Open {
        fn with_profile(&self, f: &mut dyn FnMut(Option<&mut ProfileModel>)) {
            f(Some(&mut self.0.borrow_mut()));
        }
    }

    /// The Logical Device's controls with their uids, as `LayoutWorld::logical_uids` gives them.
    pub(super) fn uids_of(rows: &LogicalDeviceRows) -> Vec<(InputType, i64, String)> {
        rows.ordered()
            .into_iter()
            .filter(|r| !r.uid.is_empty())
            .map(|r| (r.kind, r.id, r.uid))
            .collect()
    }

    /// Assign Hardware's records added as one step, as the page's `edit_step` makes it.
    pub(super) fn add_links(open: &Open, rows: &LogicalDeviceRows, label: &str, records: &[Value]) {
        open.0
            .borrow_mut()
            .record_step(StepPlace::LogicalDevice, StepKind::Wiring, label, |m| {
                super::links::add_logical_links(m, records, &CreateEnv::default(), &uids_of(rows))
            })
            .unwrap();
    }

    /// The records removed as one step.
    fn remove_links(open: &Open, rows: &LogicalDeviceRows, label: &str, records: &[Value]) {
        open.0
            .borrow_mut()
            .record_step(StepPlace::LogicalDevice, StepKind::Wiring, label, |m| {
                super::links::remove_logical_links(m, records, &uids_of(rows))
            })
            .unwrap();
    }

    struct NoOsc;

    impl OscRefs for NoOsc {
        fn uid_of(&self, _: InputType, _: i64) -> Option<String> {
            None
        }
    }

    /// A version 17 profile of these inputs and boxes.
    pub(super) fn profile_17(inputs: &str, library: &str) -> String {
        format!(
            "<?xml version=\"1.0\" ?><profile version=\"17\"><inputs>{inputs}</inputs><settings>\
             <startup-mode>Last Active</startup-mode><macro-default-delay>0.05</macro-default-delay>\
             <macro-delay-source>options</macro-delay-source></settings><library>{library}</library>\
             <modes><mode>Default</mode></modes><scripts/><devices/></profile>"
        )
    }

    /// A button of the stick with these starts: (start id, the boxes it connects to).
    fn button(number: i64, starts: &[(&str, &[&str])]) -> String {
        let starts: String = starts
            .iter()
            .map(|(id, to)| {
                let connects: String = to
                    .iter()
                    .enumerate()
                    .map(|(n, to)| format!("<connect id=\"{id}-c{n}\" to=\"{to}\"/>"))
                    .collect();
                format!("<binding id=\"{id}\"><behavior>button</behavior>{connects}</binding>")
            })
            .collect();
        format!(
            "<input><device-id>{STICK}</device-id><input-type>button</input-type><mode>Default</mode>\
             <input-id>{number}</input-id>{starts}</input>"
        )
    }

    fn property(kind: &str, name: &str, value: &str) -> String {
        format!("<property type=\"{kind}\"><name>{name}</name><value>{value}</value></property>")
    }

    /// A Map to Logical Device box for the Logical Device's button `number`, connected on to `to`.
    fn link_box(id: &str, number: i64, uid: &str, to: &[&str]) -> String {
        let connects: String = to
            .iter()
            .enumerate()
            .map(|(n, to)| format!("<connect id=\"{id}-c{n}\" point=\"out\" to=\"{to}\"/>"))
            .collect();
        format!(
            "<action id=\"{id}\" type=\"map-to-logical-device\">{}{}{}{}{}{connects}</action>",
            property("int", "logical-input-id", &number.to_string()),
            property("input_type", "logical-input-type", "button"),
            property("string", "logical-input-uid", uid),
            property("bool", "button-inverted", "False"),
            property("activation-mode", "activation-mode", "both"),
        )
    }

    fn key_box(id: &str) -> String {
        format!("<action id=\"{id}\" type=\"map-to-keyboard\"/>")
    }

    fn rules_context() -> LoadContext {
        LoadContext {
            rules: Some(Arc::new(gremlin_actions::validity::rules())),
            ..LoadContext::default()
        }
    }

    /// The model of `text`, its new ids `00000001-0000-4000-8000-000000000001`, ...
    pub(super) fn model_of(text: &str) -> ProfileModel {
        crate::binding_pages::testkit::ensure_registry();
        let mut model =
            ProfileModel::load_python(text, None, &rules_context()).expect("the profile loads");
        let n = Arc::new(AtomicU64::new(0));
        model.set_id_source(move || {
            let v = n.fetch_add(1, Ordering::SeqCst) + 1;
            format!("{v:08x}-0000-4000-8000-{v:012x}")
        });
        model
    }

    /// The Logical Device with two buttons, and the links over `text`.
    fn links_over(text: &str) -> (Rc<Open>, ProfileLinks, Arc<LogicalDeviceRows>) {
        crate::test_log::capture_logs();
        let hub: Arc<dyn NoticeHub> = Arc::new(CountHub::default());
        let rows = owner(&hub);
        rows.edit(|r| {
            r.create_many(InputType::JoystickButton, 2, "", "").unwrap();
        });
        let open = Rc::new(Open(RefCell::new(model_of(text))));
        let links = ProfileLinks::new(open.clone(), Arc::clone(&rows), Rc::new(NoOsc));
        (open, links, rows)
    }

    /// Assign Hardware's record of the stick's button `number` for the Logical Device's button 2.
    fn record(number: i64) -> Value {
        json!({
            "guid": STICK, "src_type": 3, "src_id": number, "mode": "Default",
            "logical_type": 3, "logical_id": 2, "axis_mode": "absolute", "scale": 1.0,
            "invert": true,
        })
    }

    fn key(number: i64) -> InputKey {
        InputKey::new(STICK, InputType::JoystickButton, number, "Default")
    }

    /// The boxes the start or box `from` connects to, in order.
    fn outs(model: &ProfileModel, from: &str) -> Vec<String> {
        FlowGraph::of(model.document())
            .out(from, OUT)
            .iter()
            .map(|c| c.to.clone())
            .collect()
    }

    fn setting(model: &ProfileModel, id: &str, name: &str) -> Option<String> {
        gremlin_core::wiring::property_text(model.action(id)?, name)
    }

    fn library_ids(model: &ProfileModel) -> Vec<String> {
        model
            .library()
            .iter()
            .filter_map(|a| a.attribute("id").map(str::to_owned))
            .collect()
    }

    /// 16 S134, Q7: Assign Hardware adds a Map to Logical Device box connected from the control's
    /// first start after that start's other connections, as one step on the one Undo list; Undo
    /// takes back the box and its connection. Old code: `add_link` made its own step and put the
    /// action into the binding's Root list (`outs` of the start stays empty).
    #[test]
    fn add_link_adds_a_logical_device_box_after_the_controls_first_binding() {
        let text = profile_17(
            &(button(3, &[("s1", &["k1"]), ("s2", &["k2"])])),
            &(key_box("k1") + &key_box("k2")),
        );
        let (open, links, rows) = links_over(&text);
        add_links(&open, &rows, LABEL, &[record(3)]);
        let model = open.0.borrow();
        assert_eq!(model.starts_of(&key(3)), ["s1", "s2"], "no start is made");
        let after_k1 = outs(&model, "s1");
        assert_eq!(after_k1.len(), 2, "{after_k1:?}");
        assert_eq!(
            after_k1[0], "k1",
            "the start's other connection stays first"
        );
        let made = &after_k1[1];
        assert_eq!(
            outs(&model, "s2"),
            ["k2"],
            "the second start is not touched"
        );
        assert_eq!(model.action(made).unwrap().attribute("type"), Some(TAG));
        assert_eq!(
            setting(&model, made, "logical-input-id").as_deref(),
            Some("2")
        );
        assert_eq!(
            setting(&model, made, "logical-input-uid"),
            rows.uid_of(InputType::JoystickButton, 2)
        );
        assert_eq!(
            setting(&model, made, "button-inverted").as_deref(),
            Some("True"),
            "the record's setting"
        );
        assert_eq!(model.binding_undo_label().as_deref(), Some(LABEL));
        assert_eq!(
            model
                .binding_undo_label_in(StepPlace::LogicalDevice)
                .as_deref(),
            Some(LABEL)
        );
        let made = made.clone();
        drop(model);
        let rows_now = links.links_for(InputType::JoystickButton, 2);
        assert_eq!(rows_now.len(), 1);
        assert_eq!(rows_now[0].action_id, made);
        let undone = open.0.borrow_mut().binding_undo().unwrap();
        assert!(undone.is_some(), "one step");
        let model = open.0.borrow();
        assert_eq!(outs(&model, "s1"), ["k1"], "Undo takes the connection back");
        assert!(model.action(&made).is_none(), "and the box");
    }

    /// 16 S134: a control with no binding gets its first one when the link is added; it works as
    /// the control's own type, and one Undo takes all of it back. Old code: the link went into a
    /// new Root list (`library` holds an action, `starts_of` stays empty).
    #[test]
    fn add_link_makes_the_first_binding_when_the_control_has_none() {
        let (open, _links, rows) = links_over(&profile_17("", ""));
        add_links(&open, &rows, LABEL, &[record(7)]);
        {
            let model = open.0.borrow();
            let starts = model.starts_of(&key(7));
            assert_eq!(starts.len(), 1, "{starts:?}");
            let input = model.input(&key(7)).unwrap();
            assert_eq!(input.bindings[0].behavior, "button");
            let made = outs(&model, &starts[0]);
            assert_eq!(made.len(), 1);
            assert_eq!(model.action(&made[0]).unwrap().attribute("type"), Some(TAG));
        }
        add_links(&open, &rows, LABEL, &[record(7)]);
        assert_eq!(
            open.0.borrow().library().len(),
            1,
            "a second add of the same link adds nothing"
        );
        open.0.borrow_mut().binding_undo().unwrap();
        let model = open.0.borrow();
        assert!(model.library().is_empty());
        assert!(model.starts_of(&key(7)).is_empty());
    }

    /// One gesture over several controls is one call and one step: one Undo takes back every
    /// box it added. Old code: one step (and one call) per control.
    #[test]
    fn several_links_of_one_gesture_are_one_step() {
        let text = profile_17(
            &(button(3, &[("s1", &["k1"])]) + &button(4, &[("s2", &[])])),
            &key_box("k1"),
        );
        let (open, _links, rows) = links_over(&text);
        add_links(&open, &rows, LABEL, &[record(3), record(4)]);
        assert_eq!(open.0.borrow().library().len(), 3);
        open.0.borrow_mut().binding_undo().unwrap();
        let model = open.0.borrow();
        assert_eq!(library_ids(&model), ["k1"], "one Undo took back both");
        assert_eq!(outs(&model, "s1"), ["k1"]);
        assert!(outs(&model, "s2").is_empty());
    }

    /// 16 S9, Q7: Remove deletes the link's box with its connections and leaves the boxes after
    /// it, each with its lane; one step, and Undo puts the box and its connections back. Old
    /// code: `remove_link` took an action out of a Root list and its tail with it.
    #[test]
    fn remove_link_leaves_the_boxes_after_it() {
        let text = profile_17(
            &button(3, &[("s1", &["k0", "lnk"])]),
            &(key_box("k0") + &key_box("k1") + &link_box("lnk", 2, "u2", &["k1"])),
        );
        let (open, links, rows) = links_over(&text);
        let writers = links.links_for(InputType::JoystickButton, 2);
        assert_eq!(writers.len(), 1);
        let made = links.link_record(writers[0].handle, "remove");
        assert_eq!(
            (made["op"].as_str(), made["src_id"].as_i64()),
            (Some("remove"), Some(3))
        );
        remove_links(&open, &rows, LABEL, &[made]);
        {
            let model = open.0.borrow();
            assert_eq!(outs(&model, "s1"), ["k0"], "the box left the start");
            assert!(model.action("lnk").is_none(), "the box is gone");
            assert!(model.action("k1").is_some(), "the box after it stays");
            let lane = lane_of(model.action("k1").unwrap()).expect("a lane");
            assert_eq!(
                (lane.mode.as_str(), lane.binding.as_deref()),
                ("Default", Some("s1")),
                "nothing reaches it now: it keeps its start's lane"
            );
            assert_eq!(model.binding_undo_label().as_deref(), Some(LABEL));
        }
        open.0.borrow_mut().binding_undo().unwrap();
        let model = open.0.borrow();
        assert_eq!(outs(&model, "s1"), ["k0", "lnk"]);
        assert_eq!(outs(&model, "lnk"), ["k1"]);
        assert!(lane_of(model.action("k1").unwrap()).is_none());
    }

    /// 09 S26: Delete of a Logical Device control deletes the boxes that write it, from every
    /// hardware input, and leaves the boxes after them and the links to other controls.
    /// Old code: `detach_links` returned page records and took actions out of Root lists.
    #[test]
    fn detach_links_for_a_deleted_control() {
        let text = profile_17(
            &(button(3, &[("s1", &["lnk-a", "k0"])])
                + &button(4, &[("s2", &["lnk-b"])])
                + &button(5, &[("s3", &["other"])])),
            &(key_box("k0")
                + &key_box("k1")
                + &link_box("lnk-a", 2, "u2", &["k1"])
                + &link_box("lnk-b", 2, "u2", &[])
                + &link_box("other", 1, "u1", &[])),
        );
        let (open, _links, rows) = links_over(&text);
        {
            let mut model = open.0.borrow_mut();
            model
                .record_step(StepPlace::LogicalDevice, StepKind::Wiring, "Delete", |m| {
                    super::links::detach_logical_links(
                        m,
                        InputType::JoystickButton,
                        2,
                        &uids_of(&rows),
                    )
                })
                .unwrap();
        }
        let model = open.0.borrow();
        let mut library = library_ids(&model);
        library.sort();
        assert_eq!(
            library,
            ["k0", "k1", "other"],
            "both writers went, k1 stays"
        );
        assert_eq!(outs(&model, "s1"), ["k0"]);
        assert!(outs(&model, "s2").is_empty());
        assert_eq!(
            outs(&model, "s3"),
            ["other"],
            "a link to another control stays"
        );
        assert_eq!(
            model.binding_undo_label().as_deref(),
            Some("Delete"),
            "one step"
        );
    }

    fn golden() -> Value {
        gremlin_core::pyjson::parse(include_str!(
            "../../../../../../test/golden_files/logical_page_links_expected.json"
        ))
        .expect("the golden file reads")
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

    /// Step #28 of the saved calls was an Undo of a removed link that put it back at its old
    /// place (a `child_index` of the old layout); here it is a plain Assign Hardware add, which
    /// puts the link after the start's other connections (16 S134), because Undo is the model's.
    ///
    /// The calls of the old program's link test, replayed over a version 17 profile: the rows
    /// each answers, whether it changed the profile, and the profile after it (the converted
    /// text of the first, then the program's own saved answers; ids are compared by first
    /// appearance).
    #[test]
    fn every_link_call_gives_the_saved_answer_and_profile() {
        crate::test_log::capture_logs();
        let golden = golden();
        let hub: Arc<dyn NoticeHub> = Arc::new(CountHub::default());
        let rows = owner(&hub);
        rows.edit(|r| r.load_dict(&golden["rows"], false));
        let model = model_of(golden["profile"].as_str().unwrap());
        let open = Rc::new(Open(RefCell::new(model)));
        let mut links = ProfileLinks::new(open.clone(), Arc::clone(&rows), Rc::new(NoOsc));
        assert_eq!(
            canon(&open.0.borrow().xml_text()),
            canon(golden["profile"].as_str().unwrap()),
            "the profile reads back as it was written"
        );
        let mut ids: HashMap<String, String> = HashMap::new();
        for (n, step) in golden["steps"].as_array().unwrap().iter().enumerate() {
            let call = &step["call"];
            let name = call[0].as_str().unwrap();
            let at = format!("#{n} {name}");
            let before = open.0.borrow().xml_text();
            let id_arg = |i: usize| {
                let saved = call[i].as_str().unwrap_or_default();
                ids.get(saved).cloned().unwrap_or_else(|| saved.to_owned())
            };
            let record_arg =
                |i: usize| gremlin_core::pyjson::parse(call[i].as_str().unwrap()).unwrap();
            let kind =
                |i: usize| gremlin_core::logical_rows::kind_of(call[i].as_str().unwrap()).unwrap();
            let changed = |open: &Open| open.0.borrow().xml_text() != before;
            match name {
                "links_for" => {
                    let got = links.links_for(kind(1), call[2].as_i64().unwrap());
                    let want = step["ok"].as_array().unwrap();
                    assert_eq!(got.len(), want.len(), "{at}: {got:?}");
                    for (row, want) in got.iter().zip(want) {
                        let mut row = row_json(row);
                        let saved_id = want[6].as_str().unwrap().to_owned();
                        ids.insert(saved_id.clone(), row[6].as_str().unwrap().to_owned());
                        row[6] = json!(saved_id);
                        assert_eq!(&row, want, "{at}");
                    }
                }
                "detach_links" => {
                    let mut model = open.0.borrow_mut();
                    let kind = kind(1);
                    let id = call[2].as_i64().unwrap();
                    model
                        .record_step(StepPlace::LogicalDevice, StepKind::Wiring, "Delete", |m| {
                            super::links::detach_logical_links(m, kind, id, &uids_of(&rows))
                        })
                        .unwrap();
                }
                "add_link" => {
                    add_links(&open, &rows, "Assign Hardware", &[record_arg(1)]);
                    assert_eq!(json!(changed(&open)), step["ok"], "{at}");
                }
                "remove_link" => {
                    remove_links(&open, &rows, "Assign Hardware", &[record_arg(1)]);
                    assert_eq!(json!(changed(&open)), step["ok"], "{at}");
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

/// An Assign Hardware link from an OSC input sets the input's `osc_uid` at once, not only
/// when the profile is saved.
#[test]
fn a_link_from_an_osc_input_sets_its_uid_at_once() {
    crate::test_log::capture_logs();
    let hub: Arc<dyn NoticeHub> = Arc::new(CountHub::default());
    let rows = owner(&hub);
    rows.edit(|r| {
        r.load_dict(&json!({}), false);
    });
    let open = links_boxes::Open(RefCell::new(links_boxes::model_of(
        &links_boxes::profile_17("", ""),
    )));
    let record = json!({
        "guid": OSC_GUID, "src_type": 3, "src_id": 4, "mode": "Default",
        "logical_type": 3, "logical_id": 1,
        "osc_uid": "0123456789abcdef0123456789abcdef",
    });
    links_boxes::add_links(&open, &rows, "Assign Hardware", &[record]);
    let key = gremlin_core::profile_model::InputKey::new(
        OSC_GUID,
        InputType::JoystickButton,
        4,
        "Default",
    );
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

/// B1: an Undo or Redo of a Logical Device page step lands in the rows' owner through the
/// backend's restore, with no page loaded, and the redraw notice goes out once. Fails on the code
/// before the follow-up: only a page registered a restore, so an unloaded page's step was lost.
#[test]
fn the_backend_puts_a_page_step_back_into_the_rows_with_no_page() {
    let hub: Arc<dyn NoticeHub> = Arc::new(CountHub::default());
    let rows = owner(&hub);
    rows.edit(|r| {
        r.create_many(InputType::JoystickButton, 2, "", "").unwrap();
    });
    // The memento the page's step holds: types as `InputType` values.
    let mut before = serde_json::Value::Object(rows.memento_doc());
    if let Some(serde_json::Value::Array(inputs)) = before.get_mut("inputs") {
        for entry in inputs {
            let kind = entry["type"]
                .as_str()
                .and_then(gremlin_core::logical_rows::kind_of);
            if let Some(kind) = kind {
                entry["type"] = serde_json::Value::from(super::type_value(kind));
            }
        }
    }
    let held = rows.ordered().len();
    rows.edit(|r| {
        r.create_many(InputType::JoystickButton, 1, "", "").unwrap();
    });
    assert_eq!(rows.ordered().len(), held + 1);
    let notice = crate::binding_pages::page_restore::RedrawNotice::new();
    let told = Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let count = Arc::clone(&told);
    notice.listen(Arc::new(move || {
        count.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
    }));
    let mut restore = super::restore_maker(Arc::clone(&rows), notice)();
    restore(&before);
    assert_eq!(rows.ordered().len(), held, "the restore put the rows back");
    assert_eq!(told.load(std::sync::atomic::Ordering::SeqCst), 1);
}
