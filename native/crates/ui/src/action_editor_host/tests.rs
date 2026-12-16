// SPDX-License-Identifier: GPL-3.0-only

use std::sync::{Arc, Mutex, MutexGuard};

use serde_json::{json, Value};

use super::*;

/// The backend is process-wide: tests that install one run one at a time.
static SERIAL: Mutex<()> = Mutex::new(());

fn serial() -> MutexGuard<'static, ()> {
    SERIAL.lock().unwrap_or_else(|e| e.into_inner())
}

/// A Python stand-in: the data's label and activation, and every call in order.
#[derive(Default)]
struct Fake {
    label: Mutex<String>,
    activation: Mutex<String>,
    calls: Mutex<Vec<String>>,
    create: Mutex<Value>,
    can_move: Mutex<bool>,
    /// A detached editor: no root action to read.
    detached: Mutex<bool>,
}

impl EditorBackend for Fake {
    fn call(&self, handle: Handle, name: &str, args: Vec<Value>) -> Result<Value, PyError> {
        let args_text: Vec<String> = args.iter().map(Value::to_string).collect();
        self.calls
            .lock()
            .unwrap()
            .push(format!("{handle}:{name}({})", args_text.join(",")));
        Ok(match name {
            "base_state" => {
                let detached = *self.detached.lock().unwrap();
                json!([
                    *self.activation.lock().unwrap(),
                    *self.label.lock().unwrap(),
                    !detached,
                    7,
                    if detached {
                        json!("'_DetachedBinding' object has no attribute 'root_action'")
                    } else {
                        Value::Null
                    },
                    detached
                ])
            }
            "set_label" => {
                *self.label.lock().unwrap() = args[0].as_str().unwrap().to_owned();
                Value::Null
            }
            "set_activation" => {
                *self.activation.lock().unwrap() = args[0].as_str().unwrap().to_owned();
                Value::Null
            }
            "library_create" => self.create.lock().unwrap().clone(),
            "can_move" => json!(*self.can_move.lock().unwrap()),
            "compatible_inputs" => json!([
                [["Map to vJoy", true], ["Macro", false]],
                [
                    ["Macro", "macro"],
                    ["Root", "root"],
                    ["Chain", "chain"],
                    ["Map to vJoy", "map-to-vjoy"]
                ]
            ]),
            "shared_with" => json!([[null, "Button 1", "Default"], ["Stick", "X Axis", "Fly"]]),
            "boom" => {
                return Err(PyError {
                    class: "KeyError".into(),
                    text: "'x'".into(),
                })
            }
            _ => Value::Null,
        })
    }
}

fn fake() -> Arc<Fake> {
    let f = Arc::new(Fake::default());
    *f.label.lock().unwrap() = "old".into();
    *f.activation.lock().unwrap() = "Both".into();
    install(f.clone());
    f
}

/// What a QML handler does on a signal.
type Handler<'a> = Box<dyn FnMut(&mut Vec<String>) + 'a>;

/// Records signals; may call back into the editor on a signal, as a QML handler does.
struct Rec<'a> {
    seen: Vec<String>,
    on_signal: Option<Handler<'a>>,
}

impl Sink for Rec<'_> {
    fn signal(&mut self, name: &'static str) {
        self.seen.push(format!("sig:{name}"));
        if let Some(f) = self.on_signal.as_mut() {
            f(&mut self.seen);
        }
    }
    fn item_signal(&mut self, name: &'static str, index: usize) {
        self.seen.push(format!("sig:{name}[{index}]"));
    }
}

fn rec<'a>() -> Rec<'a> {
    Rec {
        seen: Vec::new(),
        on_signal: None,
    }
}

