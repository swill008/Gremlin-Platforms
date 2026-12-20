// SPDX-License-Identifier: GPL-3.0-only

//! Action guard (13 S120, S127, to-do 214): no control without an action. It reads the sources
//! only: no Qt, no program start.
//!
//! * `every_acting_control_has_an_action_or_a_reason`: in `qml/`, `action_plugins/`,
//!   `plugins/*/ui/` and `theme/Gremlin/` every Button, menu item, link (a `MouseArea` or
//!   `TapHandler` with a click handler) and check box / switch sets `actionId` (a menu item may
//!   set `command`) or `noAction: "<reason>"` (three words or more), directly in its own block.
//!   The root element of a component's own file is its definition, not a use, and is skipped.
//!   Value controls (fields, combo boxes, spin boxes, sliders, tab bars) are not checked.
//! * `every_literal_action_id_follows_the_pattern`: `<window>.<verb>[.<object>]`, lower
//!   camelCase parts.
//! * `the_pinned_list_matches_the_declared_ids`: `tests/data/action_ids.txt` lists every id.
//!
//! List the ids found: `cargo test -p gremlin_app --test action_guard print_action_ids --
//! --ignored --nocapture`; rewrite the pinned list: `... write_action_ids -- --ignored`.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::print_stdout,
    reason = "test code"
)]

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

/// Element types whose use is an acting control (S127).
const COUNTED: &[&str] = &[
    "Button",
    "ToolButton",
    "RoundButton",
    "TabButton",
    "IconButton",
    "DangerButton",
    "JGToolButton",
    "ConfigSectionButton",
    "TesterButton",
    "RecordButton",
    "CheckBox",
    "Switch",
    "RadioButton",
    "CompactSwitch",
    "IconCheckBox",
    "TesterSwitch",
    "MenuItem",
    "ThemedMenuItem",
    "DropdownRow",
    "Action",
];
/// Types that act only when they have a click handler (a link).
const LINKS: &[&str] = &["MouseArea", "TapHandler"];
const HANDLERS: &[&str] = &[
    "onClicked",
    "onTapped",
    "onPressed",
    "onDoubleClicked",
    "onReleased",
];
const PINNED: &str = "tests/data/action_ids.txt";
const REGENERATE: &str = "cargo test -p gremlin_app --test action_guard write_action_ids -- \
                          --ignored";

fn repo() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..")
}

// ---- The scanner ----------------------------------------------------------------------------

/// The text with comments blanked (newlines kept, so line numbers hold). Strings are kept.
fn mask_comments(text: &str) -> String {
    let b = text.as_bytes();
    let mut out = b.to_vec();
    let mut i = 0;
    while i < b.len() {
        match b[i] {
            q @ (b'"' | b'\'' | b'`') => {
                i += 1;
                while i < b.len() && b[i] != q {
                    if b[i] == b'\\' {
                        i += 1;
                    } else if b[i] == b'\n' && q != b'`' {
                        break;
                    }
                    i += 1;
                }
                i += 1;
            }
            b'/' if b.get(i + 1) == Some(&b'/') => {
                while i < b.len() && b[i] != b'\n' {
                    out[i] = b' ';
                    i += 1;
                }
            }
            b'/' if b.get(i + 1) == Some(&b'*') => {
                let end = text[i + 2..].find("*/").map_or(b.len(), |p| i + 2 + p + 2);
                for byte in &mut out[i..end.min(b.len())] {
                    if *byte != b'\n' {
                        *byte = b' ';
                    }
                }
                i = end;
            }
            _ => i += 1,
        }
    }
    String::from_utf8(out).unwrap_or_else(|_| text.to_owned())
}

/// The end of the string literal that starts at `i` (index after the closing quote).
fn string_end(b: &[u8], i: usize) -> usize {
    let q = b[i];
    let mut j = i + 1;
    while j < b.len() && b[j] != q {
        if b[j] == b'\\' {
            j += 1;
        } else if b[j] == b'\n' && q != b'`' {
            return j;
        }
        j += 1;
    }
    (j + 1).min(b.len())
}

