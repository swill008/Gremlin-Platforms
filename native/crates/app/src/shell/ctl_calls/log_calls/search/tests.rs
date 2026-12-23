// SPDX-License-Identifier: GPL-3.0-only

//! The log search (13 S155): `since_call` without `after`. Each test fails on the old code,
//! where `log.since` needed `after`, read one file and had no `pattern`, `since`, `context` or
//! `which: "all"`; none compiles there (no `search` module, no `since_call`).

use super::super::{since_call, Markers};
use super::*;

fn temp(tag: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("gremlin-logsearch-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn args(value: Value) -> Map<String, Value> {
    value.as_object().unwrap().clone()
}

fn call(dir: &Path, value: Value) -> Result<Value, CallError> {
    since_call(&Markers::default(), dir, &args(value))
}

fn texts(answer: &Value) -> Vec<String> {
    answer["lines"]
        .as_array()
        .unwrap()
        .iter()
        .map(|l| l["text"].as_str().unwrap().to_owned())
        .collect()
}

// S155: `{which: "all", pattern}` finds a line in a rotated `.1` backup, newest first.
#[test]
fn a_search_finds_lines_in_a_backup_and_the_log_newest_first() {
    let dir = temp("backup");
    std::fs::write(
        dir.join("system.log.1"),
        "2026-12-20 10:00:00,000       INFO boom one\n2026-12-20 10:00:01,000       INFO calm\n",
    )
    .unwrap();
    std::fs::write(
        dir.join("system.log"),
        "2026-12-21 09:00:00,000       INFO boom two\n",
    )
    .unwrap();
    std::fs::write(
        dir.join("user.log"),
        "2026-12-20 12:00:00,000 script boom three\n",
    )
    .unwrap();
    let got = call(&dir, json!({"which": "all", "pattern": "boom [a-z]+"})).unwrap();
    assert_eq!(
        texts(&got),
        [
            "2026-12-21 09:00:00,000       INFO boom two",
            "2026-12-20 12:00:00,000 script boom three",
            "2026-12-20 10:00:00,000       INFO boom one",
        ]
    );
    assert_eq!(got["lines"][2]["file"], "system.log.1");
    assert_eq!(got["lines"][2]["line"], 1);
    assert_eq!(got["capped"], false);
    assert!(got.get("next").is_none());
    let searched = got["searched"].as_array().unwrap();
    assert!(searched.contains(&json!("system.log.1")) && searched.contains(&json!("user.log")));
    assert!(!searched.contains(&json!("crash.log")));
    let _ = std::fs::remove_dir_all(dir);
}

// S155: without `which` a search covers every log; `which: "system"` only that log and its
// backup; `contains` stays plain text (a dot is a dot).
#[test]
fn contains_is_plain_text_and_which_narrows_the_files() {
    let dir = temp("which");
    std::fs::write(dir.join("system.log"), "a.c here\nabc here\n").unwrap();
    std::fs::write(dir.join("user.log"), "a.c there\n").unwrap();
    let got = call(&dir, json!({"contains": "a.c"})).unwrap();
    // No times in these lines: the order is the files' (system before user).
    assert_eq!(texts(&got), ["a.c here", "a.c there"]);
    assert_eq!(got["lines"].as_array().unwrap().len(), 2);
    let got = call(&dir, json!({"which": "system", "contains": "a.c"})).unwrap();
    assert_eq!(texts(&got), ["a.c here"]);
    assert_eq!(got["searched"], json!(["system.log"]));
    let _ = std::fs::remove_dir_all(dir);
}

// S155: `since` keeps lines from that time on; a trace line takes its date from the date line
// before it; a continuation line takes the time of the line before it.
#[test]
fn since_keeps_lines_from_a_time_on_in_both_log_formats() {
    let dir = temp("since");
    std::fs::write(
        dir.join("trace.log"),
        "--- 2026-12-20 ---\n08:00:00.100  -  Event  early hit\n--- 2026-12-21 ---\n\
         07:00:00.000  -  Event  late hit\n",
    )
    .unwrap();
    std::fs::write(
        dir.join("system.log"),
        "2026-12-20 23:59:59,000      ERROR old hit\n2026-12-21 06:30:00,000      ERROR new hit\n\
         hit continued\n",
    )
    .unwrap();
    let got = call(&dir, json!({"pattern": "hit", "since": "2026-12-21 06:00"})).unwrap();
    assert_eq!(
        texts(&got),
        [
            "07:00:00.000  -  Event  late hit",
            "hit continued",
            "2026-12-21 06:30:00,000      ERROR new hit"
        ]
    );
    let got = call(
        &dir,
        json!({"pattern": "hit", "since": "2026-12-21T07:00:00"}),
    )
    .unwrap();
    assert_eq!(texts(&got), ["07:00:00.000  -  Event  late hit"]);
    let _ = std::fs::remove_dir_all(dir);
}

// S155: `context` gives that many lines around each find, none when 0.
#[test]
fn context_gives_the_lines_around_each_find() {
    let dir = temp("context");
    std::fs::write(dir.join("system.log"), "l1\nl2\nHIT\nl4\nl5\nl6\n").unwrap();
    let got = call(
        &dir,
        json!({"which": "system", "pattern": "HIT", "context": 2}),
    )
    .unwrap();
    assert_eq!(got["lines"][0]["line"], 3);
    assert_eq!(got["lines"][0]["before"], json!(["l1", "l2"]));
    assert_eq!(got["lines"][0]["after"], json!(["l4", "l5"]));
    let got = call(&dir, json!({"which": "system", "pattern": "HIT"})).unwrap();
    assert!(got["lines"][0].get("before").is_none());
    let got = call(
        &dir,
        json!({"which": "system", "pattern": "l1", "context": 3}),
    )
    .unwrap();
    assert_eq!(got["lines"][0]["before"], json!([]));
    let _ = std::fs::remove_dir_all(dir);
}

// S155: a bad pattern, time or context is `bad_args`.
#[test]
fn bad_arguments_are_refused_as_bad_args() {
    let dir = temp("bad");
    for bad in [
        json!({"pattern": "(unclosed"}),
        json!({"since": "yesterday"}),
        json!({"since": "2026-13-01"}),
        json!({"context": 11}),
        json!({"which": "elsewhere"}),
    ] {
        let err = call(&dir, bad.clone()).unwrap_err();
        assert_eq!(err.code, Code::BadArgs, "{bad}: {}", err.text);
    }
    // `all` is for the search only; with `after` the marker mode reads one log.
    let err = call(&dir, json!({"after": 0, "which": "all"})).unwrap_err();
    assert_eq!(err.code, Code::BadArgs);
    let _ = std::fs::remove_dir_all(dir);
}

// S155: with `after` nothing changes: oldest first from the marker, with `next`.
#[test]
fn with_after_the_answer_is_today_s() {
    let dir = temp("after");
    std::fs::write(dir.join("system.log"), "one\ntwo\nthree\n").unwrap();
    let got = call(&dir, json!({"after": 4})).unwrap();
    assert_eq!(got["lines"], json!(["two", "three"]));
    assert_eq!(got["next"], 14);
    assert_eq!(got["rotated"], false);
    let _ = std::fs::remove_dir_all(dir);
}

// S155 / setting 29: at most 500 lines, newest first; `capped` says more were found.
#[test]
fn a_search_gives_at_most_500_lines_and_says_capped() {
    let dir = temp("cap");
    let body: String = (1..=600).map(|n| format!("hit {n}\n")).collect();
    std::fs::write(dir.join("system.log"), body).unwrap();
    let got = call(&dir, json!({"which": "system", "pattern": "hit"})).unwrap();
    let lines = got["lines"].as_array().unwrap();
    assert_eq!(lines.len(), LINES_MAX);
    assert_eq!(lines[0]["text"], "hit 600");
    assert_eq!(lines[0]["line"], 600);
    assert_eq!(got["capped"], true);
    let _ = std::fs::remove_dir_all(dir);
}

// S155 / setting 29: only the last 4 MB of a file is read; the line number is null
// because the start was cut (counting it would read the whole file).
#[test]
fn a_search_reads_the_last_4_mb_of_a_file_and_gives_no_line_number() {
    let dir = temp("read-max");
    let filler = format!("{}\n", "x".repeat(99));
    let count = (READ_MAX as usize / filler.len()) + 1000;
    let mut body = String::from("needle first\n");
    body.push_str(&filler.repeat(count));
    body.push_str("needle last\n");
    std::fs::write(dir.join("system.log"), &body).unwrap();
    let got = call(&dir, json!({"which": "system", "pattern": "needle"})).unwrap();
    assert_eq!(texts(&got), ["needle last"]);
    assert_eq!(got["lines"][0]["line"], Value::Null);
    assert_eq!(got["capped"], true);
    let _ = std::fs::remove_dir_all(dir);
}

// 01 S249: with more older copies kept, a search reads every copy on disk (`.2` and up), not
// only `.1`. Fails on the old code, which searched `<name>.1` only (the find in
// `system.log.2` was missed and `.2` was not in `searched`).
#[test]
fn a_search_reads_every_older_copy() {
    let dir = temp("copies");
    for (name, line) in [
        (
            "system.log.2",
            "2026-12-19 10:00:00,000       INFO boom oldest",
        ),
        (
            "system.log.1",
            "2026-12-20 10:00:00,000       INFO boom older",
        ),
        ("system.log", "2026-12-21 10:00:00,000       INFO boom now"),
    ] {
        std::fs::write(dir.join(name), format!("{line}\n")).unwrap();
    }
    for which in ["all", "system"] {
        let got = call(&dir, json!({"which": which, "pattern": "boom"})).unwrap();
        assert_eq!(
            texts(&got),
            [
                "2026-12-21 10:00:00,000       INFO boom now",
                "2026-12-20 10:00:00,000       INFO boom older",
                "2026-12-19 10:00:00,000       INFO boom oldest",
            ],
            "{which}"
        );
        assert_eq!(got["lines"][2]["file"], "system.log.2", "{which}");
        assert!(got["searched"]
            .as_array()
            .unwrap()
            .contains(&json!("system.log.2")));
    }
    let _ = std::fs::remove_dir_all(dir);
}
