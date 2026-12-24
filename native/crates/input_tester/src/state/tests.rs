// SPDX-License-Identifier: GPL-3.0-only

//! The tester core on a fake reader, a fake clock and temporary folders: nothing real is
//! read, no window, no Qt.

use super::*;
use crate::devices::{Handle, HidDevice, HidSkip, OpenResult};
use crate::timefmt::from_parts;
use std::sync::Mutex;

#[derive(Default)]
struct Shared {
    seen: Vec<SeenDevice>,
    values: HashMap<String, LiveValues>,
    hid: Vec<HidDevice>,
    skips: Vec<HidSkip>,
    opens: Vec<OpenResult>,
    steam: bool,
    monotonic: f64,
    now: LocalMicros,
    started: Vec<Vec<String>>,
    start_fails: bool,
    quit: u32,
    clipboard: Vec<String>,
    opened: Vec<PathBuf>,
}

type Fake = Arc<Mutex<Shared>>;

struct FakeReader(Fake);

impl DeviceReader for FakeReader {
    fn snapshot(&mut self) -> Result<Vec<SeenDevice>, String> {
        Ok(self.0.lock().map(|s| s.seen.clone()).unwrap_or_default())
    }
    fn poll(&mut self, device: &SeenDevice) -> Result<LiveValues, String> {
        Ok(self
            .0
            .lock()
            .ok()
            .and_then(|s| s.values.get(&device.key).cloned())
            .unwrap_or_default())
    }
    fn hid_scan(&mut self) -> (Vec<HidDevice>, Vec<HidSkip>) {
        self.0
            .lock()
            .map(|s| (s.hid.clone(), s.skips.clone()))
            .unwrap_or_default()
    }
    fn open_results(&self) -> Vec<OpenResult> {
        self.0.lock().map(|s| s.opens.clone()).unwrap_or_default()
    }
    fn steam_running(&mut self) -> bool {
        self.0.lock().is_ok_and(|s| s.steam)
    }
}

fn with<R>(fake: &Fake, f: impl FnOnce(&mut Shared) -> R) -> R {
    let mut guard = fake.lock().unwrap_or_else(|e| e.into_inner());
    f(&mut guard)
}

fn stick(key: &str, name: &str, guid: &str) -> SeenDevice {
    SeenDevice {
        key: key.to_owned(),
        kind: Kind::DirectInput,
        name: name.to_owned(),
        vid: 0x044F,
        pid: 0x0402,
        guid: guid.to_owned(),
        axes: 2,
        buttons: 3,
        hats: 1,
        axis_ids: vec![1, 2],
        pad: 0,
        instance_id: String::new(),
        handle: Handle(None),
    }
}

fn values(x: f64, button: bool) -> LiveValues {
    LiveValues {
        axes: vec![x, 0.0],
        buttons: vec![button, false, false],
        hats: vec![-1],
    }
}

