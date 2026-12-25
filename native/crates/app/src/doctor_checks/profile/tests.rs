// SPDX-License-Identifier: GPL-3.0-only

//! Doctor, profile (01 S236, S237). New with the module; the tests do not compile on today's
//! code (`doctor_checks` does not exist there).

use super::*;
use gremlin_core::flow::BoxConnection;
use gremlin_core::profile_xml::{parse_element, Binding, Element, Input, Mode};

const FULL: Scope = Scope {
    profile: true,
    settings: true,
};
const NOT_PROFILE: Scope = Scope {
    profile: false,
    settings: true,
};

fn found(items: &[(&str, &str)]) -> Result<Vec<(String, String)>, String> {
    Ok(items
        .iter()
        .map(|(c, w)| ((*c).to_owned(), (*w).to_owned()))
        .collect())
}

fn element(text: &str) -> Element {
    parse_element(text).unwrap()
}

/// Default and Landing; one binding switches nowhere, so Landing cannot be reached; one action
/// of the binding has no vJoy output.
fn faulty_profile() -> Profile {
    let mut p = Profile {
        modes: ["Default", "Landing"]
            .iter()
            .map(|n| Mode {
                name: (*n).to_owned(),
                parent: None,
            })
            .collect(),
        library: vec![
            element("<action id=\"m1\" type=\"map-to-vjoy\"><property type=\"string\"><name>action-label</name><value>Fire</value></property></action>"),
        ],
        ..Profile::default()
    };
    p.inputs.push(Input {
        device_id: "{4DCB3090-97EC-11EB-8003-444553540000}".to_owned(),
        input_type: "button".to_owned(),
        mode: "Default".to_owned(),
        input_id: "1".to_owned(),
        osc_uid: None,
        bindings: vec![Binding {
            id: "r1".to_owned(),
            behavior: "button".to_owned(),
            virtual_button: None,
            note: String::new(),
            plugin_command: None,
            place: None,
            gate_places: gremlin_core::flow::GatePlaces::default(),
            size: gremlin_core::flow::SavedSize::default(),
            gate_sizes: gremlin_core::flow::GateSizes::default(),
            gate_leaders: gremlin_core::flow::GateLeaders::default(),
            connections: vec![BoxConnection {
                id: "c1".to_owned(),
                from: "r1".to_owned(),
                point: "out".to_owned(),
                to: "m1".to_owned(),
                order: 1,
                look: gremlin_core::flow::LeaderLook::default(),
            }],
        }],
        action_name: String::new(),
    });
    p
}

#[test]
fn a_mode_no_binding_reaches_is_a_profile_problem() {
    let p = faulty_profile();
    let lines = mode_lines(Some(&p), &FULL);
    assert_eq!(lines.len(), 1);
    assert_eq!(lines[0].result, Outcome::Problem);
    assert_eq!(lines[0].area, "profile");
    assert!(lines[0].detail.contains("Landing"), "{}", lines[0].detail);
}

#[test]
fn an_action_with_no_target_is_a_profile_problem() {
    let p = faulty_profile();
    let lines = action_lines(Some(&p), &FULL);
    assert_eq!(lines[0].result, Outcome::Problem);
    assert!(lines[0].detail.contains("Fire"), "{}", lines[0].detail);
    assert!(
        lines[0].detail.contains("no vJoy output"),
        "{}",
        lines[0].detail
    );
}

#[test]
fn a_clean_profile_gives_ok_lines() {
    let p = Profile::default();
    assert_eq!(mode_lines(Some(&p), &FULL)[0].result, Outcome::Ok);
    assert_eq!(action_lines(Some(&p), &FULL)[0].result, Outcome::Ok);
    assert_eq!(mode_lines(None, &FULL)[0].detail, "No profile is open.");
}

#[test]
fn with_the_profile_unticked_the_lines_give_counts_only() {
    let p = faulty_profile();
    let modes = mode_lines(Some(&p), &NOT_PROFILE);
    assert_eq!(modes[0].result, Outcome::Problem);
    assert_eq!(modes[0].detail, "profile: 1 problem, not included");
    // Worded by the doctor's one owner of the counts-only text.
    assert_eq!(modes[0].detail, counts_only("profile", 1_usize, "problem"));
    let actions = action_lines(Some(&p), &NOT_PROFILE);
    assert!(!actions[0].detail.contains("Fire"));
    let health = health_lines(
        found(&[
            ("notFound", "vJoy 3 is missing"),
            ("usedTwice", "x"),
            ("usedTwice", "y"),
        ]),
        &NOT_PROFILE,
    );
    assert_eq!(health[0].detail, "profile: 3 problems, not included");
    assert!(!health[0].detail.contains("vJoy"));
}

#[test]
fn health_findings_are_one_line_with_counts_by_kind() {
    let lines = health_lines(
        found(&[
            ("notFound", "vJoy 3 is missing"),
            ("usedTwice", "same output"),
        ]),
        &FULL,
    );
    assert_eq!(lines.len(), 1);
    assert_eq!(lines[0].result, Outcome::Problem);
    assert!(lines[0]
        .detail
        .starts_with("1 Binding output not found, 1 Used twice."));
    assert!(lines[0].detail.contains("vJoy 3 is missing"));
    assert!(!lines[0].fix.is_empty());
}

#[test]
fn health_findings_other_than_not_found_are_a_warning_and_none_is_ok() {
    let warn = health_lines(found(&[("noBindings", "empty")]), &FULL);
    assert_eq!(warn[0].result, Outcome::Warning);
    let ok = health_lines(found(&[]), &FULL);
    assert_eq!(ok[0].result, Outcome::Ok);
}

#[test]
fn health_that_cannot_be_read_is_a_warning_with_the_reason() {
    let lines = health_lines(
        Err("Search is still reading the profiles.".to_owned()),
        &FULL,
    );
    assert_eq!(lines[0].result, Outcome::Warning);
    assert!(lines[0].detail.contains("Search is still reading"));
}

#[test]
fn the_registered_checks_read_the_installed_profile() {
    let all = checks();
    assert_eq!(all.len(), 3);
    assert!(all.iter().all(|c| c.page == "04" && c.area == "profile"));
    install(Arc::new(|| Some(faulty_profile())));
    let modes = all.iter().find(|c| c.name == "profile-modes").unwrap();
    assert_eq!((modes.run)(&FULL)[0].result, Outcome::Problem);
    assert_eq!(
        (modes.run)(&NOT_PROFILE)[0].detail,
        "profile: 1 problem, not included"
    );
    let actions = all.iter().find(|c| c.name == "profile-actions").unwrap();
    assert_eq!((actions.run)(&FULL)[0].result, Outcome::Problem);
    // Health is not installed in a test process: its line says so and is no crash.
    let health = all.iter().find(|c| c.name == "profile-health").unwrap();
    assert_eq!((health.run)(&FULL)[0].result, Outcome::Warning);
}
