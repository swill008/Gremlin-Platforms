// SPDX-License-Identifier: GPL-3.0-only

//! Readable text and --json output against what the old program printed for
//! the same results (tests/fixtures/format_python.txt, made with
//! `cli._print_result`).

#![allow(clippy::unwrap_used, reason = "test code")]

use gremlin_ctl::format::{json_pretty, result_text};
use serde_json::Value;

fn call_for(name: &str) -> &'static str {
    match name {
        "state" => "state",
        "devices" | "devices_empty" => "devices",
        "commands" | "commands_empty" => "commands",
        "rows" => "window.list",
        _ => "x",
    }
}

#[test]
fn text_and_json_match_python() {
    let path = format!(
        "{}/tests/fixtures/format_python.txt",
        env!("CARGO_MANIFEST_DIR")
    );
    let all = std::fs::read_to_string(path).unwrap().replace("\r\n", "\n");
    let mut values: std::collections::HashMap<String, Value> = Default::default();
    let mut checked = 0;
    for block in all.split("### END\n").filter(|b| !b.is_empty()) {
        let (head, body) = block.split_once('\n').unwrap();
        let name = head.strip_prefix("### ").unwrap();
        if let Some(name) = name.strip_prefix('J') {
            let value = &values[name];
            assert_eq!(format!("{}\n", json_pretty(value)), body, "json {name}");
        } else {
            let (json, text) = body.split_once('\n').unwrap();
            let value: Value = serde_json::from_str(json).unwrap();
            assert_eq!(result_text(call_for(name), &value), text, "text {name}");
            values.insert(name.to_string(), value);
        }
        checked += 1;
    }
    assert_eq!(checked, 20);
}
