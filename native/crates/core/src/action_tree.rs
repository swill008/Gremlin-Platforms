// SPDX-License-Identifier: GPL-3.0-only

//! A binding's action tree as the action editors see it (Python
//! `InputItemBindingModel._create_action_models`, `get_child_actions`, `move_action`,
//! `can_move_action`, `remove_action`, `append_action`, `is_last_action_in_container`
//! in `gremlin/ui/profile.py`) and the containers of an action by the editors' selector
//! names (Python `AbstractActionData.get_actions`, `insert_action`, `remove_action`,
//! `_valid_selectors`), over the open profile ([`ProfileModel`]).
//!
//! Python's selectors are names (`children`, `true`, `short`, `0`, `North`); the profile
//! keeps the containers as XML elements (`<actions>`, `<true-actions>`,
//! `<short-actions>`, `<chain-0>`, `<North>`). [`selectors`] gives an action's selectors in
//! Python's order (a Tempo's `long` before `short`, a Chain's sequences by number, Hat
//! Buttons' directions in compass order), which is the order the tree lists children in.
//! A container holds the ids of actions in the library; an entry whose action is not in the
//! library is not counted (Python's lists hold the action objects themselves).
//!
//! The tree is built breadth first, as Python's queue: node 0 is the root, every node
//! knows its parent's node number, its container's selector and its place in that
//! container. A tree is rebuilt after every edit ([`ActionTree::rebuild`]).

use std::collections::HashMap;

use crate::error::{GremlinError, Result};
use crate::health::action_name;
use crate::profile_model::ProfileModel;
use crate::profile_xml::{Element, Node as XmlNode};

#[cfg(test)]
mod tests;

/// Hat Buttons' directions for 4 and 8 buttons (Python `HatButtonsData.name_list`).
const HAT_4: [&str; 5] = ["North", "East", "South", "West", "Center"];
const HAT_8: [&str; 9] = [
    "North",
    "North-East",
    "East",
    "South-East",
    "South",
    "South-West",
    "West",
    "North-West",
    "Center",
];

/// The action types this program has (Python's plugin tags); any other type is kept as
/// raw XML (Python `UnknownAction`, whose one container `children` lists every action id
/// in it, in file order).
pub const KNOWN_TAGS: [&str; 28] = [
    "axis-delta",
    "axis-sensitivity",
    "chain",
    "change-mode",
    "condition",
    "description",
    "double-tap",
    "dual-axis-deadzone",
    "hat-buttons",
    "load-profile",
    "macro",
    "map-to-keyboard",
    "map-to-logical-device",
    "map-to-mouse",
    "map-to-vjoy",
    "map-to-xbox",
    "merge-axis",
    "pause-resume",
    "play-sound",
    "reference",
    "response-curve",
    "root",
    "run-command",
    "send-osc",
    "smart-toggle",
    "split-axis",
    "tempo",
    "text-to-speech",
];

fn tag_of(action: &Element) -> &str {
    action.attribute("type").unwrap_or_default()
}

fn gremlin(text: impl Into<String>) -> GremlinError {
    GremlinError::Gremlin(text.into())
}

/// The fixed (selector, XML tag) pairs of an action type, in `_valid_selectors` order.
fn fixed(tag: &str) -> Option<&'static [(&'static str, &'static str)]> {
    Some(match tag {
        "axis-delta" => &[
            ("positive", "positive-actions"),
            ("negative", "negative-actions"),
        ],
        "condition" => &[("true", "true-actions"), ("false", "false-actions")],
        "double-tap" => &[("single", "single-actions"), ("double", "double-actions")],
        "dual-axis-deadzone" => &[("first", "output1-actions"), ("second", "output2-actions")],
        "merge-axis" | "root" | "smart-toggle" => &[("children", "actions")],
        "split-axis" => &[("lower", "lower-actions"), ("upper", "upper-actions")],
        "tempo" => &[("long", "long-actions"), ("short", "short-actions")],
        _ => return None,
    })
}

