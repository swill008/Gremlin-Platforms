// SPDX-License-Identifier: GPL-3.0-only

//! Action guard (13 S120, S127, to-do 214): no control without an action. It reads the sources
//! only: no Qt, no program start.
//!
//! * `every_acting_control_has_an_action_or_a_reason`: in `qml/`, `action_plugins/`,
//!   `plugins/*/ui/` and `theme/Gremlin/` every Button, menu item, link (a `MouseArea` or
//!   `TapHandler` with a click handler) and check box / switch sets `actionId` (a menu item may
//!   set `command`) or `noAction: "<reason>"` (three words or more), directly in its own block.
//!   The root element of a component's own file is its definition, not a use, and is skipped.
//! * `every_operable_control_kind_has_an_action_or_a_reason` (to-do 216): the same for fields,
//!   combo boxes, spin boxes, sliders (and the program's wrappers of them), delegates, abstract
//!   buttons, the `?` mark (`HelpMark`) and a dialog's `standardButtons`; the gaps open tonight
//!   are the counted `WIDE_ALLOWED` list (TEMP, TMP-997). List them: `... print_wide_gaps --
//!   --ignored --nocapture`.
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

use std::collections::{BTreeSet, HashMap};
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
/// The widened coverage (to-do 216): controls a user operates that are not buttons. Matched by
/// the end of the type name, so the program's own wrappers (`JGTextField`, `FloatSpinBox`,
/// `TooltipComboBox`, `NumericalRangeSlider`) count. `HelpMark` is the "?" mark.
const WIDE_SUFFIXES: &[&str] = &[
    "TextField",
    "TextArea",
    "ComboBox",
    "SpinBox",
    "Slider",
    "ItemDelegate",
    "SwipeDelegate",
];
const WIDE_EXACT: &[&str] = &["HelpMark", "Tumbler", "Dial", "AbstractButton"];
/// Click-like handlers a link may use besides `HANDLERS` (a long press selects, too).
const WIDE_HANDLERS: &[&str] = &["onPressAndHold", "onLongPressed", "onCanceled"];

