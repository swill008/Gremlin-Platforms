// SPDX-License-Identifier: GPL-3.0-only

//! Save as Flow (16 S177-S183, S205; 13 S178): the selected boxes cut into a flow and kept in
//! Mine. An `impl FlowEditor` block in a child module of the window's rules, so it sees the
//! private fields (as `edits.rs` does). Every word of the box is made here; QML only lays it
//! out.
//!
//! The box keeps nothing in Rust (3.4): [`FlowEditor::save_flow_form`] reads the selection and
//! the profile when the box opens, and [`FlowEditor::save_flow`] makes the cut again at Save
//! from the selection then. The cut runs inside `read`, which takes the profile's lock for
//! reading only: no `record_step`, no `note_edit`, no `announce` (S179). The store call runs
//! after the lock is let go (R7).

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use gremlin_core::action_library::cut::{cut, Cut, CutEnd, CutInput, NoBoxes, Outside};
use gremlin_core::action_library::{FlowLevel, FlowOscTarget, NameClash, StoreError};
use gremlin_core::action_write::py_uuid;
use gremlin_core::binding_summary::gates_in;
use gremlin_core::event::InputType;
use gremlin_core::flow::{FlowGraph, Place};
use gremlin_core::profile_model::box_name;
use serde_json::json;

use super::chart::{Known, Names};
use super::FlowEditor;
use crate::action_library_files;

#[cfg(test)]
mod tests;

/// The reason Save as Flow is greyed (16 S177).
pub const SELECT_BOXES_FIRST: &str = "Select boxes first.";
/// The line under Level (16 S178). The picture writes the arrow as one character.
pub const SAVED_TO: &str = "Action Library › Mine (export it from there to share it)";
/// What the Action Library isn't there to answer (no store installed).
pub const NO_LIBRARY: &str = "The Action Library isn't available.";
/// What a save says when OSC's file couldn't be read and a Send OSC box is in the flow.
pub const OSC_UNREAD: &str =
    "The OSC file couldn't be read, so the flow is saved without its targets' addresses.";
/// Level words the API and the box use.
const SIMPLE: &str = "simple";
const ADVANCED: &str = "advanced";

/// Everything one cut gives the box and the save, made inside the profile's read lock.
struct Made {
    cut: Cut,
    /// The first box's shown name: leftmost, then topmost (16 S178).
    first_name: String,
    /// The note's lines (16 S181).
    note: Vec<String>,
    /// Open end 1's control's stick, a device id (16 S180's stick part, question 3 a).
    stick: Option<String>,
    /// OSC's file couldn't be read and the cut holds a Send OSC box: the flow has no addresses.
    osc_unread: bool,
}

impl FlowEditor {
    /// 16 S177: "" when Save as Flow can run (a box is selected), else the reason it is greyed.
    /// Boxes only: a control box (a start) and the drawn gates are never part of a flow.
    pub fn save_flow_reason(&self) -> String {
        let chosen = self.read(|model| {
            self.selection
                .boxes
                .iter()
                .any(|id| model.document().action(id).is_some())
        });
        match chosen {
            Some(true) => String::new(),
            Some(false) => SELECT_BOXES_FIRST.to_owned(),
            None => super::NO_PROFILE.to_owned(),
        }
    }

    /// What the Save as Flow box shows when it opens (16 S178, S181, S205; question C-Q3 a):
    /// `{name, reason, level, saved_to, note}`. `name` is the first selected box's name however
    /// the box is opened; `note` is the note box's lines. With nothing to save, `reason` says so
    /// and the rest is empty.
    pub fn save_flow_form(&self) -> String {
        let reason = self.save_flow_reason();
        let (name, note) = match self.make_cut() {
            Some(Ok(made)) => (made.first_name, made.note),
            _ => (String::new(), Vec::new()),
        };
        json!({
            "name": name,
            "reason": reason,
            "level": ADVANCED,
            "saved_to": SAVED_TO,
            "note": note,
        })
        .to_string()
    }

