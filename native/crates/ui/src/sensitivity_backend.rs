// SPDX-License-Identifier: GPL-3.0-only

//! H21 part b: what the Sensitivity window's model (`sensitivity_model.rs`) asks of its
//! backend: one function by name for a model's `handle`; JSON-like values in and out (NaN and
//! infinities as the texts "nan", "inf", "-inf"). The backend is installed once by the
//! program (`install`); the model reads it with [`backend`], the lock released before the
//! caller uses it. With no backend the model loads and shows nothing (every call reads as
//! no answer).
//!
//! PACK-SENS: split out so the model builds with `qt_base`.

use std::sync::{Arc, Mutex};

use serde_json::Value;

use crate::editor_error::EditorError;

/// The backend of the window: one function by name for a model's `handle`.
pub trait SensitivityBackend: Send + Sync {
    fn call(&self, handle: u64, name: &str, args: Vec<Value>) -> Result<Value, EditorError>;
}

static BACKEND: Mutex<Option<Arc<dyn SensitivityBackend>>> = Mutex::new(None);

/// Installs the backend (replaces an earlier one).
pub fn install(backend: Arc<dyn SensitivityBackend>) {
    *BACKEND.lock().unwrap_or_else(|e| e.into_inner()) = Some(backend);
}

/// The installed backend; the lock is released before the caller uses it.
pub fn backend() -> Option<Arc<dyn SensitivityBackend>> {
    BACKEND.lock().unwrap_or_else(|e| e.into_inner()).clone()
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Echo;

    impl SensitivityBackend for Echo {
        fn call(&self, handle: u64, name: &str, args: Vec<Value>) -> Result<Value, EditorError> {
            Ok(serde_json::json!([handle, name, args]))
        }
    }

    #[test]
    fn the_installed_backend_is_read_back_and_replaced() {
        install(Arc::new(Echo));
        let got = backend().expect("installed");
        assert_eq!(
            got.call(3, "running", vec![]).unwrap(),
            serde_json::json!([3, "running", []])
        );
    }
}
