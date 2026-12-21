// SPDX-License-Identifier: GPL-3.0-only

//! Tests of the HidHide window's rules over a fake backend (no driver, no setup files).

use super::*;
use std::sync::Mutex;

#[derive(Default)]
struct Fake {
    present: bool,
    denied: bool,
    managed: bool,
    block_ok: bool,
    rows: Vec<Row>,
    dill: Vec<DillDevice>,
    links: Mutex<Vec<(String, String)>>,
    hidden: Mutex<Option<Vec<String>>>,
    blacklist: Mutex<Vec<String>>,
    log: Mutex<Vec<String>>,
    calls: Mutex<Vec<String>>,
    read: TesterRead,
    problems: Vec<String>,
}

impl Fake {
    fn note(&self, what: &str) {
        self.calls.lock().unwrap().push(what.to_string());
    }
}

fn text(s: &str) -> Value {
    Value::Text(s.to_string())
}

fn row(name: &str, instance: &str) -> Row {
    vec![
        ("name".to_string(), text(name)),
        ("instanceId".to_string(), text(instance)),
    ]
}

impl HidHideBackend for Fake {
    fn clear_settings_error(&self) {}
    fn ensure_options(&self) {}
    fn settings_error(&self) -> String {
        "saved wrong".to_string()
    }
    fn saved_gaming_only(&self) -> bool {
        false
    }
    fn save_gaming_only(&self, _: bool) {}
    fn saved_cloak(&self) -> Option<bool> {
        Some(true)
    }
    fn save_cloak(&self, on: bool) {
        self.note(&format!("save_cloak {on}"));
    }
    fn saved_block_list(&self) -> Option<bool> {
        None
    }
    fn save_list_mode(&self, _: bool) {}
    fn saved_hidden(&self) -> Option<Vec<String>> {
        self.hidden.lock().unwrap().clone()
    }
    fn save_hidden(&self, ids: &[String]) {
        *self.hidden.lock().unwrap() = Some(ids.to_vec());
        self.note("save_hidden");
    }
    fn hidhide_managed(&self) -> bool {
        self.managed
    }
    fn mark_managed(&self) {}
    fn clear_managed(&self) {}
    fn start_enabled(&self) -> bool {
        false
    }
    fn save_start(&self, _: bool) {}
    fn apply_saved_list(&self) {
        self.note("apply_saved_list");
    }
    fn tell_link_hidhide_changed(&self, what: &str) {
        self.note(&format!("tell {what}"));
    }
    fn load_games(&self) -> Vec<Game> {
        Vec::new()
    }
    fn save_games(&self, games: &[Game]) {
        self.note(&format!("save_games {}", games.len()));
    }
    fn load_photos(&self) -> Vec<(String, String)> {
        Vec::new()
    }
    fn save_photos(&self, _: &[(String, String)]) {}
    fn load_links(&self) -> Vec<(String, String)> {
        self.links.lock().unwrap().clone()
    }
    fn save_links(&self, links: &[(String, String)]) {
        *self.links.lock().unwrap() = links.to_vec();
        self.note("save_links");
    }
    fn card_photo(&self, stored: &str) -> Option<String> {
        if stored.is_empty() {
            None
        } else {
            Some(stored.to_string())
        }
    }
    fn forget_unlisted_photos(&self, _: &[Row]) {
        self.note("forget_unlisted_photos");
    }
    fn driver_present(&self) -> bool {
        self.present
    }
    fn access_denied(&self) -> bool {
        self.denied
    }
    fn get_active(&self) -> bool {
        true
    }
    fn driver_version(&self) -> String {
        "1.5".to_string()
    }
    fn get_blacklist(&self) -> Vec<String> {
        self.blacklist.lock().unwrap().clone()
    }
    fn set_active(&self, _: bool) -> bool {
        self.block_ok
    }
    fn set_inverse(&self, _: bool) -> bool {
        self.block_ok
    }
    fn set_blacklist(&self, ids: &[String]) -> bool {
        if self.block_ok {
            *self.blacklist.lock().unwrap() = ids.to_vec();
        }
        self.block_ok
    }
    fn last_error(&self) -> String {
        String::new()
    }
    fn list_hid_devices(&self, _: bool) -> Vec<Row> {
        self.rows.clone()
    }
    fn vid_pid(&self, instance: &str) -> (Option<i64>, Option<i64>) {
        if instance.contains("VID_231D") {
            (Some(0x231D), Some(0x200))
        } else {
            (None, None)
        }
    }
    fn display_name(&self, row_name: &str, device_name: &str) -> String {
        if device_name.is_empty() {
            row_name.to_string()
        } else {
            device_name.to_string()
        }
    }
    fn hh_log(&self, message: &str, _: i32) {
        self.log.lock().unwrap().push(message.to_string());
    }
    fn log_set_hidden(&self, hidden: bool, id: &str, group: &[String], kept: &[String]) {
        self.note(&format!("log_set_hidden {hidden} {id} {group:?} {kept:?}"));
    }
    fn dill_devices(&self) -> Vec<DillDevice> {
        self.dill.clone()
    }
    fn photo_begin(&self) {}
    fn module_photo(&self, module: &str) -> String {
        if module.is_empty() {
            String::new()
        } else {
            format!("photo:{module}")
        }
    }
    fn picture_source(&self, path: &str) -> Option<String> {
        Some(path.to_string())
    }
    fn reset_available(&self, rows: &[Row]) -> bool {
        !rows.is_empty()
    }
    fn add_game_rows(&self, games: &[Game], name: &str, path: &str) -> Option<Vec<Game>> {
        if path.is_empty() {
            return None;
        }
        let mut out = games.to_vec();
        out.push(Game {
            name: name.to_string(),
            path: path.to_string(),
        });
        Some(out)
    }
    fn same_path(&self, a: &str, b: &str) -> bool {
        a.eq_ignore_ascii_case(b)
    }
    fn old_tester_entry(&self, _: &[String], _: &str) -> String {
        String::new()
    }
    fn tester_path(&self) -> String {
        "C:\\t\\tester.exe".to_string()
    }
    fn tester_link_present(&self) -> bool {
        false
    }
    fn tester_result(&self) -> TesterRead {
        self.read.clone()
    }
    fn launch_tester(&self, _: bool) -> (bool, String) {
        (false, "boom".to_string())
    }
    fn watch_results(&self) -> bool {
        false
    }
    fn game_path_problems(&self, _: &[Game]) -> Vec<String> {
        self.problems.clone()
    }
    fn tester_path_problem(&self, _: &[String]) -> String {
        String::new()
    }
    fn stale_programs(&self, _: &[Game]) -> (Vec<String>, String) {
        (Vec::new(), String::new())
    }
    fn window_width(&self) -> i64 {
        720
    }
    fn window_height(&self) -> i64 {
        640
    }
    fn save_window_size(&self, w: i64, h: i64) {
        self.note(&format!("size {w}x{h}"));
    }
    fn split_share(&self) -> f64 {
        0.6005
    }
    fn save_split_share(&self, share: f64) {
        self.note(&format!("split {share}"));
    }
    fn open_url(&self, _: &str) {}
    fn open_game_controllers(&self) {}
}

