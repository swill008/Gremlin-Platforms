// SPDX-License-Identifier: GPL-3.0-only

//! J2 backend of the What's New banner and window (01 S183, S203): [`RustWhatsNewBackend`]
//! reads what the model is made with, as `gremlin.ui.rust_install.new_whats_new_model` did over
//! `Configuration`, `util.get_code_version` and `util.resource_path`: the running version, the
//! version that ran last (`global/internal/last-run-version`, "" on a first start or when the
//! read fails, which is logged), the switch **Show What's New after an update**
//! (`global/general/show-whats-new-after-update`, S204; on when it can't be read, its default)
//! and the release notes folder. The banner is decided here, at start, and nowhere else.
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
    /// **Show What's New after an update** (S204).
    pub show_after_update: bool,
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
        // The settings owner logs a failed read itself; the switch then keeps its default.
        let show_after_update = !matches!(
            self.config
                .value("global", "general", "show-whats-new-after-update"),
            Ok(Value::Bool(false))
        );
        WhatsNewStart {
            current: self.version.clone(),
            last_run,
            show_after_update,
            notes_dir: self.notes_dir.clone(),
        }
    }

    /// A new parentless `WhatsNewModel` as a `QObject*` address (the caller owns it).
    #[cfg(feature = "qt_base")]
    pub fn new_model_address(&self) -> usize {
        let start = self.start();
        crate::whats_new::publish_banner(&crate::whats_new::banner_versions(
            &start.notes_dir,
            start.banner_last_run(),
            &start.current,
        ));
        crate::whats_new_model::new_address(
            &start.current,
            start.banner_last_run(),
            &start.notes_dir.to_string_lossy(),
        )
    }
}

impl WhatsNewStart {
    /// The last-run version the banner is decided from: "" (no banner) while **Show What's
    /// New after an update** is off (S204, S121). The Update model still records the running
    /// version, so switching it on later never brings back a past update's banner.
    pub fn banner_last_run(&self) -> &str {
        if self.show_after_update {
            &self.last_run
        } else {
            ""
        }
    }
}

#[cfg(test)]
mod tests;
