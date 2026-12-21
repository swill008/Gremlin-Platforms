// SPDX-License-Identifier: GPL-3.0-only

//! What a caller of `set` is told when it is refused: plain words, no Python tuple, class
//! name or typo (user, questions 13 a / 22 a). The control API's `option.set` answer, the MCP
//! tool and plugins show these texts as they are.

use super::*;
use crate::clock::SystemClock;
use serde_json::json;

fn refusal(r: Result<()>) -> String {
    r.err().map(|e| e.to_string()).unwrap_or_default()
}

/// Fails on the old code: it said `No parameter with key '('a', 'b', 'c')' exists.` and
/// `Value has wrong data type, expted: 'PropertyType.Bool' got '<class 'int'>'`.
#[test]
fn set_refusals_are_plain_words() {
    let path = std::env::temp_dir().join(format!("gremlin-plain-set-{}.json", std::process::id()));
    let cfg = Config::open(path.clone(), Arc::new(SystemClock));
    cfg.register(
        "global",
        "general",
        "flag",
        PropertyType::Bool,
        Value::Bool(false),
        "",
        Map::new(),
        false,
    )
    .unwrap();
    assert_eq!(
        refusal(cfg.set("a", "b", "c", Value::Int(1))),
        "There is no setting \"a/b/c\"."
    );
    assert_eq!(
        refusal(cfg.set("global", "general", "flag", Value::Int(1))),
        "The setting needs a yes/no value but got a whole number."
    );
    assert_eq!(
        refusal(cfg.set("global", "general", "flag", Value::Text("x".into()))),
        "The setting needs a yes/no value but got text."
    );
    for text in [
        refusal(cfg.set("a", "b", "c", Value::Int(1))),
        refusal(cfg.set("global", "general", "flag", Value::Float(1.5))),
    ] {
        for python in ["PropertyType", "<class", "expted", "('", "parameter"] {
            assert!(!text.contains(python), "{python} in {text}");
        }
    }
    let _ = std::fs::remove_file(path);
}

/// Fails on the old code: every kind but a handful fell into `_ => "text"`, so a String
/// setting given a Path said "needs text but got text".
#[test]
fn no_two_kinds_share_the_same_words() {
    let names = [
        "string",
        "int",
        "float",
        "bool",
        "axis_value",
        "int_range",
        "float_range",
        "axis_range",
        "input_type",
        "keyboard_key",
        "mouse_input",
        "uuid",
        "axis_mode",
        "hat_direction",
        "list",
        "selection",
        "activation-mode",
        "point2d",
        "plugin_variable_type",
        "path",
        "dict",
    ];
    let mut words: Vec<&str> = names
        .iter()
        .map(|n| PropertyType::from_name(n).expect(n).kind_phrase())
        .collect();
    let all = words.len();
    words.sort_unstable();
    words.dedup();
    assert_eq!(words.len(), all, "two setting types share the same words");

    let mut values = vec![
        Value::Text(String::new()).kind_phrase(),
        Value::path("x").kind_phrase(),
        Value::Int(1).kind_phrase(),
        Value::Float(1.5).kind_phrase(),
        Value::Bool(true).kind_phrase(),
        Value::Hat(HatDirection::North).kind_phrase(),
        Value::Json(Json::Null).kind_phrase(),
        Value::Json(json!([])).kind_phrase(),
        Value::Json(json!({})).kind_phrase(),
    ];
    let all = values.len();
    values.sort_unstable();
    values.dedup();
    assert_eq!(values.len(), all, "two value kinds share the same words");
}
