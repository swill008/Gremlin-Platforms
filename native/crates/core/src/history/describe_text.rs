// SPDX-License-Identifier: GPL-3.0-only

//! The texts that describe an entry: times, titles, and the lines for settings, module
//! files, inputs and actions.

use super::*;
use crate::action_write::LABEL_AND_MODE;

impl History {
    // ---- restore ----------------------------------------------

    /// Puts the setting back through `callback` (01 Q7, GL-115).
    pub fn register_apply_now(&self, key: (&str, &str, &str), callback: ApplyNow) {
        lock(&self.apply_now).insert(
            (key.0.to_string(), key.1.to_string(), key.2.to_string()),
            callback,
        );
    }

    pub(super) fn apply_at_once(
        &self,
        section: &str,
        group: &str,
        name: &str,
        value: &Value,
    ) -> bool {
        let map = lock(&self.apply_now);
        map.get(&(section.to_string(), group.to_string(), name.to_string()))
            .is_some_and(|cb| cb(value))
    }

    /// `_when`: "2026-10-09 19:47" in local time, "" when it can't be shown.
    pub fn when(&self, at: impl Into<Option<f64>>) -> String {
        let Some(at) = at.into() else {
            return String::new();
        };
        match civil(at, self.host.local_offset(at)) {
            Some((y, mo, d, h, mi, _)) => format!("{y:04}-{mo:02}-{d:02} {h:02}:{mi:02}"),
            None => String::new(),
        }
    }

    /// `_time`: "19:47".
    pub fn time(&self, at: impl Into<Option<f64>>) -> String {
        let Some(at) = at.into() else {
            return String::new();
        };
        match civil(at, self.host.local_offset(at)) {
            Some((_, _, _, h, mi, _)) => format!("{h:02}:{mi:02}"),
            None => String::new(),
        }
    }

    /// `_day`: "Today", "Yesterday" or "2026-10-09".
    pub fn day(&self, at: impl Into<Option<f64>>) -> String {
        let Some(at) = at.into() else {
            return String::new();
        };
        let Some((y, m, d, ..)) = civil(at, self.host.local_offset(at)) else {
            return String::new();
        };
        let now = self.now();
        let Some((ty, tm, td, ..)) = civil(now, self.host.local_offset(now)) else {
            return String::new();
        };
        let (day, today) = (days_of(y, m, d), days_of(ty, tm, td));
        if day == today {
            "Today".into()
        } else if day == today - 1 {
            "Yesterday".into()
        } else {
            format!("{y:04}-{m:02}-{d:02}")
        }
    }

    /// One side (`"before"` or `"after"`) of an entry as its unpacked text (`profile.diff` and
    /// `history.diff`, 13 S150); `None` when that side holds no packed text.
    pub fn side_text(&self, entry: &Entry, which: &str) -> Option<String> {
        self.unpacked(entry.get(which))
    }

    pub(super) fn unpacked(&self, side: Option<&Value>) -> Option<String> {
        let packed = side_of(side).and_then(|s| s.get("packed"));
        let text = match packed {
            Some(Value::String(s)) => s.as_str(),
            Some(v) if !truthy(v) => "",
            None => "",
            // A non-string "packed" can't be unpacked.
            Some(_) => return None,
        };
        history_unpack_text(text).ok().flatten()
    }

    pub fn title_of(&self, entry: &Entry) -> String {
        let keys = obj(entry.get("subject")).and_then(|s| s.get("keys"));
        if str_of(entry, "area") == "settings" {
            if let Some(Value::Array(list)) = keys {
                if !list.is_empty() {
                    let names: Vec<String> = list.iter().map(py_str).collect();
                    return self.host.settings_history_title(&names);
                }
            }
        }
        match entry.get("title") {
            None => String::new(),
            Some(v) => py_str(v),
        }
    }

