// SPDX-License-Identifier: GPL-3.0-only

//! Plugins QML guards (15 S8, S11): the program's one "?" and the pieces a plugin's window may
//! import. They read the QML files only; no Qt and no program start.
//!
//! * `HelpMark.qml` is the only file that draws a "?" (the one-shared-piece rule, as
//!   D-01-SHARED-PIECES); `SectionHeading` shows it for its `help` text.
//! * `theme/Gremlin/Shared/qmldir` names exactly the shared pieces of the build contract, each
//!   file exists, and none of them reaches the program's own context objects (`backend`,
//!   `uiState`, `signal`, ...), which a plugin's window does not have.

use std::fs;
use std::path::{Path, PathBuf};

fn repo() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..")
}

fn qml_files(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            qml_files(&path, out);
        } else if path.extension().is_some_and(|e| e == "qml") {
            out.push(path);
        }
    }
}

/// The lines of a QML file that are code (no `//` comment lines).
fn code_lines(path: &Path) -> Vec<String> {
    fs::read_to_string(path)
        .unwrap_or_default()
        .lines()
        .filter(|l| !l.trim_start().starts_with("//"))
        .map(str::to_owned)
        .collect()
}

#[test]
fn help_mark_is_the_only_question_mark() {
    let root = repo();
    let mut files = Vec::new();
    for dir in ["qml", "theme", "plugins"] {
        qml_files(&root.join(dir), &mut files);
    }
    assert!(files.len() > 50, "found only {} QML files", files.len());
    let mut found = Vec::new();
    for file in &files {
        let name = file.file_name().and_then(|n| n.to_str()).unwrap_or("");
        for line in code_lines(file) {
            let draws_mark = ["\"?\"", "'?'", "\"\\uFF1F\"", "\"\\u003F\""]
                .iter()
                .any(|lit| line.contains(lit));
            if draws_mark && name != "HelpMark.qml" {
                found.push(format!("{}: {}", file.display(), line.trim()));
            }
        }
    }
    assert!(
        found.is_empty(),
        "a \"?\" is drawn outside HelpMark.qml (use HelpMark): {found:#?}"
    );
    let mark = code_lines(&root.join("qml/HelpMark.qml"));
    assert!(
        mark.iter().any(|l| l.contains("text: \"?\"")),
        "HelpMark.qml draws no \"?\""
    );
    assert!(
        mark.iter().any(|l| l.contains("ToolTip {")),
        "HelpMark.qml must show its words in the program's one ToolTip"
    );
    assert!(
        mark.iter().any(|l| l.contains("activeFocusOnTab: true")),
        "HelpMark.qml must be reachable by keyboard"
    );
    let heading = code_lines(&root.join("qml/SectionHeading.qml")).join("\n");
    assert!(
        heading.contains("property string help") && heading.contains("HelpMark {"),
        "SectionHeading must show a HelpMark for its help text"
    );
}

const SHARED: [&str; 14] = [
    "SectionHeading",
    "StatePill",
    "DangerButton",
    "LibraryCard",
    "LibraryButtons",
    "LibraryWarnings",
    "EmptyState",
    "IconButton",
    "JGText",
    "PointerTip",
    "HelpMark",
    "FoldingList",
    "EscapeCloses",
    "ToolWindowMemory",
];

/// The program's own context objects, which a plugin's window does not have.
const PROGRAM_OBJECTS: [&str; 6] = [
    "backend",
    "uiState",
    "signal",
    "windowTrace",
    "memoryRelease",
    "devicePhotoMaker",
];

fn is_ident(c: char) -> bool {
    c.is_alphanumeric() || c == '_' || c == '.'
}

/// Whether a code line uses a program context object (`backend.x`, `uiState`, `signal.x`).
/// A declaration such as `signal toggled()` or a type name such as `Gremlin.Backend` is not one.
fn uses_program_object(line: &str) -> Option<&'static str> {
    for name in PROGRAM_OBJECTS {
        let mut from = 0;
        while let Some(at) = line[from..].find(name) {
            let start = from + at;
            let end = start + name.len();
            from = end;
            let before = line[..start].chars().next_back();
            let after = line[end..].chars().next();
            if before.is_some_and(is_ident)
                || after.is_some_and(|c| c.is_alphanumeric() || c == '_')
            {
                continue;
            }
            if name == "signal" && after != Some('.') {
                continue;
            }
            return Some(name);
        }
    }
    None
}

#[test]
fn shared_module_lists_the_contract_pieces_and_they_stand_alone() {
    let root = repo();
    let dir = root.join("theme/Gremlin/Shared");
    let qmldir = fs::read_to_string(dir.join("qmldir")).unwrap_or_default();
    assert!(
        qmldir.lines().any(|l| l.trim() == "module Gremlin.Shared"),
        "theme/Gremlin/Shared/qmldir is missing or has no `module Gremlin.Shared`"
    );
    let mut listed = Vec::new();
    for line in qmldir.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') || line.starts_with("module ") {
            continue;
        }
        let parts: Vec<&str> = line.split_whitespace().collect();
        assert_eq!(
            parts.len(),
            3,
            "qmldir line `{line}` is not `Type 1.0 path`"
        );
        let file = dir.join(parts[2]);
        assert!(file.is_file(), "{} does not exist", file.display());
        assert!(
            Path::new(parts[2]).file_stem().and_then(|s| s.to_str()) == Some(parts[0]),
            "{line}: the type name is not the file's name"
        );
        for used in code_lines(&file) {
            assert!(
                uses_program_object(&used).is_none(),
                "{} uses the program's {}: a plugin's window doesn't have it ({})",
                file.display(),
                uses_program_object(&used).unwrap_or(""),
                used.trim()
            );
        }
        listed.push(parts[0].to_owned());
    }
    listed.sort();
    let mut want: Vec<String> = SHARED.iter().map(|s| (*s).to_owned()).collect();
    want.sort();
    assert_eq!(
        listed, want,
        "the shared pieces are not the contract's list"
    );
}

#[test]
fn program_object_check_sees_what_it_should() {
    assert_eq!(uses_program_object("x: backend.uiScale"), Some("backend"));
    assert_eq!(uses_program_object("if (uiState) a()"), Some("uiState"));
    assert_eq!(uses_program_object("onX: signal.foo()"), Some("signal"));
    assert_eq!(uses_program_object("signal toggled()"), None);
    assert_eq!(uses_program_object("import Gremlin.Backend"), None);
    assert_eq!(uses_program_object("property var mybackend"), None);
}
