// SPDX-License-Identifier: GPL-3.0-only

//! The Configure Module input list's rules against the "input" part of
//! `module_window/testdata/golden.json`, kept by hand by running the real
//! `DriverInputModel` (over fakes for the module file, the device info, the keyboard tables
//! and OSC's rows). Every step is replayed here and must come out the same, including the
//! order of the model's signals and the module files a Save writes.

use super::*;

fn golden() -> Value {
    serde_json::from_str(include_str!("../module_window/testdata/golden.json")).unwrap()
}

fn s(v: &Value) -> &str {
    v.as_str().unwrap()
}

fn key_of(v: &Value) -> Key {
    Key {
        scan_code: v[0].as_i64().unwrap(),
        extended: v[1].as_bool().unwrap(),
        name: s(&v[2]).to_string(),
    }
}

fn effect_json(effect: &Effect) -> Value {
    match effect {
        Effect::BeginReset => json!(["BeginReset"]),
        Effect::EndReset => json!(["EndReset"]),
        Effect::Changed => json!(["Changed"]),
        Effect::UserEdited => json!(["UserEdited"]),
        Effect::UndoChanged => json!(["UndoChanged"]),
        Effect::RowActivated(i) => json!(["RowActivated", i]),
        Effect::DataChanged { first, last, roles } => json!(["DataChanged", first, last, roles]),
        // The old program's two calls, as the fake model recorded them.
        Effect::RowInserted(at) => json!(["Inserted", at]),
    }
}

/// The old program records `BeginInsert, EndInsert` for the insert; fold them to one entry.
fn fold_inserts(effects: &[Value]) -> Vec<Value> {
    let mut out = Vec::new();
    let mut i = 0;
    while i < effects.len() {
        if effects[i][0] == "BeginInsert" {
            out.push(json!(["Inserted", effects[i][1]]));
            i += 2;
        } else {
            out.push(effects[i].clone());
            i += 1;
        }
    }
    out
}

fn state_json(m: &Input) -> Value {
    json!({
        "rows": m.rows.iter().map(|r| {
            let mut row = Map::new();
            for role in ROLES {
                row.insert(role.to_string(), r.value(role));
            }
            if let Some(uid) = &r.uid {
                row.insert("uid".into(), json!(uid));
            }
            Value::Object(row)
        }).collect::<Vec<_>>(),
        "undo": m.undo.len(),
        "redo": m.redo.len(),
        "canUndo": m.can_undo(),
        "canRedo": m.can_redo(),
        "guid": m.guid,
        "name": m.device_name,
        "readFromDevice": m.read_from_device,
        "namesLoaded": m.names_loaded,
        "litIndex": m.lit_index,
        "isOsc": m.is_osc(),
    })
}

/// A row as the old program's dict holds it, with `lit` and the rest compared field by field.
fn rows_equal(got: &Value, want: &Value, what: &str) {
    let got = got.as_array().unwrap();
    let want = want.as_array().unwrap();
    assert_eq!(got.len(), want.len(), "row count {what}");
    for (i, (g, w)) in got.iter().zip(want).enumerate() {
        assert_eq!(g, w, "row {i} {what}");
    }
}

fn joy_of(spec: &Value) -> JoyEvent {
    JoyEvent {
        synthetic: spec["synthetic"].as_bool().unwrap_or(false),
        event_type: match spec["type"].as_str().unwrap_or("button") {
            "axis" => JoyType::Axis,
            "hat" => JoyType::Hat,
            "button" => JoyType::Button,
            _ => JoyType::Other,
        },
        value: match &spec["value"] {
            Value::Null => JoyValue::None,
            Value::Number(n) => JoyValue::Num(n.as_f64().unwrap()),
            Value::Array(a) => JoyValue::Pair(a[0].as_i64().unwrap(), a[1].as_i64().unwrap()),
            Value::String(t) => JoyValue::Text(t.clone()),
            other => panic!("value {other}"),
        },
        is_pressed: spec["is_pressed"].as_bool(),
        identifier: spec["identifier"].as_i64(),
    }
}

