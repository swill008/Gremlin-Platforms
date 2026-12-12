// SPDX-License-Identifier: GPL-3.0-only

//! Library actions as data: the ids inside an action, its containers, a new Root, the
//! input type each loaded action works as (05 S164), and compact XML text as Python's
//! `ElementTree.tostring` writes it (snapshots, Device Pack blocks).

use std::collections::HashSet;

use crate::event::InputType;
use crate::profile_xml::{Element, Node};

/// The `<action-id>` texts anywhere inside an action, in document order
/// (Python `util.read_action_ids`).
pub fn child_ids(action: &Element) -> Vec<String> {
    let mut out = Vec::new();
    collect_ids(action, &mut out);
    out
}

fn collect_ids(element: &Element, out: &mut Vec<String>) {
    for child in element.elements() {
        if child.tag == "action-id" {
            if let Some(text) = child.text() {
                out.push(text.trim().to_owned());
            }
        } else {
            collect_ids(child, out);
        }
    }
}

/// True when a direct child element of an action is an id list (`<actions>`,
/// `<true-actions>`, `<chain-1/>`, `<North>`): it holds only `<action-id>` entries.
pub fn is_container(element: &Element) -> bool {
    element.tag != "property"
        && element.attributes.is_empty()
        && element.children.iter().all(|node| match node {
            Node::Element(e) => e.tag == "action-id",
            Node::Text(t) => t.trim().is_empty(),
        })
}

/// The container `selector` (its XML tag) of an action.
pub fn container_mut<'a>(action: &'a mut Element, selector: &str) -> Option<&'a mut Element> {
    action.children.iter_mut().find_map(|node| match node {
        Node::Element(e) if e.tag == selector && is_container(e) => Some(e),
        _ => None,
    })
}

/// The ids in one container, in order.
pub fn container_ids(action: &Element, selector: &str) -> Option<Vec<String>> {
    action
        .elements()
        .find(|e| e.tag == selector && is_container(e))
        .map(|c| {
            c.elements()
                .filter_map(Element::text)
                .map(|t| t.trim().to_owned())
                .collect()
        })
}

/// Empties every container of an action; returns the ids taken out.
pub fn clear_containers(action: &mut Element) -> Vec<String> {
    let mut removed = Vec::new();
    for node in &mut action.children {
        if let Node::Element(e) = node {
            if is_container(e) && e.elements().next().is_some() {
                removed.extend(e.elements().filter_map(Element::text));
                e.children.clear();
            }
        }
    }
    removed.into_iter().map(|t| t.trim().to_owned()).collect()
}

/// A new Root action as Python's `RootData` writes it (label "Root", activation
/// disallowed, no actions).
pub fn new_root(id: &str) -> Element {
    let mut root = Element::new("action");
    root.set_attribute("id", id);
    root.set_attribute("type", "root");
    root.children.push(Node::Element(Element::new("actions")));
    root.children
        .push(Node::Element(property("string", "action-label", "Root")));
    root.children.push(Node::Element(property(
        "activation-mode",
        "activation-mode",
        "disallowed",
    )));
    root
}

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

/// The type an action's children work as when it works as `behavior` (Python
/// `child_behavior`: Axis Delta and Hat Buttons hold button actions).
pub fn child_behavior(action_type: &str, behavior: InputType) -> InputType {
    match action_type {
        "axis-delta" | "hat-buttons" => InputType::JoystickButton,
        _ => behavior,
    }
}

/// Every element in these trees with a `<property type="uuid">` whose value is `old`,
/// changed to `new` (Python `swap_uuid` of Condition, Macro, Merge Axis, Dual Axis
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

/// Change Mode targets naming `old` take `new` (Python `rename_mode`'s
/// `_target_modes` update). True when one changed.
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

/// Every id reachable from `roots` through the library, each once, parents first
/// (Python `reachable`); ids not in the library are left out.
pub fn reachable<'a>(library: &'a [Element], roots: &[String]) -> Vec<&'a str> {
    let find = |id: &str| library.iter().find(|a| a.attribute("id") == Some(id));
    let mut found = Vec::new();
    let mut seen: HashSet<&str> = HashSet::new();
    let mut pending: std::collections::VecDeque<String> = roots.iter().cloned().collect();
    while let Some(id) = pending.pop_front() {
        let Some(action) = find(&id) else { continue };
        let Some(own) = action.attribute("id") else {
            continue;
        };
        if !seen.insert(own) {
            continue;
        }
        found.push(own);
        pending.extend(child_ids(action));
    }
    found
}

/// Python `ElementTree.tostring(node, encoding="unicode")`.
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
