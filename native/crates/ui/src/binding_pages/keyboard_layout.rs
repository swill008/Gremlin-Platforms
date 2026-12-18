// SPDX-License-Identifier: GPL-3.0-only

//! The Keyboard page's rules (05 S128, CF-Q7; moved from `gremlin/ui/keyboard_layout.py`): the
//! key list's store (order, groups, your names), the page hooks (Delete rules, Add Key, live
//! tint) and the texts. The shared rows, filters, Undo and pane are
//! [`ControlLayout`](super::control_layout::ControlLayout); this page is a
//! [`Page`](super::control_layout::Page) over a [`KeyboardBackend`].
//!
//! No Qt. The Keyboard module file's layout and names (the store's unsaved layouts, `modules`
//! store), the key table and the profile come through [`KeyboardEnv`] and
//! [`ProfileAccess`](super::control_layout::ProfileAccess).

use std::cell::{Cell, RefCell};
use std::cmp::Ordering;
use std::rc::Rc;

use gremlin_core::event::InputType;
use gremlin_core::pytext;
use gremlin_core::search_tags;
use serde_json::{json, Value};

use super::control_layout::{
    parent_key, py_int, Event, InputKey, Item, Link, Page, ProfileAccess, Raise, Res, Row,
    RowChange,
};
use super::live_follow::{follows, FollowState, LiveInputs};

pub const DEVICE_NAME: &str = "Keyboard";
const KEY_PREFIX: &str = "key:";

/// A key as the profile holds it: (scan code, extended).
pub type Code = (i64, bool);

/// `key_id`: scan code, extended flag in bit 16.
pub fn key_id(scan: i64, extended: bool) -> i64 {
    (scan & 0xFFFF) | (i64::from(extended) << 16)
}

/// `key_code`: the profile's key of a key id.
pub fn key_code(ident: i64) -> Code {
    (ident & 0xFFFF, ident & 0x10000 != 0)
}

/// `key_row`: the parent row key of a key.
pub fn key_row(code: Code) -> String {
    parent_key(InputType::Keyboard, key_id(code.0, code.1))
}

/// `_keys_text`.
pub fn keys_text(count: i64) -> String {
    if count <= 0 {
        "Empty".into()
    } else if count == 1 {
        "1 key".into()
    } else {
        format!("{count} keys")
    }
}

/// One part of a natural sort key: text (case-folded) or a number (digits without leading
/// zeros, so any length compares right).
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum NaturalPart {
    Text(String),
    Number(String),
}

/// `gremlin.common.natural_key`: numbers by value, capitals ignored, the text breaks ties
/// (`re.split(r"(\d+)", text)`: text, number, text, ... text).
pub fn natural_key(text: &str) -> (Vec<NaturalPart>, String) {
    let mut parts = Vec::new();
    let mut current = String::new();
    let mut digits = String::new();
    let number = |digits: &str| NaturalPart::Number(digits.trim_start_matches('0').to_owned());
    for c in text.chars() {
        match pytext::decimal_digit(c) {
            Some(d) => {
                if digits.is_empty() {
                    parts.push(NaturalPart::Text(pytext::casefold(&current)));
                    current.clear();
                }
                digits.push(char::from_digit(d, 10).unwrap_or('0'));
            }
            None => {
                if !digits.is_empty() {
                    parts.push(number(&digits));
                    digits.clear();
                }
                current.push(c);
            }
        }
    }
    if digits.is_empty() {
        parts.push(NaturalPart::Text(pytext::casefold(&current)));
    } else {
        parts.push(number(&digits));
        parts.push(NaturalPart::Text(String::new()));
    }
    (parts, text.to_owned())
}

pub(crate) fn natural_cmp(a: &str, b: &str) -> Ordering {
    let (ka, ta) = natural_key(a);
    let (kb, tb) = natural_key(b);
    let by_len = |x: &NaturalPart, y: &NaturalPart| match (x, y) {
        (NaturalPart::Number(p), NaturalPart::Number(q)) => {
            p.len().cmp(&q.len()).then_with(|| p.cmp(q))
        }
        _ => x.cmp(y),
    };
    for (x, y) in ka.iter().zip(kb.iter()) {
        let o = by_len(x, y);
        if o != Ordering::Equal {
            return o;
        }
    }
    ka.len().cmp(&kb.len()).then_with(|| ta.cmp(&tb))
}

/// The Keyboard module file's layout (`store.layout_for`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct KeyLayout {
    pub groups: Vec<String>,
    pub order: Vec<String>,
    pub group_of: Vec<(String, String)>,
}

