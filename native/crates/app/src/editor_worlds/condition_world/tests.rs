// SPDX-License-Identifier: GPL-3.0-only

//! The Condition editor's world over the test-mode runtime: the program's Logical Device and
//! OSC rows, the engine's output module and fake drivers, a layout with no keys beyond the
//! built-in table, and the fake Qt objects.

use serde_json::Map;

use super::*;
use crate::editor_worlds::claims::{AppOutputClaims, EngineClaims};
use crate::editor_worlds::testkit::{kit, Kit};

/// `get_mapping_by_uuid(..)`: one stick has a mapping.
struct Names;

impl InputNamesPort for Names {
    fn has_mapping(&self, guid: &str) -> bool {
        guid == "mapped"
    }

    fn input_name(&self, guid: &str, kind: InputType, id: i64) -> Option<String> {
        (guid == "mapped").then(|| format!("{} {id} (mapped)", kind.name()))
    }
}

fn env(kit: &Kit) -> AppConditionEnv {
    let engine = kit.engine();
    let output = engine.output_module();
    AppConditionEnv::new(ConditionSources {
        logical: Arc::clone(&kit.owners.logical),
        osc: Arc::clone(&kit.owners.osc),
        claims: Arc::new(AppOutputClaims::new(Arc::new(EngineClaims::new(engine)))),
        facts: engine.program_facts(),
        names: Arc::new(Names),
        shown_name: Arc::new(|guid| format!("shown {guid}")),
        vjoy_module_name: Arc::new(move |id| output.vjoy_module_name(id)),
        keys: Arc::clone(&kit.owners.keys),
        layout: Arc::clone(&kit.owners.key_layout),
        objects: Arc::clone(&kit.objects) as _,
    })
}

fn make_buttons(kit: &Kit, count: usize) {
    for _ in 0..count {
        kit.owners
            .logical
            .edit(|rows| rows.create(InputType::JoystickButton, None, None, "", "", None))
            .unwrap();
    }
}

// `_env` "logical_*": the controls, a saved reference resolved by uid, by type and number, and
// the label.
#[test]
fn the_logical_device_answers_controls_references_and_labels() {
    let kit = kit("cond-logical", |_| {});
    make_buttons(&kit, 2);
    let env = env(&kit);
    let uid = kit
        .owners
        .logical
        .uid_of(InputType::JoystickButton, 2)
        .unwrap();
    assert_eq!(
        env.logical_controls().unwrap(),
        vec![(It::Button, 1), (It::Button, 2)]
    );
    // A uid wins over the number saved with it.
    assert_eq!(
        env.logical_resolve(Some(uid.as_str()), It::Button, 1)
            .unwrap(),
        (Some((It::Button, 2)), Some(uid.clone()))
    );
    // No uid (or an empty one): the type and number.
    assert_eq!(
        env.logical_resolve(None, It::Button, 1).unwrap().0,
        Some((It::Button, 1))
    );
    assert_eq!(
        env.logical_resolve(Some(""), It::Button, 1).unwrap().0,
        Some((It::Button, 1))
    );
    // Nothing matches.
    assert_eq!(env.logical_resolve(None, It::Hat, 9).unwrap().0, None);
    assert_eq!(
        env.logical_label(It::Button, 1).unwrap(),
        kit.owners
            .logical
            .get(Ref::Ident(gremlin_core::logical_rows::Ident::new(
                InputType::JoystickButton,
                1
            )))
            .ok()
            .map(|r| r.label)
    );
    assert_eq!(env.logical_label(It::Hat, 9).unwrap(), None);
    assert_eq!(env.logical_guid().unwrap(), UUID_LOGICAL_DEVICE);
    kit.finish();
}

// `_env` "first_claimed_output", "vjoy_module_name", "joystick_present", "shown_name".
#[test]
fn the_output_module_and_the_sticks_answer() {
    let kit = kit("cond-output", |_| {});
    let env = env(&kit);
    assert_eq!(
        env.first_claimed_output().unwrap(),
        Some((1, It::Button, 1))
    );
    assert_eq!(env.vjoy_module_name(1).unwrap().as_deref(), Some("vJoy 1"));
    assert_eq!(env.vjoy_module_name(9).unwrap(), None, "none: None");
    let stick = gremlin_drivers::fakes::stick_guid();
    let text = crate::test_mode::guid_text(&stick);
    assert!(env.joystick_present(&text).unwrap());
    assert!(!env
        .joystick_present("22222222-2222-4222-8222-222222222222")
        .unwrap());
    assert_eq!(env.shown_name("g").unwrap(), "shown g");
    kit.finish();
}

