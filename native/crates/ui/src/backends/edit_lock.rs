// SPDX-License-Identifier: GPL-3.0-only

//! The pages' edit lock, Rust backend (J2-W6; 06 S13): [`EditLockBackend`] over the Run's
//! scope ([`RunScope`]). Python: `rust_install.install_edit_lock` handing the Rust `EditLock`
//! `gremlin.binding_summary.editing_locked`, which is `run_scope.running()` ("nothing in a
//! profile is edited while it runs"), and `Backend.instance`'s address for the lock to follow
//! `activityChanged`.
//!
//! The owner's address is the app's (the Rust `Backend` object); it is a closure so the
//! lock made by QML before the backend exists reads 0 and follows nothing, as in Python.

use std::sync::{Arc, RwLock};

use gremlin_core::run_scope::RunScope;

/// What the lock reads (`EditLock` in `binding_catalog.rs` calls it).
pub trait EditLockBackend: Send + Sync {
    /// `gremlin.binding_summary.editing_locked()`.
    fn locked(&self) -> bool;
    /// The `QObject*` address of `Backend.instance`, 0 when there is none yet.
    fn owner(&self) -> usize;
}

static BACKEND: RwLock<Option<Arc<dyn EditLockBackend>>> = RwLock::new(None);

/// Installs the backend (at start-up; again replaces it).
pub fn set_backend(backend: Arc<dyn EditLockBackend>) {
    *BACKEND.write().unwrap_or_else(|e| e.into_inner()) = Some(backend);
}

/// The installed backend; `None` before one is installed (the lock reads as unlocked).
pub fn backend() -> Option<Arc<dyn EditLockBackend>> {
    BACKEND.read().unwrap_or_else(|e| e.into_inner()).clone()
}

pub struct RustEditLockBackend {
    run: RunScope,
    owner: Arc<dyn Fn() -> usize + Send + Sync>,
}

impl RustEditLockBackend {
    pub fn new(run: RunScope, owner: Arc<dyn Fn() -> usize + Send + Sync>) -> Self {
        Self { run, owner }
    }
}

impl EditLockBackend for RustEditLockBackend {
    fn locked(&self) -> bool {
        self.run.running()
    }

    fn owner(&self) -> usize {
        (self.owner)()
    }
}

/// The program's wiring (J3): the lock the QML pages make follows this backend. Installing
/// again replaces the first.
pub fn install(backend: Arc<RustEditLockBackend>) {
    set_backend(backend);
}

#[cfg(test)]
mod tests;