/// What the key list reads from the program.
pub trait KeyboardEnv {
    /// `store.layout_for(GUID_TEXT, "Keyboard")`: the unsaved layout, else the file's.
    fn layout(&self) -> KeyLayout;
    /// `store.friendly_name_for`: your name for a key, unsaved included; `""` none.
    fn friendly_name_for(&self, ident: i64) -> String;
    /// `store.friendly_name`: the file's name for a key.
    fn friendly_name(&self, ident: i64) -> String;
    /// `store.set_pending_layout(GUID_TEXT, layout, names, "Keyboard")` (the layout is
    /// normalised already; names are `(key:<id>, name)` in Python's dict order).
    fn set_pending(&mut self, layout: &KeyLayout, names: &[(String, String)]);
    /// The profile's keys in any mode, profile order (`profile.inputs[GUID]`).
    fn profile_codes(&self) -> Vec<Code>;
    /// `key_name(code)`.
    fn key_name(&self, code: Code) -> String;
    /// `keyboard.key_from_code(*code).virtual_code`; `None` where Python raises.
    fn virtual_code(&self, code: Code) -> Option<i64>;
}

/// `KeyboardLayoutStore`: order, groups and names of the keys.
#[derive(Debug, Clone, Default)]
pub struct KeyboardStore {
    /// A "discarded" or "replaced" notice arrived while a step ran: Python loaded the store at
    /// once, in the middle of the step. Here it loads at the next point the store is free:
    /// right after the layout is handed to the unsaved layouts (where the notice came from),
    /// else at the next rebuild. Shared with [`KeyLive`].
    pub reload: Rc<Cell<bool>>,
    groups: Vec<String>,
    order: Vec<i64>,
    group_of: Vec<(i64, String)>,
    names: Vec<(i64, String)>,
}

fn omap_get<V>(map: &[(i64, V)], key: i64) -> Option<&V> {
    map.iter().find(|(k, _)| *k == key).map(|(_, v)| v)
}

fn omap_set<V>(map: &mut Vec<(i64, V)>, key: i64, value: V) {
    match map.iter_mut().find(|(k, _)| *k == key) {
        Some(entry) => entry.1 = value,
        None => map.push((key, value)),
    }
}

