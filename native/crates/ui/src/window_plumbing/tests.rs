// SPDX-License-Identifier: GPL-3.0-only

//! The rules against the real old program modules (golden.json, saved answers, kept by hand; first recorded over the old copies in `testdata/`).

use serde_json::Value;

use super::*;

fn golden() -> Value {
    serde_json::from_str(include_str!("testdata/golden.json")).expect("golden.json")
}

fn s(v: &Value) -> &str {
    v.as_str().expect("text")
}

#[test]
fn titles_match_python() {
    let g = golden();
    let t = &g["titles"];
    assert_eq!(s(&t["program"]), titles::PROGRAM);
    let rows = t["format"].as_array().expect("rows");
    assert!(rows.len() > 20);
    for row in rows {
        assert_eq!(
            titles::format_title(s(&row[0]), s(&row[1])),
            s(&row[2]),
            "format_title({:?}, {:?})",
            row[0],
            row[1]
        );
    }
    assert_eq!(
        titles::program_title("1.0.30"),
        "Gremlin-Platforms R2 1.0.30"
    );
}

fn read_of(v: &Value) -> Option<trace::WindowRead> {
    if v.is_null() {
        return None;
    }
    let int = |k: &str| v[k].as_i64().expect(k) as i32;
    Some(trace::WindowRead {
        visible: v["visible"].as_bool().unwrap(),
        visibility: int("visibility"),
        state: int("state"),
        x: int("x"),
        y: int("y"),
        w: int("w"),
        h: int("h"),
        screen: v["screen"]
            .as_array()
            .map(|s| (s[0].as_str().unwrap().to_owned(), s[1].as_f64().unwrap())),
        active: v["active"].as_bool().unwrap(),
        trayed: v["trayed"].as_bool(),
    })
}

#[test]
fn trace_names_match_python() {
    let g = golden();
    let t = &g["trace"];
    for row in t["states"].as_array().unwrap() {
        let flags = row[0].as_i64().unwrap() as i32;
        assert_eq!(trace::state_name(flags), s(&row[1]), "state {flags}");
    }
    for row in t["visibility"].as_array().unwrap() {
        let v = row[0].as_i64().unwrap() as i32;
        assert_eq!(
            trace::visibility_text(v),
            Some(s(&row[1])),
            "visibility {v}"
        );
    }
    assert_eq!(trace::visibility_text(9), None);
    for row in t["screens"].as_array().unwrap() {
        let r = row[0].as_f64().unwrap();
        assert_eq!(trace::screen_text(Some(("S", r))), s(&row[1]), "ratio {r}");
    }
    assert_eq!(trace::screen_text(None), s(&t["screen_none"]));
    assert_eq!(
        trace::screen_place("D", 1920, 1080, -1920, 0),
        s(&t["place"])
    );
}

#[test]
fn trace_state_block_matches_python() {
    let g = golden();
    let blocks = g["trace"]["blocks"].as_array().unwrap();
    assert_eq!(blocks.len(), 15);
    for b in blocks {
        let last = &b["last"];
        let text_of = |k: &str| last[k].as_str().map(str::to_owned);
        let inputs = trace::StateInputs {
            tray_says: b["tray"].as_bool(),
            pages: b["pages"]
                .as_array()
                .unwrap()
                .iter()
                .map(|p| (s(&p[0]).to_owned(), s(&p[1]).to_owned()))
                .collect(),
            room: "?".to_owned(),
            tab: "?".to_owned(),
            displays: text_of("displays"),
            displays_at: text_of("displays_at").unwrap_or_else(|| "None".to_owned()),
            power: text_of("power"),
            power_at: text_of("power_at").unwrap_or_else(|| "None".to_owned()),
            screen_saver: "on, keeping displays off no".to_owned(),
            recent: b["recent"]
                .as_array()
                .unwrap()
                .iter()
                .map(|l| s(l).to_owned())
                .collect(),
            recent_max: b["recent_max"].as_i64().unwrap(),
        };
        let win = read_of(&b["window"]);
        assert_eq!(
            trace::state_text(win.as_ref(), &inputs),
            s(&b["text"]),
            "window {:?} tray {:?}",
            b["window"],
            b["tray"]
        );
    }
}