/// Index of the `}` that closes the `{` at `open`, or `None`.
fn match_brace(b: &[u8], open: usize) -> Option<usize> {
    let mut depth = 0usize;
    let mut i = open;
    while i < b.len() {
        match b[i] {
            b'"' | b'\'' | b'`' => {
                i = string_end(b, i);
                continue;
            }
            b'{' => depth += 1,
            b'}' => {
                depth -= 1;
                if depth == 0 {
                    return Some(i);
                }
            }
            _ => {}
        }
        i += 1;
    }
    None
}

struct Element {
    /// The type's last name segment (`Controls.Button` is `Button`).
    kind: String,
    start: usize,
    open: usize,
    /// Brace depth the element starts at (0 = the file's root element).
    depth: usize,
    /// `component Name: Type {`: an inline component's definition (its uses are checked).
    component: Option<String>,
}

/// The inline component name before `start` (`component Name: ` on the same line), if any.
fn component_name(masked: &str, start: usize) -> Option<String> {
    let line = masked[..start].rsplit('\n').next().unwrap_or("");
    let rest = line.trim_end().strip_suffix(':')?.trim_end();
    let mut words = rest.split_whitespace().rev();
    let name = words.next()?;
    (words.next() == Some("component")).then(|| name.to_owned())
}

/// Every `Name {` in the masked text (strings skipped).
fn elements(masked: &str) -> Vec<Element> {
    let b = masked.as_bytes();
    let mut out = Vec::new();
    let mut depth = 0usize;
    let mut i = 0;
    while i < b.len() {
        let c = b[i];
        if matches!(c, b'"' | b'\'' | b'`') {
            i = string_end(b, i);
        } else if c == b'{' {
            depth += 1;
            i += 1;
        } else if c == b'}' {
            depth = depth.saturating_sub(1);
            i += 1;
        } else if c.is_ascii_alphabetic() || c == b'_' {
            let start = i;
            while i < b.len() && (b[i].is_ascii_alphanumeric() || b[i] == b'_' || b[i] == b'.') {
                i += 1;
            }
            let mut j = i;
            while j < b.len() && b[j].is_ascii_whitespace() {
                j += 1;
            }
            if b.get(j) == Some(&b'{') {
                let name = &masked[start..i];
                let kind = name.rsplit('.').next().unwrap_or(name);
                if kind.chars().next().is_some_and(|c| c.is_ascii_uppercase()) {
                    out.push(Element {
                        kind: kind.to_owned(),
                        start,
                        open: j,
                        depth,
                        component: component_name(masked, start),
                    });
                }
            }
        } else {
            i += 1;
        }
    }
    out
}

/// The block's own text: nested `{ ... }` replaced by `{}`, strings kept.
fn own_text(masked: &str, open: usize, close: usize) -> String {
    let b = masked.as_bytes();
    let mut out = String::new();
    let mut i = open + 1;
    while i < close {
        match b[i] {
            b'"' | b'\'' | b'`' => {
                let end = string_end(b, i).min(close);
                out.push_str(&masked[i..end]);
                i = end;
            }
            b'{' => {
                out.push_str("{}");
                i = match_brace(b, i).map_or(close, |e| e + 1);
            }
            _ => {
                let ch = masked[i..].chars().next().unwrap_or(' ');
                out.push(ch);
                i += ch.len_utf8();
            }
        }
    }
    out
}

#[derive(Debug, PartialEq)]
enum Value {
    /// A string literal alone.
    Literal(String),
    /// Any other expression (a binding).
    Binding,
}

/// The value of property `key` set in `own` (an assignment, not a `property` declaration).
fn property(own: &str, key: &str) -> Option<Value> {
    property_in(own, key, false)
}

