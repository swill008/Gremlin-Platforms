// SPDX-License-Identifier: GPL-3.0-only

//! `describe`: what the window shows for an entry (area, title, what Restore does).

use super::filters::{plugin_files_restorable, plugin_files_text};
use super::*;

impl History {
    pub fn area_label(&self, entry: &Entry) -> String {
        if self.is_library(entry) {
            return LIBRARY_AREA.into();
        }
        if str_of(entry, "kind") == PLUGIN_FILE_KIND {
            return PLUGIN_FILE_AREA.into();
        }
        area_name_of(&py_or_empty(entry.get("area")))
    }

    /// What the window shows for an entry, and what can be put back.
    pub fn describe(&self, entry: &Entry) -> Described {
        let kind = str_of(entry, "kind");
        let area = str_of(entry, "area");
        let before = entry.get("before");
        let after = entry.get("after");
        let note: String;
        let mut panes = false;
        let mut danger = false;
        let texts: (String, String);
        let can: (bool, bool);
        if kind == CLEARED_KIND {
            let subject = obj(entry.get("subject"));
            let num = |k: &str| py_int_or_zero(subject.and_then(|s| s.get(k)));
            let count = num("entries");
            let deleted = format!(
                "{count} change{} and {} of kept copies deleted.",
                if count == 1 { "" } else { "s" },
                size_text(num("bytes"))
            );
            texts = (deleted.clone(), deleted);
            can = (false, false);
            note = CLEARED_NOTE.into();
            danger = true;
        } else if kind == GROUP_KIND {
            let parts: Vec<Described> = self
                .parts_of(entry)
                .iter()
                .map(|p| self.describe(p))
                .collect();
            let join = |which: fn(&Described) -> &String| {
                parts
                    .iter()
                    .map(|p| format!("{}\n{}", p.title, which(p)))
                    .collect::<Vec<_>>()
                    .join("\n\n")
            };
            texts = (join(|p| &p.before), join(|p| &p.after));
            can = (
                parts.iter().any(|p| p.can_restore_before),
                parts.iter().any(|p| p.can_restore_after),
            );
            note = if self.is_library(entry) {
                LIBRARY_NOTE.into()
            } else {
                "Puts back every part of it at once.".into()
            };
            panes = parts.iter().any(|p| p.closes_panes);
        } else if area == "profile" && kind == "input" {
            texts = (self.input_text(before), self.input_text(after));
            can = (true, true);
            note = "Goes back into the open profile. Save the profile to keep it.".into();
            panes = true;
        } else if area == "profile" && kind == "section" {
            let show = |v: Option<&Value>| match v {
                Some(v) if truthy(v) => py_str(v),
                _ => "Not in the profile.".to_string(),
            };
            texts = (show(before), show(after));
            can = (false, false);
            note =
                "To put this back, use Restore on the profile's save above it in the list.".into();
        } else if kind == PLUGIN_FILE_KIND {
            texts = (plugin_files_text(before), plugin_files_text(after));
            can = (
                plugin_files_restorable(before),
                plugin_files_restorable(after),
            );
            note = "Restoring writes the files right away. A copy of what it replaces is kept \
in the plugin's backups folder first."
                .into();
        } else if area == "profile" {
            let size: Vec<usize> = [before, after]
                .iter()
                .map(|s| self.unpacked(*s).map_or(0, |t| t.chars().count()))
                .collect();
            let show = |n: usize| {
                if n > 0 {
                    format!("The whole profile ({} KB).", py_round(n as f64 / 1024.0))
                } else {
                    "Not kept.".to_string()
                }
            };
            texts = (show(size[0]), show(size[1]));
            can = (size[0] > 0, size[1] > 0);
            note = "Restoring writes a copy next to the profile. Open it with File › Load Profile."
                .into();
        } else if area == "settings" {
            texts = (self.settings_text(before), self.settings_text(after));
            can = (
                side_of(before).is_some_and(|s| !s.is_empty()),
                side_of(after).is_some_and(|s| !s.is_empty()),
            );
            note = "Restoring saves it right away.".into();
        } else if kind == "library" {
            let (b, a) = (side_of(before), side_of(after));
            texts = (self.host.library_text(b), self.host.library_text(a));
            can = (b.is_some(), a.is_some());
            note = LIBRARY_NOTE.into();
        } else {
            let parts: Vec<String> = match obj(entry.get("subject")).and_then(|s| s.get("parts")) {
                Some(Value::Array(a)) => a.iter().map(py_str).collect(),
                _ => Vec::new(),
            };
            texts = (
                self.module_text(before, &parts),
                self.module_text(after, &parts),
            );
            let has = |s: Option<&Value>| {
                side_of(s).is_some_and(|m| m.get("text").is_some_and(|t| !t.is_null()))
            };
            can = (has(before), has(after));
            note = "Restoring saves it right away, with its images.".into();
        }
        let effect = self.effect(entry, "before", can.0);
        let effect_after = self.effect(entry, "after", can.1);
        Described {
            title: self.title_of(entry),
            when: self.when(at_shown(entry)),
            area: self.area_label(entry),
            danger,
            before: texts.0,
            after: texts.1,
            can_restore_before: can.0,
            can_restore_after: can.1,
            note,
            closes_panes: panes,
            effect,
            effect_after,
        }
    }

