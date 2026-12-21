// SPDX-License-Identifier: GPL-3.0-only

//! J2 backend of the Update window (01 S115-S118, S121, S133): [`RustUpdateBackend`] is
//! [`UpdateBackend`] over the J1 owners (the configuration, the download, the setup
//! process and the desktop's URL opener).
//!
//! The owners: the settings file (`gremlin_core::config::Config`), the data folders
//! (`DataFolders::updates_dir`), the install kind (`gremlin_core::updater::install_kind`) and
//! the HTTP client (`gremlin_os_win::http::HttpClient`, whose texts and behaviour are held
//! to saved answers from `urllib`). This file does the work on
//! top of them: the settings it reads and writes (as text and flags), registering the two
//! pending-update settings, the `GREMLIN_OFFLINE` switch read on every call, `save_now` that
//! logs and carries on, and handing the installer and the release page to the shell.
//!
//! The installer is started through [`Detached`]; the real one ([`InstallerLauncher`]) refuses
//! under any test run, so no test here starts a program. The release page is opened through
//! [`OpenUrl`] (`QDesktopServices.openUrl`, the shell's).
//!
//! Notes (recorded): the "source" install kind does not exist in the Rust
//! program (`gremlin_core::updater` leaves it out on purpose), and the proxy and TLS words of
//! a failed request are those of `os_win::http` (page 14).

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use gremlin_core::config::{Config, PropertyType, Value};
use gremlin_core::data_folder::DataFolders;
use gremlin_core::error::Result;
use gremlin_core::sync::lock;
use gremlin_core::updater::{self, InstallKind, StdDirLister, TransferEnd};
use gremlin_os_win::http::{HttpClient, ProxySource};
use gremlin_os_win::launcher::Launcher;
use serde_json::Map;

use crate::update::{Cancelled, Progress, UpdateBackend};

/// The update being installed: set just before setup starts, read and cleared on the next
/// start of the program.
const PENDING: (&str, &str, &str) = ("global", "internal", "update-pending-version");
const PENDING_SETUP: (&str, &str, &str) = ("global", "internal", "update-pending-setup");

/// Starts the installer detached (`QProcess.startDetached(program, args, cwd)`).
pub trait Detached: Send + Sync {
    fn start(&self, program: &Path, args: &[String], cwd: &Path) -> bool;
}

/// Opens a page in the user's browser (`QDesktopServices.openUrl(QUrl(url))`).
pub trait OpenUrl: Send + Sync {
    fn open(&self, url: &str);
}

/// The real [`Detached`]: Qt's `startDetached` as `os_win::launcher` makes it, in the folder
/// asked for. Under any test run it starts nothing (an installer must never run from a test).
pub struct InstallerLauncher {
    launcher: std::sync::Mutex<Launcher>,
}

impl InstallerLauncher {
    pub fn new() -> Self {
        Self {
            launcher: std::sync::Mutex::new(Launcher::new()),
        }
    }
}

impl Default for InstallerLauncher {
    fn default() -> Self {
        Self::new()
    }
}

impl Detached for InstallerLauncher {
    fn start(&self, program: &Path, args: &[String], cwd: &Path) -> bool {
        if gremlin_helper::runner::under_test() {
            log::error!("Update: the installer was not started: called from a test");
            return false;
        }
        lock(&self.launcher).start_detached_in(
            &program.to_string_lossy(),
            args,
            &cwd.to_string_lossy(),
        )
    }
}

/// What the program knows about itself.
#[derive(Clone, Debug)]
pub struct UpdateFacts {
    /// The running version (`util.get_code_version()`, `version.json`).
    pub running_version: String,
    /// The folder of the program's exe (the installer's uninstaller is next to it).
    pub exe_dir: PathBuf,
}

/// [`UpdateBackend`] over the settings, the data folders, the HTTP client and the shell.
pub struct RustUpdateBackend {
    config: Arc<Config>,
    folders: Arc<DataFolders>,
    facts: UpdateFacts,
    proxies: Arc<dyn ProxySource>,
    installer: Arc<dyn Detached>,
    opener: Arc<dyn OpenUrl>,
}

/// Whether a setting's value counts as true (Python's `bool(value)`). A `Json` value reaches here
/// when the settings file gave the entry a type the file keeps raw (registering keeps the
/// file's value), so a JSON `false`, `0` or `""` is false, as `json_value::truthy` says.
fn truthy(value: &Value) -> bool {
    match value {
        Value::Text(t) | Value::Path(t) => !t.is_empty(),
        Value::Int(i) => *i != 0,
        Value::Float(f) => *f != 0.0,
        Value::Bool(b) => *b,
        Value::Hat(_) => true,
        Value::Json(j) => gremlin_core::json_value::truthy(j),
    }
}

/// `str(value or "")`.
fn text_of(value: &Value) -> String {
    if !truthy(value) {
        return String::new();
    }
    match value {
        Value::Text(t) | Value::Path(t) => t.clone(),
        Value::Bool(_) => "True".to_owned(),
        Value::Int(i) => i.to_string(),
        // A raw JSON value as Python's `str()` says it (a string as itself, a number as its text).
        Value::Json(j) => gremlin_core::py_repr::value_str(j),
        // A float as Python's `str()` says it (1.5 as "1.5"), a hat by its saved word.
        Value::Float(f) => gremlin_core::py_repr::float_repr(*f),
        Value::Hat(h) => h.name().to_owned(),
    }
}

