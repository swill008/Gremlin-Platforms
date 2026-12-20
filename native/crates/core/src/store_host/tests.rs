// SPDX-License-Identifier: GPL-3.0-only

//! The module files' owner over a fake History and a fake environment, on a real folder:
//! the order of a write's steps, `device.json` following the module file, a refused damaged
//! file, the burst notice and a failed write.

use std::path::Path;
use std::sync::{Arc, Mutex};

use crate::clock::VirtualClock;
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
    fn deleting(
        &self,
        path: &Path,
        _moved_to: Option<&Path>,
        delete: &mut dyn FnMut() -> std::io::Result<()>,
    ) -> std::io::Result<()> {
        delete()?;
        if !path.exists() {
            note(&self.0, "history deleted".into());
        }
        Ok(())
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
    fn error(&self, message: &str) {
        note(&self.log, format!("error {message}"));
    }
    fn devices(&self) -> DeviceContext {
        DeviceContext::default()
    }
}

struct Temp(PathBuf);

impl Drop for Temp {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// One folder per test: the name must be unique in this file (a repeat made two parallel
/// tests wipe each other's folder).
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
        .position(|l| l.starts_with("error Output claims"))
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

#[test]
fn the_owner_makes_a_folder_syncs_its_name_and_deletes_the_device() {
    let (host, temp, log) = host("folders", false);
    let guid = "{AAAAAAAA-0000-4000-8000-000000000001}";
    let made = host.ensure_device_dir("Old Stick", guid).unwrap();
    assert_eq!(made, temp.0.join("Old Stick"));
    host.update_path(&made.join("module.json"), &mut |_| true, "T", true)
        .unwrap();
    taken(&log);
    host.sync_dir_name("New Stick", guid);
    assert!(temp.0.join("New Stick").join("module.json").is_file());
    assert!(!temp.0.join("Old Stick").exists());
    taken(&log);
    assert_eq!(host.delete("New Stick", guid, false, "T"), "");
    assert!(temp.0.join("New Stick").is_dir());
    assert!(!temp.0.join("New Stick").join("module.json").exists());
    assert!(taken(&log).contains(&"history deleted".to_owned()));
    assert_eq!(host.delete("New Stick", guid, true, "T"), "");
    assert!(!temp.0.join("New Stick").exists());
    host.delete_path(&temp.0.join("nothing.json"), "T").unwrap();
}

#[test]
fn two_saves_at_once_both_land_and_leave_a_whole_file() {
    let (host, temp, _log) = host("two", false);
    let path = temp.0.join("OSC").join("module.json");
    std::thread::scope(|scope| {
        for n in 0..2 {
            let (host, path) = (&host, &path);
            scope.spawn(move || {
                for i in 0..20 {
                    host.update_path(
                        path,
                        &mut |doc| {
                            doc.insert(format!("k{n}_{i}"), json!(i));
                            true
                        },
                        "T",
                        true,
                    )
                    .unwrap();
                }
            });
        }
    });
    let doc = host.read_path(&path);
    assert!(!doc.is_empty(), "never a torn file");
    // J2-W9A: every save landed (two writers that both read the old file lost one change).
    assert_eq!(doc.len(), 40, "every save landed: {}", doc.len());
}

#[test]
fn a_save_while_another_thread_reads_never_shows_a_torn_file() {
    let (host, temp, _log) = host("read-torn", false);
    let path = temp.0.join("OSC").join("module.json");
    host.update_path(
        &path,
        &mut |d| {
            d.insert("a".into(), json!(1));
            true
        },
        "T",
        true,
    )
    .unwrap();
    std::thread::scope(|scope| {
        scope.spawn(|| {
            for _ in 0..200 {
                assert!(!host.read_path(&path).is_empty());
            }
        });
        for i in 0..30 {
            host.update_path(
                &path,
                &mut |d| {
                    d.insert("a".into(), json!(i));
                    true
                },
                "T",
                true,
            )
            .unwrap();
        }
    });
}

#[test]
fn a_delete_while_a_folder_sync_runs_ends_with_one_whole_state() {
    let (host, temp, _log) = host("race", false);
    let guid = "{AAAAAAAA-0000-4000-8000-000000000001}";
    let made = host.ensure_device_dir("Old Stick", guid).unwrap();
    host.update_path(&made.join("module.json"), &mut |_| true, "T", true)
        .unwrap();
    std::thread::scope(|scope| {
        scope.spawn(|| host.sync_dir_name("New Stick", guid));
        scope.spawn(|| host.delete("Old Stick", guid, false, "T"));
    });
    // The folder is one of the two names, never both, and no half-written id file.
    let old = temp.0.join("Old Stick").exists();
    let new = temp.0.join("New Stick").exists();
    assert!(old != new);
    let dir = if old { "Old Stick" } else { "New Stick" };
    let text = std::fs::read_to_string(temp.0.join(dir).join("device.json")).unwrap();
    assert!(serde_json::from_str::<serde_json::Value>(&text).is_ok());
}

/// Readers that open the file while a save swaps it in never see an empty module (the swap
/// gave them "not found" or "access denied" for an instant, and the read answered `{}`).
/// A stress: on the old read it failed in about a third of 400-save runs; 1500 saves with
/// eight readers make a miss all but certain.
#[test]
fn a_read_during_a_swap_never_comes_back_empty() {
    let (host, temp, _log) = host("read-swap", false);
    let path = temp.0.join("OSC").join("module.json");
    host.update_path(
        &path,
        &mut |d| {
            d.insert("a".into(), json!(1));
            true
        },
        "T",
        true,
    )
    .unwrap();
    let empties = std::sync::atomic::AtomicUsize::new(0);
    let done = std::sync::atomic::AtomicBool::new(false);
    std::thread::scope(|scope| {
        for _ in 0..8 {
            scope.spawn(|| {
                while !done.load(std::sync::atomic::Ordering::SeqCst) {
                    if host.read_path(&path).is_empty() {
                        empties.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                    }
                }
            });
        }
        for i in 0..1500 {
            host.update_path(
                &path,
                &mut |d| {
                    d.insert("a".into(), json!(i));
                    true
                },
                "T",
                true,
            )
            .unwrap();
        }
        done.store(true, std::sync::atomic::Ordering::SeqCst);
    });
    assert_eq!(empties.load(std::sync::atomic::Ordering::SeqCst), 0);
}

/// The swap's two transient refusals are tried again; anything else, and a file that stays
/// absent, answer as before.
#[test]
fn a_read_tries_again_only_for_the_swaps_two_refusals_and_only_so_long() {
    use std::io::{Error, ErrorKind};
    let path = std::path::Path::new("module.json");
    for refusal in [ErrorKind::NotFound, ErrorKind::PermissionDenied] {
        let mut calls = 0;
        let got = super::read_whole_with(path, |_| {
            calls += 1;
            if calls < 3 {
                Err(Error::from(refusal))
            } else {
                Ok(b"{}".to_vec())
            }
        });
        assert_eq!(got.unwrap(), b"{}", "{refusal:?}");
        assert_eq!(calls, 3);
    }
    let mut calls = 0;
    let got = super::read_whole_with(path, |_| {
        calls += 1;
        Err(Error::from(ErrorKind::InvalidData))
    });
    assert_eq!(got.unwrap_err().kind(), ErrorKind::InvalidData);
    assert_eq!(calls, 1, "another error is not retried");
    let mut calls = 0;
    let got = super::read_whole_with(path, |_| {
        calls += 1;
        Err(Error::from(ErrorKind::NotFound))
    });
    assert_eq!(got.unwrap_err().kind(), ErrorKind::NotFound);
    assert_eq!(
        calls,
        super::SWAP_READ_TURNS,
        "a missing file ends after the bounded turns"
    );
}

/// A save's swap waits for a read of the file in this program to finish, so no reader opens
/// it, or still holds it, while it is renamed (the gate behind the stress above, which only
/// failed on CI). On a read without the gate the save goes through at once.
#[test]
fn a_save_waits_for_a_read_in_progress_before_it_swaps() {
    let (host, temp, _log) = host("read-gate", false);
    let path = temp.0.join("OSC").join("module.json");
    let put = |value: i64| {
        host.update_path(
            &path,
            &mut |d| {
                d.insert("a".into(), json!(value));
                true
            },
            "T",
            true,
        )
        .unwrap();
    };
    put(1);
    let on_disk = || host.read_path(&path).get("a").cloned();
    std::thread::scope(|scope| {
        let saver = crate::module_file_io::read_beside_swaps(|| {
            let saver = scope.spawn(|| put(2));
            crate::clock::Clock::sleep(
                &crate::clock::SystemClock,
                std::time::Duration::from_millis(150),
            );
            let raw: serde_json::Value =
                serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
            assert_eq!(raw["a"], json!(1), "the save swapped during a read");
            saver
        });
        saver.join().unwrap();
    });
    assert_eq!(on_disk(), Some(json!(2)));
}
