// SPDX-License-Identifier: GPL-3.0-only

//! The rows' small paths and hover pictures, for a batch of rows under one lock (16 S116-S122;
//! 05 S142; addendum D5, R8): one [`SummaryView`] and one [`FlowGraph`] over the open profile, the
//! gates' facts and R8's state (the active mode, paused) taken before the lock (R7).

use gremlin_core::binding_summary::{RowPaths, SummaryView};
use gremlin_core::event::InputType;
use gremlin_core::flow::StartRef;
use gremlin_core::health::Facts;
use gremlin_core::profile_model::normalize_uuid;
use serde_json::{json, Value};

use super::{core_id, RustLayoutProfile};
use crate::binding_pages::control_layout::hover::PictureSource;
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

/// The starts of the control `kind` `id_text` of `device` in `mode`, in its binding order: what
/// the hover picture of its row is made from (16 S118).
fn starts_of_row(
    view: &SummaryView<'_>,
    device: &str,
    kind: InputType,
    id_text: &str,
    mode: &str,
) -> Vec<StartRef> {
    let Some(input) = view.profile().inputs.iter().find(|input| {
        input.mode == mode
            && input.input_type == kind.name()
            && input.input_id.trim() == id_text
            && normalize_uuid(&input.device_id) == device
    }) else {
        return Vec::new();
    };
    input
        .bindings
        .iter()
        .filter_map(|b| view.graph().starts().iter().find(|s| s.start == b.id))
        .cloned()
        .collect()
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
            // The hover picture has one owner: the rows' `hover` role (16 S121, D5).
            let source = PictureSource::new(
                profile,
                view.graph(),
                facts.as_ref() as &dyn Facts,
                &active_mode,
                paused,
            );
            let rules = model.rules();
            rows.iter()
                .map(|(kind, id)| {
                    let text = core_id(*kind, *id).to_string();
                    let paths =
                        view.row_paths(facts.as_ref(), rules, &device, kind.name(), &text, mode);
                    RowPicture {
                        paths: serde_json::to_value(paths).unwrap_or(Value::Null),
                        hover: source
                            .control_pictures(&starts_of_row(&view, &device, *kind, &text, mode)),
                    }
                })
                .collect::<Vec<_>>()
        })
        .unwrap_or_else(none)
    }
}
