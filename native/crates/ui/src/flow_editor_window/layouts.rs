// SPDX-License-Identifier: GPL-3.0-only

//! Reset Layout, the four layouts and Default Layout (62 a, 63 a, 65 a; 16 S100): Arrange ›
//! Reset Layout and Layout ›, the same two rows in the map's and the Setup tree's right-click
//! menus, and Options › Default Layout. Each acts on what was asked for ([`FlowEditor::scope_ids`]):
//! the selection, everything, one control's paths, a Setup row's items.
//!
//! Reset Layout is one Undo step: the scope's sizes go back to automatic, the leaders with both
//! ends in it lose their spines, its band frames go, and every item in it is laid out again in
//! the Default Layout's shape. A layout does the same but keeps sizes and spines (33 a) and
//! uses the shape it is given. Leader styles and connections stay.

use std::collections::{HashMap, HashSet};

use gremlin_core::flow::{self, FlowGraph, Gate, Place};
use gremlin_core::flow_layout::{self, unbound, BandKind, LayoutInput, Preset, Size};
use gremlin_core::profile_model::{normalize_uuid, ProfileModel, StepKind};
use serde_json::{json, Map, Value};

use super::chart::{self, start_control, ViewOptions};
use super::setup::{device_name, held_name};
use super::{answer, FlowEditor, View};

/// `optionsJson`'s and `setOption`'s key of Options › Default Layout.
pub(super) const DEFAULT_LAYOUT: &str = "flow-editor-default-layout";

/// The refusal of a layout with nothing in its scope.
pub const NOTHING_TO_LAY_OUT: &str = "There's nothing to lay out here.";

/// What a layout is laid out from (the Tidy input, built once for Tidy, the layouts and Reset
/// Layout): `f` gets it, made from the model as it is now. The sizes are the saved ones, so a
/// layout after `reset_sizes` lays out by automatic ones.
pub(super) fn with_input<R>(
    m: &ProfileModel,
    view: &View,
    heights: &HashMap<String, i32>,
    options: ViewOptions,
    f: impl FnOnce(&LayoutInput) -> R,
) -> R {
    let placed = chart::kept_places(m);
    let doc = m.document();
    let graph = FlowGraph::of(doc);
    let lanes = flow_layout::lanes_of(doc);
    // The central boxes the person placed: a layout keeps off them (LEAD ADDENDUM 3, 2 a).
    let central = flow_layout::central::joined_rects(&graph, doc);
    let sizes = flow_layout::sizes_of(doc);
    f(&LayoutInput {
        graph: &graph,
        modes: m.mode_list(),
        shown: chart::shown_of(doc, view),
        placed: &placed,
        lanes: &lanes,
        heights,
        sizes: &sizes,
        central: &central,
        grid: m.new_item_grid(),
        preset: options.preset,
        unbound: options.unbound,
    })
}

/// The ids a scope names, each start with its two gates (a gate is laid out with its start).
fn with_gates(ids: Vec<String>, graph: &FlowGraph) -> Vec<String> {
    let starts: HashSet<&str> = graph.starts().iter().map(|s| s.start.as_str()).collect();
    let mut out: Vec<String> = Vec::new();
    for id in ids {
        if out.contains(&id) {
            continue;
        }
        if starts.contains(id.as_str()) {
            out.extend(Gate::ALL.map(|gate| flow::gate_id(&id, gate)));
        }
        out.push(id);
    }
    out
}

/// The starts of the controls `matches` accepts, and everything they cover.
fn paths_of(graph: &FlowGraph, matches: impl Fn(&flow::StartRef) -> bool) -> Vec<String> {
    let starts: Vec<&str> = graph
        .starts()
        .iter()
        .filter(|s| matches(s))
        .map(|s| s.start.as_str())
        .collect();
    let mut ids: Vec<String> = starts.iter().map(|s| (*s).to_owned()).collect();
    ids.extend(graph.covered_by(&starts));
    ids
}

