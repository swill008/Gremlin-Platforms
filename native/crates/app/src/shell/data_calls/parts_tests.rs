// SPDX-License-Identifier: GPL-3.0-only

//! Batch 2's profile calls (`profile.settings`, `scripts.*`, `modes.add / rename / remove`)
//! over the same desk as `tests.rs` (a plain open profile, fake main window), through the
//! control API's own dispatch. Every test fails on the old code: none of these calls was
//! registered (`unknown_call`).

#![allow(clippy::unwrap_used, clippy::expect_used, reason = "test code")]

use std::path::Path;
use std::sync::atomic::Ordering;
use std::time::Duration;

use gremlin_core::error::GremlinError;
use gremlin_core::event::InputType;
use gremlin_core::keys::Key;
use gremlin_core::library_profiles::OpenSlot;
use gremlin_core::logical_rows::{Ident, LogicalRow};
use gremlin_core::osc_rows::OscRow;
use gremlin_core::script_list::{
    Declared, KeyFromCode, LogicalRefs, OscRefs, ScriptLoader, ScriptProfile, Shape,
};

use super::tests::{desk, desk_with, keyboard_add, Desk, STICK};
use super::*;

// ---- a script list over the desk's profile, with no interpreter ---------------------------

struct SlotProfile(Arc<OpenSlot>);

impl ScriptProfile for SlotProfile {
    fn with_profile(&self, f: &mut dyn FnMut(Option<&mut ProfileModel>)) {
        f(lock(&self.0.profile).as_mut());
    }
}

/// Holds script starts until it opens (bounded: 10 s at most).
#[derive(Default)]
pub(super) struct Gate {
    open: Mutex<bool>,
    opened: std::sync::Condvar,
}

impl Gate {
    pub(super) fn open(&self) {
        *lock(&self.open) = true;
        self.opened.notify_all();
    }

    fn wait(&self) {
        let held = lock(&self.open);
        let _ = self
            .opened
            .wait_timeout_while(held, Duration::from_secs(10), |open| !*open);
    }
}

/// Every script file declares the same variables (after the gate, when there is one).
struct FakeLoader(Option<Arc<Gate>>);

impl ScriptLoader for FakeLoader {
    fn declare(&self, _: &Path) -> Result<Vec<Declared>, String> {
        if let Some(gate) = &self.0 {
            gate.wait();
        }
        let declared = |name: &str, shape: Shape| Declared {
            name: name.to_owned(),
            description: format!("The {name}"),
            is_optional: true,
            shape,
        };
        Ok(vec![
            declared("Flag", Shape::Bool { value: false }),
            declared(
                "Count",
                Shape::Int {
                    value: 1,
                    min: 0,
                    max: 10,
                },
            ),
            declared(
                "Pick",
                Shape::Selection {
                    options: vec!["a".to_owned(), "b".to_owned()],
                    index: 0,
                },
            ),
            declared("Where", Shape::Mode),
            declared("Key", Shape::Keyboard),
        ])
    }
}

struct NoLogical;

impl LogicalRefs for NoLogical {
    fn inputs_of_type(&self, _: &[InputType]) -> Vec<LogicalRow> {
        Vec::new()
    }
    fn create(&self, _: InputType) -> Result<LogicalRow, String> {
        Err("no Logical Device here".to_owned())
    }
    fn identifier_of_uid(&self, _: &str) -> Option<Ident> {
        None
    }
    fn uid_of(&self, _: InputType, _: i64) -> Option<String> {
        None
    }
    fn exists(&self, _: Ident) -> bool {
        false
    }
    fn label_of(&self, _: Ident) -> Result<String, String> {
        Err("no such control".to_owned())
    }
    fn resolve_reference(
        &self,
        _: Option<&str>,
        _: InputType,
        _: i64,
    ) -> (Option<Ident>, Option<String>) {
        (None, None)
    }
}

struct NoOsc;

impl OscRefs for NoOsc {
    fn rows(&self) -> Vec<OscRow> {
        Vec::new()
    }
    fn by_uid(&self, _: &str) -> Option<OscRow> {
        None
    }
}

