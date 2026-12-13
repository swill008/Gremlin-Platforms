// SPDX-License-Identifier: GPL-3.0-only

//! The program launcher of the Run Command action (stage J1 group C; RUST-HOST-TRAITS).
//!
//! Python: `action_plugins/run_command/__init__.py` `start_detached` calls
//! `QProcess.startDetached(executable, arguments)`. Qt builds one command line from the
//! program and the arguments and hands it to `CreateProcess` with no application name, no
//! working folder and no environment of its own (the child inherits ours); nothing is
//! waited for. [`qt_command_line`] is that command line (golden:
//! `test/golden_files/launcher_expected.json`, made by Qt itself). The OS calls are
//! [`WinApi`], behind the [`ProcessApi`] seam, and follow Qt 6.11.2's `qprocess_win.cpp`
//! (`QProcessPrivate::startDetached`): `CreateProcess` with inherited handles, and the
//! elevation prompt when Windows answers `ERROR_ELEVATION_REQUIRED`. Qt makes no special
//! case of `.bat` or `.cmd` programs.

use gremlin_core::output::CommandLauncher;
use windows::core::{PCWSTR, PWSTR};
use windows::Win32::Foundation::CloseHandle;
use windows::Win32::System::Console::{
    GetConsoleWindow, GetStdHandle, STD_ERROR_HANDLE, STD_INPUT_HANDLE, STD_OUTPUT_HANDLE,
};
use windows::Win32::System::Threading::{
    CreateProcessW, CREATE_NO_WINDOW, CREATE_UNICODE_ENVIRONMENT, PROCESS_INFORMATION,
    STARTF_USESTDHANDLES, STARTUPINFOW,
};
use windows::Win32::UI::Shell::{
    ShellExecuteExW, SEE_MASK_CLASSNAME, SEE_MASK_FLAG_NO_UI, SEE_MASK_NOCLOSEPROCESS,
    SHELLEXECUTEINFOW,
};
use windows::Win32::UI::WindowsAndMessaging::{CW_USEDEFAULT, SW_SHOWNORMAL};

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

/// `ERROR_ELEVATION_REQUIRED`: `CreateProcess` refuses a program that asks to run elevated.
const ELEVATION_REQUIRED: u32 = 740;

/// The two OS calls of Qt's `QProcessPrivate::startDetached` (qprocess_win.cpp).
pub trait ProcessApi: Send + Sync {
    /// `CreateProcess` with no application name from a command line, in the working folder
    /// `dir` ("" for this process's own); nothing is waited for. `Err` is `GetLastError()`.
    fn create_process(&self, command_line: &str, dir: &str) -> Result<(), u32>;
    /// `startDetachedUacPrompt`: `ShellExecuteEx` with the `runas` verb (the elevation
    /// prompt) for `program` (native separators) and `parameters`, in the working folder
    /// `dir` ("" for none). True when it started.
    fn shell_runas(&self, program: &str, parameters: &str, dir: &str) -> bool;
}

/// The Windows calls, as Qt 6.11.2 makes them (`QProcessPrivate::startDetached`,
/// `callCreateProcess`, `createStartupInfo`, `startDetachedUacPrompt`).
#[derive(Debug, Default, Clone, Copy)]
pub struct WinApi;

