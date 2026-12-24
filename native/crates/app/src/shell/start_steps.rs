// SPDX-License-Identifier: GPL-3.0-only

//! The start-up steps the app takes around the owners (HYBRID-AUDIT
//! G2-G6; spec 01 S7-S11, S26, S85, S126, S186, S194). Each step
//! is one owner call, in this order:
//!
//! * [`register_settings`], then [`tidy_settings`]: every setting registered and the data
//!   folders made; the trace's own settings attached before `purge_unused` (or the saved selections
//!   go), then `purge_unused`.
//! * [`restore_trace`]: Keep tracing on turns tracing back on (S186), once the logs are open;
//!   then, while Response Times' Startup checkbox is selected (S230), the settings step and the one figure
//!   from the process start to here. The later start steps (`startup.*`) are written one line
//!   each by [`StartStep`], only while tracing is on and Startup is selected.
//! * [`convert_gate`]: before the command line, the files in the old layout (16 S277, 01 S263): with
//!   any, the Update your files window opens first (or waits, for a start in the tray, S264) and
//!   the command line, the update check and the once-only messages are its continuation (S268).
//! * [`apply_hidhide_on_start`]: the saved HidHide setup, unless off-screen.
//! * [`process_cmd_args`], [`announce_start_notices`]: after `Main.qml` loads, the command line
//!   (`--profile`, `--enable`; S7-S10, S85) then the notices of the settings owner and the
//!   folders owner (S11, S26, S126). The update check (S11) is the program's own call of the
//!   Update model's `startup`. A command line `argparse` would refuse ends the start with its
//!   usage text and exit code 2 ([`read_command_line`]); a failed call of the command line ends it
//!   with the "could not start" box (the error ends the start).
//! * [`start_show`], [`show_main_window`]: `Main.qml` makes the main window hidden and places it;
//!   once the command line ran and the tray is made, before the event loop runs, the window is
//!   shown once: as it was placed, minimized, or not at all (to the tray) with
//!   `--start-minimized` (01 S79, S194).

use std::io::Write;
use std::path::{Component, Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, SystemTime};

use ::log::{error, info, warn};
use gremlin_core::clock::Clock;
use gremlin_core::config::{Config, Notice as ConfigNotice, Value};
use gremlin_core::data_folder::DataFolders;
use gremlin_core::error::OLD_LAYOUT_SENTENCE;
use gremlin_core::notices::{Notice, NoticeHub, Origin};
use gremlin_core::trace::Tracer;
use gremlin_core::trace_response::{self, Part};
use gremlin_drivers::hidhide::HidHide;
use gremlin_drivers::hidhide_setup::Setup;

use super::{ShellOs, StartupError};
use crate::runtime::device_env::HidHideLog;

/// What the program was started with (the `argparse` rules over `--profile`, `--enable` and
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

/// The long options the parser knows (`--test-api` is the program's own; `--help` is
/// argparse's own).
const OPTIONS: [&str; 5] = [
    "--profile",
    "--enable",
    "--start-minimized",
    "--test-api",
    "--help",
];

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

/// What `argparse` refused: its message (the text after `error: `).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct UsageError(pub String);

/// `-5` and `-.5` are values for argparse, not options (no option looks like a number).
fn negative_number(arg: &str) -> bool {
    let Some(rest) = arg.strip_prefix('-') else {
        return false;
    };
    let (whole, fraction) = rest
        .split_once('.')
        .map_or((rest, None), |(w, f)| (w, Some(f)));
    let digits = |t: &str| !t.is_empty() && t.bytes().all(|b| b.is_ascii_digit());
    match fraction {
        None => digits(whole),
        Some(f) => (whole.is_empty() || digits(whole)) && digits(f),
    }
}

/// Whether argparse reads `arg` as an option (it cannot be an option's value).
fn option_like(arg: &str) -> bool {
    if !arg.starts_with('-') || arg.len() == 1 {
        return false;
    }
    let name = arg.split('=').next().unwrap_or(arg);
    if option_named(name).is_some() || matches!(name, "-h" | "--help" | "--") {
        return true;
    }
    !negative_number(arg) && !arg.contains(' ')
}

