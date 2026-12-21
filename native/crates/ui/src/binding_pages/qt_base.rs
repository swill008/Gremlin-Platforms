// SPDX-License-Identifier: GPL-3.0-only

//! The Qt side shared by every binding page's row model (05 S128, S131, S142; screen 24
//! part 2b, the decided design in the Rust port handover): the engine
//! ([`ControlLayout`]) in a `RefCell`, a step's events queued while the engine is borrowed and
//! sent in order once the borrow is released (before the slot returns), and the model's own
//! copy of the shown rows so every `beginInsertRows`/`beginRemoveRows`/`beginResetModel`
//! bracket is correct. No Qt here: [`QtSink`] is what the Qt object does, so the queue and
//! bracket rules are tested with a fake sink. The `QObject` is `ControlLayoutModel`
//! ([`crate::control_layout_model`]).
//!
//! # Contract for the page models (B Logical, C Keyboard, D Hardware) and the test helper (E)
//!
//! **A page's Qt backend.** A page made for Qt holds an [`EventQueue`] (cloned from the one
//! given to [`Driver::new`]) and sends the engine's stream into it, nothing else:
//! - `Page::event` (or the page backend's `event`): `queue.event(event)`;
//! - `Page::rows_changed` (Hardware/Keyboard: their backend's `rows_changed`):
//!   `queue.rows(change)`. Never send rows as `Event::DataChanged`/`RowsInserted`/
//!   `RowsRemoved`: the model can't bracket them (it logs and resets);
//! - the page's own signals (Logical `LogicalEvent`, Keyboard `KeyboardEvent`, Hardware
//!   `HardwareEvent`): `queue.page_signal("<qtSignalName>")` for a signal with no
//!   arguments; the base emits it on the subclass by name (`QMetaObject::invokeMethod`,
//!   direct). A page signal with one text argument (`followInput(parentKey)`):
//!   `queue.page_signal_text("<qtSignalName>", text)`; the base emits it by name
//!   (`TEXT_SEPARATOR` splits the two). Other arguments: tell the lead first.
//! - The profile questions (`ProfileAccess`) come from [`crate::binding_pages`]'s profile
//!   backend for the page's device; a page's own backend may wrap it and add its own calls
//!   (Hardware: `item_note`; Logical: `links_for` ...), through the same object.
//!
//! **The page's QObject.** `LogicalLayoutModel`, `KeyboardLayoutModel`, `HardwareLayoutModel`
//! are cxx-qt objects with `#[base = ControlLayoutModel]` (`include!` the generated
//! `gremlin_ui/src/control_layout_model.cxxqt.h`, declare
//! `type ControlLayoutModel = crate::control_layout_model::qobject::ControlLayoutModel;`).
//! The base already has the 32 base roles (`UserRole + 1 + index`, [`ROLES`] order, then the
//! page's `extra_defaults` names), `rowCount`/`data`/`roleNames`, the base signals
//! (`revisionChanged`, `groupsChanged`, `selectionChanged`, `paneModelChanged`, `paneLost`),
//! the base properties (`canUndo`, `canRedo`, `lastChange`, `undone`, `undoTip`, `redoTip`,
//! `paneModel`, `parentCount`, `parentTitles`, `selectionLabel`, `groups`) and the 30 base
//! slots ([`BaseCall`]). In its `Initialize` a page model:
//! 1. builds its page over a new [`EventQueue`] and `ControlLayout::new(page)`;
//! 2. makes `Rc::new(Driver::new(engine, queue))`, keeps one clone for its own slots and
//!    hands one to the base: `self.upcast_pin().install(driver.clone())`
//!    (`Rc<dyn LayoutDriver>`);
//! 3. runs its first rebuild through the base: `base.call(BaseCall::Rebuild)`.
//!
//! Its own slots run as one step each: `driver.step("<qtSlotName>", Call::Slot, sink, |e|
//! ...)` (or [`Driver::slot`] for a `Res` with the Python slot's default), where `sink` is
//! the base's sink (`ControlLayoutModel::sink(self.upcast_pin())`). The program's change
//! notices (store changed elsewhere, profile reloaded, mode renamed ...) use `Call::Notice`:
//! a notice that arrives while a step runs is skipped silently, as Python's `_writing` did;
//! any other call that arrives during a step is skipped and logged. Properties read through
//! [`Driver::read`].
//!
//! **The pane.** The pane's `InputItemModel` stays Python: on the engine's
//! `PaneModelCreated` the sink asks the profile backend (`make_pane_model(model address)`)
//! for `InputItemModel(draft.item, 0, model)` and keeps its pointer; `paneModel` reads it;
//! `PaneModelDeleted` hands the old one back (`drop_pane_model`, `deleteLater`). As in
//! Python, `paneModel` already reads the new model (or none, for a closed pane) when
//! `paneModelChanged` is sent.
//!
//! **E (test helper `test/rust_layout.py`).** The 62 Python tests read the old model's
//! private fields; they get them from these reads, through the base model's
//! `layoutState()` slot (JSON text): `_rows` (the engine's rows, [`Row::to_json`] per row),
//! `_undo`/`_redo` (step labels and depth: [`ControlLayout::undo_depth`] plus labels),
//! `_pane_shadow` (the draft's mode: [`ControlLayout::pane_shadow_mode`]; the shadow item
//! itself is the profile backend's `pane_shadow` attribute), `_pane_key`, `_selected`,
//! `_mode`, `_writing`. E adds what else a test reads to `layout_state` here (one owner).