struct NoKeys;

impl KeyFromCode for NoKeys {
    fn key_from_code(&self, _: u32, _: bool) -> Result<Key, GremlinError> {
        Err(GremlinError::keyboard("no keys here"))
    }
}

/// The Scripts page's list over the desk's profile (`tests::desk` puts it in the world).
pub(super) fn script_list(slot: &Arc<OpenSlot>, gate: Option<Arc<Gate>>) -> ScriptList {
    ScriptList::new(
        Arc::new(SlotProfile(Arc::clone(slot))),
        Arc::new(FakeLoader(gate)),
        Arc::new(NoLogical),
        Arc::new(NoOsc),
        Arc::new(NoKeys),
    )
}

fn settings(desk: &Desk) -> Value {
    desk.ok("profile.settings", json!({}))
}

// ---- registration ---------------------------------------------------------------------

/// Every batch-2 profile call is in `help`. Fails on the old code: none was registered.
#[test]
fn the_calls_are_registered() {
    let desk = desk();
    let help = desk.ok("help", json!({})).to_string();
    for name in [
        "profile.settings",
        "scripts.list",
        "scripts.set",
        "modes.add",
        "modes.rename",
        "modes.remove",
    ] {
        assert!(
            help.contains(&format!("\"{name}\"")),
            "{name} is not in help"
        );
    }
}

// ---- profile.settings -----------------------------------------------------------------

/// Get shows what the Settings page shows; set changes it as one API Undo step that puts the
/// profile's text back byte for byte (and Redo again). Fails on the old code: no call, and
/// the journal had no settings step.
#[test]
fn settings_round_trip_and_undo() {
    let desk = desk();
    let start = settings(&desk);
    assert_eq!(start["startup_mode"], "Last Active");
    assert_eq!(
        start["startup_modes"],
        json!(["Last Active", "Default", "Flight"])
    );
    assert_eq!(start["macro_delay_from_options"], true);
    assert_eq!(start["options_macro_delay"], 0.05);
    assert_eq!(
        start["vjoy_devices"],
        json!([{"vjoy": 1, "axes": [1, 2, 3]}])
    );
    let text = desk.xml();

    let set = desk.ok(
        "profile.settings",
        json!({"set": {
            "startup_mode": "Flight",
            "macro_delay": 0.2,
            "vjoy_as_input": {"1": true},
            "vjoy_initial_values": {"1": {"2": 0.5}},
        }}),
    );
    assert_eq!(set["changed"], true);
    assert_eq!(set["startup_mode"], "Flight");
    assert_eq!(set["macro_delay"], 0.2);
    assert_eq!(set["macro_delay_from_options"], false);
    assert_eq!(set["vjoy_as_input"], json!([1]));
    assert_eq!(set["vjoy_initial_values"], json!({"1": {"2": 0.5}}));
    let changed = desk.xml();
    assert_ne!(changed, text);
    assert!(desk.with(|m| m.has_unsaved_changes()));

    let undone = desk.ok("undo", json!({}));
    assert_eq!(undone["remaining_redo"], 1);
    assert_eq!(desk.xml(), text);
    assert_eq!(settings(&desk), start);
    desk.ok("redo", json!({}));
    assert_eq!(desk.xml(), changed);
    let list = desk.ok("undo.list", json!({}));
    assert!(list["api"]["undo"][0]
        .as_str()
        .unwrap()
        .contains("Startup Mode"));
}

