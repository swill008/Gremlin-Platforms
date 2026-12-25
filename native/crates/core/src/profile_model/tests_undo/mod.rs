// SPDX-License-Identifier: GPL-3.0-only

//! The one Undo list (16 S84, S88-S91, S93, S96; 04 S48, S49, S103; 05 S35-S37, S40; 06 S83;
//! 13 S188): the Binding Flow Editor's and the binding pages' steps in one list, the lock's place
//! pass, the settings dialog's wait, the mode rules, and the capture the program-driven lists keep.
//! The edits are made on the model's own lists inside `record_step`, so the tests hold whichever
//! operations the editor runs through it. Every test fails on the old code: the profile had no
//! Undo list of its own (`record_step`, `binding_undo`, `push_page_step`, `capture_change` and
//! `Refusal` didn't exist). `undo_that_puts_back_an_unfinished_box_keeps_the_profile_loadable`
//! pins 05 S40 (the writer's rule) and passes on the code before the Undo list's fixes too.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use serde_json::{json, Value};

use super::refusal::{Refusal, PROFILE_RUNNING};
use super::undo_list::{
    PagePart, PageRestore, StepKind, StepPlace, UndoOutcome, BINDING_UNDO_STEPS, CANT_PUT_BACK,
};
use super::*;
use crate::flow::xml::{
    add_connection, connections_of, lane_of, place_of, remove_connection, set_lane, set_place,
};
use crate::flow::{BoxConnection, Lane, Place, OUT};
use crate::profile_xml::Binding;
use crate::sync::lock;

const STICK: &str = "11111111-1111-4111-8111-111111111111";
const THROTTLE: &str = "22222222-2222-4222-8222-222222222222";
const MODEL: std::result::Result<Option<UndoOutcome>, Refusal> = Ok(Some(UndoOutcome::Model));

/// A box of the library.
fn a_box(id: &str) -> Element {
    let mut b = Element::new("action");
    b.set_attribute("id", id);
    b.set_attribute("type", "response-curve");
    b
}

/// A box no connection reaches, in `mode`'s lane.
fn in_lane(id: &str, mode: &str) -> Element {
    let mut b = a_box(id);
    let lane = Lane {
        mode: mode.to_owned(),
        binding: None,
    };
    set_lane(&mut b, Some(lane));
    b
}

/// The stick's button `n` in `mode`, named `name`.
fn an_input(n: i64, mode: &str, name: &str) -> Input {
    Input {
        device_id: STICK.to_owned(),
        input_type: "button".to_owned(),
        mode: mode.to_owned(),
        input_id: n.to_string(),
        osc_uid: None,
        bindings: Vec::new(),
        action_name: name.to_owned(),
    }
}

/// A binding start `id` connected to `to`, in that order.
fn a_start(id: &str, to: &[&str]) -> Binding {
    let connections = to
        .iter()
        .zip(1u32..)
        .map(|(to, order)| BoxConnection {
            id: format!("{id}-{to}"),
            from: id.to_owned(),
            point: OUT.to_owned(),
            to: (*to).to_owned(),
            order,
            look: crate::flow::LeaderLook::default(),
        })
        .collect();
    Binding {
        id: id.to_owned(),
        behavior: "button".to_owned(),
        virtual_button: None,
        note: String::new(),
        plugin_command: None,
        place: None,
        gate_places: crate::flow::GatePlaces::default(),
        size: crate::flow::SavedSize::default(),
        gate_sizes: crate::flow::GateSizes::default(),
        gate_leaders: crate::flow::GateLeaders::default(),
        connections,
    }
}

/// The stick, as a Device Bindings page step names the device whose layout it is.
fn stick() -> Option<String> {
    Some(STICK.to_owned())
}

fn key(n: i64, mode: &str) -> InputKey {
    InputKey::new(STICK, InputType::JoystickButton, n, mode)
}

/// Adds a box as one step of the editor, named "Add <id>".
fn add(m: &mut ProfileModel, b: Element) {
    let label = format!("Add {}", b.attribute("id").unwrap_or_default());
    m.record_step(StepPlace::FlowEditor, StepKind::Wiring, &label, |m| {
        m.doc.library.push(b);
        Ok(())
    })
    .unwrap();
}

fn ids(m: &ProfileModel) -> Vec<&str> {
    m.doc
        .library
        .iter()
        .filter_map(|b| b.attribute("id"))
        .collect()
}

/// The lists a step changes: the inputs per device and the library.
fn lists(m: &ProfileModel) -> (Vec<(String, Vec<Input>)>, Vec<Element>) {
    (m.groups.clone(), m.doc.library.clone())
}

/// The edit lock, turned on while a Run would go.
fn lock_of(m: &mut ProfileModel) -> Arc<AtomicBool> {
    let running = Arc::new(AtomicBool::new(false));
    let flag = Arc::clone(&running);
    m.set_edit_lock(Some(Box::new(move || flag.load(Ordering::SeqCst))));
    running
}

/// A page's restore that keeps what it is given.
fn restore_into(seen: &Arc<Mutex<Vec<Value>>>) -> PageRestore {
    let seen = Arc::clone(seen);
    Box::new(move |state: &Value| lock(&seen).push(state.clone()))
}

fn page(place: StepPlace) -> std::result::Result<Option<UndoOutcome>, Refusal> {
    Ok(Some(UndoOutcome::Page { place }))
}

/// A page's part of a step naming `modes`, on a page with one layout.
fn layout(modes: &[&str], before: Value, after: Value) -> PagePart {
    PagePart {
        device: None,
        modes: modes.iter().map(|m| (*m).to_owned()).collect(),
        before,
        after,
    }
}

/// A Change Mode box switching to `mode`.
fn change_mode(mode: &str) -> Element {
    parse_element(&format!(
        r#"<action id="cm" type="change-mode"><target-mode><property type="string"><name>name</name><value>{mode}</value></property></target-mode></action>"#
    ))
    .unwrap()
}

mod central_boxes;
mod combined;
mod list;
mod mode_names;
mod model_change;
mod modes_and_lock;
mod put_back;
mod round2;
