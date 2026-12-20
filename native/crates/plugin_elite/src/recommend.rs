// SPDX-License-Identifier: GPL-3.0-only
//! Recommendations (S24): which control of the chosen stick to use for a command.
//!
//! The plugin can't read profiles, the Search index or the Library; the window passes in neutral
//! facts from the host (`controlFacts`): one per (source, mode, input) with the device, the input,
//! the plugin link if the binding has one, and what the binding sends. The plugin interprets them:
//! a fact for the chosen stick whose link names the command counts exactly; without any such
//! fact, one that sends what the command sends in the keybinds is "worked out from the keys it
//! sends". Most often found first, then newest. A control already taken by another command is
//! tagged with that command's area ("Used in Ship").

use crate::commands::{self, AREAS};
use crate::hardware::hex4;
use crate::PLUGIN_ID;
use serde_json::{json, Value};

/// The chosen stick: `{guid, vid?, pid?, name?}`.
#[derive(Debug, Clone, Default)]
pub struct Stick {
    pub guid: String,
    pub vid: String,
    pub pid: String,
}

impl Stick {
    pub fn from_json(v: &Value) -> Stick {
        Stick {
            guid: v
                .get("guid")
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_string(),
            vid: hex4(v.get("vid")),
            pid: hex4(v.get("pid")),
        }
    }

    /// The fact is about this stick: the same device, or the same model (VID and PID).
    fn owns(&self, fact: &Value) -> bool {
        let device = fact.get("device").and_then(Value::as_str).unwrap_or("");
        if !self.guid.is_empty() && device == self.guid {
            return true;
        }
        !self.vid.is_empty()
            && hex4(fact.get("vid")) == self.vid
            && hex4(fact.get("pid")) == self.pid
    }
}

/// The fact's binding is linked to this plugin's command: `"elite-dangerous:HeatSink"` or
/// `{"plugin": "elite-dangerous", "command": "HeatSink"}`.
fn linked_command(fact: &Value) -> Option<String> {
    match fact.get("link")? {
        Value::String(s) => s
            .strip_prefix(PLUGIN_ID)
            .and_then(|r| r.strip_prefix(':'))
            .map(str::to_string),
        Value::Object(o) => {
            if o.get("plugin").and_then(Value::as_str) == Some(PLUGIN_ID) {
                o.get("command").and_then(Value::as_str).map(str::to_string)
            } else {
                None
            }
        }
        _ => None,
    }
}

/// What a binding sends, reduced so facts and the plugin's own actions compare:
/// `key:<scan>:<extended>` and `vjoy:<n>:<kind>:<id>`, sorted.
pub fn sends_of_facts(outputs: &[Value]) -> Vec<String> {
    let mut out: Vec<String> = outputs
        .iter()
        .filter_map(|o| match o.get("type").and_then(Value::as_str)? {
            "key" => Some(format!(
                "key:{}:{}",
                o.get("scan").and_then(Value::as_u64)?,
                o.get("extended").and_then(Value::as_bool).unwrap_or(false)
            )),
            "vjoy" => Some(format!(
                "vjoy:{}:{}:{}",
                o.get("vjoy").and_then(Value::as_u64)?,
                o.get("kind").and_then(Value::as_str)?,
                o.get("id").and_then(Value::as_u64)?
            )),
            _ => None,
        })
        .collect();
    out.sort();
    out
}

/// The same reduction for a plugin binding's `actions`.
pub fn sends_of_actions(actions: &[Value]) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for a in actions {
        match a.get("type").and_then(Value::as_str) {
            Some("map-to-keyboard") => {
                for k in a
                    .get("keys")
                    .and_then(Value::as_array)
                    .into_iter()
                    .flatten()
                {
                    if let Some(scan) = k.get("scanCode").and_then(Value::as_u64) {
                        let ext = k.get("extended").and_then(Value::as_bool).unwrap_or(false);
                        out.push(format!("key:{scan}:{ext}"));
                    }
                }
            }
            Some("map-to-vjoy") => {
                if let (Some(n), Some(kind), Some(id)) = (
                    a.get("vjoy").and_then(Value::as_u64),
                    a.get("kind").and_then(Value::as_str),
                    a.get("id").and_then(Value::as_u64),
                ) {
                    out.push(format!("vjoy:{n}:{kind}:{id}"));
                }
            }
            _ => {}
        }
    }
    out.sort();
    out
}

/// An input `{kind, id, direction?}` reduced for comparing.
fn input_key(input: &Value) -> (String, u64, String) {
    (
        input
            .get("kind")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_string(),
        input.get("id").and_then(Value::as_u64).unwrap_or(0),
        input
            .get("direction")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_string(),
    )
}

