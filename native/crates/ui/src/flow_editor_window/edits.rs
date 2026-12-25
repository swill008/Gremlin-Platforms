// SPDX-License-Identifier: GPL-3.0-only

//! The editor's changes to the profile (16 S77-S82, S96, S99-S101, S134, S189-S203; 13
//! S170-S177): each one named step on the one Undo list ("Add connection Tempo (short) → Smart
//! Toggle", "Tidy Everything", "Insert Macro"), refused with the model's sentence and no step.
//! A new box gets its kind's template and its own start through FORMS-A's backend, asked
//! before the profile's lock (`new_box_env`) and run inside the same step (`start_new_box`).

use std::sync::Arc;

use gremlin_core::action_registry;
use gremlin_core::event::InputType;
use gremlin_core::flow::{self, FlowGraph, Lane, Place, StartRef, OUT};
use gremlin_core::flow_layout::{self, Align, Distribute, LayoutInput, COLUMN, GATES, ROW};
use gremlin_core::profile_model::{
    box_name, normalize_uuid, CreateEnv, InputKey, ProfileModel, Refusal, StepKind,
};
use gremlin_core::profile_xml::Profile;
use serde_json::{json, Value};

use super::chart::{self, Known, Names};
use super::library_panel::{doesnt_fit, tag_of_name};
use super::setup::{control_label, device_name, held_name, parse_control};
use super::{answer, Dialog, FlowEditor, View, CONTROL_FORM, NO_PROFILE};
use crate::action_editor_backend::{self, RustEditorBackend};
use crate::action_editors::offered::OfferedKinds;

/// The kinds offered for `input` (None: every kind), in the person's order (16 S135): the one
/// owner is the Action Library's row builder (`action_library_window::rows::offered`).
pub(super) fn offered(input: Option<InputType>) -> OfferedKinds {
    crate::action_library_window::rows::offered(input)
}

/// A new box's template settings, asked before the lock (R7).
fn new_box_env(
    backend: Option<&Arc<RustEditorBackend>>,
    kind: &str,
    input: InputType,
) -> CreateEnv {
    backend.map_or_else(CreateEnv::default, |b| b.new_box_env(kind, input))
}

fn refused(sentence: &str) -> String {
    json!({"refused": sentence}).to_string()
}

/// What a point passes (16 S6): a start its Treat as; a box's point its declared type, else
/// what reaches the box.
fn sent_type(m: &ProfileModel, from: &str) -> Option<InputType> {
    let doc = m.document();
    let Some(action) = doc.action(from) else {
        return m.input_type_of(from);
    };
    let kind = action.attribute("type").unwrap_or_default();
    action_registry::get(kind)
        .and_then(|d| d.point_type)
        .or_else(|| m.input_type_of(from))
}

/// The point a connection leaves from: `point`, or "" for a start or a box with one point
/// (2.1); with several: "Name the point: <names>." (13 S172).
fn point_of(m: &ProfileModel, from: &str, point: &str) -> Result<String, Refusal> {
    if !point.is_empty() {
        return Ok(point.to_owned());
    }
    let points = m.points_of(from);
    match points.as_slice() {
        [] => Ok(OUT.to_owned()),
        [(one, _)] => Ok(one.clone()),
        several => {
            let names: Vec<&str> = several.iter().map(|(n, _)| n.as_str()).collect();
            Err(Refusal(format!("Name the point: {}.", names.join(", "))))
        }
    }
}

/// A connection's name for a step: "<from> (<point>) → <to>".
fn connection_name(m: &ProfileModel, names: &Names, id: &str) -> Option<String> {
    let graph = FlowGraph::of(m.document());
    let c = graph
        .starts()
        .iter()
        .map(|s| s.start.clone())
        .chain(graph.boxes().iter().cloned())
        .flat_map(|from| graph.outs(&from).into_iter().cloned().collect::<Vec<_>>())
        .find(|c| c.id == id)?;
    Some(format!(
        "{} → {}",
        names.with_point(m, &c.from, &c.point),
        names.name(&c.to)
    ))
}

