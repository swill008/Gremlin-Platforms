// SPDX-License-Identifier: GPL-3.0-only

//! The Keyboard page's Rust backend: its calls against what the old program's KeyboardBackend answered
//! over the real module store and a fake key layout
//! (`test/golden_files/keyboard_page_backend_expected.json`, saved answers, kept by hand), the page's signals and notes, the page's rules
//! over the Rust backend (journey j11's random walk, over the real profile questions too) and
//! a race: a save, a discard and a key layout change during page edits.

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use gremlin_core::held_layouts::LayoutFiles;
use gremlin_core::keys::KeyLayout as CoreKeyLayout;
use gremlin_core::modules::guid_key;
use gremlin_core::notices::NoticeHub;
use serde_json::{json, Value};

use super::*;
use crate::backends::held_test_files::{pairs, pairs_json, pending_json, MemFiles};
use crate::backends::test_support::hub;
use crate::binding_pages::control_layout::{ControlLayout, Event};
use crate::binding_pages::keyboard_layout::{key_id, key_row, KeyboardPage};
use crate::binding_pages::random_walk::{exact, run_all};
use crate::binding_pages::testkit::{FakePage, Log};

const STICK: &str = "11111111-1111-1111-1111-111111111111";

// -- fakes -------------------------------------------------------------------------------

/// The golden's key layout: a scan code (or `0xE0 << 8 | scan code`) to its virtual key, a
/// virtual key to its text. Flipping `other` answers from a second table, as a changed Windows
/// keyboard layout would.
struct FakeLayout {
    vk: HashMap<u32, u32>,
    text: HashMap<u32, String>,
    other: AtomicBool,
}

impl FakeLayout {
    fn from_golden(table: &Value) -> Arc<Self> {
        let num = |v: &Value| -> HashMap<u32, Value> {
            v.as_object()
                .unwrap()
                .iter()
                .map(|(k, v)| (k.parse().unwrap(), v.clone()))
                .collect()
        };
        Arc::new(Self {
            vk: num(&table["vk"])
                .into_iter()
                .map(|(k, v)| (k, u32::try_from(v.as_u64().unwrap()).unwrap()))
                .collect(),
            text: num(&table["text"])
                .into_iter()
                .map(|(k, v)| (k, v.as_str().unwrap().to_owned()))
                .collect(),
            other: AtomicBool::new(false),
        })
    }
}

impl CoreKeyLayout for FakeLayout {
    fn scan_to_virtual(&self, value: u32) -> u32 {
        // The second table moves every key to the next virtual key.
        let vk = self.vk.get(&value).copied().unwrap_or(0xFF);
        if vk != 0xFF && self.other.load(Ordering::SeqCst) {
            vk + 0x100
        } else {
            vk
        }
    }
    fn virtual_to_scan(&self, _: u32) -> u32 {
        0
    }
    fn vk_key_scan(&self, _: char) -> i16 {
        -1
    }
    fn to_unicode(&self, virtual_code: u32) -> Option<String> {
        self.text.get(&virtual_code).cloned()
    }
}

/// The notes asked for, and what they answered.
struct NoteLog(Rc<RefCell<Vec<Option<InputKey>>>>);

impl KeyboardNotes for NoteLog {
    fn item_note(&self, real: Option<&InputKey>) -> String {
        self.0.borrow_mut().push(real.cloned());
        real.map(|k| format!("note of {}", k.id))
            .unwrap_or_default()
    }
}

struct World {
    files: Arc<MemFiles>,
    layout: Arc<FakeLayout>,
    follow: Arc<Mutex<[bool; 3]>>,
    parts: KeyboardPageParts,
}