impl StartArgs {
    /// `parse_known_args`: `argv` is the whole command line, the program first. What
    /// argparse refuses is an error: `--profile` with no value (or an option where the value
    /// should be), and a value given to a switch (`--enable=1`).
    #[cfg(test)]
    pub(crate) fn parse(argv: &[String]) -> Result<Self, UsageError> {
        Self::scan(argv).map(|(args, _)| args)
    }

    /// [`Self::parse`] and whether `-h` / `--help` was met (argparse prints its help and exits
    /// at that argument, so an argument refused before it is an error first).
    fn scan(argv: &[String]) -> Result<(Self, bool), UsageError> {
        let mut args = Self::default();
        let mut rest = argv.iter().skip(1).peekable();
        while let Some(arg) = rest.next() {
            if arg == "--" {
                break;
            }
            if arg == "-h" {
                return Ok((args, true));
            }
            if !arg.starts_with("--") {
                continue;
            }
            let (name, value) = match arg.split_once('=') {
                Some((name, value)) => (name, Some(value.to_owned())),
                None => (arg.as_str(), None),
            };
            match option_named(name) {
                Some("--profile") => {
                    let given = match value {
                        Some(value) => value,
                        None => match rest.next_if(|next| !option_like(next)) {
                            Some(next) => next.clone(),
                            None => {
                                return Err(UsageError(
                                    "argument --profile: expected one argument".to_owned(),
                                ))
                            }
                        },
                    };
                    args.profile = Some(given);
                }
                Some(switch @ ("--enable" | "--start-minimized" | "--test-api" | "--help")) => {
                    if let Some(value) = value {
                        return Err(UsageError(format!(
                            "argument {switch}: ignored explicit argument '{value}'"
                        )));
                    }
                    match switch {
                        "--enable" => args.enable = true,
                        "--start-minimized" => args.start_minimized = true,
                        "--help" => return Ok((args, true)),
                        _ => {}
                    }
                }
                _ => {}
            }
        }
        Ok((args, false))
    }
}

/// argparse's usage text for the program called `prog`, wrapped as it wraps at 80 columns
/// (width 78): the lines of `usage: PROG [-h] [--profile PROFILE] ...`, ending in a newline.
pub(crate) fn usage_text(prog: &str) -> String {
    const WIDTH: usize = 78;
    const PREFIX: &str = "usage: ";
    let parts = [
        prog,
        "[-h]",
        "[--profile PROFILE]",
        "[--enable]",
        "[--start-minimized]",
        "[--test-api]",
    ];
    let one_line = parts.join(" ");
    if PREFIX.len() + one_line.len() <= WIDTH {
        return format!("{PREFIX}{one_line}\n");
    }
    // argparse's `get_lines`: continuation lines are indented under the first option.
    let indent = " ".repeat(PREFIX.len() + prog.len() + 1);
    let mut lines: Vec<String> = Vec::new();
    let mut line: Vec<&str> = Vec::new();
    let mut line_len = PREFIX.len() - 1;
    for part in parts {
        if line_len + 1 + part.len() > WIDTH && !line.is_empty() {
            lines.push(format!("{indent}{}", line.join(" ")));
            line.clear();
            line_len = indent.len() - 1;
        }
        line.push(part);
        line_len += part.len() + 1;
    }
    if !line.is_empty() {
        lines.push(format!("{indent}{}", line.join(" ")));
    }
    let first = lines[0].trim_start_matches(' ').to_owned();
    lines[0] = first;
    format!("{PREFIX}{}\n", lines.join("\n"))
}

/// argparse's `format_help()` for the program called `prog` (the text `-h` prints), wrapped at
/// 78 columns: the usage, a blank line, then the options with their help in one column.
pub(crate) fn help_text(prog: &str) -> String {
    format!(
        "{}\noptions:\n  -h, --help         show this help message and exit\n  \
         --profile PROFILE  Path to the profile to load on startup\n  \
         --enable           Enable Gremlin-Platforms upon launch\n  \
         --start-minimized  Start Gremlin-Platforms minimized\n  \
         --test-api         Test mode: fake drivers and clock, test.* control calls\n",
        usage_text(prog)
    )
}

/// The program's name as argparse shows it (`os.path.basename(sys.argv[0])`); the exe's own
/// name when the command line has none.
fn program_name(argv: &[String]) -> String {
    argv.first()
        .and_then(|arg| Path::new(arg).file_name())
        .map_or_else(
            || "gremlin_platforms.exe".to_owned(),
            |name| name.to_string_lossy().into_owned(),
        )
}