fn vjoy(id: i64) -> DillDevice {
    DillDevice {
        label: format!("vJoy {id}"),
        is_virtual: true,
        vjoy_id: Some(id),
        name: format!("vJoy Device {id}"),
        ..DillDevice::default()
    }
}

#[test]
fn collection_index_reads_the_hex_tail_then_col() {
    assert_eq!(collection_index("HID\\HIDCLASS\\7&1A2B&0&0003"), Some(3));
    assert_eq!(
        collection_index("HID\\VID_1234&PID_5678&COL02\\7&1"),
        Some(1)
    );
    assert_eq!(collection_index("HID\\VID_1234&COL01"), Some(0));
    assert_eq!(collection_index("HID\\X"), None);
    assert_eq!(collection_index("&00ff"), Some(255));
}

#[test]
fn sorted_by_name_then_instance() {
    let rows = vec![row("b", "2"), row("A", "9"), row("a", "1")];
    let sorted = sorted_devices(rows);
    let ids: Vec<String> = sorted.iter().map(|r| row_text(r, "instanceId")).collect();
    assert_eq!(ids, ["1", "9", "2"]);
}

#[test]
fn result_line_texts() {
    assert_eq!(
        result_line(&TesterRead::default()),
        ("never run".to_string(), false)
    );
    let read = TesterRead {
        result: Some(("fail".into(), "2 axes differ".into())),
        clock: Some("09:05".into()),
        stale: true,
    };
    assert_eq!(
        result_line(&read),
        (
            format!("\u{2717} Problem, 09:05 \u{b7} 2 axes differ{STALE_RESULT}"),
            true
        )
    );
    let read = TesterRead {
        result: Some(("other".into(), String::new())),
        ..TesterRead::default()
    };
    assert_eq!(
        result_line(&read),
        ("There's nothing to compare yet.".to_string(), false)
    );
}

