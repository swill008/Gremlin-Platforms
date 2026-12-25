// SPDX-License-Identifier: GPL-3.0-only

//! The Binding Flow Editor's rules (16 S54-S114, S153-S161, S189-S203; 13 S161-S177): the
//! window's state (what is shown, the selection, the Setup and Library panels, the zoom, Follow
//! Presses, Fade Highlights, the last refusal, the lights, the one open settings dialog) and
//! every invokable's rule, with no Qt. The Qt object is [`crate::flow_editor_model`]; the
//! program is the installed [`FlowEditorEnv`].
//!
//! Every change the window makes to the profile is one named step on the profile's one Undo
//! list (`record_step` with `StepPlace::FlowEditor`, 16 S77, S86, S88), and the window then
//! calls the env's `announce` once the lock is let go (R6). A refused change makes no step and
//! sets `refusal` (16 S80, R3). No env call is made inside `with_profile` (R7). Every text is
//! made here; QML only lays it out.

mod box_lines;
mod boxes_card;
mod central_edits;
mod central_json;
pub(crate) mod chart;
mod clipboard; // Cut, Copy, Paste Here, Copy/Paste Format and Settings, Select Same Kind (LG17)
mod control_values;
mod edits;
mod frames; // FRAMES (pf9/frames, D-16-FRAMES): the labelled frames
mod gate_leaders; // gate leaders: the leader into a Mode or Claim gate (gates design pass)
mod grid; // GRID hook (D-16-NO-BANDS): the ruler guides and Snap to Grid.
mod insert_flow;
mod layouts; // Reset Layout, the four layouts and Default Layout (62 a, 63 a, 65 a)
mod leader_defaults; // Options › Leader Defaults (to-do 272 L4)
mod leaders; // leaders: chart_json's `leaders`, the leader calls (to-do 272)
pub(crate) mod library_panel;
mod lights;
mod make_flow;
mod setup;
mod sizes; // the size the person gave an item, Reset Size (gates design pass)
mod status;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod tests_box_lines;
#[cfg(test)]
mod tests_boxes_card;
#[cfg(test)]
mod tests_central;
#[cfg(test)]
mod tests_central_optin;
#[cfg(test)]
mod tests_central_select;
#[cfg(test)]
mod tests_clipboard; // LG17 78 a, 79 a
#[cfg(test)]
mod tests_control_values;
#[cfg(test)]
mod tests_follow;
#[cfg(test)]
mod tests_frames; // FRAMES (pf9/frames)
#[cfg(test)]
mod tests_gate_leaders;
#[cfg(test)]
mod tests_grid;
#[cfg(test)]
mod tests_items;
#[cfg(test)]
mod tests_layouts;
#[cfg(test)]
mod tests_leaders;
#[cfg(test)]
mod tests_library;
#[cfg(test)]
mod tests_mode_focus;
#[cfg(test)]
mod tests_setup_claims;
#[cfg(test)]
mod tests_sizes;
#[cfg(test)]
mod tests_unbound;
#[cfg(test)]
mod tests_values;
mod text_sizes; // G10: Options › Text Size, and the Options menu's settings
mod unbound; // what is unbound: Show Unbound Items, the Setup group, Show on Map (69 a, 70 a)
mod values;
mod wraps; // 16 S371 (L24 a): the rows the screen measured each box's wrapped lines to need

use std::cell::RefCell;
use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};

use gremlin_core::event::{Event, InputId, InputType, InputValue};
use gremlin_core::flow::{self, FlowGraph, LeaderLook, Place};
use gremlin_core::notices::Notice;
use gremlin_core::profile_model::{
    normalize_uuid, DraftId, InputKey, PagePart, PageRestore, ProfileModel, Refusal, StepKind,
    StepPlace,
};
use gremlin_core::profile_xml::Element;
use gremlin_core::wiring::path_record::PathRecord;
use serde_json::{json, Value};

pub use chart::{Chart, Known};
pub use library_panel::{FitsControl, LibraryState};
pub use setup::{control_label, Filter, SetupState};
pub use text_sizes::{TextKind, TextSizes, KINDS};

use crate::backends::flow_editor::{FlowEditorEnv, FlowRunState, LiveNews, Stamp};
use crate::backends::flow_insert::{self, FlowInsertWorld};
use crate::binding_pages::live_follow;
use crate::device_map::options::FLOW_PANELS;
use crate::input_listener::significance;

/// The window's own title (01 S57; the title bar puts the program and version first).
pub const WINDOW_TITLE: &str = "Binding Flow Editor";
/// The control box's settings form (16 S85).
pub const CONTROL_FORM: &str = "qml/FlowControlSettings.qml";
/// The panels and the ids their state is kept under (16 S55, S65; 2.1), the ids of
/// `options::FLOW_PANELS`.
pub const PANELS: [(&str, &str); 3] = [
    ("setup", FLOW_PANELS[0]),
    ("library", FLOW_PANELS[1]),
    ("shortcuts", FLOW_PANELS[2]),
];
/// What View › Reset Panels puts back (16 S59): the two panels; the Keyboard Shortcuts
/// window's pin stays, as the Device Mapping Editor's `shortcuts` does (2.1).
pub const RESET_PANELS: [&str; 2] = [FLOW_PANELS[0], FLOW_PANELS[1]];
/// The zoom's range (16 S102).
pub const ZOOM_PERCENT: (i32, i32) = (10, 400);
/// An edit with no open profile.
pub const NO_PROFILE: &str = "No profile is open.";

/// What the chart shows (16 S63): everything, a device's controls (`control` "") or one control.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum View {
    Everything,
    Control { device: String, control: String },
}

/// The selection (`selection_json`), Rust's (2.1).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Selection {
    pub boxes: Vec<String>,
    /// The selected leaders, by id (to-do 272 L15: a click selects one).
    pub leaders: Vec<String>,
    /// The selected spine (its leader, its index): Delete deletes it (L15).
    pub spine: Option<(String, usize)>,
    /// FRAMES (pf9/frames): the selected labelled frames, by id; a frame is selected alone
    /// (`frames.rs` `select_frame`), and selecting a box clears them.
    pub frames: Vec<String>,
}

/// What the control box dialog holds at OK (USER 1 a; CONTROLBOX's `HeldBindingEdits`): each
/// None when unchanged.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ControlEdits {
    pub behavior: Option<InputType>,
    pub virtual_button: Option<Option<Element>>,
    pub note: Option<String>,
}

