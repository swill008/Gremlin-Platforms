// SPDX-License-Identifier: GPL-3.0-only

//! The main window's facts over a fake [`World`], against what the old program answered
//! (`testdata/golden.json`, saved answers, kept by hand) and the Scripts page's labels over them.

use gremlin_core::logical_rows::LogicalRow;
use gremlin_ui::backends::scripts::owner::{DeviceLabels, PhysicalLabels};
use gremlin_ui::main_window::device::InputIdentifier;
use serde_json::Value;

use super::*;

const STICK: &str = "11111111-2222-3333-4444-555555555555";
const GONE: &str = "22222222-2222-3333-4444-555555555555";

/// The fakes the generator repeats: OSC's rows hold button 1 "/fire" and axis 2 "/throttle";
/// the mapping names an input "<type> <id> (db)" and cannot name id 99.
struct Fake {
    aliases: Vec<(String, String)>,
    asked: Mutex<Vec<String>>,
}

impl Fake {
    fn new() -> Arc<Self> {
        Arc::new(Self {
            aliases: Vec::new(),
            asked: Mutex::new(Vec::new()),
        })
    }
    fn with_alias(key: &str, alias: &str) -> Arc<Self> {
        Arc::new(Self {
            aliases: vec![(key.to_owned(), alias.to_owned())],
            asked: Mutex::new(Vec::new()),
        })
    }
}

fn row(kind: InputType, id: i64, label: &str, user: &str) -> LogicalRow {
    LogicalRow {
        kind,
        id,
        label: label.to_owned(),
        uid: format!("u{id}"),
        user_label: user.to_owned(),
        group: String::new(),
        hide_system: false,
    }
}

impl World for Fake {
    fn device_info(&self, guid: &str) -> Option<DeviceInfo> {
        (guid_key(guid) == guid_key(STICK)).then(|| DeviceInfo {
            axis_count: 3,
            button_count: 5,
            hat_count: 2,
            axis_indices: vec![1, 2, 4],
            guid_text: STICK.to_uppercase(),
        })
    }
    /// The one rule as the fake knows it: the user's name, else the device's own.
    fn device_name(&self, guid: &str) -> String {
        lock(&self.asked).push(format!("name:{guid}"));
        self.aliases
            .iter()
            .find(|(k, _)| guid_key(k) == guid_key(guid))
            .map_or_else(|| format!("Stick {}", &guid[..4]), |(_, a)| a.clone())
    }
    fn mapping_of(&self, guid: &str) -> Option<DeviceMapping> {
        lock(&self.asked).push(format!("mapping:{}", guid_key(guid)));
        (guid_key(guid) == guid_key(STICK)).then(DeviceMapping::default)
    }
    fn mapped_name(&self, _: &DeviceMapping, kind: InputType, id: i64) -> Option<String> {
        (id != 99).then(|| format!("{} {id} (db)", kind.name()))
    }
    fn osc_row_label(&self, kind: InputType, id: i64) -> Option<String> {
        match (kind, id) {
            (InputType::JoystickButton, 1) => Some("/fire".to_owned()),
            (InputType::JoystickAxis, 2) => Some("/throttle".to_owned()),
            _ => None,
        }
    }
    fn logical_inputs(&self, types: &[InputType]) -> Vec<LogicalRow> {
        let all = [
            row(InputType::JoystickAxis, 1, "Axis 1", ""),
            row(InputType::JoystickButton, 2, "Button 2", "Fire"),
            row(InputType::JoystickButton, 5, "Button 5", ""),
        ];
        all.into_iter()
            .filter(|r| types.is_empty() || types.contains(&r.kind))
            .collect()
    }
    fn key_name(&self, scan: u32, extended: bool) -> String {
        match (scan, extended) {
            (30, false) => "A".to_owned(),
            (72, true) => "Up".to_owned(),
            _ => String::new(),
        }
    }
    fn input_action_name(&self, _: &str, kind: InputType, id: i64, mode: &str) -> Option<String> {
        match (kind, id, mode) {
            (InputType::JoystickButton, 1, "Default") => Some("Fire".to_owned()),
            (InputType::JoystickButton, 2, "Default") => Some(String::new()),
            _ => None,
        }
    }
}

fn golden() -> Value {
    serde_json::from_str(include_str!("testdata/golden.json")).unwrap()
}

fn kind(name: &str) -> InputType {
    InputType::from_name(name).unwrap()
}