/// A Chain's `chain-<n>` elements' places among the action's children, by `n`.
fn chain_slots(action: &Element) -> Vec<usize> {
    let mut numbered: Vec<(u64, usize)> = action
        .children
        .iter()
        .enumerate()
        .filter_map(|(i, node)| match node {
            XmlNode::Element(e) => {
                let rest = e.tag.strip_prefix("chain-")?;
                (!rest.is_empty() && rest.chars().all(|c| c.is_ascii_digit()))
                    .then(|| rest.parse().ok().map(|n| (n, i)))
                    .flatten()
            }
            XmlNode::Text(_) => None,
        })
        .collect();
    numbered.sort_by_key(|(n, _)| *n);
    numbered.into_iter().map(|(_, i)| i).collect()
}

/// Hat Buttons' direction names: the button count's list, then any other element holding
/// action ids, in the file's order (Python's `direction` dict).
fn hat_names(action: &Element) -> Vec<String> {
    let count = action
        .elements()
        .find(|p| {
            p.tag == "property"
                && p.child("name").and_then(Element::text).as_deref() == Some("button-count")
        })
        .and_then(|p| p.child("value").and_then(Element::text))
        .and_then(|v| v.trim().parse::<i64>().ok());
    let base: &[&str] = if count == Some(8) { &HAT_8 } else { &HAT_4 };
    let mut names: Vec<String> = base.iter().map(|s| (*s).to_owned()).collect();
    for e in action.elements() {
        if e.tag != "property"
            && e.elements().any(|c| c.tag == "action-id")
            && !names.contains(&e.tag)
        {
            names.push(e.tag.clone());
        }
    }
    names
}

/// The action's selectors in Python's `_valid_selectors()` order.
pub fn selectors(action: &Element) -> Vec<String> {
    let tag = tag_of(action);
    if let Some(pairs) = fixed(tag) {
        return pairs.iter().map(|(s, _)| (*s).to_owned()).collect();
    }
    match tag {
        "chain" => {
            let n = chain_slots(action).len().max(1);
            (0..n).map(|i| i.to_string()).collect()
        }
        "hat-buttons" => hat_names(action),
        t if KNOWN_TAGS.contains(&t) => Vec::new(),
        _ => vec!["children".to_owned()],
    }
}

/// True for an action type the program doesn't have (kept as raw XML).
fn is_unknown(action: &Element) -> bool {
    !KNOWN_TAGS.contains(&tag_of(action))
}

/// The ids an element lists (`<action-id>` children), with their places among its children.
fn entries(container: &Element) -> Vec<(usize, String)> {
    container
        .children
        .iter()
        .enumerate()
        .filter_map(|(i, n)| match n {
            XmlNode::Element(e) if e.tag == "action-id" => {
                e.text().map(|t| (i, t.trim().to_owned()))
            }
            _ => None,
        })
        .collect()
}

/// Every `<action-id>` below an element, in file order (an unknown type's `children`).
fn all_ids(element: &Element, out: &mut Vec<String>) {
    for e in element.elements() {
        if e.tag == "action-id" {
            if let Some(t) = e.text() {
                out.push(t.trim().to_owned());
            }
        } else {
            all_ids(e, out);
        }
    }
}

/// The ids in the container `selector` of `action` that are in the library, in order; None
/// when the action has no such selector (Python raises "provided selector is invalid").
pub fn container_ids(
    model: &ProfileModel,
    action: &Element,
    selector: &str,
) -> Option<Vec<String>> {
    if !selectors(action).iter().any(|s| s == selector) {
        return None;
    }
    let live = |ids: Vec<String>| -> Vec<String> {
        ids.into_iter()
            .filter(|id| model.action(id).is_some())
            .collect()
    };
    if is_unknown(action) {
        let mut ids = Vec::new();
        all_ids(action, &mut ids);
        return Some(live(ids));
    }
    let element = container_element(action, selector);
    Some(match element {
        Some(e) => live(entries(e).into_iter().map(|(_, id)| id).collect()),
        None => Vec::new(),
    })
}

/// The XML element of a (valid, known-type) selector, if the action has it.
fn container_element<'a>(action: &'a Element, selector: &str) -> Option<&'a Element> {
    let index = container_place(action, selector)?;
    match &action.children[index] {
        XmlNode::Element(e) => Some(e),
        XmlNode::Text(_) => None,
    }
}

