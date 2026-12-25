// SPDX-License-Identifier: GPL-3.0-only

//! Leaders in the Binding Flow Editor (to-do 272, L1-L15; 16 S2, S8, S77-S82, S93, S96): the
//! chart's `leaders`, the selected leader and spine, and every leader call, each one named step
//! on the one Undo list. A leader with both ends on points is a connection; one with a free end
//! is loose, layout only (L6). The leader data, its saved form and the model calls are the
//! core's (`flow::leader`, `ProfileModel` in `profile_model/leader_edit.rs`); this file names the
//! steps, chooses their kind and words, and keeps the window's own state (the selection, the
//! held format).
//!
//! A step's kind follows the `<connect>`: a gesture that attaches or detaches one (or removes an
//! attached leader) is Wiring, refused while the profile runs (16 S92); looks, spines and loose
//! leaders are Move steps and work while it runs (16 S93). Every leader gesture also saves the
//! drawn place of its end boxes that have none, in the same step (L1), so they never reflow under
//! its spines and free ends.

use std::collections::HashSet;

use gremlin_core::flow::{
    self, BoxConnection, End, FlowGraph, Head, InEnd, LeaderLook, LookChange, OutEnd, Outline,
    Place, Shape,
};
use gremlin_core::flow_layout::{self, BOX};
use gremlin_core::profile_model::{ProfileModel, Refusal, StepKind};
use gremlin_core::profile_xml::Profile;
use serde_json::{json, Value};

use super::chart::Names;
use super::leader_defaults::{color_ok, weights_text, WEIGHTS};
use super::{answer, FlowEditor, NO_PROFILE};

/// How far a detached end lands off its point, in chart units.
pub const DETACH_OFF: i32 = 40;

pub const ALREADY_FREE: &str = "That end is already free.";
pub const NO_FREE_END: &str = "That leader has no free end.";
pub const SELECT_FIRST: &str = "Select a leader first.";
pub const COPY_FIRST: &str = "Copy a leader's format first.";
pub const END_BOX: &str = "End boxes have no output point.";
pub const ONE_BOX_END: &str = "A leader needs a box at one end at least.";

// ---- the words (chart_json, the control API) -------------------------------------------------

pub fn shape_word(shape: &Shape) -> &'static str {
    match shape {
        Shape::RightAngle => "right-angle",
        Shape::Straight => "straight",
        Shape::Curved => "curved",
    }
}

pub fn shape_named(word: &str) -> Option<Shape> {
    Some(match word {
        "right-angle" => Shape::RightAngle,
        "straight" => Shape::Straight,
        "curved" => Shape::Curved,
        _ => return None,
    })
}

pub fn outline_word(outline: &Outline) -> &'static str {
    match outline {
        Outline::Solid => "solid",
        Outline::Dashed => "dashed",
        Outline::Dotted => "dotted",
    }
}

pub fn outline_named(word: &str) -> Option<Outline> {
    Some(match word {
        "solid" => Outline::Solid,
        "dashed" => Outline::Dashed,
        "dotted" => Outline::Dotted,
        _ => return None,
    })
}

pub fn head_word(head: &Head) -> &'static str {
    match head {
        Head::None => "none",
        Head::Solid => "solid",
        Head::Hollow => "hollow",
    }
}

pub fn head_named(word: &str) -> Option<Head> {
    Some(match word {
        "none" => Head::None,
        "solid" => Head::Solid,
        "hollow" => Head::Hollow,
        _ => return None,
    })
}

fn end_named(word: &str) -> Option<End> {
    match word {
        "output" => Some(End::Output),
        "input" => Some(End::Input),
        _ => None,
    }
}

fn is_output(end: &End) -> bool {
    matches!(end, End::Output)
}

fn no_leader(id: &str) -> Refusal {
    Refusal(format!("No leader is named {id}."))
}

fn no_spine(index: i64) -> Refusal {
    Refusal(format!("That leader has no spine {index}."))
}

fn no_end(word: &str) -> Refusal {
    Refusal(format!("A leader has no end {word}: output or input."))
}

/// A change of nothing, to fill in.
fn no_change() -> LookChange {
    LookChange {
        weight: None,
        color: None,
        outline: None,
        head_start: None,
        head_end: None,
        swap_heads: false,
        shape: None,
    }
}

/// The ids a call names (contract Addendum A): "c1,c2", or a JSON list as text; "" is the
/// selected leaders.
fn ids_in(text: &str, selected: &[String]) -> Vec<String> {
    let text = text.trim();
    if text.is_empty() {
        return selected.to_vec();
    }
    if text.starts_with('[') {
        if let Ok(list) = serde_json::from_str::<Vec<String>>(text) {
            return list;
        }
    }
    text.split(',')
        .map(str::trim)
        .filter(|id| !id.is_empty())
        .map(str::to_owned)
        .collect()
}

// ---- a leader as the profile has it ----------------------------------------------------------

/// The connection `id`, wherever it leaves from.
fn attached<'g>(graph: &'g FlowGraph, id: &str) -> Option<&'g BoxConnection> {
    graph
        .starts()
        .iter()
        .map(|s| s.start.as_str())
        .chain(graph.boxes().iter().map(String::as_str))
        .flat_map(|from| graph.outs(from))
        .find(|c| c.id == id)
}

