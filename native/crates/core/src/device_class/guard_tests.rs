// SPDX-License-Identifier: GPL-3.0-only

//! Guard (03 S90b): no code outside `device_class.rs` keeps its own list of the built-in
//! devices' ids or kinds.
//!
//! Every `.rs` file under `native/crates` is read (test files and `#[cfg(test)]` parts left
//! out, `//` comment lines blanked). A "list" is an array `[...]`, a `matches!(...)` or a
//! line holding a pattern alternation (`"a" | "b"`). It fails when:
//! - a list names two or more of the built-in ids (Keyboard, OSC, the Logical Device, the
//!   Xbox pad), by their constant names, the `*_guid` helpers or the id text; or
//! - a `matches!` or pattern alternation names two or more kind words ("keyboard", "osc",
//!   "logical_device", "logical device", "xbox", "vjoy"), unless it also names "joystick"
//!   (the Condition action's types, which are not devices).
//!
//! Arrays of kind words are not checked: the same words name actions and search filters.

use std::fs;
use std::path::{Path, PathBuf};

/// Files allowed to hold a list, each with why it is not a second class list.
const ALLOWED: &[(&str, &str)] = &[
    ("core/src/device_class.rs", "the owner"),
    (
        "core/src/library_made.rs",
        "pairs the Logical Device and OSC with their own rows; decides no class",
    ),
    (
        "ui/src/action_editors/macro/editor.rs",
        "the macro recorder skips the program's own event sources (with the virtual buttons)",
    ),
];

/// The built-in ids, each with every name code gives it.
const ID_MARKS: &[&[&str]] = &[
    &[
        "UUID_KEYBOARD",
        "KEYBOARD_GUID",
        "6f1d2b61-d5a0-11cf-bfc7-444553540000",
    ],
    &[
        "UUID_OSC",
        "OSC_GUID",
        "OSC_DEVICE_UUID",
        "a7c3e91b-4d2f-4e18-9b06-2f8c1d5a6e70",
    ],
    &[
        "UUID_LOGICAL_DEVICE",
        "LOGICAL_GUID",
        "f0af472f-8e17-493b-a1eb-7333ee8543f2",
    ],
    &[
        "UUID_XBOX_TAB",
        "XBOX_GUID",
        "c8e4b6a1-3d92-4f17-9a50-7b2c4e8f1d60",
    ],
];

const KIND_WORDS: &[&str] = &[
    "\"keyboard\"",
    "\"osc\"",
    "\"logical_device\"",
    "\"logical device\"",
    "\"xbox\"",
    "\"vjoy\"",
];

/// The longest span read for one list.
const MAX_SPAN: usize = 600;

fn crates_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("..")
}

fn is_test_file(rel: &str) -> bool {
    let name = rel.rsplit('/').next().unwrap_or(rel);
    name == "tests.rs"
        || name.ends_with("_tests.rs")
        || name.starts_with("tests_")
        || rel.contains("/tests/")
}

fn rust_files(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            if path.file_name().is_some_and(|n| n != "target") {
                rust_files(&path, out);
            }
        } else if path.extension().is_some_and(|e| e == "rs") {
            out.push(path);
        }
    }
}

/// The program text of a file: up to its `#[cfg(test)]` part, `//` lines blanked.
fn program_text(text: &str) -> String {
    let text = text.split("#[cfg(test)]").next().unwrap_or("");
    text.lines()
        .map(|line| {
            if line.trim_start().starts_with("//") {
                ""
            } else {
                line
            }
        })
        .collect::<Vec<_>>()
        .join("\n")
}

fn is_word_char(c: char) -> bool {
    c.is_ascii_alphanumeric() || c == '_'
}

/// Whether `mark` is in `lower` as a whole word (`lower` already lower case).
fn has_word(lower: &str, mark: &str) -> bool {
    let mark = mark.to_lowercase();
    lower.match_indices(&mark).any(|(at, _)| {
        let before = lower[..at].chars().next_back();
        let after = lower[at + mark.len()..].chars().next();
        !before.is_some_and(is_word_char) && !after.is_some_and(is_word_char)
    })
}

fn id_count(span: &str) -> usize {
    let lower = span.to_lowercase();
    ID_MARKS
        .iter()
        .filter(|marks| marks.iter().any(|m| has_word(&lower, m)))
        .count()
}

fn kind_word_count(span: &str) -> usize {
    let lower = span.to_lowercase();
    if lower.contains("\"joystick\"") {
        return 0;
    }
    KIND_WORDS.iter().filter(|w| lower.contains(*w)).count()
}