#[test]
fn trace_active_gate_matches_python() {
    let g = golden();
    for gate in g["trace"]["gates"].as_array().unwrap() {
        let mut rules = trace::ActiveGate::default();
        let mut timer_on = false;
        let mut starts = Vec::new();
        let mut notes = Vec::new();
        for step in gate["steps"].as_array().unwrap() {
            let now = step[1].as_f64().unwrap();
            if s(&step[0]) == "fire" {
                timer_on = false;
                notes.push(rules.line(now, true));
            } else {
                match rules.changed(now, timer_on) {
                    trace::ActiveStep::LineNow => notes.push(rules.line(now, true)),
                    trace::ActiveStep::StartTimer(ms) => {
                        timer_on = true;
                        starts.push(ms);
                    }
                    trace::ActiveStep::Wait => {}
                }
            }
        }
        let want: Vec<String> = gate["notes"]
            .as_array()
            .unwrap()
            .iter()
            .map(|n| {
                assert_eq!(s(&n[0]), trace::MAIN);
                assert_eq!(n[2].as_bool(), Some(false));
                s(&n[1]).to_owned()
            })
            .collect();
        assert_eq!(notes, want, "{:?}", gate["steps"]);
        let want_starts: Vec<i64> = gate["starts"]
            .as_array()
            .unwrap()
            .iter()
            .map(|v| v.as_i64().unwrap())
            .collect();
        assert_eq!(starts, want_starts, "{:?}", gate["steps"]);
    }
}

#[test]
fn py_round_halves_to_even() {
    for (x, want) in [
        (0.5, 0),
        (1.5, 2),
        (2.5, 2),
        (-0.5, 0),
        (-1.5, -2),
        (500.5, 500),
        (499.5, 500),
        (1.4, 1),
        (-2.6, -3),
    ] {
        assert_eq!(trace::py_round(x), want, "{x}");
    }
}

#[test]
fn trace_unreadable_state_block_matches_python() {
    let g = golden();
    let cases = g["trace"]["unreadable"].as_array().unwrap();
    assert_eq!(cases.len(), 2);
    for c in cases {
        let inputs = trace::StateInputs {
            recent: c["recent"]
                .as_array()
                .unwrap()
                .iter()
                .map(|l| s(l).to_owned())
                .collect(),
            recent_max: c["recent_max"].as_i64().unwrap(),
            ..trace::StateInputs::default()
        };
        assert_eq!(
            trace::state_text_unreadable(s(&c["error"]), &inputs),
            s(&c["text"])
        );
    }
}

#[test]
fn window_text_rules_match_python() {
    let g = golden();
    let w = &g["windows"];
    for row in w["plain"].as_array().unwrap() {
        assert_eq!(
            windows::plain(row[0].as_str()),
            s(&row[1]),
            "plain {:?}",
            row[0]
        );
    }
    for row in w["kept"].as_array().unwrap() {
        assert_eq!(
            windows::kept(row[0].as_str(), s(&row[1]), row[2].as_bool().unwrap()),
            row[3].as_bool().unwrap(),
            "kept {row:?}"
        );
    }
}

// ---- The system tray -------------------------------------------

fn n(v: &Value) -> i64 {
    v.as_i64().expect("number")
}

fn b(v: &Value) -> bool {
    v.as_bool().expect("bool")
}

fn texts(v: &Value) -> Vec<String> {
    v.as_array()
        .expect("list")
        .iter()
        .map(|t| s(t).to_owned())
        .collect()
}