// `_env` "has_mapping", "input_name", "ui_string".
#[test]
fn input_names_come_from_the_device_database_port_and_ui_strings_from_the_rules() {
    let kit = kit("cond-names", |_| {});
    let env = env(&kit);
    assert!(env.has_mapping("mapped").unwrap());
    assert!(!env.has_mapping("other").unwrap());
    assert_eq!(
        env.input_name("mapped", It::Axis, 2).unwrap().as_deref(),
        Some("axis 2 (mapped)")
    );
    assert_eq!(env.input_name("other", It::Axis, 2).unwrap(), None);
    assert_eq!(
        env.ui_string(It::Axis, 2).unwrap().as_deref(),
        Some("Y Axis")
    );
    assert_eq!(
        env.ui_string(It::Button, 3).unwrap().as_deref(),
        Some("Button 3")
    );
    kit.finish();
}

// `_env` "key_name": `key_from_code(scan, extended).name`, a KeyboardError for a scan code
// that is no scan code.
#[test]
fn key_names_come_from_the_programs_one_key_table() {
    let kit = kit("cond-keys", |_| {});
    let env = env(&kit);
    let known = KeyTables::new()
        .static_keys()
        .next()
        .map(|(_, key)| (key.name().to_owned(), key.scan_code(), key.is_extended()))
        .unwrap();
    assert_eq!(env.key_name(i64::from(known.1), known.2).unwrap(), known.0);
    // Test mode keeps this PC's layout (D-J3-TEST-KEY-LAYOUT): key 30 (A) is not in the table.
    assert!(env.key_name(30, false).is_ok());
    // (A scan code Windows has no key for reads as 0 on a real layout, not 0xFF, as in Python:
    // the KeyboardError text is core's own tests'.)
    let error = env.key_name(-1, false).unwrap_err();
    assert_eq!(
        (error.class.as_str(), error.text.as_str()),
        ("KeyboardError", "'Invalid scan code'")
    );
    kit.finish();
}

// `_env` "osc_*": a uid wins (one OSC's file lacks is missing, never found again by number).
#[test]
fn osc_rows_resolve_by_uid_then_by_number() {
    let kit = kit("cond-osc", |_| {});
    kit.owners
        .osc
        .with_rows(|rows| {
            rows.create(
                InputType::JoystickButton,
                "/mixer/1",
                None,
                None,
                &Map::new(),
            )
        })
        .unwrap();
    let env = env(&kit);
    let row = kit.owners.osc.rows().remove(0);
    let uid = row.uid_text().unwrap().to_owned();
    assert_eq!(
        env.osc_rows().unwrap(),
        vec![OscRow {
            uid: uid.clone(),
            label: row.label.clone(),
            it: It::Button,
        }]
    );
    assert_eq!(env.osc_label(&uid).unwrap(), Some(row.label.clone()));
    assert_eq!(env.osc_label("nope").unwrap(), None);
    assert_eq!(
        env.osc_identifier(&uid).unwrap(),
        Some((It::Button, row.input_id))
    );
    assert_eq!(
        env.osc_resolve(Some(uid.as_str()), It::Button, 99).unwrap(),
        (Some((It::Button, row.input_id)), Some(uid.clone())),
        "the uid wins over the saved number"
    );
    assert_eq!(
        env.osc_resolve(Some("gone"), It::Button, row.input_id)
            .unwrap(),
        (None, Some("gone".to_owned())),
        "a uid the file lacks is missing, not re-targeted by number"
    );
    assert_eq!(
        env.osc_resolve(None, It::Button, row.input_id).unwrap(),
        (Some((It::Button, row.input_id)), Some(uid))
    );
    assert_eq!(env.osc_resolve(None, It::Button, 99).unwrap(), (None, None));
    kit.finish();
}

// The Qt objects: identifiers of the Logical Device's controls, the editor told of the names.
#[test]
fn identifiers_are_made_and_read_and_the_editor_is_told() {
    let kit = kit("cond-qt", |_| {});
    let env = env(&kit);
    let address = env.identifier_made(55, It::Button, 4);
    assert_eq!(kit.objects.parent_of(address), Some(55));
    let fields = kit.objects.identifier(address).unwrap();
    assert_eq!(fields.guid.as_deref(), Some(UUID_LOGICAL_DEVICE));
    assert_eq!(env.identifier_read(address), (It::Button, 4));
    assert_eq!(env.identifier_read(1), (It::Invalid, 0));
    kit.objects.add_editor(1, 55);
    env.follow_names(55);
    assert_eq!(
        kit.objects.invoked(),
        [(55, "followNames".to_owned(), Vec::new())]
    );
    kit.finish();
}
