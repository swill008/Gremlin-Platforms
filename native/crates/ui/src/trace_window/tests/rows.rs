// SPDX-License-Identifier: GPL-3.0-only

//! The feature tour's Trace tab rules (2026-12-23, D-TOUR-2026-12-23): rows found by their own
//! key and name (01 S146 (1), 13 S124), the tab redrawn on every change (S146 (2)), devices not
//! plugged in (S146 (3)), notes in tool tips (S146 (4)), the one device count (S149 (2),
//! S185 (3)), Points as a count (S149 (1)), the file text (S149), the folded State block and
//! the snapshot's "Selected on the Trace tab" line (S185 (1), (2)).

use std::collections::HashSet;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use gremlin_core::clock::SystemClock;
use gremlin_core::trace::{PlainRow, Tracer};

use super::super::*;
use super::Fake;

fn stick(uid: &str, name: &str) -> Device {
    Device {
        uid: uid.into(),
        name: name.into(),
        axes: vec![(1, "X Axis".into()), (2, "Y Axis".into())],
        buttons: 2,
        hats: 0,
        connected: true,
        last_seen: None,
    }
}

fn unplugged(uid: &str, name: &str, seen: Option<&str>) -> Device {
    Device {
        uid: uid.into(),
        name: name.into(),
        axes: Vec::new(),
        buttons: 0,
        hats: 0,
        connected: false,
        last_seen: seen.map(str::to_string),
    }
}

/// A view over three plugged-in sticks, like the user's (two share most of their name).
pub(super) fn three_sticks() -> (Arc<Fake>, TraceView) {
    let fake = Arc::new(Fake::new());
    fake.state.lock().unwrap().devices = vec![
        stick("dev-l", "VKBsim Gladiator EVO OT L"),
        stick("dev-r", "VKBsim Gladiator EVO R"),
        stick("dev-n", "VKBSim NXT SEM THQ FSM.GA"),
    ];
    let view = TraceView::new(fake.clone());
    (fake, view)
}

fn row<'a>(view: &'a TraceView, key: &str) -> &'a TreeRow {
    view.tree()
        .row(key)
        .unwrap_or_else(|| panic!("no row {key}"))
}

#[test]
fn every_row_has_its_own_key_and_name() {
    // TRACE-OOS-SAME-NAME: every Out-of-step row was called "Out-of-step check (stick vs vJoy,
    // every 1 s)", so the lookup by name found the first stick's.
    let (_, mut view) = three_sticks();
    view.toggle_open("dev-r");
    let rows = view.tree_rows();
    let keys: HashSet<&str> = rows.iter().map(|r| r.0.as_str()).collect();
    let names: HashSet<String> = rows.iter().map(|r| r.1.to_lowercase()).collect();
    assert_eq!(keys.len(), rows.len(), "{rows:?}");
    assert_eq!(names.len(), rows.len(), "{rows:?}");
    assert_eq!(
        row(&view, "oos:dev-r").name,
        "VKBsim Gladiator EVO R / Out-of-step check"
    );
    assert_eq!(row(&view, "oos:dev-r").text, "Out-of-step check");
    assert_eq!(
        row(&view, "control:dev-r:axis:2").name,
        "VKBsim Gladiator EVO R / Y Axis"
    );
    assert_eq!(
        row(&view, "qt-categories/memory").name,
        "Qt categories / Memory"
    );
    assert_eq!(row(&view, "memory").name, "Memory");
    // A heading or a separator is not a row an action can name.
    assert!(rows
        .iter()
        .all(|(key, name)| !key.is_empty() && !name.is_empty()));
}

#[test]
fn a_click_on_a_sticks_out_of_step_check_changes_that_stick_only() {
    // The user's T7: a click on EVO R's checkbox changed nothing, one on NXT's changed OT L's.
    let (fake, mut view) = three_sticks();
    view.tick_row("oos:dev-n", true);
    let oos: Vec<String> = fake.state.lock().unwrap().oos.iter().cloned().collect();
    assert_eq!(oos, ["dev-n"]);
    assert_eq!(row(&view, "oos:dev-n").check, 2);
    assert_eq!(row(&view, "oos:dev-l").check, 0);
    view.tick_row("oos:dev-r", true);
    view.tick_row("oos:dev-n", false);
    let oos: Vec<String> = fake.state.lock().unwrap().oos.iter().cloned().collect();
    assert_eq!(oos, ["dev-r"]);
}