use std::cell::{Cell, RefCell};
use std::collections::VecDeque;
use std::rc::{Rc, Weak};

use gremlin_core::event::InputType;
use serde_json::{json, Value};

use super::control_layout::{
    ControlLayout, Event, InputKey, Item, Page, ProfileAccess, Raise, Res, Row, RowChange,
    USER_ROLE,
};

/// Splits a page signal's name from its text argument ([`EventQueue::page_signal_text`]).
pub const TEXT_SEPARATOR: char = '\u{1f}';

/// One thing a step sent, waiting for the borrow to end.
#[derive(Debug, Clone, PartialEq)]
pub enum Queued {
    Event(Event),
    Rows(RowChange),
    /// A page's own signal with no arguments, by its Qt name.
    PageSignal(String),
}

/// The queue a page sends into while the engine is borrowed; shared by the page and the
/// [`Driver`].
#[derive(Debug, Clone, Default)]
pub struct EventQueue(Rc<RefCell<VecDeque<Queued>>>);

impl EventQueue {
    pub fn new() -> Self {
        Self::default()
    }
    pub fn event(&self, event: &Event) {
        self.0.borrow_mut().push_back(Queued::Event(event.clone()));
    }
    pub fn rows(&self, change: RowChange) {
        self.0.borrow_mut().push_back(Queued::Rows(change));
    }
    pub fn page_signal(&self, name: &str) {
        self.0
            .borrow_mut()
            .push_back(Queued::PageSignal(name.to_owned()));
    }
    /// A page signal with one text argument (`followInput(parentKey)`): the base emits it on
    /// the subclass by name. Sent in its place in the stream, like [`Self::page_signal`].
    pub fn page_signal_text(&self, name: &str, text: &str) {
        self.page_signal(&format!("{name}{TEXT_SEPARATOR}{text}"));
    }
    pub fn len(&self) -> usize {
        self.0.borrow().len()
    }
    pub fn is_empty(&self) -> bool {
        self.0.borrow().is_empty()
    }
    fn pop(&self) -> Option<Queued> {
        self.0.borrow_mut().pop_front()
    }
    fn next_is(&self, event: &Event) -> bool {
        matches!(self.0.borrow().front(), Some(Queued::Event(e)) if e == event)
    }
}

/// The base model's own signals.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BaseSignal {
    Revision,
    Groups,
    Selection,
    PaneModel,
    PaneLost,
}

/// What the Qt object does for the driver (the generated `QAbstractListModel` calls, its
/// signals, the program's notification and `actionsChanged`, and the Python pane model).
pub trait QtSink {
    fn begin_insert_rows(&mut self, first: usize, last: usize);
    fn end_insert_rows(&mut self);
    fn begin_remove_rows(&mut self, first: usize, last: usize);
    fn end_remove_rows(&mut self);
    fn data_changed(&mut self, first: usize, last: usize);
    /// `dataChanged` with the roles that changed (empty: all).
    fn data_changed_roles(&mut self, first: usize, last: usize, _roles: &[i32]) {
        self.data_changed(first, last);
    }
    fn begin_reset(&mut self);
    fn end_reset(&mut self);
    fn signal(&mut self, signal: BaseSignal);
    /// A page's own signal, by its Qt name.
    fn page_signal(&mut self, name: &str);
    /// `signal.showNotification.emit(title, text)`.
    fn notify(&mut self, title: &str, text: &str);
    /// `signal.actionsChanged.emit()`.
    fn actions_changed(&mut self);
    /// `InputItemModel(draft.item, 0, model)`: its `QObject*` address (0: none made).
    fn make_pane_model(&mut self) -> usize;
    /// `deleteLater()` on a pane model this sink made.
    fn drop_pane_model(&mut self, model: usize);
}

/// The program's side of a page model (Python's, through the profile backend): the pane's
/// `InputItemModel`, the notification and `actionsChanged`.
pub trait LayoutHost {
    /// `InputItemModel(draft.item, 0, model)` over the open draft, `model` the page model's
    /// `QObject*` address; the new model's address (0: none made).
    fn make_pane_model(&self, model: usize) -> usize;
    /// `deleteLater()` on a pane model `make_pane_model` made.
    fn drop_pane_model(&self, pane: usize);
    /// `signal.showNotification.emit(title, text)`.
    fn notify(&self, title: &str, text: &str);
    /// `signal.actionsChanged.emit()`.
    fn actions_changed(&self);
    /// A mode was renamed: the open pane's item follows the new name (Python's
    /// `_on_mode_renamed` set `_pane_shadow.mode`); the engine's steps follow it themselves.
    fn mode_renamed(&self, _old: &str, _new: &str) {}
}