#[test]
fn tray_constants_match_python() {
    let g = golden();
    let c = &g["tray"]["consts"];
    assert_eq!(n(&c["WM_TRAY"]), i64::from(tray::WM_TRAY));
    assert_eq!(s(&c["QUIT_REQUEST_NAME"]), tray::QUIT_REQUEST_NAME);
    assert_eq!(n(&c["QUIT_REQUEST_HANDLED"]), tray::QUIT_REQUEST_HANDLED);
    let ids: Vec<i64> = c["ids"].as_array().unwrap().iter().map(n).collect();
    let ours = [
        tray::ID_SHOW,
        tray::ID_TOGGLE,
        tray::ID_QUIT,
        tray::ID_SSM,
        tray::ID_DISPLAYS_OFF,
        tray::ID_START_WITH_WINDOWS,
    ];
    assert_eq!(ids, ours.map(i64::from));
    assert_eq!(n(&c["WM_SHOWWINDOW"]), i64::from(tray::WM_SHOWWINDOW));
    assert_eq!(
        n(&c["WM_WINDOWPOSCHANGED"]),
        i64::from(tray::WM_WINDOWPOSCHANGED)
    );
    assert_eq!(n(&c["SWP_SHOWWINDOW"]), i64::from(tray::SWP_SHOWWINDOW));
    assert_eq!(
        n(&c["WM_POWERBROADCAST"]),
        i64::from(tray::WM_POWERBROADCAST)
    );
    let pbt: Vec<i64> = c["PBT"].as_array().unwrap().iter().map(n).collect();
    assert_eq!(
        pbt,
        [
            tray::PBT_APMSUSPEND,
            tray::PBT_APMRESUMEAUTOMATIC,
            tray::PBT_POWERSETTINGCHANGE
        ]
        .map(|v| v as i64)
    );
    assert_eq!(
        n(&c["NOTIFYICON_VERSION_4"]),
        i64::from(tray::NOTIFYICON_VERSION_4)
    );
}

#[test]
fn tray_coordinates_match_python() {
    let g = golden();
    for row in g["tray"]["coords"].as_array().unwrap() {
        let (x, y) = tray::screen_coordinates(row[0].as_u64().unwrap());
        assert_eq!(
            [i64::from(x), i64::from(y)],
            [n(&row[1][0]), n(&row[1][1])],
            "{row}"
        );
    }
}

#[test]
fn tray_menu_matches_python() {
    let g = golden();
    let menus = g["tray"]["menus"].as_array().unwrap();
    assert_eq!(menus.len(), 64);
    for m in menus {
        let ssm = match s(&m["ssm"]) {
            "missing" => None,
            "on" => Some(true),
            _ => Some(false), // off, or reading it raised
        };
        let items = tray::menu(&tray::MenuState {
            window_visible: b(&m["visible"]),
            ssm,
            gremlin_active: b(&m["active"]),
            start_with_windows_on: b(&m["start_on"]),
        });
        let ours: Vec<Value> = items
            .iter()
            .map(|i| serde_json::json!([i.flags, i.id, i.text]))
            .collect();
        assert_eq!(&Value::Array(ours), &m["items"], "{m}");
    }
}

