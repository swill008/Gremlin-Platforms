// SPDX-License-Identifier: GPL-3.0-only
//! The command table against a real, full-size keybinds file (the user's own Custom.4.2.binds,
//! published with their OK, kept byte for byte in tests/fixtures/real_bindings).
//!
//! Every bindable command in it (an element with Primary, Secondary or Binding children) must be
//! known to the table, with a shown name that is more than its id, and an area and a group.
//! The first test passes if the table is complete: it guards the future (a game update adds
//! commands the table lacks, or an entry loses its name). The second file (real_bindings_2026_12_20b,
//! written by the game on 2026-12-20, which added TriggerScanNeutraliser) and the test that reads
//! Frontier's shipped presets in place fail on the table from before that change: it lacked 19
//! commands, among them TriggerScanNeutraliser.
#![allow(clippy::unwrap_used, clippy::expect_used, reason = "test code")]

mod common;

use elite_dangerous::commands::table;
use std::fs;
use std::path::Path;

#[test]
fn every_command_in_the_real_keybinds_file_is_known_and_named() {
    let path = common::fixture("real_bindings").join("Custom.4.2.binds");
    let text = fs::read_to_string(path).unwrap();
    let ids = bindable_ids(&text);
    assert_eq!(ids.len(), 422, "the real file has 422 bindable commands");
    assert_known_and_named(&ids);
}

#[test]
fn every_command_in_the_game_rewritten_keybinds_file_is_known_and_named() {
    let path = common::fixture("real_bindings_2026_12_20b").join("Custom.4.2.binds");
    let text = fs::read_to_string(path).unwrap();
    let ids = bindable_ids(&text);
    assert!(
        ids.contains(&"TriggerScanNeutraliser"),
        "the newer game version writes TriggerScanNeutraliser"
    );
    assert_known_and_named(&ids);
    assert_eq!(
        table().info("TriggerScanNeutraliser").name,
        "Trigger Scan Neutraliser"
    );
}

/// Frontier's own shipped presets are read where the game keeps them (never copied into the
/// repo). On a PC without the game (continuous integration) the test prints a note and passes.
#[test]
#[allow(
    clippy::print_stderr,
    reason = "the visible note that the test was skipped"
)]
fn every_command_in_frontiers_shipped_presets_is_known_and_named() {
    let dir = Path::new(
        r"D:\SteamLibrary\steamapps\common\Elite Dangerous\Products\elite-dangerous-odyssey-64\ControlSchemes",
    );
    if !dir.is_dir() {
        eprintln!(
            "skipped: no Elite Dangerous presets folder at {}",
            dir.display()
        );
        return;
    }
    let mut ids: Vec<String> = Vec::new();
    let mut files = 0;
    for entry in fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.extension().is_some_and(|e| e == "binds") {
            let text = fs::read_to_string(&path).unwrap();
            ids.extend(bindable_ids(&text).into_iter().map(String::from));
            files += 1;
        }
    }
    assert!(files > 10, "expected the shipped presets, found {files}");
    ids.sort();
    ids.dedup();
    let refs: Vec<&str> = ids.iter().map(String::as_str).collect();
    assert_known_and_named(&refs);
}

fn bindable_ids(text: &str) -> Vec<&str> {
    let doc = roxmltree::Document::parse(text).unwrap();
    doc.root_element()
        .children()
        .filter(roxmltree::Node::is_element)
        .filter(|e| {
            e.children().any(|c| {
                c.is_element() && matches!(c.tag_name().name(), "Primary" | "Secondary" | "Binding")
            })
        })
        .map(|e| &text[e.range()][1..=e.tag_name().name().len()])
        .collect()
}

fn assert_known_and_named(ids: &[&str]) {
    let table = table();
    let mut problems = Vec::new();
    for &id in ids {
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
