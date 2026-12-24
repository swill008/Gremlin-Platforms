// SPDX-License-Identifier: GPL-3.0-only

//! The placement calls through the control API over a fake window system with two named screens.
//! Every test fails on the old code: the calls did not exist (`unknown_call`), and these tests do
//! not compile there (no `window_place_calls` module, no `place` rules).

use std::sync::Mutex;

use gremlin_core::clock::SystemClock;
use gremlin_core::sync::lock;
use gremlin_ui::window_plumbing::tools::place::{Screen, State};
use gremlin_ui::window_plumbing::tools::WinInfo;

use super::*;

const PROGRAM: &str = "Gremlin-Platforms";

/// One fake window: its info, its rectangle (x, y, width, height) and its state.
type FakeWin = (WinInfo, (i64, i64, i64, i64), State);

struct Fake {
    wins: Mutex<Vec<FakeWin>>,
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

fn screen(name: &str, x: i64, primary: bool) -> Screen {
    Screen {
        name: name.to_owned(),
        x,
        y: 0,
        width: 1920,
        height: 1080,
        scale: 1.0,
        refresh: 60.0,
        primary,
    }
}

impl PlaceSeam for Fake {
    fn windows(&self) -> Vec<WinInfo> {
        lock(&self.wins).iter().map(|(w, _, _)| w.clone()).collect()
    }
    fn screens(&self) -> Vec<Screen> {
        vec![screen("Left", 0, true), screen("Right", 1920, false)]
    }
    fn geometry(&self, window: usize) -> Option<(i64, i64, i64, i64)> {
        lock(&self.wins)
            .iter()
            .find(|(w, _, _)| w.ptr == window)
            .map(|(_, g, _)| *g)
    }
    fn move_to(&self, window: usize, x: i64, y: i64) -> bool {
        let mut wins = lock(&self.wins);
        wins.iter_mut()
            .find(|(w, _, _)| w.ptr == window)
            .map(|(_, g, _)| {
                g.0 = x;
                g.1 = y;
            })
            .is_some()
    }
    fn set_state(&self, window: usize, state: State) -> bool {
        let mut wins = lock(&self.wins);
        wins.iter_mut()
            .find(|(w, _, _)| w.ptr == window)
            .map(|(_, _, s)| *s = state)
            .is_some()
    }
}

fn api(test_mode: bool) -> (Arc<ControlApi>, Arc<Fake>) {
    let fake = Arc::new(Fake {
        wins: Mutex::new(vec![
            (info(1, PROGRAM, true), (100, 100, 800, 600), State::Normal),
            (
                info(2, "Options", false),
                (2000, 200, 500, 400),
                State::Normal,
            ),
        ]),
    });
    let api = ControlApi::new(Arc::new(SystemClock), || true, "test");
    register(
        &api,
        PROGRAM,
        test_mode,
        Arc::clone(&fake) as Arc<dyn PlaceSeam>,
    );
    (api, fake)
}

#[test]
fn move_to_a_named_screen_moves_the_window_there_in_test_mode() {
    let (api, fake) = api(true);
    let reply = api.dispatch(
        "window.move",
        Some(&json!({"window": "Options", "screen": "Left"})),
    );
    assert_eq!(reply["ok"], true, "{reply}");
    assert_eq!(reply["result"]["screen"], "Left");
    assert_eq!(fake.geometry(2), Some((710, 340, 500, 400)));
}

#[test]
fn outside_test_mode_the_writing_calls_need_confirm_and_move_nothing() {
    let (api, fake) = api(false);
    for (name, args) in [
        (
            "window.move",
            json!({"window": "Options", "screen": "Left"}),
        ),
        (
            "window.state",
            json!({"window": "Options", "state": "minimized"}),
        ),
    ] {
        let reply = api.dispatch(name, Some(&args));
        assert_eq!(reply["ok"], false, "{name}");
        assert_eq!(reply["code"], "refused", "{name}");
        assert!(reply["error"].as_str().unwrap().contains("confirm: true"));
    }
    assert_eq!(fake.geometry(2), Some((2000, 200, 500, 400)));
    assert_eq!(lock(&fake.wins)[1].2, State::Normal);
    // With confirm they run.
    let reply = api.dispatch(
        "window.move",
        Some(&json!({"window": "Options", "screen": "Left", "confirm": true})),
    );
    assert_eq!(reply["ok"], true, "{reply}");
    let reply = api.dispatch(
        "window.state",
        Some(&json!({"window": "Options", "state": "minimized", "confirm": true})),
    );
    assert_eq!(reply["ok"], true, "{reply}");
    assert_eq!(lock(&fake.wins)[1].2, State::Minimized);
}

#[test]
fn a_position_off_every_screen_is_kept_on_a_screen_through_the_call() {
    let (api, _) = api(true);
    let reply = api.dispatch(
        "window.move",
        Some(&json!({"window": "Options", "x": -40000, "y": 40000})),
    );
    assert_eq!(reply["ok"], true, "{reply}");
    assert_eq!(reply["result"]["x"], 0);
    assert_eq!(reply["result"]["y"], 680);
}

#[test]
fn hidden_on_the_main_window_is_refused_even_with_confirm() {
    let (api, fake) = api(false);
    let reply = api.dispatch(
        "window.state",
        Some(&json!({"window": PROGRAM, "state": "hidden", "confirm": true})),
    );
    assert_eq!(reply["code"], "refused");
    assert!(reply["error"].as_str().unwrap().contains("bring it back"));
    assert_eq!(lock(&fake.wins)[0].2, State::Normal);
}

#[test]
fn screens_list_is_a_read_and_matches_the_fake_screens() {
    let (api, fake) = api(false);
    assert!(api.is_read("screens.list"));
    assert!(!api.is_read("window.move"));
    let reply = api.dispatch("screens.list", None);
    assert_eq!(reply["ok"], true, "{reply}");
    let screens = reply["result"]["screens"].as_array().unwrap();
    assert_eq!(screens.len(), 2);
    assert_eq!(screens[0]["name"], "Left");
    assert_eq!(screens[0]["windows"], json!([PROGRAM]));
    assert_eq!(screens[1]["windows"], json!(["Options"]));
    // The facts owner's section is the same answer.
    assert_eq!(place::screens_value(fake.as_ref()), reply["result"]);
}

#[test]
fn bad_arguments_are_bad_args() {
    let (api, _) = api(true);
    for args in [
        json!({"window": "Options"}),
        json!({"window": "Options", "x": 5}),
        json!({"window": "Options", "x": 5, "y": 5, "screen": "Left"}),
    ] {
        let reply = api.dispatch("window.move", Some(&args));
        assert_eq!(reply["code"], "bad_args", "{args}");
    }
    let reply = api.dispatch(
        "window.state",
        Some(&json!({"window": "Options", "state": "big"})),
    );
    assert_eq!(reply["code"], "bad_args");
    let reply = api.dispatch(
        "window.move",
        Some(&json!({"window": "Nope", "screen": "Left"})),
    );
    assert_eq!(reply["code"], "not_found");
}
