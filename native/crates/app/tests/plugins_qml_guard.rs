// SPDX-License-Identifier: GPL-3.0-only

//! Plugins QML guards (15 S8, S11): the program's one "?" and the pieces a plugin's window may
//! import. They read the QML files only; no Qt and no program start.
//!
//! * `HelpMark.qml` is the only file that draws a "?" (the one-shared-piece rule, as
//!   D-01-SHARED-PIECES); `SectionHeading` shows it for its `help` text.
//! * The Elite plugin's own QML pieces (`plugins/elite-dangerous/ui/`) import only the modules a
//!   plugin's window may use and never reach the program's context objects.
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
                .any(|lit| {
                    // Only a "?" given to a property (`text: "?"`) is a drawn glyph. One joined
                    // on with `+` ends a sentence ("Delete group " + name + "?"), and one in
                    // a call (`url.split("?")`) is code.
                    line.match_indices(lit)
                        .any(|(at, _)| line[..at].trim_end().ends_with(':'))
                });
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

const SHARED: [&str; 15] = [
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
    // A plugin's file chooser (gripe list 2 item 13): the program's own, with its folder memory.
    "FilePicker",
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

/// The pieces of the Elite plugin's window that are their own files (15 G8, U7, S23', S25).
const ELITE_PIECES: [&str; 30] = [
    "HardwareSection",
    "CompareView",
    "MissingDevices",
    "SnapshotList",
    "ConflictsView",
    "PressPopup",
    "InUseBox",
    "KeybindsProperties",
    "KeybindsMenu",
    "CommandMenu",
    "ListWheel",
    // The window split by area (to-do 224): Main.qml lays these out and keeps the state.
    "Banners",
    "KeybindsBar",
    "TabRow",
    "CompareBar",
    "CommandList",
    "MapPanel",
    "FolderRows",
    "ChangedInElite",
    "MovePopup",
    "FindUsesPopup",
    "WindowActions",
    // The window's code by job, QtObject parts declared in Main.qml (`_replies`, `_reload`, ...):
    // they reach the window's names through its context.
    "ReplyHandler",
    "ReadAndReload",
    "KeybindsLogic",
    "HardwareLogic",
    "ConflictsLogic",
    "FilesLogic",
    "CommandRows",
    "CommandActions",
];

/// The modules a plugin's window may import (study S-MENU: Gremlin.Menus works in a plugin window).
const PLUGIN_IMPORTS: [&str; 5] = [
    "QtQuick",
    "QtQuick.Controls",
    "QtQuick.Layouts",
    "Gremlin.Shared",
    "Gremlin.Menus",
];

#[test]
fn elite_pieces_import_only_what_a_plugin_window_may_and_stand_alone() {
    let dir = repo().join("plugins/elite-dangerous/ui");
    for name in ELITE_PIECES {
        let file = dir.join(format!("{name}.qml"));
        assert!(file.is_file(), "{} does not exist", file.display());
        let mut has_root = false;
        for line in code_lines(&file) {
            let t = line.trim();
            if let Some(module) = t.strip_prefix("import ") {
                let module = module.split_whitespace().next().unwrap_or("");
                assert!(
                    PLUGIN_IMPORTS.contains(&module) || module == "Gremlin.Style",
                    "{name}.qml imports {module}, which a plugin's window may not use"
                );
            }
            assert!(
                uses_program_object(&line).is_none(),
                "{name}.qml uses the program's {}: a plugin's window doesn't have it ({t})",
                uses_program_object(&line).unwrap_or("")
            );
            if t.ends_with('{') && !t.starts_with("import") && !has_root {
                has_root = true;
                assert!(
                    t.split_whitespace().next() != Some(name),
                    "{name}.qml is its own type"
                );
            }
        }
        assert!(has_root, "{name}.qml has no root item");
    }
}

#[test]
fn elite_window_files_never_use_program_objects() {
    let dir = repo().join("plugins/elite-dangerous/ui");
    let mut files = Vec::new();
    qml_files(&dir, &mut files);
    assert!(
        files.len() >= ELITE_PIECES.len(),
        "the plugin's QML files are missing"
    );
    for file in files {
        for line in code_lines(&file) {
            assert!(
                uses_program_object(&line).is_none(),
                "{} uses the program's {} ({})",
                file.display(),
                uses_program_object(&line).unwrap_or(""),
                line.trim()
            );
        }
    }
}

#[test]
fn press_popup_closes_on_escape_and_menu_uses_the_shared_one() {
    let dir = repo().join("plugins/elite-dangerous/ui");
    let popup = code_lines(&dir.join("PressPopup.qml")).join("\n");
    assert!(
        popup.contains("closePolicy: Popup.CloseOnEscape") && popup.contains("modal: true"),
        "PressPopup must be modal and close on Esc"
    );
    assert!(
        popup.contains("signal cancelled()") && popup.contains("Esc to cancel"),
        "PressPopup must say Esc to cancel and emit cancelled()"
    );
    let menu = code_lines(&dir.join("CommandMenu.qml")).join("\n");
    assert!(
        menu.contains("ContextMenu {") && menu.contains("import Gremlin.Menus"),
        "CommandMenu must be the program's shared ContextMenu"
    );
    for row in [
        "Map to Control",
        "Find uses",
        "Go to Binding",
        "Remove Binding",
        "Copy Name",
        "Copy Key",
        "Rebind in Elite",
        "Undo",
        "Open All",
        "Close All",
        "Close Other Groups",
    ] {
        assert!(menu.contains(row), "CommandMenu has no {row} row");
    }
}

#[test]
fn plugins_window_has_settings_button_and_one_action_list() {
    let win = code_lines(&repo().join("qml/WindowPlugins.qml")).join("\n");
    assert!(
        win.contains("id: \"open\", text: \"Settings\""),
        "the Plugins window's button must say Settings (id stays open)"
    );
    assert!(
        win.contains("function _actions(info)")
            && win.contains("_win._actions(_win.picked)")
            && win.contains("_win._actions(i)"),
        "the buttons and the right-click menu must both read _actions(info)"
    );
    assert!(
        win.contains("Open Plugin's Folder") && win.contains("plugins.openFolder("),
        "the plugin menu must have Open Plugin's Folder"
    );
    assert!(
        !win.contains("LibraryCard {"),
        "the plugin details are one text box a section, not a bordered row a line"
    );
}