impl ProcessApi for WinApi {
    fn create_process(&self, command_line: &str, dir: &str) -> Result<(), u32> {
        if gremlin_core::real_mode::refused() {
            // ERROR_ACCESS_DENIED: real ports are off (not the real program, or a test).
            return Err(5);
        }
        let mut wide: Vec<u16> = command_line.encode_utf16().chain(Some(0)).collect();
        // `QDir::toNativeSeparators(workingDirectory)`, or none.
        let wide_dir: Vec<u16> = dir
            .replace('/', "\\")
            .encode_utf16()
            .chain(Some(0))
            .collect();
        // createStartupInfo: default window position and size, and the standard handles of
        // this process (the channels are not redirected).
        let handle = |which| {
            // SAFETY: GetStdHandle only reads this process's standard handles.
            unsafe { GetStdHandle(which) }.unwrap_or_default()
        };
        let startup = STARTUPINFOW {
            cb: u32::try_from(std::mem::size_of::<STARTUPINFOW>()).unwrap_or(0),
            dwX: CW_USEDEFAULT as u32,
            dwY: CW_USEDEFAULT as u32,
            dwXSize: CW_USEDEFAULT as u32,
            dwYSize: CW_USEDEFAULT as u32,
            dwFlags: STARTF_USESTDHANDLES,
            hStdInput: handle(STD_INPUT_HANDLE),
            hStdOutput: handle(STD_OUTPUT_HANDLE),
            hStdError: handle(STD_ERROR_HANDLE),
            ..STARTUPINFOW::default()
        };
        let mut info = PROCESS_INFORMATION::default();
        // `(GetConsoleWindow() ? 0 : CREATE_NO_WINDOW) | CREATE_UNICODE_ENVIRONMENT`.
        // SAFETY: GetConsoleWindow takes no arguments and only reads this process.
        let has_console = !unsafe { GetConsoleWindow() }.is_invalid();
        let mut flags = CREATE_UNICODE_ENVIRONMENT;
        if !has_console {
            flags |= CREATE_NO_WINDOW;
        }
        // SAFETY: `wide` is a writable, NUL-terminated command line and `wide_dir` a NUL-terminated
        // folder (or the pointer is null), both outliving the call; every other pointer is null
        // (allowed) or points at the locals above. Handles are
        // inherited (bInheritHandles is true in Qt's call).
        let created = unsafe {
            CreateProcessW(
                None,
                Some(PWSTR(wide.as_mut_ptr())),
                None,
                None,
                true,
                flags,
                None,
                if dir.is_empty() {
                    PCWSTR::null()
                } else {
                    PCWSTR(wide_dir.as_ptr())
                },
                &startup,
                &mut info,
            )
        };
        if let Err(error) = created {
            // The Win32 error is the low half of the HRESULT.
            return Err(u32::try_from(error.code().0 & 0xFFFF).unwrap_or(0));
        }
        // SAFETY: both handles came from the successful CreateProcessW and are closed once;
        // the process is detached, nothing waits for it.
        unsafe {
            let _ = CloseHandle(info.hThread);
            let _ = CloseHandle(info.hProcess);
        }
        Ok(())
    }

    fn shell_runas(&self, program: &str, parameters: &str, dir: &str) -> bool {
        if gremlin_core::real_mode::refused() {
            return false;
        }
        let file: Vec<u16> = program.encode_utf16().chain(Some(0)).collect();
        let folder: Vec<u16> = dir
            .replace('/', "\\")
            .encode_utf16()
            .chain(Some(0))
            .collect();
        let params: Vec<u16> = parameters.encode_utf16().chain(Some(0)).collect();
        let class: Vec<u16> = "exefile".encode_utf16().chain(Some(0)).collect();
        let verb: Vec<u16> = "runas".encode_utf16().chain(Some(0)).collect();
        let mut info = SHELLEXECUTEINFOW {
            cbSize: u32::try_from(std::mem::size_of::<SHELLEXECUTEINFOW>()).unwrap_or(0),
            fMask: SEE_MASK_NOCLOSEPROCESS | SEE_MASK_FLAG_NO_UI | SEE_MASK_CLASSNAME,
            lpClass: PCWSTR(class.as_ptr()),
            lpVerb: PCWSTR(verb.as_ptr()),
            lpFile: PCWSTR(file.as_ptr()),
            lpParameters: if parameters.is_empty() {
                PCWSTR::null()
            } else {
                PCWSTR(params.as_ptr())
            },
            lpDirectory: if dir.is_empty() {
                PCWSTR::null()
            } else {
                PCWSTR(folder.as_ptr())
            },
            nShow: SW_SHOWNORMAL.0,
            ..SHELLEXECUTEINFOW::default()
        };
        // SAFETY: `info` and the wide strings it points at outlive the call.
        if unsafe { ShellExecuteExW(&mut info) }.is_err() {
            return false;
        }
        if !info.hProcess.is_invalid() {
            // SAFETY: the handle came from the successful call and is closed once.
            let _ = unsafe { CloseHandle(info.hProcess) };
        }
        true
    }
}

/// The real [`CommandLauncher`] of the normal program. Python's launcher has no Run check
/// (a program asked for is started whenever the action runs).
pub struct Launcher {
    api: Box<dyn ProcessApi>,
}

impl Launcher {
    /// `QProcess::startDetached(program, arguments, workingDirectory)`: as the trait's
    /// `start_detached`, in the folder `dir` (the update's installer starts in its own).
    pub fn start_detached_in(&mut self, executable: &str, arguments: &[String], dir: &str) -> bool {
        match self
            .api
            .create_process(&qt_command_line(executable, arguments), dir)
        {
            Ok(()) => true,
            Err(ELEVATION_REQUIRED) => self.api.shell_runas(
                &executable.replace('/', "\\"),
                &qt_command_line("", arguments),
                dir,
            ),
            Err(_) => false,
        }
    }