/// How a call that arrives during a step is treated.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Call {
    /// A QML slot or a page's own call: skipped and logged.
    Slot,
    /// A change notice from the rest of the program: skipped silently (Python's `_writing`).
    Notice,
}

/// The 30 base slots (Qt names in comments) and the program's notices every page passes on.
#[derive(Debug, Clone, PartialEq)]
pub enum BaseCall {
    Undo,                                        // undo
    Redo,                                        // redo
    FindQuery(String),                           // findQuery
    SetMode(String),                             // setMode
    DeleteAction(String, i64),                   // deleteAction
    AddGroup(String),                            // addGroup
    RenameGroup(String, String),                 // renameGroup
    RemoveGroup(String),                         // removeGroup
    SetUserName(String, String),                 // setUserName
    HidesSystem(String),                         // hidesSystem
    SetRowLabel(String, String, bool),           // setRowLabel
    MoveSelected(String),                        // moveSelected
    DeleteParents(Vec<String>),                  // deleteParents
    MoveRow(String, String),                     // moveRow
    MoveParent(String, String, String),          // moveParent
    SortBySystem,                                // sortBySystem
    SortByName,                                  // sortByName
    SortGroupNames,                              // sortGroupNames
    MoveGroupUp(String),                         // moveGroupUp
    MoveGroupDown(String),                       // moveGroupDown
    SetFilter(String, String, bool, bool, bool), // setFilter
    SetCantSendOnly(bool),                       // setCantSendOnly
    SetSelection(Vec<String>),                   // setSelection
    BeginPane(String, i64),                      // beginPane
    BeginNewAction(String),                      // beginNewAction
    PaneDirty,                                   // paneDirty
    CommitPane,                                  // commitPane
    DiscardPane,                                 // discardPane
    EndPane,                                     // endPane
    KeyAt(i64),                                  // keyAt
    // --- Notices (not QML slots).
    Rebuild,
    OnExternal,
    OnReloaded,
    OnProfile,
    OnCantSend,
    OnModeRenamed(String, String),
    OnModeDeleted(String),
}

impl BaseCall {
    /// The Qt slot name (the log line's name), or the notice's Python name.
    pub fn name(&self) -> &'static str {
        match self {
            Self::Undo => "undo",
            Self::Redo => "redo",
            Self::FindQuery(_) => "findQuery",
            Self::SetMode(_) => "setMode",
            Self::DeleteAction(..) => "deleteAction",
            Self::AddGroup(_) => "addGroup",
            Self::RenameGroup(..) => "renameGroup",
            Self::RemoveGroup(_) => "removeGroup",
            Self::SetUserName(..) => "setUserName",
            Self::HidesSystem(_) => "hidesSystem",
            Self::SetRowLabel(..) => "setRowLabel",
            Self::MoveSelected(_) => "moveSelected",
            Self::DeleteParents(_) => "deleteParents",
            Self::MoveRow(..) => "moveRow",
            Self::MoveParent(..) => "moveParent",
            Self::SortBySystem => "sortBySystem",
            Self::SortByName => "sortByName",
            Self::SortGroupNames => "sortGroupNames",
            Self::MoveGroupUp(_) => "moveGroupUp",
            Self::MoveGroupDown(_) => "moveGroupDown",
            Self::SetFilter(..) => "setFilter",
            Self::SetCantSendOnly(_) => "setCantSendOnly",
            Self::SetSelection(_) => "setSelection",
            Self::BeginPane(..) => "beginPane",
            Self::BeginNewAction(_) => "beginNewAction",
            Self::PaneDirty => "paneDirty",
            Self::CommitPane => "commitPane",
            Self::DiscardPane => "discardPane",
            Self::EndPane => "endPane",
            Self::KeyAt(_) => "keyAt",
            Self::Rebuild => "_rebuild",
            Self::OnExternal => "_on_external",
            Self::OnReloaded => "_on_reloaded",
            Self::OnProfile => "_on_profile",
            Self::OnCantSend => "_on_cant_send",
            Self::OnModeRenamed(..) => "_on_mode_renamed",
            Self::OnModeDeleted(_) => "_on_mode_deleted",
        }
    }

    fn kind(&self) -> Call {
        match self {
            Self::Rebuild
            | Self::OnExternal
            | Self::OnReloaded
            | Self::OnProfile
            | Self::OnCantSend
            | Self::OnModeRenamed(..)
            | Self::OnModeDeleted(_) => Call::Notice,
            _ => Call::Slot,
        }
    }
}

/// The base properties.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BaseProperty {
    CanUndo,
    CanRedo,
    LastChange,
    Undone,
    UndoTip,
    RedoTip,
    ParentCount,
    ParentTitles,
    SelectionLabel,
    Groups,
}

