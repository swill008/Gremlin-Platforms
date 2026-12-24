// SPDX-License-Identifier: GPL-3.0-only

//! The rows' small paths and hover pictures, for a batch of rows under one lock (16 S116-S122;
//! 05 S142; addendum D5, R8): one [`SummaryView`] and one [`FlowGraph`] over the open profile, the
//! gates' facts and R8's state (the active mode, paused) taken before the lock (R7).

use std::collections::HashMap;

use gremlin_core::binding_summary::{gates_in, RowPaths, SummaryView};
use gremlin_core::event::InputType;
use gremlin_core::flow::{BoxId, Lane, Place};
use gremlin_core::flow_layout::{lanes_of, lay_out, places_of, LayoutInput, Shown};
use gremlin_core::health::Facts;
use gremlin_core::profile_model::{normalize_uuid, ProfileModel};
use gremlin_core::profile_xml::Element;
use gremlin_core::usages::UsageFacts;
use serde_json::{json, Value};

use super::{core_id, RustLayoutProfile};
use crate::binding_pages::control_layout::RowPicture;

/// What a row with nothing to show has: no paths, no bindings.
fn empty_picture() -> RowPicture {
    let none = RowPaths {
        paths: Vec::new(),
        more: 0,
        all: Vec::new(),
    };
    RowPicture {
        paths: serde_json::to_value(none).unwrap_or(Value::Null),
        hover: json!({"bindings": []}),
    }
}

/// The text of a box's property.
fn prop(element: &Element, name: &str) -> Option<String> {
    element
        .elements()
        .filter(|e| e.tag == "property")
        .find(|p| p.child("name").and_then(Element::text).as_deref() == Some(name))
        .and_then(|p| p.child("value").and_then(Element::text))
}

/// A box's name on the chart: its label when it has one, else its kind's shown name.
fn box_name(element: &Element) -> String {
    prop(element, "action-label")
        .filter(|label| !label.trim().is_empty())
        .unwrap_or_else(|| {
            gremlin_core::action_registry::shown_name(element.attribute("type").unwrap_or(""))
        })
}

/// What one row's hover needs besides the profile: the facts and R8's state.
struct HoverEnv<'a> {
    facts: &'a dyn UsageFacts,
    active_mode: &'a str,
    paused: bool,
    placed: HashMap<BoxId, Place>,
    lanes: HashMap<BoxId, Lane>,
}

/// D5: `{"bindings": [{start, gates, boxes: [{id, kind, name, place}], connections: [{id, from,
/// point, to, order}]}]}` in the control's binding order; `{"bindings": []}` for a row with none.
fn hover_of(
    model: &ProfileModel,
    view: &SummaryView<'_>,
    env: &HoverEnv<'_>,
    device: &str,
    kind: InputType,
    id_text: &str,
    mode: &str,
) -> Value {
    let profile = view.profile();
    let input = profile.inputs.iter().find(|input| {
        input.mode == mode
            && input.input_type == kind.name()
            && input.input_id.trim() == id_text
            && normalize_uuid(&input.device_id) == device
    });
    let Some(input) = input else {
        return json!({"bindings": []});
    };
    let graph = view.graph();
    let mut bindings = Vec::new();
    for binding in &input.bindings {
        let Some(start) = graph.starts().iter().find(|s| s.start == binding.id) else {
            continue;
        };
        let gates = gates_in(
            graph,
            profile,
            start,
            env.facts as &dyn Facts,
            env.active_mode,
            env.paused,
        );
        let laid = lay_out(&LayoutInput {
            graph,
            modes: model.mode_list(),
            shown: Shown::Binding {
                start: binding.id.clone(),
            },
            placed: &env.placed,
            lanes: &env.lanes,
        });
        let reached = graph.reach(&[binding.id.as_str()]);
        let boxes: Vec<Value> = reached
            .iter()
            .filter_map(|id| {
                let element = view.box_of(id)?;
                let place = laid.places.get(id)?;
                Some(json!({
                    "id": id,
                    "kind": element.attribute("type").unwrap_or(""),
                    "name": box_name(element),
                    "place": {"x": place.x, "y": place.y},
                }))
            })
            .collect();
        let mut connections = Vec::new();
        for from in std::iter::once(&binding.id).chain(&reached) {
            for connection in graph.outs(from) {
                connections.push(json!({
                    "id": connection.id,
                    "from": connection.from,
                    "point": connection.point,
                    "to": connection.to,
                    "order": connection.order,
                }));
            }
        }
        bindings.push(json!({
            "start": binding.id,
            "gates": serde_json::to_value(gates).unwrap_or(Value::Null),
            "boxes": boxes,
            "connections": connections,
        }));
    }
    json!({"bindings": bindings})
}

impl RustLayoutProfile {
    /// Each row's small paths and hover picture in `mode`, in `rows`' order, under one lock.
    pub(super) fn pictures_of(
        &self,
        guid: &str,
        rows: &[(InputType, i64)],
        mode: &str,
    ) -> Vec<RowPicture> {
        let none = || rows.iter().map(|_| empty_picture()).collect::<Vec<_>>();
        let Some(facts) = self.world.facts() else {
            return none();
        };
        // R7, R8: the program is asked before the profile's lock.
        let active_mode = self.world.active_mode();
        let paused = self.world.paused();
        let device = normalize_uuid(guid);
        self.run(|model| {
            let profile = model.document();
            let view = SummaryView::of(profile);
            let env = HoverEnv {
                facts: facts.as_ref(),
                active_mode: &active_mode,
                paused,
                placed: places_of(profile),
                lanes: lanes_of(profile),
            };
            let rules = model.rules();
            rows.iter()
                .map(|(kind, id)| {
                    let text = core_id(*kind, *id).to_string();
                    let paths =
                        view.row_paths(facts.as_ref(), rules, &device, kind.name(), &text, mode);
                    RowPicture {
                        paths: serde_json::to_value(paths).unwrap_or(Value::Null),
                        hover: hover_of(model, &view, &env, &device, *kind, &text, mode),
                    }
                })
                .collect::<Vec<_>>()
        })
        .unwrap_or_else(none)
    }
}
