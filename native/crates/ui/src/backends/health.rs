// SPDX-License-Identifier: GPL-3.0-only

//! The Health window's Rust backend (01 S197), the [`HealthBackend`] over the Search
//! index, `gremlin_core::health`, the binding edits and the notice hub. It holds
//! the stateful half of the health check (the one cached
//! copy of the results, its listeners and its reset on an index or device change):
//!
//! - **rows**: the index's snapshot, each row with a handle ([`Snapshots`]);
//! - **results** ([`HealthResults`]): the four rules over every row of the index, worked out
//!   once per snapshot and kept until the index or a device changes; a row's findings are
//!   looked up by its key, the counts are over the rows asked for;
//! - **edits and Undo** ([`Edits`]): a change to several lines is one Undo step;
//! - **follow**: the first window follows plugging in and out, every window follows the
//!   index and Health's results; the last one to close lets go of the results.
//!
//! The rules themselves are `gremlin_core::health` (two row types: the index's rows reach it
//! through [`health_row`]). The open profile is the [`EditHost`] port, the clipboard and the
//! device-change events are small ports; the app implements them (groups D and C).

use std::collections::{BTreeMap, HashMap};
use std::sync::{Arc, Mutex};

use gremlin_core::flow::StartRef;
use gremlin_core::health::boxes::{self, BoxLine};
use gremlin_core::health::loops::{self, LoopLine};
use gremlin_core::health::{self as core_health, Finding, Row, Target, CHECKS};
use gremlin_core::notices::{Delivery, Handler, NoticeHub, SubscriptionId, Topic};
use gremlin_core::references::Target as RefTarget;
use gremlin_core::search_index::{Callback, Rows, SearchIndex, SearchRow};
use gremlin_core::sync::lock;
use gremlin_core::usages::{AskOnce, UsageFacts};

use crate::backends::binding_edits::{row_ref, EditHost, Edits};
use crate::backends::rows::Snapshots;
use crate::backends::search::OpenablePages;
use crate::backends::Clipboard;
use crate::health_window::{HealthBackend, HealthFinding};
use crate::search_window::{input_type_name, EditFailure, UndoOutcome, WindowRow};

/// What the rules ask of the program (`hardware.plugged_in`, the output layer, OSC ...): the
/// app's facts, shareable between threads. They are `UsageFacts` so the rules run over one
/// `AskOnce` snapshot per work-out (WINDOW-SPEED, to-do 230).
pub trait HealthFacts: UsageFacts + Send + Sync {}
impl<T: UsageFacts + Send + Sync> HealthFacts for T {}

/// Plugging in and out (the program's device change event, group C).
pub trait DeviceChanges: Send + Sync {
    /// Calls `callback` whenever a device is plugged in or out (any thread). `Err` is the
    /// reason it can't be followed (tests, early start): the window tries again next time.
    fn follow(&self, callback: Callback) -> Result<(), String>;
}

/// The open profile's loops (01 S269): the loop check is about the profile's boxes, not about
/// the index's rows, so the program hands the lines over and the results put each on its
/// binding's first row.
pub trait LoopSource: Send + Sync {
    /// The open profile's bindings whose boxes loop without a Wait box (none: no profile).
    fn lines(&self) -> Vec<LoopLine>;
    /// The open profile's bindings that reach a box whose settings can't be read, a Change
    /// Mode with no mode (16 S5, 04 S46) or an unfinished or loose part (L7 a; none: no
    /// profile). Placed on rows as the loop lines.
    fn box_lines(&self) -> Vec<BoxLine> {
        Vec::new()
    }
}

/// What the window's model hears (the Qt side: `health_model::health_changed` and `notice`).
pub trait HealthSink: Send + Sync {
    /// Health's results changed (any thread): every open window shows them again.
    fn health_changed(&self);
    /// A profile, binding, action or mode notice (any thread): the open profile is read again
    /// once 300 ms pass without another.
    fn notice(&self);
}

// ---- the rows the rules read ---------------------------------------------------------------

