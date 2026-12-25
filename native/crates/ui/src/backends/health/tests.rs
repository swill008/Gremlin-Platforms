// SPDX-License-Identifier: GPL-3.0-only

//! The Health backend over a real search index and the real rules, with fakes for the
//! program's facts, the open profile, the clipboard and the device events: handles, the
//! cached results and when they reset, the counts, the edits with their one Undo step, the
//! follow and unfollow rules and the notices.

use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

use gremlin_core::health::Facts;
use gremlin_core::notices::{Notice, Origin};
use gremlin_core::search_index::Callback;
use gremlin_core::threads::Registry;

use super::*;
use crate::backends::test_support::{
    fixture_rows, hub, index_over_in, replace_rows, FakeClipboard, FakeProfile, QuietFacts,
};

#[derive(Default)]
struct FakeDevices {
    calls: AtomicUsize,
    fail: Mutex<bool>,
    callback: Mutex<Option<Callback>>,
}

impl DeviceChanges for FakeDevices {
    fn follow(&self, callback: Callback) -> Result<(), String> {
        self.calls.fetch_add(1, Ordering::SeqCst);
        if *lock(&self.fail) {
            return Err("no device events".to_owned());
        }
        *lock(&self.callback) = Some(callback);
        Ok(())
    }
}

#[derive(Default)]
struct CountSink {
    changed: AtomicUsize,
    notices: AtomicUsize,
}

impl HealthSink for CountSink {
    fn health_changed(&self) {
        self.changed.fetch_add(1, Ordering::SeqCst);
    }
    fn notice(&self) {
        self.notices.fetch_add(1, Ordering::SeqCst);
    }
}

struct Made {
    backend: RustHealthBackend,
    index: Arc<SearchIndex>,
    registry: &'static Registry,
    results: Arc<HealthResults>,
    facts: Arc<QuietFacts>,
    profile: Arc<FakeProfile>,
    devices: Arc<FakeDevices>,
    sink: Arc<CountSink>,
    clipboard: Arc<FakeClipboard>,
}

/// No device has a module here: Open can't go to an unplugged device's page.
struct NoPages;

impl crate::backends::search::OpenablePages for NoPages {
    fn can_open(&self, _: &str, _: &str) -> bool {
        false
    }
}

fn made_with(plugged: bool, profile: Arc<FakeProfile>, source: &str) -> Made {
    let facts = QuietFacts::new(plugged);
    let (index, registry) = index_over_in(facts.clone(), fixture_rows(source, facts.as_ref()));
    let results = HealthResults::new(index.clone(), facts.clone());
    let devices = Arc::new(FakeDevices::default());
    let sink = Arc::new(CountSink::default());
    let clipboard = Arc::new(FakeClipboard::default());
    let backend = RustHealthBackend::new(
        index.clone(),
        results.clone(),
        profile.clone(),
        clipboard.clone(),
        devices.clone(),
        Arc::new(NoPages),
        sink.clone(),
    );
    Made {
        backend,
        index,
        registry,
        results,
        facts,
        profile,
        devices,
        sink,
        clipboard,
    }
}

fn made(plugged: bool) -> Made {
    made_with(plugged, FakeProfile::open(), "open")
}

#[test]
fn rows_get_handles_that_name_the_snapshot_and_the_place() {
    let m = made(true);
    let rows = m.backend.rows();
    assert!(!rows.is_empty());
    let number = rows[0].handle >> 24;
    for (place, row) in rows.iter().enumerate() {
        assert_eq!(row.handle, (number << 24) | place as i64);
    }
    // The same snapshot hands out the same rows and handles.
    let again = m.backend.rows();
    assert_eq!(
        again.iter().map(|r| r.handle).collect::<Vec<_>>(),
        rows.iter().map(|r| r.handle).collect::<Vec<_>>()
    );
    // Another snapshot is another number: the old handles name nothing now.
    replace_rows(&m.index, fixture_rows("open", m.facts.as_ref()));
    let newer = m.backend.rows();
    assert_eq!(newer[0].handle >> 24, number + 1);
    assert!(m.backend.snapshots.row(rows[0].handle).is_err());
    assert!(m.backend.snapshots.row(newer[0].handle).is_ok());
}

