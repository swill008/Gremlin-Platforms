// SPDX-License-Identifier: GPL-3.0-only

//! The Health window's rules (D-01-HEALTH layer 3, 01 S197; moved from
//! `gremlin/ui/health_model.py`): Look in (All profiles / This profile only), the four checks
//! as tick boxes with counts, the rows with a ticked problem grouped profile -> device as
//! one flat list (header rows and result rows), the picked lines (Ctrl/Shift), the Why
//! panel's facts, Copy as text, and Remove binding... / Change target... / Undo.
//!
//! No Qt. The check names and labels are `gremlin_core::health`'s; the rows are the search
//! index's, read as [`WindowRow`] (Search's); the findings and counts come from the program
//! (`gremlin.health` is still Python's while the index is) through [`HealthBackend`], with
//! the binding edits and their Undo records (`gremlin.binding_edit`), the clipboard, the
//! index and the open profile's re-reading. A call returns [`Changes`]: the signals the
//! Python model emitted, in the order it emitted them (the model emits them the same way),
//! and what to do with its one timer.

use std::collections::{BTreeMap, BTreeSet, HashSet};
use std::sync::{Arc, Mutex};

use gremlin_core::health as core_health;
use gremlin_core::pytext::casefold;
use serde_json::{json, Map, Value};

use crate::search_window::{
    input_type_name, Arm, EditFailure, Refused, UndoOutcome, WindowRow, REFUSED_GENERIC,
    REFUSED_TITLE, ROW_FIELDS, USER_ROLE, VJOY_TAG,
};

/// Open-profile notices wait this long before the index rebuilds it (ms).
pub const REBUILD_MS: i32 = 300;

pub const LOOK_IN: [&str; 2] = ["all", "this"];
pub const DEFAULT_LOOK_IN: &str = "this";

/// The Look in choices as the window names them.
pub fn look_in_label(name: &str) -> &'static str {
    match name {
        "all" => "All profiles",
        _ => "This profile only",
    }
}

/// Menu places a fix text may name -> the command that opens them. A new place adds its
/// line here.
pub const FIX_LINKS: [(&str, &str); 6] = [
    ("Tools \u{203a} Drivers", "tools.drivers"),
    ("Tools \u{203a} Xbox Setup", "tools.xboxSetup"),
    ("Tools \u{203a} HidHide", "tools.hidhide"),
    ("Tools \u{203a} Input Module Setup", "tools.configureInput"),
    (
        "Tools \u{203a} Output Module Setup",
        "tools.configureOutput",
    ),
    ("Tools \u{203a} Device Library", "tools.deviceLibrary"),
];

/// The first six roles; the row facts follow, then [`TAIL_ROLES`].
const HEAD_ROLES: [&str; 6] = ["rowKind", "title", "count", "folded", "groupKey", "depth"];
const TAIL_ROLES: [&str; 7] = [
    "checks",
    "notFound",
    "why",
    "notPlugged",
    "usedTwice",
    "reasons",
    "selected",
];

/// The `SearchRow` fields shown as roles (Health's: no `kinds`).
fn row_fields() -> impl Iterator<Item = (&'static str, &'static str)> {
    ROW_FIELDS.iter().copied().filter(|(f, _)| *f != "kinds")
}

/// All role names, in the order of their ids (`UserRole + 1 + index`).
pub fn roles() -> Vec<&'static str> {
    let mut out: Vec<&'static str> = HEAD_ROLES.to_vec();
    out.extend(row_fields().map(|(_, name)| name));
    out.extend(TAIL_ROLES);
    out
}

/// Python `html.escape(text, quote=False)`.
fn escape(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

/// A fix text as rich text: the places it names ([`FIX_LINKS`]) as links whose href is the
/// command that opens them.
pub fn fix_html(text: &str) -> String {
    let mut out = escape(text);
    for (name, command) in FIX_LINKS {
        let shown = escape(name);
        out = out.replace(&shown, &format!("<a href=\"{command}\">{shown}</a>"));
    }
    out
}

/// A check's label (`labels.get(check, check)`).
fn label_of(check: &str) -> String {
    if core_health::CHECKS.contains(&check) {
        core_health::label(check).to_owned()
    } else {
        check.to_owned()
    }
}

/// One problem on one row (`gremlin.health.Finding`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HealthFinding {
    pub check: String,
    pub why: String,
    pub fix: String,
    /// "Not linked": the path as it came and the arguments ("" for the other checks).
    pub detail: String,
    /// "Not linked": the path as it came, marked ("" for the other checks): where Link… opens.
    pub path: String,
}

