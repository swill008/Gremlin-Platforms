// SPDX-License-Identifier: GPL-3.0-only

//! The rest of Python's `Library`: the action pane's drafts (`draft`, `commit`, `discard`,
//! `adopt`, `pick_list`), copying actions (`clone_action`, `duplicate`), the all-or-nothing
//! `change`, what a save leaves out (`unfinished_actions`, `prune_for_save`), and the
//! vJoy outputs inputs send to (`Profile.vjoy_outputs_used`). Actions are XML data
//! ([`Element`]s), so "the object an action stands for" is its library id, and Python's
//! "the original takes the copy's content" is the original's element replaced in place.

use std::collections::{HashMap, HashSet};
use std::panic::{catch_unwind, resume_unwind, AssertUnwindSafe};

use super::*;

/// The text of the error `commit` gives when the input changed under the open pane
/// (Python `DraftOutdated`, 05 Q8).
pub const DRAFT_OUTDATED: &str = "This input was changed while its action editor was open.";

/// True for Python's `DraftOutdated`.
pub fn is_draft_outdated(error: &GremlinError) -> bool {
    matches!(error, GremlinError::Gremlin(text) if text == DRAFT_OUTDATED)
}

/// An open draft (Python `Draft` object).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct DraftId(u64);

/// An input as an editor names it: the real one, or an open draft's copy of it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ItemRef {
    Input(InputKey),
    Draft(DraftId),
}

/// What `clone_action` records about a copy (Python's `draft` argument).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mark {
    /// Nothing (a Reference > Duplicate).
    None,
    /// The legacy copy -> original mark (`draft=True`).
    Legacy,
    /// The copy stands in for the original in this draft.
    Draft(DraftId),
}

/// Which bindings `commit` writes (Python's `index` argument, `...` by default).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CommitAt {
    /// The bindings the draft covers (`draft.index`).
    Own,
    /// None: every binding; `>= 0` that binding; `< 0` a new binding.
    At(Option<i64>),
}

/// Python `VjoyInput`: a vJoy control.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct VjoyInput {
    pub vjoy_id: i64,
    pub input_type: InputType,
    pub input_id: i64,
}

/// An action pane's copy of an input's actions (Python `Draft`). Nothing reaches the real
/// input until [`ProfileModel::commit`]; [`ProfileModel::discard`] throws it away. Every
/// action the input had is copied; `originals` maps a copy to the action it stands in for,
/// so OK writes an edit back into a shared action instead of splitting it (decision A1).
#[derive(Debug, Clone)]
pub struct Draft {
    id: DraftId,
    item: Input,
    real: Option<InputKey>,
    index: Option<i64>,
    whole: bool,
    originals: HashMap<String, String>,
    copies: HashMap<String, String>,
    base: String,
}

impl Draft {
    pub fn id(&self) -> DraftId {
        self.id
    }

    /// The copy the pane edits (not in the profile).
    pub fn item(&self) -> &Input {
        &self.item
    }

    pub fn real(&self) -> Option<&InputKey> {
        self.real.as_ref()
    }

    /// None: every binding of the input; else that one binding (< 0: a new binding).
    pub fn index(&self) -> Option<i64> {
        self.index
    }

    /// True when the draft holds every binding the input had.
    pub fn whole(&self) -> bool {
        self.whole
    }

    /// The action this copy stands in for (Python `Draft.original`).
    pub fn original_of(&self, copy: &str) -> Option<&str> {
        self.originals.get(copy).map(String::as_str)
    }

    /// The root of every binding of the copy.
    pub fn roots(&self) -> Vec<String> {
        self.item
            .bindings
            .iter()
            .map(|b| b.root_action.clone())
            .collect()
    }
}

/// Python `ElementTree.tostring` of a binding (`InputItemBinding.to_xml`).
fn binding_element(binding: &Binding) -> Element {
    let mut node = Element::new("action-configuration");
    node.children.push(Node::Element(Element::with_text(
        "root-action",
        &binding.root_action,
    )));
    node.children.push(Node::Element(Element::with_text(
        "behavior",
        &binding.behavior,
    )));
    if let Some(vb) = &binding.virtual_button {
        node.children.push(Node::Element(vb.clone()));
    }
    node
}

/// Python `Library.remap_ids`: the action ids in this XML (attributes and text) swapped by
/// `map` (keys are normalized ids).
fn remap_ids(node: &mut Element, map: &HashMap<String, String>) {
    if let Some(old) = node.attribute("id") {
        if let Some(new) = map.get(&normalize_uuid(old)) {
            let new = new.clone();
            node.set_attribute("id", &new);
        }
    }
    if let Some(Node::Text(text)) = node.children.first_mut() {
        let trimmed = text.trim();
        if !trimmed.is_empty() {
            if let Some(new) = map.get(&normalize_uuid(trimmed)) {
                *text = new.clone();
            }
        }
    }
    for child in &mut node.children {
        if let Node::Element(e) = child {
            remap_ids(e, map);
        }
    }
}