/// `ArgumentParser.parse_known_args` at the top of the app's start: a
/// command line argparse refuses prints the usage and `PROG: error: MESSAGE` to `err` and ends
/// the process with exit code 2 (a `SystemExit`, which `main` does not catch), before Qt or the
/// window exists. `-h` / `--help` prints the help to `out` and ends the process with exit code
/// 0 (argparse's help action). Returns `None` after asking `os` to exit (in the program that
/// call does not return).
pub(crate) fn read_command_line(
    argv: &[String],
    os: &dyn ShellOs,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> Option<StartArgs> {
    match StartArgs::scan(argv) {
        Ok((_, true)) => {
            let _ = out.write_all(help_text(&program_name(argv)).as_bytes());
            let _ = out.flush();
            os.exit_process(0);
            None
        }
        Ok((args, false)) => Some(args),
        Err(UsageError(message)) => {
            let prog = program_name(argv);
            let _ = writeln!(err, "{}{prog}: error: {message}", usage_text(&prog));
            let _ = err.flush();
            os.exit_process(2);
            None
        }
    }
}

/// `os.path.normpath`: `.` and `..` folded away, one separator.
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
                let last_is_name =
                    matches!(out.components().next_back(), Some(Component::Normal(_)));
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

/// The main window's `Backend`, as the command line uses it.
pub(crate) trait StartWindow {
    /// `loadProfile(path)`.
    fn load_profile(&mut self, path: &str) -> Result<(), CallFailed>;
    /// `openLastProfile(path)`.
    fn open_last_profile(&mut self, path: &str) -> Result<(), CallFailed>;
    /// `activate_gremlin(activate)`.
    fn activate_gremlin(&mut self, activate: bool) -> Result<(), CallFailed>;
}

/// A Backend call of the command line that failed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct CallFailed {
    /// The call's name.
    pub call: String,
    /// What happened, in the program's words (`MainError::what`).
    pub what: String,
    /// The error's text.
    pub message: String,
}

impl From<CallFailed> for StartupError {
    /// What `main` shows for a call that failed: the message alone (user 2026-12-21, 23 a).
    /// The kind of error goes to the details, which also go to the log.
    fn from(failed: CallFailed) -> Self {
        Self::new(
            failed.message.clone(),
            format!(
                "Start: {} failed ({}): {}",
                failed.call,
                kind_words(&failed.what),
                failed.message
            ),
        )
    }
}

/// A kind of error as the details of "could not start" say it (user 2026-12-21, 20 a #2); the
/// other kinds (a call's error code such as `not_ready`) keep their words.
fn kind_words(what: &str) -> &str {
    match what {
        "not XML" => "unreadable file",
        "profile data" => "profile",
        "internal" => "program error",
        other => other,
    }
}

/// The profile last used, as the settings hold it ("" for none). In test mode (13 S137) one
/// outside the test home counts as none: a copied configuration never opens the user's own
/// profile (said once in `system.log`).
pub(crate) fn last_profile(config: &Config, folders: Option<&DataFolders>) -> String {
    let last = match config.value("global", "internal", "last-profile") {
        Ok(Value::Text(text) | Value::Path(text)) => text,
        _ => String::new(),
    };
    match folders {
        Some(folders) if !last.is_empty() => {
            folders.keep_inside(vec![last]).pop().unwrap_or_default()
        }
        _ => last,
    }
}

/// `process_cmd_args` (S7-S10, S85): `--profile` (a path relative to where the program was
/// launched) opens that profile; a path that is not a file says "Profile not found." and the last
/// profile opens instead; with no `--profile` the last profile opens. Then `--enable` starts Run.
/// The window is not shown or minimized here: `--start-minimized` is the show step's
/// ([`start_show`], S194). A call that fails ends the steps and the start (`Err`), as an exception
/// does.
pub(crate) fn process_cmd_args(
    args: &StartArgs,
    launch_dir: &Path,
    config: &Config,
    folders: Option<&DataFolders>,
    notices: &dyn NoticeHub,
    window: &mut dyn StartWindow,
) -> Result<(), StartupError> {
    process_cmd_args_on(
        gremlin_core::trace::global(),
        args,
        launch_dir,
        config,
        folders,
        notices,
        window,
    )
}

