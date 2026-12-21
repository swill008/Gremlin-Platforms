// SPDX-License-Identifier: GPL-3.0-only

//! The autosave plan and the autosave limits (S19).

use super::*;

impl Library {
    /// `autosave`'s checks (S16-S20): the trigger must be known; returns the
    /// parts to keep (`["setup"]` for a module file deleted, else all), the
    /// cleaned reason, whether profiles are used, and whether the device is
    /// marked deleted.
    pub fn autosave_plan(trigger: &str, reason: &str) -> Result<AutosavePlan, String> {
        if !TRIGGERS.contains(&trigger) {
            return Err(format!("Unknown autosave trigger {trigger:?}."));
        }
        let reason = clean(reason);
        Ok(AutosavePlan {
            parts: (trigger == "module_file").then(|| vec!["setup".to_owned()]),
            reason: if reason.is_empty() {
                "Autosave".to_owned()
            } else {
                reason
            },
            with_profiles: trigger != "module_file",
            mark_deleted: trigger == "deleted" || trigger == "module_file",
        })
    }

    /// `_apply_limits`: keeps the newest N autosaves per stick (S19); the
    /// user's own configurations, `keep_keys`, those a change going on needs, the active one and
    /// what the last change's Undo needs (its autosaves, the one that was active before it, the
    /// newest earlier contents of a replaced one) stay. The removed setups' files (relative).
    pub(super) fn apply_limits(
        &self,
        doc: &mut Map<String, Value>,
        keep_keys: Option<&HashSet<String>>,
    ) -> Vec<String> {
        let keep = match doc.get("settings").and_then(|s| s.get("keep")) {
            None => DEFAULT_KEEP,
            Some(v) => py_int(v).map_or(DEFAULT_KEEP, |k| k.max(1)),
        };
        let keep = usize::try_from(keep).unwrap_or(1);
        let mut kept: HashSet<String> = keep_keys.cloned().unwrap_or_default();
        kept.extend(lock(&self.needed).iter().cloned());
        if let Some(Value::Object(last)) = doc.get("lastChange") {
            if let Some(Value::Array(a)) = last.get("autosaves") {
                kept.extend(
                    a.iter()
                        .map(|v| v.as_str().map_or_else(|| v.to_string(), str::to_owned)),
                );
            }
            let was = last
                .get("detail")
                .and_then(|d| d.get("active")?.get("from")?.get("setup")?.as_str());
            kept.extend(was.map(str::to_owned));
        }
        // The active one stays (S82).
        kept.extend(
            devices_of(doc)
                .iter()
                .filter_map(active_of)
                .map(|a| a.setup),
        );
        let mut gone = Vec::new();
        let Some(Value::Array(devs)) = doc.get_mut("devices") else {
            return gone;
        };
        for rec in devs.iter_mut() {
            let setups: Vec<Value> = setups_of(rec).to_vec();
            let autos: Vec<Value> = setups
                .iter()
                .filter(|s| st(s, "origin") == "autosave" && !truthy(s.get("own")))
                .cloned()
                .collect();
            let ordered = newest_first(&autos);
            let held = ordered.iter().find(|s| s.get("replaced").is_some());
            kept.extend(held.map(|s| st(s, "key")));
            let drop: Vec<String> = ordered
                .iter()
                .skip(keep)
                .map(|s| st(s, "key"))
                .filter(|k| !kept.contains(k))
                .collect();
            if drop.is_empty() {
                continue;
            }
            let mut left = Vec::new();
            for setup in setups {
                let is_auto = st(&setup, "origin") == "autosave" && !truthy(setup.get("own"));
                if is_auto && drop.contains(&st(&setup, "key")) {
                    gone.push(st(&setup, "file"));
                } else {
                    left.push(setup);
                }
            }
            if let Some(o) = rec.as_object_mut() {
                o.insert("setups".into(), Value::Array(left));
            }
        }
        gone
    }
}
