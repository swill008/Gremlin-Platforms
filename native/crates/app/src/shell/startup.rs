// SPDX-License-Identifier: GPL-3.0-only

//! Start: the display-scaling pre-read, off-screen detection, the order of `main()` and the
//! start-failure path (01 S1-S3, S14-S16, S21, S22).

use std::ffi::OsStr;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use std::time::SystemTime;

use ::log::Level;
use gremlin_core::clock::{Clock, SystemClock};
use gremlin_core::py_repr;
use gremlin_core::pytext;

use super::dialogs::{start_failure_message, tell_could_not_start};
use super::start_steps::StartStep;
use super::{quit, Program, ShellOs, StartupError, FAILED_START_THREADS_LIMIT};

/// The user folder below `%USERPROFILE%` (the settings file lives here even when the data
/// folder is moved, 01 S24).
pub(crate) const USER_DATA_FOLDER: &str = "Gremlin Platforms";
/// The environment variable Qt reads for its display scaling.
pub(crate) const HIGHDPI_VARIABLE: &str = "QT_ENABLE_HIGHDPI_SCALING";

/// What Qt is told about the program.
#[derive(Debug, Clone, Copy)]
pub(crate) struct AppIdentity {
    pub app_user_model_id: &'static str,
    pub organization: &'static str,
    pub domain: &'static str,
    pub name: &'static str,
    pub font_family: &'static str,
}

/// The names the program gives Qt.
pub(crate) const IDENTITY: AppIdentity = AppIdentity {
    app_user_model_id: "joystick.gremlin",
    organization: "H2IK",
    domain: "https://whitemagic.github.io/JoystickGremlin/",
    name: "Gremlin-Platforms R2",
    font_family: "Segoe UI",
};

impl AppIdentity {
    /// `Gremlin-Platforms R2 <version>`: Windows adds " - <display name>" to a window title
    /// that doesn't end with it, and the main title ends with the version (01 S57).
    pub(crate) fn display_name(&self, version: &str) -> String {
        format!("{} {version}", self.name)
    }
}

/// Reads "Ignore Windows display scaling" from the program's
/// own settings file before Qt starts (01 S1). A missing or damaged file means
/// Windows scaling stays on (01 S2).
pub(crate) fn windows_scaling_disabled(user_profile: Option<&OsStr>) -> bool {
    let Some(root) = user_profile.filter(|r| !r.is_empty()) else {
        return false;
    };
    let path = Path::new(root)
        .join(USER_DATA_FOLDER)
        .join("configuration.json");
    scaling_disabled_in(&path)
}

fn scaling_disabled_in(path: &Path) -> bool {
    let Ok(bytes) = std::fs::read(path) else {
        return false;
    };
    let Ok(data) = serde_json::from_slice::<serde_json::Value>(&bytes) else {
        return false;
    };
    let Some(raw) = data
        .get("ui")
        .and_then(|v| v.get("general"))
        .and_then(|v| v.get("disable-windows-scaling"))
        .and_then(|v| v.get("value"))
    else {
        return false;
    };
    let text = pytext::lower(pytext::strip(&py_repr::value_str(raw)));
    matches!(text.as_str(), "1" | "true" | "yes")
}

/// The value after `-platform` or `--platform` (Qt reads both).
pub(crate) fn platform_argument(argv: &[String]) -> Option<&str> {
    argv.windows(2)
        .find(|pair| pair[0] == "-platform" || pair[0] == "--platform")
        .map(|pair| pair[1].as_str())
}

/// Tells whether the program runs off-screen (01 S21, S22): once Qt runs, the platform it started on
/// decides (`qt_platform`); before that the `-platform` argument, then `QT_QPA_PLATFORM`.
/// Either can be a fallback list ("offscreen;minimal"), where Qt starts on the first entry;
/// options after ':' don't count.
pub(crate) fn running_offscreen(
    argv: &[String],
    env_platform: Option<&str>,
    qt_platform: Option<&str>,
) -> bool {
    if let Some(name) = qt_platform {
        return name == "offscreen";
    }
    let platform = platform_argument(argv).or(env_platform).unwrap_or("");
    let first = platform.split(';').next().unwrap_or("");
    let name = first.split(':').next().unwrap_or("");
    pytext::lower(pytext::strip(name)) == "offscreen"
}

