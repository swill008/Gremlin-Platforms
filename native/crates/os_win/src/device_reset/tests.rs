// SPDX-License-Identifier: GPL-3.0-only

//! Golden tests against `test/golden_files/device_reset_expected.json` (made by today's
//! saved answers, kept by hand) with a fake clock, presence, runner and launcher.
//! Nothing here lists, resets or elevates a real device: the real runner and launcher are
//! checked to refuse.

use std::cell::{Cell, RefCell};
use std::sync::Mutex;
use std::time::{Duration, SystemTime};

use gremlin_core::clock::{Clock, TimerFn};
use gremlin_core::threads::TimerHandle;
use serde_json::Value;

use super::report::{outcome_text, report, report_back, LoggedResult, ReportEnv};
use super::*;

fn golden() -> Value {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../../test/golden_files/device_reset_expected.json"
    );
    serde_json::from_str(&std::fs::read_to_string(path).expect("golden file")).expect("valid JSON")
}

fn s(v: &Value) -> String {
    v.as_str().unwrap_or_default().to_owned()
}

fn strs(v: &Value) -> Vec<String> {
    v.as_array()
        .map(|a| a.iter().map(s).collect())
        .unwrap_or_default()
}

fn opt_i64(v: &Value) -> Option<i64> {
    v.as_i64()
}

// ------------------------------------------------------------------ a fake clock

/// Time that only moves when something sleeps.
struct FakeClock {
    now: Mutex<Duration>,
}

impl FakeClock {
    fn new(start_secs: u64) -> Self {
        Self {
            now: Mutex::new(Duration::from_secs(start_secs)),
        }
    }
    fn get(&self) -> Duration {
        *self.now.lock().expect("lock")
    }
}

impl Clock for FakeClock {
    fn now(&self) -> SystemTime {
        SystemTime::UNIX_EPOCH + self.get()
    }
    fn monotonic(&self) -> Duration {
        self.get()
    }
    fn sleep(&self, duration: Duration) {
        *self.now.lock().expect("lock") += duration;
    }
    fn wait_timeout(&self, _event: &gremlin_core::sync::Event, duration: Duration) -> bool {
        self.sleep(duration);
        false
    }
    fn call_after(&self, name: &str, _delay: Duration, f: TimerFn) -> TimerHandle {
        // Never used by a reset: a real timer, cancelled at once.
        let handle =
            gremlin_core::clock::SystemClock.call_after(name, Duration::from_secs(3600), f);
        handle.cancel();
        handle
    }
}

fn result_matches(got: &ResetResult, want: &Value, what: &str) {
    assert_eq!(got.usb_id, s(&want["usb_id"]), "{what}");
    assert_eq!(got.outcome.as_str(), s(&want["outcome"]), "{what}");
    assert_eq!(got.code, opt_i64(&want["code"]), "{what}");
    match (got.back_after, want["back_after"].as_f64()) {
        (None, None) => {}
        (Some(a), Some(b)) => assert!((a - b).abs() < 1e-6, "{what}: {a} vs {b}"),
        other => panic!("{what}: back_after {other:?}"),
    }
    assert_eq!(got.detail, s(&want["detail"]), "{what}");
    assert_eq!(got.text(), s(&want["text"]), "{what}");
}

#[test]
fn listing_matches_python() {
    let g = golden();
    let cases = g["list"].as_array().expect("cases");
    assert_eq!(cases.len(), 6);
    for case in cases {
        let rows: Vec<Row> = case["rows"]
            .as_array()
            .expect("rows")
            .iter()
            .map(|r| {
                let text = |k: &str| {
                    r.get(k)
                        .and_then(Value::as_str)
                        .unwrap_or_default()
                        .to_owned()
                };
                let num = |k: &str| r.get(k).and_then(Value::as_i64).unwrap_or(0);
                Row {
                    hid_id: text("hid_id"),
                    usb_id: text("usb_id"),
                    bus_id: text("bus_id"),
                    bus_desc: text("bus_desc"),
                    name: text("name"),
                    windows_name: text("windows_name"),
                    vid: num("vid"),
                    pid: num("pid"),
                }
            })
            .collect();
        let hidden = strs(&case["hidden"]);
        let profile = strs(&case["profile"]);
        let aliases: HashMap<String, String> = case["aliases"]
            .as_object()
            .map(|o| o.iter().map(|(k, v)| (k.clone(), s(v))).collect())
            .unwrap_or_default();
        let got = list_devices(
            &rows,
            &hidden.iter().map(String::as_str).collect::<Vec<_>>(),
            &profile.iter().map(String::as_str).collect::<Vec<_>>(),
            &aliases,
        );
        let want = case["devices"].as_array().expect("devices");
        assert_eq!(got.len(), want.len(), "{case}");
        for (d, w) in got.iter().zip(want) {
            assert_eq!(d.usb_id, s(&w["usb_id"]), "{case}");
            assert_eq!(d.hid_ids, strs(&w["hid_ids"]), "{case}");
            assert_eq!(d.name, s(&w["name"]), "{case}");
            assert_eq!(d.windows_name, s(&w["windows_name"]), "{case}");
            assert_eq!(
                (d.vid, d.pid),
                (
                    w["vid"].as_i64().unwrap_or(0),
                    w["pid"].as_i64().unwrap_or(0)
                )
            );
            assert_eq!(d.plugged, w["plugged"].as_bool().unwrap_or(false));
            assert_eq!(d.hidden, w["hidden"].as_bool().unwrap_or(false), "{case}");
            assert_eq!(
                d.in_profile,
                w["in_profile"].as_bool().unwrap_or(false),
                "{case}"
            );
            assert_eq!(d.vid_pid_text(), s(&w["vid_pid_text"]));
        }
    }
}

