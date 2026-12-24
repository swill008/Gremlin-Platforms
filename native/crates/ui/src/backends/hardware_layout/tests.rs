// SPDX-License-Identifier: GPL-3.0-only

//! The Device Bindings page's Rust backend: its calls against what the old program's HardwareBackend
//! answered over the real module store (`test/golden_files/hardware_page_backend_expected.json`,
//! saved answers, kept by hand), the notes over the open profile, the
//! page's rules over the Rust backend (journey j11's random walk) and two races: a device
//! plugged and unplugged during page edits, and a save during an edit.

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use gremlin_core::modules::guid_key;
use gremlin_core::profile_model::{LoadContext, ProfileModel};
use serde_json::{json, Value};

use super::*;
use crate::backends::held_test_files::{pairs, pairs_json, pending_json, MemFiles};
use crate::backends::test_support::{hub, NoFacts};
use crate::binding_pages::control_layout::ControlLayout;
use crate::binding_pages::hardware_layout::HardwarePage;
use crate::binding_pages::random_walk::{exact, run_all};
use crate::binding_pages::testkit::{FakePage, Log};

// -- fakes -------------------------------------------------------------------------------

type Connected = Rc<RefCell<HashMap<String, bool>>>;

/// The golden's devices: connected unless `connected` says no. With `offline` set, a device
/// that isn't plugged in is answered as the program's owner of its controls does (D-OFFLINE-EDIT).
struct FakeDevices {
    devices: Vec<Value>,
    connected: Connected,
    offline: Rc<std::cell::Cell<bool>>,
}

impl HardwareDevices for FakeDevices {
    fn device(&self, guid: &str) -> Option<DeviceFacts> {
        let d = self
            .devices
            .iter()
            .find(|d| guid_key(d["guid"].as_str().unwrap()) == guid_key(guid))?;
        let name = d["guid"].as_str().unwrap().to_owned();
        if !self.offline.get() && !self.connected.borrow().get(&name).copied().unwrap_or(true) {
            return None;
        }
        let ints = |v: &Value| {
            v.as_array()
                .unwrap()
                .iter()
                .map(|x| x.as_i64().unwrap())
                .collect()
        };
        let mapping = d["mapping"].as_object().cloned();
        Some(DeviceFacts {
            info: DeviceInfo {
                axis_indices: ints(&d["axes"]),
                axis_count: d["axis_count"].as_i64().unwrap(),
                button_count: d["button_count"].as_i64().unwrap(),
                hat_count: d["hat_count"].as_i64().unwrap(),
            },
            uuid: (self.offline.get() || d["nested_uuid"].as_bool().unwrap()).then_some(name),
            names: Rc::new(move |kind, hid| {
                mapping
                    .as_ref()?
                    .get(&format!("{kind}:{hid}"))
                    .and_then(Value::as_str)
                    .map(str::to_owned)
            }),
        })
    }
}

/// No notes (the golden's calls are the store's).
struct NoNotes;

impl HardwareNotes for NoNotes {
    fn item_note(&self, _: Option<&InputKey>, _: Option<&[usize]>) -> String {
        String::new()
    }
    fn sequence_leaves(&self, _: &InputKey, _: usize) -> Vec<Leaf> {
        Vec::new()
    }
}

impl FollowsDevice for FakePage {
    fn set_guid(&self, uuid: &str) {
        self.put(format!("set_guid|{uuid}"));
    }
}

struct World {
    files: Arc<MemFiles>,
    connected: Connected,
    offline: Rc<std::cell::Cell<bool>>,
    hub: Arc<dyn NoticeHub>,
    main: Arc<crate::backends::test_support::TestMain>,
    parts: HardwarePageParts,
}

fn world(devices: &Value) -> World {
    let files = Arc::new(MemFiles::default());
    let connected: Connected = Rc::default();
    let offline: Rc<std::cell::Cell<bool>> = Rc::default();
    let (hub, main) = hub();
    let hub: Arc<dyn NoticeHub> = hub;
    let parts = HardwarePageParts {
        held: Arc::new(HeldLayouts::new(files.clone(), files.clone(), hub.clone())),
        files: files.clone(),
        devices: Rc::new(FakeDevices {
            devices: devices.as_array().unwrap().clone(),
            connected: Rc::clone(&connected),
            offline: Rc::clone(&offline),
        }),
        hub: Arc::clone(&hub),
        redraw: crate::binding_pages::page_restore::RedrawNotice::new(),
    };
    World {
        files,
        connected,
        offline,
        hub,
        main,
        parts,
    }
}