/// `" ".join(text.split())`.
pub(crate) fn squash(text: &str) -> String {
    text.split(pytext::is_space)
        .filter(|p| !p.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
}

/// A `GremlinError`'s message (the page logs it and raises).
pub type StoreErr = String;

impl KeyboardStore {
    pub fn new() -> Self {
        Self::default()
    }

    /// `load`: what the page shows, the unsaved layout else the file's.
    pub fn load(&mut self, env: &dyn KeyboardEnv) {
        let layout = env.layout();
        let ident = |key: &str| -> Option<i64> {
            let rest = key.strip_prefix(KEY_PREFIX)?;
            py_int(rest)
        };
        self.groups = layout.groups.clone();
        self.order = layout.order.iter().filter_map(|k| ident(k)).collect();
        self.group_of = Vec::new();
        for (k, name) in &layout.group_of {
            if let Some(i) = ident(k) {
                omap_set(&mut self.group_of, i, name.clone());
            }
        }
        self.names.clear();
    }

    fn name_of(&self, env: &dyn KeyboardEnv, ident: i64) -> String {
        match omap_get(&self.names, ident) {
            Some(n) => n.clone(),
            None => env.friendly_name_for(ident),
        }
    }

    /// `_layout_doc`: `store.normalize_layout` over the page's lists.
    fn layout_doc(&self) -> KeyLayout {
        let mut groups: Vec<String> = Vec::new();
        for g in &self.groups {
            let t = pytext::strip(g).to_owned();
            if !t.is_empty() && !groups.contains(&t) {
                groups.push(t);
            }
        }
        let mut order: Vec<String> = Vec::new();
        for i in &self.order {
            let t = format!("{KEY_PREFIX}{i}");
            if !order.contains(&t) {
                order.push(t);
            }
        }
        let mut group_of: Vec<(String, String)> = Vec::new();
        for (i, name) in &self.group_of {
            let text = pytext::strip(name).to_owned();
            let key = format!("{KEY_PREFIX}{i}");
            if groups.contains(&text) {
                match group_of.iter_mut().find(|(k, _)| *k == key) {
                    Some(e) => e.1 = text,
                    None => group_of.push((key, text)),
                }
            }
        }
        KeyLayout {
            groups,
            order,
            group_of,
        }
    }

    fn save(&mut self, env: &mut dyn KeyboardEnv, back: &[(i64, String)]) {
        // `{**back, **self._names}`: back's keys first, then the new ones.
        let mut names: Vec<(i64, String)> = back.to_vec();
        for (i, n) in &self.names {
            omap_set(&mut names, *i, n.clone());
        }
        let names: Vec<(String, String)> = names
            .into_iter()
            .map(|(i, n)| (format!("{KEY_PREFIX}{i}"), n))
            .collect();
        env.set_pending(&self.layout_doc(), &names);
        // A notice that came while it was handed over: the store reads the layout again now,
        // as Python's listener did, and the rest of the step goes on with it.
        if self.reload.take() {
            self.load(&*env);
        }
    }

    // --- Undo.

    pub fn memento(&self) -> Value {
        let map = |v: &[(i64, String)]| {
            Value::Object(v.iter().map(|(k, n)| (k.to_string(), json!(n))).collect())
        };
        json!({
            "groups": self.groups,
            "order": self.order,
            "group_of": map(&self.group_of),
            "names": map(&self.names),
        })
    }

    pub fn restore(&mut self, env: &mut dyn KeyboardEnv, memo: &Value) {
        let read = |v: &Value| -> Vec<(i64, String)> {
            v.as_object()
                .map(|o| {
                    o.iter()
                        .map(|(k, n)| (k.parse().unwrap_or(0), n.as_str().unwrap_or("").to_owned()))
                        .collect()
                })
                .unwrap_or_default()
        };
        let new_names = read(&memo["names"]);
        // A name set since goes back to the file's (a set difference: ascending ids, as
        // CPython iterates small ints).
        let mut gone: Vec<i64> = self
            .names
            .iter()
            .map(|(i, _)| *i)
            .filter(|i| omap_get(&new_names, *i).is_none())
            .collect();
        gone.sort_unstable();
        let back: Vec<(i64, String)> = gone.iter().map(|i| (*i, env.friendly_name(*i))).collect();
        self.groups = memo["groups"]
            .as_array()
            .map(|a| {
                a.iter()
                    .map(|x| x.as_str().unwrap_or("").to_owned())
                    .collect()
            })
            .unwrap_or_default();
        self.order = memo["order"]
            .as_array()
            .map(|a| a.iter().filter_map(Value::as_i64).collect())
            .unwrap_or_default();
        self.group_of = read(&memo["group_of"]);
        self.names = new_names;
        self.save(env, &back);
    }

    // --- Reading.

    fn all_codes(&self, env: &dyn KeyboardEnv) -> Vec<(i64, Code)> {
        let mut codes: Vec<(i64, Code)> = Vec::new();
        for code in env.profile_codes() {
            let ident = key_id(code.0, code.1);
            if !codes.iter().any(|(i, _)| *i == ident) {
                codes.push((ident, code));
            }
        }
        for ident in &self.order {
            if !codes.iter().any(|(i, _)| i == ident) {
                codes.push((*ident, key_code(*ident)));
            }
        }
        codes
    }

    pub fn group_names(&self) -> Vec<String> {
        self.groups.clone()
    }

    fn item(&self, env: &dyn KeyboardEnv, ident: i64, code: Code) -> Item {
        let group = omap_get(&self.group_of, ident).cloned().unwrap_or_default();
        let group = if self.groups.contains(&group) {
            group
        } else {
            String::new()
        };
        let system = env.key_name(code);
        let second = self.name_of(env, ident);
        let row_title = if second.is_empty() {
            system.clone()
        } else {
            format!("{system}   {second}")
        };
        let choice = if second.is_empty() {
            system.clone()
        } else {
            format!("{system} — {second}")
        };
        Item {
            kind: InputType::Keyboard,
            id: ident,
            identifier: ident.to_string(),
            group: if group.is_empty() { None } else { Some(group) },
            system_name: system.clone(),
            second_name: second,
            label: system,
            row_title,
            choice_label: choice,
            hide_system: None,
            code: Some(code),
        }
    }

    fn idents(&self, env: &dyn KeyboardEnv, codes: &[(i64, Code)]) -> Vec<i64> {
        let mut seen: Vec<i64> = Vec::new();
        let mut out: Vec<i64> = Vec::new();
        for i in &self.order {
            if !seen.contains(i) {
                seen.push(*i);
                if codes.iter().any(|(c, _)| c == i) {
                    out.push(*i);
                }
            }
        }
        let listed: Vec<i64> = out.clone();
        let mut rest: Vec<&(i64, Code)> =
            codes.iter().filter(|(i, _)| !listed.contains(i)).collect();
        let sort_key = |code: Code| match env.virtual_code(code) {
            Some(v) => (0_u8, v, code),
            None => (1, 0, code),
        };
        rest.sort_by_key(|(_, code)| sort_key(*code));
        out.extend(rest.into_iter().map(|(i, _)| *i));
        out
    }

    pub fn ordered(&self, env: &dyn KeyboardEnv) -> Vec<Item> {
        let codes = self.all_codes(env);
        self.idents(env, &codes)
            .into_iter()
            .filter_map(|i| {
                codes
                    .iter()
                    .find(|(c, _)| *c == i)
                    .map(|(_, code)| self.item(env, i, *code))
            })
            .collect()
    }

    pub fn exists(&self, env: &dyn KeyboardEnv, identifier: &str) -> bool {
        py_int(identifier).is_some_and(|i| self.all_codes(env).iter().any(|(c, _)| *c == i))
    }

    pub fn get(&self, env: &dyn KeyboardEnv, identifier: &str) -> Option<Item> {
        let ident = py_int(identifier)?;
        let codes = self.all_codes(env);
        codes
            .iter()
            .find(|(c, _)| *c == ident)
            .map(|(_, code)| self.item(env, ident, *code))
    }

    // --- Edits.

    fn ensure(&mut self, name: &str) -> String {
        let text = squash(name);
        if text.is_empty() {
            return text;
        }
        let folded = pytext::casefold(&text);
        if let Some(existing) = self.groups.iter().find(|g| pytext::casefold(g) == folded) {
            return existing.clone();
        }
        self.groups.push(text.clone());
        text
    }

    pub fn ensure_group(&mut self, env: &mut dyn KeyboardEnv, name: &str) {
        self.ensure(name);
        self.save(env, &[]);
    }

    pub fn rename_group(
        &mut self,
        env: &mut dyn KeyboardEnv,
        old_name: &str,
        new_name: &str,
    ) -> Result<(), StoreErr> {
        let old = pytext::strip(old_name).to_owned();
        let new = squash(new_name);
        if old.is_empty() || !self.groups.contains(&old) {
            return Err(format!("There's no group named '{old_name}'."));
        }
        if new.is_empty() {
            return Err("Give the group a name.".into());
        }
        let folded = pytext::casefold(&new);
        if let Some(clash) = self
            .groups
            .iter()
            .find(|n| **n != old && pytext::casefold(n) == folded)
        {
            return Err(format!(
                "There's already a group named '{clash}'. Choose another name."
            ));
        }
        for g in &mut self.groups {
            if *g == old {
                g.clone_from(&new);
            }
        }
        for (_, n) in &mut self.group_of {
            if *n == old {
                n.clone_from(&new);
            }
        }
        self.save(env, &[]);
        Ok(())
    }

    pub fn delete_group(&mut self, env: &mut dyn KeyboardEnv, name: &str) {
        let text = pytext::strip(name).to_owned();
        self.groups.retain(|n| *n != text);
        self.group_of.retain(|(_, n)| *n != text);
        self.save(env, &[]);
    }

    pub fn place(
        &mut self,
        env: &mut dyn KeyboardEnv,
        identifier: &str,
        group: Option<&str>,
        before: Option<&str>,
    ) -> Result<(), Raise> {
        let Some(ident) = py_int(identifier) else {
            return Err(Raise::new(
                "ValueError",
                &format!(
                    "invalid literal for int() with base 10: {}",
                    gremlin_core::py_repr::str_repr(identifier)
                ),
            ));
        };
        let folder = self.ensure(group.unwrap_or(""));
        if folder.is_empty() {
            self.group_of.retain(|(i, _)| *i != ident);
        } else {
            omap_set(&mut self.group_of, ident, folder);
        }
        let codes = self.all_codes(env);
        let mut order: Vec<i64> = self
            .idents(env, &codes)
            .into_iter()
            .filter(|i| *i != ident)
            .collect();
        let before = before.and_then(py_int);
        match before.and_then(|b| order.iter().position(|i| *i == b)) {
            Some(at) if before != Some(ident) => order.insert(at, ident),
            _ => order.push(ident),
        }
        self.order = order;
        self.save(env, &[]);
        Ok(())
    }

    pub fn move_group_before(
        &mut self,
        env: &mut dyn KeyboardEnv,
        name: &str,
        before: Option<&str>,
    ) {
        let text = pytext::strip(name).to_owned();
        if !self.groups.contains(&text) {
            return;
        }
        self.groups.retain(|n| *n != text);
        match before
            .filter(|b| !b.is_empty())
            .and_then(|b| self.groups.iter().position(|g| g == b))
        {
            Some(at) => self.groups.insert(at, text),
            None => self.groups.push(text),
        }
        self.save(env, &[]);
    }

    /// `"system"`: by key name; `"user"`: by your name, else the key name.
    pub fn sort_within(&mut self, env: &mut dyn KeyboardEnv, how: &str) {
        let items = self.ordered(env);
        let mut order: Vec<i64> = Vec::new();
        let mut folders = vec![String::new()];
        folders.extend(self.groups.clone());
        for folder in folders {
            let mut bucket: Vec<&Item> = items.iter().filter(|i| i.group_str() == folder).collect();
            if how == "user" {
                bucket.sort_by(|a, b| {
                    let name = |i: &Item| {
                        if i.second_name.is_empty() {
                            i.system_name.clone()
                        } else {
                            i.second_name.clone()
                        }
                    };
                    natural_cmp(&name(a), &name(b))
                });
            } else {
                bucket.sort_by(|a, b| natural_cmp(&a.system_name, &b.system_name));
            }
            order.extend(bucket.iter().map(|i| i.id));
        }
        self.order = order;
        self.save(env, &[]);
    }

    pub fn sort_groups(&mut self, env: &mut dyn KeyboardEnv) {
        self.groups.sort_by(|a, b| natural_cmp(a, b));
        self.save(env, &[]);
    }

    pub fn set_user_label(
        &mut self,
        env: &mut dyn KeyboardEnv,
        identifier: &str,
        text: &str,
    ) -> Result<(), Raise> {
        let Some(ident) = py_int(identifier) else {
            return Err(Raise::new("ValueError", "invalid literal for int()"));
        };
        let mut cleaned = pytext::strip(text).to_owned();
        let codes = self.all_codes(env);
        if let Some((_, code)) = codes.iter().find(|(i, _)| *i == ident) {
            if cleaned == env.key_name(*code) {
                cleaned.clear();
            }
        }
        omap_set(&mut self.names, ident, cleaned);
        self.save(env, &[]);
        Ok(())
    }

    /// The key is on the module file's list (AD4).
    pub fn listed(&self, ident: i64) -> bool {
        self.order.contains(&ident)
    }

    /// Add Key lists the key (kept at Save with no actions).
    pub fn add_key(&mut self, env: &mut dyn KeyboardEnv, ident: i64) {
        if !self.order.contains(&ident) {
            self.order.push(ident);
            self.save(env, &[]);
        }
    }

    /// Delete takes the key off the list.
    pub fn remove_key(&mut self, env: &mut dyn KeyboardEnv, ident: i64) {
        if self.order.contains(&ident) || omap_get(&self.group_of, ident).is_some() {
            self.order.retain(|i| *i != ident);
            self.group_of.retain(|(i, _)| *i != ident);
            self.save(env, &[]);
        }
    }
}

// --- The page.

/// What the page tells the outside besides the shared engine's events.
#[derive(Debug, Clone, PartialEq)]
pub enum KeyboardEvent {
    /// `stampChanged`.
    StampChanged,
    /// `followInput(parentKey)`.
    FollowInput(String),
}

/// What the Keyboard page needs from the program.
pub trait KeyboardBackend: ProfileAccess + KeyboardEnv {
    /// The shared engine's signals (see [`Event`]).
    fn event(&self, event: &Event);
    /// The engine's row hook ([`Page::rows_changed`]); the default sends the row event.
    fn rows_changed(&self, change: RowChange) {
        self.event(&change.event());
    }
    fn keyboard_event(&self, event: &KeyboardEvent);
    /// `str(dill.UUID_Keyboard)`.
    fn guid_text(&self) -> String;
    /// `binding_summary.item_note(item)` ("" for `None`).
    fn item_note(&self, real: Option<&InputKey>) -> String;
    /// The options and run state `follows` reads.
    fn follow_state(&self) -> FollowState;
}

/// What a key event needs from the program besides the page: the page's signals and the
/// options `follows` reads. [`KeyboardBackend`] has both; the Qt model keeps its own handle
/// so a key event never needs the engine (it may arrive while a step runs).
pub trait KeyHooks {
    fn keyboard_event(&self, event: &KeyboardEvent);
    fn follow_state(&self) -> FollowState;
}

struct BackendHooks<'a, B: KeyboardBackend>(&'a B);