/// The box's dialog (3.5, 16 S83, S128) or the control box's (16 S85), opened.
pub(super) fn open_dialog(
    m: &mut ProfileModel,
    known: &Known,
    id: &str,
    status_mode: &str,
) -> Result<Dialog, Refusal> {
    let doc = m.document().clone();
    let names = Names::new(&doc, known.facts());
    if let Some((input, _)) = names.start(id) {
        let label = names.input_label(input);
        let device = device_name(
            known.facts(),
            &input.device_id,
            &held_name(&doc, &input.device_id),
        );
        let title = format!("{label} · {device} · Mode {}", input.mode);
        let answer = json!({
            "form": CONTROL_FORM,
            "title": title,
            "box": id,
            "mode": input.mode,
            "in_loop": false,
            "draft": 0,
        })
        .to_string();
        m.set_settings_open(true);
        return Ok(Dialog::Control {
            start: id.to_owned(),
            key: InputKey::of(input),
            mode: input.mode.clone(),
            name: label,
            answer,
            model: 0,
            profile: m.id(),
        });
    }
    let Some(action) = doc.action(id) else {
        return Err(Refusal(format!("No box is named {id}.")));
    };
    let graph = FlowGraph::of(&doc);
    let name = box_name(action);
    let first = graph.starts_reaching(id).into_iter().next();
    let (mode, title) = match &first {
        Some(start) => {
            let held = held_name(&doc, &start.device);
            let device = device_name(known.facts(), &start.device, &held);
            let control = parse_control(&chart::start_control(start))
                .map(|(k, n)| control_label(known.facts(), &start.device, k, n))
                .unwrap_or_default();
            (
                start.mode.clone(),
                format!("{name} · {device} · {control} · Mode {}", start.mode),
            )
        }
        None => {
            let mode = graph
                .lane(id)
                .map_or_else(|| status_mode.to_owned(), |l| l.mode.clone());
            let title = format!("{name} · Mode {mode}");
            (mode, title)
        }
    };
    let shared_with = shared_note(&doc, known, first.as_ref(), &graph.starts_reaching(id));
    let in_loop = graph
        .outs(id)
        .iter()
        .any(|c| graph.reach(&[c.to.as_str()]).iter().any(|r| r == id));
    let kind = action.attribute("type").unwrap_or_default();
    let draft = m.open_box_draft(id)?;
    let answer = json!({
        "form": action_registry::get(kind).map_or("", |d| d.form),
        "title": title,
        "box": id,
        "mode": mode,
        "in_loop": in_loop,
        "shared_with": shared_with,
        "draft": draft.number(),
    })
    .to_string();
    Ok(Dialog::Box {
        box_id: id.to_owned(),
        draft,
        mode,
        name,
        answer,
        profile: m.id(),
    })
}

/// The dialog's "Shared with …" line (05 S62): the other controls whose bindings reach
/// the box, each as "<device> <control> (<mode>)", after the one the title names; empty when
/// only that one reaches it.
fn shared_note(
    doc: &Profile,
    known: &Known,
    titled: Option<&StartRef>,
    reaching: &[StartRef],
) -> String {
    let others: Vec<String> = reaching
        .iter()
        .filter(|start| titled.is_none_or(|t| t.start != start.start))
        .map(|start| {
            let device = device_name(known.facts(), &start.device, &held_name(doc, &start.device));
            let control = parse_control(&chart::start_control(start))
                .map(|(k, n)| control_label(known.facts(), &start.device, k, n))
                .unwrap_or_default();
            format!("{device} {control} ({})", start.mode)
        })
        .collect();
    if others.is_empty() {
        String::new()
    } else {
        format!(
            "Shared with {}. OK changes it for every input that uses it.",
            others.join(", ")
        )
    }
}

/// Where a new box goes (R4; 16 S189, S202, S203; USER 12 a).
pub(super) enum Target {
    /// Connected after this start's or box's point.
    After { from: String, point: String },
    /// After the shown control's first binding in `mode`, made when there is none.
    Control { key: InputKey },
    /// In a lane, at a saved place or laid out.
    Lane { lane: Lane, place: Option<Place> },
}

fn align_named(how: &str) -> Option<Align> {
    Some(match how {
        "left" => Align::Left,
        "right" => Align::Right,
        "top" => Align::Top,
        "bottom" => Align::Bottom,
        "center" => Align::Center,
        "middle" => Align::Middle,
        _ => return None,
    })
}

fn align_words(how: Align) -> &'static str {
    match how {
        Align::Left => "Align Left",
        Align::Right => "Align Right",
        Align::Top => "Align Top",
        Align::Bottom => "Align Bottom",
        Align::Center => "Align Center",
        Align::Middle => "Align Middle",
    }
}

impl FlowEditor {
    /// Names for step labels, read before the step.
    fn named<T>(&self, f: impl FnOnce(&ProfileModel, &Names) -> T) -> Option<T> {
        let known = self.known();
        self.read(|m| {
            let doc = m.document().clone();
            let names = Names::new(&doc, known.facts());
            f(m, &names)
        })
    }

    // ---- connections (16 S77-S81; 13 S172, S173) --------------------------------------------

    /// A connection drawn (16 S78): "" or the refusal sentence (16 S80).
    pub fn connect(&mut self, from: &str, point: &str, to: &str) -> String {
        let point = match self.read(|m| point_of(m, from, point)) {
            Some(Ok(p)) => p,
            Some(Err(r)) => return self.refuse(r.0),
            None => return self.refuse(NO_PROFILE.to_owned()),
        };
        let label = self
            .named(|m, n| {
                format!(
                    "Add connection {} → {}",
                    n.with_point(m, from, &point),
                    n.name(to)
                )
            })
            .unwrap_or_default();
        answer(
            self.edit(StepKind::Wiring, &label, |m| m.connect(from, &point, to))
                .map(|_| ()),
        )
    }

    /// The drag's red preview (16 S79): pure, it sets no refusal (R3).
    pub fn check_connection(&self, from: &str, point: &str, to: &str) -> String {
        self.read(|m| point_of(m, from, point).and_then(|p| m.check_connection(from, &p, to)))
            .map_or_else(|| NO_PROFILE.to_owned(), answer)
    }

    pub fn delete_connection(&mut self, id: &str) -> String {
        let label = self
            .named(|m, n| connection_name(m, n, id))
            .flatten()
            .map_or_else(
                || "Delete connection".to_owned(),
                |c| format!("Delete connection {c}"),
            );
        answer(self.edit(StepKind::Wiring, &label, |m| m.disconnect(id)))
    }