fn backend(w: &World, profile: FakePage) -> RustHardwareBackend<FakePage> {
    // The program's wiring (app install.rs): the place's restore is the backend's (B1).
    profile.keep_backend_restore(&restore_maker(
        Arc::clone(&w.parts.held),
        w.parts.redraw.clone(),
    ));
    install(
        &w.parts,
        profile,
        Box::new(NoNotes),
        EventQueue::new(),
        AnnouncedInputs::default(),
    )
}

fn plain_profile() -> FakePage {
    let log: Log = Rc::new(RefCell::new(Vec::new()));
    FakePage::new(
        &json!({"guid": "11111111-1111-1111-1111-111111111111"}),
        log,
    )
}

// -- the calls against the old program ------------------------------------------------------------

fn golden() -> Value {
    gremlin_core::pyjson::parse(include_str!(
        "../../../../../../test/golden_files/hardware_page_backend_expected.json"
    ))
    .expect("the golden file reads")
}

#[test]
fn every_call_gives_python_s_answer_notices_and_held_layouts() {
    let golden = golden();
    let mut checked = 0;
    for (walk, steps) in golden["walks"].as_object().unwrap() {
        let w = world(&golden["devices"]);
        let mut b = backend(&w, plain_profile());
        let told: Arc<Mutex<Vec<Value>>> = Arc::default();
        let sink = Arc::clone(&told);
        w.parts.held.add_listener(Arc::new(move |what, guid| {
            sink.lock().unwrap().push(json!([what, guid]));
        }));
        for (n, step) in steps.as_array().unwrap().iter().enumerate() {
            let call = &step["call"];
            let at = format!("{walk} #{n} {call}");
            let text = |i: usize| call[i].as_str().unwrap_or_default().to_owned();
            told.lock().unwrap().clear();
            let got = match call[0].as_str().unwrap() {
                "device_info" => b.device_info(&text(1)).map_or(Value::Null, |d| {
                    json!([d.axis_indices, d.axis_count, d.button_count, d.hat_count])
                }),
                "device_uuid" => b.device_uuid(&text(1)).map_or(Value::Null, |u| json!(u)),
                "claim" => {
                    let c = b.claim(&text(1), &text(2));
                    json!([
                        c.ids.iter().map(|(k, v)| json!([k, v])).collect::<Vec<_>>(),
                        c.friendly
                            .iter()
                            .map(|(k, i, n)| json!([k, i, n]))
                            .collect::<Vec<_>>(),
                    ])
                }
                "mapping_name" => b
                    .mapping_name(&text(1), &text(2), call[3].as_i64().unwrap())
                    .map_or(Value::Null, |n| json!(n)),
                "plain_name" => json!(b.plain_name(&text(1), call[2].as_i64().unwrap())),
                "layout_for" => {
                    let l = b.layout_for(&text(1), &text(2));
                    json!([l.groups, l.order, pairs_json(&l.group_of)])
                }
                "pending_names" => b
                    .pending_names(&text(1))
                    .map_or(Value::Null, |n| pairs_json(&n)),
                "set_pending" => {
                    let layout = KeyLayout {
                        groups: call[2]
                            .as_array()
                            .unwrap()
                            .iter()
                            .map(|g| g.as_str().unwrap().to_owned())
                            .collect(),
                        order: call[3]
                            .as_array()
                            .unwrap()
                            .iter()
                            .map(|g| g.as_str().unwrap().to_owned())
                            .collect(),
                        group_of: dict_of(&pairs(&call[4])),
                    };
                    b.set_pending(&text(1), &layout, &pairs(&call[5]), &text(6));
                    Value::Null
                }
                "set_pending_name" => {
                    w.parts
                        .held
                        .set_pending_name(&text(1), &text(2), &text(3), &text(4));
                    Value::Null
                }
                "friendly_name_for" => {
                    json!(w.parts.held.friendly_name_for(&text(1), &text(2), &text(3)))
                }
                "write_file" => {
                    w.files.write_text(&text(1), &text(2));
                    Value::Null
                }
                "delete_file" => {
                    w.files.delete(&text(1));
                    Value::Null
                }
                "discard" => {
                    w.parts.held.discard_pending(&text(1));
                    Value::Null
                }
                "connect" => {
                    let device = golden["devices"]
                        .as_array()
                        .unwrap()
                        .iter()
                        .find(|d| guid_key(d["guid"].as_str().unwrap()) == guid_key(&text(1)))
                        .unwrap()["guid"]
                        .as_str()
                        .unwrap()
                        .to_owned();
                    w.connected
                        .borrow_mut()
                        .insert(device, call[2].as_bool().unwrap());
                    Value::Null
                }
                other => panic!("unknown call {other}"),
            };
            assert_eq!(got, step["ok"], "{at}: answer");
            assert_eq!(
                Value::Array(told.lock().unwrap().clone()),
                step["events"],
                "{at}: notices"
            );
            assert_eq!(
                json!(w.parts.held.has_pending()),
                step["has_pending"],
                "{at}: has_pending"
            );
            for (key, want) in step["held"].as_object().unwrap() {
                assert_eq!(pending_json(&w.parts.held, key), *want, "{at}: held {key}");
            }
            checked += 1;
        }
    }
    assert!(checked >= 700, "{checked}");
}

