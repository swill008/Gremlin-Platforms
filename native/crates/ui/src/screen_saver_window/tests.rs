// SPDX-License-Identifier: GPL-3.0-only

//! Golden tests: `testdata/golden.json` is what the old program model
//! (the old program's Screen Saver model) answered over fakes, saved answers, kept by hand. Every case calls the Rust rule with the same input and compares.

use super::*;
use gremlin_core::screen_saver::{LastAway, Status};
use serde_json::json;
use serde_json::Value;
use std::collections::HashMap;

fn golden() -> Value {
    serde_json::from_str(include_str!("testdata/golden.json")).expect("golden.json")
}

fn text(v: &Value) -> String {
    v.as_str().expect("string").to_owned()
}

fn num(v: &Value) -> f64 {
    v.as_f64().expect("number")
}

fn now_of(v: &Value) -> LocalTime {
    let n = |k: &str| v[k].as_i64().expect(k);
    LocalTime {
        year: n("year") as i32,
        month: n("month") as u32,
        day: n("day") as u32,
        hour: n("hour") as u32,
        minute: n("minute") as u32,
        second: n("second") as u32,
    }
}

fn rows_of(v: &Value) -> Vec<DeviceRow> {
    v.as_array()
        .expect("rows")
        .iter()
        .map(|r| device_row(r).expect("row"))
        .collect()
}

fn wake_with(v: &Value) -> WakeRow {
    let mut row = wake_row(v).expect("wake row");
    row.connected = v.get("connected").and_then(Value::as_bool).unwrap_or(true);
    row
}

fn wake_rows_of(v: &Value) -> Vec<WakeRow> {
    v.as_array().expect("rows").iter().map(wake_with).collect()
}

fn input_devices_of(v: &Value) -> Option<Vec<InputDevice>> {
    v.as_array().map(|list| {
        list.iter()
            .map(|d| InputDevice {
                physical_id: text(&d["physical_id"]),
                name: text(&d["name"]),
                kinds: d["kinds"]
                    .as_array()
                    .expect("kinds")
                    .iter()
                    .map(text)
                    .collect(),
            })
            .collect()
    })
}

fn strings(v: &Value) -> Vec<String> {
    v.as_array().expect("list").iter().map(text).collect()
}

fn status_of(v: &Value) -> Status {
    let f = |k: &str| num(&v[k]);
    let i = |k: &str| v[k].as_i64().expect(k);
    let b = |k: &str| v[k].as_bool().expect(k);
    let t = |k: &str| text(&v[k]);
    Status {
        listening: b("listening"),
        idle_s: f("idle_s"),
        windows_idle_s: f("windows_idle_s"),
        saver_windows_wait_s: i("saver_windows_wait_s"),
        off_windows_wait_s: i("off_windows_wait_s"),
        saver_fired: b("saver_fired"),
        off_fired: b("off_fired"),
        saver_remaining_s: f("saver_remaining_s"),
        off_remaining_s: f("off_remaining_s"),
        saver_problem: t("saver_problem"),
        off_problem: t("off_problem"),
        wakes: i("wakes") as u64,
        waiting_for_devices: b("waiting_for_devices"),
        last_away: v["last_away"].as_object().map(|_| away_of(&v["last_away"])),
        hold: t("hold"),
        hold_program: t("hold_program"),
        hold_device: t("hold_device"),
        problem: t("problem"),
        last_reset_by: t("last_reset_by"),
        last_reset_kind: t("last_reset_kind"),
        last_reset_age_s: f("last_reset_age_s"),
        program_input_per_min: i("program_input_per_min") as u64,
        ..Status::default()
    }
}

fn away_of(v: &Value) -> LastAway {
    LastAway {
        off_s: num(&v["off_s"]),
        wakes: v["wakes"].as_u64().expect("wakes"),
        start: num(&v["start"]),
        end: num(&v["end"]),
        devices_off: v["devices_off"].as_u64().expect("off") as usize,
        devices_back: v["devices_back"].as_u64().expect("back") as usize,
    }
}

fn second_of_day(t: f64) -> i64 {
    (t as i64) % 86400
}

fn lines_of(v: &Value) -> Option<Vec<String>> {
    v.as_array().map(|a| a.iter().map(text).collect())
}