/// The pages' checks: an unknown Startup Mode, a negative delay, a vJoy or axis this PC
/// lacks are `bad_args` (the pages ignore them silently); a value past 1 is stored as 1 and
/// the answer says so; a set that changes nothing makes no step; nothing bad changes the
/// profile.
#[test]
fn settings_checks_clamp_and_no_change() {
    let desk = desk();
    let text = desk.xml();
    for bad in [
        json!({"startup_mode": "Nowhere"}),
        json!({"macro_delay": -1}),
        json!({"macro_delay": "fast"}),
        json!({"vjoy_as_input": {"9": true}}),
        json!({"vjoy_initial_values": {"1": {"9": 0.5}}}),
        json!({"vjoy_initial_values": {"1": {"1": "high"}}}),
        json!({"colour": 1}),
        json!({}),
    ] {
        assert_eq!(
            desk.code("profile.settings", json!({"set": bad})),
            "bad_args"
        );
    }
    // A good setting beside a bad one stores nothing.
    assert_eq!(
        desk.code(
            "profile.settings",
            json!({"set": {"macro_delay": 0.3, "startup_mode": "Nowhere"}})
        ),
        "bad_args"
    );
    assert_eq!(desk.xml(), text);

    let big = desk.ok(
        "profile.settings",
        json!({"set": {"vjoy_initial_values": {"1": {"1": 3.0}}}}),
    );
    assert_eq!(big["vjoy_initial_values"], json!({"1": {"1": 1.0}}));
    assert_eq!(big["clamped"].as_array().unwrap().len(), 1);

    let same = desk.ok(
        "profile.settings",
        json!({"set": {"startup_mode": "Last Active"}}),
    );
    assert_eq!(same["changed"], false);
    assert_eq!(same["undo"], false);
    let list = desk.ok("undo.list", json!({}));
    assert_eq!(list["api"]["undo"].as_array().unwrap().len(), 1);
}

/// `macro_delay: null` goes back to following Options (the file says so); then Undo.
#[test]
fn macro_delay_null_follows_options() {
    let desk = desk();
    let text = desk.xml();
    desk.ok("profile.settings", json!({"set": {"macro_delay": 0.4}}));
    assert!(!desk.xml().contains("macro-delay-source"));
    let back = desk.ok("profile.settings", json!({"set": {"macro_delay": null}}));
    assert_eq!(back["macro_delay_from_options"], true);
    assert_eq!(desk.xml(), text);
    desk.ok("undo", json!({}));
    assert!(!desk.xml().contains("macro-delay-source"));
}

/// While a Run goes, or a settings dialog has edits not applied, a set is refused and the
/// owner is not asked (it would do nothing and say nothing); reading works.
#[test]
fn settings_refused_while_running_or_a_settings_dialog_has_edits() {
    let desk = desk();
    let text = desk.xml();
    desk.running.store(true, Ordering::SeqCst);
    assert_eq!(
        desk.code("profile.settings", json!({"set": {"macro_delay": 0.3}})),
        "not_ready"
    );
    settings(&desk);
    desk.running.store(false, Ordering::SeqCst);
    let held = desk.hold_settings();
    assert_eq!(
        desk.code("profile.settings", json!({"set": {"macro_delay": 0.3}})),
        "not_ready"
    );
    desk.let_go(held);
    assert_eq!(desk.xml(), text);
}

/// Undo of a settings step is refused while running and the step stays.
#[test]
fn settings_undo_is_refused_while_running_and_kept() {
    let desk = desk();
    let text = desk.xml();
    desk.ok("profile.settings", json!({"set": {"macro_delay": 0.3}}));
    desk.running.store(true, Ordering::SeqCst);
    assert_eq!(desk.code("undo", json!({})), "not_ready");
    desk.running.store(false, Ordering::SeqCst);
    desk.ok("undo", json!({}));
    assert_eq!(desk.xml(), text);
}

// ---- modes ----------------------------------------------------------------------------

