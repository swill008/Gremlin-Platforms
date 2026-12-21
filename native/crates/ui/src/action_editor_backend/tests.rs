// SPDX-License-Identifier: GPL-3.0-only

//! Golden tests of the editors' backend: `testdata/<family>.json`, written by
//! `test/golden_files/make_editor_backend_<family>_expected.py` from Python's
//! `rust_action_editors.Backend`, replayed call by call over the Rust backend, the fake
//! port and [`FakeWorld`] (the same fixed answers the generator patched in:
//! `editor_backend_common.py`). Each family adds its own `#[test]` with [`replay`].

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use serde_json::{json, Value};

use gremlin_actions::action_feedback::{feedback_json, FeedbackFacts};
use gremlin_core::event::InputType;
use gremlin_core::keys::KeyLayout;
use gremlin_core::profile_model::library_ops::ItemRef;
use gremlin_core::profile_model::{CreateEnv, InputKey, ProfileModel};
use gremlin_core::profile_xml::Element;
use gremlin_core::wiring::KeyService;

use super::*;
use crate::profile_qml::fake::{self, FakePort};

/// The binding model's parent's enumeration index in the generators.
const ENUMERATION_INDEX: i64 = 5;

/// A layout that has a key for every scan code (the generators' PC did).
struct AllKeys;

impl KeyLayout for AllKeys {
    fn scan_to_virtual(&self, value: u32) -> u32 {
        if value == 0 {
            0xFF
        } else {
            0x1000 + value
        }
    }
    fn virtual_to_scan(&self, _: u32) -> u32 {
        0
    }
    fn vk_key_scan(&self, _: char) -> i16 {
        -1
    }
    fn to_unicode(&self, _: u32) -> Option<String> {
        None
    }
}

/// What the generators' PC had outside the profile: no file of the profile there, ViGEm
/// and Windows speech present.
struct GoldenFacts {
    keys: KeyService,
}

impl GoldenFacts {
    fn new() -> Self {
        Self {
            keys: KeyService::new(Arc::new(AllKeys)),
        }
    }
}

impl FeedbackFacts for GoldenFacts {
    fn file_readable(&self, _path: &str) -> bool {
        false
    }
    fn xbox_available(&self) -> bool {
        true
    }
    fn speech_available(&self) -> bool {
        true
    }
    fn keys(&self) -> &KeyService {
        &self.keys
    }
}

/// The world the generators patched in (editor_backend_common.py).
pub(crate) struct FakeWorld {
    pub port: Arc<FakePort>,
    pub facts: Value,
    pub trace_on: Mutex<bool>,
}

impl EditorWorld for FakeWorld {
    fn device_name(&self, guid: &str) -> String {
        format!("Device {}", &guid[..8.min(guid.len())])
    }

    fn input_label(&self, kind: InputType, ident: i64, _guid: &str) -> String {
        format!("{} {ident}", kind.name())
    }

    fn action_priorities(&self) -> Value {
        self.facts["priorities"].clone()
    }

    fn actions_for(&self, behavior: InputType) -> Vec<(String, String)> {
        self.facts["actions"][behavior.name()]
            .as_array()
            .map(|l| {
                l.iter()
                    .map(|p| {
                        (
                            p[0].as_str().unwrap_or_default().to_owned(),
                            p[1].as_str().unwrap_or_default().to_owned(),
                        )
                    })
                    .collect()
            })
            .unwrap_or_default()
    }

    fn plugin_file(&self, relative: &str) -> String {
        format!("core_plugins:{relative}")
    }
    fn qml_file(&self, relative: &str) -> String {
        format!("qml:{relative}")
    }

    fn create_env(&self, _behavior: InputType) -> CreateEnv {
        CreateEnv::default()
    }

    fn start_new(&self, _model: &mut ProfileModel, tag: &str, action: &str, _item: &ItemRef) {
        self.port.note(format!("start_new:{tag}:{action}"));
    }

