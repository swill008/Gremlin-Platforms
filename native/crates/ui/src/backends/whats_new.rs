// SPDX-License-Identifier: GPL-3.0-only

//! J2 backend of the What's New banner and window (01 S183): [`RustWhatsNewBackend`] reads
//! what the model is made with, as `gremlin.ui.rust_install.new_whats_new_model` did over
//! `Configuration`, `util.get_code_version` and `util.resource_path`: the running version, the
//! version that ran last (`global/internal/last-run-version`, "" on a first start or when the
//! read fails, which is logged), and the release notes folder.
//!
//! The model is made once, before the Update model records the running version (01 S121):
//! the app calls [`RustWhatsNewBackend::new_model_address`] first. Its rules are
//! `whats_new.rs`; the QObject is `whats_new_model.rs`.

use std::path::PathBuf;
use std::sync::Arc;

use gremlin_core::config::Value;
use gremlin_core::owners::ConfigOwner;

/// What the model is made with.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WhatsNewStart {
    /// The running version (`version.json`).
    pub current: String,
    /// The version that ran last; "" on a first start.
    pub last_run: String,
    /// The folder holding `<version>.md`.
    pub notes_dir: PathBuf,
}

/// The system log's error line with the exception (`logging.exception`).
pub trait StartLog: Send + Sync {
    fn exception(&self, text: &str);
}

/// [`StartLog`] on the `log` crate, as the program's system log.
pub struct SystemLogLines;

impl StartLog for SystemLogLines {
    fn exception(&self, text: &str) {
        log::error!(target: "system", "{text}");
    }
}

pub struct RustWhatsNewBackend {
    config: Arc<dyn ConfigOwner>,
    version: String,
    notes_dir: PathBuf,
    log: Arc<dyn StartLog>,
}

impl RustWhatsNewBackend {
    pub fn new(
        config: Arc<dyn ConfigOwner>,
        version: &str,
        notes_dir: PathBuf,
        log: Arc<dyn StartLog>,
    ) -> Self {
        Self {
            config,
            version: version.to_owned(),
            notes_dir,
            log,
        }
    }

    /// `str(Configuration().value(..., "last-run-version") or "")`; an unreadable setting
    /// reads as a first start and is logged.
    pub fn start(&self) -> WhatsNewStart {
        let last_run = match self.config.value("global", "internal", "last-run-version") {
            Ok(Value::Text(text) | Value::Path(text)) => text,
            Ok(_) => String::new(),
            Err(_) => {
                self.log.exception("What's New: start check failed");
                String::new()
            }
        };
        WhatsNewStart {
            current: self.version.clone(),
            last_run,
            notes_dir: self.notes_dir.clone(),
        }
    }

    /// A new parentless `WhatsNewModel` as a `QObject*` address (the caller owns it).
    #[cfg(feature = "qt_base")]
    pub fn new_model_address(&self) -> usize {
        let start = self.start();
        crate::whats_new_model::new_address(
            &start.current,
            &start.last_run,
            &start.notes_dir.to_string_lossy(),
        )
    }
}

#[cfg(test)]
mod tests;