/// What a scope names, as a model sees it: None is everything the view shows; Some the items.
fn resolve(m: &ProfileModel, scope: &Value, selection: &[String]) -> Option<Vec<String>> {
    let doc = m.document();
    let graph = FlowGraph::of(doc);
    let text = |v: &Value| v.as_str().map(str::to_owned);
    let ids = match scope {
        Value::Null => return selection_or_all(selection, &graph),
        Value::Object(map) if map.get("all") == Some(&Value::Bool(true)) => return None,
        Value::Object(map) => {
            if let Some(id) = map.get("box").and_then(Value::as_str) {
                let reaching = graph.starts_reaching(id);
                if reaching.is_empty() {
                    // An unbound box: its group of unbound boxes.
                    let found = unbound::unbound(&graph, doc);
                    unbound::groups(&graph, &found)
                        .into_iter()
                        .find(|group| group.iter().any(|b| b == id))
                        .unwrap_or_default()
                } else {
                    // Its control: every binding of it, in every mode.
                    paths_of(&graph, |s| {
                        reaching.iter().any(|r| {
                            normalize_uuid(&r.device) == normalize_uuid(&s.device)
                                && start_control(r) == start_control(s)
                        })
                    })
                }
            } else if let Some(list) = map.get("ids").and_then(Value::as_array) {
                list.iter().filter_map(text).collect()
            } else if let Some(list) = map.get("controls").and_then(Value::as_array) {
                let wanted: Vec<(String, String)> = list
                    .iter()
                    .filter_map(text)
                    .filter_map(|c| {
                        c.split_once('/')
                            .map(|(d, c)| (normalize_uuid(d), c.to_owned()))
                    })
                    .collect();
                paths_of(&graph, |s| {
                    wanted
                        .iter()
                        .any(|(d, c)| *d == normalize_uuid(&s.device) && *c == start_control(s))
                })
            } else if let Some(device) = map.get("device").and_then(Value::as_str) {
                let device = normalize_uuid(device);
                paths_of(&graph, |s| normalize_uuid(&s.device) == device)
            } else {
                Vec::new()
            }
        }
        _ => Vec::new(),
    };
    Some(with_gates(ids, &graph))
}

/// The selection when it holds anything, else everything (the Arrange menu).
fn selection_or_all(selection: &[String], graph: &FlowGraph) -> Option<Vec<String>> {
    (!selection.is_empty()).then(|| with_gates(selection.to_vec(), graph))
}

impl FlowEditor {
    /// Options › Default Layout: the program's option, read each time so it is never a copy;
    /// Left to Right when it can't be read.
    pub fn default_layout(&self) -> Preset {
        self.env
            .option(DEFAULT_LAYOUT)
            .and_then(|value| value.as_str().and_then(Preset::of_key))
            .unwrap_or_default()
    }

    /// `optionsJson`'s `flow-editor-default-layout`.
    pub(super) fn layout_options(&self, out: &mut Map<String, Value>) {
        out.insert(DEFAULT_LAYOUT.into(), json!(self.default_layout().key()));
    }

    /// `setOption("flow-editor-default-layout", "top-to-bottom")`: kept for the program, never
    /// in the profile (the `internal` group: no History line, no Undo step).
    pub(super) fn set_default_layout(&mut self, value: &Value) -> String {
        let Some(preset) = value.as_str().and_then(Preset::of_key) else {
            let keys: Vec<&str> = Preset::ALL.iter().map(|p| p.key()).collect();
            return self.refuse(format!("{DEFAULT_LAYOUT} is one of {}.", keys.join(", ")));
        };
        if self.default_layout() != preset {
            self.env.set_option(DEFAULT_LAYOUT, &json!(preset.key()));
        }
        String::new()
    }

    /// What the chart is made with besides the profile: unbound items (the Overview's Unbound
    /// check, else Show Unbound Items) and the Default Layout (65 a, 69 a; contract 2.4).
    pub fn view_options(&self) -> ViewOptions {
        ViewOptions {
            unbound: match &self.view {
                View::Overview { hidden } => !hidden.unbound,
                View::Control { .. } => self.show_unbound(),
            },
            preset: self.default_layout(),
        }
    }

    /// The items a scope names (contract 2.3): None is what the view shows. Refused with
    /// [`NOTHING_TO_LAY_OUT`] when the scope names no item.
    fn scope_ids(&self, scope: &str) -> Result<Option<Vec<String>>, String> {
        let text = scope.trim();
        let value: Value = if text.is_empty() {
            Value::Null
        } else {
            serde_json::from_str(text).map_err(|_| NOTHING_TO_LAY_OUT.to_owned())?
        };
        let selection = self.selection().boxes.clone();
        let named = self
            .read(|m| resolve(m, &value, &selection))
            .ok_or_else(|| NOTHING_TO_LAY_OUT.to_owned())?;
        match &named {
            Some(ids) if ids.is_empty() => Err(NOTHING_TO_LAY_OUT.to_owned()),
            None if self.with_chart(|c| c.items.is_empty()).unwrap_or(true) => {
                Err(NOTHING_TO_LAY_OUT.to_owned())
            }
            _ => Ok(named),
        }
    }

    /// `flowEditor.layout.apply {preset, scope?}` (Arrange › Layout ›, 63 a): the scope laid out
    /// in `preset`'s shape, sizes and spines kept; one Undo step, "Layout: Left to Right".
    pub fn apply_layout(&mut self, preset: &str, scope: &str) -> String {
        let Some(shape) = Preset::of_key(preset) else {
            return self.refuse(format!("There's no layout called {preset}."));
        };
        self.lay_out_scope(Some(shape), scope)
    }

    /// `flowEditor.layout.reset {scope?}` (Arrange › Reset Layout, 62 a): the scope's sizes
    /// automatic, its spines and band frames gone, every item in it laid out in the Default
    /// Layout's shape; one Undo step.
    pub fn reset_layout(&mut self, scope: &str) -> String {
        self.lay_out_scope(None, scope)
    }

