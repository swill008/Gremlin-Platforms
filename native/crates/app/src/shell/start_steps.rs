// SPDX-License-Identifier: GPL-3.0-only

//! The start-up steps `JoystickGremlinApp.__init__` takes around the owners (HYBRID-AUDIT
//! G2-G6; spec 01 S7-S11, S26, S85, S126, S186, S194; Python `joystick_gremlin.py`). Each step
//! is one owner call, in Python's order:
//!
//! * [`register_settings`], then [`tidy_settings`]: every setting registered and the data
//!   folders made; the trace's own settings attached before `purge_unused` (or the saved ticks
//!   go), then `purge_unused`.
//! * [`restore_trace`]: Keep tracing on turns tracing back on (S186), once the logs are open.
//! * [`apply_hidhide_on_start`]: the saved HidHide setup, unless off-screen.
//! * [`process_cmd_args`], [`announce_start_notices`]: after `Main.qml` loads, the command line
//!   (`--profile`, `--enable`, `--start-minimized`; S7-S10, S85, S194) then the notices of the
//!   settings owner and the folders owner (S11, S26, S126). The update check (S11) is the
//!   program's own call of the Update model's `startup`.

use std::path::{Component, Path, PathBuf};
use std::sync::Arc;

use ::log::{error, info, warn};
use gremlin_core::config::{Config, Notice as ConfigNotice, Value};
use gremlin_core::data_folder::DataFolders;
use gremlin_core::notices::{Notice, NoticeHub, Origin};
use gremlin_core::trace::Tracer;
use gremlin_drivers::hidhide::HidHide;
use gremlin_drivers::hidhide_setup::Setup;

use super::StartupError;
use crate::runtime::device_env::HidHideLog;

/// What the program was started with (Python's `argparse` over `--profile`, `--enable` and
/// `--start-minimized`; every other argument is Qt's or `--test-api`'s).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct StartArgs {
    /// `--profile PATH`, as given.
    pub profile: Option<String>,
    /// `--enable`: Run starts once the window is up.
    pub enable: bool,
    /// `--start-minimized`: the window starts minimized (the Windows sign-in entry, S194).
    pub start_minimized: bool,
}

/// The four options Python's parser knows (`--test-api` is the program's own).
const OPTIONS: [&str; 4] = ["--profile", "--enable", "--start-minimized", "--test-api"];

/// The option an argument names: exactly, or by a prefix that is one option's only match
/// (argparse's `allow_abbrev`).
fn option_named(name: &str) -> Option<&'static str> {
    if let Some(exact) = OPTIONS.iter().copied().find(|o| *o == name) {
        return Some(exact);
    }
    if name.len() <= 2 {
        return None;
    }
    let mut matches = OPTIONS.iter().copied().filter(|o| o.starts_with(name));
    match (matches.next(), matches.next()) {
        (Some(only), None) => Some(only),
        _ => None,
    }
}

impl StartArgs {
    /// Python `parse_known_args`: `argv` is the whole command line, the program first.
    pub(crate) fn parse(argv: &[String]) -> Self {
        let mut args = Self::default();
        let mut rest = argv.iter().skip(1);
        while let Some(arg) = rest.next() {
            if !arg.starts_with("--") {
                continue;
            }
            let (name, value) = match arg.split_once('=') {
                Some((name, value)) => (name, Some(value.to_owned())),
                None => (arg.as_str(), None),
            };
            match option_named(name) {
                Some("--profile") => {
                    args.profile = value.or_else(|| rest.next().cloned());
                }
                Some("--enable") if value.is_none() => args.enable = true,
                Some("--start-minimized") if value.is_none() => args.start_minimized = true,
                _ => {}
            }
        }
        args
    }
}

/// Python `os.path.normpath`: `.` and `..` folded away, one separator.
pub(crate) fn normpath(path: &Path) -> PathBuf {
    let mut out = PathBuf::new();
    let mut rooted = false;
    for part in path.components() {
        match part {
            Component::Prefix(_) => out.push(part.as_os_str()),
            Component::RootDir => {
                rooted = true;
                out.push(part.as_os_str());
            }
            Component::CurDir => {}
            Component::ParentDir => {
                let last_is_name = matches!(out.components().next_back(), Some(Component::Normal(_)));
                if last_is_name {
                    out.pop();
                } else if !rooted {
                    out.push("..");
                }
            }
            Component::Normal(name) => out.push(name),
        }
    }
    if out.as_os_str().is_empty() {
        out.push(".");
    }
    out
}

