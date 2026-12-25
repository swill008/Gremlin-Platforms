// SPDX-License-Identifier: GPL-3.0-only

//! Gate leaders in the Binding Flow Editor (gates design pass: LG1 34-44 a, 35 a, 36 a, 37 a;
//! 16 S68, S70, S77, S82, S367, S368): the leader from a control into its Mode gate
//! (`<start>/into-mode`) and from its Mode gate into its Claim gate (`<start>/into-claim`) is a
//! leader like any other: the chart lists it, its ends detach and rejoin, it is deleted and drawn
//! again, and its look and spines change. The data and the model calls are the core's
//! (`flow::gate_leader`, `profile_model/gate_leader_edit.rs`); this file names the steps and their
//! words, and `leaders.rs` routes every call whose id `flow::gate_leader_of` accepts here.
//!
//! A gate leader whose ends are not both on their points is cut: the Run follows nothing from it
//! (`FlowGraph::gate_cut`). The gates themselves stay drawn from the profile and can't be deleted.

use std::collections::{HashMap, HashSet};

use gremlin_core::flow::{self, End, FlowGraph, Gate, GateCut, LeaderLook, LookChange, Place};
use gremlin_core::profile_model::{ProfileModel, Refusal, StepKind};
use gremlin_core::profile_xml::Profile;
use serde_json::{json, Value};

use super::chart::starts_by_id;
use super::leaders::{look_json, Ends, ALREADY_FREE, DETACH_OFF, NO_FREE_END};
use super::{answer, FlowEditor, NO_PROFILE};

/// 37 a: a path is not drawn past its gates.
pub const PAST_GATES: &str = "A path goes through its Mode and Claim gates.";
pub const INTO_MODE: &str = "A control's leader goes into its own Mode gate.";
pub const INTO_CLAIM: &str = "A Mode gate's leader goes into its own Claim gate.";
pub const HAS_LEADER: &str = "That gate already has its leader.";
pub const NO_CLAIM: &str = "This path has no Claim gate.";

/// The sentence a leader into `gate` gives when something else is drawn into it.
fn own_sentence(gate: Gate) -> &'static str {
    match gate {
        Gate::Mode => INTO_MODE,
        Gate::Claim => INTO_CLAIM,
    }
}

/// The point a gate's output end leaves by: a gate has one, "out" (contract 2.1).
const OUT: &str = "out";

/// Where the output end of the leader into `gate` of `start` is: the control, or the Mode gate.
fn out_box(start: &str, gate: Gate) -> String {
    match gate {
        Gate::Mode => start.to_owned(),
        Gate::Claim => flow::gate_id(start, Gate::Mode),
    }
}

// ---- a gate leader as the profile has it -----------------------------------------------------

/// The ends of the gate leader `id` (`ends_of`'s gate branch); None when the id isn't one, the
/// binding is not there, the leader is gone (35 a), or it leads into a Claim gate the path
/// doesn't have (40 a).
pub(super) fn ends_of(m: &ProfileModel, id: &str) -> Option<Ends> {
    let (start, gate) = flow::gate_leader_of(id)?;
    let leaders = m.gate_leaders(start)?;
    if gate == Gate::Claim && !FlowGraph::of(m.document()).has_claim_gate(start) {
        return None;
    }
    let leader = leaders.get(gate);
    let (out_free, in_free) = match &leader.cut {
        Some(GateCut::Gone) => return None,
        None => (None, None),
        Some(GateCut::Output(at)) => (Some(*at), None),
        Some(GateCut::Input(at)) => (None, Some(*at)),
        Some(GateCut::Both { out, into }) => (Some(*out), Some(*into)),
    };
    Some(Ends {
        from: out_free
            .is_none()
            .then(|| (out_box(start, gate), OUT.to_owned())),
        to: in_free.is_none().then(|| flow::gate_id(start, gate)),
        out_free,
        in_free,
        look: leader.look.clone(),
    })
}