#[test]
fn result_texts_and_outcome_codes_match_python() {
    let g = golden();
    for row in g["result_text"].as_array().expect("rows") {
        let outcome = match row["outcome"].as_str().expect("outcome") {
            "ok" => Outcome::Ok,
            "restart" => Outcome::Restart,
            "not_found" => Outcome::NotFound,
            "declined" => Outcome::Declined,
            "failed" => Outcome::Failed,
            // The old program keeps any text; the Rust outcome is a closed set.
            _ => continue,
        };
        let result = ResetResult {
            code: opt_i64(&row["code"]),
            back_after: row["back_after"].as_f64(),
            detail: s(&row["detail"]),
            ..ResetResult::new("USB\\X", outcome)
        };
        assert_eq!(result.text(), s(&row["text"]), "{row}");
    }
    for row in g["outcome_codes"].as_array().expect("rows") {
        assert_eq!(outcome_of(opt_i64(&row[0])).as_str(), s(&row[1]), "{row}");
    }
}

struct ScriptedRunner<'a> {
    spec: &'a Value,
    sent: RefCell<Vec<Vec<String>>>,
    ran_at: &'a Cell<Option<Duration>>,
    clock: &'a FakeClock,
}

impl Runner for ScriptedRunner<'_> {
    fn run(&self, ids: &[String]) -> Result<Option<Vec<(String, i64)>>, RunError> {
        self.sent.borrow_mut().push(ids.to_vec());
        self.ran_at.set(Some(self.clock.get()));
        match self.spec[0].as_str().expect("kind") {
            "cancel" => Err(RunError::Cancelled),
            "timeout" => Err(RunError::Timeout("pnputil didn't finish in time".into())),
            "none" => Ok(None),
            _ => Ok(Some(
                self.spec[1]
                    .as_object()
                    .expect("codes")
                    .iter()
                    .map(|(k, v)| (k.clone(), v.as_i64().expect("code")))
                    .collect(),
            )),
        }
    }
}

#[test]
fn reset_matches_python_over_scripted_presence() {
    let g = golden();
    let scenarios = g["reset"].as_array().expect("scenarios");
    assert_eq!(scenarios.len(), 16);
    for sc in scenarios {
        let clock = FakeClock::new(1000);
        let ran_at: Cell<Option<Duration>> = Cell::new(None);
        let absent_before = strs(&sc["absent_before"]);
        let present_after = sc["present"].as_object().expect("present");
        let present = |instance: &str| -> bool {
            let key = instance.to_uppercase();
            let Some(ran) = ran_at.get() else {
                return !absent_before.contains(&key);
            };
            let Some(spans) = present_after.get(&key) else {
                return true;
            };
            let now = (clock.get() - ran).as_secs_f64();
            spans.as_array().expect("spans").iter().any(|span| {
                let from = span[0].as_f64().expect("from");
                let to = span[1].as_f64();
                from <= now && to.is_none_or(|to| now < to)
            })
        };
        let targets: Vec<Target> = sc["items"]
            .as_array()
            .expect("items")
            .iter()
            .map(|item| match item.as_str() {
                Some(id) => Target::id(id),
                None => Target {
                    usb_id: s(&item["usb_id"]),
                    hid_ids: strs(&item["hid_ids"]),
                },
            })
            .collect();
        let runner = ScriptedRunner {
            spec: &sc["runner"],
            sent: RefCell::new(Vec::new()),
            ran_at: &ran_at,
            clock: &clock,
        };
        let env = Env {
            clock: &clock,
            present: &present,
        };
        let results = reset(&targets, &runner, &env).expect("reset");
        let name = s(&sc["name"]);
        let want_sent: Vec<Vec<String>> = sc["sent"]
            .as_array()
            .expect("sent")
            .iter()
            .map(strs)
            .collect();
        assert_eq!(*runner.sent.borrow(), want_sent, "{name}");
        let want = sc["results"].as_array().expect("results");
        assert_eq!(results.len(), want.len(), "{name}");
        for (got, w) in results.iter().zip(want) {
            result_matches(got, w, &name);
        }
    }
}