/// What the base `QObject` holds: one page's driver with its page type erased.
pub trait LayoutDriver {
    /// The role names in role-id order (`UserRole + 1 + index`).
    fn role_names(&self) -> Vec<String>;
    /// The shown rows' count (the model's own copy).
    fn row_count(&self) -> usize;
    /// `data(index, role)` from the shown rows; `None`: no such row or role.
    fn data(&self, row: i64, role: i32) -> Option<Value>;
    /// A base slot or notice as one step; the slot's value (`Null` for none). A slot that
    /// raised is logged (`<slot> raised: <Kind>: <message>`) and returns its default.
    fn call(&self, call: BaseCall, sink: &mut dyn QtSink) -> Value;
    /// A base property (`Null` while a step runs, logged).
    fn property(&self, property: BaseProperty) -> Value;
    /// The pane's `InputItemModel` address (0: none).
    fn pane_model(&self) -> usize;
    /// The engine's state for the test helper (E): see the module's contract.
    fn layout_state(&self) -> Value;
    /// Whether this page's action pane has edits not yet applied (`paneDirty`, read only: no
    /// step runs, no signal is sent; false while a step runs).
    fn pane_has_edits(&self) -> bool;
}

thread_local! {
    /// The live pages' drivers (weak: a model that is gone drops out), for the plugins'
    /// "no unsaved edits in any action pane" check (15 S9, PLG-PANE-CHECK). The models and
    /// the plugin windows' calls are all on the Qt thread, as this is.
    static LIVE_DRIVERS: RefCell<Vec<Weak<dyn LayoutDriver>>> = const { RefCell::new(Vec::new()) };
}

/// Remembers a page's driver for [`any_pane_has_edits`] (a model's `install`).
pub fn register_live(driver: &Rc<dyn LayoutDriver>) {
    LIVE_DRIVERS.with(|live| {
        let mut live = live.borrow_mut();
        live.retain(|d| d.strong_count() > 0);
        live.push(Rc::downgrade(driver));
    });
}

/// True when any live page's action pane has edits not yet applied.
pub fn any_pane_has_edits() -> bool {
    let drivers: Vec<Rc<dyn LayoutDriver>> =
        LIVE_DRIVERS.with(|live| live.borrow().iter().filter_map(Weak::upgrade).collect());
    drivers.iter().any(|d| d.pane_has_edits())
}

/// One page's engine, its queue and the shown rows.
pub struct Driver<P: Page> {
    engine: RefCell<ControlLayout<P>>,
    queue: EventQueue,
    shown: RefCell<Vec<Row>>,
    roles: Vec<String>,
    running: Cell<Option<&'static str>>,
    pane: Cell<usize>,
    dropping: RefCell<VecDeque<usize>>,
    created_since_changed: Cell<bool>,
}

impl<P: Page> Driver<P> {
    /// `queue` is the one the page sends into.
    pub fn new(engine: ControlLayout<P>, queue: EventQueue) -> Self {
        let roles = engine.role_names();
        let shown = engine.rows().to_vec();
        Self {
            engine: RefCell::new(engine),
            queue,
            shown: RefCell::new(shown),
            roles,
            running: Cell::new(None),
            pane: Cell::new(0),
            dropping: RefCell::new(VecDeque::new()),
            created_since_changed: Cell::new(false),
        }
    }

    fn skipped(&self, slot: &str, kind: Call) {
        if kind == Call::Slot {
            log::warn!(
                "{slot} skipped: {} is still running",
                self.running.get().unwrap_or("a step")
            );
        }
    }

    /// Runs `f` on the engine as one step: its events are sent in order after the borrow
    /// ends, before this returns. `None`: skipped (a step was running).
    pub fn step<R>(
        &self,
        slot: &'static str,
        kind: Call,
        sink: &mut dyn QtSink,
        f: impl FnOnce(&mut ControlLayout<P>) -> R,
    ) -> Option<R> {
        let out = {
            let Ok(mut engine) = self.engine.try_borrow_mut() else {
                self.skipped(slot, kind);
                return None;
            };
            self.running.set(Some(slot));
            let out = f(&mut engine);
            self.running.set(None);
            out
        };
        self.deliver(sink);
        Some(out)
    }

    /// [`Self::step`] for a slot that may raise: the raise is logged in its place in the
    /// stream and the slot returns `default`, as Python's model did.
    pub fn slot<T>(
        &self,
        slot: &'static str,
        sink: &mut dyn QtSink,
        default: T,
        f: impl FnOnce(&mut ControlLayout<P>) -> Res<T>,
    ) -> T {
        let queue = self.queue.clone();
        self.step(slot, Call::Slot, sink, move |e| match f(e) {
            Ok(v) => Some(v),
            Err(raise) => {
                queue.event(&Event::Log("error", raise_line(&raise, slot)));
                None
            }
        })
        .flatten()
        .unwrap_or(default)
    }

    fn unit_slot(
        &self,
        slot: &'static str,
        sink: &mut dyn QtSink,
        f: impl FnOnce(&mut ControlLayout<P>) -> Res<()>,
    ) -> Value {
        self.slot(slot, sink, (), f);
        Value::Null
    }

    fn unit_step(
        &self,
        slot: &'static str,
        sink: &mut dyn QtSink,
        f: impl FnOnce(&mut ControlLayout<P>),
    ) -> Value {
        self.step(slot, Call::Slot, sink, f);
        Value::Null
    }