fn info_of(v: &Value) -> ProgramInfo {
    ProgramInfo {
        name: text(&v["name"]),
        path: text(&v["path"]),
        kinds: strings(&v["kinds"]),
        ignored: v["ignored"].as_bool().expect("ignored"),
        kind: text(&v["kind"]),
        detail: text(&v["detail"]),
        also_awake: v["also_awake"].as_bool().expect("also"),
    }
}

fn names_fn(map: &Value) -> impl Fn(&str) -> String + '_ {
    move |id| map.get(id).and_then(Value::as_str).unwrap_or("").to_owned()
}

fn rows_json(rows: &[DeviceRow]) -> Value {
    Value::Array(rows.iter().map(DeviceRow::to_json).collect())
}

fn views(rows: &[DeviceRow], now: &LocalTime) -> Value {
    Value::Array(rows.iter().map(|r| device_view(r, now)).collect())
}

const NOW: LocalTime = LocalTime {
    year: 2026,
    month: 12,
    day: 11,
    hour: 16,
    minute: 27,
    second: 5,
};

fn run_case(fn_name: &str, i: &[Value]) -> Value {
    match fn_name {
        "duration_text" => json!(duration_text(num(&i[0]))),
        "minutes_text" => json!(minutes_text(i[0].as_i64().unwrap())),
        "parse_minutes" => json!(parse_minutes(&text(&i[0]))),
        "saved_wait_s" => json!(saved_wait_s(&i[0])),
        "saved_devices_wait_s" => json!(saved_devices_wait_s(&i[0])),
        "saved_controller_movement_pct" => json!(saved_controller_movement_pct(&i[0])),
        "saved_controller_hold_min" => json!(saved_controller_hold_min(&i[0])),
        "device_numbers" => {
            let n = device_numbers(&text(&i[0]));
            json!([n.maker, n.model, n.interface, n.collection])
        }
        "device_key" => json!(device_key(&text(&i[0]), &text(&i[1]))),
        "is_virtual_device" => json!(is_virtual_device(&text(&i[0]), &text(&i[1]))),
        "device_row" => device_row(&i[0]).map_or(Value::Null, |r| r.to_json()),
        "saved_devices" => rows_json(&saved_devices(&i[0])),
        "merge_devices" => {
            let found: Vec<(String, String, f64)> = i[1]
                .as_array()
                .unwrap()
                .iter()
                .map(|f| (text(&f[0]), text(&f[1]), num(&f[2])))
                .collect();
            rows_json(&merge_devices(&rows_of(&i[0]), &found, &now_of(&i[2])))
        }
        "stored_devices" => Value::Array(stored_devices(&rows_of(&i[0]))),
        "found_text" => json!(found_text(&device_row(&i[0]).unwrap(), &now_of(&i[1]))),
        "device_view" => device_view(&device_row(&i[0]).unwrap(), &now_of(&i[1])),
        "devices_summary" => json!(devices_summary(&rows_of(&i[0]))),
        "checked_text" => json!(checked_text(&rows_of(&i[0]), "16:27")),
        "saved_pairs" => {
            let names = names_fn(&i[2]);
            json!(saved_pairs(&rows_of(&i[0]), &strings(&i[1]), &names))
        }
        "row_of" => {
            let names = names_fn(&i[2]);
            let rows = rows_of(&i[0]);
            json!(row_of(&text(&i[1]), &rows, &names).map(|r| r.key.clone()))
        }
        "wake_row" => wake_row(&i[0]).map_or(Value::Null, |r| r.to_json(false)),
        "saved_wake_rows" => Value::Array(
            saved_wake_rows(&i[0])
                .iter()
                .map(|r| r.to_json(false))
                .collect(),
        ),
        "selected_wake_ids" => json!(selected_wake_ids(&wake_rows_of(&i[0]))),
        "merge_wake_rows" => {
            let found = input_devices_of(&i[1]);
            let merged = merge_wake_rows(&wake_rows_of(&i[0]), found.as_deref());
            Value::Array(merged.iter().map(|r| r.to_json(true)).collect())
        }
        "wake_view" => wake_view(&wake_with(&i[0]), i[1].as_bool().unwrap()),
        "stored_wake_rows" => Value::Array(stored_wake_rows(&wake_rows_of(&i[0]))),
        "hold_text" => json!(hold_text(&status_of(&i[0]))),
        "last_reset_text" => json!(last_reset_text(&status_of(&i[0]))),
        "problem_text" => json!(problem_text(&text(&i[0]))),
        "saver_problem_text" => json!(saver_problem_text(&text(&i[0]))),
        "off_problem_text" => json!(off_problem_text(&text(&i[0]))),
        "freeze_text" => {
            let lines = lines_of(&i[2]);
            json!(freeze_text(
                num(&i[0]),
                num(&i[1]),
                &|| lines.clone(),
                &second_of_day
            ))
        }
        "last_away_text" => {
            let lines = lines_of(&i[1]);
            let (value, detail) =
                last_away_text(&away_of(&i[0]), &|| lines.clone(), &second_of_day);
            json!([value, detail])
        }
        "program_row" => program_row(&info_of(&i[0])).to_json(),
        "helper_message" => json!(helper_message(
            i[0].as_bool().unwrap(),
            i[2].as_bool().unwrap(),
            Ok((&text(&i[3]), i[4].as_bool().unwrap())),
        )),
        "helper_done_texts" => {
            let (level, log, trace) = helper_done_texts(i[0].as_bool().unwrap(), &text(&i[1]));
            json!([level, log, trace])
        }
        "helper_wanted" => {
            let rows = if i[2].as_bool().unwrap() {
                vec![device_row(&json!({"key": "a", "name": "A"})).unwrap()]
            } else {
                Vec::new()
            };
            json!(helper_wanted(
                i[0].as_bool().unwrap(),
                i[1].as_bool().unwrap(),
                &rows
            ))
        }
        "snapshot_lines" => {
            let meta = &i[0];
            let hold = strings(&meta["hold_now"]);
            let devices = rows_of(&i[1]);
            let wake = wake_rows_of(&i[2]);
            let (programs, system) = (
                strings(&meta["ignored_programs"]),
                strings(&meta["ignored_system"]),
            );
            json!(snapshot_lines(&Snapshot {
                enabled: true,
                saver_on: false,
                saver_wait_s: 90,
                off_on: true,
                off_wait_s: 0,
                hold_fullscreen: true,
                hold_now: (&hold[0], &hold[1]),
                hold_controller: false,
                movement_pct: 7,
                hold_min: 9,
                devices_wait_s: 20,
                devices: &devices,
                wake_rows: &wake,
                ignored_programs: &programs,
                ignored_system: &system,
            }))
        }
        "option_rows" => Value::Array(
            option_rows()
                .iter()
                .map(|r| {
                    json!([
                        SECTION,
                        GROUP,
                        r.name,
                        r.kind,
                        r.default,
                        r.description,
                        r.extra,
                        true
                    ])
                })
                .collect(),
        ),
        other => panic!("unknown case {other}"),
    }
}