fn world(layout_table: &Value) -> World {
    let files = Arc::new(MemFiles::default());
    let (hub, _main) = hub();
    let hub: Arc<dyn NoticeHub> = hub;
    let layout = FakeLayout::from_golden(layout_table);
    let follow = Arc::new(Mutex::new([true, false, false]));
    let source = Arc::clone(&follow);
    let parts = KeyboardPageParts {
        held: Arc::new(HeldLayouts::new(files.clone(), files.clone(), hub.clone())),
        keys: Arc::new(Mutex::new(KeyTables::new())),
        layout: layout.clone(),
        follow: Arc::new(move || {
            let [input_highlighting, suspended, runtime_active] = *source.lock().unwrap();
            FollowState {
                input_highlighting,
                suspended,
                runtime_active,
            }
        }),
        redraw: crate::binding_pages::page_restore::RedrawNotice::new(),
    };
    World {
        files,
        layout,
        follow,
        parts,
    }
}

use gremlin_core::keys::KeyTables;

/// The profile fake with the given keys (`None`: no profile open).
fn profile_of(codes: Option<&[Code]>) -> FakePage {
    let log: Log = Rc::new(RefCell::new(Vec::new()));
    let inputs: Vec<Value> = codes
        .unwrap_or_default()
        .iter()
        .map(|c| json!({"kind": "key", "id": key_id(c.0, c.1), "mode": "Default", "sequences": []}))
        .collect();
    FakePage::new(
        &json!({"guid": KEYBOARD_GUID, "inputs": inputs, "profile": codes.is_some()}),
        log,
    )
}

fn backend(w: &World, profile: FakePage) -> RustKeyboardBackend<FakePage> {
    // The program's wiring (app install.rs): the place's restore is the backend's (B1).
    profile.keep_backend_restore(&super::restore_maker(
        Arc::clone(&w.parts.held),
        w.parts.redraw.clone(),
    ));
    install(
        &w.parts,
        profile,
        Box::new(NoteLog(Rc::default())),
        EventQueue::new(),
    )
}

/// Counts the models' "read the layout again" cues.
struct Reloads(AtomicUsize);

impl KeyboardSink for Reloads {
    fn layout_reloaded(&self) {
        self.0.fetch_add(1, Ordering::SeqCst);
    }
}

// -- the calls against the old program ------------------------------------------------------------

fn golden() -> Value {
    gremlin_core::pyjson::parse(include_str!(
        "../../../../../../test/golden_files/keyboard_page_backend_expected.json"
    ))
    .expect("the golden file reads")
}

fn code_of(call: &Value) -> Code {
    (call[1].as_i64().unwrap(), call[2].as_bool().unwrap())
}