#[test]
fn a_label_is_written_before_the_signals_and_a_root_asks_for_a_later_refresh() {
    let _g = serial();
    let f = fake();
    let mut sink = rec();
    set_action_label(3, "new", &mut sink);
    assert_eq!(sink.seen, ["sig:actionChanged"]);
    assert_eq!(
        *f.calls.lock().unwrap(),
        [
            "3:base_state()",
            "3:set_label(\"new\")",
            "3:actions_changed()",
            "3:later(\"inputItemChanged\",7)",
        ]
    );
    // The same label again: nothing written, nothing sent.
    f.calls.lock().unwrap().clear();
    let mut sink = rec();
    set_action_label(3, "new", &mut sink);
    assert!(sink.seen.is_empty());
    assert_eq!(*f.calls.lock().unwrap(), ["3:base_state()"]);
}

#[test]
fn a_call_made_during_the_replay_sees_the_written_state() {
    let _g = serial();
    let f = fake();
    // A QML handler on actionChanged switches release off: it must see press already off.
    let mut sink = Rec {
        seen: Vec::new(),
        on_signal: Some(Box::new(|seen: &mut Vec<String>| {
            if seen.len() == 1 {
                let mut inner = rec();
                set_activation(3, false, false, &mut inner);
                seen.extend(inner.seen.into_iter().map(|s| format!("inner {s}")));
            }
        })),
    };
    set_activation(3, true, false, &mut sink);
    assert_eq!(*f.activation.lock().unwrap(), "Deactivated");
    assert_eq!(sink.seen, ["sig:actionChanged", "inner sig:actionChanged"]);
}

#[test]
fn append_asks_the_library_first_then_runs_the_lines_in_order() {
    let _g = serial();
    let f = fake();
    *f.create.lock().unwrap() = json!({"id": "a1", "start_new": true, "behavior": "button"});
    let mut sink = rec();
    append_action(3, "Map to vJoy", "children", &mut sink);
    assert_eq!(
        *f.calls.lock().unwrap(),
        [
            "3:base_state()",
            "3:library_create(\"Map to vJoy\")",
            "3:library.create(\"Map to vJoy,button\")",
            "3:action.start_new(\"\")",
            "3:data.insert_action(\"a1,children\")",
            "3:binding.sync_data(\"\")",
            "3:later(\"inputItemChanged\",7)",
        ]
    );
}

#[test]
fn a_failed_create_logs_python_s_error_and_changes_nothing() {
    let _g = serial();
    let f = fake();
    *f.create.lock().unwrap() = Value::Null;
    let mut sink = rec();
    append_action(3, "Nope", "children", &mut sink);
    let calls = f.calls.lock().unwrap();
    assert_eq!(calls.len(), 3, "{calls:?}");
    assert!(sink.seen.is_empty());
}

#[test]
fn drop_asks_can_move_only_for_another_target() {
    let _g = serial();
    let f = fake();
    let mut sink = rec();
    drop_action(3, 2, 2, "append", &mut sink);
    assert_eq!(
        *f.calls.lock().unwrap(),
        ["3:base_state()", "3:binding.sync_data(\"\")"]
    );
    f.calls.lock().unwrap().clear();
    *f.can_move.lock().unwrap() = true;
    drop_action(3, 2, 0, "children", &mut sink);
    assert_eq!(
        *f.calls.lock().unwrap(),
        [
            "3:base_state()",
            "3:can_move(2,0,\"children\")",
            "3:binding.can_move_action(\"2,0,children\")",
            "3:binding.move_action(\"2,0,children\")",
            "3:program(\"reloadCurrentInputItem\")",
            "3:later(\"inputItemChanged\",7)",
        ]
    );
}

#[test]
fn compatible_actions_and_shared_with_use_the_rules() {
    let _g = serial();
    let _f = fake();
    assert_eq!(compatible_actions(3), ["Map to vJoy", "Chain"]);
    assert_eq!(
        shared_with(3),
        "Shared with Unknown device Button 1 (Default), Stick X Axis (Fly). OK changes it \
         for every input that uses it."
    );
}