#[test]
fn a_device_that_is_not_plugged_in_is_a_finding_with_python_s_words() {
    let m = made(false);
    let rows = m.backend.rows();
    let found = m.backend.findings(&rows);
    assert_eq!(found.len(), rows.len());
    let first = &found[0];
    assert_eq!(first.len(), 1);
    assert_eq!(first[0].check, "notPlugged");
    assert_eq!(first[0].why, "Test Stick isn't plugged in.");
    assert_eq!(first[0].fix, core_health::fix("notPlugged"));
    // Plugged in: nothing is wrong.
    let ok = made(true);
    let rows = ok.backend.rows();
    let checks: Vec<String> = ok
        .backend
        .findings(&rows)
        .into_iter()
        .flatten()
        .map(|f| f.check)
        .collect();
    // The fixture's vJoy 2 does not exist under these facts: the one thing wrong.
    assert_eq!(checks, ["notFound"]);
}

#[test]
fn a_library_setup_is_never_not_plugged() {
    let m = made_with(false, FakeProfile::open(), "library");
    let rows = m.backend.rows();
    let checks: Vec<String> = m
        .backend
        .findings(&rows)
        .into_iter()
        .flatten()
        .map(|f| f.check)
        .collect();
    assert_eq!(checks, ["notFound"]);
}

#[test]
fn counts_are_over_the_rows_asked_for() {
    let m = made(false);
    let rows = m.backend.rows();
    let all = m.backend.counts(&rows).expect("counts");
    assert_eq!(all["notPlugged"], rows.len() as i64);
    assert_eq!(all["notFound"], 1);
    assert_eq!(all.len(), CHECKS.len());
    let none = m.backend.counts(&[]).expect("counts");
    assert!(none.values().all(|n| *n == 0));
    assert_eq!(none.len(), CHECKS.len());
    // A handle of an older snapshot: no counts at all.
    let old = rows[0].clone();
    replace_rows(&m.index, fixture_rows("open", m.facts.as_ref()));
    let _ = m.backend.rows();
    assert_eq!(m.backend.counts(std::slice::from_ref(&old)), None);
    assert_eq!(
        m.backend.findings(&[old]),
        vec![Vec::<HealthFinding>::new()]
    );
}

#[test]
fn the_results_are_worked_out_once_per_snapshot_and_again_after_a_reset() {
    let m = made(true);
    let rows = m.backend.rows();
    let _ = m.backend.findings(&rows);
    let asked = m.facts.asked.load(Ordering::SeqCst);
    assert!(asked > 0);
    let _ = m.backend.findings(&rows);
    let _ = m.backend.counts(&rows);
    assert_eq!(m.facts.asked.load(Ordering::SeqCst), asked, "cached");
    // A device came or went: forgotten, worked out again, and the listeners told.
    let told = Arc::new(AtomicUsize::new(0));
    let seen = told.clone();
    let listener: Callback = Arc::new(move || {
        seen.fetch_add(1, Ordering::SeqCst);
    });
    m.results.on_changed(&listener);
    m.results.on_changed(&listener);
    m.facts.plugged.store(false, Ordering::SeqCst);
    m.results.invalidate();
    assert_eq!(told.load(Ordering::SeqCst), 1, "one listener, once");
    assert_eq!(m.backend.findings(&rows)[0][0].check, "notPlugged");
    assert!(m.facts.asked.load(Ordering::SeqCst) > asked);
    m.results.remove_listener(&listener);
    m.results.invalidate();
    assert_eq!(told.load(Ordering::SeqCst), 1);
}

#[test]
fn an_index_change_resets_the_results_and_tells_the_listeners() {
    let m = made(true);
    let told = Arc::new(AtomicUsize::new(0));
    let seen = told.clone();
    let listener: Callback = Arc::new(move || {
        seen.fetch_add(1, Ordering::SeqCst);
    });
    m.results.on_changed(&listener);
    let rows = m.backend.rows();
    let _ = m.backend.findings(&rows);
    let asked = m.facts.asked.load(Ordering::SeqCst);
    replace_rows(&m.index, fixture_rows("open", m.facts.as_ref()));
    assert!(told.load(Ordering::SeqCst) >= 1);
    let rows = m.backend.rows();
    let _ = m.backend.findings(&rows);
    assert!(m.facts.asked.load(Ordering::SeqCst) > asked);
}

