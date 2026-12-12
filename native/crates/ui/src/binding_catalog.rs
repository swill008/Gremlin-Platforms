// SPDX-License-Identifier: GPL-3.0-only

//! `EditLock`: the QML side of the edit lock (06 S13, S82; 05 S32, S101), made by QML
//! (`EditLock {}`, `import Gremlin.Backend`). Moved from `gremlin/ui/binding_catalog.py`; the
//! rule itself (`editing_locked()`: nothing in a profile is edited while it runs) stays with
//! Python's `gremlin/binding_summary.py`, read through the backend. Every QML-facing name is
//! kept: `locked`, `lockedChanged`, `refresh()`.
//!
//! As in Python, each lock follows the program's Run and Stop at construction: Python
//! connected `Backend.instance.activityChanged` to `lockedChanged`; here the same Qt
//! signal-to-signal connection is made in C++ (`binding_pages.cpp`), so the change reaches
//! QML at once, in the connection order Python had.

// cxx-qt's generated bridge code holds `unsafe` blocks, `extern` blocks and `export_name`;
// the one hand-written FFI call is the C++ connect helper (no pointers cross into Rust).
#![allow(unsafe_code)]

use std::pin::Pin;
use std::sync::{Arc, RwLock};

#[cxx_qt::bridge]
pub mod qobject {
    unsafe extern "C++" {
        include!("gremlin_ui_binding_pages.h");

        /// Connects `activityChanged()` of the QObject at `owner` to `lockedChanged()`.
        #[cxx_name = "gremlin_ui_edit_lock_follow"]
        fn edit_lock_follow(lock: Pin<&mut EditLock>, owner: usize) -> bool;
    }

    #[auto_cxx_name]
    extern "RustQt" {
        #[qobject]
        #[qml_element]
        #[qproperty(bool, locked, READ = get_locked, NOTIFY = locked_changed)]
        type EditLock = super::EditLockRust;

        #[qsignal]
        fn locked_changed(self: Pin<&mut EditLock>);

        fn get_locked(self: &EditLock) -> bool;

        /// Says the lock may have changed (`lockedChanged`).
        #[qinvokable]
        fn refresh(self: Pin<&mut EditLock>);
    }

    impl cxx_qt::Initialize for EditLock {}
}

/// What the lock reads from Python.
pub trait EditLockBackend: Send + Sync {
    /// `gremlin.binding_summary.editing_locked()`.
    fn locked(&self) -> bool;
    /// The `QObject*` address of `Backend.instance`, 0 when there is none yet.
    fn owner(&self) -> usize;
}

static BACKEND: RwLock<Option<Arc<dyn EditLockBackend>>> = RwLock::new(None);

/// Installs the backend (Python at start-up; again replaces it).
pub fn set_backend(backend: Arc<dyn EditLockBackend>) {
    *BACKEND.write().unwrap_or_else(|e| e.into_inner()) = Some(backend);
}

fn backend() -> Option<Arc<dyn EditLockBackend>> {
    BACKEND.read().unwrap_or_else(|e| e.into_inner()).clone()
}

#[derive(Default)]
pub struct EditLockRust;

impl qobject::EditLock {
    /// `editing_locked()`; no backend reads as unlocked.
    fn get_locked(&self) -> bool {
        backend().is_some_and(|b| b.locked())
    }

    fn refresh(self: Pin<&mut Self>) {
        self.locked_changed();
    }
}

impl cxx_qt::Initialize for qobject::EditLock {
    fn initialize(self: Pin<&mut Self>) {
        // Run and Stop are announced by the backend (activityChanged).
        let owner = backend().map_or(0, |b| b.owner());
        if owner != 0 {
            qobject::edit_lock_follow(self, owner);
        }
    }
}