#[test]
fn osc_labels_are_what_python_wrote() {
    let facts = MainFacts::new(Fake::new());
    for case in golden()["osc"].as_array().unwrap() {
        let got = facts
            .osc_label(
                kind(case["type"].as_str().unwrap()),
                case["id"].as_i64().unwrap(),
            )
            .unwrap();
        assert_eq!(got, case["label"].as_str().unwrap(), "{case}");
    }
}

#[test]
fn input_labels_are_what_python_wrote() {
    let facts = MainFacts::new(Fake::new());
    facts.load_mapping(STICK).unwrap();
    for case in golden()["labels"].as_array().unwrap() {
        let (t, id) = (
            kind(case["type"].as_str().unwrap()),
            case["id"].as_i64().unwrap(),
        );
        let want = case["label"].as_str().unwrap();
        // A device the old program gave no mapping, or the device's own (`Device` keeps it).
        let got = if case["mapping"].as_bool().unwrap() {
            facts.mapped_input_label(t, id, STICK).unwrap()
        } else {
            facts.mapped_input_label(t, id, GONE).unwrap()
        };
        assert_eq!(got, want, "{case}");
        // The identifier's label asks the device for its mapping: the stick has one.
        let by_device = facts.input_label(t, &IdKey::Num(id), STICK).unwrap();
        let want_device = if case["mapping"].as_bool().unwrap() {
            want
        } else {
            ""
        };
        if !want_device.is_empty() {
            assert_eq!(by_device, want_device, "{case}");
        }
        let none = facts.input_label(t, &IdKey::Num(id), GONE).unwrap();
        if !case["mapping"].as_bool().unwrap() {
            assert_eq!(none, want, "{case}");
        }
    }
}

#[test]
fn a_key_is_named_by_the_key_table_and_no_database_name_applies() {
    let facts = MainFacts::new(Fake::new());
    let key = |scan, ext| {
        facts
            .input_label(InputType::Keyboard, &IdKey::Key(scan, ext), STICK)
            .unwrap()
    };
    assert_eq!(key(30, false), "A");
    assert_eq!(key(72, true), "Up");
    // A key the layout cannot name: `InputType.Keyboard (1, True)`-style text, as the old program's
    // `input_label` writes when `input_to_ui_string` raises.
    assert!(key(1, true).starts_with("InputType.Keyboard"));
}

/// 02 S151: the shown name is the one rule's answer, asked once; the user's name is part of
/// it and is not put on top a second time.
#[test]
fn a_shown_name_is_the_one_rules_answer_with_the_alias_once() {
    let plain = MainFacts::new(Fake::new());
    assert_eq!(plain.shown_name(STICK).unwrap(), "Stick 1111");
    let fake = Fake::with_alias(STICK, "Left stick");
    let facts = MainFacts::new(fake.clone());
    assert_eq!(
        facts.shown_name(&STICK.to_uppercase()).unwrap(),
        "Left stick"
    );
    assert_eq!(
        *lock(&fake.asked),
        vec![format!("name:{}", STICK.to_uppercase())]
    );
    let bad = facts.shown_name("not an id").unwrap_err();
    assert!(matches!(bad, MainError::BadValue(_)));
}

#[test]
fn hardware_counts_and_the_mapping_come_from_the_connected_device() {
    let facts = MainFacts::new(Fake::new());
    let info = facts.device_info(STICK).unwrap();
    assert_eq!(
        (
            info.axis_count,
            info.button_count,
            info.hat_count,
            info.axis_indices.clone()
        ),
        (3, 5, 2, vec![1, 2, 4])
    );
    assert_eq!(info.guid_text, STICK.to_uppercase());
    let gone = facts.device_info(GONE).unwrap_err();
    assert!(matches!(gone, MainError::BadValue(_)));
    assert_eq!(gone.detail(), format!("Device {GONE} is not connected"));
    assert!(matches!(
        facts.load_mapping(GONE).unwrap_err(),
        MainError::BadValue(_)
    ));
    assert!(matches!(
        facts.device_info("zz").unwrap_err(),
        MainError::BadValue(_)
    ));
    // Without `load_mapping` the device has no mapping: the plain name.
    assert_eq!(
        facts
            .mapped_input_label(InputType::JoystickButton, 3, STICK)
            .unwrap(),
        "Button 3"
    );
    facts.load_mapping(STICK).unwrap();
    assert_eq!(
        facts
            .mapped_input_label(InputType::JoystickButton, 3, STICK)
            .unwrap(),
        "button 3 (db)"
    );
}