/// The index's row as the rules read it. The two row types differ in how they name the
/// control (the rules compare them, they never show them) and in their targets: a mode or an
/// action a row refers to has no place in `health::Target`, so it travels as a profile
/// target holding its kind and name (the rules read a reference's target only to compare it,
/// and only for the outputs a row sends to).
pub fn health_row(row: &SearchRow) -> Row {
    Row {
        source: row.source.clone(),
        source_name: row.source_name.clone(),
        source_path: row.source_path.clone(),
        device_guid: row.device_guid.clone(),
        device_name: row.device_name.clone(),
        mode: row.mode.clone(),
        input_type: input_type_name(row.input_type)
            .map_or_else(|| row.input_type.to_string(), str::to_owned),
        input_id: row.input_id.to_string(),
        binding_index: row.binding_index,
        action_tag: row.action_tag.clone(),
        path: row.path.clone(),
        inherited_from: row.inherited_from.clone(),
        targets: row.targets.clone(),
        target_keys: row.target_keys.iter().map(health_target).collect(),
        references: row
            .references
            .iter()
            .map(|r| core_health::Reference {
                role: r.role,
                target: health_target(&r.target),
                not_found: r.not_found,
                why: r.why.clone(),
            })
            .collect(),
        unlinked: row.unlinked.clone(),
    }
}

fn health_target(target: &RefTarget) -> Target {
    match target {
        RefTarget::Vjoy(device, input_type, control) => {
            Target::Vjoy(*device, input_type.to_string(), *control)
        }
        RefTarget::Xbox(pad, control) => Target::Xbox(*pad, control.clone()),
        RefTarget::Input(guid, input_type, id) => {
            Target::Input(guid.clone(), input_type.to_string(), id.to_string())
        }
        RefTarget::OscOut(target, address) => Target::OscOut(target.clone(), address.clone()),
        RefTarget::Mouse(control) => Target::Mouse(control.clone()),
        RefTarget::Profile(path) => Target::Profile(path.clone()),
        RefTarget::Mode(name) => Target::Profile(format!("mode\u{1}{name}")),
        RefTarget::Action(tag) => Target::Profile(format!("action\u{1}{tag}")),
    }
}

/// A row's key in the results (`health.row_key`).
pub fn key_of(row: &SearchRow) -> String {
    core_health::row_key(&health_row(row))
}

/// The row is of the open profile, is the binding's own (not a child mode's copy) and belongs
/// to the start `line` names: the first such row carries the line (01 S269: the ⚠ is on the
/// binding's action).
fn carries(row: &SearchRow, start: &StartRef) -> bool {
    row.source == "open"
        && row.inherited_from.is_empty()
        && row.mode == start.mode
        && row.binding_index + 1 == usize::try_from(start.n).unwrap_or(0)
        && row.input_id == loops::id_key_of(start)
        && input_type_name(row.input_type).map_or_else(|| row.input_type.to_string(), str::to_owned)
            == start.input_type
        && gremlin_core::modules::guid_key(&row.device_guid)
            == gremlin_core::modules::guid_key(&start.device)
}

// ---- the results (the one cached copy) ---------------------------------------

/// What the rules found: the rows' findings by row key, and the loop lines by the identity of the
/// row that carries each (two boxes of one name share a row key, but a loop is one line, 01 S269).
#[derive(Default)]
pub struct Worked {
    by_key: HashMap<String, Vec<Finding>>,
    /// The row's address (valid while the snapshot is held) -> its line findings (the loop
    /// line, then the box lines, in `CHECKS` order) and the boxes each names.
    loops: HashMap<usize, Vec<(Finding, String)>>,
    /// The lines of parts no binding reaches (04 S111, L25 a), each on its mode's "in <mode>"
    /// row: the mode, the finding and the parts it names.
    modes: Vec<(String, Finding, String)>,
}

type Found = Arc<Worked>;

/// A row's identity within one snapshot.
fn identity(row: &SearchRow) -> usize {
    std::ptr::from_ref(row) as usize
}

struct ResultsState {
    /// The snapshot the results were worked out for.
    rows: Option<Rows>,
    found: Found,
    /// Counts the resets: results worked out before one are not kept after it.
    generation: u64,
}

/// Row key -> findings for every row of the index, cached until the index changes (or a
/// device is plugged in or out), with the listeners that hear of a change.
pub struct HealthResults {
    index: Arc<SearchIndex>,
    facts: Arc<dyn HealthFacts>,
    state: Mutex<ResultsState>,
    listeners: Mutex<Vec<Callback>>,
    loops: Mutex<Option<Arc<dyn LoopSource>>>,
}