#[test]
fn every_input_scenario_replays_like_python() {
    let g = golden();
    let listed: Vec<Key> = g["input"]["listed"]
        .as_array()
        .unwrap()
        .iter()
        .map(key_of)
        .collect();
    let by_code: Vec<Key> = g["input"]["by_code"]
        .as_array()
        .unwrap()
        .iter()
        .map(key_of)
        .collect();
    let mut steps_run = 0;
    let mut saves_run = 0;
    for scn in g["input"]["scenarios"].as_array().unwrap() {
        // D-OFFLINE-EDIT (03 S46, S150): the old program refused every edit and Save of an unplugged
        // stick; it is edited now. That scenario is covered by the Rust tests below.
        if s(&scn["name_"]) == "stick unplugged" {
            continue;
        }
        let doc = scn["doc"].as_object().unwrap().clone();
        let claim = Claim::read(&doc);
        let connected = scn["connected"].as_bool().unwrap_or(true);
        let info = scn["info"].as_object().map(|i| {
            DeviceInfo::full(
                i["axes"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|a| a.as_i64().unwrap())
                    .collect(),
                i["buttons"].as_i64().unwrap(),
                i["hats"].as_i64().unwrap(),
            )
        });
        let osc: Vec<OscItem> = scn["osc"]
            .as_array()
            .map(|a| {
                a.iter()
                    .map(|i| OscItem {
                        axis: i["axis"].as_bool().unwrap(),
                        input_id: i["id"].as_i64().unwrap(),
                        uid: s(&i["uid"]).to_string(),
                        label: s(&i["label"]).to_string(),
                    })
                    .collect()
            })
            .unwrap_or_default();
        let resolve = |scan: i64, ext: bool| -> Option<Key> {
            by_code
                .iter()
                .find(|k| k.scan_code == scan && k.extended == ext)
                .cloned()
        };
        let mut m = Input::new();
        let mut live_connected = connected;
        for step in scn["steps"].as_array().unwrap() {
            let op = step["op"].as_array().unwrap();
            let name = s(&op[0]);
            let was_connected = m.connected;
            match name {
                "loadDevice" => {
                    let (guid, dev) = (s(&op[1]), s(&op[2]));
                    m.begin_load(guid, dev);
                    if m.is_keyboard() {
                        let mut saved: Vec<i64> =
                            claim.keys.iter().map(|k| i64::from(*k)).collect();
                        // The old program walks `set(ints)`; the golden's own set order is not
                        // reproduced here: rows for unlisted keys are checked by id below.
                        saved.sort_unstable();
                        let want_order: Vec<i64> = scn["set_order"]
                            .as_array()
                            .map(|a| a.iter().map(|v| v.as_i64().unwrap()).collect())
                            .unwrap_or(saved);
                        let rows = keyboard_rows(&claim, &listed, &want_order, &resolve);
                        m.set_rows(rows);
                    } else if m.is_osc() {
                        m.set_rows(osc_rows(&osc, &claim));
                    } else {
                        m.load_device(info.as_ref(), &claim, &|_, _| live_connected);
                    }
                }
                "setClaimed" => m.set_claimed(op[1].as_i64().unwrap(), op[2].as_bool().unwrap()),
                "setFriendly" => m.set_friendly(op[1].as_i64().unwrap(), s(&op[2])),
                "markPressed" => m.mark_pressed(s(&op[1]), op[2].as_i64().unwrap()),
                "undo" => m.undo(),
                "redo" => m.redo(),
                "saveBlockedReason" => {}
                "set_connected" => live_connected = op[1].as_bool().unwrap(),
                "_device_list_changed" => {
                    let now = op[1].as_bool().unwrap();
                    live_connected = now;
                    if let DeviceListAction::Merge { .. } = m.device_list_changed(&|_| now) {
                        m.merge_live(info.as_ref().unwrap(), &claim);
                    }
                }
                "_on_joy" => {
                    if m.rows.is_empty() {
                        // The old program returns before looking at the event.
                    } else if let Some((kind, hid)) = joy_press(&joy_of(&op[1])) {
                        m.mark_pressed(kind, hid);
                    }
                }
                "_on_key" => {
                    let spec = &op[1];
                    if m.is_keyboard() {
                        let ident = spec["identifier"]
                            .as_array()
                            .map(|a| (a[0].as_i64().unwrap(), a[1].as_bool().unwrap()));
                        if let Some((scan, ext)) = key_event_press(
                            spec["synthetic"].as_bool().unwrap_or(false),
                            spec["is_pressed"].as_bool(),
                            spec["typing"].as_bool().unwrap_or(false),
                            ident,
                        ) {
                            let label = resolve(scan, ext)
                                .map_or_else(|| format!("Key {scan}"), |k| k.name);
                            m.key_pressed(scan, ext, &label);
                        }
                    }
                }
                other => panic!("unknown op {other}"),
            }
            steps_run += 1;
            let label = format!("{} / {}", scn["name_"], step["op"]);
            let effects: Vec<Value> = m.take_effects().iter().map(effect_json).collect();
            let mut want = fold_inserts(step["effects"].as_array().unwrap());
            // 03 S150: a stick going or coming back tells the window, which shows or hides its
            // line. The old program said nothing.
            if op[0] == "_device_list_changed" && m.connected != was_connected {
                want.insert(0, effect_json(&Effect::Changed));
            }
            assert_eq!(effects, want, "effects of {label}");
            let got = state_json(&m);
            let want_state = &step["state"];
            // Gripe 94: the golden is the old program's "Axis N"; a stick's axis rows now read the one
            // axis-name table ("X Axis", 02 S150). OSC rows keep their own wording.
            let mut want_rows = want_state["rows"].clone();
            if info.is_some() {
                use gremlin_core::references::{axis_long_name, IdKey};
                for row in want_rows.as_array_mut().unwrap() {
                    if row["kind"] == "axis" {
                        let id = row["hwId"].as_i64().unwrap();
                        assert_eq!(row["label"], format!("Axis {id}"), "{label}");
                        row["label"] = json!(axis_long_name(&IdKey::Num(id)));
                    }
                }
            }
            rows_equal(&got["rows"], &want_rows, &label);
            for key in [
                "undo",
                "redo",
                "canUndo",
                "canRedo",
                "guid",
                "name",
                "readFromDevice",
                "namesLoaded",
                "litIndex",
                "isOsc",
            ] {
                assert_eq!(got[key], want_state[key], "{key} after {label}");
            }
        }
        // Save, on a fresh document each time, as the old program did (the rows are as the steps left
        // them).
        for save in scn["saves"].as_array().unwrap() {
            saves_run += 1;
            let args = save["args"].as_array().unwrap();
            let label = format!("{} save {}", scn["name_"], save["args"]);
            let name = if s(&args[0]).is_empty() {
                m.device_name.clone()
            } else {
                s(&args[0]).to_string()
            };
            if !m.save_blocked_reason().is_empty() {
                assert_eq!(save["ok"], json!(false), "{label}");
                continue;
            }
            let input = m.save_input();
            let params = SaveParams {
                name: name.clone(),
                direction: args.get(1).map(|v| s(v).to_string()).unwrap_or_default(),
                guid: m.guid.clone(),
                connected: save["connected"].as_bool().unwrap_or(true),
                keyboard: m.is_keyboard(),
                photo: args
                    .get(2)
                    .map(|v| s(v).trim().to_string())
                    .unwrap_or_default(),
                remove_image: args.get(3).and_then(Value::as_bool).unwrap_or(false),
            };
            let mut doc = save["doc"].as_object().unwrap().clone();
            apply_claim(
                &mut doc,
                &input,
                &params,
                &mut |d, photo| {
                    d.insert("_photo".into(), json!(photo));
                },
                &|r| format!("n:{r}"),
            );
            let written = Value::Object(doc);
            if save["corrupt"].as_bool().unwrap_or(false) {
                let mut cut = written.clone();
                let buttons = cut["claim"]["buttons"].as_array().unwrap().clone();
                cut["claim"]["buttons"] = json!(&buttons[..buttons.len() - 1]);
                assert_eq!(claim_mismatch(&cut, &input), Some("buttons"), "{label}");
                assert_eq!(save["ok"], json!(false), "{label}");
                continue;
            }
            assert_eq!(claim_mismatch(&written, &input), None, "{label}");
            assert_eq!(save["ok"], json!(true), "{label}");
            // Same keys in the same order, as the file is written.
            assert_eq!(
                serde_json::to_string(&written).unwrap(),
                serde_json::to_string(&save["file"]).unwrap(),
                "{label}"
            );
        }
    }
    assert!(steps_run > 150, "ran {steps_run} steps");
    assert!(saves_run >= 12, "ran {saves_run} saves");
}

