// SPDX-License-Identifier: GPL-3.0-only

//! The base flows and the replay over the real editors' backend: a profile with bindings
//! (`actions_all.xml`), the fake port's log of notices and world lines, and the profile's
//! data after each flow.

use std::sync::{Arc, Mutex, MutexGuard};

use serde_json::{json, Value};

use gremlin_core::profile_model::library_ops::ItemRef;
use gremlin_core::profile_model::InputKey;

use super::*;
use crate::action_editor_backend::tests::FakeWorld;
use crate::action_editor_backend::{self as editors, fields};
use crate::action_editors::curve::{default_curve, Kind};
use crate::profile_qml::bindings::BindingAt;
use crate::profile_qml::fake::{self, FakePort};
use crate::profile_qml::with_open;

/// The backend is process-wide: tests that install one run one at a time.
static SERIAL: Mutex<()> = Mutex::new(());

fn serial() -> MutexGuard<'static, ()> {
    SERIAL.lock().unwrap_or_else(|e| e.into_inner())
}

/// The input's enumeration index the editors are opened with.
const INDEX: i64 = 7;

/// The installed backend over `actions_all.xml`, its port, and the first binding.
struct Open {
    port: Arc<FakePort>,
    backend: Arc<RustEditorBackend>,
    at: BindingAt,
}

impl Open {
    /// The editor of node `node` of the binding.
    fn editor(&self, node: usize) -> Handle {
        self.backend
            .open_editor(&self.at, node, INDEX)
            .expect("the editor")
    }

    /// The action of the editor `handle`.
    fn action(&self, handle: Handle) -> String {
        self.backend.record(handle).expect("the record").action
    }

    fn label(&self, handle: Handle) -> String {
        let id = self.action(handle);
        with_open(&*self.port, |m| m.action(&id).map(fields::label))
            .flatten()
            .unwrap_or_default()
    }

    fn nodes(&self) -> Vec<String> {
        self.backend
            .tree(&self.at)
            .tree()
            .nodes()
            .iter()
            .map(|n| n.action.clone())
            .collect()
    }

    fn edits(&self) -> u64 {
        with_open(&*self.port, |m| m.edit_count()).unwrap_or_default()
    }
}

fn open() -> Open {
    let mut model = fake::load("actions_all.xml");
    model.set_rules(Some(Arc::new(gremlin_actions::validity::rules())));
    let (key, root) = model
        .inputs()
        .find_map(|i| {
            i.bindings
                .first()
                .map(|b| (InputKey::of(i), b.root_action.clone()))
        })
        .expect("a binding");
    let port = Arc::new(FakePort::new(Some(model)));
    // Every input type offers the same actions, in this order.
    let actions = json!([
        ["Macro", "macro"],
        ["Root", "root"],
        ["Chain", "chain"],
        ["Map to vJoy", "map-to-vjoy"]
    ]);
    let world = Arc::new(FakeWorld {
        port: Arc::clone(&port),
        facts: json!({
            "priorities": [["Map to vJoy", true], ["Macro", false]],
            "actions": {"axis": actions, "button": actions, "hat": actions, "key": actions},
        }),
        trace_on: Mutex::new(false),
    });
    let backend = Arc::new(RustEditorBackend::new(port.clone(), world));
    editors::install(Arc::clone(&backend));
    Open {
        port,
        backend,
        at: BindingAt {
            item: ItemRef::Input(key),
            root,
        },
    }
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
    let o = open();
    let root = o.editor(0);
    o.port.take();
    let mut sink = rec();
    set_action_label(root, "new", &mut sink);
    assert_eq!(sink.seen, ["sig:actionChanged"]);
    assert_eq!(o.label(root), "new");
    assert_eq!(
        o.port.take(),
        [
            "notice:actionsChanged".to_owned(),
            format!("later:inputItemChanged[{INDEX}]")
        ]
    );
    // The same label again: nothing written, nothing sent.
    let mut sink = rec();
    set_action_label(root, "new", &mut sink);
    assert!(sink.seen.is_empty());
    assert!(o.port.take().is_empty());
}

#[test]
fn a_call_made_during_the_replay_sees_the_written_state() {
    let _g = serial();
    let o = open();
    assert!(o.nodes().len() > 1, "the binding has a child action");
    let child = o.editor(1);
    o.backend
        .set_activation(child, "Both")
        .expect("the activation");
    // A QML handler on actionChanged switches release off: it must see press already off.
    let mut sink = Rec {
        seen: Vec::new(),
        on_signal: Some(Box::new(|seen: &mut Vec<String>| {
            if seen.len() == 1 {
                let mut inner = rec();
                set_activation(child, false, false, &mut inner);
                seen.extend(inner.seen.into_iter().map(|s| format!("inner {s}")));
            }
        })),
    };
    set_activation(child, true, false, &mut sink);
    let state = o.backend.base_state(child).unwrap().unwrap();
    assert_eq!(state.activation, "Deactivated");
    assert_eq!(sink.seen, ["sig:actionChanged", "inner sig:actionChanged"]);
}