#[test]
fn tray_commands_and_icon_reports_match_python() {
    let g = golden();
    for row in g["tray"]["commands"].as_array().unwrap() {
        let name = match tray::command(row[0].as_u64().unwrap()) {
            Some(tray::Command::ShowHide) => vec!["_toggle_visibility"],
            Some(tray::Command::RunStop) => vec!["_toggle_run"],
            Some(tray::Command::ScreenSaverMode) => vec!["_toggle_screen_saver_mode"],
            Some(tray::Command::DisplaysOff) => vec!["_turn_displays_off_now"],
            Some(tray::Command::StartWithWindows) => vec!["_toggle_start_with_windows"],
            Some(tray::Command::Quit) => vec!["_quit_gremlin"],
            None => vec![],
        };
        assert_eq!(texts(&row[1]), name, "{row}");
        assert_eq!(n(&row[2]), 0);
        assert!(tray::handles(tray::WM_COMMAND, 0, 0));
    }
    for row in g["tray"]["icon_events"].as_array().unwrap() {
        let seen = row[2].as_array().unwrap();
        match tray::icon_event(n(&row[0])) {
            tray::IconEvent::Restore => {
                assert_eq!(seen.len(), 1, "{row}");
                assert_eq!(s(&seen[0][1]), tray::CAUSE_TRAY_CLICK);
            }
            tray::IconEvent::Menu => {
                let (x, y) = tray::screen_coordinates(row[1].as_u64().unwrap());
                assert_eq!(seen[0], serde_json::json!(["menu", x, y]), "{row}");
            }
            tray::IconEvent::None => assert!(seen.is_empty(), "{row}"),
        }
        assert_eq!(n(&row[3]), 0);
    }
}

#[test]
fn tray_native_filter_matches_python() {
    let g = golden();
    let rows = g["tray"]["filter"].as_array().unwrap();
    assert_eq!(rows.len(), 160);
    for r in rows {
        let message = n(&r["message"]) as u32;
        let lparam: i64 = if r["pos"].is_null() { 0 } else { 0x1000 };
        let flags = r["pos"].as_u64().unwrap_or(0) as u32;
        let seen = tray::filter(
            n(&r["main"]) as u64,
            0x2000,
            n(&r["hwnd"]) as u64,
            message,
            n(&r["wparam"]) as u64,
            lparam,
            flags,
        );
        assert_eq!(seen == tray::FilterSeen::Shown, b(&r["shown"]), "{r}");
        // Never takes a message.
        assert_eq!(r["result"], serde_json::json!([false, 0]));
    }
}

#[test]
fn tray_power_records_match_python() {
    let g = golden();
    for r in g["tray"]["power"].as_array().unwrap() {
        let display = r["display"].as_u64().map(|d| d as u8);
        let note = tray::power_note(r["wparam"].as_u64().unwrap(), display);
        assert_eq!(
            texts(&r["notes"]),
            note.into_iter().collect::<Vec<_>>(),
            "{r}"
        );
        assert_eq!(n(&r["answer"]), 1);
    }
}

/// The flow's handling of one decision (the tray's `sync_tray`), Qt-free.
fn replay_sync(r: &Value) -> (Vec<String>, Vec<String>, bool, bool, String, bool) {
    let state = tray::SyncState {
        shown: b(&r["shown"]),
        qt_shown: b(&r["qt_shown"]),
        icon_present: b(&r["icon"]),
        trayed: b(&r["trayed"]),
        hide_asked: b(&r["asked"]),
        cause: s(&r["cause"]).to_owned(),
        reason: tray::REASON_VISIBILITY.to_owned(),
    };
    let (mut notes, mut warns) = (vec![], vec![]);
    let mut trayed = state.trayed;
    let step = tray::sync(&state);
    if step == tray::SyncStep::NativeShown {
        return (notes, warns, trayed, true, state.cause, state.hide_asked);
    }
    match step {
        tray::SyncStep::Enter(c) => {
            if b(&r["enter_ok"]) {
                trayed = true;
                notes.push(tray::entered_note(&c));
            } else {
                warns.push(tray::enter_failed_warning(&c));
            }
        }
        tray::SyncStep::Leave(c) => {
            if b(&r["leave_ok"]) {
                trayed = false;
                notes.push(tray::left_note(&c));
            } else {
                warns.push(tray::leave_failed_warning(&c));
            }
        }
        tray::SyncStep::Skipped => notes.push(tray::SKIPPED_NOTE.to_owned()),
        _ => {}
    }
    (notes, warns, trayed, false, String::new(), false)
}

