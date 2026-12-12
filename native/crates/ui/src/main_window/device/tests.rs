// SPDX-License-Identifier: GPL-3.0-only

//! The rules against the real Python `InputIdentifier`, `DeviceListModel` and `Device`
//! (golden.json, written by `testdata/gen_golden.py` over fakes): every label, linear index
//! and error text, the signals in order, every cell of every role, and the fake calls the
//! Python made, in order. The fakes here repeat the generator's formulas.

use super::*;
use serde_json::Value;
use std::cell::{Cell as StdCell, RefCell};
use std::collections::BTreeMap;

fn golden() -> Value {
    serde_json::from_str(include_str!("testdata/golden.json")).expect("golden.json")
}

const STICK: &str = "11111111-2222-3333-4444-555555555555";
const EMPTY: &str = "22222222-2222-3333-4444-555555555555";
const BAD_NAME: &str = "33333333-2222-3333-4444-555555555555";
const PAD: &str = "44444444-2222-3333-4444-555555555555";

fn type_of(name: &str) -> InputType {
    match name {
        "axis" => InputType::JoystickAxis,
        "button" => InputType::JoystickButton,
        "hat" => InputType::JoystickHat,
        "key" => InputType::Keyboard,
        "mouse" => InputType::Mouse,
        "virtual-button" => InputType::VirtualButton,
        other => panic!("type {other}"),
    }
}

fn id_of(v: &Value) -> Option<IdKey> {
    match v {
        Value::Null => None,
        Value::Array(a) => Some(IdKey::Key(a[0].as_i64().unwrap(), a[1].as_bool().unwrap())),
        n => Some(IdKey::Num(n.as_i64().unwrap())),
    }
}

/// Python's `f"{id}"` for the ids the golden uses.
fn show(id: &IdKey) -> String {
    match id {
        IdKey::Num(n) => n.to_string(),
        IdKey::Key(s, e) => format!("({s}, {})", if *e { "True" } else { "False" }),
        other => other.to_string(),
    }
}

fn first8(guid: &str) -> String {
    uuid_text(guid)[..8].to_owned()
}

fn is(guid: &str, wanted: &str) -> bool {
    guid_key(guid) == guid_key(wanted)
}

struct Fake {
    calls: RefCell<Vec<String>>,
    pad_known: StdCell<bool>,
    /// The profile: (type, id, mode) -> action name.
    items: BTreeMap<(String, i64, String), Option<String>>,
}

impl Fake {
    fn new() -> Self {
        let mut items = BTreeMap::new();
        let mut put = |t: &str, id: i64, mode: &str, text: Option<&str>| {
            items.insert((t.to_owned(), id, mode.to_owned()), text.map(str::to_owned));
        };
        put("axis", 2, "Default", Some("Pitch"));
        put("button", 1, "Default", None);
        put("button", 2, "Alt", Some("Fire"));
        put("hat", 1, "Alt", Some(""));
        Self {
            calls: RefCell::new(Vec::new()),
            pad_known: StdCell::new(false),
            items,
        }
    }

    fn take(&self) -> Vec<String> {
        std::mem::take(&mut *self.calls.borrow_mut())
    }

    fn note(&self, text: String) {
        self.calls.borrow_mut().push(text);
    }
}

impl DeviceFacts for Fake {
    fn osc_label(&self, t: InputType, id: i64) -> Result<String, PyError> {
        self.note(format!("osc_label:{}:{id}", t.name()));
        Ok(format!("OSC - {} {id}", t.name()))
    }

    fn shown_name(&self, guid: &str) -> Result<String, PyError> {
        self.note(format!("shown_name:{}", uuid_text(guid)));
        if is(guid, BAD_NAME) {
            return Err(PyError::new("ValueError", "no name"));
        }
        Ok(format!("Stick {}", first8(guid)))
    }

    fn input_label(&self, t: InputType, id: &IdKey, guid: &str) -> Result<String, PyError> {
        self.note(format!(
            "input_label:{}:{}:{}:None",
            t.name(),
            show(id),
            uuid_text(guid)
        ));
        if *id == IdKey::Num(77) {
            return Err(PyError::new("RuntimeError", "boom"));
        }
        Ok(format!("{} {} on {}", t.name(), show(id), first8(guid)))
    }

