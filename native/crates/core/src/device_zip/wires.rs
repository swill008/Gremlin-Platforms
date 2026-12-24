// SPDX-License-Identifier: GPL-3.0-only

//! Wires: `only_modes` and the labels of a wire.

use super::*;

// ---- wires: only_modes -------------------------------------------------------------

/// `device_zip._mode_name`.
pub fn mode_name(mode: &Value) -> String {
    let name = mode.get("name");
    if truthy(name) {
        str_of(name)
    } else {
        "Default".to_owned()
    }
}

/// `device_zip._action_id`: an action block's own id, lower case ("" when unreadable).
fn action_id(block: &str) -> String {
    roxmltree::Document::parse(block)
        .ok()
        .and_then(|d| d.root_element().attribute("id").map(str::to_lowercase))
        .unwrap_or_default()
}

/// Every `8-4-4-4-12` hex id in the text, lower case.
pub(super) fn uuid_matches(text: &str) -> Vec<String> {
    const PATTERN: [usize; 5] = [8, 4, 4, 4, 12];
    let bytes = text.as_bytes();
    let mut found = Vec::new();
    let mut i = 0;
    while i < bytes.len() {
        let mut at = i;
        let mut ok = true;
        for (n, len) in PATTERN.iter().enumerate() {
            if n > 0 {
                if bytes.get(at) != Some(&b'-') {
                    ok = false;
                    break;
                }
                at += 1;
            }
            if at + len > bytes.len() || !bytes[at..at + len].iter().all(u8::is_ascii_hexdigit) {
                ok = false;
                break;
            }
            at += len;
        }
        if ok {
            found.push(text[i..at].to_lowercase());
            i = at;
        } else {
            i += 1;
        }
    }
    found
}

/// `device_zip._ids_in`: every id a block names, its own left out.
fn ids_in(block: &str) -> Vec<String> {
    let own = action_id(block);
    let mut seen = HashSet::new();
    let mut out = Vec::new();
    for id in uuid_matches(block) {
        if id != own && seen.insert(id.clone()) {
            out.push(id);
        }
    }
    out
}

fn block_text(value: &Value) -> String {
    match value {
        Value::String(s) => s.clone(),
        other => str_of(Some(other)),
    }
}

/// `device_zip.only_modes`: the wires with only these modes' inputs (None: all), the tree
/// entries above them, the actions those inputs reach and the OSC rows they use.
pub fn only_modes(wires: &Value, modes: Option<&[String]>) -> Value {
    let Some(modes) = modes else {
        return wires.clone();
    };
    let list = |key: &str| -> Vec<Value> {
        wires
            .get(key)
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default()
    };
    let keep: Vec<Value> = list("modes")
        .into_iter()
        .filter(|m| modes.contains(&mode_name(m)))
        .collect();
    let mut out = wires.as_object().cloned().unwrap_or_default();
    out.insert("modes".into(), Value::Array(keep.clone()));
    let tree = wires
        .get("tree")
        .and_then(Value::as_object)
        .cloned()
        .unwrap_or_default();
    let mut kept_tree = Map::new();
    let mut pending: Vec<String> = keep.iter().map(mode_name).collect();
    while let Some(name) = pending.pop() {
        if kept_tree.contains_key(&name) || !tree.contains_key(&name) {
            continue;
        }
        let parent = tree[&name].clone();
        kept_tree.insert(name, parent.clone());
        if truthy(Some(&parent)) {
            pending.push(str_of(Some(&parent)));
        }
    }
    out.insert("tree".into(), Value::Object(kept_tree));
    let blocks: Vec<String> = keep
        .iter()
        .flat_map(|m| {
            m.get("inputs")
                .and_then(Value::as_array)
                .cloned()
                .unwrap_or_default()
        })
        .map(|b| block_text(&b))
        .collect();
    let actions = list("actions");
    let mut by_id: HashMap<String, &Value> = HashMap::new();
    for a in &actions {
        by_id.insert(action_id(&block_text(a)), a);
    }
    let mut wanted: HashSet<String> = HashSet::new();
    let mut pending: Vec<String> = blocks.iter().flat_map(|b| ids_in(b)).collect();
    while let Some(ident) = pending.pop() {
        if !wanted.insert(ident.clone()) {
            continue;
        }
        if let Some(action) = by_id.get(&ident) {
            pending.extend(ids_in(&block_text(action)));
        }
    }
    let kept_actions: Vec<Value> = actions
        .iter()
        .filter(|a| wanted.contains(&action_id(&block_text(a))))
        .cloned()
        .collect();
    let kept_text: String = kept_actions
        .iter()
        .map(block_text)
        .collect::<Vec<_>>()
        .join("\n");
    out.insert("actions".into(), Value::Array(kept_actions));
    // The OSC rows and Send OSC targets the kept inputs and actions use.
    let used = format!("{}\n{kept_text}", blocks.join("\n"));
    for (key, field) in [("osc", "uid"), ("oscTargets", "id")] {
        if !truthy(wires.get(key)) {
            continue;
        }
        let rows: Vec<Value> = list(key)
            .into_iter()
            .filter(|row| !row.is_object() || used.contains(&str_of(row.get(field))))
            .collect();
        if rows.is_empty() {
            out.remove(key);
        } else {
            out.insert(key.into(), Value::Array(rows));
        }
    }
    Value::Object(out)
}

