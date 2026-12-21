// SPDX-License-Identifier: GPL-3.0-only

//! The rules against saved answers of the old Python `InputIdentifier`, `DeviceListModel` and `Device`
//! (golden.json, saved answers, kept by hand; first recorded over fakes): every label, linear index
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
                ..Default::default()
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
                ..Default::default()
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
                Emit::InputsChanged => Value::from("inputsChanged"),
                Emit::SelectionChanged => Value::from("selectionChanged"),
                Emit::WindowSizeChanged => Value::from("windowSizeChanged"),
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
            "names changed" | "names changed (info)" => model
                .trigger(&source, ListTrigger::DeviceNamesChanged)
                .unwrap(),
            "update" | "update (info)" | "update (bogus)" => model
                .trigger(&source, ListTrigger::DeviceChangeEvent)
                .unwrap(),
            "empty list, names changed" => {
                *source.joystick_override.borrow_mut() = Some(Vec::new());
                model.update_model(&source).unwrap();
                model.take_emits();
                source.calls.borrow_mut().clear();
                model.names_changed();
            }
            "empty list, signal deviceNamesChanged" => model
                .trigger(&source, ListTrigger::DeviceNamesChanged)
                .unwrap(),
            "profileChanged signal" => {
                *source.joystick_override.borrow_mut() = None;
                model.trigger(&source, ListTrigger::ProfileChanged).unwrap();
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
                model.trigger(&fake, DeviceTrigger::DeviceChangeEvent)
            }
            "stick" | "stick again" | "stick again 2" => model.set_guid(&fake, STICK),
            "empty device" => model.set_guid(&fake, EMPTY),
            "refresh 3" => model.trigger(&fake, DeviceTrigger::InputItemChanged(3)),
            "mode Alt" => {
                model.set_mode("Alt");
                Ok(())
            }
            "mode Default (0 rows)" => {
                model.set_mode("Default");
                Ok(())
            }
            "profile changed" => model.trigger(&fake, DeviceTrigger::ProfileChanged),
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

// ---- LogicalDeviceSelectorModel ----------------------------------------------------------

/// Python's `InputType.name` (the enum member name the generator logs).
fn member(t: InputType) -> &'static str {
    match t {
        InputType::Keyboard => "Keyboard",
        InputType::JoystickAxis => "JoystickAxis",
        InputType::JoystickButton => "JoystickButton",
        InputType::JoystickHat => "JoystickHat",
        InputType::Mouse => "Mouse",
        InputType::VirtualButton => "VirtualButton",
        InputType::Invalid => "Invalid",
    }
}

struct Logical {
    calls: RefCell<Vec<String>>,
}

impl Logical {
    fn matching(types: &[InputType]) -> Vec<LogicalInput> {
        let all = [
            (InputType::JoystickAxis, 1, "Logical Axis 1"),
            (InputType::JoystickAxis, 2, "Logical Axis 2"),
            (InputType::JoystickButton, 1, "Logical Button 1"),
            (InputType::JoystickButton, 2, "Logical Button 2"),
            (InputType::JoystickHat, 1, "Logical Hat 1"),
        ];
        all.into_iter()
            .filter(|(t, _, _)| types.is_empty() || types.contains(t))
            .map(|(t, id, label)| LogicalInput {
                choice_label: label.to_owned(),
                id,
                input_type: t,
            })
            .collect()
    }

    fn names(types: &[InputType]) -> String {
        types
            .iter()
            .map(|t| member(*t))
            .collect::<Vec<_>>()
            .join(",")
    }
}

impl LogicalFacts for Logical {
    fn label_count(&self, types: &[InputType]) -> usize {
        self.calls
            .borrow_mut()
            .push(format!("labels_of_type:{}", Self::names(types)));
        Self::matching(types).len()
    }
    fn inputs_of_type(&self, types: &[InputType]) -> Vec<LogicalInput> {
        self.calls
            .borrow_mut()
            .push(format!("inputs_of_type:{}", Self::names(types)));
        Self::matching(types)
    }
    fn device_guid(&self) -> String {
        "f0af472f-8e17-493b-a1eb-7333ee8543f2".to_owned()
    }
}

fn error_value(e: &PyError) -> Value {
    serde_json::json!({ "error": e.class, "message": e.message })
}