/// What starts the program again after a quit (S22).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct RestartCommand {
    pub program: PathBuf,
    pub args: Vec<String>,
    /// The folder the new copy starts in (the install folder).
    pub working_dir: PathBuf,
    /// `QT_ENABLE_HIGHDPI_SCALING` for the new copy: what it was at launch, so the copy
    /// reads the setting afresh; None removes it (01 S3).
    pub highdpi_scaling: Option<String>,
    /// The Qt switches this start set for itself (`--qt-env`, 13 S135), kept out of the new
    /// copy's environment: they are for one start only.
    pub env_remove: Vec<String>,
}

/// The restart command for the packaged program, with the scaling variable put
/// back: the running program again with the same arguments, except the start flags that are
/// never remembered (the QML debug server, Qt switches, who asked: 01 S220, 13 S135), and with
/// what a `program.restart {qt_env}` or `qml.debug.start` kept for this next start
/// (`start_flags::take_next_start`, read once here).
pub(crate) fn restart_command(
    argv: &[String],
    executable: &Path,
    launch_highdpi: Option<&str>,
) -> RestartCommand {
    let next = crate::start_flags::take_next_start().unwrap_or_default();
    RestartCommand {
        program: executable.to_owned(),
        args: crate::start_flags::next_start_args(argv, &next),
        env_remove: crate::start_flags::StartFlags::read(argv.get(1..).unwrap_or_default(), true)
            .qt_variables()
            .map(|(name, _)| name.to_owned())
            .collect(),
        working_dir: executable.parent().map(Path::to_owned).unwrap_or_default(),
        highdpi_scaling: launch_highdpi.map(str::to_owned),
    }
}

/// The line `Restarting: {program} {args}` (the args shown as a list).
pub(crate) fn restart_message(command: &RestartCommand) -> String {
    let args: Vec<String> = command.args.iter().map(|a| py_repr::str_repr(a)).collect();
    format!(
        "Restarting: {} [{}]",
        command.program.display(),
        args.join(", ")
    )
}

/// Starts the command detached: no console, its own process group, so it outlives this
/// program.
pub(crate) fn spawn_detached(command: &RestartCommand) -> std::io::Result<()> {
    use std::os::windows::process::CommandExt;
    const DETACHED_PROCESS: u32 = 0x0000_0008;
    const CREATE_NEW_PROCESS_GROUP: u32 = 0x0000_0200;
    if gremlin_core::real_mode::refused() {
        return Err(std::io::Error::other(gremlin_core::real_mode::REFUSED_TEXT));
    }
    let mut process = std::process::Command::new(&command.program);
    process
        .args(&command.args)
        .current_dir(&command.working_dir)
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .creation_flags(DETACHED_PROCESS | CREATE_NEW_PROCESS_GROUP);
    match &command.highdpi_scaling {
        Some(value) => process.env(HIGHDPI_VARIABLE, value),
        None => process.env_remove(HIGHDPI_VARIABLE),
    };
    for name in &command.env_remove {
        process.env_remove(name);
    }
    process.spawn().map(|_| ())
}

/// A step that may fail and is logged as `Could not start <what>`, then the start goes on.
fn log_failure<P: Program>(program: &mut P, what: &str, result: Result<(), String>) {
    if let Err(error) = result {
        program.log(Level::Error, &format!("Could not start {what}: {error}"));
    }
}

