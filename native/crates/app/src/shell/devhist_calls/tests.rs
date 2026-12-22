// SPDX-License-Identifier: GPL-3.0-only

//! Tests of `devices.history` (13 S141). None can compile on the code before the call: there
//! was no `devhist_calls` module and no history file to read.

use super::*;

use std::fs;
use std::time::Duration;

use gremlin_core::clock::{SystemClock, VirtualClock};

use crate::device_history::{Recorder, Seen, ARRIVED, PRESENT, REMOVED};
use gremlin_core::start_records::{self, Record};

/// A temp folder that goes when the test ends.
struct TempDir(PathBuf);

impl std::ops::Deref for TempDir {
    type Target = Path;
    fn deref(&self) -> &Path {
        &self.0
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn temp(tag: &str) -> TempDir {
    let dir =
        std::env::temp_dir().join(format!("gremlin-devhistcall-{tag}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    TempDir(dir)
}

fn api(dir: &Path) -> Arc<ControlApi> {
    let api = ControlApi::new(Arc::new(SystemClock), || true, "test");
    register(&api, dir);
    api
}

fn dev(n: u32, name: &str) -> Seen {
    Seen {
        ids: format!("00000000-0000-0000-0000-{n:012}"),
        name: name.to_owned(),
        vendor_id: 0x044F,
        product_id: 0x0400 + n,
        kind: "physical",
    }
}

/// A history of three hours: Warthog there at start (00:00), Rudder plugged in (01:00) and
/// unplugged (02:00).
fn seeded(tag: &str) -> TempDir {
    let dir = temp(tag);
    let clock = Arc::new(VirtualClock::new(
        std::time::UNIX_EPOCH + Duration::from_secs(951_782_400),
        Duration::ZERO,
    ));
    let rec = Recorder::new(&dir, clock.clone());
    let warthog = dev(1, "Warthog Throttle");
    let rudder = dev(2, "Rudder Pedals");
    rec.update(vec![warthog.clone()]);
    let _ = clock.step(Duration::from_secs(3600));
    rec.update(vec![warthog.clone(), rudder]);
    let _ = clock.step(Duration::from_secs(3600));
    rec.update(vec![warthog]);
    dir
}

fn lines_of(reply: &Value) -> Vec<(String, String)> {
    assert_eq!(reply["ok"], true, "{reply}");
    reply["result"]["lines"]
        .as_array()
        .unwrap()
        .iter()
        .map(|l| {
            (
                l["change"].as_str().unwrap().to_owned(),
                l["name"].as_str().unwrap().to_owned(),
            )
        })
        .collect()
}

// Fails on the old code: `devices.history` did not exist (unknown call).
#[test]
fn it_answers_the_lines_oldest_first_with_the_file_size() {
    let dir = seeded("all");
    let reply = api(&dir).dispatch("devices.history", None);
    assert_eq!(
        lines_of(&reply),
        vec![
            (PRESENT.to_owned(), "Warthog Throttle".to_owned()),
            (ARRIVED.to_owned(), "Rudder Pedals".to_owned()),
            (REMOVED.to_owned(), "Rudder Pedals".to_owned()),
        ]
    );
    let first = &reply["result"]["lines"][0];
    for key in [
        "time",
        "change",
        "name",
        "vendor_id",
        "product_id",
        "kind",
        "ids",
    ] {
        assert!(first.get(key).is_some(), "{key} missing in {first}");
    }
    let bytes = fs::metadata(start_records::path(&dir, Record::DeviceHistory))
        .unwrap()
        .len();
    assert_eq!(reply["result"]["file_bytes"], bytes);
}

// Fails on the old code: no `since` filter existed.
#[test]
fn since_keeps_the_lines_at_or_after_a_utc_time() {
    let dir = seeded("since");
    let api = api(&dir);
    let at =
        |since: &str| lines_of(&api.dispatch("devices.history", Some(&json!({"since": since}))));
    assert_eq!(at("2000-02-29T01:00:00Z").len(), 2);
    assert_eq!(at("2000-02-29T01:00:01Z").len(), 1);
    assert_eq!(at("2000-02-29").len(), 3);
    assert_eq!(at("2000-03-01").len(), 0);
}

// Fails on the old code: no call, so no argument check.
#[test]
fn a_time_that_is_not_utc_is_bad_args() {
    let dir = seeded("bad");
    let reply = api(&dir).dispatch("devices.history", Some(&json!({"since": "yesterday"})));
    assert_eq!(reply["ok"], false);
    assert_eq!(reply["code"], "bad_args");
    let reply = api(&dir).dispatch(
        "devices.history",
        Some(&json!({"since": "2000-02-29T10:00:00+02:00"})),
    );
    assert_eq!(reply["code"], "bad_args");
}

// Fails on the old code: no `device` filter existed.
#[test]
fn device_keeps_one_devices_lines_by_name_part_or_id() {
    let dir = seeded("device");
    let api = api(&dir);
    let by =
        |device: &str| lines_of(&api.dispatch("devices.history", Some(&json!({"device": device}))));
    assert_eq!(by("rudder").len(), 2);
    assert_eq!(by("00000000-0000-0000-0000-000000000001").len(), 1);
    assert_eq!(by("no such stick").len(), 0);
}

// Fails on the old code: no `limit`; the call did not exist.
#[test]
fn limit_keeps_the_newest_lines_and_is_checked() {
    let dir = seeded("limit");
    let api = api(&dir);
    let got = lines_of(&api.dispatch("devices.history", Some(&json!({"limit": 2}))));
    assert_eq!(
        got,
        vec![
            (ARRIVED.to_owned(), "Rudder Pedals".to_owned()),
            (REMOVED.to_owned(), "Rudder Pedals".to_owned()),
        ]
    );
    for bad in [0, 2001] {
        let reply = api.dispatch("devices.history", Some(&json!({"limit": bad})));
        assert_eq!(reply["code"], "bad_args", "limit {bad}");
    }
}

// Fails on the old code: the call did not exist, so a missing file was never answered.
#[test]
fn no_file_answers_no_lines() {
    let dir = temp("none");
    let reply = api(&dir).dispatch("devices.history", None);
    assert_eq!(reply["ok"], true);
    assert_eq!(reply["result"], json!({"lines": [], "file_bytes": 0}));
}

// Fails on the old code: no call; reading must also work while a Run holds the one-call lock.
#[test]
fn it_is_registered_as_a_read() {
    let dir = temp("reads");
    let api = api(&dir);
    assert!(api.has_call("devices.history"));
    assert!(api.is_read("devices.history"));
}

#[test]
fn times_are_normalised_to_one_form() {
    assert_eq!(
        normal_time("2026-12-22").as_deref(),
        Some("2026-12-22T00:00:00Z")
    );
    assert_eq!(
        normal_time("2026-12-22T10:30Z").as_deref(),
        Some("2026-12-22T10:30:00Z")
    );
    assert_eq!(
        normal_time("2026-12-22 10:30:05").as_deref(),
        Some("2026-12-22T10:30:05Z")
    );
    assert_eq!(normal_time("2026-13-01"), None);
    assert_eq!(normal_time("2026-12-22T25:00"), None);
    assert_eq!(normal_time("22-12-2026"), None);
}
