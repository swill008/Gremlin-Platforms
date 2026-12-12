// SPDX-License-Identifier: GPL-3.0-only

//! Every operating-system action the helper takes goes through the traits here: one
//! command run (bounded) and one pnputil call. The real ones run the command; the tests
//! use recording fakes and never run a command (the real runner panics in every test run).

use std::fs::File;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::time::Duration;

use gremlin_core::clock::{Clock, SystemClock};

pub const PNPUTIL_TIMEOUT: Duration = Duration::from_secs(30);

/// Why a command did not produce an exit code.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CommandError {
    /// It ran past its bound and was killed.
    Timeout,
    /// It could not start.
    Spawn(String),
}

/// What running one command gives: (exit code, stdout then stderr text).
pub type CommandResult = Result<(i64, String), CommandError>;

/// Runs one command, bounded.
pub trait CommandRunner {
    fn run(&self, command: &[String], timeout: Duration) -> CommandResult;
}

impl<T: CommandRunner + ?Sized> CommandRunner for &T {
    fn run(&self, command: &[String], timeout: Duration) -> CommandResult {
        (**self).run(command, timeout)
    }
}

/// One device action: "disable" or "enable" for one device id; "done" or "error: ...".
pub trait DeviceRunner {
    fn run(&self, op: &str, device_id: &str) -> String;
}

/// (code, text) as the driver jobs read a result: `(-1, why)` when the command could not
/// run (Python `driver_jobs.real_runner`).
pub fn code_and_text(result: CommandResult, timeout: Duration) -> (i64, String) {
    match result {
        Ok(done) => done,
        Err(CommandError::Timeout) => (
            -1,
            format!("no answer after {:.0} s", timeout.as_secs_f64()),
        ),
        Err(CommandError::Spawn(why)) => (-1, why),
    }
}

/// The real command runner: the child's output goes to two temporary files (no pipe to
/// fill up), the wait is polled on the clock and a child past its bound is killed.
pub struct RealCommands {
    clock: Box<dyn Clock>,
}

impl Default for RealCommands {
    fn default() -> Self {
        Self {
            clock: Box::new(SystemClock),
        }
    }
}

/// A command's output as Python reads it: `output.decode("oem", errors="replace")`, the
/// console's OEM code page.
pub(crate) fn output_text(bytes: &[u8]) -> String {
    gremlin_os_win::codepage::decode_oem(bytes)
}

const POLL: Duration = Duration::from_millis(25);
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

fn scratch_file(tag: &str) -> std::io::Result<(File, PathBuf)> {
    let nonce = gremlin_os_win::pipe::new_nonce().map_err(|e| std::io::Error::other(e.message))?;
    let path = std::env::temp_dir().join(format!(
        "gremlin-helper-{}-{}-{tag}.txt",
        std::process::id(),
        &nonce[..12]
    ));
    let file = File::create(&path)?;
    Ok((file, path))
}

/// True in the unit tests (`cfg(test)`) and in the `tests/` integration tests, which build
/// the library without `cfg(test)`. Cargo sets `CARGO_MANIFEST_DIR` in the environment of
/// every test binary it runs; the helper Gremlin starts has none (Python `_under_test`).
pub fn under_test() -> bool {
    cfg!(test) || std::env::var_os("CARGO_MANIFEST_DIR").is_some()
}

impl CommandRunner for RealCommands {
    fn run(&self, command: &[String], timeout: Duration) -> CommandResult {
        if under_test() {
            panic!("the real command runner was called from a test");
        }
        use std::os::windows::process::CommandExt;
        let Some((program, args)) = command.split_first() else {
            return Err(CommandError::Spawn("no command".to_owned()));
        };
        let spawn_error = |e: std::io::Error| CommandError::Spawn(e.to_string());
        let (out_file, out_path) = scratch_file("out").map_err(spawn_error)?;
        let (err_file, err_path) = scratch_file("err").map_err(spawn_error)?;
        let spawned = Command::new(program)
            .args(args)
            .stdin(Stdio::null())
            .stdout(out_file)
            .stderr(err_file)
            .creation_flags(CREATE_NO_WINDOW)
            .spawn();
        let result = match spawned {
            Err(e) => Err(spawn_error(e)),
            Ok(mut child) => {
                let start = self.clock.monotonic();
                loop {
                    match child.try_wait() {
                        Ok(Some(status)) => {
                            let code = status.code().map_or(-1, |c| i64::from(c as u32));
                            let mut text = std::fs::read(&out_path).unwrap_or_default();
                            text.extend(std::fs::read(&err_path).unwrap_or_default());
                            break Ok((code, output_text(&text)));
                        }
                        Ok(None) => {}
                        Err(e) => break Err(spawn_error(e)),
                    }
                    if self.clock.monotonic().saturating_sub(start) >= timeout {
                        let _ = child.kill();
                        for _ in 0..40 {
                            if matches!(child.try_wait(), Ok(Some(_))) {
                                break;
                            }
                            self.clock.sleep(POLL);
                        }
                        break Err(CommandError::Timeout);
                    }
                    self.clock.sleep(POLL);
                }
            }
        };
        let _ = std::fs::remove_file(&out_path);
        let _ = std::fs::remove_file(&err_path);
        result
    }
}

/// `pnputil /disable-device|/enable-device <id>` through a command runner.
pub struct Pnputil<C: CommandRunner> {
    pub commands: C,
    /// `%SystemRoot%`.
    pub system_root: String,
}

impl<C: CommandRunner> Pnputil<C> {
    pub fn new(commands: C, system_root: String) -> Self {
        Self {
            commands,
            system_root,
        }
    }

