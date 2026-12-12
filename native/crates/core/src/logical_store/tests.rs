// SPDX-License-Identifier: GPL-3.0-only

//! The Logical Device file owner over fakes: the cleaning rules, the edit of the file and
//! the order of the reload notices.

use std::path::Path;
use std::sync::{Arc, Mutex};

use serde_json::json;

use super::*;
use crate::error::Result as CoreResult;
use crate::notices::{Delivery, Handler, SubscriptionId};

type Log = Arc<Mutex<Vec<String>>>;

struct FakeStore {
    doc: Mutex<Option<Doc>>,
    damaged: bool,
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
        self.doc.lock().unwrap().clone().unwrap_or_default()
    }

    fn update_path(
        &self,
        _path: &Path,
        change: &mut dyn FnMut(&mut Doc) -> bool,
        _who: &str,
        _report: bool,
    ) -> CoreResult<bool> {
        if self.damaged {
            return Ok(false);
        }
        let mut doc = self.doc.lock().unwrap().clone().unwrap_or_default();
        if !change(&mut doc) {
            return Ok(false);
        }
        *self.doc.lock().unwrap() = Some(doc);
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
    fn send(&self, notice: Notice, _origin: Origin) {
        let text = match &notice {
            Notice::Plain(topic) => topic.python_name().to_owned(),
            Notice::ShowNotification { title, text } => format!("showNotification {title}: {text}"),
            other => format!("{other:?}"),
        };
        self.0.lock().unwrap().push(text);
    }
}

struct FakeHooks;

impl LogicalFileHooks for FakeHooks {
    fn path(&self) -> OscResult<PathBuf> {
        Ok(PathBuf::from("modules/Logical Device/module.json"))
    }
    fn write_path(&self) -> OscResult<PathBuf> {
        self.path()
    }
}

fn owner(doc: Option<serde_json::Value>, damaged: bool) -> (LogicalFile, Arc<FakeStore>, Log) {
    let log: Log = Arc::default();
    let store = Arc::new(FakeStore {
        doc: Mutex::new(doc.map(|d| d.as_object().unwrap().clone())),
        damaged,
    });
    let file = LogicalFile::new(
        store.clone(),
        Arc::new(FakeHub(log.clone())),
        Arc::new(FakeHooks),
    );
    (file, store, log)
}

#[test]
fn a_layout_is_cleaned_as_python_cleaned_it() {
    let raw = json!({"controls": [{"a": 1}, 5, "x"], "groups": ["G", " ", "", 0, 7, true, null]});
    let kept = clean_layout(Some(&raw), true);
    assert_eq!(kept["controls"], json!([{"a": 1}, 5, "x"]));
    assert_eq!(kept["groups"], json!(["G", "7", "True"]));
    let dropped = clean_layout(Some(&raw), false);
    assert_eq!(dropped["controls"], json!([{"a": 1}]));
    assert_eq!(
        clean_layout(Some(&json!("x")), false)["controls"],
        json!([])
    );
    assert_eq!(clean_layout(None, true)["groups"], json!([]));
}

#[test]
fn unreadable_controls_go_back_to_their_places() {
    let layout = clean_layout(Some(&json!({"controls": [{"n": 1}, {"n": 2}]})), false);
    let out = with_unreadable(
        &layout,
        &[(9, json!("late")), (0, json!("first")), (2, json!("mid"))],
    );
    assert_eq!(
        out["controls"],
        json!(["first", {"n": 1}, "mid", {"n": 2}, "late"])
    );
}

#[test]
fn a_save_keeps_the_other_keys_and_adds_the_identity_once() {
    let (file, store, _log) = owner(Some(json!({"notes": "kept", "device": "Mine"})), false);
    assert!(file
        .save_rows(
            &json!({"controls": [{"uid": "u"}], "groups": ["G"]}),
            &[],
            ""
        )
        .unwrap());
    let doc = store.doc.lock().unwrap().clone().unwrap();
    let keys: Vec<&String> = doc.keys().collect();
    assert_eq!(
        keys,
        [
            "notes",
            "device",
            "kind",
            "direction",
            "boundName",
            "boundGuidLocal",
            "logical-device"
        ]
    );
    assert_eq!(doc["device"], "Mine");
    assert_eq!(
        doc["boundGuidLocal"],
        "F0AF472F-8E17-493B-A1EB-7333EE8543F2"
    );
}

#[test]
fn a_damaged_file_is_refused() {
    let (file, store, _log) = owner(None, true);
    assert!(!file.save_rows(&json!({}), &[], "W").unwrap());
    assert!(store.doc.lock().unwrap().is_none());
}

#[test]
fn a_reload_says_the_warnings_then_the_two_notices() {
    let (file, _store, log) = owner(None, false);
    file.reloaded(&["w1".into(), "w2".into()]);
    assert_eq!(
        *log.lock().unwrap(),
        [
            "showNotification Logical Device: w1\nw2",
            "logicalDeviceReloaded",
            "logicalDeviceModified",
        ]
    );
}