/// Add (with a parent), rename and remove are Manage Modes' steps: `undo {scope: modes}`
/// gives the profile's text back, step by step. Fails on the old code: no `modes.*` writes.
#[test]
fn modes_add_rename_remove_and_their_undo() {
    let desk = desk();
    let text = desk.xml();
    let added = desk.ok("modes.add", json!({"name": "  Space   Ops "}));
    assert_eq!(added["name"], "Space Ops");
    assert!(added["modes"]
        .as_array()
        .unwrap()
        .contains(&json!("Space Ops")));
    desk.ok("modes.add", json!({"name": "Cargo", "parent": "Space Ops"}));
    let parents = |desk: &Desk| -> Vec<(String, Option<String>)> {
        desk.with(|m| {
            m.mode_list()
                .iter()
                .map(|x| (x.name.clone(), x.parent.clone()))
                .collect()
        })
    };
    assert!(parents(&desk).contains(&("Cargo".to_owned(), Some("Space Ops".to_owned()))));
    let renamed = desk.ok(
        "modes.rename",
        json!({"mode": "Space Ops", "name": "Orbit"}),
    );
    assert_eq!(
        (renamed["old"].as_str(), renamed["new"].as_str()),
        (Some("Space Ops"), Some("Orbit"))
    );
    assert!(parents(&desk).contains(&("Cargo".to_owned(), Some("Orbit".to_owned()))));
    let removed = desk.ok("modes.remove", json!({"mode": "Cargo"}));
    assert_eq!(removed["bindings_lost"], 0);
    let listed = desk.ok("modes.list", json!({}));
    assert!(!listed["modes"].to_string().contains("Cargo"));

    // Remove, rename, parent, add, add: five steps back.
    for _ in 0..5 {
        desk.ok("undo", json!({"scope": "modes"}));
    }
    assert_eq!(desk.xml(), text);
}

/// What the Manage Modes page does silently is answered with a code: a taken name (ignoring
/// capitals and spacing), a blank one, an unknown mode or parent, the same name, the last mode.
#[test]
fn modes_pre_checks() {
    let desk = desk();
    let text = desk.xml();
    assert_eq!(
        desk.code("modes.add", json!({"name": " flight "})),
        "bad_args"
    );
    assert_eq!(desk.code("modes.add", json!({"name": "   "})), "bad_args");
    assert_eq!(
        desk.code("modes.add", json!({"name": "New", "parent": "Nowhere"})),
        "not_found"
    );
    assert_eq!(
        desk.code("modes.rename", json!({"mode": "Nowhere", "name": "X"})),
        "not_found"
    );
    assert_eq!(
        desk.code("modes.rename", json!({"mode": "Flight", "name": "Default"})),
        "bad_args"
    );
    assert_eq!(
        desk.code("modes.rename", json!({"mode": "Flight", "name": "Flight"})),
        "bad_args"
    );
    assert_eq!(
        desk.code("modes.remove", json!({"mode": "Nowhere"})),
        "not_found"
    );
    desk.ok("modes.remove", json!({"mode": "Flight"}));
    assert_eq!(
        desk.code("modes.remove", json!({"mode": "Default"})),
        "refused"
    );
    desk.ok("undo", json!({"scope": "modes"}));
    assert_eq!(desk.xml(), text);
}

/// While a Run goes, or a settings dialog has edits not applied, mode edits are refused with
/// the existing text and change nothing (the owner would stay silent).
#[test]
fn modes_refused_while_running_or_a_settings_dialog_has_edits() {
    let desk = desk();
    let text = desk.xml();
    desk.running.store(true, Ordering::SeqCst);
    assert_eq!(desk.code("modes.add", json!({"name": "New"})), "not_ready");
    assert_eq!(
        desk.code("modes.rename", json!({"mode": "Flight", "name": "Air"})),
        "not_ready"
    );
    assert_eq!(
        desk.code("modes.remove", json!({"mode": "Flight"})),
        "not_ready"
    );
    desk.running.store(false, Ordering::SeqCst);
    let held = desk.hold_settings();
    assert_eq!(desk.code("modes.add", json!({"name": "New"})), "not_ready");
    desk.let_go(held);
    assert_eq!(desk.xml(), text);
}