    pub(super) fn thing_words(&self, entry: &Entry) -> String {
        let kind = str_of(entry, "kind");
        let area = str_of(entry, "area");
        let subject = obj(entry.get("subject")).cloned().unwrap_or_default();
        let name_or = |key: &str, default: &str| {
            let v = py_or_empty(subject.get(key));
            if v.is_empty() {
                default.to_string()
            } else {
                v
            }
        };
        if area == "profile" && kind == "input" {
            return format!(
                "this input's actions in {}",
                name_or("profileName", "the profile")
            );
        }
        if area == "profile" {
            return name_or("profileName", "the profile");
        }
        if area == "settings" {
            let keys: Vec<String> = match subject.get("keys") {
                Some(Value::Array(a)) => a.iter().map(py_str).collect(),
                _ => Vec::new(),
            };
            let names: Vec<String> = keys
                .iter()
                .map(|k| self.host.entry_title(k.rsplit('/').next().unwrap_or(k), k))
                .collect();
            return if names.len() == 1 {
                format!("the setting {}", names[0])
            } else if names.is_empty() {
                "these settings".into()
            } else {
                format!("the settings {}", names.join(", "))
            };
        }
        if kind == "library" {
            return "the Device Library's setups and files this change touched".into();
        }
        let mut device = py_or_empty(subject.get("device"))
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ");
        if device.is_empty() {
            let file = py_or_empty(subject.get("fileName"));
            if !file.is_empty() {
                device = Path::new(&file)
                    .file_stem()
                    .map(|s| s.to_string_lossy().into_owned())
                    .unwrap_or_default();
            }
        }
        if device.is_empty() {
            "the module file".into()
        } else {
            format!("{device}'s module file")
        }
    }

    pub(super) fn effect(&self, entry: &Entry, which: &str, can: bool) -> String {
        let kind = str_of(entry, "kind");
        let area = str_of(entry, "area");
        if kind == CLEARED_KIND {
            return "There's nothing to restore, because History before this point was deleted."
                .into();
        }
        if area == "profile" && kind == "section" {
            return "This part can't be restored on its own. Restore the profile's \
save above it in the list."
                .into();
        }
        if !can {
            return format!("There's no version from {which} this change to restore.");
        }
        if kind == PLUGIN_FILE_KIND {
            return format!(
                "Puts the files this change touched back as they were {which} it and writes \
them right away. A copy of what they hold now is kept first."
            );
        }
        let when = format!("as it was {which} this change");
        if kind == GROUP_KIND {
            return format!(
                "Puts back all {} parts of this change, {when}, at once.",
                self.parts_of(entry).len()
            );
        }
        let thing = self.thing_words(entry);
        if area == "profile" && kind == "input" {
            return format!(
                "Puts {thing} back {when}, into the open profile. Save the profile to keep it."
            );
        }
        if area == "profile" {
            return format!(
                "Writes {thing} {when} as a copy next to it, to open with File › Load \
Profile. The profile itself isn't changed."
            );
        }
        if area == "settings" {
            return format!("Sets {thing} back {when} and saves it right away.");
        }
        if kind == "library" {
            return format!(
                "Puts {thing} back {when} and saves it right away. Later changes stay."
            );
        }
        format!("Puts {thing} back {when}, with its images, and saves it right away.")
    }
}
