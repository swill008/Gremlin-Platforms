// SPDX-License-Identifier: GPL-3.0-only

//! Golden tests: the same steps the saved answers hold (`test/golden_files/`, kept by hand),
//! first run through the old models, over the Rust profile model. Each step's log (notices, the
//! model's own signals, row events, running-mode and main-window calls) must read as
//! The old program's, in order, and so must the answers, the rows and the saved profile.
//!
//! The hub is the test's [`Bus`]: a notice is logged by the fake port and handed to the
//! models that follow it, in the order they were made (the old program's connection order).

use std::sync::Mutex;
use std::time::Duration;

use gremlin_core::event::{HatDirection, InputType};
use gremlin_core::flow::OUT;
use gremlin_core::notices::{Notice, Topic};
use gremlin_core::profile_model::library_ops::ItemRef;
use gremlin_core::profile_model::InputKey;
use gremlin_core::profile_model::{StepKind, StepPlace};
use serde_json::{json, Value};

use super::bindings::{BindingAt, InputItem, ItemBinding};
use super::buttons::{HatDirections, VirtualButton};
use super::fake::{load, FakePort};
use super::modes::{ModeHierarchy, ModeList};
use super::selection::{reuse_or_replace, Reuse, Selection};
use super::settings::{InitialValues, OutputVjoys, ProfileSettings, StartupModes, VjoyModes};
use super::{with_open, Out, ProfilePort};

const GOLDEN: &str = include_str!("../../../../../test/golden_files/profile_qml_expected.json");
const STICK: &str = "11111111-1111-4111-8111-111111111111";

fn golden() -> Value {
    serde_json::from_str(GOLDEN).expect("golden JSON")
}

/// A model that follows notices.
trait Follower {
    fn on_notice(&mut self, port: &FakePort, notice: &Notice) -> Vec<Out>;
}

/// The hub of a test: replays a rule's outs into the port's log and the followers.
struct Bus<'a> {
    port: &'a FakePort,
    followers: Vec<Box<dyn Follower + 'a>>,
}

impl<'a> Bus<'a> {
    fn new(port: &'a FakePort) -> Self {
        Self {
            port,
            followers: Vec::new(),
        }
    }

    fn replay(&mut self, outs: Vec<Out>) {
        for out in outs {
            match out {
                Out::Signal(name) => self.port.note(format!("signal:{name}")),
                Out::Reset => self.port.note("reset"),
                Out::RowsRemoved(a, b) => self.port.note(format!("rowsRemoved:{a},{b}")),
                Out::RowsMoved {
                    source,
                    destination,
                } => self.port.note(format!("rowsMoved:{source},{destination}")),
                Out::Notice(n) => self.notice(n),
            }
        }
    }

    fn notice(&mut self, notice: Notice) {
        self.port.send(notice.clone());
        let mut followers = std::mem::take(&mut self.followers);
        for f in &mut followers {
            let outs = f.on_notice(self.port, &notice);
            self.replay(outs);
        }
        self.followers = followers;
    }
}

struct ListFollower<'a>(&'a Mutex<ModeList>);
impl Follower for ListFollower<'_> {
    fn on_notice(&mut self, port: &FakePort, n: &Notice) -> Vec<Out> {
        match n.topic() {
            Topic::ProfileChanged | Topic::ModesChanged => self.0.lock().unwrap().reset(port),
            _ => Vec::new(),
        }
    }
}

struct HierFollower;
impl Follower for HierFollower {
    fn on_notice(&mut self, _port: &FakePort, n: &Notice) -> Vec<Out> {
        if n.topic() == Topic::ProfileChanged {
            ModeHierarchy.on_profile_changed()
        } else {
            Vec::new()
        }
    }
}

fn mode_rows(list: &Mutex<ModeList>) -> Value {
    Value::Array(
        list.lock()
            .unwrap()
            .rows()
            .iter()
            .map(|r| json!([r.name, r.parent_name, r.depth]))
            .collect(),
    )
}

/// A saved text with its ids numbered by first appearance: two runs of the converter give the
/// boxes and connections ids of their own, so the golden profile text is compared by shape.
fn by_shape(xml: &str) -> String {
    let mut seen: Vec<String> = Vec::new();
    let mut out = String::new();
    let mut rest = xml;
    while let Some(at) = rest.find(|c: char| c.is_ascii_hexdigit()) {
        out.push_str(&rest[..at]);
        rest = &rest[at..];
        let id = rest.get(..36).filter(|t| {
            t.chars().enumerate().all(|(i, c)| match i {
                8 | 13 | 18 | 23 => c == '-',
                _ => c.is_ascii_hexdigit(),
            })
        });
        match id {
            Some(id) => {
                let n = seen.iter().position(|s| s == id).unwrap_or_else(|| {
                    seen.push(id.to_owned());
                    seen.len() - 1
                });
                out.push_str(&format!("<id {n}>"));
                rest = &rest[36..];
            }
            None => {
                out.push_str(&rest[..1]);
                rest = &rest[1..];
            }
        }
    }
    out.push_str(rest);
    out
}

fn check_step(section: &str, i: usize, expected: &Value, field: &str, actual: &Value) {
    assert_eq!(
        &expected[field], actual,
        "{section} step {i} ({}): {field}",
        expected["call"]
    );
}