    fn lay_out_scope(&mut self, preset: Option<Preset>, scope: &str) -> String {
        let which = match self.scope_ids(scope) {
            Ok(which) => which,
            Err(sentence) => return self.refuse(sentence),
        };
        let reset = preset.is_none();
        let options = ViewOptions {
            preset: preset.unwrap_or_else(|| self.default_layout()),
            ..self.view_options()
        };
        let label = preset.map_or_else(
            || "Reset Layout".to_owned(),
            |p| format!("Layout: {}", p.label()),
        );
        let view = self.view.clone();
        let known = self.known();
        let (heights, drawn) = self
            .with_chart(|c| (c.heights.clone(), c.items.clone()))
            .unwrap_or_default();
        answer(self.edit(StepKind::Move, &label, |m| {
            let graph = FlowGraph::of(m.document());
            // The items the layout touches: the scope, or everything drawn.
            let touched: Vec<(String, Place, Size)> = match &which {
                Some(ids) => drawn
                    .iter()
                    .filter(|(id, _, _)| ids.contains(id))
                    .cloned()
                    .collect(),
                None => drawn.clone(),
            };
            if reset {
                let sizable: Vec<String> = match &which {
                    Some(ids) => ids.iter().filter(|id| !is_chip(id)).cloned().collect(),
                    None => {
                        let ids: Vec<String> = drawn.iter().map(|(id, _, _)| id.clone()).collect();
                        with_gates(ids, &graph)
                            .into_iter()
                            .filter(|id| !is_chip(id))
                            .collect()
                    }
                };
                let refs: Vec<&str> = sizable.iter().map(String::as_str).collect();
                m.reset_sizes(&refs)?;
                clear_spines_in(m, &graph, which.as_deref(), &drawn)?;
            }
            // The band frames of this scope go; a Bands layout makes them again.
            let old: Vec<String> = m
                .frames()
                .iter()
                .filter(|f| f.band.is_some())
                .filter(|f| {
                    which.is_none() || touched.iter().any(|(_, at, size)| f.holds(*at, *size))
                })
                .map(|f| f.id.clone())
                .collect();
            for id in old {
                m.delete_frame(&id)?;
            }
            let ids: Option<Vec<&str>> = which
                .as_ref()
                .map(|w| w.iter().map(String::as_str).collect());
            let (places, bands) = with_input(m, &view, &heights, options, |input| {
                flow_layout::lay_out_preset(input, ids.as_deref())
            });
            let refs: Vec<(&str, Place)> = places.iter().map(|(id, p)| (id.as_str(), *p)).collect();
            m.move_boxes(&refs)?;
            for band in bands {
                let label = match band.band {
                    BandKind::Device => device_name(
                        known.facts(),
                        &band.label,
                        &held_name(m.document(), &band.label),
                    ),
                    BandKind::Mode => band.label.clone(),
                };
                let (x, y, w, h) = band.rect;
                m.add_frame(x, y, w, h, Some(&label), Some(band.band))?;
            }
            Ok(())
        }))
    }
}

fn is_chip(id: &str) -> bool {
    matches!(flow::item_of(id), flow::Item::Chip { .. })
}

/// Clears the spines of the leaders with both ends in scope: the connections between two items
/// of it and the leaders into the gates of its starts (a loose leader has a free end).
fn clear_spines_in(
    m: &mut ProfileModel,
    graph: &FlowGraph,
    which: Option<&[String]>,
    drawn: &[(String, Place, Size)],
) -> Result<(), gremlin_core::profile_model::Refusal> {
    let inside = |id: &str| match which {
        Some(ids) => ids.iter().any(|i| i == id),
        None => drawn.iter().any(|(item, _, _)| item == id),
    };
    let mut leaders: Vec<String> = Vec::new();
    for id in graph
        .boxes()
        .iter()
        .chain(graph.starts().iter().map(|s| &s.start))
    {
        if !inside(id) {
            continue;
        }
        for c in graph.outs(id) {
            if inside(&c.to) && !leaders.contains(&c.id) {
                leaders.push(c.id.clone());
            }
        }
    }
    if !leaders.is_empty() {
        let refs: Vec<&str> = leaders.iter().map(String::as_str).collect();
        m.clear_spines(&refs)?;
    }
    for start in graph.starts().iter().map(|s| s.start.as_str()) {
        if !inside(start) {
            continue;
        }
        let Some(held) = m.gate_leaders(start).cloned() else {
            continue;
        };
        for gate in Gate::ALL {
            let leader = held.get(gate);
            if leader.is_whole() && !leader.look.spines.is_empty() {
                let mut look = leader.look.clone();
                look.spines.clear();
                m.set_gate_look(start, gate, look)?;
            }
        }
    }
    Ok(())
}
