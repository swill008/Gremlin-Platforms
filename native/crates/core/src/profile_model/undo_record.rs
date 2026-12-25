// SPDX-License-Identifier: GPL-3.0-only

//! A model step of the one Undo list (16 S88, S89, S96; 06 S83), and the same capture for the
//! program-driven lists (the control API's journal, the plugin Applier: 16 S90; 13 S188): the
//! inputs and boxes an edit changed, each as it was before and after with its place in its list,
//! worked out by comparing the profile before and after the edit. Playing a side puts back exactly
//! those and removes nothing else by a rule (13 S188), so a change made outside the list stays;
//! only a box a mode delete pruned out of the change, which nothing holds after the play, goes
//! too, and the change keeps it (16 S91; `let_go_of_unheld`). A
//! change can't be played when its inputs or boxes were changed since (the control API, a plugin,
//! Search's fix: 16 S90), when it would leave a connection to a box or start that isn't there
//! (05 S40), or when it would put an input or box back in a mode that is gone (04 S48).

use std::collections::{BTreeMap, HashMap, HashSet};
use std::hash::Hash;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use crate::action_registry;
use crate::event::InputType;
use crate::flow::grid::Guides;
use crate::flow::xml::{connections_of, lane_of};
use crate::flow::{self, BoxConnection, FlowGraph, Frame, FreeControl, LooseLeader, Place};
use crate::profile_xml::{input_element, Element, Input, Mode, Profile};

use super::refusal::Refusal;
use super::undo_list::{Change, PagePart, Step, StepKind, StepPlace, CANT_PUT_BACK};
use super::{InputKey, ProfileModel, EDIT_REFUSED_TEXT};

/// An input or box as a change keeps it, with its place in its list (its device's inputs, the
/// library).
#[derive(Clone, Debug)]
struct Held<T> {
    at: usize,
    item: T,
}

/// One input or box a change touched (None: not in the profile).
#[derive(Clone, Debug)]
struct Changed<K, T> {
    key: K,
    before: Option<Held<T>>,
    after: Option<Held<T>>,
}

impl<K, T> Changed<K, T> {
    /// `before` when `back` (what Undo puts back), else `after`.
    fn side(&self, back: bool) -> Option<&Held<T>> {
        let side = if back { &self.before } else { &self.after };
        side.as_ref()
    }

    fn sides_mut(&mut self) -> impl Iterator<Item = &mut Held<T>> {
        self.before.iter_mut().chain(self.after.iter_mut())
    }
}

/// What a change did to the profile: the inputs and boxes it touched, each before and after, and
/// the modes and inputs it names. A step of the one Undo list holds one; the control API's
/// journal and the plugin Applier keep one per step ([`ProfileModel::capture_change`]).
#[derive(Clone, Debug)]
pub struct ModelChange {
    inputs: Vec<Changed<InputKey, Input>>,
    boxes: Vec<Changed<String, Element>>,
    /// The lanes whose inherited chip it moved (D-16-MOVE-ANY), by mode: the chip's place before
    /// and after (None: at home).
    lanes: Vec<Changed<String, Place>>,
    /// The free control boxes it put, moved or took away (16 S63, D-16-FREE-CONTROL), by id.
    free: Vec<Changed<String, FreeControl>>,
    /// FRAMES (pf9/frames, D-16-FRAMES): the labelled frames it added, changed or took away, by
    /// id. A frame belongs to no mode, so it names none.
    frames: Vec<Changed<String, Frame>>,
    /// Leaders (to-do 272): the loose leaders it drew, changed or took away, by id.
    leaders: Vec<Changed<String, LooseLeader>>,
    /// GRID hook (D-16-NO-BANDS, 16 S339): the ruler guides before and after, when it changed them.
    guides: Option<(Guides, Guides)>,
    modes: Vec<String>,
    /// The inputs it changed and those whose starts reach a box it changed, each once: what
    /// [`inputs`](Self::inputs) answers (`inputs` above is the changed inputs' copies).
    marked: Vec<InputKey>,
    /// U-12: what the model keeps beside the library for each box it changed, before and after.
    tables: HashMap<String, (BoxTables, BoxTables)>,
    /// The boxes a mode delete pruned out of the change whose play would take them away, each
    /// with the play that would (true: its Undo): the one scope of the let-go (16 S91, "a box
    /// nothing holds after the play goes", sits in its mode-delete sentence; the lead, B1).
    pruned: Vec<(String, bool)>,
    /// 16 S196, S198 (D-Q2 a): the modes an insert made itself, each with the parent it was put
    /// under (`make_modes_for_insert`, inside the capture); empty for every other change, so a
    /// mode made any other way inside a step stays after its Undo, as in Stage 1. Every play of
    /// the change goes through [`ProfileModel::put_back_change`]: Undo takes them out after the
    /// boxes (when nothing names them then), Redo puts them back first.
    made_modes: Vec<Mode>,
    /// 16 S198, 09 S200 (the lead's Q4 b): an insert's outside part (place FlowEditor: the Logical Device inputs,
    /// OSC inputs and targets its Create made), when the insert ran inside a capture (the control API's journal,
    /// the plugin Applier). None for every other change, and for the person's own steps, whose page part is the
    /// step's. [`ProfileModel::put_back_change`] hands its side to the FlowEditor restore: Redo first, Undo or a
    /// rollback last.
    outside: Option<Box<PagePart>>,
    /// The profile's `<flow-layout>` (the central boxes the person made, 16 S70) before and
    /// after, when the change changed it; None otherwise.
    layout: Option<Box<(Option<Element>, Option<Element>)>>,
}

/// What the model keeps beside the library for one box (U-12): its object generation
/// (`obj_gen`), the input type it was made with (`made_types`) and the one a binding read from
/// the file gave it (`bound_types`); None: no entry.
#[derive(Clone, Debug, Default, PartialEq)]
struct BoxTables {
    generation: Option<u64>,
    made: Option<InputType>,
    bound: Option<InputType>,
}

/// The side tables a [`BoxTables`] is read from.
struct SideTables<'a> {
    obj_gen: &'a HashMap<String, u64>,
    made_types: &'a HashMap<String, InputType>,
    bound_types: &'a HashMap<String, InputType>,
}

impl SideTables<'_> {
    fn of(&self, id: &str) -> BoxTables {
        BoxTables {
            generation: self.obj_gen.get(id).copied(),
            made: self.made_types.get(id).copied(),
            bound: self.bound_types.get(id).copied(),
        }
    }
}

/// How a side of a change is played: a rollback of a refused edit (the edit never happened, so
/// every box gets back what it had: its object generation too, U2-1), or an Undo or Redo (a
/// change: a box put back where none is, or over one of another type, is a new object, U-12).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Play {
    Rollback,
    UndoRedo,
}