#[test]
fn modes_match_the_python_models_step_by_step() {
    let gold = golden();
    let port = FakePort::with_file("actions_all.xml");
    let list = Mutex::new(ModeList::new(&port));
    let hier = ModeHierarchy;
    let mut bus = Bus::new(&port);
    bus.followers.push(Box::new(ListFollower(&list)));
    bus.followers.push(Box::new(HierFollower));

    let steps = gold["modes"]["steps"].as_array().expect("steps");
    for (i, step) in steps.iter().enumerate() {
        let call = step["call"].as_str().unwrap_or_default();
        let parts: Vec<&str> = call.split('|').collect();
        let answer: Value = match parts[0] {
            "start" => Value::Null,
            "nameTaken" => json!(hier.name_taken(&port, parts[1], parts[2])),
            "newMode" => {
                let outs = hier.new_mode(&port, parts[1]).expect("newMode");
                bus.replay(outs);
                Value::Null
            }
            "renameMode" => {
                let outs = hier
                    .rename_mode(&port, parts[1], parts[2])
                    .expect("renameMode");
                bus.replay(outs);
                Value::Null
            }
            "bindingCount" => json!(hier.binding_count(&port, parts[1])),
            "validParents" => Value::Array(
                hier.valid_parents(&port, parts[1])
                    .expect("validParents")
                    .into_iter()
                    .map(|v| json!({ "value": v }))
                    .collect(),
            ),
            "setParent" => {
                let outs = hier
                    .set_parent(&port, parts[1], parts[2])
                    .expect("setParent");
                bus.replay(outs);
                Value::Null
            }
            "deleteMode" => {
                let outs = hier.delete_mode(&port, parts[1]).expect("deleteMode");
                bus.replay(outs);
                Value::Null
            }
            "profileChanged" => {
                bus.notice(Notice::Plain(Topic::ProfileChanged));
                Value::Null
            }
            other => panic!("unknown step {other}"),
        };
        check_step("modes", i, step, "answer", &answer);
        let log: Vec<String> = port.take();
        check_step("modes", i, step, "log", &json!(log));
        check_step("modes", i, step, "rows", &mode_rows(&list));
    }
}

/// Gripe 86: what Manage Modes shows beside Undo and Redo, and what each tells the program: a
/// rename and a delete are told as such when they are undone and redone, so the pages' own
/// Undo steps and the window's mode follow.
#[test]
fn manage_modes_undoes_and_redoes_each_edit() {
    const SIGNAL: &str = "Signal(\"modesChanged\")";
    let port = FakePort::with_file("actions_all.xml");
    let hier = ModeHierarchy;
    let shown = || {
        [
            hier.undo_tip(&port),
            hier.redo_tip(&port),
            hier.last_change(&port),
            hier.undone(&port),
        ]
    };
    let notices = |outs: Vec<Out>| -> Vec<String> {
        let mut lines = port.take();
        lines.extend(outs.iter().map(|o| match o {
            Out::Notice(n) => super::fake::notice_line(n),
            o => format!("{o:?}"),
        }));
        lines
    };
    assert_eq!(shown(), ["", "", "", ""]);
    assert!(hier.undo(&port).is_empty() && hier.redo(&port).is_empty());

    hier.rename_mode(&port, "Combat", "Fight").unwrap();
    port.take();
    let name = "Rename mode Combat to Fight";
    assert_eq!(
        shown(),
        [
            format!("Undo {name}"),
            String::new(),
            format!("Last change: {name}"),
            String::new()
        ]
    );
    assert_eq!(
        notices(hier.undo(&port)),
        [
            "running_rename:Fight>Combat",
            "follow:Fight>Combat",
            r#"notice:modeRenamed["Fight","Combat"]"#,
            "notice:modesChanged",
            SIGNAL
        ]
    );
    assert_eq!(
        shown(),
        [
            String::new(),
            format!("Redo {name}"),
            String::new(),
            format!("Undone: {name}")
        ]
    );
    assert_eq!(
        notices(hier.redo(&port))[2],
        r#"notice:modeRenamed["Combat","Fight"]"#
    );

    hier.delete_mode(&port, "Fight").unwrap();
    port.take();
    assert_eq!(
        notices(hier.undo(&port)),
        [
            "notice:modesChanged",
            "notice:reloadCurrentInputItem",
            SIGNAL
        ]
    );
    assert_eq!(
        notices(hier.redo(&port)),
        [
            "running_drop:Fight",
            "follow:Fight>Default",
            r#"notice:modeDeleted["Fight"]"#,
            "notice:modesChanged",
            SIGNAL
        ]
    );

    // An added mode goes as a deleted one does.
    hier.new_mode(&port, "Extra").unwrap();
    assert!(notices(hier.undo(&port)).contains(&r#"notice:modeDeleted["Extra"]"#.to_owned()));
    hier.redo(&port);
    hier.set_parent(&port, "Extra", "Landing").unwrap();
    assert_eq!(
        hier.undo_tip(&port),
        "Undo Set Extra to inherit from Landing"
    );
    assert_eq!(notices(hier.undo(&port)), ["notice:modesChanged", SIGNAL]);

    // Refused during a Run: the steps stay.
    *port.locked.lock().unwrap() = true;
    let before = (shown(), port.xml());
    assert!(hier.undo(&port).is_empty() && hier.redo(&port).is_empty());
    assert_eq!((shown(), port.xml()), before);
    *port.locked.lock().unwrap() = false;

    // A step that can't be played says why.
    hier.delete_mode(&port, "Extra").unwrap();
    with_open(&port, |m| m.add_mode("Extra")).unwrap().unwrap();
    port.take();
    assert_eq!(
        notices(hier.undo(&port)),
        [
            r#"notice:showNotification["Undo","The mode 'Extra' can't be put back: a mode with that name is in the profile now."]"#,
            SIGNAL
        ]
    );
}

/// Gripe 50: Inherits from, Startup Mode and the mode list show one order.
#[test]
fn the_mode_lists_do_not_put_capitals_first() {
    crate::binding_pages::testkit::ensure_registry();
    let port = FakePort::new(Some(gremlin_core::profile_model::ProfileModel::new()));
    for name in ["Zulu", "alpha", "Bravo"] {
        ModeHierarchy.new_mode(&port, name).unwrap();
    }
    assert_eq!(
        ModeHierarchy.valid_parents(&port, "Default").unwrap(),
        ["", "alpha", "Bravo", "Zulu"]
    );
    assert_eq!(
        StartupModes::new(&port).names(),
        ["Last Active", "alpha", "Bravo", "Default", "Zulu"]
    );
    let list = ModeList::new(&port);
    let rows: Vec<&str> = list.rows().iter().map(|r| r.name.as_str()).collect();
    assert_eq!(rows, ["alpha", "Bravo", "Default", "Zulu"]);
}

struct StartupFollower<'a>(&'a Mutex<StartupModes>);
impl Follower for StartupFollower<'_> {
    fn on_notice(&mut self, port: &FakePort, n: &Notice) -> Vec<Out> {
        match n.topic() {
            Topic::ProfileChanged | Topic::ModesChanged => self.0.lock().unwrap().reset(port),
            _ => Vec::new(),
        }
    }
}