/// The word `cut` has in the chart (`leaders[].cut`).
fn cut_word(cut: &GateCut) -> Option<&'static str> {
    match cut {
        GateCut::Output(_) => Some("output"),
        GateCut::Input(_) => Some("input"),
        GateCut::Both { .. } => Some("both"),
        GateCut::Gone => None,
    }
}

/// The chart's gate leaders (contract 2.5): one per drawn binding and gate, a gone one not listed
/// and `into-claim` not while the path has no Claim gate. A leader into a gate the chart doesn't
/// draw on its own (joined into a central box) is the central box's row, not a leader here.
pub(super) fn chart_gate_leaders(
    graph: &FlowGraph,
    doc: &Profile,
    drawn: &HashSet<String>,
) -> Vec<Value> {
    let by_id = starts_by_id(doc);
    let mut out = Vec::new();
    for start in graph.starts().iter().filter(|s| drawn.contains(&s.start)) {
        let Some((_, binding)) = by_id.get(start.start.as_str()) else {
            continue;
        };
        for gate in Gate::ALL {
            if gate == Gate::Claim && !graph.has_claim_gate(&start.start) {
                continue;
            }
            let leader = binding.gate_leaders.get(gate);
            let (out_free, in_free) = match &leader.cut {
                Some(GateCut::Gone) => continue,
                None => (None, None),
                Some(GateCut::Output(at)) => (Some(*at), None),
                Some(GateCut::Input(at)) => (None, Some(*at)),
                Some(GateCut::Both { out, into }) => (Some(*out), Some(*into)),
            };
            let from_box = out_box(&start.start, gate);
            let to_box = flow::gate_id(&start.start, gate);
            if !drawn.contains(&from_box) || !drawn.contains(&to_box) {
                continue;
            }
            let at = |p: Place| json!({"x": p.x, "y": p.y});
            let from = match out_free {
                Some(p) => at(p),
                None => json!({"box": from_box, "point": OUT}),
            };
            let to = match in_free {
                Some(p) => at(p),
                None => json!({"box": to_box}),
            };
            let mut entry = json!({
                "id": flow::gate_leader_id(&start.start, gate),
                "gate": gate.name(),
                "start": start.start,
                "from": from,
                "to": to,
                "loose": leader.cut.is_some(),
                "cut": leader.cut.as_ref().and_then(cut_word),
                "order": null,
                "loop_back": false,
            });
            look_json(&leader.look, &mut entry);
            out.push(entry);
        }
    }
    out
}

/// Every leader gets `elbow_x` (contract 2.5): the x of a right-angle leader's first elbow when
/// it leaves a central box at its right trunk, null (the middle) otherwise or when spines are
/// there. An ordinary connection leaves the path's last gate: it takes the trunk of that gate's
/// central box when the last gate is one.
pub(super) fn put_elbows(leaders: &mut [Value], bindings: &[Value], central: &Value) {
    let rank = |kind: &str| match kind {
        "mode" => 0,
        "claim" => 1,
        _ => 2,
    };
    let mut trunks: HashMap<&str, i64> = HashMap::new();
    for binding in bindings {
        let (Some(start), Some(through)) =
            (binding["start"].as_str(), binding["through"].as_array())
        else {
            continue;
        };
        let Some(last) = through.last() else {
            continue;
        };
        let after = ["mode", "claim", "pause"].into_iter().any(|own| {
            binding["gate_places"].get(own).is_some()
                && rank(own) > rank(last["kind"].as_str().unwrap_or_default())
        });
        let trunk = last["gate"]
            .as_u64()
            .and_then(|i| usize::try_from(i).ok())
            .and_then(|i| central[i]["trunk"]["right"].as_i64());
        if let (false, Some(x)) = (after, trunk) {
            trunks.insert(start, x);
        }
    }
    for leader in leaders {
        let straight = leader["first"] == "right-angle"
            && leader["spines"].as_array().is_none_or(Vec::is_empty);
        let from = leader["from"]["box"].as_str().unwrap_or_default();
        let ordinary = leader.get("gate").is_none();
        let x = (straight && ordinary).then(|| trunks.get(from)).flatten();
        leader["elbow_x"] = x.map_or(Value::Null, |x| json!(x));
    }
}

