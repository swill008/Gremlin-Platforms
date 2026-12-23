// SPDX-License-Identifier: GPL-3.0-only

//! The open ids' own two calls (13 S143, gap FT-OPENIDS-RUN). None of these compile on the old
//! code: the open ids rode in the menu command list as `open-id:` rows and ran through
//! `run_command_id` (`open_id_list`, `run_open_id` and `set_open_id_bridge` are new).

use super::*;

/// Main.qml's two open id functions: callable or not, what each call was given, the list it
/// answers and whether the page shows.
#[derive(Default)]
struct FakeOpenIds {
    callable: bool,
    list: Value,
    shows: bool,
    thrown: bool,
    calls: Vec<(String, Value)>,
}

impl ActionJs for FakeOpenIds {
    fn callable(&mut self, which: &str) -> bool {
        self.callable && (which == "open_id_list" || which == "run_open_id")
    }
    fn call(&mut self, which: &str, request: &str) -> JsResult {
        self.calls
            .push((which.to_owned(), serde_json::from_str(request).unwrap()));
        JsResult {
            is_error: self.thrown,
            variant: (which == "open_id_list").then(|| self.list.clone()),
            text: if self.thrown {
                "TypeError: no page.".to_owned()
            } else {
                String::new()
            },
            bool_value: self.shows,
        }
    }
}

fn ready(js: FakeOpenIds) -> (BackendRules, FakeOpenIds) {
    let rules = BackendRules::new();
    rules.set_open_id_bridge(true, true);
    (
        rules,
        FakeOpenIds {
            callable: true,
            ..js
        },
    )
}

/// Before Main.qml hands both functions over, both calls answer not_ready and nothing is
/// called. Old code: there was no open id bridge.
#[test]
fn the_open_id_calls_are_not_ready_before_the_bridge() {
    let rules = BackendRules::new();
    let mut js = FakeOpenIds {
        callable: true,
        ..FakeOpenIds::default()
    };
    let code = |e: MainError| e.code().unwrap_or("");
    assert_eq!(code(rules.open_id_list(&mut js).unwrap_err()), "not_ready");
    rules.set_open_id_bridge(true, false);
    let none = Map::new();
    assert_eq!(
        code(
            rules
                .run_open_id(&mut js, "page.keyboard", &none)
                .unwrap_err()
        ),
        "not_ready"
    );
    rules.set_open_id_bridge(true, true);
    js.callable = false;
    assert_eq!(code(rules.open_id_list(&mut js).unwrap_err()), "not_ready");
    assert!(js.calls.is_empty());
}

/// The list gives each open id with its kind and arguments, in order; a row with no id or an
/// unknown kind is left out. Old code: the ids came back as command rows (`group`
/// "open-id:page", the arguments as comma-separated `text`).
#[test]
fn the_list_gives_each_open_id_with_its_kind_and_arguments() {
    let (rules, mut js) = ready(FakeOpenIds {
        list: json!([
            {"id": "page.keyboard", "kind": "page", "args": []},
            {"id": "editor.bindingAction", "kind": "editor", "args": ["device", "binding"]},
            {"id": "", "kind": "page", "args": []},
            {"id": "tools.options", "kind": "menu", "args": []},
        ]),
        ..FakeOpenIds::default()
    });
    let rows = rules.open_id_list(&mut js).unwrap();
    let row = |id: &str, kind: &str, args: &[&str]| OpenIdRow {
        id: id.to_owned(),
        kind: kind.to_owned(),
        args: args.iter().map(|a| (*a).to_owned()).collect(),
    };
    assert_eq!(
        rows,
        vec![
            row("page.keyboard", "page", &[]),
            row("editor.bindingAction", "editor", &["device", "binding"]),
        ]
    );
    assert_eq!(js.calls, vec![("open_id_list".to_owned(), json!({}))]);
}

/// A run hands the id and its arguments to the QML side as one request and answers whether
/// the page shows. Old code: the run went through `run_command_id` as the text
/// "open-id:" + JSON.
#[test]
fn a_run_hands_over_the_id_and_arguments_and_answers_whether_it_shows() {
    let (rules, mut js) = ready(FakeOpenIds {
        shows: true,
        ..FakeOpenIds::default()
    });
    let mut args = Map::new();
    args.insert("device".into(), json!("Stick"));
    assert!(rules
        .run_open_id(&mut js, "page.deviceBindings", &args)
        .unwrap());
    assert_eq!(
        js.calls,
        vec![(
            "run_open_id".to_owned(),
            json!({"id": "page.deviceBindings", "args": {"device": "Stick"}})
        )]
    );
    js.shows = false;
    assert!(!rules
        .run_open_id(&mut js, "page.deviceBindings", &args)
        .unwrap());
}

/// A function that threw is `failed`, with its text. Old code: no such call.
#[test]
fn a_thrown_error_is_failed_with_its_text() {
    let (rules, mut js) = ready(FakeOpenIds {
        thrown: true,
        ..FakeOpenIds::default()
    });
    let e = rules
        .run_open_id(&mut js, "page.keyboard", &Map::new())
        .unwrap_err();
    assert_eq!(e.code(), Some("failed"));
    assert_eq!(
        e.detail(),
        "The pages and editors failed: TypeError: no page."
    );
    assert_eq!(
        rules.open_id_list(&mut js).unwrap_err().code(),
        Some("failed")
    );
}

/// Opening a page through the API is not the user (01 S227): the scope is held while the
/// function runs. Old code: no `open_id_call`.
#[test]
fn the_open_id_calls_are_shielded_from_the_user_actions_row() {
    let source = include_str!("../open_ids.rs");
    let body = &source[source.find("fn open_id_call(").expect("open_id_call")..];
    let scope = body
        .find("trace_user::api_scope()")
        .expect("the call shields");
    assert!(scope < body.find("js.call(").expect("the call"));
}