#[test]
fn a_description_is_none_without_an_input_and_empty_with_no_name() {
    let facts = MainFacts::new(Fake::new());
    let ask = |id| {
        facts
            .input_description(STICK, InputType::JoystickButton, id, "Default")
            .unwrap()
    };
    assert_eq!(ask(1).as_deref(), Some("Fire"));
    assert_eq!(ask(2).as_deref(), Some(""));
    assert_eq!(ask(3), None);
}

#[test]
fn the_logical_device_lists_its_inputs_by_type() {
    let facts = MainFacts::new(Fake::new());
    assert_eq!(facts.label_count(&[InputType::JoystickButton]), 2);
    let buttons = facts.inputs_of_type(&[InputType::JoystickButton]);
    assert_eq!(
        buttons
            .iter()
            .map(|i| (i.choice_label.clone(), i.id, i.input_type))
            .collect::<Vec<_>>(),
        vec![
            (
                "Button 2 \u{2014} Fire".to_owned(),
                2,
                InputType::JoystickButton
            ),
            ("Button 5".to_owned(), 5, InputType::JoystickButton),
        ]
    );
    assert_eq!(facts.device_guid(), "f0af472f-8e17-493b-a1eb-7333ee8543f2");
}

#[test]
fn the_scripts_page_labels_read_real_names() {
    let fake = Fake::with_alias(STICK, "Left stick");
    let labels = DeviceLabels::new(Arc::new(MainFacts::new(fake)));
    let label = |guid: Option<&str>, kind, id| labels.label(guid, kind, id).unwrap();
    assert_eq!(
        label(Some(STICK), InputType::JoystickButton, 3),
        "Left stick - button 3 (db)"
    );
    assert_eq!(
        label(Some(STICK), InputType::JoystickAxis, 99),
        "Left stick - Axis 99"
    );
    assert_eq!(label(None, InputType::JoystickButton, 3), "No input");
    assert_eq!(
        label(
            Some(gremlin_core::modules::UUID_OSC),
            InputType::JoystickButton,
            1
        ),
        "OSC - /fire"
    );
    assert_eq!(
        label(Some(UUID_LOGICAL_DEVICE), InputType::JoystickButton, 5),
        "Logical Device - Button 5"
    );
    // The label of the same input in the identifier itself.
    let identifier = InputIdentifier::new(
        Some(STICK),
        Some(InputType::JoystickHat),
        Some(IdKey::Num(1)),
    );
    let facts = MainFacts::new(Fake::new());
    assert_eq!(identifier.label(&facts).unwrap(), "Stick 1111 - hat 1 (db)");
}

/// 03 S150 (D-OFFLINE-EDIT): a stick that isn't plugged in but has a module is read from the
/// module, so "Use This Axis" (Merge Axis, Dual Axis Deadzone) can name its selected inputs.
/// Fails on the old code: `device_info` answered "not connected" and `set_guid` found no device.
#[test]
fn an_unplugged_device_with_a_module_gives_its_ticked_inputs_an_identifier() {
    use crate::layout_pages::tests::unplugged::{rig, STICK};
    use gremlin_ui::main_window::device::DeviceRules;

    let (controls, modules) = rig("main-facts", false);
    let host = crate::profile_host::tests::world("main-facts-offline", 0);
    let facts = MainFacts::over_program(Some(controls), Arc::clone(&host.host));
    let info = facts.device_info(STICK).expect("answered from the module");
    assert_eq!(info.axis_indices, [2, 5]);
    assert_eq!(info.guid_text, STICK.to_uppercase());
    let mut rules = DeviceRules::new();
    rules.set_guid(&facts, STICK).unwrap();
    assert!(!rules.wants_device(), "the device is set");
    assert_eq!(
        rules.convert_index(0).unwrap(),
        (InputType::JoystickAxis, 2)
    );
    assert_eq!(
        rules.convert_index(1).unwrap(),
        (InputType::JoystickAxis, 5)
    );
    // Button 17: after the two axes.
    assert_eq!(
        rules.convert_index(2 + 16).unwrap(),
        (InputType::JoystickButton, 17)
    );
    assert!(rules.input_identifier(2 + 16).is_ok());
    let _ = std::fs::remove_dir_all(modules);
}
