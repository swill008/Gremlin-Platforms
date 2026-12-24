// SPDX-License-Identifier: GPL-3.0-only

//! What the action editors' Rust backend asks of the program (ACT-INSTALL, ACT-HOSTS part
//! 4): `gremlin_ui::action_editor_backend::EditorWorld` over the program's owners, the
//! worlds of the families whose owners are here (Send OSC, Map to Xbox), the feedback facts,
//! and [`install`], which registers every family's calls and installs the backend.
//!
//! What no owner here answers yet is a trait the program's assembly passes: [`EditorUi`] (the Qt
//! timer), [`OutputClaims`] (`output.first_claimed_output`) and
//! the Qt-object worlds of the Condition, Macro, Response Curve, Merge Axis and Map to
//! Logical Device editors (`FamilyWorlds`).

use std::path::PathBuf;
use std::sync::Arc;

use serde_json::Value;

use gremlin_actions::action_feedback::{feedback_json, FeedbackFacts};
use gremlin_core::event::InputType;
use gremlin_core::event::UUID_LOGICAL_DEVICE;
use gremlin_core::flow::{self, FlowGraph, StartRef};
use gremlin_core::health;
use gremlin_core::logical_device::LogicalDeviceRows;
use gremlin_core::owners::{ConfigOwner, OscFilesOwner};
use gremlin_core::profile_model::{CreateEnv, ProfileModel, VjoyInput};
use gremlin_core::profile_xml::Element;
use gremlin_core::references::{self as refs, IdKey};
use gremlin_core::trace;
use gremlin_core::wiring::KeyService;
use gremlin_ui::action_editor_backend::fields::set_property;
use gremlin_ui::action_editor_backend::map_to_xbox::XboxWorld;
use gremlin_ui::action_editor_backend::registry::{register_all, FamilyWorlds, Registered};
use gremlin_ui::action_editor_backend::send_osc::{OscTarget, OscWorld};
use gremlin_ui::action_editor_backend::{self as backend, EditorWorld, RustEditorBackend};
use gremlin_ui::profile_qml::ProfilePort;

use crate::profile_host::ProfileHost;

/// What the owners of the Qt side answer: the timer.
pub trait EditorUi: Send + Sync {
    /// `QTimer.singleShot(0, lambda: signal.<name>.emit(arg))`.
    fn later(&self, name: &str, arg: i64);
}

/// The Qt owner of the timer the program gives: `QTimer.singleShot(0, ...)` then the signal's
/// emit.
#[cfg(feature = "qt")]
pub type LaterFn = Arc<dyn Fn(&str, i64) + Send + Sync>;

#[cfg(feature = "qt")]
pub struct QtEditorUi {
    pub later: LaterFn,
}

#[cfg(feature = "qt")]
impl EditorUi for QtEditorUi {
    fn later(&self, name: &str, arg: i64) {
        (self.later)(name, arg);
    }
}

/// `output.first_claimed_output(kinds, exclude)`: (vJoy id, kind, input id) of the first
/// output a vJoy output module claims, `exclude` passed over; None when there is none.
pub trait OutputClaims: Send + Sync {
    fn first_claimed_output(
        &self,
        kinds: &[InputType],
        exclude: &[VjoyInput],
    ) -> Option<(i64, InputType, i64)>;
}

/// The program's facts the world reads.
pub struct EditorSources {
    pub host: Arc<ProfileHost>,
    pub config: Arc<dyn ConfigOwner>,
    pub osc_files: Arc<dyn OscFilesOwner>,
    /// The program's health facts (devices, vJoy, Xbox, OSC, files, the Logical Device).
    pub facts: Arc<dyn health::Facts + Send + Sync>,
    pub keys: Arc<KeyService>,
    /// The Logical Device's controls.
    pub logical: Arc<LogicalDeviceRows>,
    pub ui: Arc<dyn EditorUi>,
    pub claims: Arc<dyn OutputClaims>,
    /// `tts.TTSManager().speech_available()`.
    pub speech: Arc<dyn Fn() -> bool + Send + Sync>,
    /// The program's `action_plugins` folder (the search path for core plugins).
    pub plugins_dir: PathBuf,
    /// Keeps a chosen sound in a device's own folder: the device's id and the file; the name
    /// it has there (03 S152).
    pub sounds: SoundKeeper,
}