/// The XML tag a selector is written as (a Chain's `n`-th sequence keeps its own tag).
fn container_tag(action: &Element, selector: &str) -> String {
    if let Some(pairs) = fixed(tag_of(action)) {
        if let Some((_, tag)) = pairs.iter().find(|(s, _)| *s == selector) {
            return (*tag).to_owned();
        }
    }
    if tag_of(action) == "chain" {
        return format!("chain-{selector}");
    }
    selector.to_owned()
}

/// The place among the action's children of a selector's element.
fn container_place(action: &Element, selector: &str) -> Option<usize> {
    if tag_of(action) == "chain" {
        let n: usize = selector.parse().ok()?;
        return chain_slots(action).get(n).copied();
    }
    let tag = container_tag(action, selector);
    action.children.iter().position(|n| match n {
        XmlNode::Element(e) => e.tag == tag && e.attributes.is_empty(),
        XmlNode::Text(_) => false,
    })
}

/// Python `get_actions()`: every child id with its selector, selector by selector.
pub fn get_actions(model: &ProfileModel, id: &str) -> Vec<(String, String)> {
    let Some(action) = model.action(id) else {
        return Vec::new();
    };
    selectors(action)
        .into_iter()
        .flat_map(|sel| {
            container_ids(model, action, &sel)
                .unwrap_or_default()
                .into_iter()
                .map(move |child| (child, sel.clone()))
        })
        .collect()
}

/// Where `insert_action` puts the action (Python `DataInsertionMode`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Insertion {
    Append,
    Prepend,
}

fn invalid_selector(action: &Element, selector: &str) -> GremlinError {
    gremlin(format!(
        "{}: provided selector '{selector}' is invalid",
        action_name(tag_of(action))
    ))
}

fn missing_action(id: &str) -> GremlinError {
    gremlin(format!("Invalid key for library action: {id}"))
}

/// Python `AbstractActionData.insert_action(child, selector, mode, anchor)`: without an
/// anchor Append goes to the end and Prepend to the front; with one, Append goes after the
/// anchor and Prepend before it. An action type the program doesn't have takes none (its
/// raw XML has no place for one; Python kept it in memory only and lost it at a save).
pub fn insert_action(
    model: &mut ProfileModel,
    parent: &str,
    child: &str,
    selector: &str,
    mode: Insertion,
    anchor: Option<usize>,
) -> Result<()> {
    if model.action(child).is_none() {
        return Err(missing_action(child));
    }
    let action = model.action(parent).ok_or_else(|| missing_action(parent))?;
    let Some(ids) = container_ids(model, action, selector) else {
        return Err(invalid_selector(action, selector));
    };
    if is_unknown(action) {
        return Err(gremlin(format!(
            "{}: an action of a type this program doesn't have takes no new actions",
            action_name(tag_of(action))
        )));
    }
    let at = match anchor {
        None => match mode {
            Insertion::Prepend => 0,
            Insertion::Append => ids.len(),
        },
        Some(a) if a > ids.len() => {
            return Err(gremlin(format!(
                "{}: specified anchor index '{a}' is not present in container '{selector}'",
                action_name(tag_of(action))
            )));
        }
        Some(a) => match mode {
            Insertion::Append => a + 1,
            Insertion::Prepend => a,
        },
    };
    let live: Vec<bool> = {
        let element = container_element(action, selector);
        element
            .map(|e| {
                entries(e)
                    .iter()
                    .map(|(_, id)| model.action(id).is_some())
                    .collect()
            })
            .unwrap_or_default()
    };
    let selector = selector.to_owned();
    let child = child.to_owned();
    model
        .edit_action(parent, |action| {
            let place = match container_place(action, &selector) {
                Some(p) => p,
                None => {
                    // A container the file left out (Python made it empty).
                    action
                        .children
                        .push(XmlNode::Element(Element::new(&container_tag(
                            action, &selector,
                        ))));
                    action.children.len() - 1
                }
            };
            let XmlNode::Element(container) = &mut action.children[place] else {
                return;
            };
            container
                .children
                .retain(|n| matches!(n, XmlNode::Element(_)));
            // The `at`-th live entry's place among all entries (dead ones stay put).
            let mut seen = 0;
            let mut slot = container.children.len();
            for (i, alive) in live.iter().enumerate() {
                if *alive {
                    if seen == at {
                        slot = i;
                        break;
                    }
                    seen += 1;
                }
            }
            container.children.insert(
                slot,
                XmlNode::Element(Element::with_text("action-id", &child)),
            );
        })
        .ok_or_else(|| missing_action(parent))
}