/// `dict(pairs)`: a key given twice keeps its first place and its last value.
fn dict_of(list: &[(String, String)]) -> Vec<(String, String)> {
    let mut out: Vec<(String, String)> = Vec::new();
    for (k, v) in list {
        match out.iter_mut().find(|(n, _)| n == k) {
            Some(e) => e.1.clone_from(v),
            None => out.push((k.clone(), v.clone())),
        }
    }
    out
}

// -- the page's signals, edit, notices ---------------------------------------------------

#[test]
fn the_page_says_its_signals_and_announces_an_input_through_the_hub() {
    let golden = golden();
    let w = world(&golden["devices"]);
    let queue = EventQueue::new();
    let inputs = AnnouncedInputs::default();
    let b = install(
        &w.parts,
        plain_profile(),
        Box::new(NoNotes),
        queue.clone(),
        Rc::clone(&inputs),
    );
    let heard: Arc<Mutex<Vec<i32>>> = Arc::default();
    let sink = Arc::clone(&heard);
    w.hub.subscribe(
        Topic::InputItemChanged,
        Delivery::Auto,
        Arc::new(move |notice| {
            if let Notice::InputItemChanged(i) = notice {
                sink.lock().unwrap().push(*i);
            }
        }),
    );
    b.hardware_event(&HardwareEvent::FiltersChanged);
    b.hardware_event(&HardwareEvent::DeviceChanged);
    assert_eq!(queue.len(), 2);
    b.hardware_event(&HardwareEvent::InputItemChanged(7));
    b.hardware_event(&HardwareEvent::InputItemChanged(2));
    assert_eq!(queue.len(), 4, "each announcement waits as a page signal");
    assert!(
        heard.lock().unwrap().is_empty(),
        "nothing is sent until the model asks"
    );
    assert_eq!(b.emit_next_announced(), Some(7));
    assert_eq!(b.emit_next_announced(), Some(2));
    assert_eq!(b.emit_next_announced(), None);
    assert_eq!(*heard.lock().unwrap(), [7, 2]);
    assert_eq!(b.type_filter_names().len(), 8);
    assert_eq!(b.type_filter_names()[0], "All types");
    assert_eq!(b.plain_name("axis", 1), "X Axis");
    assert_eq!(b.plain_name("hat", 2), "Hat 2");
    assert_eq!(b.plain_name("button", 5), "Button 5");
}

#[test]
fn the_pages_own_notices_reach_its_model() {
    struct Sink(Mutex<Vec<String>>);
    impl HardwareSink for Sink {
        fn pending(&self, what: &str, guid: &str) {
            self.0
                .lock()
                .unwrap()
                .push(format!("pending {what} {guid}"));
        }
        fn input_changed(&self, index: i64) {
            self.0.lock().unwrap().push(format!("input {index}"));
        }
        fn config_changed(&self) {
            self.0.lock().unwrap().push("config".into());
        }
    }
    let golden = golden();
    let w = world(&golden["devices"]);
    let sink = Arc::new(Sink(Mutex::default()));
    let followed = follow(&*w.hub, &w.parts.held, sink.clone());
    w.hub.send(Notice::InputItemChanged(4), Origin::Rust);
    w.hub
        .send(Notice::Plain(Topic::ConfigChanged), Origin::Rust);
    w.hub
        .send(Notice::Plain(Topic::ProfileChanged), Origin::Rust);
    w.parts.held.set_pending_name(
        "11111111-1111-1111-1111-111111111111",
        "button:1",
        "Fire",
        "Stick",
    );
    w.parts.held.discard_pending("");
    w.main.run_pending();
    assert_eq!(
        *sink.0.lock().unwrap(),
        [
            "input 4",
            "config",
            "pending changed 11111111-1111-1111-1111-111111111111",
            "pending discarded "
        ]
    );
    unfollow(&*w.hub, &w.parts.held, followed);
    w.hub.send(Notice::InputItemChanged(5), Origin::Rust);
    w.parts.held.discard_pending("");
    w.main.run_pending();
    assert_eq!(sink.0.lock().unwrap().len(), 4, "unfollowed: nothing more");
}