#[test]
fn every_kind_of_row_is_selected_through_its_own_setter() {
    let (fake, mut view) = three_sticks();
    view.toggle_open("dev-l");
    for key in [
        "device:dev-r",
        "control:dev-l:button:2",
        "hidhide",
        "screen-saver-mode",
        "window",
        "timing",
        "osc/inputs",
        "memory/process",
        "qt-categories/speed",
        "user-actions",
    ] {
        view.tick_row(key, true);
        assert_eq!(row(&view, key).check, 2, "{key}");
    }
    let st = fake.state.lock().unwrap();
    assert!(st.ticks["dev-r"].all);
    assert!(st.ticks["dev-l"].button.contains(&2));
    assert!(st.hidhide && st.ss && st.window && st.timing);
    assert!(st.osc.contains("inputs") && st.memory.contains("process"));
    assert!(st.qt_categories.contains("speed") && st.rows.contains("user-actions"));
    drop(st);
    // An unknown key changes nothing.
    view.take_events();
    view.tick_row("nothing", true);
    assert!(view.take_events().is_empty());
}

#[test]
fn a_device_row_opens_by_its_key_and_other_rows_do_not() {
    let (_, mut view) = three_sticks();
    view.toggle_row("device:dev-n");
    assert!(row(&view, "device:dev-n").expanded);
    assert!(view.tree().row("control:dev-n:axis:1").is_some());
    view.toggle_row("hidhide");
    view.toggle_row("device:dev-n");
    assert!(!row(&view, "device:dev-n").expanded);
}

#[test]
fn a_change_made_elsewhere_shows_at_once() {
    // TRACE-HOOK-SILENT: a change through `trace.set` reached the tab only after reopening.
    let (fake, mut view) = three_sticks();
    view.take_events();
    fake.set_oos("dev-r", true);
    fake.set_hidhide(true);
    view.switched();
    assert_eq!(row(&view, "oos:dev-r").check, 2);
    assert_eq!(row(&view, "hidhide").check, 2);
    let events = view.take_events();
    assert!(
        events.iter().any(|e| matches!(e, Event::Tree(_))),
        "{events:?}"
    );
    // Nothing changed: the list isn't told again.
    view.switched();
    let events = view.take_events();
    assert!(
        !events.iter().any(|e| matches!(e, Event::Tree(_))),
        "{events:?}"
    );
}

#[test]
fn a_device_not_plugged_in_is_listed_while_it_has_settings() {
    // T24: a fourth device with "all" and Out-of-step on, not plugged in, wasn't shown.
    let fake = Arc::new(Fake::new());
    {
        let mut st = fake.state.lock().unwrap();
        // In the port's order: plugged in, then not plugged in.
        st.devices = vec![
            stick("dev-a", "Alpha"),
            unplugged("dev-u", "Unnamed device", Some("2026-12-16 17:25")),
            unplugged("dev-gone", "Gone Stick", None),
        ];
        st.ticks.entry("dev-u".into()).or_default().all = true;
        st.oos.insert("dev-u".into());
    }
    let mut view = TraceView::new(fake.clone());
    let kinds: Vec<(&str, &str)> = view
        .tree()
        .rows()
        .iter()
        .take_while(|r| r.kind != "sep")
        .map(|r| (r.kind.as_str(), r.key.as_str()))
        .collect();
    // Plugged in first; a device with no settings left isn't listed (the port's rule).
    assert_eq!(
        kinds,
        [
            ("device", "device:dev-a"),
            ("oos", "oos:dev-a"),
            ("device", "device:dev-u"),
            ("oos", "oos:dev-u"),
        ]
    );
    let dev = row(&view, "device:dev-u");
    assert!(dev.unplugged && !dev.expandable);
    assert_eq!((dev.check, dev.count.as_str()), (2, "all"));
    assert_eq!(
        dev.tip,
        "Not plugged in. Last seen 2026-12-16 17:25. Clear its checkboxes to remove it from \
         the list."
    );
    assert!(row(&view, "oos:dev-u").unplugged);
    assert_eq!(row(&view, "oos:dev-u").check, 2);
    assert_eq!(
        view.tree().counts(),
        DeviceCounts {
            plugged: 0,
            unplugged: 1
        }
    );
    // Cleared, it leaves the list.
    view.tick_row("device:dev-u", false);
    assert!(view.tree().row("device:dev-u").is_some());
    view.tick_row("oos:dev-u", false);
    assert!(view.tree().row("device:dev-u").is_none());
    assert_eq!(view.tree().counts().unplugged, 0);
}