/// See [`EditorSources::sounds`].
pub type SoundKeeper = Arc<dyn Fn(&str, &std::path::Path) -> Result<String, String> + Send + Sync>;

/// The editors' world over the program.
pub struct AppEditorWorld {
    src: Arc<EditorSources>,
}

impl AppEditorWorld {
    pub fn new(src: Arc<EditorSources>) -> Self {
        Self { src }
    }
}

/// The feedback facts of an action's own warnings (`user_feedback`).
struct AppFeedbackFacts<'a>(&'a EditorSources);

impl FeedbackFacts for AppFeedbackFacts<'_> {
    fn file_readable(&self, path: &str) -> bool {
        self.0.facts.file_accessible(path)
    }
    fn xbox_available(&self) -> bool {
        self.0.facts.xbox_available()
    }
    fn speech_available(&self) -> bool {
        (self.0.speech)()
    }
    fn keys(&self) -> &KeyService {
        &self.0.keys
    }
}

impl EditorWorld for AppEditorWorld {
    fn keep_sound(&self, device: &str, source: &std::path::Path) -> Result<String, String> {
        (self.src.sounds)(device, source)
    }

    fn device_name(&self, guid: &str) -> String {
        match self.src.host.facts() {
            Some(facts) => refs::device_name(facts.as_ref(), guid, None),
            None => String::new(),
        }
    }

    fn input_label(&self, kind: InputType, ident: i64, _guid: &str) -> String {
        match self.src.host.facts() {
            Some(facts) => refs::input_label(facts.as_ref(), kind, &IdKey::Num(ident)),
            None => String::new(),
        }
    }

    fn action_priorities(&self) -> Value {
        // The setting is a list (`PropertyType.List`); anything else reads as none.
        match self
            .src
            .config
            .value("action", "general", "action-priorities")
        {
            Ok(gremlin_core::config::Value::Json(list)) => list,
            _ => Value::Array(Vec::new()),
        }
    }

    fn plugin_file(&self, relative: &str) -> String {
        self.src
            .plugins_dir
            .join(relative)
            .display()
            .to_string()
            .replace('\\', "/")
    }

    /// The program's `qml` folder sits beside its `action_plugins` folder.
    fn qml_file(&self, relative: &str) -> String {
        self.src
            .plugins_dir
            .parent()
            .unwrap_or(&self.src.plugins_dir)
            .join("qml")
            .join(relative)
            .display()
            .to_string()
            .replace('\\', "/")
    }

    fn create_env(&self, behavior: InputType) -> CreateEnv {
        self.src.host.create_env(behavior)
    }

    fn create_env_for(&self, tag: &str, behavior: InputType) -> CreateEnv {
        self.src.host.create_env_for(tag, behavior)
    }

    fn start_new(&self, model: &mut ProfileModel, tag: &str, action: &str) {
        match tag {
            "merge-axis" | "dual-axis-deadzone" => start_axis_pair(model, tag, action),
            "map-to-vjoy" => start_vjoy(model, action, &*self.src.claims),
            "map-to-logical-device" => start_logical(model, action, &self.src.logical),
            _ => {}
        }
    }

    fn action_feedback(&self, model: &ProfileModel, action: &Element) -> Vec<Value> {
        feedback_json(model, action, &AppFeedbackFacts(&self.src))
    }

    fn trace(&self, control: &str, text: &str) {
        trace::global().window(control, text);
    }

    fn trace_on(&self) -> bool {
        trace::global().window_on()
    }

    fn later(&self, name: &str, arg: i64) {
        self.src.ui.later(name, arg);
    }
}

/// The first start that reaches the box `action`, in start order (05 S115; L4): the control and
/// mode a new box is for. None when no start reaches it (it has only its `<lane>`).
fn first_start(model: &ProfileModel, action: &str) -> Option<StartRef> {
    FlowGraph::of(model.document())
        .starts_reaching(action)
        .into_iter()
        .next()
}

