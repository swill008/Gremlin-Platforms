// SPDX-License-Identifier: GPL-3.0-only

//! Response Times: the lines of slow steps and freezes, the ring, the ticks and the guard
//! that keeps the step list and its call sites together.

use super::*;
use crate::clock::VirtualClock;
use crate::trace::{Tracer, RESPONSE};
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;
use time::UtcOffset;

fn tracer() -> (Tracer, VirtualClock) {
    let clock = VirtualClock::new(
        UNIX_EPOCH + Duration::from_millis(1_700_000_000_123),
        Duration::from_secs(1000),
    );
    let tracer = Tracer::new(Arc::new(clock.clone()), None).with_offset(UtcOffset::UTC);
    (tracer, clock)
}

fn lines(t: &Tracer) -> Vec<String> {
    t.lines()
        .into_iter()
        .filter(|l| l.point == RESPONSE)
        .map(|l| l.detail)
        .collect()
}

/// The row selected and Tracing on, with a trace.log: what it holds is in [`file`].
fn traced() -> (Tracer, VirtualClock) {
    static NEXT: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let clock = VirtualClock::new(
        UNIX_EPOCH + Duration::from_millis(1_700_000_000_123),
        Duration::from_secs(1000),
    );
    let dir = std::env::temp_dir().join(format!(
        "gremlin_response_{}_{}",
        std::process::id(),
        NEXT.fetch_add(1, std::sync::atomic::Ordering::SeqCst)
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let tracer = Tracer::new(Arc::new(clock.clone()), Some(dir)).with_offset(UtcOffset::UTC);
    tracer.set_enabled(true);
    tracer.set_response_all(true);
    (tracer, clock)
}

/// The RESPONSE lines of trace.log (Save Diagnostics has the file), places in the code included.
fn file(t: &Tracer) -> Vec<String> {
    let mark = format!("Response Times  {RESPONSE}  ");
    t.file_sync();
    std::fs::read_to_string(t.file_path().unwrap())
        .unwrap()
        .lines()
        .filter_map(|l| Some(l[l.find(&mark)? + mark.len()..].to_owned()))
        .collect()
}

fn wait(clock: &VirtualClock, ms: u64) {
    clock.step(Duration::from_millis(ms));
}

#[test]
fn a_slow_step_writes_one_line_with_its_parts_and_what_no_step_covered() {
    let (t, clock) = tracer();
    t.set_enabled(true);
    t.set_response_all(true);
    t.timed("window.map_editor_open", || {
        wait(&clock, 20);
        t.timed("file.module_read", || wait(&clock, 2900));
        t.timed("map.picture_url", || wait(&clock, 10));
        t.timed("map.picture_url", || wait(&clock, 10));
        wait(&clock, 60);
    });
    assert_eq!(
        lines(&t),
        [
            "Open the Device Mapping Editor: 3000 ms",
            "    Read the module file: 2900 ms",
            "    Find a picture's address: 20 ms (2 times)",
            "    Not covered by a step: 80 ms",
        ]
    );
}

#[test]
fn a_slow_part_is_followed_by_its_own_parts() {
    // The map's opening holds its loading, which holds the slow call: the line of the call
    // must be there, not only "Load the map".
    let (t, clock) = tracer();
    t.set_enabled(true);
    t.set_response_all(true);
    t.timed("window.map_editor_open", || {
        t.timed("map.load_live", || {
            t.timed("dev.pair_guid", || {
                t.timed("dev.hardware_key", || wait(&clock, 1400));
            });
            t.timed("dev.pair_guid", || {
                t.timed("dev.hardware_key", || wait(&clock, 1500));
            });
            t.timed("map.parse", || wait(&clock, 40));
            wait(&clock, 60);
        });
    });
    assert_eq!(
        lines(&t),
        [
            "Open the Device Mapping Editor: 3000 ms",
            "    Load the map: 3000 ms",
            "        Pair the card with the device: 2900 ms (2 times)",
            "            Ask what the device reports about itself: 2900 ms (2 times)",
            "        Read the map's text: 40 ms",
            "        Not covered by a step: 60 ms",
        ]
    );
}

#[test]
fn a_fast_step_writes_nothing() {
    let (t, clock) = tracer();
    t.set_enabled(true);
    t.set_response_all(true);
    t.timed("file.module_read", || wait(&clock, 99));
    assert!(lines(&t).is_empty());
}

/// The row is off until the user selects it and turns Tracing on (user, 2026-12-15: "we need to
/// put this behind the tracing tool"): no step is measured, no beat or sample is taken, and
/// nothing is kept to be shown later.
#[test]
fn nothing_is_measured_unless_tracing_is_on_and_a_part_is_ticked() {
    let sampler = FakeSampler::same(&["a.exe+0x1"]);
    for (on, ticked) in [(false, false), (false, true), (true, false)] {
        let (t, clock) = traced();
        t.set_enabled(on);
        t.set_response_all(ticked);
        t.timed("file.module_read", || {
            assert!(OPEN.with(|open| open.borrow().is_empty()), "not timed");
            wait(&clock, 150);
        });
        t.response().mark_detail("window.first_paint", "");
        freeze_for(&t, &clock, &sampler, 30);
        t.response_beat();
        t.response_exit_freeze();
        assert_eq!(sampler.calls(), 0);
        {
            let shared = lock(&t.response().shared);
            assert!(shared.done.is_empty() && shared.marks.is_empty());
            assert!(shared.beat.is_none() && shared.poster.is_none());
            assert!(shared.freeze.is_none());
        }
        // Turned on afterwards, nothing of before comes out.
        t.set_enabled(true);
        t.set_response_all(true);
        t.response_beat();
        t.response().since_detail(&t, "window.first_paint", "");
        assert!(lines(&t).is_empty(), "{:?}", lines(&t));
        assert!(file(&t).is_empty(), "{:?}", file(&t));
    }
}

/// Only a selected part is measured; what runs inside its step is part of it, and a selected step
/// inside one that is not selected has its own line.
#[test]
fn only_the_ticked_parts_are_measured() {
    let (t, clock) = tracer();
    t.set_enabled(true);
    t.set_response(Part::ProfilesFiles, true);
    t.timed("dev.list", || {
        t.timed("file.module_read", || {
            wait(&clock, 50);
            t.timed("dev.list", || wait(&clock, 100));
        });
    });
    assert_eq!(
        lines(&t),
        [
            "Read the module file: 150 ms",
            "    List the devices: 100 ms",
            "    Not covered by a step: 50 ms",
        ]
    );
}

/// Tracing turned off in a step and during a freeze: both are forgotten.
#[test]
fn turning_the_row_off_forgets_what_was_under_way() {
    let (t, clock) = traced();
    let sampler = FakeSampler::same(&["a.exe+0x1"]);
    t.timed("file.module_read", || {
        wait(&clock, 150);
        freeze_for(&t, &clock, &sampler, 4);
        t.set_enabled(false);
    });
    assert!(OPEN.with(|open| open.borrow().is_empty()));
    assert!(t.response_pending_freeze().is_empty());
    t.set_enabled(true);
    t.response_beat();
    assert!(file(&t).is_empty(), "{:?}", file(&t));
}

#[test]
fn a_freeze_is_written_with_its_length_and_the_step_in_it() {
    let (t, clock) = traced();
    t.response_beat();
    wait(&clock, 250);
    t.response_beat();
    assert!(lines(&t).is_empty(), "a normal beat is no freeze");
    t.timed("map.load_live", || wait(&clock, 3050));
    t.response_beat();
    assert_eq!(
        lines(&t),
        [
            "Load the map: 3050 ms",
            "Not responding for 3050 ms. The step in it: Load the map (3050 ms)."
        ]
    );
    assert!(t.lines().last().unwrap().warning);
}

#[test]
fn a_freeze_no_step_covers_names_the_last_step_before_it() {
    let (t, clock) = traced();
    t.response_beat();
    t.timed("dev.list", || wait(&clock, 10));
    wait(&clock, 40);
    t.response_beat();
    wait(&clock, 700);
    t.response_beat();
    assert_eq!(
        lines(&t),
        [
            "Not responding for 700 ms. No timed step ran in it. The last step before it: \
          List the devices (40 ms earlier)."
        ]
    );
}

#[test]
fn hot_short_calls_do_not_push_the_slow_step_out_of_the_freeze_report() {
    let (t, clock) = traced();
    t.response_beat();
    t.timed("dev.list", || wait(&clock, 40));
    // A live value is read for every value: far more than the list holds, and none of
    // them takes a millisecond.
    for _ in 0..500 {
        t.timed("dev.live_value", || {});
    }
    wait(&clock, 10);
    t.response_beat();
    wait(&clock, 700);
    t.response_beat();
    assert_eq!(
        lines(&t),
        [
            "Not responding for 700 ms. No timed step ran in it. The last step before it: \
          List the devices (10 ms earlier)."
        ]
    );
}

#[test]
fn a_step_on_another_thread_is_not_the_main_threads_last_step() {
    let (t, clock) = traced();
    t.response_beat();
    std::thread::scope(|scope| {
        scope.spawn(|| t.timed("dev.list", || wait(&clock, 10)));
    });
    wait(&clock, 700);
    t.response_beat();
    assert_eq!(
        lines(&t),
        ["Not responding for 710 ms. No timed step ran in it, and none came before."]
    );
}

#[test]
fn a_gap_counts_only_when_the_beat_poster_was_on_time() {
    let (t, clock) = traced();
    // A frozen window: the poster keeps its beat every 250 ms, the window beat is missing.
    t.response_beat();
    t.response_poster_tick();
    for _ in 0..12 {
        wait(&clock, 250);
        t.response_poster_tick();
    }
    t.response_beat();
    assert_eq!(lines(&t).len(), 1, "a real freeze is written");
    // The PC sleeps (or the timer is starved): the poster is late as well. No freeze.
    wait(&clock, 250);
    t.response_poster_tick();
    t.response_beat();
    wait(&clock, 30_000);
    t.response_poster_tick();
    t.response_beat();
    assert_eq!(
        lines(&t).len(),
        1,
        "a sleep writes nothing: {:?}",
        lines(&t)
    );
    // And the next real freeze after the wake is written again.
    for _ in 0..4 {
        wait(&clock, 250);
        t.response_poster_tick();
    }
    t.response_beat();
    assert_eq!(lines(&t).len(), 2);
}

#[test]
fn a_freeze_with_no_step_ever_says_so() {
    let (t, clock) = traced();
    t.response_beat();
    wait(&clock, 900);
    t.response_beat();
    assert_eq!(
        lines(&t),
        ["Not responding for 900 ms. No timed step ran in it, and none came before."]
    );
}

#[test]
fn is_open_follows_the_nesting_of_timed_steps_and_the_pop_on_unwind() {
    let (t, _clock) = tracer();
    assert!(!is_open("dev.list"));
    t.timed("dev.list", || {
        assert!(is_open("dev.list"));
        assert!(!is_open("map.load_live"));
        t.timed("map.load_live", || {
            assert!(is_open("dev.list") && is_open("map.load_live"));
        });
        assert!(is_open("dev.list") && !is_open("map.load_live"));
    });
    assert!(!is_open("dev.list"));
    let unwound = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        t.timed("dev.list", || panic!("unwind through the step"));
    }));
    assert!(unwound.is_err());
    assert!(!is_open("dev.list"));
}