    /// Why Move Earlier (or Move Later) can't move the connection (16 S21): it is already
    /// first (or last) on its point. "" when it can move, or when no connection has the id
    /// (the move itself answers that). Pure: it makes no Undo step.
    pub fn connection_move_reason(&self, id: &str, earlier: bool) -> String {
        self.read(|m| {
            let graph = FlowGraph::of(m.document());
            let from_ids = graph
                .starts()
                .iter()
                .map(|s| s.start.clone())
                .chain(graph.boxes().iter().cloned());
            for from in from_ids {
                let outs = graph.outs(&from);
                let Some(c) = outs.iter().find(|c| c.id == id) else {
                    continue;
                };
                let on_point: Vec<u32> = outs
                    .iter()
                    .filter(|o| o.point == c.point)
                    .map(|o| o.order)
                    .collect();
                let edge = if earlier {
                    on_point.iter().min()
                } else {
                    on_point.iter().max()
                };
                if edge == Some(&c.order) {
                    return if earlier {
                        "It is already the first connection."
                    } else {
                        "It is already the last connection."
                    }
                    .to_owned();
                }
                break;
            }
            String::new()
        })
        .unwrap_or_default()
    }

    fn move_one(&mut self, id: &str, earlier: bool) -> String {
        let reason = self.connection_move_reason(id, earlier);
        if !reason.is_empty() {
            return self.refuse(reason);
        }
        let word = if earlier {
            "Move Earlier"
        } else {
            "Move Later"
        };
        let label = self
            .named(|m, n| connection_name(m, n, id))
            .flatten()
            .map_or_else(|| word.to_owned(), |c| format!("{word} {c}"));
        answer(self.edit(StepKind::Wiring, &label, |m| m.move_connection(id, earlier)))
    }

    /// Right-click › Move Earlier (16 S21, S81).
    pub fn move_earlier(&mut self, connection: &str) -> String {
        self.move_one(connection, true)
    }

    pub fn move_later(&mut self, connection: &str) -> String {
        self.move_one(connection, false)
    }

    // ---- deleting (16 S82; 13 S174) ----------------------------------------------------------

    /// Edit › Delete: the selection as one step, no question (16 S82). A selected control box
    /// removes its binding (13 S72). A selected central box is split back into gates, as Split
    /// into Gates does, in the same step (16 S72, question 37 a); alone it is the step "Split
    /// into Gates", layout only, so it runs while the profile runs. A selected gate or inherited
    /// chip can't be deleted (16 S72): the boxes and connections go, it stays selected.
    pub fn delete_selection(&mut self) -> String {
        let mut selection = self.selection().clone();
        let kept: Vec<String> = selection
            .boxes
            .iter()
            .filter(|id| flow::is_drawn_only(id))
            .cloned()
            .collect();
        selection.boxes.retain(|id| !flow::is_drawn_only(id));
        if selection.boxes.is_empty() && selection.connections.is_empty() {
            // FRAMES hook (pf9/frames, 16 S342): selected frames go, nothing inside them.
            return self.delete_selected_frames();
        }
        let central_of = |id: &str| match flow::item_of(id) {
            flow::Item::Central { id } => Some(id.to_owned()),
            _ => None,
        };
        let central: Vec<String> = selection
            .boxes
            .iter()
            .filter_map(|id| central_of(id))
            .collect();
        selection.boxes.retain(|id| central_of(id).is_none());
        let only_central = selection.boxes.is_empty() && selection.connections.is_empty();
        // A free control box goes by its own rule (16 S63, D-16-FREE-CONTROL).
        let is_free = |id: &str| matches!(flow::item_of(id), flow::Item::Free { .. });
        let label = self
            .named(|m, n| {
                match (
                    selection.boxes.as_slice(),
                    selection.connections.as_slice(),
                    central.len(),
                ) {
                    ([], [], 1) => "Split into Gates".to_owned(),
                    ([one], [], 0) => format!("Delete {}", n.name(one)),
                    ([], [one], 0) => connection_name(m, n, one).map_or_else(
                        || "Delete connection".to_owned(),
                        |c| format!("Delete connection {c}"),
                    ),
                    _ => "Delete selection".to_owned(),
                }
            })
            .unwrap_or_default();
        let kind = if only_central {
            StepKind::Move
        } else {
            StepKind::Wiring
        };
        let result = self.edit(kind, &label, |m| {
            for id in &central {
                m.split_gate(id)?;
            }
            if only_central {
                return Ok(());
            }
            let graph = FlowGraph::of(m.document());
            let starts: Vec<&str> = selection
                .boxes
                .iter()
                .map(String::as_str)
                .filter(|id| graph.starts().iter().any(|s| s.start == *id))
                .collect();
            let boxes: Vec<&str> = selection
                .boxes
                .iter()
                .map(String::as_str)
                .filter(|id| !starts.contains(id))
                .collect();
            let connections: Vec<&str> = selection.connections.iter().map(String::as_str).collect();
            let (free, boxes): (Vec<&str>, Vec<&str>) =
                boxes.into_iter().partition(|id| is_free(id));
            if !free.is_empty() {
                m.remove_free_controls(&free)?;
            }
            m.delete_boxes(&boxes, &connections)?;
            for start in starts {
                m.remove_start(start)?;
            }
            Ok(())
        });
        if result.is_ok() {
            self.selection = super::Selection {
                boxes: kept,
                ..super::Selection::default()
            };
        }
        answer(result)
    }