impl<B: KeyboardBackend> KeyHooks for BackendHooks<'_, B> {
    fn keyboard_event(&self, event: &KeyboardEvent) {
        self.0.keyboard_event(event);
    }
    fn follow_state(&self) -> FollowState {
        self.0.follow_state()
    }
}

/// The live tint and the stamp, shared by the page and the Qt model (`LiveInputs`, `_stamp`):
/// separate from the engine, so key events and the tint reads never wait for a step.
#[derive(Default)]
pub struct KeyLive {
    /// See [`KeyboardStore::reload`].
    pub reload: Rc<Cell<bool>>,
    live: RefCell<LiveInputs<i64>>,
    stamp: Cell<i64>,
}

impl KeyLive {
    pub fn new() -> Rc<Self> {
        Rc::default()
    }

    pub fn stamp(&self) -> i64 {
        self.stamp.get()
    }
    pub fn kind_at(&self, index: i64) -> String {
        self.live.borrow().kind_at(index)
    }
    pub fn value_at(&self, index: i64) -> f64 {
        self.live.borrow().value_at(index)
    }
    pub fn len(&self) -> usize {
        self.live.borrow().len()
    }
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
    fn index(&self, ident: i64) -> i64 {
        self.live.borrow_mut().index(&ident, "button")
    }