/// A leader's two ends and its look, as the profile has them now.
#[derive(Clone, Debug)]
pub(super) struct Ends {
    /// The output end's box and point; None when the end is free.
    pub from: Option<(String, String)>,
    /// The input end's box; None when the end is free.
    pub to: Option<String>,
    pub out_free: Option<Place>,
    pub in_free: Option<Place>,
    pub look: LeaderLook,
}

impl Ends {
    /// Both ends on points: a connection the Run follows.
    pub fn attached(&self) -> bool {
        self.from.is_some() && self.to.is_some()
    }

    /// The boxes its ends are on.
    pub fn boxes(&self) -> Vec<String> {
        self.from
            .iter()
            .map(|(b, _)| b.clone())
            .chain(self.to.iter().cloned())
            // A gate is drawn from the profile and has no saved place of its own to stamp here.
            .filter(|b| !matches!(flow::item_of(b), flow::Item::Gate { .. }))
            .collect()
    }
}

pub(super) fn ends_of(m: &ProfileModel, id: &str) -> Option<Ends> {
    if flow::gate_leader_of(id).is_some() {
        return super::gate_leaders::ends_of(m, id);
    }
    let doc = m.document();
    let graph = FlowGraph::of(doc);
    if let Some(c) = attached(&graph, id) {
        return Some(Ends {
            from: Some((c.from.clone(), c.point.clone())),
            to: Some(c.to.clone()),
            out_free: None,
            in_free: None,
            look: c.look.clone(),
        });
    }
    let leader = doc.leaders.iter().find(|l| l.id == id)?;
    let (from, out_free) = match &leader.out {
        OutEnd::Point { from, point } => (Some((from.clone(), point.clone())), None),
        OutEnd::Free(at) => (None, Some(*at)),
    };
    let (to, in_free) = match &leader.into {
        InEnd::Box(to) => (Some(to.clone()), None),
        InEnd::Free(at) => (None, Some(*at)),
    };
    Some(Ends {
        from,
        to,
        out_free,
        in_free,
        look: leader.look.clone(),
    })
}

fn is_start(m: &ProfileModel, id: &str) -> bool {
    FlowGraph::of(m.document())
        .starts()
        .iter()
        .any(|s| s.start == id)
}

/// The output end's name in a step: "Double Tap › single", or the box's name when it has one
/// point.
fn out_name(m: &ProfileModel, n: &Names, from: &str, point: &str) -> String {
    if m.points_of(from).len() > 1 {
        format!("{} › {point}", n.name(from))
    } else {
        n.name(from)
    }
}

/// The point the output end leaves `from` by: `point`, else the first that fits `to`, else (no
/// input box) its only point; an end box has none.
fn out_point(
    m: &ProfileModel,
    n: &Names,
    from: &str,
    point: Option<&str>,
    to: Option<&str>,
) -> Result<String, Refusal> {
    if m.document().action(from).is_none() && !is_start(m, from) {
        return Err(Refusal(format!("No box is named {from}.")));
    }
    let points = m.points_of(from);
    if points.is_empty() {
        return Err(Refusal(END_BOX.to_owned()));
    }
    if let Some(point) = point {
        return Ok(point.to_owned());
    }
    if let Some(to) = to {
        return m.fitting_point(from, to).ok_or_else(|| {
            Refusal(format!(
                "Not connected: no point of {} fits {}.",
                n.name(from),
                n.name(to)
            ))
        });
    }
    match points.as_slice() {
        [(one, _)] => Ok(one.clone()),
        several => {
            let names: Vec<&str> = several.iter().map(|(p, _)| p.as_str()).collect();
            Err(Refusal(format!("Name the point: {}.", names.join(", "))))
        }
    }
}

/// What a draw makes, worked out before its step.
struct Draw {
    out: OutEnd,
    into: InEnd,
    let_go: End,
    at: Place,
    kind: StepKind,
    label: String,
    boxes: Vec<String>,
}

/// `flowEditor.leader.draw`'s arguments.
struct DrawArgs {
    from_box: Option<String>,
    from_point: Option<String>,
    from_at: Option<Place>,
    to_box: Option<String>,
    to_at: Option<Place>,
}

fn whole(value: &Value) -> Option<i32> {
    value
        .as_i64()
        .or_else(|| value.as_f64().map(|f| f.round() as i64))
        .and_then(|n| i32::try_from(n).ok())
}

impl DrawArgs {
    fn of(args: &Value) -> Self {
        let text = |key: &str| {
            args[key]
                .as_str()
                .filter(|s| !s.is_empty())
                .map(str::to_owned)
        };
        let at = |x: &str, y: &str| {
            Some(Place {
                x: whole(&args[x])?,
                y: whole(&args[y])?,
            })
        };
        Self {
            from_box: text("from_box"),
            from_point: text("from_point"),
            from_at: at("from_x", "from_y"),
            to_box: text("to_box"),
            to_at: at("to_x", "to_y"),
        }
    }
}

