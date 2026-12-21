// SPDX-License-Identifier: GPL-3.0-only

//! Keeps the Rust action builders in step with the old Python action types (a frozen list):
//! every tag has a builder, except the tags in PENDING.

use std::collections::BTreeSet;

use gremlin_core::wiring::ActionFactory;

mod common;

/// Tags the Python program uses that have no Rust builder yet. Remove a tag once its builder
/// is registered in `register_all`.
const PENDING: &[&str] = &[];

/// Every action tag the old Python program had, `root` excluded (the factory builds it).
fn python_tags() -> BTreeSet<String> {
    common::ACTION_TAGS
        .iter()
        .map(|(tag, _)| *tag)
        .filter(|tag| *tag != "root")
        .map(str::to_owned)
        .collect()
}

fn registered() -> ActionFactory {
    let mut factory = ActionFactory::new();
    gremlin_actions::register_all(&mut factory);
    factory
}

#[test]
fn every_python_action_has_a_rust_builder() {
    let factory = registered();
    let missing: Vec<String> = python_tags()
        .into_iter()
        .filter(|tag| !PENDING.contains(&tag.as_str()))
        .filter(|tag| !factory.is_registered(tag))
        .collect();
    assert!(
        missing.is_empty(),
        "Python action tags with no Rust builder: {missing:?} (register a builder, or list them in PENDING)"
    );
}

#[test]
fn pending_tags_are_real_and_still_unbuilt() {
    let factory = registered();
    let python = python_tags();
    for tag in PENDING {
        assert!(
            python.contains(*tag),
            "PENDING tag {tag} is not a Python action tag; remove it from PENDING"
        );
        assert!(
            !factory.is_registered(tag),
            "PENDING tag {tag} now has a builder; remove it from PENDING"
        );
    }
}
