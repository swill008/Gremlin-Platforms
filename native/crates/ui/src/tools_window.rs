// SPDX-License-Identifier: GPL-3.0-only

//! The `Tools` object of the Auto Mapping Tool dialog (08 S96-S98; moved from
//! `gremlin/ui/tools.py`): `createMappings` and `lastOverwriteUsedInputs`.
//!
//! No Qt. What the tool does to the open profile (the mapper, the notices, the settings) stays
//! with its owners in Python; this file is the order of the calls and the choices between them,
//! checked against the real Python class in `tests.rs`.

use std::sync::{Arc, Mutex};

/// What `Tools` needs from the program (Python's `gremlin.ui.rust_install._ToolsBackend`).
pub trait ToolsBackend: Send + Sync {
    /// `shared_state.current_profile is not None`.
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

/// `Tools.lastOverwriteUsedInputs`.
pub fn last_overwrite_used_inputs(be: &dyn ToolsBackend) -> bool {
    be.overwrite_used()
}

#[cfg(test)]
mod tests;
