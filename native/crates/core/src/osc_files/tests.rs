// SPDX-License-Identifier: GPL-3.0-only

//! The OSC file owner: the cleaners against what the old program made of the same values
//! (`testdata/cleaners.json`, saved answers, kept by hand),
//! and the order of a write's steps over fakes.

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use serde_json::{json, Value as Json};

use super::*;
use crate::error::Result as CoreResult;
use crate::notices::{Delivery, Handler, SubscriptionId};
use crate::owners::OscFilesOwner;

type Log = Arc<Mutex<Vec<String>>>;

fn note(log: &Log, text: String) {
    log.lock().unwrap().push(text);
}

/// A module store in memory: one document, or a damaged file.
struct FakeStore {
    doc: Mutex<Option<Doc>>,
    damaged: Mutex<bool>,
    fail: Mutex<bool>,
    /// The write fails as Windows refuses it (code 5), with the store's Python-form context.
    refused: Mutex<bool>,
    log: Log,
}

impl FileOwner for FakeStore {
    fn owner_name(&self) -> &'static str {
        "fake"
    }
    fn owned_paths(&self) -> Vec<PathBuf> {
        Vec::new()
    }
    fn flush(&self) {}
}

impl ModuleStoreOwner for FakeStore {
    fn read_path(&self, _path: &Path) -> Doc {
        if *self.damaged.lock().unwrap() {
            return Doc::new();
        }
        self.doc.lock().unwrap().clone().unwrap_or_default()
    }

    fn update_path(
        &self,
        _path: &Path,
        change: &mut dyn FnMut(&mut Doc) -> bool,
        who: &str,
        _report: bool,
    ) -> CoreResult<bool> {
        note(&self.log, format!("update by {who}"));
        if *self.damaged.lock().unwrap() {
            return Ok(false);
        }
        if *self.refused.lock().unwrap() {
            return Err(crate::error::GremlinError::Io {
                context: r"[WinError 5] Access is denied: 'C:\x\OSC\module.json.tmp'".into(),
                source: std::io::Error::from_raw_os_error(5),
            });
        }
        if *self.fail.lock().unwrap() {
            return Err(crate::error::GremlinError::Gremlin(
                // UNLOGGED: a fake store failing with an OS error.
                crate::error::ErrorText::unlogged("write failed"),
            ));
        }
        let mut doc = self.doc.lock().unwrap().clone().unwrap_or_default();
        if !change(&mut doc) {
            return Ok(false);
        }
        *self.doc.lock().unwrap() = Some(doc);
        note(&self.log, "written".into());
        Ok(true)
    }

    fn delete_path(&self, _path: &Path, _who: &str) -> CoreResult<()> {
        Ok(())
    }

    fn delete(&self, _name: &str, _guid: &str, _pictures: bool, _who: &str) -> String {
        String::new()
    }

    fn ensure_device_dir(&self, _name: &str, _guid: &str) -> CoreResult<std::path::PathBuf> {
        Ok(std::path::PathBuf::new())
    }

    fn sync_dir_name(&self, _name: &str, _guid: &str) {}
}

struct FakeHub(Log);

impl NoticeHub for FakeHub {
    fn subscribe(&self, _: Topic, _: Delivery, _: Handler) -> SubscriptionId {
        SubscriptionId(0)
    }
    fn unsubscribe(&self, _: SubscriptionId) {}
    fn send(&self, notice: Notice, origin: Origin) {
        assert_eq!(origin, Origin::Rust);
        let text = match &notice {
            Notice::Plain(topic) => topic.name().to_owned(),
            Notice::ShowNotification { title, text } => format!("showNotification {title}: {text}"),
            other => format!("{other:?}"),
        };
        note(&self.0, format!("notice {text}"));
    }
}

struct FakeHooks {
    log: Log,
    counter: Mutex<u32>,
    trace_fails: Arc<std::sync::atomic::AtomicBool>,
}

impl OscFilesHooks for FakeHooks {
    fn path(&self) -> OscResult<PathBuf> {
        Ok(PathBuf::from("modules/OSC/module.json"))
    }
    fn write_path(&self) -> OscResult<PathBuf> {
        note(&self.log, "folder made".into());
        self.path()
    }
    fn trace_on(&self) -> OscResult<bool> {
        Ok(true)
    }
    fn trace(&self, text: &str, warning: Option<bool>) -> OscResult<()> {
        if self.trace_fails.load(std::sync::atomic::Ordering::SeqCst) {
            note(&self.log, "trace raised".into());
            return Err(OscError::Hook("trace raised".into()));
        }
        note(&self.log, format!("trace {text} {warning:?}"));
        Ok(())
    }
    fn new_id(&self) -> OscResult<String> {
        let mut c = self.counter.lock().unwrap();
        *c += 1;
        Ok(format!("id{:030}", *c))
    }
    fn file_changed(&self) {
        note(&self.log, "engine osc_file_changed".into());
    }
}

fn owner() -> (OscFiles, Arc<FakeStore>, Log) {
    let (files, store, log, _) = owner_with_trace_switch();
    (files, store, log)
}