/// The 10 s edge in the old program's float arithmetic. Started at 18_752_192 ns, `started + 10.0` is
/// 10.018752192000001 as a float while the clock after 100 polls reads 10.018752192: the old program
/// polls once more (10.1 s after the start), a device back at 10.05 s is seen, and its time is the
/// float difference. Values checked by running `device_reset._wait_back` on a clock with the same
/// nanosecond values.
#[test]
fn wait_back_uses_python_float_arithmetic_at_the_edge() {
    let started = Duration::from_nanos(18_752_192);
    for (back_at, want) in [
        (10_050_000_000u64, Some(10.100000000000001)),
        (10_150_000_000u64, None),
    ] {
        let clock = FakeClock {
            now: Mutex::new(started),
        };
        let present = |_: &str| clock.get() - started >= Duration::from_nanos(back_at);
        let env = Env {
            clock: &clock,
            present: &present,
        };
        assert_eq!(wait_back(&["X"], started, &env), want, "back at {back_at}");
    }
}

#[test]
fn batch_text_and_result_parsing_match_python() {
    let g = golden();
    let b = &g["batch_text"];
    let ids = strs(&b["ids"]);
    assert_eq!(
        batch_text(&ids, &s(&b["result_path"]), RESTART),
        s(&b["text"])
    );
    assert_eq!(
        batch_text(&["USB\\Q".to_owned()], "R.txt", "pnputil /remove-device"),
        s(&b["other_command"])
    );
    for case in g["parse_results"].as_array().expect("cases") {
        let ids = strs(&case["ids"]);
        let got = parse_results(&s(&case["text"]), &ids);
        let want: Vec<(String, i64)> = case["result"]
            .as_object()
            .expect("result")
            .iter()
            .map(|(k, v)| (k.clone(), v.as_i64().expect("code")))
            .collect();
        assert_eq!(got, want, "{case}");
    }
}

#[test]
fn run_batch_writes_the_script_and_reads_the_codes_back() {
    let g = golden();
    for case in g["run_batch"].as_array().expect("cases") {
        let ids = strs(&case["ids"]);
        let body = s(&case["body"]);
        let seen: RefCell<Option<(String, String)>> = RefCell::new(None);
        let launch = |script: &str, folder: &str| -> Result<(), RunError> {
            // The script as the ANSI file holds it, read back with its result path blanked.
            let bytes = std::fs::read(script).expect("script");
            let text = String::from_utf8_lossy(&bytes).into_owned();
            *seen.borrow_mut() = Some((text, folder.to_owned()));
            let result = format!("{folder}\\result.txt");
            let mut file = std::fs::OpenOptions::new()
                .append(true)
                .open(result)
                .expect("result file");
            std::io::Write::write_all(&mut file, body.as_bytes()).expect("write");
            Ok(())
        };
        let got = run_batch(&ids, &launch, RESTART).expect("run_batch");
        let (script_text, folder) = seen.borrow().clone().expect("launched");
        let leaf = folder.rsplit('\\').next().expect("leaf").to_owned();
        assert!(leaf.starts_with(&s(&case["folder_prefix"])), "{leaf}");
        assert_eq!(
            leaf.len() as i64,
            case["folder_name_length"].as_i64().expect("len")
        );
        assert!(!std::path::Path::new(&folder).exists(), "folder removed");
        let want: Vec<(String, i64)> = case["result"]
            .as_object()
            .expect("result")
            .iter()
            .map(|(k, v)| (k.clone(), v.as_i64().expect("code")))
            .collect();
        assert_eq!(got, want, "{case}");
        // The ANSI bytes of these ids read back as the same text here (code page 1252 or
        // UTF-8 differ only for non-ASCII ids): compare the ASCII-only shape exactly.
        if ids.iter().all(|i| i.is_ascii()) {
            let blank = script_text.replace(&format!("{folder}\\result.txt"), "<result>");
            assert_eq!(blank, s(&case["script"]), "{case}");
        }
    }
}

