// SPDX-License-Identifier: GPL-3.0-only

//! Boxes as the wires write them: their settings as the old program wrote them, then the box's
//! place, connections and lane (16 S2; 08 S148).

use super::*;
use crate::action_write::{is_label_or_mode, LABEL_AND_MODE};
use crate::flow::{settings_of, with_settings};

// ---- actions as the old program writes them ----------------------------------------------------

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
// ONE-TIME (OT-8): a pack in the layout before the Binding Flow Editor answers the old-layout
// sentence, from the pack reader `DevicePack::read_lenient` calls (`stores::wires_are_old_layout`).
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

/// A box as `AbstractActionData.to_xml` writes its settings, as far as it can be told from the
/// XML: Map to Xbox rebuilt; the `action-label` then `activation-mode` property written last
/// among the settings, once each; and float, int and bool values in the old program's text form.
/// Then come the box's own place, connections and lane, as the profile has them (3.1), the
/// connections grouped by point in the kind's point order ([`with_flow`]). The bool is true when
/// the box is left out (unfinished, 08 S124). A box of a known kind whose settings can't be read
/// is kept exactly as written, with its connections and place, and is not left out (16 S5).
pub fn normal_action(
    action: &Element,
    rules: Option<&ActionRules>,
    ctx: &WriteCtx<'_>,
) -> (Element, bool) {
    // The box's own write hook (registered by `gremlin_actions`) is the old program's
    // `_from_xml` then `_to_xml` of its settings; a kind without one is written as far as the
    // XML tells.
    if let Some(rules) = rules {
        match rules.write(action, ctx) {
            Written::Node(node) => return (with_flow(action, &node), false),
            Written::Dropped => return (action.clone(), true),
            Written::Unreadable => return (action.clone(), false),
            Written::Unknown => {}
        }
    }
    (generic_action(action), false)
}

/// The written settings `node` (the hook's id and kind attributes kept) with the place, the
/// connections and the lane of `action` after them, whatever of those the hook copied. The
/// connections are grouped by point in the kind's point order (`action_registry::point_names`),
/// each point's in their order (16 S19, S20), as the profile writer keeps them.
fn with_flow(action: &Element, node: &Element) -> Element {
    let mut out = with_settings(action, node);
    out.attributes.clone_from(&node.attributes);
    let kind = out.attribute("type").unwrap_or_default().to_owned();
    let points = crate::action_registry::point_names(&kind, &out);
    let rank = |connect: &Element| {
        let point = connect.attribute("point").unwrap_or(crate::flow::OUT);
        points
            .iter()
            .position(|known| known == point)
            .unwrap_or(points.len())
    };
    reorder_slots(&mut out, |e| (e.tag == "connect").then(|| rank(e)));
    out
}

/// What can be told from the XML alone (no write hook for the kind).
fn generic_action(action: &Element) -> Element {
    let settings = settings_of(action);
    let mut node = if settings.attribute("type") == Some("map-to-xbox") {
        xbox_rebuilt(&settings)
    } else {
        settings
    };
    {
        // The label and the mode go last, once each (the first of each name).
        let mut tail: Vec<Node> = Vec::new();
        for want in LABEL_AND_MODE {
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
    with_flow(action, &node)
}