#[test]
fn an_end_with_no_start_and_a_leaked_start_do_no_harm() {
    let (t, clock) = tracer();
    t.set_enabled(true);
    t.set_response_all(true);
    t.response().end(&t, "file.module_read");
    t.response().begin_detail("map.load_live", "");
    t.response().begin_detail("file.module_read", "");
    wait(&clock, 120);
    // The inner end is missing: the outer end drops it.
    t.response().end(&t, "map.load_live");
    assert_eq!(lines(&t), ["Load the map: 120 ms"]);
    t.timed("dev.list", || wait(&clock, 120));
    assert_eq!(lines(&t).len(), 2);
}

#[test]
fn a_marked_step_ends_in_another_call_and_is_written_when_slow() {
    let (t, clock) = tracer();
    t.set_enabled(true);
    t.set_response_all(true);
    t.response().since_detail(&t, "window.first_paint", "");
    assert!(lines(&t).is_empty(), "no mark, no line");
    t.response().mark_detail("window.first_paint", "");
    t.timed("dev.list", || wait(&clock, 20));
    wait(&clock, 280);
    t.response().since_detail(&t, "window.first_paint", "");
    assert_eq!(
        lines(&t),
        ["Show the loaded map (main thread side, to the second frame): 300 ms"]
    );
}

