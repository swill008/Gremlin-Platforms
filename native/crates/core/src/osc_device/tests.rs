// SPDX-License-Identifier: GPL-3.0-only

//! OSC's rows with their file against what the old program did (`osc_rows_expected.json`, "files"):
//! load, save, save if dirty and the reload after the file was replaced, over the real
//! `OscFiles` and a store in memory. Then the races: an edit and a reload from two threads,
//! and two edits at once.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use serde_json::json;

use super::testkit::{fixture, golden, model_fixture};
use super::*;
use crate::osc_rows::to_enum;

/// A program thread (`threads::start`) whose result is waited for, bounded.
struct Joined<R> {
    handle: crate::threads::ThreadHandle,
    slot: Arc<Mutex<Option<R>>>,
}

impl<R> Joined<R> {
    fn join(self) -> R {
        assert!(self.handle.wait(Duration::from_secs(60)), "thread ended");
        lock(&self.slot).take().expect("the thread gave a result")
    }
}

fn spawn<R: Send + 'static>(name: &str, f: impl FnOnce() -> R + Send + 'static) -> Joined<R> {
    let slot = Arc::new(Mutex::new(None));
    let put = Arc::clone(&slot);
    let handle =
        crate::threads::start(name, move || *lock(&put) = Some(f()), None).expect("thread starts");
    Joined { handle, slot }
}

fn map(value: &Value) -> Map<String, Value> {
    value.as_object().cloned().unwrap_or_default()
}

#[test]
fn load_save_and_reload_give_pythons_file_notices_and_rows() {
    let golden = golden();
    let mut checked = 0;
    for (name, sc) in golden["files"].as_object().unwrap() {
        let input = &sc["input"];
        let fx = fixture(input["file"].as_object().cloned(), !input["file"].is_null());
        let device = &fx.device;
        let path = fx.hooks.path.clone();
        for (n, step) in sc["ops"].as_array().unwrap().iter().enumerate() {
            let op = &step["op"];
            let case = format!("{name} #{n} {op}");
            let mut result = json!({});
            match op[0].as_str().unwrap() {
                "load" => {
                    let server = device.load_file().unwrap();
                    result = json!({"server": server});
                }
                "create" => {
                    let kind = to_enum(op[1].as_str().unwrap()).unwrap();
                    let row = device
                        .with_rows(|r| {
                            let label = op[2].as_str().unwrap();
                            r.create(kind, label, Some(&format!("u{label}")), None, &map(&op[3]))
                        })
                        .unwrap();
                    result = json!({"uid": row.uid});
                }
                "delete" => {
                    device.delete(op[1].as_str().unwrap()).unwrap();
                }
                "set_layout" => device.set_layout(map(&op[1]), map(&op[2])),
                "save" => {
                    result = json!({"ok": device.save(op[1].as_str().unwrap()).unwrap()});
                }
                "save_if_dirty" => {
                    result = json!({"ok": device.save_if_dirty(op[1].as_str().unwrap()).unwrap()});
                }
                "replace" => {
                    *fx.store.doc.lock().unwrap() = Some(map(&op[1]));
                    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
                    std::fs::write(&path, "{}").unwrap();
                    assert!(device.file_replaced(&path), "{case}");
                }
                "replace_other_file" => {
                    let other = path.parent().unwrap().join("other").join("module.json");
                    std::fs::create_dir_all(other.parent().unwrap()).unwrap();
                    std::fs::write(&other, "{}").unwrap();
                    assert!(!device.file_replaced(&other), "{case}");
                }
                other => panic!("unknown op {other}"),
            }
            assert_eq!(result, step["result"], "{case}");
            let state = &step["state"];
            assert_eq!(device.to_dict()["inputs"], state["inputs"], "{case}");
            assert_eq!(device.dirty(), state["dirty"], "{case}");
            assert_eq!(Value::Object(device.layout()), state["layout"], "{case}");
            assert_eq!(Value::Object(device.names()), state["names"], "{case}");
            let unreadable: Vec<Value> = device
                .unreadable()
                .iter()
                .map(|(i, e)| json!([i, e]))
                .collect();
            assert_eq!(Value::Array(unreadable), state["unreadable"], "{case}");
            assert_eq!(json!(device.load_warnings()), state["warnings"], "{case}");
            let held = fx.store.doc.lock().unwrap().clone();
            let held = held.map_or(Value::Null, Value::Object);
            assert_eq!(held, step["file"], "{case}");
            assert_eq!(Value::Array(fx.hub.take()), step["notices"], "{case}");
            assert_eq!(
                Value::Array(fx.hooks.take_traces()),
                step["traces"],
                "{case}"
            );
            // The old program logged each warning of a load; so does the owner (a `log` line).
            let loads = matches!(op[0].as_str().unwrap(), "load" | "replace");
            let logged: Vec<String> = if loads {
                device
                    .load_warnings()
                    .iter()
                    .map(|w| format!("WARNING: {w}"))
                    .collect()
            } else {
                Vec::new()
            };
            assert_eq!(json!(logged), step["logs"], "{case}");
            checked += 1;
        }
    }
    assert!(checked > 15, "{checked}");
}

