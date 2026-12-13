// SPDX-License-Identifier: GPL-3.0-only

//! What a new action's defaults take from the rest of the program (`ProfileEnv::logical_first`,
//! `vjoy_first`, `osc_first_target`): the Logical Device's first control of a type, the first
//! vJoy output device and its first axis, OSC's first target. Python read them from singletons
//! (`LogicalDevice()`, `device_initialization.output_vjoy_devices()`, OSC's file) when an
//! action was made.

use std::sync::{Arc, OnceLock};

use serde_json::Value;

use gremlin_core::event::InputType;
use gremlin_core::logical_device::LogicalDeviceRows;
use gremlin_core::modules::Kind;
use gremlin_core::owners::OscFilesOwner;

use super::claims::ClaimSource;

/// The three facts, as `ProfileEnv` asks them.
pub(crate) trait CreationFacts: Send + Sync {
    /// The Logical Device's first control of this type: (number, uid).
    fn logical_first(&self, kind: InputType) -> Option<(i64, String)>;
    /// The Logical Device's first control of this type, made first when it has none (Python
    /// `MapToLogicalDeviceData.create`: `logical.create(input_type)`).
    fn ensure_logical(&self, kind: InputType) -> Option<(i64, String)>;
    /// The first vJoy output device and its first axis number (None: no axis).
    fn vjoy_first(&self) -> Option<(i64, Option<i64>)>;
    /// OSC's first target: (id, name).
    fn osc_first_target(&self) -> Option<(String, String)>;
}

/// Where the program's [`CreationFacts`] are put once its owners exist: the open profile's env
/// is made before the Logical Device's and OSC's owners are, and asks the slot each time.
/// Until it is set a new action takes no first control (an owner that is not there).
#[derive(Clone, Default)]
pub(crate) struct CreationSlot(Arc<OnceLock<Arc<dyn CreationFacts>>>);

impl CreationSlot {
    /// Sets the facts; false when they were set already.
    pub(crate) fn set(&self, facts: Arc<dyn CreationFacts>) -> bool {
        self.0.set(facts).is_ok()
    }

    pub(crate) fn get(&self) -> Option<&Arc<dyn CreationFacts>> {
        self.0.get()
    }
}

/// The facts over the program's owners.
pub(crate) struct AppCreation {
    logical: Arc<LogicalDeviceRows>,
    claims: Arc<dyn ClaimSource>,
    osc_files: Arc<dyn OscFilesOwner>,
}

impl AppCreation {
    pub(crate) fn new(
        logical: Arc<LogicalDeviceRows>,
        claims: Arc<dyn ClaimSource>,
        osc_files: Arc<dyn OscFilesOwner>,
    ) -> Self {
        Self {
            logical,
            claims,
            osc_files,
        }
    }
}

fn text(value: Option<&Value>) -> String {
    match value {
        Some(Value::String(s)) => s.clone(),
        Some(Value::Null) | None => String::new(),
        Some(other) => other.to_string(),
    }
}

impl CreationFacts for AppCreation {
    fn logical_first(&self, kind: InputType) -> Option<(i64, String)> {
        let row = self.logical.inputs_of_type(&[kind]).into_iter().next()?;
        Some((row.id, row.uid))
    }

    fn ensure_logical(&self, kind: InputType) -> Option<(i64, String)> {
        if self.logical.inputs_of_type(&[kind]).is_empty() {
            self.logical
                .edit(|rows| rows.create(kind, None, None, "", "", None))
                .ok()?;
        }
        self.logical_first(kind)
    }

    fn vjoy_first(&self) -> Option<(i64, Option<i64>)> {
        let first = *self.claims.outputs().first()?;
        let axis = self
            .claims
            .driver_ids(first, Kind::Axis)
            .first()
            .map(|a| i64::from(*a));
        Some((i64::from(first), axis))
    }

    fn osc_first_target(&self) -> Option<(String, String)> {
        let targets = self.osc_files.read_targets().ok()?;
        let first = targets.first()?;
        Some((text(first.get("id")), text(first.get("name"))))
    }
}

#[cfg(test)]
mod tests;
