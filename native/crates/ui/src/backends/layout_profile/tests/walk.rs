// SPDX-License-Identifier: GPL-3.0-only

//! Journey j11 on Rust over the real profile: the seeded random walks of the pages
//! (`binding_pages/random_walk.rs`) with the shared engine ([`ControlLayout`]) over a page
//! whose profile questions are [`RustLayoutProfile`] on a real [`ProfileModel`], not a fake.
//! Every step checks the rows are consistent and Undo / Redo give the state back (the one Undo
//! list of the model, 16 S88-S91), so an edit step or removal that is not put back whole shows
//! here as a row or store that does not come back.

use std::cell::RefCell;

use gremlin_core::event::InputType;
use gremlin_core::profile_model::ProfileModel;

use super::*;
use crate::binding_pages::control_layout::{ControlLayout, Item};
use crate::binding_pages::qt_base::{EventQueue, MemoryPage};
use crate::binding_pages::random_walk::{exact, run_all, Rng};

const STICK: &str = "11111111-1111-4111-8111-111111111111";
const MIXED: &str = "test/golden_files/profile/devices_mixed.xml";

fn item(kind: InputType, id: i64, name: &str) -> Item {
    Item {
        kind,
        id,
        identifier: format!("{}-{id}", kind.name()),
        group: None,
        system_name: name.to_owned(),
        second_name: String::new(),
        label: String::new(),
        row_title: name.to_owned(),
        choice_label: name.to_owned(),
        hide_system: None,
        code: None,
    }
}

#[test]
fn random_walk_over_the_real_profile() {
    let golden: Value = serde_json::from_str(GOLDEN).unwrap();
    let facts = ScenarioFacts::from_spec(&golden["scenarios"]["partly"], &golden["key_names"]);
    let xml = repo_file(MIXED);
    let worlds: RefCell<Vec<Arc<TestWorld>>> = RefCell::new(Vec::new());
    // The page lists the stick's controls the profile has inputs for, and the ones it has not.
    let items = json!([
        {"kind": "button", "id": 1, "system_name": "Button 1"},
        {"kind": "button", "id": 2, "system_name": "Button 2"},
        {"kind": "button", "id": 5, "system_name": "Button 5"},
        {"kind": "axis", "id": 1, "system_name": "Axis 1"},
        {"kind": "axis", "id": 2, "system_name": "Axis 2"},
        {"kind": "hat", "id": 1, "system_name": "Hat 1"},
    ]);
    let counts = run_all(
        "Control over the real profile",
        || {
            let world = TestWorld::from_xml(&xml);
            world.set_facts(facts.clone());
            worlds.borrow_mut().push(world.clone());
            let page = MemoryPage::new(world.profile(STICK), EventQueue::new(), STICK, &[], &items);
            ControlLayout::new(page)
        },
        |m, rng: &mut Rng| {
            let id = 100 + rng.below(1000) as i64;
            let kind = [
                InputType::JoystickButton,
                InputType::JoystickAxis,
                InputType::JoystickHat,
            ][rng.below(3)];
            if m.page.items.iter().any(|i| i.id == id && i.kind == kind) {
                return Ok(());
            }
            let name = format!("{} {id}", kind.name());
            m.apply(&format!("Add {name}"), |page| {
                page.items.push(item(kind, id, &name));
                Ok(())
            })
            .map(|_| ())
        },
        crate::binding_pages::random_walk::exact,
    );
    assert!(counts.steps >= crate::binding_pages::random_walk::STEPS);
    // The seeds reached the profile: actions were inserted from the rows' menu and inputs removed
    // (the pane's `action_ok`, `action_discard` and `delete_action` are gone with the pane).
    for op in ["insert", "delete_input"] {
        assert!(
            counts.by_op.get(op).copied().unwrap_or(0) > 0,
            "no {op} in {counts:?}"
        );
    }
    let start = TestWorld::from_xml(&xml).xml();
    let changed = worlds.borrow().iter().filter(|w| w.xml() != start).count();
    assert!(changed >= 3, "only {changed} walks changed the profile");
    // Whatever the walks did, every profile still writes text that reads back whole.
    for world in worlds.borrow().iter() {
        let text = world.xml();
        let back = ProfileModel::load(&text, None, &super::super::test_world::load_context())
            .expect("the profile a walk left reads back");
        assert_eq!(back.xml_text(), text);
    }
    let _ = exact;
}