/// `<action-id>` entries inside an action take the id `map` gives them (Python
/// `_point_at`: a container holds the target instead of what it replaces).
fn point_at(node: &mut Element, map: &HashMap<String, String>) {
    for child in &mut node.children {
        let Node::Element(e) = child else { continue };
        if e.tag == "action-id" {
            if let Some(new) = e.text().and_then(|t| map.get(t.trim()).cloned()) {
                e.set_text(&new);
            }
        } else {
            point_at(e, map);
        }
    }
}

/// The direct `<action-id>` containers of an action that hold entries.
fn filled_containers(action: &mut Element) -> Vec<&mut Element> {
    action
        .children
        .iter_mut()
        .filter_map(|n| match n {
            Node::Element(e) if actions::is_container(e) && e.elements().next().is_some() => {
                Some(e)
            }
            _ => None,
        })
        .collect()
}

/// A property's value text (`<property><name>..</name><value>..</value>`).
fn property_value(action: &Element, name: &str) -> Option<String> {
    action
        .elements()
        .filter(|e| e.tag == "property")
        .find(|p| p.child("name").and_then(Element::text).as_deref() == Some(name))
        .and_then(|p| p.child("value"))
        .and_then(Element::text)
}

/// A copy of an unfinished Reference (Python `ReferenceData.copy_unfinished`): its label
/// and activation mode, no children.
fn reference_copy(action: &Element, id: &str) -> Element {
    let mut copy = Element::new("action");
    copy.set_attribute("id", id);
    copy.set_attribute("type", "reference");
    for name in ["action-label", "activation-mode"] {
        if let Some(property) = action
            .elements()
            .filter(|e| e.tag == "property")
            .find(|p| p.child("name").and_then(Element::text).as_deref() == Some(name))
        {
            copy.children.push(Node::Element(property.clone()));
        }
    }
    copy
}

impl ProfileModel {
    // ---- who uses what -------------------------------------------------------------

    fn item_roots(&self, item: Option<&ItemRef>) -> Vec<String> {
        match item {
            None => Vec::new(),
            Some(ItemRef::Input(key)) => self
                .input(key)
                .map(|i| Self::roots_of([i]))
                .unwrap_or_default(),
            Some(ItemRef::Draft(id)) => self.draft(*id).map(Draft::roots).unwrap_or_default(),
        }
    }

    /// The open draft with this id.
    pub fn draft(&self, id: DraftId) -> Option<&Draft> {
        self.drafts.iter().find(|d| d.id == id)
    }

    fn draft_mut(&mut self, id: DraftId) -> Option<&mut Draft> {
        self.drafts.iter_mut().find(|d| d.id == id)
    }

    /// Python `bindings_fingerprint(draft.item.action_sequences)`: what the draft holds now.
    pub fn draft_fingerprint(&self, id: DraftId) -> Option<String> {
        let draft = self.draft(id)?;
        Some(self.bindings_fingerprint(&draft.item.bindings))
    }

    /// The pane's input follows a renamed mode (Python `_on_mode_renamed` set the shadow's
    /// `mode`).
    pub fn draft_set_mode(&mut self, id: DraftId, mode: &str) {
        if let Some(draft) = self.draft_mut(id) {
            mode.clone_into(&mut draft.item.mode);
        }
    }

    /// The open drafts (panes), oldest first.
    pub fn drafts(&self) -> &[Draft] {
        &self.drafts
    }

    /// Actions an open draft holds: not users, but not removed under it (Python
    /// `draft_held`, with the legacy copy marks).
    pub fn draft_held(&self) -> HashSet<String> {
        let mut roots: Vec<String> = self.drafts.iter().flat_map(Draft::roots).collect();
        let mut held: HashSet<String> = actions::reachable(&self.doc.library, &roots)
            .into_iter()
            .map(str::to_owned)
            .collect();
        roots = self
            .copied_from
            .keys()
            .filter(|c| self.doc.action(c).is_some())
            .cloned()
            .collect();
        held.extend(
            actions::reachable(&self.doc.library, &roots)
                .into_iter()
                .map(str::to_owned),
        );
        held
    }

    /// The inputs an edit to this action reaches: those using it, other than `item`. In a
    /// pane that is the inputs using the action the copy stands in for, other than the
    /// pane's own input (OK changes it for all of them, decision A1).
    pub fn shared_with(&self, action: &str, item: Option<&ItemRef>) -> Vec<InputKey> {
        match item {
            Some(ItemRef::Draft(id)) => {
                let Some(draft) = self.draft(*id) else {
                    return self.users_of(action);
                };
                let Some(original) = draft.originals.get(action) else {
                    return Vec::new();
                };
                self.users_of(original)
                    .into_iter()
                    .filter(|u| Some(u) != draft.real.as_ref())
                    .collect()
            }
            Some(ItemRef::Input(key)) => self
                .users_of(action)
                .into_iter()
                .filter(|u| u != key)
                .collect(),
            None => self.users_of(action),
        }
    }

    /// True when an input other than `item` uses the action (in a pane a copy counts as its
    /// original, and the pane's own input doesn't count).
    pub fn used_elsewhere(&self, action: &str, item: Option<&ItemRef>) -> bool {
        !self.shared_with(action, item).is_empty()
    }

    // ---- copying -------------------------------------------------------------------