#[test]
fn append_asks_the_library_first_then_adds_the_action_to_the_tree() {
    let _g = serial();
    let o = open();
    let root = o.editor(0);
    let before = o.nodes().len();
    let mut sink = rec();
    // The fake world has no vJoy output, so a Map to vJoy can't be made here.
    append_action(root, "Description", "children", &mut sink);
    assert_eq!(
        o.nodes().len(),
        before + 1,
        "the new action is in the binding's tree"
    );
}

#[test]
fn a_failed_create_logs_the_error_and_changes_nothing() {
    let _g = serial();
    let o = open();
    let root = o.editor(0);
    let (before, edits) = (o.nodes(), o.edits());
    let mut sink = rec();
    append_action(root, "Nope", "children", &mut sink);
    assert!(sink.seen.is_empty());
    assert_eq!(o.nodes(), before);
    assert_eq!(o.edits(), edits);
}

#[test]
fn a_drop_on_its_own_place_moves_nothing() {
    let _g = serial();
    let o = open();
    let root = o.editor(0);
    let before = o.nodes();
    let mut sink = rec();
    drop_action(root, 1, 1, "append", &mut sink);
    assert_eq!(o.nodes(), before);
}

#[test]
fn compatible_actions_use_the_rules() {
    let _g = serial();
    let o = open();
    let root = o.editor(0);
    assert_eq!(compatible_actions(root), ["Map to vJoy", "Chain"]);
}

#[test]
fn a_failed_read_reads_as_nothing() {
    let _g = serial();
    let _o = open();
    // No editor has this handle: the read fails (logged) and answers null.
    assert_eq!(base_get(999_999, BaseProp::Id), Value::Null);
    assert!(base_state(999_999, "actionLabel").is_none());
}

#[test]
fn edit_noted_is_not_replayed_and_errors_come_after_the_effects() {
    let _g = serial();
    let o = open();
    let root = o.editor(0);
    let edits = o.edits();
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
    assert_eq!(finish(root, "slot", outcome, &mut sink), None);
    // Only the NoteEdit counted an edit.
    assert_eq!(o.edits(), edits + 1);
    assert_eq!(sink.seen, ["sig:changed", "sig:point.changed[2]"]);
}

#[test]
fn a_detached_label_edit_says_edited_then_raises_python_s_attribute_error() {
    let _g = serial();
    let o = open();
    let curve = default_curve(Kind::PiecewiseLinear).expect("a curve");
    let handle = o
        .backend
        .open_detached("d1".to_owned(), curve, [-1.0, 0.0, 0.0, 1.0]);
    let mut sink = rec();
    set_action_label(handle, "new", &mut sink);
    // `_action_edited` is the editor's `edited`, then QML's actionChanged; the label is
    // already written when the root read raises.
    assert_eq!(sink.seen, ["sig:edited", "sig:actionChanged"]);
    let state = o.backend.base_state(handle).unwrap().unwrap();
    assert_eq!(state.label, "new");
    assert!(state.detached);
}

/// 27 (05 S45): a change that goes out as the program's `actionsChanged` and then a
/// signal of the model other than `actionChanged` also tells the feedback to be read again;
/// the base's own `actionChanged` is not doubled. Fails on the old replay, which sent only
/// the model's own signal, so the red icon stayed until OK.
#[test]
fn every_change_of_the_editor_rereads_the_feedback() {
    let _g = serial();
    let o = open();
    let root = o.editor(0);
    let mut sink = rec();
    let outcome: Outcome<()> = Outcome {
        effects: vec![Effect::ActionsChanged, Effect::Signal("curveChanged")],
        result: Ok(()),
    };
    finish(root, "slot", outcome, &mut sink);
    assert_eq!(sink.seen, ["sig:actionChanged", "sig:curveChanged"]);

    let mut sink = rec();
    let outcome: Outcome<()> = Outcome {
        effects: vec![Effect::ActionsChanged, Effect::Signal("actionChanged")],
        result: Ok(()),
    };
    finish(root, "slot", outcome, &mut sink);
    assert_eq!(sink.seen, ["sig:actionChanged"]);
}

#[test]
fn a_changed_part_re_reads_the_feedback_once_and_an_unchanged_one_not_at_all() {
    let _g = serial();
    let o = open();
    let root = o.editor(0);
    // A condition's row or a macro's step written: its own signal, then one actionChanged.
    let part = |changed: bool, effects: Vec<Effect>| {
        let mut sink = rec();
        let outcome: Outcome<()> = Outcome {
            effects,
            result: Ok(()),
        };
        finish_changed(root, "slot", outcome, &mut sink, changed);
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