/// 4a: removing a mode that has bindings (or is the Startup Mode) needs `confirm: true`; the
/// answer counts what goes; Manage Modes' Undo brings it all back.
#[test]
fn modes_remove_with_bindings_needs_confirm() {
    let desk = desk();
    desk.ok(
        "bindings.add",
        json!({
            "device": STICK,
            "input": {"type": "button", "id": 3},
            "mode": "Flight",
            "action": {"type": "map-to-keyboard", "settings": {"keys": [{"scan": 30, "extended": false}]}},
        }),
    );
    let text = desk.xml();
    assert_eq!(
        desk.code("modes.remove", json!({"mode": "Flight"})),
        "refused"
    );
    assert_eq!(desk.xml(), text);
    let removed = desk.ok("modes.remove", json!({"mode": "Flight", "confirm": true}));
    assert_eq!(removed["bindings_lost"], 1);
    assert_ne!(desk.xml(), text);
    desk.ok("undo", json!({"scope": "modes"}));
    assert_eq!(desk.xml(), text);

    // The Startup Mode is a loss too.
    desk.ok(
        "profile.settings",
        json!({"set": {"startup_mode": "Flight"}}),
    );
    desk.ok(
        "bindings.remove",
        json!({"id": desk.ok("bindings.list", json!({}))["bindings"][0]["id"]}),
    );
    assert_eq!(
        desk.code("modes.remove", json!({"mode": "Flight"})),
        "refused"
    );
    let gone = desk.ok("modes.remove", json!({"mode": "Flight", "confirm": true}));
    assert_eq!(gone["bindings_lost"], 0);
    assert_eq!(settings(&desk)["startup_mode"], "Last Active");
}

/// After a rename the API journal's steps that name the mode follow it: Undo of an older
/// binding step still finds the input and its box. After a delete the steps whose change names
/// the mode (`ModelChange::modes`) are dropped. Fails on the old code: a step held `Touched`
/// inputs, not the model's change, so it had no modes to follow.
#[test]
fn the_journal_follows_a_renamed_or_deleted_mode() {
    let desk = desk();
    let in_flight = json!({
        "device": STICK,
        "input": {"type": "button", "id": 3},
        "mode": "Flight",
        "action": {"type": "map-to-keyboard", "settings": {"keys": [{"scan": 30, "extended": false}]}},
    });
    let added = desk.ok("bindings.add", in_flight.clone());
    desk.ok("modes.rename", json!({"mode": "Flight", "name": "Air"}));
    let renamed = desk.xml();
    assert!(renamed.contains("Air"));
    desk.ok("undo", json!({}));
    let bound = desk.ok("bindings.list", json!({"mode": "Air"}));
    assert_eq!(bound["count"], 0);
    let made = added["box"].as_str().unwrap().to_owned();
    assert!(desk.with(|m| m.action(&made).is_none()));
    desk.ok("redo", json!({}));
    assert_eq!(desk.xml(), renamed);

    // Deleting the mode drops the steps that touched it; the settings step stays.
    desk.ok("profile.settings", json!({"set": {"macro_delay": 0.3}}));
    desk.ok("modes.remove", json!({"mode": "Air", "confirm": true}));
    let list = desk.ok("undo.list", json!({}));
    assert_eq!(list["api"]["undo"].as_array().unwrap().len(), 1);
}

/// A settings step names the Startup Mode: a rename carries into it; a Startup Mode deleted
/// since is Last Active when the step plays.
#[test]
fn a_settings_step_follows_the_startup_mode() {
    let desk = desk();
    desk.ok(
        "profile.settings",
        json!({"set": {"startup_mode": "Flight"}}),
    );
    desk.ok("modes.rename", json!({"mode": "Flight", "name": "Air"}));
    assert_eq!(settings(&desk)["startup_mode"], "Air");
    desk.ok("undo", json!({}));
    assert_eq!(settings(&desk)["startup_mode"], "Last Active");
    desk.ok("redo", json!({}));
    assert_eq!(settings(&desk)["startup_mode"], "Air");
}

// ---- Undo scope pack ------------------------------------------------------------------

/// The pack scope has Undo only: Redo is refused before the import's owner is asked.
#[test]
fn pack_scope_has_no_redo() {
    let desk = desk();
    assert_eq!(desk.code("redo", json!({"scope": "pack"})), "refused");
}

// ---- scripts --------------------------------------------------------------------------

fn script_file(desk: &Desk) -> String {
    let path = desk.dir.0.join("lights.py");
    std::fs::write(&path, "# a script\n").unwrap();
    path.to_string_lossy().into_owned()
}