    /// `_on_key`: `ident` is `key_id_of(event.identifier)`.
    pub fn on_key(&self, hooks: &dyn KeyHooks, ident: Option<i64>, pressed: bool, synthetic: bool) {
        let Some(ident) = ident else {
            return;
        };
        let (known, was) = {
            let live = self.live.borrow();
            (live.known(&ident), live.value_of(&ident))
        };
        if !known {
            return;
        }
        let value = if pressed { 1.0 } else { 0.0 };
        self.live.borrow_mut().set(&ident, "button", value);
        self.stamp.set(self.stamp.get() + 1);
        hooks.keyboard_event(&KeyboardEvent::StampChanged);
        if follows("button", value, was, synthetic, hooks.follow_state()) {
            hooks.keyboard_event(&KeyboardEvent::FollowInput(parent_key(
                InputType::Keyboard,
                ident,
            )));
        }
    }
}

/// The page: the key list, the live tint and the backend.
pub struct KeyboardPage<B: KeyboardBackend> {
    pub b: B,
    pub store: KeyboardStore,
    live: Rc<KeyLive>,
}

impl<B: KeyboardBackend> KeyboardPage<B> {
    /// Makes the page (the key list is empty until [`Self::load`]: the caller's first load).
    pub fn new(b: B) -> Self {
        Self::with_live(b, KeyLive::new())
    }