struct SettingsFollower;
impl Follower for SettingsFollower {
    fn on_notice(&mut self, _port: &FakePort, n: &Notice) -> Vec<Out> {
        match n.topic() {
            Topic::ProfileChanged | Topic::ConfigChanged => ProfileSettings.changed(),
            _ => Vec::new(),
        }
    }
}

struct VjoyFollower<'a>(&'a Mutex<VjoyModes>);
impl Follower for VjoyFollower<'_> {
    fn on_notice(&mut self, port: &FakePort, n: &Notice) -> Vec<Out> {
        if n.topic() == Topic::ProfileChanged {
            self.0.lock().unwrap().reset(port)
        } else {
            Vec::new()
        }
    }
}

struct OutputsFollower<'a>(&'a Mutex<OutputVjoys>);
impl Follower for OutputsFollower<'_> {
    fn on_notice(&mut self, port: &FakePort, n: &Notice) -> Vec<Out> {
        if n.topic() == Topic::ProfileChanged {
            self.0.lock().unwrap().reset(port)
        } else {
            Vec::new()
        }
    }
}

fn vjoy_of(gold: &Value) -> Vec<(i64, Vec<i64>)> {
    let map = gold["vjoy"].as_object().expect("vjoy");
    map.iter()
        .map(|(k, v)| {
            (
                k.parse().expect("vjoy id"),
                v.as_array()
                    .expect("axes")
                    .iter()
                    .filter_map(Value::as_i64)
                    .collect(),
            )
        })
        .collect()
}

#[test]
fn settings_match_the_saved_answers_step_by_step() {
    let gold = golden();
    let mut port = FakePort::with_file("actions_all.xml");
    port.options_delay = gold["options_delay"].as_f64().expect("options delay");
    port.vjoy = vjoy_of(&gold);
    let port = port;
    let startup = Mutex::new(StartupModes::new(&port));
    let settings = ProfileSettings;
    let vmodes = Mutex::new(VjoyModes::new(&port));
    let outs = Mutex::new(OutputVjoys::new(&port));
    let mut bus = Bus::new(&port);
    bus.followers.push(Box::new(StartupFollower(&startup)));
    bus.followers.push(Box::new(SettingsFollower));
    bus.followers.push(Box::new(VjoyFollower(&vmodes)));
    bus.followers.push(Box::new(OutputsFollower(&outs)));

    let initial = |outs: &Mutex<OutputVjoys>| -> Value {
        Value::Array(
            outs.lock()
                .unwrap()
                .devices()
                .iter()
                .map(|d| {
                    let sub = InitialValues::new(d.clone());
                    let rows: Vec<Value> = (0..sub.row_count())
                        .map(|r| json!([sub.label(r), sub.value(&port, r)]))
                        .collect();
                    json!([d.vjoy_id, rows])
                })
                .collect(),
        )
    };

    for (i, step) in gold["settings"]["steps"]
        .as_array()
        .expect("steps")
        .iter()
        .enumerate()
    {
        let call = step["call"].as_str().unwrap_or_default();
        let answer: Value = match call {
            "start" => Value::Null,
            "startup=2" | "startup=0" => {
                let index = call[8..].parse().expect("index");
                let o = startup
                    .lock()
                    .unwrap()
                    .set_current_index(&port, index)
                    .expect("startup");
                bus.replay(o);
                Value::Null
            }
            "delay=0.25" | "delay=-1" => {
                let value: f64 = call[6..].parse().expect("delay");
                bus.replay(settings.set_macro_default_delay(&port, value));
                Value::Null
            }
            "from_options=true" | "from_options=false" => {
                bus.replay(settings.set_macro_delay_from_options(&port, call.ends_with("true")));
                Value::Null
            }
            "vjoy[1].isInput=true" | "vjoy[0].isInput=false" | "vjoy[0].isInput=true" => {
                let row = usize::from(call.starts_with("vjoy[1]"));
                let o = vmodes
                    .lock()
                    .unwrap()
                    .set_is_input(&port, row, call.ends_with("true"))
                    .expect("isInput");
                bus.replay(o);
                json!(true)
            }
            "initial[0][1]=0.5" | "initial[0][0]=-2" => {
                let row = usize::from(call.starts_with("initial[0][1]"));
                let value = if row == 1 { 0.5 } else { -2.0 };
                let device = outs.lock().unwrap().devices()[0].clone();
                json!(InitialValues::new(device).set_value(&port, row, value))
            }
            "modesChanged" => {
                with_open(&port, |m| m.add_mode("Alpha"))
                    .expect("profile")
                    .expect("add");
                bus.notice(Notice::Plain(Topic::ModesChanged));
                Value::Null
            }
            "configChanged" => {
                bus.notice(Notice::Plain(Topic::ConfigChanged));
                Value::Null
            }
            other => panic!("unknown step {other}"),
        };
        check_step("settings", i, step, "answer", &answer);
        check_step("settings", i, step, "log", &json!(port.take()));
        let st = startup.lock().unwrap();
        let rows: Vec<Value> = st
            .names()
            .iter()
            .enumerate()
            .map(|(n, name)| json!([name, n]))
            .collect();
        check_step("settings", i, step, "startup_rows", &json!(rows));
        check_step(
            "settings",
            i,
            step,
            "startup_index",
            &json!(st.current_index(&port)),
        );
        drop(st);
        check_step(
            "settings",
            i,
            step,
            "delay",
            &json!(settings.macro_default_delay(&port)),
        );
        check_step(
            "settings",
            i,
            step,
            "from_options",
            &json!(settings.macro_delay_from_options(&port)),
        );
        let vm = vmodes.lock().unwrap();
        let vrows: Vec<Value> = (0..vm.devices().len())
            .map(|r| json!([vm.devices()[r].vjoy_id, vm.is_input(&port, r)]))
            .collect();
        drop(vm);
        check_step("settings", i, step, "vjoy_rows", &json!(vrows));
        check_step("settings", i, step, "outputs", &initial(&outs));
    }
    assert_eq!(
        by_shape(&port.xml()),
        by_shape(gold["settings"]["xml"].as_str().unwrap_or_default())
    );
}