    /// The Windows launcher.
    pub fn new() -> Self {
        Self::with_api(Box::new(WinApi))
    }

    /// A launcher over other OS calls (tests).
    pub fn with_api(api: Box<dyn ProcessApi>) -> Self {
        Self { api }
    }
}

impl Default for Launcher {
    fn default() -> Self {
        Self::new()
    }
}

impl CommandLauncher for Launcher {
    /// `QProcess::startDetached(program, arguments)`: `CreateProcess`, and when Windows says
    /// the program needs elevation, the same program through the elevation prompt.
    fn start_detached(&mut self, executable: &str, arguments: &[String]) -> bool {
        self.start_detached_in(executable, arguments, "")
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
        calls: Arc<Mutex<Vec<String>>>,
        create: Result<(), u32>,
        runas: bool,
    }

    impl ProcessApi for Fake {
        fn create_process(&self, command_line: &str, dir: &str) -> Result<(), u32> {
            let at = if dir.is_empty() {
                String::new()
            } else {
                format!(" in {dir}")
            };
            gremlin_core::sync::lock(&self.calls).push(format!("create {command_line}{at}"));
            self.create
        }
        fn shell_runas(&self, program: &str, parameters: &str, dir: &str) -> bool {
            let at = if dir.is_empty() {
                String::new()
            } else {
                format!(" in {dir}")
            };
            gremlin_core::sync::lock(&self.calls)
                .push(format!("runas {program} |{parameters}{at}"));
            self.runas
        }
    }

    fn launcher(create: Result<(), u32>, runas: bool) -> (Launcher, Arc<Mutex<Vec<String>>>) {
        let calls = Arc::new(Mutex::new(Vec::new()));
        let fake = Fake {
            calls: Arc::clone(&calls),
            create,
            runas,
        };
        (Launcher::with_api(Box::new(fake)), calls)
    }

    #[test]
    fn the_launcher_passes_the_command_line_and_reports_the_result() {
        let (mut ok, calls) = launcher(Ok(()), false);
        assert!(ok.start_detached("tool.exe", &["a b".to_owned(), "c".to_owned()]));
        let (mut failing, calls2) = launcher(Err(2), true);
        assert!(!failing.start_detached("tool.exe", &[]));
        assert_eq!(
            *gremlin_core::sync::lock(&calls),
            vec!["create tool.exe  \"a b\" c".to_owned()]
        );
        // Only the elevation error goes on to the prompt.
        assert_eq!(
            *gremlin_core::sync::lock(&calls2),
            vec!["create tool.exe ".to_owned()]
        );
    }

    /// qprocess_win.cpp `startDetached`: ERROR_ELEVATION_REQUIRED (740) tries
    /// `startDetachedUacPrompt` with the arguments only, quoted as in the command line.
    #[test]
    fn a_program_that_needs_elevation_goes_through_the_prompt() {
        let (mut started, calls) = launcher(Err(740), true);
        assert!(started.start_detached("C:/Tools/admin.exe", &["a b".to_owned()]));
        assert_eq!(
            *gremlin_core::sync::lock(&calls),
            vec![
                "create C:\\Tools\\admin.exe  \"a b\"".to_owned(),
                "runas C:\\Tools\\admin.exe | \"a b\"".to_owned()
            ]
        );
        let (mut refused, _) = launcher(Err(740), false);
        assert!(!refused.start_detached("admin.exe", &[]));
    }

    /// The update's installer starts in its own folder, also through the elevation prompt.
    #[test]
    fn a_working_folder_goes_to_both_calls() {
        let (mut started, calls) = launcher(Ok(()), false);
        assert!(started.start_detached_in("C:/u/Setup.exe", &["/SILENT".to_owned()], "C:/u"));
        let (mut elevated, calls2) = launcher(Err(740), true);
        assert!(elevated.start_detached_in("C:/u/Setup.exe", &["/SILENT".to_owned()], "C:/u"));
        assert_eq!(
            *gremlin_core::sync::lock(&calls),
            vec!["create C:\\u\\Setup.exe  /SILENT in C:/u".to_owned()]
        );
        assert_eq!(
            *gremlin_core::sync::lock(&calls2),
            vec![
                "create C:\\u\\Setup.exe  /SILENT in C:/u".to_owned(),
                "runas C:\\u\\Setup.exe | /SILENT in C:/u".to_owned()
            ]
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
