// SPDX-License-Identifier: GPL-3.0-only

//! The profile, binding, mode and Undo calls over a plain open profile (`OpenSlot`), fake
//! vJoy claims and a fake main window, through the control API's own dispatch (so the
//! argument checks and the registration are what the program runs). Every test fails on the
//! old code: none of these calls was registered (`unknown_call`).

#![allow(clippy::unwrap_used, clippy::expect_used, reason = "test code")]

use std::collections::BTreeSet;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

use gremlin_core::clock::SystemClock;
use gremlin_core::library_profiles::OpenSlot;
use gremlin_core::profile_model::{CreateEnv, ModeEdit};

use super::*;
use crate::profile_host::tests::TempDir;

pub(super) const STICK: &str = "11111111-1111-4111-8111-111111111111";
/// A device the profile has no name for yet but the known device facts do.
const KNOWN_STICK: &str = "22222222-2222-4222-8222-222222222222";

#[derive(Default)]
struct FakeClaims {
    claimed: Mutex<BTreeSet<(u32, &'static str, u32)>>,
}

impl ClaimPort for FakeClaims {
    fn claimed(&self, vjoy: u32, kind: Kind, id: u32) -> Option<bool> {
        (vjoy == 1).then(|| lock(&self.claimed).contains(&(vjoy, kind.name(), id)))
    }
    fn claim(&self, vjoy: u32, kind: Kind, id: u32) -> bool {
        lock(&self.claimed).insert((vjoy, kind.name(), id));
        true
    }
}

/// The program's new box starts (L5) as these tests see them: a vJoy output set up, and a new
/// Map to vJoy starts on the first output no other Map to vJoy box of the profile sends to (as
/// the editor backend's start does, 05 S115).
#[derive(Default)]
pub(super) struct FakeBoxes {
    /// Each env asked: (kind, the input type it was asked for).
    asked: Mutex<Vec<(String, InputType)>>,
}

impl NewBoxes for FakeBoxes {
    fn env(&self, kind: &str, input: InputType) -> CreateEnv {
        lock(&self.asked).push((kind.to_owned(), input));
        CreateEnv {
            vjoy_first: Some((1, Some(1))),
            ..CreateEnv::default()
        }
    }

    fn start(&self, model: &mut ProfileModel, box_id: &str) {
        if model.action(box_id).and_then(|a| a.attribute("type")) != Some("map-to-vjoy") {
            return;
        }
        let used: Vec<u32> = model
            .library()
            .iter()
            .filter(|a| a.attribute("id") != Some(box_id))
            .filter_map(vjoy_output_of)
            .map(|(_, _, id)| id)
            .collect();
        let free = (1..).find(|id| !used.contains(id)).unwrap_or(1);
        fill_box(model, box_id, |s| {
            set_property(s, "vjoy-input-id", "int", &free.to_string());
        })
        .unwrap();
    }
}

/// The toolbar's mode and what the window was asked.
struct FakeWindow {
    mode: Mutex<String>,
    modes: Vec<String>,
}

impl Window for FakeWindow {
    fn call(&self, name: &str, args: &Value) -> Result<Value, CallError> {
        Ok(match name {
            "current_mode" => json!(lock(&self.mode).clone()),
            "select_mode" => {
                // `Backend.selectMode` ignores a name the profile lacks.
                let wanted = args[0].as_str().unwrap_or_default().to_owned();
                if self.modes.contains(&wanted) {
                    *lock(&self.mode) = wanted;
                }
                Value::Null
            }
            "state" => json!({"starting": false, "load_problem": ""}),
            "gremlin_paused" => json!(false),
            other => panic!("unexpected call {other}"),
        })
    }
}

pub(super) struct Desk {
    pub(super) api: Arc<ControlApi>,
    pub(super) slot: Arc<OpenSlot>,
    claims: Arc<FakeClaims>,
    pub(super) running: Arc<AtomicBool>,
    boxes: Arc<FakeBoxes>,
    window: Arc<FakeWindow>,
    vjoy: Arc<AtomicBool>,
    /// Setting a new mode's parent fails (a `modes.add` that fails half way).
    pub(super) parent_fails: Arc<AtomicBool>,
    /// How many times the Device Pack's Restore was asked.
    pack_undos: Arc<AtomicUsize>,
    pub(super) dir: TempDir,
}

fn rules_context() -> LoadContext {
    LoadContext {
        rules: Some(Arc::new(gremlin_actions::validity::rules())),
        ..LoadContext::default()
    }
}

pub(super) fn desk() -> Desk {
    desk_with(None)
}

/// A desk whose script files start only once `gate` opens (None: at once).
pub(super) fn desk_with(gate: Option<Arc<super::parts_tests::Gate>>) -> Desk {
    crate::test_registry::ensure_registry();
    let dir = TempDir::new("data-calls");
    let guarded = vec![
        ("the program's own folder", dir.0.join("Program")),
        (
            "the Gremlin Platforms folder",
            dir.0.join("Gremlin Platforms"),
        ),
    ];
    let parent_fails = Arc::new(AtomicBool::new(false));
    let pack_undos = Arc::new(AtomicUsize::new(0));
    let running = Arc::new(AtomicBool::new(false));
    let mut model = ProfileModel::new();
    model.set_rules(Some(Arc::new(gremlin_actions::validity::rules())));
    let flag = Arc::clone(&running);
    model.set_edit_lock(Some(Box::new(move || flag.load(Ordering::SeqCst))));
    model
        .edit_modes(&ModeEdit::Add {
            name: "Flight".to_owned(),
        })
        .unwrap();
    model.mark_clean();
    let slot = Arc::new(OpenSlot::new(Some(model)));
    let claims = Arc::new(FakeClaims::default());
    let boxes = Arc::new(FakeBoxes::default());
    let vjoy = Arc::new(AtomicBool::new(true));
    let window = Arc::new(FakeWindow {
        mode: Mutex::new("Default".to_owned()),
        modes: vec!["Default".to_owned(), "Flight".to_owned()],
    });
    let api = ControlApi::new(Arc::new(SystemClock), || true, "test");
    let (run, vjoy_flag) = (Arc::clone(&running), Arc::clone(&vjoy));
    let open = Arc::clone(&slot);
    let editing = Arc::clone(&slot);
    let scripts = super::parts_tests::script_list(&slot, gate);
    let listed = scripts.clone();
    let unticking = Arc::clone(&claims);
    let fails = Arc::clone(&parent_fails);
    let undos = Arc::clone(&pack_undos);
    let world = World {
        open: Arc::clone(&slot) as Arc<dyn OpenProfile>,
        claims: Arc::clone(&claims) as Arc<dyn ClaimPort>,
        unclaim: Arc::new(move |vjoy, kind, id| {
            lock(&unticking.claimed).remove(&(vjoy, kind.name(), id));
            true
        }),
        api_ticks: Mutex::new(Vec::new()),
        guarded_folders: Arc::new(move || guarded.clone()),
        boxes: Arc::clone(&boxes) as Arc<dyn NewBoxes>,
        input_name: Arc::new(|_: &str, kind: InputType, id: i64| match kind {
            InputType::JoystickAxis => format!("Axis {id}"),
            InputType::JoystickHat => format!("Hat {id}"),
            InputType::Keyboard => format!("Key {id}"),
            _ => format!("Button {id}"),
        }),
        known_device_name: Arc::new(|guid: &str| {
            if guid.eq_ignore_ascii_case(KNOWN_STICK) {
                "Known Stick".to_owned()
            } else {
                String::new()
            }
        }),
        devices: Arc::new(|| {
            vec![gremlin_core::device_match::Candidate::new(
                KNOWN_STICK,
                &["Known Stick"],
            )]
        }),
        load_context: Arc::new(rules_context),
        write_file: Arc::new(|path: &Path, bytes: &[u8]| {
            std::fs::write(path, bytes).map_err(|e| e.to_string())
        }),
        window: Some(Arc::clone(&window) as Arc<dyn Window>),
        running: Arc::new(move || run.load(Ordering::SeqCst)),
        run_mode: Arc::new(|| None),
        modes_replay: Arc::new(move |back| {
            let mut guard = lock(&open.profile);
            let model = guard.as_mut().ok_or(NO_PROFILE.to_owned())?;
            let played = if back {
                model.undo_modes()
            } else {
                model.redo_modes()
            };
            match played {
                Some((label, Ok(_))) => Ok(label),
                Some((_, Err(e))) => Err(e.to_string()),
                None => Err(nothing_in_modes(back)),
            }
        }),
        modes_edit: Arc::new(move |op| {
            let mut guard = lock(&editing.profile);
            let model = guard.as_mut().ok_or(NO_PROFILE.to_owned())?;
            let edit = |model: &mut ProfileModel, edit: ModeEdit| {
                model
                    .edit_modes(&edit)
                    .map(|_| ())
                    .map_err(|e| e.to_string())
            };
            match op {
                ModeOp::Add { name, parent } => {
                    edit(model, ModeEdit::Add { name: name.clone() })?;
                    if parent.is_some() && fails.load(Ordering::SeqCst) {
                        return Err("The parent couldn't be set.".to_owned());
                    }
                    match parent {
                        Some(parent) => edit(
                            model,
                            ModeEdit::Parent {
                                mode: name,
                                parent,
                                order: None,
                            },
                        ),
                        None => Ok(()),
                    }
                }
                ModeOp::Rename { old, new } => edit(model, ModeEdit::Rename { old, new }),
                ModeOp::Remove { name } => edit(model, ModeEdit::Delete { name, led_to: None }),
            }
        }),
        options_macro_delay: Arc::new(|| 0.05),
        vjoy_axes: Arc::new(|| vec![(1, vec![1, 2, 3])]),
        scripts: Arc::new(move || Some(listed.clone())),
        library: Arc::new(|| None),
        plugin_undo: Arc::new(|_: &str| None),
        pack_undo: Arc::new(move |_, _| {
            undos.fetch_add(1, Ordering::SeqCst);
            Ok(json!({"ok": true, "scope": "pack", "text": "Undid: device import"}))
        }),
        vjoy_output: Arc::new(move || vjoy_flag.load(Ordering::SeqCst)),
        journal: Arc::new(Journal::default()),
    };
    register_over(&api, Arc::new(world));
    Desk {
        api,
        slot,
        claims,
        running,
        boxes,
        window,
        vjoy,
        parent_fails,
        pack_undos,
        dir,
    }
}

impl Desk {
    pub(super) fn call(&self, name: &str, args: Value) -> Value {
        self.api.dispatch(name, Some(&args))
    }

