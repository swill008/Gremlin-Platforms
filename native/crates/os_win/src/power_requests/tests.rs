// SPDX-License-Identifier: GPL-3.0-only

//! Golden tests against `test/golden_files/ssm_scan.json` (made by the old program,
//! saved answers, kept by hand) plus the seam's own checks. Nothing here runs powercfg or
//! elevates: the runner is a fake and the real one is checked to refuse.

use std::cell::RefCell;

use serde_json::Value;

use super::*;

fn golden() -> Value {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../../test/golden_files/ssm_scan.json"
    );
    serde_json::from_str(&std::fs::read_to_string(path).expect("ssm_scan.json"))
        .expect("valid JSON")
}

thread_local! {
    static LOGGED: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
}

struct Capture;

impl log::Log for Capture {
    fn enabled(&self, _: &log::Metadata<'_>) -> bool {
        true
    }
    fn log(&self, record: &log::Record<'_>) {
        if record.target() != "system" {
            return;
        }
        let level = match record.level() {
            log::Level::Warn => "WARNING",
            log::Level::Error => "ERROR",
            other => other.as_str(),
        };
        LOGGED.with(|l| l.borrow_mut().push(format!("{level}: {}", record.args())));
    }
    fn flush(&self) {}
}

/// Records the "system" log lines of the calling thread.
fn capture_logs() {
    static ONCE: std::sync::Once = std::sync::Once::new();
    ONCE.call_once(|| {
        let _ = log::set_logger(&Capture);
        log::set_max_level(log::LevelFilter::Trace);
    });
    LOGGED.with(|l| l.borrow_mut().clear());
}

fn logged() -> Vec<String> {
    LOGGED.with(|l| l.borrow().clone())
}

fn strings(v: &Value) -> Vec<String> {
    v.as_array()
        .expect("array")
        .iter()
        .map(|s| s.as_str().expect("string").to_owned())
        .collect()
}

fn program(v: &Value) -> ProgramRequest {
    ProgramRequest {
        name: v["name"].as_str().unwrap().to_owned(),
        path: v["path"].as_str().unwrap().to_owned(),
        kinds: strings(&v["kinds"]),
        ignored: v["ignored"].as_bool().unwrap(),
        kind: v["kind"].as_str().unwrap().to_owned(),
        detail: v["detail"].as_str().unwrap().to_owned(),
        also_awake: v["also_awake"].as_bool().unwrap(),
        override_types: strings(&v["override_types"]),
    }
}

fn programs(v: &Value) -> Vec<ProgramRequest> {
    v.as_array().unwrap().iter().map(program).collect()
}

/// Gives the scripted outputs of one golden case, or its error.
struct Fake<'a> {
    spec: &'a Value,
}

impl Runner for Fake<'_> {
    fn run(&self, commands: &[String]) -> Result<Outputs, RunError> {
        assert_eq!(commands, strings(&self.spec["commands"]), "the commands");
        match self.spec.get("error").and_then(Value::as_str) {
            Some("refused") => return Err(RunError::Refused),
            Some("timeout") => return Err(RunError::Timeout),
            Some("os") => {
                return Err(RunError::Os(
                    self.spec["error_text"].as_str().unwrap().to_owned(),
                ))
            }
            _ => {}
        }
        Ok(Outputs {
            texts: strings(&self.spec["texts"]),
            line: self
                .spec
                .get("line")
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_owned(),
            exit_code: self.spec.get("exit_code").and_then(Value::as_i64),
        })
    }
}

/// A runner that must never be reached (the call was refused before any run).
struct Never;

impl Runner for Never {
    fn run(&self, _: &[String]) -> Result<Outputs, RunError> {
        unreachable!("the runner must not be called")
    }
}

fn collect_trace(lines: &RefCell<Vec<String>>) -> impl Fn(&str) + '_ {
    move |text| lines.borrow_mut().push(text.to_owned())
}

#[test]
fn parse_requests_matches_python() {
    for case in golden()["parse_requests"].as_array().unwrap() {
        let text = case["text"].as_str().unwrap();
        assert_eq!(
            parse_requests(text),
            programs(&case["programs"]),
            "text {text:?}"
        );
    }
}

