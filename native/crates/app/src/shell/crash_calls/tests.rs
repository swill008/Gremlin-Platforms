// SPDX-License-Identifier: GPL-3.0-only

//! `crash.list` (13 S140) over temp folders. Every case fails on the old code: the call was
//! not registered (`unknown_call`).

#![allow(
    clippy::disallowed_methods,
    reason = "tests set file times in real time"
)]

use std::fs;
use std::time::{Duration, SystemTime};

use gremlin_core::clock::SystemClock;

use super::*;

fn folder(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("crashlist-{}-{name}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

fn file_at(dir: &Path, name: &str, age_secs: u64) {
    let file = fs::File::create(dir.join(name)).unwrap();
    file.set_modified(SystemTime::now() - Duration::from_secs(age_secs))
        .unwrap();
}

fn api(logs: &Path, diagnostics: &Path) -> Arc<ControlApi> {
    let api = ControlApi::new(Arc::new(SystemClock), || true, "test");
    register(&api, logs.to_path_buf(), diagnostics.to_path_buf());
    api
}

#[test]
fn it_lists_dumps_lines_panics_and_on_request_dumps_newest_first() {
    let logs = folder("logs");
    let diag = folder("diag");
    file_at(&logs, "crash-20261201-100000.dmp", 7200);
    file_at(&logs, "crash-20261212-093005.dmp", 60);
    file_at(&logs, "system.log.1", 10);
    file_at(&diag, "dump-20261220-120000.dmp", 30);
    file_at(&diag, "dump-20261221-120000.dmp", 5);
    fs::write(
        logs.join("crash.log"),
        "2026-12-01 10:00:00 older\n2026-12-12 09:30:05 newer\n",
    )
    .unwrap();
    fs::write(
        logs.join("system.log"),
        "2026-12-12 09:30:00      ERROR Panic on t at f.rs:1:1: boom\n",
    )
    .unwrap();

    let got = api(&logs, &diag).dispatch("crash.list", None);
    let result = &got["result"];
    let dumps = result["dumps"].as_array().unwrap();
    assert_eq!(dumps.len(), 2, "{got}");
    assert_eq!(dumps[0]["file"], "crash-20261212-093005.dmp");
    assert!(dumps[0]["bytes"].is_u64());
    assert!(dumps[0]["time"].as_str().unwrap().contains('T'));
    assert_eq!(result["crash_log"][0], "2026-12-12 09:30:05 newer");
    assert_eq!(result["crash_log"][1], "2026-12-01 10:00:00 older");
    assert_eq!(result["panics"].as_array().unwrap().len(), 1);
    let on_request = result["on_request"].as_array().unwrap();
    assert_eq!(on_request[0]["file"], "dump-20261221-120000.dmp");
    assert_eq!(on_request.len(), 2);
    let _ = fs::remove_dir_all(&logs);
    let _ = fs::remove_dir_all(&diag);
}

#[test]
fn limit_cuts_every_list_and_empty_folders_give_empty_lists() {
    let logs = folder("limit-logs");
    let diag = folder("limit-diag");
    for n in 0..3 {
        file_at(&logs, &format!("crash-2026121{n}-000000.dmp"), 100 - n);
    }
    let call = api(&logs, &diag);
    let got = call.dispatch("crash.list", Some(&json!({"limit": 2})));
    assert_eq!(got["result"]["dumps"].as_array().unwrap().len(), 2);
    let none = call.dispatch("crash.list", None);
    assert_eq!(none["result"]["on_request"], json!([]));
    assert_eq!(none["result"]["crash_log"], json!([]));
    assert_eq!(none["result"]["panics"], json!([]));
    let _ = fs::remove_dir_all(&logs);
    let _ = fs::remove_dir_all(&diag);
}

#[test]
fn a_limit_out_of_range_is_refused_and_the_call_reads() {
    let logs = folder("range-logs");
    let call = api(&logs, &logs);
    let got = call.dispatch("crash.list", Some(&json!({"limit": 0})));
    assert_eq!(got["ok"], false, "{got}");
    assert_eq!(got["code"], "bad_args");
    // The one logs folder as both: crash dumps are not also on-request dumps.
    file_at(&logs, "crash-20261212-093005.dmp", 5);
    let got = call.dispatch("crash.list", None);
    assert_eq!(got["result"]["on_request"], json!([]));
    let _ = fs::remove_dir_all(&logs);
}