    /// Python `Library.duplicate`: an independent copy of the action and everything
    /// inside it, under new ids. None: no such action.
    pub fn duplicate(&mut self, action: &str) -> Option<String> {
        self.clone_action(action, &mut HashMap::new(), Mark::None)
    }

    /// Python `Library.clone_action`: copies an action, and every action inside it, into
    /// the library under new ids (`id_map` collects old -> new, keyed by normalized id).
    /// Unfinished actions are copied too, so editing a copy never changes the original.
    /// None: no such action.
    ///
    /// Python draws two ids for a copy of a writable action (`uuid4()` for the map, then the
    /// new object's own) and one for an unfinished Reference; the same draws are made here
    /// so ids made by a counting source match.
    pub fn clone_action(
        &mut self,
        action: &str,
        id_map: &mut HashMap<String, String>,
        mark: Mark,
    ) -> Option<String> {
        self.note_edit();
        let key = normalize_uuid(action);
        if let Some(copy) = id_map.get(&key).cloned() {
            if self.doc.action(&copy).is_some() {
                return Some(copy);
            }
            id_map.remove(&key);
        }
        let original = self.doc.action(action)?.clone();
        for child in actions::child_ids(&original) {
            self.clone_action(&child, id_map, mark);
        }
        let new_id = (self.new_id)();
        id_map.insert(key, new_id.clone());
        // Python `type(action)(action.behavior_type)` / `ReferenceData(self.behavior_type)`.
        let behavior = self.behavior_of(action);
        let copy = if original.attribute("type") == Some("reference") {
            reference_copy(&original, &new_id)
        } else {
            // Python builds the copy's object first, which draws an id of its own.
            let _object_id = (self.new_id)();
            let mut node = original;
            remap_ids(&mut node, id_map);
            node
        };
        self.add_action(copy);
        if let Some(behavior) = behavior {
            self.made_types.insert(new_id.clone(), behavior);
        }
        match mark {
            Mark::Draft(id) => {
                if let Some(draft) = self.draft_mut(id) {
                    draft.originals.insert(new_id.clone(), action.to_owned());
                }
            }
            Mark::Legacy => {
                self.copied_from.insert(new_id.clone(), action.to_owned());
            }
            Mark::None => {}
        }
        Some(new_id)
    }

    /// Python `Library.copy_marks`: the legacy copy -> original marks.
    pub fn copy_marks(&self) -> HashMap<String, String> {
        self.copied_from.clone()
    }

    /// Python `Library.put_copy_marks`.
    pub fn put_copy_marks(&mut self, marks: HashMap<String, String>) {
        self.copied_from.extend(marks);
    }

    /// Python `Library.entries`: a copy of the library's actions, in the saved file's order.
    pub fn entries(&self) -> Vec<Element> {
        self.doc.library.clone()
    }

    /// Python `Library.put_back` (the undo of a release): the released actions go back, each
    /// in its place in `order` (the ids as `entries` listed them before); actions added since
    /// keep their place after them.
    pub fn put_back(&mut self, released: &[Element], order: &[String]) {
        let now = std::mem::take(&mut self.doc.library);
        let id_of = |e: &Element| e.attribute("id").unwrap_or_default().to_owned();
        let mut ordered: Vec<Element> = Vec::with_capacity(now.len() + released.len());
        let mut placed: HashSet<String> = HashSet::new();
        for key in order {
            if !placed.insert(key.clone()) {
                continue;
            }
            if let Some(e) = now.iter().find(|e| id_of(e) == *key) {
                ordered.push(e.clone());
            } else if let Some(e) = released.iter().find(|e| id_of(e) == *key) {
                ordered.push(e.clone());
            } else {
                placed.remove(key);
            }
        }
        for e in now {
            if placed.insert(id_of(&e)) {
                ordered.push(e);
            }
        }
        self.doc.library = ordered;
        self.note_edit();
    }

    // ---- drafts --------------------------------------------------------------------

    /// The bindings a draft of `real` at `index` covers; None: no such one.
    fn chosen(real: Option<&Input>, index: Option<i64>) -> Option<Vec<Binding>> {
        match real {
            None => {
                if index.is_none_or(|i| i < 0) {
                    Some(Vec::new())
                } else {
                    None
                }
            }
            Some(item) => match index {
                None => Some(item.bindings.clone()),
                Some(i) if i < 0 => Some(Vec::new()),
                Some(i) => usize::try_from(i)
                    .ok()
                    .and_then(|i| item.bindings.get(i))
                    .map(|b| vec![b.clone()]),
            },
        }
    }

    /// Python `binding_fingerprint`: a binding and every action in it as text.
    fn binding_fingerprint(&self, binding: &Binding) -> String {
        let mut chunks: Vec<String> = actions::reachable(
            &self.doc.library,
            std::slice::from_ref(&binding.root_action),
        )
        .into_iter()
        .filter_map(|id| self.doc.action(id))
        .map(actions::et_tostring)
        .collect();
        chunks.push(actions::et_tostring(&binding_element(binding)));
        chunks.join("\n")
    }

    /// Python `bindings_fingerprint`.
    fn bindings_fingerprint(&self, bindings: &[Binding]) -> String {
        bindings
            .iter()
            .map(|b| self.binding_fingerprint(b))
            .collect::<Vec<_>>()
            .join("\n--\n")
    }