/// A row as one line of text (Copy as text): where, what, and why.
pub fn row_line(row: &WindowRow, reasons: &[String]) -> String {
    let mut name = row.input_label.clone();
    if !row.custom_name.is_empty() {
        name = format!("{} ({})", row.custom_name, row.input_label);
    }
    let parts: Vec<&str> = [
        row.source_name.as_str(),
        row.device_name.as_str(),
        row.mode.as_str(),
        name.as_str(),
    ]
    .into_iter()
    .filter(|p| !p.is_empty())
    .collect();
    let mut line = parts.join(" \u{203a} ");
    if !row.text.is_empty() {
        line.push_str(&format!(": {}", row.text));
    }
    if !row.targets.is_empty() {
        line.push_str(&format!(" \u{2192} {}", row.targets.join(", ")));
    }
    if !reasons.is_empty() {
        line.push_str(&format!(" \u{b7} {}", reasons.join(" ")));
    }
    line
}

/// A picked line's identity across relayouts (`_row_id`).
fn row_id(row: &WindowRow) -> String {
    json!([
        row.source,
        row.source_path,
        row.device_guid,
        row.mode,
        row.input_type,
        row.input_id,
        row.binding_index,
        row.path,
        row.inherited_from,
        row.action_tag,
    ])
    .to_string()
}

// ---------------------------------------------------------------- backend

/// What the Health window needs from the program (Python's index, `gremlin.health`,
/// `shared_state`, `binding_edit` and the clipboard).
pub trait HealthBackend: Send + Sync {
    /// `search_index().rows()` (nothing when there is no index yet).
    fn rows(&self) -> Vec<Arc<WindowRow>>;
    /// `health.findings(row)` of each row (none for a row health can't read).
    fn findings(&self, rows: &[Arc<WindowRow>]) -> Vec<Vec<HealthFinding>>;
    /// `health.counts(rows)`: check -> number of rows (`None` when it can't be told).
    fn counts(&self, rows: &[Arc<WindowRow>]) -> Option<BTreeMap<String, i64>>;
    /// Text on the clipboard (the GUI thread only).
    fn set_clipboard(&self, text: &str);
    /// `binding_edit.device_name(guid)`; `None` when it can't say.
    fn device_name(&self, guid: &str) -> Option<String>;
    /// Whether Open can go to the device's page: it is plugged in, or it has a module here
    /// (03 S151, D-OFFLINE-EDIT).
    fn can_open(&self, guid: &str, name: &str) -> bool;
    /// `binding_edit.describe(row)`.
    fn describe(&self, row: &WindowRow) -> String;
    /// `binding_edit.remove_binding(row)`; the backend keeps the record for the change.
    fn remove_binding(&self, row: &WindowRow) -> Result<(), EditFailure>;
    /// Link… of a "Not linked" line: writes the picked file's path into the row's program or
    /// profile in the open profile; the backend keeps the record for the change.
    fn link_file(&self, row: &WindowRow, path: &str) -> Result<(), EditFailure>;
    /// `binding_edit.change_vjoy_target(row, vjoy_id, kind, control)`.
    fn change_vjoy_target(
        &self,
        row: &WindowRow,
        vjoy_id: i64,
        kind: &str,
        control: i64,
    ) -> Result<(), EditFailure>;
    /// A change ended: what was done is kept as one Undo entry (nothing done, nothing kept).
    fn finish_edits(&self);
    /// Undo lasts until the profile is saved or closed.
    fn can_undo(&self) -> bool;
    /// Takes back the last change, all its lines.
    fn undo(&self) -> UndoOutcome;
    /// Index the open profile again (`_rebuild_open`).
    fn rebuild_open(&self);
    /// A window opens: follows device changes, the index (read again, the open profile and
    /// the other sources) and Health's results.
    fn follow(&self) {}
    /// A window closes: stops following Health's results.
    fn unfollow(&self) {}
}

static BACKEND: Mutex<Option<Arc<dyn HealthBackend>>> = Mutex::new(None);

