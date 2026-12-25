// SPDX-License-Identifier: GPL-3.0-only

//! Unbound items in the Binding Flow Editor (16 S62, S63, S106; the user, 2026-12-25, 64 a, 69 a,
//! 70 a): the option **Show Unbound Items** (the program's `flow-editor-show-unbound`, on by
//! default, read at each layout), the Setup tree's **Unbound** group and **Show on Map**. What is
//! unbound is `gremlin_core::flow_layout::unbound`'s one definition; this file only lists it,
//! names it and finds it again.

use gremlin_core::event::InputType;
use gremlin_core::flow::FlowGraph;
use gremlin_core::flow_layout::unbound::{self, Unbound};
use gremlin_core::profile_model::ProfileModel;
use gremlin_core::usages::UsageFacts;
use serde_json::{json, Map, Value};

use super::chart::Names;
use super::setup::{control_text, matches};
use super::{FlowEditor, Selection};

/// The program option's key (`optionsJson`, `setOption`).
pub const SHOW_UNBOUND: &str = "flow-editor-show-unbound";

/// The status bar's note for a drop that is made but not drawn (question 5 a).
pub const ADDED_UNBOUND: &str = "Added as an unbound item; Options › Show Unbound Items shows it.";

/// One row of the Unbound group: what the tree lists and `show_unbound_item` selects.
struct Row {
    id: String,
    kind: &'static str,
    name: String,
    mode: String,
    /// Its item ids, the group's head first.
    boxes: Vec<String>,
}

/// Every row, in the order the tree lists them: the boxes' groups, then the free control boxes.
fn rows(model: &ProfileModel, names: &Names) -> Vec<Row> {
    let doc = model.document();
    let graph = FlowGraph::of(doc);
    let found: Unbound = unbound::unbound(&graph, doc);
    let first_mode = model
        .mode_list()
        .first()
        .map_or_else(|| "Default".to_owned(), |m| m.name.clone());
    let mut out: Vec<Row> = unbound::groups(&graph, &found)
        .into_iter()
        .map(|group| {
            let head = group[0].clone();
            let mode = graph
                .lane(&head)
                .map(|lane| lane.mode.clone())
                .filter(|mode| model.mode_exists(mode))
                .unwrap_or_else(|| first_mode.clone());
            let (kind, name) = if group.len() == 1 {
                ("box", names.name(&head))
            } else {
                (
                    "flow",
                    format!("{} ({} boxes)", names.name(&head), group.len()),
                )
            };
            Row {
                id: format!("unbound/{head}"),
                kind,
                name,
                mode,
                boxes: group,
            }
        })
        .collect();
    for (id, free) in found.free.iter().zip(&doc.free_controls) {
        out.push(Row {
            id: format!("unbound/{id}"),
            kind: "control",
            name: names.name(id),
            mode: free.mode.clone(),
            boxes: vec![id.clone()],
        });
    }
    out
}

/// `setupJson`'s `"unbound"` (left out when nothing is unbound or Find leaves nothing): the
/// rows after Find, by mode in Manage Modes' order.
pub(super) fn group_json(
    model: &ProfileModel,
    facts: &dyn UsageFacts,
    find: &str,
) -> Option<Value> {
    let names = Names::new(model.document(), facts);
    let rows: Vec<Row> = rows(model, &names)
        .into_iter()
        .filter(|row| matches(find, &[&row.name]))
        .collect();
    if rows.is_empty() {
        return None;
    }
    let modes: Vec<Value> = model
        .mode_list()
        .iter()
        .filter_map(|mode| {
            let mine: Vec<&Row> = rows.iter().filter(|row| row.mode == mode.name).collect();
            (!mine.is_empty()).then(|| {
                json!({
                    "mode": mode.name,
                    "title": format!("{} ({})", mode.name, mine.len()),
                    "rows": mine.iter().map(|row| json!({
                        "id": row.id,
                        "kind": row.kind,
                        "name": row.name,
                        "boxes": row.boxes,
                    })).collect::<Vec<Value>>(),
                })
            })
        })
        .collect();
    Some(json!({"title": format!("Unbound ({})", rows.len()), "modes": modes}))
}

impl FlowEditor {
    /// Options › Show Unbound Items (69 a): the program's option, read at each layout so it is
    /// never a copy; on when it can't be read.
    pub fn show_unbound(&self) -> bool {
        self.env
            .option(SHOW_UNBOUND)
            .and_then(|value| value.as_bool())
            .unwrap_or(true)
    }

    /// `optionsJson`'s `flow-editor-show-unbound`.
    pub(super) fn unbound_options(&self, out: &mut Map<String, Value>) {
        out.insert(SHOW_UNBOUND.into(), json!(self.show_unbound()));
    }

    /// `setOption("flow-editor-show-unbound", true|false)`: kept for the program, never in the
    /// profile (the `internal` group: no History line); the map is drawn again at once.
    pub(super) fn set_show_unbound(&mut self, value: &Value) -> String {
        let Some(on) = value.as_bool() else {
            return self.refuse(format!("{SHOW_UNBOUND} is true or false."));
        };
        self.env.set_option(SHOW_UNBOUND, &json!(on));
        self.refresh();
        String::new()
    }

    /// `flowEditor.unbound.show {id}` (Show on Map): `id` is a Setup Unbound row's id
    /// (`unbound/<head box id>`) or a box's id. The group's boxes are selected, and the map shows
    /// them: when the view doesn't draw them (Show Unbound Items off) it switches to Show
    /// Everything first (the user, 2026-12-25: question 4 a). An unbound free control box shows
    /// its control.
    pub fn show_unbound_item(&mut self, id: &str) -> String {
        let wanted = id.strip_prefix("unbound/").unwrap_or(id).to_owned();
        let found = self.read(|model| {
            let doc = model.document();
            let graph = FlowGraph::of(doc);
            let found = unbound::unbound(&graph, doc);
            if let Some(at) = found.free.iter().position(|free| *free == wanted) {
                let free = &doc.free_controls[at];
                let kind = InputType::from_name(free.input_type.trim()).ok()?;
                let number = free.input_id.trim().parse::<i64>().ok()?;
                return Some(Found::Control(
                    free.device_id.clone(),
                    control_text(kind, number),
                    free.mode.clone(),
                ));
            }
            unbound::groups(&graph, &found)
                .into_iter()
                .find(|group| group.contains(&wanted))
                .map(Found::Boxes)
        });
        match found.flatten() {
            None => self.refuse(format!("No unbound item is called {id}.")),
            Some(Found::Control(device, control, mode)) => {
                let shown = self.show_control(&device, &control, &mode);
                let sentence = serde_json::from_str::<Value>(&shown)
                    .ok()
                    .and_then(|v| v["error"].as_str().map(str::to_owned))
                    .unwrap_or_default();
                if sentence.is_empty() {
                    format!("unbound/{wanted}").clone_into(&mut self.setup.selected);
                    sentence
                } else {
                    self.refuse(sentence)
                }
            }
            Some(Found::Boxes(group)) => {
                let drawn = self
                    .with_chart(|chart| group.iter().all(|id| chart.drawn.contains(id)))
                    .unwrap_or(false);
                if !drawn {
                    self.show_everything();
                }
                format!("unbound/{}", group[0]).clone_into(&mut self.setup.selected);
                self.selection = Selection {
                    boxes: group,
                    ..Selection::default()
                };
                String::new()
            }
        }
    }
}

/// What an id named.
enum Found {
    /// An unbound group's boxes, its head first.
    Boxes(Vec<String>),
    /// An unbound free control box's device, control text and mode.
    Control(String, String, String),
}