    /// A box's right-click Delete (13 S174).
    pub fn delete_box(&mut self, id: &str) -> String {
        let label = self
            .named(|_, n| format!("Delete {}", n.name(id)))
            .unwrap_or_default();
        let is_start = self
            .read(|m| {
                FlowGraph::of(m.document())
                    .starts()
                    .iter()
                    .any(|s| s.start == id)
            })
            .unwrap_or(false);
        let is_free = matches!(flow::item_of(id), flow::Item::Free { .. });
        answer(self.edit(StepKind::Wiring, &label, |m| {
            if is_start {
                m.remove_start(id)
            } else if is_free {
                m.remove_free_controls(&[id]).map(|_| ())
            } else {
                m.delete_boxes(&[id], &[])
            }
        }))
    }

    // ---- boxes (16 S15, S134, S189-S203; 13 S174, S177) -------------------------------------

    /// Edit › Duplicate (16 S15): `{"box": id}` or `{"refused": …}`.
    pub fn duplicate_box(&mut self, id: &str) -> String {
        let label = self
            .named(|_, n| format!("Duplicate {}", n.name(id)))
            .unwrap_or_default();
        match self.edit(StepKind::Wiring, &label, |m| m.duplicate_box(id)) {
            Ok(new) => json!({"box": new}).to_string(),
            Err(r) => refused(&r.0),
        }
    }

    /// Where a new box goes, from the gesture's arguments.
    pub(super) fn target(
        &mut self,
        at: Option<Place>,
        after: Option<(String, String)>,
        onto: &str,
    ) -> Result<Target, Refusal> {
        if let Some((from, point)) = after {
            let point = self
                .read(|m| point_of(m, &from, &point))
                .unwrap_or_else(|| Err(Refusal(NO_PROFILE.to_owned())))?;
            return Ok(Target::After { from, point });
        }
        if !onto.is_empty() {
            let point = self
                .read(|m| point_of(m, onto, ""))
                .unwrap_or_else(|| Err(Refusal(NO_PROFILE.to_owned())))?;
            return Ok(Target::After {
                from: onto.to_owned(),
                point,
            });
        }
        let run = self.env.run_state();
        // `at` is None for no point (13 S174: laid out); any given point is a world point, a
        // negative one too (D-16-NO-BANDS): the box goes there, in the status bar's mode
        // (16 S66, answer 13 a), in no binding until it is connected.
        if let Some(place) = at {
            if self.with_chart(|_| ()).is_none() {
                return Err(Refusal(NO_PROFILE.to_owned()));
            }
            return Ok(Target::Lane {
                lane: Lane {
                    mode: self.status_mode(&run),
                    binding: None,
                },
                place: Some(place),
            });
        }
        if let View::Control { device, control } = &self.view {
            if let Some((kind, id)) = parse_control(control) {
                let mode = self.shown_mode(&run);
                return Ok(Target::Control {
                    key: InputKey::new(device, kind, id, &mode),
                });
            }
        }
        Ok(Target::Lane {
            lane: Lane {
                mode: self.status_mode(&run),
                binding: None,
            },
            place: None,
        })
    }

    /// The input a new box is made for: what its point passes, else the shown control's,
    /// else the band's binding's, else the kind's first accepted input (2.1).
    fn input_for(&self, kind: &str, target: &Target) -> InputType {
        let first = || {
            action_registry::get(kind)
                .and_then(|d| d.inputs.first().copied())
                .unwrap_or(InputType::JoystickButton)
        };
        let found = self.read(|m| match target {
            Target::After { from, .. } => sent_type(m, from),
            Target::Control { key } => {
                let starts = m.starts_of(key);
                starts
                    .first()
                    .and_then(|s| m.input_type_of(s))
                    .or(Some(key.input_type))
            }
            Target::Lane { lane, .. } => lane.binding.as_deref().and_then(|s| m.input_type_of(s)),
        });
        found.flatten().unwrap_or_else(first)
    }

    /// 16 S190's check for a kind put after a target: the sentence, or None when it fits.
    fn fit_problem(&self, kind: &str, target: &Target) -> Option<String> {
        let (from, input) = match target {
            Target::After { from, .. } => (from.clone(), self.input_for(kind, target)),
            Target::Control { key } => (
                String::new(),
                self.input_for(kind, &Target::Control { key: key.clone() }),
            ),
            Target::Lane { .. } => return None,
        };
        let known = self.known();
        let control = self.read(|m| {
            let doc = m.document().clone();
            let names = Names::new(&doc, known.facts());
            match target {
                Target::Control { key } => {
                    control_label(known.facts(), &key.device_id, key.input_type, key.input_id)
                }
                _ => names.name(&from),
            }
        })?;
        doesnt_fit(kind, &control, input)
    }

