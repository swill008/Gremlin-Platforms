// SPDX-License-Identifier: GPL-3.0-only

//! Golden test: the Condition editor and its condition and comparator editors over fake
//! devices, step by step, against the saved answers in `testdata/condition_golden.json`.

use super::*;
use serde_json::{json, Value};

const GOLDEN: &str = include_str!("../testdata/condition_golden.json");

fn it(name: &str) -> It {
    It::from_name(name).unwrap_or_else(|| panic!("input type {name}"))
}

/// The fake PC the generator described.
struct Table {
    env: Value,
    connected: Vec<String>,
}

impl Table {
    fn rows<'a>(&'a self, key: &str) -> impl Iterator<Item = &'a Value> {
        self.env[key].as_array().unwrap().iter()
    }
}

fn pair(row: &Value) -> (It, i64) {
    (it(row["t"].as_str().unwrap()), row["id"].as_i64().unwrap())
}

impl Env for Table {
    fn logical_controls(&self) -> Vec<(It, i64)> {
        self.rows("ld").map(pair).collect()
    }

    fn logical_resolve(
        &self,
        uid: Option<&str>,
        t: It,
        id: i64,
    ) -> (Option<(It, i64)>, Option<String>) {
        if let Some(uid) = uid.filter(|u| !u.is_empty()) {
            let found = self.rows("ld").find(|r| r["uid"] == uid).map(pair);
            return (found, Some(uid.to_owned()));
        }
        match self.rows("ld").find(|r| pair(r) == (t, id)) {
            Some(r) => (Some((t, id)), Some(r["uid"].as_str().unwrap().to_owned())),
            None => (None, None),
        }
    }

    fn logical_label(&self, t: It, id: i64) -> Option<String> {
        self.rows("ld")
            .find(|r| pair(r) == (t, id))
            .map(|r| r["label"].as_str().unwrap().to_owned())
    }

    fn logical_guid(&self) -> String {
        self.env["ld_guid"].as_str().unwrap().to_owned()
    }

    fn first_claimed_output(&self) -> Option<(i64, It, i64)> {
        let c = self.env["claimed"].as_array()?;
        Some((
            c[0].as_i64().unwrap(),
            it(c[1].as_str().unwrap()),
            c[2].as_i64().unwrap(),
        ))
    }

    fn vjoy_module_name(&self, id: i64) -> Option<String> {
        self.env["vjoy_names"][id.to_string()]
            .as_str()
            .map(str::to_owned)
    }

    fn key_name(&self, scan: i64, ext: bool) -> String {
        let key = format!("{scan},{}", if ext { "True" } else { "False" });
        self.env["keys"][key].as_str().unwrap().to_owned()
    }

    fn joystick_present(&self, guid: &str) -> bool {
        guid == UUID_OSC || self.connected.iter().any(|g| g == guid)
    }

    fn has_mapping(&self, guid: &str) -> bool {
        self.env["mappings"]
            .as_array()
            .unwrap()
            .iter()
            .any(|g| g == guid)
    }

    fn input_name(&self, guid: &str, t: It, id: i64) -> String {
        format!("{}~{}{id}", &guid[..4], t.name())
    }

    fn ui_string(&self, t: It, id: i64) -> String {
        self.env["ui"][format!("{}|{id}", t.name())]
            .as_str()
            .unwrap()
            .to_owned()
    }

    fn shown_name(&self, guid: &str) -> String {
        self.env["shown"][guid]
            .as_str()
            .unwrap_or("Unknown Joystick")
            .to_owned()
    }

    fn osc_resolve(
        &self,
        uid: Option<&str>,
        t: It,
        id: i64,
    ) -> (Option<(It, i64)>, Option<String>) {
        if let Some(uid) = uid.filter(|u| !u.is_empty()) {
            return (self.osc_identifier(uid), Some(uid.to_owned()));
        }
        match self.rows("osc").find(|r| pair(r) == (t, id)) {
            Some(r) => (Some(pair(r)), Some(r["uid"].as_str().unwrap().to_owned())),
            None => (None, None),
        }
    }

    fn osc_identifier(&self, uid: &str) -> Option<(It, i64)> {
        self.rows("osc").find(|r| r["uid"] == uid).map(pair)
    }

    fn osc_label(&self, uid: &str) -> Option<String> {
        self.rows("osc")
            .find(|r| r["uid"] == uid)
            .map(|r| r["label"].as_str().unwrap().to_owned())
    }

