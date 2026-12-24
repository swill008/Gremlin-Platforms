// SPDX-License-Identifier: GPL-3.0-only

//! The small paths on the binding rows (16 S116-S122; 05 S16, S17, S45, S138, S142): one
//! for each binding of a control in a mode, in the order of the control's bindings, each its
//! boxes in run order (16 S19). A binding that is one plain output shows that output as its
//! chip (S116); any other shows one tag for each box, a fork as a split with each point named,
//! a join as the branches meeting again, a Wait loop as "repeats" (S117). The rows show three
//! paths, then "+N more bindings" (S118), and a path of more than six tags folds after the
//! sixth (S119); the hover has them all, whole.

use std::collections::{HashMap, HashSet};

use super::{summarize_action, SummaryView};
use crate::action_registry::{self, Heading, WAIT};
use crate::flow::{BoxConnection, BoxId};
use crate::profile_model::{normalize_uuid, ActionRules};
use crate::profile_xml::{Binding, Element, Profile};
use crate::usages::actions::tag_of;
use crate::usages::UsageFacts;

/// The paths a row shows before "+N more bindings" (16 S118).
const ROW_PATHS: usize = 3;
/// The tags a row's path shows before "… +N" (16 S119).
const ROW_TAGS: usize = 6;
/// The most tags any path holds, the hover's too: a file can't make a row's text endless.
const MOST_TAGS: usize = 200;

/// The hover text of a box the Run leaves out (16 S25, S26; 01 S270).
const LOOP_WITHOUT_WAIT: &str =
    "These boxes loop without a Wait box, so the profile leaves them out.";

/// The small paths of one control in one mode.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct RowPaths {
    /// The first three, each folded after its sixth tag.
    pub paths: Vec<SmallPath>,
    /// "+N more bindings".
    pub more: u32,
    /// Every binding's whole path: the hover.
    pub all: Vec<SmallPath>,
}

/// One binding's small path.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct SmallPath {
    /// The binding's start.
    pub start: BoxId,
    /// One plain output: its chip, and no tags (16 S116).
    pub plain: Option<String>,
    /// Why the plain output can't be sent: the chip's red "⚠" with this tooltip (16 S122).
    pub plain_cant_send: Option<String>,
    pub tags: Vec<PathTag>,
    /// "… +N": the tags folded after the sixth.
    pub folded: u32,
}

/// One box of a small path.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct PathTag {
    pub box_id: BoxId,
    /// The box's kind (its tag).
    pub kind: String,
    /// The action and where it goes, as the chip says it (16 S117).
    pub text: String,
    /// Why its output can't be sent: the red "⚠" with this tooltip (16 S122; 05 S138).
    pub cant_send: Option<String>,
    /// Why the box has a problem: the mark with this on hover (05 S45).
    pub warning: Option<String>,
    /// A box with named points that has connections: one branch for each point that has
    /// some, in the kind's point order (16 S117).
    pub fork: Vec<PathBranch>,
    /// Two or more connections of this path come into the box: the branches meet here.
    pub joins: bool,
    /// A loop through a Wait box comes back into the box: the turn-back arrow, "repeats".
    pub repeats: bool,
}

/// One point of a fork and the tags after it.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct PathBranch {
    pub point: String,
    pub tags: Vec<PathTag>,
}

/// The small paths of the control `input_type` `input_id` of `device` in `mode`; none when
/// it has no binding there. `rules` names what an unfinished box lacks (05 S45). A page that
/// shows many rows makes one [`SummaryView`] and asks [`SummaryView::row_paths`] for each.
pub fn row_paths(
    facts: &dyn UsageFacts,
    rules: Option<&ActionRules>,
    profile: &Profile,
    device: &str,
    input_type: &str,
    input_id: &str,
    mode: &str,
) -> RowPaths {
    SummaryView::of(profile).row_paths(facts, rules, device, input_type, input_id, mode)
}

