// SPDX-License-Identifier: GPL-3.0-only

//! A box's settings as data: properties, the ids and mode names inside them (a swap, a mode
//! rename), and compact XML text as the old program's `ElementTree.tostring` writes it
//! (snapshots, Device Pack blocks). A box keeps no list of actions (16 S1): its connections are
//! `crate::flow`'s.

use crate::flow::{lane_of, set_lane};
use crate::profile_xml::{Element, Node};

/// A Condition's kind, and the condition type of its **current mode is …** test (16 S41).
const CONDITION: &str = "condition";
const MODE_TEST: &str = "current_mode";

/// `<property type=..><name>..</name><value>..</value></property>`.
pub fn property(kind: &str, name: &str, value: &str) -> Element {
    let mut p = Element::new("property");
    p.set_attribute("type", kind);
    p.children
        .push(Node::Element(Element::with_text("name", name)));
    p.children
        .push(Node::Element(Element::with_text("value", value)));
    p
}

/// Every element in these trees with a `<property type="uuid">` whose value is `old`,
/// changed to `new` (Condition, Macro, Merge Axis, Dual Axis
/// Deadzone and script variables). True when one changed.
pub fn swap_uuid_values(element: &mut Element, old: &str, new: &str) -> bool {
    let mut changed = false;
    if element.tag == "property" && element.attribute("type") == Some("uuid") {
        for node in &mut element.children {
            if let Node::Element(value) = node {
                if value.tag == "value"
                    && value
                        .text()
                        .is_some_and(|t| super::normalize_uuid(&t) == super::normalize_uuid(old))
                {
                    value.set_text(new);
                    changed = true;
                }
            }
        }
        return changed;
    }
    for node in &mut element.children {
        if let Node::Element(child) = node {
            changed |= swap_uuid_values(child, old, new);
        }
    }
    changed
}

/// Change Mode targets naming `old` take `new`. True when one changed.
pub fn rename_target_modes(action: &mut Element, old: &str, new: &str) -> bool {
    if action.attribute("type") != Some("change-mode") {
        return false;
    }
    let mut changed = false;
    for node in &mut action.children {
        let Node::Element(target) = node else {
            continue;
        };
        if target.tag != "target-mode" {
            continue;
        }
        changed |= rename_named_value(target, "name", old, new);
    }
    changed
}

/// In `parent`'s `<property>` named `name`, a `<value>` equal to `old` becomes `new`.
pub fn rename_named_value(parent: &mut Element, name: &str, old: &str, new: &str) -> bool {
    let mut changed = false;
    for node in &mut parent.children {
        let Node::Element(p) = node else { continue };
        if p.tag != "property" || p.child("name").and_then(Element::text).as_deref() != Some(name) {
            continue;
        }
        for inner in &mut p.children {
            if let Node::Element(value) = inner {
                if value.tag == "value" && value.text().as_deref() == Some(old) {
                    value.set_text(new);
                    changed = true;
                }
            }
        }
    }
    changed
}

/// A mode renamed in one box (16 S44; 04 S44): the modes of its Condition's **current mode is …**
/// tests and its `<lane mode>`. True when one changed. The one rename of a box, for the library
/// and for the copies kept outside it (the Undo list's steps,
/// `ProfileModel::rename_mode_in_binding_steps`).
pub fn rename_mode_in_box(action: &mut Element, old: &str, new: &str) -> bool {
    let mut changed = false;
    if action.attribute("type") == Some(CONDITION) {
        each_mode_test(action, &mut |test| {
            for mode in test_modes(test) {
                if mode.text().as_deref().map(str::trim) == Some(old) {
                    mode.set_text(new);
                    changed = true;
                }
            }
        });
    }
    if let Some(mut lane) = lane_of(action).filter(|lane| lane.mode == old) {
        new.clone_into(&mut lane.mode);
        set_lane(action, Some(lane));
        changed = true;
    }
    changed
}

/// A deleted mode taken out of a Change Mode box's targets (04 S46): every `<target-mode>` at or
/// below `action` whose name is `mode` goes. True when one went. The caller finds the boxes by
/// their kind's declared modes (`action_registry::modes_named`). A box left with no target keeps
/// today's warning ("You haven't chosen a mode yet, …"); the one-owner move of this rule into the
/// kind's own file is to-do 253.
pub fn forget_target_mode(action: &mut Element, mode: &str) -> bool {
    let before = action.children.len();
    action.children.retain(|node| {
        !matches!(node, Node::Element(target)
            if target.tag == "target-mode" && names_target(target, mode))
    });
    let mut changed = action.children.len() != before;
    for node in &mut action.children {
        if let Node::Element(child) = node {
            changed |= forget_target_mode(child, mode);
        }
    }
    changed
}

