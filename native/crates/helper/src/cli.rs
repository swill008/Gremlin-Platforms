// SPDX-License-Identifier: GPL-3.0-only

//! Arguments, the log file and the two modes' start-up.

use std::path::{Path, PathBuf};
use std::time::Duration;

use gremlin_core::wire::{PipeError, PipeErrorCode};
use log::LevelFilter;

use crate::jobs::{run_jobs, JobEnv};
use crate::protocol::PIPE_PREFIX;
use crate::runner::DeviceRunner;
use crate::serve::{serve, Link, POLL};

/// How long the pipe connect waits (`pipe_wire.connect`'s default).
pub const CONNECT_TIMEOUT: Duration = Duration::from_secs(5);

/// The mode the arguments ask for.
#[derive(Debug, PartialEq, Eq)]
pub enum Mode {
    Pipe {
        pipe: String,
        journal: PathBuf,
        key: PathBuf,
        parent: u32,
    },
    Jobs {
        jobs: PathBuf,
        results: PathBuf,
        parent: Option<u32>,
    },
}

const NAMES: [&str; 6] = ["pipe", "journal", "key", "parent", "jobs", "results"];

/// Exactly one mode: pipe (--pipe --journal --key --parent) or jobs (--jobs --results,
/// --parent optional). Anything else is an error (exit code 2).
pub fn parse_args(args: &[String]) -> Result<Mode, String> {
    let mut values: [Option<String>; 6] = Default::default();
    let mut iter = args.iter();
    while let Some(arg) = iter.next() {
        let Some(body) = arg.strip_prefix("--") else {
            return Err(format!("unrecognized argument {arg}"));
        };
        let (name, inline) = match body.split_once('=') {
            Some((n, v)) => (n, Some(v.to_owned())),
            None => (body, None),
        };
        // argparse accepts any unique prefix of an option name.
        let exact = NAMES.iter().position(|n| *n == name);
        let matches: Vec<usize> = NAMES
            .iter()
            .enumerate()
            .filter(|(_, n)| n.starts_with(name))
            .map(|(i, _)| i)
            .collect();
        let slot = match (exact, matches.as_slice()) {
            (Some(i), _) => i,
            (None, [one]) if !name.is_empty() => *one,
            _ => return Err(format!("unrecognized argument {arg}")),
        };
        let value = match inline {
            Some(v) => v,
            None => iter
                .next()
                .cloned()
                .ok_or_else(|| format!("argument --{}: expected one argument", NAMES[slot]))?,
        };
        values[slot] = Some(value);
    }
    let [pipe, journal, key, parent, jobs, results] = values;
    let parent = parent
        .map(|p| {
            gremlin_core::pyfloat::python_int(&p)
                .and_then(|n| u32::try_from(n).ok())
                .ok_or_else(|| format!("argument --parent: invalid int value: {p:?}"))
        })
        .transpose()?;
    let pipe_given = pipe.is_some() || journal.is_some() || key.is_some();
    let jobs_given = jobs.is_some() || results.is_some();
    if pipe_given && jobs_given {
        return Err("pipe mode and jobs mode can't be mixed".to_owned());
    }
    if jobs_given {
        return match (jobs, results) {
            (Some(jobs), Some(results)) => Ok(Mode::Jobs {
                jobs: jobs.into(),
                results: results.into(),
                parent,
            }),
            _ => Err("jobs mode needs --jobs and --results".to_owned()),
        };
    }
    if pipe_given {
        let need = |name: &str| format!("pipe mode needs --{name}");
        return Ok(Mode::Pipe {
            pipe: pipe.ok_or_else(|| need("pipe"))?,
            journal: journal.ok_or_else(|| need("journal"))?.into(),
            key: key.ok_or_else(|| need("key"))?.into(),
            parent: parent.ok_or_else(|| need("parent"))?,
        });
    }
    Err("give --pipe/--journal/--key/--parent or --jobs/--results".to_owned())
}

/// `<data folder>\logs\device_helper.log`; the journal is
/// `<data folder>\screen saver mode\devices.json`.
pub fn log_path(journal: &Path) -> PathBuf {
    let full = std::path::absolute(journal).unwrap_or_else(|_| journal.to_path_buf());
    let data = full
        .parent()
        .and_then(Path::parent)
        .unwrap_or_else(|| Path::new("."));
    data.join("logs").join("device_helper.log")
}

/// The jobs-mode log: in the data folder (`Gremlin Platforms` in the user profile) when it
/// exists, else in the temp folder.
pub fn jobs_log_path(data_dir: &Path, temp_dir: &Path) -> PathBuf {
    if data_dir.is_dir() {
        data_dir.join("logs").join("device_helper.log")
    } else {
        temp_dir.join("device_helper.log")
    }
}

/// The jobs-mode log of this user: the one place the helper writes it and the program finds
/// it (the Log Files window lists it as a log in use).
pub fn jobs_log() -> PathBuf {
    jobs_log_path(&crate::drivers::data_dir(), &std::env::temp_dir())
}

/// The program's settings file, where the log settings are read (Options › Logs, 01 S249):
/// `configuration.json` in the Gremlin folder of the user profile.
pub fn settings_path() -> PathBuf {
    crate::drivers::data_dir().join(gremlin_core::log_file::limits::SETTINGS_FILE)
}

/// Appends the process's log to `path` (the folder is made); false when it can't. The log
/// rotates while it is written at the size and number of older copies set on Options › Logs,
/// read from `settings` (the program's settings file) again whenever it changes; with no
/// settings file, the first values (1 MB, one older copy).
pub fn setup_log(path: &Path, settings: &Path) -> bool {
    use gremlin_core::log::{init, LineStyle, SystemLog};
    use gremlin_core::log_file::limits::from_settings_file;
    let made = path
        .parent()
        .is_none_or(|p| std::fs::create_dir_all(p).is_ok());
    made && SystemLog::new(Some(path), 200, LevelFilter::Info)
        .map(|log| {
            log.with_style(LineStyle::HelperPlain)
                .rotating(from_settings_file(settings.to_path_buf()))
        })
        .and_then(init)
        .is_ok()
}