impl SummaryView<'_> {
    /// [`row_paths`] over this view's profile.
    pub fn row_paths(
        &self,
        facts: &dyn UsageFacts,
        rules: Option<&ActionRules>,
        device: &str,
        input_type: &str,
        input_id: &str,
        mode: &str,
    ) -> RowPaths {
        let wanted = normalize_uuid(device);
        let input = self.profile().inputs.iter().find(|input| {
            input.mode == mode
                && input.input_type == input_type
                && input.input_id.trim() == input_id.trim()
                && normalize_uuid(&input.device_id) == wanted
        });
        let Some(input) = input else {
            return RowPaths {
                paths: Vec::new(),
                more: 0,
                all: Vec::new(),
            };
        };
        let paths = Paths::new(self, facts, rules);
        let all: Vec<SmallPath> = input.bindings.iter().map(|b| paths.path(b)).collect();
        let shown = all
            .iter()
            .take(ROW_PATHS)
            .map(|p| folded(p, ROW_TAGS))
            .collect();
        RowPaths {
            paths: shown,
            more: u32::try_from(all.len().saturating_sub(ROW_PATHS)).unwrap_or(u32::MAX),
            all,
        }
    }
}

/// The paths of one profile, with what every path needs worked out once.
struct Paths<'v, 'a> {
    view: &'v SummaryView<'a>,
    facts: &'v dyn UsageFacts,
    rules: Option<&'v ActionRules>,
    /// The boxes of the loops without a Wait box (the Run leaves them out).
    looped: HashSet<BoxId>,
}

/// One walk of a path: the boxes already drawn, and what the connections it met say.
#[derive(Default)]
struct Walk {
    seen: HashSet<BoxId>,
    count: usize,
    /// The way the walk came: the boxes from the binding's first box to the one being drawn.
    way: Vec<BoxId>,
    /// How many of the path's connections that close no loop come into each box.
    ins: HashMap<BoxId, usize>,
    /// The boxes a connection closing a loop through a Wait box comes back into.
    repeats: HashSet<BoxId>,
}

impl<'v, 'a> Paths<'v, 'a> {
    fn new(
        view: &'v SummaryView<'a>,
        facts: &'v dyn UsageFacts,
        rules: Option<&'v ActionRules>,
    ) -> Self {
        let graph = view.graph();
        Self {
            view,
            facts,
            rules,
            looped: graph.loops_without_wait().into_iter().flatten().collect(),
        }
    }

    fn path(&self, start: &Binding) -> SmallPath {
        let graph = self.view.graph();
        let reached = graph.reach(&[start.id.as_str()]);
        let mut path = SmallPath {
            start: start.id.clone(),
            plain: None,
            plain_cant_send: None,
            tags: Vec::new(),
            folded: 0,
        };
        if let [only] = reached.as_slice() {
            let output = self.view.box_of(only).filter(|e| is_output(e));
            if let Some(element) = output {
                path.plain = Some(self.text(element));
                path.plain_cant_send = self.cant_send(element);
                return path;
            }
        }
        let mut walk = Walk::default();
        let firsts: Vec<&BoxConnection> = graph.out(&start.id, crate::flow::OUT).iter().collect();
        path.tags = self.sequence(&firsts, &HashSet::new(), &mut walk);
        let joins: HashSet<BoxId> = walk
            .ins
            .iter()
            .filter(|(_, count)| **count > 1)
            .map(|(id, _)| id.clone())
            .collect();
        mark(&mut path.tags, &joins, &walk.repeats);
        let total = reached.len();
        path.folded = u32::try_from(total.saturating_sub(walk.count)).unwrap_or(u32::MAX);
        path
    }

    /// The tags of these connections, one after another in run order: a box's own connections
    /// follow it; a box with named points forks. A box in `stop` is where branches meet: it
    /// is drawn after the fork, not inside a branch. Every connection is followed (16 S19);
    /// the seen set stops a loop, wherever the walk enters it.
    fn sequence(
        &self,
        connections: &[&BoxConnection],
        stop: &HashSet<BoxId>,
        walk: &mut Walk,
    ) -> Vec<PathTag> {
        let mut out = Vec::new();
        for connection in connections {
            self.note(connection, walk);
            self.visit(&connection.to, stop, walk, &mut out);
        }
        out
    }

