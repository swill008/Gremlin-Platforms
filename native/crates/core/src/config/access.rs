// SPDX-License-Identifier: GPL-3.0-only

//! Setting and reading values, and listing sections, groups and entries.

use super::*;

impl Config {
    /// Sets a value of the registered type; an unchanged value is not a change.
    pub fn set(&self, section: &str, group: &str, name: &str, value: Value) -> Result<()> {
        self.set_changed(section, group, name, value).map(|_| ())
    }

    /// [`Config::set`], telling whether the value was a change.
    pub fn set_changed(
        &self,
        section: &str,
        group: &str,
        name: &str,
        value: Value,
    ) -> Result<bool> {
        self.set_inner(section, group, name, value, false)
    }

    /// A first-time default the program fills in itself (not the user's change): set like
    /// [`Config::set`], and the History baseline takes the new value too, so the next save is
    /// not recorded as "Changed ..." (08 S16: History records the user's changes).
    pub fn set_initial(&self, section: &str, group: &str, name: &str, value: Value) -> Result<()> {
        self.set_inner(section, group, name, value, true)
            .map(|_| ())
    }

    fn set_inner(
        &self,
        section: &str,
        group: &str,
        name: &str,
        value: Value,
        initial: bool,
    ) -> Result<bool> {
        let key: Key = (section.to_owned(), group.to_owned(), name.to_owned());
        // The error is made (and logged) after the lock is released: no log line is written
        // while the Config mutex is held (D-14, logging outside locks).
        let outcome: std::result::Result<bool, String> = {
            let mut inner = lock(&self.inner);
            match inner.data.get_mut(&key) {
                None => Err(missing_text(&key)),
                Some(entry) if !value.fits(entry.data_type) => Err(format!(
                    "The setting needs {} but got {}.",
                    entry.data_type.kind_phrase(),
                    value.kind_phrase()
                )),
                Some(entry) => {
                    let changed = entry.value != value;
                    if changed {
                        entry.value = value;
                        inner.dirty = true;
                        if initial {
                            note_initial_value(&mut inner, &key);
                        }
                    }
                    Ok(changed)
                }
            }
        };
        let changed = outcome.map_err(err)?;
        if changed {
            self.after_change();
        }
        Ok(changed)
    }

    pub(super) fn entry<T>(
        &self,
        section: &str,
        group: &str,
        name: &str,
        f: impl Fn(&Entry) -> T,
    ) -> Result<T> {
        let key: Key = (section.to_owned(), group.to_owned(), name.to_owned());
        // The guard is a statement of its own: the error is made (and logged) after it is
        // released (D-14, logging outside locks).
        let found = lock(&self.inner).data.get(&key).map(f);
        found.ok_or_else(|| err(missing_text(&key)))
    }

    pub fn exists(&self, section: &str, group: &str, name: &str) -> bool {
        let key: Key = (section.to_owned(), group.to_owned(), name.to_owned());
        lock(&self.inner).data.contains_key(&key)
    }

    /// The value of a setting that may not exist, in one lock and with no error made (so none
    /// logged): for readers inside a log write (`log_file::limits`), which cannot afford a
    /// second lock or a log line.
    pub fn value_if_exists(&self, section: &str, group: &str, name: &str) -> Option<Value> {
        let key: Key = (section.to_owned(), group.to_owned(), name.to_owned());
        lock(&self.inner).data.get(&key).map(|e| e.value.clone())
    }

    pub fn count(&self) -> usize {
        lock(&self.inner).data.len()
    }

    pub fn value(&self, section: &str, group: &str, name: &str) -> Result<Value> {
        self.entry(section, group, name, |e| e.value.clone())
    }

    pub fn data_type(&self, section: &str, group: &str, name: &str) -> Result<PropertyType> {
        self.entry(section, group, name, |e| e.data_type)
    }

    pub fn description(&self, section: &str, group: &str, name: &str) -> Result<String> {
        self.entry(section, group, name, |e| e.description.clone())
    }

    pub fn properties(&self, section: &str, group: &str, name: &str) -> Result<Map<String, Json>> {
        self.entry(section, group, name, |e| e.properties.clone())
    }

    pub fn expose(&self, section: &str, group: &str, name: &str) -> Result<bool> {
        self.entry(section, group, name, |e| e.expose)
    }

    /// Sorted names of the entries in a group.
    pub fn entries(&self, section: &str, group: &str, only_exposed: bool) -> Vec<String> {
        lock(&self.inner)
            .data
            .iter()
            .filter(|(k, e)| k.0 == section && k.1 == group && (!only_exposed || e.expose))
            .map(|(k, _)| k.2.clone())
            .collect()
    }

    /// Sorted names of the groups of a section that have entries.
    pub fn groups(&self, section: &str, only_exposed: bool) -> Vec<String> {
        let mut names: Vec<String> = lock(&self.inner)
            .data
            .iter()
            .filter(|(k, e)| k.0 == section && (!only_exposed || e.expose))
            .map(|(k, _)| k.1.clone())
            .collect();
        names.dedup();
        names
    }

    /// Sorted names of the sections that have groups.
    pub fn sections(&self, only_exposed: bool) -> Vec<String> {
        let mut names: Vec<String> = lock(&self.inner)
            .data
            .iter()
            .filter(|(_, e)| !only_exposed || e.expose)
            .map(|(k, _)| k.0.clone())
            .collect();
        names.dedup();
        names
    }
}
