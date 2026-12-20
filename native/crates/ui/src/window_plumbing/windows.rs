// SPDX-License-Identifier: GPL-3.0-only

//! The control API's window calls' rules (13 S18, S25-S29; moved from
//! `gremlin/ui/control_windows.py`): how a window and an item are named, what `window.read`
//! lists, which item a name picks, and the error texts. No Qt: the windows and the shown
//! item tree come in as plain values ([`Win`], [`Item`]) from `src/window_plumbing.cpp`,
//! which also does the clicks, typing, closing and pictures.

use gremlin_core::pytext;

use super::titles;

/// What an item is, as `QObject::inherits` answers (bit flags).
pub mod class {
    pub const BUTTON: u32 = 1; // QQuickAbstractButton
    pub const MOUSE_AREA: u32 = 2; // QQuickMouseArea
    pub const TEXT_INPUT: u32 = 4; // QQuickTextInput
    pub const TEXT_EDIT: u32 = 8; // QQuickTextEdit
    pub const TEXT: u32 = 16; // QQuickText
    pub const SPIN_BOX: u32 = 32; // QQuickSpinBox
    pub const LOADER: u32 = 64; // QQuickLoader
}

/// One shown item (visible, opacity above 0) with its shown children.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Item {
    pub id: usize,
    pub classes: u32,
    pub object_name: String,
    /// `property("text")` when it is a string.
    pub text: Option<String>,
    pub read_only: bool,
    pub checkable: bool,
    pub checked: bool,
    pub enabled: bool,
    /// `property("placeholderText")` when it is a string.
    pub placeholder: Option<String>,
    /// The item's `actionId` property (S127), "" for none.
    pub action_id: String,
    /// The item's `noAction` property: why it has no action (S127), "" for none.
    pub no_action: String,
    pub children: Vec<Item>,
}

impl Item {
    fn is(&self, c: u32) -> bool {
        self.classes & c != 0
    }
}

/// `_plain`: a label as shown: mnemonic marks off, one line ("" for no text).
pub fn plain(text: Option<&str>) -> String {
    let Some(text) = text else {
        return String::new();
    };
    let marked = text.replace("&&", "\0").replace('&', "").replace('\0', "&");
    marked
        .split(pytext::is_space)
        .filter(|w| !w.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Button,
    Check,
    Field,
    Text,
}

impl Kind {
    pub fn as_str(self) -> &'static str {
        match self {
            Kind::Button => "button",
            Kind::Check => "check",
            Kind::Field => "field",
            Kind::Text => "text",
        }
    }
}

/// `_kind`.
pub fn kind(item: &Item) -> Option<Kind> {
    if item.is(class::BUTTON) {
        return Some(if item.checkable {
            Kind::Check
        } else {
            Kind::Button
        });
    }
    if item.is(class::MOUSE_AREA) && !item.object_name.is_empty() {
        return Some(Kind::Button);
    }
    if item.is(class::TEXT_INPUT) || item.is(class::TEXT_EDIT) {
        return Some(if item.read_only {
            Kind::Text
        } else {
            Kind::Field
        });
    }
    if item.is(class::TEXT) {
        return Some(Kind::Text);
    }
    None
}

/// The shown items under `root`, `root` first, each with its ancestors (nearest last).
pub fn walk(root: &Item) -> Vec<(&Item, Vec<&Item>)> {
    let mut out = Vec::new();
    let mut stack: Vec<(&Item, Vec<&Item>)> = vec![(root, Vec::new())];
    while let Some((it, up)) = stack.pop() {
        for child in it.children.iter().rev() {
            let mut chain = up.clone();
            chain.push(it);
            stack.push((child, chain));
        }
        out.push((it, up));
    }
    out
}

/// `_spin_box`: the spin box (the parent) whose number field this is.
fn spin_box<'a>(up: &[&'a Item]) -> Option<&'a Item> {
    up.last().copied().filter(|p| p.is(class::SPIN_BOX))
}

