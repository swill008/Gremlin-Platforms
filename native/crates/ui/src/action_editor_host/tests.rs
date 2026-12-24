// SPDX-License-Identifier: GPL-3.0-only

//! The base flows and the replay over the real editors' backend: a profile with bindings
//! (`actions_all.xml`), the fake port's log of notices and world lines, and the profile's
//! data after each flow.

use std::sync::{Arc, Mutex, MutexGuard};

use serde_json::{json, Value};

use gremlin_core::profile_model::{LoadContext, ProfileModel};

use super::*;
use crate::action_editor_backend::tests::FakeWorld;
use crate::action_editor_backend::{self as editors, fields};
use crate::action_editors::curve::{default_curve, Kind};
use crate::profile_qml::fake::FakePort;
use crate::profile_qml::with_open;

/// The backend is process-wide: tests that install one run one at a time.
static SERIAL: Mutex<()> = Mutex::new(());

fn serial() -> MutexGuard<'static, ()> {
    SERIAL.lock().unwrap_or_else(|e| e.into_inner())
}

const FIRST: &str = "b0000000-0000-4000-8000-000000000001";
const SECOND: &str = "b0000000-0000-4000-8000-000000000002";

/// A version 17 profile: Button 1's start reaches a Description box, which reaches a second.
fn profile_text() -> String {
    let prop = |kind: &str, name: &str, value: &str| {
        format!("<property type=\"{kind}\"><name>{name}</name><value>{value}</value></property>")
    };
    let description = |id: &str, text: &str, rest: &str| {
        format!(
            "<action id=\"{id}\" type=\"description\">{}{}{}{rest}</action>",
            prop("string", "description", text),
            prop("string", "action-label", ""),
            prop("activation-mode", "activation-mode", "both"),
        )
    };
    format!(
        "<profile version=\"17\"><inputs><input><device-id>11111111-1111-4111-8111-111111111111</device-id>\
         <input-type>button</input-type><mode>Default</mode><input-id>1</input-id>\
         <binding id=\"a0000000-0000-4000-8000-000000000001\"><behavior>button</behavior>\
         <connect id=\"d0000000-0000-4000-8000-000000000001\" to=\"{FIRST}\"/></binding></input></inputs>\
         <settings><startup-mode>Default</startup-mode><macro-default-delay>0.05</macro-default-delay>\
         <macro-delay-source>options</macro-delay-source></settings><library>{}{}</library>\
         <modes><mode>Default</mode></modes></profile>",
        description(
            FIRST,
            "one",
            &format!("<connect id=\"d0000000-0000-4000-8000-000000000002\" to=\"{SECOND}\"/>")
        ),
        description(SECOND, "two", ""),
    )
}

/// The installed backend over the profile, and its port.
struct Open {
    port: Arc<FakePort>,
    backend: Arc<RustEditorBackend>,
}

/// The backend slot is process-wide, and the Binding Flow Editor's Library offers its kinds
/// through it (`flow_editor_window::edits::offered`): a test's backend is taken away when its
/// `Open` goes, so a later test in the same process starts with none installed. This world's
/// person's order hides Macro.
impl Drop for Open {
    fn drop(&mut self) {
        editors::uninstall();
    }
}

impl Open {
    /// The editor of a box: a draft of its settings and the editor over it.
    fn editor(&self, box_id: &str) -> Handle {
        let draft = with_open(&*self.port, |m| m.open_box_draft(box_id).expect("a draft"))
            .expect("the profile");
        self.backend.open_box_editor(draft).expect("the editor")
    }

    /// The label the editor's draft holds.
    fn label(&self, handle: Handle) -> String {
        let draft = self
            .backend
            .record(handle)
            .and_then(|r| r.draft())
            .expect("a draft");
        with_open(&*self.port, |m| m.draft_settings(draft).map(fields::label))
            .flatten()
            .unwrap_or_default()
    }

    /// The label the box itself holds.
    fn box_label(&self, box_id: &str) -> String {
        with_open(&*self.port, |m| m.action(box_id).map(fields::label))
            .flatten()
            .unwrap_or_default()
    }

    fn edits(&self) -> u64 {
        with_open(&*self.port, |m| m.edit_count()).unwrap_or_default()
    }
}

