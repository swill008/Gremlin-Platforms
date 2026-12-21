// SPDX-License-Identifier: GPL-3.0-only

//! The OSC page model's edits against what the old program did (`osc_rows_expected.json`, written by
//! saved answers, kept by hand): the pure functions over corpora, then the
//! edits over the shared rows with their notices, edit note, Setup trace lines and logs.

use serde_json::{json, Value};

use super::*;
use crate::osc_device::testkit::{golden, model_fixture, take_logs, traced};
use crate::osc_rows::OscRows;

fn map(value: &Value) -> Map<String, Value> {
    value.as_object().cloned().unwrap_or_default()
}

#[test]
fn the_pure_functions_give_pythons_answers() {
    let golden = golden();
    let part = &golden["settings"];
    for case in part["normalize"].as_array().unwrap() {
        assert_eq!(
            Value::Object(normalize_settings(&map(&case[0]))),
            case[1],
            "normalize {}",
            case[0]
        );
    }
    for case in part["deadzone_error"].as_array().unwrap() {
        let at = |i: usize| case[0][i].as_f64().unwrap_or(f64::NAN);
        let (low, high) = (at(0), at(1));
        // The generator's NaN is a held value in the file.
        let held = |i: usize| crate::pyjson::json_float(&case[0][i]).unwrap_or(f64::NAN);
        let (low, high) = if low.is_nan() {
            (held(0), held(1))
        } else {
            (low, high)
        };
        assert_eq!(
            deadzone_error(low, high),
            case[1].as_str().unwrap(),
            "{}",
            case[0]
        );
    }
    for case in part["row_fields"].as_array().unwrap() {
        let current = (case[1][0].as_f64().unwrap(), case[1][1].as_f64().unwrap());
        assert_eq!(
            Value::Object(row_fields(&map(&case[0]), current)),
            case[2],
            "row_fields {}",
            case[0]
        );
    }
    for case in part["parse_import_line"].as_array().unwrap() {
        let got = parse_import_line(case[0].as_str().unwrap())
            .map(|(a, s, n)| json!([a, s, n]))
            .unwrap_or(Value::Null);
        assert_eq!(got, case[1], "parse_import_line {:?}", case[0]);
    }
    for case in part["fmt_g"].as_array().unwrap() {
        let value = crate::pyjson::json_float(&case[0])
            .or_else(|| case[0].as_f64())
            .unwrap();
        assert_eq!(
            format_g(value),
            case[1].as_str().unwrap(),
            "fmt_g {}",
            case[0]
        );
    }
    let mut rows = OscRows::new(crate::osc_device::testkit::counting_ids());
    for case in part["companion_actions"].as_array().unwrap() {
        let spec = map(&case[0]);
        let mode = spec["mode"].as_str().unwrap();
        let enc_output = spec
            .get("enc_output")
            .and_then(Value::as_str)
            .unwrap_or("axis");
        let kind = crate::osc_rows::type_of_mode(mode, enc_output);
        let mut settings = spec.clone();
        settings.insert("mode".into(), json!(mode));
        let row = rows.create(kind, "/addr", None, None, &settings).unwrap();
        rows.delete(row.uid.as_str().unwrap()).unwrap();
        assert_eq!(json!(companion_actions(&row, None)), case[1], "{}", case[0]);
        assert_eq!(json!(companion_actions(&row, Some("/other"))), case[2]);
        assert_eq!(json!(companion_actions(&row, Some(""))), case[3]);
    }
}