/// What must hold of the rows whenever anyone looks: ids and numbers and addresses unique.
fn consistent(rows: &[OscRow]) {
    let mut uids = std::collections::HashSet::new();
    let mut numbers = std::collections::HashSet::new();
    let mut labels = std::collections::HashSet::new();
    for r in rows {
        assert!(uids.insert(r.uid.to_string()), "uid twice: {}", r.uid);
        assert!(
            numbers.insert((r.input_type, r.input_id)),
            "number twice: {:?} {}",
            r.input_type,
            r.input_id
        );
        assert!(
            labels.insert(crate::pytext::casefold(&r.label)),
            "address twice: {}",
            r.label
        );
    }
}

#[test]
fn edits_from_one_thread_while_the_file_is_read_again_from_another_stay_whole() {
    let file = json!({"inputs": [
        {"uid": "f1", "label": "/f1"}, {"uid": "f2", "label": "/f2", "type": "axis"}
    ]});
    let fx = fixture(file.as_object().cloned(), true);
    let device = fx.device.clone();
    device.load_file().unwrap();
    let path = fx.hooks.path.clone();
    fx.hub.take();
    let done = Arc::new(AtomicBool::new(false));
    let editor = {
        let device = device.clone();
        spawn("osc-rows-editor", move || {
            for i in 0..60 {
                let mut s = Map::new();
                s.insert("address".into(), json!(format!("/edit/{i}")));
                device.create_configured_input(&s);
            }
        })
    };
    let reloader = {
        let device = device.clone();
        let path = path.clone();
        spawn("osc-rows-reloader", move || {
            for _ in 0..25 {
                assert!(device.file_replaced(&path));
            }
        })
    };
    let observer = {
        let device = device.clone();
        let done = done.clone();
        spawn("osc-rows-observer", move || {
            while !done.load(Ordering::SeqCst) {
                consistent(&device.rows());
            }
        })
    };
    editor.join();
    reloader.join();
    done.store(true, Ordering::SeqCst);
    observer.join();
    consistent(&device.rows());
    // Every edit announced itself once, in order; every reload said its four notices.
    assert_eq!(device.last_edit().0, 60);
    let sent = fx.hub.take();
    let modified = sent
        .iter()
        .filter(|n| **n == json!(["oscDeviceModified"]))
        .count();
    assert_eq!(modified, 60 + 25);
    let reloaded = sent
        .iter()
        .filter(|n| **n == json!(["oscDeviceReloaded"]))
        .count();
    assert_eq!(reloaded, 25);
    // One more reload, last: the rows are the file's again and clean.
    assert!(device.file_replaced(&path));
    let labels: Vec<String> = device.rows().iter().map(|r| r.label.clone()).collect();
    assert_eq!(labels, ["/f1", "/f2"]);
    assert!(!device.dirty());
}

