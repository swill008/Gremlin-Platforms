// SPDX-License-Identifier: GPL-3.0-only

//! The Monitor backend over a real OSC manager (traffic log and port holder), a fake OSC
//! file owner and an in-memory tracer. Expected values follow `rust_install._OscMonitorBackend`
//! and `osc_entry_json`.

use std::time::Duration;

use gremlin_core::clock::{Clock, SystemClock};
use gremlin_core::osc::Value;
use gremlin_core::osc_files::OscError;
use gremlin_core::threads;
use gremlin_os_win::osc_traffic::Direction;
use serde_json::json;

use super::*;
use crate::backends::osc_senders::SENDER_HINT;
use crate::backends::osc_support::{manager, tracer, FakeOscFiles};

const WAIT: Duration = Duration::from_secs(5);

type Noted = Arc<Mutex<Vec<(Entry, String)>>>;

struct Fixture {
    backend: RustOscMonitorBackend,
    manager: OscManager,
    files: Arc<FakeOscFiles>,
    tracer: Tracer,
    noted: Noted,
}

fn fixture() -> Fixture {
    let tracer = tracer();
    let manager = manager(&tracer);
    let files = FakeOscFiles::new();
    let noted: Noted = Arc::default();
    let sink_to = Arc::clone(&noted);
    let backend = RustOscMonitorBackend::new(
        manager.clone(),
        files.clone(),
        tracer.clone(),
        Arc::new(|_| 3600),
        Arc::new(move |entry, json| lock(&sink_to).push((entry.clone(), json.to_owned()))),
    );
    Fixture {
        backend,
        manager,
        files,
        tracer,
        noted,
    }
}

fn note_in(f: &Fixture, address: &str, args: &[Value], matched: &[&str]) {
    let matched: Vec<String> = matched.iter().map(|m| (*m).to_owned()).collect();
    f.manager
        .shared()
        .traffic()
        .note(Direction::In, address, args, "127.0.0.1:9000", &matched);
}

fn wait_until(mut done: impl FnMut() -> bool) -> bool {
    let deadline = SystemClock.monotonic() + WAIT;
    while !done() && SystemClock.monotonic() < deadline {
        SystemClock.sleep(Duration::from_millis(2));
    }
    done()
}

#[test]
fn recent_gives_the_kept_messages_in_the_monitors_form() {
    let f = fixture();
    note_in(
        &f,
        "/a",
        &[Value::True, Value::Float(0.5), Value::Int(2)],
        &["OSC Axis 1"],
    );
    f.manager.shared().traffic().note(
        Direction::Out,
        "/b",
        &[
            Value::Str("hi".into()),
            Value::Blob(b"2".to_vec()),
            Value::Nil,
        ],
        "10.0.0.2:8000",
        &[],
    );
    let entries = f.backend.recent();
    assert_eq!(entries.len(), 2);
    let (first, second) = (&entries[0], &entries[1]);
    assert_eq!((first.seq, second.seq), (1, 2));
    assert!(!first.outgoing && second.outgoing);
    assert_eq!(
        first.utc_offset, 3600,
        "the zone comes from the offset function"
    );
    assert_eq!(
        first.args,
        vec![Arg::Bool(true), Arg::Float(0.5), Arg::Int(2)]
    );
    assert_eq!(first.matched, vec!["OSC Axis 1".to_owned()]);
    assert_eq!(first.peer, "127.0.0.1:9000");
    assert_eq!(
        second.args,
        vec![
            Arg::Str("hi".into()),
            Arg::Bytes(1, Some(2.0)),
            Arg::Other("None".into())
        ]
    );
}

#[test]
fn the_json_the_model_gets_reads_back_as_the_same_entry() {
    let f = fixture();
    note_in(
        &f,
        "/x",
        &[
            Value::True,
            Value::Int64(-5),
            Value::Double(f64::INFINITY),
            Value::Str("a\"b".into()),
            Value::Blob(vec![0xff]),
            Value::Midi([1, 2, 3, 4]),
        ],
        &["blocked"],
    );
    let entry = f.backend.recent().remove(0);
    let text = entry_json(&entry);
    assert_eq!(Entry::from_json(&text), Some(entry.clone()));
    let v: serde_json::Value = serde_json::from_str(&text).expect("json");
    assert_eq!(v["direction"], json!("in"));
    assert_eq!(v["args"][2], json!(["f", "inf"]));
    assert_eq!(v["args"][4], json!(["y", 1, null]));
    assert_eq!(v["args"][5], json!(["o", "(1, 2, 3, 4)"]));
}

#[test]
fn listening_is_counted_one_traffic_listener_for_all_active_models() {
    let f = fixture();
    note_in(&f, "/before", &[], &[]);
    f.backend.listen(true);
    f.backend.listen(true);
    note_in(&f, "/one", &[Value::Int(1)], &[]);
    assert_eq!(lock(&f.noted).len(), 1, "once for two listeners");
    f.backend.listen(false);
    note_in(&f, "/two", &[], &[]);
    assert_eq!(lock(&f.noted).len(), 2, "still one model left");
    f.backend.listen(false);
    note_in(&f, "/three", &[], &[]);
    assert_eq!(lock(&f.noted).len(), 2, "nobody listens");
    f.backend.listen(false);
    f.backend.listen(true);
    note_in(&f, "/four", &[], &[]);
    assert_eq!(
        lock(&f.noted).len(),
        3,
        "an extra off does not go below zero"
    );
    let (entry, text) = lock(&f.noted)[0].clone();
    assert_eq!(entry.address, "/one");
    assert_eq!(Entry::from_json(&text), Some(entry));
}