/// The draw's ends, step and words (contract 2.5): both ends on points that fit is a connection
/// (Wiring); a refused input box leaves that end free at `to_x, to_y` (answer 88 a), else the
/// output end free at `from_x, from_y`; a free end makes a loose leader (Move).
fn plan_draw(m: &ProfileModel, n: &Names, d: &DrawArgs) -> Result<Draw, Refusal> {
    let out = match (&d.from_box, d.from_at) {
        (Some(from), _) => {
            let point = out_point(m, n, from, d.from_point.as_deref(), d.to_box.as_deref())?;
            OutEnd::Point {
                from: from.clone(),
                point,
            }
        }
        (None, Some(at)) => OutEnd::Free(at),
        (None, None) if d.to_box.is_none() => return Err(Refusal(ONE_BOX_END.to_owned())),
        (None, None) => {
            return Err(Refusal(
                "Name the output end: from_box, or from_x and from_y.".to_owned(),
            ))
        }
    };
    let into = match (&d.to_box, d.to_at) {
        (Some(to), _) => {
            if m.document().action(to).is_none() {
                return Err(Refusal(format!("No box is named {to}.")));
            }
            InEnd::Box(to.clone())
        }
        (None, Some(at)) => InEnd::Free(at),
        (None, None) => {
            return Err(Refusal(
                "Name the input end: to_box, or to_x and to_y.".to_owned(),
            ))
        }
    };
    let boxes: Vec<String> = d.from_box.iter().chain(d.to_box.iter()).cloned().collect();
    let origin = Place { x: 0, y: 0 };
    let (kind, label, let_go, at) = match (&out, &into) {
        (OutEnd::Free(_), InEnd::Free(_)) => return Err(Refusal(ONE_BOX_END.to_owned())),
        (OutEnd::Point { from, point }, InEnd::Box(to)) => {
            let words = out_name(m, n, from, point);
            match m.check_connection(from, point, to) {
                Ok(()) => (
                    StepKind::Wiring,
                    format!("Draw leader {words} → {}", n.name(to)),
                    End::Input,
                    d.to_at.unwrap_or(origin),
                ),
                // Refused (16 S80, answer 88 a): the end let go stays free where it was let go.
                Err(refusal) => match (d.to_at, d.from_at) {
                    (Some(at), _) => (
                        StepKind::Move,
                        format!("Draw leader from {words}"),
                        End::Input,
                        at,
                    ),
                    (None, Some(at)) => (
                        StepKind::Move,
                        format!("Draw leader to {}", n.name(to)),
                        End::Output,
                        at,
                    ),
                    (None, None) => return Err(refusal),
                },
            }
        }
        (OutEnd::Point { from, point }, InEnd::Free(at)) => (
            StepKind::Move,
            format!("Draw leader from {}", out_name(m, n, from, point)),
            End::Input,
            *at,
        ),
        (OutEnd::Free(at), InEnd::Box(to)) => (
            StepKind::Move,
            format!("Draw leader to {}", n.name(to)),
            End::Output,
            *at,
        ),
    };
    Ok(Draw {
        out,
        into,
        let_go,
        at,
        kind,
        label,
        boxes,
    })
}

/// What a reconnect makes, worked out before its step.
struct Reconnect {
    /// The fit check's answer for the end's new point.
    fits: Result<(), Refusal>,
    /// Both ends on points afterwards.
    attached_after: bool,
    to_name: String,
}

fn plan_reconnect(
    m: &ProfileModel,
    n: &Names,
    ends: &Ends,
    end: &End,
    box_id: &str,
    point: Option<&str>,
) -> Result<Reconnect, Refusal> {
    let to_name = n.name(box_id);
    if is_output(end) {
        let point = match out_point(m, n, box_id, point, ends.to.as_deref()) {
            Ok(point) => point,
            // No point of the box fits the input end (a drag still leaves the end free there).
            Err(refusal) if refusal.0.starts_with("Not connected:") => {
                return Ok(Reconnect {
                    fits: Err(refusal),
                    attached_after: false,
                    to_name,
                })
            }
            Err(refusal) => return Err(refusal),
        };
        let fits = match &ends.to {
            Some(to) => m.check_connection(box_id, &point, to),
            None => Ok(()),
        };
        let attached_after = ends.to.is_some() && fits.is_ok();
        return Ok(Reconnect {
            fits,
            attached_after,
            to_name,
        });
    }
    if m.document().action(box_id).is_none() {
        return Err(Refusal(format!("No box is named {box_id}.")));
    }
    let fits = match &ends.from {
        Some((from, point)) => m.check_connection(from, point, box_id),
        None => Ok(()),
    };
    let attached_after = ends.from.is_some() && fits.is_ok();
    Ok(Reconnect {
        fits,
        attached_after,
        to_name,
    })
}

/// The step kind of a gesture on a leader attached `before` and `after` it: Wiring when either
/// is a connection (a `<connect>` changes), else Move.
fn kind_of(before: bool, after: bool) -> StepKind {
    if before || after {
        StepKind::Wiring
    } else {
        StepKind::Move
    }
}

// ---- chart_json (contract 2.4) ---------------------------------------------------------------

fn place_json(at: Place) -> Value {
    json!({"x": at.x, "y": at.y})
}

/// A look's `first`, `spines` and `style`.
pub(super) fn look_json(look: &LeaderLook, entry: &mut Value) {
    entry["first"] = json!(shape_word(&look.first));
    entry["spines"] = look
        .spines
        .iter()
        .map(|s| json!({"x": s.x, "y": s.y, "shape": shape_word(&s.shape)}))
        .collect();
    entry["style"] = json!({
        "weight": look.weight,
        "color": look.color,
        "outline": outline_word(&look.outline),
        "head_start": head_word(&look.head_start),
        "head_end": head_word(&look.head_end),
    });
}