#[test]
fn a_launcher_that_fails_still_removes_the_folder() {
    let seen: RefCell<String> = RefCell::new(String::new());
    let launch = |_script: &str, folder: &str| -> Result<(), RunError> {
        *seen.borrow_mut() = folder.to_owned();
        Err(RunError::Os("boom".into()))
    };
    let err = run_batch(&["USB\\A".to_owned()], &launch, RESTART).expect_err("failed");
    assert_eq!(err, RunError::Os("boom".into()));
    assert!(!std::path::Path::new(&*seen.borrow()).exists());
}

#[test]
fn the_real_runner_and_launcher_refuse_under_test() {
    let refused = ElevatedRunner.run(&["USB\\A".to_owned()]);
    assert!(matches!(refused, Err(RunError::Blocked(_))), "{refused:?}");
    assert!(matches!(
        elevated_launch("x.cmd", "."),
        Err(RunError::Blocked(_))
    ));
}

#[test]
fn the_real_presence_check_says_no_to_an_id_that_does_not_exist() {
    // Read only: cfgmgr32 looks the id up and finds nothing.
    assert!(!real_present(
        "USB\\VID_FFFF&PID_FFFF\\GREMLIN_TEST_NO_SUCH_DEVICE"
    ));
}

struct FakeProcesses(Vec<process_paths::Program>);

impl ProcessSource for FakeProcesses {
    fn processes(
        &self,
        wanted: Option<&std::collections::HashSet<String>>,
    ) -> Vec<process_paths::Program> {
        self.0
            .iter()
            .filter(|(p, _)| process_paths::is_wanted(&process_paths::nt_basename(p), wanted))
            .cloned()
            .collect()
    }
}

#[test]
fn running_listed_games_matches_python() {
    let g = golden();
    let source = FakeProcesses(
        [
            r"C:\Games\Sim.exe",
            r"C:\Other\Sim.exe",
            r"c:\games\SIM.EXE",
            r"C:\Games\Race.exe",
            r"D:\x\y.exe",
        ]
        .iter()
        .map(|p| ((*p).to_owned(), None))
        .collect(),
    );
    for case in g["running_listed_games"].as_array().expect("cases") {
        let games: Vec<String> = case["games"]
            .as_array()
            .expect("games")
            .iter()
            .map(|g| {
                g.as_str()
                    .map_or_else(|| s(g.get("path").unwrap_or(&Value::Null)), str::to_owned)
            })
            .collect();
        let games: Vec<&str> = games.iter().map(String::as_str).collect();
        assert_eq!(
            running_listed_games(&games, &source),
            strs(&case["result"]),
            "{case}"
        );
    }
}

// ------------------------------------------------------------------ the log

#[derive(Default)]
struct Recorder {
    log: RefCell<Vec<(String, String)>>,
    trace: RefCell<Vec<(String, bool)>>,
    written: Cell<u32>,
    tracing: bool,
    wants: Option<Result<bool, String>>,
    fail_write: bool,
}

impl ReportEnv for Recorder {
    fn info(&self, text: &str) {
        self.log.borrow_mut().push(("INFO".into(), text.to_owned()));
    }
    fn warning(&self, text: &str) {
        self.log
            .borrow_mut()
            .push(("WARNING".into(), text.to_owned()));
    }
    fn tracing(&self) -> bool {
        self.tracing
    }
    fn trace_hidhide(&self, text: &str, warning: bool) {
        self.trace.borrow_mut().push((text.to_owned(), warning));
    }
    fn tester_wants_expected(&self) -> Result<bool, String> {
        self.wants.clone().unwrap_or(Ok(false))
    }
    fn write_expected(&self) -> Result<(), String> {
        if self.fail_write {
            return Err("boom write".into());
        }
        self.written.set(self.written.get() + 1);
        Ok(())
    }
}

fn logged_of(v: &Value) -> LoggedResult {
    LoggedResult {
        usb_id: s(&v["usb_id"]),
        name: None,
        outcome: s(&v["outcome"]),
        code: opt_i64(&v["code"]),
        back_after: v["back_after"].as_f64(),
        text: v["text"]
            .as_str()
            .filter(|t| !t.is_empty())
            .map(str::to_owned),
    }
}

#[test]
fn outcome_text_matches_python_for_any_kind_of_result() {
    let g = golden();
    let rows = g["outcome_text"].as_array().expect("rows");
    assert_eq!(rows.len(), 15);
    for row in rows {
        let result = LoggedResult {
            text: row["text"].as_str().map(str::to_owned),
            outcome: row["outcome"].as_str().unwrap_or_default().to_owned(),
            code: opt_i64(&row["code"]),
            back_after: row["back_after"].as_f64(),
            ..LoggedResult::default()
        };
        assert_eq!(outcome_text(&result), s(&row["result"]), "{row}");
    }
}

