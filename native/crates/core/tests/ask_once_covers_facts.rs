// SPDX-License-Identifier: GPL-3.0-only

//! WINDOW-SPEED (2026-12-21): `usages::AskOnce` is the one owner of a build's answers, so it
//! answers every question of `health::Facts` and `usages::UsageFacts` once. A question added to
//! either trait without an override in `usages/ask_once.rs` would be asked of the program
//! afresh each time a build asks it (as `plugged`, `file_accessible` and `device_ids` were,
//! about 15,700 driver calls for one vJoy Viewer open). A source scan, like the other guards.

#![allow(clippy::unwrap_used, clippy::expect_used, reason = "test code")]

use std::path::Path;

fn source(relative: &str) -> String {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("src")
        .join(relative);
    std::fs::read_to_string(&path)
        .unwrap_or_else(|e| panic!("{}: {e}", path.display()))
        .replace("\r\n", "\n")
}

/// The block that starts at `head` and ends at the first line that is `}` alone.
fn block<'a>(text: &'a str, head: &str) -> &'a str {
    let start = text
        .find(head)
        .unwrap_or_else(|| panic!("no '{head}': the scan is out of date"));
    let rest = &text[start..];
    let end = rest
        .find("\n}\n")
        .unwrap_or_else(|| panic!("'{head}' has no end"));
    &rest[..end]
}

/// The names of the `fn`s a block declares (one per line that starts with `fn`).
fn fn_names(block: &str) -> Vec<String> {
    block
        .lines()
        .filter_map(|line| line.trim_start().strip_prefix("fn "))
        .filter_map(|rest| rest.split(['(', '<']).next())
        .map(|name| name.trim().to_owned())
        .filter(|name| !name.is_empty())
        .collect()
}

fn check(trait_file: &str, trait_head: &str, impl_head: &str) -> usize {
    let questions = fn_names(block(&source(trait_file), trait_head));
    assert!(
        questions.len() > 1,
        "{trait_head} lists no questions: the scan is broken"
    );
    let answered = fn_names(block(&source("usages/ask_once.rs"), impl_head));
    for question in &questions {
        assert!(
            answered.contains(question),
            "{trait_file}: `{question}` has no override in usages/ask_once.rs ({impl_head}); \
             a build would ask the program afresh for each `{question}`"
        );
    }
    questions.len()
}

/// Every question has an override. On the old code the names were all there (the three gaps
/// were pass-throughs, which the next test catches); this one fails on any question added to
/// either trait from now on without an override.
#[test]
fn ask_once_answers_every_facts_question() {
    let facts = check(
        "health.rs",
        "pub trait Facts {",
        "impl Facts for AskOnce<'_> {",
    );
    let usage = check(
        "usages.rs",
        "pub trait UsageFacts: Facts {",
        "impl UsageFacts for AskOnce<'_> {",
    );
    assert!(facts >= 15 && usage >= 3, "{facts} and {usage} questions");
}

/// Each override in `usages/ask_once.rs` keeps its answer (goes through `once`), except the
/// snapshot hand-over. Fails on the old code: `plugged`, `file_accessible` and `device_ids`
/// passed the question straight through (`self.facts.plugged(..)` with no `once`).
#[test]
fn every_ask_once_answer_is_kept_for_the_build() {
    let text = source("usages/ask_once.rs");
    for head in [
        "impl Facts for AskOnce<'_> {",
        "impl UsageFacts for AskOnce<'_> {",
    ] {
        let body = block(&text, head);
        for part in body.split("\n    fn ").skip(1) {
            let name = part.split(['(', '<']).next().unwrap_or_default();
            if name == "snapshot_for_build" {
                continue;
            }
            assert!(
                part.contains("once(&self."),
                "AskOnce::{name} passes the question through without keeping its answer"
            );
        }
    }
}