/// Installs the backend (replaces an earlier one).
pub fn set_backend(backend: Arc<dyn HealthBackend>) {
    *BACKEND.lock().unwrap_or_else(|e| e.into_inner()) = Some(backend);
}

/// The installed backend, if any.
pub fn backend() -> Option<Arc<dyn HealthBackend>> {
    BACKEND.lock().unwrap_or_else(|e| e.into_inner()).clone()
}

// ---------------------------------------------------------------- results

/// What the model emits, in the order the Python model emitted it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Sig {
    LookIn,
    Checks,
    Results,
    Selection,
    Undo,
    /// The list was rebuilt (`beginResetModel` / `endResetModel`; call
    /// [`HealthWindow::commit`] between).
    Reset,
    /// `dataChanged` over every row for the `selected` role (only when there are rows).
    SelectedData,
    /// An edit or Undo was refused: the box's title and text.
    Refused(Refused),
}

/// What a call changed: the signals in order, and what the rebuild timer should do.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Changes {
    pub signals: Vec<Sig>,
    pub rebuild_timer: Option<Arm>,
}

impl Changes {
    fn one(sig: Sig) -> Changes {
        Changes {
            signals: vec![sig],
            rebuild_timer: None,
        }
    }
}

/// One row of the flat list.
#[derive(Clone, Debug)]
pub enum Item {
    /// "profile" or "device".
    Header {
        kind: &'static str,
        title: String,
        count: i64,
        folded: bool,
        key: String,
        depth: i64,
    },
    Result {
        row: Arc<WindowRow>,
        found: Vec<HealthFinding>,
        key: String,
        selected: bool,
    },
}

impl Item {
    fn title(&self) -> String {
        match self {
            Item::Header { title, .. } => title.clone(),
            Item::Result { row, .. } => {
                if row.custom_name.is_empty() {
                    row.input_label.clone()
                } else {
                    row.custom_name.clone()
                }
            }
        }
    }

    /// The row's roles as a map (`get`).
    pub fn plain(&self) -> Map<String, Value> {
        let mut map = Map::new();
        for name in roles() {
            if let Some(value) = self.role(name) {
                map.insert(name.to_owned(), value);
            }
        }
        map
    }

    /// One role's value; `None` for a role the row doesn't carry (a header's fact roles).
    pub fn role(&self, name: &str) -> Option<Value> {
        match self {
            Item::Header {
                kind,
                count,
                folded,
                key,
                depth,
                ..
            } => Some(match name {
                "rowKind" => json!(kind),
                "title" => json!(self.title()),
                "count" => json!(count),
                "folded" => json!(folded),
                "groupKey" => json!(key),
                "depth" => json!(depth),
                _ => return None,
            }),
            Item::Result {
                row,
                found,
                key,
                selected,
            } => {
                let has = |check: &str| found.iter().any(|f| f.check == check);
                Some(match name {
                    "rowKind" => json!("result"),
                    "title" => json!(self.title()),
                    "count" => json!(0),
                    "folded" => json!(false),
                    "groupKey" => json!(key),
                    "depth" => json!(2),
                    "checks" => json!(found.iter().map(|f| &f.check).collect::<Vec<_>>()),
                    "notFound" => json!(has("notFound")),
                    "why" => json!(found
                        .iter()
                        .find(|f| f.check == "notFound")
                        .map_or("", |f| f.why.as_str())),
                    "notPlugged" => json!(has("notPlugged")),
                    "usedTwice" => json!(has("usedTwice")),
                    "reasons" => json!(found.iter().map(|f| &f.why).collect::<Vec<_>>()),
                    "selected" => json!(selected),
                    other => {
                        let (field, _) = row_fields().find(|(_, n)| *n == other)?;
                        row.qml(field)
                    }
                })
            }
        }
    }

    fn result_row(&self) -> Option<&Arc<WindowRow>> {
        match self {
            Item::Result { row, .. } => Some(row),
            Item::Header { .. } => None,
        }
    }
}

type Pair = (Arc<WindowRow>, Vec<HealthFinding>);
/// A profile's lines: its key (source, path), the row that names it, its devices.
type ProfileGroup = (
    (String, String),
    Arc<WindowRow>,
    Vec<((String, String), Vec<Pair>)>,
);

