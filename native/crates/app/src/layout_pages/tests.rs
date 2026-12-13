// SPDX-License-Identifier: GPL-3.0-only

use std::sync::Arc;

use gremlin_core::event::InputType;
use gremlin_core::modules::UUID_OSC;
use gremlin_core::profile_model::InputKey;
use gremlin_ui::backends::osc_layout::OscProfileActions;

use super::*;
use crate::profile_host::tests::world;

#[test]
fn an_empty_slot_holds_nothing_and_every_call_is_quiet() {
    let slot = HeldSlot::default();
    assert!(slot.get().is_none());
    assert!(!slot.has_pending());
    assert_eq!(slot.save_pending().expect("nothing to save"), 0);
    slot.discard_all();
    let held = slot.held_parts_of(std::path::Path::new("module.json"));
    assert!(held.is_empty());
    slot.drop_replaced(&held, None);
}

#[test]
fn the_osc_page_reads_the_open_profile_s_osc_inputs_only() {
    let w = world("layout-pages-osc", 0);
    let osc = InputKey::new(UUID_OSC, InputType::JoystickButton, 3, "Default");
    let other = InputKey::new(
        "11111111-1111-4111-8111-111111111111",
        InputType::JoystickButton,
        5,
        "Default",
    );
    w.host.with_open(|model| {
        model.get_or_create_input(&osc);
        model.get_or_create_input(&other);
    });
    let found = AppOscActions(Arc::clone(&w.host)).osc_inputs();
    assert_eq!(found.len(), 1);
    assert_eq!((found[0].kind, found[0].id), (InputType::JoystickButton, 3));
    assert!(found[0].actions.is_empty());
}

#[test]
fn the_host_models_give_the_pages_the_one_open_profile() {
    let w = world("layout-pages-models", 0);
    let models = HostModels(Arc::clone(&w.host));
    let mut seen = 0;
    models.with_profile(&mut |model| {
        seen += usize::from(model.is_some());
    });
    assert_eq!(seen, 1);
}

#[cfg(feature = "qt")]
#[test]
fn the_pages_world_names_inputs_as_options_input_names_ask() {
    use gremlin_core::layout_world::LayoutWorld;

    use crate::device_names::tests::{names, STICK};

    let w = world("layout-pages-names", 0);
    // The world `install_program` hands the pages: with the program's names it shows the
    // user's Options > Input names; without them (the old call, `AppLayoutWorld::new` alone)
    // it showed none, so the sequences fell back to plain names.
    let named = super::install::page_world(
        Arc::clone(&w.host),
        Some(names("layout-pages", Some("Label"))),
    );
    assert_eq!(
        named
            .input_name(STICK, InputType::JoystickButton, 1)
            .as_deref(),
        Some("Trigger")
    );
    let plain = super::install::page_world(Arc::clone(&w.host), None);
    assert_eq!(plain.input_name(STICK, InputType::JoystickButton, 1), None);
}