    fn device_info(&self, guid: &str) -> Result<DeviceInfo, PyError> {
        // Python records the text it was given (the raw string from QML, or a uuid text).
        self.note(format!("device_info:{guid}"));
        if is(guid, STICK) {
            return Ok(DeviceInfo {
                axis_count: 3,
                button_count: 5,
                hat_count: 2,
                axis_indices: vec![1, 2, 4],
            });
        }
        if is(guid, EMPTY) {
            return Ok(DeviceInfo::default());
        }
        if self.pad_known.get() && is(guid, PAD) {
            return Ok(DeviceInfo {
                axis_count: 1,
                button_count: 1,
                hat_count: 0,
                axis_indices: vec![7],
            });
        }
        Err(PyError::new("ValueError", "device not found"))
    }

    fn load_mapping(&self, _guid: &str) -> Result<(), PyError> {
        self.note("get_mapping".to_owned());
        Ok(())
    }
}

impl DeviceInputFacts for Fake {
    fn mapped_input_label(&self, t: InputType, id: i64, _guid: &str) -> Result<String, PyError> {
        self.note(format!("input_label:{}:{id}:None:MAP", t.name()));
        if id == 77 {
            return Err(PyError::new("RuntimeError", "boom"));
        }
        Ok(format!("{} {id} on MAP", t.name()))
    }

    fn input_description(
        &self,
        guid: &str,
        t: InputType,
        id: i64,
        mode: &str,
    ) -> Result<Option<String>, PyError> {
        self.note(format!("item:{}:{}:{id}:{mode}", uuid_text(guid), t.name()));
        Ok(self
            .items
            .get(&(t.name().to_owned(), id, mode.to_owned()))
            .map(|text| text.clone().unwrap_or_default()))
    }
}

fn texts(v: &Value) -> Vec<String> {
    v.as_array()
        .expect("list")
        .iter()
        .map(|t| t.as_str().expect("text").to_owned())
        .collect()
}

#[test]
fn identifier_label_linear_index_and_calls_match_python() {
    let golden = golden();
    let fake = Fake::new();
    for (n, case) in golden["identifiers"].as_array().unwrap().iter().enumerate() {
        let at = format!("case {n} {case}");
        let made = InputIdentifier::new(
            case["guid"].as_str(),
            case["type"].as_str().map(type_of),
            id_of(&case["id"]),
        );
        assert_eq!(
            made.is_valid(),
            case["valid"].as_bool().unwrap(),
            "{at}: isValid"
        );
        fake.take();
        // The label is a string or the error object.
        let want = &case["label"];
        let got = made.label(&fake);
        match got {
            Ok(text) => assert_eq!(want.as_str(), Some(text.as_str()), "{at}: label"),
            Err(e) => {
                assert_eq!(
                    want["error"].as_str(),
                    Some(e.class.as_str()),
                    "{at}: label class"
                );
                assert_eq!(
                    want["message"].as_str(),
                    Some(e.message.as_str()),
                    "{at}: label text"
                );
            }
        }
        assert_eq!(
            fake.take(),
            texts(&case["label_calls"]),
            "{at}: label calls"
        );
        let want = &case["linear"];
        match made.linear_index(&fake) {
            Ok(i) => assert_eq!(want.as_i64(), Some(i), "{at}: linear"),
            Err(e) => {
                assert_eq!(
                    want["error"].as_str(),
                    Some(e.class.as_str()),
                    "{at}: linear class"
                );
                assert_eq!(
                    want["message"].as_str(),
                    Some(e.message.as_str()),
                    "{at}: linear text"
                );
            }
        }
        assert_eq!(
            fake.take(),
            texts(&case["linear_calls"]),
            "{at}: linear calls"
        );
    }
}

#[test]
fn identifier_equality_matches_python() {
    let golden = golden();
    let block = &golden["equality"][0];
    let made: Vec<InputIdentifier> = block["items"]
        .as_array()
        .unwrap()
        .iter()
        .map(|item| {
            InputIdentifier::new(
                item[0].as_str(),
                item[1].as_str().map(type_of),
                id_of(&item[2]),
            )
        })
        .collect();
    for pair in block["pairs"].as_array().unwrap() {
        let a = pair["a"].as_u64().unwrap() as usize;
        let b = pair["b"].as_u64().unwrap() as usize;
        assert_eq!(
            made[a] == made[b],
            pair["equal"].as_bool().unwrap(),
            "{a} == {b}"
        );
        assert_eq!(
            made[a] != made[b],
            pair["unequal"].as_bool().unwrap(),
            "{a} != {b}"
        );
    }
}