#[test]
fn every_edit_gives_pythons_answer_notices_and_rows() {
    let golden = golden();
    let mut checked = 0;
    for (name, sc) in golden["model"].as_object().unwrap() {
        let input = &sc["input"];
        let fx = model_fixture();
        let device = &fx.device;
        let entries = input["rows"].clone();
        device.load_dict(&json!({"inputs": entries}), false);
        for a in input["actions_on"].as_array().into_iter().flatten() {
            let t = crate::osc_rows::to_enum(a[0].as_str().unwrap()).unwrap();
            fx.ports
                .actions
                .lock()
                .unwrap()
                .push((t, a[1].as_i64().unwrap()));
        }
        *fx.ports.traffic.lock().unwrap() = input["traffic"]
            .as_array()
            .into_iter()
            .flatten()
            .map(|e| {
                (
                    e["direction"].as_str().unwrap_or_default().to_owned(),
                    e.get("address")
                        .and_then(Value::as_str)
                        .unwrap_or_default()
                        .to_owned(),
                )
            })
            .collect();
        *fx.ports.pc.lock().unwrap() = input["pc"]
            .as_array()
            .into_iter()
            .flatten()
            .map(|v| v.as_str().unwrap().to_owned())
            .collect();
        assert_eq!(device.last_edit(), (0, String::new()), "{name}");
        take_logs();
        fx.hub.take();
        traced(&fx.tracer);
        for (n, step) in sc["ops"].as_array().unwrap().iter().enumerate() {
            let op = &step["op"];
            let case = format!("{name} #{n} {op}");
            let want = &step["result"];
            let row_view = |r: &Option<OscRow>| r.as_ref().map_or(Value::Null, OscRow::to_json);
            let mut select: Option<String> = None;
            match op[0].as_str().unwrap() {
                "add_input" => {
                    let (row, error) = device.add_input(&map(&op[1]));
                    assert_eq!(
                        json!({"row": row_view(&row), "error": error}),
                        *want,
                        "{case}"
                    );
                }
                "import_text" => {
                    let (added, text) = device.import_text(op[1].as_str().unwrap());
                    let added: Vec<Value> = added.iter().map(OscRow::to_json).collect();
                    assert_eq!(json!({"added": added, "text": text}), *want, "{case}");
                }
                "update_settings" => {
                    let error = device.update_settings(op[1].as_str().unwrap(), &map(&op[2]));
                    assert_eq!(json!({"error": error}), *want, "{case}");
                }
                "createConfiguredInput" => {
                    let out = device.create_configured_input(&map(&op[1]));
                    select = out.select;
                    assert_eq!(json!({"ok": out.added}), *want, "{case}");
                }
                "createMappedInput" => match device
                    .create_mapped_input(op[1].as_str().unwrap(), op[2].as_str().unwrap())
                {
                    Ok(out) => {
                        select = out.select;
                        assert_eq!(*want, json!({"ok": true}), "{case}");
                    }
                    Err(e) => assert_eq!(
                        *want,
                        json!({"error": e.to_string(), "value": e.value}),
                        "{case}"
                    ),
                },
                "importInputs" => {
                    let (text, picked) = device.import_inputs(op[1].as_str().unwrap());
                    select = picked;
                    assert_eq!(json!({"text": text}), *want, "{case}");
                }
                "companion_text" => {
                    let row = device.by_uid(op[1].as_str().unwrap()).unwrap();
                    let mut texts = Vec::new();
                    for server in input["servers"].as_array().unwrap() {
                        fx.set_server(map(server));
                        texts.push(device.companion_text(&row).unwrap());
                    }
                    assert_eq!(json!({"texts": texts}), *want, "{case}");
                }
                "seen_addresses" => {
                    assert_eq!(json!({"list": device.seen_addresses()}), *want, "{case}");
                }
                "seen_matching" => {
                    let found = device.seen_matching(op[1].as_str().unwrap(), None);
                    assert_eq!(json!({"list": found}), *want, "{case}");
                }
                other => panic!("unknown op {other}"),
            }
            let state = &step["state"];
            assert_eq!(device.to_dict()["inputs"], state["inputs"], "{case}");
            assert_eq!(device.dirty(), state["dirty"], "{case}");
            // The page's own part: `inputAdded` for what it selects comes after the notices.
            let mut notices = fx.hub.take();
            if let Some(uid) = select {
                notices.push(json!(["inputAdded", uid]));
            }
            assert_eq!(Value::Array(notices), step["notices"], "{case}");
            let (serial, label) = device.last_edit();
            assert_eq!(json!([serial, label]), step["edit"], "{case}");
            assert_eq!(json!(take_logs()), step["logs"], "{case}");
            assert_eq!(Value::Array(traced(&fx.tracer)), step["traces"], "{case}");
            checked += 1;
        }
    }
    assert!(checked > 90, "{checked}");
}

/// The temporary folder as `<DIR>`, also quoted (backslashes doubled) and with slashes.
fn scrub(text: &str, dir: &std::path::Path) -> String {
    let plain = dir.to_string_lossy().into_owned();
    text.replace(&plain.replace('\\', "\\\\"), "<DIR>")
        .replace(&plain, "<DIR>")
        .replace(&plain.replace('\\', "/"), "<DIR>")
}