/// The main window's `Backend`, as the command line uses it (Python `self.backend`).
pub(crate) trait StartWindow {
    /// `loadProfile(path)`.
    fn load_profile(&mut self, path: &str);
    /// `openLastProfile(path)`.
    fn open_last_profile(&mut self, path: &str);
    /// `activate_gremlin(activate)`.
    fn activate_gremlin(&mut self, activate: bool);
    /// `minimize()`.
    fn minimize(&mut self);
}

/// The profile last used, as the settings hold it ("" for none).
fn last_profile(config: &Config) -> String {
    match config.value("global", "internal", "last-profile") {
        Ok(Value::Text(text) | Value::Path(text)) => text,
        _ => String::new(),
    }
}

/// Python `process_cmd_args` (S7-S10, S85, S194): `--profile` (a path relative to where the
/// program was launched) opens that profile; a path that is not a file says "Profile not found."
/// and the last profile opens instead; with no `--profile` the last profile opens. Then
/// `--enable` starts Run and `--start-minimized` minimizes.
pub(crate) fn process_cmd_args(
    args: &StartArgs,
    launch_dir: &Path,
    config: &Config,
    notices: &dyn NoticeHub,
    window: &mut dyn StartWindow,
) {
    let mut profile: Option<String> = None;
    if let Some(given) = &args.profile {
        let path = normpath(&launch_dir.join(given));
        if path.is_file() {
            profile = Some(path.display().to_string());
        } else {
            let path = path.display().to_string();
            warn!(target: "system", "--profile not found: {path}");
            // No last profile: the new one stays open (04 Q16).
            let instead = if last_profile(config).is_empty() {
                "A new profile is open."
            } else {
                "The last profile used was opened instead."
            };
            notices.send(
                Notice::ShowError {
                    message: "Profile not found.".to_owned(),
                    details: format!("{path}\n\n{instead}"),
                },
                Origin::Rust,
            );
        }
    }
    match profile {
        Some(path) => window.load_profile(&path),
        None => {
            let last = last_profile(config);
            if !last.is_empty() {
                window.open_last_profile(&last);
            }
        }
    }
    if args.enable {
        window.activate_gremlin(true);
    }
    if args.start_minimized {
        window.minimize();
    }
}

fn show(notices: &dyn NoticeHub, notice: ConfigNotice) {
    notices.send(
        Notice::ShowNotification {
            title: notice.title,
            text: notice.message,
        },
        Origin::Rust,
    );
}

/// `announce_damaged_settings()` then `announce_folder_fallbacks()` (S11, S26, S126): the
/// settings reset and the folder that could not be reached, each told once, once the window is
/// up.
pub(crate) fn announce_start_notices(
    config: &Config,
    folders: &DataFolders,
    notices: &dyn NoticeHub,
) {
    for notice in config.take_notices() {
        show(notices, notice);
    }
    if let Some(notice) = folders.announce_folder_fallbacks() {
        show(notices, notice);
    }
}

/// `register_config_options` and the data folders (S25, S26). The settings are registered
/// first because the folders read their own settings.
pub(crate) fn register_settings(
    config: &Arc<Config>,
    folders: &DataFolders,
) -> Result<(), StartupError> {
    gremlin_core::settings_registry::register_all(config, folders).map_err(|error| {
        StartupError::new("The settings could not be registered.", error.to_string())
    })?;
    folders.ensure_data_folders();
    Ok(())
}

/// The trace's own settings, then `purge_unused`: attached before the purge, so a saved tick or
/// Keep tracing on is not taken for a setting nobody registered.
pub(crate) fn tidy_settings(
    config: &Arc<Config>,
    tracer: &Tracer,
    version: &str,
) -> Result<(), StartupError> {
    tracer.attach_config(Arc::clone(config));
    // Python let an error here end the start (it raised inside the app's construction).
    config.purge_unused(version).map_err(|error| {
        StartupError::new("The settings could not be tidied.", error.to_string())
    })
}

/// `trace_model.start()` (S186): with Keep tracing on, tracing and its rows come back.
pub(crate) fn restore_trace(tracer: &Tracer) {
    tracer.restore_at_start();
}

/// `hidhide_setup.apply_on_start()`: HidHide settings are for the whole PC, so not for an
/// off-screen run. A failure is logged and the start goes on.
pub(crate) fn apply_hidhide_on_start(config: &Config, driver: &dyn HidHide, off_screen: bool) {
    if off_screen {
        info!(target: "system", "HidHide start skipped (off-screen)");
        return;
    }
    let env = HidHideLog::plain();
    if let Err(failed) = Setup::new(config, driver, &env).apply_on_start() {
        error!(target: "system", "HidHide start: {failed}");
    }
}

#[cfg(test)]
mod tests;