/// The inputs and boxes before an edit, and the side tables beside the library.
struct Capture {
    groups: Vec<(String, Vec<Input>)>,
    library: Vec<Element>,
    lane_places: BTreeMap<String, Place>,
    free_controls: Vec<FreeControl>,
    frames: Vec<Frame>,
    leaders: Vec<LooseLeader>,
    guides: Guides,
    obj_gen: HashMap<String, u64>,
    made_types: HashMap<String, InputType>,
    bound_types: HashMap<String, InputType>,
    layout: Option<Element>,
}

impl Capture {
    fn of(model: &ProfileModel) -> Self {
        Self {
            groups: model.groups.clone(),
            library: model.doc.library.clone(),
            lane_places: model.doc.lane_places.clone(),
            free_controls: model.doc.free_controls.clone(),
            layout: model.doc.flow_layout.clone(),
            frames: model.doc.frames.clone(),
            leaders: model.doc.leaders.clone(),
            guides: model.doc.guides.clone(),
            obj_gen: model.obj_gen.clone(),
            made_types: model.made_types.clone(),
            bound_types: model.bound_types.clone(),
        }
    }

    /// The profile it holds, for the graph of what reached its boxes.
    fn into_profile(self) -> Profile {
        Profile {
            inputs: self
                .groups
                .into_iter()
                .flat_map(|(_, items)| items)
                .collect(),
            library: self.library,
            ..Profile::default()
        }
    }
}

/// Set while a change is captured (`record_step`, `capture_change`), and put back as it was when
/// the capture ends, a panic included.
struct Capturing {
    flag: Arc<AtomicBool>,
    was: bool,
}

impl Capturing {
    fn start(flag: &Arc<AtomicBool>) -> Self {
        Self {
            was: flag.swap(true, Ordering::SeqCst),
            flag: Arc::clone(flag),
        }
    }
}

impl Drop for Capturing {
    fn drop(&mut self) {
        self.flag.store(self.was, Ordering::SeqCst);
    }
}

/// What a mode delete itself changed (04 S46): the boxes it took out or changed (the mode's lane,
/// what only its inputs reached, the connections into those, its Conditions' mode tests) and the
/// inputs it took out. A step's part on one of them can't be put back as it was.
#[derive(Clone, Debug, Default)]
pub(super) struct DeleteChanges {
    pub(super) boxes: HashSet<String>,
    pub(super) inputs: HashSet<InputKey>,
}

impl DeleteChanges {
    /// What differs between the library and inputs before the delete and after it.
    pub(super) fn between(
        library_before: &[Element],
        inputs_before: &[Input],
        library_after: &[Element],
        inputs_after: &[Input],
    ) -> Self {
        let boxes = changes(listed_boxes(library_before), listed_boxes(library_after));
        fn keyed(inputs: &[Input]) -> Vec<(InputKey, usize, &Input)> {
            inputs.iter().map(|i| (InputKey::of(i), 0, i)).collect()
        }
        let inputs = changes(keyed(inputs_before), keyed(inputs_after));
        Self {
            boxes: boxes.into_iter().map(|c| c.key).collect(),
            inputs: inputs.into_iter().map(|c| c.key).collect(),
        }
    }
}

/// The box as `held` keeps it is in the lane of `mode`.
fn in_lane(held: Option<&Held<Element>>, mode: &str) -> bool {
    held.and_then(|h| lane_of(&h.item))
        .is_some_and(|lane| lane.mode == mode)
}

/// The box as `held` keeps it names `mode`: its lane, or its settings (a Change Mode target, a
/// Condition's **current mode is …** test: the kind's declared `modes`).
fn names_mode(held: Option<&Held<Element>>, mode: &str) -> bool {
    in_lane(held, mode)
        || held.is_some_and(|h| {
            action_registry::modes_named(&h.item)
                .iter()
                .any(|m| m == mode)
        })
}

/// Why a change can't be played: the detail the log keeps, and what the person is told.
pub(super) struct NotPlayed {
    pub(super) why: String,
    pub(super) refusal: Refusal,
    /// The step stays on its list (05 S39: it "should stay and say 'That change couldn't be put
    /// back.'"), so it plays once what blocks it is undone; false: it goes (a page part whose
    /// page has no restore, contract 3.5).
    pub(super) stays: bool,
}

impl NotPlayed {
    /// What it touched was changed since (16 S90: "That change couldn't be put back."; 05 S39:
    /// the step stays).
    fn changed(why: String) -> Self {
        Self {
            why,
            refusal: Refusal(CANT_PUT_BACK.to_owned()),
            stays: true,
        }
    }

    /// It would put an input or box back into a mode that is gone (04 S48).
    fn mode_gone(mode: &str) -> Self {
        let refusal = Refusal::mode_not_in_profile(mode);
        Self {
            why: refusal.0.clone(),
            refusal,
            stays: true,
        }
    }
}

fn listed_inputs(groups: &[(String, Vec<Input>)]) -> Vec<(InputKey, usize, &Input)> {
    groups
        .iter()
        .flat_map(|(_, items)| {
            items
                .iter()
                .enumerate()
                .map(|(at, i)| (InputKey::of(i), at, i))
        })
        .collect()
}

fn listed_boxes(library: &[Element]) -> Vec<(String, usize, &Element)> {
    library
        .iter()
        .enumerate()
        .filter_map(|(at, b)| b.attribute("id").map(|id| (id.to_owned(), at, b)))
        .collect()
}

/// The free control boxes, by id, each with its place in the list (D-16-FREE-CONTROL).
fn listed_free(free: &[FreeControl]) -> Vec<(String, usize, &FreeControl)> {
    free.iter()
        .enumerate()
        .map(|(at, f)| (flow::free_id(f), at, f))
        .collect()
}

/// The labelled frames, by id, each with its place in the list (FRAMES, D-16-FRAMES).
fn listed_frames(frames: &[Frame]) -> Vec<(String, usize, &Frame)> {
    frames
        .iter()
        .enumerate()
        .map(|(at, f)| (f.id.clone(), at, f))
        .collect()
}

/// The loose leaders, by id, each with its place in the list (to-do 272).
fn listed_leaders(leaders: &[LooseLeader]) -> Vec<(String, usize, &LooseLeader)> {
    leaders
        .iter()
        .enumerate()
        .map(|(at, l)| (l.id.clone(), at, l))
        .collect()
}

/// The lanes' inherited chip places, by mode (D-16-MOVE-ANY).
fn listed_lanes(places: &BTreeMap<String, Place>) -> Vec<(String, usize, &Place)> {
    places
        .iter()
        .map(|(mode, place)| (mode.clone(), 0, place))
        .collect()
}

/// The items that differ between two lists, in the first list's order, then the ones added.
fn changes<K: Clone + Eq + Hash, T: Clone + PartialEq>(
    before: Vec<(K, usize, &T)>,
    after: Vec<(K, usize, &T)>,
) -> Vec<Changed<K, T>> {
    let held = |(at, item): (usize, &T)| Held {
        at,
        item: item.clone(),
    };
    let mut later: HashMap<K, (usize, &T)> = after
        .iter()
        .map(|(key, at, item)| (key.clone(), (*at, *item)))
        .collect();
    let mut out = Vec::new();
    for (key, at, item) in before {
        let now = later.remove(&key);
        if now.is_some_and(|(_, other)| other == item) {
            continue;
        }
        out.push(Changed {
            key,
            before: Some(held((at, item))),
            after: now.map(held),
        });
    }
    for (key, at, item) in after {
        if later.remove(&key).is_some() {
            out.push(Changed {
                key,
                before: None,
                after: Some(held((at, item))),
            });
        }
    }
    out
}