/// As `property`; with `declared`, a `property string <key>: <value>` declaration with a
/// value counts too (a mouse area or tap handler has no such property of its own, so it
/// declares it inline, CONTRACT section 1).
fn property_in(own: &str, key: &str, declared: bool) -> Option<Value> {
    let mut from = 0;
    while let Some(p) = own[from..].find(key) {
        let at = from + p;
        from = at + key.len();
        let before = own[..at].chars().next_back();
        let after = own[from..].trim_start();
        let word_edge = !before.is_some_and(|c| c.is_alphanumeric() || c == '_' || c == '.')
            && after.starts_with(':');
        if !word_edge {
            continue;
        }
        let prefix = own[..at].trim_end();
        let last_two: Vec<&str> = prefix.split_whitespace().rev().take(2).collect();
        if last_two.len() == 2
            && last_two[1] == "property"
            && !(declared && last_two[0] == "string")
        {
            continue; // `property string actionId: ""` declares it
        }
        if prefix.ends_with("property") {
            continue;
        }
        let value = after[1..].trim_start();
        if value.starts_with('"') {
            let end = string_end(value.as_bytes(), 0);
            let closed = end >= 2 && value.as_bytes()[end - 1] == b'"';
            let tail = value[end.min(value.len())..]
                .lines()
                .next()
                .unwrap_or("")
                .trim();
            // a literal followed by more on its line (`"a." + b`) is a binding
            if closed && (tail.is_empty() || tail.starts_with(';')) {
                return Some(Value::Literal(value[1..end - 1].to_owned()));
            }
        }
        return Some(Value::Binding);
    }
    None
}

#[derive(Debug, PartialEq)]
struct Finding {
    line: usize,
    kind: String,
    why: String,
}

#[derive(Default)]
struct Scan {
    findings: Vec<Finding>,
    /// Literal `actionId` / `command` values of counted elements (and any element with one).
    ids: Vec<(usize, String)>,
}

fn words(reason: &str) -> usize {
    reason.split_whitespace().count()
}

fn line_of(text: &str, at: usize) -> usize {
    text[..at].bytes().filter(|&b| b == b'\n').count() + 1
}

/// Scans one QML file's text.
fn scan_qml(text: &str) -> Scan {
    let masked = mask_comments(text);
    let mut scan = Scan::default();
    let all = elements(&masked);
    // `component Toggle: Button { ... }`: a use of Toggle is a counted control too; when the
    // definition itself sets `actionId` / `command` / `noAction`, every use has it.
    let mut local: Vec<String> = Vec::new();
    let mut local_done: Vec<String> = Vec::new();
    for e in all.iter().filter(|e| COUNTED.contains(&e.kind.as_str())) {
        let Some(name) = e.component.clone() else {
            continue;
        };
        let Some(close) = match_brace(masked.as_bytes(), e.open) else {
            continue;
        };
        let own = own_text(&masked, e.open, close);
        let set = matches!(property(&own, "actionId"), Some(Value::Binding))
            || matches!(property(&own, "actionId"), Some(Value::Literal(ref id)) if !id.trim().is_empty())
            || property(&own, "command").is_some()
            || matches!(property(&own, "noAction"), Some(Value::Literal(ref r)) if words(r) >= 3);
        if set {
            local_done.push(name.clone());
        }
        local.push(name);
    }
    for el in all {
        let counted = COUNTED.contains(&el.kind.as_str()) || local.contains(&el.kind);
        let link = LINKS.contains(&el.kind.as_str());
        let Some(close) = match_brace(masked.as_bytes(), el.open) else {
            continue;
        };
        let own = own_text(&masked, el.open, close);
        let action = property_in(&own, "actionId", link).or_else(|| property(&own, "command"));
        if let Some(Value::Literal(id)) = &action {
            scan.ids.push((line_of(text, el.start), id.clone()));
        }
        // A file's root element defines the control, and so does an inline component of a
        // counted type (its uses are checked); an inline mouse area's own handler acts, so it
        // is checked where it is defined.
        if el.depth == 0 || (counted && el.component.is_some()) || !(counted || link) {
            continue;
        }
        if link && !HANDLERS.iter().any(|h| property(&own, h).is_some()) {
            continue; // a mouse area that only hovers or tracks does not act
        }
        if local_done.contains(&el.kind)
            && property(&own, "actionId").is_none()
            && property(&own, "noAction").is_none()
        {
            continue; // its inline component's definition names the action
        }
        let finding = |why: &str| Finding {
            line: line_of(text, el.start),
            kind: el.kind.clone(),
            why: why.to_owned(),
        };
        match (&action, property_in(&own, "noAction", link)) {
            (Some(Value::Literal(id)), _) if id.trim().is_empty() => {
                scan.findings.push(finding("empty actionId"));
            }
            (Some(_), _) => {}
            (None, Some(Value::Literal(reason))) if words(&reason) >= 3 => {}
            (None, Some(Value::Literal(_))) => {
                scan.findings
                    .push(finding("noAction reason is under three words"));
            }
            (None, Some(Value::Binding)) => {}
            (None, None) => scan.findings.push(finding("no actionId and no noAction")),
        }
    }
    scan
}