#[test]
fn two_edits_at_once_are_made_one_after_the_other() {
    for round in 0..40 {
        let fx = model_fixture();
        let barrier = Arc::new(std::sync::Barrier::new(2));
        let handles: Vec<_> = (0..2)
            .map(|_| {
                let device = fx.device.clone();
                let barrier = barrier.clone();
                spawn("osc-rows-add", move || {
                    let mut s = Map::new();
                    s.insert("address".into(), json!(format!("/same/{round}")));
                    barrier.wait();
                    device.create_configured_input(&s)
                })
            })
            .collect();
        let outcomes: Vec<_> = handles.into_iter().map(Joined::join).collect();
        // One added it; the other found it there and selected it (no error).
        assert_eq!(
            outcomes.iter().filter(|o| o.added).count(),
            1,
            "round {round}"
        );
        assert_eq!(outcomes[0].select, outcomes[1].select, "round {round}");
        assert_eq!(fx.device.len(), 1);
        assert_eq!(fx.device.last_edit().0, 1);
        assert_eq!(fx.hub.take(), vec![json!(["oscDeviceModified"])]);
        // Two different addresses at once: both land, numbers distinct.
        let handles: Vec<_> = (0..2)
            .map(|i| {
                let device = fx.device.clone();
                spawn("osc-rows-add-other", move || {
                    let mut s = Map::new();
                    s.insert("address".into(), json!(format!("/other/{i}")));
                    device.create_configured_input(&s)
                })
            })
            .collect();
        for h in handles {
            assert!(h.join().added);
        }
        consistent(&fx.device.rows());
        assert_eq!(fx.device.len(), 3);
        assert_eq!(fx.device.last_edit().0, 3);
    }
}

#[test]
fn a_save_while_an_edit_lands_leaves_the_edit_to_save() {
    let fx = fixture(None, false);
    let device = fx.device.clone();
    device
        .with_rows(|r| r.create(InputType::JoystickButton, "/a", None, None, &Map::new()))
        .unwrap();
    let state = fx.device.state.clone();
    // The snapshot a save takes, then an edit, then the save's end.
    let snapshot = RowsSource::dirty_rows(&*state).unwrap();
    device
        .with_rows(|r| r.create(InputType::JoystickButton, "/b", None, None, &Map::new()))
        .unwrap();
    RowsSource::rows_saved(&*state, &snapshot.names);
    assert!(device.dirty());
}

#[test]
fn a_file_replaced_elsewhere_is_not_ours() {
    let fx = fixture(None, false);
    assert!(!fx
        .device
        .file_replaced(std::path::Path::new("some/other/module.json")));
    assert!(fx.hub.take().is_empty());
}

// ---- made in memory, not saved (an insert's Create; contract D-OWNERS 1.2, 1.3) ------------
// Each fails on f8c8078d3: there is no `create_from_row`, `take_out_input_unsaved`, `add_target_unsaved` or
// `take_out_target_unsaved`, and OSC's targets are never held in memory.

/// What the store's one document holds under `key` (None: no such key, or no file yet).
fn stored(fx: &super::testkit::Fixture, key: &str) -> Option<Value> {
    lock(&fx.store.doc)
        .as_ref()
        .and_then(|doc| doc.get(key).cloned())
}

fn target(id: &str, name: &str) -> Doc {
    map(&json!({"id": id, "name": name, "host": "192.168.1.20", "port": 9000}))
}

fn ids(targets: &[Doc]) -> Vec<String> {
    targets
        .iter()
        .map(|t| {
            t.get("id")
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_owned()
        })
        .collect()
}

/// 16 S197, 09 S200, D-Q10 a: an OSC input made from a row is in memory (the title's `*`); the next save writes it;
/// the insert's Undo takes it out again, once.
#[test]
fn an_osc_input_made_from_a_row_is_dirty_and_written_by_the_next_save() {
    let fx = fixture(None, false);
    fx.device.load_file().unwrap();
    let row = map(&json!({"type": "button", "label": "/fader/1", "uid": "u1", "id": 2}));
    let made = fx.device.create_from_row(&row).unwrap();
    assert_eq!(
        (made.uid_text(), made.input_id, made.label.as_str()),
        (Some("u1"), 2, "/fader/1")
    );
    assert!(fx.device.dirty());
    assert_eq!(stored(&fx, "inputs"), None, "nothing is saved yet");
    assert!(fx.device.save_if_dirty("").unwrap());
    assert!(stored(&fx, "inputs")
        .unwrap()
        .to_string()
        .contains("\"u1\""));
    assert!(fx.device.take_out_input_unsaved("u1"));
    assert!(fx.device.by_uid("u1").is_none());
    assert!(fx.device.dirty());
    assert!(
        !fx.device.take_out_input_unsaved("u1"),
        "not there: nothing"
    );
}