#[test]
fn golden_cases_match_python() {
    let g = golden();
    let cases = g["cases"].as_array().unwrap();
    assert!(cases.len() > 400);
    for c in cases {
        let name = c["fn"].as_str().unwrap();
        if matches!(name, "fromisoformat" | "python_float" | "python_int") {
            continue;
        }
        let input = c["in"].as_array().unwrap();
        let got = run_case(name, input);
        assert_eq!(got, c["out"], "{name} {}", c["in"]);
    }
}

fn scenarios(name: &str) -> Vec<Value> {
    golden()["scenarios"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|s| s["fn"] == name)
        .cloned()
        .collect()
}

fn view_fields(v: &View<'_>, now: &LocalTime) -> Value {
    let _ = now;
    json!({
        "listeningText": v.listening_text(),
        "idleText": v.idle_text(),
        "lastResetText": v.last_reset_text(),
        "windowsIdleText": v.windows_idle_text(),
        "holdText": v.hold_text(),
        "onHold": v.on_hold(),
        "saverCountdownText": v.saver_countdown_text(),
        "offCountdownText": v.off_countdown_text(),
        "wakeText": v.wake_text(),
        "problemText": v.problem_text(),
        "saverProblemText": v.saver_problem_text(),
        "offProblemText": v.off_problem_text(),
        "saverWindowsWaitText": v.saver_windows_wait_text(),
        "saverWindowsWaitLabel": v.saver_windows_wait_label(),
        "offWindowsWaitText": v.off_windows_wait_text(),
        "offWindowsWaitLabel": v.off_windows_wait_label(),
        "orderWarning": v.order_warning(),
        "statusRows": v.status_rows().iter().map(StatusRow::to_json).collect::<Vec<_>>(),
        "devicesBackRetry": v.devices_back_retry(),
        "listening": v.listening(),
        "canTest": v.enabled,
        "saverWaitText": minutes_text(v.saver_wait_s),
        "offWaitText": minutes_text(v.off_wait_s),
    })
}