/// Python `AbstractActionData.remove_action(index, selector)`: the action at `index` of the
/// container leaves it (it stays in the library); returns its id.
pub fn remove_action(
    model: &mut ProfileModel,
    parent: &str,
    selector: &str,
    index: usize,
) -> Result<String> {
    let action = model.action(parent).ok_or_else(|| missing_action(parent))?;
    let Some(ids) = container_ids(model, action, selector) else {
        return Err(invalid_selector(action, selector));
    };
    let Some(removed) = ids.get(index).cloned() else {
        return Err(gremlin(format!(
            "{}: attempting to remove action with invalid index ({index}) from container \
             '{selector}'",
            action_name(tag_of(action))
        )));
    };
    let unknown = is_unknown(action);
    // Which `<action-id>` (counting every one, live or not) is the `index`-th live one.
    let alive: Vec<bool> = if unknown {
        let mut all = Vec::new();
        all_ids(action, &mut all);
        all.iter().map(|id| model.action(id).is_some()).collect()
    } else {
        container_element(action, selector)
            .map(|e| {
                entries(e)
                    .iter()
                    .map(|(_, id)| model.action(id).is_some())
                    .collect()
            })
            .unwrap_or_default()
    };
    let nth = alive
        .iter()
        .enumerate()
        .filter(|(_, a)| **a)
        .nth(index)
        .map(|(i, _)| i)
        .unwrap_or_default();
    let selector = selector.to_owned();
    model.edit_action(parent, |action| {
        if unknown {
            let mut count = 0;
            drop_nth_id(action, nth, &mut count);
            return;
        }
        let Some(place) = container_place(action, &selector) else {
            return;
        };
        if let XmlNode::Element(container) = &mut action.children[place] {
            let places: Vec<usize> = entries(container).into_iter().map(|(i, _)| i).collect();
            if let Some(i) = places.get(nth) {
                container.children.remove(*i);
            }
            container
                .children
                .retain(|n| matches!(n, XmlNode::Element(_)));
        }
    });
    Ok(removed)
}

/// Removes the `nth` `<action-id>` below an element (file order); true once done.
fn drop_nth_id(element: &mut Element, nth: usize, count: &mut usize) -> bool {
    let mut i = 0;
    while i < element.children.len() {
        if let XmlNode::Element(e) = &mut element.children[i] {
            if e.tag == "action-id" {
                if *count == nth {
                    element.children.remove(i);
                    return true;
                }
                *count += 1;
            } else if drop_nth_id(e, nth, count) {
                return true;
            }
        }
        i += 1;
    }
    false
}

/// One action of the tree (Python `SequenceIndex` and its container index).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TreeNode {
    /// The sequence index: 0 is the root, numbered breadth first.
    pub index: usize,
    /// The parent's sequence index (None: the root).
    pub parent: Option<usize>,
    /// The parent's container this action is in (None: the root).
    pub container: Option<String>,
    /// The place in that container.
    pub container_index: usize,
    /// The library action.
    pub action: String,
}

/// A binding's action tree.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ActionTree {
    root: String,
    nodes: Vec<TreeNode>,
    children: HashMap<(Option<usize>, Option<String>), Vec<usize>>,
}

fn no_node(sidx: impl std::fmt::Display) -> GremlinError {
    gremlin(format!("No action with sequence index {sidx} exists"))
}

impl ActionTree {
    /// The tree of the binding whose root action is `root` (Python `_create_action_models`).
    pub fn build(model: &ProfileModel, root: &str) -> Self {
        let mut tree = Self {
            root: root.to_owned(),
            nodes: Vec::new(),
            children: HashMap::new(),
        };
        tree.rebuild(model);
        tree
    }