#[test]
fn reload_marks_rows_and_logs_python_text() {
    let be = Fake {
        present: true,
        rows: vec![row("Stick", "USB\\VID_231D&PID_0200\\1")],
        dill: vec![DillDevice {
            label: "VKB".into(),
            vendor_id: Some(0x231D),
            product_id: Some(0x200),
            name: "VKB Gladiator".into(),
            ..DillDevice::default()
        }],
        hidden: Mutex::new(Some(vec!["usb\\vid_231d&pid_0200\\1".into()])),
        blacklist: Mutex::new(vec!["USB\\VID_231D&PID_0200\\1".into()]),
        ..Fake::default()
    };
    let mut w = HidHideWindow::default();
    w.start(&be);
    assert_eq!(w.device_count(), 1);
    let r = w.device_at(0).unwrap();
    assert_eq!(row_text(r, "name"), "VKB Gladiator");
    assert_eq!(row_text(r, "photo"), "photo:VKB");
    assert_eq!(row_text(r, "photoSource"), "module");
    assert_eq!(row_get(r, "session"), Some(&Value::Bool(true)));
    assert_eq!(row_get(r, "confirmed"), Some(&Value::Bool(true)));
    assert_eq!(
        *be.links.lock().unwrap(),
        [("USB\\VID_231D&PID_0200\\1".to_string(), "VKB".to_string())]
    );
    let log = be.log.lock().unwrap();
    assert_eq!(
        log.last().unwrap(),
        "reload present=True in_use=False version=1.5 cloak=True driver=True inverse=False client=1 rows=1"
    );
    assert!(log.contains(&"module link USB\\VID_231D&PID_0200\\1 -> VKB".to_string()));
    assert_eq!(w.generation(), 1);
    assert!(be
        .calls
        .lock()
        .unwrap()
        .contains(&"forget_unlisted_photos".to_string()));
}

#[test]
fn a_busy_driver_reads_in_use_not_installed() {
    let be = Fake {
        denied: true,
        ..Fake::default()
    };
    let mut w = HidHideWindow::default();
    w.start(&be);
    assert!(!w.installed());
    assert!(w.in_use());
    assert_eq!(w.driver_version(), "");
}

#[test]
fn a_vjoy_row_takes_the_device_of_its_collection() {
    let mut r = row("vJoy Device", "HID\\HIDCLASS\\7&1&0&0002");
    r.push(("x".into(), Value::Int(1)));
    let be = Fake {
        present: true,
        rows: vec![r],
        dill: vec![vjoy(1), vjoy(3)],
        ..Fake::default()
    };
    let mut w = HidHideWindow::default();
    w.start(&be);
    // Collection 2 is device 3.
    assert_eq!(row_text(w.device_at(0).unwrap(), "photo"), "photo:vJoy 3");
}