fn trace_lines() -> Vec<String> {
    [
        "10:00:00.123 something",
        "10:00:05.001 stall began (window)",
        "10:00:09.500 stall ended after 4 s",
        "10:00:10.000 stall ended after 12 s",
        "10:30:00.000 stall ended after 99 s",
        "bad line",
        "23:59:59.9 stall began",
        "00:00:01.2 stall ended after 3 s",
    ]
    .iter()
    .map(|s| (*s).to_owned())
    .collect()
}

#[test]
fn golden_status_view_matches_python() {
    let lines = trace_lines();
    let list = scenarios("view");
    assert!(list.len() > 300);
    for s in &list {
        let i = &s["in"];
        let status = i["status"].as_object().map(|_| status_of(&i["status"]));
        let pending = strings(&i["pending"]);
        let view = View {
            enabled: i["enabled"].as_bool().unwrap(),
            saver_on: i["saver_on"].as_bool().unwrap(),
            off_on: i["off_on"].as_bool().unwrap(),
            saver_wait_s: i["saver_wait_s"].as_i64().unwrap(),
            off_wait_s: i["off_wait_s"].as_i64().unwrap(),
            status: status.as_ref(),
            pending_devices: &pending,
            trace_lines: &|| Some(lines.clone()),
            second_of_day: &second_of_day,
        };
        assert_eq!(view_fields(&view, &NOW), s["out"], "{i}");
    }
}

#[test]
fn golden_problem_traces_match_python() {
    let s = &scenarios("problem_traces")[0];
    let mut previous: Vec<String> = Vec::new();
    for step in s["steps"].as_array().unwrap() {
        let i = &step["in"];
        let status = status_of(&i["status"]);
        let view = View {
            enabled: i["enabled"].as_bool().unwrap(),
            saver_on: true,
            off_on: true,
            saver_wait_s: 0,
            off_wait_s: 0,
            status: Some(&status),
            pending_devices: &[],
            trace_lines: &|| None,
            second_of_day: &second_of_day,
        };
        let (traces, shown) = view.new_problem_traces(&text(&i["helper"]), &previous);
        assert_eq!(json!(traces), step["out"]["traces"]);
        assert_eq!(json!(shown), step["out"]["shown"]);
        previous = shown;
    }
}

/// The saved values a window setter reads and writes (the old program's `STORE`).
struct Store(HashMap<String, Value>);

impl Store {
    fn get(&self, name: &str) -> Value {
        self.0.get(name).cloned().unwrap_or(Value::Null)
    }
}