/// The one settings dialog the window has open (USER 4 a).
#[derive(Clone, Debug)]
pub enum Dialog {
    /// A box's dialog over its box draft (3.5).
    Box {
        box_id: String,
        draft: DraftId,
        mode: String,
        name: String,
        answer: String,
        /// The open profile's model it was opened on (`ProfileModel::id`, 05 S30).
        profile: u64,
    },
    /// The control box's dialog (16 S85): CONTROLBOX's model at `model` holds its edits.
    Control {
        start: String,
        key: InputKey,
        mode: String,
        name: String,
        answer: String,
        model: usize,
        profile: u64,
    },
    /// The settings window of several boxes of one kind (contract edit-on-the-chart 3.9): one
    /// held draft per box, opened by `boxes_edit`, until OK or Cancel.
    Boxes {
        boxes: Vec<(String, DraftId)>,
        kind: String,
        answer: String,
        profile: u64,
    },
}

impl Dialog {
    /// The mode the dialog edits in; the several-box window edits in none of its own.
    fn mode(&self) -> &str {
        match self {
            Self::Box { mode, .. } | Self::Control { mode, .. } => mode,
            Self::Boxes { .. } => "",
        }
    }

    fn name(&self) -> &str {
        match self {
            Self::Box { name, .. } | Self::Control { name, .. } => name,
            Self::Boxes { kind, .. } => kind,
        }
    }

    fn answer(&self) -> &str {
        match self {
            Self::Box { answer, .. }
            | Self::Control { answer, .. }
            | Self::Boxes { answer, .. } => answer,
        }
    }

    fn profile(&self) -> u64 {
        match self {
            Self::Box { profile, .. }
            | Self::Control { profile, .. }
            | Self::Boxes { profile, .. } => *profile,
        }
    }

    /// The dialog's mode was renamed (05 S29): it stays open on the new name, its answer
    /// retitled ("… · Mode <new>").
    fn rename_mode(&mut self, new: &str) {
        if let Self::Control { key, .. } = self {
            new.clone_into(&mut key.mode);
        }
        let (Self::Box { mode, answer, .. } | Self::Control { mode, answer, .. }) = self else {
            return;
        };
        if let Ok(mut json) = serde_json::from_str::<Value>(answer) {
            let title = json["title"].as_str().unwrap_or_default();
            let old_tail = format!("Mode {mode}");
            if let Some(head) = title.strip_suffix(old_tail.as_str()) {
                json["title"] = json!(format!("{head}Mode {new}"));
            }
            json["mode"] = json!(new);
            *answer = json.to_string();
        }
        new.clone_into(mode);
    }
}

/// What a rule asks the Qt object to do afterwards, in order.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Out {
    /// `openSettings(json)`.
    OpenSettings(String),
    /// `closeSettings`.
    CloseSettings,
    /// Make CONTROLBOX's binding model for the control box dialog (16 S85).
    MakeControlModel,
    /// Free the control box model at this address (`delete_later`).
    FreeModel(usize),
    /// `lightsChanged`.
    Lights,
    /// `found`.
    Found,
}

/// The Binding Flow Editor's state and rules.
pub struct FlowEditor {
    env: Arc<dyn FlowEditorEnv>,
    view: View,
    /// The mode a picked control with no binding is drawn in (16 S63).
    picked_mode: String,
    selection: Selection,
    setup: SetupState,
    library: LibraryState,
    zoom: i32,
    /// View › Show Only a Mode (D-16-MODE-DIM): the chosen mode, "" for All Modes. A view state
    /// kept with the window: no edit, no Undo step; `refresh` clears a mode the profile lost.
    mode_focus: String,
    /// View › Fade Highlights (D-16-LIGHTS-PER-CONTROL): on, QML fades each control's lights;
    /// off, they stay until that control's next event.
    fade: bool,
    refusal: String,
    found: Option<Value>,
    pressed: Option<String>,
    /// Each control's lights and the status bar's event line (16 S107, S112).
    lights: lights::Lights,
    dialog: Option<Dialog>,
    chart: RefCell<Option<Chart>>,
    out: Vec<Out>,
    /// The program side of a library insert ([`flow_insert::installed`] at the start).
    insert_world: Option<Arc<dyn FlowInsertWorld>>,
    /// The one value open in place on the chart (16 S83-S92; contract edit-on-the-chart 3.4).
    value_edit: Option<values::ValueEdit>,
    /// GRID hook (D-16-NO-BANDS, 16 S340): Snap to Grid's size while it is on (`grid.rs`).
    snap_grid: Option<i32>,
    /// Options › Text Size (G10; `text_sizes.rs`): read from the program settings at the start.
    text_sizes: TextSizes,
    /// Options › Leader Defaults (`leader_defaults.rs`): the look a new leader gets.
    leader_defaults: LeaderLook,
    /// What Copy Format holds for Paste Format (to-do 272 L13), None before a copy.
    held_format: Option<LeaderLook>,
    /// What the right-click Cut or Copy holds for Paste Here (LG17 78 a; `clipboard.rs`).
    held_boxes: Option<clipboard::Held>,
    /// A box's size Copy Format holds (79 a).
    held_size: Option<flow::SavedSize>,
    /// The box Copy Settings holds, as it was then (79 a).
    held_settings: Option<Element>,
    /// 16 S371 (L24 a; `wraps.rs`): the rows each box's lines need as the screen measured them.
    wraps: wraps::Wraps,
}

/// "" when done, else the sentence.
fn answer(result: Result<(), Refusal>) -> String {
    result.err().map(|r| r.0).unwrap_or_default()
}

/// The lights' `at_ms`: `at` in milliseconds since 1970.
fn wall_ms(at: SystemTime) -> u64 {
    at.duration_since(UNIX_EPOCH)
        .map_or(0, |d| u64::try_from(d.as_millis()).unwrap_or(u64::MAX))
}

impl FlowEditor {
    /// A window opened as it was left: everything shown the first time (16 S141).
    pub fn new(env: Arc<dyn FlowEditorEnv>) -> Self {
        let text_sizes = text_sizes::saved(&*env);
        let leader_defaults = leader_defaults::saved(&*env);
        Self {
            env,
            view: View::Everything,
            picked_mode: String::new(),
            selection: Selection::default(),
            setup: SetupState::default(),
            library: LibraryState::default(),
            zoom: 100,
            mode_focus: String::new(),
            fade: true,
            refusal: String::new(),
            found: None,
            pressed: None,
            lights: lights::Lights::default(),
            dialog: None,
            chart: RefCell::new(None),
            out: Vec::new(),
            insert_world: flow_insert::installed(),
            value_edit: None,
            snap_grid: None,
            text_sizes,
            leader_defaults,
            held_format: None,
            held_boxes: None,
            held_size: None,
            held_settings: None,
            wraps: wraps::Wraps::new(),
        }
    }