    // The real owner answers (`gremlin_actions::action_feedback`); the golden's recorded
    // `feedback` is Python's answer to compare against, in `the_feedback_is_pythons`.
    fn action_feedback(&self, model: &ProfileModel, action: &Element) -> Vec<Value> {
        feedback_json(model, action, &GoldenFacts::new())
    }

    fn trace(&self, control: &str, text: &str) {
        self.port.note(format!("trace:{control}|{text}"));
    }

    fn trace_on(&self) -> bool {
        *self.trace_on.lock().unwrap()
    }

    fn later(&self, name: &str, arg: i64) {
        self.port.note(format!("later:{name}[{arg}]"));
    }

    fn binding_redrawn(&self, at: &BindingAt) {
        self.port.note(format!("redrawn:{}", at.root));
    }

    fn editor_objects(&self, _at: &BindingAt, nodes: &[usize]) -> Vec<u64> {
        nodes.iter().map(|n| 1000 + *n as u64).collect()
    }

    fn keep_sound(&self, device: &str, source: &std::path::Path) -> Result<String, String> {
        self.port
            .note(format!("keep_sound:{device}|{}", source.display()));
        Ok(source
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default())
    }
}

/// The binding whose root is `root`, with its input.
fn binding_at(model: &ProfileModel, root: &str) -> BindingAt {
    let input = model
        .inputs()
        .find(|i| i.bindings.iter().any(|b| b.root_action == root))
        .expect("the binding's input");
    BindingAt {
        item: ItemRef::Input(InputKey::of(input)),
        root: root.to_owned(),
    }
}

fn props(model: &ProfileModel, id: &str) -> Value {
    let action = model.action(id).expect("the action");
    let mut out = serde_json::Map::new();
    for p in action.elements().filter(|e| e.tag == "property") {
        let name = p.child("name").and_then(Element::text).unwrap_or_default();
        let value = p.child("value").and_then(Element::text).unwrap_or_default();
        out.insert(
            name,
            json!([p.attribute("type").unwrap_or_default(), value]),
        );
    }
    Value::Object(out)
}