#[test]
fn golden_typed_settings_match_python() {
    let s = &scenarios("typed")[0];
    let mut store = Store(HashMap::new());
    for (name, v) in [
        (CONTROLLER_MOVEMENT, 5),
        (CONTROLLER_HOLD, 5),
        (DEVICES_WAIT, 10),
        (SAVER_WAIT, 0),
        (OFF_WAIT, 600),
    ] {
        store.0.insert(name.into(), json!(v));
    }
    for step in s["steps"].as_array().unwrap() {
        let setter = text(&step["in"]["setter"]);
        let arg = &step["in"]["arg"];
        let (mut result, mut saved, mut traces, mut changed, mut reshown) =
            (Value::Null, Vec::new(), Vec::new(), 0, 0);
        let clamp = match setter.as_str() {
            "setControllerMovementPct" => Some((
                CONTROLLER_MOVEMENT,
                CONTROLLER_MOVEMENT_MIN,
                CONTROLLER_MOVEMENT_MAX,
                saved_controller_movement_pct(&store.get(CONTROLLER_MOVEMENT)),
                TRACE_MOVEMENT,
            )),
            "setControllerHoldMin" => Some((
                CONTROLLER_HOLD,
                CONTROLLER_HOLD_MIN,
                CONTROLLER_HOLD_MAX,
                saved_controller_hold_min(&store.get(CONTROLLER_HOLD)),
                TRACE_HOLD_FOR,
            )),
            "setDevicesWaitS" => Some((
                DEVICES_WAIT,
                DEVICES_WAIT_MIN,
                DEVICES_WAIT_MAX,
                saved_devices_wait_s(&store.get(DEVICES_WAIT)),
                TRACE_DEVICES_WAIT,
            )),
            _ => None,
        };
        if let Some((name, low, high, current, fmt)) = clamp {
            match set_clamped(arg.as_i64().unwrap(), low, high, current, fmt) {
                Typed::Save { value, trace } => {
                    traces.push(trace);
                    saved.push(json!([name, value]));
                    store.0.insert(name.into(), json!(value));
                    changed += 1;
                }
                Typed::Reshow => reshown += 1,
            }
        }
        match setter.as_str() {
            "setSaverWaitText" | "setOffWaitText" | "clearOffWait" => {
                let name = if setter == "setSaverWaitText" {
                    SAVER_WAIT
                } else {
                    OFF_WAIT
                };
                let typed = if setter == "clearOffWait" {
                    String::new()
                } else {
                    text(arg)
                };
                let current = saved_wait_s(&store.get(name));
                let ok = match set_wait(&typed, current) {
                    WaitTyped::Invalid => false,
                    WaitTyped::Unchanged => true,
                    WaitTyped::Save(seconds) => {
                        saved.push(json!([name, seconds]));
                        store.0.insert(name.into(), json!(seconds));
                        changed += 1;
                        true
                    }
                };
                if setter != "clearOffWait" {
                    result = json!(ok);
                }
            }
            "setHoldController" => {
                let on = arg.as_bool().unwrap();
                let now_on = py_truthy(&store.get(HOLD_CONTROLLER));
                if on != now_on {
                    traces.push(hold_controller_trace(on));
                    saved.push(json!([HOLD_CONTROLLER, on]));
                    store.0.insert(HOLD_CONTROLLER.into(), json!(on));
                    changed += 1;
                }
            }
            "setControllerMovementPct" | "setControllerHoldMin" | "setDevicesWaitS" => {}
            other => panic!("unknown setter {other}"),
        }
        let want = &step["out"];
        assert_eq!(result, want["result"], "{setter} {arg}");
        assert_eq!(json!(saved), want["saved"], "{setter} {arg}");
        assert_eq!(json!(traces), want["traces"], "{setter} {arg}");
        assert_eq!(json!(changed), want["changed"], "{setter} {arg}");
        assert_eq!(json!(reshown), want["reshown"], "{setter} {arg}");
    }
}

/// store devices: saves when the cleaned list differs from the stored one; the shown list
/// is the stored one read again.
fn store_devices(store: &mut Value, rows: &[DeviceRow], saved: &mut Vec<Value>) -> Vec<DeviceRow> {
    let stored = Value::Array(stored_devices(rows));
    if stored != *store {
        saved.push(json!([DEVICES, stored]));
        *store = stored;
    }
    saved_devices(store)
}

#[test]
fn golden_devices_tab_matches_python() {
    let s = &scenarios("devices_tab")[0];
    let mut store = s["in"]["devices"].clone();
    let mut shown = saved_devices(&store);
    for step in s["steps"].as_array().unwrap() {
        let op = text(&step["in"]["op"]);
        let args = strings(&step["in"]["args"]);
        let (mut saved, mut traces) = (Vec::new(), Vec::new());
        if op == "setDeviceChoice" {
            let mut rows = saved_devices(&store);
            if let Some(trace) = set_device_choice(&mut rows, &args[0], &args[1]) {
                traces.push(trace);
                shown = store_devices(&mut store, &rows, &mut saved);
            }
        } else if let Some((trace, left)) = remove_device(&saved_devices(&store), &args[0]) {
            traces.push(trace);
            shown = store_devices(&mut store, &left, &mut saved);
        }
        let want = &step["out"];
        assert_eq!(views(&shown, &NOW), want["devices"], "{op} {args:?}");
        assert_eq!(json!(devices_summary(&shown)), want["summary"]);
        assert_eq!(json!(saved), want["saved"], "{op} {args:?}");
        assert_eq!(json!(traces), want["traces"], "{op} {args:?}");
    }
}

#[test]
fn golden_take_devices_matches_python() {
    let s = &scenarios("take_devices")[0];
    let mut store = s["in"]["devices"].clone();
    let mut shown = saved_devices(&store);
    let mut message = String::new();
    for step in s["steps"].as_array().unwrap() {
        let result = match &step["in"]["result"] {
            Value::String(t) => DevicesResult::Message(t.clone()),
            Value::Array(list) => DevicesResult::Found(
                list.iter()
                    .map(|f| (text(&f[0]), text(&f[1]), num(&f[2])))
                    .collect(),
            ),
            _ => DevicesResult::Stopped,
        };
        let mut saved = Vec::new();
        match result {
            DevicesResult::Message(t) => message = t,
            DevicesResult::Found(found) => {
                let merged = merge_devices(&saved_devices(&store), &found, &NOW);
                shown = store_devices(&mut store, &merged, &mut saved);
                message = checked_text(&shown, "16:27");
            }
            DevicesResult::Stopped => {}
        }
        let want = &step["out"];
        assert_eq!(views(&shown, &NOW), want["devices"], "{}", step["in"]);
        assert_eq!(json!(message), want["message"]);
        assert_eq!(json!(saved), want["saved"]);
        assert_eq!(json!([message_shown(&message)]), want["traces"]);
    }
}

