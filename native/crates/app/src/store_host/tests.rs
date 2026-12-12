// SPDX-License-Identifier: GPL-3.0-only

//! The module files' owner over a fake History and a fake environment, on a real folder:
//! the order of a write's steps, `device.json` following the module file, a refused damaged
//! file, the burst notice and a failed write.

use std::path::Path;
use std::sync::{Arc, Mutex};

use gremlin_core::clock::VirtualClock;
use serde_json::json;

use super::*;

type Log = Arc<Mutex<Vec<String>>>;

fn note(log: &Log, text: String) {
    log.lock().unwrap().push(text);
}

struct FakeHistory(Log);

impl ModuleHistoryPort for FakeHistory {
    fn is_module_file(&self, path: &Path) -> bool {
        path.file_name().is_some_and(|n| n == "module.json")
    }
    fn text_before(&self, path: &Path) -> Option<String> {
        std::fs::read_to_string(path).ok()
    }
    fn before_change(&self, _path: &Path) {
        note(&self.0, "history before".into());
    }
    fn note_write(&self, _path: &Path, text: &str, old: Option<&str>) {
        note(
            &self.0,
            format!("history after old={}", old.is_some()) + &format!(" len={}", text.len()),
        );
    }
}

struct FakeEnv {
    log: Log,
    refresh_fails: bool,
}

impl StoreEnv for FakeEnv {
    fn trace(&self, action: &str, who: &str, function: &str, _path: &Path, result: &str) {
        note(
            &self.log,
            format!("trace {action} {who} {function} {result}"),
        );
    }
    fn report_refused(&self, title: &str, _text: &str) {
        note(&self.log, format!("refused: {title}"));
    }
    fn refresh_output(&self) -> Result<(), String> {
        note(&self.log, "refresh output".into());
        if self.refresh_fails {
            Err("boom".into())
        } else {
            Ok(())
        }
    }
    fn notify_module_files(&self) {
        note(&self.log, "ModuleFilesChanged".into());
    }
    fn dirs_changed(&self) {
        note(&self.log, "dirs changed".into());
    }
    fn warn(&self, message: &str) {
        note(&self.log, format!("warn {message}"));
    }
}

struct Temp(PathBuf);

impl Drop for Temp {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn host(name: &str, refresh_fails: bool) -> (StoreHost, Temp, Log) {
    let dir = std::env::temp_dir().join(format!("gp-store-host-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("OSC")).unwrap();
    let log: Log = Arc::default();
    let host = StoreHost::new(
        dir.clone(),
        Arc::new(FakeHistory(Arc::clone(&log))),
        Arc::new(VirtualClock::starting_now()),
        Arc::new(FakeEnv {
            log: Arc::clone(&log),
            refresh_fails,
        }),
    );
    (host, Temp(dir), log)
}

fn taken(log: &Log) -> Vec<String> {
    std::mem::take(&mut *log.lock().unwrap())
}

#[test]
fn an_update_writes_then_keeps_history_then_syncs_the_id_file_then_says_once() {
    let (host, temp, log) = host("order", false);
    let path = temp.0.join("OSC").join("module.json");
    let wrote = host
        .update_path(
            &path,
            &mut |doc| {
                doc.insert("boundGuidLocal".into(), json!("A7C3E91B"));
                doc.insert("device".into(), json!("OSC"));
                true
            },
            "Tester",
            true,
        )
        .unwrap();
    assert!(wrote);
    let said = taken(&log);
    let steps: Vec<&str> = said
        .iter()
        .map(|l| l.split(" len=").next().unwrap_or(l))
        .collect();
    assert_eq!(
        steps,
        [
            "history before",
            "history after old=false",
            "dirs changed",
            "refresh output",
            "ModuleFilesChanged",
            "trace SAVE Tester update ok",
        ]
    );
    assert!(said[1].starts_with("history after old=false len="));
    let id: serde_json::Value = serde_json::from_str(
        &std::fs::read_to_string(temp.0.join("OSC").join("device.json")).unwrap(),
    )
    .unwrap();
    assert_eq!(id["name"], "OSC");
    assert_eq!(host.read_path(&path)["device"], "OSC");
}

#[test]
fn a_change_that_says_no_writes_nothing() {
    let (host, temp, log) = host("no", false);
    let path = temp.0.join("OSC").join("module.json");
    assert!(!host.update_path(&path, &mut |_| false, "T", true).unwrap());
    assert!(taken(&log).is_empty());
    assert!(!path.exists());
}

#[test]
fn a_damaged_file_is_refused_and_left_as_it_is() {
    let (host, temp, log) = host("damaged", false);
    let path = temp.0.join("OSC").join("module.json");
    std::fs::write(&path, "{ not json").unwrap();
    let mut called = false;
    let wrote = host
        .update_path(
            &path,
            &mut |_| {
                called = true;
                true
            },
            "T",
            true,
        )
        .unwrap();
    assert!(!wrote && !called);
    let said = taken(&log);
    assert_eq!(said[0], "trace READ T update damaged");
    assert!(said[1].starts_with("refused: "));
    assert_eq!(std::fs::read_to_string(&path).unwrap(), "{ not json");
    // without a report the dialog is not asked
    host.update_path(&path, &mut |_| true, "T", false).unwrap();
    assert!(!taken(&log).iter().any(|l| l.starts_with("refused")));
}

#[test]
fn a_refresh_that_fails_is_logged_and_never_stops_the_save() {
    let (host, temp, log) = host("refresh", true);
    let path = temp.0.join("OSC").join("module.json");
    assert!(host.update_path(&path, &mut |_| true, "T", true).unwrap());
    let said = taken(&log);
    let at = said
        .iter()
        .position(|l| l.starts_with("warn Output claims"))
        .unwrap();
    assert_eq!(said[at + 1], "ModuleFilesChanged");
}

#[test]
fn a_failed_write_is_an_error_with_no_history_entry() {
    let (host, temp, log) = host("fail", false);
    // a folder where the file should go: the swap cannot replace it
    let path = temp.0.join("OSC").join("module.json");
    std::fs::create_dir_all(path.join("inner")).unwrap();
    let error = host
        .update_path(&path, &mut |_| true, "T", true)
        .unwrap_err();
    assert!(matches!(error, GremlinError::Io { .. }));
    let said = taken(&log);
    assert!(!said.iter().any(|l| l.starts_with("history after")));
    assert!(said.contains(&"trace SAVE T update error".to_owned()));
}

#[test]
fn a_damaged_file_reads_as_empty_and_is_named_in_the_log() {
    let (host, temp, log) = host("read", false);
    let path = temp.0.join("OSC").join("module.json");
    std::fs::write(&path, [0xff, 0xfe, 0x00]).unwrap();
    assert!(host.read_path(&path).is_empty());
    assert!(taken(&log)[0].starts_with("warn Skipped damaged file"));
    std::fs::write(&path, "[1, 2]").unwrap();
    assert!(host.read_path(&path).is_empty());
    assert!(taken(&log).is_empty());
}