#[test]
fn tray_decision_matches_python() {
    let g = golden();
    let rows = g["tray"]["sync"].as_array().unwrap();
    assert_eq!(rows.len(), 256);
    for r in rows {
        let (notes, warns, trayed, native, cause, asked) = replay_sync(r);
        assert_eq!(notes, texts(&r["notes"]), "{r}");
        assert_eq!(warns, texts(&r["warns"]), "{r}");
        assert_eq!(trayed, b(&r["trayed_after"]), "{r}");
        assert_eq!(native, b(&r["native_shown"]), "{r}");
        assert_eq!(cause, s(&r["cause_after"]), "{r}");
        assert_eq!(asked, b(&r["asked_after"]), "{r}");
    }
}

#[test]
fn tray_adoption_matches_python() {
    let g = golden();
    for r in g["tray"]["adopt"].as_array().unwrap() {
        let adopts = tray::adopts(b(&r["shown"]), b(&r["qt_shown"]));
        let set: Vec<i64> = r["set"].as_array().unwrap().iter().map(n).collect();
        if adopts {
            assert_eq!(texts(&r["warns"]), [tray::ADOPT_WARNING], "{r}");
            assert_eq!(
                set,
                [i64::from(tray::adopt_visibility(
                    b(&r["minimized"]),
                    n(&r["last"]) as i32
                ))],
                "{r}"
            );
            assert_eq!(s(&r["cause"]), tray::ADOPT_CAUSE);
        } else {
            assert!(
                set.is_empty() && r["warns"].as_array().unwrap().is_empty(),
                "{r}"
            );
        }
        assert!(!b(&r["queued"]));
    }
}

/// 01 S79, S194 (START-FLASH): the main window is made hidden and placed, and with
/// `--start-minimized` and Minimize to tray it goes to the tray without being shown. Shown again
/// from the tray it must come back as it was placed: maximized when it was placed maximized.
/// Fails on the old code (the tray's mode for a never-shown window was always Windowed, which
/// un-maximizes it); does not compile on it (`placed_mode` is new).
#[test]
fn a_window_given_to_the_tray_hidden_comes_back_as_it_was_placed() {
    assert_eq!(tray::placed_mode(true), tray::MAXIMIZED);
    assert_eq!(tray::placed_mode(false), tray::WINDOWED);
    for maximized in [true, false] {
        assert!(tray::remembered(tray::placed_mode(maximized)));
    }
}

#[test]
fn tray_remembered_visibility_matches_python() {
    let g = golden();
    for r in g["tray"]["modes"].as_array().unwrap() {
        let mode = n(&r[0]) as i32;
        let last = if tray::remembered(mode) {
            mode
        } else {
            tray::WINDOWED
        };
        assert_eq!(i64::from(last), n(&r[1]), "{r}");
        let mut queued = vec!["sync"];
        if mode == tray::MINIMIZED {
            queued.push("hide");
        }
        assert_eq!(texts(&r[2]), queued, "{r}");
    }
}

#[test]
fn tray_start_with_windows_matches_python() {
    let g = golden();
    for r in g["tray"]["start"].as_array().unwrap() {
        let mut logs: Vec<Value> = vec![];
        let mut calls: Vec<Value> = vec![];
        let state = match s(&r["state"]) {
            "raise" => {
                logs.push(serde_json::json!(["warning", tray::START_READ_FAILED]));
                "off"
            }
            other => other,
        };
        match tray::start_action(state) {
            tray::StartAction::OpenSettings => {
                logs.push(serde_json::json!(["info", tray::START_OPENING_SETTINGS]));
                calls.push(serde_json::json!(["open"]));
                if !b(&r["open_ok"]) {
                    logs.push(serde_json::json!(["warning", tray::START_SETTINGS_FAILED]));
                }
            }
            tray::StartAction::Set(on) => {
                logs.push(serde_json::json!(["info", tray::start_set_line(on)]));
                calls.push(serde_json::json!(["set", on]));
                if !b(&r["set_ok"]) {
                    logs.push(serde_json::json!(["warning", tray::START_NOT_APPLIED]));
                }
            }
        }
        assert_eq!(Value::Array(logs), r["logs"], "{r}");
        assert_eq!(Value::Array(calls), r["calls"], "{r}");
    }
}

