// SPDX-License-Identifier: GPL-3.0-only

//! Restore from History, the Library's size, search (S5) and reading a pack.

use super::*;
use crate::os_errors::{os_error_text, os_strerror, plain_file_problem, OsStyle};

impl Library {
    /// `restore_history(entry, side)` (S41, D-TESTLIST-1 item 14): only that entry's
    /// change is put back (`which` "before") or done again ("after"): each pack it
    /// touched as it was on that side (the kept copy from History, `keptFile`), and its
    /// change of the list undone in the list as it is now. Later changes stay.
    /// Returns what Python does: (ok, the text History shows). The restore is a Device
    /// Library History entry of its own ("Restored: <title>" / "Reapplied: <title>"), inside
    /// the Restore group History opened.
    pub fn restore_history(
        &self,
        entry: &Map<String, Value>,
        which: &str,
        kept: &dyn KeptFiles,
    ) -> (bool, String) {
        let which = if which == "before" { "before" } else { "after" };
        let side = match entry.get(which) {
            Some(Value::Object(o)) if !o.is_empty() => o,
            _ => return (false, "There's nothing to put back.".to_owned()),
        };
        let other_key = if which == "before" { "after" } else { "before" };
        let other = match entry.get(other_key) {
            Some(Value::Object(o)) => o.clone(),
            _ => Map::new(),
        };
        let mut missing: Vec<String> = Vec::new();
        {
            // `with _LOCK, _action(history.restore_title(entry, which)):` the restore is a
            // Device Library entry of its own (inside History's Restore group).
            let _action = self.fs.action(&self.fs.restore_title(entry, which), false);
            let _guard = lock(&self.lock);
            // A rename's name first: refused, nothing is put back (S67a).
            let refused = self.put_name_back(side, &other);
            if !refused.is_empty() {
                return (false, refused);
            }
            let files = side.get("files").and_then(Value::as_array);
            for item in files.into_iter().flatten() {
                let rel = st(item, "file");
                if rel.is_empty() || rel == LIST_NAME || !inside(&rel) {
                    continue;
                }
                self.fs.note_file(&rel);
                let name = rel.rsplit(['/', '\\']).next().unwrap_or(&rel).to_owned();
                if truthy(item.get("exists")) {
                    let kept_name = st(item, "keptFile");
                    let Some(bytes) = kept.kept_file(&kept_name) else {
                        missing.push(rel);
                        continue;
                    };
                    if let Err(e) = self.fs.write(&rel, &bytes) {
                        let full = os_error_text(&e, &self.fs.display(&rel), OsStyle::Errno);
                        log::info!(target: "system", "{name} couldn't be put back. {full}");
                        let said = plain_file_problem(
                            &format!("{name} couldn't be put back"),
                            &e,
                            Path::new(&rel),
                        );
                        return (false, said);
                    }
                } else if self.fs.exists(&rel) {
                    if let Err(e) = self.fs.remove_file(&rel) {
                        let full = os_error_text(&e, &self.fs.display(&rel), OsStyle::WinError);
                        log::info!(target: "system", "{name} couldn't be put back. {full}");
                        let said = plain_file_problem(
                            &format!("{name} couldn't be put back"),
                            &e,
                            Path::new(&rel),
                        );
                        return (false, said);
                    }
                }
            }
            if side.contains_key("text") {
                self.fs.note_list();
                let mut text: Option<String> = match side.get("text") {
                    None | Some(Value::Null) => None,
                    Some(Value::String(s)) => Some(s.clone()),
                    Some(other) => Some(other.to_string()),
                };
                if other.contains_key("text") {
                    let now = self
                        .fs
                        .read(LIST_NAME)
                        .ok()
                        .flatten()
                        .and_then(|b| String::from_utf8(b).ok());
                    let was = match other.get("text") {
                        None | Some(Value::Null) => None,
                        Some(Value::String(s)) => Some(s.clone()),
                        Some(v) => Some(v.to_string()),
                    };
                    match merged_list(now.as_deref(), was.as_deref(), text.as_deref()) {
                        Ok(merged) => text = merged,
                        // Nothing to merge into: that version as it was.
                        Err(e) => log::warn!("Device Library: whole list put back ({e})"),
                    }
                }
                let done = match &text {
                    None => {
                        if self.fs.exists(LIST_NAME) {
                            self.fs
                                .remove_file(LIST_NAME)
                                .map_err(|e| (e, OsStyle::WinError))
                        } else {
                            Ok(())
                        }
                    }
                    Some(t) => self
                        .fs
                        .write(LIST_NAME, t.as_bytes())
                        .map_err(|e| (e, OsStyle::Errno)),
                };
                if let Err((e, style)) = done {
                    let full = os_error_text(&e, &self.fs.display(LIST_NAME), style);
                    log::info!(target: "system", "The Device Library list couldn't be put back. {full}");
                    let said = plain_file_problem(
                        "The Device Library list couldn't be put back",
                        &e,
                        Path::new(LIST_NAME),
                    );
                    return (false, said);
                }
            }
        }
        self.drop_empty_folders(&HashSet::new());
        let done = if which == "before" {
            "Restored"
        } else {
            "Reapplied"
        };
        if !missing.is_empty() {
            return (
                true,
                format!(
                    "{done} the Device Library change, without these configurations \
                     (no copy was kept): {}.",
                    missing.join(", ")
                ),
            );
        }
        (
            true,
            format!("{done} the Device Library change; later changes stay."),
        )
    }