/// A `<target-mode>` whose `name` property is `mode`.
fn names_target(target: &Element, mode: &str) -> bool {
    target.elements().any(|p| {
        p.tag == "property"
            && p.child("name").and_then(Element::text).as_deref() == Some("name")
            && p.child("value").and_then(Element::text).as_deref() == Some(mode)
    })
}

/// A deleted mode taken out of a Condition's **current mode is …** tests (16 S44; 04 S46). True
/// when a test is left with no mode (unfinished, 05 S45).
pub fn forget_mode_in_box(action: &mut Element, mode: &str) -> bool {
    let mut emptied = false;
    if action.attribute("type") != Some(CONDITION) {
        return false;
    }
    each_mode_test(action, &mut |test| {
        let mut had = false;
        for modes in test_lists(test) {
            let before = modes.children.len();
            modes.children.retain(|node| {
                !matches!(node, Node::Element(e)
                    if e.tag == "mode" && e.text().as_deref().map(str::trim) == Some(mode))
            });
            had |= modes.children.len() != before;
        }
        if had && test_modes(test).next().is_none() {
            emptied = true;
        }
    });
    emptied
}

/// Calls `f` with every `<condition>` under `element` whose type is the mode test.
fn each_mode_test(element: &mut Element, f: &mut dyn FnMut(&mut Element)) {
    for node in &mut element.children {
        let Node::Element(child) = node else { continue };
        if child.tag == CONDITION && is_mode_test(child) {
            f(child);
        } else {
            each_mode_test(child, f);
        }
    }
}

fn is_mode_test(condition: &Element) -> bool {
    condition.elements().any(|p| {
        p.tag == "property"
            && p.child("name").and_then(Element::text).as_deref() == Some("condition-type")
            && p.child("value")
                .and_then(Element::text)
                .as_deref()
                .map(str::trim)
                == Some(MODE_TEST)
    })
}

/// A mode test's `<modes>` lists.
fn test_lists(test: &mut Element) -> impl Iterator<Item = &mut Element> {
    test.children.iter_mut().filter_map(|node| match node {
        Node::Element(e) if e.tag == "modes" => Some(e),
        _ => None,
    })
}

/// The `<mode>` entries of a mode test, in order.
fn test_modes(test: &mut Element) -> impl Iterator<Item = &mut Element> {
    test_lists(test)
        .flat_map(|modes| modes.children.iter_mut())
        .filter_map(|node| match node {
            Node::Element(e) if e.tag == "mode" => Some(e),
            _ => None,
        })
}

/// An element as compact XML text.
pub fn et_tostring(element: &Element) -> String {
    let mut out = String::new();
    let mut element = std::borrow::Cow::Borrowed(element);
    if has_namespaced_name(&element) {
        crate::profile_xml::qualify_namespaces(element.to_mut());
    }
    write_et(&mut out, &element);
    out
}

fn has_namespaced_name(element: &Element) -> bool {
    element.tag.starts_with('{')
        || element.attributes.iter().any(|(k, _)| k.starts_with('{'))
        || element.elements().any(has_namespaced_name)
}

fn write_et(out: &mut String, element: &Element) {
    out.push('<');
    out.push_str(&element.tag);
    for (name, value) in &element.attributes {
        out.push(' ');
        out.push_str(name);
        out.push_str("=\"");
        for c in value.chars() {
            match c {
                '&' => out.push_str("&amp;"),
                '<' => out.push_str("&lt;"),
                '>' => out.push_str("&gt;"),
                '"' => out.push_str("&quot;"),
                '\n' => out.push_str("&#10;"),
                '\r' => out.push_str("&#13;"),
                '\t' => out.push_str("&#09;"),
                _ => out.push(c),
            }
        }
        out.push('"');
    }
    if element.children.is_empty() {
        out.push_str(" />");
        return;
    }
    out.push('>');
    for node in &element.children {
        match node {
            Node::Text(text) => {
                for c in text.chars() {
                    match c {
                        '&' => out.push_str("&amp;"),
                        '<' => out.push_str("&lt;"),
                        '>' => out.push_str("&gt;"),
                        _ => out.push(c),
                    }
                }
            }
            Node::Element(child) => write_et(out, child),
        }
    }
    out.push_str("</");
    out.push_str(&element.tag);
    out.push('>');
}
