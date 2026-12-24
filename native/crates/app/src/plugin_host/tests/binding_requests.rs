// SPDX-License-Identifier: GPL-3.0-only

//! The plugin's binding requests through the Applier (add, replace, preview, Undo, refusals).

use super::*;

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