#[test]
fn the_clipboard_gets_the_text() {
    let m = made(true);
    m.backend.set_clipboard("a line");
    assert_eq!(*lock(&m.clipboard.0), ["a line"]);
}

#[test]
fn the_first_window_follows_devices_once_and_each_window_the_results() {
    let m = made(true);
    m.backend.follow();
    m.backend.follow();
    assert_eq!(m.devices.calls.load(Ordering::SeqCst), 1);
    // Opening a window reads the index's sources on a thread and tells the listeners when
    // it ends (the window sees setups saved since the index was built): let those reads end
    // before counting, or their notices land among the ones this test counts.
    let pause = gremlin_core::sync::Event::new();
    for _ in 0..500 {
        if m.registry.running().is_empty() {
            break;
        }
        pause.wait_timeout(std::time::Duration::from_millis(10));
    }
    assert!(m.registry.running().is_empty(), "the source reads ended");
    // Plugging in or out resets the results and the window hears of it, once: the same
    // listener added by the second window is still one listener.
    let before = m.sink.changed.load(Ordering::SeqCst);
    let changed = lock(&m.devices.callback).clone().expect("followed");
    changed();
    assert_eq!(m.sink.changed.load(Ordering::SeqCst), before + 1);
    // One window closes: the other still follows.
    m.backend.unfollow();
    m.results.invalidate();
    assert_eq!(m.sink.changed.load(Ordering::SeqCst), before + 2);
    // The last one closes: nobody hears.
    m.backend.unfollow();
    m.results.invalidate();
    assert_eq!(m.sink.changed.load(Ordering::SeqCst), before + 2);
    // Closing more than were opened is harmless.
    m.backend.unfollow();
}

#[test]
fn a_device_follow_that_failed_is_tried_again_by_the_next_window() {
    let m = made(true);
    *lock(&m.devices.fail) = true;
    m.backend.follow();
    assert_eq!(m.devices.calls.load(Ordering::SeqCst), 1);
    *lock(&m.devices.fail) = false;
    m.backend.follow();
    assert_eq!(m.devices.calls.load(Ordering::SeqCst), 2);
    m.backend.follow();
    assert_eq!(m.devices.calls.load(Ordering::SeqCst), 2);
}

#[test]
fn opening_a_window_reads_the_open_profile_again() {
    let m = made_with(true, FakeProfile::open(), "open");
    let before = m.index.rows();
    m.backend.follow();
    // The open profile's rows were built again from the profile the host holds.
    assert!(!Arc::ptr_eq(&before, &m.index.rows()));
    assert!(m.index.rows().iter().any(|r| r.source == "open"));
}

fn open_row(m: &Made) -> Arc<WindowRow> {
    m.backend
        .rows()
        .into_iter()
        .find(|r| r.source == "open")
        .expect("an open profile row")
}

#[test]
fn a_change_is_one_undo_step_and_undo_puts_it_back() {
    let m = made(true);
    m.backend.follow();
    let row = open_row(&m);
    assert!(!m.backend.can_undo());
    assert!(m.backend.describe(&row).contains("Default mode"));
    assert_eq!(m.backend.remove_binding(&row), Ok(()));
    // Nothing to undo until the change is finished.
    m.backend.finish_edits();
    assert!(m.backend.can_undo());
    assert_eq!(m.backend.undo(), UndoOutcome::Done);
    assert!(!m.backend.can_undo());
    assert_eq!(m.backend.undo(), UndoOutcome::Nothing { ended: false });
}

#[test]
fn undo_ends_when_another_profile_is_opened() {
    let m = made(true);
    m.backend.follow();
    let row = open_row(&m);
    assert_eq!(m.backend.remove_binding(&row), Ok(()));
    m.backend.finish_edits();
    m.profile.serial.store(2, Ordering::SeqCst);
    assert!(!m.backend.can_undo());
    assert_eq!(m.backend.undo(), UndoOutcome::Nothing { ended: true });
    assert_eq!(m.backend.undo(), UndoOutcome::Nothing { ended: false });
}