    /// The page over a [`KeyLive`] the Qt model keeps too.
    pub fn with_live(b: B, live: Rc<KeyLive>) -> Self {
        let store = KeyboardStore {
            reload: live.reload.clone(),
            ..KeyboardStore::new()
        };
        Self { b, store, live }
    }

    /// `KeyboardLayoutStore.load`.
    pub fn load(&mut self) {
        self.store.load(&self.b);
    }

    pub fn stamp(&self) -> i64 {
        self.live.stamp()
    }
    pub fn kind_at(&self, index: i64) -> String {
        self.live.kind_at(index)
    }
    pub fn value_at(&self, index: i64) -> f64 {
        self.live.value_at(index)
    }
    pub fn live_len(&self) -> usize {
        self.live.len()
    }

    /// A `GremlinError`: Python logs its message when it is made; its text is the repr.
    fn gremlin(&self, message: &str) -> Raise {
        self.b.event(&Event::Log("error", message.to_owned()));
        Raise::new("GremlinError", &gremlin_core::py_repr::str_repr(message))
    }

    /// `_on_key`: `ident` is `key_id_of(event.identifier)`.
    pub fn on_key(&mut self, ident: Option<i64>, pressed: bool, synthetic: bool) {
        self.live
            .on_key(&BackendHooks(&self.b), ident, pressed, synthetic);
    }

    /// `_key_items`: the key's inputs in every mode.
    fn key_items(&self, item: &Item) -> Vec<InputKey> {
        if !self.b.has_profile() {
            return Vec::new();
        }
        let id = item.code.map_or(item.id, |c| key_id(c.0, c.1));
        self.b
            .device_inputs()
            .into_iter()
            .filter(|k| k.id == id)
            .collect()
    }
}