/// The window's state (the Python model's fields).
pub struct HealthWindow {
    pub look_in: String,
    checks_on: BTreeSet<String>,
    folded: HashSet<String>,
    rows: Vec<Item>,
    /// The list `layout` worked out, waiting for the model to announce the reset
    /// ([`HealthWindow::commit`]).
    staged: Option<Vec<Item>>,
    counts: BTreeMap<String, i64>,
    problem_count: i64,
    /// Lines that wait to be linked (no fault, counted by themselves).
    unlinked_count: i64,
    profile_count: i64,
    selected: HashSet<String>,
    anchor: i64,
    pub closed: bool,
}

impl Default for HealthWindow {
    fn default() -> Self {
        HealthWindow {
            look_in: DEFAULT_LOOK_IN.into(),
            checks_on: core_health::CHECKS
                .iter()
                .map(|c| (*c).to_owned())
                .collect(),
            folded: HashSet::new(),
            rows: Vec::new(),
            staged: None,
            counts: BTreeMap::new(),
            problem_count: 0,
            unlinked_count: 0,
            profile_count: 0,
            selected: HashSet::new(),
            anchor: -1,
            closed: false,
        }
    }
}

impl HealthWindow {
    /// `__init__`: follow the program, then show the results.
    pub fn start(&mut self, be: &dyn HealthBackend) -> Changes {
        be.follow();
        self.run(be)
    }

    /// The model announced the reset: the staged list is the list.
    pub fn commit(&mut self) {
        if let Some(rows) = self.staged.take() {
            self.rows = rows;
        }
    }

    pub fn row_count(&self) -> usize {
        self.rows.len()
    }

    /// `data`: one role of one row (`None`: no such role on this row).
    pub fn data(&self, row: usize, role: i32) -> Option<Value> {
        let name = *roles().get(usize::try_from(role - USER_ROLE - 1).ok()?)?;
        self.rows.get(row)?.role(name)
    }

    // ---- Look in and the checks

    /// `scopes`: [{name, label}].
    pub fn scopes() -> Value {
        Value::Array(
            LOOK_IN
                .iter()
                .map(|n| json!({"name": n, "label": look_in_label(n)}))
                .collect(),
        )
    }

    /// `lookIn = value`.
    pub fn set_look_in(&mut self, be: &dyn HealthBackend, value: &str) -> Changes {
        if LOOK_IN.contains(&value) && value != self.look_in {
            self.look_in = value.to_owned();
            let mut changes = Changes::one(Sig::LookIn);
            changes.signals.extend(self.run(be).signals);
            return changes;
        }
        Changes::default()
    }

    /// `checks`: [{name, label, on, count}] in the order shown.
    pub fn checks(&self) -> Value {
        Value::Array(
            core_health::CHECKS
                .iter()
                .map(|name| {
                    json!({
                        "name": name,
                        "label": label_of(name),
                        "on": self.checks_on.contains(*name),
                        "count": self.counts.get(*name).copied().unwrap_or(0),
                    })
                })
                .collect(),
        )
    }

    /// `setCheck`.
    pub fn set_check(&mut self, be: &dyn HealthBackend, name: &str, on: bool) -> Changes {
        if !core_health::CHECKS.contains(&name) {
            return Changes::default();
        }
        let before = self.checks_on.clone();
        if on {
            self.checks_on.insert(name.to_owned());
        } else {
            self.checks_on.remove(name);
        }
        if before != self.checks_on {
            return self.run(be);
        }
        Changes::default()
    }

    // ---- The results

    fn in_scope(&self, rows: Vec<Arc<WindowRow>>) -> Vec<Arc<WindowRow>> {
        if self.look_in == "this" {
            return rows.into_iter().filter(|r| r.source == "open").collect();
        }
        // The open profile stands for its file; the Device Library is not a profile.
        let open_paths: HashSet<String> = rows
            .iter()
            .filter(|r| r.source == "open")
            .map(|r| r.source_path.clone())
            .collect();
        rows.into_iter()
            .filter(|r| {
                r.source != "library"
                    && !(r.source == "profile" && open_paths.contains(&r.source_path))
            })
            .collect()
    }