#[test]
fn tray_screen_saver_items_match_python() {
    let g = golden();
    for r in g["tray"]["ssm"].as_array().unwrap() {
        let fails = b(&r["fails"]);
        let (trace, failed) = if s(&r["which"]) == "toggle" {
            (tray::ssm_trace_line(!b(&r["on"])), tray::SSM_TOGGLE_FAILED)
        } else {
            (
                tray::DISPLAYS_OFF_LINE.to_owned(),
                tray::DISPLAYS_OFF_FAILED,
            )
        };
        assert_eq!(texts(&r["traces"]), [trace], "{r}");
        let logs: Vec<&str> = if fails { vec![failed] } else { vec![] };
        assert_eq!(texts(&r["logs"]), logs, "{r}");
    }
}

#[test]
fn tray_texts_match_python() {
    let g = golden();
    let warns = texts(&g["tray"]["display_warnings"]);
    let ours: Vec<String> = [0u32, 5, 1234, 4_294_967_295]
        .iter()
        .map(|c| tray::display_notify_warning(*c))
        .collect();
    assert_eq!(warns, ours, "one per program start, with the Windows error");
    assert_eq!(
        g["tray"]["notice"],
        serde_json::json!([[tray::NOTICE_TITLE, tray::NOTICE_TEXT]])
    );
}

/// `test.read_tray` (13 S46): the last tool tip and the last menu, separators left out.
#[test]
fn the_tray_reads_its_tool_tip_and_last_menu() {
    use serde_json::json;
    let calls = json!([
        {"call": "create"},
        {"call": "notify", "op": "add", "flags": 7, "tip": "Gremlin-Platforms"},
        {"call": "notify", "op": "modify", "flags": 6, "tip": "Gremlin-Platforms - running"},
        {"call": "notify", "op": "modify", "flags": 2},
        {"call": "notify", "op": "modify", "flags": 16, "tip": "Gremlin-Platforms"},
        {"call": "notify", "op": "delete"},
        {"call": "menu", "items": [[0, 1023, "Show"], [0x800, 0, ""], [9, 1026, "Screen Saver Mode"]]},
    ]);
    assert_eq!(
        tray::read_state(&calls, true, false),
        json!({
            "shown": true,
            "trayed": false,
            "tooltip": "Gremlin-Platforms - running",
            "menu": [
                {"text": "Show", "enabled": true, "checked": false},
                {"text": "Screen Saver Mode", "enabled": false, "checked": true},
            ],
        })
    );
    assert_eq!(
        tray::read_state(&json!([]), false, false),
        json!({"shown": false, "trayed": false, "tooltip": "", "menu": []})
    );
}

/// 01 S264: while the update window waits the icon's tip is "Your files need updating."; once it
/// opens the program's name is back. The tray reads the last NIF_TIP of the calls, so a modify
/// with only that flag changes what `test.read_tray` says. Fails on the old code: there is no
/// `tray::tip` and nothing sets the tip after the icon was added.
#[test]
fn the_tip_says_the_files_need_updating_while_the_window_waits() {
    use serde_json::json;
    assert_eq!(tray::tip(true), "Your files need updating.");
    assert_eq!(tray::tip(false), tray::PROGRAM);
    let calls = json!([
        {"call": "notify", "op": "add", "flags": 7, "tip": tray::PROGRAM},
        {"call": "notify", "op": "modify", "flags": tray::NIF_TIP, "tip": tray::tip(true)},
    ]);
    assert_eq!(
        tray::read_state(&calls, true, false)["tooltip"],
        "Your files need updating."
    );
}
