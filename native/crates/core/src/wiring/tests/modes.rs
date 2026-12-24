// SPDX-License-Identifier: GPL-3.0-only

//! Mode inheritance and which binding runs after a mode switch.

use std::collections::HashSet;

use super::{
    action, button, factory, modes_of, profile, recorder, root, seen, two_mode_profile, wiring,
    MODES, SEEN,
};
use crate::error::Result;
use crate::event::{Event, InputValue, Value};
use crate::mode_notice::{self, ModeCause};
use crate::profile_xml::Element;
use crate::sync::lock;
use crate::wiring::{
    property_text, Action, ActionContext, BuildContext, Mode, ModeSequence, ModeStack, Request,
    ResolutionMode, SharedModeSequence, Wiring,
};

#[test]
fn a_child_mode_inherits_what_it_leaves_empty() {
    let mut w = wiring(&two_mode_profile(), "Child");
    w.process_event(button(2, true));
    assert_eq!(seen(), ["base true Native"]);
    let mut w = wiring(&two_mode_profile(), "Grandchild");
    w.process_event(button(2, true));
    assert_eq!(seen(), ["base true Native"]);
}

#[test]
fn a_childs_own_binding_wins() {
    let mut w = wiring(&two_mode_profile(), "Child");
    w.process_event(button(1, true));
    assert_eq!(seen(), ["own true Native"]);
    // Grandchild inherits from its nearest parent, Child.
    let mut w = wiring(&two_mode_profile(), "Grandchild");
    w.process_event(button(1, true));
    assert_eq!(seen(), ["own true Native"]);
}

#[test]
fn a_top_level_mode_inherits_nothing() {
    let mut w = wiring(&two_mode_profile(), "Other");
    w.process_event(button(1, true));
    w.process_event(button(2, true));
    assert!(seen().is_empty());
}

#[test]
fn same_binding_follows_inheritance() {
    let w = wiring(&two_mode_profile(), "Default");
    let b2 = button(2, true).key();
    let b1 = button(1, true).key();
    assert!(w.is_same_binding(&b2, "Default", "Grandchild"));
    assert!(!w.is_same_binding(&b1, "Default", "Child"));
    assert!(!w.is_same_binding(&b2, "Default", "Other"));
}

#[test]
fn a_mode_switch_changes_which_binding_runs() {
    let mut w = wiring(&two_mode_profile(), "Default");
    w.apply(Request::SwitchMode("Child".into()));
    assert_eq!(w.current_mode(), "Child");
    w.process_event(button(1, true));
    assert_eq!(seen(), ["own true Native"]);
    w.apply(Request::PreviousMode);
    assert_eq!(w.current_mode(), "Default");
    w.process_event(button(1, true));
    assert_eq!(seen(), ["parent true Native"]);
    assert_eq!(
        modes_of(w.drain_mode_changes()),
        ["Default", "Child", "Default"]
    );
}

#[test]
fn an_action_request_switches_mode_after_its_binding() {
    let p = profile(
        &[
            ("button", "Default", "1", "r1", ""),
            ("button", "Child", "2", "r2", ""),
        ],
        &[
            root("r1", &["s"]),
            root("r2", &["a"]),
            action("s", "switcher", &[("mode", "Child")]),
            recorder("a", "child", "both"),
        ],
        MODES,
    );
    let mut w = wiring(&p, "Default");
    w.process_event(button(1, true));
    assert_eq!(w.current_mode(), "Child");
    w.process_event(button(2, true));
    assert_eq!(seen(), ["child true Native"]);
}