#[test]
fn the_profile_follows_the_device_the_page_loads() {
    let golden = golden();
    let w = world(&golden["devices"]);
    let log: Log = Rc::new(RefCell::new(Vec::new()));
    let profile = FakePage::new(
        &json!({"guid": "11111111-1111-1111-1111-111111111111"}),
        Rc::clone(&log),
    );
    let b = backend(&w, profile);
    b.follow_device("22222222-2222-2222-2222-222222222222");
    assert!(log
        .borrow()
        .iter()
        .any(|l| l == "set_guid|22222222-2222-2222-2222-222222222222"));
}

// -- the notes over the open profile -----------------------------------------------------

mod notes_over_the_profile {
    use crate::backends::logical_layout::ProfileModels;
    use gremlin_core::binding_summary;
    use gremlin_core::profile_model::InputKey as ProfileKey;

    use super::*;

    struct Open(RefCell<ProfileModel>);

    impl ProfileModels for Open {
        fn with_profile(&self, f: &mut dyn FnMut(Option<&mut ProfileModel>)) {
            f(Some(&mut self.0.borrow_mut()));
        }
    }

    struct Closed;

    impl ProfileModels for Closed {
        fn with_profile(&self, f: &mut dyn FnMut(Option<&mut ProfileModel>)) {
            f(None);
        }
    }

    fn model() -> ProfileModel {
        crate::binding_pages::testkit::ensure_registry();
        let text = include_str!("../../../../../../test/golden_files/profile/actions_all.xml");
        ProfileModel::load(
            text.trim_start_matches('\u{feff}'),
            None,
            &LoadContext::default(),
        )
        .unwrap()
    }

    #[test]
    fn every_input_reads_as_binding_summary_does() {
        crate::test_log::capture_logs();
        let model = model();
        let direct = model.document().clone();
        let facts = NoFacts;
        let notes = ProfileNotes::new(Rc::new(Open(RefCell::new(model))), Rc::new(NoFacts));
        let mut leaves_seen = 0;
        for item in &direct.inputs {
            let key = ProfileKey::of(item);
            let real = InputKey {
                device: key.device_id.clone(),
                kind: key.input_type,
                id: key.input_id,
                mode: key.mode.clone(),
            };
            let want_note = binding_summary::item_note(&direct, item, None);
            assert_eq!(notes.item_note(Some(&real), None), want_note);
            assert_eq!(
                notes.item_note(Some(&real), Some(&[0])),
                binding_summary::item_note(&direct, item, Some(&[0]))
            );
            for index in 0..item.bindings.len() {
                let want = binding_summary::binding_leaves(&facts, &direct, item, index).unwrap();
                leaves_seen += want.len();
                assert_eq!(notes.sequence_leaves(&real, index), want);
            }
            // Past the last binding: the old program's out-of-range error, logged, nothing answered.
            let past = item.bindings.len();
            assert!(notes.sequence_leaves(&real, past).is_empty());
        }
        assert!(leaves_seen > 20, "{leaves_seen}");
        assert!(crate::test_log::lines()
            .iter()
            .any(|l| l
                == "ERROR: Device Bindings page: sequence_leaves raised: out of range: no binding at that place"));
    }

    #[test]
    fn no_input_and_no_profile_answer_as_python_does() {
        let key = InputKey {
            device: "11111111-1111-4111-8111-111111111111".into(),
            kind: gremlin_core::event::InputType::JoystickButton,
            id: 99,
            mode: "Default".into(),
        };
        for profile in [
            Rc::new(Open(RefCell::new(model()))) as Rc<dyn ProfileModels>,
            Rc::new(Closed),
        ] {
            let notes = ProfileNotes::new(profile, Rc::new(NoFacts));
            assert_eq!(notes.item_note(Some(&key), None), "");
            assert_eq!(notes.item_note(None, None), "");
            assert!(notes.sequence_leaves(&key, 0).is_empty());
        }
    }
}

// -- journey j11 over the Rust backend ---------------------------------------------------

const DEV: &str = "11111111-1111-1111-1111-111111111111";