    /// A step is running (the engine is borrowed): what arrives now is queued, not sent.
    pub fn busy(&self) -> bool {
        self.running.get().is_some()
    }

    /// Reads the engine; `None` (logged) while a step runs.
    pub fn read<R>(&self, f: impl FnOnce(&ControlLayout<P>) -> R) -> Option<R> {
        match self.engine.try_borrow() {
            Ok(engine) => Some(f(&engine)),
            Err(_) => {
                log::warn!(
                    "read skipped: {} is still running",
                    self.running.get().unwrap_or("a step")
                );
                None
            }
        }
    }

    /// Sends everything queued, in order (a nested step sends the rest of the queue too, so
    /// the order holds).
    pub fn deliver(&self, sink: &mut dyn QtSink) {
        while let Some(item) = self.queue.pop() {
            match item {
                Queued::Rows(change) => self.apply_rows(change, sink),
                Queued::PageSignal(name) => sink.page_signal(&name),
                Queued::Event(event) => self.deliver_event(event, sink),
            }
        }
    }

    fn apply_rows(&self, change: RowChange, sink: &mut dyn QtSink) {
        let len = self.shown.borrow().len();
        match change {
            RowChange::Changed { first, rows, roles }
                if !rows.is_empty() && first + rows.len() <= len =>
            {
                let last = first + rows.len() - 1;
                self.shown.borrow_mut()[first..=last].clone_from_slice(&rows);
                sink.data_changed_roles(first, last, &roles);
            }
            RowChange::Removed { first, last } if first <= last && last < len => {
                sink.begin_remove_rows(first, last);
                self.shown.borrow_mut().drain(first..=last);
                sink.end_remove_rows();
            }
            RowChange::Inserted { first, rows } if !rows.is_empty() && first <= len => {
                let last = first + rows.len() - 1;
                sink.begin_insert_rows(first, last);
                self.shown.borrow_mut().splice(first..first, rows);
                sink.end_insert_rows();
            }
            other => {
                log::error!("Row change does not fit the shown rows ({len}): {other:?}");
                self.resync(sink);
            }
        }
    }

    /// The shown rows read the engine's again (a reset).
    fn resync(&self, sink: &mut dyn QtSink) {
        let Some(rows) = self.read(|e| e.rows().to_vec()) else {
            return;
        };
        sink.begin_reset();
        *self.shown.borrow_mut() = rows;
        sink.end_reset();
    }

    fn deliver_event(&self, event: Event, sink: &mut dyn QtSink) {
        match event {
            Event::RevisionChanged => sink.signal(BaseSignal::Revision),
            Event::GroupsChanged => sink.signal(BaseSignal::Groups),
            Event::SelectionChanged => sink.signal(BaseSignal::Selection),
            Event::PaneLost => sink.signal(BaseSignal::PaneLost),
            Event::PaneModelCreated => {
                let made = sink.make_pane_model();
                let old = self.pane.replace(made);
                if old != 0 {
                    self.dropping.borrow_mut().push_back(old);
                }
                self.created_since_changed.set(true);
            }
            Event::PaneModelChanged => {
                // `_clear_pane`: Python set the model to None before the signal; the engine
                // says so with the delete that follows the signal.
                if !self.created_since_changed.get() && self.queue.next_is(&Event::PaneModelDeleted)
                {
                    let old = self.pane.replace(0);
                    if old != 0 {
                        self.dropping.borrow_mut().push_back(old);
                    }
                }
                self.created_since_changed.set(false);
                sink.signal(BaseSignal::PaneModel);
            }
            Event::PaneModelDeleted => {
                let old = self.dropping.borrow_mut().pop_front();
                if let Some(old) = old {
                    sink.drop_pane_model(old);
                }
            }
            Event::Notify(title, text) => sink.notify(&title, &text),
            Event::ActionsChanged => sink.actions_changed(),
            Event::Log(level, text) => match level {
                "error" => log::error!("{text}"),
                "warning" => log::warn!("{text}"),
                _ => log::info!("{text}"),
            },
            Event::DataChanged(..) | Event::RowsInserted(..) | Event::RowsRemoved(..) => {
                log::error!("Row event without its rows: {event:?}");
                self.resync(sink);
            }
        }
    }

    /// The engine's rows (what the shown rows must read once a step is sent).
    #[cfg(test)]
    pub fn engine_rows(&self) -> Vec<Row> {
        self.read(|e| e.rows().to_vec()).unwrap_or_default()
    }

    /// The shown rows (the model's own copy).
    #[cfg(test)]
    pub fn shown_rows(&self) -> Vec<Row> {
        self.shown.borrow().clone()
    }
}

fn raise_line(raise: &Raise, slot: &str) -> String {
    raise.slot_line(slot)
}