#[test]
fn a_running_profile_refuses_an_edit_and_an_undo_that_can_be_tried_again() {
    let m = made(true);
    m.backend.follow();
    let row = open_row(&m);
    m.profile.locked.store(true, Ordering::SeqCst);
    let refused = m.backend.remove_binding(&row).unwrap_err();
    assert!(refused.is_some_and(|text| !text.is_empty()));
    // Nothing was done, so nothing is kept.
    m.backend.finish_edits();
    assert!(!m.backend.can_undo());
    m.profile.locked.store(false, Ordering::SeqCst);
    assert_eq!(m.backend.remove_binding(&row), Ok(()));
    m.backend.finish_edits();
    m.profile.locked.store(true, Ordering::SeqCst);
    assert_eq!(
        m.backend.undo(),
        UndoOutcome::Refused(Some("The profile is running.".to_owned()))
    );
    // The record stays: stop the run and it undoes.
    m.profile.locked.store(false, Ordering::SeqCst);
    assert_eq!(m.backend.undo(), UndoOutcome::Done);
}

#[test]
fn a_library_setup_row_and_a_row_that_is_gone_are_refused() {
    let m = made_with(true, FakeProfile::open(), "library");
    let row = m.backend.rows().remove(0);
    let refused = m.backend.remove_binding(&row).unwrap_err();
    assert_eq!(
        refused.as_deref(),
        Some("A Device Library setup can't be changed from Search.")
    );
    // The snapshot moved on: refused with no reason of its own.
    replace_rows(&m.index, fixture_rows("library", m.facts.as_ref()));
    let _ = m.backend.rows();
    assert_eq!(m.backend.remove_binding(&row), Err(None));
    assert_eq!(m.backend.describe(&row), "");
}

#[test]
fn no_open_profile_refuses_with_its_own_words() {
    let m = made_with(true, FakeProfile::closed(), "open");
    let row = open_row(&m);
    assert_eq!(
        m.backend.remove_binding(&row),
        Err(Some("No profile is open.".to_owned()))
    );
    assert!(!m.backend.can_undo());
}

#[test]
fn a_change_to_a_vjoy_target_names_what_is_wrong() {
    let m = made(true);
    m.backend.follow();
    let row = open_row(&m);
    let refused = m.backend.change_vjoy_target(&row, 1, "key", 1).unwrap_err();
    assert_eq!(
        refused.as_deref(),
        Some("A vJoy output is an axis, a button or a hat, not 'key'.")
    );
}

#[test]
fn the_four_notices_reach_the_model_and_no_others() {
    let m = made(true);
    let (hub, _main) = hub();
    let ids = follow(hub.as_ref(), m.sink.clone());
    assert_eq!(ids.len(), 4);
    for topic in [
        Topic::ProfileChanged,
        Topic::BindingsChanged,
        Topic::ActionsChanged,
        Topic::ModesChanged,
    ] {
        hub.send(Notice::Plain(topic), Origin::Rust);
    }
    assert_eq!(m.sink.notices.load(Ordering::SeqCst), 4);
    for topic in [Topic::ConfigChanged, Topic::ModuleFilesChanged] {
        hub.send(Notice::Plain(topic), Origin::Rust);
    }
    assert_eq!(m.sink.notices.load(Ordering::SeqCst), 4);
    for id in ids {
        hub.unsubscribe(id);
    }
    hub.send(Notice::Plain(Topic::ProfileChanged), Origin::Rust);
    assert_eq!(m.sink.notices.load(Ordering::SeqCst), 4);
}

/// What each finding says and where (the two row types name an action's path differently,
/// so the path is left out), from either row type: (where, check, why), sorted.
fn said(rows: &[Row], facts: &dyn Facts) -> Vec<(String, String, String)> {
    let mut out: Vec<(String, String, String)> = core_health::compute(rows, facts)
        .into_iter()
        .flat_map(|found| {
            let row = &rows[found.index];
            let place = format!(
                "{}|{}|{}|{}|{}",
                gremlin_core::modules::guid_key(&row.device_guid),
                row.mode,
                row.inherited_from,
                row.binding_index,
                row.action_tag
            );
            found
                .findings
                .into_iter()
                .map(move |f| (place.clone(), f.check.to_owned(), f.why))
        })
        .collect();
    out.sort();
    out
}