/// The old page golden's device: its axes, claim, names and layout, as a module file and a
/// device list.
fn scenario_world() -> (World, Value) {
    let g: Value = serde_json::from_str(include_str!(
        "../../binding_pages/hardware_layout/testdata/golden.json"
    ))
    .unwrap();
    let setup = g["scenarios"]
        .as_array()
        .unwrap()
        .iter()
        .find(|s| s["name"] == "edits_and_undo")
        .unwrap()["setup"]
        .clone();
    let d = &setup["devices"][DEV];
    let devices = json!([{
        "guid": DEV, "axes": d["axes"], "axis_count": d["axis_count"],
        "button_count": d["button_count"], "hat_count": d["hat_count"],
        "nested_uuid": false, "mapping": setup["mapping"],
    }]);
    let w = world(&devices);
    let ids = &setup["doc"]["ids"];
    w.files.write_text(
        DEV,
        &json!({
            "claim": {"axes": ids["axis"], "buttons": ids["button"], "hats": ids["hat"],
                      "friendly": setup["doc"]["friendly"]},
            "layout": setup["layout"],
        })
        .to_string(),
    );
    (w, setup)
}

fn page_over(
    w: &World,
    setup: &Value,
) -> ControlLayout<HardwarePage<RustHardwareBackend<FakePage>>> {
    let log: Log = Rc::new(RefCell::new(Vec::new()));
    let mut sc = setup.clone();
    sc["guid"] = json!(DEV);
    let mut profile = FakePage::new(&sc, log);
    profile.state.strict_library = true;
    let mut m = ControlLayout::new(HardwarePage::new(backend(w, profile)));
    m.set_device(DEV, "Stick");
    m
}

#[test]
fn random_walk_over_the_rust_backend() {
    let counts = run_all(
        "Device Bindings (Rust backend)",
        || {
            let (w, setup) = scenario_world();
            let m = page_over(&w, &setup);
            assert!(m.parent_count() > 5, "the walk has inputs to work on");
            m
        },
        |_m, _rng| {
            // The Device Bindings page has no Add: its inputs come with the device.
            Ok(())
        },
        exact,
    );
    assert!(counts.steps >= crate::binding_pages::random_walk::STEPS);
}

// -- races -------------------------------------------------------------------------------

/// A device plugged and unplugged by another thread's flag while the page edits: whatever
/// the device did last, the page's rows follow it at the next change notice, and what was held
/// meanwhile is not lost.
#[test]
fn race_a_device_plugged_and_unplugged_during_page_edits() {
    let (w, setup) = scenario_world();
    // The device has a module: unplugged it is still answered (D-OFFLINE-EDIT).
    w.offline.set(true);
    let mut m = page_over(&w, &setup);
    let plugged = Arc::new(AtomicBool::new(true));
    let stop = Arc::new(AtomicBool::new(false));
    let flips = Arc::new(AtomicUsize::new(0));
    let (p, s, f) = (Arc::clone(&plugged), Arc::clone(&stop), Arc::clone(&flips));
    let flipper = gremlin_core::threads::start(
        "hw-page-plug",
        move || {
            while !s.load(Ordering::SeqCst) {
                p.fetch_xor(true, Ordering::SeqCst);
                f.fetch_add(1, Ordering::SeqCst);
                std::thread::yield_now();
            }
        },
        None,
    )
    .expect("a thread");
    let full = m.parent_count();
    for round in 0..60 {
        // The device list as the page's world sees it this instant.
        w.connected
            .borrow_mut()
            .insert(DEV.to_owned(), plugged.load(Ordering::SeqCst));
        m.on_devices_changed();
        let here = m.parent_count();
        assert_eq!(
            here, full,
            "round {round}: every input stays, plugged or not"
        );
        {
            let key = m.key_at(0);
            let _ = m.set_user_name(&key, &format!("Name {round}"));
            let _ = m.undo();
            let _ = m.redo();
        }
        // Held edits stay held through it.
        w.parts
            .held
            .set_pending_name(DEV, "button:1", &format!("Fire {round}"), "Stick");
    }
    while flips.load(Ordering::SeqCst) < 20 {
        std::thread::yield_now();
    }
    stop.store(true, Ordering::SeqCst);
    assert!(
        flipper.wait(Duration::from_secs(20)),
        "the plug thread stopped"
    );
    // The last state: plugged, and the page reloads at the next notice.
    w.connected.borrow_mut().insert(DEV.to_owned(), true);
    m.reload();
    assert_eq!(m.parent_count(), full, "plugged again: every input is back");
    assert_eq!(
        w.parts.held.pending_layout(DEV).unwrap().names,
        [("button:1".to_owned(), "Fire 59".to_owned())],
        "the held name is the last one set"
    );
    w.connected.borrow_mut().insert(DEV.to_owned(), false);
    m.on_devices_changed();
    assert_eq!(m.parent_count(), full, "unplugged: the rows stay");
    m.reload();
    assert_eq!(
        m.parent_count(),
        full,
        "unplugged at a reload: a device with a module keeps every row (D-OFFLINE-EDIT)"
    );
}

