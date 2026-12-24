// SPDX-License-Identifier: GPL-3.0-only

//! The Plain actions panel's rows against the Add Action Menu's order (16 S156; 05 S4, S6, S9),
//! through the window's own `library_json`, with Fits on and off.

use serde_json::Value;

use super::tests::{editor, fake, parsed, STICK};

/// The panel's rows as (heading, tag), in the order shown.
fn rows(library: &Value) -> Vec<(String, String)> {
    library["groups"][0]["rows"]
        .as_array()
        .unwrap()
        .iter()
        .map(|r| {
            (
                r["heading"].as_str().unwrap().to_owned(),
                r["tag"].as_str().unwrap().to_owned(),
            )
        })
        .collect()
}

/// The tags under one heading, in the order shown.
fn under(rows: &[(String, String)], heading: &str) -> Vec<String> {
    rows.iter()
        .filter(|(h, _)| h == heading)
        .map(|(_, tag)| tag.clone())
        .collect()
}

/// 16 S156: inside each heading the rows come in the same order with Fits on or off; the Fits
/// list is the full list with the kinds that don't fit taken out, never a second order. Fails on
/// the code before `offered_kinds` used one order: Fits on gave tag order, Fits off the menu's.
#[test]
fn the_order_inside_a_heading_is_the_same_with_fits_on_or_off() {
    for control in ["button 1", "x axis"] {
        let env = fake();
        let mut ed = editor(&env);
        assert_eq!(ed.show_control(STICK, control, ""), "");
        let on = rows(&parsed(&ed.library_json()));
        assert_eq!(ed.fits_toggle(), "");
        let off = rows(&parsed(&ed.library_json()));
        assert!(!on.is_empty() && on.len() < off.len(), "{control}");
        let headings: Vec<&str> = off.iter().map(|(h, _)| h.as_str()).collect();
        for heading in headings {
            let fitting = under(&on, heading);
            let expected: Vec<String> = under(&off, heading)
                .into_iter()
                .filter(|tag| fitting.contains(tag))
                .collect();
            assert_eq!(fitting, expected, "{control}, {heading}");
        }
    }
}

/// 05 S4, S9: with Fits off every kind is offered except a map to vJoy when there is no vJoy
/// output. The window's fake has none. Fails on the code where Fits off ignored that.
#[test]
fn fits_off_offers_map_to_vjoy_only_when_a_vjoy_output_exists() {
    let env = fake();
    let mut ed = editor(&env);
    let off = rows(&parsed(&ed.library_json()));
    assert!(!off.is_empty());
    assert!(off.iter().all(|(_, tag)| tag != "map-to-vjoy"), "{off:?}");
    // The other kinds are all still there.
    assert!(off.iter().any(|(_, tag)| tag == "macro"));
}