impl<B: KeyboardBackend> ProfileAccess for KeyboardPage<B> {
    forward_profile!(b);
}

impl<B: KeyboardBackend> Page for KeyboardPage<B> {
    fn rows_changed(&self, change: RowChange) {
        self.b.rows_changed(change);
    }
    fn event(&self, event: &Event) {
        self.b.event(event);
    }
    fn device_guid(&self) -> String {
        self.b.guid_text()
    }
    fn identifier(&self, _kind: InputType, id: i64) -> String {
        id.to_string()
    }
    fn before_rebuild(&mut self, _mode: &str) {
        // A notice that came during a step and found the store busy.
        if self.store.reload.take() {
            self.store.load(&self.b);
        }
    }
    fn emit_store_changed(&mut self) {
        // The store already handed its change to the unsaved layouts; nothing else reads it.
    }
    fn memento(&self) -> Value {
        self.store.memento()
    }
    fn restore_memento(&mut self, m: &Value) -> Res<()> {
        self.store.restore(&mut self.b, m);
        Ok(())
    }
    fn group_names(&self) -> Vec<String> {
        self.store.group_names()
    }
    fn ordered(&self) -> Vec<Item> {
        self.store.ordered(&self.b)
    }
    fn exists(&self, identifier: &str) -> bool {
        self.store.exists(&self.b, identifier)
    }
    fn item(&self, identifier: &str) -> Option<Item> {
        self.store.get(&self.b, identifier)
    }
    fn ensure_group(&mut self, name: &str) -> Res<()> {
        self.store.ensure_group(&mut self.b, name);
        Ok(())
    }
    fn rename_group(&mut self, old: &str, new: &str) -> Res<()> {
        match self.store.rename_group(&mut self.b, old, new) {
            Ok(()) => Ok(()),
            Err(message) => Err(self.gremlin(&message)),
        }
    }
    fn delete_group(&mut self, name: &str) -> Res<()> {
        self.store.delete_group(&mut self.b, name);
        Ok(())
    }
    fn place(&mut self, identifier: &str, group: Option<&str>, before: Option<&str>) -> Res<()> {
        self.store.place(&mut self.b, identifier, group, before)
    }
    fn move_group_before(&mut self, name: &str, before: Option<&str>) -> Res<()> {
        self.store.move_group_before(&mut self.b, name, before);
        Ok(())
    }
    fn sort_within(&mut self, how: &str) -> Res<()> {
        self.store.sort_within(&mut self.b, how);
        Ok(())
    }
    fn sort_groups(&mut self) -> Res<()> {
        self.store.sort_groups(&mut self.b);
        Ok(())
    }
    fn set_user_label(&mut self, identifier: &str, text: &str) -> Res<()> {
        self.store.set_user_label(&mut self.b, identifier, text)
    }
    fn delete(&mut self, _identifier: &str) -> Res<()> {
        // The key's name stays: it is the claim's, and the key comes back to it (Add Key).
        Ok(())
    }
    fn set_hide_system(&mut self, _identifier: &str, _hide: bool) {}

    fn type_order(&self) -> Vec<InputType> {
        vec![InputType::Keyboard]
    }
    fn matches(&self, item: &Item, search: &str, _type_filter: &str) -> bool {
        if search.is_empty() {
            return true;
        }
        let hay = [
            item.system_name.as_str(),
            item.second_name.as_str(),
            item.group_str(),
        ]
        .join(" ");
        search_tags::finds(search, &hay)
    }
    fn group_subtitle(&self, items: &[&Item]) -> String {
        keys_text(items.len() as i64)
    }
    fn group_summary(&self, items: &[&Item]) -> String {
        keys_text(items.len() as i64)
    }
    fn extra_defaults(&self) -> Vec<(String, Value)> {
        vec![("liveIndex".into(), json!(-1))]
    }
    fn parent_subtitle(&self, item: &Item, _extra: &[Row], mode: &str) -> String {
        // The binding's Note under the key's name (05 S43, D-05-S43-BOTHROWS).
        let real = self.real_item(item, mode);
        self.b.item_note(real.as_ref())
    }
    fn parent_fields(&mut self, item: &Item, _extra: &[Row], _mode: &str) -> Vec<(String, Value)> {
        vec![("liveIndex".into(), json!(self.live.index(item.id)))]
    }

