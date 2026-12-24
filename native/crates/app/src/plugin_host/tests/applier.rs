// SPDX-License-Identifier: GPL-3.0-only

//! The plugin Applier over a plain open profile (`library_profiles::OpenSlot`) and fake vJoy
//! claims: a plugin's binding requests (15 S9, S10, S16, S18), the settings dialog refusals,
//! control targets (G7), Find Uses and Remove Binding (G8), the world's device list, and the
//! program's applier in the window's mode. Moved out of `plugin_host/tests.rs` by subject; the
//! fakes and helpers it shares (`FakeWorld`, `STICK`) are the parent's.

use std::collections::BTreeSet;

use gremlin_core::event::InputType;
use gremlin_core::library_profiles::{OpenProfile, OpenSlot};
use gremlin_core::modules::Kind;
use gremlin_core::profile_model::{InputKey, ProfileModel};

use super::*;
use crate::plugin_host::apply::{
    Applier, ApplyWorld, ClaimPort, BUTTON_END_PROPERTY, HAT_DIRECTION_PROPERTY, PANE_OPEN, RUNNING,
};

// ---- binding requests ---------------------------------------------------------------------

#[derive(Default)]
struct FakeClaims {
    claimed: Mutex<BTreeSet<(u32, &'static str, u32)>>,
}

impl ClaimPort for FakeClaims {
    fn claimed(&self, vjoy: u32, kind: Kind, id: u32) -> Option<bool> {
        (vjoy == 1 || vjoy == 2).then(|| lock(&self.claimed).contains(&(vjoy, kind.name(), id)))
    }
    fn claim(&self, vjoy: u32, kind: Kind, id: u32) -> bool {
        lock(&self.claimed).insert((vjoy, kind.name(), id));
        true
    }
}

/// New box starts (L5) as these tests see them: each started box is noted, and a new Map to
/// vJoy starts on output 99, which the request's own output must replace.
#[derive(Default)]
struct FakeBoxes {
    started: Mutex<Vec<String>>,
}

impl crate::binding_builder::NewBoxes for FakeBoxes {
    fn env(&self, _kind: &str, _input: InputType) -> gremlin_core::profile_model::CreateEnv {
        gremlin_core::profile_model::CreateEnv::default()
    }