// ---- DeviceListModel --------------------------------------------------------------------

fn row_of(v: &Value) -> DeviceRow {
    DeviceRow {
        guid: v["guid"].as_str().unwrap().to_owned(),
        axis_count: v["axes"].as_i64().unwrap(),
        button_count: v["buttons"].as_i64().unwrap(),
        hat_count: v["hats"].as_i64().unwrap(),
        product_id: v["pid"].as_i64().unwrap(),
        vendor_id: v["vid"].as_i64().unwrap(),
        joystick_id: v["joy"].as_i64().unwrap(),
        vjoy_id: v["vjoy"].as_i64().unwrap(),
    }
}

struct Source {
    lists: BTreeMap<String, Vec<DeviceRow>>,
    information: Vec<(DeviceRow, String)>,
    calls: RefCell<Vec<String>>,
    joystick_override: RefCell<Option<Vec<DeviceRow>>>,
}

impl Source {
    fn list(&self, key: &str) -> Result<Vec<DeviceRow>, PyError> {
        self.calls.borrow_mut().push(format!("list:{key}"));
        if key == "joystick" {
            if let Some(rows) = &*self.joystick_override.borrow() {
                return Ok(rows.clone());
            }
        }
        Ok(self.lists[key].clone())
    }
}

impl DeviceSource for Source {
    fn input_devices(&self) -> Result<Vec<DeviceRow>, PyError> {
        self.list("input")
    }
    fn physical_devices(&self) -> Result<Vec<DeviceRow>, PyError> {
        self.list("physical")
    }
    fn vjoy_devices(&self) -> Result<Vec<DeviceRow>, PyError> {
        self.list("vjoy")
    }
    fn joystick_devices(&self) -> Result<Vec<DeviceRow>, PyError> {
        self.list("joystick")
    }
    fn information_devices(&self) -> Result<Vec<(DeviceRow, String)>, PyError> {
        self.calls.borrow_mut().push("list:information".to_owned());
        Ok(self.information.clone())
    }
    fn shown_name(&self, guid: &str) -> Result<String, PyError> {
        self.calls
            .borrow_mut()
            .push(format!("shown_name:{}", uuid_text(guid)));
        if is(guid, BAD_NAME) {
            return Err(PyError::new("ValueError", "no name"));
        }
        Ok(format!("Stick {}", first8(guid)))
    }
}

fn emit_json(emits: Vec<Emit>) -> Value {
    Value::Array(
        emits
            .into_iter()
            .map(|e| match e {
                Emit::BeginReset => Value::from("begin"),
                Emit::EndReset => Value::from("end"),
                Emit::DeviceTypeChanged => Value::from("deviceTypeChanged"),
                Emit::DeviceChanged => Value::from("deviceChanged"),
                Emit::DataChanged { first, last, roles } => Value::Array(vec![
                    Value::from("data"),
                    Value::from(first),
                    Value::from(last),
                    Value::Array(roles.into_iter().map(Value::from).collect()),
                ]),
            })
            .collect(),
    )
}

fn cell_json(got: Result<Cell, PyError>) -> Value {
    match got {
        Ok(Cell::Text(t)) => serde_json::json!({ "value": t }),
        Ok(Cell::Int(n)) => serde_json::json!({ "value": n }),
        Err(e) => serde_json::json!({ "error": e.class, "message": e.message }),
    }
}

fn list_cells(model: &DeviceListRules, source: &Source) -> BTreeMap<String, Value> {
    let rows = model.row_count() as i64;
    let mut out = BTreeMap::new();
    let mut roles: Vec<i32> = (USER_ROLE + 1..=USER_ROLE + 10).collect();
    roles.extend([USER_ROLE, USER_ROLE + 11, 0]);
    for r in -1..=rows {
        for role in &roles {
            out.insert(
                format!("{r}:{role}"),
                cell_json(model.data(source, r, *role)),
            );
        }
    }
    out
}

fn same_map(got: BTreeMap<String, Value>, want: &Value, at: &str) {
    let want = want.as_object().expect("object");
    assert_eq!(got.len(), want.len(), "{at}: cell count");
    for (key, value) in got {
        assert_eq!(&value, &want[&key], "{at}: cell {key}");
    }
}