    /// Another program side for library inserts (tests hand a fake).
    pub fn set_insert_world(&mut self, world: Option<Arc<dyn FlowInsertWorld>>) {
        self.insert_world = world;
        self.refresh();
    }

    pub fn env(&self) -> Arc<dyn FlowEditorEnv> {
        Arc::clone(&self.env)
    }

    /// What the Qt object must do now, oldest first.
    pub fn take_out(&mut self) -> Vec<Out> {
        std::mem::take(&mut self.out)
    }

    // ---- reading the profile --------------------------------------------------------------

    /// `f` over the open profile; None when there is none. The env is not called inside.
    fn read<T>(&self, f: impl FnOnce(&mut ProfileModel) -> T) -> Option<T> {
        let mut f = Some(f);
        let mut out = None;
        self.env.with_profile(&mut |model| {
            if let Some(f) = f.take() {
                out = Some(f(model));
            }
        });
        out
    }

    fn known(&self) -> Known {
        Known {
            facts: self.env.facts(),
            run: self.env.run_state(),
            // Read for the chart only (`with_chart`): the box lines' facts.
            values: Default::default(),
            text: self.text_sizes,
            wraps: self.wraps(),
        }
    }

    /// The profile or another window changed something: the chart is made again on the next
    /// read, and the selection keeps what is still drawn.
    pub fn refresh(&mut self) {
        // A chosen mode the profile lost (removed, renamed) ends with All Modes, no error.
        if !self.mode_focus.is_empty()
            && !self
                .read(|m| m.mode_exists(&self.mode_focus))
                .unwrap_or(false)
        {
            self.mode_focus.clear();
        }
        *self.chart.borrow_mut() = None;
        let drawn = self.with_chart(|chart| chart.drawn.clone());
        if let Some(boxes) = drawn {
            self.selection.boxes.retain(|id| boxes.contains(id));
        }
        self.keep_drawn_leaders();
        self.prune_dim_selection();
        // An open value whose box went is closed as Esc closes it (05 S26).
        self.drop_value_if_gone();
        // FRAMES hook (pf9/frames): a frame deleted elsewhere (Undo, another window) leaves it.
        self.keep_selected_frames();
    }

    /// `f` over the chart last made (made now when there is none).
    /// The gates read the Run's mode and pause (R8; 16 S70, S73, S75), and no notice reports a
    /// mode switch during a Run (a Pause or Resume with no press comes as `LiveNews::RunState`),
    /// so a chart made for another state is made again.
    fn with_chart<T>(&self, f: impl FnOnce(&Chart) -> T) -> Option<T> {
        let mut known = self.known();
        let stale = self
            .chart
            .borrow()
            .as_ref()
            .is_none_or(|c| !c.made_for(&known.run));
        if stale {
            // The box lines' facts, read before the lock (R7).
            known.values = self.env.value_facts();
            let picked = self.shown_mode(&known.run);
            // 16 S197: what this PC and the program have for the boxes, read before the lock (R7),
            // for the red marks of a box that names something missing.
            let lacks = self.insert_world.as_ref().and_then(|world| {
                let boxes = self.read(|m| m.document().library.clone())?;
                Some(world.box_facts(&boxes))
            });
            let built = self.read(|m| {
                // GRID hook (D-16-NO-BANDS): new items land on the grid (16 S340).
                m.set_new_item_grid(self.snap_grid);
                let chart = chart::build_with(
                    m,
                    &known,
                    &self.view,
                    &picked,
                    lacks.as_ref(),
                    &self.mode_focus,
                    &self.view_options(),
                );
                // Laid out once (16 S99): what was drawn for the first time stays there, kept by
                // the profile's model whether or not this window stays open.
                m.keep_first_places(&chart.fresh);
                // L16: the boxes a box the program added pushed right in its row stay there.
                m.keep_room(&chart.laid.room);
                // 16 S97, S324: what comes from another profile lands below the boxes as drawn.
                m.keep_drawn_heights(&chart.heights);
                chart
            });
            *self.chart.borrow_mut() = built;
        }
        self.chart.borrow().as_ref().map(f)
    }

    /// The mode the status bar shows (R8), else the profile's first mode.
    fn status_mode(&self, run: &FlowRunState) -> String {
        if !run.mode.is_empty() {
            return run.mode.clone();
        }
        self.read(|m| m.first_mode()).unwrap_or_default()
    }

    /// The mode a picked control is shown in: the mode it was asked for, else the status mode.
    fn shown_mode(&self, run: &FlowRunState) -> String {
        if self.picked_mode.is_empty() {
            self.status_mode(run)
        } else {
            self.picked_mode.clone()
        }
    }

    // ---- properties -----------------------------------------------------------------------

    /// The window's own title (01 S57): "Binding Flow Editor - <profile file>".
    pub fn title(&self) -> String {
        let file = self.env.profile_file();
        if file.is_empty() {
            WINDOW_TITLE.to_owned()
        } else {
            format!("{WINDOW_TITLE} - {file}")
        }
    }

    pub fn chart_json(&self) -> String {
        self.with_chart(|c| c.json.to_string())
            .unwrap_or_else(|| "{}".to_owned())
    }

    pub fn selection_json(&self) -> String {
        let spine = self
            .selection
            .spine
            .as_ref()
            .map(|(leader, index)| json!({"leader": leader, "index": index}));
        json!({
            "boxes": self.selection.boxes,
            "leaders": self.selection.leaders,
            "spine": spine,
            "frames": self.selection.frames,
        })
        .to_string()
    }

    pub fn selection(&self) -> &Selection {
        &self.selection
    }

    pub fn setup_json(&self) -> String {
        let source = self.env.setup_source();
        let known = self.known();
        self.read(|m| setup::setup_json(&self.setup, &source, m, known.facts()))
            .map_or_else(|| "{}".to_owned(), |v| v.to_string())
    }

    /// The control **Fits** follows: one control shown and Fits not switched off (16 S159,
    /// S160).
    fn fits(&self, known: &Known) -> Option<FitsControl> {
        if self.library.fits_off {
            return None;
        }
        self.shown_control(known)
    }

