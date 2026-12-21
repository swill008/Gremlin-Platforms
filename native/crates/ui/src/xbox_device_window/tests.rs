// SPDX-License-Identifier: GPL-3.0-only

//! Golden tests: `testdata/golden.json` is what the old program models answered over fakes
//! (saved answers, kept by hand); every case is replayed through the Rust rules.

use super::*;
use std::sync::OnceLock;

fn golden() -> &'static Value {
    static G: OnceLock<Value> = OnceLock::new();
    G.get_or_init(|| {
        serde_json::from_str(include_str!("testdata/golden.json")).expect("golden.json parses")
    })
}

fn s(v: &Value) -> String {
    v.as_str().expect("string").to_string()
}

fn kind_of_word(w: &str) -> InputKind {
    match w {
        "axis" => InputKind::Axis,
        "button" => InputKind::Button,
        "hat" => InputKind::Hat,
        _ => InputKind::Other,
    }
}

fn devices(v: &Value) -> Vec<Device> {
    v.as_array()
        .unwrap()
        .iter()
        .map(|d| Device {
            guid: s(&d["guid"]),
            name: s(&d["name"]),
            items: d["items"]
                .as_array()
                .unwrap()
                .iter()
                .map(|i| Item {
                    kind: kind_of_word(i["kind"].as_str().unwrap()),
                    id: i["id"].as_i64(),
                    text: s(&i["text"]),
                    maps: i["maps"]
                        .as_array()
                        .unwrap()
                        .iter()
                        .map(|m| (m[0].as_i64().unwrap(), s(&m[1])))
                        .collect(),
                })
                .collect(),
        })
        .collect()
}

fn profile(name: &str) -> Vec<Device> {
    devices(&golden()["profiles"][name])
}

/// A row without the roles that hold their default (the shape the golden keeps).
fn thin(row: &ListRow) -> Value {
    let Value::Object(map) = row.to_json() else {
        unreachable!()
    };
    Value::Object(
        map.into_iter()
            .filter(|(k, v)| *v != role_default(k))
            .collect(),
    )
}

#[test]
fn roles_and_defaults_match_python() {
    let g = golden();
    let names: Vec<String> = g["roles"].as_array().unwrap().iter().map(s).collect();
    assert_eq!(names, ROLES.map(String::from).to_vec());
    for (name, value) in g["role_defaults"].as_object().unwrap() {
        assert_eq!(&role_default(name), value, "default of {name}");
    }
    assert_eq!(g["role_defaults"].as_object().unwrap().len(), ROLES.len());
    assert_eq!(role_id("rowKind"), Some(USER_ROLE + 1));
    assert_eq!(role_id("sending"), Some(USER_ROLE + 35));
    assert_eq!(role_id("nope"), None);
    assert_eq!(g["poll_ms"].as_u64().unwrap(), u64::from(POLL_MS));
}

#[test]
fn choices_and_filters_match_python() {
    let g = golden();
    let want: Vec<(String, String)> = g["type_choices"]
        .as_array()
        .unwrap()
        .iter()
        .map(|c| (s(&c["label"]), s(&c["value"])))
        .collect();
    let have: Vec<(String, String)> = TYPE_CHOICES
        .iter()
        .map(|(l, v)| (l.to_string(), v.to_string()))
        .collect();
    assert_eq!(have, want);
    let want: Vec<(String, String)> = g["filters"]
        .as_array()
        .unwrap()
        .iter()
        .map(|c| (s(&c["label"]), s(&c["name"])))
        .collect();
    let have: Vec<(String, String)> = FILTERS
        .iter()
        .map(|(l, v)| (l.to_string(), v.to_string()))
        .collect();
    assert_eq!(have, want);
}

#[test]
fn targets_match_python() {
    let want = golden()["targets"].as_array().unwrap();
    assert_eq!(want.len(), TARGETS.len());
    for (i, t) in want.iter().enumerate() {
        assert_eq!(s(&t["value"]), TARGETS[i].0);
        assert_eq!(s(&t["label"]), TARGETS[i].1);
        assert_eq!(s(&t["kind"]), target_kind(TARGETS[i].0));
        assert_eq!(s(&t["type"]), type_of(TARGETS[i].0));
        assert_eq!(s(&t["list_kind"]), kind_of(TARGETS[i].0));
        assert_eq!(ListLive::kind_at(i as i64), kind_of(TARGETS[i].0));
    }
    assert_eq!(ListLive::kind_at(-1), "");
    assert_eq!(ListLive::kind_at(22), "");
}

