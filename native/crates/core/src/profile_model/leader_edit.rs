// SPDX-License-Identifier: GPL-3.0-only

//! The model's edits of leaders (to-do 272, 16 S1, S2, S8, S68, S77-S80, S93): drawing one,
//! attaching, detaching and moving its ends, its look and spines, and deleting it. A leader with
//! both ends on points is a connection ([`connect`](ProfileModel::connect)'s rules, the same fit
//! check, 16 S80); a leader with a free end is loose, layout only (L6): the graph, the Run and
//! `bindings.*` never see it. What adds or removes a `<connect>` refuses while the profile is
//! running (04 S49); a look, a spine or a loose-only change works then, as a place does.

use super::refusal::Refusal;
use super::ProfileModel;
use crate::action_registry;
use crate::flow::{
    self, ConnectionId, End, InEnd, LeaderLook, LookChange, LooseLeader, OutEnd, Place, Shape,
};

/// A leader drawn: its id, and the fit check's refusal when its let-go end was left free.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Drawn {
    pub id: ConnectionId,
    pub refused: Option<Refusal>,
}

/// "No leader is named c9."
pub fn no_leader(id: &str) -> Refusal {
    Refusal(format!("No leader is named {id}."))
}

/// "That leader has no spine 3."
pub fn no_spine(index: usize) -> Refusal {
    Refusal(format!("That leader has no spine {index}."))
}

/// "That leader has no segment 3."
pub fn no_segment(segment: usize) -> Refusal {
    Refusal(format!("That leader has no segment {segment}."))
}

/// An end box sends to a device and has nothing to leave from (answer 87 a).
pub const NO_OUTPUT: &str = "End boxes have no output point.";
/// A leader drawn with no end on a box.
pub const NO_BOX_END: &str = "A leader needs an end on a box.";

/// "Not connected: no point of Double Tap fits Map to vJoy."
fn no_point_fits(from: &str, to: &str) -> Refusal {
    Refusal(format!("Not connected: no point of {from} fits {to}."))
}

impl ProfileModel {
    /// The leaders with a free end, in the order drawn.
    pub fn loose_leaders(&self) -> &[LooseLeader] {
        &self.doc.leaders
    }

    /// The look of leader `id`, attached or loose.
    pub fn look_of(&self, id: &str) -> Option<LeaderLook> {
        if let Some(leader) = self.doc.leaders.iter().find(|l| l.id == id) {
            return Some(leader.look.clone());
        }
        self.connection_of(id).map(|c| c.look)
    }

    /// The first point of `from` whose connection to `to` the fit check takes
    /// ([`check_connection`](Self::check_connection)); None when none does.
    pub fn fitting_point(&self, from: &str, to: &str) -> Option<String> {
        self.points_of(from)
            .into_iter()
            .map(|(point, _)| point)
            .find(|point| self.check_connection(from, point, to).is_ok())
    }

    /// Draws a leader from `out` to `into` with `look` (16 S78; L5). Both ends on points: a
    /// connection when the fit check takes it; when it refuses, the `let_go` end is left free at
    /// `at` and the leader is still made, with the refusal (answer 88 a). One end free: a loose
    /// leader. Both ends free is refused.
    pub fn draw_leader(
        &mut self,
        out: OutEnd,
        into: InEnd,
        look: LeaderLook,
        let_go: End,
        at: Place,
    ) -> Result<Drawn, Refusal> {
        if matches!(out, OutEnd::Free(_)) && matches!(into, InEnd::Free(_)) {
            return Err(Refusal(NO_BOX_END.to_owned()));
        }
        self.check_out_end(&out)?;
        self.check_in_end(&into)?;
        if let (OutEnd::Point { from, point }, InEnd::Box(to)) = (&out, &into) {
            match self.check_connection(from, point, to) {
                Ok(()) => {
                    let id = self.connect_leader(from, point, to, None, None, look)?;
                    return Ok(Drawn { id, refused: None });
                }
                Err(refusal) => {
                    let (out, into) = match let_go {
                        End::Output => (OutEnd::Free(at), into),
                        End::Input => (out, InEnd::Free(at)),
                    };
                    let id = self.push_loose(out, into, look);
                    return Ok(Drawn {
                        id,
                        refused: Some(refusal),
                    });
                }
            }
        }
        let id = self.push_loose(out, into, look);
        Ok(Drawn { id, refused: None })
    }