impl HealthResults {
    /// Results over `index`; follows the index (`health.attach`).
    pub fn new(index: Arc<SearchIndex>, facts: Arc<dyn HealthFacts>) -> Arc<Self> {
        let results = Arc::new(Self {
            index: Arc::clone(&index),
            facts,
            state: Mutex::new(ResultsState {
                rows: None,
                found: Arc::new(Worked::default()),
                generation: 0,
            }),
            listeners: Mutex::new(Vec::new()),
            loops: Mutex::new(None),
        });
        let weak = Arc::downgrade(&results);
        index.add_listener(Arc::new(move || {
            if let Some(results) = weak.upgrade() {
                results.invalidate();
            }
        }));
        results
    }

    /// Where the open profile's loops come from (the program sets it once; none: no loop check).
    pub fn set_loops(&self, source: Arc<dyn LoopSource>) {
        *lock(&self.loops) = Some(source);
    }

    /// Forgets the results (the device list changed, or anything else the rules read) and
    /// tells the listeners; the next read works them out.
    pub fn invalidate(&self) {
        {
            let mut state = lock(&self.state);
            state.rows = None;
            state.found = Arc::new(Worked::default());
            state.generation += 1;
        }
        self.notify();
    }

    /// `callback()` when the results may have changed; it may run on a program thread.
    /// Adding the same callback again does nothing.
    pub fn on_changed(&self, callback: &Callback) {
        let mut listeners = lock(&self.listeners);
        if !listeners.iter().any(|c| Arc::ptr_eq(c, callback)) {
            listeners.push(Arc::clone(callback));
        }
    }

    pub fn remove_listener(&self, callback: &Callback) {
        lock(&self.listeners).retain(|c| !Arc::ptr_eq(c, callback));
    }

    fn notify(&self) {
        let listeners: Vec<Callback> = lock(&self.listeners).clone();
        for callback in listeners {
            let called = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| callback()));
            if called.is_err() {
                log::error!(target: "system", "Health: change listener failed");
            }
        }
    }

    /// The four rules over the index's rows (`health.results()`).
    pub fn results(&self) -> Found {
        let snapshot = self.index.rows();
        let generation = {
            let state = lock(&self.state);
            if state
                .rows
                .as_ref()
                .is_some_and(|r| Arc::ptr_eq(r, &snapshot))
            {
                return Arc::clone(&state.found);
            }
            state.generation
        };
        let rows: Vec<Row> = snapshot.iter().map(|r| health_row(r)).collect();
        // One snapshot of the device answers for this work-out, thrown away after it.
        let ask = AskOnce::new(self.facts.as_ref());
        let by_key: HashMap<String, Vec<Finding>> = core_health::compute(&rows, &ask)
            .into_iter()
            .map(|found| (found.key, found.findings))
            .collect();
        // The loop lines, then the box lines, each on its binding's first row, after the row's
        // other findings (the line checks are last in `CHECKS`).
        let mut loop_rows: HashMap<usize, Vec<(Finding, String)>> = HashMap::new();
        let source = lock(&self.loops).clone();
        let lines = source.as_ref().map(|s| s.lines()).unwrap_or_default();
        let box_lines = source.map(|s| s.box_lines()).unwrap_or_default();
        let mut modes: Vec<(String, Finding, String)> = Vec::new();
        let placed = lines
            .iter()
            .map(|l| (Some(&l.start), None, &l.names))
            .zip(core_health::loop_findings(&lines))
            .chain(
                box_lines
                    .iter()
                    .map(|l| (l.start(), l.mode(), &l.names))
                    .zip(core_health::box_findings(&box_lines)),
            );
        for ((start, mode, names), finding) in placed {
            if let Some(mode) = mode {
                modes.push((mode.to_owned(), finding, names.join(", ")));
                continue;
            }
            let Some(row) = start.and_then(|start| snapshot.iter().find(|r| carries(r, start)))
            else {
                continue;
            };
            let on_row = loop_rows.entry(identity(row)).or_default();
            // One line of a check per row (a binding is one start).
            on_row.retain(|(f, _)| f.check != finding.check);
            on_row.push((finding, names.join(", ")));
        }
        let worked = Arc::new(Worked {
            by_key,
            loops: loop_rows,
            modes,
        });
        let mut state = lock(&self.state);
        // A reset while the rules ran (a device came or went) means what they read may be
        // old: the answer goes to this caller only, the next read works it out again.
        // (The earlier health check kept it, and then served it until the next reset.)
        if state.generation == generation {
            state.rows = Some(snapshot);
            state.found = Arc::clone(&worked);
        }
        worked
    }

    /// The lines of parts no binding reaches, each with its mode and the parts it names (04
    /// S111, L25 a): the Health window's "in <mode>" rows, counted in the toolbar's number.
    pub fn mode_lines(&self) -> Vec<(String, Finding, String)> {
        self.results().modes.clone()
    }

    /// The boxes a loop line names ("" for a row that carries no loop line).
    pub fn loop_boxes(&self, row: &SearchRow) -> String {
        self.line_boxes(row, loops::CHECK)
    }

    /// The boxes the row's line of `check` names ("" for a row that carries no such line).
    pub fn line_boxes(&self, row: &SearchRow, check: &str) -> String {
        self.results()
            .loops
            .get(&identity(row))
            .and_then(|on_row| on_row.iter().find(|(f, _)| f.check == check))
            .map(|(_, boxes)| boxes.clone())
            .unwrap_or_default()
    }

    /// A row's findings, in `CHECKS` order (none: empty).
    pub fn findings(&self, row: &SearchRow) -> Vec<Finding> {
        let found = self.results();
        let mut own = found.by_key.get(&key_of(row)).cloned().unwrap_or_default();
        own.extend(
            found
                .loops
                .get(&identity(row))
                .into_iter()
                .flatten()
                .map(|(f, _)| f.clone()),
        );
        own
    }

    /// Rows with each check among `rows` (`health.counts(rows)`).
    pub fn counts(&self, rows: &[Arc<SearchRow>]) -> BTreeMap<&'static str, i64> {
        let found = self.results();
        let mut total: BTreeMap<&'static str, i64> = CHECKS.iter().map(|c| (*c, 0)).collect();
        for row in rows {
            for finding in found.by_key.get(&key_of(row)).into_iter().flatten() {
                *total.entry(finding.check).or_default() += 1;
            }
            // A loop or box line is one line, on one row (not on every row that shares its key).
            for (finding, _) in found.loops.get(&identity(row)).into_iter().flatten() {
                *total.entry(finding.check).or_default() += 1;
            }
        }
        total
    }
}