#[test]
fn undo_keeps_a_hundred_steps() {
    let mut m = Input::new();
    m.set_rows(vec![InputRow::new(
        "button",
        1,
        "Button 1".into(),
        false,
        Value::String(String::new()),
    )]);
    for i in 0..110 {
        m.set_friendly(0, &format!("n{i}"));
    }
    assert_eq!(m.undo.len(), UNDO_STEPS);
}

#[test]
fn roles_are_numbered_after_user_role() {
    assert_eq!(role_id("kind"), Some(USER_ROLE + 1));
    assert_eq!(role_id("claimed"), Some(ROLE_CLAIMED));
    assert_eq!(role_id("friendly"), Some(ROLE_FRIENDLY));
    assert_eq!(role_id("lit"), Some(ROLE_LIT));
    assert_eq!(role_id("nope"), None);
}

fn three_rows(ticks: [bool; 3]) -> Input {
    let mut m = Input::new();
    m.set_rows(
        ticks
            .iter()
            .enumerate()
            .map(|(i, on)| {
                InputRow::new(
                    "button",
                    i as i64 + 1,
                    format!("Button {}", i + 1),
                    *on,
                    Value::String(String::new()),
                )
            })
            .collect(),
    );
    m.take_effects();
    m
}

fn ticks(m: &Input) -> Vec<bool> {
    m.rows.iter().map(|r| r.claimed).collect()
}