/// Add needs `confirm` (it runs the file); then the list shows its variables.
fn add_script(desk: &Desk) -> (String, String) {
    let path = script_file(desk);
    let added = desk.ok("scripts.set", json!({"add": path, "confirm": true}));
    let name = added["added"]["name"].as_str().unwrap().to_owned();
    let listed = desk.ok("scripts.list", json!({"wait_started": true}));
    assert_eq!(listed["scripts"][0]["starting"], false, "{listed}");
    (added["added"]["path"].as_str().unwrap().to_owned(), name)
}

/// 2a: add and remove need `confirm: true`; add of a missing file is `not_found`; the list
/// shows the declared variables with type, value, range and options. Fails on the old code:
/// no `scripts.*`, and no handle on the Scripts list.
#[test]
fn scripts_add_list_remove_with_confirm() {
    let desk = desk();
    let path = script_file(&desk);
    let before = desk.xml();
    assert_eq!(desk.code("scripts.set", json!({"add": path})), "refused");
    assert_eq!(
        desk.code(
            "scripts.set",
            json!({"add": "C:\\no\\such.py", "confirm": true})
        ),
        "not_found"
    );
    assert_eq!(
        desk.code("scripts.set", json!({"add": path, "remove": {}})),
        "bad_args"
    );
    assert_eq!(desk.xml(), before);

    let (script_path, name) = add_script(&desk);
    assert_ne!(desk.xml(), before);
    let listed = desk.ok("scripts.list", json!({}));
    let script = &listed["scripts"][0];
    assert_eq!(script["name"], name.as_str());
    assert_eq!(script["ok"], true);
    let by_name = |wanted: &str| -> Value {
        script["variables"]
            .as_array()
            .unwrap()
            .iter()
            .find(|v| v["name"] == wanted)
            .unwrap()
            .clone()
    };
    assert_eq!(by_name("Flag")["type"], "bool");
    assert_eq!(by_name("Flag")["value"], false);
    assert_eq!(by_name("Count")["range"], json!([0.0, 10.0]));
    assert_eq!(by_name("Pick")["options"], json!(["a", "b"]));
    assert_eq!(by_name("Key")["settable"], false);

    assert_eq!(
        desk.code(
            "scripts.set",
            json!({"remove": {"path": script_path, "name": name}})
        ),
        "refused"
    );
    assert_eq!(desk.ok("scripts.list", json!({}))["count"], 1);
    desk.ok(
        "scripts.set",
        json!({"remove": {"path": script_path, "name": name}, "confirm": true}),
    );
    assert_eq!(desk.ok("scripts.list", json!({}))["count"], 0);
}

/// Setting variables: types are checked, a number past its range is clamped by the owner and
/// the answer shows before and after, the profile's text carries the value; unknown names
/// and kinds that need a picker are refused; one bad value stores none.
#[test]
fn scripts_set_variables() {
    let desk = desk();
    let (path, name) = add_script(&desk);
    let script = json!({"path": path, "name": name});
    let before = desk.xml();

    let done = desk.ok(
        "scripts.set",
        json!({"script": script, "set": {"Count": 5, "Flag": true, "Pick": "b", "Where": "Flight"}}),
    );
    let changes = done["changed"].as_array().unwrap();
    assert_eq!(changes.len(), 4);
    let count = changes.iter().find(|c| c["name"] == "Count").unwrap();
    assert_eq!(
        (count["before"].clone(), count["after"].clone()),
        (json!(1), json!(5))
    );
    let with_values = desk.xml();
    assert_ne!(with_values, before);

    let clamped = desk.ok("scripts.set", json!({"script": 0, "set": {"Count": 50}}));
    assert_eq!(clamped["changed"][0]["after"], 10);

    for (bad, code) in [
        (json!({"Count": "many"}), "bad_args"),
        (json!({"Count": 1.5}), "bad_args"),
        (json!({"Flag": 1}), "bad_args"),
        (json!({"Pick": "c"}), "bad_args"),
        (json!({"Where": "Nowhere"}), "bad_args"),
        (json!({"Key": {"scan": 30}}), "bad_args"),
        (json!({"Nope": 1}), "not_found"),
        // A good value beside a bad one stores nothing.
        (json!({"Flag": false, "Count": "many"}), "bad_args"),
    ] {
        assert_eq!(
            desk.code("scripts.set", json!({"script": 0, "set": bad})),
            code
        );
    }
    let flag = desk.ok("scripts.list", json!({}))["scripts"][0]["variables"][0].clone();
    assert_eq!(flag["name"], "Flag");
    assert_eq!(flag["value"], true);
    assert_eq!(
        desk.code("scripts.set", json!({"script": 7, "set": {"Flag": true}})),
        "not_found"
    );
}