/// One recorded call of a golden file over the typed backend: each name Python's backend
/// answered is the typed method that does its job now, its answer in the recorded JSON shape
/// (`claude/plans/action-editor-typed-calls.md`); a name not moved yet is the string-named
/// call.
pub(crate) fn golden_call(
    backend: &RustEditorBackend,
    handle: Handle,
    name: &str,
    args: Vec<Value>,
) -> Result<Value, PyError> {
    match name {
        "actionsDroppedBy" => on(backend, handle, |cx| {
            hat_actions_dropped_by(cx, arg_i64(&args, 0)?).map(Value::from)
        }),
        "setButtonCount" => on(backend, handle, |cx| {
            hat_set_button_count(cx, arg_i64(&args, 0)?).map(Value::from)
        }),
        "buttonNames" => on(backend, handle, |_| {
            let events = args
                .first()
                .and_then(Value::as_array)
                .cloned()
                .unwrap_or_default();
            mouse_button_names(&events).map(|names| json!(names))
        }),
        "keep_sound" => on(backend, handle, |cx| {
            Ok(match play_sound::keep_sound(cx, arg_str(&args, 0)?) {
                Ok(path) => json!({ "path": path }),
                Err(error) => json!({ "error": error }),
            })
        }),
        "base_state" => base(backend.base_state(handle).map(|state| {
            state.map(|s| {
                json!([
                    s.activation,
                    s.label,
                    s.is_root,
                    s.enumeration_index,
                    s.root_error,
                    s.detached
                ])
            })
        })),
        "base_get" => {
            let property = args.first().and_then(Value::as_str).unwrap_or_default();
            match base_prop(property) {
                Some(prop) => base(backend.base_get(handle, prop)),
                None => Err(key_error(property)),
            }
        }
        "shared_with" => base(backend.shared_with(handle).map(|users| {
            users.map(|users| {
                Value::Array(
                    users
                        .into_iter()
                        .map(|(device, control, mode)| json!([device, control, mode]))
                        .collect(),
                )
            })
        })),
        "compatible_inputs" => base(backend.compatible_inputs(handle).map(|facts| {
            facts.map(|(priorities, actions)| {
                let actions: Vec<Value> = actions
                    .into_iter()
                    .map(|(name, tag)| json!([name, tag]))
                    .collect();
                json!([priorities, actions])
            })
        })),
        "set_label" => {
            let value = arg_str(&args, 0)?;
            base(backend.set_label(handle, value).map(|_| None))
        }
        "set_activation" => {
            let name = arg_str(&args, 0)?;
            base(backend.set_activation(handle, name).map(|_| None))
        }
        "library_create" => {
            let name = arg_str(&args, 0)?;
            base(backend.library_create(handle, name).map(|made| {
                made.map(|made| {
                    let mut out = serde_json::Map::new();
                    out.insert("behavior".into(), json!(made.behavior));
                    if let Some(created) = made.created {
                        out.insert("id".into(), json!(created.id));
                        out.insert("start_new".into(), json!(created.start_new));
                    }
                    Value::Object(out)
                })
            }))
        }
        "simple_state" => {
            let wanted: Vec<String> = args
                .first()
                .and_then(Value::as_array)
                .map(|l| {
                    l.iter()
                        .filter_map(|v| v.as_str().map(str::to_owned))
                        .collect()
                })
                .unwrap_or_default();
            base(backend.simple_state(handle, &wanted).map(|state| {
                state.map(|s| {
                    json!({
                        "fields": s.fields,
                        "first_mode": s.first_mode,
                        "enumeration_index": s.enumeration_index,
                    })
                })
            }))
        }
        "simple_write" => {
            let values = args
                .first()
                .and_then(Value::as_object)
                .cloned()
                .unwrap_or_default();
            base(backend.simple_write(handle, &values).map(|_| None))
        }
        "can_move" => {
            let container = args.get(2).and_then(Value::as_str);
            let (source, target) = (arg_i64(&args, 0)?, arg_i64(&args, 1)?);
            base(
                backend
                    .can_move(handle, source, target, container)
                    .map(|v| v.map(Value::from)),
            )
        }
        "get_actions" => {
            let selector = arg_str(&args, 0)?;
            base(
                backend
                    .get_actions(handle, selector)
                    .map(|v| v.map(|addresses| json!(addresses))),
            )
        }
        "actions_changed" => {
            backend.actions_changed(handle);
            Ok(json!(true))
        }
        "note_edit" => backend.note_edit(handle).map(|()| Value::Null),
        "trace" => {
            backend.trace(handle, arg_str(&args, 0)?, arg_str(&args, 1)?);
            Ok(Value::Null)
        }
        "trace_on" => Ok(json!(backend.trace_on(handle))),
        "item_changed" => {
            backend.item_changed(handle, arg_i64(&args, 0)?);
            Ok(json!(true))
        }
        "program" => backend
            .program_notice(handle, arg_str(&args, 0)?)
            .map(|()| json!(true)),
        "later" => {
            backend.later(handle, arg_str(&args, 0)?, arg_i64(&args, 1)?);
            Ok(Value::Null)
        }
        "xboxTarget" => on(backend, handle, |cx| {
            Ok(json!(cx.backend.xbox()?.target(cx)?))
        }),
        "xboxTargetKind" => on(backend, handle, |cx| {
            Ok(json!(cx.backend.xbox()?.target_kind(cx)?))
        }),
        "targetChoices" => on(backend, handle, |cx| {
            let items = cx.backend.xbox()?.target_choices(cx)?;
            Ok(Value::Array(
                items
                    .into_iter()
                    .map(|(value, label)| json!({"value": value, "label": label}))
                    .collect(),
            ))
        }),
        "setXboxTarget" => on(backend, handle, |cx| {
            let text = args.first().and_then(Value::as_str).unwrap_or_default();
            Ok(match cx.backend.xbox()?.set_target(cx, text)? {
                Some(row) => json!({ "item": row }),
                None => Value::Null,
            })
        }),
        "padChoices" => on(backend, handle, |cx| {
            let items = cx.backend.xbox()?.pad_choices(cx)?;
            Ok(Value::Array(
                items
                    .into_iter()
                    .map(|(value, label)| json!({"value": value, "label": label}))
                    .collect(),
            ))
        }),
        "cantSendText" => on(backend, handle, |cx| {
            Ok(json!(cx.backend.xbox()?.cant_send_text(cx)?))
        }),
        "padLabel" => on(backend, handle, |cx| {
            Ok(json!(cx.backend.xbox()?.pad_label(cx)?))
        }),
        _ => {
            for golden in FAMILY_GOLDEN {
                if let Some(answer) = golden(backend, handle, name, &args) {
                    return answer;
                }
            }
            rule_line(backend, handle, name, &args)
        }
    }
}

