// SPDX-License-Identifier: GPL-3.0-only

//! OSC's Module Setup Feedback section, Rust backend (J2-W3A; 09 D-09-OSC-FEEDBACK, S149):
//! [`FeedbackBackend`] over OSC's file owner, the address checker, and three ports for the
//! owners the Rust program has not built yet (the Logical Device's controls in memory, the
//! vJoy driver's devices, the profile's stateful actions). Python:
//! `rust_install._OscFeedbackBackend` with `osc_feedback_model.new_row`, `logical_choices`
//! and `_vjoy_ids`.

use std::sync::Arc;

use gremlin_core::notices::{Delivery, NoticeHub, SubscriptionId, Topic};
use gremlin_core::osc_files::{clean_feedback, find_companion_target, OscError, OscResult};
use gremlin_core::owners::{Doc, OscFilesOwner};
use gremlin_core::trace::Tracer;
use serde_json::{json, Value};

use super::osc_server::write_failed;
use crate::osc_feedback_window::{FeedbackBackend, Notice, WHO};
use crate::py_value::py_str;

/// `LogicalDevice().to_dict()["controls"]`: the Logical Device's controls in memory,
/// unsaved ones included (D-01-OWNER-NOTICES 5a).
pub trait LogicalControls: Send + Sync {
    fn controls(&self) -> Vec<Doc>;
}

/// `gremlin.modules.output.vjoy_ids()`: the vJoy devices set up in the driver; an Err is
/// the driver not answering.
pub trait VjoyIds: Send + Sync {
    fn ids(&self) -> Result<Vec<i64>, String>;
}

/// `action_state.stateful_actions(profile)` of the current profile: (action id, label),
/// sorted by label; `None` when no profile is loaded.
pub trait StatefulActions: Send + Sync {
    fn actions(&self) -> Option<Vec<(String, String)>>;
}

/// Tells every live model (`reload_all` / `logical_all`).
pub type Tell = Arc<dyn Fn(Told) + Send + Sync>;

/// What the hub's notices tell the models.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Told {
    /// Read OSC's file again.
    Reload,
    /// The Logical Device changed.
    Logical,
}

/// The notices that came in during the last call (the model's `take_notices`).
pub type TakeNotices = Arc<dyn Fn() -> Vec<Notice> + Send + Sync>;

pub struct RustOscFeedbackBackend {
    files: Arc<dyn OscFilesOwner>,
    logical: Arc<dyn LogicalControls>,
    vjoy: Arc<dyn VjoyIds>,
    actions: Arc<dyn StatefulActions>,
    tracer: Tracer,
    take: TakeNotices,
}

fn truthy(value: &Value) -> bool {
    match value {
        Value::Null => false,
        Value::Bool(b) => *b,
        Value::Number(n) => n.as_f64().is_none_or(|f| f != 0.0),
        Value::String(s) => !s.is_empty(),
        Value::Array(a) => !a.is_empty(),
        Value::Object(o) => !o.is_empty(),
    }
}

/// `str(row.get(key) or "")`.
fn text_or_empty(row: &Doc, key: &str) -> String {
    row.get(key)
        .filter(|v| truthy(v))
        .map(py_str)
        .unwrap_or_default()
}

impl RustOscFeedbackBackend {
    pub fn new(
        files: Arc<dyn OscFilesOwner>,
        logical: Arc<dyn LogicalControls>,
        vjoy: Arc<dyn VjoyIds>,
        actions: Arc<dyn StatefulActions>,
        tracer: Tracer,
        take: TakeNotices,
    ) -> Self {
        Self {
            files,
            logical,
            vjoy,
            actions,
            tracer,
            take,
        }
    }

    fn quietly<T>(slot: &str, result: OscResult<T>, default: T) -> T {
        result.unwrap_or_else(|e| {
            Self::raised(slot, &e);
            default
        })
    }

    /// A call that raised something that is not a written-file error.
    fn raised(slot: &str, error: &OscError) {
        match error {
            OscError::Overflow(why) => log::error!("{slot} raised: OverflowError: {why}"),
            OscError::Hook(why) => log::error!("{slot} raised: {why}"),
        }
    }

    /// Makes every live model read again on the hub's notices (`oscFeedbackChanged`,
    /// `oscServerSettingsChanged`, `oscDeviceReloaded`) and announce `changed` on
    /// `logicalDeviceModified`.
    pub fn subscribe(hub: &Arc<dyn NoticeHub>, tell: Tell) -> Vec<SubscriptionId> {
        [
            (Topic::OscFeedbackChanged, Told::Reload),
            (Topic::OscServerSettingsChanged, Told::Reload),
            (Topic::OscDeviceReloaded, Told::Reload),
            (Topic::LogicalDeviceModified, Told::Logical),
        ]
        .into_iter()
        .map(|(topic, told)| {
            let tell = Arc::clone(&tell);
            hub.subscribe(topic, Delivery::Auto, Arc::new(move |_| tell(told)))
        })
        .collect()
    }
}

impl FeedbackBackend for RustOscFeedbackBackend {
    fn take_notices(&self) -> Vec<Notice> {
        (self.take)()
    }

    fn read_server(&self) -> serde_json::Map<String, Value> {
        Self::quietly(
            "OscFeedbackModel.reload",
            self.files.read_server(),
            Doc::new(),
        )
    }