/// "Button 12", "Hat 1 north", "Axis 3".
pub fn input_text(input: &Value) -> String {
    let (kind, id, direction) = input_key(input);
    match kind.as_str() {
        "button" => format!("Button {id}"),
        "hat" if direction.is_empty() => format!("Hat {id}"),
        "hat" => format!("Hat {id} {direction}"),
        "axis" => format!("Axis {id}"),
        other => format!("{other} {id}"),
    }
}

fn source_label(fact: &Value) -> String {
    let name = fact
        .get("sourceName")
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_string();
    match fact.get("source").and_then(Value::as_str).unwrap_or("") {
        "library" => format!("{name} (Library configuration)"),
        "open" => format!("{name} (open profile)"),
        "imported" => format!("{name} (imported keybinds)"),
        _ => format!("{name} (profile)"),
    }
}

/// The area a command belongs to, as shown ("Ship").
pub fn area_name(command: &str) -> String {
    let area = commands::table().info(command).area;
    AREAS
        .iter()
        .find(|(id, _)| *id == area)
        .map_or(area.clone(), |(_, shown)| (*shown).to_string())
}

/// The `recommend` reply.
/// - `facts`: the host's facts (see the module comment).
/// - `sends`: what the command sends in the keybinds (`sends_of_actions` of its plan), for the
///   worked-out recommendations; empty when the command can't be offered.
/// - `taken`: `[{command, input, device?}]` controls already used (the linked bindings of the open
///   profile in the same mode, and choices made in the window).
pub fn recommend(
    command: &str,
    stick: &Stick,
    facts: &[Value],
    sends: &[String],
    taken: &[Value],
) -> Value {
    let mine: Vec<&Value> = facts.iter().filter(|f| stick.owns(f)).collect();
    let exact: Vec<&Value> = mine
        .iter()
        .copied()
        .filter(|f| linked_command(f).as_deref() == Some(command))
        .collect();
    let (used, inferred): (Vec<&Value>, bool) = if exact.is_empty() && !sends.is_empty() {
        let worked: Vec<&Value> = mine
            .iter()
            .copied()
            .filter(|f| linked_command(f).is_none())
            .filter(|f| {
                let outputs = f
                    .get("outputs")
                    .and_then(Value::as_array)
                    .cloned()
                    .unwrap_or_default();
                sends_of_facts(&outputs) == sends
            })
            .collect();
        (worked, true)
    } else {
        (exact, false)
    };

    // Group by input: (input, count, newest stamp, sources).
    let mut groups: Vec<(Value, usize, String, Vec<String>)> = Vec::new();
    for f in used {
        let Some(input) = f.get("input").filter(|i| i.is_object()) else {
            continue;
        };
        let stamp = f
            .get("stamp")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_string();
        let label = source_label(f);
        match groups
            .iter_mut()
            .find(|(i, _, _, _)| input_key(i) == input_key(input))
        {
            Some(g) => {
                g.1 += 1;
                if stamp > g.2 {
                    g.2 = stamp;
                }
                if !g.3.contains(&label) {
                    g.3.push(label);
                }
            }
            None => groups.push((input.clone(), 1, stamp, vec![label])),
        }
    }
    groups.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| b.2.cmp(&a.2)));

    let items: Vec<Value> = groups
        .into_iter()
        .map(|(input, count, newest, sources)| {
            let times = if count == 1 {
                "once".to_string()
            } else {
                format!("{count} times")
            };
            let mut how = format!("Found {times}: {}.", sources.join(", "));
            if inferred {
                how.push_str(
                    " Worked out from the keys it sends, not from a binding made for this command.",
                );
            }
            let used_by = taken.iter().find(|t| {
                let other = t.get("command").and_then(Value::as_str).unwrap_or("");
                let same_device = t
                    .get("device")
                    .and_then(Value::as_str)
                    .is_none_or(|d| stick.guid.is_empty() || d == stick.guid);
                other != command
                    && same_device
                    && t.get("input")
                        .is_some_and(|i| input_key(i) == input_key(&input))
            });
            let used_in = used_by
                .and_then(|t| t.get("command").and_then(Value::as_str))
                .map(area_name)
                .unwrap_or_default();
            let (kind, id, direction) = input_key(&input);
            let mut control = json!({"kind": kind, "id": id});
            if !direction.is_empty() {
                control["direction"] = json!(direction);
            }
            json!({
                "command": command, "control": control, "text": input_text(&input),
                "count": count, "newest": newest, "how": how, "usedIn": used_in,
            })
        })
        .collect();
    json!({ "items": items })
}
