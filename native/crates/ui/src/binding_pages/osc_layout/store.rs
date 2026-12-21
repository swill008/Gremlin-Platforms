// SPDX-License-Identifier: GPL-3.0-only

//! [`OscStore`]: groups, order and your names for OSC's inputs, over OSC's rows.

use gremlin_core::event::InputType;
use gremlin_core::pytext;
use serde_json::{json, Value};

use super::backend::{OscBackend, OscInput, KEY_PREFIX, TYPE_ORDER};
use super::text::text_of;
use crate::binding_pages::control_layout::{input_type_value, Item, Raise, Res};
use crate::binding_pages::hardware_layout::{normalize, smap_get, smap_set};
use crate::binding_pages::keyboard_layout::{squash, KeyLayout};
use crate::osc_feedback_window as fw;

/// `OscLayoutStore`: groups, order and your names for OSC's inputs, over OSC's rows. Inputs
/// are known by uid, so a type change (a new number) keeps the place and the name.
#[derive(Debug, Clone, Default)]
pub struct OscStore {
    pub(super) groups: Vec<String>,
    pub(super) order: Vec<String>,
    pub(super) group_of: Vec<(String, String)>,
    pub(super) names: Vec<(String, String)>,
}

fn same_group(a: &str, b: &str) -> bool {
    pytext::casefold(&squash(a)) == pytext::casefold(&squash(b))
}

fn uid_of_key(key: &str) -> String {
    key.strip_prefix(KEY_PREFIX).unwrap_or("").to_owned()
}

impl OscStore {
    /// `load`: takes the layout and names OSC's rows hold.
    pub fn load(&mut self, b: &dyn OscBackend) {
        let (layout, names) = b.layout();
        self.groups = layout.groups.clone();
        self.order = layout
            .order
            .iter()
            .map(|k| uid_of_key(k))
            .filter(|u| !u.is_empty())
            .collect();
        self.group_of = Vec::new();
        for (key, name) in &layout.group_of {
            let uid = uid_of_key(key);
            if !uid.is_empty() {
                smap_set(&mut self.group_of, &uid, name.clone());
            }
        }
        self.names = Vec::new();
        for (key, value) in &names {
            let text = pytext::strip(value).to_owned();
            let uid = uid_of_key(key);
            if !uid.is_empty() && !text.is_empty() {
                smap_set(&mut self.names, &uid, text);
            }
        }
    }

    fn layout_doc(&self) -> KeyLayout {
        normalize(&KeyLayout {
            groups: self.groups.clone(),
            order: self
                .order
                .iter()
                .map(|u| format!("{KEY_PREFIX}{u}"))
                .collect(),
            group_of: self
                .group_of
                .iter()
                .map(|(u, n)| (format!("{KEY_PREFIX}{u}"), n.clone()))
                .collect(),
        })
    }

    fn save(&self, b: &mut dyn OscBackend) {
        let names: Vec<(String, String)> = self
            .names
            .iter()
            .map(|(u, n)| (format!("{KEY_PREFIX}{u}"), n.clone()))
            .collect();
        b.set_layout(&self.layout_doc(), &names);
    }

    // --- Undo.

    pub fn memento(&self, b: &dyn OscBackend) -> Value {
        let dict = |v: &[(String, String)]| {
            Value::Object(v.iter().map(|(k, n)| (k.clone(), json!(n))).collect())
        };
        json!({
            "feedback": b.stored_feedback(),
            "rows": b.rows_dict(),
            "groups": self.groups,
            "order": self.order,
            "group_of": dict(&self.group_of),
            "names": dict(&self.names),
        })
    }