/// Whether the gates draw as the one folded chip (39 a): both gates of the path at home (no
/// saved place), unsized, not joined into a central box, and both gate leaders whole with the
/// default look.
pub(super) fn gates_fold(
    entry: &Value,
    leaders: &flow::GateLeaders,
    saved: &HashMap<String, Place>,
    sizes: &HashMap<String, flow::SavedSize>,
) -> bool {
    let Some(start) = entry["start"].as_str() else {
        return false;
    };
    let drawn = entry["gate_places"].as_object();
    Gate::ALL.into_iter().all(|gate| {
        let id = flow::gate_id(start, gate);
        let leader = leaders.get(gate);
        drawn.is_some_and(|d| d.contains_key(gate.name()))
            && !saved.contains_key(&id)
            && sizes.get(&id).is_none_or(flow::SavedSize::is_auto)
            && leader.cut.is_none()
            && leader.look == LeaderLook::default()
    })
}

// ---- the calls on a gate leader (contract 2.6) -----------------------------------------------

/// What `flowEditor.leader.draw` does with its arguments.
pub(super) enum Drawn {
    /// A gate leader's draw or a refusal: the answer.
    Done(String),
    /// An ordinary draw, its arguments possibly moved off a gate onto the control.
    Go(Value),
}

impl FlowEditor {
    /// The gate's start and the gate when `id` is a gate's id (`<start>/mode`, `<start>/claim`).
    fn gate_item(id: &str) -> Option<(&str, Gate)> {
        match flow::item_of(id) {
            flow::Item::Gate { start, gate } => Some((start, gate)),
            _ => None,
        }
    }

    /// 36 a, 37 a: a draw that ends at a gate is that gate's own leader; one that leaves the
    /// last gate is the path's ordinary connection from its control; one that would skip a gate
    /// is refused.
    pub(super) fn gate_draw(&mut self, mut args: Value) -> Drawn {
        let text = |args: &Value, key: &str| {
            args[key]
                .as_str()
                .filter(|s| !s.is_empty())
                .map(str::to_owned)
        };
        let from = text(&args, "from_box");
        let to = text(&args, "to_box");
        if let Some((start, gate)) = to.as_deref().and_then(Self::gate_item) {
            let (start, wanted) = (start.to_owned(), out_box(start, gate));
            return match from.as_deref() {
                Some(f) if f == wanted => Drawn::Done(self.draw_gate_leader(&start, gate)),
                Some(f) if gate == Gate::Claim && f == start => {
                    Drawn::Done(self.refuse(PAST_GATES.to_owned()))
                }
                _ => Drawn::Done(self.refuse(own_sentence(gate).to_owned())),
            };
        }
        let Some(from) = from else {
            return Drawn::Go(args);
        };
        let gate_from = Self::gate_item(&from).map(|(s, g)| (s.to_owned(), g));
        let facts = self.read(|m| {
            let graph = FlowGraph::of(m.document());
            let start = gate_from
                .as_ref()
                .map_or(from.as_str(), |(s, _)| s.as_str());
            let is_start = graph.starts().iter().any(|s| s.start == start);
            (is_start, graph.has_claim_gate(start))
        });
        let Some((is_start, has_claim)) = facts else {
            return Drawn::Done(self.refuse(NO_PROFILE.to_owned()));
        };
        match gate_from {
            // The last gate's out point (the Claim gate, or the Mode gate while the path has no
            // Claim gate): an ordinary connection from the control.
            Some((start, gate)) => {
                if gate == Gate::Claim && !has_claim {
                    return Drawn::Done(self.refuse(NO_CLAIM.to_owned()));
                }
                if gate == Gate::Mode && has_claim {
                    return Drawn::Done(self.refuse(PAST_GATES.to_owned()));
                }
                args["from_box"] = json!(start);
                Drawn::Go(args)
            }
            // The control straight to a box: skipping its gates (37 a).
            None if is_start && to.is_some() => Drawn::Done(self.refuse(PAST_GATES.to_owned())),
            None => Drawn::Go(args),
        }
    }