/// The chart's `leaders`: every connection between two drawn boxes (as `connections` was, with
/// its look), then every loose leader whose box ends are drawn; a loose leader with no box end
/// is drawn in the view of everything only.
pub(super) fn chart_leaders(
    graph: &FlowGraph,
    doc: &Profile,
    drawn: &HashSet<String>,
    loop_backs: &HashSet<String>,
    everything: bool,
) -> Vec<Value> {
    let mut leaders = Vec::new();
    let sources = graph
        .starts()
        .iter()
        .map(|s| s.start.clone())
        .chain(graph.boxes().iter().cloned())
        .filter(|id| drawn.contains(id));
    for from in sources {
        let outs = graph.outs(&from);
        for c in &outs {
            if !drawn.contains(&c.to) {
                continue;
            }
            let on_point = outs.iter().filter(|o| o.point == c.point).count();
            let mut entry = json!({
                "id": c.id,
                "from": {"box": c.from, "point": c.point},
                "to": {"box": c.to},
                "loose": false,
                "order": c.order,
                "loop_back": loop_backs.contains(&c.id),
            });
            if on_point >= 2 {
                entry["number"] = json!(c.order);
            }
            look_json(&c.look, &mut entry);
            leaders.push(entry);
        }
    }
    for leader in &doc.leaders {
        let (from, from_box) = match &leader.out {
            OutEnd::Point { from, point } => (json!({"box": from, "point": point}), Some(from)),
            OutEnd::Free(at) => (place_json(*at), None),
        };
        let (to, to_box) = match &leader.into {
            InEnd::Box(to) => (json!({"box": to}), Some(to)),
            InEnd::Free(at) => (place_json(*at), None),
        };
        let shown = match (from_box, to_box) {
            (None, None) => everything,
            (a, b) => a.into_iter().chain(b).all(|id| drawn.contains(id)),
        };
        if !shown {
            continue;
        }
        let mut entry = json!({
            "id": leader.id,
            "from": from,
            "to": to,
            "loose": true,
            "order": null,
            "loop_back": false,
        });
        look_json(&leader.look, &mut entry);
        leaders.push(entry);
    }
    leaders
}

/// `bounds` grown to hold every spine and free end of `leaders` (16 S104: the canvas grows to
/// wherever its items are).
pub(super) fn grow_bounds(bounds: (i32, i32, i32, i32), leaders: &[Value]) -> (i32, i32, i32, i32) {
    let (mut left, mut top) = (bounds.0, bounds.1);
    let (mut right, mut bottom) = (bounds.0 + bounds.2, bounds.1 + bounds.3);
    let points = leaders.iter().flat_map(|l| {
        let ends = [&l["from"], &l["to"]]
            .into_iter()
            .filter(|e| e.get("x").is_some());
        let spines = l["spines"].as_array().into_iter().flatten();
        ends.chain(spines).collect::<Vec<&Value>>()
    });
    for p in points {
        let (Some(x), Some(y)) = (whole(&p["x"]), whole(&p["y"])) else {
            continue;
        };
        left = left.min(x);
        top = top.min(y);
        right = right.max(x);
        bottom = bottom.max(y);
    }
    (left, top, right - left, bottom - top)
}

/// Every leader the chart draws, by id.
pub(super) fn leader_ids(chart: &Value) -> Vec<String> {
    chart["leaders"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|l| l["id"].as_str().map(str::to_owned))
        .collect()
}

/// How many spines the drawn leader `id` has; None when it isn't drawn.
pub(super) fn drawn_spines(chart: &Value, id: &str) -> Option<usize> {
    chart["leaders"]
        .as_array()
        .into_iter()
        .flatten()
        .find(|l| l["id"] == id)
        .map(|l| l["spines"].as_array().map_or(0, Vec::len))
}

// ---- the calls (contract 2.5) ----------------------------------------------------------------

impl FlowEditor {
    fn ends(&self, id: &str) -> Result<Ends, Refusal> {
        self.read(|m| ends_of(m, id))
            .ok_or_else(|| Refusal(NO_PROFILE.to_owned()))?
            .ok_or_else(|| no_leader(id))
    }

    /// The leaders a call names, each one the profile has.
    fn named_leaders(&self, text: &str) -> Result<Vec<String>, Refusal> {
        let ids = ids_in(text, &self.selection.leaders);
        if ids.is_empty() {
            return Err(Refusal(SELECT_FIRST.to_owned()));
        }
        for id in &ids {
            self.ends(id)?;
        }
        Ok(ids)
    }

    /// The saved places of these end boxes that have none yet, at their drawn places (L1).
    fn unplaced(&self, boxes: &[String]) -> Vec<(String, Place)> {
        let saved = self
            .read(|m| flow_layout::places_of(m.document()))
            .unwrap_or_default();
        let drawn: Vec<(String, Place)> = self
            .with_chart(|c| {
                boxes
                    .iter()
                    .filter(|b| !saved.contains_key(b.as_str()))
                    .filter_map(|b| Some((b.clone(), c.laid.drawn_place(b)?)))
                    .collect()
            })
            .unwrap_or_default();
        if drawn.is_empty() {
            return drawn;
        }
        self.saved_places(&drawn)
    }

    /// One leader step: the end boxes with no saved place are kept where they are drawn (L1),
    /// then `f`, all as one step.
    pub(super) fn leader_edit<R>(
        &mut self,
        kind: StepKind,
        label: &str,
        boxes: &[String],
        f: impl FnOnce(&mut ProfileModel) -> Result<R, Refusal>,
    ) -> Result<R, Refusal> {
        let stamp = self.unplaced(boxes);
        self.edit(kind, label, move |m| {
            if !stamp.is_empty() {
                let places: Vec<(&str, Place)> =
                    stamp.iter().map(|(id, at)| (id.as_str(), *at)).collect();
                m.move_boxes(&places)?;
            }
            f(m)
        })
    }