#[test]
fn hold_and_release_open_the_port_through_the_manager() {
    let f = fixture();
    assert!(!f.manager.is_open());
    f.backend.hold_open("osc-monitor-1");
    assert!(f.manager.is_open());
    f.backend.hold_open("osc-monitor-2");
    f.backend.release_open("osc-monitor-1");
    assert!(f.manager.is_open(), "another model still holds it");
    f.backend.release_open("osc-monitor-2");
    assert!(!f.manager.is_open());
}

#[test]
fn clear_forgets_the_kept_messages() {
    let f = fixture();
    note_in(&f, "/a", &[], &[]);
    f.backend.clear();
    assert!(f.backend.recent().is_empty());
}

#[test]
fn a_paused_message_writes_one_rate_limited_setup_line() {
    let f = fixture();
    f.backend.paused_note("/a");
    let lines: Vec<_> = f
        .tracer
        .lines()
        .into_iter()
        .filter(|l| l.detail.starts_with("Monitor paused"))
        .collect();
    assert_eq!(lines.len(), 1);
    assert_eq!(lines[0].control, "OSC Setup and files");
    assert_eq!(lines[0].detail, "Monitor paused: /a not shown");
    assert!(!lines[0].warning);
}

#[test]
fn allow_sender_adds_a_normal_form_entry_once() {
    let f = fixture();
    assert_eq!(f.backend.allow_sender(" 192.168.1.7/24 "), "");
    assert_eq!(
        lock(&f.files.server)["allow_senders"],
        json!(["192.168.1.0/24"])
    );
    assert_eq!(lock(&f.files.writes).len(), 1);
    assert_eq!(lock(&f.files.writes)[0].1, "OSC Module Setup");
    // Already there: ok, and no second write (the old program returned (True, "... already ...")).
    assert_eq!(f.backend.allow_sender("192.168.1.0/24"), "");
    assert_eq!(lock(&f.files.writes).len(), 1);
}

#[test]
fn allow_sender_says_why_it_refuses() {
    let f = fixture();
    assert_eq!(f.backend.allow_sender("not an address"), SENDER_HINT);
    assert_eq!(f.backend.allow_sender(""), SENDER_HINT);
    assert!(lock(&f.files.writes).is_empty());
    *lock(&f.files.fail) = Some(OscError::Hook("disk".into()));
    assert_eq!(f.backend.allow_sender("10.0.0.1"), not_written());
}

/// Gripe 93: the OSC pages name the file and the reason of the write that failed. Fails on the
/// old code: they said "Not written. The OSC file could not be saved."
#[test]
fn the_osc_pages_name_the_file_that_was_not_written() {
    let dir = std::env::temp_dir().join(format!("gg4e2-osc-{}", std::process::id()));
    let target = dir.join("osc.json");
    std::fs::create_dir_all(target.join("inner")).unwrap();
    let clock = SystemClock;
    assert!(gremlin_core::module_file_io::write_bytes(&target, b"x", &clock).is_err());
    let text = not_written();
    std::fs::remove_dir_all(&dir).unwrap();
    assert!(text.starts_with("osc.json wasn't saved: "), "{text}");
    assert!(text.ends_with(". Your changes are still open."), "{text}");
}

#[test]
fn messages_noted_on_another_thread_reach_the_sink_in_order() {
    // The traffic arrives on the listener's thread; every message must reach the sink once,
    // in the order it was noted (bounded wait, no sleeps for ordering).
    const COUNT: usize = 500;
    let f = fixture();
    f.backend.listen(true);
    let traffic = f.manager.shared().traffic().clone();
    let handle = threads::start(
        "j2w2a test noter",
        move || {
            for n in 0..COUNT {
                traffic.note(
                    Direction::In,
                    &format!("/n/{n}"),
                    &[Value::Int(n as i32)],
                    "127.0.0.1:1",
                    &[],
                );
            }
        },
        None,
    )
    .expect("thread");
    assert!(wait_until(|| lock(&f.noted).len() >= COUNT));
    assert!(handle.wait(WAIT));
    let got = lock(&f.noted);
    assert_eq!(got.len(), COUNT);
    for (n, (entry, _)) in got.iter().enumerate() {
        assert_eq!(entry.seq, n as u64 + 1);
        assert_eq!(entry.address, format!("/n/{n}"));
    }
}

#[test]
fn switching_listening_while_messages_arrive_neither_hangs_nor_repeats() {
    // The main thread turns models on and off while another thread notes messages: no
    // deadlock, no entry twice, and nothing arrives after the last listener is gone.
    const COUNT: usize = 2000;
    let f = fixture();
    let traffic = f.manager.shared().traffic().clone();
    let handle = threads::start(
        "j2w2a test noter",
        move || {
            for n in 0..COUNT {
                traffic.note(
                    Direction::In,
                    "/n",
                    &[Value::Int(n as i32)],
                    "127.0.0.1:1",
                    &[],
                );
            }
        },
        None,
    )
    .expect("thread");
    let mut flips = 0;
    while !handle.wait(Duration::from_millis(0)) && flips < 100_000 {
        f.backend.listen(true);
        f.backend.listen(false);
        flips += 1;
    }
    assert!(handle.wait(WAIT), "the noting thread ended");
    f.backend.listen(true);
    f.backend.listen(false);
    let settled = lock(&f.noted).len();
    note_in(&f, "/after", &[], &[]);
    assert_eq!(lock(&f.noted).len(), settled, "no listener left");
    let got = lock(&f.noted);
    let mut seqs: Vec<u64> = got.iter().map(|(e, _)| e.seq).collect();
    let before = seqs.len();
    seqs.sort_unstable();
    seqs.dedup();
    assert_eq!(seqs.len(), before, "no entry arrived twice");
}