    /// The one shown control's name and what it passes (its first binding's Treat as in the
    /// shown mode, else its own type).
    fn shown_control(&self, known: &Known) -> Option<FitsControl> {
        let View::Control { device, control } = &self.view else {
            return None;
        };
        let (kind, id) = setup::parse_control(control)?;
        let mode = self.shown_mode(&known.run);
        self.read(|m| {
            let graph = FlowGraph::of(m.document());
            let first = chart::control_starts(&graph, device, control, &mode)
                .into_iter()
                .next();
            let input = first
                .and_then(|s| m.input_type_of(&s.start))
                .unwrap_or(kind);
            FitsControl {
                label: setup::control_label(known.facts(), device, kind, id),
                input,
            }
        })
    }

    pub fn library_json(&self) -> String {
        self.library_value().to_string()
    }

    pub fn status_json(&self) -> String {
        let known = self.known();
        let mode = self.status_mode(&known.run);
        let (device_name, label) = match &self.view {
            View::Control { device, control } => self
                .read(|m| {
                    let held = setup::held_name(m.document(), device);
                    let name = setup::device_name(known.facts(), device, &held);
                    let label = setup::parse_control(control)
                        .map(|(k, id)| setup::control_label(known.facts(), device, k, id))
                        .unwrap_or_default();
                    (name, label)
                })
                .unwrap_or_default(),
            View::Everything => (String::new(), String::new()),
        };
        let editing = self.dialog.as_ref().map(Dialog::name);
        // Asked before the lock (R7): both read the profile and the env themselves.
        let editing_value = self.editing_words();
        let selected = self.selected_words();
        self.read(|m| {
            let parts = status::StatusParts {
                zoom_percent: self.zoom,
                shown: status::shown_text(m, &self.view, &device_name, &label, &self.mode_focus),
                mode: &mode,
                running: known.run.running,
                last_event: self.lights.line(),
                editing,
                editing_value,
                selected,
                pressed: self.pressed.as_deref(),
            };
            status::status_json(m, &parts).to_string()
        })
        .unwrap_or_else(|| "{}".to_owned())
    }

    pub fn lights_json(&self) -> String {
        self.lights.json().to_string()
    }

    pub fn found_json(&self) -> String {
        self.found
            .as_ref()
            .map_or_else(|| "{}".to_owned(), Value::to_string)
    }

    pub fn refusal(&self) -> &str {
        &self.refusal
    }

    pub fn running(&self) -> bool {
        self.env.run_state().running
    }

    pub fn paused(&self) -> bool {
        self.env.run_state().paused
    }

    pub fn settings_open(&self) -> bool {
        self.dialog.is_some()
    }

    /// A settings dialog holds edits not applied yet (05 S26: EDFRAME's leave-the-editor guard
    /// and its program-exit check): the profile's one fact (`ProfileModel::settings_have_edits`:
    /// the control box dialog's held edits, USER 1 a), or an open box draft that differs from
    /// its box). False with no profile open.
    pub fn settings_have_edits(&self) -> bool {
        self.read(|m| m.settings_have_edits()).unwrap_or(false)
    }

    pub fn dialog(&self) -> Option<&Dialog> {
        self.dialog.as_ref()
    }

    /// 16 S84, S93: greyed while a settings dialog is open, and while the profile is running
    /// unless the newest step is a move.
    pub fn can_undo(&self) -> bool {
        self.read(|m| m.can_binding_undo()).unwrap_or(false)
    }

    pub fn can_redo(&self) -> bool {
        self.read(|m| m.can_binding_redo()).unwrap_or(false)
    }

    /// "Undo <name>" (16 S86).
    pub fn undo_text(&self) -> String {
        match self
            .read(|m| m.binding_undo_label_in(StepPlace::FlowEditor))
            .flatten()
        {
            Some(label) => format!("Undo {label}"),
            None => "Undo".to_owned(),
        }
    }

    /// "Redo <name>" (16 S86).
    pub fn redo_text(&self) -> String {
        match self
            .read(|m| m.binding_redo_label_in(StepPlace::FlowEditor))
            .flatten()
        {
            Some(label) => format!("Redo {label}"),
            None => "Redo".to_owned(),
        }
    }

    /// Options › Switch the Map to the Control You Move (16 S106): the program's option, read
    /// at each press, so it is never a copy.
    pub fn follow_presses(&self) -> bool {
        self.env.follow_switch()
    }

    /// What turned dim leaves the selection at once (D-16-MODE-DIM).
    fn prune_dim_selection(&mut self) {
        let dim = self
            .with_chart(|chart| chart.dim.clone())
            .unwrap_or_default();
        self.selection.boxes.retain(|id| !dim.contains(id));
        self.selection.leaders.retain(|id| !dim.contains(id));
        if self
            .selection
            .spine
            .as_ref()
            .is_some_and(|(id, _)| !self.selection.leaders.contains(id))
        {
            self.selection.spine = None;
        }
    }

    /// The chosen mode ("" = All Modes).
    pub fn mode_focus(&self) -> String {
        self.mode_focus.clone()
    }

    pub fn fade_highlights(&self) -> bool {
        self.fade
    }

    /// Whether an axis reading counts for press to find and the lights (16 S105, S112;
    /// D-16-AXIS-ONE-RULE): the program's one `Significance` answers, the rule Listen and the
    /// Device Bindings page's highlight use (it moved more than a third of its travel from where
    /// it was last seen). QML asks once per axis per read; the answer is shared state with those
    /// other users, so there is no copy of the rule here.
    pub fn axis_significant(&self, device: &str, index: i32, value: f64) -> bool {
        let Ok(index) = u32::try_from(index) else {
            return false;
        };
        let event = Event::new(
            InputType::JoystickAxis,
            InputId::Index(index),
            device,
            InputValue::Axis(value),
        );
        significance::program().should_process(&event, self.env.clock().monotonic())
    }

    pub fn zoom_percent(&self) -> i32 {
        self.zoom
    }

    pub fn view(&self) -> &View {
        &self.view
    }

    // ---- looking (13 S169) ----------------------------------------------------------------