/// What reaches one of `boxes` in `profile`: the modes whose starts or whose boxes in a lane do
/// (a box in a lane reaches itself), and the inputs whose starts do.
fn reaching(profile: &Profile, boxes: &HashSet<&str>) -> (Vec<String>, Vec<InputKey>) {
    let graph = FlowGraph::of(profile);
    let reaches = |from: &str| {
        graph
            .reach(&[from])
            .iter()
            .any(|b| boxes.contains(b.as_str()))
    };
    let inputs: Vec<&Input> = profile
        .inputs
        .iter()
        .filter(|i| starts_of(i).any(reaches))
        .collect();
    let lanes = profile
        .library
        .iter()
        .filter_map(|b| Some((b.attribute("id")?, lane_of(b)?)))
        .filter(|(id, _)| reaches(id))
        .map(|(_, lane)| lane.mode);
    let modes = inputs.iter().map(|i| i.mode.clone()).chain(lanes).collect();
    (modes, inputs.into_iter().map(InputKey::of).collect())
}

/// The connections of `then` that `now` doesn't hold (by from, id and to): what playing from `now`
/// to `then` adds (U-8).
fn added(then: Vec<BoxConnection>, now: Vec<BoxConnection>) -> Vec<BoxConnection> {
    let held: HashSet<(String, String, String)> =
        now.into_iter().map(|c| (c.from, c.id, c.to)).collect();
    then.into_iter()
        .filter(|c| !held.contains(&(c.from.clone(), c.id.clone(), c.to.clone())))
        .collect()
}

/// The connections of a box as one side of a change holds it (none when it isn't there).
fn box_connections(held: Option<&Held<Element>>) -> Vec<BoxConnection> {
    held.map(|h| connections_of(&h.item)).unwrap_or_default()
}

/// The connections of an input's starts as one side of a change holds them.
fn input_connections(held: Option<&Held<Input>>) -> Vec<BoxConnection> {
    held.into_iter()
        .flat_map(|h| &h.item.bindings)
        .flat_map(|b| b.connections.iter().cloned())
        .collect()
}

/// Sets `id`'s entry in a side table to `value`; None takes it out.
fn put_entry<T>(table: &mut HashMap<String, T>, id: &str, value: Option<T>) {
    match value {
        Some(value) => {
            table.insert(id.to_owned(), value);
        }
        None => {
            table.remove(id);
        }
    }
}

/// Each item once, in the order first met.
fn each_once<T: Clone + Eq + Hash>(items: Vec<T>) -> Vec<T> {
    let mut seen = HashSet::new();
    items
        .into_iter()
        .filter(|item| seen.insert(item.clone()))
        .collect()
}

/// A mode in a list of modes was renamed; the list names each mode once.
pub(super) fn rename_in(modes: &mut Vec<String>, old: &str, new: &str) {
    if modes.iter().any(|m| m == new) {
        modes.retain(|m| m != old);
    } else {
        for mode in modes.iter_mut().filter(|m| m.as_str() == old) {
            new.clone_into(mode);
        }
    }
}

/// The starts of an input, by id.
fn starts_of(input: &Input) -> impl Iterator<Item = &str> {
    input.bindings.iter().map(|b| b.id.as_str())
}

impl ModelChange {
    /// The change between `before` and the model now, and the modes it names: those of the
    /// inputs it changed, and those whose starts or lane boxes reach a box it changed, before or
    /// after (16 S91; 04 S46: a box goes with the mode whose bindings reach it), and those a box it
    /// changed names in its settings, before or after (a Change Mode target, a Condition's
    /// **current mode is …** test: its kind's declared `modes`). The inputs it names the same way:
    /// those it changed, then those whose starts reach a box it changed.
    fn between(before: Capture, model: &mut ProfileModel) -> Self {
        let inputs = changes(listed_inputs(&before.groups), listed_inputs(&model.groups));
        let boxes = changes(
            listed_boxes(&before.library),
            listed_boxes(&model.doc.library),
        );
        let lanes = changes(
            listed_lanes(&before.lane_places),
            listed_lanes(&model.doc.lane_places),
        );
        let free = changes(
            listed_free(&before.free_controls),
            listed_free(&model.doc.free_controls),
        );
        let frames = changes(
            listed_frames(&before.frames),
            listed_frames(&model.doc.frames),
        );
        let leaders = changes(
            listed_leaders(&before.leaders),
            listed_leaders(&model.doc.leaders),
        );
        // GRID hook (D-16-NO-BANDS): the ruler guides, as one whole.
        let guides = (before.guides != model.doc.guides)
            .then(|| (before.guides.clone(), model.doc.guides.clone()));
        let mut found: Vec<String> = inputs
            .iter()
            .flat_map(|c| {
                let held = [&c.before, &c.after].into_iter().flatten();
                std::iter::once(c.key.mode.clone()).chain(held.map(|h| h.item.mode.clone()))
            })
            .collect();
        found.extend(
            boxes
                .iter()
                .flat_map(|c| [&c.before, &c.after].into_iter().flatten())
                .flat_map(|h| action_registry::modes_named(&h.item)),
        );
        found.extend(lanes.iter().map(|c| c.key.clone()));
        found.extend(
            free.iter()
                .flat_map(|c| [&c.before, &c.after].into_iter().flatten())
                .map(|h| h.item.mode.clone()),
        );
        let mut marked: Vec<InputKey> = inputs.iter().map(|c| c.key.clone()).collect();
        let layout = (before.layout != model.doc.flow_layout)
            .then(|| Box::new((before.layout.clone(), model.doc.flow_layout.clone())));
        let then = SideTables {
            obj_gen: &before.obj_gen,
            made_types: &before.made_types,
            bound_types: &before.bound_types,
        };
        let now = SideTables {
            obj_gen: &model.obj_gen,
            made_types: &model.made_types,
            bound_types: &model.bound_types,
        };
        let tables = boxes
            .iter()
            .map(|c| (c.key.clone(), (then.of(&c.key), now.of(&c.key))))
            .collect();
        if !boxes.is_empty() {
            // The graph reads `doc.inputs`, which follow the lists.
            model.sync();
            let ids: HashSet<&str> = boxes.iter().map(|c| c.key.as_str()).collect();
            for (modes, keys) in [
                reaching(&before.into_profile(), &ids),
                reaching(&model.doc, &ids),
            ] {
                found.extend(modes);
                marked.extend(keys);
            }
        }
        Self {
            inputs,
            boxes,
            lanes,
            free,
            frames,
            leaders,
            guides,
            modes: each_once(found),
            marked: each_once(marked),
            tables,
            pruned: Vec::new(),
            made_modes: Vec::new(),
            outside: None,
            layout,
        }
    }