    /// Makes a box of `kind` at `target` as one step `label`: `{"box": id}` or `{"refused": …}`.
    fn make_box(&mut self, kind: &str, target: Target, label: &str) -> String {
        if let Some(sentence) = self.fit_problem(kind, &target) {
            self.refuse(sentence.clone());
            return refused(&sentence);
        }
        let input = self.input_for(kind, &target);
        let backend = action_editor_backend::installed();
        let env = new_box_env(backend.as_ref(), kind, input);
        // An inserted box goes just right of the box it follows (16 S99), the shown control's
        // first binding for one with no point.
        let follows = match &target {
            Target::After { from, .. } => Some(from.clone()),
            Target::Control { key } => self.read(|m| m.starts_of(key).first().cloned()).flatten(),
            Target::Lane { .. } => None,
        };
        let beside = follows.and_then(|from| self.place_after(&from));
        let result = self.edit(StepKind::Wiring, label, |m| {
            let id = match &target {
                Target::After { from, point } => {
                    let id = m.add_box_after(from, point, kind, &env)?.0;
                    if let Some(place) = beside {
                        m.move_boxes(&[(id.as_str(), place)])?;
                    }
                    id
                }
                Target::Control { key } => {
                    let start = match m.starts_of(key).first() {
                        Some(start) => start.clone(),
                        None => m.add_start(key, key.input_type)?,
                    };
                    let id = m.add_box_after(&start, OUT, kind, &env)?.0;
                    if let Some(place) = beside {
                        m.move_boxes(&[(id.as_str(), place)])?;
                    }
                    id
                }
                Target::Lane { lane, place } => {
                    m.add_box(kind, input, lane.clone(), *place, &env)?
                }
            };
            if let Some(backend) = &backend {
                backend.start_new_box(m, &id);
            }
            Ok(id)
        });
        match result {
            Ok(id) => json!({"box": id}).to_string(),
            Err(r) => refused(&r.0),
        }
    }

    /// Insert › Action… and the canvas menu's Insert (13 S174; USER 12 a): `after` is "" or
    /// `{"box": id, "point": name}`; no point (`None`: the call left `x` and `y` out) lays the box out (connected
    /// after the shown control's first binding when one control is shown, else in the current
    /// mode on the next free row); a given point is a world point, in the status bar's mode.
    pub fn add_box(&mut self, kind: &str, at: Option<Place>, after: &str) -> String {
        let after = serde_json::from_str::<Value>(after).ok().and_then(|v| {
            let from = v["box"].as_str()?.to_owned();
            let point = v["point"].as_str().unwrap_or_default().to_owned();
            Some((from, point))
        });
        if action_registry::get(kind).is_none() {
            return refused(&self.refuse(format!("No action kind {kind}.")));
        }
        let verb = if after.is_some() { "Insert" } else { "Add" };
        let label = format!("{verb} {}", action_registry::shown_name(kind));
        match self.target(at, after, "") {
            Ok(target) => self.make_box(kind, target, &label),
            Err(r) => refused(&self.refuse(r.0)),
        }
    }

    /// An Action Library item put in (16 S189, S202, S203; 13 S177): dropped on empty chart
    /// (`at`), on a control's box (`onto`), or Enter on a panel row (no point). A
    /// Plain action (its shown name or tag first, risk 8) is one step "Insert <name>" and never
    /// opens the box (S194); any other item is the library's ([`Self::insert_library_item`]).
    pub fn insert_item(&mut self, name: &str, at: Option<Place>, onto: &str) -> String {
        match tag_of_name(name) {
            Some(tag) => self.insert_plain(tag, at, onto),
            None => self.insert_library_item(name, at, onto, None, None),
        }
    }

    /// A Plain action put in: the stage 1 path.
    pub(super) fn insert_plain(
        &mut self,
        tag: &'static str,
        at: Option<Place>,
        onto: &str,
    ) -> String {
        if self.env.run_state().running {
            // 16 S199: refused with no new text.
            return refused(&self.refuse(Refusal::running().0));
        }
        let label = format!("Insert {}", action_registry::shown_name(tag));
        match self.target(at, None, onto) {
            Ok(target) => self.make_box(tag, target, &label),
            Err(r) => refused(&self.refuse(r.0)),
        }
    }

    /// The drop highlight's check (16 S190, S200): "" when the item can land on `onto` (or on
    /// empty chart), else the sentence. Pure.
    pub fn check_insert(&self, name: &str, onto: &str) -> String {
        let tag = match tag_of_name(name) {
            Some(tag) => tag,
            None => match self.named_item(name) {
                Ok(super::insert_flow::Named::Plain(tag)) => tag,
                _ => return self.check_library_item(name, onto),
            },
        };
        if onto.is_empty() {
            return String::new();
        }
        let point = match self.read(|m| point_of(m, onto, "")) {
            Some(Ok(p)) => p,
            Some(Err(r)) => return r.0,
            None => return NO_PROFILE.to_owned(),
        };
        let target = Target::After {
            from: onto.to_owned(),
            point,
        };
        self.fit_problem(tag, &target).unwrap_or_default()
    }

    /// The kinds that fit what `box`'s point passes (the canvas menu's Insert); with no box,
    /// the shown control's type (3.10): `OfferedKinds` as JSON. Every point of a box passes
    /// one type (the registry's `point_type`, else what reaches the box), so the point named
    /// changes nothing.
    pub fn insert_menu(&self, from: &str, _point: &str) -> String {
        let input = if from.is_empty() {
            let known = self.known();
            self.shown_control(&known).map(|f| f.input)
        } else {
            self.read(|m| sent_type(m, from)).flatten()
        };
        serde_json::to_string(&offered(input)).unwrap_or_else(|_| "{}".to_owned())
    }

