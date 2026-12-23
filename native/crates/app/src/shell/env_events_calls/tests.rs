// SPDX-License-Identifier: GPL-3.0-only

//! `env.events` over a fake Event Log. Every test fails on the old code: the call did not exist
//! (`unknown_call`), and the file does not compile there.

use std::sync::atomic::{AtomicU32, Ordering};

use gremlin_core::clock::{Clock, SystemClock};
use gremlin_os_win::event_extract::{read_from, EventSource};

use super::*;

/// 2026-12-22T12:00:00Z.
const NOW: i64 = 1_797_940_800;

/// A fake Event Log with one display-driver reset (and whatever else the test adds).
struct Fake {
    system: Vec<String>,
}

fn xml(id: u32, secs: i64, data: &str) -> String {
    format!(
        "<Event><System><Provider Name='Display'/><EventID>{id}</EventID><Level>3</Level>\
         <TimeCreated SystemTime='{}.0000000Z'/></System><EventData><Data>{data}</Data>\
         </EventData></Event>",
        &iso_time(secs)[..19]
    )
}

impl EventSource for Fake {
    fn events(&self, channel: &str, _xpath: &str, _max: usize) -> Result<Vec<String>, String> {
        Ok(if channel == "System" {
            self.system.clone()
        } else {
            Vec::new()
        })
    }
    fn dump_files(&self, _since: i64) -> Vec<(String, i64)> {
        Vec::new()
    }
}

fn rig_with(system: Vec<String>, fail: bool) -> (Arc<ControlApi>, Arc<AtomicU32>) {
    let reads = Arc::new(AtomicU32::new(0));
    let count = Arc::clone(&reads);
    let fake = Fake { system };
    let api = ControlApi::new(Arc::new(SystemClock) as Arc<dyn Clock>, || true, "test");
    register_with(
        &api,
        Env {
            reader: Arc::new(move |days, limit, scrub| {
                count.fetch_add(1, Ordering::SeqCst);
                if fail {
                    return Err("access denied".to_owned());
                }
                read_from(&fake, NOW, days, limit, scrub)
            }),
            now: Arc::new(|| NOW),
            names: vec!["Stacie".to_owned()],
            computer: privacy_check::computer_names_of("STACIE-PC"),
            folders: Vec::new(),
        },
    );
    (api, reads)
}

fn result(answer: &Value) -> &Value {
    assert_eq!(answer["ok"], json!(true), "{answer}");
    &answer["result"]
}

fn code(answer: &Value) -> &str {
    assert_eq!(answer["ok"], json!(false), "{answer}");
    answer["code"].as_str().unwrap()
}

#[test]
fn the_call_is_registered_as_a_waiting_read_and_unknown_without_it() {
    let blank = ControlApi::new(Arc::new(SystemClock) as Arc<dyn Clock>, || true, "test");
    assert_eq!(code(&blank.dispatch("env.events", None)), "unknown_call");
    let (api, reads) = rig_with(Vec::new(), false);
    assert!(api.has_call("env.events"));
    assert!(api.is_read("env.events"));
    assert!(api.is_waiting_call("env.events"));
    assert_eq!(
        reads.load(Ordering::SeqCst),
        0,
        "nothing is read until asked"
    );
}

#[test]
fn a_display_driver_reset_is_answered_with_names_replaced() {
    let (api, reads) = rig_with(
        vec![xml(
            4101,
            NOW - 600,
            "reset on STACIE-PC for C:\\Users\\Stacie\\x.log",
        )],
        false,
    );
    let answer = api.dispatch("env.events", None);
    let r = result(&answer);
    assert_eq!(reads.load(Ordering::SeqCst), 1);
    assert_eq!(r["capped"], json!(false));
    assert_eq!(r["since"], json!(iso_time(NOW - 7 * 86_400)));
    let entry = &r["entries"][0];
    assert_eq!(entry["source"], json!("Display"));
    assert_eq!(entry["id"], json!(4101));
    assert_eq!(entry["level"], json!("warning"));
    assert_eq!(entry["time"], json!(iso_time(NOW - 600)));
    let text = entry["text"].as_str().unwrap();
    assert!(
        text.contains("<computer name>") && text.contains("<user name>"),
        "{text}"
    );
    assert!(
        !text.contains("Stacie") && !text.contains("STACIE"),
        "{text}"
    );
}

#[test]
fn since_and_limit_narrow_the_answer_and_a_cut_is_flagged() {
    let system: Vec<String> = (1..=5)
        .map(|n| xml(4101, NOW - 1000 * n, "reset"))
        .collect();
    let (api, _) = rig_with(system, false);
    let answer = api.dispatch("env.events", Some(&json!({"limit": 2})));
    let r = result(&answer);
    assert_eq!(r["entries"].as_array().unwrap().len(), 2);
    assert_eq!(r["capped"], json!(true));
    let since = iso_time(NOW - 2500);
    let answer = api.dispatch("env.events", Some(&json!({"since": since})));
    let r = result(&answer);
    assert_eq!(r["entries"].as_array().unwrap().len(), 2);
    assert_eq!(r["capped"], json!(false));
    assert_eq!(r["since"], json!(since));
}

#[test]
fn a_bad_since_a_bad_limit_and_a_failed_read_are_refused_with_their_codes() {
    let (api, _) = rig_with(Vec::new(), false);
    assert_eq!(
        code(&api.dispatch("env.events", Some(&json!({"since": "yesterday"})))),
        "bad_args"
    );
    assert_eq!(
        code(&api.dispatch("env.events", Some(&json!({"limit": 201})))),
        "bad_args"
    );
    let (api, _) = rig_with(Vec::new(), true);
    let answer = api.dispatch("env.events", None);
    assert_eq!(code(&answer), "failed");
    assert!(answer["error"].as_str().unwrap().contains("access denied"));
}