    /// A play in this direction (`back`: Undo) has boxes a mode delete pruned out of the change
    /// to let go of ([`ProfileModel::let_go_of_unheld`]); without, the play needs no graph.
    pub(super) fn lets_go(&self, back: bool) -> bool {
        self.pruned.iter().any(|(_, by_undo)| *by_undo == back)
    }

    /// Nothing changed.
    pub fn is_empty(&self) -> bool {
        self.inputs.is_empty()
            && self.boxes.is_empty()
            && self.made_modes.is_empty()
            && self.outside.is_none()
            && self.lanes.is_empty()
            && self.free.is_empty()
            && self.layout.is_none()
            && self.frames.is_empty()
            && self.leaders.is_empty()
            && self.guides.is_none()
    }

    /// `<flow-layout>` on one side (`back`: before), when the change changed it.
    fn layout_side(&self, back: bool) -> Option<&Option<Element>> {
        self.layout
            .as_deref()
            .map(|(before, after)| if back { before } else { after })
    }

    /// The modes the change names, each once: those of the inputs it changed, and those whose
    /// starts or lane boxes reach a box it changed, before or after. A change that names a mode
    /// that was deleted goes (16 S91).
    pub fn modes(&self) -> &[String] {
        &self.modes
    }

    /// The inputs the change names, each once: those it changed, and those whose starts reach a
    /// box it changed, before or after. The control API marks them "(by API)" in History (13 S7).
    pub fn inputs(&self) -> &[InputKey] {
        &self.marked
    }

    /// Only places changed (04 S49): nothing came or went, and each item reads the same without
    /// its `<place>`s. The central boxes (`<flow-layout>`) are places too: layout only.
    fn places_only(&self) -> bool {
        let same =
            |a: &Element, b: &Element| crate::flow::strip_places(a) == crate::flow::strip_places(b);
        let inputs = self.inputs.iter().all(|c| match (&c.before, &c.after) {
            (Some(a), Some(b)) => same(&input_element(&a.item), &input_element(&b.item)),
            _ => false,
        });
        inputs
            && self.made_modes.is_empty()
            && self.outside.is_none()
            && self.boxes.iter().all(|c| match (&c.before, &c.after) {
                (Some(a), Some(b)) => same(&a.item, &b.item),
                _ => false,
            })
    }

    /// The mode `mode` was deleted (04 S46; 16 S91), judged against `met`: the profile this
    /// change's play will meet (the profile now, with the Undo, or Redo, of every newer step that
    /// stays played on it: the lead, review-c-cleanup SF1). `now`: the side of the change the
    /// profile is at; the play puts back the other. False when the change can't be played any
    /// more: the delete took a box it changes (on its `now` side, not in `met`). Otherwise the
    /// parts the play can't put back go, the rest stays; true when something is left:
    /// - when the change names the mode: a part whose side put back names the mode (an input of
    ///   it, a box in its lane or whose settings name it), and a part the delete itself changed
    ///   (`changed`; an input of the mode, a box of its lane: the delete takes them). The side the
    ///   profile is at is only the profile (the lead, review-c-cleanup blocker 1);
    /// - for every change: a part whose play would connect to a box that won't be there (SF2),
    ///   then the box parts nothing would hold after the play.
    pub(super) fn forget_mode(
        &mut self,
        mode: &str,
        now: bool,
        met: &Profile,
        changed: &DeleteChanges,
    ) -> bool {
        let put = !now;
        let exists = |id: &str| met.action(id).is_some();
        let names = self.modes.iter().any(|m| m == mode);
        let count = self.inputs.len() + self.boxes.len();
        // The boxes the play would take away: one pruned out below is the let-go's to take.
        let takes_away: Vec<String> = self
            .boxes
            .iter()
            .filter(|c| c.side(put).is_none())
            .map(|c| c.key.clone())
            .collect();
        let mut dropped: HashSet<String> = HashSet::new();
        if names {
            let taken = self
                .boxes
                .iter()
                .any(|c| c.side(now).is_some() && !exists(&c.key));
            if taken {
                return false;
            }
            let in_mode = |h: Option<&Held<Input>>| h.is_some_and(|h| h.item.mode == mode);
            self.inputs.retain(|c| {
                !in_mode(c.side(put)) && !in_mode(c.side(now)) && !changed.inputs.contains(&c.key)
            });
            self.boxes.retain(|c| {
                let keep = !names_mode(c.side(put), mode)
                    && !in_lane(c.side(now), mode)
                    && !changed.boxes.contains(&c.key);
                if !keep {
                    dropped.insert(c.key.clone());
                }
                keep
            });
        }
        self.forget_loose_parts(now, &exists, &mut dropped);
        if names || self.inputs.len() + self.boxes.len() != count {
            self.forget_unheld_boxes(now, &exists, met, &mut dropped);
        }
        // The side tables of a box the step no longer puts back go with it (3.5: only the parts
        // that name the mode are dropped).
        let kept: HashSet<&str> = self.boxes.iter().map(|c| c.key.as_str()).collect();
        self.tables.retain(|id, _| kept.contains(id.as_str()));
        for key in takes_away
            .into_iter()
            .filter(|k| !kept.contains(k.as_str()))
        {
            if !self.pruned.iter().any(|(k, b)| *k == key && *b == put) {
                self.pruned.push((key, put));
            }
        }
        self.lanes.retain(|c| c.key != mode);
        self.free.retain(|c| {
            ![&c.before, &c.after]
                .into_iter()
                .flatten()
                .any(|h| h.item.mode == mode)
        });
        self.modes.retain(|m| m != mode);
        self.marked.retain(|k| k.mode != mode);
        // A made mode deleted since is no longer the change's to take out or put back.
        self.made_modes.retain(|m| m.name != mode);
        !self.is_empty()
    }

    /// After a mode delete (the lead, job 61 follow-up): a box part the play would put back where
    /// nothing would hold it afterwards (no start or lane box reaches it in the profile the play
    /// would leave, the step's own kept parts included: [`FlowGraph::held`]) goes too, with the
    /// parts whose play would connect to it, again until every box it puts back is held.
    fn forget_unheld_boxes(
        &mut self,
        now: bool,
        exists: &dyn Fn(&str) -> bool,
        profile: &Profile,
        dropped: &mut HashSet<String>,
    ) {
        let put = !now;
        loop {
            let held = self.held_after(profile, put);
            let lone: Vec<String> = self
                .boxes
                .iter()
                .filter(|c| c.side(put).is_some() && !held.contains(&c.key))
                .map(|c| c.key.clone())
                .collect();
            if lone.is_empty() {
                return;
            }
            self.boxes.retain(|c| !lone.contains(&c.key));
            dropped.extend(lone);
            self.forget_loose_parts(now, exists, dropped);
        }
    }