#[test]
fn the_ticks_are_the_nine_parts_and_read_back_by_name() {
    let (t, _clock) = tracer();
    assert!(t.set_category("response-times/device-maps", true));
    assert!(t.set_category("response-times/devices", true));
    assert!(!t.set_category("response-times/nothing", true));
    assert_eq!(t.response_ticked(), [Part::DeviceMaps, Part::Devices]);
    assert!(t.set_category("response-times", true));
    assert_eq!(t.response_ticked(), Part::ALL);
    assert!(t.set_category("response-times", false));
    assert!(t.response_ticked().is_empty());
    let names: Vec<&str> = Part::ALL.iter().map(|p| p.name()).collect();
    assert_eq!(
        names,
        [
            "Device maps",
            "Windows and pages",
            "Profiles and files",
            "Devices",
            "Device answers per build",
            "Lists and cards",
            "Live Log (read and draw)",
            "Calls per window open",
            "Startup",
        ]
    );
}

/// 01 S205, D-TRACE-RESPONSE-ROWS: three new sub-rows, all off by default (01 S225 adds two
/// more: "0 of 9").
#[test]
fn the_three_new_rows_exist_and_start_unticked() {
    let (t, _clock) = tracer();
    assert_eq!(Part::ALL.len(), 9);
    let rows: Vec<_> = t
        .categories()
        .into_iter()
        .filter(|c| c.name.starts_with("response-times"))
        .collect();
    assert_eq!(rows.len(), 1 + 9, "the parent and its nine parts");
    for key in ["device-answers", "lists-cards", "live-log"] {
        let name = format!("response-times/{key}");
        let row = rows.iter().find(|c| c.name == name).expect(&name);
        assert!(!row.ticked, "{name} starts cleared");
    }
    assert!(t.response_ticked().is_empty());
    assert!(t.set_category("response-times/live-log", true));
    assert_eq!(t.response_ticked(), [Part::LiveLog]);
}