    /// Where a detached end lands: `DETACH_OFF` right of the box's output side, or left of its
    /// input side, half way down the box.
    pub(super) fn off_point(&self, box_id: &str, output: bool) -> Option<Place> {
        let drawn = self.with_chart(|c| {
            c.items
                .iter()
                .find(|(id, _, _)| id == box_id)
                .map(|(_, at, size)| (*at, size.w, size.h))
        });
        let (at, w, h) = match drawn.flatten() {
            Some(found) => found,
            None => {
                let saved = self
                    .read(|m| flow_layout::places_of(m.document()).get(box_id).copied())
                    .flatten()?;
                (saved, BOX.w, BOX.h)
            }
        };
        let x = if output {
            at.x + w + DETACH_OFF
        } else {
            at.x - DETACH_OFF
        };
        Some(Place { x, y: at.y + h / 2 })
    }

    /// `flowEditor.leader.draw {from_box?, from_point?, to_box?, from_x?, from_y?, to_x?, to_y?}`
    /// (contract 2.5; L5): "" or the sentence. A refused `to_box` still draws the leader, its
    /// input end free at `to_x, to_y`, and answers the fit check's sentence (16 S80, answer 88 a).
    /// The leader gets the Options › Leader Defaults look.
    pub fn draw_leader(&mut self, args: &str) -> String {
        let Ok(args) = serde_json::from_str::<Value>(args) else {
            return self.refuse("The leader's ends aren't JSON.".to_owned());
        };
        // A gate's own leader, or the path's last gate as the start of a connection (36 a, 37 a).
        let args = match self.gate_draw(args) {
            super::gate_leaders::Drawn::Done(answer) => return answer,
            super::gate_leaders::Drawn::Go(args) => args,
        };
        let args = DrawArgs::of(&args);
        let plan = match self.named(|m, n| plan_draw(m, n, &args)) {
            Some(Ok(plan)) => plan,
            Some(Err(refusal)) => return self.refuse(refusal.0),
            None => return self.refuse(NO_PROFILE.to_owned()),
        };
        let look = self.leader_defaults.clone();
        let Draw {
            out,
            into,
            let_go,
            at,
            kind,
            label,
            boxes,
        } = plan;
        match self.leader_edit(kind, &label, &boxes, move |m| {
            m.draw_leader(out, into, look, let_go, at)
        }) {
            Ok(drawn) => match drawn.refused {
                Some(refusal) => self.refuse(refusal.0),
                None => String::new(),
            },
            Err(refusal) => refusal.0,
        }
    }

    /// `flowEditor.leader.detach {id, end}`: the end lands `DETACH_OFF` units off its point.
    pub fn detach_leader_end(&mut self, id: &str, end: &str) -> String {
        let Some(end) = end_named(end) else {
            return self.refuse(no_end(end).0);
        };
        if flow::gate_leader_of(id).is_some() {
            return self.detach_gate_end(id, end);
        }
        let ends = match self.ends(id) {
            Ok(ends) => ends,
            Err(refusal) => return self.refuse(refusal.0),
        };
        let output = is_output(&end);
        let on = if output {
            ends.from.as_ref().map(|(b, _)| b.clone())
        } else {
            ends.to.clone()
        };
        let Some(box_id) = on else {
            return self.refuse(ALREADY_FREE.to_owned());
        };
        let Some(at) = self.off_point(&box_id, output) else {
            return self.refuse(format!("No box is named {box_id}."));
        };
        let label = if output {
            "Detach output end"
        } else {
            "Detach input end"
        };
        let kind = kind_of(ends.attached(), false);
        answer(self.leader_edit(kind, label, &ends.boxes(), move |m| m.free_end(id, end, at)))
    }

    /// The end of `ends` Reconnect to This Box takes (L14): the free one; with both free, the one
    /// nearer the box.
    fn free_end_toward(&self, ends: &Ends, box_id: &str) -> Option<End> {
        match (ends.out_free, ends.in_free) {
            (Some(_), None) => Some(End::Output),
            (None, Some(_)) => Some(End::Input),
            (None, None) => None,
            (Some(out), Some(into)) => {
                let centre = self
                    .with_chart(|c| {
                        c.items
                            .iter()
                            .find(|(id, _, _)| id == box_id)
                            .map(|(_, at, size)| (at.x + size.w / 2, at.y + size.h / 2))
                    })
                    .flatten()
                    .unwrap_or((0, 0));
                let far = |p: Place| {
                    let (dx, dy) = (i64::from(p.x - centre.0), i64::from(p.y - centre.1));
                    dx * dx + dy * dy
                };
                Some(if far(into) < far(out) {
                    End::Input
                } else {
                    End::Output
                })
            }
        }
    }