#[test]
fn golden_programs_and_ignore_match_python() {
    let s = &scenarios("lists")[0];
    let mut lists = Lists::default();
    let mut messages: HashMap<&str, String> = HashMap::new();
    let mut ignored: HashMap<&str, Vec<String>> = HashMap::new();
    ignored.insert(PROGRAMS, Vec::new());
    ignored.insert(SYSTEM, Vec::new());
    for step in s["steps"].as_array().unwrap() {
        let i = &step["in"];
        let (which, message, warn): (&'static str, String, Option<String>) = if i["op"] == "req" {
            let which = if i["which"] == SYSTEM {
                SYSTEM
            } else {
                PROGRAMS
            };
            let result = match text(&i["kind"]).as_str() {
                "rows" => RequestsResult::Rows(
                    i["payload"]
                        .as_array()
                        .unwrap()
                        .iter()
                        .map(info_of)
                        .collect(),
                ),
                "msg" => RequestsResult::Message(text(&i["payload"])),
                _ => RequestsResult::Refused(text(&i["payload"])),
            };
            let out = take_requests(which, &result, "16:27");
            if let Some(rows) = out.rows {
                *lists.rows_mut(which) = rows;
            }
            (which, out.message, out.log_warning)
        } else {
            let a = i["args"].as_array().unwrap();
            lists.take_ignore(
                &text(&a[0]),
                &text(&a[1]),
                a[2].as_bool().unwrap(),
                a[3].as_bool().unwrap(),
                &text(&a[4]),
            )
        };
        messages.insert(which, message.clone());
        ignored.insert(which, lists.ignored_names(which));
        let want = &step["out"];
        let to_json =
            |rows: &[ProgramRow]| Value::Array(rows.iter().map(ProgramRow::to_json).collect());
        assert_eq!(to_json(&lists.programs), want["programs"], "{i}");
        assert_eq!(to_json(&lists.system), want["system"], "{i}");
        let msg = |w: &str| json!(messages.get(w).cloned().unwrap_or_default());
        assert_eq!(msg(PROGRAMS), want["programsMessage"], "{i}");
        assert_eq!(msg(SYSTEM), want["systemMessage"], "{i}");
        assert_eq!(json!([message_shown(&message)]), want["traces"], "{i}");
        let logs: Vec<Value> = warn.iter().map(|w| json!(["warning", w])).collect();
        assert_eq!(json!(logs), want["logs"], "{i}");
        assert_eq!(
            json!([
                lists.is_ignored("chrome.exe", ""),
                lists.is_ignored("drv", "DRIVER"),
                lists.is_ignored("svc", "SERVICE"),
                lists.is_ignored("chrome.exe", "X"),
            ]),
            want["isIgnored"]
        );
        assert_eq!(
            json!({"programs": ignored[PROGRAMS], "system": ignored[SYSTEM]}),
            want["ignored"],
            "{i}"
        );
    }
}