#[test]
fn device_list_matches_python_step_by_step() {
    let golden = golden();
    let block = &golden["list"][0];
    let mut lists = BTreeMap::new();
    for (key, rows) in block["lists"].as_object().unwrap() {
        if key != "information" {
            lists.insert(
                key.clone(),
                rows.as_array().unwrap().iter().map(row_of).collect(),
            );
        }
    }
    let information: Vec<(DeviceRow, String)> = block["lists"]["information"]
        .as_array()
        .unwrap()
        .iter()
        .map(|pair| (row_of(&pair[0]), pair[1].as_str().unwrap().to_owned()))
        .collect();
    let source = Source {
        lists,
        information,
        calls: RefCell::new(Vec::new()),
        joystick_override: RefCell::new(None),
    };
    let mut model = DeviceListRules::new(&source).expect("construct");
    let steps = block["steps"].as_array().unwrap();
    let ctor_calls: Vec<String> = std::mem::take(&mut *source.calls.borrow_mut());
    assert_eq!(&ctor_calls[..2], ["list:input", "list:joystick"]);
    // The construct step's calls: the constructor's reads, then the cell reads.
    source.calls.borrow_mut().extend(ctor_calls);
    for step in steps {
        let name = step["step"].as_str().unwrap();
        let at = format!("step {name}");
        match name {
            "construct" | "same type" => {}
            "physical" | "virtual" | "input" | "information" | "bogus type" | "back to all" => {
                let kind = match name {
                    "virtual" => "virtual",
                    "bogus type" => "bogus",
                    "back to all" => "all",
                    other => other,
                };
                model.set_device_type(&source, kind).unwrap();
            }
            "select 1" | "select 1 again" => model.set_selected_index(1),
            "select 9" => model.set_selected_index(9),
            "select -1" => model.set_selected_index(-1),
            "select 0" => model.set_selected_index(0),
            "names changed" | "names changed (info)" => model.names_changed(),
            "update" | "update (info)" | "update (bogus)" => model.update_model(&source).unwrap(),
            "empty list, names changed" => {
                *source.joystick_override.borrow_mut() = Some(Vec::new());
                model.update_model(&source).unwrap();
                model.take_emits();
                source.calls.borrow_mut().clear();
                model.names_changed();
            }
            "empty list, signal deviceNamesChanged" => model.names_changed(),
            "profileChanged signal" => {
                *source.joystick_override.borrow_mut() = None;
                model.update_model(&source).unwrap();
            }
            other => panic!("unknown step {other}"),
        }
        // The Python step order: the action, then the snapshot (events first, then reads).
        let emits = emit_json(model.take_emits());
        assert_eq!(emits, step["events"], "{at}: signals");
        assert_eq!(
            model.row_count() as i64,
            step["rows"].as_i64().unwrap(),
            "{at}: rows"
        );
        assert_eq!(
            model.device_type(),
            step["device_type"].as_str().unwrap(),
            "{at}: type"
        );
        assert_eq!(
            model.selected_index(),
            step["selected"].as_i64().unwrap(),
            "{at}: selected"
        );
        let cells = list_cells(&model, &source);
        let calls = std::mem::take(&mut *source.calls.borrow_mut());
        assert_eq!(calls, texts(&step["calls"]), "{at}: calls");
        same_map(cells, &step["cells"], &at);
        if name == "construct" {
            let roles: BTreeMap<i32, &str> = DeviceListRules::role_names().into_iter().collect();
            for (role, text) in step["roles"].as_object().unwrap() {
                assert_eq!(roles[&role.parse::<i32>().unwrap()], text.as_str().unwrap());
            }
            assert_eq!(roles.len(), step["roles"].as_object().unwrap().len());
        }
    }
}

// ---- Device -----------------------------------------------------------------------------