/// The mode a new box is for: its first start's, else its own `<lane mode>`.
fn mode_of_box(model: &ProfileModel, action: &str) -> Option<String> {
    first_start(model, action)
        .map(|start| start.mode)
        .or_else(|| {
            model
                .action(action)
                .and_then(flow::lane_of)
                .map(|lane| lane.mode)
        })
}

/// `axis_pair.start_new` (05 S120): a new Merge Axis or Dual Axis Deadzone is named
/// "<name> N" with the first free N among the boxes of its kind, in the kind's own `label` (the
/// run object needs it) and in the box's `action-label` (what the dialog's label field edits and
/// the chart shows); one that has a label (a Merge Axis handed back) keeps it.
fn start_axis_pair(model: &mut ProfileModel, tag: &str, action: &str) {
    let label_of = |a: &Element| {
        gremlin_core::action_write::read_text_of(a, "label", &["string"]).unwrap_or_default()
    };
    let Some(own) = model.action(action) else {
        return;
    };
    if !label_of(own).is_empty() {
        return;
    }
    let name = gremlin_core::action_registry::shown_name(tag);
    let taken: Vec<String> = model
        .library()
        .iter()
        .filter(|a| a.attribute("type") == Some(tag))
        .map(label_of)
        .collect();
    let mut number = 1;
    while taken.contains(&format!("{name} {number}")) {
        number += 1;
    }
    let label = format!("{name} {number}");
    model.edit_action_unnoted(action, |a| {
        set_property(a, "label", "string", &label);
        set_property(a, "action-label", "string", &label);
    });
}

/// `MapToLogicalDeviceData.start_new` (06 S92): an action added on a Logical Device control
/// never drives that control: the first other one of its type, else a new one.
fn start_logical(model: &mut ProfileModel, action: &str, logical: &LogicalDeviceRows) {
    let Some(input) = first_start(model, action) else {
        return;
    };
    if !gremlin_core::profile_model::normalize_uuid(&input.device).eq_ignore_ascii_case(
        &gremlin_core::profile_model::normalize_uuid(UUID_LOGICAL_DEVICE),
    ) {
        return;
    }
    let Some(own) = model.action(action) else {
        return;
    };
    let kind = gremlin_core::action_write::read_text_of(own, "logical-input-type", &["input_type"])
        .and_then(|t| InputType::from_name(&t).ok());
    let id = gremlin_core::action_write::read_int(own, "logical-input-id").and_then(|i| i.as_i64());
    let (Some(kind), Some(id)) = (kind, id) else {
        return;
    };
    let item_kind = InputType::from_name(&input.input_type).ok();
    if item_kind != Some(kind) || input.input_id.trim().parse::<i64>().ok() != Some(id) {
        return;
    }
    let target = logical
        .inputs_of_type(&[kind])
        .into_iter()
        .find(|row| row.id != id)
        .or_else(|| {
            logical
                .edit(|rows| rows.create(kind, None, None, "", "", None))
                .ok()
        });
    let Some(target) = target else {
        return;
    };
    let uid = logical.uid_of(kind, target.id).unwrap_or_default();
    model.edit_action_unnoted(action, |a| {
        set_property(a, "logical-input-id", "int", &target.id.to_string());
        if !uid.is_empty() {
            set_property(a, "logical-input-uid", "string", &uid);
        }
    });
}

/// `MapToVjoyData.start_new`: the first claimed output not used in the input's mode; all
/// used, the first claimed; none claimed, as made (05 S115).
fn start_vjoy(model: &mut ProfileModel, action: &str, claims: &dyn OutputClaims) {
    let Some(own) = model.action(action) else {
        return;
    };
    let own_kind =
        gremlin_core::action_write::read_text_of(own, "vjoy-input-type", &["input_type"])
            .and_then(|t| InputType::from_name(&t).ok());
    // A key sends a button; anything else not listed too.
    let kind = match own_kind {
        Some(
            k @ (InputType::JoystickAxis | InputType::JoystickButton | InputType::JoystickHat),
        ) => k,
        _ => InputType::JoystickButton,
    };
    let mode = mode_of_box(model, action);
    let used = mode
        .filter(|m| !m.is_empty())
        .map(|m| model.vjoy_outputs_used(&m))
        .unwrap_or_default();
    let mut start = claims.first_claimed_output(&[kind], &used);
    if start.is_none() && !used.is_empty() {
        start = claims.first_claimed_output(&[kind], &[]);
    }
    let Some((device, kind, id)) = start else {
        return;
    };
    model.edit_action_unnoted(action, |a| {
        set_property(a, "vjoy-device-id", "int", &device.to_string());
        set_property(a, "vjoy-input-type", "input_type", kind.name());
        set_property(a, "vjoy-input-id", "int", &id.to_string());
    });
}

