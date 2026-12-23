// SPDX-License-Identifier: GPL-3.0-only

//! The Redraws row's counts (01 S226, 13 S146) over a real tracer on a virtual clock. Every
//! test fails on the old code: there was no Redraws row, no frame counting and no FRAMES line.

use std::time::{Duration, UNIX_EPOCH};

use time::UtcOffset;

use super::*;
use crate::clock::VirtualClock;
use crate::trace::{Line, FRAMES};

struct Rig {
    clock: VirtualClock,
    tracer: Tracer,
    frames: Frames,
}

/// Tracing on and, with `selected`, the Redraws row; the clock starts on a whole second.
fn rig(ticked: bool) -> Rig {
    let clock = VirtualClock::new(
        UNIX_EPOCH + Duration::from_secs(1_766_000_000),
        Duration::from_secs(100),
    );
    let tracer = Tracer::new(Arc::new(clock.clone()), None).with_offset(UtcOffset::UTC);
    tracer.set_enabled(true);
    tracer.set_row(Row::Redraws, ticked);
    let frames = Frames::new(tracer.clone());
    Rig {
        clock,
        tracer,
        frames,
    }
}

impl Rig {
    /// `window` draws `per_second` frames a second (4 ms each) for `seconds` seconds.
    fn draw(&self, window: &str, seconds: u32, per_second: u32) {
        let gap = Duration::from_millis(1000 / u64::from(per_second));
        for _ in 0..seconds * per_second {
            self.frames.frame(window, 4.0);
            self.clock.step(gap);
        }
    }

    fn frame_lines(&self) -> Vec<Line> {
        self.tracer
            .lines()
            .into_iter()
            .filter(|l| l.point == FRAMES)
            .collect()
    }
}

#[test]
fn a_window_redrawing_every_frame_for_6_s_with_no_input_writes_the_loop_warning() {
    let r = rig(true);
    r.draw("Main window", 6, 50);
    let lines = r.frame_lines();
    let warnings: Vec<&Line> = lines.iter().filter(|l| l.warning).collect();
    assert_eq!(warnings.len(), 1, "{lines:?}");
    assert_eq!(warnings[0].control, "Main window");
    assert_eq!(
        warnings[0].detail,
        "drawing without input: 50 frames a second for 5 s (a layout or binding loop?)"
    );
    let seconds: Vec<&Line> = lines.iter().filter(|l| !l.warning).collect();
    assert_eq!(
        seconds.len(),
        6,
        "one FRAMES line per second drawn: {lines:?}"
    );
    assert_eq!(
        seconds[0].detail,
        "50 frames · longest 4.0 ms · pages built 0 · torn down 0"
    );
}

#[test]
fn input_starts_the_loop_watch_again() {
    let r = rig(true);
    r.draw("Options", 3, 50);
    r.frames.input_seen("Options");
    r.draw("Options", 4, 50);
    let lines = r.frame_lines();
    assert!(
        lines.iter().all(|l| !l.warning),
        "never 5 s in a row without input: {lines:?}"
    );
    // Five more seconds with no input do warn.
    r.draw("Options", 5, 50);
    assert_eq!(r.frame_lines().iter().filter(|l| l.warning).count(), 1);
}

#[test]
fn drawing_25_frames_a_second_is_no_loop() {
    let r = rig(true);
    r.draw("Main window", 7, 25);
    let lines = r.frame_lines();
    assert!(lines.iter().all(|l| !l.warning), "{lines:?}");
}