    fn start(&self, model: &mut ProfileModel, box_id: &str) {
        lock(&self.started).push(box_id.to_owned());
        if model.action(box_id).and_then(|a| a.attribute("type")) == Some("map-to-vjoy") {
            crate::binding_builder::fill_box(model, box_id, |s| {
                crate::binding_builder::set_property(s, "vjoy-input-id", "int", "99");
            })
            .unwrap();
        }
    }
}

struct Desk {
    slot: Arc<OpenSlot>,
    claims: Arc<FakeClaims>,
    running: Arc<AtomicBool>,
    boxes: Arc<FakeBoxes>,
    applier: Applier,
}

fn desk() -> Desk {
    crate::test_registry::ensure_registry();
    let running = Arc::new(AtomicBool::new(false));
    let mut model = ProfileModel::new();
    model.set_rules(Some(Arc::new(gremlin_actions::validity::rules())));
    let flag = Arc::clone(&running);
    model.set_edit_lock(Some(Box::new(move || flag.load(Ordering::SeqCst))));
    let slot = Arc::new(OpenSlot::new(Some(model)));
    let claims = Arc::new(FakeClaims::default());
    let boxes = Arc::new(FakeBoxes::default());
    let applier = Applier::new(ApplyWorld {
        open: Arc::clone(&slot) as Arc<dyn OpenProfile>,
        claims: Arc::clone(&claims) as Arc<dyn ClaimPort>,
        key_name: Arc::new(|scan, _| match scan {
            29 => "Left Control".to_owned(),
            38 => "L".to_owned(),
            other => format!("Key {other}"),
        }),
        current_mode: Arc::new(|| None),
        boxes: Arc::clone(&boxes) as Arc<dyn crate::binding_builder::NewBoxes>,
    });
    Desk {
        slot,
        claims,
        running,
        boxes,
        applier,
    }
}

fn request(id: u32, replace: bool, actions: Value) -> String {
    json!({
        "input": {"device": STICK, "kind": "button", "id": id},
        "replace": replace,
        "note": "Landing Gear",
        "link": {"plugin": "elite-dangerous", "command": "LandingGearToggle"},
        "actions": actions,
    })
    .to_string()
}

fn keyboard() -> Value {
    json!([{"type": "map-to-keyboard", "keys": [
        {"scanCode": 29, "extended": false}, {"scanCode": 38, "extended": false}]}])
}

fn key(id: i64) -> InputKey {
    InputKey::new(STICK, InputType::JoystickButton, id, "Default")
}

/// What the model holds for an input: (bindings, each binding's child action elements' text).
fn with_model<T>(desk: &Desk, f: impl FnOnce(&ProfileModel) -> T) -> T {
    let guard = lock(&desk.slot.profile);
    f(guard.as_ref().unwrap())
}

fn prop(action: &gremlin_core::profile_xml::Element, name: &str) -> Option<String> {
    gremlin_core::action_write::first_property(action, name)
        .and_then(|p| p.child("value"))
        .and_then(gremlin_core::profile_xml::Element::text)
}

/// The boxes a binding's start reaches, in connection order.
fn children(
    model: &ProfileModel,
    k: &InputKey,
    binding: usize,
) -> Vec<gremlin_core::profile_xml::Element> {
    let start = &model.input(k).unwrap().bindings[binding].id;
    gremlin_core::usages::reached_boxes(model.document(), start)
        .into_iter()
        .cloned()
        .collect()
}

/// 15 S9, S10, S16: Map to Keyboard with its modifier first, connected from the binding's
/// start, which holds the Note and the link (its `plugin-command`, 3.1). Fails on the old
/// code: the Note and the link were properties of a root action, and the start had no
/// `plugin_command` and no connection.
#[test]
fn a_keyboard_request_makes_map_to_keyboard_the_note_and_the_link() {
    let desk = desk();
    let preview = desk
        .applier
        .preview("elite-dangerous", &request(5, false, keyboard()));
    assert!(preview.ok, "{}", preview.refused);
    assert_eq!(preview.will_add, ["Map to Keyboard: Left Control + L"]);
    assert_eq!(preview.now, "");

    let added = desk
        .applier
        .add("elite-dangerous", &request(5, false, keyboard()));
    assert!(added.undo && added.preview.ok, "{}", added.preview.refused);
    with_model(&desk, |model| {
        let input = model.input(&key(5)).unwrap();
        assert_eq!(input.bindings.len(), 1);
        let start = &input.bindings[0];
        assert_eq!(start.note, "Landing Gear");
        assert_eq!(
            start.plugin_command.as_deref(),
            Some("elite-dangerous:LandingGearToggle")
        );
        let kids = children(model, &key(5), 0);
        assert_eq!(kids.len(), 1);
        assert_eq!(kids[0].attribute("type"), Some("map-to-keyboard"));
        assert_eq!(start.connections.len(), 1);
        assert_eq!(
            Some(start.connections[0].to.as_str()),
            kids[0].attribute("id")
        );
        let scans: Vec<String> = kids[0]
            .elements()
            .filter(|e| e.tag == "input")
            .filter_map(|i| prop(i, "scan-code"))
            .collect();
        assert_eq!(scans, ["29", "38"]);
    });
    let linked = desk.applier.linked("elite-dangerous");
    assert_eq!(linked[0]["link"]["command"], "LandingGearToggle");
    assert_eq!(linked[0]["actions"][0]["keys"][0]["scanCode"], 29);
    assert_eq!(desk.applier.linked("other-plugin"), json!([]));
}

/// 05 S185, S186 and 15 S16: a hat direction and the end of an axis from a button, and an
/// output its module doesn't claim is selected and said. Fails on the old code: neither the
/// properties nor the tick were written for a plugin.
#[test]
fn vjoy_requests_write_the_direction_the_end_and_tick_the_output() {
    let desk = desk();
    let actions = json!([
        {"type": "map-to-vjoy", "vjoy": 1, "kind": "hat", "id": 1, "direction": "north-east"},
        {"type": "map-to-vjoy", "vjoy": 1, "kind": "axis", "id": 4, "buttonEnd": "upper"},
    ]);
    let preview = desk
        .applier
        .preview("elite-dangerous", &request(6, false, actions.clone()));
    assert!(preview.ok, "{}", preview.refused);
    assert_eq!(preview.will_select, ["vJoy 1 Hat 1", "vJoy 1 Axis 4"]);

    assert!(
        desk.applier
            .add("elite-dangerous", &request(6, false, actions))
            .undo
    );
    assert!(lock(&desk.claims.claimed).contains(&(1, "hat", 1)));
    assert!(lock(&desk.claims.claimed).contains(&(1, "axis", 4)));
    with_model(&desk, |model| {
        let kids = children(model, &key(6), 0);
        assert_eq!(prop(&kids[0], "vjoy-input-type").as_deref(), Some("hat"));
        assert_eq!(
            prop(&kids[0], HAT_DIRECTION_PROPERTY).as_deref(),
            Some("north-east")
        );
        assert_eq!(prop(&kids[0], "button-inverted"), None);
        assert_eq!(prop(&kids[1], "vjoy-input-type").as_deref(), Some("axis"));
        assert_eq!(prop(&kids[1], "axis-mode").as_deref(), Some("absolute"));
        assert_eq!(
            prop(&kids[1], BUTTON_END_PROPERTY).as_deref(),
            Some("upper")
        );
    });
    // Selected now: the next preview has nothing to select.
    let again = desk.applier.preview(
        "elite-dangerous",
        &request(7, false, json!([{"type": "map-to-vjoy", "vjoy": 1, "kind": "hat", "id": 1, "direction": "south"}])),
    );
    assert!(again.will_select.is_empty());
}

/// 15 S18: beside keeps what the control does, replace takes it away with the boxes only its
/// starts reached; the preview says what it does now. Fails on the old code: the bindings were
/// root actions, so no start, box or connection is there to count.
#[test]
fn beside_keeps_and_replace_takes_away() {
    let desk = desk();
    assert!(
        desk.applier
            .add("elite-dangerous", &request(5, false, keyboard()))
            .undo
    );
    let preview = desk
        .applier
        .preview("elite-dangerous", &request(5, false, keyboard()));
    assert_eq!(preview.now, "Landing Gear (Map to Keyboard)");
    assert!(
        desk.applier
            .add("elite-dangerous", &request(5, false, keyboard()))
            .undo
    );
    with_model(&desk, |m| {
        assert_eq!(m.input(&key(5)).unwrap().bindings.len(), 2);
        assert_eq!(m.library().len(), 2);
    });
    assert!(
        desk.applier
            .add("elite-dangerous", &request(5, true, keyboard()))
            .undo
    );
    with_model(&desk, |m| {
        assert_eq!(m.input(&key(5)).unwrap().bindings.len(), 1);
        assert_eq!(
            m.library().len(),
            1,
            "the replaced starts' boxes went with them"
        );
        assert_eq!(children(m, &key(5), 0).len(), 1);
    });
}

/// 15 S9, 13 S188: Undo takes the plugin's change back, also a replace, and no box it added is
/// left in the profile. Fails on the old code: the bindings were root actions (no start), and
/// the Undo put whole inputs back.
#[test]
fn undo_restores_the_input_as_it_was() {
    let desk = desk();
    assert!(!desk.applier.can_undo("elite-dangerous"));
    assert!(
        desk.applier
            .add("elite-dangerous", &request(5, false, keyboard()))
            .undo
    );
    assert!(desk.applier.can_undo("elite-dangerous"));
    assert_eq!(desk.applier.undo("elite-dangerous")["ok"], true);
    with_model(&desk, |m| {
        assert!(m.input(&key(5)).is_none_or(|i| i.bindings.is_empty()));
        assert!(m.library().is_empty(), "the added box went too");
    });

    // A replace taken back brings the old binding back.
    assert!(
        desk.applier
            .add("elite-dangerous", &request(5, false, keyboard()))
            .undo
    );
    let vjoy = json!([{"type": "map-to-vjoy", "vjoy": 1, "kind": "button", "id": 5}]);
    assert!(
        desk.applier
            .add("elite-dangerous", &request(5, true, vjoy))
            .undo
    );
    with_model(&desk, |m| {
        assert_eq!(
            children(m, &key(5), 0)[0].attribute("type"),
            Some("map-to-vjoy")
        );
    });
    assert_eq!(desk.applier.undo("elite-dangerous")["ok"], true);
    with_model(&desk, |m| {
        assert_eq!(m.input(&key(5)).unwrap().bindings.len(), 1);
        assert_eq!(
            children(m, &key(5), 0)[0].attribute("type"),
            Some("map-to-keyboard")
        );
        assert_eq!(m.library().len(), 1);
    });
}

/// 15 PLG-PANE-CHECK, 13 S58 (4): while a box's settings dialog holds edits not applied, the
/// preview, the add, the removal and the plugin's Undo are refused with the one sentence, and
/// nothing changes; a dialog open with no edits refuses nothing. Fails on the old code: the
/// check read the action panes (`pane_dirty`), never the box drafts.
#[test]
fn refused_while_a_settings_dialog_has_edits() {
    let desk = desk();
    assert!(
        desk.applier
            .add("elite-dangerous", &request(5, false, keyboard()))
            .undo
    );
    let draft = {
        let mut guard = lock(&desk.slot.profile);
        let model = guard.as_mut().unwrap();
        let made = model.library()[0].attribute("id").unwrap().to_owned();
        model.open_box_draft(&made).unwrap()
    };
    let preview = desk
        .applier
        .preview("elite-dangerous", &request(6, false, keyboard()));
    assert!(
        preview.ok,
        "an open dialog with no edits: {}",
        preview.refused
    );
    {
        let mut guard = lock(&desk.slot.profile);
        let model = guard.as_mut().unwrap();
        let mut held = model.draft_settings(draft).unwrap().clone();
        crate::binding_builder::set_property(&mut held, "action-label", "string", "held");
        model.set_draft_settings(draft, held);
    }
    let text = with_model(&desk, ProfileModel::xml_text_keeping_unfinished);
    let preview = desk
        .applier
        .preview("elite-dangerous", &request(6, false, keyboard()));
    assert_eq!(preview.refused, PANE_OPEN);
    let added = desk
        .applier
        .add("elite-dangerous", &request(6, false, keyboard()));
    assert!(!added.undo);
    assert_eq!(added.preview.refused, PANE_OPEN);
    let removed = desk.applier.remove("elite-dangerous", "LandingGearToggle");
    assert_eq!(removed["text"], PANE_OPEN);
    // The plugin's Undo waits too (13 S58 (4)), and its step is kept.
    assert_eq!(desk.applier.undo("elite-dangerous")["text"], PANE_OPEN);
    assert!(desk.applier.can_undo("elite-dangerous"));
    assert_eq!(
        with_model(&desk, ProfileModel::xml_text_keeping_unfinished),
        text
    );
}

/// 15 S9 (PLG-PANE-CHECK), 16 S85: a control box dialog holding edits refuses the plugin's add
/// with the one sentence and changes nothing; once its edits are dropped the add goes through.
/// Fails on the old code: the Applier read an editor's flag through the installed editor env,
/// never the open profile.
#[test]
fn refused_while_a_control_box_dialog_holds_edits() {
    let desk = desk();
    {
        let mut guard = lock(&desk.slot.profile);
        guard.as_mut().unwrap().set_held_edits(41, true);
    }
    let text = with_model(&desk, ProfileModel::xml_text_keeping_unfinished);
    let added = desk
        .applier
        .add("elite-dangerous", &request(5, false, keyboard()));
    assert!(!added.undo);
    assert_eq!(added.preview.refused, PANE_OPEN);
    assert_eq!(
        with_model(&desk, ProfileModel::xml_text_keeping_unfinished),
        text
    );
    {
        let mut guard = lock(&desk.slot.profile);
        guard.as_mut().unwrap().set_held_edits(41, false);
    }
    assert!(
        desk.applier
            .add("elite-dangerous", &request(5, false, keyboard()))
            .undo
    );
}

/// 05 S115, S120, addendum L5: the Applier gives each new box its own start (the program's
/// editor backend; here a fake that starts a Map to vJoy on output 99) inside the add's one
/// change, before the request's settings are written, so the request's output wins. Undo takes
/// the started boxes away too. (The addendum names this `the_applier_names_a_new_merge_axis_box`;
/// a plugin's request makes only Map to Keyboard and Map to vJoy boxes, so the start is pinned
/// on those.) Fails on the old code: the Applier never started a new box.
#[test]
fn the_applier_starts_each_new_box_before_the_request_writes_it() {
    let desk = desk();
    let both = json!([vjoy_button(1, 3), {"type": "map-to-keyboard", "keys": [
        {"scanCode": 38, "extended": false}]}]);
    assert!(
        desk.applier
            .add("elite-dangerous", &request(9, false, both))
            .undo
    );
    let started = lock(&desk.boxes.started).clone();
    with_model(&desk, |m| {
        let kids = children(m, &key(9), 0);
        let ids: Vec<String> = kids
            .iter()
            .map(|b| b.attribute("id").unwrap().to_owned())
            .collect();
        assert_eq!(
            started, ids,
            "each new box was started, in the request's order"
        );
        assert_eq!(prop(&kids[0], "vjoy-input-id").as_deref(), Some("3"));
    });
    assert_eq!(desk.applier.undo("elite-dangerous")["ok"], true);
    with_model(&desk, |m| assert!(m.library().is_empty()));
}

/// 15 S9, 13 S72: the Applier's add and the control API's `bindings.add` build through one
/// builder: a start (Treat as, Note, link) and one box per action connected from its `out`
/// point in the request's order, each box with its settings and no lane. Fails on the old
/// code: the builder made a root action holding the actions in a list.
#[test]
fn the_applier_adds_through_the_builder_the_api_uses() {
    let desk = desk();
    let both = json!([vjoy_button(1, 3), vjoy_button(1, 4)]);
    assert!(
        desk.applier
            .add("elite-dangerous", &request(8, false, both))
            .undo
    );
    with_model(&desk, |m| {
        let start = &m.input(&key(8)).unwrap().bindings[0];
        assert_eq!(start.behavior, "button");
        let points: Vec<(&str, &str, u32)> = start
            .connections
            .iter()
            .map(|c| (c.from.as_str(), c.point.as_str(), c.order))
            .collect();
        assert_eq!(
            points,
            [(start.id.as_str(), "out", 1), (start.id.as_str(), "out", 2)]
        );
        let kids = children(m, &key(8), 0);
        let ids: Vec<Option<&str>> = kids.iter().map(|b| b.attribute("id")).collect();
        let targets: Vec<Option<&str>> = start
            .connections
            .iter()
            .map(|c| Some(c.to.as_str()))
            .collect();
        assert_eq!(ids, targets);
        assert_eq!(prop(&kids[0], "vjoy-input-id").as_deref(), Some("3"));
        assert_eq!(prop(&kids[1], "vjoy-input-id").as_deref(), Some("4"));
        assert!(kids
            .iter()
            .all(|b| gremlin_core::flow::lane_of(b).is_none()));
    });
}

/// 04 S49, 15 S9: nothing is changed while the profile runs. Fails on the old code: there was
/// no request to refuse.
#[test]
fn refused_while_the_profile_runs() {
    let desk = desk();
    desk.running.store(true, Ordering::SeqCst);
    let preview = desk
        .applier
        .preview("elite-dangerous", &request(5, false, keyboard()));
    assert!(!preview.ok);
    assert_eq!(preview.refused, RUNNING);
    let added = desk
        .applier
        .add("elite-dangerous", &request(5, false, keyboard()));
    assert!(!added.undo);
    assert_eq!(added.preview.refused, RUNNING);
    with_model(&desk, |m| assert!(m.input(&key(5)).is_none()));
}

/// A plugin only links bindings to itself.
#[test]
fn a_link_to_another_plugin_is_refused() {
    let desk = desk();
    let answer = desk
        .applier
        .add("someone-else", &request(5, false, keyboard()));
    assert!(!answer.preview.ok);
    with_model(&desk, |m| assert!(m.input(&key(5)).is_none()));
}

// ---- control targets, find uses, go to binding, remove, devices ----------------------------

fn heard(id: u32) -> String {
    json!({"device": STICK, "kind": "button", "id": id}).to_string()
}

fn vjoy_button(vjoy: u32, id: u32) -> Value {
    json!({"type": "map-to-vjoy", "vjoy": vjoy, "kind": "button", "id": id})
}

/// 15 G7: a heard control is followed to the vJoy inputs it sends to; a keyboard binding or no
/// binding sends to none; two vJoy devices give both. Fails on the old code: `targets` did not
/// exist.
#[test]
fn targets_follow_a_control_to_its_vjoy_outputs() {
    let desk = desk();
    let one = json!([vjoy_button(2, 5)]);
    assert!(
        desk.applier
            .add("elite-dangerous", &request(5, false, one))
            .undo
    );
    let answer = desk.applier.targets(&heard(5), "");
    assert_eq!(answer["ok"], true, "{answer}");
    assert_eq!(
        answer["targets"],
        json!([{"vjoy": 2, "kind": "button", "id": 5}])
    );

    assert!(
        desk.applier
            .add("elite-dangerous", &request(6, false, keyboard()))
            .undo
    );
    assert_eq!(desk.applier.targets(&heard(6), "")["targets"], json!([]));
    assert_eq!(desk.applier.targets(&heard(9), "")["targets"], json!([]));

    let both = json!([vjoy_button(1, 3), vjoy_button(2, 4)]);
    assert!(
        desk.applier
            .add("elite-dangerous", &request(7, false, both))
            .undo
    );
    let targets = desk.applier.targets(&heard(7), "Default")["targets"].clone();
    assert_eq!(targets.as_array().unwrap().len(), 2, "{targets}");
}

/// 15 G7: an unknown mode is refused; the answer is given while the profile runs (the check
/// needs no Run). Fails on the old code: no `targets`.
#[test]
fn targets_refuse_an_unknown_mode_and_work_while_running() {
    let desk = desk();
    assert!(
        desk.applier
            .add(
                "elite-dangerous",
                &request(5, false, json!([vjoy_button(1, 5)]))
            )
            .undo
    );
    let refused = desk.applier.targets(&heard(5), "Nowhere");
    assert_eq!(refused["ok"], false);
    assert!(refused["refused"].as_str().unwrap().contains("Nowhere"));
    desk.running.store(true, Ordering::SeqCst);
    let answer = desk.applier.targets(&heard(5), "");
    assert_eq!(answer["targets"][0]["vjoy"], 1, "{answer}");
}

/// 15 G7: a mode with no binding for the control takes its parent's (the engine's lookup:
/// `wiring` fills the child's missing inputs from `mode_chain`); its own binding hides the
/// parent's. Fails on the old code: no `targets`.
#[test]
fn targets_fall_back_to_the_parent_mode_as_the_engine_does() {
    let desk = desk();
    {
        let mut guard = lock(&desk.slot.profile);
        let model = guard.as_mut().unwrap();
        model.add_mode("Landing").unwrap();
        model.set_parent("Landing", Some("Default")).unwrap();
    }
    assert!(
        desk.applier
            .add(
                "elite-dangerous",
                &request(5, false, json!([vjoy_button(1, 5)]))
            )
            .undo
    );
    let child = desk.applier.targets(&heard(5), "Landing");
    assert_eq!(child["fromMode"], "Default", "{child}");
    assert_eq!(child["targets"][0]["id"], 5);

    let own = json!({
        "input": {"device": STICK, "kind": "button", "id": 5}, "mode": "Landing",
        "replace": false, "note": "", "actions": [vjoy_button(2, 8)],
        "link": {"plugin": "elite-dangerous", "command": "X"},
    })
    .to_string();
    assert!(desk.applier.add("elite-dangerous", &own).undo);
    let child = desk.applier.targets(&heard(5), "Landing");
    assert_eq!(child["fromMode"], "Landing", "{child}");
    assert_eq!(
        child["targets"],
        json!([{"vjoy": 2, "kind": "button", "id": 8}])
    );
}

/// 15 G8: Find uses lists the bindings linked to a command with their binding index; Go to
/// Binding reaches the world as the notice's JSON. Fails on the old code: neither existed.
#[test]
fn find_uses_lists_the_commands_bindings_with_their_index() {
    let desk = desk();
    assert!(
        desk.applier
            .add("elite-dangerous", &request(5, false, keyboard()))
            .undo
    );
    assert!(
        desk.applier
            .add("elite-dangerous", &request(5, false, keyboard()))
            .undo
    );
    let uses = desk.applier.uses("elite-dangerous", "LandingGearToggle");
    let rows = uses["bindings"].as_array().unwrap();
    assert_eq!(rows.len(), 2, "{uses}");
    assert_eq!(rows[1]["bindingIndex"], 1);
    assert_eq!(rows[0]["mode"], "Default");
    assert_eq!(rows[0]["device"], STICK);
    assert_eq!(rows[0]["inputType"], 3);
    assert_eq!(rows[0]["inputId"], 5);
    let none = desk.applier.uses("elite-dangerous", "Other");
    assert_eq!(none["bindings"], json!([]));
    assert_eq!(
        desk.applier.uses("someone-else", "LandingGearToggle")["bindings"],
        json!([])
    );
}

/// 15 G8: Remove Binding takes away only the plugin's linked bindings for that command (the
/// user's own stay) with the boxes only they reach, Undo puts them back, and it is refused
/// while the profile runs. Fails on the old code: the link was a root action's property and
/// removal went through `remove_binding` and `release`.
#[test]
fn remove_takes_only_the_linked_bindings_and_undo_puts_them_back() {
    let desk = desk();
    // The user's own binding on the same input.
    {
        let mut guard = lock(&desk.slot.profile);
        guard
            .as_mut()
            .unwrap()
            .add_start(&key(5), InputType::JoystickButton)
            .unwrap();
    }
    assert!(
        desk.applier
            .add("elite-dangerous", &request(5, false, keyboard()))
            .undo
    );
    with_model(&desk, |m| {
        assert_eq!(m.input(&key(5)).unwrap().bindings.len(), 2)
    });

    desk.running.store(true, Ordering::SeqCst);
    let refused = desk.applier.remove("elite-dangerous", "LandingGearToggle");
    assert_eq!(refused["ok"], false);
    assert_eq!(refused["text"], RUNNING);
    desk.running.store(false, Ordering::SeqCst);

    assert_eq!(
        desk.applier.remove("someone-else", "LandingGearToggle")["ok"],
        false
    );
    let done = desk.applier.remove("elite-dangerous", "LandingGearToggle");
    assert_eq!(done["ok"], true, "{done}");
    assert_eq!(done["removed"], 1);
    with_model(&desk, |m| {
        let input = m.input(&key(5)).unwrap();
        assert_eq!(input.bindings.len(), 1);
        assert_eq!(input.bindings[0].plugin_command, None);
        assert!(
            m.library().is_empty(),
            "the box only the linked start reached went"
        );
    });
    assert_eq!(
        desk.applier.uses("elite-dangerous", "LandingGearToggle")["bindings"],
        json!([])
    );

    assert!(desk.applier.can_undo("elite-dangerous"));
    assert_eq!(desk.applier.undo("elite-dangerous")["ok"], true);
    with_model(&desk, |m| {
        assert_eq!(m.input(&key(5)).unwrap().bindings.len(), 2);
        assert_eq!(m.library().len(), 1);
    });
    assert_eq!(
        desk.applier.uses("elite-dangerous", "LandingGearToggle")["bindings"]
            .as_array()
            .unwrap()
            .len(),
        1
    );
    let nothing = desk.applier.remove("elite-dangerous", "NoSuchCommand");
    assert_eq!(nothing["ok"], false);
}

/// 15 G8, S23': the fake world's `go_to_binding` and `devices` are what the port forwards;
/// the device list carries VID and PID. Fails on the old code: the world had neither call.
#[test]
fn the_world_lists_devices_with_vid_pid_and_takes_go_to_binding() {
    let world = FakeWorld::default();
    let devices = HostWorld::devices(&world);
    assert_eq!(devices[0]["vid"], 0x231D);
    assert_eq!(devices[0]["plugged"], true);
    assert_eq!(world.device_ids(STICK), Some((0x231D, 0x0136)));
    world.go_to_binding("{}");
    assert_eq!(lock(&world.went).len(), 1);
}

/// 15 S16, PLG-MODE: with no mode in the request, the program's applier puts the binding in
/// the mode the main window shows, not the profile's first mode. Fails on the old code: the
/// program built its applier with `current_mode: || None` (there was no
/// `ApplyWorld::program` taking the shown mode), so the binding landed in "Default".
#[test]
fn the_programs_applier_adds_into_the_mode_the_window_shows() {
    crate::test_registry::ensure_registry();
    let mut model = ProfileModel::new();
    model.set_rules(Some(Arc::new(gremlin_actions::validity::rules())));
    model.add_mode("Landing").unwrap();
    let slot = Arc::new(OpenSlot::new(Some(model)));
    let applier = Applier::new(ApplyWorld::program(
        Arc::clone(&slot) as Arc<dyn OpenProfile>,
        Arc::new(FakeClaims::default()),
        Arc::new(|| Some("Landing".to_owned())),
    ));
    let added = applier.add("elite-dangerous", &request(5, false, keyboard()));
    assert!(added.undo, "{}", added.preview.refused);
    let guard = lock(&slot.profile);
    let model = guard.as_ref().unwrap();
    let landing = InputKey::new(STICK, InputType::JoystickButton, 5, "Landing");
    assert_eq!(model.input(&landing).map(|i| i.bindings.len()), Some(1));
    assert!(model.input(&key(5)).is_none_or(|i| i.bindings.is_empty()));
}

/// 05 S39 (review-undo-four S3): the plugin's Undo, refused because the person's own edit
/// changed its box since ("That change couldn't be put back.", 16 S90), keeps the step, by the
/// one rule of the lists (`api_journal::step_stays`); once the editor's Undo takes the edit back,
/// the plugin's Undo plays and its box goes. Fails on the old code: the refused step was dropped.
#[test]
fn a_refused_undo_keeps_the_plugin_s_step() {
    use gremlin_core::profile_model::{StepKind, StepPlace, UndoOutcome, CANT_PUT_BACK};
    let desk = desk();
    assert!(
        desk.applier
            .add("elite-dangerous", &request(5, false, keyboard()))
            .undo
    );
    {
        let mut guard = lock(&desk.slot.profile);
        let m = guard.as_mut().unwrap();
        let made = m.library()[0].attribute("id").unwrap().to_owned();
        m.record_step(StepPlace::FlowEditor, StepKind::Settings, "Edit", |m| {
            let mut settings = gremlin_core::flow::settings_of(m.action(&made).unwrap());
            crate::binding_builder::set_property(&mut settings, "action-label", "string", "hand");
            m.set_box_settings(&made, &settings)
        })
        .unwrap();
    }
    assert_eq!(desk.applier.undo("elite-dangerous")["text"], CANT_PUT_BACK);
    assert!(desk.applier.can_undo("elite-dangerous"), "it stays");
    let editor = lock(&desk.slot.profile).as_mut().unwrap().binding_undo();
    assert_eq!(editor, Ok(Some(UndoOutcome::Model)));
    assert_eq!(desk.applier.undo("elite-dangerous")["ok"], true);
    with_model(&desk, |m| assert!(m.library().is_empty(), "the box went"));
}