    /// Shows one control (16 S63; 13 S162): "" when shown, else `{"error", "code"}`. `control`
    /// is R5's text or the control's shown name on that device, any case; `device` is its id or
    /// its shown name (`device_match::find`).
    pub fn show_control(&mut self, device: &str, control: &str, mode: &str) -> String {
        let source = self.env.setup_source();
        let known = self.known();
        let found = self
            .read(|m| setup::find_control(&source, m, known.facts(), device, control))
            .unwrap_or_else(|| setup::Lookup::Missing(NO_PROFILE.to_owned()));
        match found {
            setup::Lookup::One(device, text) => {
                self.setup.selected = format!("{device}/{text}");
                self.view = View::Control {
                    device,
                    control: text,
                };
                mode.clone_into(&mut self.picked_mode);
                self.pressed = None;
                self.refresh();
                String::new()
            }
            setup::Lookup::Missing(sentence) => {
                json!({"error": sentence, "code": "not_found"}).to_string()
            }
            setup::Lookup::Several(sentence) => {
                json!({"error": sentence, "code": "bad_args"}).to_string()
            }
        }
    }

    /// View › Show Everything (16 S63).
    pub fn show_everything(&mut self) -> String {
        self.view = View::Everything;
        self.picked_mode.clear();
        self.pressed = None;
        self.refresh();
        String::new()
    }

    /// The Setup tree's filter and Find (16 S62; 13 S169).
    pub fn setup_filter(&mut self, filter: &str, find: &str) -> String {
        let Some(filter) = Filter::named(filter) else {
            return self.refuse(format!("No filter {filter}."));
        };
        self.setup.filter = filter;
        find.clone_into(&mut self.setup.find);
        String::new()
    }

    /// A Setup row picked (R5's ids): a control shows it, a device row shows its controls, a
    /// mode or output row only selects.
    pub fn setup_select(&mut self, row: &str) -> String {
        if row.starts_with("mode/") || row.starts_with("output/") {
            row.clone_into(&mut self.setup.selected);
            return String::new();
        }
        let Some((device, control)) = row.split_once('/') else {
            return self.refuse(format!("No row {row}."));
        };
        if control.is_empty() {
            self.setup.selected = format!("{}/", normalize_uuid(device));
            self.view = View::Control {
                device: normalize_uuid(device),
                control: String::new(),
            };
            self.picked_mode.clear();
            self.refresh();
            return String::new();
        }
        let shown = self.show_control(device, control, "");
        let sentence = match serde_json::from_str::<Value>(&shown) {
            Ok(v) => v["error"].as_str().unwrap_or_default().to_owned(),
            Err(_) => shown,
        };
        if sentence.is_empty() {
            sentence
        } else {
            self.refuse(sentence)
        }
    }

    pub fn set_zoom(&mut self, percent: i32) -> String {
        self.zoom = percent.clamp(ZOOM_PERCENT.0, ZOOM_PERCENT.1);
        String::new()
    }

    /// Sets Options › Switch the Map to the Control You Move (16 S106), the program's option.
    pub fn set_follow_presses(&mut self, on: bool) -> String {
        self.env.set_follow_switch(on);
        String::new()
    }

    /// View › Show Only a Mode (D-16-MODE-DIM): "" is All Modes; a mode the profile lacks is
    /// `{"error": "No mode <name>.", "code": "not_found"}` and changes nothing. A view state: no
    /// edit, no Undo step, nothing in the profile; the items that turn dim leave the selection.
    pub fn set_mode_focus(&mut self, mode: &str) -> String {
        if !mode.is_empty() && !self.read(|m| m.mode_exists(mode)).unwrap_or(false) {
            return json!({"error": format!("No mode {mode}."), "code": "not_found"}).to_string();
        }
        mode.clone_into(&mut self.mode_focus);
        self.refresh();
        String::new()
    }

    /// View › Fade Highlights (16 S107, D-16-LIGHTS-PER-CONTROL): on by default; QML reads it.
    pub fn set_fade_highlights(&mut self, on: bool) -> String {
        self.fade = on;
        String::new()
    }

    /// The panel's Find (16 S153).
    pub fn library_filter(&mut self, find: &str) -> String {
        find.clone_into(&mut self.library.find);
        String::new()
    }

    /// A click on the **Fits** line (16 S160): off, then back to following the control.
    pub fn fits_toggle(&mut self) -> String {
        self.library.fits_off = !self.library.fits_off;
        String::new()
    }

    /// A panel's kept state (16 S55, S65): `setup`, `library`, `shortcuts`.
    pub fn panel_state(&self, panel: &str) -> String {
        match PANELS.iter().find(|(name, _)| *name == panel) {
            Some((_, id)) => Value::Object(self.env.panel_state(id)).to_string(),
            None => "{}".to_owned(),
        }
    }

    pub fn set_panel_state(&mut self, panel: &str, state: &str) -> String {
        let Some((_, id)) = PANELS.iter().find(|(name, _)| *name == panel) else {
            return self.refuse(format!("No panel {panel}."));
        };
        let Ok(state) = serde_json::from_str::<Value>(state) else {
            return self.refuse(format!("The state of {panel} isn't JSON."));
        };
        self.env.set_panel_state(id, &state);
        String::new()
    }

    /// View › Reset Panels (16 S59): this window's two panels only.
    pub fn reset_panels(&mut self) -> String {
        self.env.reset_panels(&RESET_PANELS);
        String::new()
    }

    /// The device whose Module Setup a Claim gate opens (16 S72): "" when no Claim gate is
    /// drawn for the start.
    pub fn gate_device(&self, start: &str) -> String {
        self.with_chart(|chart| {
            chart.json["bindings"]
                .as_array()
                .into_iter()
                .flatten()
                .find(|b| b["start"] == start && b["gates"].get("claim").is_some())
                .and_then(|b| b["control"]["device"].as_str().map(str::to_owned))
        })
        .flatten()
        .unwrap_or_default()
    }

    // ---- selecting (13 S170) --------------------------------------------------------------

    pub fn select_box(&mut self, id: &str, add: bool) -> String {
        let drawn = self.with_chart(|c| c.drawn.contains(id)).unwrap_or(false);
        if !drawn {
            return self.refuse(format!("No box is named {id}."));
        }
        if !add {
            self.selection = Selection::default();
        }
        // FRAMES hook (pf9/frames): a box selection has no frame, Ctrl+click included.
        self.selection.frames.clear();
        if let Some(at) = self.selection.boxes.iter().position(|b| b == id) {
            if add {
                self.selection.boxes.remove(at);
            }
        } else {
            self.selection.boxes.push(id.to_owned());
        }
        String::new()
    }

