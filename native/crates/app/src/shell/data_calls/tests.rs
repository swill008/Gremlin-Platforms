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
use gremlin_core::profile_model::ModeEdit;

use super::*;
use crate::profile_host::tests::TempDir;

pub(super) const STICK: &str = "11111111-1111-4111-8111-111111111111";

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
    pub(super) pane: Arc<AtomicBool>,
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
    let pane = Arc::new(AtomicBool::new(false));
    let vjoy = Arc::new(AtomicBool::new(true));
    let window = Arc::new(FakeWindow {
        mode: Mutex::new("Default".to_owned()),
        modes: vec!["Default".to_owned(), "Flight".to_owned()],
    });
    let api = ControlApi::new(Arc::new(SystemClock), || true, "test");
    let (run, pane_flag, vjoy_flag) = (Arc::clone(&running), Arc::clone(&pane), Arc::clone(&vjoy));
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
        env_for: Arc::new(|_: &str, _: InputType| CreateEnv {
            vjoy_first: Some((1, Some(1))),
            ..CreateEnv::default()
        }),
        load_context: Arc::new(rules_context),
        write_file: Arc::new(|path: &Path, bytes: &[u8]| {
            std::fs::write(path, bytes).map_err(|e| e.to_string())
        }),
        window: Some(Arc::clone(&window) as Arc<dyn Window>),
        running: Arc::new(move || run.load(Ordering::SeqCst)),
        run_mode: Arc::new(|| None),
        pane_dirty: Arc::new(move || pane_flag.load(Ordering::SeqCst)),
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
        pane,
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

/// bindings.add makes a flat Map to Keyboard through the shared builder; list and get show
/// it by its root's id; Undo gives the text before, Redo the text after (answer 7a).
/// Fails on the old code: no `bindings.*`, no API journal.
#[test]
fn add_list_get_undo_redo() {
    let desk = desk();
    let before = desk.xml();
    let added = desk.ok("bindings.add", keyboard_add(3));
    let root = added["id"].as_str().unwrap().to_owned();
    assert_eq!(added["mode"], "Default");
    let after = desk.xml();
    assert_ne!(before, after);

    let list = desk.ok("bindings.list", json!({"device": STICK}));
    assert_eq!(list["count"], 1);
    let row = &list["bindings"][0];
    assert_eq!(row["id"], root.as_str());
    assert_eq!(row["input"], json!({"type": "button", "id": 3}));
    assert_eq!(row["note"], "Gear");
    assert_eq!(row["actions"][0]["type"], "map-to-keyboard");
    assert_eq!(row["actions"][0]["unfinished"], false);

    let got = desk.ok("bindings.get", json!({"id": root}));
    let keyboard = got["tree"]
        .as_array()
        .unwrap()
        .iter()
        .find(|a| a["type"] == "map-to-keyboard")
        .unwrap()
        .clone();
    assert_eq!(keyboard["keys"], json!([{"scan": 30, "extended": false}]));
    // An action's own id finds its binding too.
    let by_action = desk.ok("bindings.get", json!({"id": keyboard["id"]}));
    assert_eq!(by_action["id"], root.as_str());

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
    let got = desk.ok("bindings.get", json!({"id": added["action_id"]}));
    let vjoy = got["tree"]
        .as_array()
        .unwrap()
        .iter()
        .find(|a| a["type"] == "map-to-vjoy")
        .unwrap()
        .clone();
    assert_eq!(vjoy["settings"]["vjoy-input-id"], "7");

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

/// 04 S49 and 05 S31-S34: while running or with a pane's edits not applied every write is
/// refused and nothing changes; reads still work.
#[test]
fn writes_are_refused_while_running_or_with_a_pane_open() {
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
    desk.running.store(false, Ordering::SeqCst);
    desk.pane.store(true, Ordering::SeqCst);
    assert_eq!(desk.code("bindings.add", keyboard_add(4)), "not_ready");
    desk.pane.store(false, Ordering::SeqCst);
    assert_eq!(desk.xml(), before);
    // The step refused while running was kept.
    desk.ok("undo", json!({}));
}

/// set, remove and move, each undone.
#[test]
fn set_remove_move_and_their_undo() {
    let desk = desk();
    let first = desk.ok("bindings.add", keyboard_add(3));
    let second = desk.ok("bindings.add", keyboard_add(3));
    let action = first["action_id"].clone();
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
    desk.ok("undo", json!({}));
    // Undo puts the same ids back, in the same places (the library may list them later).
    assert_eq!(ids(&desk), all);
    assert_eq!(
        desk.code("bindings.remove", json!({"id": "nope"})),
        "not_found"
    );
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

/// actions.types lists the plugin table, filters by input, says when Map to vJoy can't be
/// made, and its settings come from a scratch profile: the open one is untouched.
#[test]
fn action_types_from_the_table_and_a_scratch_profile() {
    let desk = desk();
    let edits = desk.with(|m| m.edit_count());
    let all = desk.ok("actions.types", json!({"details": true}));
    let types = all["types"].as_array().unwrap();
    assert_eq!(types.len(), gremlin_actions::plugin_table::PLUGINS.len());
    let vjoy = types.iter().find(|t| t["type"] == "map-to-vjoy").unwrap();
    assert_eq!(vjoy["can_create"], true);
    assert!(vjoy["settings"]
        .as_array()
        .unwrap()
        .iter()
        .any(|s| s["name"] == "vjoy-input-id"));
    assert_eq!(vjoy["settable"], true);
    let chain = types.iter().find(|t| t["type"] == "chain").unwrap();
    assert_eq!(chain["settable"], false);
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

/// Answer 6a: an action that holds other actions is refused by bindings.add, nothing left.
#[test]
fn nested_actions_are_refused() {
    let desk = desk();
    let before = desk.xml();
    assert_eq!(
        desk.code(
            "bindings.add",
            json!({"device": STICK, "input": {"type": "button", "id": 1},
                   "action": {"type": "chain"}}),
        ),
        "bad_args"
    );
    assert_eq!(desk.xml(), before);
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

/// S72: bindings.set {treat_as} changes a binding's Treat as through the pages' rule; it
/// removes the binding's actions, so that needs confirm: true; Undo puts it back; a type the
/// input can't be treated as is bad_args. Fails on the old code: `treat_as` was an unknown
/// argument (bad_args) and nothing changed.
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
    desk.ok("undo", json!({}));
    assert_eq!(desk.xml(), before);
}

/// S64: bindings.add / set / remove / move and modes.switch take `wait`. Fails on the old
/// code: `wait` was an unknown argument (bad_args).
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
    for (name, args) in [
        ("bindings.set", json!({"id": id, "note": "x", "wait": true})),
        ("bindings.move", json!({"id": id, "to": 0, "wait": true})),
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
    desk.ok("bindings.add", keyboard_add(5));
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
        json!({"id": api["action_id"], "settings": {"keys": [{"scan": 31, "extended": true}]}}),
    );
    desk.with(|m| m.remove_binding(&by_hand, 0)).unwrap();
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
    desk.with(|m| m.remove_binding(&by_api, 0)).unwrap();
    let (third, entries) = save("history-3");
    assert!(third.by_api.is_empty());
    assert_eq!(entries.len(), 1, "{entries:?}");
    assert!(!entries[0].0.contains("(by API)"), "{entries:?}");
    assert_eq!(entries[0].1, Value::Null);
}
