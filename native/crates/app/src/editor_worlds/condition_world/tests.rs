// SPDX-License-Identifier: GPL-3.0-only

//! The Condition editor's world over the test-mode runtime: the program's Logical Device and
//! OSC rows, the engine's output module and fake drivers, a layout with no keys beyond the
//! built-in table, and the fake Qt objects.

use serde_json::{json, Map};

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

fn ask(env: &AppConditionEnv, name: &str, args: &[Value]) -> Value {
    env.ask(name, args).unwrap()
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
        ask(&env, "logical_controls", &[]),
        json!([["button", 1], ["button", 2]])
    );
    // A uid wins over the number saved with it.
    assert_eq!(
        ask(
            &env,
            "logical_resolve",
            &[json!(uid), json!("button"), json!(1)]
        ),
        json!([["button", 2], uid])
    );
    // No uid: the type and number.
    let by_number = ask(
        &env,
        "logical_resolve",
        &[Value::Null, json!("button"), json!(1)],
    );
    assert_eq!(by_number[0], json!(["button", 1]));
    // Nothing matches.
    assert_eq!(
        ask(
            &env,
            "logical_resolve",
            &[Value::Null, json!("hat"), json!(9)]
        )[0],
        Value::Null
    );
    let label = ask(&env, "logical_label", &[json!("button"), json!(1)]);
    assert_eq!(
        Some(label.as_str().unwrap().to_owned()),
        kit.owners
            .logical
            .get(Ref::Ident(gremlin_core::logical_rows::Ident::new(
                InputType::JoystickButton,
                1
            )))
            .ok()
            .map(|r| r.label)
    );
    assert_eq!(
        ask(&env, "logical_label", &[json!("hat"), json!(9)]),
        Value::Null
    );
    assert_eq!(ask(&env, "logical_guid", &[]), json!(UUID_LOGICAL_DEVICE));
    kit.finish();
}

// `_env` "first_claimed_output", "vjoy_module_name", "joystick_present", "shown_name".
#[test]
fn the_output_module_and_the_sticks_answer() {
    let kit = kit("cond-output", |_| {});
    let env = env(&kit);
    assert_eq!(
        ask(&env, "first_claimed_output", &[]),
        json!([1, "button", 1])
    );
    assert_eq!(ask(&env, "vjoy_module_name", &[json!(1)]), json!("vJoy 1"));
    assert_eq!(
        ask(&env, "vjoy_module_name", &[json!(9)]),
        Value::Null,
        "none: null"
    );
    let stick = gremlin_drivers::fakes::stick_guid();
    let text = crate::test_mode::guid_text(&stick);
    assert_eq!(ask(&env, "joystick_present", &[json!(text)]), json!(true));
    assert_eq!(
        ask(
            &env,
            "joystick_present",
            &[json!("22222222-2222-4222-8222-222222222222")]
        ),
        json!(false)
    );
    assert_eq!(ask(&env, "shown_name", &[json!("g")]), json!("shown g"));
    kit.finish();
}

// `_env` "has_mapping", "input_name", "ui_string".
#[test]
fn input_names_come_from_the_device_database_port_and_ui_strings_from_the_rules() {
    let kit = kit("cond-names", |_| {});
    let env = env(&kit);
    assert_eq!(ask(&env, "has_mapping", &[json!("mapped")]), json!(true));
    assert_eq!(ask(&env, "has_mapping", &[json!("other")]), json!(false));
    assert_eq!(
        ask(
            &env,
            "input_name",
            &[json!("mapped"), json!("axis"), json!(2)]
        ),
        json!("axis 2 (mapped)")
    );
    assert_eq!(
        ask(
            &env,
            "input_name",
            &[json!("other"), json!("axis"), json!(2)]
        ),
        Value::Null
    );
    assert_eq!(
        ask(&env, "ui_string", &[json!("axis"), json!(2)]),
        json!("Y Axis")
    );
    assert_eq!(
        ask(&env, "ui_string", &[json!("button"), json!(3)]),
        json!("Button 3")
    );
    kit.finish();
}

// `_env` "key_name": `key_from_code(scan, extended).name`, a KeyboardError for a scan code the
// layout has no key for (the built-in table is all this layout has).
#[test]
fn key_names_come_from_the_programs_one_key_table() {
    let kit = kit("cond-keys", |_| {});
    let env = env(&kit);
    let known = KeyTables::new()
        .static_keys()
        .next()
        .map(|(_, key)| (key.name().to_owned(), key.scan_code(), key.is_extended()))
        .unwrap();
    assert_eq!(
        ask(&env, "key_name", &[json!(known.1), json!(known.2)]),
        json!(known.0)
    );
    // Test mode keeps this PC's layout (D-J3-TEST-KEY-LAYOUT): key 30 (A) is not in the table.
    assert!(env.ask("key_name", &[json!(30), json!(false)]).is_ok());
    // (A scan code Windows has no key for reads as 0 on a real layout, not 0xFF, as in Python:
    // the KeyboardError text is core's own tests'.)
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
        ask(&env, "osc_rows", &[]),
        json!([[uid, row.label, "button"]])
    );
    assert_eq!(ask(&env, "osc_label", &[json!(uid)]), json!(row.label));
    assert_eq!(ask(&env, "osc_label", &[json!("nope")]), Value::Null);
    assert_eq!(
        ask(&env, "osc_identifier", &[json!(uid)]),
        json!(["button", row.input_id])
    );
    assert_eq!(
        ask(
            &env,
            "osc_resolve",
            &[json!(uid), json!("button"), json!(99)]
        ),
        json!([["button", row.input_id], uid]),
        "the uid wins over the saved number"
    );
    assert_eq!(
        ask(
            &env,
            "osc_resolve",
            &[json!("gone"), json!("button"), json!(row.input_id)]
        ),
        json!([null, "gone"]),
        "a uid the file lacks is missing, not re-targeted by number"
    );
    assert_eq!(
        ask(
            &env,
            "osc_resolve",
            &[Value::Null, json!("button"), json!(row.input_id)]
        ),
        json!([["button", row.input_id], uid])
    );
    assert_eq!(
        ask(
            &env,
            "osc_resolve",
            &[Value::Null, json!("button"), json!(99)]
        ),
        json!([null, null])
    );
    kit.finish();
}

#[test]
fn an_unknown_question_is_a_key_error() {
    let kit = kit("cond-unknown", |_| {});
    let error = env(&kit).ask("nonsense", &[]).unwrap_err();
    assert_eq!(
        (error.class.as_str(), error.text.as_str()),
        ("KeyError", "'nonsense'")
    );
    kit.finish();
}

// The Qt objects: identifiers of the Logical Device's controls, the editor told of a change.
#[test]
fn identifiers_are_made_and_read_and_the_editor_is_told() {
    let kit = kit("cond-qt", |_| {});
    let env = env(&kit);
    let address = env.identifier_made(55, "button", 4);
    assert_eq!(kit.objects.parent_of(address), Some(55));
    let fields = kit.objects.identifier(address).unwrap();
    assert_eq!(fields.guid.as_deref(), Some(UUID_LOGICAL_DEVICE));
    assert_eq!(env.identifier_read(address), ("button".to_owned(), 4));
    assert_eq!(env.identifier_read(1), (String::new(), 0));
    kit.objects.add_editor(1, 55);
    env.condition_changed(55, "comparator");
    env.follow_names(55);
    assert_eq!(
        kit.objects.invoked(),
        [
            (55, "conditionChanged".to_owned(), vec![json!("comparator")]),
            (55, "followNames".to_owned(), Vec::new()),
        ]
    );
    kit.finish();
}