/// An Undo or Redo list for the test helper: each step's label and links (`op`, `key` as
/// `[device, type name, id, mode]`, `mode`).
fn steps_json(steps: &[super::control_layout::Step]) -> Value {
    Value::Array(
        steps
            .iter()
            .map(|step| {
                json!({
                    "label": step.label,
                    "links": step.links.iter().map(|link| json!({
                        "op": link.op,
                        "key": link.key.as_ref().map(|k| json!([k.device, k.kind.name(), k.id, k.mode])),
                        "mode": link.mode,
                    })).collect::<Vec<_>>(),
                })
            })
            .collect(),
    )
}

fn strings(v: Vec<String>) -> Value {
    Value::Array(v.into_iter().map(Value::String).collect())
}

impl<P: Page> LayoutDriver for Driver<P> {
    fn pane_has_edits(&self) -> bool {
        self.engine.try_borrow().is_ok_and(|e| e.pane_dirty())
    }

    fn role_names(&self) -> Vec<String> {
        self.roles.clone()
    }

    fn row_count(&self) -> usize {
        self.shown.borrow().len()
    }

    fn data(&self, row: i64, role: i32) -> Option<Value> {
        let row = usize::try_from(row).ok()?;
        let index = usize::try_from(role - USER_ROLE - 1).ok()?;
        let name = self.roles.get(index)?;
        self.shown.borrow().get(row)?.get(name)
    }

    fn call(&self, call: BaseCall, sink: &mut dyn QtSink) -> Value {
        let name = call.name();
        if call.kind() == Call::Notice {
            self.step(name, Call::Notice, sink, move |e| match call {
                BaseCall::OnExternal => e.on_external(),
                BaseCall::OnReloaded => e.on_reloaded(),
                BaseCall::OnProfile => e.on_profile(),
                BaseCall::OnCantSend => e.on_cant_send(),
                BaseCall::OnModeRenamed(old, new) => e.on_mode_renamed(&old, &new),
                BaseCall::OnModeDeleted(mode) => e.on_mode_deleted(&mode),
                _ => e.rebuild(),
            });
            return Value::Null;
        }
        match call {
            BaseCall::Undo => self.unit_slot(name, sink, |e| e.undo()),
            BaseCall::Redo => self.unit_slot(name, sink, |e| e.redo()),
            BaseCall::FindQuery(key) => self
                .step(name, Call::Slot, sink, |e| e.find_query(&key))
                .unwrap_or_else(|| json!({})),
            BaseCall::SetMode(mode) => self.unit_step(name, sink, |e| e.set_mode(&mode)),
            BaseCall::DeleteAction(parent, index) => {
                Value::Bool(self.slot(name, sink, false, |e| e.delete_action(&parent, index)))
            }
            BaseCall::AddGroup(group) => self.unit_slot(name, sink, |e| e.add_group(&group)),
            BaseCall::RenameGroup(old, new) => {
                self.unit_slot(name, sink, |e| e.rename_group(&old, &new))
            }
            BaseCall::RemoveGroup(group) => self.unit_slot(name, sink, |e| e.remove_group(&group)),
            BaseCall::SetUserName(key, text) => {
                self.unit_slot(name, sink, |e| e.set_user_name(&key, &text))
            }
            BaseCall::HidesSystem(key) => Value::Bool(
                self.step(name, Call::Slot, sink, |e| e.hides_system(&key))
                    .unwrap_or(false),
            ),
            BaseCall::SetRowLabel(key, text, hide) => {
                self.unit_slot(name, sink, |e| e.set_row_label(&key, &text, hide))
            }
            BaseCall::MoveSelected(group) => {
                self.unit_slot(name, sink, |e| e.move_selected(&group))
            }
            BaseCall::DeleteParents(keys) => {
                self.unit_slot(name, sink, |e| e.delete_parents(&keys))
            }
            BaseCall::MoveRow(source, target) => {
                self.unit_slot(name, sink, |e| e.move_row(&source, &target))
            }
            BaseCall::MoveParent(source, target, how) => {
                self.unit_slot(name, sink, |e| e.move_parent(&source, &target, &how))
            }
            BaseCall::SortBySystem => self.unit_slot(name, sink, |e| e.sort_by_system()),
            BaseCall::SortByName => self.unit_slot(name, sink, |e| e.sort_by_name()),
            BaseCall::SortGroupNames => self.unit_slot(name, sink, |e| e.sort_group_names()),
            BaseCall::MoveGroupUp(group) => self.unit_slot(name, sink, |e| e.move_group_up(&group)),
            BaseCall::MoveGroupDown(group) => {
                self.unit_slot(name, sink, |e| e.move_group_down(&group))
            }
            BaseCall::SetFilter(search, kind, ungrouped, no_writer, no_actions) => {
                self.unit_step(name, sink, |e| {
                    e.set_filter(&search, &kind, ungrouped, no_writer, no_actions);
                })
            }
            BaseCall::SetCantSendOnly(on) => {
                self.unit_step(name, sink, |e| e.set_cant_send_only(on))
            }
            BaseCall::SetSelection(keys) => self.unit_step(name, sink, |e| e.set_selection(&keys)),
            BaseCall::BeginPane(parent, index) => {
                json!(self.slot(name, sink, 0, |e| e.begin_pane(&parent, index)))
            }
            BaseCall::BeginNewAction(parent) => {
                json!(self.slot(name, sink, 0, |e| e.begin_new_action(&parent)))
            }
            BaseCall::PaneDirty => Value::Bool(
                self.step(name, Call::Slot, sink, |e| e.pane_dirty())
                    .unwrap_or(false),
            ),
            BaseCall::CommitPane => json!(self.slot(name, sink, 0, |e| e.commit_pane())),
            BaseCall::DiscardPane => self.unit_step(name, sink, |e| e.discard_pane()),
            BaseCall::EndPane => self.unit_step(name, sink, |e| e.end_pane()),
            BaseCall::KeyAt(row) => Value::String(
                self.step(name, Call::Slot, sink, |e| e.key_at(row))
                    .unwrap_or_default(),
            ),
            _ => Value::Null,
        }
    }