#[test]
fn the_core_target_names_are_the_same_table() {
    use gremlin_core::output::XboxTarget as T;
    let all = [
        T::LeftStickX,
        T::LeftStickY,
        T::RightStickX,
        T::RightStickY,
        T::LeftTrigger,
        T::RightTrigger,
        T::A,
        T::B,
        T::X,
        T::Y,
        T::LeftShoulder,
        T::RightShoulder,
        T::LeftThumb,
        T::RightThumb,
        T::Start,
        T::Back,
        T::Guide,
        T::DpadUp,
        T::DpadDown,
        T::DpadLeft,
        T::DpadRight,
        T::Dpad,
    ];
    for (i, t) in all.iter().enumerate() {
        assert_eq!(t.name(), TARGETS[i].0);
    }
}

#[test]
fn chip_and_axis_names_and_guid_keys_match_python() {
    let g = golden();
    for (name, want) in g["chips_short"].as_object().unwrap() {
        assert_eq!(xbox_chip(name), s(want), "chip of {name:?}");
    }
    for (n, want) in g["axis_short"].as_object().unwrap() {
        assert_eq!(axis_short(n.parse().unwrap()), s(want), "axis {n}");
    }
    for (raw, want) in g["guid_keys"].as_object().unwrap() {
        assert_eq!(guid_key(raw), s(want), "guid {raw:?}");
    }
}

#[test]
fn list_rows_match_python_for_every_profile_pad_and_filter() {
    let cases = golden()["list"].as_array().unwrap();
    assert!(cases.len() > 150);
    for c in cases {
        let devs = profile(c["profile"].as_str().unwrap());
        let pad = c["pad"].as_i64().unwrap();
        let mut live = ListLive::default();
        live.set_pad_id(c["pad_arg"].as_i64().unwrap());
        assert_eq!(live.pad_id, pad);
        let f = c["filter"].as_array().unwrap();
        let filter = Filter::set(
            f[0].as_str().unwrap(),
            f[1].as_str().unwrap(),
            f[2].as_bool().unwrap(),
        );
        let rows = build_rows(&devs, live.pad_id, &filter);
        let have: Vec<Value> = rows.iter().map(thin).collect();
        assert_eq!(
            &Value::Array(have),
            &c["rows"],
            "case {} {} {:?}",
            c["profile"],
            pad,
            f
        );
        assert_eq!(parent_count(&rows), c["parentCount"].as_i64().unwrap());
        let keys: Vec<String> = (-1..=rows.len() as i64).map(|i| key_at(&rows, i)).collect();
        let want: Vec<String> = c["keys"].as_array().unwrap().iter().map(s).collect();
        assert_eq!(keys, want);
    }
}

#[test]
fn selection_keeps_parent_rows_only() {
    let g = &golden()["selection"];
    let input: Vec<String> = g["in"].as_array().unwrap().iter().map(s).collect();
    let want: Vec<String> = g["out"].as_array().unwrap().iter().map(s).collect();
    assert_eq!(selection_keys(&input), want);
}

#[test]
fn chip_rows_match_python() {
    let cases = golden()["chips"].as_array().unwrap();
    assert!(cases.len() >= 12);
    for c in cases {
        let devs = profile(c["profile"].as_str().unwrap());
        let rows = pad_chips(
            &devs,
            c["pad"].as_i64().unwrap(),
            c["pad_label"].as_str().unwrap(),
        );
        let have = Value::Array(rows.iter().map(ChipRow::to_json).collect());
        assert_eq!(have, c["rows"], "{} pad {}", c["profile"], c["pad"]);
        assert_eq!(axis_lines(&rows), c["axisLines"].as_i64().unwrap());
        assert_eq!(button_lines(&rows), c["buttonLines"].as_i64().unwrap());
    }
}

fn bound(v: &Value) -> Vec<BoundRef> {
    v.as_array()
        .unwrap()
        .iter()
        .map(|b| (b[0].as_i64().unwrap(), s(&b[1]), s(&b[2]), s(&b[3])))
        .collect()
}