/// A start failure: logged, shown in a box, and the process ends (01 S14). `clean_up`: the
/// failure came after threads started, so the writes are flushed and the threads asked to
/// stop first (no thread may keep the process alive).
fn fail_start<P: Program>(program: &mut P, error: &StartupError, clean_up: bool) {
    program.log(
        Level::Error,
        &start_failure_message(&error.summary, &error.details),
    );
    let off_screen = program.off_screen();
    let logs = program.logs_folder();
    tell_could_not_start(&*program, off_screen, &error.summary, &error.details, &logs);
    if clean_up {
        program.flush_deferred_writes();
        program.threads_shutdown(FAILED_START_THREADS_LIMIT);
    }
    program.shutdown_logging();
    ShellOs::end_at_once(&*program, 1);
}

/// The wall-clock time the program's start began, the start of the one figure
/// `startup.before_logs` (01 S230): the process creation time Windows recorded (so the loader's
/// time before `main` counts), or the first call (`program::run` makes it before anything else)
/// when the creation time can't be read.
pub(crate) fn process_entered() -> SystemTime {
    static ENTERED: OnceLock<SystemTime> = OnceLock::new();
    *ENTERED.get_or_init(|| start_of(gremlin_os_win::memory::process_created(), SystemClock.now()))
}

/// The start to count from: the process creation time when it is known and not in the future,
/// else `now`.
pub(crate) fn start_of(created: Option<SystemTime>, now: SystemTime) -> SystemTime {
    match created {
        Some(c) if c <= now => c,
        _ => now,
    }
}

/// The program's `main()`: the start, the event loop and the quit. The exit code (0, or 1 after a
/// start failure); the real program never returns from it, it ends the process.
pub(crate) fn run<P: Program>(program: &mut P) -> i32 {
    // Response Times (01 S205): from here to the main window's first painted frame
    // (Main.qml ends it), and the stages of the start below as steps of their own.
    gremlin_core::trace_response::mark_named("start.first_frame");
    if let Some(error) = program.early_failure() {
        fail_start(program, &error, false);
        return 1;
    }
    program.no_hooks_off_screen();
    let (lock, start) =
        gremlin_core::trace_response::timed("start.second_copy", || program.check_second_copy());
    if !start {
        return 0;
    }
    let installed = program.install_qt_log();
    log_failure(program, "qt.log", installed);
    let built = gremlin_core::trace_response::timed("start.build_app", || program.build_app());
    let mut app = match built {
        Ok(app) => app,
        Err(error) => {
            fail_start(program, &error, true);
            // The process ends at once without unlocking: the lock file stays and the next
            // start finds it stale (the lock is never unlocked on this path).
            std::mem::forget(lock);
            return 1;
        }
    };
    let services = StartStep::begin(gremlin_core::trace::global());
    gremlin_core::trace_response::timed("start.services", || {
        let started = program.start_osc_discovery();
        log_failure(program, "OSC discovery", started);
        let opened = program.open_osc_always();
        log_failure(program, "OSC listening", opened);
        let started = program.start_screen_saver_mode();
        log_failure(program, "Screen Saver Mode", started);
        let started = program.start_control_api();
        log_failure(program, "the control API", started);
    });
    services.end(gremlin_core::trace::global(), "startup.services");
    program.exec(&mut app);
    quit::about_to_quit(program, &mut app);
    quit::after_exec(program, &mut app, lock);
    0
}

#[cfg(test)]
mod start_tests {
    use super::start_of;
    use std::time::{Duration, SystemTime, UNIX_EPOCH};

    #[test]
    fn start_counts_from_creation_time_with_fallback() {
        // Fails today: `start_of` does not exist (the start was always the first call).
        let now = UNIX_EPOCH + Duration::from_secs(100);
        let created = UNIX_EPOCH + Duration::from_secs(98);
        assert_eq!(start_of(Some(created), now), created);
        assert_eq!(start_of(None, now), now);
        let future: SystemTime = now + Duration::from_secs(5);
        assert_eq!(start_of(Some(future), now), now);
    }
}