/// Send OSC's world over OSC's file and the health texts.
pub struct AppOscWorld {
    files: Arc<dyn OscFilesOwner>,
    facts: Arc<dyn health::Facts + Send + Sync>,
}

impl OscWorld for AppOscWorld {
    fn targets(&self) -> Vec<OscTarget> {
        let text = |doc: &serde_json::Map<String, Value>, key: &str| match doc.get(key) {
            Some(Value::String(s)) => s.clone(),
            Some(other) => other.to_string(),
            None => String::new(),
        };
        self.files
            .read_targets()
            .unwrap_or_default()
            .iter()
            .map(|t| OscTarget {
                id: text(t, "id"),
                name: text(t, "name"),
                host: text(t, "host"),
                port: text(t, "port"),
            })
            .collect()
    }

    fn cant_send_text(&self, target: &str, name: &str) -> String {
        health::osc_cant_send(self.facts.as_ref(), target, name).unwrap_or_default()
    }
}

/// Map to Xbox's world over the health facts.
pub struct AppXboxWorld {
    facts: Arc<dyn health::Facts + Send + Sync>,
}

impl XboxWorld for AppXboxWorld {
    fn pads_on(&self) -> Vec<i64> {
        (1..=i64::from(self.facts.xbox_pad_count())).collect()
    }

    fn pad_label(&self, pad: i64) -> String {
        self.facts.xbox_pad_label(u32::try_from(pad).unwrap_or(0))
    }

    fn cant_send_text(&self, pad: i64) -> String {
        health::xbox_cant_send(self.facts.as_ref(), pad).unwrap_or_default()
    }
}

/// The worlds of the families that need a Qt object or a runtime piece with no owner here
/// yet (the switch passes them).
pub struct SwitchWorlds {
    pub condition: Arc<dyn gremlin_ui::action_editor_backend::condition::ConditionEnv>,
    pub macro_world: Arc<dyn gremlin_ui::action_editor_backend::macro_tag::MacroWorld>,
    pub curve: Arc<dyn gremlin_ui::action_editor_backend::response_curve::CurveWorld>,
    pub layout: Arc<dyn gremlin_ui::action_editor_backend::map_to_keyboard::SharedLayout>,
    pub lists: Arc<dyn gremlin_ui::action_editor_backend::rest_world::SelectionLists>,
    pub ids: Arc<dyn gremlin_ui::action_editor_backend::rest_world::Identifiers>,
}