    /// `_run`: read the rows, count, keep the lines with a ticked problem and lay them out.
    pub fn run(&mut self, be: &dyn HealthBackend) -> Changes {
        let rows = self.in_scope(be.rows());
        self.counts = be.counts(&rows).unwrap_or_default();
        let all = be.findings(&rows);
        let mut shown: Vec<Pair> = Vec::new();
        for (row, found) in rows.iter().zip(all) {
            let found: Vec<HealthFinding> = found
                .into_iter()
                .filter(|f| self.checks_on.contains(&f.check))
                .collect();
            if !found.is_empty() {
                shown.push((row.clone(), found));
            }
        }
        let waiting = |found: &[HealthFinding]| found.iter().all(|f| f.check == "notLinked");
        self.problem_count = shown.iter().filter(|(_, f)| !waiting(f)).count() as i64;
        self.unlinked_count = shown
            .iter()
            .filter(|(_, f)| f.iter().any(|f| f.check == "notLinked"))
            .count() as i64;
        self.profile_count = shown
            .iter()
            .map(|(r, _)| (r.source.clone(), r.source_path.clone()))
            .collect::<HashSet<_>>()
            .len() as i64;
        let mut changes = self.layout(shown);
        changes.signals.push(Sig::Checks);
        changes
    }

    fn header(&self, kind: &'static str, title: &str, key: &str, depth: i64, count: i64) -> Item {
        Item::Header {
            kind,
            title: title.to_owned(),
            count,
            folded: self.folded.contains(key),
            key: key.to_owned(),
            depth,
        }
    }

    fn layout(&mut self, shown: Vec<Pair>) -> Changes {
        // Groups keep the order their first line came in (Python dicts).
        let mut groups: Vec<ProfileGroup> = Vec::new();
        for pair in shown {
            let row = pair.0.clone();
            let profile_key = (row.source.clone(), row.source_path.clone());
            let at = match groups.iter().position(|g| g.0 == profile_key) {
                Some(at) => {
                    // The last line seen names the profile.
                    groups[at].1 = row.clone();
                    at
                }
                None => {
                    groups.push((profile_key, row.clone(), Vec::new()));
                    groups.len() - 1
                }
            };
            let device_key = (row.device_guid.clone(), row.device_name.clone());
            let devices = &mut groups[at].2;
            match devices.iter().position(|d| d.0 == device_key) {
                Some(d) => devices[d].1.push(pair),
                None => devices.push((device_key, vec![pair])),
            }
        }
        let source_order = |source: &str| match source {
            "open" => 0,
            "profile" => 1,
            _ => 2,
        };
        groups.sort_by_cached_key(|g| (source_order(&g.0 .0), casefold(&g.1.source_name)));
        let mut flat: Vec<Item> = Vec::new();
        for ((source, path), first, mut devices) in groups {
            let pkey = format!("{source}|{path}");
            let mut title = first.source_name.clone();
            if first.source == "open" {
                title = format!("{title} (open)");
            }
            let total: usize = devices.iter().map(|d| d.1.len()).sum();
            flat.push(self.header("profile", &title, &pkey, 0, total as i64));
            if self.folded.contains(&pkey) {
                continue;
            }
            devices.sort_by_cached_key(|d| casefold(&d.0 .1));
            for ((guid, device_name), pairs) in devices {
                let dkey = format!("{pkey}|{guid}");
                flat.push(self.header("device", &device_name, &dkey, 1, pairs.len() as i64));
                if self.folded.contains(&dkey) {
                    continue;
                }
                for (row, found) in pairs {
                    flat.push(Item::Result {
                        selected: self.selected.contains(&row_id(&row)),
                        row,
                        found,
                        key: dkey.clone(),
                    });
                }
            }
        }
        let live: HashSet<String> = flat
            .iter()
            .filter_map(|i| i.result_row().map(|r| row_id(r)))
            .collect();
        self.selected.retain(|id| live.contains(id));
        self.staged = Some(flat);
        self.anchor = -1;
        Changes {
            signals: vec![Sig::Reset, Sig::Results, Sig::Selection],
            rebuild_timer: None,
        }
    }

    pub fn problem_count(&self) -> i64 {
        self.problem_count
    }

    pub fn profile_count(&self) -> i64 {
        self.profile_count
    }

    /// `statusText`: "N problem(s) in N profile(s)"; with files that wait to be linked:
    /// "N problem(s) and N file(s) not linked in N profile(s)" (01 S208).
    pub fn status_text(&self) -> String {
        let (n, p) = (self.problem_count, self.profile_count);
        let problems = if n == 1 { "problem" } else { "problems" };
        let profiles = if p == 1 { "profile" } else { "profiles" };
        match self.unlinked_count {
            0 => format!("{n} {problems} in {p} {profiles}"),
            u => format!(
                "{n} {problems} and {u} {} not linked in {p} {profiles}",
                if u == 1 { "file" } else { "files" }
            ),
        }
    }

