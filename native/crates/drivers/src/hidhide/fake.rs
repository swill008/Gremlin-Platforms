// SPDX-License-Identifier: GPL-3.0-only

//! The fake [`HidHide`]: holds state and records every call; no device, no OS. Split out of
//! `hidhide` (pure move).

use std::collections::HashMap;
use std::sync::{Mutex, MutexGuard};

use super::{
    gaming_only_rows, lock, normalise_image_path, HidDevice, HidHide, HidHideState, ImagePath,
    Mark, ERROR_FILE_NOT_FOUND,
};

/// A [`HidHide`] that holds state and records every call; no device, no OS.
#[derive(Default)]
pub struct FakeHidHide {
    inner: Mutex<FakeState>,
}

#[derive(Default)]
struct FakeState {
    absent: bool,
    fail_writes: bool,
    cloak: bool,
    inverse: bool,
    apps: Vec<String>,
    devices: Vec<String>,
    calls: Vec<String>,
    images: HashMap<String, String>,
    in_use_said: bool,
    rows: Vec<HidDevice>,
    session: Vec<String>,
    version: String,
    marks: HashMap<&'static str, Mark>,
}

impl FakeHidHide {
    /// A present driver: cloak off, allow-list mode, empty lists.
    pub fn new() -> Self {
        Self::default()
    }

    /// Makes the control device open (or not).
    pub fn set_present(&self, present: bool) {
        lock(&self.inner).absent = !present;
    }

    /// While on, every write answers false and changes nothing.
    pub fn set_fail_writes(&self, fail: bool) {
        lock(&self.inner).fail_writes = fail;
    }

    /// What `full_image_name(path)` answers for this path.
    pub fn set_image(&self, path: &str, image: &str) {
        lock(&self.inner)
            .images
            .insert(path.to_owned(), image.to_owned());
    }

    /// The rows `list_hid_devices` answers.
    pub fn set_hid_devices(&self, rows: Vec<HidDevice>) {
        lock(&self.inner).rows = rows;
    }

    /// What `driver_version` answers.
    pub fn set_driver_version(&self, version: &str) {
        lock(&self.inner).version = version.to_owned();
    }

    /// The session-only hidden devices.
    pub fn session_blacklist(&self) -> Vec<String> {
        lock(&self.inner).session.clone()
    }

    /// What was written since the last take, as the real driver marks it (and forgets it).
    pub fn take_program_marks(&self) -> HashMap<&'static str, Mark> {
        std::mem::take(&mut lock(&self.inner).marks)
    }

    /// Every call so far, as `name` or `name(argument)`, in order.
    pub fn calls(&self) -> Vec<String> {
        lock(&self.inner).calls.clone()
    }

    fn record(&self, call: String) -> MutexGuard<'_, FakeState> {
        let mut state = lock(&self.inner);
        state.calls.push(call);
        state
    }
}

impl HidHide for FakeHidHide {
    fn driver_present(&self) -> bool {
        !self.record("driver_present".into()).absent
    }

    fn active(&self) -> bool {
        let state = self.record("active".into());
        !state.absent && state.cloak
    }

    fn set_active(&self, on: bool) -> bool {
        let mut state = self.record(format!("set_active({on})"));
        if state.absent || state.fail_writes {
            return false;
        }
        state.cloak = on;
        state.marks.insert("cloak", Mark::Flag(on));
        true
    }

    fn inverse(&self) -> bool {
        let state = self.record("inverse".into());
        !state.absent && state.inverse
    }

    fn set_inverse(&self, on: bool) -> bool {
        let mut state = self.record(format!("set_inverse({on})"));
        if state.absent || state.fail_writes {
            return false;
        }
        state.inverse = on;
        state.marks.insert("inverse", Mark::Flag(on));
        true
    }

    fn blacklist(&self) -> Vec<String> {
        let state = self.record("blacklist".into());
        if state.absent {
            Vec::new()
        } else {
            state.devices.clone()
        }
    }

    fn set_blacklist(&self, ids: &[String]) -> bool {
        let mut state = self.record(format!("set_blacklist({})", ids.join("|")));
        if state.absent || state.fail_writes {
            return false;
        }
        state.devices = ids.to_vec();
        state.marks.insert("devices", Mark::List(ids.to_vec()));
        true
    }

    fn whitelist(&self) -> Vec<String> {
        let state = self.record("whitelist".into());
        if state.absent {
            Vec::new()
        } else {
            state.apps.clone()
        }
    }

    fn set_whitelist(&self, paths: &[String]) -> bool {
        let mut state = self.record(format!("set_whitelist({})", paths.join("|")));
        if state.absent || state.fail_writes {
            return false;
        }
        state.apps = paths.to_vec();
        state.marks.insert("apps", Mark::List(paths.to_vec()));
        true
    }

    fn read_state(&self) -> Option<HidHideState> {
        let state = self.record("read_state".into());
        if state.absent {
            return None;
        }
        Some(HidHideState {
            cloak: Some(state.cloak),
            inverse: Some(state.inverse),
            apps: Some(state.apps.clone()),
            devices: Some(state.devices.clone()),
        })
    }

    fn last_error(&self) -> String {
        String::new()
    }

    fn last_open_error(&self) -> i32 {
        if lock(&self.inner).absent {
            ERROR_FILE_NOT_FOUND
        } else {
            0
        }
    }

    fn in_use_once(&self) -> bool {
        let mut state = lock(&self.inner);
        !std::mem::replace(&mut state.in_use_said, true)
    }

    fn gremlin_exe(&self) -> String {
        "C:\\Gremlin\\JoystickGremlin.exe".to_owned()
    }

    fn full_image_name(&self, path: &str) -> String {
        let state = self.record(format!("full_image_name({path})"));
        if let Some(image) = state.images.get(path) {
            return image.clone();
        }
        match normalise_image_path(path) {
            Some(ImagePath::Final(text)) => text,
            _ => String::new(),
        }
    }

    fn driver_version(&self) -> String {
        let state = self.record("driver_version".into());
        if state.absent {
            String::new()
        } else {
            state.version.clone()
        }
    }

    fn add_session_blacklist(&self, ids: &[String]) -> bool {
        let mut state = self.record(format!("add_session_blacklist({})", ids.join("|")));
        if state.absent || state.fail_writes {
            return false;
        }
        state.session.extend(ids.iter().cloned());
        true
    }

    fn clear_session_blacklist(&self) -> bool {
        let mut state = self.record("clear_session_blacklist".into());
        if state.absent || state.fail_writes {
            return false;
        }
        state.session.clear();
        true
    }

    fn list_hid_devices(&self, gaming_only: bool) -> Vec<HidDevice> {
        let state = self.record(format!("list_hid_devices({gaming_only})"));
        if state.absent {
            Vec::new()
        } else if gaming_only {
            gaming_only_rows(&state.rows)
        } else {
            state.rows.clone()
        }
    }
}