/// A device with no module answers nothing when it isn't plugged in: no rows (the old rule).
#[test]
fn an_unplugged_device_with_no_module_still_has_no_rows() {
    let (w, setup) = scenario_world();
    let mut m = page_over(&w, &setup);
    assert!(m.parent_count() > 0);
    w.connected.borrow_mut().insert(DEV.to_owned(), false);
    m.reload();
    assert_eq!(m.parent_count(), 0);
}

/// File > Save Profile on another thread while the page edits and hears the notices on its own
/// thread: the file and the held layout are never torn, nothing waits forever, and the page ends
/// up showing what a fresh page over the same files shows.
#[test]
fn race_a_save_during_a_page_edit() {
    let (w, setup) = scenario_world();
    let mut m = page_over(&w, &setup);
    let told: Arc<Mutex<Vec<(String, String)>>> = Arc::default();
    let sink = Arc::clone(&told);
    w.parts.held.add_listener(Arc::new(move |what, guid| {
        sink.lock()
            .unwrap()
            .push((what.to_owned(), guid.to_owned()));
    }));
    let untouched = w.files.doc(DEV, "Stick").unwrap()["layout"].clone();
    let held = Arc::clone(&w.parts.held);
    let saved = Arc::new(AtomicUsize::new(0));
    let stop = Arc::new(AtomicBool::new(false));
    let (n, s) = (Arc::clone(&saved), Arc::clone(&stop));
    let saver = gremlin_core::threads::start(
        "hw-page-save",
        move || {
            // At most 40 saves (each one is a notice the page
            // reads its rows again for).
            while !s.load(Ordering::SeqCst) && n.load(Ordering::SeqCst) < 40 {
                held.save_pending("Device Bindings").unwrap();
                n.fetch_add(1, Ordering::SeqCst);
                std::thread::yield_now();
            }
        },
        None,
    )
    .expect("a thread");
    let heard = std::cell::Cell::new(0);
    let drain = |m: &mut ControlLayout<_>| {
        // The notices the page heard from the other thread, on this one.
        let pending = std::mem::take(&mut *told.lock().unwrap());
        for (what, guid) in pending {
            m.on_pending(&what, &guid);
            heard.set(heard.get() + 1);
        }
    };
    for round in 0..50 {
        let _ = m.add_group(&format!("Mine {round}"));
        let key = m.key_at(0);
        let _ = m.set_user_name(&key, &format!("N{round}"));
        drain(&mut m);
        // The layout the owner shows, and the file, are always one whole layout.
        let layout = w.parts.held.layout_for(DEV, "Stick");
        for (_, group) in &layout.group_of {
            assert!(
                layout.groups.contains(group),
                "round {round}: torn {layout:?}"
            );
        }
        let file = w.files.doc(DEV, "Stick").unwrap();
        let on_file = gremlin_core::held_layouts::normalize_layout(&file["layout"]).to_value();
        assert!(
            file["layout"] == on_file || file["layout"] == untouched,
            "round {round}: the file's layout is the one it began with or a whole saved one"
        );
        std::thread::yield_now();
    }
    while saved.load(Ordering::SeqCst) < 3 {
        std::thread::yield_now();
    }
    stop.store(true, Ordering::SeqCst);
    assert!(
        saver.wait(Duration::from_secs(20)),
        "the save thread stopped"
    );
    drain(&mut m);
    assert!(heard.get() > 0);
    // A last save from here, then one more notice settles the page on the final state.
    w.parts.held.save_pending("Device Bindings").unwrap();
    assert!(!w.parts.held.has_pending());
    drain(&mut m);
    m.on_pending("saved", "");
    let fresh = page_over(&w, &setup);
    assert_eq!(
        m.groups(),
        fresh.groups(),
        "the page shows what the file says"
    );
    assert_eq!(m.parent_titles(), fresh.parent_titles());
}

// -- over the real profile questions (PG-P's RustLayoutProfile) ----------------------------

mod over_the_real_profile {
    use gremlin_core::library_profiles::OpenProfile;

    use super::*;
    use crate::backends::layout_profile::test_world::{repo_file, tell_page, Modes, TestWorld};
    use crate::backends::logical_layout::ProfileModels;

    const STICK: &str = "11111111-1111-4111-8111-111111111111";