// ---- wires: collect_wires -------------------------------------------------------------

/// `pairing.parse_guid` as a comparison key: 32 lower-case hex digits (None when the text
/// is not a UUID). The one copy (Device Pack export uses it too).
pub(crate) fn guid_hex(text: &str) -> Option<String> {
    let t = crate::pytext::strip(text).trim_matches(['{', '}']);
    let t = t.strip_prefix("urn:uuid:").unwrap_or(t);
    let hex: String = t.chars().filter(|c| *c != '-').collect();
    (hex.len() == 32 && hex.chars().all(|c| c.is_ascii_hexdigit())).then(|| hex.to_lowercase())
}

pub(super) fn property_text(action: &Element, name: &str) -> Option<String> {
    action
        .elements()
        .filter(|e| e.tag == "property")
        .find(|p| p.child("name").and_then(Element::text).as_deref() == Some(name))
        .and_then(|p| p.child("value").and_then(Element::text))
}

fn axis_short(number: i64) -> String {
    match number {
        1 => "X".into(),
        2 => "Y".into(),
        3 => "Z".into(),
        4 => "Rx".into(),
        5 => "Ry".into(),
        6 => "Rz".into(),
        7 => "S1".into(),
        8 => "S2".into(),
        n => format!("A{n}"),
    }
}

/// `wiring.XBOX_SHORT`.
fn xbox_short(value: &str) -> Option<&'static str> {
    Some(match value {
        "left_stick_x" => "LSX",
        "left_stick_y" => "LSY",
        "right_stick_x" => "RSX",
        "right_stick_y" => "RSY",
        "left_trigger" => "LT",
        "right_trigger" => "RT",
        "a" => "A",
        "b" => "B",
        "x" => "X",
        "y" => "Y",
        "left_shoulder" => "LB",
        "right_shoulder" => "RB",
        "left_thumb" => "LS",
        "right_thumb" => "RS",
        "start" => "Str",
        "back" => "Bak",
        "guide" => "G",
        "dpad_up" => "U",
        "dpad_down" => "D",
        "dpad_left" => "L",
        "dpad_right" => "R",
        "dpad" => "Hat",
        _ => return None,
    })
}