/// The index's rows reach the rules through `health_row`; the rules' own row builder
/// (`rows_of`, checked against the old program in core) must find the same things on the same
/// profiles, whatever the control or target kind.
#[test]
fn the_index_rows_get_the_findings_the_rules_own_rows_get() {
    let fixtures = [
        include_str!("../../../../../../test/unit/xml/profile_simple.xml"),
        include_str!("../../../../../../test/unit/xml/profile_realistic.xml"),
        include_str!("../../../../../../test/unit/xml/profile_hierarchy.xml"),
        include_str!("../../../../../../test/unit/xml/profile_mode_hierarchy.xml"),
        include_str!("../../../../../../test/unit/xml/action_map_to_vjoy_axis.xml"),
        include_str!("../../../../../../test/unit/xml/action_map_to_vjoy_button.xml"),
        include_str!("../../../../../../test/unit/xml/action_macro.xml"),
        include_str!("../../../../../../test/unit/xml/action_condition_complex.xml"),
    ];
    let mut compared = 0;
    for text in fixtures {
        let Ok(profile) = gremlin_core::profile_xml::read(text) else {
            continue;
        };
        for plugged in [false, true] {
            let facts = QuietFacts::new(plugged);
            let own =
                core_health::rows_of(&profile, "open", "Fixture", "fixture.xml", facts.as_ref());
            let bridged: Vec<Row> = gremlin_core::search_index::profile_rows(
                &profile,
                facts.as_ref(),
                "open",
                "Fixture",
                "fixture.xml",
                "",
            )
            .iter()
            .map(health_row)
            .collect();
            assert_eq!(
                said(&bridged, facts.as_ref()),
                said(&own, facts.as_ref()),
                "plugged: {plugged}"
            );
            compared += 1;
        }
    }
    assert!(compared >= 8, "fixtures were read");
}

/// RACE (deterministic): a device comes or goes while the rules are being worked out. What
/// they read may be old, so the answer is not kept: the next read works them out again.
/// (the old program's health code stored it and served it until the next reset.)
#[test]
fn a_reset_while_the_rules_run_is_not_kept() {
    let m = made(true);
    let results = m.results.clone();
    let once = Arc::new(AtomicBool::new(true));
    *lock(&m.facts.hook) = Some(Arc::new(move || {
        if once.swap(false, Ordering::SeqCst) {
            results.invalidate();
        }
    }));
    let _ = m.results.results();
    let asked = m.facts.asked.load(Ordering::SeqCst);
    // Worked out again, this time with nothing in the way, and kept.
    let _ = m.results.results();
    let after = m.facts.asked.load(Ordering::SeqCst);
    assert!(after > asked, "the first answer was not kept");
    let _ = m.results.results();
    assert_eq!(
        m.facts.asked.load(Ordering::SeqCst),
        after,
        "the second was"
    );
}

/// A loop source that answers one line.
struct OneLoop(gremlin_core::health::loops::LoopLine);

impl LoopSource for OneLoop {
    fn lines(&self) -> Vec<gremlin_core::health::loops::LoopLine> {
        vec![self.0.clone()]
    }
}

