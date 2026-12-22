// SPDX-License-Identifier: GPL-3.0-only

//! The Save Diagnostics dialog rules (01 S212, S213; picture 20): defaults, totals, the
//! countdown end and stop. All of these fail to build on the code before this batch (there
//! was no `choice` module: the dialog held one box, "Include the open profile").

use super::choice::*;
use std::sync::{Arc, Mutex};

fn part(id: &str, label: &str, ticked: bool, bytes: u64) -> PartInfo {
    PartInfo {
        id: id.into(),
        label: label.into(),
        ticked,
        bytes,
    }
}

/// The nine parts of picture 20 with its sizes.
fn picture_parts() -> Vec<PartInfo> {
    let kb = 1024;
    let mb = 1024 * 1024;
    vec![
        part(
            "logs",
            "Logs (with the trace when there is one)",
            true,
            2 * mb + 410 * kb,
        ),
        part("settings", "Settings", true, 12 * kb),
        part("devices", "Devices", true, 8 * kb),
        part("modules", "Module files", true, 40 * kb),
        part(
            "exports",
            "Device exports (.gmap, all modes)",
            true,
            mb + 100 * kb,
        ),
        part("history", "History", true, 310 * kb),
        part("vjoy_report", "vJoy driver report", true, 4 * kb),
        part(
            "screenshots",
            "Window screenshots (every open window)",
            false,
            mb,
        ),
        part("profile", "The open profile", false, 60 * kb),
    ]
}

#[derive(Default)]
struct FakeTrace {
    st: Mutex<Fake>,
}

#[derive(Default)]
struct Fake {
    on: bool,
    ticked: Vec<String>,
    all: Vec<String>,
    switched: Vec<bool>,
}

impl FakeTrace {
    fn with(on: bool, ticked: &[&str], all: &[&str]) -> Arc<FakeTrace> {
        let f = FakeTrace::default();
        {
            let mut s = f.st.lock().unwrap();
            s.on = on;
            s.ticked = ticked.iter().map(|s| s.to_string()).collect();
            s.all = all.iter().map(|s| s.to_string()).collect();
        }
        Arc::new(f)
    }
    fn state(&self) -> (bool, Vec<String>, Vec<bool>) {
        let s = self.st.lock().unwrap();
        (s.on, s.ticked.clone(), s.switched.clone())
    }
}

impl TraceControl for FakeTrace {
    fn enabled(&self) -> bool {
        self.st.lock().unwrap().on
    }
    fn set_enabled(&self, on: bool) {
        let mut s = self.st.lock().unwrap();
        s.on = on;
        s.switched.push(on);
    }
    fn ticked_devices(&self) -> Vec<String> {
        self.st.lock().unwrap().ticked.clone()
    }
    fn all_devices(&self) -> Vec<String> {
        self.st.lock().unwrap().all.clone()
    }
    fn tick_device(&self, id: &str, on: bool) {
        let mut s = self.st.lock().unwrap();
        s.ticked.retain(|d| d != id);
        if on {
            s.ticked.push(id.to_string());
        }
    }
}

#[test]
fn defaults_tick_everything_but_screenshots_and_the_profile() {
    let c = Choice::new(picture_parts());
    assert_eq!(
        c.ticked_ids(),
        [
            "logs",
            "settings",
            "devices",
            "modules",
            "exports",
            "history",
            "vjoy_report"
        ]
    );
    assert!(!c.trace_first());
    assert_eq!(c.minutes(), 2);
    assert!(!c.counting());
}

#[test]
fn sizes_read_like_the_picture() {
    assert_eq!(size_text("settings", 12 * 1024), "12 KB");
    assert_eq!(size_text("logs", 2 * 1024 * 1024 + 410 * 1024), "2.4 MB");
    assert_eq!(size_text("screenshots", 1024 * 1024), "about 1 MB");
    assert_eq!(size_text("devices", 1), "1 KB");
}

/// Fails on the old code: the Windows errors part (01 S239) did not exist, and a size without
/// "about" would claim the Event Log was read (picture save-diagnostics-future: "about 20 KB").
/// Compiles on the old code.
#[test]
fn the_windows_errors_size_is_an_estimate() {
    assert_eq!(size_text("windows-errors", 20 * 1024), "about 20 KB");
}

#[test]
fn the_total_counts_only_the_ticked_parts() {
    let mut c = Choice::new(picture_parts());
    assert_eq!(c.total_text(), "About 3.9 MB");
    // Ticking the profile and screenshots adds them; unticking logs takes its size off.
    c.set_ticked("profile", true);
    c.set_ticked("logs", false);
    let want = 12 + 8 + 40 + 1024 + 100 + 310 + 4 + 60;
    assert_eq!(c.total_bytes(), want * 1024);
    assert_eq!(c.total_text(), "About 1.5 MB");
    assert!(!c.set_ticked("nothing", true));
}