/// Where a Map to vJoy action sends to: the vJoy, the kind of control ("axis", "hat",
/// "button"), its number and the words "vJoy 2 X"; None when its properties can't be read.
fn vjoy_target(action: &Element) -> Option<(i64, &'static str, i64, String)> {
    let id = crate::pyfloat::python_int(&property_text(action, "vjoy-device-id")?)?;
    let number = crate::pyfloat::python_int(&property_text(action, "vjoy-input-id")?)?;
    let kind_text = property_text(action, "vjoy-input-type")?
        .trim()
        .to_lowercase();
    // Map to vJoy treats keys as buttons.
    let kind = match kind_text.as_str() {
        "axis" => "axis",
        "hat" => "hat",
        "button" | "key" => "button",
        _ => "",
    };
    let short = match kind {
        "axis" => axis_short(number),
        "hat" => format!("H{number}"),
        _ => format!("B{number}"),
    };
    Some((id, kind, number, format!("vJoy {id} {short}")))
}

/// `wiring.vjoy_dest(.., short=True)` of a Map to vJoy action, with the exporting PC's word
/// about its output module (the stored fallback line).
pub(super) fn vjoy_label(action: &Element, env: &dyn WireEnv) -> Option<String> {
    let (id, kind, number, text) = vjoy_target(action)?;
    if env.vjoy_module_name(id).is_empty() {
        return Some(format!("{text} (no output module)"));
    }
    if !env.vjoy_allows(id, kind, number) {
        return Some(format!("{text} (not claimed)"));
    }
    Some(text)
}

/// The actions of a file's wires by id, to work wire sentences out from ([`wire_dests`]).
pub(crate) fn action_library(blocks: &[String]) -> HashMap<String, Element> {
    blocks
        .iter()
        .filter_map(|block| crate::profile_xml::parse_element(block).ok())
        .map(|action| (normalize_uuid(action.attribute("id").unwrap_or("")), action))
        .collect()
}

/// Where the actions an input block reaches send to ("vJoy 2 X", "Xbox 1 A"), worked out from
/// the actions as they will be on the importing PC (08 S120). No word about an output module:
/// that is a fact about the PC that wrote the file.
pub(crate) fn wire_dests(input_block: &str, library: &HashMap<String, Element>) -> Vec<String> {
    reached(input_block, library)
        .into_iter()
        .filter_map(|action| match action.attribute("type") {
            Some("map-to-vjoy") => vjoy_target(action).map(|t| t.3),
            Some("map-to-xbox") => xbox_label(action),
            _ => None,
        })
        .collect()
}

/// The vJoy each Map to vJoy action an input block reaches sends to, once per action: the
/// Device Library's inputs per vJoy, from the actions, never from a line's words.
pub(super) fn wire_vjoys(input_block: &str, library: &HashMap<String, Element>) -> Vec<i64> {
    reached(input_block, library)
        .into_iter()
        .filter(|action| action.attribute("type") == Some("map-to-vjoy"))
        .filter_map(|action| vjoy_target(action).map(|t| t.0))
        .filter(|vjoy| *vjoy >= 0)
        .collect()
}

/// Every box an input block's binding starts reach in a file's wires, through their
/// connections, each once, in the order a press first reaches them (16 S2, S19).
fn reached<'a>(input_block: &str, library: &'a HashMap<String, Element>) -> Vec<&'a Element> {
    let Ok(input) = crate::profile_xml::parse_element(input_block) else {
        return Vec::new();
    };
    let mut out: Vec<&Element> = Vec::new();
    let mut seen: HashSet<String> = HashSet::new();
    let starts = input.elements().filter(|e| e.tag == "binding");
    for connection in starts.flat_map(crate::flow::xml::connections_of) {
        walk(library, &connection.to, &|_| false, &mut seen, &mut out);
    }
    out
}

/// `wiring.xbox_dest(.., short=True)` of a Map to Xbox action.
pub(super) fn xbox_label(action: &Element) -> Option<String> {
    let pad: i64 = property_text(action, "xbox-device-id")
        .and_then(|t| t.trim().parse().ok())
        .unwrap_or(1)
        .clamp(1, 4);
    let value = crate::usages::actions::xbox_target_of(action);
    // Always a known target here, so it always has a short name.
    let short = xbox_short(&value).unwrap_or("A").to_owned();
    Some(format!("Xbox {pad} {short}"))
}