// Gripe 80: Select All and Clear All are one Undo step each and change only the screen.
// (Fails on the old code: there is no set_all_claimed, so the file does not even compile.)
#[test]
fn tick_all_and_clear_all_are_one_undo_step_each() {
    let mut m = three_rows([true, false, false]);
    m.set_all_claimed(true);
    assert_eq!(ticks(&m), [true, true, true]);
    assert_eq!(m.undo.len(), 1);
    // One change signal for the whole list, and the window is marked edited.
    let fx = m.take_effects();
    assert_eq!(
        fx.iter()
            .filter(|e| matches!(
                e,
                Effect::DataChanged {
                    first: 0,
                    last: 2,
                    ..
                }
            ))
            .count(),
        1
    );
    assert!(fx.iter().any(|e| matches!(e, Effect::UserEdited)));
    m.set_all_claimed(false);
    assert_eq!(ticks(&m), [false, false, false]);
    assert_eq!(m.undo.len(), 2);
    m.undo();
    assert_eq!(ticks(&m), [true, true, true]);
    m.undo();
    assert_eq!(ticks(&m), [true, false, false]);
    assert!(!m.can_undo());
}

#[test]
fn tick_all_with_every_row_already_ticked_is_no_step() {
    let mut m = three_rows([true, true, true]);
    m.set_all_claimed(true);
    assert!(!m.can_undo());
    assert!(m.take_effects().is_empty());
    let mut none = Input::new();
    none.set_rows(Vec::new());
    none.set_all_claimed(true);
    assert!(!none.can_undo());
}

// ---- D-OFFLINE-EDIT (03 S46, S150, S151): a stick that isn't plugged in is edited ----------

const STICK: &str = "{AAAAAAAA-0000-0000-0000-000000000001}";

fn stored(buttons: &[i64], axes: &[i64], complete: bool) -> DeviceInfo {
    DeviceInfo {
        axis_ids: axes.to_vec(),
        button_ids: buttons.to_vec(),
        hat_ids: Vec::new(),
        complete,
    }
}

fn claim_of(doc: Value) -> Claim {
    Claim::read(doc.as_object().unwrap())
}

/// A setup opened for a stick that isn't plugged in, from what its folder keeps.
fn unplugged(info: &DeviceInfo, claim: &Claim) -> Input {
    let mut m = Input::new();
    m.begin_load(STICK, "Stick");
    m.load_device(Some(info), claim, &|_, _| false);
    m.take_effects();
    m
}

