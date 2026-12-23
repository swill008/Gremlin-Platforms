// SPDX-License-Identifier: GPL-3.0-only

use super::*;

fn t(millis: u64) -> Duration {
    Duration::from_millis(millis)
}

fn window_open(opens: &mut Opens, name: &str) -> Option<(String, String)> {
    opens.apply(Event::Mark(COMMAND, name), t(1000));
    opens.apply(Event::Since(COMMAND, name), t(1040));
    opens.apply(Event::Begin(CREATE, name), t(1040));
    opens.apply(Event::End(CREATE), t(1560));
    opens.apply(Event::Mark(FIRST_FRAME, name), t(1560));
    opens.apply(Event::Since(FIRST_FRAME, name), t(1812))
}

// 01 S229. Fails on the old code: a window open wrote no open-step split (the module did not
// exist, so the test does not compile on the old code).
#[test]
fn a_window_open_gives_one_line_with_the_open_steps() {
    let mut opens = Opens::default();
    assert_eq!(
        window_open(&mut opens, "Device Mapping Editor"),
        Some((
            "Device Mapping Editor".to_owned(),
            "opened in 812 ms · command to component 40 ms · window made 520 ms · \
             first frame 252 ms"
                .to_owned()
        ))
    );
    assert_eq!(opens.waiting(), 0);
}

// Only the first frame ends an open: no other event writes a line.
#[test]
fn nothing_is_written_before_the_first_frame() {
    let mut opens = Opens::default();
    assert!(opens.apply(Event::Mark(COMMAND, "Options"), t(0)).is_none());
    assert!(opens
        .apply(Event::Since(COMMAND, "Options"), t(30))
        .is_none());
    assert!(opens
        .apply(Event::Begin(CREATE, "Options"), t(30))
        .is_none());
    assert!(opens.apply(Event::End(CREATE), t(90)).is_none());
    assert!(opens
        .apply(Event::Mark(FIRST_FRAME, "Options"), t(90))
        .is_none());
}

// A page makes no window: that step is left out, and a page with no command seen still has a line.
#[test]
fn a_page_leaves_out_the_window_made_step() {
    let mut opens = Opens::default();
    opens.apply(Event::Mark(COMMAND, "Home page"), t(0));
    opens.apply(Event::Since(COMMAND, "Home page"), t(12));
    opens.apply(Event::Mark(FIRST_FRAME, "Home page"), t(12));
    let line = opens.apply(Event::Since(FIRST_FRAME, "Home page"), t(40));
    assert_eq!(
        line,
        Some((
            "Home page".to_owned(),
            "opened in 40 ms · command to component 12 ms · first frame 28 ms".to_owned()
        ))
    );
    opens.apply(Event::Mark(FIRST_FRAME, "Bindings page"), t(100));
    let line = opens.apply(Event::Since(FIRST_FRAME, "Bindings page"), t(130));
    assert_eq!(
        line,
        Some((
            "Bindings page".to_owned(),
            "opened in 30 ms · first frame 30 ms".to_owned()
        ))
    );
}

// A window that never paints (closed, hidden, failed) is given up and writes nothing later.
#[test]
fn a_dropped_open_writes_nothing() {
    let mut opens = Opens::default();
    opens.apply(Event::Mark(COMMAND, "Options"), t(0));
    opens.apply(Event::Mark(FIRST_FRAME, "Options"), t(10));
    opens.apply(Event::Drop(FIRST_FRAME, "Options"), t(20));
    assert_eq!(opens.waiting(), 0);
    assert!(opens
        .apply(Event::Since(FIRST_FRAME, "Options"), t(30))
        .is_none());
}

// A drop of another step's id is not an open's.
#[test]
fn a_drop_of_another_step_is_ignored() {
    let mut opens = Opens::default();
    opens.apply(Event::Mark(COMMAND, "Options"), t(0));
    opens.apply(Event::Drop("window.first_frame", "Options"), t(5));
    assert_eq!(opens.waiting(), 1);
}

// Opens that never end cannot grow the list; the same name again starts over.
#[test]
fn opens_that_never_end_are_capped() {
    let mut opens = Opens::default();
    for n in 0..20 {
        opens.apply(Event::Mark(COMMAND, &format!("W{n}")), t(n));
    }
    assert_eq!(opens.waiting(), OPEN_MAX);
    opens.apply(Event::Mark(COMMAND, "W19"), t(50));
    assert_eq!(opens.waiting(), OPEN_MAX);
}

#[test]
fn only_the_three_open_steps_are_open_steps() {
    assert!(is_open_step("open.command"));
    assert!(is_open_step("open.create"));
    assert!(is_open_step("open.first_frame"));
    assert!(!is_open_step("window.open"));
}