    /// `toggleFold`.
    pub fn toggle_fold(&mut self, be: &dyn HealthBackend, row: i64) -> Changes {
        let Some(Item::Header { key, .. }) =
            usize::try_from(row).ok().and_then(|i| self.rows.get(i))
        else {
            return Changes::default();
        };
        let key = key.clone();
        if !self.folded.remove(&key) {
            self.folded.insert(key);
        }
        self.run(be)
    }

    // ---- Rows for QML

    fn found(&self, row: i64) -> Option<&Arc<WindowRow>> {
        self.rows.get(usize::try_from(row).ok()?)?.result_row()
    }

    /// `get`: one row's roles as a map ({} for no such row).
    pub fn plain(&self, row: i64) -> Map<String, Value> {
        usize::try_from(row)
            .ok()
            .and_then(|i| self.rows.get(i))
            .map(Item::plain)
            .unwrap_or_default()
    }

    /// `why`: {title, findings: [{check, label, why, fix, fixHtml}]} ({} for a line that
    /// isn't a result); a file to link also has {detail, path, canLink}.
    pub fn why(&self, row: i64) -> Value {
        let Some(i) = usize::try_from(row).ok() else {
            return json!({});
        };
        match self.rows.get(i) {
            Some(item @ Item::Result { found, .. }) => json!({
                "title": item.title(),
                "findings": found.iter().map(|f| {
                    let mut doc = json!({
                        "check": f.check,
                        "label": label_of(&f.check),
                        "why": f.why,
                        "fix": f.fix,
                        "fixHtml": fix_html(&f.fix),
                    });
                    if f.check == "notLinked" {
                        doc["detail"] = json!(f.detail);
                        doc["path"] = json!(f.path);
                        doc["canLink"] = json!(true);
                    }
                    doc
                }).collect::<Vec<_>>(),
            }),
            _ => json!({}),
        }
    }

    // ---- Picking lines (Ctrl+click, Shift+click)

    fn result_rows(&self) -> Vec<usize> {
        (0..self.rows.len())
            .filter(|i| self.rows[*i].result_row().is_some())
            .collect()
    }

    /// `select`: click: only this line; Ctrl: add or take it away; Shift: every line from
    /// the last clicked one to this one.
    pub fn select(&mut self, row: i64, ctrl: bool, shift: bool) -> Changes {
        let Some(found) = self.found(row) else {
            return Changes::default();
        };
        let key = row_id(found);
        if shift && self.anchor >= 0 {
            let (low, high) = if self.anchor <= row {
                (self.anchor, row)
            } else {
                (row, self.anchor)
            };
            let span: HashSet<String> = self
                .result_rows()
                .into_iter()
                .filter(|i| low <= *i as i64 && *i as i64 <= high)
                .filter_map(|i| self.rows[i].result_row().map(|r| row_id(r)))
                .collect();
            self.selected = if ctrl {
                self.selected.union(&span).cloned().collect()
            } else {
                span
            };
        } else if ctrl {
            if !self.selected.remove(&key) {
                self.selected.insert(key);
            }
            self.anchor = row;
        } else {
            self.selected = HashSet::from([key]);
            self.anchor = row;
        }
        self.selection_shown()
    }

    /// `clearSelection`.
    pub fn clear_selection(&mut self) -> Changes {
        self.selected.clear();
        self.anchor = -1;
        self.selection_shown()
    }

    fn selection_shown(&mut self) -> Changes {
        for item in &mut self.rows {
            if let Item::Result { row, selected, .. } = item {
                *selected = self.selected.contains(&row_id(row));
            }
        }
        let mut signals = Vec::new();
        if !self.rows.is_empty() {
            signals.push(Sig::SelectedData);
        }
        signals.push(Sig::Selection);
        Changes {
            signals,
            rebuild_timer: None,
        }
    }

    fn selected_rows(&self) -> Vec<usize> {
        self.result_rows()
            .into_iter()
            .filter(|i| matches!(self.rows[*i], Item::Result { selected: true, .. }))
            .collect()
    }