    // ---- bindings (16 S21, S63; 13 S172; USER 6 a) ------------------------------------------

    /// `flowEditor.control.place {device, control, x, y}` (16 S63, D-16-FREE-CONTROL): a control
    /// dragged from the Setup tree onto empty chart at the point (x, y) of the world plane. With
    /// a binding in the status bar's mode (16 S66, answer 13 a) it shows the control, as picking
    /// it does; else its free control box goes there, in that mode, one step "Place <control>".
    pub fn place_control(&mut self, device: &str, control: &str, x: i32, y: i32) -> String {
        let Some((input_type, id)) = parse_control(control) else {
            return self.refuse(format!("No control {control}."));
        };
        if self.with_chart(|_| ()).is_none() {
            return self.refuse(NO_PROFILE.to_owned());
        }
        let mode = self.status_mode(&self.env.run_state());
        let key = InputKey::new(&normalize_uuid(device), input_type, id, &mode);
        if self
            .read(|m| !m.starts_of(&key).is_empty())
            .unwrap_or(false)
        {
            return self.show_control(device, control, &mode);
        }
        let known = self.known();
        let name = control_label(known.facts(), &key.device_id, input_type, id);
        let place = Place { x, y };
        answer(self.edit(StepKind::Wiring, &format!("Place {name}"), |m| {
            m.place_free_control(&key, place)
        }))
    }

    /// A binding on a control with none (16 S63): with `to` also connected to that box, with
    /// `kind` also a box of that kind after it, each as one step. `{"binding": start}`.
    pub fn add_binding(
        &mut self,
        device: &str,
        control: &str,
        mode: &str,
        to: &str,
        kind: &str,
    ) -> String {
        let Some((input_type, id)) = parse_control(control) else {
            return refused(&self.refuse(format!("No control {control}.")));
        };
        let run = self.env.run_state();
        let mode = if mode.is_empty() {
            self.status_mode(&run)
        } else {
            mode.to_owned()
        };
        let key = InputKey::new(&normalize_uuid(device), input_type, id, &mode);
        let known = self.known();
        let control_name = control_label(known.facts(), &key.device_id, input_type, id);
        let backend = action_editor_backend::installed();
        let new_box = (!kind.is_empty()).then(|| new_box_env(backend.as_ref(), kind, input_type));
        if !kind.is_empty() {
            if let Some(sentence) = doesnt_fit(kind, &control_name, input_type) {
                return refused(&self.refuse(sentence));
            }
        }
        let label = if !to.is_empty() {
            let to_name = self.named(|_, n| n.name(to)).unwrap_or_default();
            format!("Add connection {control_name} → {to_name}")
        } else if !kind.is_empty() {
            format!("Insert {}", action_registry::shown_name(kind))
        } else {
            format!("Add binding {control_name}")
        };
        // A free control box of the control becomes the binding where it is (16 S63,
        // D-16-FREE-CONTROL): its place is the new binding's.
        let free_at = self
            .read(|m| m.free_control_of(&key).map(|f| f.place))
            .flatten();
        let result = self.edit(StepKind::Wiring, &label, |m| {
            let start = m.add_start(&key, input_type)?;
            if !to.is_empty() {
                m.connect(&start, OUT, to)?;
            }
            let mut first = None;
            if let Some(env) = &new_box {
                let (made, _) = m.add_box_after(&start, OUT, kind, env)?;
                if let Some(backend) = &backend {
                    backend.start_new_box(m, &made);
                }
                first = Some(made);
            }
            if let Some(free) = free_at {
                m.move_boxes(&[(start.as_str(), free)])?;
                if let Some(made) = &first {
                    let after = Place {
                        x: free.x + (1 + GATES) * COLUMN,
                        y: free.y,
                    };
                    m.move_boxes(&[(made.as_str(), after)])?;
                }
            }
            Ok(start)
        });
        match result {
            Ok(start) => json!({"binding": start}).to_string(),
            Err(r) => refused(&r.0),
        }
    }

    /// Why Move Earlier (or Move Later) can't move the binding (16 S21): it is already the
    /// first (or last) of its control's bindings in its mode. "" when it can move, or when no
    /// binding has the start (the move itself answers that). Pure: it makes no Undo step.
    pub fn binding_move_reason(&self, start: &str, earlier: bool) -> String {
        self.read(|m| {
            let graph = FlowGraph::of(m.document());
            let starts = graph.starts();
            let Some(s) = starts.iter().find(|s| s.start == start) else {
                return String::new();
            };
            let ns = starts
                .iter()
                .filter(|o| {
                    o.device == s.device
                        && o.input_type == s.input_type
                        && o.input_id == s.input_id
                        && o.mode == s.mode
                })
                .map(|o| o.n);
            let edge = if earlier { ns.min() } else { ns.max() };
            if edge == Some(s.n) {
                if earlier {
                    "It is already the first binding."
                } else {
                    "It is already the last binding."
                }
                .to_owned()
            } else {
                String::new()
            }
        })
        .unwrap_or_default()
    }