/// A Run going: add, set and remove are refused (the owner would say ok and do nothing)
/// and the profile stays as it was.
#[test]
fn scripts_refused_while_running() {
    let desk = desk();
    let (path, name) = add_script(&desk);
    let text = desk.xml();
    desk.running.store(true, Ordering::SeqCst);
    assert_eq!(
        desk.code("scripts.set", json!({"script": 0, "set": {"Flag": true}})),
        "not_ready"
    );
    assert_eq!(
        desk.code(
            "scripts.set",
            json!({"add": script_file(&desk), "confirm": true})
        ),
        "not_ready"
    );
    assert_eq!(
        desk.code(
            "scripts.set",
            json!({"remove": {"path": path, "name": name}, "confirm": true})
        ),
        "not_ready"
    );
    desk.running.store(false, Ordering::SeqCst);
    assert_eq!(desk.xml(), text);
    assert_eq!(desk.ok("scripts.list", json!({}))["count"], 1);
}

/// The binding calls still work beside the new ones (the shared journal is one).
#[test]
fn a_binding_step_and_a_settings_step_undo_in_order() {
    let desk = desk();
    let text = desk.xml();
    desk.ok("bindings.add", keyboard_add(3));
    let with_binding = desk.xml();
    desk.ok("profile.settings", json!({"set": {"macro_delay": 0.3}}));
    desk.ok("undo", json!({}));
    assert_eq!(desk.xml(), with_binding);
    desk.ok("undo", json!({}));
    assert_eq!(desk.xml(), text);
}

// ---- audit fixes (2026-12-20) ---------------------------------------------------------

/// M10: `scripts.list {wait_started}` waits on the API's thread; the main thread only reads.
/// A main runner that times each hop sees no hop as long as the wait. Fails on the old code:
/// the call ran on the main thread whole, so its one hop held the wait (about 300 ms here).
#[test]
fn scripts_list_waits_off_the_main_thread() {
    let gate = Arc::new(Gate::default());
    let desk = desk_with(Some(Arc::clone(&gate)));
    let path = script_file(&desk);
    desk.ok("scripts.set", json!({"add": path, "confirm": true}));
    let longest = Arc::new(Mutex::new(Duration::ZERO));
    let seen = Arc::clone(&longest);
    let clock = gremlin_core::clock::SystemClock;
    desk.api.set_main_runner(Box::new(
        move |_: &str,
              handler: gremlin_core::control::Handler,
              args: Map<String, Value>,
              _: Duration| {
            use gremlin_core::clock::Clock;
            let start = clock.monotonic();
            let out = handler(&args);
            let took = clock.monotonic().saturating_sub(start);
            let mut most = lock(&seen);
            *most = (*most).max(took);
            out
        },
    ));
    let opener = Arc::clone(&gate);
    let started = gremlin_core::threads::start(
        "open the gate",
        move || {
            use gremlin_core::clock::Clock;
            gremlin_core::clock::SystemClock.sleep(Duration::from_millis(300));
            opener.open();
        },
        None,
    );
    assert!(started.is_ok());
    let listed = desk.ok("scripts.list", json!({"wait_started": true}));
    assert_eq!(listed["scripts"][0]["starting"], false, "{listed}");
    assert!(
        *lock(&longest) < Duration::from_millis(250),
        "a main-thread hop took {:?}",
        *lock(&longest)
    );
}