    /// `size_bytes` (S4): the library folder's size on disk, its own files
    /// only.
    pub fn size_bytes(&self) -> u64 {
        let doc = self.read();
        let mine = own_dirs(&doc);
        let mut total = if self.fs.exists(LIST_NAME) {
            self.fs.size(LIST_NAME)
        } else {
            0
        };
        for dir in self.fs.dirs() {
            if mine.contains(&dir.to_lowercase()) {
                total += self
                    .fs
                    .files_below(&dir)
                    .iter()
                    .map(|f| self.fs.size(f))
                    .sum::<u64>();
            }
        }
        total
    }

    /// `search` (S5): keys of devices and configurations that match; a configuration's
    /// device is listed too.
    pub fn search(&self, text: &str) -> Vec<String> {
        let asked = search_tags::split(text);
        if asked.is_blank() {
            return Vec::new();
        }
        // Each tag and the typed text, looked for on its own.
        let typed = collapsed(&asked.text);
        let found_in = |hay: &str| -> Vec<bool> {
            let mut found: Vec<bool> = asked
                .tags
                .iter()
                .map(|t| search_tags::has_tag(t, hay))
                .collect();
            if !typed.is_empty() {
                found.push(collapsed(hay).contains(&typed));
            }
            found
        };
        let mut hits = Vec::new();
        for row in self.devices() {
            let in_device = found_in(&format!("{} {}", row.name, row.description));
            let device_hit = in_device.iter().all(|f| *f);
            let mut setup_hits = Vec::new();
            for setup in &row.setups {
                let mut words = vec![
                    setup_title(setup),
                    setup.description.clone(),
                    setup.made_by.clone(),
                    setup.reason.clone(),
                ];
                words.extend(setup.holds.iter().map(|h| part_label(h).to_owned()));
                for profile in &setup.profiles {
                    words.push(st(profile, "name"));
                    if let Some(Value::Array(modes)) = profile.get("modes") {
                        words.extend(
                            modes
                                .iter()
                                .map(|m| m.as_str().map_or_else(|| m.to_string(), str::to_owned)),
                        );
                    }
                }
                words.extend(setup.vjoys.keys().map(|n| format!("vJoy {n}")));
                // With tags, the device may hold one and its setup another.
                let in_setup = found_in(&words.join(" | "));
                if in_setup.contains(&true)
                    && in_setup.iter().zip(&in_device).all(|(s, d)| *s || *d)
                {
                    setup_hits.push(setup.key.clone());
                }
            }
            if device_hit || !setup_hits.is_empty() {
                hits.push(row.key.clone());
                hits.extend(setup_hits);
            }
        }
        hits
    }

    /// A configuration's `.gmap` bytes (`module_bytes` and `folder_files` read
    /// these); `None` when the setup or its file is gone.
    pub fn pack_bytes(&self, setup_key: &str) -> Option<Vec<u8>> {
        let doc = self.read();
        let (d, s) = find_setup(&doc, setup_key)?;
        let file = st(&setups_of(&devices_of(&doc)[d])[s], "file");
        self.fs.read(&file).ok().flatten()
    }

    /// A configuration's pack as `export_setup` reads it: `None` when the setup is gone,
    /// `Err` the plain reason (question 22 a) when the file can't be read; Windows' full text
    /// goes to the log.
    pub fn pack_read(&self, setup_key: &str) -> Option<Result<Vec<u8>, String>> {
        let doc = self.read();
        let (d, s) = find_setup(&doc, setup_key)?;
        let file = st(&setups_of(&devices_of(&doc)[d])[s], "file");
        Some(match self.fs.read(&file) {
            Ok(Some(bytes)) => Ok(bytes),
            Ok(None) => Err(crate::os_errors::plain_reason(&std::io::Error::from(
                std::io::ErrorKind::NotFound,
            ))
            .into_owned()),
            Err(e) => {
                log::info!(
                    target: "system",
                    "The device file of {setup_key} couldn't be read: {}",
                    os_strerror(&e, OsStyle::WinError)
                );
                Err(crate::os_errors::plain_reason(&e).into_owned())
            }
        })
    }

    /// `pack_path`: a configuration's file, `None` when it is gone.
    pub fn pack_path(&self, setup_key: &str) -> Option<String> {
        let doc = self.read();
        let (d, s) = find_setup(&doc, setup_key)?;
        Some(
            self.fs
                .display(&st(&setups_of(&devices_of(&doc)[d])[s], "file")),
        )
    }
}