#[test]
fn every_call_gives_python_s_answer_notices_and_held_layouts() {
    let golden = golden();
    assert_eq!(golden["keyboard_guid"], KEYBOARD_GUID);
    let mut checked = 0;
    let mut reloads_seen = 0;
    for (walk, steps) in golden["walks"].as_object().unwrap() {
        let w = world(&golden["layout"]);
        let mut b = backend(&w, profile_of(None));
        let told: Arc<Mutex<Vec<Value>>> = Arc::default();
        let sink = Arc::clone(&told);
        w.parts.held.add_listener(Arc::new(move |what, guid| {
            sink.lock().unwrap().push(json!([what, guid]));
        }));
        let reloads = Arc::new(Reloads(AtomicUsize::new(0)));
        follow(&w.parts.held, reloads.clone());
        for (n, step) in steps.as_array().unwrap().iter().enumerate() {
            let call = &step["call"];
            let at = format!("{walk} #{n} {call}");
            let text = |i: usize| call[i].as_str().unwrap_or_default().to_owned();
            told.lock().unwrap().clear();
            reloads.0.store(0, Ordering::SeqCst);
            let device = |guid: &str| {
                if guid_key(guid) == guid_key(KEYBOARD_GUID) {
                    "Keyboard"
                } else {
                    "Stick"
                }
            };
            let mut direct_notice = false;
            let got = match call[0].as_str().unwrap() {
                "guid_text" => json!(b.guid_text()),
                "layout" => {
                    let l = b.layout();
                    json!([l.groups, l.order, pairs_json(&l.group_of)])
                }
                "friendly_name_for" => json!(b.friendly_name_for(call[1].as_i64().unwrap())),
                "friendly_name" => json!(b.friendly_name(call[1].as_i64().unwrap())),
                "set_pending" => {
                    let strings = |v: &Value| -> Vec<String> {
                        v.as_array()
                            .unwrap()
                            .iter()
                            .map(|g| g.as_str().unwrap().to_owned())
                            .collect()
                    };
                    let layout = KeyLayout {
                        groups: strings(&call[1]),
                        order: strings(&call[2]),
                        group_of: pairs(&call[3]),
                    };
                    b.set_pending(&layout, &pairs(&call[4]));
                    Value::Null
                }
                "set_pending_name" => {
                    w.parts
                        .held
                        .set_pending_name(&text(1), &text(2), &text(3), device(&text(1)));
                    Value::Null
                }
                "profile_codes" => json!(b
                    .profile_codes()
                    .iter()
                    .map(|c| json!([c.0, c.1]))
                    .collect::<Vec<_>>()),
                "set_profile" => {
                    let codes: Option<Vec<Code>> = call[1].as_array().map(|list| {
                        list.iter()
                            .map(|c| (c[0].as_i64().unwrap(), c[1].as_bool().unwrap()))
                            .collect()
                    });
                    *b.profile_mut() = profile_of(codes.as_deref());
                    Value::Null
                }
                "key_name" => json!(b.key_name(code_of(call))),
                "virtual_code" => b
                    .virtual_code(code_of(call))
                    .map_or(Value::Null, |v| json!(v)),
                "set_follow" => {
                    let f = call[1].as_array().unwrap();
                    *w.follow.lock().unwrap() = [
                        f[0].as_bool().unwrap(),
                        f[1].as_bool().unwrap(),
                        f[2].as_bool().unwrap(),
                    ];
                    Value::Null
                }
                "follow_state" => {
                    let s = b.follow_state();
                    json!([s.input_highlighting, s.suspended, s.runtime_active])
                }
                "write_file" => {
                    w.files.write_text(KEYBOARD_GUID, &text(1));
                    Value::Null
                }
                "delete_file" => {
                    // `store.delete_path`: a file that is there is deleted, and what was held
                    // for it is dropped ("replaced").
                    let name = device(&text(1));
                    if w.files.file_exists_for(&text(1)) {
                        let path = w.files.path_of(&text(1));
                        let held = w.parts.held.held_parts_of(&path);
                        w.files.delete(&text(1));
                        w.parts.held.drop_replaced(&held, None);
                    }
                    let _ = name;
                    Value::Null
                }
                "discard" => {
                    w.parts.held.discard_pending(&text(1));
                    Value::Null
                }
                "pending_changed" => {
                    // The backend's own listener called by hand: the store's listeners hear
                    // nothing from it.
                    direct_notice = true;
                    w.parts.held.tell(&text(1), &text(2));
                    Value::Null
                }
                other => panic!("unknown call {other}"),
            };
            assert_eq!(got, step["ok"], "{at}: answer");
            if direct_notice {
                // The old program's store listeners heard nothing; ours heard the hand-made notice.
                assert_eq!(step["events"], json!([]), "{at}: the golden's notices");
            } else {
                assert_eq!(
                    Value::Array(told.lock().unwrap().clone()),
                    step["events"],
                    "{at}: notices"
                );
            }
            let want = step["reloads"].as_u64().unwrap() as usize;
            assert_eq!(reloads.0.load(Ordering::SeqCst), want, "{at}: reloads");
            reloads_seen += want;
            assert_eq!(
                json!(w.parts.held.has_pending()),
                step["has_pending"],
                "{at}: has_pending"
            );
            assert_eq!(
                json!(w.files.file_exists_for(KEYBOARD_GUID)),
                step["file"],
                "{at}: the Keyboard file"
            );
            for (key, guid) in [("keyboard", KEYBOARD_GUID), ("stick", STICK)] {
                assert_eq!(
                    pending_json(&w.parts.held, guid),
                    step["held"][key],
                    "{at}: held {key}"
                );
            }
            checked += 1;
        }
    }
    assert!(checked >= 800, "{checked}");
    assert!(reloads_seen >= 20, "{reloads_seen}");
}

// -- the page's signals, notes, notices ---------------------------------------------------