    /// Python `Library.draft`: a pane copy of an input: every binding (`index` None or < 0),
    /// the binding at `index`, or one new empty binding (`blank`, or an input with none).
    /// `key` names the input when `real` doesn't exist yet; `real` is the input being
    /// edited, if it exists. [`Draft::whole`] tells whether it holds every binding the input
    /// had.
    ///
    /// # Errors
    /// A draft needs `real` or `key`.
    pub fn open_draft(
        &mut self,
        real: Option<&InputKey>,
        index: Option<i64>,
        key: Option<&InputKey>,
        blank: bool,
    ) -> Result<DraftId> {
        let Some(shadow_key) = key.or(real).cloned() else {
            return Err(profile_error("A draft needs an input."));
        };
        let real_input = real.and_then(|k| self.input(k)).cloned();
        let index = index.filter(|i| *i >= 0);
        let draft_index = if blank { Some(-1) } else { index };
        let chosen = if blank {
            Vec::new()
        } else {
            Self::chosen(real_input.as_ref(), draft_index).unwrap_or_default()
        };
        let base = self.bindings_fingerprint(&chosen);
        let id = DraftId(self.next_draft);
        self.next_draft += 1;
        self.drafts.push(Draft {
            id,
            item: Input {
                device_id: shadow_key.device_id.clone(),
                input_type: shadow_key.input_type.name().to_owned(),
                mode: shadow_key.mode.clone(),
                input_id: shadow_key.input_id.to_string(),
                osc_uid: None,
                bindings: Vec::new(),
                action_name: String::new(),
            },
            real: real.cloned(),
            index: draft_index,
            whole: false,
            originals: HashMap::new(),
            copies: HashMap::new(),
            base,
        });
        for binding in &chosen {
            self.copy_binding(binding, id);
        }
        let empty = {
            let draft = self
                .draft_mut(id)
                .unwrap_or_else(|| unreachable!("just pushed"));
            draft.whole = draft.index.is_none() && !chosen.is_empty();
            draft.item.bindings.is_empty()
        };
        if empty {
            self.draft_add_binding(id);
            if let Some(draft) = self.draft_mut(id) {
                if draft.index.is_some() {
                    // A binding that went: OK adds the new one.
                    draft.index = Some(-1);
                }
            }
        }
        Ok(id)
    }

    fn copy_binding(&mut self, binding: &Binding, draft: DraftId) {
        let mut copies = self
            .draft_mut(draft)
            .map(|d| std::mem::take(&mut d.copies))
            .unwrap_or_default();
        self.clone_action(&binding.root_action, &mut copies, Mark::Draft(draft));
        let root = copies
            .get(&normalize_uuid(&binding.root_action))
            .cloned()
            .unwrap_or_else(|| binding.root_action.clone());
        let copy = Binding {
            root_action: root,
            behavior: binding.behavior.clone(),
            virtual_button: binding.virtual_button.clone(),
        };
        let place = self.draft_mut(draft).map(|d| {
            d.copies = copies;
            let descriptor = InputKey::of(&d.item).descriptor();
            d.item.bindings.push(copy.clone());
            descriptor
        });
        if let (Some(place), Ok(behavior)) = (place, InputType::from_name(&copy.behavior)) {
            self.bind_behavior(&copy.root_action, behavior, &place);
        }
    }

    /// Python `InputItem.add_item_binding` on a draft's input: a new binding with a new Root.
    /// Returns the root's id.
    pub fn draft_add_binding(&mut self, draft: DraftId) -> Option<String> {
        let behavior = self.draft(draft)?.item.input_type.clone();
        let root = self.create_root();
        self.draft_mut(draft)?.item.bindings.push(Binding {
            root_action: root.clone(),
            behavior,
            virtual_button: None,
        });
        self.note_edit();
        Some(root)
    }

    /// Python `InputItem.remove_item_binding` on a draft's input. Its actions stay in the
    /// library until the draft is committed or discarded.
    pub fn draft_remove_binding(&mut self, draft: DraftId, index: usize) -> bool {
        let Some(d) = self.draft_mut(draft) else {
            return false;
        };
        if index >= d.item.bindings.len() {
            return false;
        }
        d.item.bindings.remove(index);
        self.note_edit();
        true
    }

    /// A virtual button edit on a draft's binding (Python's `VirtualButtonModel` changed the
    /// pane copy's `VirtualAxisButton` / `VirtualHatButton` in place): replaces its
    /// `<virtual-button>`.
    ///
    /// # Errors
    /// No such draft or binding.
    pub fn draft_set_virtual_button(
        &mut self,
        draft: DraftId,
        index: usize,
        button: Element,
    ) -> Result<()> {
        let d = self
            .draft_mut(draft)
            .ok_or_else(|| profile_error("That action editor copy is closed."))?;
        let binding = d
            .item
            .bindings
            .get_mut(index)
            .ok_or_else(|| profile_error(format!("The editor copy has no binding {index}")))?;
        binding.virtual_button = Some(button);
        self.note_edit();
        Ok(())
    }

