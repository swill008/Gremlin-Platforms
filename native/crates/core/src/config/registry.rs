// SPDX-License-Identifier: GPL-3.0-only

//! Registering options and the start-up purge of the ones nobody registered.

use super::*;

impl Config {
    /// The default the option registered with, if it has registered (11a).
    pub fn default_of(&self, key: &Key) -> Option<Value> {
        lock(&self.inner)
            .data
            .get(key)
            .and_then(|e| e.default.clone())
    }

    /// Adds an option, or updates the one the file already holds (its value is kept; a changed
    /// type, properties or `expose` replace the old ones).
    #[allow(
        clippy::too_many_arguments,
        reason = "mirrors Python Configuration.register"
    )]
    pub fn register(
        &self,
        section: &str,
        group: &str,
        name: &str,
        data_type: PropertyType,
        initial: Value,
        description: &str,
        properties: Map<String, Json>,
        expose: bool,
    ) -> Result<()> {
        validate_names(section, group, name)?;
        let key: Key = (section.to_owned(), group.to_owned(), name.to_owned());
        if !data_type.registrable() {
            return Err(err(format!(
                "Attempting to register an entry with unsupported data type: PropertyType.{} in {}",
                data_type.python_member(),
                key_repr(&key)
            )));
        }
        check_properties(data_type, &properties, &key)?;
        let mut inner = lock(&self.inner);
        let mut changed = false;
        // D-14: log lines are collected under the lock and written after it drops.
        let mut notes: Vec<String> = Vec::new();
        if let Some(entry) = inner.data.get_mut(&key) {
            if entry.properties != properties {
                notes.push(format!(
                    "Properties for parameter '{key:?}' changed, updating"
                ));
                entry.properties = properties;
                changed = true;
            }
            if entry.data_type != data_type {
                notes.push(format!(
                    "Data type for parameter '{key:?}' changed, updating from '{:?}' to '{data_type:?}'",
                    entry.data_type
                ));
                entry.data_type = data_type;
                changed = true;
            }
            if entry.expose != expose {
                entry.expose = expose;
                changed = true;
            }
            description.clone_into(&mut entry.description);
            entry.registered = true;
            // The file's value stays; the registered default is only recorded (11a).
            entry.default = Some(initial);
        } else {
            inner.data.insert(
                key.clone(),
                Entry {
                    value: initial.clone(),
                    default: Some(initial),
                    data_type,
                    description: description.to_owned(),
                    properties,
                    expose,
                    registered: true,
                },
            );
            changed = true;
        }
        note_first_appearance(&mut inner, &key);
        if changed {
            inner.dirty = true;
        }
        drop(inner);
        for note in &notes {
            log::warn!(target: "system", "{note}");
        }
        if changed {
            self.after_change();
        }
        Ok(())
    }

    /// Removes the settings no option registered (run at start, once every option is
    /// registered). Settings saved by a newer program version are kept: an older copy does not
    /// know them. Calibration settings are always kept.
    pub fn purge_unused(&self, current_version: &str) -> Result<()> {
        let stored = {
            let inner = lock(&self.inner);
            match inner.data.get(&version_key()).map(|e| &e.value) {
                Some(Value::Text(s)) if !s.is_empty() => Some(s.clone()),
                _ => None,
            }
        };
        let newer = stored
            .as_deref()
            .is_some_and(|stored| is_newer(stored, current_version));
        self.register(
            VERSION_KEY.0,
            VERSION_KEY.1,
            VERSION_KEY.2,
            PropertyType::String,
            Value::Text(current_version.to_owned()),
            "The newest program version that has used these settings.",
            Map::new(),
            false,
        )?;
        if newer {
            log::info!(
                target: "system",
                "Settings were last used by version {}; settings this version ({current_version}) \
                 does not know are kept.",
                stored.unwrap_or_default()
            );
            return Ok(());
        }
        if stored.as_deref() != Some(current_version) {
            let changed = self.set_changed(
                VERSION_KEY.0,
                VERSION_KEY.1,
                VERSION_KEY.2,
                Value::Text(current_version.to_owned()),
            )?;
            // The old program sets the very object it just registered, and setting the stored
            // object again counts as a change (`stored is value`): a save is made.
            if !changed {
                self.after_change();
            }
        }
        // D-14: log lines are collected under the lock and written after it drops.
        let mut notes: Vec<String> = Vec::new();
        let doomed: Vec<Key> = {
            let mut inner = lock(&self.inner);
            let doomed: Vec<Key> = inner
                .data
                .iter()
                .filter(|(key, entry)| !entry.registered && key.0 != "calibration")
                .map(|(key, _)| key.clone())
                .collect();
            for key in &doomed {
                // A retired setting: cleanup, not a problem.
                notes.push(format!(
                    "Removed setting {}: no longer used.",
                    key_text(key)
                ));
                inner.data.remove(key);
            }
            if !doomed.is_empty() {
                inner.dirty = true;
            }
            doomed
        };
        for note in &notes {
            log::info!(target: "system", "{note}");
        }
        if !doomed.is_empty() {
            self.after_change();
        }
        Ok(())
    }
}