    /// Builds the tree again from the profile (after an edit; Python `sync_data` without
    /// the signal). An action inside itself (only a damaged file can hold one) is listed
    /// once and not entered again (Python's queue never ended).
    pub fn rebuild(&mut self, model: &ProfileModel) {
        self.nodes.clear();
        self.children.clear();
        // (action, container, parent node, container index, ancestors)
        type Queued = (String, Option<String>, Option<usize>, usize, Vec<String>);
        let mut queue: std::collections::VecDeque<Queued> =
            std::collections::VecDeque::from([(self.root.clone(), None, None, 0, Vec::new())]);
        while let Some((action, container, parent, container_index, above)) = queue.pop_front() {
            let index = self.nodes.len();
            self.nodes.push(TreeNode {
                index,
                parent,
                container: container.clone(),
                container_index,
                action: action.clone(),
            });
            self.children
                .entry((parent, container))
                .or_default()
                .push(index);
            if above.contains(&action) {
                continue;
            }
            let mut path = above;
            path.push(action.clone());
            let mut c_index = 0;
            let mut last: Option<String> = None;
            for (child, sel) in get_actions(model, &action) {
                if last.as_ref().is_some_and(|l| *l != sel) {
                    c_index = 0;
                }
                queue.push_back((child, Some(sel.clone()), Some(index), c_index, path.clone()));
                last = Some(sel);
                c_index += 1;
            }
        }
    }

    pub fn root(&self) -> &str {
        &self.root
    }

    /// Every node, by sequence index.
    pub fn nodes(&self) -> &[TreeNode] {
        &self.nodes
    }

    /// Python `get_action_model_by_sidx`.
    pub fn node(&self, sidx: usize) -> Result<&TreeNode> {
        self.nodes.get(sidx).ok_or_else(|| no_node(sidx))
    }

    /// Python `get_child_actions(index, container)`: the nodes in that container of that
    /// node, in order (empty for none).
    pub fn child_actions(&self, sidx: usize, container: &str) -> Vec<usize> {
        self.children
            .get(&(Some(sidx), Some(container.to_owned())))
            .cloned()
            .unwrap_or_default()
    }

    /// Python `is_last_action_in_container`. The root raises in Python (`AttributeError:
    /// 'NoneType' object has no attribute 'index'`): Err with that text.
    pub fn is_last_in_container(&self, sidx: usize) -> std::result::Result<bool, String> {
        let node = self.node(sidx).map_err(|e| e.to_string())?;
        let Some(parent) = node.parent else {
            return Err("'NoneType' object has no attribute 'index'".to_owned());
        };
        let siblings = self.child_actions(parent, node.container.as_deref().unwrap_or_default());
        let last = siblings
            .iter()
            .map(|i| self.nodes[*i].container_index)
            .max()
            .unwrap_or(0);
        Ok(node.container_index >= last)
    }

    /// Python `_is_descendant_of(index, ancestor)`.
    fn is_descendant_of(&self, index: usize, ancestor: usize) -> bool {
        let ancestor_action = &self.nodes[ancestor].action;
        let mut current = Some(index);
        while let Some(c) = current {
            if c == ancestor || self.nodes[c].action == *ancestor_action {
                return true;
            }
            current = self.nodes[c].parent;
        }
        false
    }

    /// Python `can_move_action(source, target, container)`: both exist, the target is not
    /// the source or inside it, and the named container exists on the target (05 S144).
    pub fn can_move(
        &self,
        model: &ProfileModel,
        source: i64,
        target: i64,
        container: Option<&str>,
    ) -> bool {
        let (Some(s), Some(t)) = (self.sidx(source), self.sidx(target)) else {
            return false;
        };
        if self.is_descendant_of(t, s) {
            return false;
        }
        if let Some(c) = container {
            let Some(data) = model.action(&self.nodes[t].action) else {
                return false;
            };
            if !selectors(data).iter().any(|x| x == c) {
                return false;
            }
        }
        true
    }

    fn sidx(&self, value: i64) -> Option<usize> {
        usize::try_from(value)
            .ok()
            .filter(|i| *i < self.nodes.len())
    }

    /// The parent node of `sidx`, as Python looks it up (`None` raises).
    fn parent_node(&self, sidx: usize) -> Result<&TreeNode> {
        match self.nodes[sidx].parent {
            Some(p) => self.node(p),
            None => Err(no_node("None")),
        }
    }