    /// Puts `end` of leader `id` on `box_id` (16 S78, S80; L14). The output end goes on `point`,
    /// or with none on the box's first point that fits ([`fitting_point`](Self::fitting_point)).
    /// When the leader then has both ends on points it is a connection with the same id and
    /// look, after the fit check; a refusal moves the end free to `at` when given (a drag let
    /// go) and leaves it where it was otherwise (a menu row), and is answered as `Ok(Some)`.
    pub fn attach_end(
        &mut self,
        id: &str,
        end: End,
        box_id: &str,
        point: Option<&str>,
        at: Option<Place>,
    ) -> Result<Option<Refusal>, Refusal> {
        let (out, into, look, attached) = self.ends_of(id)?;
        let other_free = match end {
            End::Output => matches!(into, InEnd::Free(_)),
            End::Input => matches!(out, OutEnd::Free(_)),
        };
        let new_out = match end {
            End::Input => out.clone(),
            End::Output => {
                let point = match point {
                    Some(point) => point.to_owned(),
                    None => self.first_point(box_id, &into)?,
                };
                OutEnd::Point {
                    from: box_id.to_owned(),
                    point,
                }
            }
        };
        let new_in = match end {
            End::Output => into.clone(),
            End::Input => InEnd::Box(box_id.to_owned()),
        };
        self.check_out_end(&new_out)?;
        self.check_in_end(&new_in)?;
        if other_free {
            // Still loose: layout only.
            self.set_loose_ends(id, new_out, new_in);
            self.note_edit();
            return Ok(None);
        }
        self.refuse_running()?;
        let (OutEnd::Point { from, point }, InEnd::Box(to)) = (&new_out, &new_in) else {
            return Ok(None);
        };
        let before = self.flow_graph();
        let taken = if attached { self.take_leader(id) } else { None };
        match self.check_connection(from, point, to) {
            Ok(()) => {
                self.connect_leader(from, point, to, None, Some(id.to_owned()), look)?;
                self.doc.leaders.retain(|l| l.id != id);
                if let Some(old) = taken.filter(|old| old.to != *to) {
                    self.lane_unreached(&before, &[old.to]);
                }
                Ok(None)
            }
            Err(refusal) => {
                match (taken, at) {
                    // A connection dragged off onto a box that doesn't fit: the end is left free.
                    (Some(old), Some(at)) => {
                        let (out, into) = free_one(&out, &into, end, at);
                        self.doc.leaders.push(LooseLeader {
                            id: id.to_owned(),
                            out,
                            into,
                            look,
                        });
                        self.lane_unreached(&before, &[old.to]);
                        self.edited();
                    }
                    // A menu row: the connection is put back as it was.
                    (Some(old), None) => {
                        let (from, point, to) = (&old.from, &old.point, &old.to);
                        let order = Some(old.order);
                        self.connect_leader(from, point, to, order, Some(old.id.clone()), look)?;
                    }
                    (None, Some(at)) => {
                        let (out, into) = free_one(&out, &into, end, at);
                        self.set_loose_ends(id, out, into);
                        self.note_edit();
                    }
                    (None, None) => {}
                }
                Ok(Some(refusal))
            }
        }
    }

    /// Frees `end` of leader `id` at `at` (16 S78; L2): a connection's end is detached and the
    /// leader becomes loose (the box it led to keeps its lane, as [`disconnect`](Self::disconnect)
    /// leaves it); a free end is moved.
    pub fn free_end(&mut self, id: &str, end: End, at: Place) -> Result<(), Refusal> {
        let (out, into, look, attached) = self.ends_of(id)?;
        let (out, into) = free_one(&out, &into, end, at);
        if !attached {
            self.set_loose_ends(id, out, into);
            self.note_edit();
            return Ok(());
        }
        self.refuse_running()?;
        let before = self.flow_graph();
        let Some(taken) = self.take_leader(id) else {
            return Err(no_leader(id));
        };
        self.doc.leaders.push(LooseLeader {
            id: id.to_owned(),
            out,
            into,
            look,
        });
        self.lane_unreached(&before, &[taken.to]);
        self.edited();
        Ok(())
    }