    /// The drag on empty chart (16 S82), in drawn units (R4): the items it touches (boxes,
    /// starts, gates, inherited chips: D-16-MOVE-ANY) and the leaders whose ends are all in it:
    /// each box end on a touched item, each free end inside the drag (to-do 272).
    pub fn select_area(&mut self, x: i32, y: i32, width: i32, height: i32) -> String {
        let (left, right) = (x.min(x + width), x.max(x + width));
        let (top, bottom) = (y.min(y + height), y.max(y + height));
        let picked = self.with_chart(|chart| {
            let mut boxes: Vec<String> = chart
                .items
                .iter()
                .filter(|(id, _, _)| !chart.dim.contains(id))
                .filter(|(_, p, size)| {
                    p.x < right && p.x + size.w > left && p.y < bottom && p.y + size.h > top
                })
                .map(|(id, _, _)| id.clone())
                .collect();
            boxes.sort();
            let inside = |end: &Value| match end["box"].as_str() {
                Some(id) => boxes.iter().any(|b| b == id),
                None => {
                    let (x, y) = (end["x"].as_i64(), end["y"].as_i64());
                    x.zip(y).is_some_and(|(x, y)| {
                        (i64::from(left)..=i64::from(right)).contains(&x)
                            && (i64::from(top)..=i64::from(bottom)).contains(&y)
                    })
                }
            };
            let leaders: Vec<String> = chart.json["leaders"]
                .as_array()
                .into_iter()
                .flatten()
                .filter(|l| l["dim"] != true && inside(&l["from"]) && inside(&l["to"]))
                .filter_map(|l| l["id"].as_str().map(str::to_owned))
                .collect();
            Selection {
                boxes,
                leaders,
                ..Selection::default() // FRAMES hook: a box selection has no frame
            }
        });
        if let Some(selection) = picked {
            self.selection = selection;
        }
        String::new()
    }

    /// Edit › Select All (16 S82): everything shown.
    pub fn select_all(&mut self) -> String {
        let all = self.with_chart(|chart| {
            let mut boxes: Vec<String> = chart.drawn.iter().cloned().collect();
            boxes.retain(|id| !chart.dim.contains(id));
            boxes.sort();
            Selection {
                boxes,
                leaders: leaders::leader_ids(&chart.json)
                    .into_iter()
                    .filter(|id| !chart.dim.contains(id))
                    .collect(),
                ..Selection::default() // FRAMES hook: a box selection has no frame
            }
        });
        if let Some(selection) = all {
            self.selection = selection;
        }
        String::new()
    }

    pub fn select_none(&mut self) -> String {
        self.selection = Selection::default();
        String::new()
    }

    /// A box named by its id or its shown label (13 S170, S172; 2.1): `{"box": id}`; a label
    /// no box has is `not_found`, one several boxes have is `bad_args` naming their ids. A
    /// start, a gate (`<start>/mode`, `<start>/claim`), a lane's inherited chip
    /// (`inherited/<mode>`), a central box (`central/<id>`, 16 S72) and a free control box
    /// (`free/…`) are named by their ids (D-16-MOVE-ANY, D-16-FREE-CONTROL). Pure.
    pub fn box_named(&self, name: &str) -> String {
        if !matches!(flow::item_of(name), flow::Item::Box(_)) {
            // A gate joined into a central box is drawn once with it and has no item of its own,
            // but it is still a box by its id: the move gives its own refusal (16 S70).
            let drawn = self.with_chart(|c| c.drawn.contains(name)).unwrap_or(false)
                || self.joined_gate(name);
            return if drawn {
                json!({"box": name})
            } else {
                json!({"error": format!("No box is named {name}."), "code": "not_found"})
            }
            .to_string();
        }
        let named = self.read(|m| {
            let doc = m.document();
            let graph = FlowGraph::of(doc);
            if graph.starts().iter().any(|s| s.start == name) || doc.action(name).is_some() {
                return vec![name.to_owned()];
            }
            doc.library
                .iter()
                .filter(|a| gremlin_core::profile_model::box_name(a) == name)
                .filter_map(|a| a.attribute("id").map(str::to_owned))
                .collect()
        });
        match named.unwrap_or_default().as_slice() {
            [] => json!({"error": format!("No box is named {name}."), "code": "not_found"}),
            [one] => json!({"box": one}),
            several => json!({
                "error": format!("{} boxes are named {name}: {}.", several.len(), several.join(", ")),
                "code": "bad_args",
            }),
        }
        .to_string()
    }

    // ---- Undo (16 S84, S86, S88, S93) ------------------------------------------------------

    pub fn undo(&mut self) -> String {
        self.play(true)
    }

    pub fn redo(&mut self) -> String {
        self.play(false)
    }

    fn play(&mut self, back: bool) -> String {
        let played = self
            .read(|m| {
                if back {
                    m.binding_undo()
                } else {
                    m.binding_redo()
                }
            })
            .unwrap_or(Ok(None));
        match played {
            Ok(Some(_)) => {
                self.refusal.clear();
                // A Redo that put an insert's inputs back another way says so (D-OWNERS).
                if let Some(note) = self.insert_world.as_ref().and_then(|w| w.take_note()) {
                    self.refusal = note;
                }
                self.changed_profile();
                String::new()
            }
            Ok(None) => String::new(),
            Err(refusal) => {
                self.refusal = refusal.0.clone();
                refusal.0
            }
        }
    }

    // ---- edits: the one step and its answer ------------------------------------------------

    /// One named step (16 S77, S86) and its announcement (R6); a refusal sets `refusal` (R3).
    fn edit<R>(
        &mut self,
        kind: StepKind,
        label: &str,
        f: impl FnOnce(&mut ProfileModel) -> Result<R, Refusal>,
    ) -> Result<R, Refusal> {
        self.edit_with_page(kind, label, None, f)
    }

    /// [`edit`](Self::edit) with a page part of the same step (an insert's Logical Device and OSC
    /// part, 16 S198, D-Q2 a): its restore is registered on the model first, then the step is
    /// `record_step_with_page`.
    fn edit_with_page<R>(
        &mut self,
        kind: StepKind,
        label: &str,
        page: Option<(PagePart, PageRestore)>,
        f: impl FnOnce(&mut ProfileModel) -> Result<R, Refusal>,
    ) -> Result<R, Refusal> {
        let result = self
            .read(|m| match page {
                Some((part, restore)) => {
                    m.set_page_restore(StepPlace::FlowEditor, Some(restore));
                    m.record_step_with_page(StepPlace::FlowEditor, kind, label, part, f)
                }
                None => m.record_step(StepPlace::FlowEditor, kind, label, f),
            })
            .unwrap_or_else(|| Err(Refusal(NO_PROFILE.to_owned())));
        match &result {
            Ok(_) => {
                self.refusal.clear();
                self.changed_profile();
            }
            Err(refusal) => self.refusal = refusal.0.clone(),
        }
        result
    }