#[test]
fn label_value_lists_match_the_python_model() {
    let gold = golden();
    let sel_gold = &gold["selection"];
    let strings = |v: &[&str]| v.iter().map(|s| (*s).to_owned()).collect::<Vec<_>>();
    let mut sel = Selection::new(
        strings(&["One", "Two", "Three"]),
        strings(&["1", "2", "3"]),
        strings(&["a", "b"]),
        strings(&["i"]),
    );
    let port = FakePort::new(None);
    let mut bus = Bus::new(&port);
    for (i, step) in sel_gold["steps"]
        .as_array()
        .expect("steps")
        .iter()
        .enumerate()
    {
        let call = step["call"].as_str().unwrap_or_default();
        if let Some(value) = call.strip_prefix("value=") {
            bus.replay(sel.set_current_value(value));
        }
        check_step("selection", i, step, "log", &json!(port.take()));
        let rows: Vec<Value> = (0..sel.row_count())
            .map(|r| {
                let (l, v, b, ic) = sel.row(r).expect("row");
                json!([l, v, b, ic])
            })
            .collect();
        check_step("selection", i, step, "rows", &json!(rows));
        check_step("selection", i, step, "value", &json!(sel.current_value()));
        check_step("selection", i, step, "index", &json!(sel.current_index()));
    }
    let same = reuse_or_replace(
        Some(&sel),
        strings(&["One", "Two", "Three"]),
        strings(&["1", "2", "3"]),
        strings(&["a", "b"]),
    );
    assert_eq!(json!(same == Reuse::Keep), sel_gold["reuse_same"]);
    let made = |r: Reuse| -> Value {
        let Reuse::Replace(s) = r else {
            panic!("a new list")
        };
        let rows: Vec<(String, String)> = (0..s.row_count())
            .map(|i| {
                let (l, v, ..) = s.row(i).expect("row");
                (l.to_owned(), v.to_owned())
            })
            .collect();
        let bootstrap: Vec<String> = (0..s.row_count())
            .map(|i| s.row(i).expect("row").2.to_owned())
            .filter(|b| !b.is_empty())
            .collect();
        json!([
            rows.iter().map(|r| r.0.clone()).collect::<Vec<_>>(),
            rows.iter().map(|r| r.1.clone()).collect::<Vec<_>>(),
            bootstrap,
            s.current_index()
        ])
    };
    let replaced = reuse_or_replace(
        Some(&sel),
        strings(&["Three", "Four"]),
        strings(&["3", "4"]),
        Vec::new(),
    );
    assert_eq!(made(replaced), sel_gold["replaced"]);
    let fresh = reuse_or_replace(None, strings(&["X"]), strings(&["x"]), Vec::new());
    assert_eq!(made(fresh), sel_gold["fresh"]);
}

fn key(kind: InputType, id: i64) -> InputKey {
    InputKey::new(STICK, kind, id, "Default")
}

fn roots_of(port: &FakePort, item: &InputItem) -> Value {
    json!(item.roots(port))
}

#[test]
fn bindings_and_virtual_buttons_match_the_saved_answers_step_by_step() {
    let gold = golden();
    let steps = gold["bindings"]["steps"].as_array().expect("steps");
    // The ids the old program's uuid4 gave the new bindings (its load used some first).
    let first: u64 = steps[0]["roots"][0]
        .as_str()
        .and_then(|s| s.rsplit('-').next())
        .and_then(|n| n.parse().ok())
        .expect("first id");
    let mut model = load("actions_all.xml");
    let mut n = first - 1;
    model.set_id_source(move || {
        n += 1;
        format!("00000000-0000-4000-8000-{n:012}")
    });
    let port = FakePort::new(Some(model));
    let button9 = key(InputType::JoystickButton, 9);
    with_open(&port, |m| {
        for _ in 0..3 {
            m.add_start(&button9, InputType::JoystickButton)
                .expect("a new binding");
        }
    });
    let item = InputItem::new(ItemRef::Input(button9), 7);
    let mut bus = Bus::new(&port);

    let axis_key = key(InputType::JoystickAxis, 1);
    let hat_key = key(InputType::JoystickHat, 1);
    let first_root = |k: &InputKey| {
        with_open(&port, |m| m.input(k).expect("input").bindings[0].id.clone()).expect("profile")
    };
    let axis = ItemBinding::new(
        BindingAt {
            item: ItemRef::Input(axis_key.clone()),
            root: first_root(&axis_key),
        },
        None,
    );
    let hat = ItemBinding::new(
        BindingAt {
            item: ItemRef::Input(hat_key.clone()),
            root: first_root(&hat_key),
        },
        None,
    );
    let vb = VirtualButton::new(axis.at().clone());
    let hv = VirtualButton::new(hat.at().clone());
    let mut hd = HatDirections::default();

    for (i, step) in steps.iter().enumerate() {
        let call = step["call"].as_str().unwrap_or_default();
        let parts: Vec<&str> = call.split('|').collect();
        let answer: Value = match parts[0] {
            "start" => json!(item.row_count(&port)),
            "drop" => {
                if let Some(mv) = item.plan_drop(&port, parts[1], parts[2], parts[3]) {
                    item.apply_drop(&port, mv).expect("drop");
                    bus.replay(vec![Out::RowsMoved {
                        source: mv.source,
                        destination: mv.destination,
                    }]);
                }
                Value::Null
            }
            "delete" => {
                let row = item.delete_row(&port, parts[1]).expect("a row");
                let outs = item.delete(&port, row).expect("delete");
                bus.replay(
                    std::iter::once(Out::RowsRemoved(row, row))
                        .chain(outs)
                        .collect(),
                );
                Value::Null
            }
            "axis.inputType" => json!(axis.input_type(&port)),
            "axis.behavior" => json!(axis.behavior(&port)),
            "hat.behavior" => {
                let answer = json!(hat.behavior(&port));
                // The generator then made the hat a button and dropped what that logged.
                hat.set_behavior(&port, "button").expect("hat behavior");
                answer
            }
            "axis.actionCount" => json!(axis.action_count(&port)),
            "axis.behavior=axis" | "axis.behavior=button" => {
                let outs = axis
                    .set_behavior(&port, &call["axis.behavior=".len()..])
                    .expect("behavior");
                bus.replay(outs);
                if call.ends_with("button") {
                    json!(axis.action_count(&port))
                } else {
                    Value::Null
                }
            }
            "vb.read" => json!([
                vb.lower_limit(&port),
                vb.upper_limit(&port),
                vb.direction(&port)
            ]),
            "vb.lower=0.25" => {
                bus.replay(vb.set_lower_limit(&port, 0.25).expect("lower"));
                json!(vb.lower_limit(&port))
            }
            "vb.upper=2" => {
                bus.replay(vb.set_upper_limit(&port, 2.0).expect("upper"));
                json!(vb.upper_limit(&port))
            }
            "vb.direction=Below" | "vb.direction=below" => {
                bus.replay(vb.set_direction(&port, &call[13..]).expect("direction"));
                json!(vb.direction(&port))
            }
            "hat.north=true" | "hat.north=false" | "hat.east=true" => {
                let dir = if call.starts_with("hat.north") {
                    HatDirection::North
                } else {
                    HatDirection::East
                };
                bus.replay(
                    hv.set_hat_state(&port, dir, call.ends_with("true"))
                        .expect("hat"),
                );
                json!([
                    hv.hat_state(&port, HatDirection::North),
                    hv.hat_state(&port, HatDirection::East)
                ])
            }
            "hd.southwest=true" => {
                bus.replay(hd.set_state(HatDirection::SouthWest, true));
                let names: Vec<String> = hd.directions.iter().map(|d| format!("{d:?}")).collect();
                json!([hd.state(HatDirection::SouthWest), names])
            }
            other => panic!("unknown step {other}"),
        };
        if parts[0] == "hat.behavior" {
            check_step("bindings", i, step, "answer", &answer);
            check_step("bindings", i, step, "log", &json!(Vec::<String>::new()));
            port.take();
        } else {
            check_step("bindings", i, step, "answer", &answer);
            check_step("bindings", i, step, "log", &json!(port.take()));
        }
        check_step("bindings", i, step, "roots", &roots_of(&port, &item));
    }
    assert_eq!(
        by_shape(&port.xml()),
        by_shape(gold["bindings"]["xml"].as_str().unwrap_or_default())
    );
}