// ---- the backend ---------------------------------------------------------------------------------

struct Following {
    /// Windows that follow the results now.
    windows: usize,
    /// Plugging in and out is followed (once, from the first window).
    watching: bool,
}

/// The Health window's backend.
pub struct RustHealthBackend {
    index: Arc<SearchIndex>,
    results: Arc<HealthResults>,
    host: Arc<dyn EditHost>,
    edits: Edits,
    snapshots: Snapshots,
    clipboard: Arc<dyn Clipboard>,
    devices: Arc<dyn DeviceChanges>,
    pages: Arc<dyn OpenablePages>,
    /// Health's change listener: the same callback for every window (adding it twice
    /// changes nothing).
    changed: Callback,
    following: Mutex<Following>,
}

impl RustHealthBackend {
    pub fn new(
        index: Arc<SearchIndex>,
        results: Arc<HealthResults>,
        host: Arc<dyn EditHost>,
        clipboard: Arc<dyn Clipboard>,
        devices: Arc<dyn DeviceChanges>,
        pages: Arc<dyn OpenablePages>,
        sink: Arc<dyn HealthSink>,
    ) -> Self {
        Self {
            index,
            results,
            edits: Edits::new(Arc::clone(&host), "Health"),
            host,
            snapshots: Snapshots::new(),
            clipboard,
            devices,
            pages,
            changed: Arc::new(move || sink.health_changed()),
            following: Mutex::new(Following {
                windows: 0,
                watching: false,
            }),
        }
    }

    /// The Action column of the row that carries a loop line shows the loop's boxes (01 S197,
    /// S269), not the one output the row stands for. Any other row is as it is.
    fn with_loop_boxes(&self, row: Arc<WindowRow>) -> Arc<WindowRow> {
        let boxes = self
            .row_of(&row)
            .map(|found| self.results.loop_boxes(&found))
            .unwrap_or_default();
        if boxes.is_empty() {
            return row;
        }
        Arc::new(WindowRow {
            text: boxes,
            ..(*row).clone()
        })
    }