    fn refuse(&mut self, sentence: String) -> String {
        sentence.clone_into(&mut self.refusal);
        sentence
    }

    /// The profile changed: the chart is made again, and the others follow (R6).
    fn changed_profile(&mut self) {
        self.env.announce();
        self.refresh();
    }

    // ---- the settings dialogs (16 S83-S85; 05 S29) -----------------------------------------

    /// Opens a box's or the control box's settings (16 S83, S85): `{form, title, box, mode,
    /// in_loop, draft}`, and `openSettings`. With a dialog open it answers that dialog again
    /// and changes nothing (USER 4 a).
    pub fn edit_box(&mut self, id: &str) -> String {
        if let Some(open) = &self.dialog {
            let answer = open.answer().to_owned();
            self.out.push(Out::OpenSettings(answer.clone()));
            return answer;
        }
        let known = self.known();
        let status_mode = self.status_mode(&known.run);
        let opened = self.read(|m| edits::open_dialog(m, &known, id, &status_mode));
        match opened {
            Some(Ok(dialog)) => {
                let answer = dialog.answer().to_owned();
                let control = matches!(dialog, Dialog::Control { .. });
                self.dialog = Some(dialog);
                if control {
                    self.out.push(Out::MakeControlModel);
                }
                self.out.push(Out::OpenSettings(answer.clone()));
                self.refusal.clear();
                answer
            }
            Some(Err(refusal)) => self.refuse(refusal.0),
            None => self.refuse(NO_PROFILE.to_owned()),
        }
    }

    /// The control box model the Qt object made for the open control box dialog.
    pub fn set_control_model(&mut self, address: usize) {
        if let Some(Dialog::Control { model, .. }) = &mut self.dialog {
            *model = address;
        }
    }

    /// The open control box dialog's model; 0 when none.
    pub fn control_box_model(&self) -> usize {
        match &self.dialog {
            Some(Dialog::Control { model, .. }) => *model,
            _ => 0,
        }
    }

    /// The open control box dialog's binding, for CONTROLBOX's model.
    pub fn control_binding(&self) -> Option<(InputKey, String)> {
        match &self.dialog {
            Some(Dialog::Control { key, start, .. }) => Some((key.clone(), start.clone())),
            _ => None,
        }
    }

    /// A box dialog's OK (16 S83): its draft as one step "Edit <name>"; refused, the dialog
    /// stays open with the sentence (16 S87, S92).
    pub fn box_ok(&mut self, draft: u64) -> String {
        if draft == 0 && matches!(self.dialog, Some(Dialog::Boxes { .. })) {
            return self.boxes_ok();
        }
        let Some(Dialog::Box {
            draft: open, name, ..
        }) = &self.dialog
        else {
            return self.refuse(format!("No settings dialog {draft} is open."));
        };
        if open.number() != draft {
            return self.refuse(format!("No settings dialog {draft} is open."));
        }
        let open = *open;
        let label = format!("Edit {name}");
        match self.edit(StepKind::Settings, &label, |m| m.commit_box_draft(open)) {
            Ok(_) => {
                self.dialog = None;
                self.out.push(Out::CloseSettings);
                String::new()
            }
            Err(refusal) => refusal.0,
        }
    }

    /// The control box dialog's OK (USER 1 a): the edits it holds as one step "Edit
    /// <control>" (Treat as first, as it puts a new virtual button in, then the virtual button
    /// and the Note).
    pub fn box_ok_control(&mut self, edits: ControlEdits) -> String {
        let Some(Dialog::Control { start, name, .. }) = &self.dialog else {
            return self.refuse("No settings dialog 0 is open.".to_owned());
        };
        let start = start.clone();
        let label = format!("Edit {name}");
        // Settings are open while the dialog is: Undo waits (16 S84); the step itself is not
        // held back by it.
        let result = self.edit(StepKind::Settings, &label, |m| {
            control_values::write_control(m, &start, &edits)
        });
        match result {
            Ok(()) => {
                self.close_dialog();
                String::new()
            }
            Err(refusal) => refusal.0,
        }
    }

    /// The settings window of several boxes is open (3.9).
    pub fn boxes_open(&self) -> bool {
        matches!(self.dialog, Some(Dialog::Boxes { .. }))
    }

    /// Cancel (16 S83): the dialog closes and nothing changes.
    pub fn box_cancel(&mut self, draft: u64) -> String {
        let open = match &self.dialog {
            Some(Dialog::Box { draft: open, .. }) => open.number() == draft,
            Some(Dialog::Control { .. } | Dialog::Boxes { .. }) => draft == 0,
            None => false,
        };
        if !open {
            return self.refuse(format!("No settings dialog {draft} is open."));
        }
        self.close_dialog();
        String::new()
    }

    /// Closes the open dialog: its box draft discarded, or the control box model freed.
    fn close_dialog(&mut self) {
        match self.dialog.take() {
            Some(Dialog::Box { draft, .. }) => {
                self.read(|m| m.discard_box_draft(draft));
            }
            Some(Dialog::Control { model, .. }) => {
                // The dialog's edits go with it: the profile holds none for it from now on (the
                // model itself is freed later).
                self.read(|m| {
                    m.set_settings_open(false);
                    m.set_held_edits(model as u64, false);
                });
                if model != 0 {
                    self.out.push(Out::FreeModel(model));
                }
            }
            Some(Dialog::Boxes { boxes, .. }) => self.discard_held(&boxes),
            None => return,
        }
        self.out.push(Out::CloseSettings);
    }

    /// The window goes (a forced close): the open dialog closes as Cancel does.
    pub fn closing(&mut self) {
        self.cancel_open_value();
        self.close_dialog();
    }

    // ---- what the program tells the window -------------------------------------------------