    /// Delete only where it does something (S75): this mode's actions, or a key with no
    /// actions in any mode.
    fn can_remove(&self, item: &Item, mode: &str) -> bool {
        let Some(mine) = self.real_item(item, mode) else {
            // Only on the list (AD4): Delete takes it off. A key another mode has isn't
            // this mode's to delete.
            return self.key_items(item).is_empty();
        };
        if self.b.sequence_count(&mine) > 0 {
            return true;
        }
        !self
            .key_items(item)
            .iter()
            .any(|k| self.b.sequence_count(k) > 0)
    }

    fn delete_parent(&mut self, item: &Item, mode: &str) -> Res<Vec<Link>> {
        let mine = self.real_item(item, mode);
        let mut links = Vec::new();
        if let (true, Some(mine)) = (self.b.has_profile(), mine) {
            let snap = self.b.snapshot(&mine);
            self.b.drop_inputs(std::slice::from_ref(&mine));
            links = match snap {
                Some(_) => vec![Link::input(mine.clone(), snap, None)],
                None => vec![Link {
                    op: "key".into(),
                    key: Some(mine.clone()),
                    before: Some(json!(true)),
                    after: Some(json!(false)),
                    mode: None,
                    data: Value::Null,
                }],
            };
        }
        // The row goes when nothing is left of the key (S75): off the list too, in the same
        // Undo step (AD4).
        if self.key_items(item).is_empty() {
            self.store.remove_key(&mut self.b, item.id);
        }
        Ok(links)
    }

    fn play_link(&mut self, link: &Link, forward: bool) -> Res<()> {
        if link.op != "key" {
            return Ok(());
        }
        if !self.b.has_profile() {
            return Ok(());
        }
        let Some(key) = &link.key else {
            return Ok(());
        };
        let want = if forward { &link.after } else { &link.before };
        let want = want.as_ref().and_then(Value::as_bool).unwrap_or(false);
        let found = self.b.find_input(&key.device, key.kind, key.id, &key.mode);
        match found {
            None if want => {
                self.b
                    .create_input(&key.device, key.kind, key.id, &key.mode);
            }
            Some(found) if !want && self.b.sequence_count(&found) == 0 => {
                self.b.drop_inputs(std::slice::from_ref(&found));
            }
            _ => {}
        }
        Ok(())
    }
}

/// `key_id_of` for an event's identifier: a (scan code, extended) pair or an id.
pub fn key_id_of_pair(scan: i64, extended: bool) -> i64 {
    key_id(scan, extended)
}

impl<B: KeyboardBackend> super::control_layout::ControlLayout<KeyboardPage<B>> {
    /// `addKey`: adds the pressed key to the mode being viewed (S73), one Undo step. Returns its
    /// row key for the page to select (`""`: nothing). `code` is the key's identifier.
    pub fn add_key(&mut self, code: &[i64], mode: &str) -> Res<String> {
        if code.len() < 2 || !self.page.has_profile() {
            return Ok(String::new());
        }
        let code: Code = (code[0], code[1] != 0);
        let mode = if mode.is_empty() {
            self.mode().to_owned()
        } else {
            mode.to_owned()
        };
        let ident = key_id(code.0, code.1);
        let guid = self.page.device_guid();
        let missing = self
            .page
            .find_input(&guid, InputType::Keyboard, ident, &mode)
            .is_none();
        if missing || !self.page.store.listed(ident) {
            let label = format!("Add Key {}", self.page.b.key_name(code));
            let applied = self.apply(&label, |page| {
                // On the module file's list: kept at Save with no actions.
                page.store.add_key(&mut page.b, ident);
                if !missing {
                    return Ok(vec![]);
                }
                let key = InputKey {
                    device: guid.clone(),
                    kind: InputType::Keyboard,
                    id: ident,
                    mode: mode.clone(),
                };
                page.b
                    .create_input(&guid, InputType::Keyboard, ident, &mode);
                Ok(vec![Link {
                    op: "key".into(),
                    key: Some(key),
                    before: Some(json!(false)),
                    after: Some(json!(true)),
                    mode: None,
                    data: Value::Null,
                }])
            })?;
            if !applied {
                return Ok(String::new());
            }
        }
        Ok(key_row(code))
    }

    /// `canDelete`.
    pub fn can_delete(&self, key: &str) -> bool {
        self.item_for(key)
            .is_some_and(|item| self.page.can_remove(&item, self.mode()))
    }
}

#[cfg(test)]
mod parity_tests;
#[cfg(test)]
pub(crate) mod tests;
