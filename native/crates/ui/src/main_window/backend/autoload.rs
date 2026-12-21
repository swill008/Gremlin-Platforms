// SPDX-License-Identifier: GPL-3.0-only

//! Auto-load by the program in front (02 S89, S90).

use super::*;

impl BackendRules {
    /// `_no_profile_action`: "stop", "keep" or "default".
    fn no_profile_action(host: &mut dyn BackendHost) -> String {
        value_str(&host.config_value("profile.automation.no-profile-action"))
    }

    /// `_note_missing_once`: the missing-file notice, once per file.
    fn note_missing_once(&self, host: &mut dyn BackendHost, profile_path: &str) {
        let first = self
            .autoload_missing
            .borrow_mut()
            .insert(profile_path.to_owned());
        if first {
            host.emit(
                "notify",
                &[
                    "Auto-load".to_owned(),
                    format!(
                        "{} wasn't loaded, because the file is missing.",
                        path_name(profile_path)
                    ),
                ],
            );
        }
    }

    /// `_active_process_changed_cb(path)`: the program in front changed.
    pub fn active_process_changed(
        &self,
        host: &mut dyn BackendHost,
        path: &str,
    ) -> Result<(), MainError> {
        if !py_truthy(&host.config_value("profile.automation.enable-auto-loading")) {
            return Ok(());
        }
        // The program's own window is no change: clicking into it stopped the Run (GL-130).
        let exe = host.executable();
        if host.same_path(Some(path), Some(&exe)) {
            return Ok(());
        }
        let mut profile_path = host.profile_regex(path).filter(|p| !p.is_empty());
        let mut own = profile_path.is_some();
        if let Some(found) = profile_path.clone() {
            if !host.isfile(&found) {
                // Its profile is gone: say so once, then as a program with no profile
                // (02 S89): it never runs the last game's bindings.
                self.note_missing_once(host, &found);
                profile_path = None;
                own = false;
            }
        }
        if profile_path.is_none() && Self::no_profile_action(host) == "default" {
            // 02 S90a: the default profile; a missing one is said once. An empty Path reads
            // back as "." once saved: no default set.
            let value = host.config_value("profile.automation.default-profile");
            let mut default = if py_truthy(&value) {
                value_str(&value)
            } else {
                String::new()
            };
            if default.is_empty() || default == "." {
                default = String::new();
            }
            if !default.is_empty() && host.isfile(&default) {
                profile_path = Some(default);
            } else if !default.is_empty() {
                self.note_missing_once(host, &default);
            }
        }
        let Some(profile_path) = profile_path else {
            // Stop the profile, or Keep running (02 S90).
            if self.wanted_active.get() && Self::no_profile_action(host) != "keep" {
                self.activate_gremlin(host, false)?;
            }
            return Ok(());
        };
        let open = host.profile_path();
        if !host.same_path(open.as_deref(), Some(&profile_path)) {
            if host.has_unsaved_changes() {
                // The open profile isn't this program's: it stops, as when the file is
                // missing (GL-150, 04 Q3).
                if self.wanted_active.get() && Self::no_profile_action(host) != "keep" {
                    self.activate_gremlin(host, false)?;
                }
                // Never switch over unsaved edits; say so once per profile.
                let held = self.autoload_held.borrow().clone();
                if held.as_deref() != Some(profile_path.as_str()) {
                    *self.autoload_held.borrow_mut() = Some(profile_path.clone());
                    host.emit(
                        "notify",
                        &[
                            "Auto-load Waited".to_owned(),
                            format!(
                                "{} was not loaded because the open profile has unsaved \
                                 changes. Save or discard them and auto-load switches next \
                                 time.",
                                path_name(&profile_path)
                            ),
                        ],
                    );
                }
                return Ok(());
            }
            if own {
                // A program's own profile opened: notices may show again. Not for the
                // default, which stands in for a missing file.
                *self.autoload_held.borrow_mut() = None;
                self.autoload_missing.borrow_mut().clear();
            }
            self.activate_gremlin(host, false)?;
            host.load_profile_slot(&profile_path);
        }
        if !self.wanted_active.get() {
            *self.autoload_start.borrow_mut() = Some((profile_path.clone(), path.to_owned()));
            let started = self.activate_gremlin(host, true);
            if started.is_err() {
                // No `on_run_started` follows: nothing is waiting on this start.
                *self.autoload_start.borrow_mut() = None;
            }
            started?;
        }
        Ok(())
    }
}
