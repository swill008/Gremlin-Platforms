// SPDX-License-Identifier: GPL-3.0-only

//! Keeps the Rust action builders in step with the Python action plugins: every tag a
//! Python plugin declares has a builder, except the tags in PENDING.

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

use gremlin_core::wiring::ActionFactory;

/// Tags the Python program uses that have no Rust builder yet. Remove a tag once its builder
/// is registered in `register_all`.
const PENDING: &[&str] = &[];

fn plugins_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../reference/python/action_plugins")
}

/// The `tag = "..."` line in a plugin's class body (four-space indent, as in `action_plugins`).
fn class_tag(line: &str) -> Option<&str> {
    line.strip_prefix("    tag = \"")?.strip_suffix('"')
}

/// Every action tag the Python plugins declare, `root` excluded (the factory builds it).
fn python_tags() -> BTreeSet<String> {
    let dir = plugins_dir();
    let entries = match fs::read_dir(&dir) {
        Ok(entries) => entries,
        Err(e) => panic!("cannot read {}: {e}", dir.display()),
    };
    let mut tags = BTreeSet::new();
    for entry in entries {
        let path = match entry {
            Ok(entry) => entry.path(),
            Err(e) => panic!("cannot list {}: {e}", dir.display()),
        };
        let init = path.join("__init__.py");
        if !path.is_dir() || !init.is_file() {
            continue;
        }
        let source = match fs::read_to_string(&init) {
            Ok(source) => source,
            Err(e) => panic!("cannot read {}: {e}", init.display()),
        };
        let found: Vec<&str> = source.lines().filter_map(class_tag).collect();
        assert_eq!(
            found.len(),
            1,
            "{} must declare exactly one class tag",
            init.display()
        );
        if found[0] != "root" {
            tags.insert(found[0].to_owned());
        }
    }
    tags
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
