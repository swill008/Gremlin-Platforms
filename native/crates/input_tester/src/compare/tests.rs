// SPDX-License-Identifier: GPL-3.0-only

//! Expected values come from running the Python `gremlin.input_tester.compare` on the
//! same input (the scenario below), with a temporary profile folder.

use super::*;
use crate::devices::{Handle, Kind};
use crate::timefmt::from_parts;
use serde_json::json;

fn utc(_: i64) -> i64 {
    0
}

fn di(key: &str, name: &str, vid: u32, pid: u32, guid: &str) -> SeenDevice {
    SeenDevice {
        key: key.to_owned(),
        kind: Kind::DirectInput,
        name: name.to_owned(),
        vid,
        pid,
        guid: guid.to_owned(),
        axes: 1,
        buttons: 1,
        hats: 0,
        axis_ids: vec![1],
        pad: 0,
        instance_id: String::new(),
        handle: Handle(None),
    }
}

fn pad(n: u32) -> SeenDevice {
    SeenDevice {
        key: format!("xi:{n}"),
        kind: Kind::XInput,
        name: format!("Xbox pad {n}"),
        vid: 0,
        pid: 0,
        guid: String::new(),
        axes: 6,
        buttons: 10,
        hats: 1,
        axis_ids: Vec::new(),
        pad: n,
        instance_id: String::new(),
        handle: Handle(None),
    }
}

fn expected_json() -> Map<String, Value> {
    let value = json!({
        "written": "2026-12-11T09:05:07",
        "hidhide": {"present": true, "cloak": true, "mode": "block", "tester_on_list": true,
                    "apps": ["C:\\Games\\Steam\\steam.exe"]},
        "sticks": [
            {"name": "Left", "windows_name": "Warthog  Stick", "guid": "{aa-1}", "vid": 1103,
             "pid": 1026, "expect": "hidden", "feeds": ["vJoy 1"], "instance_ids": []},
            {"name": "Rudder", "windows_name": "Pedals", "guid": "", "vid": 4660, "pid": 1,
             "expect": "visible"}
        ],
        "vjoy": [
            {"id": 1, "guid": "{bb-2}", "expect": "visible", "fed_by": ["Left"], "used": true},
            {"id": 2, "expect": "visible", "used": false}
        ],
        "xbox": [
            {"pad": 1, "xinput": 0, "expect": "visible"},
            {"pad": 2, "xinput": null, "expect": "visible"}
        ]
    });
    match value {
        Value::Object(map) => map,
        _ => Map::new(),
    }
}

fn scenario_seen() -> Vec<SeenDevice> {
    vec![
        di("di:{AA-1}", "Warthog Stick", 1103, 1026, "{AA-1}"),
        di("di:{CC-3}", "Mystery", 9, 9, "{CC-3}"),
        di("di:{BB-2}", "vJoy Device", 0x1234, 0xBEAD, "{BB-2}"),
        pad(1),
    ]
}

#[test]
fn scenario_matches_the_python_result_text() {
    let expected = expected_json();
    let verdict = compare(Some(&expected), &scenario_seen(), true, &utc);
    assert_eq!(verdict.verdict, "fail");
    assert_eq!(
        verdict.summary,
        "programs can see 1 stick that should be hidden; programs can't see 1 stick, \
         1 vJoy device and 1 Xbox controller that should be shown"
    );
    assert_eq!(verdict.steam_warning, "");
    let text = result_text(&verdict, None);
    let want = "\
Gremlin-Platforms Input Tester: ✗ Problem: programs can see 1 stick that should be hidden; programs can't see 1 stick, 1 vJoy device and 1 Xbox controller that should be shown
This window tests what a blocked program sees. It's on HidHide's Block list, so your hidden sticks shouldn't show up here. (Gremlin-Platforms' list from 09:05)

YOUR CONTROLLERS
  ✗ Left — Programs can see it: should be hidden (VID 044F · PID 0402 · {AA-1})
      Tick it on Gremlin-Platforms' HidHide page, then press Restart tester.
  ✗ Rudder — Programs can't see it: should be shown (VID 1234 · PID 0001)
      Check it's plugged in and that Gremlin-Platforms' output for it is on.
  ? Mystery — Not set up in Gremlin-Platforms (VID 0009 · PID 0009 · {CC-3})