/// 04 S101: Run start is a record with no previous mode and no cause (no pill); a mode
/// request with no cause before it carries none (scripts name themselves, scripts.rs);
/// the Mode box gives its own cause; Stop's own change has none.
#[test]
fn mode_change_records_carry_previous_mode_and_cause() {
    let p = profile(
        &[("button", "Default", "1", "r1", "")],
        &[
            root("r1", &["s"]),
            action("s", "switcher", &[("mode", "Child")]),
        ],
        MODES,
    );
    let mut w = wiring(&p, "Default");
    let start = w.drain_mode_changes();
    assert_eq!(start.len(), 1);
    assert_eq!(
        (start[0].mode.as_str(), start[0].previous.as_str()),
        ("Default", "")
    );
    assert_eq!(start[0].cause, None);
    assert!(mode_notice::pill_text(&start[0], &|_, n| n.to_owned()).is_none());

    w.process_event(button(1, true));
    let script = w.drain_mode_changes();
    assert_eq!(script.len(), 1);
    assert_eq!(
        (script[0].previous.as_str(), script[0].mode.as_str()),
        ("Default", "Child")
    );
    assert_eq!(script[0].cause, None);
    assert!(!script[0].held);

    w.apply_with_cause(Request::SwitchMode("Other".into()), ModeCause::ModeList);
    let list = w.drain_mode_changes();
    assert_eq!(list[0].cause, Some(ModeCause::ModeList));
    assert_eq!(
        mode_notice::pill_text(&list[0], &|_, n| n.to_owned()).as_deref(),
        Some("Child → Other · Mode list")
    );

    w.apply(Request::TemporaryMode("Child".into()));
    let held = w.drain_mode_changes();
    assert!(held[0].held);
    assert_eq!(held[0].cause, None);
    w.stop();
    let stop = w.drain_mode_changes();
    assert_eq!(
        (stop[0].previous.as_str(), stop[0].mode.as_str()),
        ("Child", "Other")
    );
    assert!(!stop[0].held);
    assert_eq!(stop[0].cause, None);
}

/// A cause waits only for the next mode request: one that changes nothing (a mode the
/// profile doesn't have) uses it up.
#[test]
fn a_cause_is_used_by_the_next_mode_request_only() {
    let mut w = wiring(&two_mode_profile(), "Default");
    w.drain_mode_changes();
    w.apply_with_cause(Request::SwitchMode("Missing".into()), ModeCause::ModeList);
    assert!(w.drain_mode_changes().is_empty());
    w.apply(Request::SwitchMode("Child".into()));
    assert_eq!(w.drain_mode_changes()[0].cause, None);
}

/// 06 S38, 16 S13 (kept pin): the press mode's binding gets the release as Foreign, so it
/// reaches the boxes the press went through; the new mode's binding gets it as Native.
#[test]
fn a_release_after_a_mode_change_reaches_the_boxes_the_press_went_through() {
    let mut w = wiring(&two_mode_profile(), "Default");
    w.process_event(button(1, true));
    w.apply(Request::SwitchMode("Child".into()));
    w.process_event(button(1, false));
    assert_eq!(
        seen(),
        [
            "parent true Native",
            "parent false Foreign",
            "own false Native"
        ]
    );
    // Spent: the next release goes only to the current mode.
    w.process_event(button(1, false));
    assert_eq!(seen(), ["own false Native"]);
}

/// 06 S38, 16 S12: a box both modes' bindings lead to is one box, and the release after a mode
/// change reaches it once for each connection that brings it (the press mode's as Foreign,
/// then the current mode's). Fails on the old code: no connections.
#[test]
fn a_release_reaches_a_box_both_modes_lead_to_once_for_each_connection() {
    let p = profile(
        &[
            ("button", "Default", "1", "r1", ""),
            ("button", "Child", "1", "r2", ""),
        ],
        &[
            root("r1", &["a1", "x"]),
            root("r2", &["x"]),
            recorder("a1", "parent", "both"),
            recorder("x", "shared", "both"),
        ],
        MODES,
    );
    let mut w = wiring(&p, "Default");
    w.process_event(button(1, true));
    w.apply(Request::SwitchMode("Child".into()));
    w.process_event(button(1, false));
    assert_eq!(
        seen(),
        [
            "parent true Native",
            "shared true Native",
            "parent false Foreign",
            "shared false Foreign",
            "shared false Native"
        ]
    );
}