#[test]
fn the_page_says_its_signals_into_the_models_queue_in_order() {
    let w = world(&golden()["layout"]);
    let queue = EventQueue::new();
    let b = install(
        &w.parts,
        profile_of(None),
        Box::new(NoteLog(Rc::default())),
        queue.clone(),
    );
    b.event(&Event::GroupsChanged);
    assert_eq!(
        queue.len(),
        2,
        "groupsChanged is followed by keyGroupsChanged"
    );
    b.event(&Event::RevisionChanged);
    assert_eq!(queue.len(), 3);
    b.keyboard_event(&KeyboardEvent::StampChanged);
    b.keyboard_event(&KeyboardEvent::FollowInput(key_row((30, false))));
    assert_eq!(queue.len(), 5);
    // The model's handle sends the same signals, never asking the engine.
    b.hooks().keyboard_event(&KeyboardEvent::StampChanged);
    assert_eq!(queue.len(), 6);
    assert!(b.hooks().follow_state().input_highlighting);
    *w.follow.lock().unwrap() = [false, true, true];
    let s = b.hooks().follow_state();
    assert!(!s.input_highlighting && s.suspended && s.runtime_active);
}

#[test]
fn the_notes_are_asked_about_the_input_the_page_names_and_empty_for_none() {
    let w = world(&golden()["layout"]);
    let asked: Rc<RefCell<Vec<Option<InputKey>>>> = Rc::default();
    let b = install(
        &w.parts,
        profile_of(None),
        Box::new(NoteLog(asked.clone())),
        EventQueue::new(),
    );
    assert_eq!(b.item_note(None), "");
    let key = InputKey {
        device: KEYBOARD_GUID.into(),
        kind: gremlin_core::event::InputType::Keyboard,
        id: key_id(30, false),
        mode: "Default".into(),
    };
    assert_eq!(b.item_note(Some(&key)), "note of 30");
    assert_eq!(*asked.borrow(), [None, Some(key)]);
}

#[test]
fn follow_hears_a_discard_or_replace_for_the_keyboard_or_no_device_only() {
    let w = world(&golden()["layout"]);
    let sink = Arc::new(Reloads(AtomicUsize::new(0)));
    let id = follow(&w.parts.held, sink.clone());
    let held = &w.parts.held;
    for (what, guid, heard) in [
        ("discarded", "", true),
        ("discarded", KEYBOARD_GUID, true),
        ("replaced", "{6F1D2B61-D5A0-11CF-BFC7-444553540000}", true),
        ("replaced", STICK, false),
        ("changed", KEYBOARD_GUID, false),
        ("saved", "", false),
        ("other", KEYBOARD_GUID, false),
    ] {
        let before = sink.0.load(Ordering::SeqCst);
        held.tell(what, guid);
        assert_eq!(
            sink.0.load(Ordering::SeqCst) - before,
            usize::from(heard),
            "{what} {guid}"
        );
    }
    unfollow(held, id);
    held.tell("discarded", "");
    assert_eq!(sink.0.load(Ordering::SeqCst), 3, "unfollowed: nothing more");
}

#[test]
fn the_key_tables_name_a_key_once_and_keep_the_name_when_the_layout_changes() {
    let w = world(&golden()["layout"]);
    let b = backend(&w, profile_of(None));
    // 0x1E is on the fake layout as virtual key 0x41, text "a" (shown upper case).
    assert_eq!(b.key_name((0x1E, false)), "A");
    assert_eq!(b.virtual_code((0x1E, false)), Some(0x41));
    // A key the layout has no virtual key for reads "Key <scan code>" and has none.
    assert_eq!(b.key_name((0x99, false)), "Key 153");
    assert_eq!(b.virtual_code((0x99, false)), None);
    // A scan code beyond what a key can have is no key either.
    assert_eq!(b.key_name((-5, false)), "Key -5");
    assert_eq!(b.virtual_code((1 << 40, true)), None);
    // The program's tables keep what they found, whatever the layout says later.
    w.layout.other.store(true, Ordering::SeqCst);
    assert_eq!(b.key_name((0x1E, false)), "A");
    assert_eq!(b.virtual_code((0x1E, false)), Some(0x41));
    // A built-in key is the table's.
    assert_eq!(b.key_name((0x3B, false)), "F1");
}