/// Each step the user listed belongs to its new area.
#[test]
fn the_listed_steps_are_in_their_new_areas() {
    let areas: [(Part, &[&str]); 3] = [
        (
            Part::DeviceAnswers,
            &[
                "dev.facts_snapshot",
                "dev.joystick_list",
                "dev.vjoy_layout",
                "dev.input_refs",
                "dev.output_modules",
            ],
        ),
        (
            Part::ListsCards,
            &[
                "list.home_cards",
                "list.vjoy_picker",
                "list.hidhide_rows",
                "list.xbox_page",
                "list.bindings_rows",
                "map.usages_batch",
                "dev.process_list",
            ],
        ),
        (
            Part::LiveLog,
            &[
                "list.live_log_load",
                "list.live_log_draw",
                "list.live_log_refresh",
            ],
        ),
    ];
    for (part, ids) in areas {
        for id in ids {
            assert_eq!(step_of(id).expect(id).part, part, "{id}");
        }
        assert_eq!(
            STEPS.iter().filter(|s| s.part == part).count(),
            ids.len(),
            "{part:?} holds only the listed steps"
        );
    }
}

/// A step of an cleared new area writes nothing; selected, it writes its line.
#[test]
fn a_new_area_writes_only_when_it_is_ticked() {
    let (t, clock) = tracer();
    t.set_enabled(true);
    t.set_response(Part::Devices, true);
    t.timed("list.home_cards", || wait(&clock, 150));
    t.timed("dev.facts_snapshot", || wait(&clock, 150));
    t.timed("list.live_log_load", || wait(&clock, 150));
    assert!(lines(&t).is_empty(), "{:?}", lines(&t));
    t.set_response(Part::ListsCards, true);
    t.timed("list.home_cards", || wait(&clock, 150));
    t.timed("list.live_log_load", || wait(&clock, 150));
    assert_eq!(lines(&t), ["Build the Home cards: 150 ms"]);
}

fn crates() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .to_path_buf()
}

fn sources(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        let name = entry.file_name().to_string_lossy().into_owned();
        if path.is_dir() {
            if name != "target" && name != "testdata" {
                sources(&path, out);
            }
        } else if name.ends_with(".rs") || name.ends_with(".qml") || name.ends_with(".js") {
            out.push(path);
        }
    }
}

/// Where a call's first argument ends (its comma); `None` when the call has one argument or
/// none.
fn first_comma(args: &str) -> Option<usize> {
    let mut depth = 0u32;
    for (i, c) in args.char_indices() {
        match c {
            '(' => depth += 1,
            ')' if depth == 0 => return None,
            ')' => depth -= 1,
            ',' if depth == 0 => return Some(i),
            _ => {}
        }
    }
    None
}

/// Every id a call site names: `timed("id"` and `.timed("id"` in Rust, `responseBegin("id"`
/// in QML (the repository's `qml` folder is two levels above the crates), and a start step's
/// id after its tracer (01 S230): `startup_step(tracer, "startup.x"`,
/// `step.end(tracer, "startup.x")`, `write_start_step(tracer, "startup.x"`.
fn used_ids() -> Vec<(String, PathBuf)> {
    let mut files = Vec::new();
    sources(&crates(), &mut files);
    sources(
        &crates().parent().unwrap().parent().unwrap().join("qml"),
        &mut files,
    );
    let mut found = Vec::new();
    for file in files {
        if file.ends_with("trace_response.rs") || file.ends_with("trace_response/tests.rs") {
            continue;
        }
        let Ok(text) = std::fs::read_to_string(&file) else {
            continue;
        };
        for marker in [
            "timed(",
            "timed_detail(",
            "mark_named(",
            "responseBegin(",
            "responseMark(",
        ] {
            let mut rest = text.as_str();
            while let Some(at) = rest.find(marker) {
                rest = rest[at + marker.len()..].trim_start();
                if let Some(quoted) = rest.strip_prefix('"') {
                    if let Some(end) = quoted.find('"') {
                        found.push((quoted[..end].to_owned(), file.clone()));
                    }
                }
            }
        }
        for marker in ["startup_step(", "write_start_step(", ".end("] {
            let mut rest = text.as_str();
            while let Some(at) = rest.find(marker) {
                rest = &rest[at + marker.len()..];
                let Some(comma) = first_comma(rest) else {
                    continue;
                };
                let second = rest[comma + 1..].trim_start();
                if let Some(quoted) = second.strip_prefix("\"startup.") {
                    if let Some(end) = quoted.find('"') {
                        found.push((format!("startup.{}", &quoted[..end]), file.clone()));
                    }
                }
            }
        }
    }
    found
}