#[test]
fn mode_stack_loops_resolve_to_the_oldest_or_newest() {
    let known: HashSet<String> = ["A", "B", "C"].iter().map(|s| s.to_string()).collect();
    let mut s = ModeStack::new(known.clone());
    s.start_run("A");
    assert!(s.switch_to(Mode::new("B", Some("A"))));
    assert!(s.switch_to(Mode::new("C", Some("B"))));
    // B again with the same previous: Oldest cuts back to before it.
    s.switch_to(Mode::new("B", Some("A")));
    let names: Vec<&str> = s.stack().iter().map(|m| m.name.as_str()).collect();
    assert_eq!(names, ["A", "B"]);

    let mut s = ModeStack::new(known.clone());
    s.resolution = ResolutionMode::Newest;
    s.start_run("A");
    s.switch_to(Mode::new("B", Some("A")));
    s.switch_to(Mode::new("C", Some("B")));
    s.switch_to(Mode::new("B", Some("A")));
    let names: Vec<&str> = s.stack().iter().map(|m| m.name.as_str()).collect();
    assert_eq!(names, ["C", "B"]);

    assert!(!s.switch_to(Mode::new("Nowhere", None)));
    assert_eq!(s.current(), "B");
}

#[test]
fn mode_stack_previous_unwind_cycle_and_end_run() {
    let known: HashSet<String> = ["A", "B", "C"].iter().map(|s| s.to_string()).collect();
    let mut s = ModeStack::new(known);
    s.start_run("A");
    assert!(!s.previous());
    assert!(!s.unwind());
    let cycle: Vec<String> = ["A", "Gone", "C"].iter().map(|s| s.to_string()).collect();
    assert!(s.cycle(&cycle));
    assert_eq!(s.current(), "C"); // "Gone" is stepped over
    assert!(s.cycle(&cycle));
    assert_eq!(s.current(), "A");
    assert!(s.temporary(Mode::new("B", Some("A"))));
    assert!(s.unwind());
    assert_eq!(s.current(), "A");
    s.temporary(Mode::new("B", Some("A")));
    assert!(s.end_run());
    assert_eq!(s.current(), "A");
    assert_eq!(s.stack().len(), 1);
}

#[test]
fn release_temporary_unwinds_only_its_own_temporary_mode() {
    let known: HashSet<String> = ["A", "B", "C"].iter().map(|s| s.to_string()).collect();
    let mut s = ModeStack::new(known);
    s.start_run("A");
    s.switch_to(Mode::new("B", Some("A")));
    // B is current but not temporary.
    assert!(!s.release_temporary("B"));
    s.temporary(Mode::new("C", Some("B")));
    assert!(!s.release_temporary("B"));
    assert_eq!(s.current(), "C");
    assert!(s.release_temporary("C"));
    assert_eq!(s.current(), "B");
}

/// On a press, watches mode changes under its label and records each; done on "Other".
/// A release stops the watch.
pub(super) struct Watcher {
    pub(super) label: String,
}

impl Action for Watcher {
    fn process(&mut self, event: &Event, value: &mut Value, ctx: &mut ActionContext<'_>) -> bool {
        let key = (self.label.clone(), event.key());
        if value.current != InputValue::Button(true) {
            ctx.unwatch_mode_change(&key);
            return false;
        }
        let label = self.label.clone();
        let input = event.key();
        let started_in = event.mode.clone();
        ctx.watch_mode_change(key, move |change| {
            let same = change.is_same_binding(&input, &started_in, change.new_mode);
            let line = format!("{label} {}>{} {same}", change.old_mode, change.new_mode);
            SEEN.with(|s| s.borrow_mut().push(line));
            change.new_mode == "Other"
        });
        true
    }
}

pub(super) fn build_watcher(e: &Element, _: &BuildContext<'_>) -> Result<Option<Box<dyn Action>>> {
    Ok(Some(Box::new(Watcher {
        label: property_text(e, "label").unwrap_or_default(),
    })))
}

