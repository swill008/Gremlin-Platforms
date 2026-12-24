// SPDX-License-Identifier: GPL-3.0-only

//! The `Tools` object of the Auto Mapping Tool dialog (08 S96-S98): `createMappings` and
//! `lastOverwriteUsedInputs`.
//!
//! No Qt. What the tool does to the open profile (the mapper, the notices, the settings) stays with
//! its owners; this file is the order of the calls and the choices between them, checked against
//! saved answers of the old class in `tests.rs`.

use std::sync::{Arc, Mutex};

use gremlin_core::control::Code;
use gremlin_core::history::StillWriting;

/// Why Undo this run didn't take the run back (08 S97).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum UndoRefused {
    /// History's writer is still writing (08 S24): whether the run can be taken back isn't
    /// known yet.
    StillWriting,
    /// It can't be: why.
    Cannot(String),
}

impl UndoRefused {
    /// What the user is told.
    pub fn text(&self) -> &str {
        match self {
            UndoRefused::StillWriting => StillWriting::TEXT,
            UndoRefused::Cannot(text) => text,
        }
    }
}

impl From<StillWriting> for UndoRefused {
    fn from(_: StillWriting) -> Self {
        UndoRefused::StillWriting
    }
}

/// What `Tools` needs from the program (the Tools backend).
pub trait ToolsBackend: Send + Sync {
    /// A profile is open.
    fn profile_open(&self) -> bool;
    /// `AutoMappingTool(profile).generate_module_mappings(...)`: the feedback text, or the
    /// `Type: text` of the exception it raised.
    #[allow(clippy::too_many_arguments)]
    fn run_mapper(
        &self,
        mode: &str,
        sources: &[String],
        dests: &[String],
        overwrite: bool,
        repeat: bool,
        claim_outputs: bool,
        toolbar_mode: &str,
    ) -> Result<String, String>;
    /// Whether the last run's Undo this run can still be done (08 S97); [`StillWriting`] while
    /// History's writer is still writing (08 S24).
    fn can_undo_run(&self) -> Result<bool, StillWriting> {
        Ok(false)
    }
    /// The last run's History entry, Restore to before this change (08 S97): the answer line,
    /// or why it could not be.
    fn undo_run(&self) -> Result<String, UndoRefused> {
        Err(UndoRefused::Cannot("There is no run to undo.".to_owned()))
    }
    /// `signal.profileChanged`, `reloadCurrentInputItem` and `configChanged` emitted, in that
    /// order.
    fn emit_changed(&self);
    /// `exists("remember-overwrite") and value("remember-overwrite")`.
    fn remember_overwrite(&self) -> bool;
    /// `set("overwrite-used-inputs", overwrite)`.
    fn set_overwrite_used(&self, overwrite: bool);
    /// `exists("overwrite-used-inputs") and bool(value("overwrite-used-inputs"))`.
    fn overwrite_used(&self) -> bool;
}

static BACKEND: Mutex<Option<Arc<dyn ToolsBackend>>> = Mutex::new(None);

/// Installs the backend (replaces an earlier one).
pub fn set_backend(backend: Arc<dyn ToolsBackend>) {
    *BACKEND.lock().unwrap_or_else(|e| e.into_inner()) = Some(backend);
}

/// The installed backend, if any.
pub fn backend() -> Option<Arc<dyn ToolsBackend>> {
    BACKEND.lock().unwrap_or_else(|e| e.into_inner()).clone()
}

/// The text `createMappings` gives when no profile is open.
pub const NO_PROFILE: &str = "No profile is open.";

/// The slugs a `{slug: chosen}` map has chosen, in the map's order.
pub fn chosen(modules: &[(String, bool)]) -> Vec<String> {
    modules
        .iter()
        .filter(|(_, on)| *on)
        .map(|(slug, _)| slug.clone())
        .collect()
}

/// `Tools.createMappings`. `Err` is the text of an exception the mapper raised (the caller logs
/// it: a Rust slot cannot raise into QML, RUST-H8-SLOT-RAISE).
#[allow(clippy::too_many_arguments)]
pub fn create_mappings(
    be: &dyn ToolsBackend,
    mode: &str,
    sources: &[(String, bool)],
    dests: &[(String, bool)],
    overwrite: bool,
    repeat: bool,
    claim_outputs: bool,
    toolbar_mode: &str,
) -> Result<String, String> {
    if !be.profile_open() {
        return Ok(NO_PROFILE.to_string());
    }
    let feedback = be.run_mapper(
        mode,
        &chosen(sources),
        &chosen(dests),
        overwrite,
        repeat,
        claim_outputs,
        toolbar_mode,
    )?;
    be.emit_changed();
    if be.remember_overwrite() {
        be.set_overwrite_used(overwrite);
    }
    Ok(feedback)
}

/// The Undo this run button is on (08 S97). Also while History is still writing (08 S24):
/// whether the run can be taken back isn't known yet, and pressing it says so.
pub fn can_undo_run(be: &dyn ToolsBackend) -> bool {
    be.profile_open() && be.can_undo_run() != Ok(false)
}

/// Undo this run (08 S97): the run's History entry, Restore to before this change, then the
/// pages are told the profile changed. The answer line, or why it could not be.
pub fn undo_run(be: &dyn ToolsBackend) -> Result<String, UndoRefused> {
    let text = be.undo_run()?;
    be.emit_changed();
    Ok(text)
}

/// `Tools.undoRun`'s answer to QML, `{text, code}`: [`undo_run`]'s line, and the control API's
/// code for a refusal `action.run` answers as an error: `busy` while History is still writing
/// (08 S24; as a busy tray answers, 13 S153) and `refused` for a run that can't be undone (or a
/// restore that failed); "" when it was undone.
pub fn undo_run_answer(be: &dyn ToolsBackend) -> serde_json::Map<String, serde_json::Value> {
    let (text, code) = match undo_run(be) {
        Ok(text) => (text, ""),
        Err(refused) => {
            let code = match refused {
                UndoRefused::StillWriting => Code::Busy.as_str(),
                UndoRefused::Cannot(_) => Code::Refused.as_str(),
            };
            (refused.text().to_owned(), code)
        }
    };
    let mut answer = serde_json::Map::new();
    answer.insert("text".into(), text.into());
    answer.insert("code".into(), code.into());
    answer
}

/// `Tools.lastOverwriteUsedInputs`.
pub fn last_overwrite_used_inputs(be: &dyn ToolsBackend) -> bool {
    be.overwrite_used()
}

#[cfg(test)]
mod tests;