/// PY-FRIENDLY-NOT-OBJECT (the old program bug log): a module file whose `claim.friendly` is a list, text
/// or number made `store.friendly_name` raise `AttributeError` out of the page's load; here the
/// file simply names no key.
#[test]
fn a_friendly_that_is_not_an_object_reads_as_no_names_where_python_raised() {
    let w = world(&golden()["layout"]);
    let b = backend(&w, profile_of(None));
    for friendly in [json!(["x"]), json!("text"), json!(5)] {
        w.files.write_text(
            KEYBOARD_GUID,
            &json!({"claim": {"friendly": friendly}}).to_string(),
        );
        assert_eq!(b.friendly_name(30), "", "{friendly}");
        assert_eq!(b.friendly_name_for(30), "", "{friendly}");
    }
}

// -- journey j11 over the Rust backend ---------------------------------------------------

mod walks {
    use gremlin_core::library_profiles::OpenProfile;
    use gremlin_core::profile_model::ProfileModel;

    use super::*;
    use crate::backends::hardware_layout::ProfileNotes;
    use crate::backends::layout_profile::test_world::{
        repo_file, tell_page, Modes, ScenarioFacts, TestWorld,
    };
    use crate::backends::logical_layout::ProfileModels;
    use crate::backends::test_support::NoFacts;

    /// The open profile of a [`TestWorld`] for the notes.
    struct Open(Arc<TestWorld>);

    impl ProfileModels for Open {
        fn with_profile(&self, f: &mut dyn FnMut(Option<&mut ProfileModel>)) {
            self.0.with(f);
        }
    }

    const MIXED: &str = "test/golden_files/profile/devices_mixed.xml";
    const GOLDEN: &str = include_str!("../layout_profile/testdata/expected.json");

    type Page = ControlLayout<
        KeyboardPage<RustKeyboardBackend<crate::backends::layout_profile::RustLayoutProfile>>,
    >;

    fn page_over(w: &World, tw: &Arc<TestWorld>) -> Page {
        let notes = ProfileNotes::new(Rc::new(Open(Arc::clone(tw))), Rc::new(NoFacts));
        // The program's wiring (app install.rs): the backend's restore is kept first (B1).
        let profile = tw.profile(KEYBOARD_GUID);
        crate::backends::keyboard_layout::keep_restore(&profile, &w.parts);
        let b = install(&w.parts, profile, Box::new(notes), EventQueue::new());
        let mut m = ControlLayout::new(KeyboardPage::new(b));
        m.page.load();
        m
    }

    /// The Keyboard page's random walk over the real profile questions (PG-P's
    /// `RustLayoutProfile`), the held layouts and the key tables.
    #[test]
    fn random_walk_keyboard_over_the_real_profile() {
        let golden: Value = serde_json::from_str(GOLDEN).unwrap();
        let facts = ScenarioFacts::from_spec(&golden["scenarios"]["partly"], &golden["key_names"]);
        let xml = repo_file(MIXED);
        let worlds: RefCell<Vec<Arc<TestWorld>>> = RefCell::new(Vec::new());
        let keys: [Code; 5] = [
            (30, false),
            (57, false),
            (42, true),
            (29, false),
            (1, false),
        ];
        let table = golden_layout();
        let counts = run_all(
            "Keyboard (Rust backend, real profile)",
            || {
                let tw = TestWorld::from_xml(&xml);
                tw.set_facts(facts.clone());
                worlds.borrow_mut().push(tw.clone());
                let w = world(&table);
                page_over(&w, &tw)
            },
            |m, rng| {
                let (scan, ext) = keys[rng.below(keys.len())];
                m.add_key(&[scan, i64::from(ext)], "").map(|_| ())
            },
            exact,
        );
        assert!(counts.steps >= crate::binding_pages::random_walk::STEPS);
        for op in ["insert", "delete_input"] {
            assert!(
                counts.by_op.get(op).copied().unwrap_or(0) > 0,
                "no {op} in {counts:?}"
            );
        }
        let start = TestWorld::from_xml(&xml).xml();
        let changed = worlds.borrow().iter().filter(|w| w.xml() != start).count();
        assert!(changed >= 3, "only {changed} walks changed the profile");
        for tw in worlds.borrow().iter() {
            let text = tw.xml();
            let back = ProfileModel::load(
                &text,
                None,
                &crate::backends::layout_profile::test_world::load_context(),
            )
            .expect("the profile a walk left reads back");
            assert_eq!(back.xml_text(), text);
        }
    }