    /// `selectedRows`.
    pub fn selected_row_numbers(&self) -> Vec<i64> {
        self.selected_rows().into_iter().map(|i| i as i64).collect()
    }

    /// `selectedCount`.
    pub fn selected_count(&self) -> i64 {
        self.selected_rows().len() as i64
    }

    fn picked(&self) -> Vec<Arc<WindowRow>> {
        self.selected_rows()
            .into_iter()
            .filter_map(|i| self.rows[i].result_row().cloned())
            .collect()
    }

    // ---- Copy, Open

    /// `copyText`: the picked lines as text (one per line), also on the clipboard.
    pub fn copy_text(&self, be: &dyn HealthBackend) -> String {
        let lines: Vec<String> = self
            .selected_rows()
            .into_iter()
            .filter_map(|i| match &self.rows[i] {
                Item::Result { row, found, .. } => {
                    let reasons: Vec<String> = found.iter().map(|f| f.why.clone()).collect();
                    Some(row_line(row, &reasons))
                }
                Item::Header { .. } => None,
            })
            .collect();
        let text = lines.join("\n");
        if !text.is_empty() {
            be.set_clipboard(&text);
        }
        text
    }

    /// `openMessage`: why Open can't go to the row's page ("" when it can).
    pub fn open_message(&self, be: &dyn HealthBackend, row: i64) -> String {
        let Some(Item::Result {
            row: found,
            found: facts,
            ..
        }) = usize::try_from(row).ok().and_then(|i| self.rows.get(i))
        else {
            return String::new();
        };
        if !facts.iter().any(|f| f.check == "notPlugged")
            || be.can_open(&found.device_guid, &found.device_name)
        {
            return String::new();
        }
        let mut name = found.device_name.clone();
        if let Some(given) = be.device_name(&found.device_guid) {
            if !given.is_empty() {
                name = given;
            }
        }
        format!(
            "{name} isn't plugged in, so its page can't open. Use Remove binding\u{2026} or \
             Change target\u{2026} here, or plug it in."
        )
    }

    // ---- Fixing bindings (01 S195 edits, S197 several at once, one Undo)

    fn editable(row: &WindowRow) -> bool {
        row.source == "open" && !row.action_tag.is_empty()
    }

    /// `fixes`: (remove, changeTarget) for the picked lines: Remove binding... when every
    /// picked line is an action of the open profile; Change target... for one picked Map to
    /// vJoy line.
    fn fix_flags(&self) -> (bool, bool) {
        let picked = self.picked();
        let remove = !picked.is_empty() && picked.iter().all(|r| Self::editable(r));
        let change =
            picked.len() == 1 && Self::editable(&picked[0]) && picked[0].action_tag == VJOY_TAG;
        (remove, change)
    }

    /// `fixes`: {remove, changeTarget}.
    pub fn fixes(&self) -> Value {
        let (remove, change) = self.fix_flags();
        json!({"remove": remove, "changeTarget": change})
    }

    /// `removeQuestion`.
    pub fn remove_question(&self, be: &dyn HealthBackend) -> String {
        if !self.fix_flags().0 {
            return String::new();
        }
        let picked = self.picked();
        if picked.len() > 1 {
            return format!("Remove {} bindings?", picked.len());
        }
        format!("Remove {}?", be.describe(&picked[0]))
    }

    /// `removeSelected`: removes the picked lines' actions, as one change (one Undo). The
    /// last action of a binding goes first, so the others keep their places.
    pub fn remove_selected(&mut self, be: &dyn HealthBackend) -> (bool, Changes) {
        if !self.fix_flags().0 {
            return (false, Changes::default());
        }
        let mut picked = self.picked();
        picked.sort_by(|a, b| (b.binding_index, &b.path).cmp(&(a.binding_index, &a.path)));
        self.edited(be, picked, |be, row| be.remove_binding(row))
    }

    /// Link… on the line `row`: its program or profile becomes the file at `path`, as one
    /// change (one Undo).
    pub fn link_file(&mut self, be: &dyn HealthBackend, row: i64, path: &str) -> (bool, Changes) {
        let Some(Item::Result { row, found, .. }) =
            usize::try_from(row).ok().and_then(|i| self.rows.get(i))
        else {
            return (false, Changes::default());
        };
        if path.is_empty() || !found.iter().any(|f| f.check == "notLinked") {
            return (false, Changes::default());
        }
        let row = row.clone();
        self.edited(be, vec![row], |be, row| be.link_file(row, path))
    }