    /// Draws the gate leader of `gate` again (it must be gone, 35 a).
    fn draw_gate_leader(&mut self, start: &str, gate: Gate) -> String {
        let gone = self.read(|m| {
            let leaders = m.gate_leaders(start)?;
            let claim = gate != Gate::Claim || FlowGraph::of(m.document()).has_claim_gate(start);
            Some((claim, matches!(leaders.get(gate).cut, Some(GateCut::Gone))))
        });
        let label = match gone {
            Some(Some((false, _))) => return self.refuse(NO_CLAIM.to_owned()),
            Some(Some((true, false))) => return self.refuse(HAS_LEADER.to_owned()),
            Some(Some((true, true))) => self
                .named(|_, n| {
                    format!(
                        "Draw leader {} → {}",
                        n.name(&out_box(start, gate)),
                        n.name(&flow::gate_id(start, gate))
                    )
                })
                .unwrap_or_default(),
            Some(None) => return self.refuse(format!("No box is named {start}.")),
            None => return self.refuse(NO_PROFILE.to_owned()),
        };
        answer(self.edit(StepKind::Wiring, &label, |m| {
            m.draw_gate_leader(start, gate)
        }))
    }

    /// Where a detached end of a gate leader lands when its gate is joined into a central box (it
    /// has no item of its own): `DETACH_OFF` units off that path's row point of the central box.
    fn central_off_point(&self, gate_box: &str, output: bool) -> Option<Place> {
        let flow::Item::Gate { start, gate } = flow::item_of(gate_box) else {
            return None;
        };
        let point = if output { "right" } else { "left" };
        self.with_chart(|chart| {
            let boxes = chart.json["central"].as_array()?;
            let row = boxes
                .iter()
                .filter(|c| c["kind"] == gate.name())
                .flat_map(|c| c["rows"].as_array().into_iter().flatten())
                .find(|row| row["start"] == start)?;
            let at = &row[point];
            let x = i32::try_from(at["x"].as_i64()?).ok()?;
            let y = i32::try_from(at["y"].as_i64()?).ok()?;
            Some(Place {
                x: if output {
                    x + DETACH_OFF
                } else {
                    x - DETACH_OFF
                },
                y,
            })
        })
        .flatten()
    }

    /// `flowEditor.leader.detach {id, end}` on a gate leader: the end lands `DETACH_OFF` units
    /// off its point (a Wiring step).
    pub(super) fn detach_gate_end(&mut self, id: &str, end: End) -> String {
        let Some((start, gate)) = flow::gate_leader_of(id) else {
            return self.refuse(format!("No leader is named {id}."));
        };
        let ends = match self.gate_ends(id) {
            Ok(ends) => ends,
            Err(refusal) => return self.refuse(refusal.0),
        };
        let output = matches!(end, End::Output);
        let on = if output {
            ends.from.as_ref().map(|(b, _)| b.clone())
        } else {
            ends.to.clone()
        };
        let Some(on) = on else {
            return self.refuse(ALREADY_FREE.to_owned());
        };
        let Some(at) = self
            .off_point(&on, output)
            .or_else(|| self.central_off_point(&on, output))
        else {
            return self.refuse(format!("No box is named {on}."));
        };
        self.gate_step(
            StepKind::Wiring,
            &detach_label(output),
            start,
            gate,
            end,
            At::Detach(at),
        )
    }

    /// `flowEditor.leader.moveEnd {id, end, x, y}` on a gate leader: a free end moves (a Move
    /// step); an attached end dragged to empty map is detached there (Wiring).
    pub(super) fn move_gate_end(&mut self, id: &str, end: End, at: Place) -> String {
        let Some((start, gate)) = flow::gate_leader_of(id) else {
            return self.refuse(format!("No leader is named {id}."));
        };
        let ends = match self.gate_ends(id) {
            Ok(ends) => ends,
            Err(refusal) => return self.refuse(refusal.0),
        };
        let output = matches!(end, End::Output);
        let attached = if output {
            ends.from.is_some()
        } else {
            ends.to.is_some()
        };
        if attached {
            self.gate_step(
                StepKind::Wiring,
                &detach_label(output),
                start,
                gate,
                end,
                At::Detach(at),
            )
        } else {
            self.gate_step(
                StepKind::Move,
                "Move leader end",
                start,
                gate,
                end,
                At::Move(at),
            )
        }
    }