#[test]
fn edits_are_refused_while_the_profile_runs() {
    let port = FakePort::with_file("actions_all.xml");
    let button1 = key(InputType::JoystickButton, 1);
    let item = InputItem::new(ItemRef::Input(button1.clone()), 0);
    let roots = item.roots(&port);
    *port.locked.lock().unwrap() = true;
    let before = port.xml();
    assert_eq!(item.delete_row(&port, &roots[0]), None);
    let binding = ItemBinding::new(
        BindingAt {
            item: ItemRef::Input(button1),
            root: roots[0].clone(),
        },
        Some(0),
    );
    assert_eq!(
        binding.set_behavior(&port, "axis").expect("refused"),
        Vec::new()
    );
    assert_eq!(port.xml(), before);
}

/// 04 S49 (D-04-NO-PROFILE-EDITS-RUNNING): the Startup Mode does nothing while a Run goes,
/// with no signal and no text; after Stop it works.
#[test]
fn startup_mode_is_refused_while_the_profile_runs() {
    let port = FakePort::with_file("actions_all.xml");
    let startup = StartupModes::new(&port);
    let other = startup
        .names()
        .iter()
        .position(|n| *n != "Last Active" && n != "Default")
        .or_else(|| startup.names().iter().position(|n| n != "Last Active"))
        .expect("a mode");
    let was = startup.current_index(&port);
    *port.locked.lock().unwrap() = true;
    let before = port.xml();
    assert_eq!(
        startup
            .set_current_index(&port, i32::try_from(other).unwrap())
            .expect("refused"),
        Vec::new()
    );
    assert_eq!(startup.current_index(&port), was);
    assert_eq!(port.xml(), before);
    *port.locked.lock().unwrap() = false;
    if i32::try_from(other).unwrap() != was {
        assert!(!startup
            .set_current_index(&port, i32::try_from(other).unwrap())
            .expect("allowed")
            .is_empty());
    }
}

/// 04 S49: a virtual button's limits, the Note and Treat as do nothing while a Run goes (the old
/// program's `_edit_refused` places); after Stop each works.
#[test]
fn a_virtual_button_and_the_note_are_refused_while_the_profile_runs() {
    let port = FakePort::with_file("actions_all.xml");
    let axis_key = key(InputType::JoystickAxis, 1);
    let root = with_open(&port, |m| {
        m.input(&axis_key).expect("input").bindings[0].id.clone()
    })
    .expect("profile");
    let at = BindingAt {
        item: ItemRef::Input(axis_key),
        root,
    };
    let binding = ItemBinding::new(at.clone(), None);
    binding
        .set_behavior(&port, "button")
        .expect("treat as button");
    let vb = VirtualButton::new(at);
    *port.locked.lock().unwrap() = true;
    let before = port.xml();
    assert_eq!(
        vb.set_lower_limit(&port, 0.25).expect("refused"),
        Vec::new()
    );
    assert_eq!(
        binding.set_note(&port, "Fire").expect("refused"),
        Vec::new()
    );
    assert_eq!(port.xml(), before);
    *port.locked.lock().unwrap() = false;
    assert!(!vb.set_lower_limit(&port, 0.25).expect("allowed").is_empty());
    assert!(!binding.set_note(&port, "Fire").expect("allowed").is_empty());
    assert_ne!(port.xml(), before);
}

