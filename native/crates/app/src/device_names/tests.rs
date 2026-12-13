// SPDX-License-Identifier: GPL-3.0-only

//! The input names over a small database, a fake device list and a real `Config`.

use gremlin_core::clock::VirtualClock;
use gremlin_core::config::{PropertyType, Value};
use serde_json::json;

use super::*;

pub(crate) const STICK: &str = "ABCDEF01-2345-6789-ABCD-EF0123456789";
const OTHER: &str = "11111111-1111-4111-8111-111111111111";
const NO_MAP: &str = "22222222-2222-4222-8222-222222222222";

struct Ids;

impl DeviceIds for Ids {
    fn ids_of(&self, guid: &str) -> Option<(i64, i64)> {
        match guid {
            STICK => Some((16536, 48902)),
            OTHER => Some((1, 1)),
            NO_MAP => Some((7, 7)),
            _ => None,
        }
    }
}

pub(crate) fn names(tag: &str, mode: Option<&str>) -> Arc<AppInputNames> {
    let dir = std::env::temp_dir().join(format!(
        "gremlin-device-names-{tag}-{}-{:?}",
        std::process::id(),
        std::thread::current().id()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let config = Arc::new(Config::open(
        dir.join("configuration.json"),
        Arc::new(VirtualClock::starting_now()),
    ));
    if let Some(mode) = mode {
        let (s, g, n) = DISPLAY_MODE;
        config
            .register(
                s,
                g,
                n,
                PropertyType::Selection,
                Value::Text(mode.to_owned()),
                "",
                serde_json::from_value(json!({
                    "valid_options": ["Numerical", "Numerical and Label", "Label"]
                }))
                .unwrap(),
                true,
            )
            .unwrap();
    }
    let database = DeviceDatabase::from_json(&json!({
        "revision": 1,
        "devices": [
            {"vendor_id": 16536, "product_id": 48902, "name": "ICP", "mapping": "icp"},
            {"vendor_id": 7, "product_id": 7, "name": "Lost", "mapping": "lost"},
        ],
        "mapping": {"icp": {"Button 1": "Trigger", "Axis 1": "Roll", "Hat 1": " POV "}},
    }))
    .unwrap();
    AppInputNames::new(Arc::new(database), Arc::new(Ids), config)
}

#[test]
fn a_stick_with_a_mapping_shows_its_labels_as_options_ask() {
    let button = |n: &AppInputNames, guid: &str| n.input_name(guid, InputType::JoystickButton, 1);
    let both = names("both", Some("Numerical and Label"));
    assert_eq!(button(&both, STICK).as_deref(), Some("Button 1 - Trigger"));
    assert_eq!(
        both.input_name(STICK, InputType::JoystickAxis, 1)
            .as_deref(),
        Some("X Axis - Roll")
    );
    assert_eq!(
        both.input_name_of_kind(&STICK.to_lowercase(), "hat", 1)
            .as_deref(),
        Some("Hat 1 - POV")
    );
    let label = names("label", Some("Label"));
    assert_eq!(
        button(&label, &format!("{{{STICK}}}")).as_deref(),
        Some("Trigger")
    );
    // An input the mapping does not name keeps its base name.
    assert_eq!(
        label
            .input_name(STICK, InputType::JoystickButton, 2)
            .as_deref(),
        Some("Button 2")
    );
    let numbers = names("numbers", Some("Numerical"));
    assert_eq!(button(&numbers, STICK).as_deref(), Some("Button 1"));
}

#[test]
fn a_setting_that_cannot_be_read_gives_the_base_name() {
    let none = names("unset", None);
    assert_eq!(
        none.input_name(STICK, InputType::JoystickButton, 1)
            .as_deref(),
        Some("Button 1")
    );
}

#[test]
fn no_mapping_is_none() {
    let n = names("none", Some("Label"));
    // Not in the database; listed with a mapping the file lacks; not in the list; not an id.
    assert_eq!(n.input_name(OTHER, InputType::JoystickButton, 1), None);
    assert_eq!(n.input_name(NO_MAP, InputType::JoystickButton, 1), None);
    assert_eq!(
        n.input_name(
            "33333333-3333-4333-8333-333333333333",
            InputType::JoystickButton,
            1
        ),
        None
    );
    assert_eq!(n.input_name("keyboard", InputType::JoystickButton, 1), None);
    assert_eq!(n.input_name_of_kind(STICK, "switch", 1), None);
}

#[test]
fn the_layout_pages_ask_the_world_and_the_world_asks_these_names() {
    use gremlin_core::layout_world::LayoutWorld;

    use crate::layout_world::AppLayoutWorld;
    use crate::profile_host::tests::world;

    let w = world("layout-names", 0);
    let without = AppLayoutWorld::new(Arc::clone(&w.host));
    assert_eq!(
        without.input_name(STICK, InputType::JoystickButton, 1),
        None
    );
    let with = AppLayoutWorld::new(Arc::clone(&w.host))
        .with_input_names(names("layout", Some("Numerical and Label")));
    assert_eq!(
        with.input_name(STICK, InputType::JoystickButton, 1)
            .as_deref(),
        Some("Button 1 - Trigger")
    );
}