    /// The program's row of a window row, or why the edit can't be made.
    fn row_of(&self, row: &WindowRow) -> Option<Arc<SearchRow>> {
        self.snapshots.row(row.handle).ok()
    }

    /// The findings of the "in <mode>" row of `mode` (04 S111, L25 a).
    fn mode_findings(&self, mode: &str) -> Vec<HealthFinding> {
        self.results
            .mode_lines()
            .into_iter()
            .filter(|(m, _, _)| m == mode)
            .map(|(_, f, names)| HealthFinding {
                detail: names,
                path: String::new(),
                check: f.check.to_owned(),
                why: f.why,
                fix: f.fix.to_owned(),
            })
            .collect()
    }
}

/// The Health window's row of a mode's parts no binding reaches (04 S111, L25 a).
pub fn mode_row_label(mode: &str) -> String {
    format!("in {mode}")
}

impl HealthBackend for RustHealthBackend {
    fn rows(&self) -> Vec<Arc<WindowRow>> {
        let mut rows: Vec<Arc<WindowRow>> = self
            .snapshots
            .rows(&self.index)
            .into_iter()
            .map(|row| self.with_loop_boxes(row))
            .collect();
        // 04 S111 (L25 a): a row for each mode with parts no binding reaches, "in <mode>", under
        // the open profile.
        let open = rows.iter().find(|r| r.source == "open").cloned();
        for (mode, _, _) in self.results.mode_lines() {
            rows.push(Arc::new(WindowRow {
                source: "open".to_owned(),
                source_name: open
                    .as_ref()
                    .map(|r| r.source_name.clone())
                    .unwrap_or_default(),
                source_path: open
                    .as_ref()
                    .map(|r| r.source_path.clone())
                    .unwrap_or_default(),
                input_label: mode_row_label(&mode),
                mode,
                mode_line: true,
                handle: -1,
                ..WindowRow::default()
            }));
        }
        rows
    }

    fn findings(&self, rows: &[Arc<WindowRow>]) -> Vec<Vec<HealthFinding>> {
        rows.iter()
            .map(|row| match self.row_of(row) {
                _ if row.mode_line => self.mode_findings(&row.mode),
                Some(found) => self
                    .results
                    .findings(&found)
                    .into_iter()
                    .map(|f| HealthFinding {
                        detail: if [
                            loops::CHECK,
                            boxes::UNREADABLE,
                            boxes::NO_MODE,
                            boxes::MISSING_MODE,
                            boxes::UNFINISHED,
                        ]
                        .contains(&f.check)
                        {
                            self.results.line_boxes(&found, f.check)
                        } else {
                            found
                                .unlinked
                                .as_ref()
                                .filter(|_| f.check == "notLinked")
                                .map(core_health::link_detail)
                                .unwrap_or_default()
                        },
                        path: found
                            .unlinked
                            .as_ref()
                            .filter(|_| f.check == "notLinked")
                            .map(|u| u.path.clone())
                            .unwrap_or_default(),
                        check: f.check.to_owned(),
                        why: f.why,
                        // The check's one fix text: the Why panel's words and the API's
                        // `fix` alike (01 S271; 13 S74).
                        fix: f.fix.to_owned(),
                    })
                    .collect(),
                None => {
                    log::debug!(target: "system", "Health: no findings for a row");
                    Vec::new()
                }
            })
            .collect()
    }

    fn counts(&self, rows: &[Arc<WindowRow>]) -> Option<BTreeMap<String, i64>> {
        let mut found = Vec::with_capacity(rows.len());
        let mut on_modes: Vec<HealthFinding> = Vec::new();
        for row in rows {
            if row.mode_line {
                on_modes.extend(self.mode_findings(&row.mode));
                continue;
            }
            let Some(own) = self.row_of(row) else {
                log::debug!(target: "system", "Health: no counts");
                return None;
            };
            found.push(own);
        }
        let mut counts: BTreeMap<String, i64> = self
            .results
            .counts(&found)
            .into_iter()
            .map(|(check, n)| (check.to_owned(), n))
            .collect();
        for finding in on_modes {
            *counts.entry(finding.check).or_default() += 1;
        }
        Some(counts)
    }

    fn set_clipboard(&self, text: &str) {
        self.clipboard.set_text(text);
    }

    fn device_name(&self, guid: &str) -> Option<String> {
        self.edits.device_name(guid)
    }