// Fails on the old code: an unplugged stick set `not_connected`, so Save was refused
// (`save_blocked_reason` was "Plug in Stick to change its setup. ...").
#[test]
fn an_unplugged_stick_with_a_list_can_be_edited_and_saved() {
    let claim =
        claim_of(json!({"claim": {"buttons": [3], "axes": [2], "friendly": {"button:3": "Fire"}}}));
    let mut m = unplugged(&stored(&[3], &[2], false), &claim);
    assert_eq!(m.rows.len(), 2);
    assert!(m.shows_not_connected());
    assert!(!m.list_complete);
    assert_eq!(m.save_blocked_reason(), "");
    m.set_claimed(1, false);
    m.set_friendly(1, "Fire 2");
    let input = m.save_input();
    // Axis 2 stays selected, button 3 is cleared, and the name is the one changed here.
    assert_eq!(input.axes, vec![2]);
    assert!(input.buttons.is_empty());
    assert_eq!(
        input.edited,
        vec![("button:3".to_owned(), "Fire 2".to_owned())]
    );
}

// Fails on the old code: the rows were `1..=count`, so a stick with axes 1, 3 and 6 listed
// "Axis 1, 2, 3" and a gap in the buttons could not be shown.
#[test]
fn rows_follow_the_known_ids_with_their_gaps() {
    let info = DeviceInfo {
        axis_ids: vec![1, 3, 6],
        button_ids: vec![1, 2, 5],
        hat_ids: vec![2],
        complete: false,
    };
    let m = unplugged(&info, &Claim::default());
    let ids: Vec<(String, i64)> = m.rows.iter().map(|r| (r.kind.clone(), r.hw_id)).collect();
    assert_eq!(
        ids,
        [
            ("axis", 1),
            ("axis", 3),
            ("axis", 6),
            ("button", 1),
            ("button", 2),
            ("button", 5),
            ("hat", 2)
        ]
        .map(|(k, i)| (k.to_owned(), i))
    );
    // A whole list from the stored numbers has no gaps and says so.
    let whole = unplugged(&DeviceInfo::full(vec![1, 2], 3, 1), &Claim::default());
    assert!(whole.list_complete);
    assert_eq!(whole.rows.len(), 6);
}

// DEV10. Fails on the old code: a connected stick with an empty list could save (the claim
// was written empty and wiped its ticks).
#[test]
fn a_stick_with_an_empty_list_never_saves() {
    let mut m = Input::new();
    m.begin_load(STICK, "Stick");
    m.load_device(Some(&DeviceInfo::default()), &Claim::default(), &|_, _| {
        true
    });
    assert!(!m.save_blocked_reason().is_empty());
    let mut unknown = Input::new();
    unknown.begin_load(STICK, "Stick");
    unknown.load_device(None, &Claim::default(), &|_, _| false);
    assert!(!unknown.save_blocked_reason().is_empty());
    assert!(!unknown.shows_not_connected(), "no list, no line");
    // Keyboard, OSC and Xbox are never blocked.
    let mut keyboard = Input::new();
    keyboard.begin_load(gremlin_core::event::UUID_KEYBOARD, "Keyboard");
    keyboard.set_rows(Vec::new());
    assert_eq!(keyboard.save_blocked_reason(), "");
}

// Fails on the old code: plugging the stick in reloaded the list (`Reload`), so the ticks, the
// names and the Undo steps made while it was unplugged were gone.
#[test]
fn plugging_in_keeps_the_edits_on_screen() {
    let saved = claim_of(json!({"claim": {"buttons": [3], "friendly": {}}}));
    let mut m = unplugged(&stored(&[3], &[], false), &saved);
    m.set_claimed(0, false);
    m.set_friendly(0, "Trigger");
    assert!(!m.take_effects().is_empty());
    match m.device_list_changed(&|_| true) {
        DeviceListAction::Merge { .. } => {}
        other => panic!("{other:?}"),
    }
    m.merge_live(&DeviceInfo::full(vec![1], 4, 0), &saved);
    let fx = m.take_effects();
    assert!(
        !fx.contains(&Effect::UserEdited),
        "nothing is marked as edited by the merge"
    );
    // The live list is there (axis 1, buttons 1-4), the edits on button 3 stay.
    assert_eq!(m.rows.len(), 5);
    assert!(m.list_complete && !m.shows_not_connected());
    let button3 = m
        .rows
        .iter()
        .find(|r| r.kind == "button" && r.hw_id == 3)
        .unwrap();
    assert!(!button3.claimed);
    assert_eq!(text_or_empty(&button3.friendly), "Trigger");
    // Only the name changed here is written; Undo steps from before the merge still work and
    // leave the new rows as the file has them (not selected).
    assert_eq!(
        m.save_input().edited,
        vec![("button:3".to_owned(), "Trigger".to_owned())]
    );
    m.undo();
    m.undo();
    let ticked: Vec<i64> = m
        .rows
        .iter()
        .filter(|r| r.claimed)
        .map(|r| r.hw_id)
        .collect();
    assert_eq!(ticked, vec![3]);
    assert!(!m.can_undo());
}