/// [`process_cmd_args`] with the tracer that gets the `startup.profile` and `startup.run` steps
/// (01 S230).
pub(crate) fn process_cmd_args_on(
    tracer: &Tracer,
    args: &StartArgs,
    launch_dir: &Path,
    config: &Config,
    folders: Option<&DataFolders>,
    notices: &dyn NoticeHub,
    window: &mut dyn StartWindow,
) -> Result<(), StartupError> {
    process_cmd_args_after(
        tracer,
        args,
        launch_dir,
        config,
        folders,
        notices,
        window,
        Closed::Clear,
    )
}

/// [`process_cmd_args_on`] after the update gate (16 S282; 01 S266): with [`Closed::NotNow`] the
/// last profile is not opened (a new empty profile stays, the last-profile setting is not
/// touched, and no Forget It question follows, because the profile did not fail).
#[allow(clippy::too_many_arguments)]
pub(crate) fn process_cmd_args_after(
    tracer: &Tracer,
    args: &StartArgs,
    launch_dir: &Path,
    config: &Config,
    folders: Option<&DataFolders>,
    notices: &dyn NoticeHub,
    window: &mut dyn StartWindow,
    closed: Closed,
) -> Result<(), StartupError> {
    let last = || last_profile(config, folders);
    let mut profile: Option<String> = None;
    if let Some(given) = &args.profile {
        let path = normpath(&launch_dir.join(given));
        if path.is_file() {
            profile = Some(path.display().to_string());
        } else {
            let path = path.display().to_string();
            warn!(target: "system", "--profile not found: {path}");
            // No last profile: the new one stays open (04 Q16).
            let instead = if last().is_empty() {
                "A new profile is open."
            } else {
                "The program opened the last profile you used instead."
            };
            notices.send(
                Notice::ShowError {
                    message: "That profile wasn't found. Check the path and try again.".to_owned(),
                    details: format!("{path}\n\n{instead}"),
                },
                Origin::Rust,
            );
        }
    }
    match profile {
        Some(path) => {
            match startup_step(tracer, "startup.profile", || window.load_profile(&path)) {
                // A file in the old layout never opens the update window: the program starts
                // with a new empty profile and says it once in the log (16 S305, 01 S267).
                Err(failed) if failed.message.contains(OLD_LAYOUT_SENTENCE) => {
                    warn!(target: "system", "--profile {path}: {OLD_LAYOUT_SENTENCE}");
                }
                other => other?,
            }
        }
        None if closed == Closed::NotNow => {
            info!(target: "system", "Start: Not Now in the update window; a new empty profile");
        }
        None => {
            let last = last();
            if !last.is_empty() {
                startup_step(tracer, "startup.profile", || {
                    window.open_last_profile(&last)
                })?;
            }
        }
    }
    if args.enable {
        startup_step(tracer, "startup.run", || window.activate_gremlin(true))?;
    }
    Ok(())
}

/// How the update window ended, for the start (16 S280-S282; 01 S263-S266).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Closed {
    /// No file is in the old layout: nothing was shown.
    Clear,
    /// A conversion ran (or the window was closed after it): the start goes on as usual.
    Done,
    /// **Not Now**, or the window closed before a conversion: nothing changed, the last profile is
    /// not opened and stays the last profile (01 S266).
    NotNow,
}

/// What runs when the update window closes: the rest of the start.
pub(crate) type Then = Box<dyn FnOnce(Closed) -> Result<(), StartupError> + Send>;

/// The converter as the start sees it (16 S277, S281).
pub(crate) trait StartConvert {
    /// Looks through the folders for files in the old layout (the scan), the last profile too.
    fn files_to_update(&mut self) -> bool;
    /// Opens the Update your files window; `then` runs when it closes.
    fn open_window(&mut self, then: Box<dyn FnOnce(Closed) + Send>);
    /// The start in the tray or minimized: the tray tip says the files need updating, and the
    /// window opens when the main window is opened; `then` runs when it closes (01 S264).
    fn wait_for_main_window(&mut self, then: Box<dyn FnOnce(Closed) + Send>);
}

