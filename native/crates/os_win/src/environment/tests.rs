// SPDX-License-Identifier: GPL-3.0-only

//! The start environment (01 S238). Every test fails on the old code: `environment` did not
//! exist, so none of them compiles on it.

use super::*;

#[test]
fn the_power_plan_gets_its_name_or_is_custom() {
    assert_eq!(
        power_plan_of("{381B4222-F694-41F0-9685-FF5BB260DF2E}"),
        (
            "Balanced".to_owned(),
            "381b4222-f694-41f0-9685-ff5bb260df2e".to_owned()
        )
    );
    assert_eq!(
        power_plan_of("8c5e7fda-e8bf-4a96-9a85-a6e23a8c635c").0,
        "High performance"
    );
    let (name, id) = power_plan_of("12345678-0000-0000-0000-000000000000");
    assert_eq!(name, "custom");
    assert_eq!(id, "12345678-0000-0000-0000-000000000000");
    assert_eq!(power_plan_of("  "), ("unknown".to_owned(), String::new()));
}

#[test]
fn only_numbered_display_keys_are_cards_and_a_nameless_one_is_left_out() {
    let keys: Vec<String> = ["0001", "Properties", "0000", "Configuration", "0002"]
        .iter()
        .map(|k| (*k).to_owned())
        .collect();
    let cards = graphics_cards(&keys, &|key, field| match (key, field) {
        ("0000", "DriverDesc") => Some("NVIDIA GeForce RTX 5090".to_owned()),
        ("0000", "DriverVersion") => Some("32.0.15.9186".to_owned()),
        ("0001", "DriverDesc") => Some("Virtual Display".to_owned()),
        ("0002", "DriverVersion") => Some("1.0".to_owned()),
        _ => None,
    });
    assert_eq!(
        cards,
        vec![
            Card {
                name: "NVIDIA GeForce RTX 5090".to_owned(),
                driver_version: "32.0.15.9186".to_owned()
            },
            Card {
                name: "Virtual Display".to_owned(),
                driver_version: String::new()
            },
        ]
    );
}

#[test]
fn the_session_is_named_local_or_remote_desktop() {
    assert_eq!(session_of(false), "local");
    assert_eq!(session_of(true), "remote desktop");
}

#[test]
fn the_section_carries_every_field_and_the_programs_two_inputs() {
    let screens = json!([{"name": "DISPLAY1", "width": 5120}]);
    let env = read("Direct3D 11", screens.clone());
    let section = env.to_json();
    for field in [
        "windows",
        "administrator",
        "session",
        "graphics",
        "screens",
        "power_plan",
        "efficiency_mode",
        "qt_drawing",
    ] {
        assert!(section.get(field).is_some(), "{field}: {section}");
    }
    assert_eq!(section["qt_drawing"], json!("Direct3D 11"));
    assert_eq!(section["screens"], screens);
    // This PC runs Windows: the build number is there, and nothing names the computer.
    assert!(!env.build.is_empty(), "{section}");
    let computer = std::env::var("COMPUTERNAME").unwrap_or_default();
    if computer.len() > 3 {
        assert!(!section
            .to_string()
            .to_lowercase()
            .contains(&computer.to_lowercase()));
    }
}