fn sections_of(v: &Value) -> Vec<Section> {
    v.as_array()
        .unwrap()
        .iter()
        .map(|r| Section {
            pad_id: r["padId"].as_i64().unwrap(),
            title: s(&r["title"]),
            driven_by: s(&r["drivenBy"]),
            bound_count: r["boundCount"].as_i64().unwrap(),
        })
        .collect()
}

#[test]
fn pad_sections_and_their_update_match_python() {
    let cases = golden()["sections"].as_array().unwrap();
    assert!(cases.len() > 20);
    let mut updates = std::collections::HashSet::new();
    for c in cases {
        let pads: Vec<i64> = c["pads_on"]
            .as_array()
            .unwrap()
            .iter()
            .map(|p| p.as_i64().unwrap())
            .collect();
        let rows = build_sections(&pads, &bound(&c["bound"]));
        let have = Value::Array(rows.iter().map(Section::to_json).collect());
        assert_eq!(have, c["rows"], "{} {:?}", c["profile"], pads);
        if let Some(before) = c.get("before") {
            let update = sections_update(&sections_of(before), &rows);
            let word = match update {
                SectionsUpdate::Same => "none",
                SectionsUpdate::DataChanged => "data",
                SectionsUpdate::Reset => "reset",
            };
            assert_eq!(
                word,
                c["event"].as_str().unwrap(),
                "{} {:?}",
                c["profile"],
                pads
            );
            updates.insert(word);
        }
    }
    // The golden exercises all three outcomes.
    assert_eq!(updates.len(), 3, "{updates:?}");
}

fn snap(v: &Value) -> HashMap<String, f64> {
    v.as_object()
        .unwrap()
        .iter()
        .map(|(k, x)| (k.clone(), x.as_f64().unwrap()))
        .collect()
}

#[test]
fn list_live_matches_python() {
    for case in golden()["list_live"].as_array().unwrap() {
        let mut live = ListLive::default();
        for step in case["steps"].as_array().unwrap() {
            let op = step["op"].as_str().unwrap();
            let arg = &step["arg"];
            match op {
                "pad" => {
                    live.set_pad_id(arg.as_i64().unwrap());
                }
                "live" => {
                    let c = live.set_live_active(arg.as_bool().unwrap());
                    if c.poll_now {
                        // The model reads the snapshot at once; the fake has none.
                        live.poll(&HashMap::new());
                    }
                }
                _ => {
                    live.poll(&snap(arg));
                }
            }
            // The old program reads the snapshot each step at the moment it is set; the fake state
            // for a step is the last "snap" argument, which the loop above has applied.
            assert_eq!(live.pad_id, step["pad"].as_i64().unwrap(), "{op} {arg}");
            assert_eq!(live.live_active, step["live"].as_bool().unwrap());
            assert_eq!(
                live.stamp,
                step["stamp"].as_i64().unwrap(),
                "stamp after {op} {arg}"
            );
            let values: Vec<f64> = (-1..24).map(|i| live.value_at(i)).collect();
            let want: Vec<f64> = step["values"]
                .as_array()
                .unwrap()
                .iter()
                .map(|v| v.as_f64().unwrap())
                .collect();
            assert_eq!(values, want, "values after {op} {arg}");
            let kinds: Vec<&str> = (-1..24).map(ListLive::kind_at).collect();
            let want: Vec<String> = step["kinds"].as_array().unwrap().iter().map(s).collect();
            assert_eq!(kinds, want);
        }
    }
}