/// S111: set, add and rename are API Undo steps (the answer says `undo: true`); Undo and Redo
/// play them back through the Scripts list. Fails on the old code: `undo: false`, no
/// journal step (undo was refused: nothing of the API's), and no `rename`.
#[test]
fn scripts_set_add_and_rename_are_undone() {
    let desk = desk();
    let path = script_file(&desk);
    let added = desk.ok("scripts.set", json!({"add": path, "confirm": true}));
    assert_eq!(added["undo"], true);
    let name = added["added"]["name"].as_str().unwrap().to_owned();
    desk.ok("scripts.list", json!({"wait_started": true}));

    let set = desk.ok("scripts.set", json!({"script": 0, "set": {"Count": 5}}));
    assert_eq!(set["undo"], true);
    let count = |desk: &Desk| -> Value {
        desk.ok("scripts.list", json!({}))["scripts"][0]["variables"]
            .as_array()
            .unwrap()
            .iter()
            .find(|v| v["name"] == "Count")
            .unwrap()["value"]
            .clone()
    };
    assert_eq!(count(&desk), 5);
    desk.ok("undo", json!({}));
    assert_eq!(count(&desk), 1);
    desk.ok("redo", json!({}));
    assert_eq!(count(&desk), 5);

    let renamed = desk.ok("scripts.set", json!({"script": 0, "rename": "Lights"}));
    assert_eq!(renamed["undo"], true);
    assert_eq!(
        desk.ok("scripts.list", json!({}))["scripts"][0]["name"],
        "Lights"
    );
    desk.ok("undo", json!({}));
    assert_eq!(
        desk.ok("scripts.list", json!({}))["scripts"][0]["name"],
        name.as_str()
    );

    // Undo the variables, then the add: the profile is as it was.
    desk.ok("undo", json!({}));
    desk.ok("undo", json!({}));
    assert_eq!(desk.ok("scripts.list", json!({}))["count"], 0);
}

/// S111: a name another script of the same file has is `refused` for rename; an empty one is
/// `bad_args`. Fails on the old code: `rename` was an unknown argument (bad_args for both).
#[test]
fn scripts_rename_refuses_a_taken_name() {
    let desk = desk();
    let path = script_file(&desk);
    desk.ok("scripts.set", json!({"add": path, "confirm": true}));
    desk.ok("scripts.set", json!({"add": path, "confirm": true}));
    desk.ok("scripts.list", json!({"wait_started": true}));
    let list = desk.ok("scripts.list", json!({}));
    let second = list["scripts"][1]["name"].clone();
    assert_eq!(
        desk.code("scripts.set", json!({"script": 0, "rename": second})),
        "refused"
    );
    assert_eq!(
        desk.code("scripts.set", json!({"script": 0, "rename": "  "})),
        "bad_args"
    );
}

/// S111, S58 (4): scripts.set is refused while a settings dialog has edits not applied. Fails
/// on the old code: the check read the action panes' flag, which no box draft sets.
#[test]
fn scripts_set_is_refused_while_a_settings_dialog_has_edits() {
    let desk = desk();
    let path = script_file(&desk);
    let held = desk.hold_settings();
    assert_eq!(
        desk.code("scripts.set", json!({"add": path, "confirm": true})),
        "not_ready"
    );
    desk.let_go(held);
    assert_eq!(desk.ok("scripts.list", json!({}))["count"], 0);
}

/// modes.add with a parent that can't be set leaves nothing behind: the new mode is taken
/// back. Fails on the old code: the mode stayed (at the top) while the call failed.
#[test]
fn modes_add_with_a_failing_parent_takes_the_mode_back() {
    let desk = desk();
    let before = desk.xml();
    desk.parent_fails.store(true, Ordering::SeqCst);
    assert_eq!(
        desk.code("modes.add", json!({"name": "Cargo", "parent": "Flight"})),
        "failed"
    );
    assert!(!desk.with(|m| m.mode_exists("Cargo")));
    assert_eq!(desk.xml(), before);
}