/// The start's gate (16 S277, S281; 01 S263, S264): with no file in the old layout `then` runs at
/// once (`Closed::Clear`) and its result is the start's. Otherwise the window opens (a start with
/// `--start-minimized` waits for the main window instead) and `then` runs when it closes; a late
/// failure of `then` goes to `late_error` (the start can't end any more).
pub(crate) fn convert_gate(
    args: &StartArgs,
    convert: &mut dyn StartConvert,
    then: Then,
    late_error: impl Fn(StartupError) + Send + 'static,
) -> Result<(), StartupError> {
    if !convert.files_to_update() {
        return then(Closed::Clear);
    }
    let held: Box<dyn FnOnce(Closed) + Send> = Box::new(move |closed| {
        if let Err(error) = then(closed) {
            late_error(error);
        }
    });
    if args.start_minimized {
        convert.wait_for_main_window(held);
    } else {
        convert.open_window(held);
    }
    Ok(())
}

/// How the start shows the main window (01 S79, S194). `Main.qml` makes it hidden and places it
/// (`_windowPlacement.restore`: normal or maximized, as saved).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum StartShow {
    /// Shown in the state it was placed in.
    Placed,
    /// `--start-minimized`: shown minimized; restored, it comes back as it was placed.
    Minimized,
    /// `--start-minimized` with Minimize to tray on and the tray icon there: never shown, the tray
    /// takes it.
    Tray,
}

/// The one choice of [`StartShow`]: `minimize_to_tray` is the Minimize to tray option,
/// `tray_icon` whether the tray icon is there.
pub(crate) fn start_show(args: &StartArgs, minimize_to_tray: bool, tray_icon: bool) -> StartShow {
    if !args.start_minimized {
        StartShow::Placed
    } else if minimize_to_tray && tray_icon {
        StartShow::Tray
    } else {
        StartShow::Minimized
    }
}

/// Whether Minimize to tray is on (`global/general/minimize-to-tray`; off when not registered).
pub(crate) fn minimize_to_tray(config: &Config) -> bool {
    matches!(
        config.value("global", "general", "minimize-to-tray"),
        Ok(Value::Bool(true))
    )
}

/// The main window as the start shows it; it is hidden and placed until then.
pub(crate) trait MainWindowShow {
    /// Shows it in the state it was placed in (normal or maximized).
    fn show_placed(&mut self);
    /// Shows it minimized; restored, it comes back as it was placed.
    fn show_minimized(&mut self);
}