    /// `changeTargetStart`: {vjoyId, inputType, inputId} ({} when it can't be changed).
    pub fn change_target_start(&self) -> Value {
        if !self.fix_flags().1 {
            return json!({});
        }
        let picked = self.picked();
        for key in &picked[0].target_keys {
            if key.len() == 4 && key[0].as_str() == Some("vjoy") {
                let Some(kind) = key[2].as_i64().and_then(input_type_name) else {
                    continue;
                };
                return json!({
                    "vjoyId": key[1].as_i64().unwrap_or(0),
                    "inputType": kind,
                    "inputId": key[3].as_i64().unwrap_or(0),
                });
            }
        }
        json!({})
    }

    /// `changeTarget`.
    pub fn change_target(
        &mut self,
        be: &dyn HealthBackend,
        vjoy_id: i64,
        kind: &str,
        control: i64,
    ) -> (bool, Changes) {
        if !self.fix_flags().1 || vjoy_id <= 0 {
            return (false, Changes::default());
        }
        let row = self.picked().remove(0);
        self.edited(be, vec![row], |be, row| {
            be.change_vjoy_target(row, vjoy_id, kind, control)
        })
    }

    /// `_edited`: does the edits as one change; keeps what was done for Undo even when one is
    /// refused (the box says why).
    fn edited(
        &mut self,
        be: &dyn HealthBackend,
        rows: Vec<Arc<WindowRow>>,
        edit: impl Fn(&dyn HealthBackend, &WindowRow) -> Result<(), EditFailure>,
    ) -> (bool, Changes) {
        let mut done = 0;
        let mut refused: Option<EditFailure> = None;
        for row in &rows {
            match edit(be, row) {
                Ok(()) => done += 1,
                Err(why) => {
                    refused = Some(why);
                    break;
                }
            }
        }
        let mut changes = Changes::default();
        if done > 0 {
            be.finish_edits();
            changes = self.refresh_now(be);
        }
        let ok = refused.is_none();
        if let Some(why) = refused {
            changes.signals.push(Sig::Refused(refused_box(why)));
        }
        (ok, changes)
    }

    /// `_refresh_now`: index the open profile again and show the results.
    fn refresh_now(&mut self, be: &dyn HealthBackend) -> Changes {
        be.rebuild_open();
        let mut changes = self.run(be);
        changes.rebuild_timer = Some(Arm::Stop);
        changes.signals.push(Sig::Undo);
        changes
    }

    /// Health's results changed (any thread, queued to the model's): show them again.
    pub fn on_health_changed(&mut self, be: &dyn HealthBackend) -> Changes {
        if self.closed {
            return Changes::default();
        }
        let mut changes = self.run(be);
        changes.signals.push(Sig::Undo);
        changes
    }

    /// `undo`: takes back the last change, all its lines (Ctrl+Z).
    pub fn undo(&mut self, be: &dyn HealthBackend) -> (bool, Changes) {
        match be.undo() {
            UndoOutcome::Done => (true, self.refresh_now(be)),
            UndoOutcome::Nothing { ended } => (
                false,
                if ended {
                    Changes::one(Sig::Undo)
                } else {
                    Changes::default()
                },
            ),
            UndoOutcome::Refused(why) => {
                let mut changes = Changes::one(Sig::Refused(refused_box(why)));
                let refresh = self.refresh_now(be);
                changes.signals.extend(refresh.signals);
                changes.rebuild_timer = refresh.rebuild_timer;
                (false, changes)
            }
        }
    }

    /// `close`: stop following (window closed, tests).
    pub fn close(&mut self, be: &dyn HealthBackend) -> Changes {
        if self.closed {
            return Changes::default();
        }
        self.closed = true;
        be.unfollow();
        Changes {
            signals: Vec::new(),
            rebuild_timer: Some(Arm::Stop),
        }
    }
}

/// `_refused`'s box: the reason when the edit had one, else the general text. (The log
/// line, a warning with the traceback, is the Python backend's.)
fn refused_box(why: EditFailure) -> Refused {
    let text = match why {
        Some(text) if !text.is_empty() => text,
        _ => REFUSED_GENERIC.to_owned(),
    };
    Refused {
        title: REFUSED_TITLE,
        text,
    }
}

#[cfg(test)]
mod tests;
