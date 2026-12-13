// SPDX-License-Identifier: GPL-3.0-only

//! Replays the golden's Save and Remove steps (`testdata/expected.json`, made by
//! `test/golden_files/make_sensitivity_backend_expected.py` from Python's
//! `_SensitivityBackend`) over the Rust write and compares the answer, the asks of the page
//! and the profile as it would be saved. The profile's ids are compared by order of first
//! appearance: Python's counter also counted uuids it drew and dropped, the Rust ids do not.

use std::cell::RefCell;
use std::collections::HashMap;

use serde_json::{json, Value};

use gremlin_core::event::InputType;
use gremlin_core::profile_model::library_ops::ItemRef;
use gremlin_core::profile_model::{CreateEnv, InputKey};

use super::*;
use crate::action_editors::curve::{Kind, Knot, P};
use crate::backends::layout_profile::test_world::{repo_file, ScenarioFacts, TestWorld};

const GOLDEN: &str = include_str!("../testdata/expected.json");

/// `FakeLayout` of the generator: the page as the write asks it.
struct FakePage {
    guid: String,
    mode: String,
    items: Vec<Value>,
    asked: RefCell<Vec<String>>,
    pending: RefCell<Option<PendingEdit>>,
}

impl FakePage {
    fn ask(&self, name: &str, args: &[&str]) {
        self.asked
            .borrow_mut()
            .push(format!("{name}({})", serde_json::to_string(args).unwrap()));
    }
}

impl WritePage for FakePage {
    fn item_info(&self, key: &str) -> Option<PageItem> {
        self.ask("itemInfo", &[key]);
        self.items
            .iter()
            .find(|i| {
                key == format!(
                    "parent:{}:{}",
                    i["kind"].as_str().unwrap(),
                    i["id"].as_i64().unwrap()
                )
            })
            .and_then(|i| PageItem::from_json(i).ok())
    }
    fn device_uuid(&self) -> String {
        self.ask("deviceUuid", &[]);
        self.guid.clone()
    }
    fn mode(&self) -> String {
        self.ask("layoutState", &[]);
        self.mode.clone()
    }
    fn ordered_items(&self) -> Vec<PageItem> {
        self.ask("orderedItems", &[]);
        self.items
            .iter()
            .filter_map(|i| PageItem::from_json(i).ok())
            .collect()
    }
    fn set_pending_edit(&self, edit: Option<PendingEdit>) {
        *self.pending.borrow_mut() = edit;
    }
    fn apply_edit(&self, key: &str, label: &str) -> Result<bool, PyError> {
        self.ask("applyEdit", &[key, label]);
        let edit = self.pending.borrow().clone();
        if let Some(edit) = edit {
            edit().map_err(|e| PyError {
                class: e.kind,
                text: e.message,
            })?;
        }
        Ok(true)
    }
}

/// `_sens_data`: a private Advanced curve of the generator's `adv`.
fn curve_of(adv: &Value) -> (Curve, [f64; 4]) {
    let kind = match adv["kind"].as_str().unwrap() {
        "PiecewiseLinear" => Kind::PiecewiseLinear,
        "CubicSpline" => Kind::CubicSpline,
        _ => Kind::CubicBezierSpline,
    };
    let points: Vec<P> = adv["points"]
        .as_array()
        .unwrap()
        .iter()
        .map(|p| P::new(p[0].as_f64().unwrap(), p[1].as_f64().unwrap()))
        .collect();
    let symmetric = adv["symmetric"].as_bool().unwrap();
    let mut curve = if kind == Kind::CubicBezierSpline {
        // Flat list: handle, knot, handle (the first knot has no left handle, the last none
        // on the right).
        let count = points.len().div_ceil(3);
        let mut at = 0;
        let mut knots = Vec::new();
        for i in 0..count {
            let left = (i > 0).then(|| {
                at += 1;
                points[at - 1]
            });
            at += 1;
            let center = points[at - 1];
            let right = (i < count - 1).then(|| {
                at += 1;
                points[at - 1]
            });
            knots.push(Knot {
                center,
                left,
                right,
            });
        }
        Curve::from_parts(kind, symmetric, Vec::new(), knots)
    } else {
        Curve::from_parts(kind, symmetric, points, Vec::new())
    };
    curve.fit().expect("the golden's curves fit");
    let dz: Vec<f64> = adv["deadzone"]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v.as_f64().unwrap())
        .collect();
    (curve, [dz[0], dz[1], dz[2], dz[3]])
}

/// The profile text with the ids numbered by first appearance, and no byte-order mark.
pub(in crate::backends::sensitivity) fn normalised(xml: &str) -> String {
    const HEAD: &str = "00000000-0000-4000-8000-";
    let xml = xml.trim_start_matches('\u{feff}').replace("\r\n", "\n");
    let mut seen: HashMap<String, usize> = HashMap::new();
    let mut out = String::new();
    let mut rest = xml.as_str();
    while let Some(at) = rest.find(HEAD) {
        out.push_str(&rest[..at]);
        let id = &rest[at..at + HEAD.len() + 12];
        let n = seen.len();
        let n = *seen.entry(id.to_owned()).or_insert(n);
        out.push_str(&format!("ID{n}"));
        rest = &rest[at + HEAD.len() + 12..];
    }
    out.push_str(rest);
    out.trim().to_owned()
}