    /// The open profile of a [`TestWorld`] for the notes.
    struct Open(Arc<TestWorld>);

    impl ProfileModels for Open {
        fn with_profile(&self, f: &mut dyn FnMut(Option<&mut ProfileModel>)) {
            self.0.with(f);
        }
    }

    type Page = ControlLayout<
        HardwarePage<RustHardwareBackend<crate::backends::layout_profile::RustLayoutProfile>>,
    >;

    fn page() -> Page {
        world_and_page().1
    }

    fn world_and_page() -> (Arc<TestWorld>, Page) {
        let xml = repo_file("test/golden_files/profile/actions_all.xml");
        world_over(&xml, 8, Arc::new(NoFacts))
    }

    /// The page over the profile `xml` of the device with `buttons` buttons, answered by `facts`.
    /// The device has 4 axes and 1 hat when `buttons` is 8 (the golden profile's stick), else no
    /// axes or hats.
    fn world_over(
        xml: &str,
        buttons: i64,
        facts: Arc<dyn gremlin_core::usages::UsageFacts + Send + Sync>,
    ) -> (Arc<TestWorld>, Page) {
        let (axes, hats) = if buttons == 8 { (4, 1) } else { (0, 0) };
        let devices = json!([{
            "guid": STICK, "axes": (1..=axes).collect::<Vec<i64>>(), "axis_count": axes,
            "button_count": buttons, "hat_count": hats, "nested_uuid": false, "mapping": null,
        }]);
        let w = world(&devices);
        w.files.write_text(
            STICK,
            &json!({"claim": {"axes": (1..=axes).collect::<Vec<i64>>(),
                              "buttons": (1..=buttons).collect::<Vec<i64>>(),
                              "hats": (1..=hats).collect::<Vec<i64>>()}})
            .to_string(),
        );
        let tw = TestWorld::from_xml(xml);
        tw.set_facts(facts);
        let notes = ProfileNotes::new(Rc::new(Open(Arc::clone(&tw))), Rc::new(NoFacts));
        // The program's wiring (app install.rs): the backend's restore is kept first (B1).
        let profile = tw.profile(STICK);
        crate::backends::hardware_layout::keep_restore(&profile, &w.parts);
        let b = install(
            &w.parts,
            profile,
            Box::new(notes),
            EventQueue::new(),
            AnnouncedInputs::default(),
        );
        let mut m = ControlLayout::new(HardwarePage::new(b));
        m.set_device(STICK, "Stick");
        (tw, m)
    }

    /// Gripe 86 with 112: the one Undo list's steps agree with Undo and Redo in Manage Modes. A
    /// step puts its binding back in the mode as it is called then, its Change Mode actions
    /// name modes that exist, and a deleted mode takes the steps with it.
    #[test]
    fn the_binding_steps_follow_undo_and_redo_of_a_mode_s_rename() {
        use crate::profile_qml::modes::ModeHierarchy as Manage;
        use gremlin_core::event::InputType;
        use gremlin_core::profile_model::InputKey as CoreKey;

        let (tw, mut m) = world_and_page();
        let port = Modes(Arc::clone(&tw));
        // Button 3 is bound in Combat, button 1 in Default switches to Combat.
        let bound = |button: i64, mode: &str| {
            let key = CoreKey::new(STICK, InputType::JoystickButton, button, mode);
            tw.run_model(|p| p.input_snapshot(&key))
                .unwrap()
                .map(|s| s.actions.concat())
        };
        let start = (bound(1, "Default").unwrap(), bound(3, "Combat").unwrap());
        assert!(start.0.contains("<value>Combat</value>"));
        assert!(m.delete_actions("parent:button:1").unwrap());
        m.set_mode("Combat");
        assert!(m.delete_actions("parent:button:3").unwrap());
        assert_eq!((bound(1, "Default"), bound(3, "Combat")), (None, None));

        tell_page(
            &mut m,
            Manage.rename_mode(&port, "Combat", "Fight").unwrap(),
        );
        m.undo().unwrap();
        m.undo().unwrap();
        assert!(bound(3, "Fight").unwrap().contains("<value>Fight</value>"));
        let target = bound(1, "Default").unwrap();
        assert!(target.contains("<value>Fight</value>"), "{target}");
        assert!(!target.contains("<value>Combat</value>"), "{target}");

        // Undo of the rename, then the page's Redo and Undo.
        tell_page(&mut m, Manage.undo(&port));
        assert_eq!(bound(3, "Fight"), None);
        m.redo().unwrap();
        m.redo().unwrap();
        assert_eq!((bound(1, "Default"), bound(3, "Combat")), (None, None));
        m.undo().unwrap();
        m.undo().unwrap();
        assert_eq!(
            (bound(1, "Default").unwrap(), bound(3, "Combat").unwrap()),
            start
        );

        // Redo of the rename.
        tell_page(&mut m, Manage.redo(&port));
        m.redo().unwrap();
        m.redo().unwrap();
        m.undo().unwrap();
        assert!(bound(3, "Fight").is_some());
        let modes = tw.run_model(|p| p.mode_names()).unwrap();
        let lost = tw
            .run_model(|p| p.inputs().filter(|i| !modes.contains(&i.mode)).count())
            .unwrap();
        assert_eq!(lost, 0, "no input in a mode that isn't there");

        // A delete takes the page's steps along, also when it is redone.
        tell_page(&mut m, Manage.delete_mode(&port, "Fight").unwrap());
        assert!(!m.can_undo() && !m.can_redo());
        tell_page(&mut m, Manage.undo(&port));
        assert!(bound(3, "Fight").is_some());
        m.set_mode("Fight");
        assert!(m.delete_actions("parent:button:3").unwrap());
        m.undo().unwrap();
        assert!(m.can_redo());
        tell_page(&mut m, Manage.redo(&port));
        assert!(!m.can_undo() && !m.can_redo());
    }