#[test]
fn the_status_bar_and_the_snapshot_count_devices_one_way() {
    // T12: the snapshot said "1 device(s)" while the status bar said "0 devices".
    let fake = Arc::new(Fake::new());
    {
        let mut st = fake.state.lock().unwrap();
        st.devices = vec![stick("dev-a", "Alpha"), unplugged("dev-u", "Beta", None)];
        st.ticks.entry("dev-a".into()).or_default().axis.insert(1);
        st.ticks.entry("dev-u".into()).or_default().all = true;
    }
    let view = TraceView::new(fake);
    assert_eq!(
        view.selected_text(),
        "<b>1</b> plugged in · <b>1</b> not plugged in · <b>1</b> controls selected"
    );
    let info = ProgramInfo {
        version: "2.0.7".into(),
        devices: view.tree().counts(),
        selected: vec!["HidHide".into(), "Response Times 7 of 9".into()],
        ..ProgramInfo::default()
    };
    let lines = program_snapshot(&info);
    assert_eq!(
        lines[4],
        "Selected on the Trace tab: 1 plugged in · 1 not plugged in, HidHide, Response Times 7 \
         of 9"
    );
    let none = program_snapshot(&ProgramInfo::default());
    assert_eq!(
        none[4],
        "Selected on the Trace tab: 0 plugged in · 0 not plugged in"
    );
}

#[test]
fn a_heading_shows_its_short_name_with_its_notes_in_the_tip() {
    // T10: names were cut ("Screen Saver Mode (listening, countdow...") with no tool tip.
    let (_, view) = three_sticks();
    let hidhide = row(&view, "hidhide");
    assert_eq!(
        (hidhide.text.as_str(), hidhide.tip.as_str()),
        ("HidHide", "Calls, changes, sticks not hidden")
    );
    assert_eq!(
        row(&view, "screen-saver-mode").tip,
        "Listening, countdown, holds, scans"
    );
    assert_eq!(
        row(&view, "timing").tip,
        "How fast your sticks' inputs are handled (waits, actions, end to end, stalls)"
    );
    assert_eq!(row(&view, "oos:dev-l").tip, "Stick vs vJoy, every 1 s");
    let live = row(&view, "response-times/live-log");
    assert_eq!(
        (live.text.as_str(), live.tip.as_str()),
        ("Live Log", "Read and draw")
    );
    assert_eq!(
        row(&view, "memory").tip,
        "What the program's memory does at each window, page and tray change"
    );
    assert_eq!(short_name("OSC"), ("OSC".to_string(), String::new()));
}

#[test]
fn points_shows_a_count_and_names_the_hidden_points_in_its_tip() {
    // T25: one point cleared made the button list the other 18 and grow 1,200 px.
    let (_, mut view) = three_sticks();
    assert_eq!(view.points_text(), "All");
    assert_eq!(view.hidden_points_text(), "");
    view.set_point("Raw", false);
    view.set_point("Files", false);
    assert_eq!(view.points_text(), "17 of 19");
    assert_eq!(view.hidden_points_text(), "Hidden: Raw, Files");
    for (name, _) in POINTS {
        view.set_point(name, false);
    }
    assert_eq!(view.points_text(), "0 of 19");
}

#[test]
fn the_file_text_no_longer_says_one_older_copy_is_kept() {
    let fake = Arc::new(Fake::new());
    {
        let mut st = fake.state.lock().unwrap();
        st.main = true;
        st.size = 2 * 1024 * 1024;
        st.older = Some(Some(5 * 1024 * 1024));
    }
    let mut view = TraceView::new(fake);
    view.refresh();
    assert_eq!(view.file_text(), "trace.log 2.0 MB of 5 MB");
    assert_eq!(view.file_detail(), "trace.log 2.0 MB · trace.log.1 5.0 MB");
}

fn line(time: &str, control: &str, detail: &str) -> Line {
    (
        time.into(),
        control.into(),
        "EVENT".into(),
        detail.into(),
        false,
    )
}

