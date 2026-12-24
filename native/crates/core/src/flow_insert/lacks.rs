// SPDX-License-Identifier: GPL-3.0-only

//! The red mark of a box that names something the profile or this PC lacks (16 S196, S197;
//! 09 S200; contract D, D-Q12 a, words table D19-D23). The chart that shows it is the editor's;
//! this is the one rule and its words.

use crate::action_registry::modes_named;
use crate::file_refs::shown;
use crate::pack_refs::{refs_of, PackRef};
use crate::profile_model::actions::et_tostring;
use crate::profile_model::ProfileModel;
use crate::profile_xml::Element;
use serde_json::Value;

use super::plan_facts::PlanFacts;
use crate::device_pack::plan_lines;

/// The red mark's text for `action` (None: it names nothing missing). In this order, the first
/// that applies: a mode its Condition tests that the profile lacks (a Change Mode target is no
/// reason, 08 S149), a Logical Device input, an OSC input, an OSC target, a sound this PC lacks.
/// `facts` are gathered over the boxes being marked ([`PlanFacts::gather_boxes`]).
pub fn lacks(action: &Element, profile: &ProfileModel, facts: &PlanFacts) -> Option<String> {
    if action.attribute("type") == Some("condition") {
        if let Some(mode) = modes_named(action)
            .into_iter()
            .find(|m| !profile.has_mode_like(m))
        {
            return Some(format!(
                "The mode {mode} isn't in this profile. Add it, or change the test."
            ));
        }
    }
    refs_of(&et_tostring(action))
        .into_iter()
        .find_map(|found| lacks_ref(&found, facts))
}

fn lacks_ref(found: &PackRef, facts: &PlanFacts) -> Option<String> {
    match found {
        PackRef::Logical { uid, kind, number } => {
            // The same rule as `plan_lines::missing_logical` keeps them apart.
            let (kind, number, _) = facts.missing_logical.iter().find(|(k, n, u)| {
                (!uid.is_empty() && u == uid)
                    || (k == kind
                        && (n == number || *number == 0)
                        && (uid.is_empty() || u.is_empty()))
            })?;
            Some(format!(
                "The Logical Device has no {} {number}.",
                plan_lines::kind_word(kind)
            ))
        }
        PackRef::Osc { uid, kind, number } => {
            let row = facts.osc_missing.iter().find(|row| {
                let held = |key: &str| plan_lines::row_text(row, key);
                if uid.is_empty() {
                    held("type") == *kind && row.get("id").and_then(Value::as_i64) == Some(*number)
                } else {
                    held("uid") == *uid
                }
            })?;
            Some(format!(
                "OSC has no input {}.",
                PlanFacts::osc_input_name(row)
            ))
        }
        PackRef::OscTarget { id, name } => {
            let here = facts
                .osc_targets_here
                .iter()
                .any(|row| plan_lines::row_text(row, "id") == *id);
            let shown = if name.trim().is_empty() { id } else { name };
            (!here).then(|| format!("OSC has no target {shown}."))
        }
        PackRef::Sound(path) => facts
            .sounds_missing
            .contains(path)
            .then(|| format!("The sound {} isn't on this PC.", shown(path))),
        _ => None,
    }
}