    /// Changes the look of these leaders, attached or loose (16 S68). Nothing changes when one
    /// id names no leader or a value is refused.
    pub fn set_look(&mut self, ids: &[&str], change: &LookChange) -> Result<(), Refusal> {
        let mut looks = Vec::new();
        for id in ids {
            let mut look = self.look_of(id).ok_or_else(|| no_leader(id))?;
            change.apply(&mut look).map_err(Refusal)?;
            looks.push((*id, look));
        }
        for (id, look) in looks {
            self.put_look(id, look);
        }
        self.edited();
        Ok(())
    }

    /// A spine splitting segment `segment` of leader `id` at `at`; both halves get `shape`.
    /// Answers the new spine's index.
    pub fn add_spine(
        &mut self,
        id: &str,
        segment: usize,
        at: Place,
        shape: Shape,
    ) -> Result<usize, Refusal> {
        let mut look = self.look_of(id).ok_or_else(|| no_leader(id))?;
        let index = look
            .add_spine(segment, at, shape)
            .ok_or_else(|| no_segment(segment))?;
        self.put_look(id, look);
        self.edited();
        Ok(index)
    }

    /// Moves spine `index` of leader `id` to `at`.
    pub fn move_spine(&mut self, id: &str, index: usize, at: Place) -> Result<(), Refusal> {
        let mut look = self.look_of(id).ok_or_else(|| no_leader(id))?;
        let spine = look.spines.get_mut(index).ok_or_else(|| no_spine(index))?;
        spine.x = at.x;
        spine.y = at.y;
        self.put_look(id, look);
        self.edited();
        Ok(())
    }

    /// Deletes spine `index` of leader `id`: the two segments it joined become one, shaped as
    /// the one before it.
    pub fn delete_spine(&mut self, id: &str, index: usize) -> Result<(), Refusal> {
        let mut look = self.look_of(id).ok_or_else(|| no_leader(id))?;
        if index >= look.spines.len() {
            return Err(no_spine(index));
        }
        look.spines.remove(index);
        self.put_look(id, look);
        self.edited();
        Ok(())
    }

    /// Clears every spine of these leaders (Clear All Spines).
    pub fn clear_spines(&mut self, ids: &[&str]) -> Result<(), Refusal> {
        let mut looks = Vec::new();
        for id in ids {
            let mut look = self.look_of(id).ok_or_else(|| no_leader(id))?;
            look.spines.clear();
            looks.push((*id, look));
        }
        for (id, look) in looks {
            self.put_look(id, look);
        }
        self.edited();
        Ok(())
    }

    /// Deletes these leaders (16 S8): a connection is disconnected, both boxes stay; a loose
    /// leader is removed. With a connection among them it refuses while running.
    pub fn delete_leaders(&mut self, ids: &[&str]) -> Result<(), Refusal> {
        let mut any_attached = false;
        for id in ids {
            let loose = self.doc.leaders.iter().any(|l| l.id == *id);
            let attached = !loose && self.connection_of(id).is_some();
            if !loose && !attached {
                return Err(no_leader(id));
            }
            any_attached |= attached;
        }
        if any_attached {
            self.refuse_running()?;
        }
        self.doc.leaders.retain(|l| !ids.contains(&l.id.as_str()));
        for id in ids {
            if self.connection_of(id).is_some() {
                self.disconnect(id)?;
            }
        }
        self.edited();
        Ok(())
    }

    // ---- helpers ----------------------------------------------------------------------

    /// The connection `id`, from a start or a box, with its look.
    fn connection_of(&self, id: &str) -> Option<flow::BoxConnection> {
        let from_start = self
            .groups
            .iter()
            .flat_map(|(_, items)| items.iter())
            .flat_map(|input| &input.bindings)
            .flat_map(|binding| &binding.connections)
            .find(|c| c.id == id)
            .cloned();
        from_start.or_else(|| {
            self.doc
                .library
                .iter()
                .flat_map(flow::connections_of)
                .find(|c| c.id == id)
        })
    }