#[test]
fn nothing_ticked_cannot_save() {
    let mut c = Choice::new(picture_parts());
    for id in c.ticked_ids() {
        c.set_ticked(&id, false);
    }
    assert_eq!(c.total_text(), "Nothing ticked");
    assert!(!c.can_save());
}

#[test]
fn the_minutes_box_takes_whole_minutes_only() {
    let mut c = Choice::new(picture_parts());
    assert_eq!(c.set_minutes("5"), 5);
    assert_eq!(c.set_minutes("abc"), 5);
    assert_eq!(c.set_minutes("0"), 5);
    assert_eq!(c.set_minutes("999"), MAX_MINUTES);
}

#[test]
fn the_list_for_qml_holds_label_tick_and_size() {
    let c = Choice::new(picture_parts());
    let v: serde_json::Value = serde_json::from_str(&c.parts_json()).unwrap();
    assert_eq!(v.as_array().unwrap().len(), 9);
    assert_eq!(v[1]["label"], "Settings");
    assert_eq!(v[1]["size"], "12 KB");
    assert_eq!(v[7]["ticked"], false);
    assert_eq!(v[7]["size"], "about 1 MB");
}

#[test]
fn the_countdown_traces_the_ticked_devices_and_ends_with_the_file() {
    let t = FakeTrace::with(false, &["a"], &["a", "b"]);
    let ctl: Arc<dyn TraceControl> = t.clone();
    let mut c = Choice::new(picture_parts());
    c.set_minutes("1");
    c.begin_countdown(&ctl, "C:\\d.zip");
    assert!(c.counting() && !c.can_save());
    // Only the ticked device: "b" is not added.
    assert_eq!(t.state(), (true, vec!["a".to_string()], vec![true]));
    assert_eq!(c.countdown_text(), "Tracing: 1:00 left. Do the steps now.");
    for _ in 0..58 {
        assert_eq!(c.tick(), None);
    }
    assert_eq!(c.countdown_text(), "Tracing: 0:02 left. Do the steps now.");
    assert_eq!(c.tick(), None);
    assert_eq!(c.tick(), Some("C:\\d.zip".to_string()));
    c.end_countdown();
    // Tracing was off before: back off; the Trace tab tick is untouched.
    assert_eq!(t.state(), (false, vec!["a".to_string()], vec![true, false]));
    assert!(!c.counting());
}

#[test]
fn none_ticked_traces_every_device_then_unticks_them() {
    let t = FakeTrace::with(false, &[], &["a", "b"]);
    let ctl: Arc<dyn TraceControl> = t.clone();
    let mut c = Choice::new(picture_parts());
    c.begin_countdown(&ctl, "x.zip");
    let (on, mut ticked, _) = t.state();
    ticked.sort();
    assert!(on);
    assert_eq!(ticked, ["a", "b"]);
    c.end_countdown();
    assert_eq!(t.state(), (false, vec![], vec![true, false]));
}

#[test]
fn close_during_the_countdown_puts_tracing_back_as_it_was() {
    // Tracing was already on: it stays on; the devices added for the countdown go.
    let t = FakeTrace::with(true, &[], &["a"]);
    let ctl: Arc<dyn TraceControl> = t.clone();
    let mut c = Choice::new(picture_parts());
    c.begin_countdown(&ctl, "x.zip");
    c.tick();
    c.end_countdown(); // what Close does
    let (on, ticked, _) = t.state();
    assert!(on);
    assert!(ticked.is_empty());
    assert_eq!(c.tick(), None, "no countdown left to finish");
}

#[test]
fn dropping_the_dialog_mid_countdown_restores_too() {
    let t = FakeTrace::with(false, &[], &["a"]);
    let ctl: Arc<dyn TraceControl> = t.clone();
    {
        let mut c = Choice::new(picture_parts());
        c.begin_countdown(&ctl, "x.zip");
    }
    assert_eq!(t.state(), (false, vec![], vec![true, false]));
}

/// Fails on the old code: the list had no "sizes not yet known" state, so the window had to
/// wait for the exports to be built before it could open.
#[test]
fn sizes_show_dots_until_they_arrive_then_the_real_numbers() {
    let zeroed: Vec<PartInfo> = picture_parts()
        .into_iter()
        .map(|mut p| {
            p.bytes = 0;
            p
        })
        .collect();
    let mut c = Choice::unsized_parts(zeroed);
    assert_eq!(c.total_text(), "About ...");
    assert!(
        c.parts_json().contains("\"size\":\"...\""),
        "{}",
        c.parts_json()
    );
    c.set_sizes(&[("logs".to_owned(), 5 * 1024), ("nosuch".to_owned(), 9)]);
    assert!(c.parts_json().contains("5 KB"), "{}", c.parts_json());
    assert_ne!(c.total_text(), "About ...");
}