/// True for a control kind of the widened coverage (a field, a combo box, a delegate...).
fn is_wide_kind(kind: &str) -> bool {
    WIDE_EXACT.contains(&kind) || WIDE_SUFFIXES.iter().any(|s| kind.ends_with(s))
}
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
    /// The type's name as written (`Controls.Button`).
    name: String,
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
                        name: name.to_owned(),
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
    /// Found by the widened coverage (to-do 216), not the original button check.
    wide: bool,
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
    let mut local_wide: Vec<String> = Vec::new();
    for e in all
        .iter()
        .filter(|e| COUNTED.contains(&e.kind.as_str()) || is_wide_kind(&e.kind))
    {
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
        if is_wide_kind(&e.kind) {
            local_wide.push(name.clone());
        }
        local.push(name);
    }
    for el in all {
        let wide_kind = is_wide_kind(&el.kind) || local_wide.contains(&el.kind);
        let counted =
            COUNTED.contains(&el.kind.as_str()) || local.contains(&el.kind) || wide_kind;
        let link = LINKS.contains(&el.kind.as_str());
        let Some(close) = match_brace(masked.as_bytes(), el.open) else {
            continue;
        };
        let own = own_text(&masked, el.open, close);
        let action = property_in(&own, "actionId", link).or_else(|| property(&own, "command"));
        if let Some(Value::Literal(id)) = &action {
            scan.ids.push((line_of(text, el.start), id.clone()));
        }
        // A dialog's stock buttons (`standardButtons: Dialog.Ok | Dialog.Cancel`) are drawn by
        // Qt: they carry no `actionId` and the control API cannot press them (to-do 216).
        if let Some(at) = own.find("standardButtons:") {
            let value = own[at + 16..].lines().next().unwrap_or("").trim();
            if !value.is_empty() && value != "Dialog.NoButton" && value != "0" {
                scan.findings.push(Finding {
                    line: line_of(text, el.start),
                    kind: "standardButtons".to_owned(),
                    why: format!("stock buttons {value} have no action"),
                    wide: true,
                });
            }
        }
        // A file's root element defines the control, and so does an inline component of a
        // counted type (its uses are checked); an inline mouse area's own handler acts, so it
        // is checked where it is defined.
        if el.depth == 0 || (counted && el.component.is_some()) || !(counted || link) {
            continue;
        }
        let mut wide = wide_kind;
        if link && !HANDLERS.iter().any(|h| property(&own, h).is_some()) {
            if WIDE_HANDLERS.iter().any(|h| property(&own, h).is_some()) {
                wide = true; // acts only on a long press
            } else {
                continue; // a mouse area that only hovers or tracks does not act
            }
        }
        // A read-only field shows a value, it does not take one.
        if wide_kind && own.contains("readOnly: true") {
            continue;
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
            wide,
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

// ---- Where the action properties are declared -------------------------------------------------

/// The properties the action list sets on controls (13 S119, S127). Assigning one to a type
/// that does not declare it ("Cannot assign to non-existent property") stops the whole window
/// from loading, and windows load lazily, so only the window's first opening would show it.
const ACTION_PROPS: &[&str] = &[
    "actionId",
    "noAction",
    "undoActionId",
    "redoActionId",
    "owner",
];

/// The folder (repo-relative, `/`-separated) whose files make up an imported module: the
/// program's styled controls (`QtQuick.Controls` is restyled by `theme/GremlinStyle`) and the
/// theme's own modules. Other modules (`QtQuick.Templates`, `QtQuick.Controls.Universal`,
/// `Gremlin.UI`, ...) hold no QML file that declares an action property.
fn module_dir(module: &str) -> Option<String> {
    match module {
        "QtQuick.Controls" => Some("theme/GremlinStyle".to_owned()),
        "Gremlin.Base" | "Gremlin.Compact" | "Gremlin.Menus" | "Gremlin.Shared" => Some(format!(
            "theme/Gremlin/{}",
            module.trim_start_matches("Gremlin.")
        )),
        _ => None,
    }
}

/// `dir` joined with the relative path `rel` (`..` resolved).
fn join_dir(dir: &str, rel: &str) -> String {
    let mut parts: Vec<&str> = dir.split('/').filter(|p| !p.is_empty()).collect();
    for seg in rel.split('/') {
        match seg {
            "" | "." => {}
            ".." => {
                parts.pop();
            }
            s => parts.push(s),
        }
    }
    parts.join("/")
}

/// How a file names types: its folder (the implicit import), its file name (for its inline
/// components), its aliased imports (`None`: a module with no declaring files) and its plain
/// imports' folders.
#[derive(Clone)]
struct Ctx {
    dir: String,
    stem: String,
    aliases: Vec<(String, Option<String>)>,
    plain: Vec<String>,
    inline: Vec<String>,
}

fn file_ctx(dir: &str, stem: &str, masked: &str) -> Ctx {
    let mut ctx = Ctx {
        dir: dir.to_owned(),
        stem: stem.to_owned(),
        aliases: Vec::new(),
        plain: Vec::new(),
        inline: Vec::new(),
    };
    for line in masked.lines() {
        let Some(rest) = line.trim().strip_prefix("import ") else {
            continue;
        };
        let words: Vec<&str> = rest.split_whitespace().collect();
        let Some(&what) = words.first() else {
            continue;
        };
        let target = if let Some(path) = what.strip_prefix('"') {
            let path = path.trim_end_matches('"');
            if path.ends_with(".js") {
                None
            } else {
                Some(join_dir(dir, path))
            }
        } else {
            module_dir(what)
        };
        match words.iter().position(|w| *w == "as") {
            Some(i) => {
                if let Some(alias) = words.get(i + 1) {
                    ctx.aliases.push(((*alias).to_owned(), target));
                }
            }
            None => ctx.plain.extend(target),
        }
    }
    ctx
}

/// A type defined in QML: a file (its root element) or an inline component.
struct TypeDef {
    ctx: Ctx,
    /// The type it is built on, as written in its file.
    base: String,
    /// Action properties its own block declares (`property <type> <name>`).
    declares: Vec<String>,
}

/// The action properties `own` (a block's own text) declares itself.
fn own_declarations(own: &str) -> Vec<String> {
    let words: Vec<&str> = own
        .split(|c: char| c.is_whitespace() || c == ';')
        .filter(|w| !w.is_empty())
        .collect();
    let mut out = Vec::new();
    for (i, w) in words.iter().enumerate() {
        if *w != "property" {
            continue;
        }
        if let Some(name) = words.get(i + 2) {
            let name = name.trim_end_matches(':');
            if ACTION_PROPS.contains(&name) {
                out.push(name.to_owned());
            }
        }
    }
    out
}

/// Every QML type defined by `files` (repo-relative path, text), keyed by (folder, name);
/// an inline component is `<File>.<Component>`.
#[derive(Default)]
struct Registry {
    types: HashMap<(String, String), TypeDef>,
    /// A module's `qmldir` naming a file in another folder (`Gremlin.Shared`'s `IconButton`
    /// is `qml/IconButton.qml`): (module folder, name) to (file folder, file name).
    links: HashMap<(String, String), (String, String)>,
}

fn split_path(rel: &str) -> (String, String) {
    let rel = rel.replace('\\', "/");
    let (dir, file) = rel.rsplit_once('/').unwrap_or(("", rel.as_str()));
    (dir.to_owned(), file.trim_end_matches(".qml").to_owned())
}

fn parse_file(rel: &str, text: &str) -> (String, Ctx, Vec<Element>) {
    let masked = mask_comments(text);
    let (dir, stem) = split_path(rel);
    let all = elements(&masked);
    let mut ctx = file_ctx(&dir, &stem, &masked);
    ctx.inline = all.iter().filter_map(|e| e.component.clone()).collect();
    (masked, ctx, all)
}

impl Registry {
    fn build(files: &[(String, String)]) -> Self {
        let mut reg = Self::default();
        for (rel, text) in files {
            let (masked, ctx, all) = parse_file(rel, text);
            for el in &all {
                let key = if el.depth == 0 {
                    ctx.stem.clone()
                } else if let Some(c) = &el.component {
                    format!("{}.{c}", ctx.stem)
                } else {
                    continue;
                };
                let Some(close) = match_brace(masked.as_bytes(), el.open) else {
                    continue;
                };
                let declares = own_declarations(&own_text(&masked, el.open, close));
                reg.types.insert(
                    (ctx.dir.clone(), key),
                    TypeDef {
                        ctx: ctx.clone(),
                        base: el.name.clone(),
                        declares,
                    },
                );
            }
        }
        reg
    }

    /// Reads a module's `qmldir` (`<dir>/qmldir`): `Name <version> <path>.qml` lines.
    fn add_qmldir(&mut self, dir: &str, text: &str) {
        for line in text.lines() {
            let words: Vec<&str> = line.split_whitespace().collect();
            let (Some(name), Some(path)) = (words.first(), words.last()) else {
                continue;
            };
            if words.len() < 2 || !path.ends_with(".qml") || name.starts_with('#') {
                continue;
            }
            let (to_dir, stem) = split_path(&join_dir(dir, path));
            self.links
                .insert((dir.to_owned(), (*name).to_owned()), (to_dir, stem));
        }
    }

    /// The (folder, name) keys `name` may mean in `ctx`.
    fn candidates(ctx: &Ctx, name: &str) -> Vec<(String, String)> {
        let mut out = Vec::new();
        if let Some((q, rest)) = name.split_once('.') {
            if let Some((_, dir)) = ctx.aliases.iter().find(|(a, _)| a == q) {
                out.extend(dir.clone().map(|d| (d, rest.to_owned())));
            } else {
                // `File.Component`: another file's inline component
                out.push((ctx.dir.clone(), name.to_owned()));
                out.extend(ctx.plain.iter().map(|d| (d.clone(), name.to_owned())));
            }
            return out;
        }
        if ctx.inline.iter().any(|c| c == name) {
            out.push((ctx.dir.clone(), format!("{}.{name}", ctx.stem)));
        }
        out.push((ctx.dir.clone(), name.to_owned()));
        out.extend(ctx.plain.iter().map(|d| (d.clone(), name.to_owned())));
        out
    }

    /// True when type `name`, as named in `ctx`, declares `prop` (itself or a base). `skip` is
    /// the type being resolved (a file named like its base, `RoundButton.qml` built on the
    /// styled `RoundButton`, does not mean itself).
    fn declares(&self, ctx: &Ctx, name: &str, prop: &str, skip: Option<&(String, String)>) -> bool {
        self.declares_at(ctx, name, prop, skip, 0)
    }

    fn declares_at(
        &self,
        ctx: &Ctx,
        name: &str,
        prop: &str,
        skip: Option<&(String, String)>,
        depth: usize,
    ) -> bool {
        depth < 16
            && Self::candidates(ctx, name)
                .into_iter()
                .map(|key| self.links.get(&key).cloned().unwrap_or(key))
                .filter(|key| Some(key) != skip)
                .any(|key| {
                    self.types.get(&key).is_some_and(|def| {
                        def.declares.iter().any(|d| d == prop)
                            || self.declares_at(&def.ctx, &def.base, prop, Some(&key), depth + 1)
                    })
                })
    }
}

/// Elements in one file that assign an action property their type does not declare.
fn undeclared_props(reg: &Registry, rel: &str, text: &str) -> Vec<Finding> {
    let (masked, ctx, all) = parse_file(rel, text);
    let mut out = Vec::new();
    for el in all {
        let Some(close) = match_brace(masked.as_bytes(), el.open) else {
            continue;
        };
        let own = own_text(&masked, el.open, close);
        let declared_here = own_declarations(&own);
        for prop in ACTION_PROPS {
            if property(&own, prop).is_none() || declared_here.iter().any(|d| d == prop) {
                continue;
            }
            if !reg.declares(&ctx, &el.name, prop, None) {
                out.push(Finding {
                    line: line_of(text, el.start),
                    kind: el.name.clone(),
                    why: format!("{prop} is not a property of {}", el.name),
                    wide: false,
                });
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
        for x in scan_qml(&text).findings.into_iter().filter(|x| !x.wide) {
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

/// TEMP (TMP-997): removed at to-do 216 landing. The widened coverage (13 S127, to-do 216): a text
/// box, combo box, spin box, slider, list-row delegate (a click handler or an `ItemDelegate`),
/// or `HelpMark` that sets neither `actionId` nor `noAction` is a gap too. The tonight's list is
/// counted here per file and type (`path|Type|count`), so the test passes now and a NEW gap, or a
/// file not on the list, fails; every closed gap lowers a count (the test prints what can drop).
const WIDE_ALLOWED: &[&str] = &[
    "action_plugins/axis_delta/AxisDeltaAction.qml|FloatSpinBox|1",
    "action_plugins/axis_sensitivity/AxisSensitivityAction.qml|RangeBox|2",
    "action_plugins/axis_sensitivity/AxisSensitivityAction.qml|Slider|2",
    "action_plugins/chain/ChainAction.qml|FloatSpinBox|1",
    "action_plugins/change_mode/ChangeModeAction.qml|ComboBox|1",
    "action_plugins/change_mode/ChangeModeAction.qml|TooltipComboBox|3",
    "action_plugins/condition/Comparator.qml|ComboBox|1",
    "action_plugins/condition/Comparator.qml|FloatSpinBox|2",
    "action_plugins/condition/ConditionAction.qml|ComboBox|3",
    "action_plugins/description/DescriptionAction.qml|JGTextField|1",
    "action_plugins/double_tap/DoubleTapAction.qml|FloatSpinBox|1",
    "action_plugins/dual_axis_deadzone/DualAxisDeadzoneAction.qml|FloatSpinBox|2",
    "action_plugins/dual_axis_deadzone/DualAxisDeadzoneAction.qml|JGTextField|1",
    "action_plugins/dual_axis_deadzone/DualAxisDeadzoneAction.qml|LabelValueComboBox|1",
    "action_plugins/dual_axis_deadzone/DualAxisDeadzoneAction.qml|standardButtons|1",
    "action_plugins/load_profile/LoadProfileAction.qml|JGTextField|1",
    "action_plugins/macro/MacroAction.qml|ComboBox|8",
    "action_plugins/macro/MacroAction.qml|FloatSpinBox|6",
    "action_plugins/macro/MacroAction.qml|JGSpinBox|1",
    "action_plugins/macro/MacroAction.qml|SpinBox|2",
    "action_plugins/map_to_logical_device/MapToLogicalDeviceAction.qml|FloatSpinBox|1",
    "action_plugins/map_to_logical_device/MapToLogicalDeviceAction.qml|TooltipComboBox|1",
    "action_plugins/map_to_mouse/MapToMouseAction.qml|FloatSpinBox|2",
    "action_plugins/map_to_mouse/MapToMouseAction.qml|SpinBox|2",
    "action_plugins/map_to_vjoy/MapToVjoyAction.qml|ComboBox|2",
    "action_plugins/map_to_vjoy/MapToVjoyAction.qml|FloatSpinBox|1",
    "action_plugins/map_to_xbox/MapToXboxAction.qml|ComboBox|3",
    "action_plugins/merge_axis/MergeAxisAction.qml|JGTextField|1",
    "action_plugins/merge_axis/MergeAxisAction.qml|LabelValueComboBox|2",
    "action_plugins/merge_axis/MergeAxisAction.qml|standardButtons|1",
    "action_plugins/play_sound/PlaySoundAction.qml|JGSpinBox|1",
    "action_plugins/reference/ReferenceAction.qml|LabelValueComboBox|1",
    "action_plugins/response_curve/ResponseCurveAction.qml|ComboBox|1",
    "action_plugins/response_curve/ResponseCurveAction.qml|FloatSpinBox|2",
    "action_plugins/response_curve/ResponseCurveAction.qml|NumericalRangeSlider|2",
    "action_plugins/response_curve/ResponseCurveAction.qml|SpinBox|2",
    "action_plugins/run_command/RunCommandAction.qml|JGTextField|2",
    "action_plugins/send_osc/SendOscAction.qml|ComboBox|3",
    "action_plugins/send_osc/SendOscAction.qml|FloatSpinBox|2",
    "action_plugins/send_osc/SendOscAction.qml|JGTextField|2",
    "action_plugins/smart_toggle/SmartToggleAction.qml|FloatSpinBox|1",
    "action_plugins/split_axis/SplitAxisAction.qml|FloatSpinBox|1",
    "action_plugins/tempo/TempoAction.qml|FloatSpinBox|1",
    "action_plugins/text_to_speech/TextToSpeechAction.qml|ComboBox|1",
    "action_plugins/text_to_speech/TextToSpeechAction.qml|FloatSpinBox|3",
    "action_plugins/text_to_speech/TextToSpeechAction.qml|JGTextField|1",
    "plugins/elite-dangerous/ui/HardwareSection.qml|ComboBox|1",
    "plugins/elite-dangerous/ui/Main.qml|ComboBox|3",
    "plugins/elite-dangerous/ui/Main.qml|HelpMark|4",
    "plugins/elite-dangerous/ui/Main.qml|TextField|3",
    "qml/ActionNode.qml|JGTextField|1",
    "qml/ActionSelector.qml|ComboBox|1",
    "qml/ConfigGroup.qml|ComboBox|1",
    "qml/ConfigGroup.qml|FloatSpinBox|1",
    "qml/ConfigGroup.qml|JGSpinBox|1",
    "qml/ConfigGroup.qml|JGTextField|1",
    "qml/ControlFindBar.qml|ComboBox|1",
    "qml/DeviceBindingsPage.qml|ComboBox|2",
    "qml/DialogAutoMappingTool.qml|ComboBox|1",
    "qml/DialogCalibration.qml|CalibrationSpinBox|4",
    "qml/DialogCalibration.qml|ComboBox|1",
    "qml/DialogConfigureModule.qml|ComboBox|1",
    "qml/DialogConfigureModule.qml|TextField|1",
    "qml/DialogConfigureModule.qml|standardButtons|1",
    "qml/DialogDeviceMappingEditor.qml|TextField|3",
    "qml/DialogDevicePack.qml|ComboBox|2",
    "qml/DialogDevicePack.qml|TextField|4",
    "qml/DialogDevicePack.qml|standardButtons|1",
    "qml/DialogHistory.qml|ComboBox|1",
    "qml/DialogLiveLog.qml|ComboBox|2",
    "qml/DialogManageModes.qml|ComboBox|1",
    "qml/DialogSaveDiagnostics.qml|TextField|1",
    "qml/DialogSearch.qml|HelpMark|1",
    "qml/DialogXboxSetup.qml|SpinBox|1",
    "qml/InputItemBindingConfigurationHeader.qml|ComboBox|1",
    "qml/InputItemBindingConfigurationHeader.qml|JGTextField|1",
    "qml/InputItemBindingConfigurationHeader.qml|NumericalRangeSlider|1",
    "qml/LabelValueComboBox.qml|ComboBox|1",
    "qml/LabelValueComboBox.qml|OptionDelegate|1",
    "qml/LibraryBefore.qml|ComboBox|1",
    "qml/LibraryBindings.qml|ComboBox|1",
    "qml/LibraryCompare.qml|ComboBox|1",
    "qml/LibraryDetails.qml|AbstractButton|1",
    "qml/LibraryDetails.qml|TextArea|1",
    "qml/LibraryMap.qml|ComboBox|2",
    "qml/LibraryPageCopy.qml|ComboBox|1",
    "qml/LibraryPageImport.qml|ComboBox|1",
    "qml/LibraryPageImport.qml|TextArea|1",
    "qml/LibraryPageImport.qml|TextField|2",
    "qml/LibraryPageOutput.qml|ComboBox|1",
    "qml/LibraryPageSave.qml|ComboBox|1",
    "qml/LibraryPageSave.qml|TextArea|1",
    "qml/LibraryPageSave.qml|TextField|1",
    "qml/LibraryPageSettings.qml|SpinBox|1",
    "qml/LibraryPageSwap.qml|ComboBox|1",
    "qml/LibraryPageTidy.qml|SpinBox|1",
    "qml/ListAppearancePanel.qml|ComboBox|3",
    "qml/ListAppearancePanel.qml|TrackSpin|32",
    "qml/LiveLogTrace.qml|ComboBox|2",
    "qml/LogicalDeviceSelector.qml|TooltipComboBox|2",
    "qml/LogicalPage.qml|ComboBox|1",
    "qml/LogicalPage.qml|SpinBox|1",
    "qml/Main.qml|TooltipComboBox|1",
    "qml/NumericalRangeSlider.qml|JGTextField|2",
    "qml/NumericalRangeSlider.qml|RangeSlider|1",
    "qml/OptionProfileAutoLoading.qml|standardButtons|1",
    "qml/OptionUiScale.qml|Slider|1",
    "qml/OptionVoiceSettings.qml|ComboBox|2",
    "qml/OptionVoiceSettings.qml|Slider|2",
    "qml/OscAddDialog.qml|ComboBox|1",
    "qml/OscAddDialog.qml|TextField|9",
    "qml/OscFeedbackEditor.qml|FieldPicker|8",
    "qml/OscFeedbackEditor.qml|FieldText|6",
    "qml/OscFeedbackSection.qml|JGTextField|1",
    "qml/OscFeedbackSection.qml|SettingField|2",
    "qml/OscImportDialog.qml|TextArea|1",
    "qml/OscOutputTab.qml|JGTextField|3",
    "qml/OscServerTab.qml|JGTextField|1",
    "qml/OscServerTab.qml|SettingField|3",
    "qml/OutputModuleView.qml|AxisMenu|4",
    "qml/OutputModuleView.qml|ChoiceMenu|2",
    "qml/OutputModuleView.qml|TrackSpin|3",
    "qml/PrintExportWindow.qml|ComboBox|2",
    "qml/PrintExportWindow.qml|SpinBox|1",
    "qml/ProfileSettingsGeneral.qml|ComboBox|1",
    "qml/ProfileSettingsGeneral.qml|FloatSpinBox|1",
    "qml/ProfileSettingsVJoy.qml|FloatSpinBox|1",
    "qml/RigLayersPanel.qml|Slider|1",
    "qml/RigLayersPanel.qml|TextField|1",
    "qml/RigOptionsPanel.qml|ComboBox|1",
    "qml/RigOptionsPanel.qml|SpinBox|1",
    "qml/RigOptionsPanel.qml|TextField|1",
    "qml/RigPropsPanel.qml|Slider|1",
    "qml/RigPropsPanel.qml|TextField|1",
    "qml/ScriptConfiguration.qml|FloatSpinBox|1",
    "qml/ScriptConfiguration.qml|JGSpinBox|1",
    "qml/ScriptConfiguration.qml|JGTextField|1",
    "qml/ScriptConfiguration.qml|TooltipComboBox|3",
    "qml/SearchBox.qml|JGTextField|1",
    "qml/SectionHeading.qml|HelpMark|1",
    "qml/SensitivityWindow.qml|ItemDelegate|1",
    "qml/SensitivityWindow.qml|Slider|1",
    "qml/SensitivityWindow.qml|SpinBox|1",
    "qml/StatusPage.qml|ComboBox|1",
    "qml/TextInputDialog.qml|JGTextField|1",
    "qml/VJoySelector.qml|TooltipComboBox|2",
    "qml/WindowDeviceLibrary.qml|AbstractButton|1",
    "qml/WindowDrivers.qml|ComboBox|3",
    "qml/WindowDrivers.qml|SpinBox|1",
    "qml/WindowScreenSaverMode.qml|TextField|4",
    "qml/XboxDevice.qml|AbstractButton|1",
    "qml/XboxPadCard.qml|AbstractButton|1",
    "theme/Gremlin/Base/FloatSpinBox.qml|SpinBox|1",
    "theme/Gremlin/Compact/ComboBox.qml|TextField|1",
    "theme/Gremlin/Compact/FloatSpinBox.qml|SpinBox|1",
    "theme/Gremlin/Menus/CommandPalette.qml|TextField|1",
    "theme/Gremlin/Menus/ContextMenu.qml|TextField|2",
    "theme/Gremlin/Menus/DropdownPopup.qml|TextField|1",
];

fn wide_gaps() -> (std::collections::BTreeMap<String, Vec<String>>, usize) {
    let mut by_key: std::collections::BTreeMap<String, Vec<String>> = Default::default();
    let mut total = 0;
    for f in files("qml") {
        let text = fs::read_to_string(&f).unwrap_or_default();
        for x in scan_qml(&text).findings.into_iter().filter(|x| x.wide) {
            by_key
                .entry(format!("{}|{}", shown(&f), x.kind))
                .or_default()
                .push(format!("{}:{} {} ({})", shown(&f), x.line, x.kind, x.why));
            total += 1;
        }
    }
    (by_key, total)
}

#[test]
fn every_operable_control_kind_has_an_action_or_a_reason() {
    let allowed: HashMap<&str, usize> = WIDE_ALLOWED
        .iter()
        .filter_map(|e| {
            let (key, n) = e.rsplit_once('|')?;
            Some((key, n.parse().ok()?))
        })
        .collect();
    let (gaps, _) = wide_gaps();
    let mut bad = Vec::new();
    let mut lower = Vec::new();
    for (key, rows) in &gaps {
        let ok = allowed.get(key.as_str()).copied().unwrap_or(0);
        if rows.len() > ok {
            bad.extend(rows.iter().cloned());
        } else if rows.len() < ok {
            lower.push(format!("{key}|{} (was {ok})", rows.len()));
        }
    }
    for (key, ok) in &allowed {
        if !gaps.contains_key(*key) {
            lower.push(format!("{key} (was {ok}, now none)"));
        }
    }
    if !lower.is_empty() {
        println!("gaps closed, lower WIDE_ALLOWED:\n{}", lower.join("\n"));
    }
    assert!(
        bad.is_empty(),
        "{} operable control(s) (field, combo box, spin box, slider, delegate click, HelpMark) \
         have no `actionId` and no `noAction: \"<reason>\"` beyond the TEMP list (13 S127, to-do \
         216):\n{}",
        bad.len(),
        bad.join("\n")
    );
}

/// Prints every uncovered control of the widened coverage and the `WIDE_ALLOWED` lines for it.
#[test]
#[ignore = "prints the widened gap list"]
fn print_wide_gaps() {
    let (gaps, total) = wide_gaps();
    for rows in gaps.values() {
        for r in rows {
            println!("{r}");
        }
    }
    println!("---- {total} uncovered; WIDE_ALLOWED lines:");
    for (key, rows) in &gaps {
        println!("    \"{key}|{}\",", rows.len());
    }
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

/// Fails on the old code: `qml/XboxDevice.qml` set `actionId` on a plain `AbstractButton`,
/// which has no such property, so `Main.qml` failed to load and the program did not start.
#[test]
fn actionid_and_noaction_are_only_set_where_the_type_declares_them() {
    let mut paths = files("qml");
    collect(&repo().join("theme/GremlinStyle"), "qml", &mut paths);
    let sources: Vec<(String, String)> = paths
        .iter()
        .map(|p| (shown(p), fs::read_to_string(p).unwrap_or_default()))
        .collect();
    let mut reg = Registry::build(&sources);
    for module in ["Base", "Compact", "Menus", "Shared"] {
        let dir = format!("theme/Gremlin/{module}");
        reg.add_qmldir(
            &dir,
            &fs::read_to_string(repo().join(&dir).join("qmldir")).unwrap_or_default(),
        );
    }
    let mut bad = Vec::new();
    for (rel, text) in &sources {
        if rel.starts_with("theme/GremlinStyle/") {
            continue; // the styled controls' own definitions
        }
        for x in undeclared_props(&reg, rel, text) {
            bad.push(format!("{rel}:{} ({})", x.line, x.why));
        }
    }
    assert!(
        bad.is_empty(),
        "{} element(s) set an action property their type does not declare; the window fails \
         to load (\"Cannot assign to non-existent property\"). Declare it on the element \
         (`property string actionId: \"...\"`) or use a control that has it:\n{}",
        bad.len(),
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
            .filter(|f| !f.wide)
            .map(|f| format!("{} {}", f.kind, f.why))
            .collect()
    }

    /// The findings of the widened coverage (to-do 216) only.
    fn wide_why(text: &str) -> Vec<String> {
        scan_qml(&wrap(text))
            .findings
            .into_iter()
            .filter(|f| f.wide)
            .map(|f| f.kind)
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

    /// To-do 216: fields, combo boxes, spin boxes, sliders, wrappers of them, delegates, abstract
    /// buttons, the `?` mark and a dialog's stock buttons need an action or a reason; a label, a
    /// read-only field, a tab bar and a hover-only area do not. Fails on the old scan (these
    /// passed unseen).
    #[test]
    fn operable_control_kinds_are_checked_by_the_widened_scan() {
        let bare = "ComboBox { }\nTextField { }\nJGTextField { }\nFloatSpinBox { }\nSlider { }\n\
                    TooltipComboBox { }\nHelpMark { }\nItemDelegate { }\nAbstractButton { }";
        assert_eq!(wide_why(bare).len(), 9);
        assert!(why(bare).is_empty(), "the original check is unchanged");
        assert!(wide_why("Label { text: \"x\" }\nTabBar { }\nTextField { readOnly: true }").is_empty());
        assert!(wide_why("TextField { actionId: \"a.b\" }").is_empty());
        assert!(wide_why("ComboBox { noAction: \"The page decides the value.\" }").is_empty());
        assert_eq!(wide_why("MouseArea { onPressAndHold: pick() }").len(), 1);
        assert!(wide_why("MouseArea { hoverEnabled: true }").is_empty());
        assert_eq!(
            wide_why("Dialog { standardButtons: Dialog.Ok | Dialog.Cancel }"),
            vec!["standardButtons"]
        );
        assert!(wide_why("Dialog { standardButtons: Dialog.NoButton }").is_empty());
        // an inline component of a field type: its uses are the controls
        assert_eq!(wide_why("component Spin: SpinBox { }\nSpin { }").len(), 1);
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

    fn props(files: &[(&str, &str)], rel: &str, text: &str) -> Vec<String> {
        let mut all: Vec<(String, String)> = files
            .iter()
            .map(|(p, t)| ((*p).to_owned(), (*t).to_owned()))
            .collect();
        all.push((rel.to_owned(), text.to_owned()));
        let reg = Registry::build(&all);
        undeclared_props(&reg, rel, text)
            .into_iter()
            .map(|f| f.why)
            .collect()
    }

    const STYLED: (&str, &str) = (
        "theme/GremlinStyle/Button.qml",
        "import QtQuick.Templates as T\nT.Button {\n property string actionId: \"\"\n property string noAction: \"\"\n}\n",
    );
    const HEAD: &str = "import QtQuick\nimport QtQuick.Controls\nimport QtQuick.Templates as T\n";

    #[test]
    fn a_styled_button_has_the_action_properties() {
        let t = format!("{HEAD}Item {{\n Button {{ actionId: \"a.b\" }}\n Button {{ noAction: \"x y z\" }}\n}}\n");
        assert!(props(&[STYLED], "qml/A.qml", &t).is_empty());
    }

    /// Fails on the old code: nothing checked the type, so `AbstractButton { actionId: ... }`
    /// passed and the window failed to load.
    #[test]
    fn a_plain_abstract_button_or_template_has_none() {
        let t = format!("{HEAD}Item {{\n AbstractButton {{ actionId: \"a.b\" }}\n T.Button {{ noAction: \"x y z\" }}\n Rectangle {{ owner: x }}\n}}\n");
        assert_eq!(
            props(&[STYLED], "qml/A.qml", &t),
            vec![
                "actionId is not a property of AbstractButton".to_owned(),
                "noAction is not a property of T.Button".to_owned(),
                "owner is not a property of Rectangle".to_owned(),
            ]
        );
    }

    #[test]
    fn an_element_may_declare_the_property_itself() {
        let t = format!("{HEAD}Item {{\n MouseArea {{ property string actionId: \"a.b\"; onClicked: x() }}\n AbstractButton {{ property string noAction: \"x y z\" }}\n}}\n");
        assert!(props(&[STYLED], "qml/A.qml", &t).is_empty());
        let u = format!("{HEAD}Item {{\n MouseArea {{ actionId: \"a.b\"; onClicked: x() }}\n}}\n");
        assert_eq!(props(&[STYLED], "qml/A.qml", &u).len(), 1);
    }

    #[test]
    fn a_custom_component_that_declares_it_passes() {
        let bar = (
            "qml/UndoBar.qml",
            "import QtQuick\nRectangle {\n property string undoActionId: \"\"\n}\n",
        );
        // a file built on a styled control inherits its declarations
        let icon = (
            "qml/IconButton.qml",
            "import QtQuick.Controls\nButton {\n icon.source: \"\"\n}\n",
        );
        let compact = (
            "theme/Gremlin/Compact/RoundButton.qml",
            "import QtQuick.Templates as T\nT.RoundButton {\n property string actionId: \"\"\n}\n",
        );
        let t = "import QtQuick\nimport Gremlin.Compact as Compact\nItem {\n UndoBar { undoActionId: \"a.undo\" }\n IconButton { actionId: \"a.b\" }\n Compact.RoundButton { actionId: \"a.c\" }\n UndoBar { redoActionId: \"a.redo\" }\n}\n";
        assert_eq!(
            props(&[STYLED, bar, icon, compact], "qml/A.qml", t),
            vec!["redoActionId is not a property of UndoBar".to_owned()]
        );
        let inline = format!("{HEAD}Item {{\n component Link: AbstractButton {{ property string actionId: \"\" }}\n Link {{ actionId: \"a.b\" }}\n}}\n");
        assert!(props(&[STYLED], "qml/A.qml", &inline).is_empty());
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
