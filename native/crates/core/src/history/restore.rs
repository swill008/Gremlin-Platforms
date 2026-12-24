// SPDX-License-Identifier: GPL-3.0-only

//! Restore: putting a profile, settings, a group or one entry back, and the tags.

use super::*;

impl History {
    // ---- restore ---------------------------------------------------------------------

    pub(super) fn profile_path(entry: &Entry) -> PathBuf {
        let p = py_or_empty(obj(entry.get("subject")).and_then(|s| s.get("profile")));
        PathBuf::from(if p.is_empty() {
            "profile.xml".into()
        } else {
            p
        })
    }

    pub(super) fn restore_profile(
        &self,
        entry: &Entry,
        side: Option<&Value>,
        which: &str,
    ) -> (bool, String) {
        let Some(text) = self.unpacked(side).filter(|t| !t.is_empty()) else {
            return (
                false,
                "That version of the profile isn't kept anymore.".into(),
            );
        };
        // ONE-TIME (OT-8): an old whole profile is written as a copy in the new layout (16 S302,
        // 08 S145); the entry holds what it held.
        let text = match crate::history_profile::old_entry::profile_in_new_layout(&text) {
            Ok(text) => text,
            Err(why) => return (false, format!("It couldn't be restored: {why}")),
        };
        // Post-C batch 2 (the lead): "A whole-profile copy the program can't open is not
        // written. Restore refuses with the reason, instead of writing it and telling the user
        // to open it." The reason is the one File › Load Profile gives, from the program's own
        // reader, whole; V3b/V3c (rv4-N3, the lead: "one refusal sentence, not two stacked; keep
        // the reader's own reason"): only the doubled "The profile can't be used:" in front of a
        // refused profile is left out ("A setting isn't a number: ..." and the parser's "The file
        // can't be read as a profile: ..." stay whole). The copy is only checked, not opened, so
        // Open's own log lines are left out (V3b, rv4-N7).
        let opens = crate::log::without_open_lines(|| {
            crate::profile_model::ProfileModel::load_python(
                &text,
                None,
                &crate::profile_model::LoadContext::default(),
            )
        });
        if let Err(why) = opens {
            let reason = match &why {
                crate::profile_model::ProfileLoadError::Profile(text) => text.clone(),
                other => other.to_string(),
            };
            return (false, format!("It couldn't be restored: {reason}"));
        }
        let original = Self::profile_path(entry);
        let at = at_of(entry);
        let stamp = civil(at, self.host.local_offset(at))
            .map(|(y, mo, d, h, mi, s)| format!("{y:04}-{mo:02}-{d:02} {h:02}.{mi:02}.{s:02}"))
            .unwrap_or_default();
        let stem = original
            .file_stem()
            .map(|s| s.to_string_lossy().into_owned())
            .unwrap_or_default();
        let suffix = original
            .extension()
            .map(|e| format!(".{}", e.to_string_lossy()))
            .unwrap_or_default();
        // Its own name: Before and After (and two saves in one second) never
        // overwrite each other or another file.
        let base = format!("{stem} (history {stamp} {which})");
        let mut copy = original.with_file_name(format!("{base}{suffix}"));
        let mut number = 2;
        while self.host.file_exists(&copy) {
            copy = original.with_file_name(format!("{base} {number}{suffix}"));
            number += 1;
        }
        if let Err(e) = self.host.write_profile_copy(&copy, &text) {
            return (false, format!("It couldn't be restored: {e}"));
        }
        (
            true,
            format!(
                "Written as {}. Open it with File › Load Profile. It stays next to the \
profile until you delete it.",
                copy.display()
            ),
        )
    }

    /// AD6: the folders a profile Restore of this entry would write into that
    /// are neither the profiles folder nor the profile's own folder.
    pub(super) fn outside_folders(&self, entry: &Entry) -> Vec<PathBuf> {
        let items: Vec<Entry> = if str_of(entry, "kind") == GROUP_KIND {
            self.parts_of(entry)
        } else {
            vec![entry.clone()]
        };
        let mut found: Vec<PathBuf> = Vec::new();
        for item in items {
            if str_of(&item, "area") != "profile" || str_of(&item, "kind") == "input" {
                continue;
            }
            let original = Self::profile_path(&item);
            let folder = original.parent().map(Path::to_path_buf).unwrap_or_default();
            if self.host.file_exists(&original) || self.host.inside_profiles_dir(&folder) {
                continue;
            }
            if !found.contains(&folder) {
                found.push(folder);
            }
        }
        found
    }