// Unplugged while the setup is open: everything stays, and Save still works.
#[test]
fn unplugging_keeps_the_list_and_save() {
    let mut m = Input::new();
    m.begin_load(STICK, "Stick");
    m.load_device(
        Some(&DeviceInfo::full(vec![1], 2, 0)),
        &Claim::default(),
        &|_, _| true,
    );
    m.set_claimed(1, true);
    m.take_effects();
    assert!(!m.shows_not_connected());
    assert_eq!(m.device_list_changed(&|_| false), DeviceListAction::Nothing);
    assert!(
        m.take_effects().contains(&Effect::Changed),
        "the line comes on"
    );
    assert!(m.shows_not_connected());
    assert_eq!(m.save_blocked_reason(), "");
    // Button 1 was selected on screen (the second row), nothing else.
    assert_eq!(m.save_input().buttons, vec![1]);
    assert!(m.save_input().axes.is_empty());
}

// Fails on the old code: a Save of an unplugged stick wrote the id it was opened with over the
// file's own `boundGuidLocal` and `boundName` (03 S109: it leaves the stored id as it is).
#[test]
fn saving_an_unplugged_stick_keeps_its_stored_id_and_the_rest_of_the_file() {
    let mut doc = json!({
        "kind": "control.hardware", "device": "Stick", "direction": "source",
        "boundName": "Stick (old name)", "boundGuidLocal": "{11111111-0000-0000-0000-000000000009}",
        "claim": {"buttons": [1], "axes": [], "hats": [], "keys": [], "friendly": {}},
        "calibration": {"a": 1}, "nodes": [1, 2], "space": "pixel"
    })
    .as_object()
    .unwrap()
    .clone();
    let mut m = unplugged(
        &stored(&[1, 2], &[], false),
        &claim_of(Value::Object(doc.clone())),
    );
    m.set_claimed(1, true);
    let input = m.save_input();
    let p = SaveParams {
        name: "Stick".into(),
        direction: "source".into(),
        guid: STICK.into(),
        connected: false,
        keyboard: false,
        photo: String::new(),
        remove_image: false,
    };
    apply_claim(&mut doc, &input, &p, &mut |_, _| {}, &|r| r.to_owned());
    assert_eq!(
        doc["boundGuidLocal"],
        "{11111111-0000-0000-0000-000000000009}"
    );
    assert_eq!(doc["boundName"], "Stick (old name)");
    assert_eq!(doc["claim"]["buttons"], json!([1, 2]));
    assert_eq!(doc["calibration"], json!({"a": 1}));
    assert_eq!(doc["nodes"], json!([1, 2]));
    assert_eq!(doc["space"], "pixel");
    // Plugged in, the id is recorded again (a stick found by name under a new id).
    let p = SaveParams {
        connected: true,
        ..p
    };
    apply_claim(&mut doc, &input, &p, &mut |_, _| {}, &|r| r.to_owned());
    assert_eq!(doc["boundGuidLocal"], STICK);
}

#[test]
fn page_default_is_the_device_map_page_written_as_before() {
    // The page keys a saved doc gets come from the one owner (`device_map::hardware::page_size`).
    let text: Vec<String> = ["pageW", "pageH", "photoWell"]
        .iter()
        .map(|k| serde_json::to_string(&page_default(k)).unwrap())
        .collect();
    assert_eq!(text, ["32000", "18000", "0.75"]);
}