#[test]
fn the_state_block_folds_to_one_line_and_opens_on_a_click() {
    // T11: the block of about 25 State lines filled the view each time tracing started.
    let fake = Arc::new(Fake::new());
    {
        let mut st = fake.state.lock().unwrap();
        st.lines = vec![
            line("05:17:04.063", "", "Tracing on"),
            line("05:17:04.063", "State", "State (tracing on)"),
            line("05:17:04.063", "State", "Program: version 2.0.7"),
            line("05:17:04.063", "State", "Keep tracing on: off"),
            line("05:17:04.064", "State", "Ignore System: none"),
            line("05:17:06.657", "", "Tracing off"),
        ];
        st.version = 1;
    }
    let mut view = TraceView::new(fake);
    view.refresh();
    let shown = |view: &TraceView| -> Vec<(String, i32)> {
        view.lines()
            .rows
            .iter()
            .map(|r| (r.3.clone(), r.5))
            .collect()
    };
    assert_eq!(
        shown(&view),
        [
            ("Tracing on".to_string(), FOLD_NONE),
            ("State (4 lines) ▸".to_string(), FOLD_CLOSED),
            ("Tracing off".to_string(), FOLD_NONE),
        ]
    );
    assert_eq!(view.line_count(), 6);
    view.toggle_fold(1);
    assert_eq!(view.shown_count(), 6);
    assert_eq!(
        shown(&view)[1],
        ("State (tracing on) ▾".to_string(), FOLD_OPEN)
    );
    view.toggle_fold(0); // a plain line changes nothing
    assert_eq!(view.shown_count(), 6);
    view.toggle_fold(1);
    assert_eq!(view.shown_count(), 3);
    // Find shows the found lines where they are, unfolded.
    view.set_find("Program");
    assert_eq!(
        shown(&view),
        [("Program: version 2.0.7".to_string(), FOLD_NONE)]
    );
}

/// 01 S149 (5): Clear Log empties trace.log and leaves trace.log.1, so it is on only while
/// trace.log has content. Does not compile on the old code: there was no `can_clear`, and the
/// button followed `has_file`, which an older copy alone made true.
#[test]
fn clear_log_is_on_only_while_trace_log_has_content() {
    let fake = Arc::new(Fake::new());
    fake.state.lock().unwrap().older = Some(Some(2048));
    let mut view = TraceView::new(fake.clone());
    view.refresh();
    assert!(!view.can_clear(), "only trace.log.1 is there");
    fake.state.lock().unwrap().main = true;
    view.refresh();
    assert!(!view.can_clear(), "trace.log is empty");
    fake.state.lock().unwrap().size = 120;
    view.refresh();
    assert!(view.can_clear());
    // trace.log gone while a size is still read for it (golden switch_and_status steps 20-24):
    // nothing to clear. The size alone said there was.
    fake.state.lock().unwrap().main = false;
    view.refresh();
    assert!(!view.can_clear(), "trace.log is missing");
}

/// Review finding 4: every Tracer setter fires the change hook, and the hook reaches the
/// model's `_switched` at once on the window's thread, inside the click's own step. The step
/// keeps the rules out of the slot, so the hook finds the slot free (no second borrow of the
/// tab while the first is live), is only noted, and the list is built once per click. Does not
/// compile on the old code: there was no `TraceSlot`; the model held the rules borrowed across
/// the setter, the hook entered `switched` inside it, and a click built the list twice.
#[test]
fn a_click_builds_the_list_once_and_never_enters_the_tab_twice() {
    let (fake, view) = three_sticks();
    let shared = Arc::new(Mutex::new(TraceSlot::new(Some(view))));
    let reentered = Arc::new(AtomicBool::new(false));
    let hooks = Arc::new(AtomicBool::new(false));
    {
        let (shared, reentered, hooks) = (shared.clone(), reentered.clone(), hooks.clone());
        fake.on_change(move || {
            hooks.store(true, Ordering::SeqCst);
            // What `_switched` does: a slot still held here is the second borrow.
            match shared.try_lock() {
                Ok(mut slot) => slot.switched(),
                Err(_) => reentered.store(true, Ordering::SeqCst),
            }
        });
    }
    let before = fake.builds();
    // What the model's `step` does around `tickRow` (`trace_model.rs`; the Qt model's own
    // path is `qt_model::the_real_model_*`).
    let click: Step = Box::new(|view| view.tick_row("oos:dev-r", true));
    let mut view = shared.lock().unwrap().begin(click).expect("the rules");
    loop {
        let next = shared.lock().unwrap().next_step();
        let Some(next) = next else { break };
        next(&mut view);
    }
    shared.lock().unwrap().end(view);
    assert!(hooks.load(Ordering::SeqCst), "the setter fired the hook");
    assert!(
        !reentered.load(Ordering::SeqCst),
        "the hook found the tab borrowed"
    );
    assert_eq!(fake.builds() - before, 1, "one build per click");
    {
        let slot = shared.lock().unwrap();
        let view = slot.view().expect("the rules are back");
        assert_eq!(view.tree().row("oos:dev-r").map(|r| r.check), Some(2));
    }
    // Outside a step the hook shows the change at once (a change made elsewhere, S146 (2)).
    fake.set_oos("dev-n", true);
    let slot = shared.lock().unwrap();
    let view = slot.view().expect("the rules");
    assert_eq!(view.tree().row("oos:dev-n").map(|r| r.check), Some(2));
    assert!(!reentered.load(Ordering::SeqCst));
}