/// 01 S197, S269: the Action column of the row that carries a loop line shows the loop's boxes,
/// all of them, not the one output the row stands for; another row keeps its own text. Fails on
/// the old code: the row kept its single output's text ("...24").
#[test]
fn the_row_carrying_a_loop_line_shows_the_loops_boxes_in_its_action_column() {
    use gremlin_core::references::IdKey;
    let m = made(false);
    let snapshot = m.index.rows();
    let row = snapshot
        .iter()
        .find(|r| r.source == "open" && r.inherited_from.is_empty())
        .expect("an open row")
        .clone();
    let IdKey::Num(id) = row.input_id.clone() else {
        panic!("the fixture's open row has a numbered control");
    };
    let start = gremlin_core::flow::StartRef {
        device: row.device_guid.clone(),
        input_type: input_type_name(row.input_type)
            .expect("a known type")
            .to_owned(),
        input_id: id.to_string(),
        mode: row.mode.clone(),
        start: "s1".to_owned(),
        n: u32::try_from(row.binding_index + 1).unwrap(),
    };
    // The row's own text, from a second backend: the program sets the loops once, before the
    // results are first read, so this one must not read them before its loops are set.
    let own = made(false).backend.rows();
    let before = own
        .iter()
        .find(|r| r.source == "open")
        .expect("an open row")
        .text
        .clone();
    m.results
        .set_loops(Arc::new(OneLoop(gremlin_core::health::loops::LoopLine {
            start,
            boxes: vec!["b1".to_owned(), "b2".to_owned()],
            names: vec!["Tempo".to_owned(), "Map to vJoy".to_owned()],
        })));
    let shown = m.backend.rows();
    let after = shown
        .iter()
        .find(|r| r.source == "open")
        .expect("an open row");
    assert_eq!(after.text, "Tempo, Map to vJoy");
    assert_ne!(after.text, before);
    // Its findings and its handle are the row's own.
    // (The loop line comes after the row's other findings, here "notPlugged".)
    let findings = m.backend.findings(std::slice::from_ref(after));
    let checks: Vec<&str> = findings[0].iter().map(|f| f.check.as_str()).collect();
    assert!(checks.contains(&"loop"), "{checks:?}");
    // 13 S74 (changed 2026-12-24, loop fix text a); 01 S271: the Why panel's words are the
    // API's `fix`, one owner. Fails on the old code: the panel had two sentences, the API one.
    let loop_fix = findings[0]
        .iter()
        .find(|f| f.check == "loop")
        .map(|f| f.fix.clone());
    assert_eq!(loop_fix.as_deref(), Some(core_health::fix("loop")));
    let others = shown
        .iter()
        .filter(|r| r.text == "Tempo, Map to vJoy")
        .count();
    assert_eq!(others, 1, "only the carrying row changes");
}

/// A loop source that answers one box line.
struct OneBoxLine(BoxLine);

impl LoopSource for OneBoxLine {
    fn lines(&self) -> Vec<gremlin_core::health::loops::LoopLine> {
        Vec::new()
    }
    fn box_lines(&self) -> Vec<BoxLine> {
        vec![self.0.clone()]
    }
}

/// 04 S111 (to-do 272 L25 a, the user: "approved"): a line of parts no binding reaches is one
/// "in <mode>" row of the open profile, with the Unfinished and loose parts finding (its words
/// and the parts it names), counted with the rest. Fails on the old code: the line had no row
/// to sit on, so the window listed nothing and counted nothing.
#[test]
fn parts_no_binding_reaches_are_an_in_mode_row() {
    let m = made(false);
    m.results.set_loops(Arc::new(OneBoxLine(BoxLine {
        check: boxes::UNFINISHED,
        at: boxes::LineAt::Mode("Default".to_owned()),
        boxes: Vec::new(),
        names: vec!["loose leader c8".to_owned()],
        missing: Vec::new(),
        words: vec!["Loose leader: both ends are free, so it carries nothing.".to_owned()],
    })));
    let rows = m.backend.rows();
    let on_mode: Vec<&Arc<WindowRow>> = rows.iter().filter(|r| r.mode_line).collect();
    assert_eq!(on_mode.len(), 1, "{rows:?}");
    assert_eq!(on_mode[0].input_label, "in Default");
    assert_eq!(on_mode[0].source, "open");
    let found = m.backend.findings(&[Arc::clone(on_mode[0])]);
    assert_eq!(found[0].len(), 1, "{found:?}");
    assert_eq!(found[0][0].check, boxes::UNFINISHED);
    assert!(found[0][0].why.contains("both ends are free"), "{found:?}");
    assert_eq!(found[0][0].detail, "loose leader c8");
    let counts = m.backend.counts(&rows).expect("counted");
    assert_eq!(counts.get(boxes::UNFINISHED), Some(&1), "{counts:?}");
}