#[test]
fn parse_overrides_and_types_match_python() {
    for case in golden()["parse_overrides"].as_array().unwrap() {
        let text = case["text"].as_str().unwrap();
        let pairs: Vec<(String, String)> = case["pairs"]
            .as_array()
            .unwrap()
            .iter()
            .map(|p| {
                (
                    p[0].as_str().unwrap().to_owned(),
                    p[1].as_str().unwrap().to_owned(),
                )
            })
            .collect();
        assert_eq!(parse_overrides(text), pairs, "text {text:?}");
        let types: OverrideTypes = case["types"]
            .as_array()
            .unwrap()
            .iter()
            .map(|t| {
                (
                    (
                        t[0].as_str().unwrap().to_owned(),
                        t[1].as_str().unwrap().to_lowercase(),
                    ),
                    strings(&t[2]),
                )
            })
            .collect();
        assert_eq!(parse_override_types(text), types, "text {text:?}");
    }
}

#[test]
fn name_checks_match_python() {
    let g = golden();
    for case in g["valid_name"].as_array().unwrap() {
        let name = case[0].as_str().unwrap();
        assert_eq!(valid_name(name), case[1].as_bool().unwrap(), "{name:?}");
    }
    for case in g["valid_caller_name"].as_array().unwrap() {
        let name = case[0].as_str().unwrap();
        assert_eq!(
            valid_caller_name(name),
            case[1].as_bool().unwrap(),
            "{name:?}"
        );
    }
}

#[test]
fn basename_matches_ntpath() {
    for case in golden()["basename"].as_array().unwrap() {
        let path = case[0].as_str().unwrap();
        assert_eq!(nt_basename(path), case[1].as_str().unwrap(), "{path:?}");
    }
}

#[test]
fn command_line_matches_python() {
    for case in golden()["command_line"].as_array().unwrap() {
        assert_eq!(
            command_line(&strings(&case["commands"]), &strings(&case["outputs"])),
            case["line"].as_str().unwrap()
        );
    }
}

#[test]
fn list_requests_split_trace_and_log_match_python() {
    capture_logs();
    for case in golden()["list_requests"].as_array().unwrap() {
        let lines = RefCell::new(Vec::new());
        let trace = collect_trace(&lines);
        LOGGED.with(|l| l.borrow_mut().clear());
        let spec = &case["spec"];
        let result = list_requests(&Fake { spec }, &trace);
        let want = &case["result"];
        assert_eq!(result.ok, want["ok"].as_bool().unwrap(), "{spec}");
        assert_eq!(result.error, want["error"].as_str().unwrap());
        assert_eq!(result.programs, programs(&want["programs"]));
        if result.ok {
            let (display, system) = split(&result.programs, &trace);
            assert_eq!(display, programs(&want["display"]));
            assert_eq!(system, programs(&want["system"]));
        }
        let mut want_trace = strings(&case["trace"]);
        let got = lines.borrow().clone();
        // The old program's split() runs after the trace of list_requests; the case records both.
        if !result.ok {
            want_trace.truncate(got.len());
        }
        assert_eq!(got, want_trace, "{spec}");
        assert_eq!(logged(), strings(&case["log"]), "{spec}");
    }
}

#[test]
fn set_ignored_matches_python() {
    capture_logs();
    for case in golden()["set_ignored"].as_array().unwrap() {
        let name = case["name"].as_str().unwrap();
        let kind = case["kind"].as_str().unwrap();
        let ignored = case["ignored"].as_bool().unwrap();
        let lines = RefCell::new(Vec::new());
        let trace = collect_trace(&lines);
        LOGGED.with(|l| l.borrow_mut().clear());
        let (ok, error) = if case["spec"].is_null() {
            set_ignored(name, ignored, kind, &Never, &trace)
        } else {
            set_ignored(
                name,
                ignored,
                kind,
                &Fake {
                    spec: &case["spec"],
                },
                &trace,
            )
        };
        let want = &case["result"];
        let what = format!("{kind} {name:?} {ignored}");
        assert_eq!(ok, want["ok"].as_bool().unwrap(), "{what}");
        assert_eq!(error, want["error"].as_str().unwrap(), "{what}");
        assert_eq!(*lines.borrow(), strings(&case["trace"]), "{what}");
        assert_eq!(logged(), strings(&case["log"]), "{what}");
    }
}

#[test]
fn split_counts_what_it_leaves_out() {
    let lines = RefCell::new(Vec::new());
    let mut quiet = ProgramRequest::new("q.exe", "", PROCESS);
    quiet.kinds = vec!["Display".to_owned()];
    let nothing = ProgramRequest::new("none.exe", "", PROCESS);
    let (display, system) = split(&[quiet, nothing], &collect_trace(&lines));
    assert_eq!((display.len(), system.len()), (1, 0));
    assert_eq!(
        *lines.borrow(),
        ["Split: 1 Programs rows, 0 System rows, 1 left out"]
    );
}

