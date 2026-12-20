// SPDX-License-Identifier: GPL-3.0-only
//! Compare two keybinds (S25): the plugin draws its own Compare (the Device Library's is not
//! touched), in the same JSON shape as the Library's Diff:
//! `{sections:[{title, rows:[{name, left, right, change}]}], counts:{changed, added, removed, same}}`.
//! `change` is "changed", "added" (only on the right), "removed" (only on the left) or "same".

use crate::commands::{self, CommandInfo};
use serde_json::{json, Value};

/// One command of one side: what the table says and its controls in words ("" = not bound).
pub type Row = (CommandInfo, String);

fn change_of(left: &str, right: &str) -> &'static str {
    match (left.is_empty(), right.is_empty()) {
        _ if left == right => "same",
        (true, false) => "added",
        (false, true) => "removed",
        _ => "changed",
    }
}

/// Compares the commands of one area on two sides. Sections are the command groups in the
/// table's order; rows keep the table's order inside a group.
pub fn compare(area: &str, left: &[Row], right: &[Row], only_different: bool) -> Value {
    let table = commands::table();
    // Every command of either side, once: (group rank, group, order, name, id).
    let mut ids: Vec<(usize, String, u32, String, String)> = Vec::new();
    for (info, _) in left.iter().chain(right.iter()) {
        if ids.iter().any(|(_, _, _, _, id)| *id == info.id) {
            continue;
        }
        ids.push((
            table.group_rank(area, &info.group),
            info.group.clone(),
            if info.order == 0 {
                u32::MAX
            } else {
                info.order
            },
            info.name.clone(),
            info.id.clone(),
        ));
    }
    ids.sort();
    let text_in = |side: &[Row], id: &str| {
        side.iter()
            .find(|(i, _)| i.id == id)
            .map(|(_, t)| t.clone())
            .unwrap_or_default()
    };
    let (mut changed, mut added, mut removed, mut same) = (0_usize, 0_usize, 0_usize, 0_usize);
    let mut sections: Vec<Value> = Vec::new();
    let mut current: Option<(String, Vec<Value>)> = None;
    for (_, group, _, name, id) in ids {
        let l = text_in(left, &id);
        let r = text_in(right, &id);
        let change = change_of(&l, &r);
        match change {
            "changed" => changed += 1,
            "added" => added += 1,
            "removed" => removed += 1,
            _ => same += 1,
        }
        if only_different && change == "same" {
            continue;
        }
        if current.as_ref().is_none_or(|(g, _)| *g != group) {
            if let Some((g, rows)) = current.take() {
                sections.push(json!({"title": g, "rows": rows}));
            }
            current = Some((group.clone(), Vec::new()));
        }
        if let Some((_, rows)) = current.as_mut() {
            rows.push(json!({"name": name, "left": l, "right": r, "change": change}));
        }
    }
    if let Some((g, rows)) = current.take() {
        sections.push(json!({"title": g, "rows": rows}));
    }
    json!({
        "sections": sections,
        "counts": {"changed": changed, "added": added, "removed": removed, "same": same},
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn changes_are_named() {
        assert_eq!(change_of("", ""), "same");
        assert_eq!(change_of("L", "L"), "same");
        assert_eq!(change_of("", "G"), "added");
        assert_eq!(change_of("L", ""), "removed");
        assert_eq!(change_of("L", "G"), "changed");
    }
}