#[test]
fn device_model_matches_python_step_by_step() {
    let golden = golden();
    let steps = golden["device"][0]["steps"].as_array().unwrap();
    let fake = Fake::new();
    let mut model = DeviceRules::new();
    let mut seen: Vec<(String, i64, InputType)> = Vec::new();
    for step in steps {
        let name = step["step"].as_str().unwrap();
        let at = format!("step {name}");
        fake.take();
        let result = match name {
            "construct" | "identifiers again (cache)" => Ok(()),
            "guid '' (no device)" => model.set_guid(&fake, ""),
            "unknown guid" | "unknown guid 2" => model.set_guid(&fake, PAD),
            "device list changed (wanted PAD, still gone)"
            | "device list changed (has device)"
            | "list changed brings it back" => {
                if name == "list changed brings it back" {
                    fake.pad_known.set(true);
                }
                model.device_list_changed(&fake)
            }
            "stick" | "stick again" | "stick again 2" => model.set_guid(&fake, STICK),
            "empty device" => model.set_guid(&fake, EMPTY),
            "refresh 3" => {
                model.refresh_input(3);
                Ok(())
            }
            "mode Alt" => {
                model.set_mode("Alt");
                Ok(())
            }
            "mode Default (0 rows)" => {
                model.set_mode("Default");
                Ok(())
            }
            "profile changed" => {
                model.profile_changed();
                Ok(())
            }
            other => panic!("unknown step {other}"),
        };
        result.unwrap_or_else(|e| panic!("{at}: {e:?}"));
        let emits = emit_json(model.take_emits());
        assert_eq!(emits, step["events"], "{at}: signals");
        assert_eq!(
            model.row_count() as i64,
            step["rows"].as_i64().unwrap(),
            "{at}: rows"
        );
        assert_eq!(model.guid(), step["guid"].as_str().unwrap(), "{at}: guid");
        let rows = model.row_count() as i64;
        // Cells.
        let mut cells = BTreeMap::new();
        for r in 0..rows {
            for role in [USER_ROLE + 1, USER_ROLE + 5, USER_ROLE + 2, 0] {
                cells.insert(format!("{r}:{role}"), cell_json(model.data(&fake, r, role)));
            }
        }
        same_map(cells, &step["cells"], &at);
        // Kinds and hardware ids.
        let mut kinds = BTreeMap::new();
        for r in -2..=rows {
            kinds.insert(
                format!("kind:{r}"),
                match model.kind_at(r) {
                    Ok(k) => serde_json::json!({ "value": k }),
                    Err(e) => serde_json::json!({ "error": e.class, "message": e.message }),
                },
            );
            kinds.insert(
                format!("hw:{r}"),
                match model.hw_id_at(r) {
                    Ok(k) => serde_json::json!({ "value": k }),
                    Err(e) => serde_json::json!({ "error": e.class, "message": e.message }),
                },
            );
        }
        same_map(kinds, &step["kinds"], &at);
        // Identifiers.
        let wanted = step["identifiers"].as_object().unwrap();
        for r in -1..=rows {
            let want = &wanted[&r.to_string()];
            match model.input_identifier(r) {
                Ok(found) => {
                    let id = found.identifier.input_id().cloned().unwrap();
                    let kind = found.identifier.input_type().unwrap();
                    assert_eq!(
                        want["guid"].as_str(),
                        found.identifier.device_guid(),
                        "{at}: id {r}"
                    );
                    assert_eq!(want["type"].as_str(), Some(kind.name()), "{at}: type {r}");
                    assert_eq!(id_of(&want["id"]), Some(id.clone()), "{at}: number {r}");
                    let key = (
                        found.identifier.device_guid().unwrap().to_owned(),
                        match id {
                            IdKey::Num(n) => n,
                            _ => unreachable!(),
                        },
                        kind,
                    );
                    let fresh = !seen.contains(&key);
                    seen.push(key);
                    assert_eq!(
                        want["created"].as_bool(),
                        Some(found.created),
                        "{at}: created {r}"
                    );
                    assert_eq!(
                        fresh, found.created,
                        "{at}: created matches first sight {r}"
                    );
                }
                Err(e) => {
                    assert_eq!(want["error"].as_str(), Some(e.class.as_str()), "{at}: {r}");
                    assert_eq!(
                        want["message"].as_str(),
                        Some(e.message.as_str()),
                        "{at}: {r}"
                    );
                }
            }
        }
        // The fake calls from the action and every read, in the order Python made them:
        // the generator reads cells, kinds and identifiers after the action.
        assert_eq!(fake.take(), texts(&step["calls"]), "{at}: calls");
    }
}

#[test]
fn small_rules() {
    assert_eq!(hex4(0xB10A), "B10A");
    assert_eq!(hex4(0x2F), "002F");
    assert_eq!(hex4(-1), "-001");
    assert_eq!(py_index(3, -1), Some(2));
    assert_eq!(py_index(3, 3), None);
    assert_eq!(py_index(0, -1), None);
    assert_eq!(
        uuid_text("{ABCDEF01-2345-6789-ABCD-EF0123456789}"),
        "abcdef01-2345-6789-abcd-ef0123456789"
    );
}