pub(super) fn watcher_wiring() -> Wiring {
    let p = profile(
        &[("button", "Default", "1", "r1", "")],
        &[
            root("r1", &["a"]),
            action("a", "watcher", &[("label", "w")]),
        ],
        MODES,
    );
    let mut f = factory();
    f.register("watcher", build_watcher);
    let mut w = Wiring::build(&p, &f).unwrap();
    w.start("Default");
    w
}

/// 06 S88, `ModeChangeActions`: a watch sees each change, with the binding test, until
/// it is done; a repeated press replaces it rather than adding one.
#[test]
fn mode_watches_run_at_each_change_until_done() {
    let mut w = watcher_wiring();
    w.process_event(button(1, true));
    w.process_event(button(1, true));
    w.apply(Request::SwitchMode("Child".into()));
    w.apply(Request::SwitchMode("Other".into()));
    w.apply(Request::SwitchMode("Default".into()));
    assert_eq!(seen(), ["w Default>Child true", "w Child>Other false"]);
}

#[test]
fn a_mode_watch_can_be_dropped() {
    let mut w = watcher_wiring();
    w.process_event(button(1, true));
    w.process_event(button(1, false));
    w.apply(Request::SwitchMode("Child".into()));
    assert!(seen().is_empty());
}

/// `ModeChangeActions().reset()` at Stop and start: Stop's own mode change calls none.
#[test]
fn stop_and_start_forget_the_mode_watches() {
    let mut w = watcher_wiring();
    w.process_event(button(1, true));
    w.apply(Request::TemporaryMode("Child".into()));
    assert_eq!(seen(), ["w Default>Child true"]);
    w.stop();
    assert!(modes_of(w.drain_mode_changes()).contains(&"Default".to_owned()));
    w.start("Default");
    w.apply(Request::SwitchMode("Child".into()));
    assert!(seen().is_empty());
}

/// `ModeSequence.next`: from the current mode (the first when it is not in the list),
/// else from its own position; deleted modes are stepped over.
#[test]
fn mode_sequence_steps_as_python() {
    let names = |v: &[&str]| v.iter().map(|s| (*s).to_owned()).collect::<Vec<_>>();
    let known: HashSet<String> = names(&["A", "C"]).into_iter().collect();
    let mut seq = ModeSequence::new(names(&["A", "B", "C"]));
    assert_eq!(seq.position(), None);
    assert_eq!(seq.next(None, &HashSet::new()).as_deref(), Some("A"));
    assert_eq!(seq.next(None, &HashSet::new()).as_deref(), Some("B"));
    assert_eq!(seq.next(Some("A"), &known).as_deref(), Some("C"));
    assert_eq!(seq.position(), Some(2));
    assert_eq!(seq.next(Some("X"), &known).as_deref(), Some("A"));
    assert_eq!(seq.next(None, &known).as_deref(), Some("C"));
    assert_eq!(ModeSequence::new(Vec::new()).next(Some("A"), &known), None);
}

/// The old mode manager's cycle call, through a [`Request::Cycle`]: the action's sequence
/// keeps its position; a cycle left with only the current mode stays put.
#[test]
fn a_cycle_request_steps_the_actions_own_sequence() {
    let mut w = wiring(&two_mode_profile(), "Default");
    let seq = SharedModeSequence::new(vec!["Child".into(), "Other".into()]);
    w.apply(Request::Cycle(seq.clone()));
    assert_eq!(w.current_mode(), "Child");
    assert_eq!(lock(&seq.0).position(), Some(0));
    w.apply(Request::Cycle(seq.clone()));
    assert_eq!(w.current_mode(), "Other");
    assert_eq!(lock(&seq.0).position(), Some(1));
    let one = SharedModeSequence::new(vec!["Other".into()]);
    w.drain_mode_changes();
    w.apply(Request::Cycle(one.clone()));
    assert!(w.drain_mode_changes().is_empty());
    assert_eq!(Request::Cycle(one.clone()), Request::Cycle(one));
    assert_ne!(
        Request::Cycle(seq.clone()),
        Request::Cycle(SharedModeSequence::default())
    );
}