fn device(usb: &str, name: &str, windows_name: &str) -> ResetDevice {
    ResetDevice {
        name: name.to_owned(),
        windows_name: windows_name.to_owned(),
        ..ResetDevice::new(usb)
    }
}

#[test]
fn the_report_logs_traces_and_updates_the_tester_as_python_does() {
    let g = golden();
    let devices = vec![
        device("USB\\A", "Pad A", "Win A"),
        device("USB\\B", "", "Win B"),
        device("USB\\C", "", ""),
    ];
    let cases = g["report"].as_array().expect("cases");
    assert_eq!(cases.len(), 7);
    for case in cases {
        let fail = case["fail"].as_str();
        let env = Recorder {
            tracing: case["tracing"].as_bool().expect("t") && case["ticked"].as_bool().expect("k"),
            wants: Some(if fail == Some("running") {
                Err("boom running".into())
            } else {
                Ok(case["tester_running"].as_bool().expect("r")
                    || case["expected_exists"].as_bool().expect("x"))
            }),
            fail_write: fail == Some("write"),
            ..Recorder::default()
        };
        let results: Vec<LoggedResult> = case["results"]
            .as_array()
            .expect("results")
            .iter()
            .map(logged_of)
            .collect();
        let shown: &[ResetDevice] = if case["with_devices"].as_bool().expect("w") {
            &devices
        } else {
            &[]
        };
        report(&results, shown, &env);
        let want_log: Vec<(String, String)> = case["log"]
            .as_array()
            .expect("log")
            .iter()
            .map(|l| (s(&l[0]), s(&l[1])))
            .collect();
        assert_eq!(*env.log.borrow(), want_log, "{case}");
        let want_trace: Vec<(String, bool)> = case["trace"]
            .as_array()
            .expect("trace")
            .iter()
            .map(|l| (s(&l[0]), l[1].as_bool().expect("warning")))
            .collect();
        assert_eq!(*env.trace.borrow(), want_trace, "{case}");
        assert_eq!(
            i64::from(env.written.get()),
            case["written"].as_i64().expect("n"),
            "{case}"
        );
    }
}

#[test]
fn report_back_matches_python() {
    let g = golden();
    for case in g["report_back"].as_array().expect("cases") {
        let env = Recorder::default();
        report_back(
            &device(
                &s(&case["usb_id"]),
                &s(&case["name"]),
                &s(&case["windows_name"]),
            ),
            &env,
        );
        let want: Vec<(String, String)> = case["log"]
            .as_array()
            .expect("log")
            .iter()
            .map(|l| (s(&l[0]), s(&l[1])))
            .collect();
        assert_eq!(*env.log.borrow(), want, "{case}");
    }
}

#[test]
fn a_script_the_ansi_page_cannot_hold_still_removes_the_folder() {
    // Regression (J1-G-1): the folder was left behind here; it is removed now.
    let made: RefCell<Option<PathBuf>> = RefCell::new(None);
    let maker = || {
        let folder = make_work_folder()?;
        *made.borrow_mut() = Some(folder.clone());
        Ok(folder)
    };
    let launched = Cell::new(false);
    let launch = |_script: &str, _folder: &str| -> Result<(), RunError> {
        launched.set(true);
        Ok(())
    };
    let ids = ["USB\\\u{1F600}".to_owned()];
    let err = run_batch_in(&maker, &ids, &launch, RESTART).expect_err("encode");
    assert!(
        matches!(err, RunError::Os(ref t) if t == "the device name has a character Windows can't use here"),
        "{err:?}"
    );
    assert!(!launched.get());
    let folder = made.borrow().clone().expect("folder made");
    assert!(!folder.exists(), "{folder:?}");
}

/// Question 22 a: a work folder Windows refuses shows a plain reason and the folder's name,
/// never the API name, the Windows sentence or an "os error" number.
#[test]
fn a_refused_work_folder_shows_plain_words() {
    let folder = PathBuf::from("C:\\Users\\x\\Temp\\gremlin_reset_abc12345");
    for code in [5, 3, 112] {
        let text = folder_error(code, &folder);
        assert!(text.contains("gremlin_reset_abc12345"), "{text}");
        for bad in ["Errno", "WinError", "os error", "CreateDirectory", "Users"] {
            assert!(!text.contains(bad), "{text}");
        }
    }
}