    /// Save (16 S178, S183): the selected boxes into Mine. `level` is `simple` or `advanced`
    /// ("" is advanced); `clash` is `ask`, `replace` or `keepBoth` ("" is ask). Answers
    /// `{saved: <key>, name}`, `{asked: "A flow called <name> is already in Mine."}` or
    /// `{refused: sentence}`. A save that worked adds `warning` (the `OSC_UNREAD` sentence) when
    /// OSC's file couldn't be read and a Send OSC box is in the flow. Changes nothing in the profile: no Undo step, no History entry, no
    /// changed mark (S179).
    pub fn save_flow(&mut self, name: &str, description: &str, level: &str, clash: &str) -> String {
        let level = match level.trim() {
            "" | ADVANCED => FlowLevel::Advanced,
            SIMPLE => FlowLevel::Simple,
            _ => return refused("Level is simple or advanced."),
        };
        let clash = match clash.trim() {
            "" | "ask" => NameClash::Ask,
            "replace" => NameClash::Replace,
            "keepBoth" => NameClash::KeepBoth,
            _ => return refused("A name clash is answered ask, replace or keepBoth."),
        };
        let Some(library) = self.env.action_library() else {
            return refused(NO_LIBRARY);
        };
        let made = match self.make_cut() {
            Some(Ok(made)) => made,
            Some(Err(NoBoxes)) => return refused(SELECT_BOXES_FIRST),
            None => return refused(super::NO_PROFILE),
        };
        let osc_unread = made.osc_unread;
        let mut flow = made.cut.flow;
        flow.name = name.to_owned();
        flow.description = description.to_owned();
        flow.level = level;
        flow.stick = made.stick;
        match library.save_to_mine(flow, clash) {
            Ok(key) => {
                let kept = library
                    .get(&key)
                    .map(|item| item.flow.name)
                    .unwrap_or_default();
                let mut answer = json!({"saved": key.text(), "name": kept});
                if osc_unread {
                    answer["warning"] = json!(OSC_UNREAD);
                }
                answer.to_string()
            }
            Err(error @ StoreError::NameTaken(_)) if clash == NameClash::Ask => {
                json!({"asked": error.to_string()}).to_string()
            }
            Err(error) => refused(&error.to_string()),
        }
    }

    /// Import Flow… (16 S185-S187): the `.gflow` files at these local paths (a JSON list of
    /// texts) into Imported. Answers `action_library_files::import_json`'s shape, or
    /// `{error, code: "bad_args"}` when the text isn't a list of paths; changes nothing in the
    /// profile and works while it runs.
    pub fn import_flows(&self, paths_json: &str) -> String {
        let Some(library) = self.env.action_library() else {
            return refused(NO_LIBRARY);
        };
        let Ok(paths) = serde_json::from_str::<Vec<String>>(paths_json) else {
            return bad_args("The files to import must be a list of paths.");
        };
        let paths: Vec<PathBuf> = paths.into_iter().map(PathBuf::from).collect();
        action_library_files::import_json(&library, &paths).to_string()
    }

    /// Export Flow… (16 S184): the item with this key text written to `path`.
    pub fn export_flow(&self, key: &str, path: &str) -> String {
        let Some(library) = self.env.action_library() else {
            return refused(NO_LIBRARY);
        };
        action_library_files::export_json(&library, key, Path::new(path)).to_string()
    }

    /// The Save box's suggested file name for the item (16 S184): `<name>.gflow`.
    pub fn export_name(&self, key: &str) -> String {
        self.env
            .action_library()
            .map(|library| action_library_files::export_file_name(&library, key))
            .unwrap_or_default()
    }

    /// The cut of the selected boxes with everything the box and the save say of it. None: no
    /// open profile.
    fn make_cut(&self) -> Option<Result<Made, NoBoxes>> {
        let known = self.known();
        let drawn: HashMap<String, Place> = self.with_chart(|chart| chart.laid.places.clone())?;
        let osc_read: Option<Vec<FlowOscTarget>> = self.env.osc_targets();
        let osc: Vec<FlowOscTarget> = osc_read.clone().unwrap_or_default();
        let selected = self.selection.boxes.clone();
        self.read(|model| {
            let doc = model.document();
            let graph = FlowGraph::of(doc);
            let cut = cut(&CutInput {
                profile: doc,
                graph: &graph,
                selected: &selected,
                drawn: &drawn,
                osc_targets: &osc,
            })?;
            let names = Names::new(doc, known.facts());
            let words = Words {
                names: &names,
                graph: &graph,
                known: &known,
                model,
            };
            let mut note = words.note(&cut);
            let osc_unread = osc_read.is_none()
                && cut
                    .flow
                    .boxes
                    .iter()
                    .any(|b| b.attribute("type") == Some("send-osc"));
            if osc_unread {
                note.push(OSC_UNREAD.to_owned());
            }
            let stick = stick_of(&cut, &graph);
            let first_name = first_name(&cut, &drawn);
            Ok(Made {
                cut,
                first_name,
                note,
                stick,
                osc_unread,
            })
        })
    }
}

