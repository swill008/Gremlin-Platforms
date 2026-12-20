// SPDX-License-Identifier: GPL-3.0-only

//! `options.changed`, `help.get` and `help.search` over fakes. Every test fails on the old
//! code: the calls were not registered (each answers `unknown_call`), and the settings kept no
//! default to compare with.

use std::sync::atomic::{AtomicUsize, Ordering};

use gremlin_core::clock::{Clock, SystemClock};
use gremlin_core::config::PropertyType;

use super::*;

fn temp_dir(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("gremlin-optcalls-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn register_one(config: &Config, name: &str, value: Setting, expose: bool) {
    let kind = match &value {
        Setting::Bool(_) => PropertyType::Bool,
        Setting::Int(_) => PropertyType::Int,
        _ => PropertyType::String,
    };
    // An Int setting needs its range, as every program Int does.
    let range = match &value {
        Setting::Int(_) => serde_json::json!({"min": 0, "max": 100})
            .as_object()
            .cloned()
            .unwrap_or_default(),
        _ => Map::new(),
    };
    config
        .register("global", "general", name, kind, value, "", range, expose)
        .unwrap();
}

fn config(tag: &str) -> Arc<Config> {
    let config = Arc::new(Config::open(
        temp_dir(tag).join("configuration.json"),
        Arc::new(SystemClock) as Arc<dyn Clock>,
    ));
    register_one(&config, "same", Setting::Int(5), true);
    register_one(&config, "moved", Setting::Int(5), true);
    register_one(&config, "flag", Setting::Bool(false), true);
    register_one(&config, "internal", Setting::Int(1), false);
    config
        .register(
            "global",
            "control",
            "allow-other-programs",
            PropertyType::Bool,
            Setting::Bool(false),
            "",
            Map::new(),
            true,
        )
        .unwrap();
    config
}

struct FakeLook;

impl OptionsLook for FakeLook {
    fn place(&self, key: &Key) -> Option<Place> {
        (key.2 == "moved" || key.2 == "flag").then(|| Place {
            title: format!("Title of {}", key.2),
            section: "General".into(),
            group: "Basics".into(),
        })
    }

    fn shown(&self, _key: &Key, _props: &Map<String, Value>, stored: Setting, live: bool) -> Value {
        match stored {
            Setting::Int(i) => json!(if live { i } else { i * 100 }),
            Setting::Bool(b) => json!(b),
            other => json!(format!("{other:?}")),
        }
    }
}

fn parts(config: Arc<Config>, book: &str, loads: Arc<AtomicUsize>) -> Parts {
    let book = book.to_owned();
    Parts::new(
        config,
        Arc::new(|| Some(Arc::new(FakeLook) as Arc<dyn OptionsLook>)),
        PathBuf::from("qml-folder"),
        Arc::new(move |dir: &str| {
            assert_eq!(dir, "qml-folder");
            loads.fetch_add(1, Ordering::SeqCst);
            book.clone()
        }),
    )
}

fn api_of(parts: Parts) -> Arc<ControlApi> {
    let api = ControlApi::new(Arc::new(SystemClock), || true, "test");
    register(&api, parts);
    api
}

fn result(answer: &Value) -> &Value {
    assert_eq!(answer["ok"], json!(true), "{answer}");
    &answer["result"]
}

fn code(answer: &Value) -> &str {
    assert_eq!(answer["ok"], json!(false), "{answer}");
    answer["code"].as_str().unwrap()
}

fn changed_keys(answer: &Value) -> Vec<String> {
    result(answer)["changed"]
        .as_array()
        .unwrap()
        .iter()
        .map(|r| r["key"].as_str().unwrap().to_owned())
        .collect()
}

// --- options.changed ---------------------------------------------------------------------------

#[test]
fn options_changed_lists_only_what_differs_from_the_default() {
    let config = config("changed");
    let api = api_of(parts(Arc::clone(&config), "{}", Arc::default()));
    let none = api.dispatch("options.changed", None);
    assert_eq!(result(&none)["count"], json!(0));
    // The visible ones are compared; the hidden one and the control switch are not.
    assert_eq!(result(&none)["total"], json!(3));
    config
        .set("global", "general", "moved", Setting::Int(9))
        .unwrap();
    // Set to the default again: not changed.
    config
        .set("global", "general", "same", Setting::Int(5))
        .unwrap();
    let got = api.dispatch("options.changed", None);
    let r = result(&got);
    assert_eq!(changed_keys(&got), vec!["global/general/moved"]);
    let row = &r["changed"][0];
    assert_eq!(row["value"], json!(9));
    assert_eq!(
        row["default"],
        json!(500),
        "the default is shown through the same words"
    );
    assert_eq!(row["title"], json!("Title of moved"));
    assert_eq!(row["section"], json!("General"));
    assert_eq!(row["group"], json!("Basics"));
    assert_eq!(row["type"], json!("int"));
    assert_eq!(row["exposed"], json!(true));
    assert_eq!(r["total"], json!(3));
}

#[test]
fn options_changed_hides_the_hidden_and_never_shows_the_control_switch() {
    let config = config("hidden");
    config
        .set("global", "general", "internal", Setting::Int(2))
        .unwrap();
    config
        .set(
            "global",
            "control",
            "allow-other-programs",
            Setting::Bool(true),
        )
        .unwrap();
    let api = api_of(parts(Arc::clone(&config), "{}", Arc::default()));
    assert!(changed_keys(&api.dispatch("options.changed", None)).is_empty());
    let all = api.dispatch("options.changed", Some(&json!({"include_hidden": true})));
    assert_eq!(changed_keys(&all), vec!["global/general/internal"]);
    let row = &result(&all)["changed"][0];
    assert_eq!(row["exposed"], json!(false));
    // Options does not list it: the key stands in for the title.
    assert_eq!(row["title"], json!("global/general/internal"));
    assert_eq!(row["section"], json!("global"));
}

#[test]
fn options_changed_can_be_narrowed_to_a_section() {
    let config = config("section");
    config
        .set("global", "general", "moved", Setting::Int(9))
        .unwrap();
    config
        .set("global", "general", "same", Setting::Int(6))
        .unwrap();
    let api = api_of(parts(Arc::clone(&config), "{}", Arc::default()));
    // Options' own section title: only the setting Options lists there.
    let general = api.dispatch("options.changed", Some(&json!({"section": "general"})));
    assert_eq!(changed_keys(&general), vec!["global/general/moved"]);
    // The settings file's section name takes in every setting in it.
    let global = api.dispatch("options.changed", Some(&json!({"section": "Global"})));
    assert_eq!(
        changed_keys(&global),
        vec!["global/general/moved", "global/general/same"]
    );
    let other = api.dispatch("options.changed", Some(&json!({"section": "nothing"})));
    assert_eq!(result(&other)["total"], json!(0));
}

#[test]
fn options_changed_waits_for_the_options_window() {
    let config = config("notready");
    let api = ControlApi::new(Arc::new(SystemClock), || true, "test");
    register(
        &api,
        Parts::new(
            config,
            Arc::new(|| -> Option<Arc<dyn OptionsLook>> { None }),
            PathBuf::new(),
            Arc::new(|_: &str| String::new()),
        ),
    );
    assert_eq!(code(&api.dispatch("options.changed", None)), "not_ready");
}

// --- help --------------------------------------------------------------------------------------

fn book() -> String {
    json!({
        "chapters": [{"id": "start", "title": "Getting started"}, {"id": "tools", "title": "Tools"}],
        "topics": [
            {"id": "start-first", "section": "Basics", "title": "Run your first profile",
             "body": "<p>Press <b>Run</b> to start.</p>", "related": ["tools-health", "gone"],
             "chapter": "Getting started", "chapterId": "start"},
            {"id": "tools-health", "section": "Devices", "title": "Check health",
             "body": "<p>Health lists a binding that points nowhere. Run it again after a fix.</p>",
             "chapter": "Tools", "chapterId": "tools"},
            {"id": "tools-run", "section": "Devices", "title": "The Run window",
             "body": "<p>Nothing else.</p>", "chapter": "Tools", "chapterId": "tools"}
        ],
        "plain": [
            "Press Run to start.",
            "Health lists a binding that points nowhere. Run it again after a fix.",
            "Nothing else."
        ]
    })
    .to_string()
}

fn help_api(loads: Arc<AtomicUsize>) -> Arc<ControlApi> {
    api_of(parts(config("help"), &book(), loads))
}

#[test]
fn help_get_answers_one_topic_as_text_or_html() {
    let loads = Arc::new(AtomicUsize::new(0));
    let api = help_api(Arc::clone(&loads));
    let text = api.dispatch("help.get", Some(&json!({"topic": "start-first"})));
    let r = result(&text);
    assert_eq!(r["title"], json!("Run your first profile"));
    assert_eq!(r["chapter"], json!("Getting started"));
    assert_eq!(r["chapter_id"], json!("start"));
    assert_eq!(r["section"], json!("Basics"));
    assert_eq!(r["format"], json!("text"));
    assert_eq!(r["body"], json!("Press Run to start."));
    // A related id the book does not hold is left out.
    assert_eq!(
        r["related"],
        json!([{"id": "tools-health", "title": "Check health"}])
    );
    let html = api.dispatch(
        "help.get",
        Some(&json!({"topic": "run your FIRST profile", "html": true})),
    );
    assert_eq!(
        result(&html)["id"],
        json!("start-first"),
        "a title finds it too"
    );
    assert_eq!(
        result(&html)["body"],
        json!("<p>Press <b>Run</b> to start.</p>")
    );
    assert_eq!(result(&html)["format"], json!("html"));
    assert_eq!(
        loads.load(Ordering::SeqCst),
        1,
        "the book was read once for both calls"
    );
}

#[test]
fn help_get_refuses_a_missing_topic_and_a_blank_one() {
    let api = help_api(Arc::default());
    assert_eq!(
        code(&api.dispatch("help.get", Some(&json!({"topic": "nope"})))),
        "not_found"
    );
    assert_eq!(
        code(&api.dispatch("help.get", Some(&json!({"topic": "  "})))),
        "bad_args"
    );
    assert_eq!(code(&api.dispatch("help.get", None)), "bad_args");
}

#[test]
fn help_search_finds_topics_holding_every_word_in_reading_order() {
    let api = help_api(Arc::default());
    let got = api.dispatch("help.search", Some(&json!({"text": "run"})));
    let r = result(&got);
    let ids: Vec<&str> = r["topics"]
        .as_array()
        .unwrap()
        .iter()
        .map(|t| t["id"].as_str().unwrap())
        .collect();
    // "Run" is in a body, a title and the first title; the Health topic holds it twice.
    assert_eq!(ids, vec!["start-first", "tools-health", "tools-run"]);
    assert_eq!(r["total"], json!(3));
    assert_eq!(
        r["topics"][0]["count"],
        json!(2),
        "one in the title, one in the text"
    );
    assert_eq!(r["topics"][1]["count"], json!(1));
    let both = api.dispatch("help.search", Some(&json!({"text": "  HEALTH   again "})));
    assert_eq!(result(&both)["total"], json!(1));
    assert_eq!(result(&both)["topics"][0]["id"], json!("tools-health"));
    let none = api.dispatch("help.search", Some(&json!({"text": "run zebra"})));
    assert_eq!(result(&none)["total"], json!(0));
}

#[test]
fn help_search_can_be_narrowed_and_limited_and_shows_a_snippet() {
    let api = help_api(Arc::default());
    let tools = api.dispatch(
        "help.search",
        Some(&json!({"text": "run", "chapter": "Tools"})),
    );
    assert_eq!(result(&tools)["total"], json!(2));
    let by_id = api.dispatch(
        "help.search",
        Some(&json!({"text": "run", "chapter": "start"})),
    );
    assert_eq!(result(&by_id)["total"], json!(1));
    let one = api.dispatch("help.search", Some(&json!({"text": "run", "limit": 1})));
    assert_eq!(result(&one)["count"], json!(1));
    assert_eq!(result(&one)["total"], json!(3));
    let health = api.dispatch("help.search", Some(&json!({"text": "binding"})));
    let snip = result(&health)["topics"][0]["snippet"].as_str().unwrap();
    assert!(snip.contains("binding"), "{snip}");
    assert!(!snip.contains('<'));
    assert_eq!(
        code(&api.dispatch("help.search", Some(&json!({"text": "   "})))),
        "bad_args"
    );
}

#[test]
fn a_book_that_did_not_load_is_an_error_and_tried_again() {
    let loads = Arc::new(AtomicUsize::new(0));
    let api = api_of(parts(
        config("badbook"),
        r#"{"error": "no qml"}"#,
        Arc::clone(&loads),
    ));
    let first = api.dispatch("help.get", Some(&json!({"topic": "x"})));
    assert_eq!(code(&first), "failed");
    assert!(
        first["error"].as_str().unwrap().contains("no qml"),
        "{first}"
    );
    let _ = api.dispatch("help.search", Some(&json!({"text": "x"})));
    assert_eq!(
        loads.load(Ordering::SeqCst),
        2,
        "a failed load is not cached"
    );
}

#[test]
fn the_search_rules_match_the_help_window() {
    // `help_search.js`: words split on white space, lower case; matches never overlap and the
    // longer one wins at a start.
    let text = lower("Axis axis AXIS");
    let found = matches_in(&text, &words("axis ax"));
    assert_eq!(found, vec![(0, 4), (5, 9), (10, 14)]);
    assert_eq!(snippet("short text", None), "short text");
    let long = "word ".repeat(100);
    let cut = snippet(&long, Some(200));
    assert!(cut.starts_with("… ") && cut.ends_with(" …"), "{cut}");
}