#[test]
fn every_timed_call_names_a_step_in_the_list_and_every_step_is_used() {
    let used = used_ids();
    assert!(!used.is_empty(), "no call site found: the scan is broken");
    for (id, file) in &used {
        assert!(
            step_of(id).is_some(),
            "{} times the step '{id}', which is not in trace_response::STEPS",
            file.display()
        );
    }
    // The start's one figure is written here (`startup_figure`), not timed at a call site.
    for step in STEPS.iter().filter(|s| s.id != FIGURE_ID) {
        assert!(
            used.iter().any(|(id, _)| id == step.id),
            "the step '{}' is in the list but no call site times it",
            step.id
        );
    }
}

#[test]
fn the_list_has_no_id_twice_and_every_part_has_a_step() {
    for (i, a) in STEPS.iter().enumerate() {
        assert!(
            STEPS[i + 1..].iter().all(|b| b.id != a.id),
            "{} twice",
            a.id
        );
    }
    for part in Part::ALL {
        assert!(STEPS.iter().any(|s| s.part == part), "{part:?} has no step");
    }
}

// --- where a freeze is stuck (samples of the window thread) ---

struct FakeSampler {
    /// The frames of each call, in order; the last repeats.
    script: Vec<Result<Vec<String>, String>>,
    calls: std::sync::atomic::AtomicUsize,
}

impl FakeSampler {
    fn new(script: Vec<Result<Vec<String>, String>>) -> Self {
        Self {
            script,
            calls: std::sync::atomic::AtomicUsize::new(0),
        }
    }

    fn same(frames: &[&str]) -> Self {
        Self::new(vec![Ok(frames.iter().map(|f| (*f).to_owned()).collect())])
    }

    fn calls(&self) -> usize {
        self.calls.load(std::sync::atomic::Ordering::SeqCst)
    }
}

impl Sampler for FakeSampler {
    fn sample(&self) -> Result<Vec<String>, String> {
        let at = self.calls.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        self.script[at.min(self.script.len() - 1)].clone()
    }

    fn program(&self) -> String {
        "version 9.9, build ABC".to_owned()
    }
}

/// A frozen window: a beat, then one poster tick plus sample every 250 ms, `ticks` times.
fn freeze_for(t: &Tracer, clock: &VirtualClock, sampler: &FakeSampler, ticks: u32) {
    t.response_beat();
    t.response_poster_tick();
    for _ in 0..ticks {
        wait(clock, 250);
        t.response_poster_tick();
        t.response_poster_sample(sampler);
    }
}

#[test]
fn no_sample_is_taken_while_the_window_answers_or_under_500_ms() {
    let (t, clock) = traced();
    let sampler = FakeSampler::same(&["a.exe+0x1"]);
    freeze_for(&t, &clock, &sampler, 1); // 250 ms
    wait(&clock, 100);
    t.response_poster_tick();
    t.response_poster_sample(&sampler); // 350 ms
    assert_eq!(sampler.calls(), 0);
    // Answering beats keep it at zero.
    for _ in 0..10 {
        t.response_beat();
        wait(&clock, 250);
        t.response_poster_tick();
        t.response_poster_sample(&sampler);
    }
    assert_eq!(sampler.calls(), 0);
}

#[test]
fn a_freeze_takes_samples_and_writes_equal_ones_once_after_it() {
    let (t, clock) = traced();
    let sampler = FakeSampler::new(vec![
        Ok(vec!["a.exe+0x1".into(), "b.dll+0x2".into()]),
        Ok(vec!["a.exe+0x1".into(), "b.dll+0x2".into()]),
        Ok(vec!["a.exe+0x9".into()]),
    ]);
    freeze_for(&t, &clock, &sampler, 6); // silent 250..1500 ms: samples at 500, 750, 1000, 1250, 1500
    assert_eq!(sampler.calls(), 5);
    assert!(
        lines(&t).is_empty(),
        "nothing is written while it lasts: {:?}",
        lines(&t)
    );
    assert!(
        !t.response_pending_freeze().is_empty(),
        "the dump can read what was sampled so far"
    );
    t.response_beat();
    assert_eq!(
        lines(&t),
        [
            "Not responding for 1500 ms. No timed step ran in it, and none came before.",
            "    Where it was stuck is in trace.log and in Save Diagnostics.",
        ]
    );
    let got = file(&t);
    assert_eq!(
        got,
        [
            "Not responding for 1500 ms. No timed step ran in it, and none came before.",
            "    Where the window thread was (ms after it last answered; program version 9.9, build ABC):",
            "    Sample (2 times, from 500 ms to 750 ms):",
            "        a.exe+0x1",
            "        b.dll+0x2",
            "    Sample (3 times, from 1000 ms to 1500 ms):",
            "        a.exe+0x9",
        ]
    );
    assert!(t.response_pending_freeze().is_empty(), "the freeze is over");
}

