// SPDX-License-Identifier: GPL-3.0-only
//! The conflict list (gripe list 2, item 10): every control used by two commands that can be
//! active together.
//!
//! "Can be active together" is the same rule as "Already used" ([`in_use::overlap`]): the same
//! area, or either command in General (General is heard everywhere). Controls are compared by the
//! signs of [`in_use::sign_of_slot`], so a combination (`Ctrl + L`) conflicts only with the same
//! combination, never with plain `L`.
//!
//! Extra rules for the list: a whole axis and one half of the same axis conflict (a half is part
//! of the whole); two halves (upper, lower) of one axis do not. A command using one control in
//! two of its own slots is not a conflict with itself.
//!
//! Not checked (no sign): a physical stick control held with a modifier.

use crate::binds::Command;
use crate::commands::CommandInfo;
use crate::dispatch::{Plugin, PluginError};
use crate::hardware::{self, Kind, Mappings};
use crate::in_use::{area_shown, overlap, sign_of_slot};
use crate::offer;
use crate::vjoy_order::VjoyOrder;
use serde_json::{json, Value};
use std::collections::{HashMap, HashSet};

/// Most pairs one reply carries (a keybinds file with everything on one button would otherwise
/// give a very long list).
const MAX_PAIRS: usize = 2_000;

/// `conflicts {keybinds?, devices?}` -> `{pairs:[{control, a:{command, name, area, areaName},
/// b:{...}, expected, why}], count, expectedCount, truncated}`. `count` is the pairs that are not
/// expected.
pub fn run(plugin: &mut Plugin, args: &Value) -> Result<Value, PluginError> {
    let order = plugin.order()?;
    let set = plugin.set_of(args)?;
    let all = plugin.all_commands(&set);
    let mappings = hardware::read_mappings(&plugin.schemes_dirs());
    Ok(pairs_of(&all, &order, &mappings))
}

/// One bound slot reduced to its sign.
struct Entry {
    /// Index into the command list.
    cmd: usize,
    sign: String,
    /// The control as words ("vJoy 1 Button 5").
    text: String,
    /// For an axis control: the sign without its half, and whether this is the whole axis.
    axis: Option<(String, bool)>,
}

/// The sign of an axis control without its half, and whether the control is the whole axis.
/// Signs have six fields: `<device>:<n>:<kind>:<id>:<direction>:<half>`.
fn axis_of(sign: &str) -> Option<(String, bool)> {
    if sign.contains('+') {
        return None;
    }
    let parts: Vec<&str> = sign.split(':').collect();
    if parts.len() != 6 || parts[2] != "axis" {
        return None;
    }
    Some((parts[..5].join(":"), parts[5].is_empty()))
}

/// Commands Elite lets share a control: both are interface (UI panel) commands. UNVERIFIED in the
/// game: taken from the command table's group "Interface Mode" (UI Panel Up/Down/Select/...) and
/// the `UI_` ids, which Elite itself binds to the same keys in its default presets for different
/// panels. The list is only a convenience: expected pairs are shown apart, never hidden.
fn is_ui_family(info: &CommandInfo) -> bool {
    info.group == "Interface Mode" || info.id.starts_with("UI_")
}

fn control_text(cmd: &Command, slot_name: &str, order: &VjoyOrder) -> String {
    for (name, slot) in cmd.bound_slots() {
        if name == slot_name {
            return match hardware::kind_of(&slot.control.device) {
                Kind::Stick | Kind::Gamepad => offer::joy_text(&slot.control.key),
                _ => offer::slot_text(slot, order),
            };
        }
    }
    String::new()
}

fn side(info: &CommandInfo) -> Value {
    json!({
        "command": info.id,
        "name": info.name,
        "area": info.area,
        "areaName": area_shown(&info.area),
    })
}

/// The pairs for a list of commands (each with its table row).
pub fn pairs_of(
    all: &[(CommandInfo, Command)],
    order: &VjoyOrder,
    mappings: &Mappings,
) -> Value {
    let mut entries: Vec<Entry> = Vec::new();
    for (i, (_, cmd)) in all.iter().enumerate() {
        for (name, slot) in cmd.bound_slots() {
            let Some(sign) = sign_of_slot(slot, name, order, mappings) else {
                continue;
            };
            entries.push(Entry {
                cmd: i,
                text: control_text(cmd, name, order),
                axis: axis_of(&sign),
                sign,
            });
        }
    }

    // Groups: the same sign, and the same axis (whole against its halves).
    let mut groups: HashMap<String, Vec<usize>> = HashMap::new();
    for (e, entry) in entries.iter().enumerate() {
        groups.entry(entry.sign.clone()).or_default().push(e);
        if let Some((family, _)) = &entry.axis {
            groups.entry(format!("axis|{family}")).or_default().push(e);
        }
    }

    let mut seen: HashSet<(usize, usize, String, String)> = HashSet::new();
    let mut found: Vec<(usize, usize, usize, usize, &'static str)> = Vec::new();
    for members in groups.values() {
        for (n, &x) in members.iter().enumerate() {
            for &y in &members[n + 1..] {
                let (a, b) = (&entries[x], &entries[y]);
                if a.cmd == b.cmd || !overlap(&all[a.cmd].0.area, &all[b.cmd].0.area) {
                    continue;
                }
                let why = if a.sign == b.sign {
                    ""
                } else {
                    // Same axis, different signs: a conflict only when one is the whole axis.
                    let whole = |e: &Entry| e.axis.as_ref().is_some_and(|(_, w)| *w);
                    if !(whole(a) || whole(b)) {
                        continue;
                    }
                    "A whole axis and half of that same axis."
                };
                let (lo, hi) = if a.cmd < b.cmd { (x, y) } else { (y, x) };
                let key = (
                    entries[lo].cmd,
                    entries[hi].cmd,
                    entries[lo].sign.clone(),
                    entries[hi].sign.clone(),
                );
                if seen.insert(key) {
                    found.push((entries[lo].cmd, entries[hi].cmd, lo, hi, why));
                }
            }
        }
    }
    // A stable order: by the first command's place, then the second's.
    found.sort_by_key(|(ca, cb, lo, hi, _)| (*ca, *cb, *lo, *hi));

    let mut pairs: Vec<Value> = Vec::new();
    let mut count = 0usize;
    let mut expected_count = 0usize;
    let truncated = found.len() > MAX_PAIRS;
    for (ca, cb, lo, hi, why) in found.into_iter().take(MAX_PAIRS) {
        let (ia, ib) = (&all[ca].0, &all[cb].0);
        let expected = is_ui_family(ia) && is_ui_family(ib);
        if expected {
            expected_count += 1;
        } else {
            count += 1;
        }
        let why = if expected {
            "Interface (UI panel) commands share controls in Elite."
        } else {
            why
        };
        let control = if entries[lo].text == entries[hi].text || entries[hi].text.is_empty() {
            entries[lo].text.clone()
        } else {
            format!("{} / {}", entries[lo].text, entries[hi].text)
        };
        pairs.push(json!({
            "control": control,
            "a": side(ia),
            "b": side(ib),
            "expected": expected,
            "why": why,
        }));
    }
    json!({
        "pairs": pairs,
        "count": count,
        "expectedCount": expected_count,
        "truncated": truncated,
    })
}