    fn osc_rows(&self) -> Vec<OscRow> {
        self.rows("osc")
            .map(|r| OscRow {
                uid: r["uid"].as_str().unwrap().to_owned(),
                label: r["label"].as_str().unwrap().to_owned(),
                it: pair(r).0,
            })
            .collect()
    }
}

fn comparator(v: &Value) -> Option<Comparator> {
    if v.is_null() {
        return None;
    }
    Some(match v["type"].as_str().unwrap() {
        "range" => Comparator::Range {
            lower: v["lower"].as_str().unwrap().parse().unwrap(),
            upper: v["upper"].as_str().unwrap().parse().unwrap(),
        },
        "pressed" => Comparator::Pressed {
            is_pressed: v["is_pressed"].as_bool().unwrap(),
            test: v["test"].as_str().unwrap().to_owned(),
        },
        _ => Comparator::Direction(
            v["directions"]
                .as_array()
                .unwrap()
                .iter()
                .map(|d| d.as_str().unwrap().to_owned())
                .collect(),
        ),
    })
}

fn state(v: &Value) -> State {
    match v["k"].as_str().unwrap() {
        "vjoy" => State::VJoy {
            id: v["id"].as_i64().unwrap(),
            it: it(v["t"].as_str().unwrap()),
            input: v["input"].as_i64().unwrap(),
        },
        "key" => State::Key {
            scan: v["scan"].as_i64().unwrap(),
            ext: v["ext"].as_bool().unwrap(),
            name: String::new(),
        },
        "joy" => State::Joy {
            guid: v["guid"].as_str().unwrap().to_owned(),
            it: it(v["t"].as_str().unwrap()),
            input: v["input"].as_i64().unwrap(),
            osc_uid: v["osc_uid"].as_str().map(str::to_owned),
            joystick: v["joystick"].as_bool().unwrap(),
            lookup: v["lookup"].as_bool().unwrap(),
        },
        "logical" => State::Logical {
            it: it(v["t"].as_str().unwrap()),
            input: v["input"].as_i64().unwrap(),
            uid: v["uid"].as_str().map(str::to_owned),
            present: v["present"].as_bool().unwrap(),
        },
        _ => State::Current,
    }
}

fn events(v: &Value) -> Vec<Ev> {
    v.as_array()
        .unwrap()
        .iter()
        .map(|e| {
            let e = e.as_array().unwrap();
            let t = it(e[0].as_str().unwrap());
            if t == It::Key {
                Ev {
                    it: t,
                    guid: String::new(),
                    id: 0,
                    scan: (e[1].as_i64().unwrap(), e[2].as_bool().unwrap()),
                }
            } else {
                Ev {
                    it: t,
                    guid: e[1].as_str().unwrap().to_owned(),
                    id: e[2].as_i64().unwrap(),
                    scan: (0, false),
                }
            }
        })
        .collect()
}

fn texts(v: &Value) -> Vec<String> {
    v.as_array()
        .unwrap()
        .iter()
        .map(|x| x.as_str().unwrap().to_owned())
        .collect()
}