    fn property(&self, property: BaseProperty) -> Value {
        self.read(|e| match property {
            BaseProperty::CanUndo => Value::Bool(e.can_undo()),
            BaseProperty::CanRedo => Value::Bool(e.can_redo()),
            BaseProperty::LastChange => Value::String(e.last_change()),
            BaseProperty::Undone => Value::String(e.undone()),
            BaseProperty::UndoTip => Value::String(e.undo_tip()),
            BaseProperty::RedoTip => Value::String(e.redo_tip()),
            BaseProperty::ParentCount => json!(e.parent_count()),
            BaseProperty::ParentTitles => strings(e.parent_titles()),
            BaseProperty::SelectionLabel => Value::String(e.selection_label()),
            BaseProperty::Groups => e.groups(),
        })
        .unwrap_or(Value::Null)
    }

    fn pane_model(&self) -> usize {
        self.pane.get()
    }

    fn layout_state(&self) -> Value {
        self.read(|e| {
            let (undo, redo) = e.undo_depth();
            let (undo_steps, redo_steps) = e.step_summaries();
            json!({
                "undo_steps": undo_steps,
                "redo_steps": redo_steps,
                "mode": e.mode(),
                "rows": e.rows().iter().map(Row::to_json).collect::<Vec<_>>(),
                "undo": undo,
                "redo": redo,
                "selected": e.selected(),
                "pane_key": e.pane_key(),
                "pane_shadow_mode": e.pane_shadow_mode(),
                "pane_whole": e.pane_whole(),
                "roles": e.role_names(),
                "undo_steps": steps_json(e.steps().0),
                "redo_steps": steps_json(e.steps().1),
                "writing": e.writing(),
            })
        })
        .unwrap_or(Value::Null)
    }
}

// ---- A page over an in-memory store (the Python smoke and the tests) --------------------------

/// A page whose layout store is a plain list (groups, then items in order), its profile
/// questions answered by `profile`, its engine stream sent into `queue`. The smoke test's page
/// (`gremlin_ui.new_control_layout_test_model`) and the queue tests' page; the real pages are
/// B, C and D.
pub struct MemoryPage<A: ProfileAccess> {
    pub profile: A,
    pub queue: EventQueue,
    pub guid: String,
    pub groups: Vec<String>,
    pub items: Vec<Item>,
}

impl<A: ProfileAccess> MemoryPage<A> {
    /// `items`: a list of `{kind, id, system_name, group?, second_name?}` (kind: `button`,
    /// `axis`, `hat`, `key`).
    pub fn new(
        profile: A,
        queue: EventQueue,
        guid: &str,
        groups: &[String],
        items: &Value,
    ) -> Self {
        let items = items
            .as_array()
            .map(|list| list.iter().filter_map(memory_item).collect())
            .unwrap_or_default();
        Self {
            profile,
            queue,
            guid: guid.to_owned(),
            groups: groups.to_vec(),
            items,
        }
    }

    fn pos(&self, identifier: &str) -> Res<usize> {
        self.items
            .iter()
            .position(|i| i.identifier == identifier)
            .ok_or_else(|| Raise::new("KeyError", &format!("'{identifier}'")))
    }
}

fn memory_item(d: &Value) -> Option<Item> {
    let kind = InputType::from_name(d.get("kind")?.as_str()?).ok()?;
    let id = d.get("id")?.as_i64()?;
    let name = d.get("system_name").and_then(Value::as_str).unwrap_or("");
    let text = |k: &str| d.get(k).and_then(Value::as_str).unwrap_or("").to_owned();
    Some(Item {
        kind,
        id,
        identifier: format!("{}-{id}", kind.name()),
        group: d
            .get("group")
            .and_then(Value::as_str)
            .filter(|g| !g.is_empty())
            .map(str::to_owned),
        system_name: name.to_owned(),
        second_name: text("second_name"),
        label: text("second_name"),
        row_title: name.to_owned(),
        choice_label: name.to_owned(),
        hide_system: d.get("hide_system").and_then(Value::as_bool),
        code: None,
    })
}