/// A wrong argument, in the API's shape (13 S170).
fn bad_args(sentence: &str) -> String {
    json!({"error": sentence, "code": "bad_args"}).to_string()
}

fn refused(sentence: &str) -> String {
    json!({"refused": sentence}).to_string()
}

/// The first box's shown name (16 S178): the leftmost box and, of those level with it, the
/// topmost, by where each is drawn (a band drag and Select All keep no order). A box with no
/// drawn place comes after the drawn ones.
fn first_name(cut: &Cut, drawn: &HashMap<String, Place>) -> String {
    cut.flow
        .boxes
        .iter()
        .min_by_key(|b| {
            let at = b.attribute("id").and_then(|id| drawn.get(id));
            at.map_or((i32::MAX, i32::MAX), |p| (p.x, p.y))
        })
        .map(box_name)
        .unwrap_or_default()
}

/// Open end 1's control's stick (16 S180, S191; question 3 a): the device of the start that
/// open end leads from, when the control is a joystick button, axis or hat and its device id
/// is one. The store keeps it in its one form (`flow::stick_id` runs in `normalized`).
fn stick_of(cut: &Cut, graph: &FlowGraph) -> Option<String> {
    let first: &CutEnd = cut.ends.iter().find(|end| end.n == 1)?;
    let Outside::Start(id) = &first.from else {
        return None;
    };
    let start = graph.starts().iter().find(|s| &s.start == id)?;
    let kind = InputType::from_name(&start.input_type).ok()?;
    if !matches!(
        kind,
        InputType::JoystickButton | InputType::JoystickAxis | InputType::JoystickHat
    ) {
        return None;
    }
    py_uuid(start.device.trim())
}

/// What the note's sentences name.
struct Words<'a> {
    names: &'a Names<'a>,
    graph: &'a FlowGraph,
    known: &'a Known,
    model: &'a gremlin_core::profile_model::ProfileModel,
}

impl Words<'_> {
    /// The note box's lines (16 S181; questions C-Q4 a, C-Q5 a): the open ends in one
    /// sentence, then (with any) "Whoever inserts ...", then the count of connections not kept
    /// (when any).
    fn note(&self, cut: &Cut) -> Vec<String> {
        let mut lines = vec![self.open_ends(&cut.ends)];
        if !cut.ends.is_empty() {
            lines.push(
                "Whoever inserts the flow connects their own control there. Nothing in the profile changes."
                    .to_owned(),
            );
        }
        match cut.dropped {
            0 => {}
            1 => lines.push("1 connection to boxes you didn't select isn't kept.".to_owned()),
            n => lines.push(format!(
                "{n} connections to boxes you didn't select aren't kept."
            )),
        }
        lines
    }

    fn open_ends(&self, ends: &[CutEnd]) -> String {
        match ends {
            [] => "No open ends: nothing comes into these boxes from outside.".to_owned(),
            [end] => format!(
                "1 open end: where the connection into {} came from ({}).",
                self.box_name(&end.to),
                self.from(&end.from)
            ),
            many => {
                let mut items: Vec<String> = many
                    .iter()
                    .map(|end| {
                        format!("into {} ({})", self.box_name(&end.to), self.from(&end.from))
                    })
                    .collect();
                let last = items.pop().unwrap_or_default();
                format!(
                    "{} open ends: where the connections {} and {last} came from.",
                    many.len(),
                    items.join(", ")
                )
            }
        }
    }

    fn box_name(&self, id: &str) -> String {
        self.names
            .profile
            .action(id)
            .map(box_name)
            .unwrap_or_default()
    }

    /// Where a connection came from (16 S181): a control by its path's Claim gate ("Button 3's
    /// Claim"), or its Mode gate when the path has no Claim gate; a box that isn't selected by
    /// its name with the point when it has several ("Tempo (long)").
    fn from(&self, from: &Outside) -> String {
        match from {
            Outside::Start(id) => {
                let control = self.names.name(id);
                let claim = self
                    .graph
                    .starts()
                    .iter()
                    .find(|s| &s.start == id)
                    .is_none_or(|start| {
                        gates_in(
                            self.graph,
                            self.names.profile,
                            start,
                            self.known.facts(),
                            &self.known.run.mode,
                            self.known.run.paused,
                        )
                        .claim
                        .is_some()
                    });
                let gate = if claim { "Claim" } else { "Mode gate" };
                format!("{control}'s {gate}")
            }
            Outside::Box { id, point } => self.names.with_point(self.model, id, point),
        }
    }
}