#[test]
fn logical_selector_matches_python_step_by_step() {
    let golden = golden();
    let logical = Logical {
        calls: RefCell::new(Vec::new()),
    };
    let mut model = LogicalSelectorRules::new();
    let mut generation = u64::MAX;
    // The generator builds its identifier list once, before the first `currentIdentifier` step:
    // "current" is the object that was current then.
    let mut at_list_time: Option<InputIdentifier> = None;
    for step in golden["selector"][0]["steps"].as_array().unwrap() {
        let name = step["step"].as_str().unwrap();
        let at = format!("selector step {name}");
        logical.calls.borrow_mut().clear();
        let result: Result<(), PyError> = if name == "construct" {
            Ok(())
        } else if let Some(list) = name.strip_prefix("validTypes ") {
            let kinds: Vec<String> = match list {
                "all three" => vec!["axis".into(), "button".into(), "hat".into()],
                "axis again" => vec!["axis".into()],
                list => serde_json::from_str::<Value>(&list.replace('\'', "\""))
                    .unwrap()
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|v| v.as_str().unwrap().to_owned())
                    .collect(),
            };
            model.set_valid_types(&logical, &kinds)
        } else if let Some(index) = name.strip_prefix("currentIndex ") {
            model.set_current_index(&logical, index.parse().unwrap())
        } else if name == "identifier button 2" {
            let ident = InputIdentifier::new(
                Some("f0af472f-8e17-493b-a1eb-7333ee8543f2"),
                Some(InputType::JoystickButton),
                Some(IdKey::Num(2)),
            );
            model.set_current_identifier(&logical, &ident)
        } else if let Some(which) = name.strip_prefix("currentIdentifier ") {
            let guid = Some("f0af472f-8e17-493b-a1eb-7333ee8543f2");
            let listed = at_list_time
                .get_or_insert_with(|| model.current_identifier().clone())
                .clone();
            let ident = match which {
                "axis 2" | "axis 2 again" => {
                    InputIdentifier::new(guid, Some(InputType::JoystickAxis), Some(IdKey::Num(2)))
                }
                "button 1 not in filter" => {
                    InputIdentifier::new(guid, Some(InputType::JoystickButton), Some(IdKey::Num(1)))
                }
                "empty" => InputIdentifier::default(),
                "current" => listed,
                other => panic!("identifier {other}"),
            };
            model.set_current_identifier(&logical, &ident)
        } else if name == "logicalDeviceModified" {
            model.refresh_model();
            Ok(())
        } else {
            panic!("unknown step {name}")
        };
        match (&result, step["error"].is_null()) {
            (Ok(()), true) => {}
            (Err(e), false) => assert_eq!(error_value(e), step["error"], "{at}: exception"),
            (r, _) => panic!("{at}: {r:?} vs {}", step["error"]),
        }
        assert_eq!(
            emit_json(model.take_emits()),
            step["events"],
            "{at}: signals"
        );
        // The snapshot reads: row count, valid types, index, identifier, every cell.
        let rows = model.row_count(&logical) as i64;
        assert_eq!(rows, step["rows"].as_i64().unwrap(), "{at}: rows");
        assert_eq!(
            model.valid_types(),
            texts(&step["valid_types"]),
            "{at}: types"
        );
        assert_eq!(
            model.current_index(),
            step["index"].as_i64().unwrap(),
            "{at}: index"
        );
        let want = &step["identifier"];
        let ident = model.current_identifier();
        assert_eq!(ident.device_guid(), want["guid"].as_str(), "{at}: guid");
        assert_eq!(
            ident.input_type().map(|t| t.name()),
            want["type"].as_str(),
            "{at}: type"
        );
        assert_eq!(ident.input_id().cloned(), id_of(&want["id"]), "{at}: id");
        let fresh = model.identifier_generation() != generation;
        generation = model.identifier_generation();
        // A new object is made on each change (the golden counts distinct objects).
        assert_eq!(
            fresh,
            want["fresh"].as_bool().unwrap(),
            "{at}: new identifier object"
        );
        let mut cells = BTreeMap::new();
        for r in -1..=rows {
            for role in [
                USER_ROLE + 1,
                USER_ROLE + 2,
                USER_ROLE + 3,
                USER_ROLE,
                USER_ROLE + 4,
                0,
            ] {
                cells.insert(
                    format!("{r}:{role}"),
                    match model.data(&logical, r, role) {
                        Ok(Some(SelectorCell::Text(t))) => serde_json::json!({ "value": t }),
                        Ok(Some(SelectorCell::Int(n))) => serde_json::json!({ "value": n }),
                        Ok(None) => serde_json::json!({ "value": null }),
                        Err(e) => error_value(&e),
                    },
                );
            }
        }
        same_map(cells, &step["cells"], &at);
        assert_eq!(logical.calls.take(), texts(&step["calls"]), "{at}: calls");
    }
}

// ---- DeviceAxisSeries -------------------------------------------------------------------

