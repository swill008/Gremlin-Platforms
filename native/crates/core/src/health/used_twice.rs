// SPDX-License-Identifier: GPL-3.0-only

//! Used twice, the one owner of the "used" rule (01 S161, S275; 16 S264): the same output, in
//! the same mode of the same source, sent by two or more different inputs. Health's Used twice
//! check, the Binding Flow Editor's vJoy list (its "used" rows, 16 S327) and hint 3 read these
//! groups, so they can't disagree.
//!
//! Only the outputs where the last write wins are counted ([`counted_by_hint`], G-Q1 b and Q8 a):
//! vJoy, Xbox and Logical Device outputs. Keys, mouse buttons and motion, OSC and a Macro's
//! joystick step are not: two of them to one output don't overwrite each other.

use std::collections::{HashMap, HashSet};

use super::{Hits, Row, Target};
use crate::event::UUID_LOGICAL_DEVICE;
use crate::modules::guid_key;

#[cfg(test)]
mod tests;

/// One counted output in use in one mode of one source, and the rows that send to it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UsedTwice {
    /// The row's mode (the child mode for an inherited row).
    pub mode: String,
    pub target: Target,
    /// The target's text, as Health's sentence names it.
    pub shown: String,
    /// Indexes into the rows given, in their order; `rows[i].path[0]` is the box's id.
    pub rows: Vec<usize>,
}

/// G-Q1 b and Q8 a: vJoy, Xbox and Logical Device outputs count; keys, mouse buttons and
/// motion, OSC (a Send OSC target, a Macro's OSC step) and a Macro's joystick step don't.
pub fn counted_by_hint(target: &Target) -> bool {
    match target {
        Target::Vjoy(..) | Target::Xbox(..) => true,
        Target::Input(device, ..) => guid_key(device) == guid_key(UUID_LOGICAL_DEVICE),
        Target::OscOut(..) | Target::Mouse(_) | Target::Profile(_) => false,
    }
}

/// Every counted output in use: one group per (source, source path, mode, output), in the order
/// the rows first send to it, kept when at least one input sends to it.
pub fn outputs_in_use(rows: &[Row]) -> Vec<UsedTwice> {
    grouped(rows).0
}

/// The groups of [`outputs_in_use`] with two or more different inputs (device, input type,
/// input id): Used twice.
pub fn used_twice_groups(rows: &[Row]) -> Vec<UsedTwice> {
    outputs_in_use(rows)
        .into_iter()
        .filter(|group| inputs_of(group, rows) > 1)
        .collect()
}

/// Health's check, from the groups: each row of a Used twice group gets the sentence of the
/// first output it sends to that is used twice ("<n> inputs send to <output> in the <mode>
/// mode.").
pub(super) fn used_twice(rows: &[Row]) -> Hits {
    let (groups, sends) = grouped(rows);
    let counts: Vec<usize> = groups.iter().map(|group| inputs_of(group, rows)).collect();
    let mut found = Hits::new();
    for (i, group) in sends {
        let count = counts[group];
        if count > 1 && !found.contains_key(&i) {
            let row = &rows[i];
            let shown = shown(row, &groups[group].target);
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

/// The groups, and each counted send as (row, group) in the rows' order.
fn grouped(rows: &[Row]) -> (Vec<UsedTwice>, Vec<(usize, usize)>) {
    type OutKey<'a> = (&'a str, &'a str, &'a str, &'a Target);
    let mut index: HashMap<OutKey, usize> = HashMap::new();
    let mut groups: Vec<UsedTwice> = Vec::new();
    let mut sends: Vec<(usize, usize)> = Vec::new();
    for (i, row) in rows.iter().enumerate() {
        let counted = row
            .references
            .iter()
            .filter(|r| r.role == "sends-output" && counted_by_hint(&r.target));
        for reference in counted {
            let key = (
                row.source.as_str(),
                row.source_path.as_str(),
                row.mode.as_str(),
                &reference.target,
            );
            let at = *index.entry(key).or_insert_with(|| {
                groups.push(UsedTwice {
                    mode: row.mode.clone(),
                    target: reference.target.clone(),
                    shown: shown(row, &reference.target).to_owned(),
                    rows: Vec::new(),
                });
                groups.len() - 1
            });
            if groups[at].rows.last() != Some(&i) {
                groups[at].rows.push(i);
            }
            sends.push((i, at));
        }
    }
    (groups, sends)
}

/// How many different inputs (device, input type, input id) send in the group.
fn inputs_of(group: &UsedTwice, rows: &[Row]) -> usize {
    group
        .rows
        .iter()
        .map(|&i| {
            let row = &rows[i];
            (
                guid_key(&row.device_guid),
                row.input_type.as_str(),
                row.input_id.as_str(),
            )
        })
        .collect::<HashSet<_>>()
        .len()
}

/// The row's text for `target` ("this output" when the row has none).
fn shown<'a>(row: &'a Row, target: &Target) -> &'a str {
    row.target_keys
        .iter()
        .zip(&row.targets)
        .find(|(k, _)| *k == target)
        .map_or("this output", |(_, t)| t.as_str())
}