/// Right-click menu rows built by `qml/rig_menu.js`'s own helpers (13 S127): the lines of
/// `_act / _tog / _pick / _num / _named(...)` calls whose arguments name no action id (a
/// `"deviceMap.` literal, `actionId`, `noAction` or the `_SET` / `_SETDRAW` constants).
/// `_cmdAct` / `_cmdTog` take the command id as their first argument and are always tagged.
fn rig_menu_rows_without_action(text: &str) -> Vec<usize> {
    let masked = mask_comments(text);
    let b = masked.as_bytes();
    let mut out = Vec::new();
    for helper in ["_act", "_tog", "_pick", "_num", "_named"] {
        let needle = format!("{helper}(");
        let mut from = 0;
        while let Some(p) = masked[from..].find(&needle) {
            let at = from + p;
            from = at + needle.len();
            let before = masked[..at].chars().next_back();
            if before.is_some_and(|c| c.is_alphanumeric() || c == '_' || c == '.') {
                continue; // part of a longer name
            }
            if masked[..at].trim_end().ends_with("function") {
                continue; // the definition
            }
            let mut depth = 1usize;
            let mut i = from;
            let mut all = String::new();
            while i < b.len() && depth > 0 {
                let c = b[i];
                if matches!(c, b'"' | b'\'' | b'`') {
                    let end = string_end(b, i);
                    all.push_str(&masked[i..end]);
                    i = end;
                    continue;
                }
                match c {
                    b'(' | b'{' | b'[' => depth += 1,
                    b')' | b'}' | b']' => depth -= 1,
                    _ => {}
                }
                if depth > 0 {
                    all.push(c as char);
                }
                i += 1;
            }
            if !(all.contains("\"deviceMap.")
                || all.contains("actionId")
                || all.contains("noAction")
                || all.contains("_SET"))
            {
                out.push(line_of(text, at));
            }
        }
    }
    out.sort_unstable();
    out
}

/// Right-click menu rows built in code (13 S127; MenuModel, `theme/Gremlin/Menus/menu_model.js`):
/// the lines of `MenuModel.action / toggle / pick / number / entry(...)` calls (also through
/// `_M()` or `M`) whose arguments name no `actionId` and no `noAction`. A call whose last
/// argument is a bare name (a helper forwarding its caller's options) is not checked here.
fn menu_rows_without_action(text: &str) -> Vec<usize> {
    let masked = mask_comments(text);
    let b = masked.as_bytes();
    let mut out = Vec::new();
    for verb in ["action", "toggle", "pick", "number", "entry"] {
        let needle = format!(".{verb}(");
        let mut from = 0;
        while let Some(p) = masked[from..].find(&needle) {
            let at = from + p;
            from = at + needle.len();
            let head = masked[..at].trim_end();
            let ok_host = head.ends_with("MenuModel")
                || head.ends_with("_M()")
                || (head.ends_with('M')
                    && !head[..head.len() - 1]
                        .chars()
                        .next_back()
                        .is_some_and(|c| c.is_alphanumeric() || c == '_' || c == '.'));
            if !ok_host {
                continue;
            }
            // The call's arguments, split at top-level commas (strings skipped).
            let mut depth = 1usize;
            let mut i = from;
            let mut args = vec![String::new()];
            while i < b.len() && depth > 0 {
                let c = b[i];
                if matches!(c, b'"' | b'\'' | b'`') {
                    let end = string_end(b, i);
                    if let Some(last) = args.last_mut() {
                        last.push_str(&masked[i..end]);
                    }
                    i = end;
                    continue;
                }
                match c {
                    b'(' | b'{' | b'[' => depth += 1,
                    b')' | b'}' | b']' => depth -= 1,
                    b',' if depth == 1 => {
                        args.push(String::new());
                        i += 1;
                        continue;
                    }
                    _ => {}
                }
                if depth > 0 {
                    if let Some(last) = args.last_mut() {
                        last.push(c as char);
                    }
                }
                i += 1;
            }
            let all = args.concat();
            if all.contains("actionId") || all.contains("noAction") {
                continue;
            }
            let last = args.last().map(|a| a.trim()).unwrap_or("");
            let forwarded = args.len() >= 4
                && !last.is_empty()
                && !matches!(last, "true" | "false" | "null" | "undefined")
                && last
                    .chars()
                    .next()
                    .is_some_and(|c| c.is_alphabetic() || c == '_')
                && last.chars().all(|c| c.is_alphanumeric() || c == '_');
            if !forwarded {
                out.push(line_of(text, at));
            }
        }
    }
    out.sort_unstable();
    out
}