    /// Leader `id`'s ends, its look, and whether it is a connection.
    fn ends_of(&self, id: &str) -> Result<(OutEnd, InEnd, LeaderLook, bool), Refusal> {
        if let Some(leader) = self.doc.leaders.iter().find(|l| l.id == id) {
            return Ok((
                leader.out.clone(),
                leader.into.clone(),
                leader.look.clone(),
                false,
            ));
        }
        let c = self.connection_of(id).ok_or_else(|| no_leader(id))?;
        Ok((
            OutEnd::Point {
                from: c.from,
                point: c.point,
            },
            InEnd::Box(c.to),
            c.look,
            true,
        ))
    }

    /// An output end names a start or a box that has the point; an end box has none.
    fn check_out_end(&self, out: &OutEnd) -> Result<(), Refusal> {
        let OutEnd::Point { from, point } = out else {
            return Ok(());
        };
        let is_start = self
            .groups
            .iter()
            .flat_map(|(_, items)| items.iter())
            .any(|input| input.bindings.iter().any(|b| b.id == *from));
        if is_start {
            return Ok(());
        }
        let action = self.doc.action(from).ok_or_else(|| no_box(from))?;
        let kind = action.attribute("type").unwrap_or_default();
        if action_registry::get(kind).is_some()
            && action_registry::point_names(kind, action).is_empty()
        {
            return Err(Refusal(NO_OUTPUT.to_owned()));
        }
        self.point_problem(from, point).map_or(Ok(()), Err)
    }

    /// An input end names a box (a start takes nothing in).
    fn check_in_end(&self, into: &InEnd) -> Result<(), Refusal> {
        match into {
            InEnd::Box(to) if self.doc.action(to).is_none() => Err(no_box(to)),
            _ => Ok(()),
        }
    }

    /// The output point an end put on `box_id` takes: the first that fits the input end's box,
    /// or with a free input end the box's first point.
    fn first_point(&self, box_id: &str, into: &InEnd) -> Result<String, Refusal> {
        let points = self.points_of(box_id);
        if points.is_empty() {
            return if self.doc.action(box_id).is_some() {
                Err(Refusal(NO_OUTPUT.to_owned()))
            } else {
                Err(no_box(box_id))
            };
        }
        match into {
            InEnd::Free(_) => Ok(points[0].0.clone()),
            InEnd::Box(to) => self.fitting_point(box_id, to).ok_or_else(|| {
                let name = |id: &str| {
                    self.doc
                        .action(id)
                        .map_or_else(|| id.to_owned(), super::box_name)
                };
                no_point_fits(&name(box_id), &name(to))
            }),
        }
    }

    fn push_loose(&mut self, out: OutEnd, into: InEnd, look: LeaderLook) -> ConnectionId {
        let id = (self.new_id)();
        self.doc.leaders.push(LooseLeader {
            id: id.clone(),
            out,
            into,
            look,
        });
        self.note_edit();
        id
    }

    fn set_loose_ends(&mut self, id: &str, out: OutEnd, into: InEnd) {
        if let Some(leader) = self.doc.leaders.iter_mut().find(|l| l.id == id) {
            leader.out = out;
            leader.into = into;
        }
    }

    /// Puts `look` on leader `id`: a loose leader's, a start's connection or a box's `<connect>`.
    fn put_look(&mut self, id: &str, look: LeaderLook) {
        if let Some(leader) = self.doc.leaders.iter_mut().find(|l| l.id == id) {
            leader.look = look;
            return;
        }
        for (_, items) in &mut self.groups {
            for binding in items.iter_mut().flat_map(|i| i.bindings.iter_mut()) {
                if let Some(c) = binding.connections.iter_mut().find(|c| c.id == id) {
                    c.look = look;
                    return;
                }
            }
        }
        for action in &mut self.doc.library {
            if flow::set_look(action, id, &look) {
                return;
            }
        }
    }
}

/// The ends with `end` made free at `at`.
fn free_one(out: &OutEnd, into: &InEnd, end: End, at: Place) -> (OutEnd, InEnd) {
    match end {
        End::Output => (OutEnd::Free(at), into.clone()),
        End::Input => (out.clone(), InEnd::Free(at)),
    }
}

fn no_box(id: &str) -> Refusal {
    Refusal(format!("No box or start is named {id}."))
}