#[test]
fn golden_wake_tab_matches_python() {
    let s = &scenarios("wake_tab")[0];
    let mut store = s["in"]["rows"].clone();
    let mut state = WakeState {
        open: true,
        rows: merge_wake_rows(&saved_wake_rows(&store), None),
        in_use: Vec::new(),
    };
    let mut timer: Option<i64> = None;
    for step in s["steps"].as_array().unwrap() {
        let i = &step["in"];
        let op = text(&i["op"]);
        let args = i["args"].as_array().unwrap();
        let now = num(&i["now"]);
        let timer_active = i["timer_active"].as_bool().unwrap();
        assert_eq!(timer.is_some(), timer_active, "{op}");
        let (mut traces, mut saved, mut reads) = (Vec::new(), Vec::new(), 0);
        state.open = op != "press_closed";
        let mut finish = |step: &WakeStep, state: &WakeState, store: &mut Value| {
            if let Some(t) = &step.trace {
                traces.push(t.clone());
            }
            if step.save {
                let stored = Value::Array(stored_wake_rows(&state.rows));
                if stored != *store {
                    saved.push(json!([WAKE_PC, stored]));
                    *store = stored;
                }
            }
            if step.read_devices {
                reads += 1;
            }
        };
        let arm = |act: ActivityStep, state: &WakeState, timer: &mut Option<i64>| {
            if act.arm {
                *timer = state.arm_ms(now);
            }
        };
        match op.as_str() {
            "select" => {
                if let Some(step) = state.set_selected(&text(&args[0]), args[1].as_bool().unwrap())
                {
                    finish(&step, &state, &mut store);
                }
            }
            "press" | "press_closed" => {
                let (step, act) =
                    state.on_press(&text(&args[0]), &text(&args[1]), now, timer_active);
                finish(&step, &state, &mut store);
                arm(act, &state, &mut timer);
            }
            "activity" => {
                let act = state.on_activity(&text(&args[0]), now, timer_active);
                arm(act, &state, &mut timer);
            }
            "expire" => {
                state.expire(now);
                timer = state.arm_ms(now);
            }
            "clear" => {
                state.clear_in_use();
                timer = None;
            }
            other => panic!("unknown op {other}"),
        }
        let want = &step["out"];
        assert_eq!(json!(state.views()), want["rows"], "{op} {args:?}");
        assert_eq!(json!(traces), want["traces"], "{op} {args:?}");
        assert_eq!(json!(saved), want["saved"], "{op} {args:?}");
        assert_eq!(json!(reads), want["reads"], "{op} {args:?}");
        let mut ids: Vec<&str> = state.in_use.iter().map(|(id, _)| id.as_str()).collect();
        ids.sort_unstable();
        assert_eq!(json!(ids), want["in_use"], "{op} {args:?}");
        assert_eq!(
            json!(timer.is_some()),
            want["timer_active"],
            "{op} {args:?}"
        );
        assert_eq!(json!(timer), want["timer_ms"], "{op} {args:?}");
    }
}

// Rules that need no golden --------------------------------------------------------------

#[test]
fn setting_names_are_the_twelve_registered() {
    let rows = option_rows();
    let names: Vec<&str> = rows.iter().map(|r| r.name).collect();
    assert_eq!(names, NAMES);
}

#[test]
fn poll_and_countdown_constants() {
    assert_eq!(POLL_MS, 1000);
    assert_eq!(TEST_COUNTDOWN_S, 5.0);
    assert_eq!(SCAN_SECONDS, 4.0);
}

fn many(name: &str) -> Vec<Value> {
    golden()["cases"]
        .as_array()
        .unwrap()
        .iter()
        .find(|c| c["fn"] == name)
        .map(|c| c["in"].as_array().unwrap().clone())
        .unwrap()
}

#[test]
fn golden_fromisoformat_matches_python() {
    use gremlin_core::pytime::datetime_fromisoformat;
    let pairs = many("fromisoformat");
    assert!(pairs.len() > 2000);
    let mut accepted = 0;
    let mut wrong: Vec<String> = Vec::new();
    for pair in &pairs {
        let input = text(&pair[0]);
        let got = datetime_fromisoformat(&input).map(|d| {
            json!([
                d.year,
                d.month,
                d.day,
                d.hour,
                d.minute,
                d.second,
                d.microsecond,
                d.tz_offset_us
            ])
        });
        accepted += usize::from(got.is_some());
        let got = got.unwrap_or(Value::Null);
        if got != pair[1] {
            wrong.push(format!("{input:?}: got {got}, Python {}", pair[1]));
        }
    }
    assert!(
        wrong.is_empty(),
        "{} wrong: {:#?}",
        wrong.len(),
        &wrong[..wrong.len().min(40)]
    );
    assert!(accepted > 300, "{accepted} accepted");
}

#[test]
fn golden_python_float_matches_python() {
    use gremlin_core::pyfloat::python_float;
    for pair in many("python_float") {
        let input = text(&pair[0]);
        let got = python_float(&input);
        match &pair[1] {
            Value::Null => assert_eq!(got, None, "{input:?}"),
            Value::String(w) if w == "nan" => assert!(got.is_some_and(f64::is_nan), "{input:?}"),
            Value::String(w) => {
                let want = if w == "inf" {
                    f64::INFINITY
                } else {
                    f64::NEG_INFINITY
                };
                assert_eq!(got, Some(want), "{input:?}");
            }
            n => assert_eq!(got, Some(num(n)), "{input:?}"),
        }
    }
}

