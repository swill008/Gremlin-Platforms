// SPDX-License-Identifier: GPL-3.0-only

//! Change vJoy Output (10 S30-S33).

use super::*;

impl Copier<'_> {
    /// Bindings that would send to an output the target vJoy's output
    /// module doesn't claim (S31).
    pub(super) fn unclaimed(
        &self,
        profile: &ProfileModel,
        uid: &str,
        moves: &BTreeMap<i64, i64>,
    ) -> Vec<String> {
        let mut lines = Vec::new();
        for u in vjoy_actions(profile, uid) {
            let Some(&new) = moves.get(&u.vjoy) else {
                continue;
            };
            if !u.sends {
                continue;
            }
            let kind = kind_word(&u.kind);
            if kind.is_empty() || self.sticks.vjoy_allows(new, kind, u.number) {
                continue;
            }
            lines.push(format!(
                "{} would send to vJoy {new} {}, which vJoy {new}'s output module doesn't claim, so it would send nothing.",
                input_label(&u.item),
                crate::references::control_word("", kind, &u.number.to_string())
            ));
        }
        lines
    }

    /// User scripts whose variables or code name one of these vJoys.
    pub(super) fn scripts(&self, profile: &ProfileModel, numbers: &[i64]) -> Vec<String> {
        let mut lines = Vec::new();
        for node in profile
            .document()
            .scripts
            .elements()
            .filter(|e| e.tag == "script")
        {
            let mut name = String::new();
            let mut path_text = String::new();
            for prop in node.elements().filter(|e| e.tag == "property") {
                let which = prop
                    .child("name")
                    .and_then(Element::text)
                    .unwrap_or_default();
                let value = prop
                    .child("value")
                    .and_then(Element::text)
                    .unwrap_or_default();
                if which == "name" {
                    name = value;
                } else if which == "path" {
                    path_text = value;
                }
            }
            let mut ids = Vec::new();
            vjoy_number_ids(node, &mut ids);
            let mut hit: Vec<i64> = ids.into_iter().filter(|n| numbers.contains(n)).collect();
            let code = if path_text.is_empty() {
                String::new()
            } else {
                self.sticks.script_text(&path_text).unwrap_or_default()
            };
            for n in script_vjoy_numbers(&code) {
                if numbers.contains(&n) {
                    hit.push(n);
                }
            }
            hit.sort_unstable();
            hit.dedup();
            if !hit.is_empty() {
                let file_name = path_text
                    .rsplit(['/', '\\'])
                    .next()
                    .filter(|_| !path_text.is_empty())
                    .unwrap_or("")
                    .to_owned();
                let label = if !file_name.is_empty() && !name.is_empty() {
                    format!("{file_name} ({name})")
                } else if !file_name.is_empty() {
                    file_name
                } else {
                    name
                };
                lines.push(format!(
                    "The user script {label} names {}, and the program doesn't change scripts. Check it yourself.",
                    hit.iter()
                        .map(|n| format!("vJoy {n}"))
                        .collect::<Vec<_>>()
                        .join(", ")
                ));
            }
        }
        lines
    }

    /// `plan_output` (S30-S31): a row per vJoy the stick sends to, the other sticks on
    /// the target vJoys, and warnings.
    pub fn plan_output(
        &self,
        device_name: &str,
        guid: &str,
        moves: &BTreeMap<i64, i64>,
        swap_other: bool,
        profiles: &[String],
    ) -> OpResult {
        if !self.sticks.copyable(guid) {
            return OpResult::fail(built_in_refusal(device_name, "Change vJoy Output"));
        }
        let Some(uid) = uid(guid) else {
            return OpResult::fail(format!("{device_name} has no device id."));
        };
        let clean = clean_moves(moves);
        let back: BTreeMap<i64, i64> = clean.iter().map(|(o, n)| (*n, *o)).collect();
        let mut used: BTreeMap<i64, Vec<InputId>> = BTreeMap::new();
        let mut others: Vec<(String, OtherRow, Vec<InputId>)> = Vec::new();
        let mut warnings: Vec<String> = Vec::new();
        for path in profiles {
            let read = self.profiles.read(path, &mut |profile| {
                for u in vjoy_actions(profile, &uid) {
                    let set = used.entry(u.vjoy).or_default();
                    let k = input_key(&u.item, path);
                    if !set.contains(&k) {
                        set.push(k);
                    }
                }
                for other in profile.device_order() {
                    if other == uid || self.sticks.is_special(other) {
                        continue;
                    }
                    for u in vjoy_actions(profile, other) {
                        let Some(&to) = back.get(&u.vjoy) else {
                            continue;
                        };
                        let at = match others
                            .iter()
                            .position(|(g, r, _)| g == other && r.vjoy == u.vjoy)
                        {
                            Some(i) => i,
                            None => {
                                others.push((
                                    other.to_owned(),
                                    OtherRow {
                                        guid: other.to_owned(),
                                        name: self
                                            .sticks
                                            .device_name(other, &stored_name(profile, other)),
                                        vjoy: u.vjoy,
                                        to,
                                        inputs: 0,
                                    },
                                    Vec::new(),
                                ));
                                others.len() - 1
                            }
                        };
                        let k = input_key(&u.item, path);
                        if !others[at].2.contains(&k) {
                            others[at].2.push(k);
                        }
                    }
                }
                warnings.extend(self.unclaimed(profile, &uid, &clean));
                let mut numbers: Vec<i64> = clean.keys().copied().collect();
                if swap_other {
                    numbers.extend(back.keys().copied());
                    for other in profile.device_order() {
                        if other != uid && !self.sticks.is_special(other) {
                            warnings.extend(self.unclaimed(profile, other, &back));
                        }
                    }
                }
                warnings.extend(self.scripts(profile, &numbers));
            });
            if let Err(why) = read {
                warnings.push(format!("{why} It will be left as it is."));
            }
        }
        let rows = used
            .iter()
            .map(|(&number, set)| {
                let to = clean.get(&number).copied().unwrap_or(number);
                OutputRow {
                    vjoy: number,
                    inputs: set.len(),
                    to,
                    changes: to != number,
                    text: if to != number { "changes" } else { "stays" }.to_owned(),
                }
            })
            .collect();
        let mut other_rows: Vec<OtherRow> = others
            .into_iter()
            .map(|(_, mut row, set)| {
                row.inputs = set.len();
                row
            })
            .collect();
        other_rows.sort_by(|a, b| (a.vjoy, &a.name).cmp(&(b.vjoy, &b.name)));
        let mut out = OpResult {
            ok: true,
            rows,
            others: other_rows,
            moves: clean.clone(),
            warnings: dedupe(warnings),
            ..OpResult::default()
        };
        if clean.is_empty() {
            out.notes
                .push("Nothing changes, because every vJoy stays where it is.".to_owned());
        }
        out
    }

    /// The device's inputs that send to a moved vJoy are put back
    /// with every action that names a moved vJoy renumbered (Map to vJoy, Macro steps, vJoy
    /// Conditions, nested ones too). Returns how many.
    fn retarget_inputs(
        &self,
        profile: &mut ProfileModel,
        uid: &str,
        moves: &BTreeMap<i64, i64>,
    ) -> Result<usize, String> {
        let mut items: Vec<Input> = Vec::new();
        for u in vjoy_actions(profile, uid) {
            if moves.contains_key(&u.vjoy) && !items.iter().any(|i| key_of(i) == key_of(&u.item)) {
                items.push(u.item);
            }
        }
        if items.is_empty() {
            return Ok(0);
        }
        let mut input_xml: Vec<String> = Vec::new();
        let mut action_map: Vec<(String, String)> = Vec::new();
        let mut snaps = Vec::new();
        for item in &items {
            let key = key_of(item);
            let Some(snap) = profile.input_snapshot(&key) else {
                continue;
            };
            input_xml.push(snap.input.clone());
            for block in &snap.actions {
                let id = parse_element(block)
                    .ok()
                    .and_then(|e| {
                        e.attribute("id")
                            .filter(|s| !s.is_empty())
                            .map(str::to_owned)
                    })
                    .unwrap_or_else(|| action_map.len().to_string());
                if !action_map.iter().any(|(k, _)| *k == id) {
                    action_map.push((id, block.clone()));
                }
            }
            snaps.push((key, snap));
        }
        let by = RefMoves {
            vjoys: moves.clone(),
            ..RefMoves::default()
        };
        let blocks: Vec<String> = action_map.iter().map(|(_, b)| rewrite(b, &by)).collect();
        let keys: Vec<InputKey> = items.iter().map(key_of).collect();
        profile.drop_inputs(uid, &keys);
        if let Err(e) =
            profile.add_inputs(uid, &input_xml, &blocks, &std::collections::HashSet::new())
        {
            // `library.change()` puts the profile back.
            for (key, snap) in &snaps {
                let _ = profile.put_input(key, Some(snap), false);
            }
            return Err(e.to_string());
        }
        Ok(items.len())
    }

    /// `change_output` (S30-S32): which vJoy the stick's Map to vJoy actions send to,
    /// and with `swap_other` the other sticks on the target vJoys the other way. Each
    /// stick that changes is autosaved first.
    pub fn change_output(
        &self,
        device_name: &str,
        guid: &str,
        moves: &BTreeMap<i64, i64>,
        swap_other: bool,
        profiles: &[String],
    ) -> OpResult {
        if !self.sticks.copyable(guid) {
            return OpResult::fail(built_in_refusal(device_name, "Change vJoy Output"));
        }
        if self.profiles.running() {
            return OpResult::fail(RUNNING);
        }
        let Some(uid) = uid(guid) else {
            return OpResult::fail(format!("{device_name} has no device id."));
        };
        let clean = clean_moves(moves);
        if clean.is_empty() {
            return OpResult::fail("Choose a vJoy to change to.");
        }
        if profiles.is_empty() {
            return OpResult::fail("Select at least one profile.");
        }
        let shown = {
            let s = self.lib.shown(device_name, guid);
            if s.is_empty() {
                device_name.to_owned()
            } else {
                s
            }
        };
        let back: BTreeMap<i64, i64> = clean.iter().map(|(o, n)| (*n, *o)).collect();
        let plan = self.plan_output(device_name, guid, &clean, swap_other, profiles);
        if !plan.ok {
            return plan;
        }
        let others: Vec<OtherRow> = if swap_other {
            plan.others.clone()
        } else {
            Vec::new()
        };
        let reason = format!(
            "Autosave: before Change vJoy Output ({})",
            moves_text(&clean)
        );
        let mut keys: Vec<String> = Vec::new();
        let mut sticks: Vec<(String, String)> = vec![(device_name.to_owned(), guid.to_owned())];
        for r in &others {
            let pair = (r.name.clone(), r.guid.clone());
            if !sticks.contains(&pair) {
                sticks.push(pair);
            }
        }
        for (name, stick_guid) in &sticks {
            match self.autosave(name, stick_guid, "output", &reason, profiles) {
                Ok(k) => keys.extend(k),
                Err(e) => return e,
            }
        }
        let other_ids: Vec<String> = sticks[1..].iter().filter_map(|(_, g)| uid_of(g)).collect();
        let label = format!("Change vJoy Output of {shown}");
        let done = self
            .profiles
            .batch(profiles, &label, &mut |profile, _open| {
                let count = match self.retarget_inputs(profile, &uid, &clean) {
                    Ok(c) => c,
                    Err(e) => return BatchAnswer::fail(e),
                };
                for other in &other_ids {
                    if let Err(e) = self.retarget_inputs(profile, other, &back) {
                        return BatchAnswer::fail(e);
                    }
                }
                let name = profile_name(
                    &profile
                        .fpath()
                        .map(|f| f.to_string_lossy().into_owned())
                        .unwrap_or_default(),
                );
                BatchAnswer::notes(vec![format!("{name}: {count} inputs of {shown} changed.")])
            });
        let mut out = OpResult::good();
        out.autosaves = keys.clone();
        out.changed = done.changed.clone();
        out.failed = done.failed.clone();
        out.notes.extend(done.notes.iter().cloned());
        out.warnings.extend(done.warnings.iter().cloned());
        for w in &plan.warnings {
            if !out.warnings.contains(w) {
                out.warnings.push(w.clone());
            }
        }
        if !done.ok {
            out.ok = false;
            out.error = if done.error.is_empty() {
                "None of the selected profiles could be changed.".to_owned()
            } else {
                done.error
            };
            return out;
        }
        let rec = self.record_change(
            "output",
            &keys,
            &format!("Change vJoy Output of {shown} ({})", moves_text(&clean)),
            None,
            false,
        );
        if !rec.ok {
            out.warnings.push(not_recorded(&rec.error));
        }
        out
    }
}
