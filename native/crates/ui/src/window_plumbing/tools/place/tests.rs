// SPDX-License-Identifier: GPL-3.0-only

//! The placement calls over a fake window system with two named screens. Every test fails on the
//! old code: `window.move`, `window.state` and `screens.list` did not exist, and these tests do
//! not compile there (no `place` module).

use std::sync::Mutex;

use gremlin_core::sync::lock;
use serde_json::json;

use super::*;

const PROGRAM: &str = "Gremlin-Platforms";

/// One fake window: its info, its rectangle (x, y, width, height) and its state.
type FakeWin = (WinInfo, (i64, i64, i64, i64), State);

struct Fake {
    wins: Mutex<Vec<FakeWin>>,
    screens: Vec<Screen>,
}

fn screen(name: &str, x: i64, width: i64, height: i64, primary: bool) -> Screen {
    Screen {
        name: name.to_owned(),
        x,
        y: 0,
        width,
        height,
        scale: if primary { 1.0 } else { 1.5 },
        refresh: 60.0,
        primary,
    }
}

fn info(ptr: usize, title: &str, main: bool) -> WinInfo {
    WinInfo {
        ptr,
        title: title.to_owned(),
        visible: true,
        main,
        key: String::new(),
    }
}

/// "Left" 1920x1080 at 0 (primary) and "Right" 2560x1440 at 1920; the main window on the left,
/// Options on the right.
fn fake() -> Fake {
    Fake {
        wins: Mutex::new(vec![
            (info(1, PROGRAM, true), (100, 100, 800, 600), State::Normal),
            (
                info(2, "Options", false),
                (2000, 200, 500, 400),
                State::Normal,
            ),
        ]),
        screens: vec![
            screen("Left", 0, 1920, 1080, true),
            screen("Right", 1920, 2560, 1440, false),
        ],
    }
}

impl PlaceSeam for Fake {
    fn windows(&self) -> Vec<WinInfo> {
        lock(&self.wins)
            .iter()
            .map(|(w, _, state)| WinInfo {
                visible: *state != State::Hidden,
                ..w.clone()
            })
            .collect()
    }
    fn screens(&self) -> Vec<Screen> {
        self.screens.clone()
    }
    fn geometry(&self, window: usize) -> Option<(i64, i64, i64, i64)> {
        lock(&self.wins)
            .iter()
            .find(|(w, _, _)| w.ptr == window)
            .map(|(_, g, _)| *g)
    }
    fn move_to(&self, window: usize, x: i64, y: i64) -> bool {
        let mut wins = lock(&self.wins);
        match wins.iter_mut().find(|(w, _, _)| w.ptr == window) {
            Some((_, g, _)) => {
                g.0 = x;
                g.1 = y;
                true
            }
            None => false,
        }
    }
    fn set_state(&self, window: usize, state: State) -> bool {
        let mut wins = lock(&self.wins);
        match wins.iter_mut().find(|(w, _, _)| w.ptr == window) {
            Some((_, _, s)) => {
                *s = state;
                true
            }
            None => false,
        }
    }
}

fn run(f: &Fake, name: &str, args: serde_json::Value) -> Result<Done, CallError> {
    call(f, name, &args, PROGRAM)
}

#[test]
fn move_to_a_named_screen_centres_the_window_there() {
    let f = fake();
    let done = run(
        &f,
        "window.move",
        json!({"window": "options", "screen": "left"}),
    )
    .unwrap();
    // 500x400 centred on 1920x1080.
    assert_eq!(
        done.result,
        json!({"window": "Options", "x": 710, "y": 340, "screen": "Left"})
    );
    assert_eq!(f.geometry(2), Some((710, 340, 500, 400)));
    assert_eq!(
        done.log.as_deref(),
        Some("Moved 'Options' to 710, 340 on Left")
    );
}

#[test]
fn a_position_off_every_screen_is_kept_on_a_screen() {
    let f = fake();
    let done = run(
        &f,
        "window.move",
        json!({"window": "Options", "x": 99999, "y": -5000}),
    )
    .unwrap();
    // The nearest screen is the right one: 500x400 at its top-right corner.
    assert_eq!(
        done.result,
        json!({"window": "Options", "x": 3980, "y": 0, "screen": "Right"})
    );
    let done = run(
        &f,
        "window.move",
        json!({"window": "Options", "x": -900, "y": 5000}),
    )
    .unwrap();
    assert_eq!(
        done.result,
        json!({"window": "Options", "x": 0, "y": 680, "screen": "Left"})
    );
}