    fn golden_layout() -> Value {
        golden()["layout"].clone()
    }

    /// 04 S44: an added key's Undo step follows a renamed mode: Undo takes the key out of the
    /// renamed mode, and Redo doesn't put it under the name no mode has any more.
    #[test]
    fn an_added_key_s_step_follows_a_mode_s_rename_and_its_undo() {
        use crate::profile_qml::modes::ModeHierarchy as Manage;
        let tw = TestWorld::empty();
        tw.set_facts(Arc::new(NoFacts));
        let w = world(&golden_layout());
        let mut m = page_over(&w, &tw);
        let port = Modes(Arc::clone(&tw));
        let held = || {
            tw.run_model(|p| p.inputs().map(|i| i.mode.clone()).collect::<Vec<_>>())
                .unwrap()
        };
        m.add_key(&[30, 0], "Default").unwrap();
        assert_eq!(held(), ["Default"]);
        tell_page(
            &mut m,
            Manage.rename_mode(&port, "Default", "Main").unwrap(),
        );
        m.undo().unwrap();
        assert!(held().is_empty(), "{:?}", held());
        m.redo().unwrap();
        assert_eq!(held(), ["Main"]);
        tell_page(&mut m, Manage.undo(&port));
        assert_eq!(held(), ["Default"]);
        m.undo().unwrap();
        assert!(held().is_empty(), "{:?}", held());
    }

    /// B1 (16 S88): a key's name stays held after its Delete, and the page that reads its saved
    /// layout again (a tab switch, a notice, any Undo) still has it. So the key's Add Key, then
    /// Undo and Redo, bring the key back with its name. Fails before: the read skipped the names
    /// of keys the page does not list, the Add Key step's memento lacked the name, and the
    /// backend's restore reset it to the file's name.
    #[test]
    fn a_deleted_key_s_name_comes_back_with_it_through_undo_and_redo() {
        let tw = TestWorld::empty();
        tw.set_facts(Arc::new(NoFacts));
        let w = world(&golden_layout());
        let mut m = page_over(&w, &tw);
        let shown = |m: &Page, key: &str| -> Option<String> {
            m.rows()
                .iter()
                .find(|r| r.key == key)
                .map(|r| r.user_name.clone())
        };
        let key = m.add_key(&[1, 0], "Default").unwrap();
        m.set_user_name(&key, "Zoom").unwrap();
        assert_eq!(shown(&m, &key).as_deref(), Some("Zoom"));
        m.delete_parents(std::slice::from_ref(&key)).unwrap();
        assert_eq!(shown(&m, &key), None);
        m.redraw_saved().unwrap();
        assert_eq!(m.add_key(&[1, 0], "Default").unwrap(), key);
        assert_eq!(shown(&m, &key).as_deref(), Some("Zoom"));
        m.undo().unwrap();
        assert_eq!(shown(&m, &key), None);
        m.redo().unwrap();
        assert_eq!(shown(&m, &key).as_deref(), Some("Zoom"));
    }