#[test]
fn matches_the_python_model_step_by_step() {
    let golden: Vec<Value> = serde_json::from_str(GOLDEN).expect("golden");
    let mut steps = 0;
    for sc in &golden {
        let label = sc["name"].as_str().unwrap();
        let mut table = Table {
            env: sc["env"].clone(),
            connected: Vec::new(),
        };
        // The states' names come from the key table, as `key_from_code` made them.
        let ini = &sc["initial"];
        let conds = ini["conds"]
            .as_array()
            .unwrap()
            .iter()
            .map(|c| Cond {
                kind: Kind::from_name(c["kind"].as_str().unwrap()).unwrap(),
                comparator: comparator(&c["comparator"]),
                states: c["states"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|s| match state(s) {
                        State::Key { scan, ext, .. } => State::Key {
                            scan,
                            ext,
                            name: table.key_name(scan, ext),
                        },
                        other => other,
                    })
                    .collect(),
                modes: Vec::new(),
            })
            .collect();
        let start: Vec<String> = texts(&ini["connected"]);
        table.connected = start;
        let mut e = ConditionEditor::new(
            ini["op"].as_str().unwrap().parse().unwrap(),
            it(ini["behavior"].as_str().unwrap()),
            conds,
        );
        // The old program read every property once before the first step.
        assert_eq!(e.state(&table), sc["state0"], "{label}: start");
        for (n, (step, want)) in sc["steps"]
            .as_array()
            .unwrap()
            .iter()
            .zip(sc["results"].as_array().unwrap())
            .enumerate()
        {
            let step = step.as_array().unwrap();
            let ctx = format!("{label} step {n} {step:?}");
            let text = |k: usize| step[k].as_str().unwrap();
            let c = || step[1].as_u64().unwrap() as usize;
            let mut ret = Value::Null;
            let o = match text(0) {
                "add" => e.add_condition(step[1].as_i64().unwrap(), "", &table),
                "remove" => e.remove_condition(step[1].as_i64().unwrap()),
                "setop" => e.set_logical_operator(text(1)),
                "lower" => e.set_lower(c(), text(2).parse().unwrap()),
                "upper" => e.set_upper(c(), text(2).parse().unwrap()),
                "pressed" => e.set_is_pressed(c(), step[2].as_bool().unwrap()),
                "test" => e.set_test(c(), text(2)),
                "hat" => e.set_hat(c(), text(2), step[3].as_bool().unwrap()),
                "vdev" => e.set_vjoy_device_id(c(), step[2].as_i64().unwrap(), &table),
                "vid" => e.set_vjoy_input_id(c(), step[2].as_i64().unwrap(), &table),
                "vtype" => e.set_vjoy_input_type(c(), text(2), &table),
                "kb" => e.keyboard_update(c(), &events(&step[2]), &table),
                "joy" => e.joystick_update(c(), &events(&step[2]), &table),
                "osc" => e.set_osc_input(c(), text(2), &table),
                "logical" => {
                    e.set_logical_input(c(), it(text(2)), step[3].as_i64().unwrap(), &table)
                }
                "plug" => {
                    let g = text(1).to_owned();
                    if let Some(at) = table.connected.iter().position(|x| *x == g) {
                        table.connected.remove(at);
                    } else {
                        table.connected.push(g);
                    }
                    Outcome {
                        effects: Vec::new(),
                        result: Ok(()),
                    }
                }
                "names" => {
                    let mut effects = Vec::new();
                    let mut result = Ok(());
                    for i in 0..e.conditions().len() {
                        if e.conditions()[i].kind == Kind::Joystick {
                            let o = e.follow_names(i, &table);
                            effects.extend(o.effects);
                            if o.result.is_err() {
                                result = o.result;
                                break;
                            }
                        }
                    }
                    Outcome { effects, result }
                }
                "readonly" => {
                    let osc: Vec<Value> = e
                        .conditions()
                        .iter()
                        .filter(|c| c.kind == Kind::Joystick)
                        .map(|_| {
                            Value::Array(
                                ConditionEditor::osc_inputs(&table)
                                    .into_iter()
                                    .map(|(uid, text)| json!({"uid": uid, "text": text}))
                                    .collect(),
                            )
                        })
                        .collect();
                    // The recorded list has the five tests of the old program: the mode test
                    // (16 S41) is one more at the end (`the_condition_list_offers_current_mode`).
                    let mut operators = ConditionEditor::condition_operators();
                    let last = operators.as_array_mut().and_then(Vec::pop);
                    assert_eq!(last.map(|m| m["text"].clone()), Some(json!("Current Mode")));
                    ret = json!({
                        "logicalOperators": ConditionEditor::logical_operators(),
                        "conditionOperators": operators,
                        "osc": osc,
                    });
                    Outcome {
                        effects: Vec::new(),
                        result: Ok(()),
                    }
                }
                other => panic!("unknown op {other}"),
            };
            let effects: Vec<String> = o.effects.iter().map(Effect::text).collect();
            assert_eq!(effects, texts(&want["effects"]), "effects: {ctx}");
            let error = o.result.err().map(|e| e.to_string());
            assert_eq!(error.as_deref(), want["error"].as_str(), "error: {ctx}");
            assert_eq!(ret, want["ret"], "return: {ctx}");
            assert_eq!(e.state(&table), want["state"], "state: {ctx}");
            assert_eq!(
                json!(table.connected),
                want["connected"],
                "stick list: {ctx}"
            );
            steps += 1;
        }
    }
    assert!(steps > 400, "{steps} steps");
}

