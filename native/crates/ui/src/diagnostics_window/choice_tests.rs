// SPDX-License-Identifier: GPL-3.0-only

//! The Save Diagnostics trace-first countdown (01 S213): the minutes box, the countdown end and
//! stop, and the Path, User actions and System rows traced during it (D-TOUR-2026-12-23 T16).
//! The tick list's rules moved to the file tree (`tree_tests.rs`, 01 S251).

use super::choice::*;
use gremlin_os_win::diagnostics::RowSwitch;
use std::sync::{Arc, Mutex};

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
    rows: Vec<String>,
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
    fn with_rows(self: Arc<Self>, rows: &[&str]) -> Arc<FakeTrace> {
        self.st.lock().unwrap().rows = rows.iter().map(|s| s.to_string()).collect();
        self
    }
    fn rows(&self) -> Vec<String> {
        let mut rows = self.st.lock().unwrap().rows.clone();
        rows.sort();
        rows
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

impl RowSwitch for FakeTrace {
    fn row_on(&self, key: &str) -> bool {
        self.st.lock().unwrap().rows.iter().any(|r| r == key)
    }
    fn set_row(&self, key: &str, on: bool) {
        let mut s = self.st.lock().unwrap();
        s.rows.retain(|r| r != key);
        if on {
            s.rows.push(key.to_string());
        }
    }
}

#[test]
fn the_minutes_box_takes_whole_minutes_only() {
    let mut c = Choice::new();
    assert_eq!(c.set_minutes("5"), 5);
    assert_eq!(c.set_minutes("abc"), 5);
    assert_eq!(c.set_minutes("0"), 5);
    assert_eq!(c.set_minutes("999"), MAX_MINUTES);
}

#[test]
fn the_countdown_traces_the_ticked_devices_and_ends_with_the_file() {
    let t = FakeTrace::with(false, &["a"], &["a", "b"]);
    let ctl: Arc<dyn TraceControl> = t.clone();
    let mut c = Choice::new();
    c.set_minutes("1");
    c.begin_countdown(&ctl, "C:\\d.zip");
    assert!(c.counting());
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
    let mut c = Choice::new();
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
    let mut c = Choice::new();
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
        let mut c = Choice::new();
        c.begin_countdown(&ctl, "x.zip");
    }
    assert_eq!(t.state(), (false, vec![], vec![true, false]));
}

/// T16 (01 S213): the countdown traces the Path, User actions and System rows too, and puts
/// back only the rows it selected. Fails to build on the old code: `TraceControl` had no rows
/// (the countdown traced the devices only).
#[test]
fn the_countdown_adds_the_path_user_actions_and_system_rows_then_puts_them_back() {
    let t = FakeTrace::with(false, &["a"], &["a"]).with_rows(&["system", "api"]);
    let ctl: Arc<dyn TraceControl> = t.clone();
    let mut c = Choice::new();
    c.begin_countdown(&ctl, "x.zip");
    assert_eq!(t.rows(), ["api", "path", "system", "user-actions"]);
    c.end_countdown();
    assert_eq!(
        t.rows(),
        ["api", "system"],
        "the person's own rows stay; the added ones go"
    );
    // Closing the dialog mid-countdown puts them back too.
    {
        let mut c = Choice::new();
        c.begin_countdown(&ctl, "x.zip");
        assert_eq!(t.rows().len(), 4);
    }
    assert_eq!(t.rows(), ["api", "system"]);
}

/// 01 S213, S251, S253 (REVIEW-DIAG2 3): the model's selection ([`super::Selection::of`]) holds
/// the selected files with the times they were listed with, the description, and, only while a
/// countdown runs, when tracing started; after the countdown, none. Fails on the old code: the
/// model built it inline (no `Selection::of`), so a model that dropped `trace_since` passed
/// every test.
#[test]
fn the_selection_carries_the_countdowns_start_and_the_listed_times() {
    use super::tree::{Listing, PartInfo, Tree, TreeFile, TreePart};
    use super::Selection;
    let at = std::time::SystemTime::UNIX_EPOCH + std::time::Duration::from_secs(1_700_000_000);
    let file = |name: &str, at: Option<std::time::SystemTime>| TreeFile {
        name: name.to_owned(),
        kind: "Log".to_owned(),
        modified: String::new(),
        bytes: 10,
        packed: 1,
        older: false,
        estimated: false,
        capped: false,
        selected: false,
        at,
    };
    let mut tree = Tree::waiting(vec![PartInfo {
        id: "logs".to_owned(),
        label: "Logs".to_owned(),
        fixed: false,
    }]);
    tree.set_listing(Listing {
        parts: vec![TreePart {
            id: "logs".to_owned(),
            label: "Logs".to_owned(),
            fixed: false,
            files: vec![
                file("logs/trace.log.1", Some(at)),
                file("running-now.txt", None),
                file("logs/a.log", Some(at)),
            ],
            open: false,
            note: None,
        }],
        suggested: vec![
            ("logs".to_owned(), "logs/trace.log.1".to_owned()),
            ("logs".to_owned(), "running-now.txt".to_owned()),
        ],
        held: super::Held::default(),
        ..Listing::default()
    });
    let mut choice = Choice::new();
    let before = Selection::of(&tree, "It froze", Some(&choice));
    let mut files = before.files.clone();
    files.sort();
    assert_eq!(
        files,
        [
            ("logs".to_owned(), "logs/trace.log.1".to_owned()),
            ("logs".to_owned(), "running-now.txt".to_owned())
        ]
    );
    assert_eq!(before.listed_at, [("logs/trace.log.1".to_owned(), at)]);
    assert_eq!(before.description, "It froze");
    assert_eq!(before.trace_since, None, "no countdown yet");
    let control: Arc<dyn TraceControl> = FakeTrace::with(false, &["dev1"], &["dev1"]);
    choice.set_trace_first(true);
    choice.begin_countdown(&control, "x.zip");
    let during = Selection::of(&tree, "It froze", Some(&choice));
    assert!(during.trace_since.is_some(), "the countdown's start");
    assert_eq!(during.trace_since, choice.trace_since());
    let ended = (0..120).find_map(|_| choice.tick());
    assert_eq!(ended.as_deref(), Some("x.zip"));
    assert_eq!(
        Selection::of(&tree, "", Some(&choice)).trace_since,
        during.trace_since,
        "still known when the countdown reaches zero (the zip is collected then)"
    );
    choice.end_countdown();
    assert_eq!(Selection::of(&tree, "", Some(&choice)).trace_since, None);
    assert_eq!(Selection::of(&tree, "", None).trace_since, None);
}