fn folder(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("tester-state-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap_or_default();
    dir
}

fn deps(fake: &Fake, exe_dir: &Path) -> Deps {
    let (c1, c2, c3, c4, c5, c6) = (
        Arc::clone(fake),
        Arc::clone(fake),
        Arc::clone(fake),
        Arc::clone(fake),
        Arc::clone(fake),
        Arc::clone(fake),
    );
    Deps {
        reader: Box::new(FakeReader(Arc::clone(fake))),
        clock: Box::new(move || with(&c1, |s| s.monotonic)),
        now: Arc::new(move || with(&c2, |s| s.now)),
        offset_at_utc: Arc::new(|_| 0),
        starter: Box::new(move |args| {
            with(&c3, |s| {
                if s.start_fails {
                    return Err(std::io::Error::other("no way"));
                }
                s.started.push(args.to_vec());
                Ok(())
            })
        }),
        quit_app: Box::new(move || with(&c4, |s| s.quit += 1)),
        open_folder: Box::new(move |p| {
            with(&c5, |s| s.opened.push(p.to_path_buf()));
            true
        }),
        clipboard: Box::new(move |t| with(&c6, |s| s.clipboard.push(t.to_owned()))),
        argv: vec![
            "C:\\Tester\\gremlin_input_tester.exe".to_owned(),
            "--gremlin-dir".to_owned(),
            "X".to_owned(),
        ],
        exe: "C:\\Tester\\gremlin_input_tester.exe".to_owned(),
        exe_dir: exe_dir.to_path_buf(),
        cwd: exe_dir.to_path_buf(),
    }
}

fn fake() -> Fake {
    let fake = Fake::default();
    with(&fake, |s| {
        s.now = from_parts(2026, 12, 11, 9, 0, 0, 0);
        s.seen = vec![
            stick("di:{A}", "Left Stick", "{A}"),
            stick("di:{B}", "Right Stick", "{B}"),
        ];
        s.values.insert("di:{A}".to_owned(), values(0.0, false));
        s.values.insert("di:{B}".to_owned(), values(0.0, false));
    });
    fake
}

/// Moves a file's modified time on, so a poll sees it changed whatever the file system's
/// time resolution.
fn bump_mtime(path: &Path) {
    if let Ok(file) = std::fs::OpenOptions::new().write(true).open(path) {
        if let Ok(modified) = file.metadata().and_then(|m| m.modified()) {
            let _ = file.set_modified(modified + std::time::Duration::from_secs(5));
        }
    }
}

fn write_expected(dir: &Path, text: &str) {
    let tester = dir.join("tester");
    std::fs::create_dir_all(&tester).unwrap_or_default();
    std::fs::write(tester.join("expected.json"), text).unwrap_or_default();
}

const EXPECTED: &str = r#"{"written": "2026-12-11T08:59:00",
 "hidhide": {"present": true, "cloak": true, "mode": "block", "tester_on_list": true, "apps": []},
 "sticks": [{"name": "Left", "windows_name": "Left Stick", "guid": "{A}", "vid": 1103, "pid": 1026, "expect": "visible"},
            {"name": "Right", "windows_name": "Right Stick", "guid": "{B}", "vid": 1103, "pid": 1026, "expect": "hidden"}]}"#;

fn log_texts(core: &TesterCore) -> Vec<String> {
    core.log
        .lines()
        .iter()
        .map(|l| l[14..].to_owned())
        .collect()
}

#[test]
fn a_plain_start_logs_and_shows_every_device_without_a_verdict() {
    let fake = fake();
    let exe_dir = folder("plain");
    let mut core = TesterCore::new(None, None, deps(&fake, &exe_dir));
    assert!(!core.compare_mode());
    assert_eq!(core.verdict(), "none");
    assert_eq!(core.verdict_text(), "");
    assert_eq!(core.rows().as_array().map(Vec::len), Some(2));
    // The first live device is selected (the smallest key).
    assert_eq!(core.selected_key(), "di:{A}");
    let lines = log_texts(&core);
    assert_eq!(
        lines[0],
        "Started · C:\\Tester\\gremlin_input_tester.exe · not opened from Gremlin-Platforms (this log is kept in the window only)"
    );
    assert!(lines.contains(&"Result: no comparison · 2 devices".to_owned()));
    // Nothing is written anywhere in plain mode.
    assert!(!exe_dir.join("tester").exists());
    assert_eq!(
        core.log_note(),
        "This log is kept in this window only, because the tester wasn't opened from Gremlin-Platforms."
    );
    assert_eq!(
        core.log_status(),
        format!(
            "Tester log (in this window) · {} lines",
            core.log_shown.len()
        )
    );
    assert!(core.take_signals().contains(&Signal::RowsChanged));
    assert_eq!(
        core.status_line(),
        "This window sees 2 joysticks · 0 Xbox controllers · 0 game devices · updating 62 times a second"
    );
    let _ = std::fs::remove_dir_all(&exe_dir);
}