GREMLIN-PLATFORMS' VIRTUAL JOYSTICKS (vJoy)
  ✓ vJoy Device 1 — Programs can see it (VID 1234 · PID BEAD · {BB-2})
  ✗ vJoy Device 2 — Programs can't see it: should be shown
      Check it's plugged in and that Gremlin-Platforms' output for it is on.

XBOX CONTROLLERS
  ✗ Xbox pad 1 — Programs can't see it: should be shown (XInput pad 0)
      Check it's plugged in and that Gremlin-Platforms' output for it is on.
  - Xbox pad 2 (XInput pad not known yet)
  ? Xbox pad 1 — Not set up in Gremlin-Platforms (XInput pad 1)
";
    assert_eq!(text, want);
}

#[test]
fn scenario_rows_match_the_python_rows() {
    let expected = expected_json();
    let verdict = compare(Some(&expected), &scenario_seen(), true, &utc);
    let rows: Vec<(String, &str, String, String, String)> = verdict
        .rows
        .iter()
        .map(|r| {
            (
                r.key.clone(),
                r.kind,
                r.in_gremlin.clone(),
                r.detail().to_owned(),
                r.should_be().to_owned(),
            )
        })
        .collect();
    let want: Vec<(&str, &str, &str, &str, &str)> = vec![
        (
            "di:{AA-1}",
            "stick",
            "Left · feeds vJoy 1",
            "",
            "Should be: hidden from programs",
        ),
        (
            "exp:stick:1",
            "stick",
            "Rudder",
            "Programs can't see this device, but they should.",
            "Should be: seen by programs",
        ),
        (
            "di:{CC-3}",
            "other",
            "not part of Gremlin-Platforms' setup",
            "",
            "",
        ),
        (
            "di:{BB-2}",
            "vjoy",
            "vJoy 1 output module · driven from Left",
            "",
            "Should be: seen by programs",
        ),
        (
            "exp:vjoy:1",
            "vjoy",
            "No profile sends to it",
            "Programs can't see this device, but they should.",
            "Should be: seen by programs",
        ),
        (
            "exp:xbox:0",
            "xbox",
            "Gremlin-Platforms' Xbox output (ViGEm)",
            "Programs can't see this device, but they should.",
            "Should be: seen by programs",
        ),
        (
            "exp:xbox:1",
            "xbox",
            "Gremlin-Platforms' Xbox output (ViGEm)",
            "This window can't see it.",
            "",
        ),
        (
            "xi:1",
            "other",
            "not part of Gremlin-Platforms' setup",
            "",
            "",
        ),
    ];
    let want: Vec<(String, &str, String, String, String)> = want
        .into_iter()
        .map(|(a, b, c, d, e)| (a.to_owned(), b, c.to_owned(), d.to_owned(), e.to_owned()))
        .collect();
    assert_eq!(rows, want);
    // The vJoy device that is not in use shows the "not in use" tag only when seen.
    assert!(!verdict.rows[4].used);
    assert_eq!(verdict.rows[4].tag(), TAG_MISSING);
}

/// A vJoy device the profile sends to from a stick that is not plugged in says so; one the
/// profile does not use keeps "No profile sends to it" (above).
#[test]
fn a_vjoy_device_whose_stick_is_unplugged_says_so() {
    let mut expected = expected_json();
    expected["vjoy"][1]["unplugged"] = json!(true);
    expected["vjoy"][1]["used"] = json!(true);
    let verdict = compare(Some(&expected), &scenario_seen(), true, &utc);
    let row = &verdict.rows[4];
    assert_eq!(row.key, "exp:vjoy:1");
    assert_eq!(row.in_gremlin, "The stick that drives it isn't plugged in");
    assert!(row.used);
}

#[test]
fn plain_mode_lists_every_device_without_a_verdict() {
    let verdict = compare(None, &scenario_seen(), false, &utc);
    assert_eq!(verdict.verdict, "none");
    assert_eq!(verdict.context, PLAIN_LINE);
    assert_eq!(top_line(&verdict), "");
    let names: Vec<&str> = verdict.rows.iter().map(|r| r.section).collect();
    assert_eq!(
        names,
        [SECTION_STICKS, SECTION_STICKS, SECTION_VJOY, SECTION_XBOX]
    );
    assert!(verdict.rows.iter().all(|r| r.verdict.is_empty() && r.seen));
    assert!(
        result_text(&verdict, None).starts_with("Gremlin-Platforms Input Tester: No comparison\n")
    );
}