/// S120: `<window>.<verb>[.<object>]`, every part lower camelCase (`^[a-z][A-Za-z0-9]*$`), at
/// least two parts.
fn id_matches_pattern(id: &str) -> bool {
    let parts: Vec<&str> = id.split('.').collect();
    parts.len() >= 2
        && parts.iter().all(|p| {
            p.chars().next().is_some_and(|c| c.is_ascii_lowercase())
                && p.chars().all(|c| c.is_ascii_alphanumeric())
        })
}

/// JS spec ids: `id: "a.b.c"` string literals that follow the pattern.
fn js_ids(text: &str) -> Vec<String> {
    let masked = mask_comments(text);
    let mut out = Vec::new();
    let mut from = 0;
    while let Some(p) = masked[from..].find("id") {
        let at = from + p;
        from = at + 2;
        let before = masked[..at].chars().next_back();
        if before.is_some_and(|c| c.is_alphanumeric() || c == '_' || c == '.') {
            continue;
        }
        let rest = masked[from..].trim_start();
        let Some(rest) = rest.strip_prefix(':') else {
            continue;
        };
        let rest = rest.trim_start();
        if let Some(body) = rest.strip_prefix('"') {
            if let Some(end) = body.find('"') {
                if id_matches_pattern(&body[..end]) {
                    out.push(body[..end].to_owned());
                }
            }
        }
    }
    out
}

// ---- The tree -------------------------------------------------------------------------------

fn collect(dir: &Path, ext: &str, out: &mut Vec<PathBuf>) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for e in entries.flatten() {
        let p = e.path();
        if p.is_dir() {
            collect(&p, ext, out);
        } else if p.extension().is_some_and(|x| x == ext) {
            out.push(p);
        }
    }
}

/// The scanned folders: the program's QML, the action editors, each plugin's `ui`, the theme's
/// own components (not `GremlinStyle`, whose files define the controls).
fn roots() -> Vec<PathBuf> {
    let r = repo();
    let mut roots = vec![
        r.join("qml"),
        r.join("action_plugins"),
        r.join("theme/Gremlin"),
    ];
    if let Ok(entries) = fs::read_dir(r.join("plugins")) {
        let mut ui: Vec<PathBuf> = entries
            .flatten()
            .map(|e| e.path().join("ui"))
            .filter(|p| p.is_dir())
            .collect();
        ui.sort();
        roots.extend(ui);
    }
    roots
}

fn files(ext: &str) -> Vec<PathBuf> {
    let mut out = Vec::new();
    for root in roots() {
        assert!(root.is_dir(), "the guard cannot find {}", root.display());
        collect(&root, ext, &mut out);
    }
    out.sort();
    out
}

fn shown(p: &Path) -> String {
    p.strip_prefix(repo())
        .unwrap_or(p)
        .to_string_lossy()
        .replace('\\', "/")
}