#[test]
fn hiding_saves_only_after_the_driver_accepts() {
    let mut rr = row("Stick", "A\\1");
    rr.push((
        "instanceIds".into(),
        Value::List(vec![text("A\\1"), text("A\\2")]),
    ));
    let mut be = Fake {
        present: true,
        managed: true,
        rows: vec![rr],
        ..Fake::default()
    };
    let mut w = HidHideWindow::default();
    w.start(&be);
    assert!(!w.set_device_hidden(&be, "a\\2", true));
    assert!(!be
        .calls
        .lock()
        .unwrap()
        .contains(&"save_hidden".to_string()));
    assert_eq!(w.last_error(&be), DRIVER_CALL_FAILED);
    be.block_ok = true;
    be.calls.lock().unwrap().clear();
    assert!(w.set_device_hidden(&be, "a\\2", true));
    let calls = be.calls.lock().unwrap();
    assert!(calls[0].starts_with("log_set_hidden true a\\2"));
    assert!(calls.contains(&"save_hidden".to_string()));
    assert_eq!(calls.last().unwrap(), "tell hidden devices");
    assert_eq!(
        *be.hidden.lock().unwrap(),
        Some(vec!["A\\1".to_string(), "A\\2".to_string()])
    );
    // The saved error text is gone: the setup's own error shows.
    assert_eq!(w.last_error(&be), "saved wrong");
}

#[test]
fn setters_refuse_without_driver_or_control() {
    let be = Fake::default();
    let mut w = HidHideWindow::default();
    w.start(&be);
    assert!(!w.set_cloak(&be, true));
    assert!(!w.set_inverse(&be, true));
    assert!(!w.set_device_hidden(&be, "x", true));
    assert!(!w.set_gremlin_control(&be, true));
    assert!(!w.set_device_photo(&be, "", "p"));
}

#[test]
fn games_follow_the_backend_rows() {
    let be = Fake {
        present: true,
        ..Fake::default()
    };
    let mut w = HidHideWindow::default();
    w.start(&be);
    let _ = w.take_emits();
    assert!(w.add_game(&be, "G", "C:\\g.exe"));
    assert_eq!(w.game_count(), 1);
    assert!(!w.add_game(&be, "G", ""));
    assert!(w.remove_game(&be, "C:\\g.exe"));
    assert_eq!(w.game_count(), 0);
    assert_eq!(w.take_emits(), 2);
    let calls = be.calls.lock().unwrap();
    assert_eq!(
        calls.iter().filter(|c| *c == "tell program list").count(),
        2
    );
    assert_eq!(calls.iter().filter(|c| *c == "apply_saved_list").count(), 2);
}

#[test]
fn path_checks_log_only_new_lines() {
    let mut be = Fake {
        present: true,
        problems: vec!["wrong copy".into()],
        ..Fake::default()
    };
    let mut w = HidHideWindow::default();
    w.start(&be);
    w.check_paths(&be);
    w.check_paths(&be);
    assert_eq!(
        be.log
            .lock()
            .unwrap()
            .iter()
            .filter(|l| *l == "game path: wrong copy")
            .count(),
        1
    );
    assert_eq!(w.game_problems(), ["wrong copy"]);
    be.problems.clear();
    w.check_paths(&be);
    assert!(w.game_problems().is_empty());
}

#[test]
fn launching_the_tester_texts() {
    let be = Fake::default();
    let mut w = HidHideWindow::default();
    assert_eq!(
        w.launch_tester(&be, false),
        gremlin_os_win::input_tester_link::NOT_BUILT
    );
    assert_eq!(
        w.tester_message(),
        gremlin_os_win::input_tester_link::NOT_BUILT
    );
}

#[test]
fn layout_numbers() {
    let be = Fake::default();
    // 0.6005 * 1000 is 600.5 less a hair, as in the old program's round().
    assert_eq!(HidHideWindow::split_ratio(&be), 600);
    HidHideWindow::save_split_ratio(&be, 5000);
    HidHideWindow::save_window_size(&be, 100, 99999);
    let calls = be.calls.lock().unwrap();
    assert_eq!(calls[0], "split 0.85");
    assert_eq!(calls[1], "size 480x8000");
}

#[test]
fn reset_context_uses_the_driver_list_or_the_saved_one() {
    let be = Fake {
        present: false,
        hidden: Mutex::new(Some(vec!["S".into()])),
        links: Mutex::new(vec![
            ("a".into(), "Mod".into()),
            ("b".into(), String::new()),
        ]),
        ..Fake::default()
    };
    let mut w = HidHideWindow::default();
    w.start(&be);
    let (hidden, games, names) = w.reset_context(&be);
    assert_eq!(hidden, ["S"]);
    assert!(games.is_empty());
    assert_eq!(names, [("a".to_string(), "Mod".to_string())]);
}