/// `_name`: the objectName; a spin box's number field goes by its spin box's name, or the
/// name of the item that holds the Loader that loads the spin box.
pub fn name(item: &Item, up: &[&Item]) -> String {
    if !item.object_name.is_empty() {
        return item.object_name.clone();
    }
    let Some(_box) = spin_box(up) else {
        return String::new();
    };
    let n = up.len();
    let spin = up[n - 1];
    if !spin.object_name.is_empty() {
        return spin.object_name.clone();
    }
    match n.checked_sub(2).map(|i| up[i]) {
        Some(holder) if holder.is(class::LOADER) => match n.checked_sub(3).map(|i| up[i]) {
            Some(outer) => outer.object_name.clone(),
            None => String::new(),
        },
        _ => String::new(),
    }
}

/// `_text_inside`: the item's text, or the first shown text inside it.
pub fn text_inside(item: &Item) -> String {
    let own = plain(item.text.as_deref());
    if !own.is_empty() {
        return own;
    }
    for (child, _) in walk(item).into_iter().skip(1) {
        if child.is(class::TEXT) {
            let text = plain(child.text.as_deref());
            if !text.is_empty() {
                return text;
            }
        }
    }
    String::new()
}

/// One `window.read` row: kind, name, text, enabled, then checked (a check) or
/// placeholder (a field), as Python's dict was ordered.
#[derive(Clone, Debug, PartialEq)]
pub struct Row {
    pub kind: Kind,
    pub name: String,
    pub text: String,
    pub enabled: bool,
    pub checked: Option<bool>,
    pub placeholder: Option<String>,
    /// The control's `actionId` ("" when none; S127) and whether it set `noAction` (S127).
    pub action: String,
    pub exempt: bool,
}

/// One `window.read` row of `item` (its ancestors `up`) as `kind`.
pub fn row(item: &Item, up: &[&Item], kind: Kind) -> Row {
    Row {
        kind,
        name: name(item, up),
        text: if matches!(kind, Kind::Button | Kind::Check) {
            text_inside(item)
        } else {
            plain(item.text.as_deref())
        },
        enabled: item.enabled,
        checked: (kind == Kind::Check).then_some(item.checked),
        placeholder: (kind == Kind::Field).then(|| plain(item.placeholder.as_deref())),
        action: item.action_id.clone(),
        exempt: !item.no_action.is_empty(),
    }
}

/// Whether a row of `kind` is listed (S115): a text row needs text or an objectName; every
/// other kind is always listed.
pub fn listed(item: &Item, row: &Row) -> bool {
    row.kind != Kind::Text || !row.text.is_empty() || !item.object_name.is_empty()
}

/// `read_items`: the shown text, buttons, checks and fields in item order; text inside a
/// button or field belongs to it.
pub fn read_items(root: &Item) -> Vec<Row> {
    let mut rows = Vec::new();
    let mut stack: Vec<(&Item, Vec<&Item>)> = vec![(root, Vec::new())];
    while let Some((it, up)) = stack.pop() {
        if let Some(k) = kind(it) {
            let r = row(it, &up, k);
            if listed(it, &r) {
                rows.push(r);
            }
            if k != Kind::Text {
                continue;
            }
        }
        for child in it.children.iter().rev() {
            let mut chain = up.clone();
            chain.push(it);
            stack.push((child, chain));
        }
    }
    rows
}

/// A call's error: its one-line text and its control API code.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CallError {
    pub text: String,
    pub code: &'static str,
}

fn err(text: String, code: &'static str) -> CallError {
    CallError { text, code }
}

/// `_q`: a name as messages quote it.
pub fn q(name: &str) -> String {
    format!("'{name}'")
}

/// `_pick`: the one shown item of `kinds` named `wanted` (objectName first, then its text;
/// a field: its placeholder text), any case; its id.
pub fn pick(
    root: &Item,
    wanted: &str,
    kinds: &[Kind],
    what: &str,
    window_title: &str,
) -> Result<usize, CallError> {
    let want = pytext::strip(wanted);
    let items: Vec<(&Item, Vec<&Item>)> = walk(root)
        .into_iter()
        .filter(|(it, _)| kind(it).is_some_and(|k| kinds.contains(&k)))
        .collect();
    let mut by_id: Vec<&Item> = items
        .iter()
        .filter(|(it, up)| name(it, up) == want)
        .map(|(it, _)| *it)
        .collect();
    if by_id.is_empty() {
        let low = pytext::casefold(want);
        by_id = items
            .iter()
            .filter(|(it, _)| {
                let label = if kind(it) == Some(Kind::Field) {
                    plain(it.placeholder.as_deref())
                } else {
                    text_inside(it)
                };
                pytext::casefold(&label) == low
            })
            .map(|(it, _)| *it)
            .collect();
    }
    match by_id.len() {
        1 => Ok(by_id[0].id),
        0 => Err(err(
            format!("No {what} {} in {}.", q(wanted), q(window_title)),
            "not_found",
        )),
        n => Err(err(
            format!(
                "{n} {what}s called {} in {}; name one by its objectName.",
                q(wanted),
                q(window_title)
            ),
            "not_found",
        )),
    }
}