/// The start's one show of the main window (01 S79, S194), after the command line ran and the
/// tray is made, before the event loop runs: nothing else shows it at the start, and with
/// `--start-minimized` it is never shown un-minimized.
pub(crate) fn show_main_window(how: StartShow, window: &mut dyn MainWindowShow) {
    match how {
        StartShow::Placed => window.show_placed(),
        StartShow::Minimized => window.show_minimized(),
        StartShow::Tray => {
            info!(target: "system", "Start: the main window starts in the tray");
        }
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
/// up. From here a failed settings write is told the moment it happens (the
/// `_tell_write_failure` emitted the notice itself), through the same hub; the sink is set
/// first, so a failure between the two steps is not lost.
pub(crate) fn announce_start_notices(
    config: &Config,
    folders: &DataFolders,
    notices: &Arc<dyn NoticeHub>,
) {
    let hub = Arc::clone(notices);
    config.use_on_notice(Some(Arc::new(move |notice| show(hub.as_ref(), notice))));
    for notice in config.take_notices() {
        show(notices.as_ref(), notice);
    }
    if let Some(notice) = folders.announce_folder_fallbacks() {
        show(notices.as_ref(), notice);
    }
}

/// `register_config_options` and the data folders (S25, S26). The settings are registered
/// first because the folders read their own settings.
pub(crate) fn register_settings(
    config: &Arc<Config>,
    folders: &DataFolders,
) -> Result<(), StartupError> {
    gremlin_core::settings_registry::register_all(config, folders).map_err(|error| {
        StartupError::new(
            "The program couldn't set up its settings.",
            error.to_string(),
        )
    })?;
    folders.ensure_data_folders();
    Ok(())
}

/// The trace's own settings, then `purge_unused`: attached before the purge, so a saved selection or
/// Keep tracing on is not taken for a setting nobody registered.
pub(crate) fn tidy_settings(
    config: &Arc<Config>,
    tracer: &Tracer,
    version: &str,
) -> Result<(), StartupError> {
    tracer.attach_config(Arc::clone(config));
    // An error here ends the start (it is raised inside the app's construction).
    config.purge_unused(version).map_err(|error| {
        StartupError::new(
            "The program couldn't tidy up its settings.",
            error.to_string(),
        )
    })?;
    update_action_priorities(config);
    Ok(())
}

/// The Add Action menu's list after a start (`update_action_priorities`, 05 S7): every action
/// type the program has is on it (a new one shown, at the end), and a name no action type has
/// any more is gone; the order and choice of the rest are kept. A stored list that is not a
/// list is left alone.
pub(crate) fn update_action_priorities(config: &Config) {
    let key = ("action", "general", "action-priorities");
    let stored = match config.value(key.0, key.1, key.2) {
        Ok(Value::Json(serde_json::Value::Array(rows))) => rows,
        Ok(_) | Err(_) => return,
    };
    // The option stores the SHOWN names ("Map to vJoy"), not the tags the registry's
    // `offered_order()` lists: `default_order()` (FORMS-A, the Add Action Menu's one owner) is
    // that order as the names, so a saved list is not reset (05 S7, R-10).
    let names: Vec<String> = gremlin_ui::options_window::default_order()
        .into_iter()
        .map(|(name, _)| name)
        .collect();
    let name_of = |row: &serde_json::Value| -> Option<String> {
        row.as_array()?.first()?.as_str().map(str::to_owned)
    };
    let mut rows: Vec<serde_json::Value> = stored
        .iter()
        .filter(|row| name_of(row).is_some_and(|n| names.contains(&n)))
        .cloned()
        .collect();
    for name in &names {
        if !stored
            .iter()
            .any(|row| name_of(row).as_deref() == Some(name))
        {
            rows.push(serde_json::json!([name, true]));
        }
    }
    // The program's own fill, not the user's change: History does not record it (08 S16).
    if let Err(error) = config.set_initial(
        key.0,
        key.1,
        key.2,
        Value::Json(serde_json::Value::Array(rows)),
    ) {
        error!(target: "system", "The Add Action list could not be saved: {error}");
    }
}

/// `trace_model.start()` (S186): with Keep tracing on, tracing and its rows come back. Then, only
/// while Startup is selected (01 S230, setting 1 a): the step of the settings read (`settings_took`,
/// measured before the logs were open) and the one figure from the process start to now.
pub(crate) fn restore_trace(tracer: &Tracer, process_start: SystemTime, settings_took: Duration) {
    tracer.restore_at_start();
    if startup_on(tracer) {
        write_start_step(tracer, "startup.settings", settings_took);
    }
    trace_response::startup_figure(tracer, process_start);
}

/// Whether the start steps are kept: tracing is on and Response Times' Startup is selected.
fn startup_on(tracer: &Tracer) -> bool {
    tracer.enabled() && tracer.response_ticked().contains(&Part::Startup)
}

/// One start step's RESPONSE line, `<what>: <n> ms`, written whatever its length (the start's
/// steps are all wanted, not only the slow ones).
fn write_start_step(tracer: &Tracer, id: &'static str, took: Duration) {
    let what = trace_response::step_of(id).map_or(id, |step| step.what);
    tracer.response_group(
        Some(Part::Startup),
        &[format!("{what}: {} ms", took.as_millis())],
        false,
    );
}

/// A start step in progress (01 S230). [`Self::begin`] reads the clock only while the steps are
/// kept (one check otherwise); [`Self::end`] writes the step's line.
pub(crate) struct StartStep {
    began: Option<(Arc<dyn Clock>, Duration)>,
}

impl StartStep {
    pub(crate) fn begin(tracer: &Tracer) -> Self {
        Self {
            began: startup_on(tracer).then(|| {
                let clock = tracer.clock();
                let at = clock.monotonic();
                (clock, at)
            }),
        }
    }

    /// Writes the step `id` (in `trace_response::STEPS`) with the time since [`Self::begin`].
    pub(crate) fn end(self, tracer: &Tracer, id: &'static str) {
        if let Some((clock, began)) = self.began {
            write_start_step(tracer, id, clock.monotonic().saturating_sub(began));
        }
    }
}

/// Runs `f` as the start step `id`.
pub(crate) fn startup_step<R>(tracer: &Tracer, id: &'static str, f: impl FnOnce() -> R) -> R {
    let step = StartStep::begin(tracer);
    let result = f();
    step.end(tracer, id);
    result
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
mod convert_tests;
#[cfg(test)]
mod show_tests;
#[cfg(test)]
mod tests;