#[test]
fn the_touchosc_import_gives_pythons_answers_notices_and_rows() {
    use crate::osc_device::testkit::golden_tosc_bulk;
    use crate::osc_tosc::tests::{b64, temp_dir};

    let golden = golden_tosc_bulk();
    let dir = temp_dir("import");
    for (key, data) in golden["import"]["files"].as_object().unwrap() {
        std::fs::write(
            dir.join(format!("import_{key}.tosc")),
            b64(data.as_str().unwrap()),
        )
        .unwrap();
    }
    let mut checked = 0;
    for (name, sc) in golden["import"]["scenarios"].as_object().unwrap() {
        let fx = model_fixture();
        let device = &fx.device;
        device.load_dict(&json!({"inputs": sc["input"]["rows"].clone()}), false);
        assert_eq!(device.last_edit(), (0, String::new()), "{name}");
        take_logs();
        fx.hub.take();
        traced(&fx.tracer);
        for (n, step) in sc["ops"].as_array().unwrap().iter().enumerate() {
            let op = &step["op"];
            let case = format!("{name} #{n} {op}");
            let want = &step["result"];
            let key = op[1].as_str().unwrap();
            let path = if key == "missing" {
                dir.join("missing.tosc")
            } else {
                dir.join(format!("import_{key}.tosc"))
            };
            let shown = path.to_string_lossy().into_owned();
            let chosen: Vec<i64> = op
                .get(2)
                .and_then(Value::as_array)
                .map(|a| a.iter().map(|v| v.as_i64().unwrap()).collect())
                .unwrap_or_default();
            let mut select: Option<String> = None;
            let fix_error = |mut got: Value| {
                if let Some(e) = got["error"].as_str() {
                    let e = scrub(e, &dir);
                    got["error"] =
                        Value::from(if e.starts_with("The TouchOSC layout isn't valid XML: ") {
                            "The TouchOSC layout isn't valid XML: *".to_owned()
                        } else {
                            e
                        });
                }
                got
            };
            match op[0].as_str().unwrap() {
                "preview" => {
                    let got = fix_error(device.touchosc_preview(&shown));
                    assert_eq!(got, *want, "{case}");
                }
                "preview_url" => {
                    let url = format!("file:///{}", shown.replace('\\', "/"));
                    let got = device.touchosc_preview(&url);
                    let got = json!({
                        "count": got["count"], "error": got["error"], "rows": got["rows"],
                    });
                    assert_eq!(got, *want, "{case}");
                }
                "import" => {
                    let (added, text) = device.import_touchosc(&shown, &chosen);
                    let added: Vec<Value> = added.iter().map(OscRow::to_json).collect();
                    assert_eq!(
                        json!({"added": added, "text": scrub(&text, &dir)}),
                        with_left_out_counted(want),
                        "{case}"
                    );
                }
                "slot" => {
                    let (text, picked) = device.import_touchosc_inputs(&shown, &chosen);
                    select = picked;
                    assert_eq!(
                        json!({"text": scrub(&text, &dir)}),
                        with_left_out_counted(want),
                        "{case}"
                    );
                }
                other => panic!("unknown op {other}"),
            }
            let state = &step["state"];
            assert_eq!(device.to_dict()["inputs"], state["inputs"], "{case}");
            assert_eq!(device.dirty(), state["dirty"], "{case}");
            let mut notices = fx.hub.take();
            if let Some(uid) = select {
                notices.push(json!(["inputAdded", uid]));
            }
            assert_eq!(Value::Array(notices), step["notices"], "{case}");
            let (serial, label) = device.last_edit();
            assert_eq!(json!([serial, label]), step["edit"], "{case}");
            let logs: Vec<String> = take_logs().iter().map(|l| scrub(l, &dir)).collect();
            assert_eq!(json!(logs), step["logs"], "{case}");
            let traces: Vec<Value> = traced(&fx.tracer)
                .into_iter()
                .map(|mut t| {
                    t[1] = Value::from(scrub(t[1].as_str().unwrap(), &dir));
                    t
                })
                .collect();
            assert_eq!(Value::Array(traces), step["traces"], "{case}");
            checked += 1;
        }
    }
    assert!(checked > 20, "{checked}");
    let _ = std::fs::remove_dir_all(&dir);
}

/// 82: the Add window asks before it closes. A refused address and an address an input
/// already answers come back as the reason, and nothing is added by asking. The old code
/// had no such question: the window added or failed only after it was closed.
#[test]
fn a_refused_or_duplicate_address_is_reported_before_anything_is_added() {
    let fx = model_fixture();
    let new = |address: &str| map(&json!({"address": address, "mode": "button"}));
    assert_eq!(fx.device.new_input_problem(&new("/a/1")), "");
    let why = fx.device.new_input_problem(&new("nosla"));
    assert!(!why.is_empty(), "no leading slash is refused");
    assert_eq!(fx.device.rows().len(), 0, "asking adds nothing");
    fx.device.create_configured_input(&new("/a/1"));
    assert_eq!(fx.device.rows().len(), 1);
    assert_eq!(
        fx.device.new_input_problem(&new("/A/1")),
        "/A/1 is already in the list.",
        "a duplicate is refused, whatever its case"
    );
    assert_eq!(fx.device.new_input_problem(&new("/a/2")), "");
}

/// Gripe 101: the old program's golden counts only the chosen rows it could not add ("skipped 0" above a
/// line "label (LABEL): not an input, skipped"). The count now includes the controls the layout
/// left out, so the golden's first line is raised by the number of such lines.
fn with_left_out_counted(want: &Value) -> Value {
    let mut want = want.clone();
    let Some(text) = want["text"].as_str().map(str::to_owned) else {
        return want;
    };
    let mut lines: Vec<String> = text.lines().map(str::to_owned).collect();
    let left_out = lines
        .iter()
        .skip(1)
        .filter(|l| l.ends_with(", skipped"))
        .count();
    if let Some(first) = lines.first_mut() {
        if let Some((head, count)) = first.rsplit_once(", skipped ") {
            if let Ok(n) = count.parse::<usize>() {
                *first = format!("{head}, skipped {}", n + left_out);
            }
        }
    }
    want["text"] = Value::String(lines.join("\n"));
    want
}