    /// A notice the window follows (16 S87; 05 S29, S30): the chart is made again; a deleted
    /// mode closes its dialog (04 S46, B-22); a renamed one keeps it (05 S29); a stop clears
    /// the lights (16 S113).
    pub fn on_notice(&mut self, notice: &Notice) {
        match notice {
            Notice::ModeDeleted(name) => {
                if self.dialog.as_ref().is_some_and(|d| d.mode() == name) {
                    self.close_dialog();
                    self.refusal =
                        format!("The mode {name} was deleted, so its action editor closed.");
                }
            }
            Notice::ModeRenamed { old, new } => {
                // 05 S29, B-15: the dialog stays on the renamed mode, told again with its
                // draft, new title and mode.
                if let Some(dialog) = self.dialog.as_mut().filter(|d| d.mode() == old) {
                    dialog.rename_mode(new);
                    let answer = dialog.answer().to_owned();
                    self.out.push(Out::OpenSettings(answer));
                }
                if self.picked_mode == *old {
                    new.clone_into(&mut self.picked_mode);
                }
            }
            Notice::Plain(gremlin_core::notices::Topic::ProfileChanged) => {
                // 05 S30: another profile was loaded under the dialog: it closes, with no
                // sentence (the guard before the load asked first, 05 S26).
                let now = self.read(|m| m.id());
                // An open value closes as Esc closes it (05 S26) when another profile opened or
                // its box went; one that keeps its box stays open (3.10 l).
                self.cancel_open_value_on_profile_change();
                if self
                    .dialog
                    .as_ref()
                    .is_some_and(|d| Some(d.profile()) != now)
                {
                    self.close_dialog();
                }
            }
            Notice::Event { topic, .. } if *topic == gremlin_core::notices::Topic::RunStopped => {
                self.clear_lights();
            }
            _ => {}
        }
        self.refresh();
    }

    fn clear_lights(&mut self) {
        if self.lights.clear() {
            self.out.push(Out::Lights);
        }
    }

    /// What the live observer heard (06 S202): a record replaces its own control's lights (16
    /// S107, D-16-LIGHTS-PER-CONTROL; [`lights::Lights`]), only while the profile is running
    /// (16 S113); a stop clears them. A release less than [`lights::QUICK_TAP`] after its
    /// control's press keeps the press's lights beside its own (16 S107, S112). `at` is when the
    /// record was made, read on the Run's thread (`flow_editor_model.rs`), not when this thread
    /// handles it.
    /// True when the rest of the window must be read again too (`changed`): a stop, or a run
    /// state the chart's gates were not made for (a Change Mode action, a Pause; 16 S70, S75).
    /// A record alone asks only for the lights: its status line is `lights_json.status`. A
    /// Pause or Resume with no press (`RunState`) asks for the window only when the chart drawn
    /// was made for the other state; the lights stay.
    pub fn live(&mut self, news: LiveNews, at: Stamp) -> bool {
        match news {
            LiveNews::Stopped => {
                self.clear_lights();
                true
            }
            LiveNews::RunState => {
                let known = self.known();
                let gates_stale = self
                    .chart
                    .borrow()
                    .as_ref()
                    .is_some_and(|c| !c.made_for(&known.run));
                if gates_stale {
                    self.refresh();
                }
                gates_stale
            }
            LiveNews::Path(record) => {
                let known = self.known();
                if !known.run.running {
                    return false;
                }
                let gates_stale = self
                    .chart
                    .borrow()
                    .as_ref()
                    .is_some_and(|c| !c.made_for(&known.run));
                let at_ms = wall_ms(at.wall);
                // 16 S107: a quick tap's press, or the records a box's later send adds to.
                let shown = self.lights.records_with(&record, at.monotonic);
                let built = self.read(|m| {
                    let doc = m.document();
                    let graph = FlowGraph::of(doc);
                    let names = chart::Names::new(doc, known.facts());
                    let records: Vec<&PathRecord> = shown.iter().collect();
                    match records.len() {
                        1 => lights::lights_json(&record, &graph, &names, at_ms),
                        _ => lights::joined_lights_json(&records, &graph, &names, at_ms),
                    }
                });
                if let Some(json) = built {
                    self.lights.put(&record, shown, json, at.monotonic);
                    self.out.push(Out::Lights);
                }
                if gates_stale {
                    self.refresh();
                }
                gates_stale
            }
        }
    }

    /// Press to find (16 S105, S106; 05 S131): a pressed or moved control is found when the
    /// chart shows it. When the pages may follow a press (Options "Input highlighting" on and
    /// nothing holds highlighting, so not while the profile runs: `live_follow::may_follow`, the
    /// Device Bindings page's rule), its **Setup** row is found even when the chart doesn't show
    /// it, and with Options › Switch the Map to the Control You Move on the chart shows it
    /// first (`found_json`'s `switched`). A control the chart still doesn't show is named in the
    /// status bar.
    pub fn press_found(&mut self, device: &str, control: &str) -> String {
        let device = normalize_uuid(device);
        // USER 11 a): pressing finds joystick buttons, axes and hats only; a key typed in the
        // editor is its own shortcut, and the Logical Device is not pressed by hand.
        let joystick = setup::parse_control(control).is_some_and(|(kind, _)| {
            matches!(
                kind,
                InputType::JoystickButton | InputType::JoystickAxis | InputType::JoystickHat
            )
        });
        if !joystick || device == gremlin_core::device_class::UUID_LOGICAL_DEVICE {
            return String::new();
        }
        let follows = live_follow::may_follow(self.env.follow_state());
        let switched = follows
            && !self.shows(&device, control)
            && self.env.follow_switch()
            && self.show_control(&device, control, "").is_empty();
        let shown = self.shows(&device, control);
        if shown || follows {
            self.setup.selected = format!("{device}/{control}");
            let mut found = lights::found_json(&device, control);
            if switched {
                found["switched"] = json!(true);
            }
            self.found = Some(found);
            self.out.push(Out::Found);
        }
        self.pressed = if shown {
            None
        } else {
            let known = self.known();
            self.read(|m| {
                let held = setup::held_name(m.document(), &device);
                let name = setup::device_name(known.facts(), &device, &held);
                let label = setup::parse_control(control)
                    .map(|(k, id)| setup::control_label(known.facts(), &device, k, id))
                    .unwrap_or_else(|| control.to_owned());
                format!("Pressed: {name} · {label} (not shown)")
            })
        };
        String::new()
    }

    /// Whether the chart shows `control` of `device`: everything, that control, or all of
    /// that device's controls.
    fn shows(&self, device: &str, control: &str) -> bool {
        match &self.view {
            View::Everything => true,
            View::Control {
                device: d,
                control: c,
            } => d == device && (c.is_empty() || c == control),
        }
    }

    /// The saved places of items drawn at new places together (R4; a gate keeps its place from a
    /// start that moves with it), by the chart last made.
    fn saved_places(&self, drawn: &[(String, Place)]) -> Vec<(String, Place)> {
        self.with_chart(|c| c.laid.saved_places(drawn))
            .unwrap_or_default()
    }
}