    pub fn restore(&mut self, b: &mut dyn OscBackend, memo: &Value) -> Res<()> {
        if !gremlin_core::json_value::py_eq(&b.rows_dict(), &memo["rows"]) {
            b.load_rows(&memo["rows"]);
        }
        let stored = Value::Array(b.stored_feedback());
        if !gremlin_core::json_value::py_eq(&stored, &memo["feedback"]) {
            let rows: Vec<Value> = memo["feedback"].as_array().cloned().unwrap_or_default();
            b.write_feedback(&rows)
                .map_err(|e| Raise::new("OSError", &e))?;
        }
        let strs = |v: &Value| -> Vec<String> {
            v.as_array()
                .map(|a| a.iter().map(|x| text_of(Some(x))).collect())
                .unwrap_or_default()
        };
        let pairs = |v: &Value| -> Vec<(String, String)> {
            v.as_object()
                .map(|o| {
                    o.iter()
                        .map(|(k, n)| (k.clone(), text_of(Some(n))))
                        .collect()
                })
                .unwrap_or_default()
        };
        self.groups = strs(&memo["groups"]);
        self.order = strs(&memo["order"]);
        self.group_of = pairs(&memo["group_of"]);
        self.names = pairs(&memo["names"]);
        self.save(b);
        Ok(())
    }

    // --- Reading.

    pub fn group_names(&self) -> Vec<String> {
        self.groups.clone()
    }

    pub(super) fn item(&self, row: &OscInput) -> Item {
        let group = smap_get(&self.group_of, &row.uid)
            .cloned()
            .unwrap_or_default();
        let group = if self.groups.contains(&group) {
            group
        } else {
            String::new()
        };
        let second = smap_get(&self.names, &row.uid).cloned().unwrap_or_default();
        let word = if row.input_type == InputType::JoystickAxis {
            "Axis"
        } else {
            "Button"
        };
        let title = format!("{word} {} - {}", row.input_id, row.label);
        let row_title = if second.is_empty() {
            title
        } else {
            format!("{title}   {second}")
        };
        Item {
            kind: row.input_type,
            id: row.input_id,
            identifier: row.uid.clone(),
            group: if group.is_empty() { None } else { Some(group) },
            system_name: row.label.clone(),
            second_name: second,
            label: row.label.clone(),
            row_title,
            choice_label: row.label.clone(),
            hide_system: None,
            code: None,
        }
    }

    /// `_uids`: every input's uid in page order: the saved order, then the rest (buttons,
    /// then axes, by number).
    fn uids(&self, rows: &[OscInput]) -> Vec<String> {
        let mut out: Vec<String> = Vec::new();
        for uid in &self.order {
            if rows.iter().any(|r| r.uid == *uid) && !out.contains(uid) {
                out.push(uid.clone());
            }
        }
        let mut rest: Vec<&OscInput> = rows.iter().filter(|r| !out.contains(&r.uid)).collect();
        rest.sort_by_key(|r| {
            (
                TYPE_ORDER
                    .iter()
                    .position(|t| *t == r.input_type)
                    .unwrap_or(0),
                r.input_id,
            )
        });
        out.extend(rest.iter().map(|r| r.uid.clone()));
        out
    }

    pub fn ordered(&self, b: &dyn OscBackend) -> Vec<Item> {
        let rows = b.inputs();
        self.uids(&rows)
            .iter()
            .filter_map(|uid| rows.iter().find(|r| r.uid == *uid))
            .map(|r| self.item(r))
            .collect()
    }

    pub fn exists(&self, b: &dyn OscBackend, identifier: &str) -> bool {
        self.get(b, identifier).is_some()
    }

    pub fn get(&self, b: &dyn OscBackend, identifier: &str) -> Option<Item> {
        if identifier.is_empty() {
            return None;
        }
        b.inputs()
            .iter()
            .find(|r| r.uid == identifier)
            .map(|r| self.item(r))
    }

    // --- Edits.

    fn ensure(&mut self, name: &str) -> String {
        let text = squash(name);
        if text.is_empty() {
            return text;
        }
        if let Some(existing) = self.groups.iter().find(|g| same_group(g, &text)) {
            return existing.clone();
        }
        self.groups.push(text.clone());
        text
    }

    pub fn ensure_group(&mut self, b: &mut dyn OscBackend, name: &str) {
        self.ensure(name);
        self.save(b);
    }

    pub fn rename_group(
        &mut self,
        b: &mut dyn OscBackend,
        old_name: &str,
        new_name: &str,
    ) -> Result<(), String> {
        let old = pytext::strip(old_name).to_owned();
        let new = squash(new_name);
        if old.is_empty() || !self.groups.contains(&old) {
            return Err(format!("There's no group named '{old_name}'."));
        }
        if new.is_empty() {
            return Err("Give the group a name.".into());
        }
        if let Some(clash) = self
            .groups
            .iter()
            .find(|n| **n != old && same_group(n, &new))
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
        self.save(b);
        Ok(())
    }

