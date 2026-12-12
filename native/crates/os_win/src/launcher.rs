// SPDX-License-Identifier: GPL-3.0-only

//! The program launcher of the Run Command action (stage J1 group C; RUST-HOST-TRAITS).
//!
//! Python: `action_plugins/run_command/__init__.py` `start_detached` calls
//! `QProcess.startDetached(executable, arguments)`. Qt builds one command line from the
//! program and the arguments and hands it to `CreateProcess` with no application name, no
//! working folder and no environment of its own (the child inherits ours); nothing is
//! waited for. [`qt_command_line`] is that command line (golden:
//! `test/golden_files/launcher_expected.json`, made by Qt itself); the only OS call is
//! [`WinSpawner`]'s `CreateProcessW`, behind the [`ProcessSpawner`] seam.

use gremlin_core::output::CommandLauncher;
use windows::core::PWSTR;
use windows::Win32::Foundation::CloseHandle;
use windows::Win32::System::Console::GetConsoleWindow;
use windows::Win32::System::Threading::{
    CreateProcessW, CREATE_NO_WINDOW, CREATE_UNICODE_ENVIRONMENT, PROCESS_CREATION_FLAGS,
    PROCESS_INFORMATION, STARTUPINFOW,
};

/// Qt's `qt_create_commandline(program, arguments)` (qprocess_win.cpp): the program (quoted
/// when it has a space and is not quoted already, `/` turned into `\`), a space, then each
/// argument preceded by a space. Quotes in an argument are escaped (the backslashes before
/// them doubled); an empty argument or one with a space or tab is quoted, with its trailing
/// backslashes placed after the closing quote.
pub fn qt_command_line(program: &str, arguments: &[String]) -> String {
    let mut line = String::new();
    if !program.is_empty() {
        let mut name = program.to_owned();
        if !name.starts_with('"') && !name.ends_with('"') && name.contains(' ') {
            name = format!("\"{name}\"");
        }
        line.push_str(&name.replace('/', "\\"));
        line.push(' ');
    }
    for argument in arguments {
        line.push(' ');
        line.push_str(&quote_argument(argument));
    }
    line
}

fn quote_argument(argument: &str) -> String {
    // Quotes are escaped and their preceding backslashes are doubled.
    let mut escaped = String::with_capacity(argument.len() + 2);
    let mut backslashes = 0usize;
    for c in argument.chars() {
        match c {
            '\\' => backslashes += 1,
            '"' => {
                escaped.extend(std::iter::repeat_n('\\', backslashes * 2));
                escaped.push_str("\\\"");
                backslashes = 0;
            }
            _ => {
                escaped.extend(std::iter::repeat_n('\\', backslashes));
                escaped.push(c);
                backslashes = 0;
            }
        }
    }
    escaped.extend(std::iter::repeat_n('\\', backslashes));
    if escaped.is_empty() || escaped.contains(' ') || escaped.contains('\t') {
        // The argument must not end in a backslash, which would escape the closing quote:
        // the backslashes go behind the quote.
        let kept = escaped.trim_end_matches('\\').len();
        let (body, trailing) = escaped.split_at(kept);
        return format!("\"{body}\"{trailing}");
    }
    escaped
}

/// The one OS call: starts a process from a command line and does not wait for it.
pub trait ProcessSpawner: Send + Sync {
    /// True when the process started.
    fn spawn(&self, command_line: &str) -> bool;
}

/// `CreateProcessW` with no application name (Windows finds the program from the command
/// line, as Qt's `startDetached` does).
#[derive(Debug, Default, Clone, Copy)]
pub struct WinSpawner;

impl ProcessSpawner for WinSpawner {
    fn spawn(&self, command_line: &str) -> bool {
        let mut wide: Vec<u16> = command_line.encode_utf16().chain(Some(0)).collect();
        let startup = STARTUPINFOW {
            cb: u32::try_from(std::mem::size_of::<STARTUPINFOW>()).unwrap_or(0),
            ..STARTUPINFOW::default()
        };
        let mut info = PROCESS_INFORMATION::default();
        // SAFETY: GetConsoleWindow takes no arguments and only reads this process.
        let has_console = !unsafe { GetConsoleWindow() }.is_invalid();
        let mut flags = PROCESS_CREATION_FLAGS(CREATE_UNICODE_ENVIRONMENT.0);
        if has_console {
            flags |= CREATE_NO_WINDOW;
        }
        // SAFETY: `wide` is a writable, NUL-terminated command line that outlives the call;
        // every other pointer is null (allowed) or points at the locals above.
        let created = unsafe {
            CreateProcessW(
                None,
                Some(PWSTR(wide.as_mut_ptr())),
                None,
                None,
                false,
                flags,
                None,
                None,
                &startup,
                &mut info,
            )
        };
        if created.is_err() {
            return false;
        }
        // SAFETY: both handles came from the successful CreateProcessW and are closed once;
        // the process is detached, nothing waits for it.
        unsafe {
            let _ = CloseHandle(info.hProcess);
            let _ = CloseHandle(info.hThread);
        }
        true
    }
}

