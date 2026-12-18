// SPDX-License-Identifier: GPL-3.0-only

//! Every action type says whether it names something outside itself (08 S117-S120). A new
//! type fails here until it is listed, and one that names something until
//! `gremlin_core::pack_refs` finds it in what its write hook writes.

#![allow(clippy::unwrap_used)] // a test: a failed read must fail it

use std::fs;
use std::path::Path;

use gremlin_actions::gmap_write::TAGS;
use gremlin_core::pack_refs::{refs_of, PackRef};
use serde_json::Value;

const NAMES_SOMETHING: [&str; 12] = [
    "change-mode",
    "condition",
    "dual-axis-deadzone",
    "load-profile",
    "macro",
    "map-to-logical-device",
    "map-to-vjoy",
    "map-to-xbox",
    "merge-axis",
    "play-sound",
    "run-command",
    "send-osc",
];

/// Only the actions below them, keys, the mouse, or nothing.
const NAMES_NOTHING: [&str; 16] = [
    "axis-delta",
    "axis-sensitivity",
    "chain",
    "description",
    "double-tap",
    "hat-buttons",
    "map-to-keyboard",
    "map-to-mouse",
    "pause-resume",
    "reference",
    "response-curve",
    "root",
    "smart-toggle",
    "split-axis",
    "tempo",
    "text-to-speech",
];

/// The blocks the write hook gives for the golden cases of a type.
fn written(tag: &str) -> Vec<String> {
    fn strings(v: &Value, out: &mut Vec<String>) {
        match v {
            Value::String(s) if s.starts_with("<action") => out.push(s.clone()),
            Value::Array(a) => a.iter().for_each(|v| strings(v, out)),
            Value::Object(o) => o.values().for_each(|v| strings(v, out)),
            _ => {}
        }
    }
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("testdata/gmap_out")
        .join(format!("{tag}.json"));
    let text = fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    let mut out = Vec::new();
    strings(&serde_json::from_str(&text).unwrap(), &mut out);
    // Other types stand in the cases too (the actions a container has below it).
    let own = format!(" type=\"{tag}\"");
    out.retain(|block| {
        block
            .split('>')
            .next()
            .is_some_and(|start| start.contains(&own))
    });
    out
}

#[test]
fn every_action_type_says_whether_it_names_something() {
    for tag in TAGS {
        let names = NAMES_SOMETHING.contains(&tag);
        assert!(
            names != NAMES_NOTHING.contains(&tag),
            "{tag}: list it once, here, and in pack_refs when it names something"
        );
        let found = written(tag).iter().any(|block| !refs_of(block).is_empty());
        assert_eq!(found, names, "{tag}");
    }
}

/// How a thing an action names travels with a device file (03 S152): a file is kept with the
/// device (a sound) or linked by the person who imports (a program, a profile); the rest are
/// ids and names. A new kind of thing fails to compile until it is put in one.
fn travels(found: &PackRef) -> &'static str {
    match found {
        PackRef::Sound(_) => "kept",
        PackRef::Program { .. } | PackRef::Profile(_) => "linked",
        PackRef::Stick(_)
        | PackRef::Vjoy(_)
        | PackRef::Xbox(_)
        | PackRef::Logical { .. }
        | PackRef::Osc { .. }
        | PackRef::OscTarget { .. }
        | PackRef::Mode(_)
        | PackRef::Keys => "named",
    }
}

/// The names the write hooks give to properties: every literal that is the name argument of a
/// property helper in `src/gmap_write/<type>.rs`, with the type it belongs to.
fn property_names() -> Vec<(String, String)> {
    const HELPERS: [&str; 5] = [
        "string_prop(",
        "read_string_or(",
        "read_string(",
        "read_text_of(",
        "first_property(",
    ];
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("src/gmap_write");
    let mut out = Vec::new();
    for entry in fs::read_dir(&dir).unwrap() {
        let path = entry.unwrap().path();
        let Some(stem) = path
            .file_stem()
            .map(|s| s.to_string_lossy().replace('_', "-"))
        else {
            continue;
        };
        let text = fs::read_to_string(&path).unwrap();
        for helper in HELPERS {
            for (at, _) in text.match_indices(helper) {
                let rest = &text[at + helper.len()..];
                let call = rest.split(')').next().unwrap_or_default();
                if let Some(name) = call.split('"').nth(1) {
                    out.push((stem.clone(), name.to_owned()));
                }
            }
        }
    }
    out.sort();
    out.dedup();
    out
}

/// An action type with a property that holds a file or a folder is a program, a profile or a
/// sound to `pack_refs`, so it is linked or kept and never travels as a path of one PC. A new
/// action with such a property fails here until `pack_refs` lists it.
#[test]
fn every_path_property_is_a_program_a_profile_or_a_sound() {
    const PATH_WORDS: [&str; 12] = [
        "file",
        "filename",
        "path",
        "exe",
        "executable",
        "profile",
        "sound",
        "dir",
        "folder",
        "image",
        "picture",
        "program",
    ];
    let names = property_names();
    assert!(
        names
            .iter()
            .any(|(tag, name)| tag == "play-sound" && name == "filename"),
        "the scan finds the Play Sound file property"
    );
    let mut checked = 0;
    for (tag, name) in names {
        if !name.split('-').any(|word| PATH_WORDS.contains(&word)) {
            continue;
        }
        checked += 1;
        let block = format!(
            "<action id=\"x\" type=\"{tag}\"><property type=\"string\"><name>{name}</name>\
             <value>C:\\Guard\\file.bin</value></property></action>"
        );
        let found = refs_of(&block);
        assert!(
            found.iter().any(|f| travels(f) != "named"),
            "{tag}: '{name}' holds a file, so add it to gremlin_core::pack_refs as a program, \
             a profile or a sound"
        );
    }
    assert!(
        checked >= 3,
        "Play Sound, Run Command and Load Profile at least"
    );
}

/// The guard above has teeth: an action `pack_refs` doesn't know, with a file property, is
/// found by nothing, so the guard would stop it.
#[test]
fn the_guard_would_stop_a_new_action_with_a_file_property() {
    let block = "<action id=\"x\" type=\"future-thing\"><property type=\"string\">\
                 <name>filename</name><value>C:\\Guard\\file.bin</value></property></action>";
    assert!(refs_of(block).iter().all(|f| travels(f) == "named"));
}
