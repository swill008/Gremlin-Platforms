// SPDX-License-Identifier: GPL-3.0-only

//! The test port: an open profile model and a log of what the rules sent and called, in
//! the golden file's words (`notice:<name>[args]`, `running_rename:old>new`, ...).

use std::sync::{Arc, Mutex};

use gremlin_core::notices::Notice;
use gremlin_core::profile_model::{LoadContext, OutsideEdits, ProfileModel};

use super::ProfilePort;

/// What the fake answers and records.
pub struct FakePort {
    pub profile: Mutex<Option<ProfileModel>>,
    pub log: Mutex<Vec<String>>,
    pub sent: Mutex<Vec<Notice>>,
    /// A Run is going: the port's lock and, the same object, the open profile's own.
    pub locked: Arc<Mutex<bool>>,
    pub running: Mutex<bool>,
    pub options_delay: f64,
    pub vjoy: Vec<(i64, Vec<i64>)>,
}

impl FakePort {
    pub fn new(profile: Option<ProfileModel>) -> Self {
        let locked = Arc::new(Mutex::new(false));
        let mut profile = profile;
        if let Some(model) = profile.as_mut() {
            let lock = Arc::clone(&locked);
            model.set_edit_lock(Some(Box::new(move || {
                *lock.lock().unwrap_or_else(|e| e.into_inner())
            })));
        }
        Self {
            profile: Mutex::new(profile),
            log: Mutex::new(Vec::new()),
            sent: Mutex::new(Vec::new()),
            locked,
            running: Mutex::new(false),
            options_delay: 0.05,
            vjoy: Vec::new(),
        }
    }

    /// A port over a golden profile file (`test/golden_files/profile/<name>`), with the
    /// generator's `uuid4` (`00000000-0000-4000-8000-<n>`).
    pub fn with_file(name: &str) -> Self {
        Self::new(Some(load(name)))
    }

    pub fn note(&self, line: impl Into<String>) {
        self.log
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .push(line.into());
    }

    /// The log so far, emptied.
    pub fn take(&self) -> Vec<String> {
        std::mem::take(&mut *self.log.lock().unwrap_or_else(|e| e.into_inner()))
    }

    pub fn xml(&self) -> String {
        self.profile
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .as_ref()
            .map(ProfileModel::xml_text)
            .unwrap_or_default()
    }
}

/// A golden profile, loaded as the generator did. It counts its own test world's outside
/// edits, not the program's: other tests in the process edit Logical Device rows, which
/// move the program's count between a golden step's two reads.
pub fn load(name: &str) -> ProfileModel {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../test/golden_files/profile")
        .join(name);
    let text = std::fs::read_to_string(&path).expect("golden profile");
    let mut model =
        ProfileModel::load(&text, Some(path), &LoadContext::default()).expect("profile loads");
    let mut n = 0u64;
    model.set_id_source(move || {
        n += 1;
        format!("00000000-0000-4000-8000-{n:012}")
    });
    model.set_outside_edits(Arc::new(OutsideEdits::default()));
    model
}

/// A notice as the golden file writes it (`notice:<name>` + its arguments as JSON).
pub fn notice_line(notice: &Notice) -> String {
    let name = notice.topic().python_name();
    let args = match notice {
        Notice::Plain(_) => return format!("notice:{name}"),
        Notice::InputItemChanged(i) | Notice::SetInputIndex(i) => serde_json::json!([i]),
        Notice::ModeRenamed { old, new } => serde_json::json!([old, new]),
        Notice::ModeDeleted(s) | Notice::OpenOscModuleSetupAt(s) => serde_json::json!([s]),
        Notice::ShowError { message, details } => serde_json::json!([message, details]),
        Notice::ShowNotification { title, text } => serde_json::json!([title, text]),
    };
    format!(
        "notice:{name}{}",
        serde_json::to_string(&args).unwrap_or_default()
    )
}

impl ProfilePort for FakePort {
    fn with_profile(&self, f: &mut dyn FnMut(&mut ProfileModel)) -> bool {
        let mut guard = self.profile.lock().unwrap_or_else(|e| e.into_inner());
        match guard.as_mut() {
            Some(m) => {
                f(m);
                true
            }
            None => false,
        }
    }

    fn send(&self, notice: Notice) {
        self.note(notice_line(&notice));
        self.sent
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .push(notice);
    }

    fn editing_locked(&self) -> bool {
        *self.locked.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn options_macro_delay(&self) -> f64 {
        self.options_delay
    }

    fn vjoy_axes(&self) -> Vec<(i64, Vec<i64>)> {
        self.vjoy.clone()
    }

    fn run_active(&self) -> bool {
        *self.running.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn rename_running_mode(&self, old: &str, new: &str) {
        self.note(format!("running_rename:{old}>{new}"));
    }

    fn drop_running_mode(&self, name: &str) {
        self.note(format!("running_drop:{name}"));
    }

    fn follow_editor(&self, old: &str, new: &str) {
        self.note(format!("follow:{old}>{new}"));
    }
}
