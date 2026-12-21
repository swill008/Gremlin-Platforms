// SPDX-License-Identifier: GPL-3.0-only

//! Actions as the old program writes them.

use super::*;

// ---- actions as the old program writes them ----------------------------------------------------

/// The id lists of a container action in `get_actions()` order (`_valid_selectors`).
fn container_names(tag: &str) -> Option<&'static [&'static str]> {
    Some(match tag {
        "axis-delta" => &["positive-actions", "negative-actions"],
        "condition" => &["true-actions", "false-actions"],
        "double-tap" => &["single-actions", "double-actions"],
        "dual-axis-deadzone" => &["output1-actions", "output2-actions"],
        "split-axis" => &["lower-actions", "upper-actions"],
        "tempo" => &["long-actions", "short-actions"],
        _ => return None,
    })
}

/// Hat Buttons' directions in the order the old program builds them for 4 or 8 buttons.
fn hat_directions(count: &str) -> &'static [&'static str] {
    if count.trim() == "8" {
        &[
            "North",
            "North-East",
            "East",
            "South-East",
            "South",
            "South-West",
            "West",
            "North-West",
            "Center",
        ]
    } else {
        &["North", "East", "South", "West", "Center"]
    }
}

/// The `n` of a `chain-<n>` element name.
fn chain_number(tag: &str) -> Option<u64> {
    let rest = tag.strip_prefix("chain-")?;
    (!rest.is_empty() && rest.chars().all(|c| c.is_ascii_digit()))
        .then(|| rest.parse().ok())
        .flatten()
}

/// Puts the elements picked by `rank` (Some(position)) into rank order, in the slots they
/// held (stable).
fn reorder_slots(action: &mut Element, rank: impl Fn(&Element) -> Option<usize>) {
    let slots: Vec<usize> = action
        .children
        .iter()
        .enumerate()
        .filter(|(_, n)| matches!(n, Node::Element(e) if rank(e).is_some()))
        .map(|(i, _)| i)
        .collect();
    let mut picked: Vec<Node> = slots.iter().map(|i| action.children[*i].clone()).collect();
    picked.sort_by_key(|n| match n {
        Node::Element(e) => rank(e).unwrap_or(usize::MAX),
        Node::Text(_) => usize::MAX,
    });
    for (slot, node) in slots.into_iter().zip(picked) {
        action.children[slot] = node;
    }
}

/// A typed property's text as the old program `read_property` reads it: the first property of that
/// name, and None (the caller's default) unless it has that type.
fn typed_property(action: &Element, name: &str, kind: &str) -> Option<String> {
    let found = action
        .elements()
        .filter(|e| e.tag == "property")
        .find(|p| p.child("name").and_then(Element::text).as_deref() == Some(name))?;
    if found.attribute("type") != Some(kind) {
        return None;
    }
    found.child("value").and_then(Element::text)
}

/// `util.parse_bool` as a profile property reads it (a bad value reads as the default).
fn bool_text(text: &str) -> Option<bool> {
    if !text.is_empty() && text.chars().all(|c| c.is_ascii_digit()) {
        return match text.parse::<u64>() {
            Ok(0) => Some(false),
            Ok(1) => Some(true),
            _ => None,
        };
    }
    match text.to_lowercase().as_str() {
        "true" => Some(true),
        "false" => Some(false),
        _ => None,
    }
}

/// `MapToXboxData._from_xml` then `_to_xml`: the four properties it writes, the device
/// number clamped to 1-4 and the target as `XboxTarget.from_string` reads it (an unknown
/// one becomes A).
fn xbox_rebuilt(action: &Element) -> Element {
    let pad: i64 = typed_property(action, "xbox-device-id", "int")
        .and_then(|t| t.trim().parse().ok())
        .unwrap_or(1)
        .clamp(1, 4);
    let target = crate::usages::actions::xbox_target_of(action);
    let inverted = typed_property(action, "button-inverted", "bool")
        .and_then(|t| bool_text(&t))
        .unwrap_or(false);
    let range = match typed_property(action, "trigger-range", "string").as_deref() {
        Some("upper") => "upper",
        _ => "full",
    };
    let mut node = Element::new("action");
    node.attributes = action.attributes.clone();
    for (kind, name, value) in [
        ("int", "xbox-device-id", pad.to_string()),
        ("string", "xbox-target", target),
        (
            "bool",
            "button-inverted",
            crate::profile_xml::py_bool(inverted).to_owned(),
        ),
        ("string", "trigger-range", range.to_owned()),
    ] {
        node.children
            .push(Node::Element(property(kind, name, &value)));
    }
    node.children.extend(
        action
            .children
            .iter()
            .filter(|n| matches!(n, Node::Element(e) if is_label_or_mode(e)))
            .cloned(),
    );
    node
}