#[test]
fn a_pass_counts_hidden_and_shown() {
    let expected = match json!({
        "sticks": [{"name": "A", "windows_name": "A", "guid": "{a}", "expect": "hidden"},
                   {"name": "B", "windows_name": "B", "guid": "{b}", "expect": "visible"}]
    }) {
        Value::Object(map) => map,
        _ => Map::new(),
    };
    let seen = vec![di("di:{B}", "B", 0, 0, "{B}")];
    let verdict = compare(Some(&expected), &seen, false, &utc);
    assert_eq!(verdict.verdict, "pass");
    assert_eq!(verdict.summary, "1 hidden · 1 shown");
    assert_eq!(
        top_line(&verdict),
        "✓ Pass: programs see only what they should (1 hidden · 1 shown)"
    );
    // No hidhide entry at all: HidHide isn't installed (the file has no time either).
    assert_eq!(
        verdict.context,
        "HidHide isn't installed, so nothing is hidden from programs. (Gremlin-Platforms' list from unknown)"
    );
}

#[test]
fn twins_are_told_apart_by_their_instance_path() {
    let expected = match json!({
        "sticks": [{"name": "Left", "windows_name": "Twin", "guid": "{bb}", "vid": 1, "pid": 2,
                    "expect": "visible", "instance_ids": ["hid\\vid_1\\left"]},
                   {"name": "Right", "windows_name": "Twin", "guid": "", "vid": 1, "pid": 2,
                    "expect": "visible", "instance_ids": ["hid\\vid_1\\right"]}]
    }) {
        Value::Object(map) => map,
        _ => Map::new(),
    };
    let mut a = di("di:{AA}", "Twin", 1, 2, "{AA}");
    a.instance_id = "HID\\VID_1\\RIGHT".to_owned();
    let mut b = di("di:{BB}", "Twin", 1, 2, "{BB}");
    b.instance_id = "HID\\VID_1\\LEFT".to_owned();
    // DirectInput gave the twins each other's GUIDs: the path decides.
    let verdict = compare(Some(&expected), &[a, b], false, &utc);
    assert_eq!(verdict.rows[0].key, "di:{BB}");
    assert_eq!(verdict.rows[1].key, "di:{AA}");
    assert!(verdict.rows.iter().all(|r| r.verdict == "ok"));
}

#[test]
fn steam_warns_only_when_it_can_see_the_sticks() {
    let mut e = match json!({"hidhide": {"present": true, "cloak": true, "mode": "block", "apps": []}})
    {
        Value::Object(map) => map,
        _ => Map::new(),
    };
    assert_eq!(steam_state(Some(&e), true), (true, false, STEAM_LINE));
    assert_eq!(steam_state(Some(&e), false), (false, false, ""));
    assert_eq!(steam_state(None, true), (true, false, ""));
    e["hidhide"]["apps"] = json!(["D:\\Steam\\Steam.exe"]);
    assert_eq!(steam_state(Some(&e), true), (true, true, ""));
    e["hidhide"]["mode"] = json!("Allow");
    assert_eq!(steam_state(Some(&e), true), (true, true, STEAM_LINE));
    e["hidhide"]["cloak"] = json!(false);
    assert_eq!(steam_state(Some(&e), true), (true, true, ""));
}

#[test]
fn context_lines_by_hidhide_state() {
    let line = |hh: Value| {
        let e = match json!({"written": "2026-12-11T09:05:07", "hidhide": hh}) {
            Value::Object(map) => map,
            _ => Map::new(),
        };
        context_line(Some(&e), &utc)
    };
    let tail = " (Gremlin-Platforms' list from 09:05)";
    assert_eq!(
        line(json!({"present": false})),
        format!("HidHide isn't installed, so nothing is hidden from programs.{tail}")
    );
    assert_eq!(
        line(json!({"present": true, "cloak": false})),
        format!("HidHide is off, so nothing is hidden from programs.{tail}")
    );
    assert_eq!(
        line(json!({"present": true, "cloak": true, "mode": "allow", "tester_on_list": true})),
        format!("This window is on HidHide's Allow list, so it sees your hidden sticks too.{tail}")
    );
    assert_eq!(
        line(json!({"present": true, "cloak": true, "mode": "allow"})),
        format!("This window tests what a blocked program sees. It isn't on HidHide's list, so in Allow mode your hidden sticks shouldn't show up here.{tail}")
    );
    assert_eq!(
        line(json!({"present": true, "cloak": true})),
        format!("This window isn't on HidHide's Block list, so it sees your hidden sticks too. Add it to the list on Gremlin-Platforms' HidHide page to test like a blocked program.{tail}")
    );
}

