// SPDX-License-Identifier: GPL-3.0-only

//! Texts and small state: the window title, the problem texts, the Recent list.

use super::*;

impl BackendRules {
    /// `windowTitle`: the profile's file name, or "Untitled" before its first save.
    pub fn window_title(&self, host: &dyn BackendHost) -> String {
        match host.profile_path() {
            Some(path) => path_name(&path),
            None => "Untitled".to_owned(),
        }
    }

    /// `profilePath()` (slot).
    pub fn profile_path(&self, host: &dyn BackendHost) -> String {
        host.profile_path().unwrap_or_default()
    }

    /// `last_save_problem()`: the file a save could not write, or why the profile's own
    /// write failed.
    pub fn last_save_problem(&self) -> String {
        let problem = self.save_problem.borrow().clone();
        if !problem.is_empty() {
            problem
        } else {
            self.save_failure.borrow().clone()
        }
    }

    /// `saveProblem()` (slot).
    pub fn save_problem(&self) -> String {
        self.save_problem.borrow().clone()
    }

    /// What the save box says: the file a save also writes that failed, else the plain
    /// sentence for the profile's own failed write (empty when neither).
    pub fn save_notice(&self) -> String {
        let problem = self.save_problem.borrow().clone();
        if problem.is_empty() {
            self.save_notice.borrow().clone()
        } else {
            problem
        }
    }

    /// `isActionExpanded(uuid_str, index)`: expanded unless it was closed.
    pub fn is_action_expanded(&self, uuid_str: &str, index: i64) -> Result<bool, MainError> {
        let key = (py_uuid(uuid_str)?, index);
        Ok(self
            .action_state
            .borrow()
            .get(&key)
            .copied()
            .unwrap_or(true))
    }

    /// `setIsActionExpanded(uuid_str, index, is_expanded)`.
    pub fn set_is_action_expanded(
        &self,
        uuid_str: &str,
        index: i64,
        is_expanded: bool,
    ) -> Result<(), MainError> {
        let key = (py_uuid(uuid_str)?, index);
        self.action_state.borrow_mut().insert(key, is_expanded);
        Ok(())
    }

    /// `_record_profile_use(path)`: the profile is the most recently used one.
    pub fn record_profile_use(&self, host: &mut dyn BackendHost, path: &str) {
        host.config_set(
            "global.internal.last-profile",
            &Value::String(path.to_owned()),
        );
        let recent = host.config_value("global.internal.recent-profiles");
        let recent: Vec<Value> = match recent {
            Value::Array(items) => items,
            _ => Vec::new(),
        };
        let updated = host.updated_recent_profiles(&recent, path, MAX_RECENT_PROFILES);
        host.config_set("global.internal.recent-profiles", &Value::Array(updated));
        host.emit("recentProfilesChanged", &[]);
    }
}