    pub(super) fn restore_settings(&self, side: Option<&Entry>) -> (bool, String) {
        // Every value is worked out first: one that can't be read puts back nothing.
        let values = match self.host.settings_values(side) {
            Ok(v) => v,
            Err(message) => return (false, message),
        };
        for (section, group, name, value) in &values {
            if !self.apply_at_once(section, group, name, value) {
                self.host.set_setting(section, group, name, value);
            }
        }
        self.host.settings_changed();
        (true, "Settings restored.".into())
    }

    pub(super) fn restore_group(&self, entry: &Entry, which: &str) -> (bool, String) {
        let mut parts = self.parts_of(entry);
        if which == "before" {
            parts.reverse();
        }
        let token = self.begin_group(&self.restore_title(entry, which), "modules", None);
        // A step of the Device Library holds a Library entry; its files are worded for it.
        let library_step = parts.iter().any(|p| str_of(p, "kind") == "library");
        let mut messages: Vec<String> = Vec::new();
        let mut failed: Option<String> = None;
        for part in &parts {
            let d = self.describe(part);
            let can = if which == "before" {
                d.can_restore_before
            } else {
                d.can_restore_after
            };
            if !can {
                continue;
            }
            let (ok, message) = self.restore_one_in(part, which, library_step);
            if !ok {
                failed = Some(message);
                break;
            }
            // Parts that say the same (two Library entries) say it once.
            if !messages.contains(&message) {
                messages.push(message);
            }
        }
        self.end_group(&token);
        match failed {
            // V3b (rv4-N8): the parts restored before the one that failed stay restored, so
            // what they said is shown too, before the failure.
            Some(m) => {
                let mut said = messages;
                if !m.is_empty() {
                    said.push(m);
                }
                (false, said.join(" "))
            }
            None if messages.is_empty() => (true, "Restored.".into()),
            None => (true, messages.join(" ")),
        }
    }

    pub(super) fn restore_one(&self, entry: &Entry, which: &str) -> (bool, String) {
        self.restore_one_in(entry, which, false)
    }

    /// `restore_one`; `library_step`: the entry is a part of a Device Library step.
    pub(super) fn restore_one_in(
        &self,
        entry: &Entry,
        which: &str,
        library_step: bool,
    ) -> (bool, String) {
        let side = entry.get(which);
        let area = str_of(entry, "area");
        let kind = str_of(entry, "kind");
        if kind == GROUP_KIND {
            return self.restore_group(entry, which);
        }
        if area == "profile" && kind == "input" {
            return self.host.restore_input(entry, side_of(side));
        }
        if kind == PLUGIN_FILE_KIND {
            return self.host.restore_plugin_files(entry, which, self);
        }
        if area == "profile" {
            return self.restore_profile(entry, side, which);
        }
        if area == "settings" {
            return self.restore_settings(side_of(side));
        }
        if kind == "library" {
            return self.host.restore_library(entry, side_of(side));
        }
        match side_of(side) {
            Some(s) if s.get("text").is_some_and(|t| !t.is_null()) => {
                if library_step {
                    self.host.restore_module_in_library_step(
                        entry,
                        s,
                        self,
                        Self::restore_word(which),
                    )
                } else {
                    self.host.restore_module(entry, s, self)
                }
            }
            _ => (false, "There's no file to restore.".into()),
        }
    }