/// A pack just built, read back as `device_library._read_pack` does: `Err` is why it
/// can't be read (the wires' problem text is returned as it is).
pub fn read_back(data: &[u8]) -> Result<DevicePack, String> {
    if let Some(problem) = crate::stores::read_pack_problem(data) {
        return Err(problem);
    }
    let pack = DevicePack::read_lenient(data).map_err(|e| e.to_string())?;
    if let Some(wires) = &pack.wires {
        let problem = crate::device_pack::wires_problem(wires);
        if !problem.is_empty() {
            return Err(problem);
        }
    }
    Ok(pack)
}

fn is_label_or_mode(property: &Element) -> bool {
    property.tag == "property"
        && matches!(
            property.child("name").and_then(Element::text).as_deref(),
            Some("action-label" | "activation-mode")
        )
}

/// Float, int and bool properties as the old program writes them back (`str(float)`, `str(int)`,
/// `True`/`False`); a value the old program could not have read stays as it is.
fn canonical_values(element: &mut Element) {
    if element.tag == "property" {
        let kind = element.attribute("type").map(str::to_owned);
        if let Some(Node::Element(value)) = element
            .children
            .iter_mut()
            .find(|n| matches!(n, Node::Element(e) if e.tag == "value"))
        {
            let text = value.text().unwrap_or_default();
            match kind.as_deref() {
                Some("float") => {
                    if let Some(v) = crate::pyfloat::python_float(&text) {
                        value.set_float(v);
                    }
                }
                Some("int") => {
                    if let Some(v) = crate::pyfloat::python_int(&text) {
                        value.set_text(&v.to_string());
                    }
                }
                Some("bool") => {
                    if let Some(v) = bool_text(&text) {
                        value.set_bool(v);
                    }
                }
                _ => {}
            }
        }
        return;
    }
    for child in &mut element.children {
        if let Node::Element(e) = child {
            canonical_values(e);
        }
    }
}

/// An action as `AbstractActionData.to_xml` writes it, as far as it can be told from the
/// XML: Map to Xbox rebuilt; the id lists of a container in `get_actions()` order (Chain's
/// numbered from 0 in number order, Hat Buttons' by direction); the `action-label` then
/// `activation-mode` property written last, once each; and float, int and bool values in
/// the old program's text form.
pub fn normal_action(
    action: &Element,
    rules: Option<&ActionRules>,
    ctx: &WriteCtx<'_>,
) -> (Element, bool) {
    // The action's own write hook (registered by `gremlin_actions`) is the old program's
    // `_from_xml` then `_to_xml`; a type without one is written as far as the XML tells.
    if let Some(rules) = rules {
        match rules.write(action, ctx) {
            Written::Node(node) => return (node, false),
            Written::Dropped => return (action.clone(), true),
            Written::Unknown => {}
        }
    }
    (generic_action(action), false)
}

/// What can be told from the XML alone (no write hook for the type).
fn generic_action(action: &Element) -> Element {
    let tag = action.attribute("type").unwrap_or("");
    let mut node = if tag == "map-to-xbox" {
        xbox_rebuilt(action)
    } else {
        action.clone()
    };
    if let Some(names) = container_names(tag) {
        reorder_slots(&mut node, |e| names.iter().position(|n| *n == e.tag));
    } else if tag == "chain" {
        let mut numbers: Vec<u64> = node
            .elements()
            .filter_map(|e| chain_number(&e.tag))
            .collect();
        numbers.sort_unstable();
        numbers.dedup();
        reorder_slots(&mut node, |e| {
            chain_number(&e.tag).and_then(|n| numbers.iter().position(|x| *x == n))
        });
        for child in &mut node.children {
            if let Node::Element(e) = child {
                if let Some(n) = chain_number(&e.tag) {
                    if let Some(at) = numbers.iter().position(|x| *x == n) {
                        e.tag = format!("chain-{at}");
                    }
                }
            }
        }
    } else if tag == "hat-buttons" {
        let known = hat_directions(&property_text(&node, "button-count").unwrap_or_default());
        let has_ids = |e: &Element| e.elements().any(|c| c.tag == "action-id");
        let mut extras: Vec<String> = Vec::new();
        for e in node.elements().filter(|e| has_ids(e)) {
            if !known.contains(&e.tag.as_str()) && !extras.contains(&e.tag) {
                extras.push(e.tag.clone());
            }
        }
        reorder_slots(&mut node, |e| {
            if !has_ids(e) {
                return None;
            }
            known.iter().position(|n| *n == e.tag).or_else(|| {
                extras
                    .iter()
                    .position(|n| *n == e.tag)
                    .map(|i| known.len() + i)
            })
        });
    }
    {
        // The label and the mode go last, once each (the first of each name).
        let mut tail: Vec<Node> = Vec::new();
        for want in ["action-label", "activation-mode"] {
            let at = node.children.iter().position(|n| {
                matches!(n, Node::Element(e) if is_label_or_mode(e)
                    && e.child("name").and_then(Element::text).as_deref() == Some(want))
            });
            if let Some(at) = at {
                tail.push(node.children[at].clone());
            }
        }
        node.children
            .retain(|n| !matches!(n, Node::Element(e) if is_label_or_mode(e)));
        node.children.extend(tail);
    }
    canonical_values(&mut node);
    node
}