/// A recorded line of a rule (`Effect::Backend`) the families' own `golden` didn't take: the
/// switch lines of the axis pairs, else the base rules' lines; any other name was Python's
/// `KeyError`.
fn rule_line(
    backend: &RustEditorBackend,
    handle: Handle,
    name: &str,
    args: &[Value],
) -> Result<Value, PyError> {
    let arg = args.first().and_then(Value::as_str).unwrap_or_default();
    let tag = backend.record(handle).map(|r| r.tag).unwrap_or_default();
    let axis_pair = tag == "merge-axis" || tag == "dual-axis-deadzone";
    match name {
        "binding.rootActionChanged" => {
            backend.root_action_changed(handle);
            Ok(json!(true))
        }
        "library.used_elsewhere"
        | "library.get_action"
        | "library.adopt"
        | "binding.append_action"
        | "binding.remove_action"
            if axis_pair =>
        {
            on(backend, handle, |cx| {
                cx.backend
                    .axis_pair()?
                    .of(cx)?
                    .rule_line(cx, name, arg)
                    .map(|()| Value::Null)
            })
        }
        "library.create" | "binding.can_move_action" => Ok(Value::Null),
        "action.start_new" => base(backend.start_new_action(handle).map(|_| None)),
        "data.insert_action" => {
            let selector = arg.split_once(',').map_or("", |(_, s)| s);
            base(backend.insert_pending(handle, selector).map(|_| None))
        }
        "binding.sync_data" => base(backend.sync_binding(handle).map(|_| None)),
        "library.release" => base(backend.release_dropped(handle).map(|_| None)),
        "binding.move_action" => {
            let mut parts = arg.splitn(3, ',');
            let source: i64 = parts.next().unwrap_or_default().parse().unwrap_or(-1);
            let target: i64 = parts.next().unwrap_or_default().parse().unwrap_or(-1);
            let container = parts.next().filter(|c| *c != "None");
            base(
                backend
                    .move_action(handle, source, target, container)
                    .map(|_| None),
            )
        }
        "binding.remove_action" => match arg.parse::<i64>() {
            Ok(index) => base(backend.remove_action(handle, index).map(|_| None)),
            Err(_) => Err(py_error("ValueError", "invalid literal for int()")),
        },
        other => Err(key_error(other)),
    }
}

/// A family's golden steps (each family module's `golden`).
type FamilyGolden =
    fn(&RustEditorBackend, Handle, &str, &[Value]) -> Option<Result<Value, PyError>>;

/// The families whose recorded names are typed calls in their own module.
const FAMILY_GOLDEN: [FamilyGolden; 9] = [
    macro_tag::golden,
    map_to_logical_device::golden,
    map_to_keyboard::golden,
    send_osc::golden,
    reference::golden,
    axis_pair::golden,
    merge_axis::golden,
    response_curve::golden,
    detached::golden,
];

/// A base call's answer as a golden step: an editor whose binding is gone answers null.
fn base(answer: Result<Option<Value>, PyError>) -> Result<Value, PyError> {
    answer.map(|v| v.unwrap_or(Value::Null))
}

