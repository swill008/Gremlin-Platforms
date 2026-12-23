// SPDX-License-Identifier: GPL-3.0-only

//! A freeze that never ends is in trace.log while it lasts (decision 24, 01 S205): the beat
//! poster writes it, never the frozen window thread, and never waiting on a lock that thread
//! may hold. All of these fail on the old code, which wrote a freeze only when the window
//! thread answered again.

use super::*;

/// The window thread's last answer, then `ms` of silence, one poster tick (and sample) every
/// 250 ms.
fn silent_for(t: &Tracer, clock: &VirtualClock, sampler: &FakeSampler, ms: u64) {
    for _ in 0..ms / 250 {
        wait(clock, 250);
        t.response_poster_tick();
        t.response_poster_sample(sampler);
    }
}

/// [`file`], or nothing when trace.log was never written.
fn written(t: &Tracer) -> Vec<String> {
    t.file_sync();
    match t.file_path() {
        Some(path) if path.exists() => file(t),
        _ => Vec::new(),
    }
}

fn started() -> (Tracer, VirtualClock, FakeSampler) {
    let (t, clock) = traced();
    let sampler = FakeSampler::same(&["a.exe+0x1", "b.dll+0x2"]);
    t.response_beat();
    t.response_poster_tick();
    (t, clock, sampler)
}

#[test]
fn a_freeze_that_never_ends_is_in_trace_log_once_it_has_lasted_three_seconds() {
    let (t, clock, sampler) = started();
    silent_for(&t, &clock, &sampler, 2_750);
    assert!(file(&t).is_empty(), "not yet: {:?}", file(&t));
    silent_for(&t, &clock, &sampler, 250); // 3000 ms
    let got = file(&t);
    assert_eq!(
        got[0],
        "Not responding for 3000 ms so far, and it has not answered yet. \
         No timed step ran in it, and none came before."
    );
    assert!(got.iter().any(|l| l == "        a.exe+0x1"), "{got:?}");
    assert_eq!(
        lines(&t).last().unwrap(),
        "    Where it was stuck is in trace.log and in Save Diagnostics."
    );
}

#[test]
fn it_goes_on_with_short_lines_at_growing_intervals_and_no_more() {
    let (t, clock, sampler) = started();
    silent_for(&t, &clock, &sampler, 100_000);
    let texts: Vec<String> = file(&t)
        .into_iter()
        .filter(|l| l.starts_with("Not responding") || l.starts_with("Still"))
        .collect();
    // 3 s, then when the silence has doubled: 6, 12, 24, 48 and 96 s.
    assert_eq!(texts.len(), 6, "{texts:?}");
    assert_eq!(texts[1], "Still not responding after 6000 ms.");
    assert_eq!(texts[5], "Still not responding after 96000 ms.");
    // The samples came once, with the first line.
    assert_eq!(file(&t).iter().filter(|l| l.contains("Sample")).count(), 1);
}

#[test]
fn the_normal_line_still_comes_when_the_window_answers() {
    let (t, clock, sampler) = started();
    silent_for(&t, &clock, &sampler, 4_000);
    t.response_beat();
    let got = file(&t);
    assert!(
        got.iter()
            .any(|l| l.starts_with("Not responding for 4000 ms. ")),
        "{got:?}"
    );
    // Nothing more once it answers, and a later short stall is its own matter.
    let before = got.len();
    silent_for(&t, &clock, &sampler, 250);
    t.response_beat();
    assert_eq!(file(&t).len(), before);
}

#[test]
fn nothing_is_written_when_tracing_is_off_or_no_part_is_ticked() {
    for how in 0..2 {
        let (t, clock) = traced();
        if how == 0 {
            t.set_enabled(false);
        } else {
            t.set_response_all(false);
        }
        let sampler = FakeSampler::same(&["a.exe+0x1"]);
        t.response_beat();
        t.response_poster_tick();
        silent_for(&t, &clock, &sampler, 30_000);
        assert!(lines(&t).is_empty(), "{how}: {:?}", lines(&t));
        assert!(written(&t).is_empty(), "{how}");
        assert_eq!(sampler.calls(), 0, "{how}");
    }
}

#[test]
fn a_busy_trace_state_is_not_waited_for_and_the_line_comes_on_the_next_free_tick() {
    let (t, clock, sampler) = started();
    silent_for(&t, &clock, &sampler, 2_750);
    // The window thread holds the trace's state (it is stuck inside it): the poster's tick
    // returns instead of waiting, and writes nothing.
    t.with_state_held(|| {
        wait(&clock, 250);
        t.response_poster_tick();
        t.response_poster_sample(&sampler);
        wait(&clock, 250);
        t.response_poster_tick();
        t.response_poster_sample(&sampler);
    });
    assert!(file(&t).is_empty());
    silent_for(&t, &clock, &sampler, 250);
    let got = file(&t);
    assert!(
        got[0].starts_with("Not responding for 3500 ms so far"),
        "{got:?}"
    );
}

#[test]
fn a_late_poster_writes_no_line_for_a_sleep() {
    let (t, clock, sampler) = started();
    silent_for(&t, &clock, &sampler, 1_000);
    wait(&clock, 30_000);
    t.response_poster_tick();
    t.response_poster_sample(&sampler);
    silent_for(&t, &clock, &sampler, 5_000);
    assert!(written(&t).is_empty(), "{:?}", written(&t));
}

#[test]
fn the_step_that_ran_before_the_freeze_is_named() {
    let (t, clock, sampler) = started();
    t.timed("window.map_editor_open", || wait(&clock, 20));
    silent_for(&t, &clock, &sampler, 3_000);
    assert!(
        file(&t)[0].contains("The step in it: Open the Device Mapping Editor"),
        "{:?}",
        file(&t)
    );
}