#[test]
fn real_runner_refuses_under_test_and_makes_no_process() {
    let runner = ElevatedRunner;
    let got = runner.run(&["powercfg /requests".to_owned()]);
    assert_eq!(
        got,
        Err(RunError::Blocked(
            "power_requests real runner called from a test".to_owned()
        ))
    );
    assert!(matches!(
        elevated_cmd("/d /c \"x\"", "C:\\"),
        Err(RunError::Blocked(_))
    ));
}

#[test]
fn a_blocked_runner_is_a_failed_result_and_an_error_log() {
    capture_logs();
    let lines = RefCell::new(Vec::new());
    let result = list_requests(&ElevatedRunner, &collect_trace(&lines));
    assert!(!result.ok);
    assert_eq!(
        result.error,
        "power_requests real runner called from a test"
    );
    assert!(logged()
        .iter()
        .any(|l| l.starts_with("ERROR: Screen Saver Mode: Refresh Programs")));
}

#[test]
fn universal_newlines_like_python_text_mode() {
    assert_eq!(universal_newlines("a\r\nb\rc\n"), "a\nb\nc\n");
}

#[test]
fn the_work_folder_is_made_as_pythons_mkdtemp_makes_it() {
    // A real folder in the real temp folder: safe (nothing runs), removed at the end.
    let folder = make_work_folder().expect("a temp folder");
    struct Remove(std::path::PathBuf);
    impl Drop for Remove {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }
    let _remove = Remove(folder.clone());
    let name = folder.file_name().unwrap().to_string_lossy().into_owned();
    {
        assert!(name.starts_with("gremlin_power_") && name.len() == "gremlin_power_".len() + 8);
        assert!(name["gremlin_power_".len()..]
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_'));
        let sddl = crate::pipe::path_dacl_sddl(&folder).expect("read back the DACL");
        // The DACL is protected: no entry is inherited from the temp folder.
        assert!(sddl.starts_with("D:P"), "protected: {sddl}");
        let aces: Vec<&str> = sddl
            .split('(')
            .skip(1)
            .map(|a| a.trim_end_matches(')'))
            .collect();
        let who: Vec<&str> = aces.iter().map(|a| a.rsplit(';').next().unwrap()).collect();
        // Only SYSTEM, Administrators and the owner: nobody else, no inherited entry.
        assert_eq!(who, ["SY", "BA", "OW"], "{sddl}");
        for ace in aces {
            assert!(
                ace.starts_with("A;OICI;FA;"),
                "full access, inherited down: {ace}"
            );
        }
        assert!(
            crate::pipe::create_private_dir(&folder, WORK_FOLDER_SDDL).is_err(),
            "an existing folder is never reused"
        );
    }
}

/// What Python 3.13 gives for the same failures (`str(OSError)`, made on this PC).
#[test]
fn output_file_failures_read_as_pythons_os_errors() {
    let missing = r"C:\nonexistent_dir_x\gremlin_power_ab\out0.txt".to_owned();
    // open(path, "w") in a folder that does not exist.
    assert_eq!(
        make_empty_files(std::slice::from_ref(&missing)),
        Err(RunError::Os(
            r"[Errno 2] No such file or directory: 'C:\\nonexistent_dir_x\\gremlin_power_ab\\out0.txt'"
                .to_owned()
        ))
    );
    // open(path, encoding="oem") of a file that is not there.
    assert_eq!(
        read_outputs(&[r"C:\nonexistent_dir_x\out0.txt".to_owned()]),
        Err(RunError::Os(
            r"[Errno 2] No such file or directory: 'C:\\nonexistent_dir_x\\out0.txt'".to_owned()
        ))
    );
}

#[test]
fn the_work_folder_mkdir_failure_reads_as_pythons_winerror() {
    use gremlin_core::wire::PipeError;
    let e = PipeError::os("CreateDirectoryW failed: x", 5);
    assert_eq!(
        mkdir_error(5, r"C:\Windows\System32\gremlin_power_abcd1234", &e),
        RunError::Os(
            r"[WinError 5] Access is denied: 'C:\\Windows\\System32\\gremlin_power_abcd1234'"
                .to_owned()
        )
    );
    let e = PipeError::os("CreateDirectoryW failed: x", 3);
    assert_eq!(
        mkdir_error(3, r"C:\nonexistent_dir_x\sub\gremlin_power_abcd1234", &e),
        RunError::Os(
            r"[WinError 3] The system cannot find the path specified: 'C:\\nonexistent_dir_x\\sub\\gremlin_power_abcd1234'"
                .to_owned()
        )
    );
}