/// Makes the backend over the open profile, registers every family's calls and installs it
/// (the editor models and the binding models reach it through `action_editor_backend`).
/// What the program talks to afterwards (Condition's notices, Macro's recorder) is returned.
pub fn install(
    port: Arc<dyn ProfilePort>,
    src: Arc<EditorSources>,
    worlds: SwitchWorlds,
) -> (Arc<RustEditorBackend>, Registered) {
    let world = Arc::new(AppEditorWorld::new(Arc::clone(&src)));
    let backend = Arc::new(RustEditorBackend::new(port, world));
    let registered = register_all(
        &backend,
        FamilyWorlds {
            condition: worlds.condition,
            macro_world: worlds.macro_world,
            osc: Arc::new(AppOscWorld {
                files: Arc::clone(&src.osc_files),
                facts: Arc::clone(&src.facts),
            }),
            xbox: Arc::new(AppXboxWorld {
                facts: Arc::clone(&src.facts),
            }),
            curve: worlds.curve,
            layout: worlds.layout,
            lists: worlds.lists,
            ids: worlds.ids,
        },
    );
    backend::install(Arc::clone(&backend));
    (backend, registered)
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;
    use std::sync::Mutex;

    use gremlin_core::flow::{Lane, OUT};
    use gremlin_core::modules::{Claim, Kind};
    use gremlin_core::profile_model::InputKey;
    use gremlin_core::profile_xml::parse_element;
    use gremlin_core::wiring::LogicalDevice;

    use super::*;

    const STICK: &str = "11111111-1111-4111-8111-111111111111";

    fn model() -> ProfileModel {
        gremlin_actions::registry::install();
        let mut m = ProfileModel::new();
        m.set_rules(Some(Arc::new(gremlin_actions::validity::rules())));
        m
    }

    fn property(name: &str, kind: &str, value: &str) -> String {
        format!("<property type=\"{kind}\"><name>{name}</name><value>{value}</value></property>")
    }

    fn merge_axis(id: &str, label: &str) -> Element {
        parse_element(&format!(
            "<action id=\"{id}\" type=\"merge-axis\">{}{}</action>",
            property("label", "string", label),
            property("action-label", "string", "Merge Axis")
        ))
        .unwrap()
    }

    fn label(m: &ProfileModel, id: &str) -> String {
        gremlin_core::action_write::read_text_of(m.action(id).unwrap(), "label", &["string"])
            .unwrap_or_default()
    }

    fn action_label(m: &ProfileModel, id: &str) -> String {
        gremlin_core::action_write::read_text_of(m.action(id).unwrap(), "action-label", &["string"])
            .unwrap_or_default()
    }

    // Axis Pair's `start_new` / `next_label` rules (05 S120): the kind's `label` and the
    // box's `action-label` both get "<name> N".
    #[test]
    fn merge_axis_boxes_are_named_merge_axis_1_then_2() {
        let mut m = model();
        m.add_action(merge_axis(
            "aaaaaaaa-0000-4000-8000-000000000001",
            "Merge Axis 1",
        ));
        m.add_action(merge_axis(
            "aaaaaaaa-0000-4000-8000-000000000002",
            "Merge Axis 3",
        ));
        m.add_action(merge_axis("aaaaaaaa-0000-4000-8000-000000000003", ""));
        m.add_action(merge_axis("aaaaaaaa-0000-4000-8000-000000000004", "Mine"));
        let before = m.edit_count();
        start_axis_pair(&mut m, "merge-axis", "aaaaaaaa-0000-4000-8000-000000000003");
        assert_eq!(
            label(&m, "aaaaaaaa-0000-4000-8000-000000000003"),
            "Merge Axis 2"
        );
        assert_eq!(
            action_label(&m, "aaaaaaaa-0000-4000-8000-000000000003"),
            "Merge Axis 2"
        );
        start_axis_pair(&mut m, "merge-axis", "aaaaaaaa-0000-4000-8000-000000000004");
        assert_eq!(label(&m, "aaaaaaaa-0000-4000-8000-000000000004"), "Mine");
        // Assigning the label notes no edit (the editor's own note follows).
        let _ = before;
    }

    struct Claims(
        Mutex<Vec<(Vec<InputType>, Vec<VjoyInput>)>>,
        Vec<(i64, InputType, i64)>,
    );

    impl OutputClaims for Claims {
        fn first_claimed_output(
            &self,
            kinds: &[InputType],
            exclude: &[VjoyInput],
        ) -> Option<(i64, InputType, i64)> {
            self.0
                .lock()
                .unwrap()
                .push((kinds.to_vec(), exclude.to_vec()));
            self.1
                .iter()
                .find(|(v, k, i)| {
                    !exclude
                        .iter()
                        .any(|u| u.vjoy_id == *v && u.input_type == *k && u.input_id == *i)
                })
                .copied()
        }
    }

    fn vjoy_action(id: &str, device: i64, input: i64) -> Element {
        parse_element(&format!(
            "<action id=\"{id}\" type=\"map-to-vjoy\">{}{}{}{}</action>",
            property("vjoy-device-id", "int", &device.to_string()),
            property("vjoy-input-id", "int", &input.to_string()),
            property("vjoy-input-type", "input_type", "button"),
            property("action-label", "string", "Map to vJoy")
        ))
        .unwrap()
    }

    fn read(m: &ProfileModel, id: &str, name: &str) -> String {
        gremlin_core::action_write::read_text_of(
            m.action(id).unwrap(),
            name,
            &["int", "input_type"],
        )
        .unwrap_or_default()
    }

    // Map to vJoy's `start_new` (05 S115): the used outputs are those of the mode of the first
    // start that reaches the new box, else of the box's own lane.
    #[test]
    fn a_new_map_to_vjoy_box_starts_on_a_free_output_of_its_mode() {
        let mut m = model();
        m.add_mode("Combat").unwrap();
        let key = InputKey::new(STICK, InputType::JoystickButton, 1, "Default");
        let start = m.add_start(&key, InputType::JoystickButton).unwrap();
        let used = "aaaaaaaa-0000-4000-8000-0000000000a1";
        let fresh = "aaaaaaaa-0000-4000-8000-0000000000a2";
        m.add_action(vjoy_action(used, 1, 1));
        m.add_action(vjoy_action(fresh, 9, 9));
        m.connect(&start, OUT, used).unwrap();
        m.connect(&start, OUT, fresh).unwrap();
        let claims = Claims(
            Mutex::new(Vec::new()),
            vec![
                (1, InputType::JoystickButton, 1),
                (1, InputType::JoystickButton, 2),
            ],
        );
        start_vjoy(&mut m, fresh, &claims);
        assert_eq!(read(&m, fresh, "vjoy-device-id"), "1");
        assert_eq!(read(&m, fresh, "vjoy-input-id"), "2");
        // The kinds asked for are the action's own button kind; the used output is excluded.
        let asked = claims.0.lock().unwrap();
        assert_eq!(asked[0].0, [InputType::JoystickButton]);
        assert_eq!(asked[0].1.len(), 2);
        drop(asked);
        // All used: the first claimed.
        let third = "aaaaaaaa-0000-4000-8000-0000000000a3";
        m.add_action(vjoy_action(third, 9, 9));
        m.connect(&start, OUT, third).unwrap();
        start_vjoy(&mut m, third, &claims);
        assert_eq!(read(&m, third, "vjoy-input-id"), "1");
        // None claimed: as made.
        let none = Claims(Mutex::new(Vec::new()), Vec::new());
        let fourth = "aaaaaaaa-0000-4000-8000-0000000000a4";
        m.add_action(vjoy_action(fourth, 7, 7));
        m.connect(&start, OUT, fourth).unwrap();
        start_vjoy(&mut m, fourth, &none);
        assert_eq!(read(&m, fourth, "vjoy-device-id"), "7");

        // A box alone in the lane of mode Combat reads Combat's used outputs, not Default's.
        let combat = InputKey::new(STICK, InputType::JoystickButton, 2, "Combat");
        let combat_start = m.add_start(&combat, InputType::JoystickButton).unwrap();
        let in_combat = "aaaaaaaa-0000-4000-8000-0000000000b1";
        m.add_action(vjoy_action(in_combat, 1, 1));
        m.connect(&combat_start, OUT, in_combat).unwrap();
        let lone = m
            .add_box(
                "map-to-vjoy",
                InputType::JoystickButton,
                Lane {
                    mode: "Combat".to_owned(),
                    binding: None,
                },
                None,
                &CreateEnv {
                    vjoy_first: Some((1, Some(1))),
                    ..CreateEnv::default()
                },
            )
            .unwrap();
        start_vjoy(&mut m, &lone, &claims);
        assert_eq!(read(&m, &lone, "vjoy-input-id"), "2");
    }

    /// A box with no start reaching it and no lane has no mode to read.
    #[test]
    fn a_box_with_no_start_and_no_lane_has_no_mode() {
        let mut m = model();
        m.add_action(vjoy_action("aaaaaaaa-0000-4000-8000-0000000000c1", 1, 1));
        assert_eq!(
            mode_of_box(&m, "aaaaaaaa-0000-4000-8000-0000000000c1"),
            None
        );
    }

    struct Facts {
        pads: u32,
        targets: Vec<String>,
    }

    impl health::Facts for Facts {
        fn plugged(&self, _: &str, _: &str) -> bool {
            true
        }
        fn device_name(&self, _: &str, _: &str) -> String {
            String::new()
        }
        fn vjoy_off(&self, _: u32) -> bool {
            false
        }
        fn vjoy_claim(&self, _: u32) -> Claim {
            Claim::default()
        }
        fn vjoy_driver_ids(&self, _: u32, _: Kind) -> BTreeSet<u32> {
            BTreeSet::new()
        }
        fn xbox_pad_count(&self) -> u32 {
            self.pads
        }
        fn xbox_pad_label(&self, pad: u32) -> String {
            format!("Xbox {pad}")
        }
        fn xbox_available(&self) -> bool {
            true
        }
        fn osc_target_ids(&self) -> Vec<String> {
            self.targets.clone()
        }
        fn osc_output_enabled(&self) -> bool {
            true
        }
        fn osc_input(&self, _: &str) -> Option<(InputType, i64)> {
            None
        }
        fn file_accessible(&self, _: &str) -> bool {
            false
        }
        fn logical(&self) -> LogicalDevice {
            LogicalDevice::default()
        }
        fn key_name(&self, _: u32, _: bool) -> String {
            String::new()
        }
    }

    /// OSC's file with one target.
    struct Targets;

    impl gremlin_core::owners::FileOwner for Targets {
        fn owner_name(&self) -> &'static str {
            "osc_files"
        }
        fn owned_paths(&self) -> Vec<std::path::PathBuf> {
            Vec::new()
        }
        fn flush(&self) {}
    }

    type Doc = serde_json::Map<String, Value>;
    type OscResult<T> = gremlin_core::osc_files::OscResult<T>;

    impl OscFilesOwner for Targets {
        fn read_server(&self) -> OscResult<Doc> {
            Ok(Doc::new())
        }
        fn read_targets(&self) -> OscResult<Vec<Doc>> {
            let target =
                serde_json::json!({"id": "t1", "name": "Mixer", "host": "h", "port": 8001});
            Ok(vec![target.as_object().cloned().unwrap_or_default()])
        }
        fn read_feedback(&self) -> OscResult<Vec<Doc>> {
            Ok(Vec::new())
        }
        fn read_inputs(&self) -> OscResult<Vec<Doc>> {
            Ok(Vec::new())
        }
        fn write_server(&self, _: &Doc, _: &str) -> OscResult<bool> {
            Ok(false)
        }
        fn write_targets(&self, _: &[Doc], _: &str) -> OscResult<bool> {
            Ok(false)
        }
        fn write_feedback(&self, _: &[Doc], _: &str) -> OscResult<bool> {
            Ok(false)
        }
        fn save_if_dirty(&self, _: &str) -> OscResult<bool> {
            Ok(false)
        }
        fn new_id(&self) -> OscResult<String> {
            Ok(String::new())
        }
    }

    #[test]
    fn the_xbox_and_osc_worlds_answer_with_the_health_texts() {
        let facts: Arc<dyn health::Facts + Send + Sync> = Arc::new(Facts {
            pads: 2,
            targets: vec!["t1".to_owned()],
        });
        let xbox = AppXboxWorld {
            facts: Arc::clone(&facts),
        };
        assert_eq!(xbox.pads_on(), [1, 2]);
        assert_eq!(xbox.pad_label(2), "Xbox 2");
        assert_eq!(xbox.cant_send_text(1), "");
        assert_eq!(
            xbox.cant_send_text(3),
            "Xbox 3 is off in Xbox Setup (pads 1-2 on)."
        );
        let osc = AppOscWorld {
            files: Arc::new(Targets),
            facts,
        };
        let targets = osc.targets();
        assert_eq!(targets.len(), 1);
        assert_eq!(
            (
                targets[0].id.as_str(),
                targets[0].name.as_str(),
                targets[0].port.as_str()
            ),
            ("t1", "Mixer", "8001")
        );
        assert_eq!(osc.cant_send_text("t1", "Mixer"), "");
        assert_eq!(
            osc.cant_send_text("gone", "Old"),
            "OSC target Old is not Found."
        );
    }
}