#[test]
fn a_second_of_drawing_writes_one_line_and_an_idle_window_writes_none() {
    let r = rig(true);
    r.frames
        .page_event("Device Mapping Editor", "Bindings", true);
    for _ in 0..10 {
        r.frames.frame("Device Mapping Editor", 12.5);
        r.clock.step(Duration::from_millis(10));
    }
    r.frames.frame("Device Mapping Editor", 21.4);
    // Idle for 10 s: the drawn second's line comes, then nothing.
    r.clock.step(Duration::from_secs(10));
    let lines = r.frame_lines();
    assert_eq!(lines.len(), 1, "{lines:?}");
    assert_eq!(lines[0].control, "Device Mapping Editor");
    assert_eq!(
        lines[0].detail,
        "11 frames · longest 21.4 ms · pages built 1 · torn down 0"
    );
    assert!(!r.frames.timer_running(), "a quiet second stops the timer");
    r.clock.step(Duration::from_secs(10));
    assert_eq!(r.frame_lines().len(), 1, "idle writes no FRAMES line");
}

#[test]
fn unticked_nothing_is_kept_written_or_timed() {
    let r = rig(false);
    r.frames.page_event("Main window", "Profile", true);
    r.draw("Main window", 6, 50);
    r.frames.input_seen("Main window");
    assert!(r.frame_lines().is_empty());
    assert!(!r.frames.timer_running());
    let read = r.frames.counts(None, None);
    assert!(!read.measuring);
    assert!(read.windows.is_empty());
    // Selected with Tracing off is off too.
    let r = rig(true);
    r.tracer.set_enabled(false);
    r.draw("Main window", 2, 50);
    assert!(!r.frames.timer_running());
    r.tracer.set_enabled(true);
    assert!(
        r.frames.counts(None, None).windows.is_empty(),
        "nothing was kept"
    );
}

#[test]
fn counts_answer_the_totals_and_the_seconds_after_a_number() {
    let r = rig(true);
    r.frames.page_event("Main window", "Profile", true);
    r.frames.page_event("Main window", "Profile", false);
    r.draw("Main window", 2, 40);
    r.draw("Options", 1, 40);
    let read = r.frames.counts(None, None);
    assert!(read.measuring);
    assert_eq!(read.next, 3);
    let names: Vec<&str> = read.windows.iter().map(|w| w.window.as_str()).collect();
    assert_eq!(names, ["Main window", "Options"]);
    let main = &read.windows[0];
    assert_eq!(main.frames, 80);
    assert_eq!(main.pages_built, 1);
    assert_eq!(main.pages_torn_down, 1);
    assert_eq!(main.seconds.len(), 2);
    assert_eq!(main.seconds[0].n, 1);
    assert_eq!(main.seconds[0].frames, 40);
    assert_eq!(main.seconds[0].at, "19:33:20.000");
    // Only the seconds after a number, and only the window asked for (any case).
    let later = r.frames.counts(Some("options"), Some(2));
    assert_eq!(later.windows.len(), 1);
    assert_eq!(later.windows[0].window, "Options");
    assert_eq!(later.windows[0].seconds.len(), 1);
    assert_eq!(later.windows[0].seconds[0].n, 3);
    assert!(r
        .frames
        .counts(Some("Input Viewer"), None)
        .windows
        .is_empty());
    let json = serde_json::to_value(&read).unwrap();
    assert_eq!(json["windows"][0]["pages_torn_down"], 1);
    assert_eq!(json["windows"][0]["seconds"][0]["longest_ms"], 4.0);
}

#[test]
fn the_row_going_off_forgets_every_count_and_stops_the_timer() {
    let r = rig(true);
    r.draw("Main window", 1, 40);
    r.frames.frame("Main window", 3.0);
    assert!(r.frames.timer_running());
    r.tracer.set_row(Row::Redraws, false);
    r.frames.forget();
    assert!(!r.frames.timer_running());
    r.tracer.set_row(Row::Redraws, true);
    let read = r.frames.counts(None, None);
    assert!(read.windows.is_empty(), "nothing kept from before");
    assert_eq!(read.next, 1, "the numbers go on");
}

#[test]
fn the_timer_found_off_forgets_by_itself() {
    let r = rig(true);
    r.frames.frame("Main window", 3.0);
    r.tracer.set_enabled(false);
    r.clock.step(Duration::from_secs(2));
    assert!(!r.frames.timer_running());
    r.tracer.set_enabled(true);
    assert!(r.frames.counts(None, None).windows.is_empty());
}