    /// A binding moved on a draft's input (Python `InputItemModel.dropAction` on the pane
    /// copy: `sequences.insert(to, sequences.pop(from))`).
    ///
    /// # Errors
    /// No such draft, or `from` / `to` outside its bindings.
    pub fn draft_move_binding(&mut self, draft: DraftId, from: usize, to: usize) -> Result<()> {
        let d = self
            .draft_mut(draft)
            .ok_or_else(|| profile_error("That action editor copy is closed."))?;
        let count = d.item.bindings.len();
        if from >= count || to >= count {
            return Err(profile_error(format!(
                "The editor copy has no binding {}",
                from.max(to)
            )));
        }
        let binding = d.item.bindings.remove(from);
        d.item.bindings.insert(to, binding);
        self.note_edit();
        Ok(())
    }

    /// Python `Library.adopt` / `Draft.adopt`: the action to put into the input being edited
    /// for a picked one: in a pane a live action (one an input uses) comes in as a copy until
    /// OK (decision A4); a new action, or one already in the draft, comes back as it is.
    pub fn adopt(&mut self, draft: Option<DraftId>, action: &str) -> String {
        let Some(draft) = draft.filter(|d| self.draft(*d).is_some()) else {
            return action.to_owned();
        };
        let found = self.draft(draft).map(|d| {
            (
                d.originals.contains_key(action),
                d.copies.get(&normalize_uuid(action)).cloned(),
            )
        });
        let Some((is_copy, existing)) = found else {
            return action.to_owned();
        };
        if is_copy {
            return action.to_owned();
        }
        if let Some(existing) = existing {
            if self.doc.action(&existing).is_some() {
                return existing;
            }
        }
        if !self.in_use().contains(action) {
            // New ("+"), or already this pane's own.
            return action.to_owned();
        }
        let mut copies = self
            .draft_mut(draft)
            .map(|d| std::mem::take(&mut d.copies))
            .unwrap_or_default();
        let copy = self.clone_action(action, &mut copies, Mark::Draft(draft));
        if let Some(d) = self.draft_mut(draft) {
            d.copies = copies;
        }
        copy.unwrap_or_else(|| action.to_owned())
    }

    /// The copies a draft made that are still in the library (Python `_copies_of`).
    fn copies_of(&self, draft: &Draft) -> Vec<String> {
        draft
            .originals
            .keys()
            .filter(|c| self.doc.action(c).is_some())
            .cloned()
            .collect()
    }

    /// Python `Library.commit`: writes the draft onto the input (OK): every binding (index
    /// None), the binding at an index, or a new binding (index < 0); `CommitAt::Own`: the
    /// bindings the draft covers. `real` is the input (made here when the draft began
    /// without one). Returns the binding's index (0 for every binding). The draft is closed.
    ///
    /// A copy takes its original's place: the original gets the copy's content and keeps its
    /// id, so every input using a shared action gets the edit (decision A1). What the old
    /// bindings held and nothing uses any more is released.
    ///
    /// # Errors
    /// "That action editor copy is closed." for a draft that isn't open; `DRAFT_OUTDATED`
    /// (nothing written) when the input changed since the draft began (05 Q8).
    pub fn commit(&mut self, draft: DraftId, real: &InputKey, at: CommitAt) -> Result<usize> {
        self.note_edit();
        let Some(draft) = self.draft(draft).cloned() else {
            return Err(GremlinError::Gremlin(
                "That action editor copy is closed.".into(),
            ));
        };
        let index = match at {
            CommitAt::Own => draft.index,
            CommitAt::At(index) => index,
        };
        self.get_or_create_input(real);
        let real_input = self
            .input(real)
            .cloned()
            .unwrap_or_else(|| unreachable!("the input was just made"));
        if index.is_none_or(|i| i >= 0) {
            let current =
                Self::chosen(Some(&real_input), index).map(|now| self.bindings_fingerprint(&now));
            if current.as_deref() != Some(draft.base.as_str()) {
                return Err(GremlinError::Gremlin(DRAFT_OUTDATED.into()));
            }
        }
        let old: Vec<Binding> = match index {
            None => real_input.bindings.clone(),
            Some(i) if i >= 0 => usize::try_from(i)
                .ok()
                .and_then(|i| real_input.bindings.get(i))
                .cloned()
                .into_iter()
                .collect(),
            Some(_) => Vec::new(),
        };
        let old_roots: Vec<String> = old.iter().map(|b| b.root_action.clone()).collect();
        let old_actions: Vec<String> = actions::reachable(&self.doc.library, &old_roots)
            .into_iter()
            .map(str::to_owned)
            .collect();

        let tree: Vec<String> = actions::reachable(&self.doc.library, &draft.roots())
            .into_iter()
            .map(str::to_owned)
            .collect();
        // copy id -> the original it takes the place of.
        let mut target: HashMap<String, String> = HashMap::new();
        for id in &tree {
            let Some(oid) = draft.originals.get(id) else {
                continue;
            };
            let (Some(copy), Some(original)) = (self.doc.action(id), self.doc.action(oid)) else {
                continue;
            };
            if oid != id && copy.attribute("type") == original.attribute("type") {
                target.insert(id.clone(), oid.clone());
            }
        }
        for (copy_id, oid) in &target {
            let Some(mut content) = self.doc.action(copy_id).cloned() else {
                continue;
            };
            content.set_attribute("id", oid);
            if let Some(slot) = self
                .doc
                .library
                .iter_mut()
                .find(|a| a.attribute("id") == Some(oid.as_str()))
            {
                *slot = content;
            }
        }
        let last: Vec<String> = tree
            .iter()
            .map(|id| target.get(id).unwrap_or(id).clone())
            .collect();
        if !target.is_empty() {
            let wanted: HashSet<&str> = last.iter().map(String::as_str).collect();
            for action in &mut self.doc.library {
                if action.attribute("id").is_some_and(|id| wanted.contains(id)) {
                    point_at(action, &target);
                }
            }
        }
        let moved: Vec<Binding> = draft
            .item
            .bindings
            .iter()
            .map(|b| Binding {
                root_action: target
                    .get(&b.root_action)
                    .cloned()
                    .unwrap_or_else(|| b.root_action.clone()),
                behavior: b.behavior.clone(),
                virtual_button: b.virtual_button.clone(),
            })
            .collect();
        self.doc
            .library
            .retain(|a| a.attribute("id").is_none_or(|id| !target.contains_key(id)));

        let result;
        {
            let input = self
                .input_mut(real)
                .unwrap_or_else(|| unreachable!("the input was just made"));
            match index {
                None => {
                    input.bindings = moved;
                    result = 0;
                }
                Some(i) if i >= 0 => {
                    let at = usize::try_from(i).unwrap_or(0);
                    match moved.into_iter().next() {
                        Some(first) => input.bindings[at] = first,
                        None => {
                            input.bindings.remove(at);
                        }
                    }
                    result = at;
                }
                Some(_) => {
                    input.bindings.extend(moved.into_iter().take(1));
                    result = input.bindings.len().saturating_sub(1);
                }
            }
        }
        self.drafts.retain(|d| d.id != draft.id);
        self.sync();
        // Copies the pane made but no longer holds go too.
        let mut gone = old_actions;
        gone.extend(self.copies_of(&draft));
        self.release(&gone);
        Ok(result)
    }