    pub(super) fn settings_text(&self, side: Option<&Value>) -> String {
        let Some(side) = side_of(side) else {
            return String::new();
        };
        side.iter()
            .map(|(key, value)| {
                let parts: Vec<&str> = key.split('/').collect();
                let shown = if parts.len() == 3 {
                    self.host.shown_choice(parts[0], parts[1], parts[2], value)
                } else {
                    shown_value(value)
                };
                let leaf = key.rsplit('/').next().unwrap_or(key);
                format!("{}: {shown}", self.host.entry_title(leaf, key))
            })
            .collect::<Vec<_>>()
            .join("\n")
    }

    pub(super) fn module_text(&self, side: Option<&Value>, parts: &[String]) -> String {
        let Some(side) = side_of(side) else {
            return "No file.".into();
        };
        let Some(text) = side.get("text").filter(|t| !t.is_null()) else {
            return "No file.".into();
        };
        let Ok(Value::Object(doc)) = crate::pyjson::parse(&py_str(text)) else {
            return "Can't be read.".into();
        };
        let shown: Option<Vec<String>> = if parts.is_empty() {
            None
        } else {
            Some(
                parts
                    .iter()
                    .filter(|k| doc.contains_key(*k))
                    .cloned()
                    .collect(),
            )
        };
        let out = self.host.module_text(&doc, shown.as_deref());
        if out.is_empty() {
            "Not set.".into()
        } else {
            out
        }
    }

    pub(super) fn plugin_label(&self, tag: &str) -> String {
        self.host.plugin_name(tag)
    }

    pub(super) fn input_text(&self, doc: Option<&Value>) -> String {
        let doc = match doc {
            Some(d) if truthy(d) => d,
            _ => return "No actions.".into(),
        };
        let Some(map) = doc.as_object() else {
            return "Can't be read.".into();
        };
        let blocks = match map.get("actions") {
            None => Vec::new(),
            Some(Value::Array(a)) => a.clone(),
            Some(v) if !truthy(v) => Vec::new(),
            Some(_) => return "Can't be read.".into(),
        };
        let Some(input) = map.get("input").and_then(Value::as_str) else {
            return "Can't be read.".into();
        };
        let mut texts: Vec<String> = Vec::new();
        for block in &blocks {
            let Some(text) = block.as_str() else {
                return "Can't be read.".into();
            };
            texts.push(text.to_owned());
        }
        // ONE-TIME (OT-8): an entry saved before the Binding Flow Editor is converted in memory
        // for showing (08 S30, 16 S302); the entry on disk is not changed.
        let (input, texts) = match crate::history_profile::old_entry::in_new_layout(input, &texts) {
            Ok(pair) => pair,
            Err(_) => return "Can't be read.".into(),
        };
        let Ok(input_element) = crate::profile_xml::parse_element(&input) else {
            return "Can't be read.".into();
        };
        let mut library = Vec::new();
        let mut docs = Vec::new();
        for text in &texts {
            match (
                crate::profile_xml::parse_element(text),
                roxmltree::Document::parse(text),
            ) {
                (Ok(element), Ok(doc)) => {
                    library.push(element);
                    docs.push(doc);
                }
                _ => return "Can't be read.".into(),
            }
        }
        let graph = crate::history_profile::reached::graph_of(&input_element, &library);
        let backs = crate::flow_layout::loop_backs_of(&graph);
        let nodes: HashMap<String, roxmltree::Node> = docs
            .iter()
            .map(|d| {
                let root = d.root_element();
                (root.attribute("id").unwrap_or("").to_owned(), root)
            })
            .collect();
        let name_of = |id: &str| {
            nodes
                .get(id)
                .map(|n| self.plugin_label(n.attribute("type").unwrap_or("")))
                .unwrap_or_default()
        };
        let mut lines = Vec::new();
        for i in crate::history_profile::reached::reached(&input_element, &library) {
            let id = library[i].attribute("id").unwrap_or_default();
            let Some(node) = nodes.get(id) else { continue };
            let mut line = self.action_line(*node);
            let parts: Vec<String> = graph
                .outs(id)
                .into_iter()
                .filter(|c| nodes.contains_key(c.to.as_str()))
                .map(|c| {
                    let arrow = if backs.contains(&c.id) {
                        "\u{21ba}"
                    } else {
                        "\u{2192}"
                    };
                    let target = name_of(&c.to);
                    if c.point == crate::flow::OUT {
                        format!("{arrow} {target}")
                    } else {
                        format!("{} {arrow} {target}", c.point)
                    }
                })
                .collect();
            if !parts.is_empty() {
                line += &format!(": {}", parts.join(", "));
            }
            lines.push(line);
        }
        if lines.is_empty() {
            "No actions.".into()
        } else {
            lines.join("\n")
        }
    }