#[test]
fn a_late_poster_takes_no_sample_and_the_entry_is_not_written() {
    let (t, clock) = traced();
    let sampler = FakeSampler::same(&["a.exe+0x1"]);
    freeze_for(&t, &clock, &sampler, 3);
    let before = sampler.calls();
    // The PC sleeps: the poster's next tick is 30 s late.
    wait(&clock, 30_000);
    t.response_poster_tick();
    t.response_poster_sample(&sampler);
    assert_eq!(sampler.calls(), before, "no sample after a late poster");
    t.response_beat();
    assert!(lines(&t).is_empty(), "{:?}", lines(&t));
    assert!(t.response_pending_freeze().is_empty());
}

#[test]
fn at_most_twelve_fast_samples_then_one_every_two_seconds_up_to_a_minute() {
    let (t, clock) = traced();
    let sampler = FakeSampler::same(&["a.exe+0x1"]);
    freeze_for(&t, &clock, &sampler, 20); // 5 s of silence
                                          // Samples at 500 ms .. 3250 ms are the 12 fast ones; then 2 s apart: 5250 not yet reached.
    assert_eq!(sampler.calls(), 12);
    for _ in 0..(4 * 70) {
        wait(&clock, 250);
        t.response_poster_tick();
        t.response_poster_sample(&sampler);
    }
    // 12 + one every 2 s between 3.25 s and 60 s: (60 - 3.25) / 2 = 28 more, no more after 60 s.
    let calls = sampler.calls();
    assert!((12 + 27..=12 + 29).contains(&calls), "{calls}");
    let now = sampler.calls();
    wait(&clock, 5_000);
    t.response_poster_tick();
    t.response_poster_sample(&sampler);
    assert_eq!(sampler.calls(), now, "none after 60 s");
}

#[test]
fn a_sample_that_fails_is_a_line_not_a_gap_and_frames_are_cut_at_25() {
    let (t, clock) = traced();
    let long: Vec<String> = (0..40).map(|i| format!("a.exe+0x{i:x}")).collect();
    let sampler = FakeSampler::new(vec![Err("SuspendThread failed".into()), Ok(long)]);
    freeze_for(&t, &clock, &sampler, 3);
    t.response_beat();
    let got = file(&t);
    assert!(
        got.iter()
            .any(|l| l == "        not available (SuspendThread failed)"),
        "{got:?}"
    );
    assert!(got.iter().any(|l| l == "        a.exe+0x18"), "{got:?}");
    assert!(!got.iter().any(|l| l == "        a.exe+0x19"), "{got:?}");
}

#[test]
fn a_freeze_that_never_ends_is_written_when_the_program_ends() {
    let (t, clock) = traced();
    let sampler = FakeSampler::same(&["a.exe+0x1"]);
    // Quitting right after a short stall is no entry.
    freeze_for(&t, &clock, &sampler, 4);
    t.response_exit_freeze();
    assert!(lines(&t).is_empty(), "{:?}", lines(&t));
    freeze_for(&t, &clock, &sampler, 20);
    // The short stall's own line (its samples went with the exit above).
    let before = file(&t).len();
    t.response_exit_freeze();
    let got = file(&t).split_off(before);
    assert_eq!(
        got[0],
        "The program ended while the window thread had not answered for 5000 ms."
    );
    assert!(got.iter().any(|l| l == "        a.exe+0x1"), "{got:?}");
    // Written once.
    t.response_exit_freeze();
    assert_eq!(file(&t).len(), before + got.len());
}

#[test]
fn a_second_freeze_does_not_inherit_the_samples_of_the_first() {
    let (t, clock) = traced();
    let first = FakeSampler::same(&["first.exe+0x1"]);
    freeze_for(&t, &clock, &first, 3);
    t.response_beat();
    let second = FakeSampler::same(&["second.exe+0x2"]);
    for _ in 0..3 {
        wait(&clock, 250);
        t.response_poster_tick();
        t.response_poster_sample(&second);
    }
    t.response_beat();
    let got = file(&t);
    let later: Vec<_> = got.iter().skip_while(|l| !l.contains("second")).collect();
    assert!(!later.is_empty());
    assert_eq!(got.iter().filter(|l| l.contains("first.exe")).count(), 1);
    assert_eq!(got.iter().filter(|l| l.contains("second.exe")).count(), 1);
}

/// A sampler that takes `ms` on the (virtual) clock for every sample.
struct SlowSampler {
    clock: VirtualClock,
    ms: u64,
}

impl Sampler for SlowSampler {
    fn sample(&self) -> Result<Vec<String>, String> {
        self.clock.step(Duration::from_millis(self.ms));
        Ok(vec!["a.exe+0x1".into()])
    }

    fn program(&self) -> String {
        "p".to_owned()
    }
}