    /// Python `Library.discard`: throws a draft away (Cancel, close); nothing it made stays.
    pub fn discard(&mut self, draft: Option<DraftId>) {
        self.note_edit();
        let Some(draft) = draft else { return };
        let Some(pos) = self.drafts.iter().position(|d| d.id == draft) else {
            return;
        };
        let draft = self.drafts.remove(pos);
        let mut roots = draft.roots();
        roots.extend(self.copies_of(&draft));
        self.release(&roots);
    }

    /// The drafts that match their input now (the start of Python's `keeping_drafts_current`).
    pub(super) fn drafts_current(&self) -> Vec<DraftId> {
        self.drafts
            .iter()
            .filter(|d| {
                d.real
                    .as_ref()
                    .and_then(|k| self.input(k))
                    .and_then(|real| Self::chosen(Some(real), d.index))
                    .is_some_and(|now| self.bindings_fingerprint(&now) == d.base)
            })
            .map(|d| d.id)
            .collect()
    }

    /// The end of Python's `keeping_drafts_current`: a draft that matched its input before
    /// still matches after, so OK isn't refused for it.
    pub(super) fn keep_drafts_current(&mut self, current: &[DraftId]) {
        let bases: Vec<(DraftId, String)> = current
            .iter()
            .filter_map(|id| {
                let d = self.draft(*id)?;
                let real = self.input(d.real.as_ref()?)?;
                let now = Self::chosen(Some(real), d.index)?;
                Some((*id, self.bindings_fingerprint(&now)))
            })
            .collect();
        for (id, base) in bases {
            if let Some(d) = self.draft_mut(id) {
                d.base = base;
            }
        }
    }

    /// Python `Library.pick_list`: the actions an action's pick list offers: the current
    /// one, those in the input being edited (`item`, the pane's draft), and those an input
    /// uses. A draft copy hides the action it stands in for, so it isn't listed twice.
    pub fn pick_list(
        &self,
        predicate: impl Fn(&Element) -> bool,
        current: Option<&str>,
        item: Option<&ItemRef>,
    ) -> Vec<String> {
        let mut mine: Vec<String> = current.map(str::to_owned).into_iter().collect();
        mine.extend(
            actions::reachable(&self.doc.library, &self.item_roots(item))
                .into_iter()
                .map(str::to_owned),
        );
        let mut originals = self.copied_from.clone();
        if let Some(ItemRef::Draft(id)) = item {
            if let Some(draft) = self.draft(*id) {
                originals.extend(draft.originals.clone());
            }
        }
        let hidden: HashSet<&String> = mine.iter().filter_map(|a| originals.get(a)).collect();
        let used = self.in_use();
        let in_use = self
            .doc
            .library
            .iter()
            .filter_map(|a| a.attribute("id"))
            .filter(|id| used.contains(*id))
            .map(str::to_owned);
        let mut ids: HashSet<String> = HashSet::new();
        let mut found = Vec::new();
        for id in mine.iter().cloned().chain(in_use) {
            if ids.contains(&id) || hidden.contains(&id) {
                continue;
            }
            if !self.doc.action(&id).is_some_and(&predicate) {
                continue;
            }
            ids.insert(id.clone());
            found.push(id);
        }
        found
    }