    /// One box's line: its name and its settings in plain words (gripe 100).
    pub(super) fn action_line(&self, node: roxmltree::Node) -> String {
        // Gripe 100: plain words. A Map to vJoy reads "vJoy 1 · Button 3" (device, then the
        // control it sends to); every other setting reads its name and a value, with a
        // switch as Off / On.
        let mut props = Vec::new();
        let (mut vjoy_device, mut vjoy_type, mut vjoy_input) = (None, None, None);
        for prop in elem_children(node, "property") {
            let name = child_text(prop, "name").trim().to_string();
            if LABEL_AND_MODE.contains(&name.as_str()) || name.is_empty() {
                continue;
            }
            let value = child_text(prop, "value").trim().to_string();
            match name.as_str() {
                "vjoy-device-id" => vjoy_device = Some(value),
                "vjoy-input-type" => vjoy_type = Some(value),
                "vjoy-input-id" => vjoy_input = Some(value),
                _ => props.push(format!(
                    "{} {}",
                    name.replace('-', " "),
                    shown_property(&value)
                )),
            }
        }
        if vjoy_device.is_some() || vjoy_type.is_some() || vjoy_input.is_some() {
            let mut target = String::new();
            if let Some(device) = &vjoy_device {
                target = format!("vJoy {device}");
            }
            if vjoy_type.is_some() || vjoy_input.is_some() {
                let kind = vjoy_type
                    .as_deref()
                    .map(capitalize_word)
                    .unwrap_or_default();
                let input = vjoy_input.as_deref().unwrap_or_default();
                let control = format!("{kind} {input}").trim().to_owned();
                target = if target.is_empty() {
                    control
                } else {
                    format!("{target} \u{b7} {control}")
                };
            }
            props.insert(0, target);
        }
        let mut line = self.plugin_label(node.attribute("type").unwrap_or(""));
        if !props.is_empty() {
            line += &format!(" ({})", props.join(", "));
        }
        line
    }

    pub(super) fn parts_of(&self, entry: &Entry) -> Vec<Entry> {
        let empty = Vec::new();
        let befores = entry
            .get("before")
            .and_then(Value::as_array)
            .unwrap_or(&empty);
        let afters = entry
            .get("after")
            .and_then(Value::as_array)
            .unwrap_or(&empty);
        befores
            .iter()
            .zip(afters)
            .filter_map(|(first, second)| {
                let (first, second) = (first.as_object()?, second.as_object()?);
                let mut m = Entry::new();
                m.insert("id".into(), entry.get("id").cloned().unwrap_or(Value::Null));
                m.insert("at".into(), entry.get("at").cloned().unwrap_or(Value::Null));
                for key in ["area", "kind", "title", "subject"] {
                    m.insert(key.into(), first.get(key).cloned().unwrap_or(Value::Null));
                }
                m.insert(
                    "before".into(),
                    first.get("side").cloned().unwrap_or(Value::Null),
                );
                m.insert(
                    "after".into(),
                    second.get("side").cloned().unwrap_or(Value::Null),
                );
                Some(m)
            })
            .collect()
    }

    pub(super) fn is_library(&self, entry: &Entry) -> bool {
        match str_of(entry, "kind") {
            "library" => true,
            GROUP_KIND => self
                .parts_of(entry)
                .iter()
                .any(|p| str_of(p, "kind") == "library"),
            _ => false,
        }
    }
}