/// 04 S49 (D-04-NO-PROFILE-EDITS-RUNNING-VJOY): the macro delay, the vJoy Behavior and the
/// initial vJoy axis values are saved in the profile, so they do nothing while a Run goes (no
/// signal, no notice, nothing written); after Stop each works.
#[test]
fn the_macro_delay_and_the_vjoy_settings_are_refused_while_the_profile_runs() {
    use super::settings::{InitialValues, ProfileSettings, VjoyDevice, VjoyModes};
    let mut port = FakePort::with_file("actions_all.xml");
    port.vjoy = vec![(1, vec![1, 2])];
    let port = port;
    let settings = ProfileSettings;
    let modes = VjoyModes::new(&port);
    let initial = InitialValues::new(VjoyDevice {
        vjoy_id: 1,
        axis_ids: vec![1, 2],
    });
    let was = initial.value(&port, 1);
    let was_input = modes.is_input(&port, 0).expect("row");
    *port.locked.lock().unwrap() = true;
    let before = port.xml();
    assert_eq!(settings.set_macro_default_delay(&port, 0.4), Vec::new());
    assert_eq!(
        settings.set_macro_delay_from_options(&port, false),
        Vec::new()
    );
    assert!(modes
        .set_is_input(&port, 0, !was_input)
        .expect("refused")
        .is_empty());
    assert!(initial.set_value(&port, 1, 0.5));
    assert_eq!(port.xml(), before, "nothing was written");
    assert_eq!(initial.value(&port, 1), was);
    assert_eq!(modes.is_input(&port, 0), Some(was_input));
    *port.locked.lock().unwrap() = false;
    assert!(!settings.set_macro_default_delay(&port, 0.4).is_empty());
    assert!(!modes
        .set_is_input(&port, 0, !was_input)
        .expect("allowed")
        .is_empty());
    assert_eq!(modes.is_input(&port, 0), Some(!was_input));
    assert!(initial.set_value(&port, 1, 0.5));
    assert_eq!(initial.value(&port, 1), Some(0.5));
    assert_ne!(port.xml(), before);
}

#[test]
fn warnings_refresh_for_their_own_input_at_most_every_tenth_of_a_second() {
    let at = BindingAt {
        item: ItemRef::Input(key(InputType::JoystickButton, 1)),
        root: String::new(),
    };
    let mut b = ItemBinding::new(at, Some(3));
    let ms = Duration::from_millis;
    let changed = vec![Out::Signal("userFeedbackChanged")];
    assert_eq!(b.on_input_item_changed(3, ms(1000)), changed);
    assert_eq!(b.on_input_item_changed(4, ms(2000)), Vec::new());
    assert_eq!(b.on_input_item_changed(3, ms(1050)), Vec::new());
    assert_eq!(b.on_input_item_changed(3, ms(1100)), Vec::new());
    assert_eq!(b.on_input_item_changed(3, ms(1101)), changed);
    let mut orphan = ItemBinding::new(b.at().clone(), None);
    assert_eq!(orphan.on_input_item_changed(3, ms(5000)), Vec::new());
}

/// The crafted profile of the action analysis golden (saved answers, kept by hand).
const ANALYSIS: &str = include_str!("../../../core/src/action_analysis/testdata/expected.json");

#[test]
fn a_binding_shows_the_warnings_of_its_action_sequence() {
    crate::binding_pages::testkit::ensure_registry();
    let expected: Value = serde_json::from_str(ANALYSIS).expect("golden json");
    let crafted = &expected["profiles"][0];
    let model = gremlin_core::profile_model::ProfileModel::load(
        crafted["xml"].as_str().expect("xml"),
        None,
        &gremlin_core::profile_model::LoadContext::default(),
    )
    .expect("crafted profile loads");
    let port = FakePort::new(Some(model));
    // Case 7, "all four" (Map to Mouse, Map to vJoy, Response Curve, Dual Axis Deadzone), on
    // input 7; case 1 is empty. Converted to connections (bd9d1c65a), the curve and the
    // deadzone are on one path and the Mouse and vJoy boxes have nothing after them, so the
    // answer is the deadzone message alone, as the saved answer (case 7's axis results) says;
    // the "after it" warnings are core's own tests (a_curve_after_the_vjoy_box_warns).
    let at = |n: i64, i: usize| BindingAt {
        item: ItemRef::Input(InputKey::new(STICK, InputType::JoystickAxis, n, "Default")),
        root: crafted["cases"][i]["root"]
            .as_str()
            .expect("root")
            .to_owned(),
    };
    let all_four = ItemBinding::new(at(7, 6), Some(0)).user_feedback(&port);
    let seen: Vec<(i64, &str)> = all_four
        .iter()
        .map(|f| (f.kind.value(), f.message.as_str()))
        .collect();
    assert_eq!(
        seen,
        [(
            1,
            "Applying deadzones both in \"Response Curve\" and \"Dual Axis Deadzone\" \
             actions may lead to unexpected results."
        )]
    );
    let saved: Vec<(i64, &str)> = crafted["cases"][6]["results"]["JoystickAxis"]
        .as_array()
        .expect("case 7's axis answer")
        .iter()
        .map(|w| {
            (
                w[0].as_i64().expect("kind"),
                w[1].as_str().expect("message"),
            )
        })
        .collect();
    assert_eq!(seen, saved, "the saved answer of case 7");
    assert!(ItemBinding::new(at(1, 0), Some(0))
        .user_feedback(&port)
        .is_empty());
    // A binding the profile no longer has, and no open profile: nothing.
    let gone = BindingAt {
        item: ItemRef::Input(key(InputType::JoystickAxis, 99)),
        root: String::new(),
    };
    assert!(ItemBinding::new(gone.clone(), None)
        .user_feedback(&port)
        .is_empty());
    assert!(ItemBinding::new(gone, None)
        .user_feedback(&FakePort::new(None))
        .is_empty());
}

#[test]
fn no_open_profile_answers_empty() {
    let port = FakePort::new(None);
    assert!(ModeList::new(&port).rows().is_empty());
    assert!(!ModeHierarchy.name_taken(&port, "x", ""));
    assert_eq!(
        ModeHierarchy.new_mode(&port, "x").expect("no profile"),
        Vec::new()
    );
    assert_eq!(ModeHierarchy.binding_count(&port, "x"), 0);
    assert_eq!(StartupModes::new(&port).names(), ["Last Active"]);
    assert!(port.take().is_empty());
}

// ---- a binding is a start (16 S85; 04 S69, S70; 05 S43, S46) ----------------------------

/// The number of boxes in a saved text.
fn boxes_in(xml: &str) -> usize {
    xml.matches("<action ").count()
}