fn open() -> Open {
    crate::binding_pages::testkit::ensure_registry();
    let model = ProfileModel::load(&profile_text(), None, &LoadContext::default()).unwrap();
    let port = Arc::new(FakePort::new(Some(model)));
    let world = Arc::new(FakeWorld {
        port: Arc::clone(&port),
        facts: json!({"priorities": [["Map to vJoy", true], ["Macro", false]]}),
        trace_on: Mutex::new(false),
    });
    let backend = Arc::new(RustEditorBackend::new(port.clone(), world));
    editors::install(Arc::clone(&backend));
    Open { port, backend }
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

/// 16 S127: a label is written into the draft before the signals, and the box keeps its own
/// until OK. Fails today: the label was written into the box itself and, on a root, asked for a
/// later `inputItemChanged`.
#[test]
fn a_label_is_written_to_the_draft_before_the_signals_and_the_box_waits_for_ok() {
    let _g = serial();
    let o = open();
    let first = o.editor(FIRST);
    o.port.take();
    let mut sink = rec();
    set_action_label(first, "new", &mut sink);
    assert_eq!(sink.seen, ["sig:actionChanged"]);
    assert_eq!(o.label(first), "new");
    assert_eq!(o.box_label(FIRST), "", "the box is the same until OK");
    assert_eq!(o.port.take(), ["notice:actionsChanged".to_owned()]);
    // The same label again: nothing written, nothing sent.
    let mut sink = rec();
    set_action_label(first, "new", &mut sink);
    assert!(sink.seen.is_empty());
    assert!(o.port.take().is_empty());
}

#[test]
fn a_call_made_during_the_replay_sees_the_written_state() {
    let _g = serial();
    let o = open();
    let child = o.editor(SECOND);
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

/// A backend line the sink doesn't know (a Macro editor's `list.rowsInserted` at a base editor,
/// whose rules have no line left since the child lists went, 16 S129) is logged, and changes
/// nothing.
#[test]
fn a_backend_line_the_sink_does_not_know_changes_nothing() {
    let _g = serial();
    let o = open();
    let first = o.editor(FIRST);
    let edits = o.edits();
    let mut sink = rec();
    replay(
        first,
        vec![Effect::Backend("list.rowsInserted", "0".to_owned())],
        &mut sink,
    );
    assert!(sink.seen.is_empty());
    assert_eq!(o.edits(), edits);
}

/// 05 S6 / 16 S6: the editor reads its box's input type from what reaches it.
#[test]
fn an_editors_input_type_is_what_reaches_its_box() {
    let _g = serial();
    let o = open();
    let first = o.editor(FIRST);
    assert_eq!(base_get(first, BaseProp::InputType), json!(3));
    assert_eq!(base_get(first, BaseProp::ActionBehavior), json!("button"));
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
fn errors_come_after_the_effects() {
    let _g = serial();
    let o = open();
    let root = o.editor(FIRST);
    let edits = o.edits();
    let mut sink = rec();
    let outcome: Outcome<()> = Outcome {
        effects: vec![
            Effect::Signal("changed"),
            Effect::ItemSignal("point.changed", 2),
        ],
        result: Err(SlotError::index()),
    };
    assert_eq!(finish(root, "slot", outcome, &mut sink), None);
    // Nothing counts as an edit until OK (16 S83).
    assert_eq!(o.edits(), edits);
    assert_eq!(sink.seen, ["sig:changed", "sig:point.changed[2]"]);
}

/// A detached editor (the Sensitivity window's Response Curve) sets its label and says `edited`
/// once, and raises nothing: the old Python stand-in's "no attribute root_action" error after the
/// signal has no job in version 17 (a detached box draft has no root). Fails on the old code,
/// which logged "actionLabel raised: ... root_action" after the label was written.
#[test]
fn a_detached_label_edit_says_edited_once_and_raises_nothing() {
    let _g = serial();
    crate::test_log::capture_logs();
    let raised = || {
        crate::test_log::lines()
            .iter()
            .filter(|l| l.contains("actionLabel raised"))
            .count()
    };
    let o = open();
    let curve = default_curve(Kind::PiecewiseLinear).expect("a curve");
    let handle = o
        .backend
        .open_detached("d1".to_owned(), curve, [-1.0, 0.0, 0.0, 1.0]);
    let before = raised();
    let mut sink = rec();
    set_action_label(handle, "new", &mut sink);
    // action edited is the editor's `edited` (once), then QML's actionChanged.
    assert_eq!(sink.seen, ["sig:edited", "sig:actionChanged"]);
    assert_eq!(raised(), before, "the label set raises nothing");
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
    let root = o.editor(FIRST);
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
    let root = o.editor(FIRST);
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

/// Checkpoint C (D9): a test's backend is gone when the test ends. Fails on the old fixture,
/// which left this world's backend installed for the rest of the run.
#[test]
fn a_test_s_backend_is_taken_away_when_the_test_ends() {
    let _g = serial();
    drop(open());
    assert!(editors::installed().is_none());
}

/// Checkpoint C (D9): this module's tests, then the Binding Flow Editor's Find (16 S153), in one
/// process in the full run's order, in a child copy of the test program. Fails on the old
/// fixture: the leftover backend's person's order hid Macro, so "sequence" found no row.
#[test]
fn the_flow_editor_s_find_still_finds_macro_after_these_tests_in_one_process() {
    let exe = std::env::current_exe().expect("the test program");
    let out = std::process::Command::new(exe)
        .args([
            "--exact",
            "action_editor_host::tests::a_failed_read_reads_as_nothing",
            "flow_editor_window::tests::find_matches_the_name_or_the_one_line_what_it_does",
            "--test-threads=1",
        ])
        .output()
        .expect("the child test program");
    let text = format!(
        "{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(out.status.success() && text.contains("2 passed"), "{text}");
}