#[test]
fn a_raising_backend_reads_as_nothing() {
    let _g = serial();
    let _f = fake();
    assert_eq!(call(3, "x", "boom", Vec::new()), Value::Null);
    assert_eq!(
        try_call(3, "boom", Vec::new()),
        Err(PyError {
            class: "KeyError".into(),
            text: "'x'".into()
        })
    );
}

#[test]
fn edit_noted_is_not_replayed_and_errors_come_after_the_effects() {
    let _g = serial();
    let f = fake();
    let mut sink = rec();
    let outcome: Outcome<()> = Outcome {
        effects: vec![
            Effect::EditNoted,
            Effect::NoteEdit,
            Effect::Signal("changed"),
            Effect::ItemSignal("point.changed", 2),
        ],
        result: Err(SlotError::index()),
    };
    assert_eq!(finish(3, "slot", outcome, &mut sink), None);
    assert_eq!(*f.calls.lock().unwrap(), ["3:note_edit()"]);
    assert_eq!(sink.seen, ["sig:changed", "sig:point.changed[2]"]);
}

#[test]
fn a_detached_label_edit_says_edited_then_raises_python_s_attribute_error() {
    let _g = serial();
    let f = fake();
    *f.detached.lock().unwrap() = true;
    let mut sink = rec();
    set_action_label(3, "new", &mut sink);
    // `_action_edited` is the editor's `edited`, then QML's actionChanged; the label is
    // already written when the root read raises.
    assert_eq!(sink.seen, ["sig:edited", "sig:actionChanged"]);
    assert_eq!(*f.label.lock().unwrap(), "new");
    assert_eq!(
        *f.calls.lock().unwrap(),
        ["3:base_state()", "3:set_label(\"new\")"]
    );
}

/// 27 (05 S45): a change that goes out as the program's `actionsChanged` and then a
/// signal of the model other than `actionChanged` also tells the feedback to be read again;
/// the base's own `actionChanged` is not doubled. Fails on the old replay, which sent only
/// the model's own signal, so the red icon stayed until OK.
#[test]
fn every_change_of_the_editor_rereads_the_feedback() {
    let _g = serial();
    let _f = fake();
    let mut sink = rec();
    let outcome: Outcome<()> = Outcome {
        effects: vec![Effect::ActionsChanged, Effect::Signal("curveChanged")],
        result: Ok(()),
    };
    finish(3, "slot", outcome, &mut sink);
    assert_eq!(sink.seen, ["sig:actionChanged", "sig:curveChanged"]);

    let mut sink = rec();
    let outcome: Outcome<()> = Outcome {
        effects: vec![Effect::ActionsChanged, Effect::Signal("actionChanged")],
        result: Ok(()),
    };
    finish(3, "slot", outcome, &mut sink);
    assert_eq!(sink.seen, ["sig:actionChanged"]);
}

#[test]
fn a_changed_part_re_reads_the_feedback_once_and_an_unchanged_one_not_at_all() {
    let _g = serial();
    let _f = fake();
    // A condition's row or a macro's step written: its own signal, then one actionChanged.
    let part = |changed: bool, effects: Vec<Effect>| {
        let mut sink = rec();
        let outcome: Outcome<()> = Outcome {
            effects,
            result: Ok(()),
        };
        finish_changed(3, "slot", outcome, &mut sink, changed);
        sink.seen
    };
    assert_eq!(
        part(true, vec![Effect::ItemSignal("changed", 0)]),
        ["sig:changed[0]", "sig:actionChanged"]
    );
    // The same value again: nothing written, nothing sent.
    assert_eq!(
        part(false, vec![Effect::ItemSignal("changed", 0)]),
        ["sig:changed[0]"]
    );
    assert!(part(false, Vec::new()).is_empty());
    // Effects that say it already (the base's ActionsChanged, or the signal): no second one.
    let seen = part(true, vec![Effect::ActionsChanged, Effect::Signal("x")]);
    assert_eq!(seen, ["sig:actionChanged", "sig:x"]);
    assert_eq!(
        part(true, vec![Effect::Signal("actionChanged")]),
        ["sig:actionChanged"]
    );
}