    /// The call's result; panics with the error when it failed.
    pub(super) fn ok(&self, name: &str, args: Value) -> Value {
        let answer = self.call(name, args);
        assert_eq!(answer["ok"], true, "{name}: {answer}");
        answer["result"].clone()
    }

    /// The call's error code.
    pub(super) fn code(&self, name: &str, args: Value) -> String {
        let answer = self.call(name, args);
        assert_eq!(answer["ok"], false, "{name} should fail: {answer}");
        answer["code"].as_str().unwrap().to_owned()
    }

    pub(super) fn xml(&self) -> String {
        lock(&self.slot.profile).as_ref().unwrap().xml_text()
    }

    pub(super) fn with<T>(&self, f: impl FnOnce(&mut ProfileModel) -> T) -> T {
        f(lock(&self.slot.profile).as_mut().unwrap())
    }

    /// A box's settings dialog holding edits not applied (13 S58 (4), S68): a box nothing
    /// reaches, in Default's lane (no file text changes), with its draft open and changed.
    pub(super) fn hold_settings(&self) -> Held {
        self.with(|m| {
            let lane = Lane {
                mode: "Default".to_owned(),
                binding: None,
            };
            let made = m
                .add_box(
                    "tempo",
                    InputType::JoystickButton,
                    lane,
                    None,
                    &CreateEnv::default(),
                )
                .unwrap();
            let draft = m.open_box_draft(&made).unwrap();
            let mut held = m.draft_settings(draft).unwrap().clone();
            set_property(&mut held, "action-label", "string", "held");
            m.set_draft_settings(draft, held);
            Held { made, draft }
        })
    }

    /// The dialog closed with Cancel, and its box gone again.
    pub(super) fn let_go(&self, held: Held) {
        self.with(|m| {
            m.discard_box_draft(held.draft);
            m.delete_boxes(&[held.made.as_str()], &[]).unwrap();
        });
    }