/// One of the program's titled QML windows.
#[derive(Clone, Debug, PartialEq)]
pub struct Win {
    pub id: usize,
    pub title: String,
    pub visible: bool,
}

/// `_windows`: the QML windows whose title is not blank.
pub fn titled(all: Vec<Win>) -> Vec<Win> {
    all.into_iter()
        .filter(|w| !pytext::strip(&w.title).is_empty())
        .collect()
}

/// `_names`: every way a window may be named, casefolded.
fn names(title: &str, program: &str) -> Vec<String> {
    let title = pytext::strip(title);
    let unsaved = pytext::strip(title.strip_prefix("* ").unwrap_or(title));
    [
        title.to_owned(),
        unsaved.to_owned(),
        titles::format_title(title, program),
    ]
    .iter()
    .filter(|n| !n.is_empty())
    .map(|n| pytext::casefold(n))
    .collect()
}

/// `find_window`: the window called `wanted` (any case); a shown one before a hidden one,
/// then a title starting with it when only one does.
pub fn find_window(windows: &[Win], wanted: &str, program: &str) -> Result<usize, CallError> {
    let want = pytext::casefold(pytext::strip(wanted));
    let mut exact: Vec<&Win> = windows
        .iter()
        .filter(|w| names(&w.title, program).contains(&want))
        .collect();
    if exact.is_empty() {
        exact = windows
            .iter()
            .filter(|w| {
                names(&w.title, program)
                    .iter()
                    .any(|n| n.starts_with(&want))
            })
            .collect();
    }
    let shown: Vec<&Win> = exact.iter().copied().filter(|w| w.visible).collect();
    let found = if shown.is_empty() { exact } else { shown };
    match found.len() {
        1 => Ok(found[0].id),
        0 => Err(err(format!("No window called {}.", q(wanted)), "not_found")),
        n => {
            let mut set: Vec<&str> = found.iter().map(|w| w.title.as_str()).collect();
            set.sort_unstable();
            set.dedup();
            let titles = set.iter().map(|t| q(t)).collect::<Vec<_>>().join(", ");
            Err(err(
                format!("{n} windows match {}: {titles}.", q(wanted)),
                "not_found",
            ))
        }
    }
}

/// `_kept`: whether the field shows `text` (a spin box's field: the same number, however it
/// formats it).
pub fn kept(shown: Option<&str>, text: &str, in_spin_box: bool) -> bool {
    let shown = plain(shown);
    if shown == plain(Some(text)) {
        return true;
    }
    if !in_spin_box {
        return false;
    }
    match (
        py_float(&shown.replace(',', "")),
        py_float(&text.replace(',', "")),
    ) {
        (Some(a), Some(b)) => a == b,
        _ => false,
    }
}

/// Python's `float(text)` for the texts a field holds: None where it raised ValueError.
pub fn py_float(text: &str) -> Option<f64> {
    let t = pytext::strip(text).replace('_', "");
    if t.is_empty() || text.contains("__") || pytext::strip(text).starts_with('_') {
        return None;
    }
    let lower = t.to_ascii_lowercase();
    let body = lower.trim_start_matches(['+', '-']);
    match body {
        "inf" | "infinity" | "nan" => return t.parse::<f64>().ok().or(Some(f64::NAN)),
        _ => {}
    }
    if body
        .chars()
        .any(|c| !(c.is_ascii_digit() || matches!(c, '.' | 'e' | '+' | '-')))
    {
        return None;
    }
    t.parse::<f64>().ok()
}