    pub fn path(&self) -> String {
        PathBuf::from(&self.system_root)
            .join("System32")
            .join("pnputil.exe")
            .to_string_lossy()
            .into_owned()
    }
}

impl<C: CommandRunner> DeviceRunner for Pnputil<C> {
    fn run(&self, op: &str, device_id: &str) -> String {
        let switch = match op {
            "disable" => "/disable-device",
            "enable" => "/enable-device",
            _ => return format!("error: unknown operation {op:?}"),
        };
        let command = vec![self.path(), switch.to_owned(), device_id.to_owned()];
        match self.commands.run(&command, PNPUTIL_TIMEOUT) {
            Ok((0, _)) => "done".to_owned(),
            Ok((code, output)) => {
                let text: String = output.split_whitespace().collect::<Vec<_>>().join(" ");
                let text: String = text.chars().take(300).collect();
                format!("error: pnputil exit {code}: {text}")
            }
            Err(CommandError::Timeout) => {
                format!("error: pnputil took over {} s", PNPUTIL_TIMEOUT.as_secs())
            }
            Err(CommandError::Spawn(why)) => format!("error: {why}"),
        }
    }
}

/// Recording fakes: no command is ever run (tests use these; the real runner refuses to
/// run under `cfg(test)`).
pub mod fakes {
    use std::collections::VecDeque;
    use std::sync::Mutex;

    use gremlin_core::sync::lock;

    use super::{CommandResult, CommandRunner, DeviceRunner, Duration};

    /// Records every command and answers from a queue (default: exit 0, no output).
    #[derive(Default)]
    pub struct FakeCommands {
        seen: Mutex<Vec<Vec<String>>>,
        answers: Mutex<VecDeque<CommandResult>>,
    }

    impl FakeCommands {
        /// The next answer.
        pub fn push(&self, result: CommandResult) {
            lock(&self.answers).push_back(result);
        }

        /// Every command run so far, each as one text.
        pub fn commands(&self) -> Vec<String> {
            lock(&self.seen).iter().map(|c| c.join(" ")).collect()
        }
    }

    impl CommandRunner for FakeCommands {
        fn run(&self, command: &[String], _timeout: Duration) -> CommandResult {
            lock(&self.seen).push(command.to_vec());
            lock(&self.answers)
                .pop_front()
                .unwrap_or(Ok((0, String::new())))
        }
    }

    /// Records (op, id) and answers from a table (default "done").
    #[derive(Default)]
    pub struct FakeDevices {
        calls: Mutex<Vec<(String, String)>>,
        answers: Mutex<Vec<(String, String)>>,
    }

    impl FakeDevices {
        /// Answers `answer` for `device_id` from now on.
        pub fn answer(&self, device_id: &str, answer: &str) {
            lock(&self.answers).push((device_id.to_owned(), answer.to_owned()));
        }

        /// Every (op, id) so far.
        pub fn calls(&self) -> Vec<(String, String)> {
            lock(&self.calls).clone()
        }
    }

    impl DeviceRunner for FakeDevices {
        fn run(&self, op: &str, device_id: &str) -> String {
            lock(&self.calls).push((op.to_owned(), device_id.to_owned()));
            lock(&self.answers)
                .iter()
                .find(|(id, _)| id == device_id)
                .map_or_else(|| "done".to_owned(), |(_, a)| a.clone())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::fakes::FakeCommands;
    use super::*;

    #[test]
    fn pnputil_builds_its_command_and_maps_results() {
        let fake = FakeCommands::default();
        fake.push(Ok((0, String::new())));
        fake.push(Ok((5, "  Failed\r\n to   do it ".to_owned())));
        fake.push(Err(CommandError::Timeout));
        fake.push(Err(CommandError::Spawn("nope".to_owned())));
        let pnp = Pnputil::new(fake, r"C:\Windows".to_owned());
        assert_eq!(pnp.run("disable", r"HID\a"), "done");
        assert_eq!(
            pnp.run("enable", r"HID\b"),
            "error: pnputil exit 5: Failed to do it"
        );
        assert_eq!(
            pnp.run("disable", r"HID\c"),
            "error: pnputil took over 30 s"
        );
        assert_eq!(pnp.run("enable", r"HID\d"), "error: nope");
        assert_eq!(
            pnp.commands.commands(),
            vec![
                r"C:\Windows\System32\pnputil.exe /disable-device HID\a",
                r"C:\Windows\System32\pnputil.exe /enable-device HID\b",
                r"C:\Windows\System32\pnputil.exe /disable-device HID\c",
                r"C:\Windows\System32\pnputil.exe /enable-device HID\d",
            ]
        );
    }

    #[test]
    fn command_output_is_read_in_the_oem_code_page_not_as_utf8() {
        assert_eq!(output_text(b"Failed 5"), "Failed 5");
        // A lossy UTF-8 read turns 0x82 (a lone continuation byte) into U+FFFD.
        assert!(!output_text(&[b'a', 0x82]).contains('\u{fffd}'));
    }

    #[test]
    fn job_style_results() {
        let t = Duration::from_secs(60);
        assert_eq!(code_and_text(Ok((3, "x".into())), t), (3, "x".to_owned()));
        assert_eq!(
            code_and_text(Err(CommandError::Timeout), t),
            (-1, "no answer after 60 s".to_owned())
        );
        assert_eq!(
            code_and_text(Err(CommandError::Spawn("gone".into())), t),
            (-1, "gone".to_owned())
        );
    }
}