    /// Notes a connection as the walk meets it (16 S117). One that comes back into the way the
    /// walk came closes a loop (the chart's rule too, `flow_layout::order`): the box it comes
    /// back into "repeats" when the way from that box to here passes a Wait box, and the
    /// connection is no join. Any other, one into a box drawn on another way included, counts
    /// towards the joins of the box it comes into.
    fn note(&self, connection: &BoxConnection, walk: &mut Walk) {
        let to = connection.to.as_str();
        let Some(at) = walk.way.iter().position(|id| id == to) else {
            *walk.ins.entry(to.to_owned()).or_default() += 1;
            return;
        };
        let graph = self.view.graph();
        if walk.way[at..].iter().any(|id| graph.kind(id) == Some(WAIT)) {
            walk.repeats.insert(to.to_owned());
        }
    }

    fn visit(&self, id: &str, stop: &HashSet<BoxId>, walk: &mut Walk, out: &mut Vec<PathTag>) {
        if stop.contains(id) || walk.seen.contains(id) || walk.count >= MOST_TAGS {
            return;
        }
        let Some(element) = self.view.box_of(id) else {
            return;
        };
        walk.seen.insert(id.to_owned());
        walk.count += 1;
        walk.way.push(id.to_owned());
        self.draw(id, element, stop, walk, out);
        walk.way.pop();
    }

    /// The tag of the box `id` and what comes after it, with the box on the walk's way.
    fn draw(
        &self,
        id: &str,
        element: &Element,
        stop: &HashSet<BoxId>,
        walk: &mut Walk,
        out: &mut Vec<PathTag>,
    ) {
        let mut tag = self.tag(id, element);
        let outs: Vec<&BoxConnection> = self.view.graph().outs(id);
        let named = action_registry::point_names(tag_of(element), element).len() > 1;
        if !named || outs.is_empty() {
            out.push(tag);
            let after = self.sequence(&outs, stop, walk);
            out.extend(after);
            return;
        }
        // A fork: the boxes two branches both reach are drawn once, after it.
        let groups = by_point(&outs);
        let meet = self.meeting(&groups);
        let mut inside: HashSet<BoxId> = stop.clone();
        inside.extend(meet.iter().cloned());
        tag.fork = groups
            .iter()
            .map(|(point, connections)| PathBranch {
                point: (*point).to_owned(),
                tags: self.sequence(connections, &inside, walk),
            })
            .collect();
        out.push(tag);
        for id in &meet {
            self.visit(id, stop, walk, out);
        }
    }

    /// The boxes that two or more branches reach, in the order the first branch to reach each
    /// meets them.
    fn meeting(&self, groups: &[(&str, Vec<&BoxConnection>)]) -> Vec<BoxId> {
        let graph = self.view.graph();
        let mut first: HashMap<BoxId, usize> = HashMap::new();
        let mut order: Vec<BoxId> = Vec::new();
        let mut shared: HashSet<BoxId> = HashSet::new();
        for (branch, (_, connections)) in groups.iter().enumerate() {
            let ends: Vec<&str> = connections.iter().map(|c| c.to.as_str()).collect();
            for id in graph.reach(&ends) {
                match first.get(&id) {
                    Some(&seen) if seen != branch => {
                        shared.insert(id);
                    }
                    Some(_) => {}
                    None => {
                        first.insert(id.clone(), branch);
                        order.push(id);
                    }
                }
            }
        }
        // Only where they first meet: what comes after a meeting box follows it.
        let after: HashSet<BoxId> = shared
            .iter()
            .flat_map(|id| graph.reach(&[id.as_str()]).into_iter().skip(1))
            .collect();
        order
            .into_iter()
            .filter(|id| shared.contains(id) && !after.contains(id))
            .collect()
    }

