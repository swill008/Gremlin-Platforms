// SPDX-License-Identifier: GPL-3.0-only

//! The Update window (01 S115-S118, S121, S133): the app's side of
//! `backends::update::RustUpdateBackend`. Real: the settings, the data folders, the Windows
//! HTTP client with the system proxy, the installer started detached and the release page in
//! the browser. Test mode ([`NoNetUpdate`]) keeps the real settings and folders but goes
//! nowhere: no request leaves (the feed is a function, empty by default), no installer
//! starts and no page opens; what was asked is noted. The test-mode feed is the only way a
//! test serves an answer, so no test reaches a real host.

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use gremlin_core::config::{Config, PropertyType, Value};
use gremlin_core::sync::lock;
use gremlin_core::updater::TransferEnd;
use gremlin_os_win::http::SystemProxySource;
use gremlin_os_win::startup_entry::{Opener, ShellOpener};
use gremlin_ui::backends::update::{InstallerLauncher, OpenUrl, RustUpdateBackend, UpdateFacts};
use gremlin_ui::update::{Cancelled, Progress, UpdateBackend};
use serde_json::Map;

use super::ToolEnv;

/// The release page in the browser (`QDesktopServices.openUrl`): Windows' own open.
pub(crate) struct BrowserOpener;

impl OpenUrl for BrowserOpener {
    fn open(&self, url: &str) {
        if gremlin_helper::runner::under_test() {
            log::error!(target: "system", "Update: the page was not opened: called from a test");
            return;
        }
        if let Err(error) = ShellOpener.open(url) {
            log::warn!(target: "system", "Update: could not open {url}: {error}");
        }
    }
}

/// What a test-mode feed answers for a URL (the text of the error when there is no answer).
pub(crate) type Feed = Arc<dyn Fn(&str) -> Result<Vec<u8>, String> + Send + Sync>;

/// [`UpdateBackend`] for test mode: the settings and folders are `inner`'s; the network, the
/// installer and the browser are fakes.
pub(crate) struct NoNetUpdate {
    inner: RustUpdateBackend,
    feed: Feed,
    asked: Mutex<Vec<String>>,
}

impl NoNetUpdate {
    pub(crate) fn new(inner: RustUpdateBackend, feed: Feed) -> Self {
        Self {
            inner,
            feed,
            asked: Mutex::default(),
        }
    }

    /// What was asked of the fakes so far: "fetch <url>", "download <url>", "installer <path>",
    /// "open <url>".
    #[cfg(test)]
    pub(crate) fn asked(&self) -> Vec<String> {
        lock(&self.asked).clone()
    }

    fn note(&self, what: String) {
        lock(&self.asked).push(what);
    }
}

impl UpdateBackend for NoNetUpdate {
    fn running_version(&self) -> String {
        self.inner.running_version()
    }
    fn install_kind(&self) -> String {
        self.inner.install_kind()
    }
    fn updates_dir(&self) -> PathBuf {
        self.inner.updates_dir()
    }
    /// Nothing goes out in test mode.
    fn offline(&self) -> bool {
        true
    }
    fn check_for_updates(&self) -> bool {
        self.inner.check_for_updates()
    }
    fn feed_url(&self) -> String {
        self.inner.feed_url()
    }
    fn skipped_version(&self) -> String {
        self.inner.skipped_version()
    }
    fn set_skipped_version(&self, version: &str) {
        self.inner.set_skipped_version(version);
    }
    fn last_run_version(&self) -> String {
        self.inner.last_run_version()
    }
    fn set_last_run_version(&self, version: &str) {
        self.inner.set_last_run_version(version);
    }
    fn pending(&self) -> (String, String) {
        self.inner.pending()
    }
    fn set_pending(&self, version: &str, setup: &str) {
        self.inner.set_pending(version, setup);
    }
    fn save_now(&self) {
        self.inner.save_now();
    }
    fn fetch(&self, url: &str, _timeout: Duration) -> Result<Vec<u8>, String> {
        self.note(format!("fetch {url}"));
        (self.feed)(url)
    }
    fn download(
        &self,
        url: &str,
        part: &Path,
        _stall: Duration,
        progress: Progress,
        cancelled: Cancelled,
    ) -> TransferEnd {
        self.note(format!("download {url}"));
        if cancelled() {
            return TransferEnd::Cancelled;
        }
        match (self.feed)(url) {
            Ok(bytes) => match std::fs::write(part, &bytes) {
                Ok(()) => {
                    progress(bytes.len() as u64);
                    TransferEnd::Finished
                }
                Err(e) => TransferEnd::WriteError(e.to_string()),
            },
            Err(e) => TransferEnd::NetworkError(e),
        }
    }
    fn start_detached(&self, program: &Path, _args: &[String], _cwd: &Path) -> bool {
        self.note(format!("installer {}", program.display()));
        false
    }
    fn open_url(&self, url: &str) {
        self.note(format!("open {url}"));
    }
}

/// The test-mode feed: no answer from anywhere.
pub(crate) fn no_feed() -> Feed {
    Arc::new(|_: &str| Err("test mode: no network".to_owned()))
}

/// The four settings the window reads, as `joystick_gremlin.py` registers them (registering
/// again changes nothing).
fn register_settings(config: &Config) -> gremlin_core::Result<()> {
    let text = |name: &str, description: &str| {
        config.register(
            "global",
            "internal",
            name,
            PropertyType::String,
            Value::Text(String::new()),
            description,
            Map::new(),
            false,
        )
    };
    config.register(
        "global",
        "general",
        "check-for-updates",
        PropertyType::Bool,
        Value::Bool(true),
        "Check online for a new version when the program starts.",
        Map::new(),
        true,
    )?;
    text(
        "skipped-update-version",
        "Release the user chose to skip in the Update dialog.",
    )?;
    text(
        "last-run-version",
        "Version that ran last, to say so once after an update.",
    )?;
    text(
        "update-feed-url",
        "Release feed used instead of GitHub (testing only).",
    )
}

/// The Update window's backend; `Err` is a settings file that refuses the settings.
pub(crate) fn build(env: &ToolEnv) -> gremlin_core::Result<Arc<dyn UpdateBackend>> {
    register_settings(&env.config)?;
    let real = RustUpdateBackend::new(
        Arc::clone(&env.config),
        Arc::clone(&env.folders),
        UpdateFacts {
            running_version: env.version.clone(),
            exe_dir: env.exe_dir.clone(),
        },
        Arc::new(SystemProxySource),
        Arc::new(InstallerLauncher::new()),
        Arc::new(BrowserOpener),
    )?;
    if env.test_mode {
        return Ok(Arc::new(NoNetUpdate::new(real, no_feed())));
    }
    Ok(Arc::new(real))
}