#[test]
fn a_position_inside_a_screen_is_kept_as_given() {
    let f = fake();
    let done = run(
        &f,
        "window.move",
        json!({"window": "Options", "x": 300, "y": 120}),
    )
    .unwrap();
    assert_eq!(
        done.result,
        json!({"window": "Options", "x": 300, "y": 120, "screen": "Left"})
    );
}

#[test]
fn a_window_larger_than_the_screen_sits_at_its_top_left() {
    let f = fake();
    lock(&f.wins)[1].1 = (0, 0, 5000, 3000);
    let done = run(
        &f,
        "window.move",
        json!({"window": "Options", "screen": "Right"}),
    )
    .unwrap();
    assert_eq!(done.result["x"], 1920);
    assert_eq!(done.result["y"], 0);
}

#[test]
fn move_needs_one_form_with_both_numbers() {
    let f = fake();
    for args in [
        json!({"window": "Options"}),
        json!({"window": "Options", "x": 5}),
        json!({"window": "Options", "y": 5}),
        json!({"window": "Options", "x": 5, "y": 5, "screen": "Left"}),
        json!({"window": "Options", "x": 1.5, "y": 5}),
        json!({"window": "Options", "screen": ""}),
    ] {
        let e = run(&f, "window.move", args.clone()).unwrap_err();
        assert_eq!(e.code, "bad_args", "{args}");
    }
    // Nothing moved.
    assert_eq!(f.geometry(2), Some((2000, 200, 500, 400)));
}

#[test]
fn an_unknown_screen_or_window_is_not_found() {
    let f = fake();
    let e = run(
        &f,
        "window.move",
        json!({"window": "Options", "screen": "Top"}),
    )
    .unwrap_err();
    assert_eq!(e.code, "not_found");
    assert!(e.text.contains("Left, Right"), "{}", e.text);
    let e = run(
        &f,
        "window.move",
        json!({"window": "Notepad", "screen": "Left"}),
    )
    .unwrap_err();
    assert_eq!(e.code, "not_found");
    let e = run(
        &f,
        "window.state",
        json!({"window": "Notepad", "state": "normal"}),
    )
    .unwrap_err();
    assert_eq!(e.code, "not_found");
}

#[test]
fn hidden_on_the_main_window_is_refused_with_the_reason() {
    let f = fake();
    let e = run(
        &f,
        "window.state",
        json!({"window": PROGRAM, "state": "hidden"}),
    )
    .unwrap_err();
    assert_eq!(e.code, "refused");
    assert_eq!(e.text, MAIN_HIDDEN_REFUSAL);
    assert!(e.text.contains("bring it back"));
    assert_eq!(lock(&f.wins)[0].2, State::Normal);
}

#[test]
fn state_sets_every_state_on_another_window_and_the_main_one_but_hidden() {
    let f = fake();
    for state in ["minimized", "maximized", "hidden", "normal"] {
        let done = run(
            &f,
            "window.state",
            json!({"window": "Options", "state": state}),
        )
        .unwrap();
        assert_eq!(done.result, json!({"window": "Options", "state": state}));
        assert_eq!(lock(&f.wins)[1].2, State::from_name(state).unwrap());
    }
    let done = run(
        &f,
        "window.state",
        json!({"window": PROGRAM, "state": "maximized"}),
    )
    .unwrap();
    assert_eq!(done.result["state"], "maximized");
    let e = run(
        &f,
        "window.state",
        json!({"window": "Options", "state": "fullscreen"}),
    )
    .unwrap_err();
    assert_eq!(e.code, "bad_args");
}

#[test]
fn screens_list_matches_the_screens_and_puts_each_window_on_its_screen() {
    let f = fake();
    let done = run(&f, "screens.list", json!({})).unwrap();
    assert_eq!(
        done.result,
        json!({"screens": [
            {"name": "Left", "x": 0, "y": 0, "width": 1920, "height": 1080, "scale": 1.0,
             "refresh": 60.0, "primary": true, "windows": [PROGRAM]},
            {"name": "Right", "x": 1920, "y": 0, "width": 2560, "height": 1440, "scale": 1.5,
             "refresh": 60.0, "primary": false, "windows": ["Options"]},
        ]})
    );
    assert!(done.log.is_none());
    // A hidden window is on no screen's list; moving one changes the lists.
    run(
        &f,
        "window.state",
        json!({"window": "Options", "state": "hidden"}),
    )
    .unwrap();
    assert_eq!(screens_value(&f)["screens"][1]["windows"], json!([]));
}

#[test]
fn states_have_their_codes_and_names() {
    for name in STATES {
        assert_eq!(State::from_name(name).unwrap().name(), name);
    }
    let codes: Vec<i32> = STATES
        .iter()
        .map(|n| State::from_name(n).unwrap().code())
        .collect();
    assert_eq!(codes, vec![1, 2, 3, 0]);
}