/// Review finding 12: the four plain rows name themselves in the core (`PlainRow`); the tab
/// shows those names and the snapshot's labels use them. Does not compile on the old code:
/// there was no `PlainRow`, and the tab and `selected_labels` each wrote the four names.
#[test]
fn the_plain_rows_show_the_names_the_snapshot_labels_use() {
    let (_, view) = three_sticks();
    let tracer = Tracer::new(Arc::new(SystemClock), None);
    tracer.set_hidhide(true);
    tracer.set_screen_saver(true);
    tracer.set_window(true);
    tracer.set_timing(true);
    let names: Vec<&str> = PlainRow::ALL.iter().map(|r| r.name()).collect();
    assert_eq!(names, ["HidHide", "Screen Saver Mode", "Window", "Timing"]);
    assert_eq!(tracer.selected_labels(), names);
    for plain in PlainRow::ALL {
        let shown = row(&view, plain.key());
        assert_eq!(shown.text, plain.name(), "{plain:?}");
        assert_eq!(shown.name, plain.name(), "{plain:?}");
    }
}

/// Review nit 3: a step asked for while another runs (a QML handler of a signal the change hook
/// emitted, such as `traceView.tracing = x`) is queued and runs on the same rules after the
/// running one, before the step ends, with the one refresh at the end. The old `begin` dropped
/// it and only noted a refresh, so the second click was lost (it does not compile here: the
/// old `begin` took no step). Past `QUEUED_STEPS_MAX` waiting steps, a step is dropped.
#[test]
fn a_step_asked_for_during_a_step_runs_after_it() {
    let (fake, view) = three_sticks();
    let mut slot = TraceSlot::new(Some(view));
    let before = fake.builds();
    let mut view = slot
        .begin(Box::new(|v| v.tick_row("oos:dev-r", true)))
        .expect("the rules");
    assert!(
        slot.view().is_none(),
        "the rules are out while the step runs"
    );
    // The busy branch: asked for while the step runs.
    assert!(slot
        .begin(Box::new(|v| v.tick_row("oos:dev-n", true)))
        .is_none());
    let mut ran = 0;
    while let Some(step) = slot.next_step() {
        step(&mut view);
        ran += 1;
        if ran == 1 {
            // One more asked for while the queued one waits: it runs too, in order.
            assert!(slot
                .begin(Box::new(|v| v.tick_row("oos:dev-l", true)))
                .is_none());
        }
    }
    assert_eq!(ran, 3, "the click and the two steps asked for during it");
    slot.switched(); // the hook during the step: noted
    slot.end(view);
    // Each click builds the list once; the refresh at the end reads only the numbers.
    assert_eq!(fake.builds() - before, 3);
    let view = slot.view().expect("the rules are back");
    for key in ["oos:dev-r", "oos:dev-n", "oos:dev-l"] {
        assert_eq!(view.tree().row(key).map(|r| r.check), Some(2), "{key}");
    }
    // A handler that keeps asking: the queue is bounded, the step still ends.
    let mut view = slot.begin(Box::new(|_| {})).expect("the rules");
    let first = slot.next_step().expect("the step given to begin");
    first(&mut view);
    for _ in 0..QUEUED_STEPS_MAX + 5 {
        assert!(slot.begin(Box::new(|_| {})).is_none());
    }
    let mut ran = 0;
    while let Some(step) = slot.next_step() {
        step(&mut view);
        ran += 1;
    }
    assert_eq!(ran, QUEUED_STEPS_MAX);
    slot.end(view);
    assert!(slot.view().is_some());
    // A handler that asks again each time a step runs: the steps asked for during one step are
    // counted, not only those waiting, so the step still ends.
    let mut view = slot.begin(Box::new(|_| {})).expect("the rules");
    let mut ran = 0;
    while let Some(step) = slot.next_step() {
        step(&mut view);
        ran += 1;
        let _ = slot.begin(Box::new(|_| {}));
        assert!(ran <= QUEUED_STEPS_MAX + 1, "the steps must end");
    }
    assert_eq!(
        ran,
        QUEUED_STEPS_MAX + 1,
        "the step and the ones asked for during it"
    );
    slot.end(view);
    assert!(slot.view().is_some());
}