fn owner_with_trace_switch() -> (
    OscFiles,
    Arc<FakeStore>,
    Log,
    Arc<std::sync::atomic::AtomicBool>,
) {
    let trace_fails: Arc<std::sync::atomic::AtomicBool> = Arc::default();
    let log: Log = Arc::default();
    let store = Arc::new(FakeStore {
        doc: Mutex::new(None),
        damaged: Mutex::new(false),
        fail: Mutex::new(false),
        refused: Mutex::new(false),
        log: Arc::clone(&log),
    });
    let files = OscFiles::new(
        store.clone(),
        Arc::new(FakeHub(Arc::clone(&log))),
        Arc::new(FakeHooks {
            log: Arc::clone(&log),
            counter: Mutex::new(0),
            trace_fails: Arc::clone(&trace_fails),
        }),
    );
    (files, store, log, trace_fails)
}

fn taken(log: &Log) -> Vec<String> {
    std::mem::take(&mut *log.lock().unwrap())
}

#[test]
fn the_cleaners_give_what_python_gave() {
    let corpus: Vec<Json> = serde_json::from_str(include_str!("testdata/cleaners.json")).unwrap();
    assert!(corpus.len() > 100);
    for case in corpus {
        let name = case["fn"].as_str().unwrap();
        let input = pyjson::parse(case["input"].as_str().unwrap()).unwrap();
        let mut counter = 0_u32;
        let mut ids = || {
            counter += 1;
            Ok(format!("id{counter:030}"))
        };
        let got: OscResult<Json> = match name {
            "clean_server" => clean_server(Some(&input)).map(Json::Object),
            "sender_entry" => Ok(match &input {
                Json::Null => sender_entry(""),
                other => sender_entry(&value_str(other)),
            }
            .map_or(Json::Null, Json::String)),
            "clean_senders" => Ok(Json::Array(clean_senders(Some(&input)))),
            "clean_targets" => clean_targets(Some(&input), &mut ids)
                .map(|rows| Json::Array(rows.into_iter().map(Json::Object).collect())),
            "clean_feedback" => clean_feedback(Some(&input), &mut ids)
                .map(|rows| Json::Array(rows.into_iter().map(Json::Object).collect())),
            other => panic!("unknown cleaner {other}"),
        };
        let context = format!("{name}({})", case["input"].as_str().unwrap());
        match (case.get("output"), case.get("error")) {
            (Some(want), None) => {
                let got = pyjson::dumps(&got.expect(&context), &pyjson::Style::DEFAULT);
                assert_eq!(got, want.as_str().unwrap(), "{context}");
            }
            (None, Some(error)) => {
                assert_eq!(error[0], "OverflowError", "{context}");
                match got {
                    Ok(value) => panic!("{context}: expected an error, got {value}"),
                    Err(e) => assert_eq!(
                        e,
                        OscError::Overflow(error[1].as_str().unwrap().to_owned()),
                        "{context}"
                    ),
                }
            }
            _ => panic!("bad case {context}"),
        }
    }
}

#[test]
fn the_default_target_keeps_its_python_id() {
    let target = default_target();
    assert_eq!(target["id"], "296f02b125fa584ea2f77f94cd8de38d");
}

#[test]
fn a_changed_server_writes_then_traces_then_says_then_tells_the_engine() {
    let (files, store, log) = owner();
    assert!(files
        .write_server_json(&json!({"port": "9001"}), "Tester")
        .unwrap());
    assert_eq!(
        taken(&log),
        [
            "folder made",
            "update by Tester",
            "written",
            "trace OSC/module.json saved (server settings) None",
            "notice oscServerSettingsChanged",
            "engine osc_file_changed",
        ]
    );
    let doc = store.doc.lock().unwrap().clone().unwrap();
    let keys: Vec<&String> = doc.keys().collect();
    assert_eq!(
        keys,
        [
            "kind",
            "device",
            "direction",
            "boundName",
            "boundGuidLocal",
            "server"
        ]
    );
    // the same settings again: nothing written, no notice, no engine call
    assert!(!files.write_server_json(&json!({"port": 9001}), "").unwrap());
    assert_eq!(
        taken(&log),
        [
            "folder made",
            "update by OSC",
            "trace OSC/module.json not written (server settings unchanged) Some(false)",
        ]
    );
}

#[test]
fn a_damaged_file_is_refused_with_a_warning_and_no_notice() {
    let (files, store, log) = owner();
    *store.damaged.lock().unwrap() = true;
    assert!(!files.write_feedback_json(&json!([]), "F").unwrap());
    assert_eq!(
        taken(&log),
        [
            "folder made",
            "update by F",
            "trace OSC/module.json not saved: the file is damaged (refused) Some(true)",
        ]
    );
}

#[test]
fn a_failed_write_is_an_error_and_says_nothing() {
    let (files, store, log) = owner();
    *store.fail.lock().unwrap() = true;
    let error = files
        .write_targets_json(&json!([{"name": "A"}]), "")
        .unwrap_err();
    assert!(matches!(error, OscError::Hook(_)));
    assert_eq!(taken(&log), ["folder made", "update by OSC"]);
}