#[test]
fn golden_python_int_matches_python() {
    use gremlin_core::pyfloat::python_int;
    for pair in many("python_int") {
        let input = text(&pair[0]);
        assert_eq!(python_int(&input), pair[1].as_i64(), "{input:?}");
    }
}

// Twins on the Devices list (12 S43, user 2026-12-21, question 33h option a) ------------------

const TWIN_1: &str = "HID\\VID_044F&PID_B10A\\7&AAA&0&0000";
const TWIN_2: &str = "HID\\VID_044F&PID_B10A\\7&BBB&0&0000";

fn found(list: &[(&str, &str, f64)]) -> Vec<(String, String, f64)> {
    list.iter()
        .map(|(n, i, r)| ((*n).to_owned(), (*i).to_owned(), *r))
        .collect()
}

/// Two sticks of one model found together get a row each, keyed by their Windows ids. Fails
/// on the old code, which put both in one `044F|B10A|||Stick` row.
#[test]
fn two_same_model_sticks_get_two_rows() {
    let rows = merge_devices(
        &[],
        &found(&[("Stick", TWIN_1, 120.0), ("Stick", TWIN_2, 200.0)]),
        &NOW,
    );
    let keys: Vec<&str> = rows.iter().map(|r| r.key.as_str()).collect();
    assert_eq!(keys, [TWIN_2, TWIN_1]);
    assert_eq!(rows[0].instance_ids, [TWIN_2]);
    assert_eq!(rows[1].instance_ids, [TWIN_1]);
}

/// One stick moved to another USB port is still the same row, with its choice.
#[test]
fn one_stick_in_another_port_keeps_its_row() {
    let first = merge_devices(&[], &found(&[("Stick", TWIN_1, 120.0)]), &NOW);
    let mut saved = first.clone();
    set_device_choice(&mut saved, &first[0].key, MANUAL);
    let moved = merge_devices(&saved, &found(&[("Stick", TWIN_2, 90.0)]), &NOW);
    assert_eq!(moved.len(), 1);
    assert_eq!(moved[0].key, "044F|B10A|||Stick");
    assert_eq!(moved[0].instance_ids, [TWIN_2]);
    assert_eq!(moved[0].choice, MANUAL);
}

/// A second stick of the model joins: both twins take the shared row's choice, the shared row
/// lets go of their ids, and later one twin found alone stays on its own row. Fails on the old
/// code (one row).
#[test]
fn twins_split_from_a_shared_row_and_stay_split() {
    let mut saved = merge_devices(&[], &found(&[("Stick", TWIN_1, 120.0)]), &NOW);
    let shared = saved[0].key.clone();
    set_device_choice(&mut saved, &shared, MANUAL);
    let split = merge_devices(
        &saved,
        &found(&[("Stick", TWIN_1, 120.0), ("Stick", TWIN_2, 200.0)]),
        &NOW,
    );
    let row = |k: &str| split.iter().find(|r| r.key == k).expect(k).clone();
    assert_eq!(row(TWIN_1).choice, MANUAL);
    assert_eq!(row(TWIN_2).choice, MANUAL);
    assert!(row(&shared).instance_ids.is_empty());
    assert_eq!(row(&shared).rate, 0.0);
    let alone = merge_devices(&split, &found(&[("Stick", TWIN_2, 200.0)]), &NOW);
    let found_keys: Vec<&str> = alone
        .iter()
        .filter(|r| r.rate > 0.0)
        .map(|r| r.key.as_str())
        .collect();
    assert_eq!(found_keys, [TWIN_2]);
}

/// At the power-off each twin is found by its exact Windows id, and only the Automatic one is
/// switched off. Fails on the old code (one row for both, so both were switched off).
#[test]
fn each_twin_is_switched_off_by_its_own_row() {
    let mut rows = merge_devices(
        &[],
        &found(&[("Stick", TWIN_1, 120.0), ("Stick", TWIN_2, 200.0)]),
        &NOW,
    );
    set_device_choice(&mut rows, TWIN_2, MANUAL);
    let present = [TWIN_1.to_owned(), TWIN_2.to_owned()];
    let pairs = saved_pairs(&rows, &present, &|_| "Stick".to_owned());
    assert_eq!(pairs, [("Stick".to_owned(), TWIN_1.to_owned())]);
}
