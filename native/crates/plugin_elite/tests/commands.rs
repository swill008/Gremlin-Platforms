// SPDX-License-Identifier: GPL-3.0-only
//! The command table against a real, full-size keybinds file (the user's own Custom.4.2.binds,
//! published with their OK, kept byte for byte in tests/fixtures/real_bindings).
//!
//! Every bindable command in it (an element with Primary, Secondary or Binding children) must be
//! known to the table, with a shown name that is more than its id, and an area and a group.
//! On the old code this passes if the table is complete: it guards the future (a game update
//! adds commands the table lacks, or an entry loses its name), it did not fail today.
#![allow(clippy::unwrap_used, clippy::expect_used, reason = "test code")]

mod common;

use elite_dangerous::commands::table;
use std::fs;

#[test]
fn every_command_in_the_real_keybinds_file_is_known_and_named() {
    let path = common::fixture("real_bindings").join("Custom.4.2.binds");
    let text = fs::read_to_string(path).unwrap();
    let doc = roxmltree::Document::parse(&text).unwrap();
    let ids: Vec<&str> = doc
        .root_element()
        .children()
        .filter(roxmltree::Node::is_element)
        .filter(|e| {
            e.children().any(|c| {
                c.is_element() && matches!(c.tag_name().name(), "Primary" | "Secondary" | "Binding")
            })
        })
        .map(|e| e.tag_name().name())
        .collect();
    assert_eq!(ids.len(), 422, "the real file has 422 bindable commands");

    let table = table();
    let mut problems = Vec::new();
    for id in ids {
        let info = table.info(id);
        if !info.known {
            problems.push(format!("{id}: not in the table"));
        }
        // A name may equal its id only when the id is already a plain word (Elite's own
        // "Supercruise"); ids such as UI_Up or HyperSuperCombination need a real name.
        let plain_word =
            id.chars().all(char::is_alphabetic) && id.chars().skip(1).all(|c| !c.is_uppercase());
        if info.name.trim().is_empty() || (info.name == id && !plain_word) {
            problems.push(format!(
                "{id}: shown name is empty or just the id ({:?})",
                info.name
            ));
        }
        if info.area.trim().is_empty() || info.group.trim().is_empty() {
            problems.push(format!("{id}: no area or group"));
        }
    }
    assert!(
        problems.is_empty(),
        "{} problems:\n{}",
        problems.len(),
        problems.join("\n")
    );
}
