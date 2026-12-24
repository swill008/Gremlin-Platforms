// SPDX-License-Identifier: GPL-3.0-only

//! What the window remembers (01 S262; 16 S155; B-Q4 a).

use std::sync::Arc;

use serde_json::{json, Value};

use super::{fake, parsed, window};
use crate::action_library_window::LibraryWindow;
use crate::backends::action_library::ActionLibraryEnv;
use crate::window_placement::{save_tool_row_state, tool_row_state};

/// 01 S262, 16 S155: Show and Level are kept in `tool-rows` under `action-library` and come back
/// in a new window; Find starts empty and Fits as the editor's shown control (else any), and
/// neither is kept; the panel's helper keeps nothing.
#[test]
fn show_and_level_are_kept_and_fits_and_find_are_not() {
    let env = fake();
    save_tool_row_state(&*env.settings, "search", r#"{"scope": "all"}"#);
    let mut win = window(&env);
    let first = parsed(&win.list_json());
    assert_eq!(
        (
            &first["show"],
            &first["level"],
            &first["fits"],
            &first["find"]
        ),
        (&json!("all"), &json!("any"), &json!("any"), &json!(""))
    );
    assert_eq!(
        win.set_filter(Some("tempo"), Some("flows"), Some("simple"), Some("axis")),
        ""
    );
    let kept: Value =
        serde_json::from_str(&tool_row_state(&*env.settings, "action-library")).unwrap();
    assert_eq!(kept, json!({"show": "flows", "level": "simple"}));
    // Search's entry in the same setting is left as it was.
    assert_eq!(
        tool_row_state(&*env.settings, "search"),
        r#"{"scope": "all"}"#
    );

    let mut again = window(&env);
    let list = parsed(&again.list_json());
    assert_eq!(
        (&list["show"], &list["level"], &list["fits"], &list["find"]),
        (&json!("flows"), &json!("simple"), &json!("any"), &json!(""))
    );
    again.start_fits("button");
    assert_eq!(parsed(&again.list_json())["fits"], "button");
    let mut keyed = window(&env);
    keyed.start_fits("");
    assert_eq!(parsed(&keyed.list_json())["fits"], "any");
    keyed.start_fits("key");
    assert_eq!(parsed(&keyed.list_json())["fits"], "any");

    // The panel's menu helper reads and keeps nothing.
    let mut helper = LibraryWindow::new(Arc::clone(&env) as Arc<dyn ActionLibraryEnv>, false);
    assert_eq!(parsed(&helper.list_json())["show"], "all");
    helper.set_filter(None, Some("actions"), Some("advanced"), None);
    let kept: Value =
        serde_json::from_str(&tool_row_state(&*env.settings, "action-library")).unwrap();
    assert_eq!(kept, json!({"show": "flows", "level": "simple"}));
}