    /// `flowEditor.leader.reconnect {id, end, box, point?, x?, y?}`, and the box's right-click
    /// Reconnect to This Box (L14; `end` "" there: the free end, the nearer one when both are
    /// free). The same fit check as a drop (16 S80); refused with `at` (a drag) the end is left
    /// free there and the sentence answered, refused without it (a menu row) nothing changes.
    pub fn reconnect_leader_end(
        &mut self,
        id: &str,
        end: &str,
        box_id: &str,
        point: &str,
        at: Option<Place>,
    ) -> String {
        if flow::gate_leader_of(id).is_some() {
            return self.reconnect_gate_end(id, end, box_id, at);
        }
        let ends = match self.ends(id) {
            Ok(ends) => ends,
            Err(refusal) => return self.refuse(refusal.0),
        };
        let end = if end.is_empty() {
            match self.free_end_toward(&ends, box_id) {
                Some(end) => end,
                None => return self.refuse(NO_FREE_END.to_owned()),
            }
        } else {
            match end_named(end) {
                Some(end) => end,
                None => return self.refuse(no_end(end).0),
            }
        };
        let point = Some(point).filter(|p| !p.is_empty());
        let plan = match self.named(|m, n| plan_reconnect(m, n, &ends, &end, box_id, point)) {
            Some(Ok(plan)) => plan,
            Some(Err(refusal)) => return self.refuse(refusal.0),
            None => return self.refuse(NO_PROFILE.to_owned()),
        };
        let (kind, label) = match (&plan.fits, at) {
            (Ok(()), _) => (
                kind_of(ends.attached(), plan.attached_after),
                format!("Reconnect leader to {}", plan.to_name),
            ),
            (Err(_), Some(_)) => (
                kind_of(ends.attached(), false),
                "Move leader end".to_owned(),
            ),
            (Err(refusal), None) => return self.refuse(refusal.0.clone()),
        };
        let mut boxes = ends.boxes();
        boxes.push(box_id.to_owned());
        let point = point.map(str::to_owned);
        match self.leader_edit(kind, &label, &boxes, move |m| {
            m.attach_end(id, end, box_id, point.as_deref(), at)
        }) {
            Ok(Some(refusal)) => self.refuse(refusal.0),
            Ok(None) => String::new(),
            Err(refusal) => refusal.0,
        }
    }

    /// `flowEditor.leader.moveEnd {id, end, x, y}`: a free end moves; an attached end dragged to
    /// empty map is detached there.
    pub fn move_leader_end(&mut self, id: &str, end: &str, x: i32, y: i32) -> String {
        let Some(end) = end_named(end) else {
            return self.refuse(no_end(end).0);
        };
        if flow::gate_leader_of(id).is_some() {
            return self.move_gate_end(id, end, Place { x, y });
        }
        let ends = match self.ends(id) {
            Ok(ends) => ends,
            Err(refusal) => return self.refuse(refusal.0),
        };
        let output = is_output(&end);
        let on_point = if output {
            ends.from.is_some()
        } else {
            ends.to.is_some()
        };
        let label = match (on_point, output) {
            (false, _) => "Move leader end",
            (true, true) => "Detach output end",
            (true, false) => "Detach input end",
        };
        let kind = kind_of(ends.attached(), false);
        let at = Place { x, y };
        answer(self.leader_edit(kind, label, &ends.boxes(), move |m| m.free_end(id, end, at)))
    }

    /// The spine `index` of the leader `id`, checked.
    fn spine_of(&self, id: &str, index: i64) -> Result<(Ends, usize), Refusal> {
        let ends = self.ends(id)?;
        let at = usize::try_from(index)
            .ok()
            .filter(|i| *i < ends.look.spines.len())
            .ok_or_else(|| no_spine(index))?;
        Ok((ends, at))
    }

    /// The segment `segment` of the leader `id`, checked (a leader has one more than its
    /// spines).
    fn segment_of(ends: &Ends, segment: i64) -> Result<usize, Refusal> {
        usize::try_from(segment)
            .ok()
            .filter(|s| *s <= ends.look.spines.len())
            .ok_or_else(|| Refusal(format!("That leader has no segment {segment}.")))
    }

    /// `flowEditor.leader.spine.add {id, segment, shape, x, y}` (Add Straight Spine / Add Curved
    /// Spine): the segment splits at (x, y); both halves take `shape`.
    pub fn add_spine(&mut self, id: &str, segment: i64, shape: &str, x: i32, y: i32) -> String {
        let Some(shape) = shape_named(shape) else {
            return self.refuse(format!("A spine is straight or curved, not {shape}."));
        };
        let ends = match self.ends(id) {
            Ok(ends) => ends,
            Err(refusal) => return self.refuse(refusal.0),
        };
        let segment = match Self::segment_of(&ends, segment) {
            Ok(segment) => segment,
            Err(refusal) => return self.refuse(refusal.0),
        };
        let at = Place { x, y };
        if flow::gate_leader_of(id).is_some() {
            return answer(self.spine_edit(id, "Add spine", move |look| {
                look.add_spine(segment, at, shape)
                    .map(|_| ())
                    .ok_or_else(|| format!("That leader has no segment {segment}."))
            }));
        }
        answer(
            self.leader_edit(StepKind::Move, "Add spine", &ends.boxes(), move |m| {
                m.add_spine(id, segment, at, shape)
            })
            .map(|_| ()),
        )
    }

    /// `flowEditor.leader.spine.move {id, index, x, y}`.
    pub fn move_spine(&mut self, id: &str, index: i64, x: i32, y: i32) -> String {
        let (ends, index) = match self.spine_of(id, index) {
            Ok(found) => found,
            Err(refusal) => return self.refuse(refusal.0),
        };
        let at = Place { x, y };
        if flow::gate_leader_of(id).is_some() {
            return answer(self.spine_edit(id, "Move spine", move |look| {
                let spine = look
                    .spines
                    .get_mut(index)
                    .ok_or_else(|| format!("That leader has no spine {index}."))?;
                (spine.x, spine.y) = (at.x, at.y);
                Ok(())
            }));
        }
        answer(
            self.leader_edit(StepKind::Move, "Move spine", &ends.boxes(), move |m| {
                m.move_spine(id, index, at)
            }),
        )
    }