    fn read_feedback(&self) -> Vec<Doc> {
        Self::quietly(
            "OscFeedbackModel.reload",
            self.files.read_feedback(),
            Vec::new(),
        )
    }

    fn read_targets(&self) -> Vec<Doc> {
        Self::quietly(
            "OscFeedbackModel.reload",
            self.files.read_targets(),
            Vec::new(),
        )
    }

    fn write_server(&self, settings: &Doc) -> bool {
        match self.files.write_server(settings, WHO) {
            Ok(_) => true,
            Err(OscError::Hook(why)) => {
                write_failed(&self.tracer, "feedback settings", &why);
                false
            }
            Err(error) => {
                Self::raised("OscFeedbackModel.setSetting", &error);
                false
            }
        }
    }

    fn write_feedback(&self, rows: &[Doc]) -> bool {
        match self.files.write_feedback(rows, WHO) {
            Ok(_) => true,
            Err(OscError::Hook(why)) => {
                write_failed(&self.tracer, "feedback rows", &why);
                false
            }
            Err(error) => {
                Self::raised("OscFeedbackModel._write", &error);
                false
            }
        }
    }

    fn new_row(&self) -> Doc {
        let raw = json!([{
            "enabled": true,
            "source": {"kind": "mode", "device": null, "input": null},
            "target": gremlin_core::osc_files::REPLY,
            "address": "/gremlin/mode",
            "min": 0.0,
            "max": 1.0,
            "type": "auto",
        }]);
        let rows = clean_feedback(Some(&raw), &mut || self.files.new_id());
        Self::quietly("OscFeedbackModel.addRow", rows, Vec::new())
            .into_iter()
            .next()
            .unwrap_or_default()
    }

    fn check_pattern(&self, address: &str) -> String {
        // Outgoing addresses are exact (S149).
        gremlin_core::osc::check(address, false)
    }

    fn vjoy_ids(&self) -> Vec<i64> {
        let ids = self.vjoy.ids().unwrap_or_default();
        if ids.is_empty() {
            (1..=16).collect()
        } else {
            ids
        }
    }

    fn companion_target(&self, targets: &[Doc]) -> Option<String> {
        let found = match find_companion_target(targets) {
            Some(found) => found,
            // Same target as Module Setup's Add Companion (Output tab).
            None => match self.files.ensure_companion_target(WHO) {
                Ok(found) => found,
                Err(OscError::Hook(why)) => {
                    write_failed(&self.tracer, "Companion target", &why);
                    return None;
                }
                Err(error) => {
                    Self::raised("OscFeedbackModel.addTemplateRow", &error);
                    return None;
                }
            },
        };
        let id = found.get("id").map(py_str).unwrap_or_default();
        (!id.is_empty()).then_some(id)
    }

    fn logical_choices(&self) -> Vec<Value> {
        self.logical
            .controls()
            .iter()
            .filter_map(|control| {
                let uid = text_or_empty(control, "uid");
                if uid.is_empty() {
                    return None;
                }
                // `str(control.get("user-label") or control.get("label") or uid)`
                let name = [
                    text_or_empty(control, "user-label"),
                    text_or_empty(control, "label"),
                ]
                .into_iter()
                .find(|t| !t.is_empty())
                .unwrap_or_else(|| uid.clone());
                Some(json!({"value": uid, "text": name}))
            })
            .collect()
    }

    fn osc_choices(&self) -> Vec<Value> {
        let rows = Self::quietly(
            "OscFeedbackModel.oscChoices",
            self.files.read_inputs(),
            Vec::new(),
        );
        rows.iter()
            .filter_map(|row| {
                let uid = text_or_empty(row, "uid");
                if uid.is_empty() {
                    return None;
                }
                let label = text_or_empty(row, "label");
                let text = if label.is_empty() { uid.clone() } else { label };
                Some(json!({"value": uid, "text": text}))
            })
            .collect()
    }

    fn action_choices(&self) -> Vec<Value> {
        self.actions
            .actions()
            .unwrap_or_default()
            .into_iter()
            .map(|(id, label)| json!({"value": id, "text": label}))
            .collect()
    }
}

/// The program's wiring (J3): installs the backend and tells every live model on the hub's
/// notices.
#[cfg(feature = "qt_base")]
pub fn install(
    files: Arc<dyn OscFilesOwner>,
    logical: Arc<dyn LogicalControls>,
    vjoy: Arc<dyn VjoyIds>,
    actions: Arc<dyn StatefulActions>,
    tracer: Tracer,
    hub: &Arc<dyn NoticeHub>,
) -> Vec<SubscriptionId> {
    let take: TakeNotices = Arc::new(crate::osc_feedback_model::take_notices);
    crate::osc_feedback_window::set_backend(Arc::new(RustOscFeedbackBackend::new(
        files, logical, vjoy, actions, tracer, take,
    )));
    let tell: Tell = Arc::new(|told| match told {
        Told::Reload => crate::osc_feedback_model::reload_all(),
        Told::Logical => crate::osc_feedback_model::logical_all(),
    });
    RustOscFeedbackBackend::subscribe(hub, tell)
}

#[cfg(test)]
mod tests;
