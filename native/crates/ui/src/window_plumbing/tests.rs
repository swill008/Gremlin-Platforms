// SPDX-License-Identifier: GPL-3.0-only

//! The rules against the real Python modules (golden.json, written by
//! `testdata/gen_golden.py` over the frozen copies in `testdata/`).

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
            trace::state_text_unreadable("RuntimeError", s(&c["error"]), &inputs),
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