#[test]
fn time_spent_sampling_is_not_a_late_poster_but_a_real_sleep_is() {
    let (t, clock) = traced();
    let slow = SlowSampler {
        clock: clock.clone(),
        ms: 300,
    };
    t.response_beat();
    t.response_poster_tick();
    for _ in 0..12 {
        wait(&clock, 250);
        t.response_poster_tick();
        t.response_poster_sample(&slow);
    }
    t.response_beat();
    let got = file(&t);
    assert!(got[0].starts_with("Not responding for "), "{got:?}");
    assert!(
        got.iter().any(|l| l == "        a.exe+0x1"),
        "samples kept: {got:?}"
    );
    // A real sleep during a freeze still gives nothing.
    t.response_poster_tick();
    wait(&clock, 250);
    t.response_poster_tick();
    t.response_poster_sample(&slow);
    wait(&clock, 30_000);
    t.response_poster_tick();
    t.response_poster_sample(&slow);
    let before = lines(&t).len();
    t.response_beat();
    assert_eq!(lines(&t).len(), before, "{:?}", lines(&t));
}

#[test]
fn a_slow_window_opening_names_the_window_and_its_slow_part() {
    let (t, clock) = tracer();
    t.set_enabled(true);
    t.set_response_all(true);
    t.timed_detail("window.open", "Device Library", || {
        wait(&clock, 20);
        t.timed("window.compile", || wait(&clock, 30));
        t.timed("window.create", || {
            t.timed("list.library", || wait(&clock, 1500));
        });
    });
    assert_eq!(
        lines(&t),
        [
            "Open a window: Device Library: 1550 ms",
            "    Create the window and run its start-up code: 1500 ms",
            "        Build the Device Library's list: 1500 ms",
            "    Load the window's QML file: 30 ms",
            "    Not covered by a step: 20 ms",
        ]
    );
}

#[test]
fn the_same_step_for_another_window_is_a_part_of_its_own() {
    let (t, clock) = tracer();
    t.set_enabled(true);
    t.set_response_all(true);
    t.timed("start.build_app", || {
        t.timed_detail("window.open", "History", || wait(&clock, 60));
        t.timed_detail("window.open", "Health", || wait(&clock, 70));
        t.timed_detail("window.open", "Health", || wait(&clock, 10));
    });
    assert_eq!(
        lines(&t),
        [
            "Build the program, its engine and its main window: 140 ms",
            "    Open a window: Health: 80 ms (2 times)",
            "    Open a window: History: 60 ms",
        ]
    );
}

#[test]
fn a_window_waits_for_its_own_first_frame_by_name() {
    let (t, clock) = tracer();
    t.set_enabled(true);
    t.set_response_all(true);
    t.response().mark_detail("window.first_frame", "Health");
    wait(&clock, 50);
    t.response().mark_detail("window.first_frame", "History");
    wait(&clock, 250);
    // The Health window never paints (closed): its mark is given up, History's ends.
    t.response()
        .drop_mark_detail("window.first_frame", "Health");
    t.response()
        .since_detail(&t, "window.first_frame", "Health");
    t.response()
        .since_detail(&t, "window.first_frame", "History");
    assert_eq!(lines(&t), ["First paint of a window: History: 250 ms"]);
}

#[test]
fn a_slow_profile_load_shows_its_read_parse_adopt_and_recovery_check() {
    let (t, clock) = tracer();
    t.set_enabled(true);
    t.set_response_all(true);
    t.timed("profile.load", || {
        t.timed("profile.read", || {
            t.timed("profile.read_file", || wait(&clock, 40));
            t.timed("profile.parse", || wait(&clock, 900));
        });
        t.timed("profile.adopt", || wait(&clock, 30));
        t.timed("profile.recovery_check", || wait(&clock, 120));
    });
    assert_eq!(
        lines(&t),
        [
            "Load a profile: 1090 ms",
            "    Read the profile file into a new profile: 940 ms",
            "        Read the profile's text: 900 ms",
            "        Read the profile's file: 40 ms",
            "    Look for an unsaved copy of the profile: 120 ms",
            "    Make the loaded profile the open one: 30 ms",
        ]
    );
}

#[test]
fn a_slow_run_start_on_the_input_thread_is_its_own_line_with_its_parts() {
    let (t, clock) = tracer();
    t.set_enabled(true);
    t.set_response_all(true);
    std::thread::scope(|scope| {
        scope.spawn(|| {
            t.timed("run.start", || {
                t.timed("run.scripts_load", || wait(&clock, 2000));
                t.timed("run.build", || wait(&clock, 300));
                t.timed("run.open_outputs", || wait(&clock, 700));
                t.timed("run.initial_values", || wait(&clock, 5));
            });
        });
    });
    assert_eq!(
        lines(&t),
        [
            "Start the profile: 3005 ms",
            "    Load the scripts for the profile: 2000 ms",
            "    Open the output devices for the profile: 700 ms",
            "    Build the profile's wiring: 300 ms",
            "    Write the vJoy initial values: 5 ms",
        ]
    );
}