/// A target added in memory is what every reader sees at once; the file gets it only with the next save, written
/// with the inputs in that one write; then nothing waits.
#[test]
fn an_osc_target_added_unsaved_is_read_at_once_and_written_by_the_next_save() {
    let fx = fixture(None, false);
    fx.device.load_file().unwrap();
    let before = ids(&fx.device.files.read_targets().unwrap());
    assert_eq!(
        fx.device.add_target_unsaved(&target("t1", "Mixer")),
        Ok(true)
    );
    let seen = fx.device.files.read_targets().unwrap();
    assert_eq!(ids(&seen), [before.clone(), vec!["t1".to_owned()]].concat());
    assert_eq!(seen.last().unwrap()["host"], json!("192.168.1.20"));
    assert!(fx.device.dirty());
    assert_eq!(stored(&fx, "targets"), None, "nothing is saved yet");
    assert!(fx.device.save_if_dirty("").unwrap());
    let written = stored(&fx, "targets").unwrap();
    assert_eq!(
        written.as_array().unwrap().len(),
        before.len() + 1,
        "{written}"
    );
    assert!(written.to_string().contains("\"t1\""));
    assert!(
        stored(&fx, "inputs").is_some(),
        "the inputs are in the same write"
    );
    assert!(!fx.device.dirty());
    assert_eq!(fx.device.state.pending_targets(), None);
}

/// 09 S46: Discard (the file read again) drops a target added in memory.
#[test]
fn discard_drops_a_target_added_unsaved() {
    let fx = fixture(None, false);
    fx.device.load_file().unwrap();
    fx.device
        .add_target_unsaved(&target("t1", "Mixer"))
        .unwrap();
    fx.device.load_file().unwrap();
    assert!(!ids(&fx.device.files.read_targets().unwrap()).contains(&"t1".to_owned()));
    assert_eq!(fx.device.state.pending_targets(), None);
    assert!(!fx.device.dirty());
}

/// Q4 a (the lead): a targets write made another way (Module Setup's OK) writes the list it read, the waiting target
/// included, and nothing waits any more.
#[test]
fn a_targets_write_made_another_way_takes_the_waiting_target_with_it() {
    let fx = fixture(None, false);
    fx.device.load_file().unwrap();
    fx.device
        .add_target_unsaved(&target("t1", "Mixer"))
        .unwrap();
    let all = fx.device.files.read_targets().unwrap();
    assert!(fx
        .device
        .files
        .write_targets(&all, "OSC Module Setup")
        .unwrap());
    assert!(stored(&fx, "targets")
        .unwrap()
        .to_string()
        .contains("\"t1\""));
    assert_eq!(fx.device.state.pending_targets(), None);
}

/// The OSC page's own Undo reloads the rows (`load_dict`); a waiting target stays.
#[test]
fn the_osc_pages_own_undo_keeps_a_waiting_target() {
    let fx = fixture(None, false);
    fx.device.load_file().unwrap();
    fx.device
        .add_target_unsaved(&target("t1", "Mixer"))
        .unwrap();
    fx.device.load_dict(&json!({"inputs": []}), true);
    fx.device.mark_dirty();
    assert!(ids(&fx.device.files.read_targets().unwrap()).contains(&"t1".to_owned()));
}

/// An id that is here already is not added again; the Undo takes it out once.
#[test]
fn a_target_id_here_already_is_not_added_again_and_undo_takes_it_out_once() {
    let fx = fixture(None, false);
    fx.device.load_file().unwrap();
    assert_eq!(
        fx.device.add_target_unsaved(&target("t1", "Mixer")),
        Ok(true)
    );
    assert_eq!(
        fx.device.add_target_unsaved(&target("t1", "Other")),
        Ok(false)
    );
    assert!(fx.device.take_out_target_unsaved("t1"));
    assert!(!ids(&fx.device.files.read_targets().unwrap()).contains(&"t1".to_owned()));
    assert!(
        !fx.device.take_out_target_unsaved("t1"),
        "not there: nothing"
    );
    assert!(fx.device.dirty());
}

/// An in-place replace onto another input's address is refused (OSC's own rule), and nothing changes.
#[test]
fn an_in_place_replace_onto_another_inputs_address_is_refused() {
    let fx = fixture(None, false);
    for n in 1..=2 {
        let row = map(
            &json!({"uid": format!("o{n}"), "type": "button", "id": n, "label": format!("/f/{n}")}),
        );
        fx.device.create_from_row(&row).unwrap();
    }
    let before = fx.device.to_dict();
    let mut clash = map(&fx.device.by_uid("o2").unwrap().to_json());
    clash.insert("label".into(), json!("/f/1"));
    assert!(fx.device.replace_input_unsaved(&clash).is_err());
    assert_eq!(fx.device.to_dict(), before);
}