    /// Puts back the "before" or "after" version of an entry. A profile copy
    /// for a folder outside the usual ones is asked about first (AD6).
    pub fn restore(&self, entry_id: &str, which: &str, outside_ok: bool) -> RestoreResult {
        let fail = |m: &str| RestoreResult {
            ok: false,
            message: m.to_string(),
            ask: false,
        };
        let Some(entry) = self.entry(entry_id) else {
            return fail("That change isn't in History anymore.");
        };
        let d = self.describe(&entry);
        if !(if which == "before" {
            d.can_restore_before
        } else {
            d.can_restore_after
        }) {
            return fail("That version can't be restored.");
        }
        let outside = if outside_ok {
            Vec::new()
        } else {
            self.outside_folders(&entry)
        };
        if !outside.is_empty() {
            let where_ = outside
                .iter()
                .map(|f| f.display().to_string())
                .collect::<Vec<_>>()
                .join(", ");
            return RestoreResult {
                ok: false,
                ask: true,
                message: format!(
                    "Write the restored profile to {where_}? It is outside your profiles \
folder and the profile's own folder."
                ),
            };
        }
        // One entry for the restore, linked to the entry it restored (a
        // restore of a restore names the first original).
        let of = entry.get("of").filter(|v| truthy(v));
        let original_id = of.map_or_else(|| entry_id.to_string(), py_str);
        let original = if of.is_some() {
            self.entry(&original_id)
        } else {
            Some(entry.clone())
        };
        let mut extra = Entry::new();
        extra.insert("of".into(), original_id.clone().into());
        extra.insert("restore".into(), which.into());
        let token = self.begin_group(
            &self.restore_title(original.as_ref().unwrap_or(&entry), which),
            &py_or_default(entry.get("area"), "modules"),
            Some(extra),
        );
        let (ok, message) = self.restore_one(&entry, which);
        if !ok {
            self.drop_link(&token);
        }
        self.end_group(&token);
        RestoreResult {
            ok,
            message,
            ask: false,
        }
    }

    /// "Restored" for a restore to before, "Reapplied" for one to after.
    pub fn restore_word(which: &str) -> &'static str {
        if which == "after" {
            "Reapplied"
        } else {
            "Restored"
        }
    }

    /// The entry's title without a restore's prefix nor its made_by() mark.
    pub fn original_title(entry: &Entry) -> String {
        let mut title = py_or_empty(entry.get("title"));
        let who = py_or_empty(entry.get("by"));
        if who == "api" {
            let mark = format!(" {}", by_mark("api"));
            if let Some(t) = title.strip_suffix(&mark) {
                title = t.to_string();
            }
        }
        loop {
            let mut changed = false;
            for prefix in ["Restored: ", "Reapplied: "] {
                if let Some(t) = title.strip_prefix(prefix) {
                    title = t.to_string();
                    changed = true;
                }
            }
            if !changed {
                return title;
            }
        }
    }

    /// "Restored: <original title>" or "Reapplied: <original title>", never stacked.
    pub fn restore_title(&self, entry: &Entry, which: &str) -> String {
        format!(
            "{}: {}",
            Self::restore_word(which),
            Self::original_title(entry)
        )
    }

    /// `history_restore._matches`: does the entry fit the window's filter?
    pub fn matches_filter(&self, entry: &Entry, wanted: &Entry) -> bool {
        matches(self.host.as_ref(), entry, wanted)
    }

    /// An entry that records a Restore (hidden in the window).
    pub fn is_restore(entry: &Entry) -> bool {
        entry.get("of").is_some_and(truthy)
    }

    /// Each restored entry's tag from its latest restore: "Restored · 19:47"
    /// or "Reapplied · 19:48".
    pub fn tags(&self, entries: &[Entry]) -> HashMap<String, String> {
        let mut tags: HashMap<String, (f64, String)> = HashMap::new();
        for item in entries {
            if !Self::is_restore(item) {
                continue;
            }
            let at = at_of(item);
            let word = Self::restore_word(&py_or_default(item.get("restore"), "before"));
            let mut ids: Vec<String> = match item.get("ofAll") {
                Some(Value::Array(a)) => a.iter().map(py_str).collect(),
                _ => Vec::new(),
            };
            ids.push(py_str(item.get("of").unwrap_or(&Value::Null)));
            for id in ids {
                if tags.get(&id).is_none_or(|t| t.0 < at) {
                    tags.insert(id, (at, format!("{word} · {}", self.time(at))));
                }
            }
        }
        tags.into_iter().map(|(k, v)| (k, v.1)).collect()
    }
}