    #[test]
    fn the_page_shows_the_profile_s_keys_and_notes_and_names_them_from_the_layout() {
        let golden: Value = serde_json::from_str(GOLDEN).unwrap();
        let facts = ScenarioFacts::from_spec(&golden["scenarios"]["partly"], &golden["key_names"]);
        let tw = TestWorld::from_xml(&repo_file(MIXED));
        tw.set_facts(facts);
        let w = world(&golden_layout());
        let mut m = page_over(&w, &tw);
        let from_profile = m.page.b.profile_codes();
        assert!(!from_profile.is_empty(), "the profile has keys");
        m.rebuild();
        let mode = m.page.b.mode_names().remove(0);
        m.set_mode(&mode);
        assert_eq!(m.parent_count(), from_profile.len());
        // Held names and the layout reach the file's owner and come back on the next read.
        let key = key_row(from_profile[0]);
        m.set_user_name(&key, "My name").unwrap();
        assert!(w.parts.held.has_pending());
        let mut again = page_over(&w, &tw);
        again.rebuild();
        again.set_mode(&mode);
        assert_eq!(again.parent_count(), m.parent_count());
        assert_eq!(again.parent_titles(), m.parent_titles());
        let (scan, ext) = from_profile[0];
        assert_eq!(
            again.page.b.friendly_name_for(key_id(scan, ext)),
            "My name",
            "the held name is what a new page reads"
        );
    }
}

// -- races -------------------------------------------------------------------------------

