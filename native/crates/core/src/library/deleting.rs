// SPDX-License-Identifier: GPL-3.0-only

//! Delete (S15), Remove from Library (S52) and Tidy (S38).

use super::*;

impl Library {
    // ---- delete (S15), remove (S52), tidy (S38) ----

    /// `delete`: a configuration, or a device's configurations. A connected
    /// device is refused; a set-up device that isn't plugged in stays.
    pub fn delete(&self, key: &str) -> LibResult {
        self.delete_inner(key, false)
    }

    pub(super) fn drop_empty_folders(&self, gone: &HashSet<String>) {
        let list = self
            .fs
            .read(LIST_NAME)
            .ok()
            .flatten()
            .and_then(|b| String::from_utf8(b).ok())
            .and_then(|t| LibraryFile::read(&t).ok())
            .map(|f| f.doc)
            .unwrap_or_default();
        let mut mine = own_dirs(&list);
        mine.extend(gone.iter().map(|g| g.to_lowercase()));
        for dir in self.fs.dirs() {
            if mine.contains(&dir.to_lowercase()) {
                self.fs.remove_dir_if_empty(&dir);
            }
        }
    }

    /// `_delete`: one History entry (`with _LOCK, _action():`).
    pub(super) fn delete_inner(&self, key: &str, setups_only: bool) -> LibResult {
        self.changing("", false, || self.delete_now(key, setups_only, None))
    }

    /// `folder`: the device's folder (name, guid) goes too, once the list is written; when it
    /// can't be removed the list is put back and nothing is deleted.
    pub(super) fn delete_now(
        &self,
        key: &str,
        setups_only: bool,
        folder: Option<(String, String)>,
    ) -> LibResult {
        let guard = lock(&self.lock);
        let mut doc = match self.load() {
            Ok(d) => d,
            Err(e) => return LibResult::bad(fail_text(&e)),
        };
        let before = doc.clone();
        let mut files: Vec<String> = Vec::new();
        let mut notes = Vec::new();
        let mut titles = Vec::new();
        if let Some((d, s)) = find_setup(&doc, key) {
            let rec = &mut devices_mut(&mut doc)[d];
            let setup = setups_mut(rec).remove(s);
            drop_active(rec, Some(key));
            files.push(st(&setup, "file"));
            titles.push(format!("Deleted configuration {}", title_of(&setup)));
        } else {
            let rows = self.view(&doc);
            let Some(row) = rows.iter().find(|r| r.key == key) else {
                return Self::gone();
            };
            if row.built_in {
                return LibResult::bad(built_in_refusal(
                    &row.name,
                    if setups_only {
                        "Delete Configurations"
                    } else {
                        "Remove from Library"
                    },
                ));
            }
            if row.state == "connected" && !setups_only {
                return LibResult::bad(plugged_in(&row.name));
            }
            let label = {
                let s = self.shown(&row.name, &row.guid);
                if s.is_empty() {
                    row.name.clone()
                } else {
                    s
                }
            };
            titles.push(if setups_only || !row.module.is_empty() {
                format!("Deleted the configurations of {label}")
            } else {
                format!("Removed {label} from the Device Library")
            });
            if let Some(at) = find_record(&doc, key) {
                files.extend(
                    setups_of(&devices_of(&doc)[at])
                        .iter()
                        .map(|s| st(s, "file")),
                );
                if setups_only || !row.module.is_empty() {
                    let rec = &mut devices_mut(&mut doc)[at];
                    setups_mut(rec).clear();
                    drop_active(rec, None);
                } else {
                    devices_mut(&mut doc).remove(at);
                }
                if !setups_only && !row.module.is_empty() {
                    notes.push(format!(
                        "{} stays: it is set up here (Delete Device removes it). \
                         Its configurations were removed.",
                        row.name
                    ));
                }
            }
        }
        if let Err(e) = self.save(&doc) {
            return LibResult::bad(not_saved(&e));
        }
        // Without the lock: what removing the folder tells the program may read the list.
        drop(guard);
        if let Some((name, guid)) = folder {
            let refused = self.env.remove_device_folder(&name, &guid);
            if !refused.is_empty() {
                let _guard = lock(&self.lock);
                if let Err(e) = self.save(&before) {
                    log::warn!(
                        "Device Library: the list wasn't put back ({})",
                        fail_text(&e)
                    );
                }
                return LibResult::bad(refused);
            }
        }
        self.remove_files(&files);
        let gone: HashSet<String> = files
            .iter()
            .filter_map(|f| {
                let parts: Vec<&str> = f.split(['/', '\\']).filter(|p| !p.is_empty()).collect();
                (parts.len() > 1).then(|| parts[0].to_owned())
            })
            .collect();
        self.drop_empty_folders(&gone);
        LibResult {
            notes,
            titles,
            ..LibResult::good()
        }
    }

    /// `removal_plan`: what Remove from Library… would remove (S15, S47).
    pub fn removal_plan(&self, key: &str) -> LibResult {
        let Some(row) = self.device(key) else {
            return LibResult::bad("That device is no longer in the Device Library.");
        };
        if row.built_in {
            return LibResult::bad(built_in_refusal(&row.name, "Remove from Library"));
        }
        LibResult {
            removal: Some(RemovalPlan {
                shown: self.shown(&row.name, &row.guid),
                name: row.name.clone(),
                setups: row.setups.len(),
                module_file: !row.module.is_empty(),
                connected: row.state == "connected",
            }),
            ..LibResult::good()
        }
    }