/// The base property of a recorded `base_get` (QML's name).
fn base_prop(name: &str) -> Option<base_calls::BaseProp> {
    use base_calls::BaseProp as P;
    [
        P::InputType,
        P::Name,
        P::QmlPath,
        P::Icon,
        P::Note,
        P::UserFeedback,
        P::IsValid,
        P::Id,
        P::SequenceIndex,
        P::RootActionId,
        P::LastInContainer,
        P::ActionBehavior,
    ]
    .into_iter()
    .find(|p| p.qml_name() == name)
}

/// A typed call of the editor `handle` as a golden step: an editor whose binding is gone
/// answers null, as the string-named call did.
fn on(
    backend: &RustEditorBackend,
    handle: Handle,
    f: impl FnOnce(&CallCx<'_>) -> Result<Value, PyError>,
) -> Result<Value, PyError> {
    backend
        .on_editor(handle, f)
        .map(|answer| answer.unwrap_or(Value::Null))
}

/// Replays a family's golden file; the number of calls compared.
pub(crate) fn replay(golden: &str, setup: impl Fn(&RustEditorBackend)) -> usize {
    replay_with(golden, setup, |_, _| {})
}

/// [`replay`] with a hook run before each call (a family's `pre` entries: what its
/// generator did to the world or the editor's record before the call). A step with `edits`
/// also compares how many edits the call noted.
pub(crate) fn replay_with(
    golden: &str,
    setup: impl Fn(&RustEditorBackend),
    before: impl Fn(Handle, &Value),
) -> usize {
    let expected: Value = serde_json::from_str(golden).unwrap();
    let mut model = fake::load("actions_all.xml");
    model.set_rules(Some(Arc::new(gremlin_actions::validity::rules())));
    // The next id Python drew: the first library_create's.
    let first = expected["bindings"]
        .as_array()
        .unwrap()
        .iter()
        .flat_map(|b| b["steps"].as_array().unwrap().iter())
        .find(|s| s["name"] == "library_create")
        .and_then(|s| s["answer"]["id"].as_str())
        .and_then(|id| id.rsplit('-').next())
        .and_then(|n| n.parse::<u64>().ok())
        .unwrap_or(1);
    let mut n = first;
    model.set_id_source(move || {
        let id = format!("00000000-0000-4000-8000-{n:012}");
        n += 1;
        id
    });
    let port = Arc::new(FakePort::new(Some(model)));
    let world = Arc::new(FakeWorld {
        port: Arc::clone(&port),
        facts: expected["world"].clone(),
        trace_on: Mutex::new(false),
    });
    let backend = RustEditorBackend::new(port.clone(), world.clone());
    setup(&backend);
    let mut handles: HashMap<String, Handle> = HashMap::new();
    let mut calls = 0;
    for binding in expected["bindings"].as_array().unwrap() {
        let root = binding["root"].as_str().unwrap();
        let at = with_open(&*port, |m| binding_at(m, root)).unwrap();
        for (i, step) in binding["steps"].as_array().unwrap().iter().enumerate() {
            let who = step["who"].as_str().unwrap().to_owned();
            let name = step["name"].as_str().unwrap();
            let what = format!("{who} step {i} {name} {}", step["args"]);
            let node: usize = who.rsplit('#').next().unwrap().parse().unwrap();
            let handle = *handles.entry(who.clone()).or_insert_with(|| {
                backend
                    .open_editor(&at, node, ENUMERATION_INDEX)
                    .unwrap_or_else(|| panic!("{what}: no node"))
            });
            if name == "trace_on" {
                *world.trace_on.lock().unwrap() = step["answer"] == Value::Bool(true);
            }
            let args = step["args"].as_array().unwrap().clone();
            before(handle, step);
            let edits_before = with_open(&*port, |m| m.edit_count()).unwrap();
            let got = golden_call(&backend, handle, name, args);
            if let Some(want) = step.get("edits").and_then(Value::as_u64) {
                let now = with_open(&*port, |m| m.edit_count()).unwrap();
                assert_eq!(now - edits_before, want, "{what}: edits");
            }
            match (&got, step.get("answer"), step.get("error")) {
                (Ok(v), Some(want), None) => assert_eq!(v, want, "{what}"),
                (Err(e), None, Some(want)) => assert_eq!(&e.to_string(), want, "{what}"),
                _ => panic!("{what}: got {got:?}, Python {step}"),
            }
            // The program's notices and the world's lines, in order; a redraw is ours.
            let log: Vec<String> = port
                .take()
                .into_iter()
                .filter(|l| !l.starts_with("redrawn:"))
                .collect();
            assert_eq!(json!(log), step["log"], "{what}: log");
            if let Some(want) = step.get("tree") {
                let tree: Vec<String> = backend
                    .tree(&at)
                    .tree()
                    .nodes()
                    .iter()
                    .map(|n| n.action.clone())
                    .collect();
                assert_eq!(json!(tree), *want, "{what}: tree");
            }
            if let Some(want) = step.get("props").and_then(Value::as_object) {
                for (id, want) in want {
                    let got = with_open(&*port, |m| props(m, id)).unwrap();
                    assert_eq!(&got, want, "{what}: props of {id}");
                }
            }
            if matches!(
                name,
                "binding.sync_data" | "binding.move_action" | "binding.remove_action"
            ) {
                // Python made every editor of the binding again.
                handles.retain(|k, _| !k.starts_with(&format!("{root}#")));
            }
            calls += 1;
        }
    }
    calls
}

#[test]
fn the_shared_calls_and_the_table_driven_editors_answer_as_python() {
    let calls = replay(include_str!("testdata/simple.json"), |_| {});
    assert!(calls > 300, "only {calls} calls compared");
}

#[test]
fn the_icons_are_the_action_types_own() {
    let expected: Value = serde_json::from_str(include_str!("testdata/simple.json")).unwrap();
    for (tag, want) in expected["world"]["icons"].as_object().unwrap() {
        assert_eq!(icon(tag), want.as_str().unwrap(), "{tag}");
    }
}

/// The detached Response Curve editor (the Sensitivity window's private data): every call
/// of `testdata/detached.json` answers as today's Python did, and the data after it is the
/// same (deadzone, curve points or knots, a Bezier curve's lookup).
#[test]
fn a_detached_response_curve_editor_answers_as_python() {
    use crate::action_editors::curve_json::{rc_curve_of, rc_deadzone_of};
    let expected: Value = serde_json::from_str(include_str!("testdata/detached.json")).unwrap();
    let port = Arc::new(FakePort::new(None));
    let world = Arc::new(FakeWorld {
        port: Arc::clone(&port),
        facts: expected["world"].clone(),
        trace_on: Mutex::new(false),
    });
    let backend = RustEditorBackend::new(port.clone(), world.clone());
    let mut calls = 0;
    for scenario in expected["scenarios"].as_array().unwrap() {
        let initial = &scenario["initial"];
        let curve = rc_curve_of(initial).expect("the initial curve");
        let handle = backend.open_detached(
            scenario["id"].as_str().unwrap().to_owned(),
            curve,
            rc_deadzone_of(&initial["deadzone"]),
        );
        for (i, step) in scenario["steps"].as_array().unwrap().iter().enumerate() {
            let name = step["name"].as_str().unwrap();
            let what = format!("{} step {i} {name} {}", scenario["name"], step["args"]);
            if name == "trace_on" {
                *world.trace_on.lock().unwrap() = step["answer"] == Value::Bool(true);
            }
            let got = golden_call(
                &backend,
                handle,
                name,
                step["args"].as_array().unwrap().clone(),
            );
            match (&got, step.get("answer"), step.get("error")) {
                (Ok(v), Some(want), None) => assert_eq!(v, want, "{what}"),
                (Err(e), None, Some(want)) => assert_eq!(&e.to_string(), want, "{what}"),
                _ => panic!("{what}: got {got:?}, Python {step}"),
            }
            assert_eq!(json!(port.take()), step["log"], "{what}: log");
            // The data the call left, as the window's backend reads it back.
            let (curve, zone) = backend.detached_data(handle).unwrap();
            let want = &step["data"];
            assert_eq!(json!(zone), want["deadzone"], "{what}: deadzone");
            let mut state = crate::action_editors::curve_json::rc_curve_json(&curve);
            state.as_object_mut().unwrap().remove("fits");
            if let (Some(lookup), Some(want)) = (curve.lookup(), want.get("lookup")) {
                let got: Vec<Value> = lookup
                    .iter()
                    .map(|s| Value::Array(s.iter().map(|p| json!([p.0, p.1])).collect()))
                    .collect();
                assert_eq!(&Value::Array(got), want, "{what}: lookup");
            }
            for key in ["kind", "symmetric", "points", "knots"] {
                assert_eq!(state.get(key), want.get(key), "{what}: {key}");
            }
            calls += 1;
        }
        backend.close_editor(handle);
        assert!(backend.detached_data(handle).is_none());
    }
    assert!(calls > 80, "only {calls} calls compared");
}

/// LOG-ERRS finding 1 (J3-SMOKE2): opening Button 1's pane (Map to Xbox in its tree) logged
/// `xboxTarget raised: ... 'No action with sequence index None exists'` and `xboxDeviceId
/// raised: KeyError`. The pane's draft was thrown away (the selection changed) while the
/// editor object still lived, and the QML read it once more (`Qt.callLater`). Python's
/// model held its own data object, so that read worked and logged nothing: the same read
/// here answers nothing, with no error.
#[test]
fn an_editor_whose_panes_draft_is_gone_is_read_without_an_error() {
    struct Pads;
    impl map_to_xbox::XboxWorld for Pads {
        fn pads_on(&self) -> Vec<i64> {
            vec![1]
        }
        fn pad_label(&self, pad: i64) -> String {
            format!("Xbox 360 {pad}")
        }
        fn cant_send_text(&self, _pad: i64) -> String {
            String::new()
        }
    }
    let mut model = fake::load("actions_all.xml");
    model.set_rules(Some(Arc::new(gremlin_actions::validity::rules())));
    let keys: Vec<InputKey> = model.inputs().map(InputKey::of).collect();
    let port = Arc::new(FakePort::new(Some(model)));
    let world = Arc::new(FakeWorld {
        port: Arc::clone(&port),
        facts: json!({}),
        trace_on: Mutex::new(false),
    });
    let backend = RustEditorBackend::new(port.clone(), world);
    map_to_xbox::register(&backend, Arc::new(Pads));
    let mut found = None;
    for key in &keys {
        let Some(draft) =
            with_open(&*port, |m| m.open_draft(Some(key), None, None, false).ok()).flatten()
        else {
            continue;
        };
        let root = with_open(&*port, |m| m.draft(draft).map(|d| d.roots()))
            .flatten()
            .and_then(|r| r.into_iter().next());
        if let Some(root) = root {
            let at = BindingAt {
                item: ItemRef::Draft(draft),
                root,
            };
            let nodes = backend.tree(&at).tree().nodes().to_vec();
            let xbox = nodes.iter().position(|n| {
                with_open(&*port, |m| {
                    m.action(&n.action)
                        .and_then(|a| a.attribute("type").map(str::to_owned))
                })
                .flatten()
                .as_deref()
                    == Some("map-to-xbox")
            });
            if let Some(node) = xbox {
                found = Some((draft, at, node));
                break;
            }
        }
        with_open(&*port, |m| m.discard(Some(draft)));
    }
    let (draft, at, node) = found.expect("a binding with a Map to Xbox");
    let handle = backend
        .open_editor(&at, node, ENUMERATION_INDEX)
        .expect("the editor");
    let xbox = backend.xbox().unwrap();
    assert!(backend
        .on_editor(handle, |cx| xbox.target(cx))
        .unwrap()
        .is_some());
    assert!(backend
        .on_editor(handle, |cx| xbox.target_kind(cx))
        .unwrap()
        .is_some());
    with_open(&*port, |m| m.discard(Some(draft)));
    assert_eq!(
        backend.on_editor(handle, |cx| xbox.target(cx)).unwrap(),
        None
    );
    assert_eq!(
        backend
            .on_editor(handle, |cx| xbox.pad_choices(cx))
            .unwrap(),
        None
    );
    assert_eq!(
        backend.base_get(handle, base_calls::BaseProp::Id).unwrap(),
        None
    );
}

/// FC-ACTIONS F5 (full check 2026-12-14; the user's log on the OSC page, Button 1 -
/// /gear_toggle): every OK in the action pane logged `ERROR inputItemChanged raised:
/// KeyError: '<n>'`. The key is the editor's handle, not an input or a page row: the slot's
/// tree change (`binding.sync_data` here) redraws the binding, which closes the calling
/// editor's record and makes the editors again (`action_tree_editors::remake`), and the
/// slot's last replayed effect, `Later("inputItemChanged", index)`, then reached a backend
/// that looked the closed record up first. The notice reads no record, so it still goes out
/// (the input's row redraws) and the call answers without an error (the host logs an Err as
/// the ERROR line). Fails on the old code with `KeyError: '<handle>'`.
#[test]
fn a_later_notice_from_an_editor_its_own_redraw_closed_goes_out_without_an_error() {
    let mut model = fake::load("actions_all.xml");
    model.set_rules(Some(Arc::new(gremlin_actions::validity::rules())));
    let root = model
        .inputs()
        .find_map(|i| i.bindings.first().map(|b| b.root_action.clone()))
        .expect("a binding");
    let port = Arc::new(FakePort::new(Some(model)));
    let world = Arc::new(FakeWorld {
        port: Arc::clone(&port),
        facts: json!({}),
        trace_on: Mutex::new(false),
    });
    let backend = RustEditorBackend::new(port.clone(), world);
    let at = with_open(&*port, |m| binding_at(m, &root)).unwrap();
    let handle = backend
        .open_editor(&at, 0, ENUMERATION_INDEX)
        .expect("the root's editor");
    backend.sync_binding(handle).expect("sync_data");
    // What the app's redraw does to the editors of that binding.
    backend.close_editor(handle);
    port.take();
    backend.later(handle, "inputItemChanged", ENUMERATION_INDEX);
    assert_eq!(
        port.take(),
        vec![format!("later:inputItemChanged[{ENUMERATION_INDEX}]")]
    );
    // A call that reads the record still finds none.
    assert!(backend.base_state(handle).is_err());
}

/// GC-ACTIONS-3-2 (53, second part): pressing "+" in Merge Axis (and picking another
/// instance) logged `ERROR newMergeAxis raised: KeyError: '<handle>'`. The switch's
/// `binding.remove_action` redraws the binding, which closes the calling editor's record and
/// sends `rootActionChanged` itself; the switch's last line, `binding.rootActionChanged`, then
/// reached a backend that looked the closed record up first. Fails on the old code with
/// `KeyError: '<handle>'`.
#[test]
fn the_switch_s_last_line_after_its_own_redraw_answers_without_an_error() {
    let mut model = fake::load("actions_all.xml");
    model.set_rules(Some(Arc::new(gremlin_actions::validity::rules())));
    let root = model
        .inputs()
        .find_map(|i| i.bindings.first().map(|b| b.root_action.clone()))
        .expect("a binding");
    let port = Arc::new(FakePort::new(Some(model)));
    let world = Arc::new(FakeWorld {
        port: Arc::clone(&port),
        facts: json!({}),
        trace_on: Mutex::new(false),
    });
    let backend = RustEditorBackend::new(port.clone(), world);
    let at = with_open(&*port, |m| binding_at(m, &root)).unwrap();
    let handle = backend
        .open_editor(&at, 0, ENUMERATION_INDEX)
        .expect("the root's editor");
    backend.close_editor(handle);
    // The switch's last line answers without an error and sends nothing.
    port.take();
    backend.root_action_changed(handle);
    assert!(port.take().is_empty());
    // Any other call that reads the record still finds none.
    assert!(backend.base_state(handle).is_err());
}