#[test]
fn python_int_parsing() {
    assert_eq!(py_int(" 2 "), Ok(2));
    assert_eq!(py_int("+1"), Ok(1));
    assert_eq!(py_int("1_0"), Ok(10));
    assert_eq!(py_int("-1"), Ok(-1));
    assert_eq!(py_int("2.0"), Err("not a whole number: '2.0'".to_owned()));
    assert_eq!(py_int(""), Err("not a whole number: ''".to_owned()));
    assert!(py_int("1__0").is_err());
    assert!(py_int("_1").is_err());
}

/// 02 S151: a joystick state whose device no name is known for shows "Unnamed device" (the rule's last
/// step), not an "Unknown Joystick" of the editor's own. Fails on the old code, which said
/// "Unknown Joystick - ...".
#[test]
fn joystick_state_without_a_name_shows_unnamed_device() {
    let guid = "03357CA0-A6E3-11F1-8001-444553540000";
    let table = Table {
        env: json!({"shown": {guid: ""}, "mappings": [], "ui": {"button|3": "Button 3"}}),
        connected: Vec::new(),
    };
    let mut editor = ConditionEditor::new(2, it("button"), Vec::new());
    let mut st = State::Joy {
        guid: guid.to_owned(),
        it: it("button"),
        input: 3,
        osc_uid: None,
        joystick: true,
        lookup: true,
    };
    let name = editor
        .display_name(&mut st, &table)
        .unwrap_or_else(|_| panic!("the name"));
    assert!(name.starts_with("Unnamed device - "), "{name}");
    assert!(!name.contains("Unknown Joystick"), "{name}");
}

/// 7 (GC-ACTIONS-2-1): a vJoy condition with no output (a damaged file) opens as
/// unfinished and its output can be picked. Fails on the old code, which indexed
/// `states[0]` on an empty list and panicked.
#[test]
fn a_vjoy_condition_with_no_output_opens_unfinished_and_can_be_picked() {
    let table = Table {
        env: json!({}),
        connected: Vec::new(),
    };
    let mut editor = ConditionEditor::new(
        1,
        it("button"),
        vec![Cond {
            kind: Kind::VJoy,
            comparator: None,
            states: Vec::new(),
            modes: Vec::new(),
        }],
    );
    assert!(!editor.is_valid(0));
    let (id, input, _) = editor.vjoy(0);
    assert_eq!((id, input), (-1, 0));
    let _ = editor.set_vjoy_device_id(0, 1, &table);
    let _ = editor.set_vjoy_input_id(0, 3, &table);
    assert_eq!(editor.vjoy(0).0, 1);
    assert_eq!(editor.vjoy(0).1, 3);
    assert!(editor.is_valid(0));
}

/// 29: a Current Input condition with no test is unfinished (old code: always valid).
#[test]
fn a_current_input_condition_with_no_test_is_unfinished() {
    let editor = ConditionEditor::new(
        1,
        it("button"),
        vec![Cond {
            kind: Kind::CurrentInput,
            comparator: None,
            states: vec![State::Current],
            modes: Vec::new(),
        }],
    );
    assert!(!editor.is_valid(0));
}

// ---- the mode test (16 S41-S46; 05 S195) -----------------------------------------------

fn mode_table() -> Table {
    Table {
        env: json!({}),
        connected: Vec::new(),
    }
}

fn mode_editor(modes: &[&str]) -> ConditionEditor {
    ConditionEditor::new(
        1,
        it("button"),
        vec![Cond {
            kind: Kind::Mode,
            comparator: None,
            states: Vec::new(),
            modes: modes.iter().map(|m| (*m).to_owned()).collect(),
        }],
    )
}

/// 16 S41: "Current Mode" is the sixth kind, last in the Add Condition list. Fails on the old
/// code, which has five kinds and refuses 6.
#[test]
fn the_condition_list_offers_current_mode() {
    assert_eq!(Kind::Mode.name(), "current_mode");
    assert_eq!(Kind::from_name("current_mode"), Some(Kind::Mode));
    let operators = ConditionEditor::condition_operators();
    let last = operators.as_array().unwrap().last().unwrap().clone();
    assert_eq!(last, json!({"value": "6", "text": "Current Mode"}));
}