/// The text from `start` (an opening bracket) to its closing one, at most [`MAX_SPAN`] bytes.
fn bracket_span(text: &str, start: usize, open: char, close: char) -> &str {
    let mut depth = 0;
    for (at, c) in text[start..].char_indices() {
        if c == open {
            depth += 1;
        } else if c == close {
            depth -= 1;
            if depth == 0 {
                return &text[start..=start + at];
            }
        }
        if at >= MAX_SPAN {
            return &text[start..start + at];
        }
    }
    &text[start..]
}

/// The lists in a file's program text that name two or more built-in devices: (line, text).
fn lists_in(text: &str) -> Vec<(usize, String)> {
    let line_of = |at: usize| text[..at].matches('\n').count() + 1;
    let mut found = Vec::new();
    for (at, _) in text.match_indices('[') {
        let span = bracket_span(text, at, '[', ']');
        if id_count(span) >= 2 {
            found.push((line_of(at), span.to_owned()));
        }
    }
    for (at, _) in text.match_indices("matches!(") {
        let open = at + "matches!".len();
        let span = bracket_span(text, open, '(', ')');
        if id_count(span) >= 2 || kind_word_count(span) >= 2 {
            found.push((line_of(at), span.to_owned()));
        }
    }
    for (index, line) in text.lines().enumerate() {
        let alternation = line.contains("\" | \"") || line.contains("\"|\"");
        if alternation && !line.contains("matches!(") && kind_word_count(line) >= 2 {
            found.push((index + 1, line.trim().to_owned()));
        }
    }
    found
}

#[test]
fn no_device_class_list_outside_the_owner() {
    let root = crates_dir();
    let mut files = Vec::new();
    rust_files(&root, &mut files);
    assert!(
        files.len() > 200,
        "found only {} files under {root:?}",
        files.len()
    );
    let mut problems = Vec::new();
    let mut allowed_seen = Vec::new();
    for path in &files {
        let rel = path
            .strip_prefix(&root)
            .unwrap_or(path)
            .to_string_lossy()
            .replace('\\', "/");
        if is_test_file(&rel) {
            continue;
        }
        let text = program_text(&fs::read_to_string(path).unwrap_or_default());
        let lists = lists_in(&text);
        if ALLOWED.iter().any(|(allowed, _)| *allowed == rel) {
            allowed_seen.push((rel, lists.len()));
            continue;
        }
        for (line, span) in lists {
            problems.push(format!("{rel}:{line}: {span}"));
        }
    }
    // No stale entry: each allowed file is there, and holds a list (the owner aside).
    for (allowed, why) in ALLOWED {
        let seen = allowed_seen.iter().find(|(rel, _)| rel == allowed);
        assert!(
            seen.is_some(),
            "{allowed} ({why}) is gone: take it off ALLOWED"
        );
        let owner = *allowed == "core/src/device_class.rs";
        assert!(
            owner || seen.is_some_and(|(_, lists)| *lists > 0),
            "{allowed} ({why}) holds no list now: take it off ALLOWED"
        );
    }
    assert!(
        problems.is_empty(),
        "a list of built-in devices outside core/src/device_class.rs (03 S90b); ask \
         device_class instead:\n{}",
        problems.join("\n")
    );
}

#[test]
fn the_matcher_finds_each_kind_of_list() {
    let caught = [
        "let a = [UUID_KEYBOARD, UUID_OSC];",
        "matches!(kind, \"keyboard\" | \"osc\" | \"logical_device\")",
        "    \"logical_device\" | \"vjoy\" => 1,",
        "let a = [keyboard_guid(), osc_guid()];",
        "[\"6f1d2b61-d5a0-11cf-bfc7-444553540000\", \"f0af472f-8e17-493b-a1eb-7333ee8543f2\"]",
    ];
    for text in caught {
        assert!(!lists_in(text).is_empty(), "{text}");
    }
    let passed = [
        "let a = [UUID_OSC, UUID_VIRTUAL];",
        "if guid == UUID_OSC { return \"osc\"; }",
        "let k = [\"vjoy\", \"xbox\", \"keyboard\", \"mouse\"];",
        "Some(\"current_input\" | \"joystick\" | \"keyboard\" | \"vjoy\" | \"logical_device\")",
        "let a = [UUID_OSC_EXTRA, UUID_KEYBOARD];",
    ];
    for text in passed {
        assert!(lists_in(text).is_empty(), "{text}");
    }
}
