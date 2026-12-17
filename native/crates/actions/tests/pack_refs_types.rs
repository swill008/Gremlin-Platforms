// SPDX-License-Identifier: GPL-3.0-only

//! Every action type says whether it names something outside itself (08 S117-S120). A new
//! type fails here until it is listed, and one that names something until
//! `gremlin_core::pack_refs` finds it in what its write hook writes.

#![allow(clippy::unwrap_used)] // a test: a failed read must fail it

use std::fs;
use std::path::Path;

use gremlin_actions::gmap_write::TAGS;
use gremlin_core::pack_refs::refs_of;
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
