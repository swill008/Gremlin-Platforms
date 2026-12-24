// SPDX-License-Identifier: GPL-3.0-only

//! Health's Used twice check (01 S161): the same output, in the same mode of the same source,
//! sent by two or more different inputs.

use std::collections::{HashMap, HashSet};

use super::{Hits, Row, Target};
use crate::modules::guid_key;

/// The same output in the same mode of the same source sent by 2+ different inputs.
pub(super) fn used_twice(rows: &[Row]) -> Hits {
    type OutKey<'a> = (&'a str, &'a str, &'a str, &'a Target);
    type InKey = (String, String, String);
    let mut inputs: HashMap<OutKey, HashSet<InKey>> = HashMap::new();
    let mut sends: Vec<(usize, OutKey)> = Vec::new();
    for (i, row) in rows.iter().enumerate() {
        for reference in row.references.iter().filter(|r| r.role == "sends-output") {
            let key = (
                row.source.as_str(),
                row.source_path.as_str(),
                row.mode.as_str(),
                &reference.target,
            );
            inputs.entry(key).or_default().insert((
                guid_key(&row.device_guid),
                row.input_type.clone(),
                row.input_id.clone(),
            ));
            sends.push((i, key));
        }
    }
    let mut found = Hits::new();
    for (i, key) in sends {
        let count = inputs[&key].len();
        if count > 1 && !found.contains_key(&i) {
            let row = &rows[i];
            let shown = row
                .target_keys
                .iter()
                .zip(&row.targets)
                .find(|(k, _)| *k == key.3)
                .map_or("this output", |(_, t)| t.as_str());
            let mode = if row.mode.is_empty() {
                "Default"
            } else {
                &row.mode
            };
            found.insert(
                i,
                format!("{count} inputs send to {shown} in the {mode} mode."),
            );
        }
    }
    found
}
