// SPDX-License-Identifier: GPL-3.0-only

//! The chart's right-click rows that hold something for later, and the picks (LG17 78 a,
//! 79 a; 16 S386-S390): Cut, Copy and Paste Here of boxes; Copy Format and Paste Format of a
//! box's size; Copy Settings and Paste Settings between boxes of the same kind; Select Same
//! Kind; Show in Setup. What is held lives in the window (not the system clipboard) until it
//! closes. Each change is one named step on the one Undo list; a format is layout (a Move
//! step, it runs while the profile runs), the rest are wiring.

use gremlin_core::flow::{self, FlowGraph, Item, Lane, Place, SavedSize};
use gremlin_core::profile_model::{normalize_uuid, PastedBox, Refusal, StepKind};
use gremlin_core::profile_xml::Element;
use serde_json::{json, Value};

use super::{answer, FlowEditor};

pub const SELECT_BOXES: &str = "Select a box to copy.";
pub const NOTHING_HELD: &str = "Copy or cut a box first.";
pub const NO_FORMAT: &str = "Copy a box's format first.";
pub const NO_SETTINGS: &str = "Copy a box's settings first.";
pub const SAME_SETTINGS: &str = "Those boxes already have these settings.";
pub const NO_SAME_KIND: &str = "Select a box of the same kind as the one copied.";

/// What Cut or Copy holds for Paste Here: the boxes, each at its offset from the top-left of
/// the ones copied, and the step's name ("Key A" or "3 Boxes").
#[derive(Clone, Debug, Default)]
pub struct Held {
    boxes: Vec<PastedBox>,
    name: String,
}

/// The step names: "<verb> <name>" for one box, "<verb> <n> Boxes" for more.
fn step_name(verb: &str, names: &[String]) -> String {
    match names {
        [one] => format!("{verb} {one}"),
        more => format!("{verb} {} Boxes", more.len()),
    }
}

impl FlowEditor {
    /// The selected boxes that are plain boxes (not control boxes, gates, chips or central
    /// boxes), each with its drawn place: what Cut and Copy take.
    fn copied_boxes(&self) -> Vec<(String, Place)> {
        let picked = self.selection().boxes.clone();
        let places = self
            .with_chart(|c| {
                c.items
                    .iter()
                    .map(|(id, at, _)| (id.clone(), *at))
                    .collect::<Vec<_>>()
            })
            .unwrap_or_default();
        // A control box is a binding, not a library action.
        let plain = |id: &str| self.read(|m| m.action(id).is_some()).unwrap_or(false);
        places
            .into_iter()
            .filter(|(id, _)| picked.contains(id) && matches!(flow::item_of(id), Item::Box(_)))
            .filter(|(id, _)| plain(id))
            .collect()
    }

    /// Edit › Copy and the right-click Copy (78 a): the selected boxes are held for Paste Here
    /// with their settings, sizes and their places from each other. `{"copied": n}`.
    pub fn copy_selection(&mut self) -> String {
        let boxes = self.copied_boxes();
        if boxes.is_empty() {
            return self.refuse(SELECT_BOXES.to_owned());
        }
        let left = boxes.iter().map(|(_, at)| at.x).min().unwrap_or(0);
        let top = boxes.iter().map(|(_, at)| at.y).min().unwrap_or(0);
        let held = self
            .named(|m, n| {
                let names: Vec<String> = boxes.iter().map(|(id, _)| n.name(id)).collect();
                let copies = boxes
                    .iter()
                    .filter_map(|(id, at)| {
                        let element = m.action(id)?;
                        Some(PastedBox {
                            settings: flow::settings_of(element),
                            place: Place {
                                x: at.x - left,
                                y: at.y - top,
                            },
                            size: flow::size_of(element),
                            input: m.input_type_of(id),
                        })
                    })
                    .collect();
                Held {
                    boxes: copies,
                    name: step_name("", &names).trim_start().to_owned(),
                }
            })
            .unwrap_or_default();
        let n = held.boxes.len();
        self.held_boxes = Some(held);
        self.refusal.clear();
        json!({"copied": n}).to_string()
    }