/// The Keyboard module file's save on another thread, a key layout change on a third, and a
/// discard from here while the page edits and hears the notices on its own thread: the file and
/// the held layout are never torn, a key keeps one name, nothing waits forever, and the page
/// ends up showing what a fresh page over the same files shows.
#[test]
fn race_a_save_and_a_key_layout_change_during_page_edits() {
    let golden = golden();
    let w = world(&golden["layout"]);
    w.files.write_text(
        KEYBOARD_GUID,
        &json!({
            "claim": {"keys": [30, 57], "friendly": {"key:57": "Space"}},
            "layout": {"groups": ["A"], "order": ["key:30", "key:57"], "group_of": {"key:30": "A"}},
        })
        .to_string(),
    );
    let keys: [Code; 4] = [(0x1E, false), (0x30, false), (0x39, false), (0x70, false)];
    let page = || {
        let mut m = ControlLayout::new(KeyboardPage::new(backend(
            &w,
            profile_of(Some(&[(0x1E, false), (0x39, false)])),
        )));
        m.page.load();
        m
    };
    let mut m = page();
    let reloads = Arc::new(Reloads(AtomicUsize::new(0)));
    follow(&w.parts.held, reloads.clone());
    let untouched = w.files.doc(KEYBOARD_GUID, "Keyboard").unwrap()["layout"].clone();
    let stop = Arc::new(AtomicBool::new(false));
    // The save thread: at most 40 saves.
    let saved = Arc::new(AtomicUsize::new(0));
    let (held, s, n) = (
        Arc::clone(&w.parts.held),
        Arc::clone(&stop),
        Arc::clone(&saved),
    );
    let saver = gremlin_core::threads::start(
        "kbd-page-save",
        move || {
            while !s.load(Ordering::SeqCst) && n.load(Ordering::SeqCst) < 40 {
                held.save_pending("Keyboard").unwrap();
                n.fetch_add(1, Ordering::SeqCst);
                std::thread::yield_now();
            }
        },
        None,
    )
    .expect("a thread");
    // The layout thread: the Windows layout flips while keys are looked up through the shared
    // tables (the script API's lookups); a key has one name for the program's whole run.
    let names: Arc<Mutex<HashMap<(u32, bool), String>>> = Arc::default();
    let (tables, layout, s2, seen) = (
        Arc::clone(&w.parts.keys),
        Arc::clone(&w.layout),
        Arc::clone(&stop),
        Arc::clone(&names),
    );
    let flipper = gremlin_core::threads::start(
        "kbd-page-layout",
        move || {
            while !s2.load(Ordering::SeqCst) {
                layout.other.fetch_xor(true, Ordering::SeqCst);
                for (scan, ext) in [
                    (0x1E_u32, false),
                    (0x30, false),
                    (0x39, false),
                    (0x70, false),
                ] {
                    let name = tables
                        .lock()
                        .unwrap()
                        .key_from_code(&*layout, scan, ext)
                        .map(|k| k.name().to_owned())
                        .unwrap_or_default();
                    let mut seen = seen.lock().unwrap();
                    let first = seen.entry((scan, ext)).or_insert_with(|| name.clone());
                    assert_eq!(*first, name, "key {scan} changed its name");
                }
                std::thread::yield_now();
            }
        },
        None,
    )
    .expect("a thread");
    let heard = std::cell::Cell::new(0);
    let drain = |m: &mut ControlLayout<KeyboardPage<RustKeyboardBackend<FakePage>>>| {
        // The cues the page heard from the other threads, on this one: as
        // `KeyboardCore::pending_reloaded` does.
        if reloads.0.swap(0, Ordering::SeqCst) > 0 {
            m.page.load();
            m.on_reloaded();
            heard.set(heard.get() + 1);
        }
    };
    for round in 0..50 {
        let _ = m.add_group(&format!("Mine {round}"));
        let key = key_row(keys[round % 2]);
        let _ = m.set_user_name(&key, &format!("N{round}"));
        let (scan, ext) = keys[round % keys.len()];
        let _ = m.add_key(&[scan, i64::from(ext)], "");
        if round % 10 == 9 {
            w.parts.held.discard_pending(KEYBOARD_GUID);
        }
        drain(&mut m);
        // The layout the owner shows, and the file, are always one whole layout.
        let layout = w.parts.held.layout_for(KEYBOARD_GUID, "Keyboard");
        for (_, group) in &layout.group_of {
            assert!(
                layout.groups.contains(group),
                "round {round}: torn {layout:?}"
            );
        }
        let file = w.files.doc(KEYBOARD_GUID, "Keyboard").unwrap();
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
    assert!(
        flipper.wait(Duration::from_secs(20)),
        "the layout thread stopped"
    );
    drain(&mut m);
    assert!(heard.get() > 0, "the page heard a discard");
    // A last save from here, then one more read settles the page on the final state.
    w.parts.held.save_pending("Keyboard").unwrap();
    assert!(!w.parts.held.has_pending());
    m.page.load();
    m.on_reloaded();
    let fresh = page();
    // The group names are the file's (the keys the page added to the profile are its own).
    let group_names =
        |m: &ControlLayout<KeyboardPage<RustKeyboardBackend<FakePage>>>| -> Vec<Value> {
            m.groups()
                .as_array()
                .unwrap()
                .iter()
                .map(|g| g["name"].clone())
                .collect()
        };
    assert_eq!(
        group_names(&m),
        group_names(&fresh),
        "the page shows what the file says"
    );
    for ((scan, ext), name) in names.lock().unwrap().iter() {
        assert_eq!(
            w.parts
                .keys
                .lock()
                .unwrap()
                .key_from_code(&*w.layout, *scan, *ext)
                .unwrap()
                .name(),
            name
        );
    }
}

/// B1: an Undo or Redo of a Keyboard page step lands in the Keyboard's held layout through the
/// backend's restore, with no page loaded, and the redraw notice goes out once. Fails on the code
/// before the follow-up: only a page registered a restore, so an unloaded page's step was lost.
#[test]
fn the_backend_puts_a_page_step_back_into_the_held_layout_with_no_page() {
    let w = world(&golden()["layout"].clone());
    let notice = crate::binding_pages::page_restore::RedrawNotice::new();
    let told = Arc::new(AtomicUsize::new(0));
    let count = Arc::clone(&told);
    notice.listen(Arc::new(move || {
        count.fetch_add(1, Ordering::SeqCst);
    }));
    let mut restore = restore_maker(Arc::clone(&w.parts.held), notice)();
    restore(&json!({
        "groups": ["Letters"], "order": [30], "group_of": {"30": "Letters"}, "names": {"30": "Mine"},
    }));
    let held = w
        .parts
        .held
        .pending_layout(KEYBOARD_GUID)
        .expect("the layout was held");
    assert!(
        held.names
            .contains(&("key:30".to_owned(), "Mine".to_owned())),
        "{:?}",
        held.names
    );
    assert_eq!(told.load(Ordering::SeqCst), 1, "the notice went out once");
}