    // ---- creating ------------------------------------------------------------------

    /// Python `Library.create`: a new action of this type, the only way one is made.
    ///
    /// An action type that reuses by default (Merge Axis; `reuse`) hands back the first one
    /// an input of this profile uses; `item`: the input being edited, a pane's draft makes a
    /// reused live action come in as a copy until OK (decision A4). `env` gives what the
    /// defaults read from the rest of the program. None when the action can't be created
    /// here (no vJoy for Map to vJoy), or the type has no registered template.
    pub fn create_action(
        &mut self,
        tag: &str,
        behavior: InputType,
        item: Option<&ItemRef>,
        reuse: bool,
        env: &CreateEnv,
    ) -> Option<String> {
        self.note_edit();
        let rules = self.rules.clone()?;
        if reuse && rules.reuses_by_default(tag) {
            let used = self.in_use();
            let found = self
                .doc
                .library
                .iter()
                .filter(|a| a.attribute("type") == Some(tag))
                .filter_map(|a| a.attribute("id"))
                .find(|id| used.contains(*id))
                .map(str::to_owned);
            if let Some(id) = found {
                let draft = match item {
                    Some(ItemRef::Draft(d)) => Some(*d),
                    _ => None,
                };
                return Some(self.adopt(draft, &id));
            }
        }
        let first_mode = self.first_mode();
        let element = rules.create(tag, behavior, &first_mode, env, &mut *self.new_id)?;
        let id = element.attribute("id").unwrap_or_default().to_owned();
        self.add_action(element);
        self.made_types.insert(id.clone(), behavior);
        Some(id)
    }

    /// The binding header's behaviour change in a pane (Python `InputItemBindingModel.
    /// _set_behavior` on the draft's input): a new virtual button when one is needed, and the
    /// root's actions removed.
    ///
    /// # Errors
    /// No such draft or binding.
    pub fn draft_set_behavior(
        &mut self,
        draft: DraftId,
        index: usize,
        behavior: InputType,
    ) -> Result<()> {
        let d = self
            .draft_mut(draft)
            .ok_or_else(|| profile_error("That action editor copy is closed."))?;
        let input_type = InputType::from_name(&d.item.input_type).unwrap_or(InputType::Invalid);
        let binding = d
            .item
            .bindings
            .get_mut(index)
            .ok_or_else(|| profile_error(format!("The editor copy has no binding {index}")))?;
        if InputType::from_name(&binding.behavior).ok() == Some(behavior) {
            return Ok(());
        }
        binding.behavior = behavior.name().to_owned();
        binding.virtual_button = if needs_virtual_button(input_type, behavior) {
            default_virtual_button(input_type)
        } else {
            None
        };
        let root = binding.root_action.clone();
        let removed = self
            .doc
            .library
            .iter_mut()
            .find(|a| a.attribute("id") == Some(root.as_str()))
            .map(actions::clear_containers)
            .unwrap_or_default();
        self.release(&removed);
        self.note_edit();
        Ok(())
    }

    // ---- all-or-nothing change -----------------------------------------------------

    /// Registers something outside the model that [`change`](Self::change) must put back:
    /// `guard` takes a snapshot (the Logical Device's rows, OSC's rows) and gives the undo.
    pub fn add_change_guard(&mut self, guard: impl Fn() -> ChangeUndo + Send + 'static) {
        self.change_guards.push(Box::new(guard));
    }

    /// Python `Library.change`: an all-or-nothing change. If `change` fails (an error, or
    /// a panic), the library, the profile's inputs and their bindings, the modes, the open
    /// drafts and the device list are put back as they were, then the failure goes on. What
    /// the change guards cover (Logical Device and OSC rows) is put back by them. Settings,
    /// scripts and the Startup Mode are not (as in Python).
    ///
    /// As in Python, an action changed in place (an edit that keeps the action) is not put
    /// back; one that was deleted, or replaced by another action under the same id, is.
    pub fn change<T>(&mut self, change: impl FnOnce(&mut Self) -> Result<T>) -> Result<T> {
        self.note_edit();
        let library: Vec<(Element, u64)> = self
            .doc
            .library
            .iter()
            .map(|a| {
                let gen = self.object_of(a.attribute("id").unwrap_or_default());
                (a.clone(), gen)
            })
            .collect();
        let drafts = self.drafts.clone();
        let groups = self.groups.clone();
        let modes = self.doc.modes.clone();
        let devices = self.doc.devices.clone();
        let undo: Vec<ChangeUndo> = self.change_guards.iter().map(|g| g()).collect();
        let outcome = catch_unwind(AssertUnwindSafe(|| change(self)));
        let failure = match outcome {
            Ok(Ok(value)) => return Ok(value),
            Ok(Err(error)) => Ok(error),
            Err(panic) => Err(panic),
        };
        // The old dict, with the same objects: an action edited in place keeps its edit; one
        // deleted or replaced by another object comes back as it was.
        let current = std::mem::take(&mut self.doc.library);
        for (element, gen) in library {
            let id = element.attribute("id").unwrap_or_default().to_owned();
            let kept = current
                .iter()
                .find(|c| c.attribute("id") == Some(id.as_str()))
                .filter(|_| self.object_of(&id) == gen);
            match kept {
                Some(c) => self.doc.library.push(c.clone()),
                None => {
                    self.obj_gen.insert(id, gen);
                    self.doc.library.push(element);
                }
            }
        }
        self.drafts = drafts;
        self.groups = groups;
        self.doc.modes = modes;
        self.doc.devices = devices;
        for undo in undo {
            undo();
        }
        self.sync();
        self.note_edit();
        match failure {
            Ok(error) => Err(error),
            Err(panic) => resume_unwind(panic),
        }
    }