    /// The boxes the file would hold ([`FlowGraph::held`]) once side `put` of the change is played
    /// on `profile`.
    fn held_after(&self, profile: &Profile, put: bool) -> HashSet<String> {
        let mut after = Profile {
            inputs: profile.inputs.clone(),
            library: profile.library.clone(),
            ..Profile::default()
        };
        self.put_on(&mut after, put);
        FlowGraph::of(&after).held().into_iter().collect()
    }

    /// Side `put` of the change played on `profile` (its inputs and library only): the inputs and
    /// boxes it touched taken out, that side's put in. What a mode delete walks the list with
    /// (the profile an older step's play will meet).
    pub(super) fn put_on(&self, profile: &mut Profile, put: bool) {
        profile
            .inputs
            .retain(|i| !self.inputs.iter().any(|c| c.key.matches(i)));
        profile.inputs.extend(
            self.inputs
                .iter()
                .filter_map(|c| c.side(put))
                .map(|h| h.item.clone()),
        );
        profile.library.retain(|b| {
            b.attribute("id")
                .is_none_or(|id| !self.boxes.iter().any(|c| c.key == id))
        });
        profile.library.extend(
            self.boxes
                .iter()
                .filter_map(|c| c.side(put))
                .map(|h| h.item.clone()),
        );
        if let Some(side) = self.layout_side(put) {
            profile.flow_layout.clone_from(side);
        }
    }

    /// Part by part, as [`forget_mode`](Self::forget_mode) keeps a step while every box it changes
    /// is there (the lead, job 61 follow-up): a part whose play would add a connection to a box
    /// part just dropped (`dropped`) or to a box that wouldn't be there goes too, again until none
    /// is left to drop. `now`: the side the profile is at; the play puts back the other.
    fn forget_loose_parts(
        &mut self,
        now: bool,
        exists: &dyn Fn(&str) -> bool,
        dropped: &mut HashSet<String>,
    ) {
        let put = !now;
        loop {
            // A box part left decides whether its box is there after the play; else the library.
            let kept: HashMap<String, bool> = self
                .boxes
                .iter()
                .map(|c| (c.key.clone(), c.side(put).is_some()))
                .collect();
            let there = |id: &str| {
                !dropped.contains(id) && kept.get(id).copied().unwrap_or_else(|| exists(id))
            };
            let sound = |adds: Vec<BoxConnection>| adds.iter().all(|c| there(&c.to));
            let count = self.inputs.len() + self.boxes.len();
            self.inputs.retain(|c| {
                sound(added(
                    input_connections(c.side(put)),
                    input_connections(c.side(now)),
                ))
            });
            let mut loose = Vec::new();
            self.boxes.retain(|c| {
                let keep = sound(added(
                    box_connections(c.side(put)),
                    box_connections(c.side(now)),
                ));
                if !keep {
                    loose.push(c.key.clone());
                }
                keep
            });
            dropped.extend(loose);
            if self.inputs.len() + self.boxes.len() == count {
                return;
            }
        }
    }

    /// A mode was renamed (04 S44): the keys, the inputs, the modes and inputs named and (through
    /// `rename_box`, the change the rename made to every box of the library) the boxes follow, so
    /// the change still finds what it touched.
    pub fn rename_mode(&mut self, old: &str, new: &str, rename_box: &dyn Fn(&mut Element)) {
        for c in &mut self.inputs {
            if c.key.mode == old {
                new.clone_into(&mut c.key.mode);
            }
            for held in c.sides_mut().filter(|h| h.item.mode == old) {
                new.clone_into(&mut held.item.mode);
            }
        }
        for c in &mut self.boxes {
            for held in c.sides_mut() {
                rename_box(&mut held.item);
            }
        }
        for c in self.lanes.iter_mut().filter(|c| c.key == old) {
            new.clone_into(&mut c.key);
        }
        for c in &mut self.free {
            for held in c.sides_mut().filter(|h| h.item.mode == old) {
                new.clone_into(&mut held.item.mode);
            }
            if let Some(held) = c.before.as_ref().or(c.after.as_ref()) {
                c.key = flow::free_id(&held.item);
            }
        }
        if let Some(sides) = self.layout.as_deref_mut() {
            let (before, after) = sides;
            for layout in [before, after].into_iter().flatten() {
                crate::flow_layout::joined::rename_mode_in_layout(layout, old, new);
            }
        }
        rename_in(&mut self.modes, old, new);
        // A made mode renamed since still goes with the Undo (16 S198).
        for made in &mut self.made_modes {
            if made.name == old {
                new.clone_into(&mut made.name);
            }
            if made.parent.as_deref() == Some(old) {
                made.parent = Some(new.to_owned());
            }
        }
        for key in self.marked.iter_mut().filter(|k| k.mode == old) {
            new.clone_into(&mut key.mode);
        }
        self.marked = each_once(std::mem::take(&mut self.marked));
    }
}

impl ProfileModel {
    /// Runs `f` and gives back what it changed, recorded in no list: the capture the
    /// program-driven lists keep (the control API's journal, the plugin Applier; 16 S90; 13 S188),
    /// played back with [`play_change`](Self::play_change). A `record_step` inside `f` makes no
    /// step either: the change is the caller's.
    pub fn capture_change<R>(
        &mut self,
        f: impl FnOnce(&mut ProfileModel) -> R,
    ) -> (R, ModelChange) {
        let capturing = Capturing::start(&self.binding_undo.capturing);
        // The modes an insert makes are the outermost capture's (16 S198, the lead's D-3).
        let outermost = !capturing.was;
        if outermost {
            self.insert_made_modes.clear();
            self.insert_outside = None;
        }
        let before = Capture::of(self);
        let result = f(self);
        drop(capturing);
        let mut change = ModelChange::between(before, self);
        if outermost {
            change.made_modes = std::mem::take(&mut self.insert_made_modes);
            // ... and so is an insert's outside part (the lead's Q4 b).
            change.outside = self.insert_outside.take().map(Box::new);
        }
        (result, change)
    }

    /// The rollback of a refused write (the API's, the plugin Applier's failed make): one side
    /// of a captured change put back (`back`: how it was before), exactly the inputs and boxes it
    /// touched, each in its place, as [`Play::Rollback`] (the write never happened: a box it took
    /// away comes back as the same object, review-undo-four N6), and nothing else taken away.
    /// Refused while the profile is running unless only places changed (04 S49). Refused, with
    /// the profile left as it is, when one of them was changed since or a connection would be
    /// left to a box or start that isn't there ([`CANT_PUT_BACK`]), or when it would put an input
    /// or box back into a mode that is gone ("The mode '<name>' isn't in the profile.", 04 S48).
    pub fn play_change(&mut self, change: &ModelChange, back: bool) -> Result<(), Refusal> {
        if self.may_play(change, back)? {
            self.put_back_change(change, back, Play::Rollback);
        }
        Ok(())
    }