    /// `flowEditor.leader.spine.delete {id, index}` (Delete Spine).
    pub fn delete_spine(&mut self, id: &str, index: i64) -> String {
        let (ends, index) = match self.spine_of(id, index) {
            Ok(found) => found,
            Err(refusal) => return self.refuse(refusal.0),
        };
        let result = if flow::gate_leader_of(id).is_some() {
            self.spine_edit(id, "Delete spine", move |look| {
                look.spines.remove(index);
                Ok(())
            })
        } else {
            self.leader_edit(StepKind::Move, "Delete spine", &ends.boxes(), move |m| {
                m.delete_spine(id, index)
            })
        };
        if result.is_ok() {
            // The selected spine goes with it; one after it is one earlier now.
            self.selection.spine = match self.selection.spine.take() {
                Some((leader, at)) if leader == id && at == index => None,
                Some((leader, at)) if leader == id && at > index => Some((leader, at - 1)),
                kept => kept,
            };
        }
        answer(result)
    }

    /// `flowEditor.leader.spine.clear {ids?}` (Clear All Spines).
    pub fn clear_spines(&mut self, ids: &str) -> String {
        let ids = match self.named_leaders(ids) {
            Ok(ids) => ids,
            Err(refusal) => return self.refuse(refusal.0),
        };
        let (gates, plain) = Self::split_gate_ids(&ids);
        let result = self.clear_gate_spines(plain, &gates);
        if result.is_ok() {
            self.selection
                .spine
                .take_if(|(leader, _)| ids.contains(leader));
        }
        answer(result)
    }

    /// The end boxes of these leaders.
    pub(super) fn boxes_of(&self, ids: &[String]) -> Vec<String> {
        ids.iter()
            .filter_map(|id| self.ends(id).ok())
            .flat_map(|ends| ends.boxes())
            .collect()
    }

    /// One look change on these leaders, as the Move step `label`.
    fn look_step(&mut self, ids: Vec<String>, label: &str, change: LookChange) -> String {
        let (gates, plain) = Self::split_gate_ids(&ids);
        answer(self.look_edit(plain, &gates, label, &change))
    }

    /// `flowEditor.leader.segment {id, segment, shape}` (This Segment › and All Segments ›):
    /// `segment` -1 is every segment.
    pub fn set_leader_shape(&mut self, id: &str, segment: i64, shape: &str) -> String {
        let Some(shape) = shape_named(shape) else {
            return self.refuse(format!(
                "A segment is right-angle, straight or curved, not {shape}."
            ));
        };
        let ends = match self.ends(id) {
            Ok(ends) => ends,
            Err(refusal) => return self.refuse(refusal.0),
        };
        let segment = if segment < 0 {
            None
        } else {
            match Self::segment_of(&ends, segment) {
                Ok(segment) => Some(segment),
                Err(refusal) => return self.refuse(refusal.0),
            }
        };
        let change = LookChange {
            shape: Some((segment, shape)),
            ..no_change()
        };
        self.look_step(vec![id.to_owned()], "Leader shape", change)
    }

    /// `flowEditor.leader.style {ids?, weight?, color?, outline?, head_start?, head_end?}`
    /// (Leader Color…, Weight ›, Outline ›, Arrowheads ›): `style` is JSON with the parts that
    /// change.
    pub fn set_leader_style(&mut self, ids: &str, style: &str) -> String {
        let ids = match self.named_leaders(ids) {
            Ok(ids) => ids,
            Err(refusal) => return self.refuse(refusal.0),
        };
        let style: Value = serde_json::from_str(style).unwrap_or(Value::Null);
        let mut change = no_change();
        let mut labels = Vec::new();
        if let Some(weight) = style.get("weight") {
            let Some(weight) = weight
                .as_u64()
                .and_then(|w| u8::try_from(w).ok())
                .filter(|w| WEIGHTS.contains(w))
            else {
                return self.refuse(format!("Weight is one of {}.", weights_text()));
            };
            change.weight = Some(weight);
            labels.push("Leader weight");
        }
        if let Some(color) = style.get("color") {
            let Some(color) = color.as_str().filter(|c| color_ok(c)) else {
                return self.refuse("Color is \"\" (the theme's colour) or #rrggbb.".to_owned());
            };
            change.color = Some(color.to_owned());
            labels.push("Leader color");
        }
        if let Some(outline) = style.get("outline") {
            let Some(outline) = outline.as_str().and_then(outline_named) else {
                return self.refuse("Outline is solid, dashed or dotted.".to_owned());
            };
            change.outline = Some(outline);
            labels.push("Leader outline");
        }
        for key in ["head_start", "head_end"] {
            let Some(head) = style.get(key) else {
                continue;
            };
            let Some(head) = head.as_str().and_then(head_named) else {
                return self.refuse("An arrowhead is none, solid or hollow.".to_owned());
            };
            if key == "head_start" {
                change.head_start = Some(head);
            } else {
                change.head_end = Some(head);
            }
            if !labels.contains(&"Arrowheads") {
                labels.push("Arrowheads");
            }
        }
        let label = match labels.as_slice() {
            [] => {
                return self.refuse(
                    "Name what changes: weight, color, outline, head_start or head_end.".to_owned(),
                )
            }
            [one] => (*one).to_owned(),
            _ => "Leader style".to_owned(),
        };
        self.look_step(ids, &label, change)
    }