/// The key (the file's bytes as written); the file is deleted whether or not it could be
/// read.
pub fn read_key(path: &Path) -> std::io::Result<Vec<u8>> {
    let key = std::fs::read(path);
    match std::fs::remove_file(path) {
        Ok(()) => {}
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
        Err(e) => log::warn!("Could not delete the key file: {e}"),
    }
    key
}

/// Connects (name, key, parent process id) as the helper client.
pub type ConnectFn = dyn Fn(&str, &[u8], u32) -> Result<Box<dyn Link>, PipeError>;

/// What pipe mode needs from the outside, so a test can replace each part.
pub struct PipeDeps<'a> {
    pub connect: &'a ConnectFn,
    pub runner: &'a dyn DeviceRunner,
    pub parent_alive: &'a dyn Fn() -> bool,
    pub poll: Duration,
}

/// The real connect: the pipe's server must be the parent process.
pub fn real_connect(name: &str, key: &[u8], parent: u32) -> Result<Box<dyn Link>, PipeError> {
    let address = if name.to_ascii_lowercase().starts_with(PIPE_PREFIX) {
        name.to_owned()
    } else {
        format!("{PIPE_PREFIX}{name}")
    };
    let conn =
        gremlin_os_win::pipe::connect(&address, key, "helper", CONNECT_TIMEOUT, Some(parent))?;
    Ok(Box::new(conn))
}

/// Pipe mode; returns the exit code (0 normal end, 2 no usable key, 3 no connection).
pub fn pipe_mode(pipe: &str, journal: &Path, key_path: &Path, parent: u32, deps: &PipeDeps) -> i32 {
    log::info!("Started for process {parent}");
    let key = match read_key(key_path) {
        Ok(key) => key,
        Err(error) => {
            log::error!("Could not read the key file: {error}");
            return 2;
        }
    };
    if key.is_empty() {
        log::error!("The key file was empty");
        return 2;
    }
    let link = match (deps.connect)(pipe, &key, parent) {
        Ok(link) => link,
        Err(error) if error.code == PipeErrorCode::VersionMismatch => {
            log::error!("{}", error.message);
            return 3;
        }
        Err(error) => {
            log::error!("Could not connect to Gremlin: {error}");
            return 3;
        }
    };
    let end = serve(
        link.as_ref(),
        journal,
        deps.runner,
        deps.parent_alive,
        deps.poll,
    );
    link.close();
    log::info!("Ended: {}", end.as_str());
    0
}

/// Both modes with the real parts; returns the exit code.
pub fn run(args: &[String], real: &RealParts) -> i32 {
    let mode = match parse_args(args) {
        Ok(mode) => mode,
        Err(error) => {
            real.usage_error(&error);
            return 2;
        }
    };
    match mode {
        Mode::Jobs {
            jobs,
            results,
            parent,
        } => {
            let log_file = jobs_log();
            setup_log(&log_file, &settings_path());
            log::info!("Jobs mode started (parent {parent:?})");
            let checks = crate::drivers::RealChecks {
                signer: &real.signer(),
            };
            let registry = crate::drivers::WindowsRegistry;
            let env = JobEnv {
                commands: &real.commands,
                checks: &checks,
                registry: &registry,
                // vJoy's installer log goes beside the helper's own log.
                log_dir: log_file.parent().map(Path::to_path_buf),
                data_dir: crate::drivers::data_dir(),
                program_files: std::env::var("ProgramFiles")
                    .unwrap_or_else(|_| r"C:\Program Files".into()),
                system_root: real.system_root(),
            };
            run_jobs(&jobs, &results, &env)
        }
        Mode::Pipe {
            pipe,
            journal,
            key,
            parent,
        } => {
            setup_log(&log_path(&journal), &settings_path());
            let watch = gremlin_os_win::process::ProcessWatch::open(parent);
            let alive = || watch.is_alive();
            let pnputil = crate::runner::Pnputil::new(&real.commands, real.system_root());
            let deps = PipeDeps {
                connect: &real_connect,
                runner: &pnputil,
                parent_alive: &alive,
                poll: POLL,
            };
            pipe_mode(&pipe, &journal, &key, parent, &deps)
        }
    }
}

/// The real command runner and the real text for a usage error.
#[derive(Default)]
pub struct RealParts {
    pub commands: crate::runner::RealCommands,
}

impl RealParts {
    fn system_root(&self) -> String {
        std::env::var("SystemRoot").unwrap_or_else(|_| r"C:\Windows".into())
    }

    fn signer(&self) -> crate::drivers::PowerShellSigner<'_> {
        crate::drivers::PowerShellSigner {
            commands: &self.commands,
        }
    }

    #[allow(
        clippy::print_stderr,
        reason = "a usage error has no window and no log yet"
    )]
    fn usage_error(&self, error: &str) {
        eprintln!("gremlin_device_helper: error: {error}");
    }
}

#[cfg(test)]
mod py_text_tests {
    use super::*;

    #[test]
    fn parent_is_read_as_python_int() {
        let args: Vec<String> = ["--pipe=p", "--journal=j", "--key=k", "--parent=\u{ff17}"]
            .iter()
            .map(|s| (*s).to_owned())
            .collect();
        assert!(matches!(
            parse_args(&args),
            Ok(Mode::Pipe { parent: 7, .. })
        ));
    }
}