    /// `flowEditor.leader.reconnect {id, end, box, point?, x?, y?}` on a gate leader: `box` must
    /// be the end's own spot; else the refusal, and with `at` (a drag) the end is left free there.
    pub(super) fn reconnect_gate_end(
        &mut self,
        id: &str,
        end: &str,
        box_id: &str,
        at: Option<Place>,
    ) -> String {
        let Some((start, gate)) = flow::gate_leader_of(id) else {
            return self.refuse(format!("No leader is named {id}."));
        };
        let ends = match self.gate_ends(id) {
            Ok(ends) => ends,
            Err(refusal) => return self.refuse(refusal.0),
        };
        let (own_out, own_in) = (out_box(start, gate), flow::gate_id(start, gate));
        // "" is the free end (Reconnect to This Box): the one this box is the spot of.
        let end = match end {
            "output" => End::Output,
            "input" => End::Input,
            "" if box_id == own_out && ends.out_free.is_some() => End::Output,
            "" if box_id == own_in && ends.in_free.is_some() => End::Input,
            "" => return self.refuse(NO_FREE_END.to_owned()),
            other => return self.refuse(format!("A leader has no end {other}: output or input.")),
        };
        let spot = if matches!(end, End::Output) {
            &own_out
        } else {
            &own_in
        };
        if box_id != spot {
            // Not its own spot: refused; a drag leaves the end free where it was let go.
            let sentence = own_sentence(gate).to_owned();
            if let Some(at) = at {
                let attached = if matches!(end, End::Output) {
                    ends.from.is_some()
                } else {
                    ends.to.is_some()
                };
                let (kind, label, how) = if attached {
                    let output = matches!(end, End::Output);
                    (StepKind::Wiring, detach_label(output), At::Detach(at))
                } else {
                    (StepKind::Move, "Move leader end".to_owned(), At::Move(at))
                };
                let step = self.gate_step(kind, &label, start, gate, end, how);
                return if step.is_empty() {
                    self.refuse(sentence)
                } else {
                    step
                };
            }
            return self.refuse(sentence);
        }
        let free = if matches!(end, End::Output) {
            ends.out_free.is_some()
        } else {
            ends.in_free.is_some()
        };
        if !free {
            // Already on its point: nothing to do.
            return String::new();
        }
        let label = match gate {
            Gate::Mode => "Reconnect leader to Mode gate",
            Gate::Claim => "Reconnect leader to Claim gate",
        };
        self.gate_step(StepKind::Wiring, label, start, gate, end, At::Rejoin)
    }

    /// One model call on the gate leader `gate` of `start`, as one named step.
    fn gate_step(
        &mut self,
        kind: StepKind,
        label: &str,
        start: &str,
        gate: Gate,
        end: End,
        how: At,
    ) -> String {
        answer(self.edit(kind, label, move |m| match how {
            At::Detach(at) => m.detach_gate_end(start, gate, end, at),
            At::Move(at) => m.move_gate_end(start, gate, end, at),
            At::Rejoin => m.rejoin_gate_end(start, gate, end),
        }))
    }

    /// The ends of the gate leader `id` as the profile has them.
    fn gate_ends(&self, id: &str) -> Result<Ends, Refusal> {
        self.read(|m| ends_of(m, id))
            .ok_or_else(|| Refusal(NO_PROFILE.to_owned()))?
            .ok_or_else(|| Refusal(format!("No leader is named {id}.")))
    }

    /// The gate leaders among `ids`, each as (start, gate); the rest stay in `plain`.
    pub(super) fn split_gate_ids(ids: &[String]) -> (Vec<(String, Gate)>, Vec<String>) {
        let mut gates = Vec::new();
        let mut plain = Vec::new();
        for id in ids {
            match flow::gate_leader_of(id) {
                Some((start, gate)) => gates.push((start.to_owned(), gate)),
                None => plain.push(id.clone()),
            }
        }
        (gates, plain)
    }