    /// The right-click Cut (78 a): Copy, then the boxes are deleted, one step "Cut <name>".
    pub fn cut_selection(&mut self) -> String {
        let copied = self.copy_selection();
        if !self.refusal.is_empty() {
            return copied;
        }
        let ids: Vec<String> = self.copied_boxes().into_iter().map(|(id, _)| id).collect();
        let name = self
            .held_boxes
            .as_ref()
            .map(|h| h.name.clone())
            .unwrap_or_default();
        let result = self.edit(StepKind::Wiring, &format!("Cut {name}"), |m| {
            let refs: Vec<&str> = ids.iter().map(String::as_str).collect();
            m.delete_boxes(&refs, &[])
        });
        if result.is_ok() {
            self.selection.boxes.retain(|id| !ids.contains(id));
            return copied;
        }
        answer(result)
    }

    /// The right-click Paste Here (78 a): the held boxes, their top-left at (x, y) (a world
    /// point), in the status bar's mode and no binding (as a drop on empty map, 16 S66), one
    /// step "Paste <name>"; they are selected. `{"boxes": [ids]}`.
    pub fn paste_here(&mut self, x: i32, y: i32) -> String {
        let Some(held) = self.held_boxes.clone().filter(|h| !h.boxes.is_empty()) else {
            return self.refuse(NOTHING_HELD.to_owned());
        };
        let run = self.env.run_state();
        let lane = Lane {
            mode: self.status_mode(&run),
            binding: None,
        };
        let copies: Vec<PastedBox> = held
            .boxes
            .iter()
            .map(|b| PastedBox {
                place: Place {
                    x: x + b.place.x,
                    y: y + b.place.y,
                },
                ..b.clone()
            })
            .collect();
        let made = self.edit(StepKind::Wiring, &format!("Paste {}", held.name), |m| {
            m.paste_boxes(&copies, &lane)
        });
        match made {
            Ok(ids) => {
                self.selection = super::Selection {
                    boxes: ids.clone(),
                    ..super::Selection::default()
                };
                json!({"boxes": ids}).to_string()
            }
            Err(r) => r.0,
        }
    }

    /// What the window holds (`clipboard_json`): `{"boxes": n, "format": bool, "settings":
    /// kind or ""}`, for the rows Paste Here, Paste Format and Paste Settings.
    pub fn clipboard_json(&self) -> Value {
        json!({
            "boxes": self.held_boxes.as_ref().map_or(0, |h| h.boxes.len()),
            "format": self.held_size.is_some(),
            "settings": self
                .held_settings
                .as_ref()
                .and_then(|e| e.attribute("type"))
                .unwrap_or_default(),
        })
    }

    // ---- a box's format: its size (79 a) ----------------------------------------------------

    /// Copy Format on a box or control box (79 a): its drawn size is held for Paste Format.
    pub fn copy_box_format(&mut self, id: &str) -> String {
        let size = self
            .with_chart(|c| c.items.iter().find(|(i, _, _)| i == id).map(|(_, _, s)| *s))
            .flatten();
        let Some(size) = size.filter(|_| matches!(flow::item_of(id), Item::Box(_))) else {
            return self.refuse(format!("No box is named {id}."));
        };
        self.held_size = Some(SavedSize {
            w: Some(size.w),
            h: Some(size.h),
        });
        self.refusal.clear();
        String::new()
    }

    /// Paste Format (79 a): the held size on each box or control box of `ids` (a comma list),
    /// each where it is drawn, one Move step "Paste Format to <name>".
    pub fn paste_box_format(&mut self, ids: &str) -> String {
        let Some(size) = self.held_size else {
            return self.refuse(NO_FORMAT.to_owned());
        };
        let wanted: Vec<&str> = ids
            .split(',')
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .collect();
        let targets: Vec<(String, Place)> = self
            .with_chart(|c| {
                c.items
                    .iter()
                    .filter(|(id, _, _)| wanted.contains(&id.as_str()))
                    .filter(|(id, _, _)| matches!(flow::item_of(id), Item::Box(_)))
                    .map(|(id, at, _)| (id.clone(), *at))
                    .collect()
            })
            .unwrap_or_default();
        if targets.is_empty() {
            return self.refuse(super::sizes::SELECT_BOX.to_owned());
        }
        let names: Vec<String> = self
            .named(|_, n| targets.iter().map(|(id, _)| n.name(id)).collect())
            .unwrap_or_default();
        answer(
            self.edit(StepKind::Move, &step_name("Paste Format to", &names), |m| {
                for (id, at) in &targets {
                    m.resize_item(id, *at, size)?;
                }
                Ok(())
            }),
        )
    }

    // ---- a box's settings, between boxes of the same kind (79 a) ----------------------------