impl RustUpdateBackend {
    /// Registers the settings the update keeps between runs (registering again changes
    /// nothing); `Err` is a settings file that refuses them.
    pub fn new(
        config: Arc<Config>,
        folders: Arc<DataFolders>,
        facts: UpdateFacts,
        proxies: Arc<dyn ProxySource>,
        installer: Arc<dyn Detached>,
        opener: Arc<dyn OpenUrl>,
    ) -> Result<Self> {
        config.register(
            PENDING.0,
            PENDING.1,
            PENDING.2,
            PropertyType::String,
            Value::Text(String::new()),
            "Version the in-app update was installing (checked on the next start).",
            Map::new(),
            false,
        )?;
        config.register(
            PENDING_SETUP.0,
            PENDING_SETUP.1,
            PENDING_SETUP.2,
            PropertyType::String,
            Value::Text(String::new()),
            "Installer the in-app update ran (its log is beside it).",
            Map::new(),
            false,
        )?;
        Ok(Self {
            config,
            folders,
            facts,
            proxies,
            installer,
            opener,
        })
    }

    /// A setting that failed is logged as the model logs it and reads as its
    /// default.
    fn read<T>(
        &self,
        name: &str,
        key: (&str, &str, &str),
        map: impl FnOnce(Value) -> T,
        default: T,
    ) -> T {
        match self.config.value(key.0, key.1, key.2) {
            Ok(value) => map(value),
            Err(e) => {
                log::error!("Update: {name} failed: {e}");
                default
            }
        }
    }

    fn write(&self, name: &str, key: (&str, &str, &str), value: &str) {
        if let Err(e) = self
            .config
            .set(key.0, key.1, key.2, Value::Text(value.to_owned()))
        {
            log::error!("Update: {name} failed: {e}");
        }
    }

    /// `bool(os.environ.get("GREMLIN_OFFLINE"))`, read on every call.
    fn offline_now() -> bool {
        std::env::var_os("GREMLIN_OFFLINE").is_some_and(|v| !v.is_empty())
    }

    fn client(&self) -> HttpClient {
        HttpClient::new(Self::offline_now(), Arc::clone(&self.proxies))
    }
}

impl UpdateBackend for RustUpdateBackend {
    fn running_version(&self) -> String {
        self.facts.running_version.clone()
    }

    fn install_kind(&self) -> String {
        match updater::install_kind(&StdDirLister, &self.facts.exe_dir) {
            InstallKind::Installed => "installed".to_owned(),
            InstallKind::Portable => "portable".to_owned(),
        }
    }

    fn updates_dir(&self) -> PathBuf {
        updater::updates_dir(&self.folders)
    }

    fn offline(&self) -> bool {
        Self::offline_now()
    }

    fn check_for_updates(&self) -> bool {
        self.read(
            "check_for_updates",
            ("global", "general", "check-for-updates"),
            |v| truthy(&v),
            false,
        )
    }

    fn feed_url(&self) -> String {
        self.read(
            "feed_url",
            ("global", "internal", "update-feed-url"),
            |v| text_of(&v),
            String::new(),
        )
    }

    fn skipped_version(&self) -> String {
        self.read(
            "skipped_version",
            ("global", "internal", "skipped-update-version"),
            |v| text_of(&v),
            String::new(),
        )
    }

    fn set_skipped_version(&self, version: &str) {
        self.write(
            "set_skipped_version",
            ("global", "internal", "skipped-update-version"),
            version,
        );
    }

    fn last_run_version(&self) -> String {
        self.read(
            "last_run_version",
            ("global", "internal", "last-run-version"),
            |v| text_of(&v),
            String::new(),
        )
    }

    fn set_last_run_version(&self, version: &str) {
        self.write(
            "set_last_run_version",
            ("global", "internal", "last-run-version"),
            version,
        );
    }

    fn pending(&self) -> (String, String) {
        let version = self.read("pending", PENDING, |v| text_of(&v), String::new());
        let setup = self.read("pending", PENDING_SETUP, |v| text_of(&v), String::new());
        (version, setup)
    }

    fn set_pending(&self, version: &str, setup: &str) {
        self.write("set_pending", PENDING, version);
        self.write("set_pending", PENDING_SETUP, setup);
    }

    /// Saves the settings now; a settings file that can't be written (locked, read-only) is
    /// logged and the install carries on (the error stopped the quit: the installer never
    /// started).
    fn save_now(&self) {
        if let Err(e) = self.config.save_now() {
            log::error!(target: "system", "Update: could not save settings: {e}");
        }
    }

    fn fetch(&self, url: &str, timeout: Duration) -> std::result::Result<Vec<u8>, String> {
        self.client().fetch(url, timeout)
    }

    fn download(
        &self,
        url: &str,
        part: &Path,
        stall: Duration,
        progress: Progress,
        cancelled: Cancelled,
    ) -> TransferEnd {
        self.client()
            .download(url, part, stall, &*progress, &*cancelled)
    }

    fn start_detached(&self, program: &Path, args: &[String], cwd: &Path) -> bool {
        self.installer.start(program, args, cwd)
    }

    fn open_url(&self, url: &str) {
        self.opener.open(url);
    }
}

/// The program's wiring: installs `backend` as the Update window's backend.
#[cfg(feature = "qt_base")]
pub fn install(backend: &Arc<RustUpdateBackend>) {
    crate::update::set_backend(backend.clone());
}

#[cfg(test)]
mod tests;