#[test]
fn changing_treat_as_on_a_start_removes_its_connections() {
    let port = FakePort::with_file("actions_all.xml");
    let axis_key = key(InputType::JoystickAxis, 1);
    let at = BindingAt {
        item: ItemRef::Input(axis_key.clone()),
        root: with_open(&port, |m| m.starts_of(&axis_key)[0].clone()).expect("profile"),
    };
    let binding = ItemBinding::new(at, None);
    let before = boxes_in(&port.xml());
    // What the dialog's question counts: the connections out of the start.
    assert_eq!(binding.action_count(&port), 1);
    let outs = binding.set_behavior(&port, "button").expect("behavior");
    assert!(outs.contains(&Out::Signal("behaviorChanged")));
    assert_eq!(binding.action_count(&port), 0);
    assert_eq!(binding.behavior(&port), "button");
    // 05 S46: the boxes stay (each with its lane).
    assert_eq!(boxes_in(&port.xml()), before);
}

#[test]
fn the_note_writes_the_start_note() {
    let port = FakePort::with_file("actions_all.xml");
    let button1 = key(InputType::JoystickButton, 1);
    let start = with_open(&port, |m| m.starts_of(&button1)[0].clone()).expect("profile");
    let binding = ItemBinding::new(
        BindingAt {
            item: ItemRef::Input(button1.clone()),
            root: start.clone(),
        },
        None,
    );
    assert_eq!(binding.note(&port), "");
    assert!(!port.xml().contains("Fire at will"));
    let outs = binding.set_note(&port, "Fire at will").expect("note");
    assert_eq!(outs, vec![Out::Signal("noteChanged")]);
    assert_eq!(binding.note(&port), "Fire at will");
    let written = with_open(&port, |m| {
        m.input(&button1).expect("input").bindings[0].note.clone()
    })
    .expect("profile");
    assert_eq!(written, "Fire at will");
    assert!(port.xml().contains("Fire at will"));
    // The same text again changes nothing; an empty Note leaves nothing behind.
    assert!(binding
        .set_note(&port, "Fire at will")
        .expect("same")
        .is_empty());
    binding.set_note(&port, "").expect("cleared");
    assert!(!port.xml().contains("Fire at will"));
}

#[test]
fn a_binding_is_found_by_its_start_id() {
    let port = FakePort::with_file("actions_all.xml");
    let button9 = key(InputType::JoystickButton, 9);
    let (first, second) = with_open(&port, |m| {
        let a = m.add_start(&button9, InputType::JoystickButton).expect("a");
        let b = m.add_start(&button9, InputType::JoystickButton).expect("b");
        (a, b)
    })
    .expect("profile");
    let at = |root: &str| BindingAt {
        item: ItemRef::Input(button9.clone()),
        root: root.to_owned(),
    };
    with_open(&port, |m| {
        assert_eq!(at(&first).index(m), Some(0));
        assert_eq!(at(&second).index(m), Some(1));
        assert_eq!(
            at(&second).binding(m).map(|b| b.id.clone()),
            Some(second.clone())
        );
        assert_eq!(at("no-such-start").index(m), None);
        m.move_start(&second, 1).expect("move");
        assert_eq!(at(&second).index(m), Some(0));
        assert_eq!(at(&first).index(m), Some(1));
    });
    let item = InputItem::new(ItemRef::Input(button9), 0);
    assert_eq!(item.roots(&port), [second, first]);
}

#[test]
fn deleting_a_binding_row_removes_the_start_and_the_boxes_only_it_reaches() {
    let port = FakePort::with_file("actions_all.xml");
    let button1 = key(InputType::JoystickButton, 1);
    let (start, reached) = with_open(&port, |m| {
        let binding = &m.input(&button1).expect("input").bindings[0];
        let boxes: Vec<String> = binding.connections.iter().map(|c| c.to.clone()).collect();
        (binding.id.clone(), boxes)
    })
    .expect("profile");
    assert!(reached.len() > 1);
    // Another start of button 9 reaches the first box too: that box stays.
    let button9 = key(InputType::JoystickButton, 9);
    let other = with_open(&port, |m| {
        let other = m
            .add_start(&button9, InputType::JoystickButton)
            .expect("start");
        m.connect(&other, OUT, &reached[0]).expect("connect");
        other
    })
    .expect("profile");
    // A box only this start reaches is named twice (its element and the start's connection).
    let before = port.xml();
    let only: Vec<&String> = reached
        .iter()
        .filter(|b| before.matches(b.as_str()).count() == 2)
        .collect();
    assert!(!only.is_empty());
    let item = InputItem::new(ItemRef::Input(button1.clone()), 7);
    let row = item.delete_row(&port, &start).expect("a row");
    let outs = item.delete(&port, row).expect("delete");
    assert_eq!(outs, vec![Out::Notice(Notice::InputItemChanged(7))]);
    assert!(!item.roots(&port).contains(&start));
    let xml = port.xml();
    assert!(xml.contains(&format!("id=\"{}\"", reached[0])));
    for gone in only {
        assert!(!xml.contains(gone.as_str()), "box {gone} should be gone");
    }
    assert!(InputItem::new(ItemRef::Input(button9), 0)
        .roots(&port)
        .contains(&other));
}

#[test]
fn dropping_a_row_moves_the_start() {
    let port = FakePort::with_file("actions_all.xml");
    let button9 = key(InputType::JoystickButton, 9);
    let starts = with_open(&port, |m| {
        (0..3)
            .map(|_| {
                m.add_start(&button9, InputType::JoystickButton)
                    .expect("start")
            })
            .collect::<Vec<_>>()
    })
    .expect("profile");
    let item = InputItem::new(ItemRef::Input(button9.clone()), 0);
    let mv = item
        .plan_drop(&port, &starts[2], &starts[0], "before")
        .expect("a move");
    assert_eq!((mv.source, mv.fin, mv.destination), (2, 0, 0));
    item.apply_drop(&port, mv).expect("drop");
    assert_eq!(
        with_open(&port, |m| m.starts_of(&button9)).expect("profile"),
        [starts[2].clone(), starts[0].clone(), starts[1].clone()]
    );
    let mv = item
        .plan_drop(&port, &starts[2], &starts[0], "after")
        .expect("a move");
    item.apply_drop(&port, mv).expect("drop");
    assert_eq!(
        item.roots(&port),
        [starts[0].clone(), starts[2].clone(), starts[1].clone()]
    );
}