    /// A box by its id, None when it isn't in the profile's library.
    pub(super) fn box_kind(&self, id: &Value) -> Option<String> {
        let id = id.as_str().unwrap().to_owned();
        self.with(|m| {
            m.action(&id)
                .and_then(|a| a.attribute("type"))
                .map(str::to_owned)
        })
    }
}

/// A settings dialog held open with edits (`Desk::hold_settings`).
pub(super) struct Held {
    made: String,
    draft: gremlin_core::profile_model::DraftId,
}

pub(super) fn keyboard_add(id: i64) -> Value {
    json!({
        "device": STICK,
        "input": {"type": "button", "id": id},
        "action": {"type": "map-to-keyboard", "settings": {"keys": [{"scan": 30, "extended": false}]}},
        "note": "Gear",
    })
}

/// Every batch-1 data call is in `help`. Fails on the old code: none was registered.
#[test]
fn the_calls_are_registered() {
    let desk = desk();
    let help = desk.ok("help", json!({})).to_string();
    for name in [
        "profile.state",
        "profile.get",
        "profile.export",
        "profile.import",
        "undo",
        "redo",
        "undo.list",
        "bindings.list",
        "bindings.get",
        "bindings.add",
        "bindings.set",
        "bindings.remove",
        "bindings.move",
        "bindings.connect",
        "bindings.disconnect",
        "actions.types",
        "modes.list",
        "modes.switch",
    ] {
        assert!(
            help.contains(&format!("\"{name}\"")),
            "{name} is not in help"
        );
    }
}

/// bindings.add makes a start with a Map to Keyboard box connected from it, through the
/// shared builder; list shows the binding by its start's id with the names of the boxes it
/// reaches; get gives its boxes and connections; Undo gives the text before, Redo the text
/// after (answer 7a). Fails on the old code: the row's id was a root action's, `actions` were
/// objects, and get answered a `tree`.
#[test]
fn add_list_get_undo_redo() {
    let desk = desk();
    let before = desk.xml();
    let added = desk.ok("bindings.add", keyboard_add(3));
    let start = added["id"].as_str().unwrap().to_owned();
    assert_eq!(added["mode"], "Default");
    assert_eq!(added["undo"], true);
    let made = added["box"].clone();
    assert_eq!(desk.box_kind(&made).as_deref(), Some("map-to-keyboard"));
    let after = desk.xml();
    assert_ne!(before, after);

    let list = desk.ok("bindings.list", json!({"device": STICK}));
    assert_eq!(list["count"], 1);
    let row = &list["bindings"][0];
    assert_eq!(row["id"], start.as_str());
    assert_eq!(
        row["input"],
        json!({"type": "button", "id": 3, "name": "Button 3", "custom_name": ""})
    );
    assert_eq!(row["note"], "Gear");
    assert_eq!(row["actions"], json!(["Map to Keyboard"]));
    assert!(row.get("index").is_none());

    let got = desk.ok("bindings.get", json!({"id": start}));
    assert!(got.get("tree").is_none());
    let keyboard = &got["boxes"][0];
    assert_eq!(keyboard["id"], made);
    assert_eq!(keyboard["kind"], "map-to-keyboard");
    assert_eq!(keyboard["keys"], json!([{"scan": 30, "extended": false}]));
    assert_eq!(keyboard["unfinished"], false);
    // A box's id is not a binding's.
    assert_eq!(desk.code("bindings.get", json!({"id": made})), "not_found");

    let undone = desk.ok("undo", json!({}));
    assert_eq!(undone["remaining_redo"], 1);
    assert_eq!(desk.xml(), before);
    desk.ok("redo", json!({"scope": "api"}));
    assert_eq!(desk.xml(), after);
    let list = desk.ok("undo.list", json!({}));
    assert_eq!(
        list["api"]["undo"][0],
        "Add Map to Keyboard to button 3 in Default"
    );
}

/// 13 S71: `bindings.get` gives the boxes {id, kind, name, properties, place?} and the
/// connections {id, from {box, point}, to {box}, order}; an unknown id is `not_found`. Fails
/// on the old code: get answered a `tree` of actions.
#[test]
fn bindings_get_gives_boxes_and_connections() {
    let desk = desk();
    let added = desk.ok(
        "bindings.add",
        json!({"device": STICK, "input": {"type": "button", "id": 2},
               "action": {"type": "tempo"}}),
    );
    let (start, tempo) = (added["id"].clone(), added["box"].clone());
    let joined = desk.ok(
        "bindings.connect",
        json!({"from": tempo, "point": "long", "action": {"type": "map-to-vjoy"}}),
    );
    desk.with(|m| {
        let id = tempo.as_str().unwrap().to_owned();
        m.move_boxes(&[(id.as_str(), flow::Place { x: 40, y: 80 })])
            .unwrap();
    });
    let got = desk.ok("bindings.get", json!({"id": start}));
    let boxes = got["boxes"].as_array().unwrap();
    assert_eq!(boxes.len(), 2, "{got}");
    assert_eq!(boxes[0]["id"], tempo);
    assert_eq!(boxes[0]["name"], "Tempo");
    assert_eq!(boxes[0]["place"], json!({"x": 40, "y": 80}));
    assert!(boxes[0]["properties"].is_object());
    assert_eq!(boxes[1]["id"], joined["box"]);
    assert!(boxes[1].get("place").is_none());
    let connections = got["connections"].as_array().unwrap();
    assert_eq!(connections.len(), 2, "{got}");
    assert_eq!(
        connections[0]["from"],
        json!({"box": start, "point": "out"})
    );
    assert_eq!(connections[0]["to"], json!({"box": tempo}));
    assert_eq!(connections[0]["order"], 1);
    assert_eq!(connections[1]["id"], joined["id"]);
    assert_eq!(
        connections[1]["from"],
        json!({"box": tempo, "point": "long"})
    );
    assert_eq!(connections[1]["to"], json!({"box": joined["box"]}));
    assert_eq!(
        desk.code("bindings.get", json!({"id": "nope"})),
        "not_found"
    );
}

/// A Map to vJoy with settings; an output its module doesn't claim is selected; an unknown
/// setting is refused naming the known ones and changes nothing; a vJoy that isn't an
/// output is refused.
#[test]
fn vjoy_settings_and_the_tick() {
    let desk = desk();
    let added = desk.ok(
        "bindings.add",
        json!({"device": STICK, "input": {"type": "button", "id": 1},
               "action": {"type": "map-to-vjoy", "settings": {"vjoy-input-id": 7}}}),
    );
    assert_eq!(added["selected"], json!(["vJoy 1 Button 7"]));
    assert!(lock(&desk.claims.claimed).contains(&(1, "button", 7)));
    let got = desk.ok("bindings.get", json!({"id": added["id"]}));
    let vjoy = &got["boxes"][0];
    assert_eq!(vjoy["id"], added["box"]);
    assert_eq!(vjoy["properties"]["vjoy-input-id"], "7");

    let before = desk.xml();
    let answer = desk.call(
        "bindings.add",
        json!({"device": STICK, "input": {"type": "button", "id": 2},
               "action": {"type": "map-to-vjoy", "settings": {"no-such": 1}}}),
    );
    assert_eq!(answer["code"], "bad_args");
    assert!(answer["error"].as_str().unwrap().contains("vjoy-input-id"));
    assert_eq!(desk.xml(), before, "a refused add leaves nothing behind");
    assert_eq!(
        desk.code(
            "bindings.add",
            json!({"device": STICK, "input": {"type": "button", "id": 2},
                   "action": {"type": "map-to-vjoy", "settings": {"vjoy-device-id": 3}}}),
        ),
        "not_ready"
    );
    assert_eq!(desk.xml(), before);
    desk.vjoy.store(false, Ordering::SeqCst);
    assert_eq!(
        desk.code(
            "bindings.add",
            json!({"device": STICK, "input": {"type": "button", "id": 2},
                   "action": {"type": "map-to-vjoy"}}),
        ),
        "not_ready"
    );
}

/// 13 S58 (4): the API's Undo and Redo, and Manage Modes' through the API, wait while a box's
/// settings dialog holds edits not applied: `not_ready` with the Applier's sentence, the step
/// kept, nothing changed. Fails on the old code: the journal never read the settings dialogs.
#[test]
fn undo_and_redo_wait_while_a_settings_dialog_has_edits() {
    let desk = desk();
    let added = desk.ok("bindings.add", keyboard_add(3));
    let held = desk.hold_settings();
    for args in [json!({}), json!({"scope": "modes"})] {
        let answer = desk.call("undo", args);
        assert_eq!(answer["code"], "not_ready", "{answer}");
        assert_eq!(answer["error"], PANE_OPEN);
    }
    assert!(desk.box_kind(&added["box"]).is_some(), "nothing changed");
    desk.let_go(held);
    desk.ok("undo", json!({}));
    assert_eq!(desk.box_kind(&added["box"]), None);
    let held = desk.hold_settings();
    assert_eq!(desk.code("redo", json!({})), "not_ready");
    desk.let_go(held);
    desk.ok("redo", json!({}));
}

/// A write that changes nothing (the same Note, a binding moved to its own place) makes no
/// journal step and answers `undo: false`, as the person's own list makes none (16 S91). Fails
/// on the old code: every write pushed a step, whose Undo played nothing.
#[test]
fn a_write_that_changes_nothing_makes_no_step() {
    let desk = desk();
    let added = desk.ok("bindings.add", keyboard_add(3));
    let steps = |desk: &Desk| {
        desk.ok("undo.list", json!({}))["api"]["undo"]
            .as_array()
            .unwrap()
            .len()
    };
    let same = desk.ok("bindings.set", json!({"id": added["id"], "note": "Gear"}));
    assert_eq!(same["undo"], false);
    let moved = desk.ok("bindings.move", json!({"id": added["id"], "to": 0}));
    assert_eq!(moved["undo"], false);
    assert_eq!(moved["changed"], json!([]));
    assert_eq!(steps(&desk), 1, "only the add");
    let changed = desk.ok("bindings.set", json!({"id": added["id"], "note": "Lights"}));
    assert_eq!(changed["undo"], true);
    assert_eq!(steps(&desk), 2);
}

/// 13 S71, S72: an action type the program doesn't have (the retired Reference) is `bad_args`
/// naming the known ones. Fails on the old code: the answer named none.
#[test]
fn an_unknown_kind_is_bad_args_naming_the_known_ones() {
    let desk = desk();
    let answer = desk.call(
        "bindings.add",
        json!({"device": STICK, "input": {"type": "button", "id": 1},
               "action": {"type": "reference"}}),
    );
    assert_eq!(answer["code"], "bad_args", "{answer}");
    let text = answer["error"].as_str().unwrap();
    assert!(
        text.contains("map-to-vjoy") && text.contains("wait"),
        "{text}"
    );
}

/// 13 S187: the new box of `bindings.connect {action}` is made for the type that arrives from
/// `from` (a Tempo's points pass a button), so its env is asked for that type, not for the
/// kind's first input (Map to Logical Device's is an axis). Fails on the old code: the env
/// was asked for `kind.inputs.first()`.
#[test]
fn bindings_connect_asks_the_new_box_for_the_type_that_arrives() {
    let desk = desk();
    let tempo = desk.ok(
        "bindings.add",
        json!({"device": STICK, "input": {"type": "button", "id": 2},
               "action": {"type": "tempo"}}),
    );
    lock(&desk.boxes.asked).clear();
    desk.call(
        "bindings.connect",
        json!({"from": tempo["box"], "point": "long",
               "action": {"type": "map-to-logical-device"}}),
    );
    assert_eq!(
        *lock(&desk.boxes.asked),
        [(
            "map-to-logical-device".to_owned(),
            InputType::JoystickButton
        )]
    );
}

/// 05 S115, addendum L5: a Map to vJoy made by `bindings.add` gets its own start (here the first
/// output no other box sends to) before the call's settings are written, so a setting the
/// caller gives wins. Fails on the old code: `bindings.add` never started a new box, so every
/// new Map to vJoy kept the template's output 1.
#[test]
fn bindings_add_gives_a_new_vjoy_box_a_free_output() {
    let desk = desk();
    let output = |answer: &Value| {
        let got = desk.ok("bindings.get", json!({"id": answer["id"]}));
        got["boxes"][0]["properties"]["vjoy-input-id"].clone()
    };
    let vjoy = |id: i64, settings: Value| {
        json!({"device": STICK, "input": {"type": "button", "id": id},
               "action": {"type": "map-to-vjoy", "settings": settings}})
    };
    let first = desk.ok("bindings.add", vjoy(1, json!({})));
    assert_eq!(output(&first), "1");
    let second = desk.ok("bindings.add", vjoy(2, json!({})));
    assert_eq!(output(&second), "2", "the next free output");
    let given = desk.ok("bindings.add", vjoy(3, json!({"vjoy-input-id": 9})));
    assert_eq!(output(&given), "9", "the caller's setting wins");
}

/// 04 S49 and 13 S58 (4): while running or while a settings dialog has edits not applied
/// every write is refused `not_ready` and nothing changes; an open dialog with no edits refuses
/// nothing; reads still work. Fails on the old code: the check read the action panes'
/// `pane_dirty` flag, never the box drafts.
#[test]
fn writes_are_refused_while_running_or_a_settings_dialog_has_edits() {
    let desk = desk();
    let root = desk.ok("bindings.add", keyboard_add(3))["id"].clone();
    let before = desk.xml();
    desk.running.store(true, Ordering::SeqCst);
    assert_eq!(desk.code("bindings.add", keyboard_add(4)), "not_ready");
    assert_eq!(
        desk.code("bindings.remove", json!({"id": root})),
        "not_ready"
    );
    assert_eq!(desk.code("undo", json!({})), "not_ready");
    desk.ok("bindings.list", json!({}));
    // Running is said first, before an unknown id or mode (Q10; the module's order).
    assert_eq!(
        desk.code("bindings.remove", json!({"id": "nope"})),
        "not_ready"
    );
    assert_eq!(
        desk.code("bindings.add", {
            let mut args = keyboard_add(4);
            args["mode"] = json!("Nowhere");
            args
        }),
        "not_ready"
    );
    desk.running.store(false, Ordering::SeqCst);
    let held = desk.hold_settings();
    for (name, args) in [
        ("bindings.add", keyboard_add(4)),
        ("bindings.remove", json!({"id": root})),
        ("bindings.move", json!({"id": root, "to": 0})),
        (
            "bindings.connect",
            json!({"from": root, "action": {"type": "tempo"}}),
        ),
    ] {
        let answer = desk.call(name, args);
        assert_eq!(answer["code"], "not_ready", "{name}: {answer}");
        assert_eq!(answer["error"], PANE_OPEN, "{name}");
    }
    desk.ok("bindings.get", json!({"id": root}));
    desk.let_go(held);
    assert_eq!(desk.xml(), before);
    // A dialog open with nothing changed in it refuses nothing.
    let open = desk.with(|m| {
        let made = m.library()[0].attribute("id").unwrap().to_owned();
        m.open_box_draft(&made).unwrap()
    });
    desk.ok("bindings.set", json!({"id": root, "note": "Gear down"}));
    desk.with(|m| m.discard_box_draft(open));
    // The step refused while running was kept.
    desk.ok("undo", json!({}));
    desk.ok("undo", json!({}));
}

/// 13 S58 (4), 16 S85: a control box dialog holding edits (its model told the open profile,
/// `set_held_edits`) is a settings dialog with edits not applied: writes are refused
/// `not_ready` with the one sentence and `profile.state` says `settings_open`; the edits
/// dropped, both clear. The API reads the model's one fact, the same the editor, the
/// Sensitivity window and the Applier read. Fails on the old code: the API read an editor's
/// flag through the installed editor env, which no profile's held edits set.
#[test]
fn held_control_box_edits_refuse_writes_and_show_in_profile_state() {
    let desk = desk();
    let before = desk.xml();
    desk.with(|m| m.set_held_edits(41, true));
    let answer = desk.call("bindings.add", keyboard_add(3));
    assert_eq!(answer["code"], "not_ready", "{answer}");
    assert_eq!(answer["error"], PANE_OPEN);
    assert_eq!(
        desk.ok("profile.state", json!({}))["settings_open"],
        json!(true)
    );
    assert_eq!(desk.xml(), before);
    desk.with(|m| m.set_held_edits(41, false));
    assert_eq!(
        desk.ok("profile.state", json!({}))["settings_open"],
        json!(false)
    );
    desk.ok("bindings.add", keyboard_add(3));
}

/// 13 S58 (4), S68 (addendum 2.5): `bindings.set` reads `settings_have_edits` inside the lend:
/// a held settings dialog refuses it as `not_ready` with the Applier's sentence, and the
/// binding is unchanged. Fails on the old code: the refusal read the World's `pane_dirty`
/// query, which no box draft sets.
#[test]
fn a_held_settings_dialog_refuses_bindings_set_as_not_ready() {
    let desk = desk();
    let added = desk.ok("bindings.add", keyboard_add(3));
    let before = desk.xml();
    let held = desk.hold_settings();
    let answer = desk.call(
        "bindings.set",
        json!({"id": added["box"], "settings": {"keys": [{"scan": 31, "extended": false}]}}),
    );
    assert_eq!(answer["code"], "not_ready", "{answer}");
    assert_eq!(answer["error"], PANE_OPEN);
    desk.let_go(held);
    assert_eq!(desk.xml(), before);
}

/// set, remove and move, each undone: `set` on a box (its settings) and on a binding (its
/// Note); `remove` of a binding takes the boxes only it reaches, of a box leaves the start;
/// `move` orders the input's starts. Fails on the old code: a binding's id was a root action
/// and a removal went through `remove_binding` and `release`.
#[test]
fn set_remove_move_and_their_undo() {
    let desk = desk();
    let first = desk.ok("bindings.add", keyboard_add(3));
    let second = desk.ok("bindings.add", keyboard_add(3));
    let action = first["box"].clone();
    let start = desk.xml();

    let set = desk.ok(
        "bindings.set",
        json!({"id": action, "settings": {"keys": [{"scan": 31, "extended": true}]}}),
    );
    assert_eq!(set["changed"], json!(["keys"]));
    assert_eq!(set["used_by"], 1);
    let note = desk.ok("bindings.set", json!({"id": first["id"], "note": "Lights"}));
    assert_eq!(note["changed"], json!(["note"]));
    assert_eq!(
        desk.ok("bindings.get", json!({"id": first["id"]}))["note"],
        "Lights"
    );
    assert_eq!(
        desk.code("bindings.set", json!({"id": action, "note": "x"})),
        "bad_args"
    );
    desk.ok("undo", json!({}));
    desk.ok("undo", json!({}));
    assert_eq!(desk.xml(), start);

    desk.ok("bindings.move", json!({"id": second["id"], "to": 0}));
    let list = desk.ok("bindings.list", json!({}));
    assert_eq!(list["bindings"][0]["id"], second["id"]);
    assert_eq!(
        desk.code("bindings.move", json!({"id": second["id"], "to": 5})),
        "bad_args"
    );
    desk.ok("undo", json!({}));
    assert_eq!(desk.xml(), start);

    let ids = |desk: &Desk| -> Vec<Value> {
        desk.ok("bindings.list", json!({}))["bindings"]
            .as_array()
            .unwrap()
            .iter()
            .map(|b| b["id"].clone())
            .collect()
    };
    let all = ids(&desk);
    desk.ok("bindings.remove", json!({"id": first["id"]}));
    assert_eq!(ids(&desk), [second["id"].clone()]);
    assert_eq!(desk.box_kind(&first["box"]), None, "its box went with it");
    assert!(desk.box_kind(&second["box"]).is_some());
    desk.ok("undo", json!({}));
    // Undo puts the same ids back, in the same places.
    assert_eq!(ids(&desk), all);
    assert!(desk.box_kind(&first["box"]).is_some());

    // One box: it goes with its connections, its binding stays.
    desk.ok("bindings.remove", json!({"id": second["box"]}));
    assert_eq!(desk.box_kind(&second["box"]), None);
    assert_eq!(ids(&desk), all);
    let row = desk.ok("bindings.get", json!({"id": second["id"]}));
    assert_eq!(row["connections"], json!([]));
    desk.ok("undo", json!({}));
    assert!(desk.box_kind(&second["box"]).is_some());
    assert_eq!(
        desk.code("bindings.remove", json!({"id": "nope"})),
        "not_found"
    );
}

/// 13 S72: `bindings.move` takes only `id`, `to` and `wait`: `parent` or `selector` is
/// `bad_args` naming the known arguments, and nothing changes. Fails on the old code: both
/// were arguments that moved an action inside its parent.
#[test]
fn bindings_move_with_parent_or_selector_is_bad_args() {
    let desk = desk();
    let first = desk.ok("bindings.add", keyboard_add(3));
    let before = desk.xml();
    for extra in ["parent", "selector"] {
        let mut args = json!({"id": first["id"], "to": 0});
        args[extra] = json!("x");
        let answer = desk.call("bindings.move", args);
        assert_eq!(answer["code"], "bad_args", "{answer}");
        let text = answer["error"].as_str().unwrap();
        assert!(text.contains(extra) && text.contains("to"), "{text}");
    }
    assert_eq!(desk.xml(), before);
    // A box is not a binding to move.
    assert_eq!(
        desk.code("bindings.move", json!({"id": first["box"], "to": 0})),
        "not_found"
    );
}

/// 16 S90, 06 S83: the API's Undo is refused when the box it added was changed since by
/// someone else (a hand edit), with the one sentence, and the profile is left as it is. Fails
/// on the old code: the whole input was put back over the hand edit.
#[test]
fn an_undo_is_refused_when_the_box_changed_since() {
    let desk = desk();
    let added = desk.ok("bindings.add", keyboard_add(3));
    let made = added["box"].as_str().unwrap().to_owned();
    desk.with(|m| {
        let mut settings = flow::settings_of(m.action(&made).unwrap());
        set_property(&mut settings, "action-label", "string", "By hand");
        m.set_box_settings(&made, &settings).unwrap();
    });
    let before = desk.xml();
    let answer = desk.call("undo", json!({}));
    assert_eq!(answer["code"], "refused", "{answer}");
    assert_eq!(answer["error"], gremlin_core::profile_model::CANT_PUT_BACK);
    assert_eq!(desk.xml(), before);
}

/// 13 S188, C-3 (review B-14): Undo of `bindings.add` leaves no box in the library, and Redo
/// brings the same box back. Read from the library, not the file text (which leaves out boxes
/// nothing reaches). Fails on the old code: the journal put back the input alone, so the added
/// box stayed in the library with nothing reaching it.
#[test]
fn undo_of_bindings_add_leaves_no_box_in_the_library_and_redo_brings_it_back() {
    let desk = desk();
    let library = desk.with(|m| m.library().len());
    let added = desk.ok("bindings.add", keyboard_add(3));
    assert_eq!(desk.with(|m| m.library().len()), library + 1);
    desk.ok("undo", json!({}));
    assert_eq!(desk.with(|m| m.library().len()), library);
    assert_eq!(desk.box_kind(&added["box"]), None);
    desk.ok("redo", json!({}));
    assert_eq!(
        desk.box_kind(&added["box"]).as_deref(),
        Some("map-to-keyboard")
    );
    let row = desk.ok("bindings.get", json!({"id": added["id"]}));
    assert_eq!(row["connections"][0]["to"]["box"], added["box"]);
}

/// 13 S187, 16 S24: a connection that would close a loop with no Wait box is refused with the
/// sentence, code `refused`, and makes no journal step. Fails on the old code: there was no
/// `bindings.connect` (`unknown_call`).
#[test]
fn bindings_connect_refuses_a_loop_and_makes_no_step() {
    let desk = desk();
    let added = desk.ok(
        "bindings.add",
        json!({"device": STICK, "input": {"type": "button", "id": 1},
               "action": {"type": "tempo"}}),
    );
    let tempo = added["box"].clone();
    let toggle = desk.ok(
        "bindings.connect",
        json!({"from": tempo, "point": "short", "action": {"type": "smart-toggle"}}),
    )["box"]
        .clone();
    let steps = |desk: &Desk| {
        desk.ok("undo.list", json!({}))["api"]["undo"]
            .as_array()
            .unwrap()
            .len()
    };
    let (count, before) = (steps(&desk), desk.xml());
    let answer = desk.call("bindings.connect", json!({"from": toggle, "to": tempo}));
    assert_eq!(answer["code"], "refused", "{answer}");
    assert_eq!(
        answer["error"],
        "Not connected: that would make a loop without a Wait box."
    );
    assert_eq!(steps(&desk), count, "no journal step");
    assert_eq!(desk.xml(), before);
}

/// 13 S187: a box that doesn't take what arrives is refused with the model's sentence, code
/// `refused`; an unknown end is `not_found`; giving both or neither of `to` and `action` is
/// `bad_args`. Fails on the old code: no `bindings.connect`.
#[test]
fn bindings_connect_names_the_wrong_type() {
    let desk = desk();
    let axis = desk.ok(
        "bindings.add",
        json!({"device": STICK, "input": {"type": "axis", "id": 1},
               "action": {"type": "response-curve"}}),
    );
    let button = desk.ok(
        "bindings.add",
        json!({"device": STICK, "input": {"type": "button", "id": 2},
               "action": {"type": "tempo"}}),
    );
    let before = desk.xml();
    let answer = desk.call(
        "bindings.connect",
        json!({"from": axis["box"], "to": button["box"]}),
    );
    assert_eq!(answer["code"], "refused", "{answer}");
    assert!(
        answer["error"]
            .as_str()
            .unwrap()
            .starts_with("Not connected: Tempo takes"),
        "{answer}"
    );
    let answer = desk.call(
        "bindings.connect",
        json!({"from": axis["box"], "action": {"type": "tempo"}}),
    );
    assert_eq!(answer["code"], "refused", "{answer}");
    assert_eq!(desk.xml(), before);
    assert_eq!(
        desk.code(
            "bindings.connect",
            json!({"from": "nope", "to": button["box"]})
        ),
        "not_found"
    );
    assert_eq!(
        desk.code(
            "bindings.connect",
            json!({"from": axis["box"], "to": "nope"})
        ),
        "not_found"
    );
    assert_eq!(
        desk.code("bindings.connect", json!({"from": axis["box"]})),
        "bad_args"
    );
}

/// 13 S187: `action` makes the new box and its connection in one step, placed at `order` among
/// the point's connections; one Undo takes both away. Fails on the old code: no
/// `bindings.connect`.
#[test]
fn bindings_connect_with_action_makes_the_box_in_one_step() {
    let desk = desk();
    let added = desk.ok("bindings.add", keyboard_add(3));
    let start = added["id"].clone();
    let library = desk.with(|m| m.library().len());
    let joined = desk.ok(
        "bindings.connect",
        json!({"from": start, "action": {"type": "map-to-vjoy", "settings": {"vjoy-input-id": 9}}, "order": 1}),
    );
    assert_eq!(joined["undo"], true);
    assert_eq!(
        desk.box_kind(&joined["box"]).as_deref(),
        Some("map-to-vjoy")
    );
    let row = desk.ok("bindings.get", json!({"id": start}));
    let first = &row["connections"][0];
    assert_eq!(first["id"], joined["id"]);
    assert_eq!(first["to"]["box"], joined["box"]);
    assert_eq!(first["order"], 1);
    assert_eq!(row["actions"], json!(["Map to vJoy", "Map to Keyboard"]));
    desk.ok("undo", json!({}));
    assert_eq!(desk.with(|m| m.library().len()), library);
    let row = desk.ok("bindings.get", json!({"id": start}));
    assert_eq!(row["connections"].as_array().unwrap().len(), 1);
}

/// 13 S188, 16 S8: `bindings.disconnect` removes the connection alone; the box after it, which
/// nothing reaches now, stays in the library with its binding's lane, through Undo and Redo.
/// Fails on the old code: no `bindings.disconnect` (and a `put_input` journal released such a
/// box).
#[test]
fn bindings_disconnect_then_undo_then_redo_keeps_the_unreached_box() {
    let desk = desk();
    let added = desk.ok("bindings.add", keyboard_add(3));
    let (start, made) = (added["id"].clone(), added["box"].clone());
    let connection = desk.ok("bindings.get", json!({"id": start}))["connections"][0]["id"].clone();
    let lane = |desk: &Desk| {
        let id = made.as_str().unwrap().to_owned();
        desk.with(|m| m.action(&id).map(flow::lane_of))
    };
    let cut = desk.ok("bindings.disconnect", json!({"id": connection}));
    assert_eq!(cut["undo"], true);
    let kept = Lane {
        mode: "Default".to_owned(),
        binding: Some(start.as_str().unwrap().to_owned()),
    };
    assert_eq!(lane(&desk), Some(Some(kept.clone())));
    // The binding still shows the box under its lane.
    let row = desk.ok("bindings.get", json!({"id": start}));
    assert_eq!(row["boxes"][0]["id"], made);
    assert_eq!(row["actions"], json!([]));
    desk.ok("undo", json!({}));
    assert_eq!(lane(&desk), Some(None));
    desk.ok("redo", json!({}));
    assert_eq!(lane(&desk), Some(Some(kept)));
    assert_eq!(
        desk.code("bindings.disconnect", json!({"id": "nope"})),
        "not_found"
    );
}

/// 13 S71 (USER 10 a): a row's input has its shown name and the name given to the control
/// ("" when none); with `mode`, a control with no binding of its own there lists the parent
/// mode's bindings with `inherited_from`; without a mode each binding is listed once. Fails on
/// the old code: the input had no `name` or `custom_name`, and no row was inherited.
#[test]
fn bindings_list_names_a_device_the_profile_has_not_named_yet() {
    let desk = desk();
    desk.ok(
        "bindings.add",
        json!({"device": KNOWN_STICK, "input": {"type": "button", "id": 5},
               "action": {"type": "tempo"}}),
    );
    desk.ok(
        "bindings.add",
        json!({"device": "{00000000-0000-0000-0000-000000000009}",
               "input": {"type": "button", "id": 6}, "action": {"type": "tempo"}}),
    );
    let all = desk.ok("bindings.list", json!({}));
    let rows = all["bindings"].as_array().unwrap();
    let known = rows.iter().find(|r| r["input"]["id"] == 5).unwrap();
    assert_eq!(known["device_name"], "Known Stick", "{all}");
    let unknown = rows.iter().find(|r| r["input"]["id"] == 6).unwrap();
    assert_eq!(unknown["device_name"], "");
    let got = desk.ok("bindings.get", json!({"id": known["id"]}));
    assert_eq!(got["device_name"], "Known Stick", "{got}");
}

#[test]
fn bindings_list_gives_names_custom_names_and_inherited_rows() {
    let desk = desk();
    desk.with(|m| m.set_parent("Flight", Some("Default")).unwrap());
    let parent = desk.ok("bindings.add", keyboard_add(3));
    desk.with(|m| {
        m.set_action_name(
            &InputKey::new(STICK, InputType::JoystickButton, 3, "Default"),
            "Gear lever",
        )
        .unwrap();
    });
    let own = desk.ok(
        "bindings.add",
        json!({"device": STICK, "input": {"type": "button", "id": 4}, "mode": "Flight",
               "action": {"type": "tempo"}}),
    );
    desk.ok(
        "bindings.add",
        json!({"device": STICK, "input": {"type": "button", "id": 4},
               "action": {"type": "tempo"}}),
    );
    let all = desk.ok("bindings.list", json!({}));
    assert_eq!(all["count"], 3);
    assert!(all["bindings"]
        .as_array()
        .unwrap()
        .iter()
        .all(|r| r.get("inherited_from").is_none()));
    let flight = desk.ok("bindings.list", json!({"mode": "Flight"}));
    assert_eq!(flight["count"], 2, "{flight}");
    let rows = flight["bindings"].as_array().unwrap();
    let inherited = rows.iter().find(|r| r["id"] == parent["id"]).unwrap();
    assert_eq!(inherited["inherited_from"], "Default");
    assert_eq!(inherited["mode"], "Flight");
    assert_eq!(inherited["input"]["custom_name"], "Gear lever");
    assert_eq!(inherited["input"]["name"], "Button 3");
    let mine = rows.iter().find(|r| r["id"] == own["id"]).unwrap();
    assert!(mine.get("inherited_from").is_none());
    assert_eq!(mine["mode"], "Flight");
}

/// Answer 8a: export writes a copy and leaves the open profile as it was (no path, still
/// unsaved); import merges another profile's bindings as one Undo step, refuses clashes
/// unless asked, and leaves out a mode the open profile lacks.
#[test]
fn export_and_import() {
    let desk = desk();
    desk.ok("bindings.add", keyboard_add(3));
    let path = desk.dir.0.join("copy.xml");
    let unsaved = desk.ok("profile.state", json!({}))["unsaved"].clone();
    assert_eq!(unsaved, true);
    let written = desk.ok(
        "profile.export",
        json!({"path": path.display().to_string()}),
    );
    let bytes = std::fs::read(&path).unwrap();
    assert_eq!(written["bytes"], bytes.len());
    assert_eq!(String::from_utf8_lossy(&bytes[3..]), desk.xml());
    let state = desk.ok("profile.state", json!({}));
    assert_eq!(state["path"], "", "the open profile keeps no path");
    assert_eq!(state["unsaved"], true, "the open profile is still unsaved");
    assert_eq!(
        desk.code(
            "profile.export",
            json!({"path": path.display().to_string()})
        ),
        "refused"
    );
    assert_eq!(
        desk.code("profile.export", json!({"path": "copy.xml"})),
        "bad_args"
    );

    // Import into a profile that has the same input: left out with its reason (S69), then
    // replaced.
    let copy = path.display().to_string();
    let before = desk.xml();
    let merged = desk.ok("profile.import", json!({"path": copy}));
    assert_eq!(merged["added"], 0);
    assert_eq!(merged["undo"], false);
    assert!(
        merged["left_out"][0]["why"]
            .as_str()
            .unwrap()
            .contains("replace_inputs"),
        "{merged}"
    );
    assert_eq!(
        desk.xml(),
        before,
        "a merge that leaves all out changes nothing"
    );
    let replaced = desk.ok(
        "profile.import",
        json!({"path": copy, "mode": "replace_inputs"}),
    );
    assert_eq!(replaced["replaced"], 1);
    desk.ok("undo", json!({}));
    assert_eq!(desk.xml(), before);

    // Into an empty profile: added.
    desk.ok("undo", json!({}));
    let empty = desk.xml();
    let added = desk.ok("profile.import", json!({"path": copy}));
    assert_eq!(added["added"], 1);
    assert_eq!(desk.ok("bindings.list", json!({}))["count"], 1);
    desk.ok("undo", json!({}));
    assert_eq!(desk.xml(), empty);
}

/// A mode the open profile lacks is left out and named, never made.
#[test]
fn import_leaves_out_a_missing_mode() {
    let desk = desk();
    desk.ok(
        "bindings.add",
        json!({"device": STICK, "input": {"type": "button", "id": 9}, "mode": "Flight",
               "action": {"type": "map-to-keyboard", "settings": {"keys": [{"scan": 30}]}}}),
    );
    let path = desk.dir.0.join("flight.xml");
    desk.ok(
        "profile.export",
        json!({"path": path.display().to_string()}),
    );
    desk.ok("undo", json!({}));
    desk.with(|m| {
        m.delete_mode("Flight").unwrap();
    });
    let answer = desk.ok(
        "profile.import",
        json!({"path": path.display().to_string()}),
    );
    assert_eq!(answer["added"], 0);
    assert_eq!(answer["left_out"][0]["mode"], "Flight");
    assert!(!desk.with(|m| m.mode_exists("Flight")));
}

/// `select_mode` ignores an unknown name, so modes.switch checks it; a known one is shown.
#[test]
fn modes_list_and_switch() {
    let desk = desk();
    let list = desk.ok("modes.list", json!({}));
    let names: Vec<&str> = list["modes"]
        .as_array()
        .unwrap()
        .iter()
        .map(|m| m["name"].as_str().unwrap())
        .collect();
    assert_eq!(names, ["Default", "Flight"]);
    assert_eq!(list["current"], "Default");
    assert_eq!(
        desk.code("modes.switch", json!({"mode": "Nope"})),
        "not_found"
    );
    assert_eq!(*lock(&desk.window.mode), "Default");
    assert_eq!(
        desk.ok("modes.switch", json!({"mode": "Flight"}))["mode"],
        "Flight"
    );
    assert_eq!(*lock(&desk.window.mode), "Flight");
}

/// `undo scope: modes` is Manage Modes' own Undo; a bare undo never reaches it.
#[test]
fn undo_scopes() {
    let desk = desk();
    assert_eq!(
        desk.code("undo", json!({})),
        "refused",
        "nothing of the API's"
    );
    assert!(desk.with(|m| m.mode_exists("Flight")));
    let undone = desk.ok("undo", json!({"scope": "modes"}));
    assert!(undone["text"].as_str().unwrap().starts_with("Undid:"));
    assert!(!desk.with(|m| m.mode_exists("Flight")));
    desk.ok("redo", json!({"scope": "modes"}));
    assert!(desk.with(|m| m.mode_exists("Flight")));
    assert_eq!(desk.code("undo", json!({"scope": "search"})), "refused");
    assert_eq!(desk.code("undo", json!({"scope": "library"})), "not_ready");
    assert_eq!(desk.code("undo", json!({"scope": "plugin"})), "bad_args");
    assert_eq!(desk.code("undo", json!({"scope": "other"})), "bad_args");
}

/// actions.types lists the registry's kinds, filters by input, says when Map to vJoy can't be
/// made, and its settings come from a scratch profile: the open one is untouched.
#[test]
fn action_types_from_the_table_and_a_scratch_profile() {
    let desk = desk();
    let edits = desk.with(|m| m.edit_count());
    let all = desk.ok("actions.types", json!({"details": true}));
    let types = all["types"].as_array().unwrap();
    assert_eq!(types.len(), action_registry::all().len());
    let vjoy = types.iter().find(|t| t["type"] == "map-to-vjoy").unwrap();
    assert_eq!(vjoy["can_create"], true);
    assert!(vjoy["settings"]
        .as_array()
        .unwrap()
        .iter()
        .any(|s| s["name"] == "vjoy-input-id"));
    assert!(types.iter().all(|t| t.get("settable").is_none()));
    assert_eq!(
        desk.with(|m| m.edit_count()),
        edits,
        "the open profile is untouched"
    );

    let axis = desk.ok("actions.types", json!({"input": "axis"}));
    assert!(axis["types"]
        .as_array()
        .unwrap()
        .iter()
        .all(|t| t["inputs"].as_array().unwrap().contains(&json!("axis"))));
    desk.vjoy.store(false, Ordering::SeqCst);
    let none = desk.ok("actions.types", json!({}));
    let vjoy = none["types"]
        .as_array()
        .unwrap()
        .iter()
        .find(|t| t["type"] == "map-to-vjoy")
        .unwrap()
        .clone();
    assert_eq!(vjoy["can_create"], false);
}

/// 13 S71: each kind gives its points by name (a set that changes in number as {set: ...})
/// and whether it changes the value; Wait is listed and the retired Reference is not. Fails on
/// the old code: the list came from the plugin table, with no `points` or `changes_value`, and
/// held Reference.
#[test]
fn actions_types_gives_points_changes_value_wait_and_no_reference() {
    let desk = desk();
    let types = desk.ok("actions.types", json!({}))["types"].clone();
    let kind = |tag: &str| {
        types
            .as_array()
            .unwrap()
            .iter()
            .find(|t| t["type"] == tag)
            .cloned()
    };
    assert!(kind("reference").is_none());
    let wait = kind("wait").expect("Wait is listed");
    assert_eq!(wait["points"], json!(["out"]));
    let tempo = kind("tempo").unwrap();
    assert_eq!(tempo["points"], json!(["short", "long"]));
    assert_eq!(kind("chain").unwrap()["points"], json!({"set": "steps"}));
    assert_eq!(kind("map-to-vjoy").unwrap()["points"], json!([]));
    assert_eq!(kind("response-curve").unwrap()["changes_value"], true);
    assert_eq!(tempo["changes_value"], false);
}

/// 13 S72, 16 S23: a Chain is a flat box now (its steps are its points), so `bindings.add`
/// makes one; a `settings` that carries other actions is `bad_args` naming the known
/// settings, and nothing is left behind. Replaces `nested_actions_are_refused`. Fails on the
/// old code: a Chain (a container) was refused.
#[test]
fn chain_is_a_flat_box_now_and_settings_that_carry_actions_are_bad_args() {
    let desk = desk();
    let chain = desk.ok(
        "bindings.add",
        json!({"device": STICK, "input": {"type": "button", "id": 1},
               "action": {"type": "chain"}}),
    );
    assert_eq!(desk.box_kind(&chain["box"]).as_deref(), Some("chain"));
    let before = desk.xml();
    let library = desk.with(|m| m.library().len());
    let answer = desk.call(
        "bindings.add",
        json!({"device": STICK, "input": {"type": "button", "id": 2},
               "action": {"type": "chain", "settings": {"actions": ["map-to-keyboard"]}}}),
    );
    assert_eq!(answer["code"], "bad_args", "{answer}");
    assert!(answer["error"]
        .as_str()
        .unwrap()
        .contains("has no setting 'actions'"));
    assert_eq!(desk.xml(), before);
    assert_eq!(desk.with(|m| m.library().len()), library);
}

/// profile.get gives the summary and the text a Save would write; profile.state the file,
/// both unsaved answers and the Run.
#[test]
fn profile_get_and_state() {
    let desk = desk();
    desk.ok("bindings.add", keyboard_add(3));
    let xml = desk.ok("profile.get", json!({"part": "xml"}));
    assert_eq!(xml["xml"], desk.xml());
    let summary = desk.ok("profile.get", json!({}));
    assert_eq!(
        summary["modes"][1],
        json!({"name": "Flight", "parent": null})
    );
    let state = desk.ok("profile.state", json!({}));
    assert_eq!(state["name"], "Untitled");
    assert_eq!(state["run"], "stopped");
    assert_eq!(state["mode"], "Default");
    assert_eq!(state["title_star"], true);
    assert_eq!(state["edit_locked"], false);
}

/// 13 S61 (04 S11): profile.get's `unfinished` names each box as `left_out` and `busy` do,
/// "<box name> (<mode>): <first error>" for a box only its lane holds, not the window's old
/// "<name>: <error>" text. Fails on the old code: `unfinished` was the window's list
/// (`unfinished_actions`), which has no mode in it.
#[test]
fn profile_get_names_the_unfinished_boxes_as_the_save_does() {
    let desk = desk();
    assert_eq!(desk.ok("profile.get", json!({}))["unfinished"], json!([]));
    desk.ok("bindings.add", keyboard_add(3));
    desk.with(|m| {
        let lane = Lane {
            mode: "Default".to_owned(),
            binding: None,
        };
        m.add_box(
            "text-to-speech",
            InputType::JoystickButton,
            lane,
            None,
            &CreateEnv::default(),
        )
        .unwrap();
    });
    let named = desk.with(|m| m.unfinished_boxes());
    assert_eq!(named.len(), 1, "{named:?}");
    assert!(
        named[0].starts_with("Text to Speech (Default): "),
        "{named:?}"
    );
    let summary = desk.ok("profile.get", json!({}));
    assert_eq!(summary["unfinished"], json!(named));
}

/// 13 S69 (answer 2a, 2026-12-24; 04 S11): profile.export follows profile.save's rule. A profile
/// with an unfinished box is `busy` naming it and writes nothing; with `without_unfinished: true`
/// the copy is written without the box, `left_out` names it, and the open profile keeps it.
/// Fails on the old code: the copy was written at once, the box dropped without a word.
#[test]
fn export_with_unfinished_boxes_is_busy_unless_told() {
    let desk = desk();
    desk.ok("bindings.add", keyboard_add(3));
    // A Text to Speech box with no text, in Default's lane: the file would leave it out.
    desk.with(|m| {
        let lane = Lane {
            mode: "Default".to_owned(),
            binding: None,
        };
        m.add_box(
            "text-to-speech",
            InputType::JoystickButton,
            lane,
            None,
            &CreateEnv::default(),
        )
        .unwrap();
    });
    let named = desk.with(|m| m.unfinished_boxes());
    assert_eq!(named.len(), 1, "one unfinished box: {named:?}");
    let path = desk.dir.0.join("unfinished-copy.xml");
    let args = json!({"path": path.display().to_string()});
    let answer = desk.call("profile.export", args.clone());
    assert_eq!(answer["code"], "busy", "{answer}");
    let text = answer["error"].as_str().unwrap();
    assert!(
        text.starts_with("The copy wasn't written: 1 box isn't finished and would be left out: "),
        "{text}"
    );
    assert!(text.contains(&named[0]), "{text}");
    assert!(
        text.ends_with("Finish it first, or give without_unfinished: true to export without it."),
        "{text}"
    );
    assert!(!path.exists(), "nothing was written");

    let written = desk.ok(
        "profile.export",
        json!({"path": path.display().to_string(), "without_unfinished": true}),
    );
    assert_eq!(written["left_out"], json!(named));
    let bytes = std::fs::read(&path).unwrap();
    assert_eq!(written["bytes"], bytes.len());
    assert_eq!(String::from_utf8_lossy(&bytes[3..]), desk.xml());
    assert_eq!(
        desk.with(|m| m.unfinished_boxes()),
        named,
        "the open profile keeps the box"
    );
    // Nothing unfinished: written at once, nothing left out.
    let clean = desk.dir.0.join("clean-copy.xml");
    let desk = self::desk();
    desk.ok("bindings.add", keyboard_add(3));
    let written = desk.ok(
        "profile.export",
        json!({"path": clean.display().to_string()}),
    );
    assert_eq!(written["left_out"], json!([]));
}

/// S69, Q5 (M2): profile.export never writes into the program's own folder, the Gremlin
/// Platforms folder or onto the open profile's own file (a Save without History), whatever
/// the spelling. Fails on the old code: only a relative path and an existing file without
/// overwrite were refused, so each of these was written.
#[test]
fn export_refuses_the_programs_own_files() {
    let desk = desk();
    desk.ok("bindings.add", keyboard_add(3));
    let own = desk.dir.0.join("mine.xml");
    std::fs::write(&own, "old").unwrap();
    desk.with(|m| m.set_fpath(Some(own.clone())));
    for path in [
        desk.dir.0.join("Program").join("copy.xml"),
        desk.dir
            .0
            .join("gremlin platforms")
            .join("profiles")
            .join("copy.xml"),
        desk.dir
            .0
            .join("Gremlin Platforms")
            .join("..")
            .join("Program")
            .join("x.xml"),
        PathBuf::from(own.display().to_string().to_uppercase()),
    ] {
        assert_eq!(
            desk.code(
                "profile.export",
                json!({"path": path.display().to_string(), "overwrite": true}),
            ),
            "refused",
            "{}",
            path.display()
        );
    }
    assert_eq!(std::fs::read_to_string(&own).unwrap(), "old");
    // Beside them is fine.
    desk.ok(
        "profile.export",
        json!({"path": desk.dir.0.join("Programs.xml").display().to_string()}),
    );
}

/// S69: a device the open profile lacks is left out with its reason, never added. Fails on
/// the old code: the input was added (added: 1).
#[test]
fn import_leaves_out_a_missing_device() {
    let desk = desk();
    desk.ok("bindings.add", keyboard_add(3));
    let path = desk.dir.0.join("stick.xml");
    desk.ok(
        "profile.export",
        json!({"path": path.display().to_string()}),
    );
    let other = self::desk();
    let before = other.xml();
    let answer = other.ok(
        "profile.import",
        json!({"path": path.display().to_string()}),
    );
    assert_eq!(answer["added"], 0);
    assert!(answer["left_out"][0]["why"]
        .as_str()
        .unwrap()
        .contains("isn't in the profile"));
    assert_eq!(other.xml(), before);
}

/// Q10: the API's Undo clears a vJoy output that bindings.add selected once nothing uses it,
/// and Redo selects it again; an output another binding still uses stays selected. Fails on the
/// old code: Undo never cleared (the claim stayed in the module file).
#[test]
fn undo_unticks_a_claim_the_api_ticked() {
    let desk = desk();
    let vjoy7 = json!({"device": STICK, "input": {"type": "button", "id": 1},
                       "action": {"type": "map-to-vjoy", "settings": {"vjoy-input-id": 7}}});
    desk.ok("bindings.add", vjoy7);
    assert!(lock(&desk.claims.claimed).contains(&(1, "button", 7)));
    let undone = desk.ok("undo", json!({}));
    assert_eq!(undone["cleared"], json!(["vJoy 1 Button 7"]));
    assert!(!lock(&desk.claims.claimed).contains(&(1, "button", 7)));
    let redone = desk.ok("redo", json!({}));
    assert_eq!(redone["selected"], json!(["vJoy 1 Button 7"]));
    assert!(lock(&desk.claims.claimed).contains(&(1, "button", 7)));
    // A second binding to the same output: undoing it leaves the claim (the first uses it).
    desk.ok(
        "bindings.add",
        json!({"device": STICK, "input": {"type": "button", "id": 2},
               "action": {"type": "map-to-vjoy", "settings": {"vjoy-input-id": 7}}}),
    );
    let undone = desk.ok("undo", json!({}));
    assert_eq!(undone["cleared"], json!([]));
    assert!(lock(&desk.claims.claimed).contains(&(1, "button", 7)));
}

/// S73: modes.list answers the Startup Mode. Fails on the old code: no `startup` key.
#[test]
fn modes_list_answers_the_startup_mode() {
    let desk = desk();
    desk.ok(
        "profile.settings",
        json!({"set": {"startup_mode": "Flight"}}),
    );
    assert_eq!(desk.ok("modes.list", json!({}))["startup"], "Flight");
}

/// S68: profile.get answers the settings and scripts parts as profile.settings and
/// scripts.list do. Fails on the old code: `part` allowed only summary and xml (bad_args).
#[test]
fn profile_get_settings_and_scripts_parts() {
    let desk = desk();
    let settings = desk.ok("profile.get", json!({"part": "settings"}));
    assert_eq!(settings, desk.ok("profile.settings", json!({})));
    let scripts = desk.ok("profile.get", json!({"part": "scripts"}));
    assert_eq!(scripts["count"], 0);
}

/// S72, 05 S46: bindings.set {treat_as} changes a binding's Treat as through the model's rule;
/// it removes the binding's connections (the boxes stay), so that needs confirm: true; Undo
/// puts it back; a type the input can't be treated as is bad_args. Fails on the old code: Treat
/// as removed a root action's list, and get had no `connections`.
#[test]
fn treat_as_needs_confirm_and_undoes() {
    let desk = desk();
    let added = desk.ok(
        "bindings.add",
        json!({"device": STICK, "input": {"type": "axis", "id": 1},
               "action": {"type": "map-to-vjoy"}}),
    );
    let id = added["id"].clone();
    let before = desk.xml();
    assert_eq!(
        desk.code("bindings.set", json!({"id": id, "treat_as": "button"})),
        "refused"
    );
    assert_eq!(desk.xml(), before);
    assert_eq!(
        desk.code(
            "bindings.set",
            json!({"id": id, "treat_as": "hat", "confirm": true})
        ),
        "bad_args"
    );
    let done = desk.ok(
        "bindings.set",
        json!({"id": id, "treat_as": "button", "confirm": true}),
    );
    assert_eq!(done["changed"], json!(["treat_as"]));
    let row = desk.ok("bindings.get", json!({"id": id}));
    assert_eq!(row["behavior"], "button");
    assert_eq!(row["actions"], json!([]));
    assert_eq!(row["connections"], json!([]), "its connections went");
    // The box it led to stays, under the binding's lane.
    assert_eq!(row["boxes"][0]["id"], added["box"]);
    desk.ok("undo", json!({}));
    assert_eq!(desk.xml(), before);
}

/// S64, S83: bindings.add / set / remove / move / connect / disconnect and modes.switch take
/// `wait`. Fails on the old code: `wait` was an unknown argument (bad_args), and connect and
/// disconnect were no calls.
#[test]
fn binding_writes_and_modes_switch_take_wait() {
    let desk = desk();
    let added = desk.call("bindings.add", {
        let mut args = keyboard_add(3);
        args["wait"] = json!(true);
        args
    });
    assert_eq!(added["ok"], true, "{added}");
    let id = added["result"]["id"].clone();
    let made = added["result"]["box"].clone();
    let joined = desk.ok(
        "bindings.connect",
        json!({"from": id, "action": {"type": "tempo"}, "wait": true}),
    );
    for (name, args) in [
        ("bindings.set", json!({"id": id, "note": "x", "wait": true})),
        ("bindings.move", json!({"id": id, "to": 0, "wait": true})),
        (
            "bindings.disconnect",
            json!({"id": joined["id"], "wait": true}),
        ),
        (
            "bindings.connect",
            json!({"from": id, "to": made, "wait": true}),
        ),
        ("modes.switch", json!({"mode": "Flight", "wait": true})),
        ("bindings.remove", json!({"id": id, "wait": true})),
    ] {
        let answer = desk.call(name, args);
        assert_eq!(answer["ok"], true, "{name}: {answer}");
    }
}

/// Undo with scope pack (Restore Import) changes bindings the API's steps hold: they all go.
/// Fails on the old code: the API's steps stayed and could put back a stale input.
#[test]
fn pack_undo_forgets_the_api_steps() {
    let desk = desk();
    desk.ok("bindings.add", keyboard_add(3));
    assert_eq!(
        desk.ok("undo.list", json!({}))["api"]["undo"]
            .as_array()
            .unwrap()
            .len(),
        1
    );
    desk.ok("undo", json!({"scope": "pack"}));
    assert_eq!(desk.pack_undos.load(Ordering::SeqCst), 1);
    assert!(desk.ok("undo.list", json!({}))["api"]["undo"]
        .as_array()
        .unwrap()
        .is_empty());
}

/// 13 S7: an input the API changed has its History entry marked "(by API)" whoever saves: a
/// `bindings.set`, then a save outside the API (as the window's Save, no `made_by`), marks
/// that input's entry and not one of another input edited by hand; the save forgets the mark,
/// so the next hand edit of that input is not marked. Fails on the old code: the API's
/// writes left no mark on the model, so a save outside `made_by("api")` marked nothing.
#[test]
fn an_api_edit_is_marked_by_api_whoever_saves() {
    let desk = desk();
    let api = desk.ok("bindings.add", keyboard_add(3));
    let hand = desk.ok("bindings.add", keyboard_add(5));
    let start_of = |answer: &Value| answer["id"].as_str().unwrap().to_owned();
    let path = desk.dir.0.join("marked.xml");
    let (by_api, by_hand) = (
        InputKey::new(STICK, InputType::JoystickButton, 3, "Default"),
        InputKey::new(STICK, InputType::JoystickButton, 5, "Default"),
    );
    // The window's Save: the model's save, its entries recorded with no `made_by`.
    let save = |folder: &str| {
        let saved = desk
            .with(|m| m.save(&path, |_| None, |_, _| Ok(())))
            .unwrap();
        let h =
            crate::library_host::tests::history(&desk.dir.0.join(folder), Arc::new(SystemClock));
        gremlin_core::history_profile::record_save(
            &h,
            &path.to_string_lossy(),
            "marked.xml",
            saved.before.as_deref(),
            &saved.text,
            &|_: &str, _: &str| "Stick".to_owned(),
            &saved.by_api,
        );
        h.flush();
        let entries: Vec<(String, Value)> = h
            .entries(Some("profile"))
            .iter()
            .filter(|e| e.get("kind").and_then(Value::as_str) == Some("input"))
            .map(|e| {
                (
                    e.get("title")
                        .and_then(Value::as_str)
                        .unwrap_or_default()
                        .to_owned(),
                    e.get("by").cloned().unwrap_or(Value::Null),
                )
            })
            .collect();
        (saved, entries)
    };
    // The two adds go with the first save.
    let (first, _) = save("history-1");
    assert_eq!(first.by_api, [by_api.clone(), by_hand.clone()]);

    desk.ok(
        "bindings.set",
        json!({"id": api["box"], "settings": {"keys": [{"scan": 31, "extended": true}]}}),
    );
    desk.with(|m| m.remove_start(&start_of(&hand))).unwrap();
    let (second, entries) = save("history-2");
    assert_eq!(second.by_api, std::slice::from_ref(&by_api));
    let marked = |button: &str| {
        entries
            .iter()
            .find(|(title, _)| title.contains(button))
            .unwrap_or_else(|| panic!("no entry for {button}: {entries:?}"))
            .clone()
    };
    let (title, by) = marked("Button 3");
    assert!(title.ends_with(" (by API)"), "{title}");
    assert_eq!(by, "api");
    let (title, by) = marked("Button 5");
    assert!(!title.contains("(by API)"), "{title}");
    assert_eq!(by, Value::Null);

    // The save forgot the mark: a hand edit of the same input now is not marked.
    desk.with(|m| m.remove_start(&start_of(&api))).unwrap();
    let (third, entries) = save("history-3");
    assert!(third.by_api.is_empty());
    assert_eq!(entries.len(), 1, "{entries:?}");
    assert!(!entries[0].0.contains("(by API)"), "{entries:?}");
    assert_eq!(entries[0].1, Value::Null);
}

/// 13 S71, S124: a call's `device` is an id or a shown name by the one device match. Fails on
/// the old code: `bindings.list` compared the text with the stored ids only, so a shown name
/// answered an empty list with no error (and `bindings.add` stored the name as the id).
#[test]
fn a_device_argument_may_be_a_shown_name_and_a_missing_one_is_not_found() {
    let desk = desk();
    desk.ok(
        "bindings.add",
        json!({"device": "known stick", "input": {"type": "button", "id": 5},
               "action": {"type": "tempo"}}),
    );
    let by_id = desk.ok("bindings.list", json!({"device": KNOWN_STICK}));
    let by_name = desk.ok("bindings.list", json!({"device": "Known  Stick"}));
    assert_eq!(by_id["bindings"].as_array().unwrap().len(), 1, "{by_id}");
    assert_eq!(by_name, by_id);
    assert_eq!(
        desk.code("bindings.list", json!({"device": "No Such Stick"})),
        "not_found"
    );
    assert_eq!(
        desk.code(
            "bindings.add",
            json!({"device": "No Such Stick", "input": {"type": "button", "id": 1},
                   "action": {"type": "tempo"}})
        ),
        "not_found"
    );
}

/// 04 S110 (changed 2026-12-24): profile.export of a profile read with replaced characters writes
/// the placeholder too, so it asks the Save's question: refused with the sentence and nothing
/// written, unless confirm: true. Fails on the old code: the copy was written at once.
#[test]
fn export_of_replaced_characters_is_refused_unless_confirmed() {
    let desk = desk();
    desk.ok("bindings.add", keyboard_add(3));
    desk.with(|m| m.note_characters_replaced());
    let path = desk.dir.0.join("replaced-copy.xml");
    let args = json!({"path": path.display().to_string()});
    let answer = desk.call("profile.export", args.clone());
    assert_eq!(answer["code"], "refused", "{answer}");
    assert_eq!(
        answer["error"],
        "This file had characters that couldn't be read; saving replaces them with a placeholder. Save anyway?"
    );
    assert!(!path.exists(), "nothing was written");
    let written = desk.ok(
        "profile.export",
        json!({"path": path.display().to_string(), "confirm": true}),
    );
    assert_eq!(written["bytes"], std::fs::read(&path).unwrap().len());
}