fn event_from(info: &Value) -> AxisEvent {
    let e = &info["event"];
    AxisEvent {
        device_guid: e[0].as_str().unwrap().to_owned(),
        event_type: type_of(e[1].as_str().unwrap()),
        identifier: id_of(&e[2]).unwrap(),
        value: e[3].as_f64().unwrap(),
        synthetic: e[4].as_bool().unwrap(),
    }
}

#[test]
fn axis_series_matches_python_step_by_step() {
    let golden = golden();
    let fake = Fake::new();
    fake.pad_known.set(false);
    let mut model = AxisSeriesRules::new();
    for step in golden["series"][0]["steps"].as_array().unwrap() {
        let name = step["step"].as_str().unwrap();
        let at = format!("series step {name}");
        fake.take();
        let now = step["now"].as_f64().unwrap();
        let clock_calls = RefCell::new(Vec::<String>::new());
        let mut clock = || {
            clock_calls.borrow_mut().push("monotonic".to_owned());
            now
        };
        let mut result: Value = Value::Null;
        let mut error: Option<PyError> = None;
        let mut warnings: Vec<String> = Vec::new();
        match name {
            "construct" => {}
            n if n.starts_with("guid ") => {
                let guid = match n {
                    "guid ''" => "",
                    "guid unknown" => PAD,
                    "guid empty device" => EMPTY,
                    _ => STICK,
                };
                if let Err(e) = model.set_guid(&fake, guid) {
                    error = Some(e);
                }
            }
            "device change, still gone" => {
                if let Err(e) = model.device_list_changed(&fake) {
                    error = Some(e);
                }
            }
            n if n.starts_with("window ") => {
                model.set_window_size(if n == "window 10" { 10 } else { 20 });
            }
            n if n.starts_with("event ") => {
                model.event_callback(&event_from(&step["info"]), &mut clock)
            }
            n if n.starts_with("update") => {
                match model.update_series(step["info"]["update"].as_i64().unwrap(), &mut clock) {
                    Ok(SeriesUpdate::Replace(points)) => {
                        result = Value::Array(
                            points
                                .iter()
                                .map(|(x, y)| {
                                    serde_json::json!([x.to_string_repr(), y.to_string_repr()])
                                })
                                .collect(),
                        );
                    }
                    Ok(SeriesUpdate::Warning(text)) => warnings.push(format!("WARNING:{text}")),
                    Err(e) => error = Some(e),
                }
            }
            other => panic!("unknown step {other}"),
        }
        if name.starts_with("update") {
            // Floats compare by their bits, from the repr text.
            let want = &step["result"];
            if let (Value::Array(got), Value::Array(want)) = (&result, want) {
                assert_eq!(got.len(), want.len(), "{at}: points");
                for (g, w) in got.iter().zip(want) {
                    for k in 0..2 {
                        let a: f64 = g[k].as_str().unwrap().parse().unwrap();
                        let b: f64 = w[k].as_str().unwrap().parse().unwrap();
                        assert_eq!(a.to_bits(), b.to_bits(), "{at}: point {g} vs {w}");
                    }
                }
            } else {
                assert_eq!(result, *want, "{at}: result");
            }
        }
        match (&error, step["error"].is_null()) {
            (None, true) => {}
            (Some(e), false) => assert_eq!(error_value(e), step["error"], "{at}: exception"),
            (r, _) => panic!("{at}: {r:?} vs {}", step["error"]),
        }
        assert_eq!(warnings, texts(&step["warnings"]), "{at}: warnings");
        assert_eq!(
            emit_json(model.take_emits()),
            step["events"],
            "{at}: signals"
        );
        assert_eq!(model.guid(), step["guid"].as_str().unwrap(), "{at}: guid");
        assert_eq!(
            model.window_size(),
            step["window"].as_i64().unwrap(),
            "{at}: window"
        );
        let mut calls = fake.take();
        calls.extend(clock_calls.borrow().iter().cloned());
        assert_eq!(calls, texts(&step["calls"]), "{at}: calls");
        let count = match model.axis_count() {
            Ok(n) => serde_json::json!({ "value": n }),
            Err(e) => error_value(&e),
        };
        assert_eq!(count, step["axis_count"], "{at}: axisCount");
        for i in -4..5 {
            let got = match model.axis_identifier(i) {
                Ok(n) => serde_json::json!({ "value": n }),
                Err(e) => error_value(&e),
            };
            assert_eq!(
                got,
                step["identifiers"][i.to_string()],
                "{at}: axisIdentifier({i})"
            );
        }
    }
}

trait ReprFloat {
    fn to_string_repr(&self) -> String;
}

impl ReprFloat for f64 {
    /// Python's `repr(float)`.
    fn to_string_repr(&self) -> String {
        gremlin_core::py_repr::float_repr(*self)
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