    /// `remove_device` (S15, S52): a device that isn't plugged in, with all its
    /// configurations. Refused while plugged in, and while it still has a
    /// module file here (`module_file`: Delete Device runs first).
    pub fn remove_device(&self, key: &str) -> LibResult {
        let plan = self.removal_plan(key);
        let Some(p) = plan.removal.clone() else {
            return plan;
        };
        if p.connected {
            return LibResult::bad(plugged_in(&p.shown));
        }
        if p.module_file {
            return LibResult {
                module_file: true,
                ..LibResult::bad(format!(
                    "{} still has a module file here: Delete Device removes it first.",
                    p.shown
                ))
            };
        }
        let folder = self.folder_of(key);
        self.changing("", false, || self.delete_now(key, false, folder))
    }

    /// What finds the device's folder (its own name, guid), None for a device with neither.
    pub(super) fn folder_of(&self, key: &str) -> Option<(String, String)> {
        let row = self.device(key)?;
        let name = if row.own_name.is_empty() {
            row.name
        } else {
            row.own_name
        };
        (!name.is_empty() || !row.guid.is_empty()).then_some((name, row.guid))
    }

    /// `delete_saved_setups` (S15): every configuration of a device plugged in
    /// (or set up here) goes; the device and its settings stay.
    pub fn delete_saved_setups(&self, key: &str) -> LibResult {
        let Some(row) = self.device(key) else {
            return LibResult::bad("That device is no longer in the Device Library.");
        };
        if row.built_in {
            return LibResult::bad(built_in_refusal(&row.name, "Delete Configurations"));
        }
        if row.state != "connected" && row.module.is_empty() {
            return LibResult::bad(format!(
                "{} isn't plugged in, so use Remove from Library… instead.",
                row.name
            ));
        }
        self.delete_inner(key, true)
    }

    /// `delete_many` (S50): each by the rules of delete (a configuration) or
    /// remove_device (a device); configurations first.
    pub fn delete_many(&self, keys: &[String]) -> LibResult {
        // One History entry for the lot (each removal names itself in it).
        self.changing("", false, || self.delete_many_now(keys))
    }

    pub(super) fn delete_many_now(&self, keys: &[String]) -> LibResult {
        let mut wanted: Vec<String> = Vec::new();
        for k in keys {
            if !wanted.contains(k) {
                wanted.push(k.clone());
            }
        }
        let doc = self.read();
        let (setups, devs): (Vec<String>, Vec<String>) = wanted
            .iter()
            .cloned()
            .partition(|k| find_setup(&doc, k).is_some());
        let mut removed = Vec::new();
        let mut refused: Vec<(String, String)> = Vec::new();
        let mut titles = Vec::new();
        for key in setups.iter().chain(devs.iter()) {
            let out = if setups.contains(key) {
                self.delete(key)
            } else {
                self.remove_device(key)
            };
            if out.ok {
                removed.push(key.clone());
                titles.extend(out.titles);
            } else {
                refused.push((key.clone(), out.error));
            }
        }
        let warnings: Vec<String> = refused.iter().map(|(_, e)| e.clone()).collect();
        if removed.is_empty() {
            let text = warnings.join(" ");
            return LibResult {
                removed,
                refused,
                ..LibResult::bad(if text.is_empty() {
                    "Nothing was chosen.".to_owned()
                } else {
                    text
                })
            };
        }
        LibResult {
            warnings,
            removed,
            refused,
            titles,
            ..LibResult::good()
        }
    }

    /// `tidy_preview` (S38): autosaves older than `months`, and deleted
    /// devices with no configurations: `(key, label, bytes)`.
    pub fn tidy_preview(&self, months: u32) -> Vec<(String, String, u64)> {
        let cutoff =
            self.local_now() - TimeDuration::seconds_f64(30.44 * f64::from(months) * 86_400.0);
        let files: HashMap<String, String> = devices_of(&self.read())
            .iter()
            .flat_map(setups_of)
            .map(|s| (st(s, "key"), st(s, "file")))
            .collect();
        let mut rows = Vec::new();
        for row in self.devices() {
            for setup in &row.setups {
                if !can_tidy(&row, setup) {
                    continue;
                }
                if parse_iso(&setup.created).is_some_and(|made| made < cutoff) {
                    rows.push((
                        setup.key.clone(),
                        format!(
                            "{} › {} ({})",
                            row.name,
                            setup_title(setup),
                            setup.created.chars().take(10).collect::<String>()
                        ),
                        files.get(&setup.key).map_or(0, |rel| self.fs.size(rel)),
                    ));
                }
            }
            if row.state == "deleted" && row.setups.is_empty() {
                rows.push((row.key.clone(), format!("{} (deleted)", row.name), 0));
            }
        }
        rows
    }

    /// `tidy`: removes what `tidy_preview` listed and the user confirmed:
    /// autosaves and deleted devices without configurations only.
    pub fn tidy(&self, keys: &[String]) -> LibResult {
        self.changing("Tidied the Device Library", false, || self.tidy_now(keys))
    }

    pub(super) fn tidy_now(&self, keys: &[String]) -> LibResult {
        let rows = self.devices();
        let mut warnings = Vec::new();
        let mut removed = 0usize;
        let mut wanted: Vec<&String> = Vec::new();
        for k in keys {
            if !wanted.contains(&k) {
                wanted.push(k);
            }
        }
        for key in wanted {
            let allowed = rows.iter().any(|r| {
                r.setups.iter().any(|s| &s.key == key && can_tidy(r, s))
                    || (&r.key == key && r.state == "deleted" && r.setups.is_empty())
            });
            if !allowed {
                warnings.push(format!(
                    "{key} was left: Tidy removes only old autosaves and empty deleted devices."
                ));
                continue;
            }
            let out = self.delete(key);
            if out.ok {
                removed += 1;
            } else {
                warnings.push(out.error);
            }
        }
        LibResult {
            warnings,
            titles: vec!["Tidied the Device Library".to_owned()],
            notes: vec![removed.to_string()],
            ..LibResult::good()
        }
    }
}
