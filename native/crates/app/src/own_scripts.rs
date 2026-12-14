// SPDX-License-Identifier: GPL-3.0-only

//! The engine's own scripts list, for an engine with no Scripts page behind it (test mode, the
//! control API's `profile.load` before the program's list is handed over). Python's `Script`
//! objects loaded with the profile whether or not a page showed them: each script started at
//! profile load and kept why it did not load, which a Run then read. This is that, over the
//! one `ScriptList` the Scripts page uses: the profile the engine opened is read as a
//! `ProfileModel` for it, and its scripts start at once, without anyone waiting.
//!
//! The Logical Device and OSC behind it are stand-ins (a list of controls kept here, no OSC
//! inputs): a script's load error does not depend on them being the program's.

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use gremlin_core::event::InputType;
use gremlin_core::keys::{KeyLayout, KeyTables};
use gremlin_core::logical_rows::{Ident, LogicalRow, LogicalRows, Ref};
use gremlin_core::osc_rows::OscRow;
use gremlin_core::profile_model::{LoadContext, ProfileModel};
use gremlin_core::script_list::{LogicalRefs, OscRefs, ScriptList, ScriptProfile, TableKeys};
use gremlin_core::sync::lock;
use gremlin_scripting::ScriptDeclarer;

/// The profile the list reads: the one the engine opened last.
struct OpenProfile(Mutex<Option<ProfileModel>>);

impl ScriptProfile for OpenProfile {
    fn with_profile(&self, f: &mut dyn FnMut(Option<&mut ProfileModel>)) {
        f(lock(&self.0).as_mut());
    }
}

/// Logical Device controls kept in memory (a script's variable makes one when there is none).
struct MemoryLogical(Mutex<LogicalRows>);

impl LogicalRefs for MemoryLogical {
    fn inputs_of_type(&self, types: &[InputType]) -> Vec<LogicalRow> {
        lock(&self.0)
            .inputs_of_type(types)
            .into_iter()
            .cloned()
            .collect()
    }
    fn create(&self, kind: InputType) -> Result<LogicalRow, String> {
        lock(&self.0)
            .create(kind, None, None, "", "", None)
            .map_err(|e| e.to_string())
    }
    fn identifier_of_uid(&self, uid: &str) -> Option<Ident> {
        lock(&self.0).identifier_of_uid(uid)
    }
    fn uid_of(&self, kind: InputType, id: i64) -> Option<String> {
        lock(&self.0).uid_of(kind, id)
    }
    fn exists(&self, ident: Ident) -> bool {
        lock(&self.0).exists(Ref::Ident(ident))
    }
    fn label_of(&self, ident: Ident) -> Result<String, String> {
        lock(&self.0)
            .get(Ref::Ident(ident))
            .map(|row| row.label.clone())
            .map_err(|e| e.to_string())
    }
    fn resolve_reference(
        &self,
        uid: Option<&str>,
        kind: InputType,
        id: i64,
    ) -> (Option<Ident>, Option<String>) {
        lock(&self.0).resolve_reference(uid, Some(kind), Some(id))
    }
}

/// OSC with no inputs.
struct NoOsc;

impl OscRefs for NoOsc {
    fn rows(&self) -> Vec<OscRow> {
        Vec::new()
    }
    fn by_uid(&self, _: &str) -> Option<OscRow> {
        None
    }
}

/// The list and the profile it follows.
pub(crate) struct OwnScripts {
    profile: Arc<OpenProfile>,
    list: ScriptList,
    scripts_dir: String,
}

impl OwnScripts {
    pub(crate) fn new(user_folder: &Path, layout: Arc<dyn KeyLayout + Send + Sync>) -> Self {
        let profile = Arc::new(OpenProfile(Mutex::new(None)));
        let tables = Arc::new(Mutex::new(KeyTables::new()));
        let ids: gremlin_core::osc_rows::IdSource = {
            let next = Arc::new(std::sync::atomic::AtomicU64::new(0));
            Arc::new(move || {
                format!(
                    "{:032x}",
                    next.fetch_add(1, std::sync::atomic::Ordering::SeqCst) + 1
                )
            })
        };
        let list = ScriptList::new(
            Arc::clone(&profile) as _,
            Arc::new(ScriptDeclarer::new(
                Arc::clone(&layout),
                Arc::clone(&tables),
            )),
            Arc::new(MemoryLogical(Mutex::new(LogicalRows::new(
                ids,
                Default::default(),
            )))),
            Arc::new(NoOsc),
            Arc::new(TableKeys::new(tables, layout)),
        );
        let scripts_dir = PathBuf::from(user_folder)
            .join("scripts")
            .to_string_lossy()
            .into_owned();
        Self {
            profile,
            list,
            scripts_dir,
        }
    }

    /// The profile at `path` was opened: its scripts start (a profile that does not read has
    /// none).
    pub(crate) fn open(&self, text: &str, path: &str) {
        let context = LoadContext {
            scripts_dir: Some(self.scripts_dir.clone()),
            ..LoadContext::default()
        };
        let model = ProfileModel::load(text, Some(PathBuf::from(path)), &context);
        *lock(&self.profile.0) = match model {
            Ok(model) => Some(model),
            Err(error) => {
                ::log::warn!(target: "system", "Scripts of '{path}' not started: {error}");
                None
            }
        };
        self.list.reload();
    }

    pub(crate) fn list(&self) -> ScriptList {
        self.list.clone()
    }
}