    /// `flowEditor.leader.swapHeads {ids?}` (Arrowheads › Swap Heads).
    pub fn swap_leader_heads(&mut self, ids: &str) -> String {
        let ids = match self.named_leaders(ids) {
            Ok(ids) => ids,
            Err(refusal) => return self.refuse(refusal.0),
        };
        let change = LookChange {
            swap_heads: true,
            ..no_change()
        };
        self.look_step(ids, "Swap heads", change)
    }

    /// `flowEditor.leader.delete {ids?}` (Delete Leader; 16 S8): an attached leader is
    /// disconnected, both boxes staying; a loose one is removed.
    pub fn delete_leaders(&mut self, ids: &str) -> String {
        let ids = match self.named_leaders(ids) {
            Ok(ids) => ids,
            Err(refusal) => return self.refuse(refusal.0),
        };
        let any_attached = ids
            .iter()
            .filter_map(|id| self.ends(id).ok())
            .any(|ends| ends.attached());
        let label = match ids.len() {
            1 => "Delete leader".to_owned(),
            n => format!("Delete {n} leaders"),
        };
        // A gate leader goes to Gone (35 a): its step is Wiring too.
        let (gates, plain) = Self::split_gate_ids(&ids);
        let result = if gates.is_empty() {
            self.edit(kind_of(any_attached, false), &label, move |m| {
                let refs: Vec<&str> = plain.iter().map(String::as_str).collect();
                m.delete_leaders(&refs)
            })
        } else {
            self.delete_mixed(plain, gates, &label)
        };
        if result.is_ok() {
            self.selection.leaders.retain(|id| !ids.contains(id));
            self.selection
                .spine
                .take_if(|(leader, _)| ids.contains(leader));
        }
        answer(result)
    }

    /// `flowEditor.select.leader {id, spine?}` (L15: a click selects it): the leader alone, and
    /// its spine `spine` (-1 for none).
    pub fn select_leader(&mut self, id: &str, spine: i64) -> String {
        // A faint leader is selected by its id too (user 26 a); Select All skips it.
        let spines = self.with_chart(|c| drawn_spines(&c.json, id)).flatten();
        let Some(spines) = spines else {
            return self.refuse(no_leader(id).0);
        };
        let spine = if spine < 0 {
            None
        } else {
            match usize::try_from(spine).ok().filter(|s| *s < spines) {
                Some(at) => Some((id.to_owned(), at)),
                None => return self.refuse(no_spine(spine).0),
            }
        };
        self.selection = super::Selection {
            leaders: vec![id.to_owned()],
            spine,
            ..super::Selection::default()
        };
        String::new()
    }

    /// `flowEditor.leader.copyFormat {id?}` (Copy Format, Ctrl+Alt+C; L13): the leader's weight,
    /// colour, outline, arrowheads and first shape are held for Paste Format; its spines are not.
    pub fn copy_leader_format(&mut self, id: &str) -> String {
        let id = if id.is_empty() {
            match self.selection.leaders.first() {
                Some(id) => id.clone(),
                None => return self.refuse(SELECT_FIRST.to_owned()),
            }
        } else {
            id.to_owned()
        };
        let ends = match self.ends(&id) {
            Ok(ends) => ends,
            Err(refusal) => return self.refuse(refusal.0),
        };
        let mut held = ends.look;
        held.spines.clear();
        self.held_format = Some(held);
        self.refusal.clear();
        String::new()
    }

    /// Paste Format is offered (`leader_format_held`).
    pub fn leader_format_held(&self) -> bool {
        self.held_format.is_some()
    }

    /// `flowEditor.leader.pasteFormat {ids?}` (Paste Format, Ctrl+Alt+V): the held format on
    /// these leaders, its shape on every segment; their spines stay.
    pub fn paste_leader_format(&mut self, ids: &str) -> String {
        let Some(held) = self.held_format.clone() else {
            return self.refuse(COPY_FIRST.to_owned());
        };
        let ids = match self.named_leaders(ids) {
            Ok(ids) => ids,
            Err(refusal) => return self.refuse(refusal.0),
        };
        let change = LookChange {
            weight: Some(held.weight),
            color: Some(held.color),
            outline: Some(held.outline),
            head_start: Some(held.head_start),
            head_end: Some(held.head_end),
            swap_heads: false,
            // The first segment's shape only: the spines and their shapes stay (L13).
            shape: Some((Some(0), held.first)),
        };
        self.look_step(ids, "Paste format", change)
    }

    /// The selection keeps only drawn leaders, and a spine its leader still has.
    pub(super) fn keep_drawn_leaders(&mut self) {
        let drawn = self.with_chart(|c| {
            let ids = leader_ids(&c.json);
            let spine = self
                .selection
                .spine
                .as_ref()
                .and_then(|(id, at)| Some((drawn_spines(&c.json, id)?, *at)));
            (ids, spine)
        });
        let Some((ids, spine)) = drawn else {
            return;
        };
        self.selection.leaders.retain(|id| ids.contains(id));
        let keeps_spine = spine.is_some_and(|(count, at)| at < count)
            && self
                .selection
                .spine
                .as_ref()
                .is_some_and(|(id, _)| self.selection.leaders.contains(id));
        if !keeps_spine {
            self.selection.spine = None;
        }
    }
}