fn item_json(item: &Item) -> Value {
    json!({
        "kind": item.kind.name(),
        "id": item.id,
        "system_name": item.system_name,
        "group": item.group,
        "second_name": item.second_name,
        "hide_system": item.hide_system,
    })
}

impl<A: ProfileAccess> ProfileAccess for MemoryPage<A> {
    forward_profile!(profile);
}

impl<A: ProfileAccess> Page for MemoryPage<A> {
    fn event(&self, event: &Event) {
        self.queue.event(event);
    }
    fn rows_changed(&self, change: RowChange) {
        self.queue.rows(change);
    }
    fn device_guid(&self) -> String {
        self.guid.clone()
    }
    fn identifier(&self, kind: InputType, input_id: i64) -> String {
        format!("{}-{input_id}", kind.name())
    }
    fn emit_store_changed(&mut self) {
        self.queue.page_signal("storeChanged");
    }
    fn memento(&self) -> Value {
        json!({"groups": self.groups, "items": self.items.iter().map(item_json).collect::<Vec<_>>()})
    }
    fn restore_memento(&mut self, m: &Value) -> Res<()> {
        self.groups = m["groups"]
            .as_array()
            .map(|g| {
                g.iter()
                    .filter_map(|x| x.as_str().map(str::to_owned))
                    .collect()
            })
            .unwrap_or_default();
        self.items = m["items"]
            .as_array()
            .map(|list| list.iter().filter_map(memory_item).collect())
            .unwrap_or_default();
        Ok(())
    }
    fn group_names(&self) -> Vec<String> {
        self.groups.clone()
    }
    fn ordered(&self) -> Vec<Item> {
        self.items.clone()
    }
    fn exists(&self, identifier: &str) -> bool {
        self.items.iter().any(|i| i.identifier == identifier)
    }
    fn item(&self, identifier: &str) -> Option<Item> {
        self.items
            .iter()
            .find(|i| i.identifier == identifier)
            .cloned()
    }
    fn ensure_group(&mut self, name: &str) -> Res<()> {
        if name.is_empty() {
            return Err(Raise::new("GremlinError", "'Give the group a name'"));
        }
        if !self.groups.iter().any(|g| g == name) {
            self.groups.push(name.to_owned());
        }
        Ok(())
    }
    fn rename_group(&mut self, old: &str, new: &str) -> Res<()> {
        if new.is_empty() || self.groups.iter().any(|g| g == new) {
            return Err(Raise::new("GremlinError", "'That name is taken'"));
        }
        for g in &mut self.groups {
            if g == old {
                new.clone_into(g);
            }
        }
        for item in &mut self.items {
            if item.group.as_deref() == Some(old) {
                item.group = Some(new.to_owned());
            }
        }
        Ok(())
    }
    fn delete_group(&mut self, name: &str) -> Res<()> {
        self.groups.retain(|g| g != name);
        for item in &mut self.items {
            if item.group.as_deref() == Some(name) {
                item.group = None;
            }
        }
        Ok(())
    }
    fn place(&mut self, identifier: &str, group: Option<&str>, before: Option<&str>) -> Res<()> {
        let at = self.pos(identifier)?;
        let mut item = self.items.remove(at);
        item.group = group.filter(|g| !g.is_empty()).map(str::to_owned);
        let to = before
            .and_then(|b| self.items.iter().position(|i| i.identifier == b))
            .unwrap_or(self.items.len());
        self.items.insert(to, item);
        Ok(())
    }
    fn move_group_before(&mut self, name: &str, before: Option<&str>) -> Res<()> {
        self.groups.retain(|g| g != name);
        let to = before
            .and_then(|b| self.groups.iter().position(|g| g == b))
            .unwrap_or(self.groups.len());
        self.groups.insert(to, name.to_owned());
        Ok(())
    }
    fn sort_within(&mut self, how: &str) -> Res<()> {
        if how == "user" {
            self.items.sort_by(|a, b| a.label.cmp(&b.label));
        } else {
            self.items.sort_by(|a, b| a.system_name.cmp(&b.system_name));
        }
        Ok(())
    }
    fn sort_groups(&mut self) -> Res<()> {
        self.groups.sort();
        Ok(())
    }
    fn set_user_label(&mut self, identifier: &str, text: &str) -> Res<()> {
        let at = self.pos(identifier)?;
        text.clone_into(&mut self.items[at].second_name);
        text.clone_into(&mut self.items[at].label);
        Ok(())
    }
    fn delete(&mut self, identifier: &str) -> Res<()> {
        let at = self.pos(identifier)?;
        self.items.remove(at);
        Ok(())
    }
    fn set_hide_system(&mut self, identifier: &str, hide: bool) {
        if let Ok(at) = self.pos(identifier) {
            self.items[at].hide_system = Some(hide);
        }
    }
}

/// An input key from the profile backend's tuple `(device, type name, id, mode)`.
pub fn input_key(device: String, kind: &str, id: i64, mode: String) -> Option<InputKey> {
    Some(InputKey {
        device,
        kind: InputType::from_name(kind).ok()?,
        id,
        mode,
    })
}

#[cfg(test)]
mod tests;