// ---- the control box dialog keeps its changes until OK (USER 1 a) ------------------------

/// The axis 1 start of the golden profile and the binding at it.
fn axis_start(port: &FakePort) -> (String, BindingAt) {
    let axis_key = key(InputType::JoystickAxis, 1);
    let start = with_open(port, |m| m.starts_of(&axis_key)[0].clone()).expect("profile");
    let at = BindingAt {
        item: ItemRef::Input(axis_key),
        root: start.clone(),
    };
    (start, at)
}

#[test]
fn the_control_box_dialog_holds_its_edits_until_ok() {
    let port = FakePort::with_file("actions_all.xml");
    let (start, at) = axis_start(&port);
    let dialog = ItemBinding::held(at.clone(), None);
    let hold = dialog.hold().expect("a hold").clone();
    let before = port.xml();
    assert!(!hold.has_edits());
    // Treat as, the virtual button and the Note read back from the dialog, and write nothing.
    let outs = dialog.set_behavior(&port, "button").expect("behavior");
    assert_eq!(outs, vec![Out::Signal("behaviorChanged")]);
    assert_eq!(dialog.behavior(&port), "button");
    let vb = VirtualButton::held(at, Some(hold.clone()));
    vb.set_lower_limit(&port, 0.5).expect("lower");
    assert_eq!(vb.lower_limit(&port), 0.5);
    dialog.set_note(&port, "Roll").expect("note");
    assert_eq!(dialog.note(&port), "Roll");
    assert_eq!(port.xml(), before);
    assert!(hold.has_edits());
    // OK: the held edits are written in one Undo step.
    let held = hold.edits();
    with_open(&port, |m| {
        m.record_step(
            StepPlace::FlowEditor,
            StepKind::Settings,
            "Edit Axis 1",
            |m| held.apply(m, &start),
        )
        .expect("OK");
        assert_eq!(m.binding_undo_label().as_deref(), Some("Edit Axis 1"));
    });
    let row = ItemBinding::new(dialog.at().clone(), None);
    assert_eq!(row.action_count(&port), 0);
    assert_eq!(row.behavior(&port), "button");
    assert_eq!(row.note(&port), "Roll");
    with_open(&port, |m| m.binding_undo().expect("undo"));
    assert_eq!(port.xml(), before);
}

#[test]
fn a_dialogs_hold_is_its_own() {
    let port = FakePort::with_file("actions_all.xml");
    let (_, at) = axis_start(&port);
    let first = ItemBinding::held(at.clone(), None);
    let before = port.xml();
    first.set_note(&port, "Never saved").expect("note");
    first.set_behavior(&port, "button").expect("behavior");
    // A page row's model of the same binding sees and writes the profile, not the dialog's hold.
    let row = ItemBinding::new(at.clone(), None);
    assert_eq!(row.note(&port), "");
    assert_eq!(row.behavior(&port), "axis");
    // A dialog made for the same start while the first is still alive starts clean, and what it
    // holds does not reach the first.
    let second = ItemBinding::held(at, None);
    assert_eq!(second.note(&port), "");
    assert_eq!(second.behavior(&port), "axis");
    second.set_note(&port, "Other").expect("note");
    assert_eq!(first.note(&port), "Never saved");
    // Cancel: dropping a dialog's model drops its hold and leaves the profile as it was.
    drop((first, second));
    assert_eq!(port.xml(), before);
    // With no hold the same call writes at once, as a page row's model does.
    row.set_note(&port, "Saved").expect("note");
    assert!(port.xml().contains("Saved"));
}

#[test]
fn the_dialog_counts_only_the_connections_still_to_go() {
    let port = FakePort::with_file("actions_all.xml");
    let (_, at) = axis_start(&port);
    let dialog = ItemBinding::held(at, None);
    let hold = dialog.hold().expect("a hold").clone();
    assert_eq!(dialog.action_count(&port), 1);
    dialog.set_behavior(&port, "button").expect("behavior");
    // The cut is pending: asking again would name a connection OK does not remove.
    assert_eq!(dialog.action_count(&port), 0);
    // Back to where it started: nothing is held (the virtual button and Treat as are the profile's).
    dialog.set_behavior(&port, "axis").expect("behavior");
    assert!(!hold.has_edits());
    assert_eq!(dialog.action_count(&port), 1);
    // A Note equal to the profile's holds nothing.
    dialog.set_note(&port, "x").expect("note");
    assert!(hold.has_edits());
    dialog.set_note(&port, "").expect("note");
    assert!(!hold.has_edits());
}

/// 16 S85: the Treat as question's last line must not say the change can't be undone (OK writes it
/// as one Undo step), and its words name connections.
#[test]
fn the_treat_as_question_does_not_say_it_cannot_be_undone() {
    // The question's words have one owner, treat_as.js, which InputBehavior.qml asks.
    let qml = include_str!("../../../../../qml/InputBehavior.qml");
    assert!(
        qml.contains("TreatAs.question("),
        "the window asks treat_as.js"
    );
    let words = include_str!("../../../../../qml/treat_as.js");
    assert!(!words.contains("undoable: false") && !qml.contains("undoable: false"));
    assert!(words.contains("note: "));
    assert!(words.contains("connection it has now."));
}

/// 04 S49: the control box dialog's `refusal` names why an edit is refused (the profile runs), and
/// is empty otherwise, so its Treat as row can answer a refusal instead of running.
#[test]
fn the_binding_model_names_why_an_edit_is_refused() {
    let port = FakePort::with_file("actions_all.xml");
    let (_, at) = axis_start(&port);
    let dialog = ItemBinding::held(at, None);
    assert_eq!(dialog.refusal(&port), "");
    *port.locked.lock().unwrap() = true;
    assert_eq!(
        dialog.refusal(&port),
        gremlin_core::profile_model::EDIT_REFUSED_TEXT
    );
    assert_eq!(
        dialog.set_behavior(&port, "button").expect("refused"),
        Vec::new()
    );
    *port.locked.lock().unwrap() = false;
    assert_eq!(dialog.refusal(&port), "");
}