/// Every declared id: literal `actionId` / `command` values in QML and spec `id:` literals in JS.
fn declared_ids() -> BTreeSet<String> {
    let mut ids = BTreeSet::new();
    for f in files("qml") {
        let text = fs::read_to_string(&f).unwrap_or_default();
        ids.extend(scan_qml(&text).ids.into_iter().map(|(_, id)| id));
    }
    for f in files("js") {
        ids.extend(js_ids(&fs::read_to_string(&f).unwrap_or_default()));
    }
    ids.retain(|id| !id.is_empty());
    ids
}

fn pinned_ids() -> BTreeSet<String> {
    let text = fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join(PINNED))
        .expect("tests/data/action_ids.txt is missing");
    text.lines()
        .map(str::trim)
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
        .map(str::to_owned)
        .collect()
}

/// (pinned ids no longer declared, declared ids not pinned).
fn compare(declared: &BTreeSet<String>, pinned: &BTreeSet<String>) -> (Vec<String>, Vec<String>) {
    (
        pinned.difference(declared).cloned().collect(),
        declared.difference(pinned).cloned().collect(),
    )
}

#[test]
fn every_acting_control_has_an_action_or_a_reason() {
    let mut bad = Vec::new();
    for f in files("qml") {
        let text = fs::read_to_string(&f).unwrap_or_default();
        for x in scan_qml(&text).findings {
            bad.push(format!("{}:{} {} ({})", shown(&f), x.line, x.kind, x.why));
        }
    }
    assert!(
        bad.is_empty(),
        "{} control(s) act with no `actionId` and no `noAction: \"<reason>\"` (13 S127):\n{}",
        bad.len(),
        bad.join("\n")
    );
}

/// Fails on the old code: a right-click menu row built in code named no action, so the
/// menu's row gave `window.read` no `action` (SWEEP item 2).
#[test]
fn every_menu_row_built_in_code_names_its_action() {
    let mut bad = Vec::new();
    for ext in ["qml", "js"] {
        for f in files(ext) {
            if f.file_name().is_some_and(|n| n == "menu_model.js") {
                continue; // the builders themselves
            }
            let text = fs::read_to_string(&f).unwrap_or_default();
            for line in menu_rows_without_action(&text) {
                bad.push(format!("{}:{line}", shown(&f)));
            }
            if f.file_name().is_some_and(|n| n == "rig_menu.js") {
                for line in rig_menu_rows_without_action(&text) {
                    bad.push(format!("{}:{line}", shown(&f)));
                }
            }
        }
    }
    assert!(
        bad.is_empty(),
        "{} right-click menu row(s) built in code name no action (opts.actionId) and no \
         noAction (13 S127):\n{}",
        bad.len(),
        bad.join("\n")
    );
}

#[test]
fn every_literal_action_id_follows_the_pattern() {
    let mut bad = Vec::new();
    for f in files("qml") {
        let text = fs::read_to_string(&f).unwrap_or_default();
        for (line, id) in scan_qml(&text).ids {
            if !id.is_empty() && !id_matches_pattern(&id) {
                bad.push(format!("{}:{line} '{id}'", shown(&f)));
            }
        }
    }
    assert!(
        bad.is_empty(),
        "action ids must be <window>.<verb>[.<object>] in lower camelCase (13 S120):\n{}",
        bad.join("\n")
    );
}

#[test]
fn the_pinned_list_matches_the_declared_ids() {
    let (gone, new) = compare(&declared_ids(), &pinned_ids());
    assert!(
        gone.is_empty() && new.is_empty(),
        "the pinned action ids ({PINNED}) differ from the declared ones (13 S120).\n\
         Ids pinned but no longer declared (an id is renamed or removed only by a spec change; \
         restore it):\n{}\nIds declared but not pinned (add them):\n{}\n\
         To rewrite the list from the sources: {REGENERATE}",
        gone.join("\n"),
        new.join("\n")
    );
}

/// Prints the declared ids, one per line.
#[test]
#[ignore = "a tool: prints the declared action ids"]
fn print_action_ids() {
    for id in declared_ids() {
        println!("{id}");
    }
}

