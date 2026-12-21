// SPDX-License-Identifier: GPL-3.0-only

//! `PackImport` as the Library's [`PackPort`].

use crate::library_copy::output_uses;
use crate::library_copy::ApplyAnswer;
use crate::library_copy::Choices;
use crate::library_copy::Onto;
use crate::library_copy::PackIds;
use crate::library_copy::PackPort;
use crate::library_copy::WirePlan;
use crate::library_made::Made;
use crate::library_made::TakenBack;
use crate::profile_model::Controls;
use crate::profile_model::ProfileModel;
use crate::references::axis_name_in;
use std::collections::BTreeSet;
use std::collections::HashSet;

use super::*;

// ---- the Library's port --------------------------------------------------------------

impl PackPort for PackImport<'_> {
    fn item_ids(&self, pack: &str) -> Result<PackIds, String> {
        item_ids(&self.load(pack)?)
    }

    fn readable(&self, pack: &str) -> Result<(), String> {
        self.load(pack).map(|_| ())
    }

    fn checked_ids(&self, pack: &str) -> Result<Controls, String> {
        let loaded = self.load(pack)?;
        let (b, a, h) = checked_ids(&loaded.doc);
        Ok(controls_of(&b, &a, &h))
    }

    fn axis_name(&self, pack: &str, number: i64) -> String {
        self.load(pack).map_or_else(
            |_| axis_name_in(&Doc::new(), number),
            |loaded| axis_name_in(&loaded.doc, number),
        )
    }

    fn plan_wires(
        &self,
        pack: &str,
        wires: &[String],
        limits: Option<&Controls>,
        onto: &Onto<'_>,
        profile: Option<&ProfileModel>,
    ) -> Result<WirePlan, String> {
        let bytes = std::fs::read(pack).map_err(|e| read_failure(&e, pack))?;
        let mut loaded = read_zip(&bytes)?;
        let chosen: HashSet<String> = wires.iter().cloned().collect();
        let mut plan = PackImport::plan_wires(self, &loaded, &chosen, limits);
        let outputs = output_uses(&plan.actions, onto.choices, self.world);
        // What it does here is said of the outputs it would send to.
        let put = Choices {
            outputs: outputs
                .iter()
                .map(|o| (o.name.clone(), o.to.clone()))
                .collect(),
            ..Choices::default()
        };
        if outputs.iter().any(|o| o.to != o.name) {
            loaded = read_zip(&put.on_outputs(bytes)?)?;
            plan = PackImport::plan_wires(self, &loaded, &chosen, limits);
        }
        let mut makes_modes: Vec<String> = Vec::new();
        if let Some(open) = profile {
            let (here, tree) = match_modes(open, &plan, &tree_of(&loaded.wires));
            for mode in &here.modes {
                // Its parents come with it (`ensure_modes`).
                let mut at = mode.clone();
                while !at.is_empty() && !open.mode_exists(&at) && !makes_modes.contains(&at) {
                    makes_modes.push(at.clone());
                    let parent = tree_get(&tree, &at).unwrap_or_default().to_owned();
                    if !here.modes.contains(&parent) && tree_get(&tree, &parent).is_none() {
                        break;
                    }
                    at = parent;
                }
            }
        }
        let labels = |rows: &[Doc], keys: [&str; 2]| -> Vec<String> {
            rows.iter()
                .map(|row| first_text(&keys.map(|key| row.get(key))))
                .collect()
        };
        Ok(WirePlan {
            facts: self.facts(&loaded, &plan, &onto.selection(wires)),
            outputs,
            makes_modes,
            osc_inputs: labels(&plan.missing_osc, ["label", "uid"]),
            osc_targets: labels(&plan.osc_targets, ["name", "id"]),
            other_devices: self.other_device_names(&plan, onto.guid),
            left_out: plan.left_out,
            modes: plan.modes,
            counts: plan.counts.into_iter().collect(),
            missing_logical: plan.missing_logical,
        })
    }

    fn device_limits(&self, guid: &str) -> Option<Controls> {
        self.target_limits(guid)
    }

    fn apply(
        &self,
        pack: &str,
        own: &str,
        items: &[String],
        profile: Option<&mut ProfileModel>,
        fresh: bool,
        onto: &Onto<'_>,
    ) -> ApplyAnswer {
        let read = std::fs::read(pack)
            .map_err(|e| read_failure(&e, pack))
            .and_then(|bytes| onto.choices.on_outputs(bytes));
        let bytes = match read {
            Ok(b) => b,
            Err(error) => {
                return ApplyAnswer {
                    error,
                    ..ApplyAnswer::default()
                }
            }
        };
        let into = profile
            .as_deref()
            .and_then(ProfileModel::fpath)
            .map(|p| p.to_string_lossy().into_owned())
            .unwrap_or_default();
        let selection = onto.selection(items);
        let out = self.apply_zip(&bytes, own, &selection, profile, fresh, onto.guid);
        let made = Made::of(&out, &self.store.device_dir(own, onto.guid), &into);
        ApplyAnswer {
            ok: out.ok,
            error: out.error,
            report: out.report,
            made,
        }
    }

    fn used_by(&self, made: &Made, profile: &ProfileModel) -> BTreeSet<String> {
        made.used_by(profile, self.world)
    }

    fn changed_since(&self, made: &Made, used: &BTreeSet<String>) -> Vec<String> {
        made.changed_since(self.store, used)
    }

    fn take_back(&self, made: &Made, used: &BTreeSet<String>) -> TakenBack {
        made.take_back(used, self.store, self.world)
    }
}