#[test]
fn pad_live_matches_python() {
    for case in golden()["pad_live"].as_array().unwrap() {
        let seq = case["seq"].as_array().unwrap();
        let mut live = PadLive::default();
        let mut axis_timer = false;
        let mut polling = false;
        for (i, step) in case["steps"].as_array().unwrap().iter().enumerate() {
            let op = seq[i][0].as_str().unwrap();
            let arg = &seq[i][1];
            let emit = match op {
                "event" => live.on_event(&LiveEvent {
                    guid: s(&arg["guid"]),
                    identifier: arg["id"].as_i64(),
                    kind: kind_of_word(arg["kind"].as_str().unwrap()),
                    value: arg["value"].as_f64(),
                    pressed: arg["pressed"].as_bool().unwrap_or(false),
                }),
                "flush" => live.flush_axes(),
                "snap" => live.poll(&snap(arg)),
                "pad" => live.set_pad_id(arg.as_i64().unwrap()),
                _ => live.set_active(arg.as_bool().unwrap()),
            };
            if emit.start_axis_timer {
                axis_timer = true;
            }
            if op == "flush" || emit.stop_axis_timer {
                axis_timer = false;
            }
            if let Some(p) = emit.poll {
                polling = p;
            }
            if emit.poll_now {
                // The fake output module holds the pad's last snapshot ({} unless a "snap"
                // set one); the model reads it now.
                let _ = live.poll(&HashMap::new());
            }
            assert_eq!(
                live.pad_id,
                step["pad"].as_i64().unwrap(),
                "pad after {op} {arg}"
            );
            assert_eq!(
                live.active,
                step["active"].as_bool().unwrap(),
                "active after {op} {arg}"
            );
            assert_eq!(
                live.axis_stamp,
                step["axisStamp"].as_i64().unwrap(),
                "axis stamp {op} {arg}"
            );
            assert_eq!(
                live.button_stamp,
                step["buttonStamp"].as_i64().unwrap(),
                "button stamp {op} {arg}"
            );
            assert_eq!(
                axis_timer,
                step["axisTimer"].as_bool().unwrap(),
                "axis timer {op} {arg}"
            );
            assert_eq!(
                polling,
                step["polling"].as_bool().unwrap(),
                "polling {op} {arg}"
            );
            let mut hw = Vec::new();
            for g in ["{AAAA-1}", "aaaa1"] {
                for id in [1, 2, 4, 7] {
                    hw.push(live.hw_axis(g, id));
                }
            }
            let want: Vec<f64> = step["hwAxis"]
                .as_array()
                .unwrap()
                .iter()
                .map(|v| v.as_f64().unwrap())
                .collect();
            assert_eq!(hw, want, "hwAxis after {op} {arg}");
            let mut hb = Vec::new();
            for g in ["{AAAA-1}", "aaaa1"] {
                for id in [1, 4, 6] {
                    hb.push(live.hw_button(g, id));
                }
            }
            let want: Vec<f64> = step["hwButton"]
                .as_array()
                .unwrap()
                .iter()
                .map(|v| v.as_f64().unwrap())
                .collect();
            assert_eq!(hb, want, "hwButton after {op} {arg}");
            let mut xb = Vec::new();
            for p in [1, 2, 3] {
                for t in ["a", " B ", "left-stick-x", "nope"] {
                    xb.push(live.xbox_value(p, t));
                }
            }
            let want: Vec<f64> = step["xbox"]
                .as_array()
                .unwrap()
                .iter()
                .map(|v| v.as_f64().unwrap())
                .collect();
            assert_eq!(xb, want, "xbox after {op} {arg}");
            assert_eq!(
                live.xbox_stamp,
                step["xboxStamp"].as_i64().unwrap(),
                "xbox stamp {op} {arg}"
            );
        }
    }
}

#[test]
fn driver_status_matches_python() {
    for c in golden()["driver"].as_array().unwrap() {
        let p = c["problem"].as_array().unwrap();
        let st = DriverStatus::load(
            c["installed"].as_bool().unwrap(),
            c["version_given"].as_str().unwrap(),
            (s(&p[0]), s(&p[1])),
        );
        let out = &c["out"];
        assert_eq!(st.installed, out["installed"].as_bool().unwrap());
        assert_eq!(st.ready, out["ready"].as_bool().unwrap());
        assert_eq!(st.version, s(&out["version"]));
        assert_eq!(st.status_text(), s(&out["status"]));
        assert_eq!(st.hint(), s(&out["hint"]));
    }
}

/// Tags in Find (01 S141): whole words in the output's name or what sends to it.
#[test]
fn find_takes_tags() {
    let hit = |search: &str, source: &str| {
        Filter::set(search, "all", false).matches("left_stick_x", &[source.to_owned()])
    };
    assert!(hit("Left Stick X\u{1}Button 5\u{1}", "Gladiator Button 5"));
    assert!(!hit(
        "Left Stick X\u{1}Button 5\u{1}",
        "Gladiator Button 15"
    ));
    assert!(hit("Left Stick X\u{1}butt", "Gladiator Button 15"));
    assert!(!hit("Left Stick X\u{1}axis", "Gladiator Button 15"));
}
