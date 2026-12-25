// SPDX-License-Identifier: GPL-3.0-only

//! LG19 (101 a): Rename on the Binding Flow Editor's map goes through the Device Bindings page's
//! one owner of a control's name. Old code: the editor had no way to name a control, and no
//! `ControlNames` existed, so none of these compile on it.

use std::sync::Arc;

use gremlin_core::held_layouts::{HeldLayouts, LayoutFiles};
use gremlin_core::modules::Claim;
use serde_json::json;

use super::{ControlNames, NamedControl};
use crate::backends::held_test_files::MemFiles;
use crate::binding_pages::page_restore::RedrawNotice;
use crate::driver_input_window::{hardware_rows, text_or_empty, DeviceInfo};

const G: &str = "{11111111-1111-4111-8111-111111111111}";

fn rig() -> (Arc<MemFiles>, Arc<HeldLayouts>, ControlNames) {
    let files = Arc::new(MemFiles::default());
    files.write_text(
        G,
        &json!({"name": "Stick", "claim": {"buttons": [3]}}).to_string(),
    );
    let (hub, _main) = crate::backends::test_support::hub();
    let held = Arc::new(HeldLayouts::new(files.clone(), files.clone(), hub));
    let names = ControlNames::new(Arc::clone(&held), RedrawNotice::new());
    (files, held, names)
}

fn button3() -> NamedControl {
    NamedControl {
        guid: G.to_owned(),
        key: "button:3".to_owned(),
        device_name: "Stick".to_owned(),
        system: "Button 3".to_owned(),
    }
}

/// Module Setup's row of Button 3 as its window builds it from the module file.
fn module_setup_name(files: &MemFiles) -> String {
    let doc = files.doc(G, "Stick").unwrap_or_default();
    let rows = hardware_rows(&DeviceInfo::full(Vec::new(), 3, 0), &Claim::read(&doc));
    let row = rows
        .iter()
        .find(|r| r.kind == "button" && r.hw_id == 3)
        .unwrap();
    text_or_empty(&row.friendly)
}

/// The name is held as Device Bindings' Rename holds it (the page reads `friendly_name_for`),
/// and File > Save Profile writes it into the module file, where Module Setup reads it.
#[test]
fn a_rename_from_the_map_is_device_bindings_name_and_module_setups_after_save() {
    let (files, held, names) = rig();
    assert!(names.rename(&button3(), "  Fire ").is_some());
    assert_eq!(names.name(&button3()), "Fire");
    assert_eq!(held.friendly_name_for(G, "button:3", "Stick"), "Fire");
    assert!(
        held.has_pending(),
        "unsaved until File > Save Profile, as the page's Rename"
    );
    held.save_pending("Device Bindings").unwrap();
    assert_eq!(module_setup_name(&files), "Fire");
}

/// The step's page part plays back through the page's restore: Undo puts the old name back,
/// Redo the new one; the layout is left as it was.
#[test]
fn the_step_plays_the_name_back_and_forth() {
    let (_files, _held, names) = rig();
    let (part, mut restore) = names.rename(&button3(), "Fire").unwrap();
    assert_eq!(
        part.device.as_deref(),
        Some("11111111-1111-4111-8111-111111111111")
    );
    restore(&part.before);
    assert_eq!(names.name(&button3()), "");
    restore(&part.after);
    assert_eq!(names.name(&button3()), "Fire");
}

/// The page's rule: the system name or nothing clears it; the same name makes no step.
#[test]
fn the_system_name_clears_it_and_the_same_name_makes_no_step() {
    let (_files, _held, names) = rig();
    let _step = names.rename(&button3(), "Fire").unwrap();
    assert!(names.rename(&button3(), "Fire").is_none());
    assert!(names.rename(&button3(), "Button 3").is_some());
    assert_eq!(names.name(&button3()), "");
    assert!(names.rename(&button3(), "").is_none());
}