    /// The looks of the gate leaders `gates` after `change` (on copies, 2.3: the look is
    /// replaced whole); the refusal's words when a value is not one a leader can have.
    pub(super) fn gate_looks(
        &self,
        gates: &[(String, Gate)],
        mut change: impl FnMut(&mut LeaderLook) -> Result<(), String>,
    ) -> Result<Vec<(String, Gate, LeaderLook)>, Refusal> {
        let mut out = Vec::new();
        for (start, gate) in gates {
            let id = flow::gate_leader_id(start, *gate);
            let mut look = self.gate_ends(&id)?.look;
            change(&mut look).map_err(Refusal)?;
            out.push((start.clone(), *gate, look));
        }
        Ok(out)
    }

    /// `change` on these gate leaders' looks, apart from `plain` ordinary ones, as one Move step.
    pub(super) fn look_edit(
        &mut self,
        plain: Vec<String>,
        gates: &[(String, Gate)],
        label: &str,
        change: &LookChange,
    ) -> Result<(), Refusal> {
        let looks = self.gate_looks(gates, |look| change.apply(look))?;
        let boxes = self.boxes_of(&plain);
        let change = change.clone();
        self.leader_edit(StepKind::Move, label, &boxes, move |m| {
            if !plain.is_empty() {
                let refs: Vec<&str> = plain.iter().map(String::as_str).collect();
                m.set_look(&refs, &change)?;
            }
            for (start, gate, look) in looks {
                m.set_gate_look(&start, gate, look)?;
            }
            Ok(())
        })
    }

    /// Clear All Spines on these leaders: the gate ones' looks without spines, as one step.
    pub(super) fn clear_gate_spines(
        &mut self,
        plain: Vec<String>,
        gates: &[(String, Gate)],
    ) -> Result<(), Refusal> {
        let looks = self.gate_looks(gates, |look| {
            look.spines.clear();
            Ok(())
        })?;
        let boxes = self.boxes_of(&plain);
        self.leader_edit(StepKind::Move, "Clear all spines", &boxes, move |m| {
            if !plain.is_empty() {
                let refs: Vec<&str> = plain.iter().map(String::as_str).collect();
                m.clear_spines(&refs)?;
            }
            for (start, gate, look) in looks {
                m.set_gate_look(&start, gate, look)?;
            }
            Ok(())
        })
    }

    /// One spine edit on the gate leader `id` (a Move step named `label`): `edit` changes a copy
    /// of its look.
    pub(super) fn spine_edit(
        &mut self,
        id: &str,
        label: &str,
        edit: impl FnOnce(&mut LeaderLook) -> Result<(), String>,
    ) -> Result<(), Refusal> {
        let Some((start, gate)) = flow::gate_leader_of(id) else {
            return Err(Refusal(format!("No leader is named {id}.")));
        };
        let mut look = self.gate_ends(id)?.look;
        edit(&mut look).map_err(Refusal)?;
        self.edit(StepKind::Move, label, |m| {
            m.set_gate_look(start, gate, look)
        })
    }

    /// `flowEditor.leader.delete` on a mixed list: gate leaders go to `Gone` (35 a), the others
    /// are deleted as before, all one Wiring step.
    pub(super) fn delete_mixed(
        &mut self,
        plain: Vec<String>,
        gates: Vec<(String, Gate)>,
        label: &str,
    ) -> Result<(), Refusal> {
        self.edit(StepKind::Wiring, label, move |m| {
            if !plain.is_empty() {
                let refs: Vec<&str> = plain.iter().map(String::as_str).collect();
                m.delete_leaders(&refs)?;
            }
            for (start, gate) in &gates {
                m.delete_gate_leader(start, *gate)?;
            }
            Ok(())
        })
    }
}

/// What a gate step does to the end.
#[derive(Clone, Copy)]
enum At {
    Detach(Place),
    Move(Place),
    Rejoin,
}

fn detach_label(output: bool) -> String {
    if output {
        "Detach output end".to_owned()
    } else {
        "Detach input end".to_owned()
    }
}
