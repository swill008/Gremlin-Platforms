// SPDX-License-Identifier: GPL-3.0-only

//! `output.first_claimed_output` (action_plugins' Map to vJoy start rule, the Condition's and
//! Macro's first vJoy output), over the output module's claims: [`AppOutputClaims`] is the
//! rule, [`ClaimSource`] what it reads (the engine's output module in the program, a fake in
//! tests).

use std::collections::BTreeSet;
use std::sync::{Arc, Weak};

use gremlin_core::event::InputType;
use gremlin_core::modules::{kind_of, Claim, Kind};
use gremlin_core::profile_model::VjoyInput;

use crate::editor_world::OutputClaims;
use crate::test_mode::Engine;

/// What the rule reads: the vJoy output modules' claims, the vJoy devices the program's
/// device list has as outputs, and what the driver has of each.
pub(crate) trait ClaimSource: Send + Sync {
    /// The vJoy output modules' claims by vJoy number, ascending (`output.vjoy_modules()`).
    fn modules(&self) -> Vec<(u32, Claim)>;
    /// The vJoy devices used as outputs, ascending (`device_initialization.output_vjoy_devices`).
    fn outputs(&self) -> Vec<u32>;
    /// The ids the vJoy driver has for the device and kind (`output.vjoy_driver_ids`).
    fn driver_ids(&self, vjoy_id: u32, kind: Kind) -> BTreeSet<u32>;
}

/// `output.first_claimed_output(kinds, exclude)`.
pub(crate) struct AppOutputClaims {
    source: Arc<dyn ClaimSource>,
}

impl AppOutputClaims {
    pub(crate) fn new(source: Arc<dyn ClaimSource>) -> Self {
        Self { source }
    }
}

impl OutputClaims for AppOutputClaims {
    /// (vJoy id, kind, input id) of the first output a vJoy output module claims: modules by
    /// vJoy number, kinds in the order given, ids ascending. Only vJoy devices used as outputs
    /// and only ids the driver has; any in `exclude` are passed over (05 S113, S115).
    fn first_claimed_output(
        &self,
        kinds: &[InputType],
        exclude: &[VjoyInput],
    ) -> Option<(i64, InputType, i64)> {
        let outputs = self.source.outputs();
        for (vjoy_id, claim) in self.source.modules() {
            if !outputs.contains(&vjoy_id) {
                continue;
            }
            for &input_type in kinds {
                // A kind with no claim bucket (a key, a mouse) has nothing to offer.
                let Some(kind) = kind_of(input_type).filter(|k| *k != Kind::Key) else {
                    continue;
                };
                let have = self.source.driver_ids(vjoy_id, kind);
                for input_id in claim.ids(kind) {
                    if !have.contains(&input_id) {
                        continue;
                    }
                    let (vjoy, id) = (i64::from(vjoy_id), i64::from(input_id));
                    if exclude.iter().any(|u| {
                        u.vjoy_id == vjoy && u.input_type == input_type && u.input_id == id
                    }) {
                        continue;
                    }
                    return Some((vjoy, input_type, id));
                }
            }
        }
        None
    }
}

/// The claims of the program's output module.
pub(crate) struct EngineClaims(Weak<Engine>);

impl EngineClaims {
    pub(crate) fn new(engine: &Arc<Engine>) -> Self {
        Self(Arc::downgrade(engine))
    }
}

impl ClaimSource for EngineClaims {
    fn modules(&self) -> Vec<(u32, Claim)> {
        self.0
            .upgrade()
            .map(|e| {
                e.vjoy_modules_with_claims()
                    .into_iter()
                    .map(|(id, _, claim)| (id, claim))
                    .collect()
            })
            .unwrap_or_default()
    }

    fn outputs(&self) -> Vec<u32> {
        self.0
            .upgrade()
            .map(|e| e.output_vjoy_ids())
            .unwrap_or_default()
    }

    fn driver_ids(&self, vjoy_id: u32, kind: Kind) -> BTreeSet<u32> {
        self.0
            .upgrade()
            .map(|e| e.vjoy_driver_ids(vjoy_id, kind))
            .unwrap_or_default()
    }
}

#[cfg(test)]
mod tests;