/// Rewrites the pinned list from the sources (the lead runs it at the batch merge).
#[test]
#[ignore = "a tool: rewrites tests/data/action_ids.txt"]
fn write_action_ids() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join(PINNED);
    let old = fs::read_to_string(&path).unwrap_or_default();
    let mut out: String = old
        .lines()
        .take_while(|l| l.starts_with('#'))
        .map(|l| format!("{l}\n"))
        .collect();
    for id in declared_ids() {
        out.push_str(&id);
        out.push('\n');
    }
    fs::write(&path, out).expect("write the pinned list");
}

// ---- The scanner's own tests (fixtures) -------------------------------------------------------

#[cfg(test)]
mod scanner {
    use super::*;

    fn wrap(inner: &str) -> String {
        format!("import QtQuick\nItem {{\n{inner}\n}}\n")
    }

    fn why(text: &str) -> Vec<String> {
        scan_qml(&wrap(text))
            .findings
            .into_iter()
            .map(|f| format!("{} {}", f.kind, f.why))
            .collect()
    }

    /// Fails on the old code: no guard existed, so a button with no action passed unseen.
    #[test]
    fn a_button_with_no_action_is_found_with_its_line() {
        let s = scan_qml(&wrap("Button { text: \"Go\" }"));
        assert_eq!(s.findings.len(), 1);
        assert_eq!(s.findings[0].line, 3);
        assert_eq!(s.findings[0].kind, "Button");
    }

    #[test]
    fn an_action_id_or_a_reasoned_no_action_passes() {
        assert!(why("Button { actionId: \"library.delete\" }").is_empty());
        assert!(why("Button { noAction: \"only shows a tooltip\" }").is_empty());
        assert!(why("ThemedMenuItem { command: \"file.save\" }").is_empty());
        assert!(why("Button { actionId: root.idFor(model) }").is_empty());
    }

    #[test]
    fn a_short_reason_or_an_empty_id_fails() {
        assert_eq!(why("Button { noAction: \"decoration\" }").len(), 1);
        assert_eq!(why("Button { actionId: \"\" }").len(), 1);
    }

    #[test]
    fn a_child_element_does_not_satisfy_its_parent() {
        let f = why("Button {\n Item { property string actionId: \"a.b\"; Button { actionId: \"a.c\" } }\n}");
        assert_eq!(f.len(), 1, "{f:?}");
    }

    #[test]
    fn a_property_declaration_is_not_an_assignment() {
        assert_eq!(why("Button { property string actionId: \"a.b\" }").len(), 1);
        assert_eq!(
            why("Button { readonly property string noAction: \"x y z\" }").len(),
            1
        );
    }

    #[test]
    fn a_link_may_declare_its_action_inline() {
        assert!(
            why("Item {\n MouseArea { property string actionId: \"a.b\"; onClicked: x() }\n}")
                .is_empty()
        );
        assert!(why("Item {\n TapHandler { property string noAction: \"only shows a tip\"; onTapped: x() }\n}").is_empty());
        assert_eq!(
            why("Item {\n MouseArea { property string actionId: \"\"; onClicked: x() }\n}").len(),
            1
        );
    }

    /// Fails on the old code: an inline component's definition was taken for a use and its
    /// uses (`Toggle { }`) went unchecked.
    #[test]
    fn an_inline_component_is_a_definition_and_its_uses_count() {
        let f = why("component Toggle: Button { checkable: true }\nToggle { text: \"A\" }\nToggle { actionId: \"a.b\" }");
        assert_eq!(f, vec!["Toggle no actionId and no noAction".to_owned()]);
        let d = why("component Del: Button { actionId: \"a.del\" }\nDel { }");
        assert!(d.is_empty());
        let g = why("component Grip: MouseArea { onPressed: x() }\nGrip { }");
        assert_eq!(g, vec!["MouseArea no actionId and no noAction".to_owned()]);
    }