/// 16 S45: a new mode test starts on the mode the editor names. Fails on the old code (no mode
/// kind).
#[test]
fn a_new_mode_test_starts_on_the_mode_the_editor_names() {
    let mut e = ConditionEditor::new(1, it("button"), Vec::new());
    let o = e.add_condition(6, "Combat", &mode_table());
    assert!(o.result.is_ok());
    assert_eq!(e.conditions().len(), 1);
    assert_eq!(e.conditions()[0].kind, Kind::Mode);
    assert_eq!(e.modes(0), ["Combat"]);
    assert!(e.is_valid(0));
    assert!(!e.can_switch(0));
    assert_eq!(e.condition_type(0), "current_mode");
    let effects: Vec<String> = o.effects.iter().map(Effect::text).collect();
    assert_eq!(
        effects.last().map(String::as_str),
        Some("sig:conditionsChanged")
    );
}

/// 16 S44; 05 S195: a mode test that lists no mode is unfinished; one that lists a mode is
/// finished. Fails on the old code (no mode kind).
#[test]
fn a_mode_test_with_no_mode_is_not_valid() {
    assert!(!mode_editor(&[]).is_valid(0));
    assert!(mode_editor(&["Default"]).is_valid(0));
    // A test added with no mode named (nothing to fall back on) is unfinished too.
    let mut e = ConditionEditor::new(1, it("button"), Vec::new());
    let _ = e.add_condition(6, "", &mode_table());
    assert!(!e.is_valid(0));
}

/// 05 S195: the check boxes add a mode at the end of the list or take it out; a box set to
/// what it already is changes nothing; the last mode can be taken out (the test is then
/// unfinished). Fails on the old code (no `set_mode`).
#[test]
fn a_mode_test_takes_modes_in_and_out() {
    let mut e = mode_editor(&["Default"]);
    let o = e.set_mode(0, "Combat", true);
    assert_eq!(e.modes(0), ["Default", "Combat"]);
    let effects: Vec<String> = o.effects.iter().map(Effect::text).collect();
    assert_eq!(effects, ["edit_noted", "sig:modesChanged[0]"]);
    let o = e.set_mode(0, "Combat", true);
    assert!(o.effects.is_empty());
    let _ = e.set_mode(0, "Default", false);
    assert_eq!(e.modes(0), ["Combat"]);
    let o = e.set_mode(0, "Missing", false);
    assert!(o.effects.is_empty());
    let _ = e.set_mode(0, "Combat", false);
    assert!(!e.is_valid(0));
}

/// The state view (the golden files' form) lists a mode test's modes and no other kind's.
#[test]
fn the_state_of_a_mode_test_lists_its_modes() {
    let table = mode_table();
    let mut e = mode_editor(&["A", "B"]);
    let state = e.state(&table);
    assert_eq!(state["conds"][0]["type"], json!("current_mode"));
    assert_eq!(state["conds"][0]["modes"], json!(["A", "B"]));
    assert_eq!(state["conds"][0]["isValid"], json!(true));
}

// ---- a box nothing reaches (stage 1 Q7 a), U3 a)) ---------------------------------------

/// A Current Input test in a box nothing reaches (input type "": `Invalid`) is made with no test
/// and offers every type's tests; picking one finishes it. A typed box offers its own one.
/// Fails on the old code, which refused the add (no comparator for an `Invalid` input type).
#[test]
fn an_untyped_box_offers_every_comparator_for_a_current_input_test() {
    let table = mode_table();
    let mut e = ConditionEditor::new(1, It::Invalid, Vec::new());
    let o = e.add_condition(3, "", &table);
    assert!(o.result.is_ok(), "{:?}", o.result);
    assert_eq!(e.conditions().len(), 1);
    assert!(e.conditions()[0].comparator.is_none());
    assert!(!e.is_valid(0));
    assert_eq!(e.comparator_kinds(0), ["range", "pressed", "direction"]);
    assert!(e.set_comparator_kind(0, "other", &table).result.is_err());
    let o = e.set_comparator_kind(0, "direction", &table);
    assert!(o.result.is_ok());
    assert!(matches!(
        e.conditions()[0].comparator,
        Some(Comparator::Direction(_))
    ));
    assert!(e.is_valid(0));

    // A typed box still gets its own test at once and offers only it.
    let mut typed = ConditionEditor::new(1, it("axis"), Vec::new());
    let _ = typed.add_condition(3, "", &table);
    assert!(matches!(
        typed.conditions()[0].comparator,
        Some(Comparator::Range { .. })
    ));
    assert_eq!(typed.comparator_kinds(0), ["range"]);
    // Only a Current Input test has kinds to pick.
    let _ = typed.add_condition(6, "Default", &table);
    assert!(typed.comparator_kinds(1).is_empty());
}