    fn can_open(&self, guid: &str, name: &str) -> bool {
        self.pages.can_open(guid, name)
    }

    fn describe(&self, row: &WindowRow) -> String {
        match self.row_of(row) {
            Some(found) => self.edits.describe(&row_ref(&found)),
            None => {
                log::error!(target: "system", "Health: describe raised: the row is gone");
                String::new()
            }
        }
    }

    fn remove_binding(&self, row: &WindowRow) -> Result<(), EditFailure> {
        match self.row_of(row) {
            Some(found) => self.edits.remove_binding(&row_ref(&found)),
            None => Err(self.edits.row_gone()),
        }
    }

    fn change_vjoy_target(
        &self,
        row: &WindowRow,
        vjoy_id: i64,
        kind: &str,
        control: i64,
    ) -> Result<(), EditFailure> {
        match self.row_of(row) {
            Some(found) => self
                .edits
                .change_vjoy_target(&row_ref(&found), vjoy_id, kind, control),
            None => Err(self.edits.row_gone()),
        }
    }

    fn link_file(&self, row: &WindowRow, path: &str) -> Result<(), EditFailure> {
        match self.row_of(row) {
            Some(found) => self.edits.link_file(&row_ref(&found), path),
            None => Err(self.edits.row_gone()),
        }
    }

    fn finish_edits(&self) {
        self.edits.finish();
    }

    fn can_undo(&self) -> bool {
        self.edits.can_undo()
    }

    fn undo(&self) -> UndoOutcome {
        self.edits.undo()
    }

    fn rebuild_open(&self) {
        self.host
            .with_profile(&mut |model, _| self.index.rebuild_open(model.as_deref()));
    }

    /// A window opens: follows device changes (once), reads the index again (the toolbar's
    /// Health count builds it at start-up) and follows Health's results.
    fn follow(&self) {
        let watch = !lock(&self.following).watching;
        if watch {
            let results = Arc::downgrade(&self.results);
            let callback: Callback = Arc::new(move || {
                if let Some(results) = results.upgrade() {
                    results.invalidate();
                }
            });
            match self.devices.follow(callback) {
                Ok(()) => lock(&self.following).watching = true,
                Err(why) => {
                    log::debug!(target: "system", "Health: device changes not followed: {why}");
                }
            }
        }
        self.rebuild_open();
        // Setups saved since the index was built; the read runs on its own thread.
        let _ = self.index.refresh_sources();
        self.results.on_changed(&self.changed);
        lock(&self.following).windows += 1;
    }

    /// A window closes: the last one stops following Health's results.
    fn unfollow(&self) {
        let last = {
            let mut following = lock(&self.following);
            following.windows = following.windows.saturating_sub(1);
            following.windows == 0
        };
        if last {
            self.results.remove_listener(&self.changed);
        }
    }
}

/// Subscribes the window's model to the four notices
/// (`profileChanged`, `bindingsChanged`, `actionsChanged`, `modesChanged`: lambdas, called at
/// once on the main thread). Returns the subscriptions.
pub fn follow(hub: &dyn NoticeHub, sink: Arc<dyn HealthSink>) -> Vec<SubscriptionId> {
    [
        Topic::ProfileChanged,
        Topic::BindingsChanged,
        Topic::ActionsChanged,
        Topic::ModesChanged,
    ]
    .into_iter()
    .map(|topic| {
        let sink = Arc::clone(&sink);
        let handler: Handler = Arc::new(move |_| sink.notice());
        hub.subscribe(topic, Delivery::Auto, handler)
    })
    .collect()
}

/// The Qt side of [`HealthSink`]: the model's entry points.
#[cfg(feature = "qt_base")]
pub struct QtHealthSink;

#[cfg(feature = "qt_base")]
impl HealthSink for QtHealthSink {
    fn health_changed(&self) {
        crate::health_model::health_changed();
    }

    fn notice(&self) {
        crate::health_model::notice();
    }
}

/// Installs the Rust backend as the window's (replaces any earlier one) and follows the hub
/// for the model; the app calls it once at start-up, before any QML loads.
#[cfg(feature = "qt_base")]
pub fn install(backend: RustHealthBackend, hub: &dyn NoticeHub) -> Vec<SubscriptionId> {
    crate::health_window::set_backend(Arc::new(backend));
    follow(hub, Arc::new(QtHealthSink))
}

#[cfg(test)]
mod tests;