#[test]
fn the_golden_writes_are_pythons() {
    let golden: Value = serde_json::from_str(GOLDEN).unwrap();
    let guid = golden["guid"].as_str().unwrap().to_owned();
    let mode = golden["mode"].as_str().unwrap().to_owned();
    let world = TestWorld::from_xml(&repo_file("test/golden_files/profile/empty.xml"));
    world.set_facts(ScenarioFacts::from_spec(
        &json!({}),
        &json!({"30,False": "A"}),
    ));
    let page = FakePage {
        guid: guid.clone(),
        mode: mode.clone(),
        items: golden["items"].as_array().unwrap().clone(),
        asked: RefCell::new(Vec::new()),
        pending: RefCell::new(None),
    };
    let key = InputKey::new(&guid, InputType::JoystickAxis, 1, &mode);
    let mut data: HashMap<String, (Curve, [f64; 4])> = HashMap::new();
    let mut buttons: HashMap<String, ButtonInput> = HashMap::new();
    let mut writes = 0;
    let mut setup = false;
    for (i, step) in golden["scenarios"][0]["steps"]
        .as_array()
        .unwrap()
        .iter()
        .enumerate()
    {
        let name = step["name"].as_str().unwrap();
        let args = step["args"].as_array().unwrap();
        let what = format!("step {i} {name} {}", step["args"]);
        match name {
            // The generator's setup comes before the first read with a profile.
            "read" if !setup => {
                setup = true;
                world.run_model(|m| {
                    m.get_or_create_input(&key);
                    let root = m.add_binding(&key);
                    for tag in [
                        "description",
                        "axis-delta",
                        "dual-axis-deadzone",
                        "split-axis",
                    ] {
                        let id = m
                            .create_action(
                                tag,
                                InputType::JoystickAxis,
                                Some(&ItemRef::Input(key.clone())),
                                true,
                                &CreateEnv::default(),
                            )
                            .unwrap();
                        m.insert_action(&root, "actions", None, &id).unwrap();
                    }
                });
                assert_eq!(
                    normalised(&world.xml()),
                    normalised(step["xml"].as_str().unwrap()),
                    "{what}: the setup profile"
                );
            }
            "make_button" => {
                let ident = step["answer"]["ident"].as_str().unwrap().to_owned();
                buttons.insert(ident.clone(), ButtonInput::of_ident(&ident).unwrap());
            }
            "editor_new" => {
                data.insert(args[0].as_str().unwrap().to_owned(), curve_of(&args[1]));
            }
            "editor_drop" => {
                data.remove(args[0].as_str().unwrap());
            }
            "save_write" | "remove_write" => {
                writes += 1;
                page.asked.borrow_mut().clear();
                let data_of = |slot: &str| data.get(slot).cloned();
                let button_of = |ident: &str| buttons.get(ident).cloned();
                let env = WriteEnv {
                    world: world.clone(),
                    page: &page,
                    data: &data_of,
                    button: &button_of,
                };
                let got = if name == "save_write" {
                    let keys: Vec<String> = args[0]
                        .as_array()
                        .unwrap()
                        .iter()
                        .map(|k| k.as_str().unwrap().to_owned())
                        .collect();
                    save_write(&env, &keys, &args[1])
                } else {
                    remove_write(&env, args[0].as_str().unwrap(), args[1].as_str())
                };
                match (&got, step.get("answer"), step.get("error")) {
                    (Ok(v), Some(want), None) => assert_eq!(&json!(v), want, "{what}"),
                    (Err(e), None, Some(want)) => {
                        assert_eq!(&json!(e.to_string()), want, "{what}");
                    }
                    other => panic!("{what}: {other:?}"),
                }
                let want: Vec<&str> = step["layout"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|l| l.as_str().unwrap())
                    .collect();
                assert_eq!(*page.asked.borrow(), want, "{what}: the page's asks");
                if let Some(xml) = step.get("xml").and_then(Value::as_str) {
                    assert_eq!(normalised(&world.xml()), normalised(xml), "{what}: profile");
                }
                // The window clears the page's pending edit after each write.
                assert!(page.pending.borrow().is_none(), "{what}: pending edit left");
            }
            _ => {}
        }
    }
    assert_eq!(writes, 10, "every write step was replayed");
}

/// The page model's address reaches its backend's pending edit; a gone page is refused.
#[test]
fn the_pending_edit_is_set_by_the_page_models_address() {
    use crate::backends::hardware_layout::{
        forget_page_edit, register_page_edit, set_page_pending_edit,
    };
    let seen: Rc<RefCell<Vec<bool>>> = Rc::new(RefCell::new(Vec::new()));
    let sink = Rc::clone(&seen);
    register_page_edit(
        0x1234,
        Box::new(move |edit| sink.borrow_mut().push(edit.is_some())),
    );
    let edit: PendingEdit = Rc::new(|| Ok(()));
    assert!(set_page_pending_edit(0x1234, Some(edit)));
    assert!(set_page_pending_edit(0x1234, None));
    assert!(!set_page_pending_edit(0x9999, None));
    forget_page_edit(0x1234);
    assert!(!set_page_pending_edit(0x1234, None));
    assert_eq!(*seen.borrow(), vec![true, false]);
}