    // ---- what a save leaves out ----------------------------------------------------

    /// What a save looks at: the actions inputs use.
    fn save_scope(&self) -> HashSet<String> {
        self.in_use()
    }

    /// Python `Library.unfinished_actions`: what a save would leave out, "<action>: <first
    /// error>" for each unfinished action an input uses, so the user can be asked first.
    pub fn unfinished_actions(&self) -> Vec<String> {
        let Some(rules) = &self.rules else {
            return Vec::new();
        };
        let scope = self.save_scope();
        self.doc
            .library
            .iter()
            .filter(|a| a.attribute("id").is_some_and(|id| scope.contains(id)))
            .filter_map(|a| rules.unfinished_text(a))
            .collect()
    }

    /// Python `Library.prune_for_save`: an explicit save: unfinished actions leave the
    /// actions inputs use. Drafts (an open pane) and actions kept for Undo are not touched
    /// (05 S34). Checking for unsaved work must not call this.
    pub fn prune_for_save(&mut self) {
        self.note_edit();
        let current = self.drafts_current();
        self.drop_invalid(false);
        self.keep_drafts_current(&current);
    }

    /// Python `Library.drop_invalid_actions`: removes unfinished children from every library
    /// action, drafts and unused ones included. A save uses
    /// [`prune_for_save`](Self::prune_for_save) instead.
    pub fn drop_invalid_actions(&mut self) {
        self.note_edit();
        self.drop_invalid(true);
    }

    /// Python `Library._drop_invalid`: a child that is unfinished, or not in the library (a
    /// file listing it couldn't be loaded), goes. Again until nothing changes.
    fn drop_invalid(&mut self, everything: bool) {
        let mut changed = true;
        while changed {
            changed = false;
            let parents: HashSet<String> = if everything {
                self.doc
                    .library
                    .iter()
                    .filter_map(|a| a.attribute("id").map(str::to_owned))
                    .collect()
            } else {
                self.save_scope()
            };
            let valid: HashSet<String> = self
                .doc
                .library
                .iter()
                .filter(|a| self.rules.as_ref().is_none_or(|r| r.is_valid(a)))
                .filter_map(|a| a.attribute("id").map(str::to_owned))
                .collect();
            for action in &mut self.doc.library {
                if !action
                    .attribute("id")
                    .is_some_and(|id| parents.contains(id))
                {
                    continue;
                }
                for container in filled_containers(action) {
                    let before = container.children.len();
                    container.children.retain(|n| match n {
                        Node::Element(e) => e.text().is_some_and(|t| valid.contains(t.trim())),
                        Node::Text(_) => true,
                    });
                    changed |= container.children.len() != before;
                }
            }
        }
        self.sync();
    }

    // ---- vJoy outputs --------------------------------------------------------------

    /// Python `Profile.vjoy_outputs_used`: the vJoy outputs inputs already send to in this
    /// mode: every input of the profile (sticks not plugged in, the Logical Device), and Map
    /// to vJoy actions inside others (Condition, Chain, Tempo...) too (08 Q7, GL-189). A
    /// binding without a root action has none (GL-190). The one "used" rule for Auto Mapping
    /// Tool and a new Map to vJoy (05 S115); macro vJoy steps don't count.
    pub fn vjoy_outputs_used(&self, mode: &str) -> Vec<VjoyInput> {
        let mut used = Vec::new();
        for input in self.inputs().filter(|i| i.mode == mode) {
            // Each action once per input, as two bindings may share one.
            let mut seen: HashSet<&str> = HashSet::new();
            for binding in &input.bindings {
                self.walk_vjoy(&binding.root_action, &mut seen, &mut used);
            }
        }
        used
    }

    fn walk_vjoy<'a>(&'a self, id: &str, seen: &mut HashSet<&'a str>, used: &mut Vec<VjoyInput>) {
        let Some(action) = self.doc.action(id) else {
            return;
        };
        let Some(own) = action.attribute("id") else {
            return;
        };
        if !seen.insert(own) {
            return;
        }
        if action.attribute("type") == Some("map-to-vjoy") {
            let number = |name: &str| crate::pyfloat::python_int(&property_value(action, name)?);
            let kind = property_value(action, "vjoy-input-type")
                .and_then(|t| InputType::from_name(t.trim()).ok());
            if let (Some(vjoy_id), Some(input_type), Some(input_id)) =
                (number("vjoy-device-id"), kind, number("vjoy-input-id"))
            {
                used.push(VjoyInput {
                    vjoy_id,
                    input_type,
                    input_id,
                });
            }
        }
        for child in actions::child_ids(action) {
            self.walk_vjoy(&child, seen, used);
        }
    }
}
