// SPDX-License-Identifier: GPL-3.0-only

//! `support.bundle`'s privacy answer (01 S240, setting 34 a). Each test fails on the old code:
//! `privacy_of` and the answer's `privacy` key did not exist (it does not compile).

use super::*;

fn plan_with_profile(text: &str) -> Plan {
    Box::new(gremlin_os_win::diagnostics::Plan {
        profile_name: "My.xml".into(),
        profile_text: Some(text.to_owned()),
        names: vec!["Zed".to_owned()],
        computer: vec!["ZEDS-PC".to_owned()],
        made: "2026-01-02T03:04:05".into(),
        ..gremlin_os_win::diagnostics::Plan::default()
    })
}

#[test]
fn the_answer_holds_counts_and_places_and_never_the_matched_text() {
    // The user name and an email address stand in the profile, outside a folder path.
    let plan =
        plan_with_profile("<profile>\n<note owner=\"Zed\" mail=\"bob@example.com\"/>\n</profile>");
    let answer = privacy_of(&plan);
    assert_eq!(answer["counts"]["user_name"], 1, "{answer}");
    assert_eq!(answer["counts"]["email"], 1, "{answer}");
    assert_eq!(answer["counts"]["computer_name"], 0, "{answer}");
    let places = answer["places"].as_array().expect("places");
    assert_eq!(places.len(), 2, "{answer}");
    for place in places {
        assert_eq!(place["file"], "profile/My.xml", "{answer}");
        assert_eq!(place["line"], 2, "{answer}");
        // Only kind, file and line: no key that could hold the line.
        assert_eq!(place.as_object().expect("object").len(), 3, "{answer}");
    }
    let shown = answer.to_string();
    assert!(!shown.contains("example.com"), "{shown}");
    assert!(!shown.contains("owner"), "{shown}");
}

#[test]
fn a_plan_that_is_not_ours_has_all_counts_zero() {
    let plan: Plan = Box::new(5_u32);
    let answer = privacy_of(&plan);
    for kind in [
        "user_name",
        "computer_name",
        "email",
        "network_address",
        "serial",
        "full_path",
    ] {
        assert_eq!(answer["counts"][kind], 0, "{kind}");
    }
    assert_eq!(answer["places"], serde_json::json!([]));
}

#[test]
fn the_scrubbed_sentence_names_the_computer_name() {
    assert!(SCRUBBED.contains("<computer name>"), "{SCRUBBED}");
    assert!(SCRUBBED.contains("<user name>"), "{SCRUBBED}");
}