/// The real [`CommandLauncher`] of the normal program. Python's launcher has no Run check
/// (a program asked for is started whenever the action runs).
pub struct Launcher {
    spawner: Box<dyn ProcessSpawner>,
}

impl Launcher {
    /// The Windows launcher.
    pub fn new() -> Self {
        Self::with_spawner(Box::new(WinSpawner))
    }

    /// A launcher over another spawner (tests).
    pub fn with_spawner(spawner: Box<dyn ProcessSpawner>) -> Self {
        Self { spawner }
    }
}

impl Default for Launcher {
    fn default() -> Self {
        Self::new()
    }
}

impl CommandLauncher for Launcher {
    fn start_detached(&mut self, executable: &str, arguments: &[String]) -> bool {
        self.spawner.spawn(&qt_command_line(executable, arguments))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::Value;
    use std::sync::{Arc, Mutex};

    fn golden() -> Value {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../../test/golden_files/launcher_expected.json");
        let text = std::fs::read_to_string(path).expect("golden file");
        serde_json::from_str(&text).expect("golden json")
    }

    /// The golden's arguments came after Python's `-I -c <code>`: leave the program and
    /// those out, compare what follows.
    #[test]
    fn arguments_are_quoted_like_qt() {
        let golden = golden();
        let cases = golden["arguments"].as_array().expect("cases");
        assert!(cases.len() >= 10);
        for case in cases {
            let arguments: Vec<String> = case["arguments"]
                .as_array()
                .expect("arguments")
                .iter()
                .map(|a| a.as_str().expect("text").to_owned())
                .collect();
            let want = case["tail"].as_str().expect("tail");
            let line = qt_command_line("prog.exe", &arguments);
            assert_eq!(
                line,
                format!("prog.exe {want}"),
                "case {}",
                case["name"].as_str().unwrap_or("?")
            );
        }
    }

    #[test]
    fn the_program_goes_first_with_backslashes_and_two_spaces_before_the_first_argument() {
        let golden = golden();
        assert_eq!(golden["forward_slash_program_head_has_no_slash"], true);
        assert_eq!(
            golden["forward_slash_program_head_ends_with_two_spaces"],
            true
        );
        assert_eq!(
            qt_command_line("C:/a/b/prog.exe", &["z".to_owned()]),
            "C:\\a\\b\\prog.exe  z"
        );
        // Qt quotes a program name with a space (recalled from Qt's source; the golden's
        // program has no space and cannot show it).
        assert_eq!(
            qt_command_line("C:/Program Files/x/p.exe", &[]),
            "\"C:\\Program Files\\x\\p.exe\" "
        );
        assert_eq!(qt_command_line("\"a b\\p.exe", &[]), "\"a b\\p.exe ");
        assert_eq!(qt_command_line("", &["x".to_owned()]), " x");
    }

    struct Fake {
        lines: Arc<Mutex<Vec<String>>>,
        starts: bool,
    }

    impl ProcessSpawner for Fake {
        fn spawn(&self, command_line: &str) -> bool {
            gremlin_core::sync::lock(&self.lines).push(command_line.to_owned());
            self.starts
        }
    }

    #[test]
    fn the_launcher_passes_the_command_line_and_reports_the_result() {
        let lines = Arc::new(Mutex::new(Vec::new()));
        let mut ok = Launcher::with_spawner(Box::new(Fake {
            lines: Arc::clone(&lines),
            starts: true,
        }));
        assert!(ok.start_detached("tool.exe", &["a b".to_owned(), "c".to_owned()]));
        let mut failing = Launcher::with_spawner(Box::new(Fake {
            lines: Arc::clone(&lines),
            starts: false,
        }));
        assert!(!failing.start_detached("tool.exe", &[]));
        assert_eq!(
            *gremlin_core::sync::lock(&lines),
            vec!["tool.exe  \"a b\" c".to_owned(), "tool.exe ".to_owned()]
        );
    }

    /// Windows finds no such program: nothing starts (Python's `QProcess.startDetached` is
    /// False for it too, golden `missing_program_started`).
    #[test]
    fn a_program_that_does_not_exist_does_not_start() {
        assert_eq!(golden()["missing_program_started"], false);
        let mut launcher = Launcher::new();
        assert!(!launcher.start_detached("zz-no-such-program-9f3a.exe", &["a".to_owned()]));
    }
}
