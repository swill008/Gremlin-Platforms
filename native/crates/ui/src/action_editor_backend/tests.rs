// SPDX-License-Identifier: GPL-3.0-only

//! Golden tests of the editors' backend: the saved answers in `testdata/<family>.json`,
//! replayed call by call over the backend, the fake port and [`FakeWorld`] (fixed answers
//! for everything outside the profile). Each family adds its own `#[test]` with [`replay`].

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use serde_json::{json, Value};

use gremlin_actions::action_feedback::{feedback_json, FeedbackFacts};
use gremlin_core::event::InputType;
use gremlin_core::keys::KeyLayout;
use gremlin_core::profile_model::{CreateEnv, ProfileModel};
use gremlin_core::profile_xml::Element;
use gremlin_core::wiring::KeyService;

use super::*;
use crate::profile_qml::fake::{self, FakePort};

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

/// The world the generators patched in.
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

    fn plugin_file(&self, relative: &str) -> String {
        format!("core_plugins:{relative}")
    }
    fn qml_file(&self, relative: &str) -> String {
        format!("qml:{relative}")
    }

    fn create_env(&self, _behavior: InputType) -> CreateEnv {
        CreateEnv::default()
    }

    fn start_new(&self, _model: &mut ProfileModel, tag: &str, action: &str) {
        self.port.note(format!("start_new:{tag}:{action}"));
    }

    // The real owner answers (`gremlin_actions::action_feedback`); the golden's recorded
    // `feedback` is the old program's answer to compare against, in `the_feedback_is_pythons`.
    fn action_feedback(&self, model: &ProfileModel, action: &Element) -> Vec<Value> {
        feedback_json(model, action, &GoldenFacts::new())
    }

    fn trace(&self, control: &str, text: &str) {
        self.port.note(format!("trace:{control}|{text}"));
    }

    fn trace_on(&self) -> bool {
        *self.trace_on.lock().unwrap()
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

/// The properties of the box `id` as the editor sees them: its draft's settings when an editor
/// has one open, else the box itself.
fn props(model: &ProfileModel, drafts: &HashMap<String, DraftId>, id: &str) -> Value {
    let action = drafts
        .get(id)
        .and_then(|draft| model.draft_settings(*draft))
        .or_else(|| model.action(id))
        .expect("the box");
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

/// One recorded call of a golden file over the typed backend: each name the old program's backend
/// answered is the typed method that does its job now, its answer in the recorded JSON shape
/// (`claude/plans/action-editor-typed-calls.md`); a name not moved yet is the string-named
/// call.
pub(crate) fn golden_call(
    backend: &RustEditorBackend,
    handle: Handle,
    name: &str,
    args: Vec<Value>,
) -> Result<Value, EditorError> {
    match name {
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
        "base_state" => base(
            backend
                .base_state(handle)
                .map(|state| state.map(|s| json!([s.activation, s.label, s.detached]))),
        ),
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
        "set_label" => {
            let value = arg_str(&args, 0)?;
            base(backend.set_label(handle, value).map(|_| None))
        }
        "set_activation" => {
            let name = arg_str(&args, 0)?;
            base(backend.set_activation(handle, name).map(|_| None))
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
        "actions_changed" => {
            backend.actions_changed(handle);
            Ok(json!(true))
        }
        "trace" => {
            backend.trace(handle, arg_str(&args, 0)?, arg_str(&args, 1)?);
            Ok(Value::Null)
        }
        "trace_on" => Ok(json!(backend.trace_on(handle))),
        "program" => backend
            .program_notice(handle, arg_str(&args, 0)?)
            .map(|()| json!(true)),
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
            Ok(json!(cx.backend.xbox()?.set_target(cx, text)?))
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
            Err(key_error(name))
        }
    }
}

/// A family's golden steps (each family module's `golden`).
type FamilyGolden =
    fn(&RustEditorBackend, Handle, &str, &[Value]) -> Option<Result<Value, EditorError>>;

/// The families whose recorded names are typed calls in their own module.
const FAMILY_GOLDEN: [FamilyGolden; 8] = [
    macro_tag::golden,
    map_to_logical_device::golden,
    map_to_keyboard::golden,
    send_osc::golden,
    axis_pair::golden,
    merge_axis::golden,
    response_curve::golden,
    detached::golden,
];

/// A base call's answer as a golden step: an editor whose binding is gone answers null.
fn base(answer: Result<Option<Value>, EditorError>) -> Result<Value, EditorError> {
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
    f: impl FnOnce(&CallCx<'_>) -> Result<Value, EditorError>,
) -> Result<Value, EditorError> {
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
/// also compares how many edits the call noted. Every step names the box it is for (`box`): the
/// editor is opened over a draft of that box, and what a step wrote is read back from the draft
/// (16 S127: nothing reaches the box until OK). The recording is the old program's, trimmed of
/// what the spec removed (the one-time script under `claude/audits/`).
pub(crate) fn replay_with(
    golden: &str,
    setup: impl Fn(&RustEditorBackend),
    before: impl Fn(Handle, &Value),
) -> usize {
    crate::binding_pages::testkit::ensure_registry();
    let expected: Value = serde_json::from_str(golden).unwrap();
    let mut model = fake::load("actions_all.xml");
    model.set_rules(Some(Arc::new(gremlin_actions::validity::rules())));
    let port = Arc::new(FakePort::new(Some(model)));
    let world = Arc::new(FakeWorld {
        port: Arc::clone(&port),
        facts: expected["world"].clone(),
        trace_on: Mutex::new(false),
    });
    let backend = RustEditorBackend::new(port.clone(), world.clone());
    setup(&backend);
    let mut handles: HashMap<String, Handle> = HashMap::new();
    let mut drafts: HashMap<String, DraftId> = HashMap::new();
    let mut calls = 0;
    for binding in expected["bindings"].as_array().unwrap() {
        for (i, step) in binding["steps"].as_array().unwrap().iter().enumerate() {
            let who = step["who"].as_str().unwrap().to_owned();
            let name = step["name"].as_str().unwrap();
            let what = format!("{who} step {i} {name} {}", step["args"]);
            let box_id = step["box"].as_str().unwrap().to_owned();
            let handle = *handles.entry(box_id.clone()).or_insert_with(|| {
                let draft = with_open(&*port, |m| m.open_box_draft(&box_id))
                    .unwrap()
                    .unwrap_or_else(|e| panic!("{what}: no box: {e:?}"));
                drafts.insert(box_id.clone(), draft);
                backend
                    .open_box_editor(draft)
                    .unwrap_or_else(|| panic!("{what}: no editor"))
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
            // The program's notices and the world's lines, in order.
            let log: Vec<String> = port.take();
            assert_eq!(json!(log), step["log"], "{what}: log");
            if let Some(want) = step.get("props").and_then(Value::as_object) {
                for (id, want) in want {
                    let got = with_open(&*port, |m| props(m, &drafts, id)).unwrap();
                    assert_eq!(&got, want, "{what}: props of {id}");
                }
            }
            calls += 1;
        }
    }
    calls
}

#[test]
fn the_shared_calls_and_the_table_driven_editors_answer_as_saved() {
    let calls = replay(include_str!("testdata/simple.json"), |_| {});
    assert!(calls > 300, "only {calls} calls compared");
}

/// The detached Response Curve editor (the Sensitivity window's private data): every call
/// of `testdata/detached.json` answers as the old program did, and the data after it is the
/// same (deadzone, curve points or knots, a Bezier curve's lookup).
#[test]
fn a_detached_response_curve_editor_answers_as_saved() {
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

// ---- the editor record per box draft (16 S127, S128) -------------------------------------------

const BOXES: &str = "
    <action id=\"b0000000-0000-4000-8000-000000000001\" type=\"tempo\">\
      <property type=\"float\"><name>threshold</name><value>0.5</value></property>\
      <property type=\"string\"><name>activate-on</name><value>release</value></property>\
      <property type=\"string\"><name>action-label</name><value></value></property>\
      <property type=\"activation-mode\"><name>activation-mode</name><value>both</value></property>\
    </action>\
    <action id=\"b0000000-0000-4000-8000-000000000002\" type=\"wait\">\
      <property type=\"int\"><name>wait-ms</name><value>200</value></property>\
      <property type=\"string\"><name>repeat-mode</name><value>hold</value></property>\
      <property type=\"int\"><name>repeat-count</name><value>2</value></property>\
      <property type=\"string\"><name>action-label</name><value></value></property>\
    </action>\
    <action id=\"b0000000-0000-4000-8000-000000000003\" type=\"chain\">\
      <property type=\"float\"><name>timeout</name><value>1.0</value></property>\
      <property type=\"int\"><name>steps</name><value>3</value></property>\
      <property type=\"string\"><name>action-label</name><value></value></property>\
      <connect id=\"d0000000-0000-4000-8000-000000000003\" point=\"3\" to=\"b0000000-0000-4000-8000-000000000005\"/>\
    </action>\
    <action id=\"b0000000-0000-4000-8000-000000000004\" type=\"hat-buttons\">\
      <property type=\"int\"><name>button-count</name><value>8</value></property>\
      <property type=\"string\"><name>action-label</name><value></value></property>\
      <connect id=\"d0000000-0000-4000-8000-000000000004\" point=\"North-East\" to=\"b0000000-0000-4000-8000-000000000005\"/>\
    </action>\
    <action id=\"b0000000-0000-4000-8000-000000000005\" type=\"description\">\
      <property type=\"string\"><name>description</name><value>end</value></property>\
      <property type=\"string\"><name>action-label</name><value></value></property>\
    </action>";

const TEMPO: &str = "b0000000-0000-4000-8000-000000000001";
const WAIT: &str = "b0000000-0000-4000-8000-000000000002";
const CHAIN: &str = "b0000000-0000-4000-8000-000000000003";
const HAT: &str = "b0000000-0000-4000-8000-000000000004";

/// A version 17 profile: Button 1's start reaches the Tempo, the Wait and the Chain, and the Hat
/// as Buttons (a hat input's start reaches it) holds one connection on North-East.
fn boxes_text() -> String {
    let start = |id: &str, to: &str, n: u32| {
        format!(
            "<binding id=\"{id}\"><behavior>button</behavior>\
             <connect id=\"e0000000-0000-4000-8000-00000000000{n}\" to=\"{to}\"/></binding>"
        )
    };
    format!(
        "<profile version=\"17\"><inputs>\
         <input><device-id>11111111-1111-4111-8111-111111111111</device-id><input-type>button</input-type>\
         <mode>Default</mode><input-id>1</input-id>{}{}{}</input>\
         <input><device-id>11111111-1111-4111-8111-111111111111</device-id><input-type>hat</input-type>\
         <mode>Default</mode><input-id>1</input-id>\
         <binding id=\"a0000000-0000-4000-8000-000000000009\"><behavior>hat</behavior>\
         <connect id=\"e0000000-0000-4000-8000-000000000009\" to=\"{HAT}\"/></binding></input>\
         </inputs><settings><startup-mode>Default</startup-mode>\
         <macro-default-delay>0.05</macro-default-delay><macro-delay-source>options</macro-delay-source>\
         </settings><library>{BOXES}</library><modes><mode>Default</mode></modes></profile>",
        start("a0000000-0000-4000-8000-000000000001", TEMPO, 1),
        start("a0000000-0000-4000-8000-000000000002", WAIT, 2),
        start("a0000000-0000-4000-8000-000000000003", CHAIN, 3),
    )
}

/// A backend over `boxes_text`.
fn boxes() -> (Arc<FakePort>, RustEditorBackend) {
    boxes_from(&boxes_text())
}

/// A backend over this profile text.
fn boxes_from(text: &str) -> (Arc<FakePort>, RustEditorBackend) {
    crate::binding_pages::testkit::ensure_registry();
    let model = ProfileModel::load(
        text,
        None,
        &gremlin_core::profile_model::LoadContext {
            rules: Some(Arc::new(gremlin_actions::validity::rules())),
            ..Default::default()
        },
    )
    .unwrap();
    let port = Arc::new(FakePort::new(Some(model)));
    let world = Arc::new(FakeWorld {
        port: Arc::clone(&port),
        facts: json!({"priorities": [["Macro", true], ["Map to vJoy", false]]}),
        trace_on: Mutex::new(false),
    });
    let backend = RustEditorBackend::new(port.clone(), world);
    (port, backend)
}

/// The editor over a new draft of the box.
fn editor(port: &FakePort, backend: &RustEditorBackend, id: &str) -> (DraftId, Handle) {
    let draft = with_open(port, |m| m.open_box_draft(id).unwrap()).unwrap();
    (draft, backend.open_box_editor(draft).expect("an editor"))
}

/// 16 S128: the editor opens by its draft and its record names the draft, the box and its kind;
/// its form is the registry's. Fails today: there is no `open_box_editor`, and `qml_file` has no
/// Wait.
#[test]
fn a_box_editor_opens_by_its_draft_and_gets_its_form_from_the_registry() {
    let (port, backend) = boxes();
    let (tempo_draft, tempo) = editor(&port, &backend, TEMPO);
    let (_, wait) = editor(&port, &backend, WAIT);
    let record = backend.record(tempo).unwrap();
    assert_eq!(record.tag, "tempo");
    assert_eq!(record.action, TEMPO);
    assert_eq!(record.draft(), Some(tempo_draft));
    let path = |h| {
        backend
            .base_get(h, base_calls::BaseProp::QmlPath)
            .unwrap()
            .unwrap()
    };
    assert_eq!(
        path(tempo),
        json!("file:///core_plugins:tempo/TempoAction.qml")
    );
    assert_eq!(
        path(wait),
        json!("file:///core_plugins:wait/WaitAction.qml")
    );
    assert_eq!(
        backend.base_get(wait, base_calls::BaseProp::Name).unwrap(),
        Some(json!("Wait"))
    );
    assert_eq!(
        backend.base_get(wait, base_calls::BaseProp::Icon).unwrap(),
        Some(json!("\u{f41f}"))
    );
    // No draft open for this number: no editor.
    assert!(backend.open_box_editor(DraftId::from_number(999)).is_none());
}

/// 16 S47: the names, forms and icons are the registry's own, for every kind; Reference and Root
/// are no kind. Fails today: the hand lists keep Reference and Root.
#[test]
fn names_forms_and_icons_are_the_registrys() {
    crate::binding_pages::testkit::ensure_registry();
    for d in gremlin_core::action_registry::all() {
        assert_eq!(display_name(d.tag), d.name, "{}", d.tag);
        assert_eq!(icon(d.tag), d.icon, "{}", d.tag);
        assert!(d.form.starts_with(FORM_PREFIX), "{} {}", d.tag, d.form);
        assert_eq!(
            qml_file(d.tag)
                .map(|f| format!("{FORM_PREFIX}{f}"))
                .as_deref(),
            Some(d.form)
        );
        assert!(!is_unknown(d.tag));
    }
    for gone in ["reference", "root", "future-thing"] {
        assert!(is_unknown(gone), "{gone}");
        assert_eq!(display_name(gone), "Unknown Action");
        assert_eq!(icon(gone), "");
        assert!(qml_file(gone).is_none());
    }
}

/// 16 S127: a write goes into the draft; the box keeps its own until `commit_box_draft`. Fails
/// today: `simple_write` and `set_label` edited the action itself.
#[test]
fn edits_go_to_the_draft_until_ok() {
    let (port, backend) = boxes();
    let (draft, tempo) = editor(&port, &backend, TEMPO);
    let live = || {
        with_open(&*port, |m| m.action(TEMPO).cloned())
            .flatten()
            .unwrap()
    };
    let before = live();
    backend.set_label(tempo, "Fire").unwrap();
    let mut values = serde_json::Map::new();
    values.insert("threshold".into(), json!(0.75));
    backend.simple_write(tempo, &values).unwrap();
    assert_eq!(live(), before, "the box is untouched until OK");
    let state = backend
        .simple_state(tempo, &["threshold".to_owned()])
        .unwrap()
        .unwrap();
    assert_eq!(state.fields["threshold"], json!(0.75));
    assert_eq!(
        backend.base_state(tempo).unwrap().unwrap().label,
        "Fire".to_owned()
    );
    assert_eq!(
        with_open(&*port, |m| m.commit_box_draft(draft)).unwrap(),
        Ok(true)
    );
    let after = live();
    assert_ne!(after, before);
    assert_eq!(fields::label(&after), "Fire");
}

/// 16 S23, S29: a Chain's `steps` is a setting the table reads and writes, and a record call
/// counts the box's points. Fails today: the Chain had a `chain_sequences` list and no points
/// call.
#[test]
fn chain_steps_is_a_setting_and_points_are_counted() {
    let (port, backend) = boxes();
    let (_, chain) = editor(&port, &backend, CHAIN);
    let wanted = ["steps".to_owned()];
    let read = |h| backend.simple_state(h, &wanted).unwrap().unwrap().fields["steps"].clone();
    assert_eq!(read(chain), json!(3));
    let mut values = serde_json::Map::new();
    values.insert("steps".into(), json!(2));
    backend.simple_write(chain, &values).unwrap();
    assert_eq!(read(chain), json!(2));
    let points = backend.points_of(chain).unwrap().unwrap();
    assert_eq!(
        points,
        vec![
            ("1".to_owned(), 0),
            ("2".to_owned(), 0),
            ("3".to_owned(), 1)
        ]
    );
    // Going to 2 steps loses the connection on step 3; going to 3 loses none.
    let lost = |steps| {
        backend
            .on_editor(chain, |cx| chain_connections_lost_by(cx, steps))
            .unwrap()
            .unwrap()
    };
    assert_eq!(lost(2), 1);
    assert_eq!(lost(3), 0);
}

/// 05 S49: 8 to 4 on a Hat as Buttons with a connection on North-East reports 1; 8 to 8 reports
/// 0. Fails today: the count was of the container children.
#[test]
fn hat_count_change_counts_the_connections_that_would_go() {
    let (port, backend) = boxes();
    let (_, hat) = editor(&port, &backend, HAT);
    let lost = |count| {
        backend
            .on_editor(hat, |cx| hat_connections_lost_by(cx, count))
            .unwrap()
            .unwrap()
    };
    assert_eq!(lost(4), 1);
    assert_eq!(lost(8), 0);
    // Setting 4 writes the draft's count only: no container is made, the box is untouched.
    assert_eq!(
        backend
            .on_editor(hat, |cx| hat_set_button_count(cx, 4))
            .unwrap(),
        Some(true)
    );
    let hat_box = with_open(&*port, |m| m.action(HAT).cloned())
        .flatten()
        .unwrap();
    assert!(
        gremlin_core::action_write::read_int(&hat_box, "button-count")
            .is_some_and(|c| c.as_i64() == Some(8))
    );
    assert!(backend
        .on_editor(hat, |cx| hat_set_button_count(cx, 5))
        .unwrap_err()
        .to_string()
        .contains("Invalid button count"));
}

/// LOG-ERRS finding 1: a form that reads once more after OK or Cancel (`Qt.callLater`) gets
/// nothing and no error. Fails today: the old test held a pane's draft, not a box draft.
#[test]
fn an_editor_whose_draft_is_gone_reads_nothing_without_an_error() {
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
    let (port, backend) = boxes();
    map_to_xbox::register(&backend, Arc::new(Pads));
    let (draft, tempo) = editor(&port, &backend, TEMPO);
    assert!(backend
        .base_get(tempo, base_calls::BaseProp::Id)
        .unwrap()
        .is_some());
    with_open(&*port, |m| m.discard_box_draft(draft));
    assert_eq!(
        backend.base_get(tempo, base_calls::BaseProp::Id).unwrap(),
        None
    );
    assert_eq!(backend.base_state(tempo).unwrap(), None);
    assert!(backend.on_editor(tempo, |_| Ok(())).unwrap().is_none());
    assert!(backend
        .simple_write(tempo, &serde_json::Map::new())
        .unwrap()
        .is_none());
    assert!(backend.shared_with(tempo).unwrap().is_none());
}

/// 05 S115, S120; 06 S92 (L5): the world gives a new box its own start, in the step that makes it.
/// Fails today: nothing called `start_new` for a box.
#[test]
fn a_new_box_gets_its_own_start() {
    let (port, backend) = boxes();
    let env = backend.new_box_env("map-to-vjoy", InputType::JoystickButton);
    assert!(
        env.vjoy_first.is_none(),
        "the fake world has no vJoy output"
    );
    with_open(&*port, |m| backend.start_new_box(m, TEMPO));
    assert_eq!(port.take(), [format!("start_new:tempo:{TEMPO}")]);
}

/// L17: the menu reads the person's order from the world's "action-priorities"; a hidden kind is
/// left out and a kind the list lacks comes after the listed ones. Fails today: no `offered`.
#[test]
fn offered_reads_the_persons_order_from_the_world() {
    let (_port, backend) = boxes();
    let menu = backend.offered(Some(InputType::JoystickButton));
    assert_eq!(menu.quick[0].tag, "macro", "the person's first kind leads");
    let all: Vec<&str> = menu
        .quick
        .iter()
        .chain(menu.groups.iter().flat_map(|g| g.kinds.iter()))
        .map(|k| k.tag.as_str())
        .collect();
    assert!(!all.contains(&"map-to-vjoy"), "no vJoy output, and hidden");
    assert!(all.contains(&"wait"));
    assert!(all.iter().all(|t| *t != "reference" && *t != "root"));
    let every = backend.offered(None);
    assert!(!every.quick.is_empty());
}

/// Stage 1 question 7 a): a box nothing reaches has no behavior, so its form shows every type
/// part; one a start reaches answers its type, and Axis Delta and Hat as Buttons answer "button".
/// Fails today: it answered the kind's first input or a button.
#[test]
fn an_unreached_box_has_no_behavior() {
    let lonely = "b0000000-0000-4000-8000-000000000006";
    let text = boxes_text().replace(
        "</library>",
        &format!(
            "<action id=\"{lonely}\" type=\"description\">\
             <property type=\"string\"><name>description</name><value>x</value></property>\
             </action></library>"
        ),
    );
    let (port, backend) = boxes_from(&text);
    let (_, alone) = editor(&port, &backend, lonely);
    assert_eq!(
        backend
            .base_get(alone, base_calls::BaseProp::ActionBehavior)
            .unwrap(),
        Some(json!(""))
    );
    assert_eq!(
        backend.on_editor(alone, |cx| cx.behavior()).unwrap(),
        Some(String::new())
    );
    // The type for labels and offers still has an answer.
    assert!(backend
        .base_get(alone, base_calls::BaseProp::InputType)
        .unwrap()
        .is_some_and(|v| v.is_number()));
    let (_, reached) = editor(&port, &backend, TEMPO);
    assert_eq!(
        backend
            .base_get(reached, base_calls::BaseProp::ActionBehavior)
            .unwrap(),
        Some(json!("button"))
    );
}

/// 05 S21 (the container warning, ACT-FB): the editor of a Chain, Double Tap, Smart Toggle, Split
/// Axis or Tempo that has connections out never says it is empty, as its draft holds only the
/// settings and the connections stay the box's; a Tempo with no connection out still says so.
/// Fails today: the warning was read from the draft, which has no connections.
#[test]
fn an_editor_on_a_filled_container_never_says_it_is_empty() {
    const EMPTY: &str = "There's nothing inside yet. Add an action, or this does nothing.";
    let feedback = |port: &FakePort, backend: &RustEditorBackend, id: &str| {
        let (_, handle) = editor(port, backend, id);
        backend
            .base_get(handle, base_calls::BaseProp::UserFeedback)
            .unwrap()
            .unwrap()
    };
    crate::binding_pages::testkit::ensure_registry();
    let mut model = fake::load("actions_all.xml");
    model.set_rules(Some(Arc::new(gremlin_actions::validity::rules())));
    let port = Arc::new(FakePort::new(Some(model)));
    let world = Arc::new(FakeWorld {
        port: Arc::clone(&port),
        facts: json!({}),
        trace_on: Mutex::new(false),
    });
    let backend = RustEditorBackend::new(port.clone(), world);
    for (id, kind) in [
        ("1a1ca0b8-0bdc-5c04-ae13-ec5a48c3a112", "tempo"),
        ("9cc1acc4-401b-575d-939a-1742f6db081a", "double-tap"),
        ("dc2ec175-f89d-5e9b-bd7a-c9d64a92f369", "smart-toggle"),
        ("30b0b50b-7349-5a0e-ad2d-d8b926a78168", "chain"),
        ("9559311c-9caa-595c-97b1-c7c10921ac42", "split-axis"),
    ] {
        let (tag, out) = with_open(&*port, |m| {
            let action = m.action(id).unwrap();
            let out = gremlin_core::flow::xml::connections_of(action).len();
            (action.attribute("type").unwrap_or_default().to_owned(), out)
        })
        .unwrap();
        assert_eq!((tag.as_str(), out > 0), (kind, true), "{id}");
        assert_eq!(feedback(&port, &backend, id), json!([]), "{kind}");
    }
    // The BOXES fixture's Tempo has no connection out.
    let (port, backend) = boxes();
    assert_eq!(
        feedback(&port, &backend, TEMPO),
        json!([{"type": 2, "message": EMPTY}])
    );
}