    /// The control box's right-click Move Earlier / Move Later (16 S21): among that control's
    /// bindings in its mode. At the ends it is refused with the reason and makes no Undo step.
    pub fn move_binding(&mut self, start: &str, earlier: bool) -> String {
        let reason = self.binding_move_reason(start, earlier);
        if !reason.is_empty() {
            return self.refuse(reason);
        }
        let found = self.read(|m| {
            let graph = FlowGraph::of(m.document());
            graph
                .starts()
                .iter()
                .find(|s| s.start == start)
                .map(|s| s.n)
        });
        let Some(Some(n)) = found else {
            return self.refuse(format!("No binding {start}."));
        };
        let to = if earlier {
            n.saturating_sub(1).max(1)
        } else {
            n + 1
        };
        let word = if earlier {
            "Move Earlier"
        } else {
            "Move Later"
        };
        let label = self
            .named(|_, names| format!("{word} {}", names.name(start)))
            .unwrap_or_default();
        answer(self.edit(StepKind::Wiring, &label, |m| m.move_start(start, to)))
    }

    // ---- places (16 S96, S99-S101; 13 S171) --------------------------------------------------

    /// A drawn item's saved place now (16 S96): its saved place, or the one its drawn place
    /// stands for when it has none yet (R4).
    #[cfg(test)]
    pub(super) fn saved_now(&self, id: &str) -> Option<Place> {
        self.with_chart(|c| {
            let drawn = c.laid.drawn_place(id)?;
            c.laid.saved_place(id, drawn)
        })
        .flatten()
    }

    /// `id` is a path's Mode or Claim gate that a central box the chart draws joins (16 S70): the
    /// chart's own gates drawn once, so in a view that draws no central box (one control's) the
    /// path's gate is its own and moves.
    pub(super) fn joined_gate(&self, id: &str) -> bool {
        let flow::Item::Gate { start, gate } = flow::item_of(id) else {
            return false;
        };
        let kind = match gate {
            flow::Gate::Mode => flow_layout::GateKind::Mode,
            flow::Gate::Claim => flow_layout::GateKind::Claim,
        };
        self.with_chart(|c| {
            c.laid
                .central
                .iter()
                .any(|g| g.kind == kind && g.rows.iter().any(|r| r.start == start))
        })
        .unwrap_or(false)
    }

    /// Where a drawn item is now as a move names it (13 S125, answer 3a): its drawn point on the
    /// world plane, a gate's less its control box's (the gate's saved place).
    fn moved_from(&self, id: &str) -> Option<Place> {
        self.with_chart(|c| {
            let drawn = c.laid.drawn_place(id)?;
            match flow::item_of(id) {
                flow::Item::Gate { .. } => c.laid.saved_place(id, drawn),
                _ => Some(drawn),
            }
        })
        .flatten()
    }

    /// Where a box inserted after `from` goes (D-16-MOVE-ANY; 16 S99): just right of it (of a
    /// start's last drawn gate), the first row down that no drawn item covers, a point on the
    /// world plane. Nothing else moves. None when the chart doesn't draw `from`.
    fn place_after(&self, from: &str) -> Option<Place> {
        self.with_chart(|c| {
            let gates = [flow::Gate::Claim, flow::Gate::Mode].map(|g| flow::gate_id(from, g));
            let anchor = gates
                .iter()
                .find(|id| c.drawn.contains(*id))
                .and_then(|id| c.laid.drawn_place(id))
                .or_else(|| c.laid.places.get(from).copied())?;
            let mut at = Place {
                x: anchor.x + COLUMN,
                y: anchor.y,
            };
            let covered = |at: Place| {
                c.items.iter().any(|(_, p, size)| {
                    p.x < at.x + flow_layout::BOX.w
                        && p.x + size.w > at.x
                        && p.y < at.y + flow_layout::BOX.h
                        && p.y + size.h > at.y
                })
            };
            for _ in 0..1000 {
                if !covered(at) {
                    break;
                }
                at.y += ROW;
            }
            Some(at)
        })
        .flatten()
    }