    pub fn delete_group(&mut self, b: &mut dyn OscBackend, name: &str) {
        let text = pytext::strip(name).to_owned();
        self.groups.retain(|g| *g != text);
        self.group_of.retain(|(_, g)| *g != text);
        self.save(b);
    }

    pub fn place(
        &mut self,
        b: &mut dyn OscBackend,
        identifier: &str,
        group: Option<&str>,
        before: Option<&str>,
    ) {
        let uid = identifier.to_owned();
        let folder = self.ensure(group.unwrap_or(""));
        if folder.is_empty() {
            self.group_of.retain(|(k, _)| *k != uid);
        } else {
            smap_set(&mut self.group_of, &uid, folder);
        }
        let rows = b.inputs();
        let mut order: Vec<String> = self.uids(&rows).into_iter().filter(|e| *e != uid).collect();
        match before
            .filter(|x| *x != uid)
            .and_then(|x| order.iter().position(|e| e == x))
        {
            Some(at) => order.insert(at, uid),
            None => order.push(uid),
        }
        self.order = order;
        self.save(b);
    }

    pub fn move_group_before(&mut self, b: &mut dyn OscBackend, name: &str, before: Option<&str>) {
        let text = pytext::strip(name).to_owned();
        if !self.groups.contains(&text) {
            return;
        }
        self.groups.retain(|g| *g != text);
        match before
            .filter(|x| !x.is_empty())
            .and_then(|x| self.groups.iter().position(|g| g == x))
        {
            Some(at) => self.groups.insert(at, text),
            None => self.groups.push(text),
        }
        self.save(b);
    }

    /// `sort_within`: "system" by address (Order > By Address, S28), "user" by your name (else
    /// the address).
    pub fn sort_within(&mut self, b: &mut dyn OscBackend, how: &str) {
        let items = self.ordered(b);
        let mut order: Vec<String> = Vec::new();
        let mut folders = vec![String::new()];
        folders.extend(self.groups.clone());
        for folder in folders {
            let mut bucket: Vec<&Item> = items.iter().filter(|i| i.group_str() == folder).collect();
            if how == "user" {
                let name = |i: &Item| {
                    if i.second_name.is_empty() {
                        i.system_name.clone()
                    } else {
                        i.second_name.clone()
                    }
                };
                bucket.sort_by(|a, c| {
                    pytext::natural_key(&name(a))
                        .cmp(&pytext::natural_key(&name(c)))
                        .then(a.id.cmp(&c.id))
                });
            } else {
                bucket.sort_by(|a, c| {
                    pytext::casefold(&a.system_name)
                        .cmp(&pytext::casefold(&c.system_name))
                        .then(input_type_value(a.kind).cmp(&input_type_value(c.kind)))
                        .then(a.id.cmp(&c.id))
                });
            }
            order.extend(bucket.iter().map(|i| i.identifier.clone()));
        }
        self.order = order;
        self.save(b);
    }

    pub fn sort_groups(&mut self, b: &mut dyn OscBackend) {
        self.groups.sort_by_cached_key(|g| pytext::natural_key(g));
        self.save(b);
    }

    pub fn set_user_label(&mut self, b: &mut dyn OscBackend, identifier: &str, text: &str) {
        let uid = identifier.to_owned();
        let row = b.inputs().into_iter().find(|r| r.uid == uid);
        let mut cleaned = pytext::strip(text).to_owned();
        if row.is_some_and(|r| cleaned == r.label) {
            cleaned.clear();
        }
        if cleaned.is_empty() {
            self.names.retain(|(k, _)| *k != uid);
        } else {
            smap_set(&mut self.names, &uid, cleaned);
        }
        self.save(b);
    }

    pub fn delete(&mut self, b: &mut dyn OscBackend, identifier: &str) {
        let uid = identifier.to_owned();
        b.delete_row(&uid);
        self.order.retain(|e| *e != uid);
        self.group_of.retain(|(k, _)| *k != uid);
        self.names.retain(|(k, _)| *k != uid);
        self.save(b);
    }
}