#[test]
fn rows_are_saved_with_the_unreadable_entries_in_their_places() {
    let (files, store, log) = owner();
    *store.doc.lock().unwrap() = Some(
        serde_json::from_str(
            r#"{"notes": "kept", "claim": {"friendly": {"osc:old": "Old", "axis:1": "x"}}}"#,
        )
        .unwrap(),
    );
    let rows = SaveRows {
        to_dict: json!({"inputs": [{"uid": "a"}, {"uid": "b"}, 5]}),
        unreadable: vec![(5, json!({"odd": 1})), (0, json!("junk"))],
        layout: json!({"groups": ["G"], "order": [], "group_of": {}}),
        names: serde_json::from_str(r#"{"osc:a": "Fire"}"#).unwrap(),
        loaded: serde_json::from_str(r#"{"osc:old": "Old"}"#).unwrap(),
        targets: None,
    };
    assert!(files.save_rows(&rows, "S").unwrap());
    let doc = store.doc.lock().unwrap().clone().unwrap();
    assert_eq!(
        doc["inputs"],
        json!(["junk", {"uid": "a"}, {"uid": "b"}, {"odd": 1}])
    );
    assert_eq!(
        doc["claim"]["friendly"],
        json!({"axis:1": "x", "osc:a": "Fire"})
    );
    assert_eq!(doc["layout"]["groups"], json!(["G"]));
    assert_eq!(doc["notes"], "kept");
    let said = taken(&log);
    assert_eq!(
        said.last().map(String::as_str),
        Some("engine osc_file_changed")
    );
    assert!(said.contains(&"trace OSC/module.json saved (4 inputs) None".to_owned()));
}

#[test]
fn a_reload_says_the_warnings_then_the_four_notices_then_tells_the_engine() {
    let (files, _store, log) = owner();
    files.reloaded(&["a".into(), "b".into()]);
    assert_eq!(
        taken(&log),
        [
            "notice showNotification OSC: a\nb",
            "notice oscDeviceReloaded",
            "notice oscDeviceModified",
            "notice oscServerSettingsChanged",
            "notice oscFeedbackChanged",
            "engine osc_file_changed",
        ]
    );
}

#[test]
fn the_companion_target_is_added_once() {
    let (files, _store, _log) = owner();
    let first = files.ensure_companion_target("E").unwrap();
    assert_eq!(first["port"], 12321);
    let again = files.ensure_companion_target("").unwrap();
    assert_eq!(first, again);
    assert_eq!(files.read_targets().unwrap().len(), 2);
}

#[test]
fn a_raising_trace_stops_the_write_where_python_stopped() {
    // The old program: the trace line is written after the file and before the notice, so a trace
    // that raises leaves the file written and says no notice and tells no engine.
    let (files, store, log, fails) = owner_with_trace_switch();
    fails.store(true, std::sync::atomic::Ordering::SeqCst);
    let error = files
        .write_server_json(&json!({"port": 9001}), "T")
        .unwrap_err();
    assert!(matches!(error, OscError::Hook(_)));
    assert_eq!(
        taken(&log),
        ["folder made", "update by T", "written", "trace raised"]
    );
    assert!(store.doc.lock().unwrap().is_some());
}

#[test]
fn a_raising_id_hook_stops_the_cleaner_before_the_file_is_touched() {
    struct Failing;
    let mut calls = 0;
    let mut ids = || -> OscResult<String> {
        calls += 1;
        let _ = Failing;
        Err(OscError::Hook("new_id raised".into()))
    };
    let raw = json!([{"name": "A"}, {"name": "B"}]);
    assert!(clean_targets(Some(&raw), &mut ids).is_err());
    assert_eq!(calls, 1);
}

#[test]
fn a_write_the_store_refuses_reads_in_plain_words() {
    // File > Save Profile with an unwritable OSC file: the "not written" line takes this text
    // (question 22 a), so it is the plain reason, never Windows' or Python's text.
    let (files, store, _log) = owner();
    *store.refused.lock().unwrap() = true;
    let rows = SaveRows {
        to_dict: json!({"inputs": [{"uid": "a"}]}),
        unreadable: Vec::new(),
        layout: json!({"groups": [], "order": [], "group_of": {}}),
        names: Doc::new(),
        loaded: Doc::new(),
        targets: None,
    };
    let saves = [
        files.save_rows(&rows, "S").unwrap_err(),
        files
            .write_targets_json(&json!([{"name": "A"}]), "")
            .unwrap_err(),
        files
            .write_server_json(&json!({"port": 9}), "")
            .unwrap_err(),
    ];
    for error in saves {
        let text = match error {
            OscError::Hook(text) => text,
            other => panic!("a refused write is a hook error: {other:?}"),
        };
        assert_eq!(
            text,
            "access was refused, because it's read-only or the program isn't allowed to write there"
        );
        assert!(
            !text.contains("WinError") && !text.contains("Errno"),
            "{text}"
        );
    }
}