    #[test]
    fn the_page_shows_the_profile_s_bindings_and_follows_the_device() {
        let m = page();
        assert_eq!(m.parent_count(), 13, "4 axes, 8 buttons and a hat");
        assert!(m.page.b.profile().has_profile());
        assert!(
            !m.page.b.device_bound_modes().is_empty(),
            "the profile follows the device"
        );
    }

    /// Fails on the old code (2 snapshots per build, read off `CountingFacts`: `rebuild_rows` made
    /// one `AskOnce` for the scans and `leaves_of` another for the Output choices; it compiles
    /// there): a build of Device Bindings' rows over the real profile takes ONE snapshot of the
    /// program, for 3 rows and for 12.
    #[test]
    fn a_build_takes_one_snapshot_of_the_program_for_every_row_and_the_output_choices() {
        use crate::backends::device_map_pairing::count_facts::CountingFacts;
        use crate::backends::layout_profile::test_world::button_rows_profile;
        for rows in [3, 12] {
            let facts = Arc::new(CountingFacts::new());
            let (_tw, mut m) = world_over(
                &button_rows_profile(STICK, rows),
                rows as i64,
                facts.clone(),
            );
            assert_eq!(m.parent_count(), rows, "a row for each button");
            facts.reset();
            m.rebuild();
            assert_eq!(
                facts.snapshots(),
                1,
                "{rows} rows: one snapshot for the scans, the leaves and the Output choices"
            );
            m.rebuild();
            assert_eq!(
                facts.snapshots(),
                2,
                "{rows} rows: the next build snapshots afresh"
            );
            assert!(
                !m.page.dest_choices().is_empty(),
                "the Output choices are still made"
            );
        }
    }

    #[test]
    fn random_walk_over_the_real_profile_questions() {
        let counts = run_all(
            "Device Bindings (real profile)",
            page,
            |_m, _rng| Ok(()),
            exact,
        );
        assert!(counts.steps >= crate::binding_pages::random_walk::STEPS);
    }
}

/// B1: an Undo or Redo of a page step lands in the device's held layout through the backend's
/// restore, with no page loaded, and the redraw notice goes out once. Fails on the code before
/// the follow-up: only a page registered a restore, so an unloaded page's step was lost.
#[test]
fn the_backend_puts_a_page_step_back_into_the_held_layout_with_no_page() {
    let golden = golden();
    let w = world(&golden["devices"]);
    let notice = crate::binding_pages::page_restore::RedrawNotice::new();
    let told = Arc::new(AtomicUsize::new(0));
    let count = Arc::clone(&told);
    notice.listen(Arc::new(move || {
        count.fetch_add(1, Ordering::SeqCst);
    }));
    let mut restore = restore_maker(Arc::clone(&w.parts.held), notice)();
    restore(&json!({
        "guid": DEV,
        "device_name": "Stick",
        "layout": {"groups": ["Grip"], "order": ["button:1"], "group_of": {"button:1": "Grip"}},
        "names": {"button:1": "Fire"},
    }));
    let held = w
        .parts
        .held
        .pending_layout(DEV)
        .expect("the layout was held");
    assert_eq!(held.names, [("button:1".to_owned(), "Fire".to_owned())]);
    assert_eq!(told.load(Ordering::SeqCst), 1, "the notice went out once");
}