    /// Fails on the old code: rig_menu.js's own helpers were not checked, so a row built with
    /// `_pick(...)` and no action id passed unseen.
    #[test]
    fn a_rig_menu_helper_row_names_its_action() {
        let bad = "var a = [\n  _pick(\"Size\", [1], null, f, g),\n  _tog(\"Bold\", b, r),\n];\nfunction _act(t) {}\n";
        assert_eq!(rig_menu_rows_without_action(bad), vec![2, 3]);
        let good = "_pick(\"Size\", [1], null, f, g, undefined, \"deviceMap.item.set\"); _cmdAct(\"x\", \"X\", r); _named(\"n\", \"N\", r, true, \"\", \"\", _SET)";
        assert!(rig_menu_rows_without_action(good).is_empty());
    }

    #[test]
    fn a_menu_row_built_in_code_names_its_action_or_forwards_options() {
        let t = "var a = MenuModel.action(\"X\", function() { go(1, 2) }, true)\n\
                 var b = MenuModel.action(\"Y\", run, true, { actionId: \"w.y\" })\n\
                 var c = _M().toggle(\"Z\", on, run, true)\n\
                 var d = MenuModel.action(text, run, enabled, opts)\n\
                 var e = foo.action(\"Q\", run)\n";
        assert_eq!(menu_rows_without_action(t), vec![1, 3]);
    }

    #[test]
    fn only_a_mouse_area_with_a_click_handler_is_a_link() {
        assert!(why("MouseArea { hoverEnabled: true }").is_empty());
        assert_eq!(why("MouseArea { onClicked: { doIt() } }").len(), 1);
        assert_eq!(why("TapHandler { onTapped: doIt() }").len(), 1);
        assert!(
            why("MouseArea { actionId: \"home.card.open\"; onClicked: { doIt() } }").is_empty()
        );
        // a handler of a nested element is not the area's
        assert!(why("MouseArea { Button { actionId: \"a.b\"; onClicked: x() } }").is_empty());
    }

    #[test]
    fn a_files_root_element_is_the_definition_not_a_use() {
        let s = scan_qml("import QtQuick.Controls\nButton {\n property string actionId: \"\"\n}\n");
        assert!(s.findings.is_empty());
    }

    #[test]
    fn comments_and_strings_are_not_elements() {
        assert!(
            why("// Button { }\n/* Switch {\n} */\nProperty { text: \"Button { }\" }").is_empty()
        );
    }

    #[test]
    fn value_controls_are_not_checked() {
        assert!(why("ComboBox { }\nSpinBox { }\nSlider { }\nTextField { }\nTabBar { }").is_empty());
    }

    #[test]
    fn qualified_and_delegate_uses_are_found() {
        assert_eq!(why("delegate: Controls.CheckBox { text: \"x\" }").len(), 1);
    }

    #[test]
    fn literal_ids_are_collected_and_pattern_checked() {
        let s = scan_qml(&wrap(
            "Button { actionId: \"bindings.row.clearName\" }\nSwitch { actionId: \"a.\" + n }",
        ));
        assert_eq!(s.ids.len(), 1);
        assert!(id_matches_pattern("library.delete"));
        assert!(id_matches_pattern("deviceMap.insert.rectangle"));
        assert!(!id_matches_pattern("delete"));
        assert!(!id_matches_pattern("Library.delete"));
        assert!(!id_matches_pattern("library.Delete"));
        assert!(!id_matches_pattern("library.delete_all"));
        assert!(!id_matches_pattern("library..delete"));
    }

    #[test]
    fn js_spec_ids_are_collected() {
        let ids = js_ids(
            "{ id: \"library.delete\", text: \"Delete\" }\n// id: \"x.y\"\n{ guid: \"a.b\" }",
        );
        assert_eq!(ids, vec!["library.delete".to_owned()]);
    }

    #[test]
    fn the_pinned_comparison_names_both_directions() {
        let d: BTreeSet<String> = ["a.b", "a.c"].map(String::from).into();
        let p: BTreeSet<String> = ["a.b", "a.gone"].map(String::from).into();
        let (gone, new) = compare(&d, &p);
        assert_eq!(gone, vec!["a.gone".to_owned()]);
        assert_eq!(new, vec!["a.c".to_owned()]);
    }
}