    /// The control API journal's and the plugin Applier's own Undo and Redo of a captured change
    /// (13 S70, S188): checked as [`play_change`](Self::play_change), played as an Undo or Redo
    /// ([`Play::UndoRedo`]), then a box a mode delete pruned out of the change that the play
    /// lets go of goes too, and `change` keeps it (16 S91: "a box nothing holds after the play
    /// goes"; the one owner of that rule, `let_go_of_unheld`, as for the person's Undo list; its
    /// scope, the lead's B1). The journal's other play puts it back; the Applier keeps no Redo.
    pub fn play_journal_change(
        &mut self,
        change: &mut ModelChange,
        back: bool,
    ) -> Result<(), Refusal> {
        if !self.may_play(change, back)? {
            return Ok(());
        }
        // N1: the graph only for a play that may let a box go, and after the checks.
        let held_before = change.lets_go(back).then(|| self.held_boxes());
        self.put_back_change(change, back, Play::UndoRedo);
        if let Some(held_before) = held_before {
            self.let_go_of_unheld(change, &held_before, back);
        }
        Ok(())
    }

    /// The checks of a program-driven play: Ok(false) when the change is empty (nothing to do).
    fn may_play(&self, change: &ModelChange, back: bool) -> Result<bool, Refusal> {
        if let Some(refusal) = self.lock_refusal(change.places_only()) {
            return Err(refusal);
        }
        if change.is_empty() {
            return Ok(false);
        }
        if let Err(not) = self.can_put_back(change, back) {
            log::warn!(target: "system", "Change not played: {}", not.why);
            return Err(not.refusal);
        }
        Ok(true)
    }

    /// One named step for the person's own edit: the boxes and inputs `f` changed, before and
    /// after. No change, no step; a Refusal, no step, and what `f` changed is put back. While the
    /// profile is running only [`StepKind::Move`] runs, and only places may change (04 S49); a
    /// Move that changed more than places while the profile is stopped is kept as a Wiring step,
    /// so it never plays through the lock. Inside another `record_step` or a `capture_change` it
    /// makes no step of its own: the outer one holds the edit (16 S89: one gesture, one step).
    /// Clears Redo (16 S91).
    pub fn record_step<R>(
        &mut self,
        place: StepPlace,
        kind: StepKind,
        label: &str,
        f: impl FnOnce(&mut ProfileModel) -> Result<R, Refusal>,
    ) -> Result<R, Refusal> {
        self.record(place, kind, label, None, f)
    }

    /// One step for one gesture that changes the profile and a page's own layout together: `f`'s
    /// change and `page`, played together. Undo checks the profile part can be put back and the
    /// place has a restore, puts the profile part back, then calls the restore with
    /// `page.before`; Redo plays it forward, then `page.after`. When either can't be played,
    /// nothing is: [`CANT_PUT_BACK`], or "The mode '<name>' isn't in the profile." when the
    /// profile part would go back into a mode that is gone (04 S48). `f` changed nothing: a page
    /// step alone (as [`push_page_step`](Self::push_page_step), passes_lock false). A layout
    /// that came back as it was (`page.before == page.after`) is no part of the step, its modes
    /// with it: a model step, answered [`UndoOutcome::Model`](super::UndoOutcome::Model). A
    /// Refusal: no step, the profile put back. The step's modes are the change's and
    /// `page.modes`. Refused while the profile is running (a [`StepKind::Move`] given here is
    /// kept as Wiring). Inside another capture it makes no step (as
    /// [`record_step`](Self::record_step)).
    pub fn record_step_with_page<R>(
        &mut self,
        place: StepPlace,
        kind: StepKind,
        label: &str,
        page: PagePart,
        f: impl FnOnce(&mut ProfileModel) -> Result<R, Refusal>,
    ) -> Result<R, Refusal> {
        let kind = if kind == StepKind::Move {
            StepKind::Wiring
        } else {
            kind
        };
        self.record(place, kind, label, Some(page), f)
    }

    /// [`record_step`](Self::record_step), with the page's part when the gesture has one.
    fn record<R>(
        &mut self,
        place: StepPlace,
        kind: StepKind,
        label: &str,
        page: Option<PagePart>,
        f: impl FnOnce(&mut ProfileModel) -> Result<R, Refusal>,
    ) -> Result<R, Refusal> {
        let moving = kind == StepKind::Move;
        if let Some(refusal) = self.lock_refusal(moving) {
            return Err(refusal);
        }
        let inside = self.binding_undo.capturing.load(Ordering::SeqCst);
        let (result, change) = self.capture_change(f);
        if change.is_empty() {
            if let (Ok(_), Some(page), false) = (&result, page, inside) {
                let PagePart {
                    device,
                    modes,
                    before,
                    after,
                } = page;
                self.push_page_step(place, device, label, modes, before, after, false);
            }
            return result;
        }
        let value = match result {
            Ok(value) => value,
            Err(refusal) => {
                self.put_back_change(&change, true, Play::Rollback);
                return Err(refusal);
            }
        };
        if inside {
            // Inside a capture the change is the caller's; an insert's outside part goes with it (the lead's Q4 b).
            // Only the insert's (place FlowEditor): a binding page's layout part keeps Stage 1's rule.
            if place == StepPlace::FlowEditor {
                if let Some(part) = page.filter(|p| p.before != p.after) {
                    self.insert_outside = Some(part);
                }
            }
            return Ok(value);
        }
        let kind = if moving && !change.places_only() {
            if self.edits_locked() {
                self.put_back_change(&change, true, Play::Rollback);
                log::info!(target: "system", "{EDIT_REFUSED_TEXT}");
                return Err(Refusal::running());
            }
            log::warn!(
                target: "system",
                "Undo step '{label}' changed more than places; it is kept as a wiring step"
            );
            StepKind::Wiring
        } else {
            kind
        };
        // A layout that came back as it was is no part of the step.
        let page = page.filter(|p| p.before != p.after);
        self.binding_undo.push(Step {
            label: label.to_owned(),
            place,
            change: Change::Model {
                kind,
                change: Box::new(change),
                page,
            },
        });
        Ok(value)
    }