    /// Python `remove_action(index, perform_sync, drop_unused)`: the action leaves its
    /// container; with `drop_unused` it and everything in it leave the library unless used
    /// elsewhere (`Library.release`); with `sync` the tree is built again. The root has no
    /// parent: Python's "No action with sequence index None exists".
    pub fn remove_action(
        &mut self,
        model: &mut ProfileModel,
        sidx: usize,
        sync: bool,
        drop_unused: bool,
    ) -> Result<()> {
        let node = self.node(sidx)?.clone();
        let parent = self.parent_node(sidx)?.action.clone();
        remove_action(
            model,
            &parent,
            node.container.as_deref().unwrap_or_default(),
            node.container_index,
        )?;
        if drop_unused {
            model.release(std::slice::from_ref(&node.action));
        }
        if sync {
            self.rebuild(model);
        }
        Ok(())
    }

    /// Python `append_action(action, target, container)`: after the target in its
    /// container, or at the front of the target's container `container`; a target that is
    /// the root takes it at the front of its own children.
    pub fn append_action(
        &self,
        model: &mut ProfileModel,
        action: &str,
        target: usize,
        container: Option<&str>,
    ) -> Result<()> {
        let t = self.node(target)?.clone();
        match (t.parent, container) {
            (None, _) => insert_action(
                model,
                &t.action,
                action,
                "children",
                Insertion::Prepend,
                Some(0),
            ),
            (Some(p), None) => insert_action(
                model,
                &self.node(p)?.action,
                action,
                t.container.as_deref().unwrap_or_default(),
                Insertion::Append,
                Some(t.container_index),
            ),
            (Some(_), Some(c)) => {
                insert_action(model, &t.action, action, c, Insertion::Prepend, Some(0))
            }
        }
    }

    /// The action the move would put the source in.
    fn new_parent(&self, target: usize, container: Option<&str>) -> Option<&str> {
        let t = &self.nodes[target];
        match (t.parent, container) {
            (None, _) | (Some(_), Some(_)) => Some(&t.action),
            (Some(p), None) => Some(&self.nodes[p].action),
        }
    }

    /// Python `move_action(source, target, container)` (after `_edit_refused`, which the
    /// caller asks): nothing when [`can_move`](Self::can_move) refuses; else the source goes
    /// after the target (or to the front of the target's `container`), and the tree is
    /// built again. A move that would put an action inside itself through an action used
    /// twice is refused with an error (Python made the loop and its tree build never ended).
    pub fn move_action(
        &mut self,
        model: &mut ProfileModel,
        source: i64,
        target: i64,
        container: Option<&str>,
    ) -> Result<()> {
        if !self.can_move(model, source, target, container) {
            return Ok(());
        }
        let (Some(s), Some(t)) = (self.sidx(source), self.sidx(target)) else {
            return Ok(());
        };
        if let Some(into) = self.new_parent(t, container) {
            let moved = &self.nodes[s].action;
            if into == moved || reaches(model, moved, into) {
                return Err(gremlin(format!(
                    "Moving action {moved} there would put it inside itself"
                )));
            }
        }
        let s_node = self.nodes[s].clone();
        let t_node = self.nodes[t].clone();
        if container.is_some() {
            self.remove_action(model, s, false, false)?;
            self.append_action(model, &s_node.action, t, container)?;
        } else {
            let same = (s_node.parent, &s_node.container) == (t_node.parent, &t_node.container);
            if same && s_node.container_index < t_node.container_index {
                self.append_action(model, &s_node.action, t, None)?;
                self.remove_action(model, s, false, false)?;
            } else {
                self.remove_action(model, s, false, false)?;
                self.append_action(model, &s_node.action, t, None)?;
            }
        }
        self.rebuild(model);
        Ok(())
    }
}

/// True when `inner` is somewhere inside `outer` (through the library).
fn reaches(model: &ProfileModel, outer: &str, inner: &str) -> bool {
    let mut todo = vec![outer.to_owned()];
    let mut seen = std::collections::HashSet::new();
    while let Some(id) = todo.pop() {
        if !seen.insert(id.clone()) {
            continue;
        }
        for (child, _) in get_actions(model, &id) {
            if child == inner {
                return true;
            }
            todo.push(child);
        }
    }
    false
}