#[test]
fn shape_problems_are_named() {
    let problem = |v: Value| shape_problem(&v);
    assert_eq!(problem(json!([])), "not a JSON object");
    assert_eq!(problem(json!({})), "");
    assert_eq!(problem(json!({"hidhide": 3})), "hidhide is not an object");
    assert_eq!(
        problem(json!({"hidhide": {"apps": "x"}})),
        "hidhide.apps is not a list of text"
    );
    assert_eq!(
        problem(json!({"hidhide": {"mode": 1}})),
        "hidhide.mode is not text"
    );
    assert_eq!(problem(json!({"sticks": {}})), "sticks is not a list");
    assert_eq!(problem(json!({"vjoy": [3]})), "vjoy[0] is not an object");
    assert_eq!(
        problem(json!({"sticks": [{"vid": "abc"}]})),
        "sticks[0].vid has the wrong type"
    );
    assert_eq!(
        problem(json!({"sticks": [{"vid": true}]})),
        "sticks[0].vid has the wrong type"
    );
    assert_eq!(problem(json!({"sticks": [{"vid": "12"}]})), "");
    assert_eq!(
        problem(json!({"sticks": [{"feeds": [1]}]})),
        "sticks[0].feeds has the wrong type"
    );
    assert_eq!(
        problem(json!({"xbox": [{"pad": null}]})),
        "xbox[0].pad has the wrong type"
    );
    assert_eq!(problem(json!({"xbox": [{"xinput": null}]})), "");
}

#[test]
fn reading_the_file_names_why_it_failed() {
    let dir = std::env::temp_dir().join(format!("tester-expected-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap_or_default();
    let path = dir.join("expected.json");
    assert_eq!(read_expected(&path), (None, String::new()));
    std::fs::write(&path, "{ not json").unwrap_or_default();
    let (none, problem) = read_expected(&path);
    assert!(none.is_none() && !problem.is_empty());
    std::fs::write(&path, "[1]").unwrap_or_default();
    assert_eq!(read_expected(&path), (None, "not a JSON object".to_owned()));
    std::fs::write(&path, "{\"sticks\": 4}").unwrap_or_default();
    assert_eq!(read_expected(&path).1, "sticks is not a list");
    std::fs::write(&path, "{\"written\": \"x\"}").unwrap_or_default();
    let (found, problem) = read_expected(&path);
    assert!(found.is_some() && problem.is_empty());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn stale_is_a_change_after_the_start() {
    let started = from_parts(2026, 12, 11, 9, 0, 0, 0);
    let e = |at: Value, what: Value| match json!({"hidhide_changed_at": at, "hidhide_change": what})
    {
        Value::Object(map) => map,
        _ => Map::new(),
    };
    assert_eq!(
        stale_since(
            Some(&e(json!("2026-12-11T10:00:00"), json!("cloak"))),
            started,
            &utc
        ),
        Some(("cloak".to_owned(), "10:00:00".to_owned()))
    );
    assert_eq!(
        stale_since(
            Some(&e(json!("2026-12-11T10:00:00"), json!("odd"))),
            started,
            &utc
        ),
        Some(("settings".to_owned(), "10:00:00".to_owned()))
    );
    assert_eq!(
        stale_since(
            Some(&e(json!("2026-12-11T09:00:00"), json!("cloak"))),
            started,
            &utc
        ),
        None
    );
    assert_eq!(
        stale_since(Some(&e(json!("soon"), json!("cloak"))), started, &utc),
        None
    );
    assert_eq!(
        stale_since(Some(&e(json!(null), json!("cloak"))), started, &utc),
        None
    );
    assert_eq!(stale_since(None, started, &utc), None);
}