    /// Why the change can't be played now (`back`: Undo), or `Ok`: every input and box it changed
    /// is as it left them, each one it puts back is in a mode the profile has, and no connection
    /// is left to a box or start that isn't there.
    pub(super) fn can_put_back(&self, change: &ModelChange, back: bool) -> Result<(), NotPlayed> {
        // A mode the change made itself is there for its Redo: the Redo puts it back first.
        let there = |mode: &str| {
            self.mode_exists(mode)
                || (!back
                    && change.made_modes.iter().any(|m| m.name == mode)
                    && !self.name_taken(mode, ""))
        };
        for c in &change.inputs {
            if self.input(&c.key) != c.side(!back).map(|h| &h.item) {
                let why = format!("{} was changed since", c.key.descriptor());
                return Err(NotPlayed::changed(why));
            }
            if let Some(held) = c.side(back).filter(|h| !there(&h.item.mode)) {
                return Err(NotPlayed::mode_gone(&held.item.mode));
            }
        }
        if change
            .layout_side(!back)
            .is_some_and(|side| *side != self.doc.flow_layout)
        {
            return Err(NotPlayed::changed(
                "the central boxes were changed since".to_owned(),
            ));
        }
        for c in &change.boxes {
            if self.doc.action(&c.key) != c.side(!back).map(|h| &h.item) {
                return Err(NotPlayed::changed(format!(
                    "the box {} was changed since",
                    c.key
                )));
            }
            let lane = c.side(back).and_then(|h| lane_of(&h.item));
            if let Some(lane) = lane.filter(|l| !there(&l.mode)) {
                return Err(NotPlayed::mode_gone(&lane.mode));
            }
        }
        for c in &change.lanes {
            if self.doc.lane_places.get(&c.key) != c.side(!back).map(|h| &h.item) {
                let why = format!("the inherited chip of {} was moved since", c.key);
                return Err(NotPlayed::changed(why));
            }
            if c.side(back).is_some() && !self.mode_exists(&c.key) {
                return Err(NotPlayed::mode_gone(&c.key));
            }
        }
        // GRID hook (D-16-NO-BANDS): the ruler guides as the other side left them.
        if let Some((before, after)) = &change.guides {
            if &self.doc.guides != if back { after } else { before } {
                return Err(NotPlayed::changed(
                    "the ruler guides were moved since".to_owned(),
                ));
            }
        }
        for c in &change.free {
            let now = self
                .doc
                .free_controls
                .iter()
                .find(|f| flow::free_id(f) == c.key);
            if now != c.side(!back).map(|h| &h.item) {
                let why = format!("the free control box {} was changed since", c.key);
                return Err(NotPlayed::changed(why));
            }
            if let Some(held) = c.side(back).filter(|h| !self.mode_exists(&h.item.mode)) {
                return Err(NotPlayed::mode_gone(&held.item.mode));
            }
        }
        for c in &change.frames {
            if self.frame(&c.key) != c.side(!back).map(|h| &h.item) {
                let why = format!("the frame {} was changed since", c.key);
                return Err(NotPlayed::changed(why));
            }
        }
        for c in &change.leaders {
            let now = self.doc.leaders.iter().find(|l| l.id == c.key);
            if now != c.side(!back).map(|h| &h.item) {
                let why = format!("the leader {} was changed since", c.key);
                return Err(NotPlayed::changed(why));
            }
        }
        self.leaves_no_loose_connection(change, back)
    }

    /// 05 S40; 16 S90: the side put back leaves no connection to a box or start that isn't there:
    /// no input or box outside the change connects to one it takes away (the control API
    /// connected to the box a step added), and no connection the play adds (one the item does not
    /// hold now) connects to one gone since. A connection the item already holds is not the
    /// play's: it stays as it is.
    fn leaves_no_loose_connection(
        &self,
        change: &ModelChange,
        back: bool,
    ) -> Result<(), NotPlayed> {
        let mut gone: HashSet<&str> = HashSet::new();
        let mut put: HashSet<&str> = HashSet::new();
        for c in &change.boxes {
            let ids = if c.side(back).is_some() {
                &mut put
            } else {
                &mut gone
            };
            ids.insert(c.key.as_str());
        }
        for c in &change.inputs {
            let then: HashSet<&str> = c
                .side(back)
                .into_iter()
                .flat_map(|h| starts_of(&h.item))
                .collect();
            let now = c.side(!back).into_iter().flat_map(|h| starts_of(&h.item));
            gone.extend(now.filter(|s| !then.contains(s)));
            put.extend(then);
        }
        let loose = |from: &str, to: &str| {
            NotPlayed::changed(format!("{from} connects to {to}, which wouldn't be there"))
        };
        if !gone.is_empty() {
            let touched = |i: &Input| change.inputs.iter().any(|c| c.key.matches(i));
            for input in self.inputs().filter(|i| !touched(i)) {
                for connection in input.bindings.iter().flat_map(|b| &b.connections) {
                    if gone.contains(connection.to.as_str()) {
                        return Err(loose(connection.from.as_str(), connection.to.as_str()));
                    }
                }
            }
            let boxes: HashSet<&str> = change.boxes.iter().map(|c| c.key.as_str()).collect();
            let outside = self
                .doc
                .library
                .iter()
                .filter(|b| b.attribute("id").is_none_or(|id| !boxes.contains(id)));
            for connection in outside.flat_map(connections_of) {
                if gone.contains(connection.to.as_str()) {
                    return Err(loose(connection.from.as_str(), connection.to.as_str()));
                }
            }
        }
        let here: HashSet<&str> = self
            .doc
            .library
            .iter()
            .filter_map(|b| b.attribute("id"))
            .chain(self.inputs().flat_map(starts_of))
            .collect();
        let there = |id: &str| put.contains(id) || (here.contains(id) && !gone.contains(id));
        // U-8: only the connections the play adds; one the item already holds stays as it is.
        let own = change
            .boxes
            .iter()
            .flat_map(|c| {
                added(
                    box_connections(c.side(back)),
                    box_connections(c.side(!back)),
                )
            })
            .chain(change.inputs.iter().flat_map(|c| {
                added(
                    input_connections(c.side(back)),
                    input_connections(c.side(!back)),
                )
            }));
        for connection in own {
            if !there(connection.to.as_str()) {
                return Err(loose(connection.from.as_str(), connection.to.as_str()));
            }
        }
        Ok(())
    }

    /// The boxes the profile holds now ([`FlowGraph::held`]).
    pub(super) fn held_boxes(&mut self) -> HashSet<String> {
        self.sync();
        FlowGraph::of(&self.doc).held().into_iter().collect()
    }