#[test]
fn a_relative_or_missing_gremlin_dir_means_plain_mode() {
    assert_eq!(valid_gremlin_dir(None), None);
    assert_eq!(valid_gremlin_dir(Some("")), None);
    assert_eq!(valid_gremlin_dir(Some("relative\\dir")), None);
    let dir = folder("valid");
    assert_eq!(valid_gremlin_dir(dir.to_str()), Some(dir.clone()));
    assert_eq!(
        valid_gremlin_dir(Some(dir.join("nope").to_str().unwrap_or(""))),
        None
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_compared_start_writes_result_json_once_per_change() {
    let fake = fake();
    let dir = folder("compare");
    write_expected(&dir, EXPECTED);
    let mut core = TesterCore::new(dir.to_str(), dir.to_str(), deps(&fake, &dir));
    assert!(core.compare_mode());
    // Right Stick should be hidden but is seen: a problem.
    assert_eq!(core.verdict(), "fail");
    assert_eq!(core.verdict_text(), "✗ Problem:");
    assert_eq!(
        core.summary(),
        "programs can see 1 stick that should be hidden"
    );
    let result_path = dir.join("tester").join("result.json");
    let first = std::fs::read_to_string(&result_path).unwrap_or_default();
    assert!(first.contains("\"verdict\": \"fail\""));
    assert!(first.contains("\"written\": \"2026-12-11T09:00:00\""));
    let lines = log_texts(&core);
    assert!(lines.contains(&"Gremlin-Platforms' expected devices (written 08:59:00)".to_owned()));
    assert!(lines.contains(
        &"HidHide (from Gremlin-Platforms): cloak on · Block list · this tester is on the list"
            .to_owned()
    ));
    assert!(lines.iter().any(|l| l.starts_with("⚠ Result: ✗ Problem:")));
    // The tester log file got the same lines.
    let file = std::fs::read_to_string(dir.join("tester").join("tester.log")).unwrap_or_default();
    assert!(file.contains("  Started · "));
    // Nothing changed: a poll writes nothing new.
    with(&fake, |s| s.now = from_parts(2026, 12, 11, 9, 5, 0, 0));
    core.check_changes();
    assert_eq!(
        std::fs::read_to_string(&result_path).unwrap_or_default(),
        first
    );
    // The stick goes away: the verdict changes and result.json is rewritten.
    with(&fake, |s| s.seen.truncate(1));
    core.check_changes();
    assert_eq!(core.verdict(), "pass");
    assert_eq!(core.summary(), "(1 hidden · 1 shown)");
    let second = std::fs::read_to_string(&result_path).unwrap_or_default();
    assert!(second.contains("\"verdict\": \"pass\""));
    assert!(second.contains("\"written\": \"2026-12-11T09:05:00\""));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn an_unreadable_expected_file_is_named_once() {
    let fake = fake();
    let dir = folder("broken");
    write_expected(&dir, "{ nope");
    let mut core = TesterCore::new(dir.to_str(), dir.to_str(), deps(&fake, &dir));
    assert!(!core.compare_mode());
    let count = |core: &TesterCore| {
        log_texts(core)
            .iter()
            .filter(|l| l.contains("expected.json) can't be read"))
            .count()
    };
    assert_eq!(count(&core), 1);
    core.check_changes();
    core.refresh();
    assert_eq!(count(&core), 1);
    // A good file is then read, and the change is logged as a change.
    write_expected(&dir, EXPECTED);
    bump_mtime(&dir.join("tester").join("expected.json"));
    core.check_changes();
    assert!(core.compare_mode());
    assert!(log_texts(&core)
        .iter()
        .any(|l| l.starts_with("Gremlin-Platforms' expected devices changed (written ")));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_missing_expected_file_is_a_warning() {
    let fake = fake();
    let dir = folder("missing");
    let core = TesterCore::new(dir.to_str(), dir.to_str(), deps(&fake, &dir));
    assert!(core
        .log
        .lines()
        .iter()
        .any(|l| l.ends_with("⚠ Gremlin-Platforms' expected devices file (expected.json) wasn't found, so the devices are shown without a verdict.")));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn hidhide_changed_after_the_start_shows_the_restart_banner() {
    let fake = fake();
    let dir = folder("stale");
    write_expected(
        &dir,
        r#"{"written": "2026-12-11T09:00:30", "hidhide_changed_at": "2026-12-11T09:00:30", "hidhide_change": "cloak"}"#,
    );
    let mut core = TesterCore::new(dir.to_str(), dir.to_str(), deps(&fake, &dir));
    assert_eq!(
        core.stale_banner(),
        "HidHide changed after this tester started (cloak, 09:00:30). HidHide only checks devices when they're opened, so what you see may be out of date."
    );
    assert!(core.take_signals().contains(&Signal::StaleChanged));
    assert!(log_texts(&core).contains(&"⚠ HidHide changed after this tester started (cloak 09:00:30): restart to see the current result".to_owned()));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn live_values_activity_and_follow_input() {
    let fake = fake();
    let dir = folder("follow");
    let mut core = TesterCore::new(None, None, deps(&fake, &dir));
    core.take_signals();
    // Nothing moved: nothing is active.
    core.tick();
    assert_eq!(core.activity().get("di:{A}"), Some(&Value::Bool(false)));
    // Right Stick's button goes down: it becomes active and is followed.
    with(&fake, |s| {
        s.monotonic = 10.0;
        s.values.insert("di:{B}".to_owned(), values(0.0, true));
    });
    core.tick();
    assert_eq!(core.selected_key(), "di:{B}");
    assert_eq!(core.activity().get("di:{B}"), Some(&Value::Bool(true)));
    assert_eq!(core.buttons(), json!([true, false, false]));
    assert_eq!(core.hats(), json!([-1]));
    let signals = core.take_signals();
    assert!(signals.contains(&Signal::InputFollowed("di:{B}".to_owned())));
    assert!(signals.contains(&Signal::ActivityChanged));
    // Left Stick moves within the 1 s hold: not followed. After it: followed.
    with(&fake, |s| {
        s.monotonic = 10.5;
        s.values.insert("di:{A}".to_owned(), values(0.9, false));
    });
    core.tick();
    assert_eq!(core.selected_key(), "di:{B}");
    with(&fake, |s| {
        s.monotonic = 12.0;
        s.values.insert("di:{A}".to_owned(), values(-0.9, false));
    });
    core.tick();
    assert_eq!(core.selected_key(), "di:{A}");
    assert_eq!(
        core.axes(),
        json!([{"label": "X", "value": -0.9}, {"label": "Y", "value": 0.0}])
    );
    // Activity ends 0.3 s after the last change.
    with(&fake, |s| s.monotonic = 12.4);
    core.tick();
    assert_eq!(core.activity().get("di:{A}"), Some(&Value::Bool(false)));
    // Small noise never switches; neither does the All devices view or turning it off.
    with(&fake, |s| {
        s.monotonic = 20.0;
        s.values.insert("di:{B}".to_owned(), values(0.04, true));
    });
    core.tick();
    assert_eq!(core.selected_key(), "di:{A}");
    core.set_all_devices_shown(true);
    with(&fake, |s| {
        s.monotonic = 30.0;
        s.values.insert("di:{B}".to_owned(), values(0.9, true));
    });
    core.tick();
    assert_eq!(core.selected_key(), "di:{A}");
    core.set_all_devices_shown(false);
    core.set_follow_input(false);
    with(&fake, |s| {
        s.monotonic = 40.0;
        s.values.insert("di:{B}".to_owned(), values(-0.9, true));
    });
    core.tick();
    assert_eq!(core.selected_key(), "di:{A}");
    assert_eq!(core.all_devices().as_array().map(Vec::len), Some(2));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn selecting_a_row_changes_the_values_shown() {
    let fake = fake();
    let dir = folder("select");
    let mut core = TesterCore::new(None, None, deps(&fake, &dir));
    core.take_signals();
    core.set_selected_key("di:{B}");
    assert_eq!(core.selected()["name"], "Right Stick");
    assert_eq!(core.selected()["axisCount"], 2);
    assert_eq!(
        core.take_signals(),
        [Signal::SelectedChanged, Signal::LiveChanged]
    );
    core.set_selected_key("di:{B}");
    assert!(core.take_signals().is_empty());
    core.set_selected_key("nope");
    assert_eq!(core.selected(), json!({}));
    assert_eq!(core.axes(), json!([]));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn open_results_are_logged_once_each() {
    let fake = fake();
    let dir = folder("opens");
    with(&fake, |s| {
        s.opens = vec![
            OpenResult {
                kind: "hid".into(),
                name: "Stick".into(),
                instance: "\\\\?\\hid#a".into(),
                ok: false,
                code: 5,
                text: "access denied (5)".into(),
                left_out: String::new(),
            },
            OpenResult {
                kind: "hid".into(),
                name: String::new(),
                instance: "\\\\?\\hid#b".into(),
                ok: true,
                code: 0,
                text: "ok".into(),
                left_out: "not a game device (usage page 0x0001, usage 0x0006)".into(),
            },
            OpenResult {
                kind: "hid".into(),
                name: "Odd".into(),
                instance: "\\\\?\\hid#c".into(),
                ok: false,
                code: 32,
                text: "error 32: busy".into(),
                left_out: String::new(),
            },
            OpenResult {
                kind: "directinput".into(),
                name: "Left Stick".into(),
                instance: "{A}".into(),
                ok: true,
                code: 0,
                text: "values read ok".into(),
                left_out: String::new(),
            },
        ];
    });
    let mut core = TesterCore::new(None, None, deps(&fake, &dir));
    core.refresh();
    let lines = log_texts(&core);
    assert!(lines.contains(&"HID Stick \\\\?\\hid#a · open → access denied (5): refused, HidHide is hiding it from this program".to_owned()));
    assert!(lines.contains(&"HID \\\\?\\hid#b · open → ok · left out: not a game device (usage page 0x0001, usage 0x0006)".to_owned()));
    assert!(lines.contains(&"⚠ HID Odd \\\\?\\hid#c · open → error 32: busy".to_owned()));
    assert!(lines.contains(&"DirectInput Left Stick · listed · values read ok".to_owned()));
    // A refusal by HidHide is not a warning; the same results are not logged twice.
    assert!(!lines.iter().any(|l| l.starts_with("⚠ HID Stick")));
    assert_eq!(lines.iter().filter(|l| l.contains("hid#a")).count(), 1);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn hid_lists_and_skips() {
    let fake = fake();
    let dir = folder("hid");
    with(&fake, |s| {
        s.hid = vec![HidDevice {
            path: "p".into(),
            vid: 0x044F,
            pid: 0x0402,
            name: "Warthog".into(),
        }];
        s.skips = vec![
            HidSkip {
                path: "a".into(),
                name: String::new(),
                vid: 0,
                pid: 0,
                reason: "access denied (5)".into(),
                code: 5,
            },
            HidSkip {
                path: "b".into(),
                name: "Kbd".into(),
                vid: 0x1,
                pid: 0x2,
                reason: "not a game device (usage page 0x0001, usage 0x0006)".into(),
                code: 0,
            },
        ];
    });
    let core = TesterCore::new(None, None, deps(&fake, &dir));
    assert_eq!(
        core.hid_devices(),
        json!([{"path": "p", "vid": "044F", "pid": "0402", "name": "Warthog"}])
    );
    let skipped = core.hid_skipped();
    assert_eq!(
        skipped[0]["label"],
        "left out: access denied (hidden from this program)"
    );
    assert_eq!(skipped[0]["vid"], "");
    assert_eq!(skipped[0]["denied"], true);
    assert_eq!(
        skipped[1]["label"],
        "left out: not a game device (usage page 0x0001, usage 0x0006)"
    );
    assert_eq!(skipped[1]["pid"], "0002");
    assert!(core.status_line().contains("1 game device ·"));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn the_logs_tab_switches_sources_finds_and_filters() {
    let fake = fake();
    let dir = folder("logs");
    write_expected(&dir, EXPECTED);
    let logs = dir.join("logs");
    std::fs::create_dir_all(&logs).unwrap_or_default();
    std::fs::write(
        logs.join("trace.log"),
        "2026-12-11 08:00:00 INFO one\n2026-12-11 08:00:01 WARNING two\n2026-12-11 08:00:02 INFO Three\n",
    )
    .unwrap_or_default();
    let mut core = TesterCore::new(dir.to_str(), dir.to_str(), deps(&fake, &dir));
    assert_eq!(core.log_source(), "tester");
    let sources = core.log_sources();
    assert_eq!(sources.as_array().map(Vec::len), Some(4));
    assert_eq!(sources[1]["exists"], true);
    assert_eq!(sources[2]["exists"], false);
    // Unknown and same sources change nothing.
    core.take_signals();
    core.set_log_source("nope");
    core.set_log_source("tester");
    assert!(core.take_signals().is_empty());
    core.set_log_source("trace");
    assert_eq!(core.log_lines().as_array().map(Vec::len), Some(3));
    assert_eq!(core.log_lines()[0]["time"], "08:00:00");
    assert_eq!(core.log_lines()[1]["warn"], true);
    assert_eq!(core.log_status(), "trace.log 92 bytes · 3 lines");
    assert!(core.take_signals().contains(&Signal::LogSourcesChanged));
    // Find (case-insensitive), step with wrap-around.
    core.set_log_find("THREE");
    assert_eq!(core.log_find_count(), 1);
    assert_eq!(core.log_find_pos(), 2);
    assert_eq!(core.find_next(), 2);
    core.set_log_find("r");
    assert_eq!(core.log_find_count(), 2);
    assert_eq!(core.log_find_pos(), 1);
    assert_eq!(core.find_next(), 2);
    assert_eq!(core.find_next(), 1);
    assert_eq!(core.find_previous(), 2);
    // Only warnings.
    core.set_log_find("");
    core.set_log_warnings_only(true);
    assert_eq!(core.log_lines().as_array().map(Vec::len), Some(1));
    core.set_log_warnings_only(false);
    // A missing file says so.
    core.set_log_source("system");
    assert_eq!(core.log_lines(), json!([]));
    assert_eq!(
        core.log_note(),
        format!("{} wasn't found.", logs.join("system.log").display())
    );
    assert_eq!(core.log_folder(), logs.display().to_string());
    assert!(core.open_log_folder() || !logs.is_dir());
    // Copy takes what is shown.
    core.set_log_source("trace");
    assert_eq!(
        core.copy_log(),
        "08:00:00  INFO one\n08:00:01  WARNING two\n08:00:02  INFO Three\n"
    );
    with(&fake, |s| assert_eq!(s.clipboard.len(), 1));
    let _ = std::fs::remove_dir_all(&dir);
}

/// 02 S115 (tour T28, picture 8): the Logs tab's status for tester.log no longer says "(one
/// older copy kept)": how many copies are kept is a Gremlin-Platforms setting (01 S248), which
/// the tab points to instead. Fails on the old text.
#[test]
fn the_tester_log_status_names_no_fixed_number_of_copies() {
    let fake = fake();
    let dir = folder("status");
    write_expected(&dir, EXPECTED);
    let core = TesterCore::new(dir.to_str(), dir.to_str(), deps(&fake, &dir));
    assert_eq!(core.log_source(), "tester");
    let status = core.log_status();
    assert!(!status.contains("older copy"), "{status}");
    // The whole line: the file's name, its size against the 1 MB limit, the lines shown. The
    // pointer to Options > Logs is the tab's own line (qml/tester/LogsView.qml, checked by
    // test_debug_menu_log_files.py), not this status.
    let lines = core.log_lines().as_array().map_or(0, Vec::len);
    let size = logfiles::size_text(core.log_tail.size);
    assert_eq!(status, format!("tester.log {size} of 1 MB · {lines} lines"));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn follow_reloads_a_changed_file_and_the_tester_log_follows_itself() {
    let fake = fake();
    let dir = folder("follow-log");
    write_expected(&dir, EXPECTED);
    let mut core = TesterCore::new(dir.to_str(), dir.to_str(), deps(&fake, &dir));
    let before = core.log_lines().as_array().map_or(0, Vec::len);
    // A new tester line shows at once while the tester log is followed.
    core.refresh();
    core.check_changes();
    with(&fake, |s| s.seen.truncate(1));
    core.check_changes();
    let after = core.log_lines().as_array().map_or(0, Vec::len);
    assert!(after > before);
    // With Follow off the view stays until Follow is turned on again.
    core.set_log_follow(false);
    let frozen = core.log_lines().as_array().map_or(0, Vec::len);
    with(&fake, |s| s.seen.clear());
    core.check_changes();
    assert_eq!(core.log_lines().as_array().map_or(0, Vec::len), frozen);
    core.set_log_follow(true);
    assert!(core.log_lines().as_array().map_or(0, Vec::len) > frozen);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn restart_starts_the_same_program_then_quits() {
    let fake = fake();
    let dir = folder("restart");
    let mut core = TesterCore::new(None, None, deps(&fake, &dir));
    core.restart_tester();
    with(&fake, |s| {
        assert_eq!(
            s.started,
            vec![vec![
                "C:\\Tester\\gremlin_input_tester.exe".to_owned(),
                "--gremlin-dir".to_owned(),
                "X".to_owned()
            ]]
        );
        assert_eq!(s.quit, 1);
        s.start_fails = true;
    });
    core.restart_tester();
    with(&fake, |s| assert_eq!(s.quit, 1));
    assert!(log_texts(&core).contains(&"⚠ The tester couldn't restart: no way".to_owned()));
    assert_eq!(
        restart_args(&["x.exe".to_owned(), "--a".to_owned()], "t.exe"),
        ["t.exe", "--a"]
    );
    assert_eq!(restart_args(&[], "t.exe"), ["t.exe"]);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn copying_the_result_and_the_path() {
    let fake = fake();
    let dir = folder("copy");
    let mut core = TesterCore::new(None, None, deps(&fake, &dir));
    let text = core.copy_result();
    assert!(text.starts_with("Gremlin-Platforms Input Tester: No comparison\n"));
    core.copy_path();
    with(&fake, |s| {
        assert_eq!(
            s.clipboard,
            vec![text, "C:\\Tester\\gremlin_input_tester.exe".to_owned()]
        );
    });
    assert_eq!(core.version(), "1.0");
    assert_eq!(core.exe_path(), "C:\\Tester\\gremlin_input_tester.exe");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn steam_started_later_changes_the_warning() {
    let fake = fake();
    let dir = folder("steam");
    write_expected(
        &dir,
        r#"{"written": "2026-12-11T08:59:00", "hidhide": {"present": true, "cloak": true, "mode": "block", "apps": []}}"#,
    );
    let mut core = TesterCore::new(dir.to_str(), dir.to_str(), deps(&fake, &dir));
    assert_eq!(core.steam_warning(), "");
    with(&fake, |s| s.steam = true);
    core.check_changes();
    assert_eq!(core.steam_warning(), crate::compare::STEAM_LINE);
    let _ = std::fs::remove_dir_all(&dir);
}

// 02 S106, S107, S116 (question 14 a, D-TESTERLOG): a tester opened with a moved data folder
// (`--tester-root`) compares against `<data folder>\tester\expected.json` and writes
// result.json and tester.log there; the Logs tab lists the program's logs from the user
// folder (`--gremlin-dir`); nothing goes to the user folder's `tester\`.
// Fails on the old code: the core took one folder, `--gremlin-dir` (does not compile), and
// read and wrote `tester\` under it.
#[test]
fn a_moved_data_folder_keeps_the_testers_files_there() {
    let fake = fake();
    let dir = folder("moved");
    let (user, data) = (dir.join("user"), dir.join("moved data"));
    std::fs::create_dir_all(&user).unwrap_or_default();
    write_expected(&data, EXPECTED);
    let core = TesterCore::new(user.to_str(), data.to_str(), deps(&fake, &dir));
    assert!(core.compare_mode());
    assert_eq!(core.verdict(), "fail");
    let tester = data.join("tester");
    let result = std::fs::read_to_string(tester.join("result.json")).unwrap_or_default();
    assert!(result.contains("\"verdict\": \"fail\""), "{result}");
    let log = std::fs::read_to_string(tester.join("tester.log")).unwrap_or_default();
    assert!(log.contains("  Started · "), "{log}");
    assert!(!user.join("tester").exists(), "nothing in the user folder");
    let path = |id: &str| {
        core.log_sources
            .iter()
            .find(|s| s.id == id)
            .and_then(|s| s.path.clone())
    };
    assert_eq!(path(logfiles::TESTER), Some(tester.join("tester.log")));
    assert_eq!(
        path(logfiles::TRACE),
        Some(user.join("logs").join("trace.log"))
    );
    let _ = std::fs::remove_dir_all(&dir);
}