    /// Copy Settings on a box (79 a): its settings are held for Paste Settings.
    pub fn copy_box_settings(&mut self, id: &str) -> String {
        let element: Option<Element> = self.read(|m| m.action(id).cloned()).flatten();
        let Some(element) = element else {
            return self.refuse(format!("No box is named {id}."));
        };
        self.held_settings = Some(element);
        self.refusal.clear();
        String::new()
    }

    /// Paste Settings (79 a): the held settings on each box of `ids` (a comma list) of the same
    /// kind, each keeping its own label; one step "Paste Settings to <name>" or "… to 3 Boxes",
    /// which the status bar shows, so it says how many changed. `{"changed": n}`.
    pub fn paste_box_settings(&mut self, ids: &str) -> String {
        let Some(held) = self.held_settings.clone() else {
            return self.refuse(NO_SETTINGS.to_owned());
        };
        let wanted: Vec<&str> = ids
            .split(',')
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .collect();
        let kind = held.attribute("type").unwrap_or_default().to_owned();
        let same_kind = self
            .read(|m| {
                wanted
                    .iter()
                    .any(|id| m.action(id).and_then(|a| a.attribute("type")) == Some(kind.as_str()))
            })
            .unwrap_or(false);
        let changes = self
            .read(|m| m.pasted_settings(&held, &wanted))
            .unwrap_or_default();
        if changes.is_empty() {
            let why = if same_kind {
                SAME_SETTINGS
            } else {
                NO_SAME_KIND
            };
            return self.refuse(why.to_owned());
        }
        let names: Vec<String> = self
            .named(|_, n| changes.iter().map(|(id, _)| n.name(id)).collect())
            .unwrap_or_default();
        let n = changes.len();
        let result = self.edit(
            StepKind::Wiring,
            &step_name("Paste Settings to", &names),
            |m| {
                for (id, settings) in &changes {
                    m.set_box_settings(id, settings)?;
                }
                Ok::<(), Refusal>(())
            },
        );
        match result {
            Ok(()) => json!({"changed": n}).to_string(),
            Err(r) => r.0,
        }
    }

    // ---- picks (78 a) -----------------------------------------------------------------------

    /// Select Same Kind (78 a): every drawn item of the right-clicked item's kind (a box's
    /// action kind; control boxes; a Mode or a Claim gate; central boxes; free control boxes;
    /// inherited chips), the dim ones left out as Select All leaves them. `{"selected": n}`.
    pub fn select_same_kind(&mut self, id: &str) -> String {
        let kind_of = |id: &str| -> Option<String> {
            match flow::item_of(id) {
                Item::Box(b) => self
                    .read(|m| match m.action(b) {
                        Some(a) => Some(format!("box:{}", a.attribute("type").unwrap_or_default())),
                        None => FlowGraph::of(m.document())
                            .starts()
                            .iter()
                            .any(|s| s.start == b)
                            .then(|| "start".to_owned()),
                    })
                    .flatten(),
                Item::Gate { gate, .. } => Some(format!("gate:{gate:?}")),
                Item::Central { .. } => Some("central".to_owned()),
                Item::Free { .. } => Some("free".to_owned()),
                Item::Chip { .. } => Some("chip".to_owned()),
            }
        };
        let Some(kind) = kind_of(id) else {
            return self.refuse(format!("No box is named {id}."));
        };
        let drawn: Vec<String> = self
            .with_chart(|c| {
                c.items
                    .iter()
                    .map(|(i, _, _)| i.clone())
                    .filter(|i| !c.dim.contains(i))
                    .collect()
            })
            .unwrap_or_default();
        let mut boxes: Vec<String> = drawn
            .into_iter()
            .filter(|i| kind_of(i).as_deref() == Some(kind.as_str()))
            .collect();
        boxes.sort();
        boxes.dedup();
        let n = boxes.len();
        self.selection = super::Selection {
            boxes,
            ..super::Selection::default()
        };
        json!({"selected": n}).to_string()
    }

    /// Show in Setup (78 a): the control's row is picked in the Setup tree, which unfolds its
    /// device and group and scrolls to it; the map stays as it is (Pick in Setup shows the
    /// control instead). `row` is "<device>/<control>".
    pub fn show_in_setup(&mut self, row: &str) -> String {
        let Some((device, control)) = row.split_once('/').filter(|(_, c)| !c.is_empty()) else {
            return self.refuse(format!("No row {row}."));
        };
        self.setup.selected = format!("{}/{control}", normalize_uuid(device));
        self.refusal.clear();
        String::new()
    }
}