    /// 16 S91 (the user, spec pass 6: "a box nothing holds after the play goes", in its
    /// mode-delete sentence): after one side of `change` was played, a box a mode delete pruned
    /// out of the change (one this play would have taken away), or one only such a box holds, goes
    /// too when the play let go of it (held in `held_before`, held by nothing now, not one of the
    /// change's own boxes). The change keeps it as a part (`back`, an Undo: its `before` is none,
    /// its `after` the box as it was), so the other play puts it back with its side tables, and
    /// names the modes its settings name (S1, so a later mode delete judges it).
    /// Nothing else is taken (the lead, B1): a box that was there before the step, or that
    /// another list's step reconnects, stays.
    pub(super) fn let_go_of_unheld(
        &mut self,
        change: &mut ModelChange,
        held_before: &HashSet<String>,
        back: bool,
    ) {
        let pruned: Vec<String> = change
            .pruned
            .iter()
            .filter(|(_, by_undo)| *by_undo == back)
            .map(|(key, _)| key.clone())
            .collect();
        change.pruned.retain(|(_, by_undo)| *by_undo != back);
        if pruned.is_empty() {
            return;
        }
        let held = self.held_boxes();
        // B1: only the boxes a mode delete pruned out of the change, and what only they hold.
        let from: Vec<&str> = pruned.iter().map(String::as_str).collect();
        let scope: HashSet<String> = FlowGraph::of(&self.doc)
            .reach(&from)
            .into_iter()
            .chain(pruned.iter().cloned())
            .collect();
        let own: HashSet<&str> = change.boxes.iter().map(|c| c.key.as_str()).collect();
        let gone: Vec<(String, Held<Element>)> = self
            .doc
            .library
            .iter()
            .enumerate()
            .filter_map(|(at, b)| {
                let id = b.attribute("id")?;
                let let_go = scope.contains(id)
                    && held_before.contains(id)
                    && !held.contains(id)
                    && !own.contains(id);
                let_go.then(|| {
                    let item = b.clone();
                    (id.to_owned(), Held { at, item })
                })
            })
            .collect();
        if gone.is_empty() {
            return;
        }
        let tables = SideTables {
            obj_gen: &self.obj_gen,
            made_types: &self.made_types,
            bound_types: &self.bound_types,
        };
        for (key, held) in &gone {
            let had = tables.of(key);
            let (before, after, sides) = if back {
                (None, Some(held.clone()), (BoxTables::default(), had))
            } else {
                (Some(held.clone()), None, (had, BoxTables::default()))
            };
            change.tables.insert(key.clone(), sides);
            change.boxes.push(Changed {
                key: key.clone(),
                before,
                after,
            });
        }
        // S1: the change names what each box it now holds names (04 S46), so a later mode delete
        // judges that part too.
        let named = gone
            .iter()
            .flat_map(|(_, held)| action_registry::modes_named(&held.item));
        change.modes = each_once(
            std::mem::take(&mut change.modes)
                .into_iter()
                .chain(named)
                .collect(),
        );
        let ids: HashSet<String> = gone.into_iter().map(|(key, _)| key).collect();
        self.remove_boxes(&ids);
        self.note_edit();
    }

    /// Puts one side of the change back (`back`: before): the changed inputs and boxes go, then
    /// that side's come back in their places, lowest first, so the lists read as they did. Each
    /// changed box's side tables (U-12: the input type it was made with, the one its binding
    /// gave it) are that side's again. Its object generation: a [`Play::Rollback`] gives back the
    /// one it had (the refused edit never happened, U2-1); on an Undo or Redo a box put back where
    /// none is now, or over one of another type, is a new object, as `put_input` makes it. The
    /// modes the change made itself (an insert's, 16 S196, S198) are the one rule every list
    /// shares (the lead's D-4): a Redo puts them back first, an Undo or a rollback takes them out
    /// after the boxes, each only when nothing names it then (`take_made_modes_out`).
    pub(super) fn put_back_change(&mut self, change: &ModelChange, back: bool, play: Play) {
        if !back {
            self.put_made_modes_back(&change.made_modes);
            self.play_outside(change, back);
        }
        let fresh: Vec<&str> = change
            .boxes
            .iter()
            .filter(|c| {
                c.side(back).is_some_and(|h| {
                    let now = self.doc.action(&c.key);
                    !now.is_some_and(|b| b.attribute("type") == h.item.attribute("type"))
                })
            })
            .map(|c| c.key.as_str())
            .collect();
        for (id, (before, after)) in &change.tables {
            let side = if back { before } else { after };
            put_entry(&mut self.made_types, id, side.made);
            put_entry(&mut self.bound_types, id, side.bound);
            if play == Play::Rollback {
                put_entry(&mut self.obj_gen, id, side.generation);
            }
        }
        if play == Play::UndoRedo {
            for id in fresh {
                self.new_object(id);
            }
        }
        for c in &change.inputs {
            for (_, items) in &mut self.groups {
                items.retain(|i| !c.key.matches(i));
            }
        }
        let mut inputs: Vec<(&InputKey, &Held<Input>)> = change
            .inputs
            .iter()
            .filter_map(|c| c.side(back).map(|h| (&c.key, h)))
            .collect();
        inputs.sort_by_key(|(_, h)| h.at);
        for (key, held) in inputs {
            let items = self.group_mut(&key.device_id);
            items.insert(held.at.min(items.len()), held.item.clone());
        }
        for c in &change.boxes {
            self.doc
                .library
                .retain(|b| b.attribute("id") != Some(c.key.as_str()));
        }
        let mut boxes: Vec<&Held<Element>> =
            change.boxes.iter().filter_map(|c| c.side(back)).collect();
        boxes.sort_by_key(|h| h.at);
        for held in boxes {
            let at = held.at.min(self.doc.library.len());
            self.doc.library.insert(at, held.item.clone());
        }
        for c in &change.lanes {
            match c.side(back) {
                Some(held) => self.doc.lane_places.insert(c.key.clone(), held.item),
                None => self.doc.lane_places.remove(&c.key),
            };
        }
        // GRID hook (D-16-NO-BANDS): the ruler guides of the side played.
        if let Some((before, after)) = &change.guides {
            self.doc.guides = if back { before } else { after }.clone();
        }
        self.doc
            .free_controls
            .retain(|f| !change.free.iter().any(|c| c.key == flow::free_id(f)));
        let mut free: Vec<&Held<FreeControl>> =
            change.free.iter().filter_map(|c| c.side(back)).collect();
        free.sort_by_key(|h| h.at);
        for held in free {
            let at = held.at.min(self.doc.free_controls.len());
            self.doc.free_controls.insert(at, held.item.clone());
        }
        self.doc
            .frames
            .retain(|f| !change.frames.iter().any(|c| c.key == f.id));
        let mut frames: Vec<&Held<Frame>> =
            change.frames.iter().filter_map(|c| c.side(back)).collect();
        frames.sort_by_key(|h| h.at);
        for held in frames {
            let at = held.at.min(self.doc.frames.len());
            self.doc.frames.insert(at, held.item.clone());
        }
        self.doc
            .leaders
            .retain(|l| !change.leaders.iter().any(|c| c.key == l.id));
        let mut leaders: Vec<&Held<LooseLeader>> =
            change.leaders.iter().filter_map(|c| c.side(back)).collect();
        leaders.sort_by_key(|h| h.at);
        for held in leaders {
            let at = held.at.min(self.doc.leaders.len());
            self.doc.leaders.insert(at, held.item.clone());
        }
        if let Some(side) = change.layout_side(back) {
            self.doc.flow_layout.clone_from(side);
        }
        if back {
            self.take_made_modes_out(&change.made_modes);
            self.play_outside(change, back);
        }
        self.sync();
        self.note_edit();
    }

    /// A captured insert's outside part (the lead's Q4 b): its side handed to the FlowEditor restore, which the
    /// insert registered on this model. None registered: one log line, and the profile part stands (it played).
    fn play_outside(&mut self, change: &ModelChange, back: bool) {
        let Some(part) = &change.outside else {
            return;
        };
        let state = if back { &part.before } else { &part.after };
        match self.binding_undo.restores.get_mut(&StepPlace::FlowEditor) {
            Some(restore) => restore(state),
            None => log::warn!(
                target: "system",
                "An insert's Logical Device and OSC part was not played: the Binding Flow Editor can't put it back"
            ),
        }
    }
}