    fn tag(&self, id: &str, element: &Element) -> PathTag {
        PathTag {
            box_id: id.to_owned(),
            kind: tag_of(element).to_owned(),
            text: self.text(element),
            cant_send: self.cant_send(element),
            warning: self.warning(id, element),
            fork: Vec::new(),
            joins: false,
            repeats: false,
        }
    }

    /// Where the box goes, else its name (the chip's words, `usages::actions::summarize`).
    fn text(&self, element: &Element) -> String {
        let (label, dest) = summarize_action(self.facts, element);
        if dest.is_empty() {
            label
        } else {
            dest
        }
    }

    /// The first output of the box that can't be sent, as the chip's tooltip says it.
    fn cant_send(&self, element: &Element) -> Option<String> {
        let held = Some(self.view.profile());
        crate::health::declared(element, self.facts, held)
            .into_iter()
            .find(|r| r.role == "sends-output" && !r.why.is_empty())
            .map(|r| r.why)
    }

    fn warning(&self, id: &str, element: &Element) -> Option<String> {
        if self.looped.contains(id) {
            return Some(LOOP_WITHOUT_WAIT.to_owned());
        }
        self.rules.and_then(|rules| rules.unfinished_text(element))
    }
}

/// A box that sends to an output (the registry's **Map to** kinds).
fn is_output(element: &Element) -> bool {
    action_registry::get(tag_of(element)).is_some_and(|d| d.heading == Heading::MapTo)
}

/// The connections grouped by their point, in the order given (the kind's point order).
fn by_point<'c>(connections: &[&'c BoxConnection]) -> Vec<(&'c str, Vec<&'c BoxConnection>)> {
    let mut groups: Vec<(&str, Vec<&BoxConnection>)> = Vec::new();
    for connection in connections {
        match groups
            .iter_mut()
            .find(|(point, _)| *point == connection.point)
        {
            Some((_, group)) => group.push(connection),
            None => groups.push((connection.point.as_str(), vec![connection])),
        }
    }
    groups
}

/// Sets `joins` and `repeats` on the tags of these boxes, branches included.
fn mark(tags: &mut [PathTag], joins: &HashSet<BoxId>, repeats: &HashSet<BoxId>) {
    for tag in tags {
        tag.joins = joins.contains(&tag.box_id);
        tag.repeats = repeats.contains(&tag.box_id);
        for branch in &mut tag.fork {
            mark(&mut branch.tags, joins, repeats);
        }
    }
}

/// The path with only its first `keep` tags (reading order: a tag, then its branches), and
/// the rest counted in `folded`.
fn folded(path: &SmallPath, keep: usize) -> SmallPath {
    let mut left = keep;
    let tags = cut(&path.tags, &mut left);
    let kept = count(&tags);
    let dropped = count(&path.tags).saturating_sub(kept);
    SmallPath {
        start: path.start.clone(),
        plain: path.plain.clone(),
        plain_cant_send: path.plain_cant_send.clone(),
        tags,
        folded: path.folded + u32::try_from(dropped).unwrap_or(u32::MAX),
    }
}

fn cut(tags: &[PathTag], left: &mut usize) -> Vec<PathTag> {
    let mut out = Vec::new();
    for tag in tags {
        if *left == 0 {
            break;
        }
        *left -= 1;
        let mut kept = tag.clone();
        // A branch the cut emptied goes; one that was empty (its boxes meet after the fork)
        // stays.
        kept.fork = tag
            .fork
            .iter()
            .filter_map(|branch| {
                let tags = cut(&branch.tags, left);
                (branch.tags.is_empty() || !tags.is_empty()).then(|| PathBranch {
                    point: branch.point.clone(),
                    tags,
                })
            })
            .collect();
        out.push(kept);
    }
    out
}

/// Every tag, branches included.
fn count(tags: &[PathTag]) -> usize {
    tags.iter()
        .map(|tag| 1 + tag.fork.iter().map(|b| count(&b.tags)).sum::<usize>())
        .sum()
}