fn qml(name: &str) -> String {
    let path = crates()
        .parent()
        .unwrap()
        .parent()
        .unwrap()
        .join("qml")
        .join(name);
    std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

/// The main window's source: the parts that hold its window openers first, then the window.
fn main_qml() -> String {
    ["MainWindows.qml", "MainGoTo.qml", "Main.qml"]
        .map(qml)
        .join("\n")
}

/// The text of `function name(` up to the next function of the same indent.
fn body_of<'a>(text: &'a str, name: &str, indent: &str) -> &'a str {
    let head = format!("{indent}function {name}(");
    let at = text
        .find(&head)
        .unwrap_or_else(|| panic!("function {name} not found"));
    let rest = &text[at + head.len()..];
    let end = rest
        .find(&format!("\n{indent}function "))
        .unwrap_or(rest.len());
    &rest[..end]
}

#[test]
fn every_command_that_opens_a_window_goes_through_the_timed_owner() {
    let helpers = qml("helpers.js");
    let main = main_qml();
    // The owner: every tool window is made by createHere, which times it.
    assert!(body_of(&helpers, "createComponent", "").contains("makeToolWindow"));
    assert!(body_of(&main, "makeToolWindow", "    ").contains("Helpers.createHere("));
    let owner = body_of(&helpers, "createHere", "");
    assert!(
        owner.contains("responseBegin(\"window.open\""),
        "createHere is not timed"
    );
    assert!(owner.contains("responseMark(\"window.first_frame\""));
    // The one window Main.qml makes itself is timed the same way.
    let setup = body_of(&main, "openConfigureModule", "    ");
    assert!(setup.contains("responseBegin(\"window.open\""));

    // What a command may call to open its window, and the owner each reaches.
    let openers: [(&str, &str); 10] = [
        ("openTool", "Helpers.createComponent("),
        ("openToolWith", "Helpers.createComponent("),
        ("openDeviceLibrary", "DeviceLibraryOpen.openDeviceLibrary("),
        ("openConfigureModule", "responseBegin(\"window.open\""),
        ("openXboxSetup", "Helpers.createComponent("),
        ("openDrivers", "Helpers.createComponent("),
        ("openSearch", "Helpers.createComponent("),
        ("openBlankDeviceMappingEditor", "Helpers.createComponent("),
        ("openBindingFlowEditor", "Helpers.createHere("),
        ("openActionLibrary", "Helpers.createHere("),
    ];
    for (name, owner) in openers {
        assert!(
            body_of(&main, name, "    ").contains(owner),
            "{name} does not reach the timed owner"
        );
    }
    assert!(
        body_of(&qml("device_library_open.js"), "openDeviceLibrary", "")
            .contains("Helpers.createComponent(")
    );

    // Every command marked `window: true` calls one of them.
    let commands = qml("main_commands.js");
    let mut seen = 0;
    for entry in commands.split("{ id: \"").skip(1) {
        let id = &entry[..entry.find('"').unwrap()];
        let this = entry.split("\n        { id: ").next().unwrap();
        if !this.contains("window: true") {
            continue;
        }
        seen += 1;
        assert!(
            openers
                .iter()
                .any(|(name, _)| this.contains(&format!("{name}("))),
            "the window command {id} opens its window by a call that is not timed"
        );
    }
    assert!(
        seen >= 15,
        "the command list was not read ({seen} window commands)"
    );
}

#[test]
fn no_other_code_makes_a_tool_window_by_itself() {
    // A window made anywhere but createHere (helpers.js) and Main.qml's Module Setup would not
    // be timed. A yes/no box (confirm.js) is not a tool window.
    let mut files = Vec::new();
    sources(
        &crates().parent().unwrap().parent().unwrap().join("qml"),
        &mut files,
    );
    for file in files {
        let name = file.file_name().unwrap().to_string_lossy().into_owned();
        if matches!(
            name.as_str(),
            "helpers.js" | "Main.qml" | "MainWindows.qml" | "confirm.js"
        ) {
            continue;
        }
        let text = std::fs::read_to_string(&file).unwrap();
        for part in text.split("Qt.createComponent(").skip(1) {
            let arg: String = part.chars().take(80).collect();
            let window = ["\"Dialog", "\"Window"].iter().any(|p| arg.starts_with(p));
            assert!(!window, "{name} makes a window itself: {arg}");
        }
    }
    let main = qml("Main.qml");
    assert_eq!(
        qml("MainWindows.qml")
            .matches("Qt.createComponent(\"Dialog")
            .count(),
        1
    );
    // Main.qml itself makes none now: Module Setup's window is made in MainWindows.qml.
    assert_eq!(main.matches("Qt.createComponent(\"Dialog").count(), 0);
}

mod control_line;
mod going_on;
mod new_ticks;