    /// `flowEditor.box.move {box, x, y}` (13 S171, 16 S96; USER 16 a): the item is drawn at
    /// (x, y), a point on the world plane (a gate's less its control box's, 13 S125, answer 3a)
    /// and, when it is selected, every other selected item moves by the same offset, all as one
    /// step; a central box (`central/<id>`, 16 S72) is one of these items. Each saves the place
    /// its new drawn point stands for (a box drawn one column right while paused one column left
    /// of it, 16 S75).
    pub fn move_box(&mut self, id: &str, x: i32, y: i32) -> String {
        // A path gate joined into a drawn central box has no item of its own (16 S70; the
        // lead, 2026-12-24): it isn't moved by its id, and nothing changes.
        if self.joined_gate(id) {
            return self.refuse("That gate is part of a central box.".to_owned());
        }
        // A box the view doesn't draw (13 S171: the API may name a box of another binding)
        // moves alone: (x, y) is its saved place, and nothing selected goes with it.
        let Some(from) = self.moved_from(id) else {
            let exists = self
                .read(|m| {
                    let doc = m.document();
                    doc.action(id).is_some()
                        || FlowGraph::of(doc).starts().iter().any(|s| s.start == id)
                })
                .unwrap_or(false);
            if !exists {
                return self.refuse(format!("No box is named {id}."));
            }
            let name = self.named(|_, n| n.name(id)).unwrap_or_default();
            return self.save_places(
                &format!("Move {name}"),
                vec![(id.to_owned(), Place { x, y })],
            );
        };
        // Every item moves by the same drawn offset; their saved places are worked out
        // together, so a gate whose start moves with it keeps its place from the start.
        let (dx, dy) = (x - from.x, y - from.y);
        let mut ids = vec![id.to_owned()];
        if self.selection().boxes.iter().any(|b| b == id) {
            ids.extend(self.selection().boxes.iter().filter(|b| *b != id).cloned());
        }
        let drawn: Vec<(String, Place)> = self
            .with_chart(|c| {
                ids.iter()
                    .filter_map(|item| {
                        let p = c.laid.drawn_place(item)?;
                        Some((
                            item.clone(),
                            Place {
                                x: p.x + dx,
                                y: p.y + dy,
                            },
                        ))
                    })
                    .collect()
            })
            .unwrap_or_default();
        let places = self.saved_places(&drawn);
        let label = match places.as_slice() {
            [(one, _)] => {
                let name = self.named(|_, n| n.name(one)).unwrap_or_default();
                format!("Move {name}")
            }
            more => format!("Move {} boxes", more.len()),
        };
        self.save_places(&label, places)
    }

    fn save_places(&mut self, label: &str, places: Vec<(String, Place)>) -> String {
        answer(self.edit(StepKind::Move, label, |m| {
            let refs: Vec<(&str, Place)> = places.iter().map(|(id, p)| (id.as_str(), *p)).collect();
            m.move_boxes(&refs)
        }))
    }

    fn tidy(&mut self, which: Option<Vec<String>>, label: &str) -> String {
        let view = self.view.clone();
        // Each box as tall as the chart draws it (16 S324), so Tidy's rows are the chart's rows
        // (16 S100).
        let heights = self.with_chart(|c| c.heights.clone()).unwrap_or_default();
        answer(self.edit(StepKind::Move, label, |m| {
            let placed = chart::kept_places(m);
            let doc = m.document();
            let graph = FlowGraph::of(doc);
            let lanes = flow_layout::lanes_of(doc);
            // The central boxes the person placed: Tidy keeps off them (LEAD ADDENDUM 3, 2 a).
            let central = flow_layout::central::joined_rects(&graph, doc);
            let input = LayoutInput {
                graph: &graph,
                modes: m.mode_list(),
                shown: chart::shown_of(doc, &view),
                placed: &placed,
                lanes: &lanes,
                heights: &heights,
                central: &central,
                grid: m.new_item_grid(),
            };
            let ids: Option<Vec<&str>> = which
                .as_ref()
                .map(|w| w.iter().map(String::as_str).collect());
            let places = flow_layout::tidy(&input, ids.as_deref());
            let refs: Vec<(&str, Place)> = places.iter().map(|(id, p)| (id.as_str(), *p)).collect();
            m.move_boxes(&refs)
        }))
    }

    /// Arrange › Tidy Everything (16 S100).
    pub fn tidy_everything(&mut self) -> String {
        self.tidy(None, "Tidy Everything")
    }

    /// Arrange › Tidy Selection (16 S100).
    pub fn tidy_selection(&mut self) -> String {
        let which = self.selection().boxes.clone();
        if which.is_empty() {
            return String::new();
        }
        self.tidy(Some(which), "Tidy Selection")
    }

    /// The selection's drawn places with each item's size (a box's, a gate's, a chip's, a
    /// central box's).
    fn selected_places(&self) -> Vec<(String, Place, flow_layout::Size)> {
        let boxes = self.selection().boxes.clone();
        self.with_chart(|chart| {
            boxes
                .iter()
                .filter_map(|id| chart.items.iter().find(|(item, _, _)| item == id).cloned())
                .collect()
        })
        .unwrap_or_default()
    }

    /// Drawn places back to saved ones (together: a gate keeps its place from a start that
    /// moves with it), then one Move step.
    fn save_drawn(&mut self, label: &str, drawn: Vec<(String, Place)>) -> String {
        let saved = self.saved_places(&drawn);
        if saved.is_empty() {
            return String::new();
        }
        self.save_places(label, saved)
    }

    /// Arrange › Align (16 S101): `left` … `middle`.
    pub fn align(&mut self, how: &str) -> String {
        let Some(how) = align_named(how) else {
            return self.refuse(format!("No Align {how}."));
        };
        let places = self.selected_places();
        if places.len() < 2 {
            return String::new();
        }
        let moved = flow_layout::align(&places, how);
        self.save_drawn(align_words(how), moved)
    }

    /// Arrange › Distribute Across / Down (16 S101): `horizontal`, `vertical`.
    pub fn distribute(&mut self, how: &str) -> String {
        let (how, label) = match how {
            "horizontal" => (Distribute::Horizontal, "Distribute Across"),
            "vertical" => (Distribute::Vertical, "Distribute Down"),
            _ => return self.refuse(format!("No Distribute {how}.")),
        };
        let places = self.selected_places();
        if places.len() < 3 {
            return String::new();
        }
        let moved = flow_layout::distribute(&places, how);
        self.save_drawn(label, moved)
    }
}
