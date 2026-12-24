// SPDX-License-Identifier: GPL-3.0-only

//! A plugin's binding requests applied to the OPEN profile (15 S9, S10, S16, S18; CONTRACT
//! sections 3 and 4). A plugin never changes the profile itself: its window hands Gremlin a
//! request, and Gremlin makes the binding through the open profile's owner, by the one binding
//! builder the control API's `bindings.add` uses too (`binding_builder::build`: a start, one box
//! per action connected from it, 16 S4) through the same port the Device Library's changes use
//! (`library_profiles::OpenProfile`, `ProfileHost` in the program). Nothing here is a second
//! owner of the profile.
//!
//! - Refused while the profile runs (04 S49) or while a settings dialog of the Binding Flow
//!   Editor has edits not applied (15 PLG-PANE-CHECK; `ProfileModel::settings_have_edits`).
//! - Map to Keyboard (modifiers first) and Map to vJoy (a hat direction or the end of an axis
//!   from a button, 05 S185, S186); the start's Note is the request's note and its
//!   `plugin-command` attribute the link (15 S10, 3.1).
//! - Beside what the control does, or replacing it (S18); a vJoy output its output module
//!   doesn't claim is selected there, as the Auto Mapping Tool's "Also claim the matching
//!   outputs" does (`MapperWorld::write_claim`).
//! - Undo of the plugin's own changes: the model's captured change (`capture_change`), played
//!   back with `play_journal_change`, one step per add or removal, for this profile: exactly
//!   the inputs and boxes it touched go back, and nothing else by a rule (13 S188) but a box a
//!   mode delete pruned out of the change, which nothing holds after the play (16 S91). A step
//!   that can't be played stays (05 S39, `api_journal::step_stays`). A refused add's rollback
//!   is `play_change`. The profile is then unsaved; History records it at the next Save
//!   Profile, as any edit.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use gremlin_core::action_registry::shown_name;
use gremlin_core::binding_summary::binding_note;
use gremlin_core::event::InputType;
use gremlin_core::flow::FlowGraph;
use gremlin_core::keys::KeyTables;
use gremlin_core::library_profiles::OpenProfile;
use gremlin_core::modules::Kind;
use gremlin_core::plugins::{
    ActionRequest, AddAnswer, BindingRequest, ButtonEnd, ControlKind, HatDirection, Link,
    PreviewAnswer,
};
use gremlin_core::profile_model::{
    default_virtual_button, CreateEnv, InputKey, ModelChange, ProfileModel,
};
use gremlin_core::profile_xml::{Binding, Element, Node};
use gremlin_core::references::type_number;
use gremlin_core::sync::lock;
use gremlin_core::usages::reached_boxes_in;
use serde_json::{json, Map, Value};

use crate::binding_builder::{
    build, drop_property, property_text, set_property, write_keys, NewAction, NewBinding, NewBoxes,
    ProgramBoxes,
};
pub(crate) use crate::binding_builder::{NO_PROFILE, PANE_OPEN, RUNNING};
/// Map to vJoy, hat output from a button (05 S185).
pub(crate) const HAT_DIRECTION_PROPERTY: &str = "vjoy-hat-direction";
/// Map to vJoy, axis output in Absolute mode from a button (05 S186).
pub(crate) const BUTTON_END_PROPERTY: &str = "axis-button-end";

pub(crate) const NOTHING_TO_UNDO: &str = "There is nothing of this plugin's to undo.";
pub(crate) const OTHER_PROFILE: &str =
    "Another profile is open now; the plugin's changes can't be undone in it.";
/// Steps kept per plugin.
const UNDO_STEPS: usize = 50;

/// The vJoy output modules' claims, as the Auto Mapping Tool reads and writes them.
pub(crate) trait ClaimPort: Send + Sync {
    /// Whether vJoy `vjoy`'s output module claims the output; None when that vJoy has no
    /// output module (the output can't be sent to).
    fn claimed(&self, vjoy: u32, kind: Kind, id: u32) -> Option<bool>;
    /// Selects it in the output module's file; false when it couldn't be written.
    fn claim(&self, vjoy: u32, kind: Kind, id: u32) -> bool;
}

/// What the applier reads of the program besides the open profile.
pub(crate) struct ApplyWorld {
    pub open: Arc<dyn OpenProfile>,
    pub claims: Arc<dyn ClaimPort>,
    /// The shown name of a key (scan code, extended).
    pub key_name: Arc<dyn Fn(u16, bool) -> String + Send + Sync>,
    /// The mode shown in Device Bindings; None: the profile's first mode.
    pub current_mode: ShownMode,
    /// What a new box reads and its own start (L5; the editor backend's in the program).
    pub boxes: Arc<dyn NewBoxes>,
}

/// The mode Device Bindings shows; None: none (the profile's first mode is used).
pub(crate) type ShownMode = Arc<dyn Fn() -> Option<String> + Send + Sync>;

impl ApplyWorld {
    /// The world over the running program: the open profile, the vJoy output modules'
    /// `claims`, this PC's key names and the mode the main window shows (15 S16, PLG-MODE).
    pub(crate) fn program(
        open: Arc<dyn OpenProfile>,
        claims: Arc<dyn ClaimPort>,
        shown_mode: ShownMode,
    ) -> Self {
        Self {
            open,
            claims,
            key_name: {
                let layout = crate::program_key_layout::key_layout();
                let tables = Arc::new(Mutex::new(KeyTables::new()));
                Arc::new(move |scan, extended| {
                    lock(&tables)
                        .key_from_code(&*layout, u32::from(scan), extended)
                        .map(|k| k.name().to_owned())
                        .unwrap_or_else(|_| format!("Scan code {scan}"))
                })
            },
            current_mode: shown_mode,
            boxes: Arc::new(ProgramBoxes),
        }
    }
}

/// One add or removal, as it can be taken back.
struct UndoStep {
    /// The profile it was made in (`ProfileModel::id`).
    profile: u64,
    /// The inputs and boxes it changed, before and after.
    change: ModelChange,
}

/// The plugins' changes of the open profile and their Undo.
pub(crate) struct Applier {
    world: ApplyWorld,
    undo: Mutex<HashMap<String, Vec<UndoStep>>>,
}

/// What a checked request becomes in the open profile.
struct Plan {
    key: InputKey,
    /// The binding's behaviour and its virtual button (a hat direction, an axis as a button).
    behavior: InputType,
    virtual_button: Option<Element>,
    preview: PreviewAnswer,
    /// vJoy outputs to select: (vjoy, kind, id).
    ticks: Vec<(u32, Kind, u32)>,
}

impl Applier {
    pub(crate) fn new(world: ApplyWorld) -> Self {
        Self {
            world,
            undo: Mutex::default(),
        }
    }

    /// `previewBindings`: what the control does now, what will be added and selected.
    pub(crate) fn preview(&self, plugin: &str, request_json: &str) -> PreviewAnswer {
        let request = match self.check(plugin, request_json) {
            Ok(request) => request,
            Err(reason) => return PreviewAnswer::refused(&reason),
        };
        let mut answer = PreviewAnswer::refused(NO_PROFILE);
        self.world.open.with(&mut |model| {
            if let Some(model) = model {
                answer = match self.plan(model, &request) {
                    Ok(plan) => plan.preview,
                    Err(reason) => PreviewAnswer::refused(&reason),
                };
            }
        });
        answer
    }

    /// `addBindings`: makes the binding; Undo can take it back.
    pub(crate) fn add(&self, plugin: &str, request_json: &str) -> AddAnswer {
        let refused = |reason: &str| AddAnswer {
            preview: PreviewAnswer::refused(reason),
            undo: false,
        };
        let request = match self.check(plugin, request_json) {
            Ok(request) => request,
            Err(reason) => return refused(&reason),
        };
        // What each new box's template reads, asked before the profile is lent (R7, L5).
        let envs = self.envs(&request);
        let mut outcome: Result<(Plan, UndoStep), String> = Err(NO_PROFILE.to_owned());
        self.world.open.with(&mut |model| {
            if let Some(model) = model {
                outcome = self.plan(model, &request).and_then(|plan| {
                    let boxes = self.world.boxes.as_ref();
                    let (made, change) =
                        model.capture_change(|m| make(m, &request, &plan, &envs, boxes));
                    if let Err(reason) = made {
                        // Half a binding is never left behind.
                        if let Err(refusal) = model.play_change(&change, true) {
                            ::log::warn!(target: "system", "Plugin: a refused add was not put back: {refusal}");
                        }
                        return Err(reason);
                    }
                    let step = UndoStep {
                        profile: model.id(),
                        change,
                    };
                    Ok((plan, step))
                });
            }
        });
        let (plan, step) = match outcome {
            Ok(done) => done,
            Err(reason) => return refused(&reason),
        };
        // The module files are written with the profile let go.
        for (vjoy, kind, id) in &plan.ticks {
            if !self.world.claims.claim(*vjoy, *kind, *id) {
                ::log::warn!(
                    target: "system",
                    "Plugin {plugin}: vJoy {vjoy} {} {id} could not be selected in its output module",
                    kind.name()
                );
            }
        }
        self.world.open.announce();
        {
            let mut undo = lock(&self.undo);
            let steps = undo.entry(plugin.to_owned()).or_default();
            steps.push(step);
            if steps.len() > UNDO_STEPS {
                steps.remove(0);
            }
        }
        ::log::info!(
            target: "system",
            "Plugin {plugin}: added {} to {} in {}",
            plan.preview.will_add.join(", "),
            plan.key.descriptor(),
            plan.key.mode
        );
        AddAnswer {
            preview: plan.preview,
            undo: true,
        }
    }

    /// True when the plugin has a change Undo can take back in the open profile.
    pub(crate) fn can_undo(&self, plugin: &str) -> bool {
        let last = lock(&self.undo)
            .get(plugin)
            .and_then(|s| s.last())
            .map(|s| s.profile);
        let Some(profile) = last else {
            return false;
        };
        let mut same = false;
        self.world.open.with(&mut |model| {
            same = model.is_some_and(|m| m.id() == profile);
        });
        same
    }

    /// `undo`: the plugin's last change is taken back. `{ok, text}`.
    pub(crate) fn undo(&self, plugin: &str) -> Value {
        let popped = lock(&self.undo).get_mut(plugin).and_then(Vec::pop);
        let Some(mut step) = popped else {
            return json!({"ok": false, "text": NOTHING_TO_UNDO});
        };
        let mut outcome: Result<(), String> = Err(NO_PROFILE.to_owned());
        let mut refused = false;
        self.world.open.with(&mut |model| {
            let Some(model) = model else { return };
            outcome = if model.id() != step.profile {
                Err(OTHER_PROFILE.to_owned())
            } else if model.edits_locked() {
                Err(RUNNING.to_owned())
            } else if model.settings_have_edits() {
                Err(PANE_OPEN.to_owned())
            } else {
                model
                    .play_journal_change(&mut step.change, true)
                    .map_err(|refusal| {
                        refused = true;
                        refusal.0
                    })
            };
        });
        match outcome {
            Ok(()) => {
                self.world.open.announce();
                json!({"ok": true, "text": "The plugin's last change was taken back."})
            }
            Err(text) => {
                // 05 S39: the one rule of the lists (`api_journal::step_stays`): a refused
                // put-back stays too, as while running or while a dialog holds edits.
                if crate::api_journal::step_stays(&text, refused) {
                    lock(&self.undo)
                        .entry(plugin.to_owned())
                        .or_default()
                        .push(step);
                }
                json!({"ok": false, "text": text})
            }
        }
    }

    /// The open profile changed to another one: the Undo steps of the old one go.
    pub(crate) fn forget_other_profiles(&self) {
        let mut current = None;
        self.world
            .open
            .with(&mut |model| current = model.map(|m| m.id()));
        let mut undo = lock(&self.undo);
        for steps in undo.values_mut() {
            steps.retain(|s| Some(s.profile) == current);
        }
    }

    /// `linkedBindings`: the bindings of the open profile whose start links to this plugin.
    pub(crate) fn linked(&self, plugin: &str) -> Value {
        let mut out: Vec<Value> = Vec::new();
        self.world.open.with(&mut |model| {
            if let Some(model) = model {
                out = linked_bindings(model, plugin);
            }
        });
        Value::Array(out)
    }

    /// `controlTargets` (G7): the vJoy inputs a heard control sends to in `mode` ("" = the one
    /// shown, else the profile's first), through the boxes its starts' connections reach. Read
    /// only: it works while the profile runs and with a settings dialog open. A mode with no binding for the control takes its parent's, as the
    /// engine does (`wiring`'s lookup: per input, the nearest mode in `mode_chain` that has
    /// one); `fromMode` names the mode that supplied it.
    /// `{ok, mode, fromMode, targets: [{vjoy, kind, id, direction?, buttonEnd?}]}` or
    /// `{ok: false, refused}`.
    pub(crate) fn targets(&self, control_json: &str, mode: &str) -> Value {
        let control: Value = match serde_json::from_str(control_json) {
            Ok(v) => v,
            Err(_) => return json!({"ok": false, "refused": "The control could not be read."}),
        };
        let kind = match control.get("kind").and_then(Value::as_str) {
            Some("button") => InputType::JoystickButton,
            Some("axis") => InputType::JoystickAxis,
            Some("hat") => InputType::JoystickHat,
            _ => return json!({"ok": false, "refused": "That is not a joystick control."}),
        };
        let device = control
            .get("device")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_owned();
        let id = control.get("id").and_then(Value::as_i64).unwrap_or(0);
        let direction = control
            .get("direction")
            .and_then(Value::as_str)
            .map(str::to_owned);
        let mut answer = json!({"ok": false, "refused": NO_PROFILE});
        self.world.open.with(&mut |model| {
            let Some(model) = model else { return };
            let mode = Some(mode.to_owned())
                .filter(|m| !m.is_empty())
                .or_else(|| (self.world.current_mode)())
                .filter(|m| !m.is_empty())
                .unwrap_or_else(|| model.first_mode());
            if !model.mode_exists(&mode) {
                answer = json!({
                    "ok": false,
                    "refused": format!("The profile has no mode \"{mode}\"."),
                });
                return;
            }
            let chain: Vec<String> = model
                .document()
                .mode_chain(&mode)
                .into_iter()
                .map(str::to_owned)
                .collect();
            let graph = FlowGraph::of(model.document());
            let mut found: Option<(String, Vec<Value>)> = None;
            for name in &chain {
                let key = InputKey::new(&device, kind, id, name);
                let Some(input) = model.input(&key) else {
                    continue;
                };
                if input.bindings.is_empty() {
                    continue;
                }
                let mut targets: Vec<Value> = Vec::new();
                for binding in &input.bindings {
                    // One direction of a hat: only its own bindings (and a whole-hat one).
                    let own = binding
                        .virtual_button
                        .as_ref()
                        .and_then(|vb| vb.child("hat-direction"))
                        .and_then(Element::text);
                    if let (Some(want), Some(own)) = (&direction, &own) {
                        if want != own {
                            continue;
                        }
                    }
                    for action in reached_boxes_in(&graph, model.document(), &binding.id) {
                        let Some(target) = action_json(action) else {
                            continue;
                        };
                        // A Map to vJoy with no device is not a target (a broken action).
                        if target["type"] != "map-to-vjoy" || target["vjoy"] == 0 {
                            continue;
                        }
                        let mut target = target;
                        if let Some(map) = target.as_object_mut() {
                            map.remove("type");
                        }
                        if !targets.contains(&target) {
                            targets.push(target);
                        }
                    }
                }
                found = Some((name.clone(), targets));
                break;
            }
            let (from, targets) = found.unwrap_or_else(|| (mode.clone(), Vec::new()));
            answer = json!({"ok": true, "mode": mode, "fromMode": from, "targets": targets});
        });
        answer
    }

    /// `findUses` (G8): the plugin's bindings linked to `command`, with the handle Go to
    /// Binding takes. `{ok, bindings: [{device, input, mode, bindingIndex, inputType,
    /// inputId, note, actions}]}`.
    pub(crate) fn uses(&self, plugin: &str, command: &str) -> Value {
        let rows: Vec<Value> = match self.linked(plugin) {
            Value::Array(rows) => rows
                .into_iter()
                .filter(|r| r["link"]["command"] == command)
                .map(|mut r| {
                    if let Some(map) = r.as_object_mut() {
                        let device = map["input"]["device"].clone();
                        map.insert("device".into(), device);
                    }
                    r
                })
                .collect(),
            _ => Vec::new(),
        };
        json!({"ok": true, "bindings": rows})
    }

    /// `removeBindings` (G8): takes away every binding of the open profile linked to
    /// `command` of this plugin (never the user's own); Undo puts them back. The checks are
    /// `add`'s. `{ok, text, removed, undo}`.
    pub(crate) fn remove(&self, plugin: &str, command: &str) -> Value {
        let refused = |text: &str| json!({"ok": false, "text": text, "removed": 0, "undo": false});
        let mut outcome: Result<(usize, UndoStep), String> = Err(NO_PROFILE.to_owned());
        self.world.open.with(&mut |model| {
            let Some(model) = model else { return };
            outcome = remove_linked(model, plugin, command);
        });
        let (removed, step) = match outcome {
            Ok(done) => done,
            Err(text) => return refused(&text),
        };
        self.world.open.announce();
        {
            let mut undo = lock(&self.undo);
            let steps = undo.entry(plugin.to_owned()).or_default();
            steps.push(step);
            if steps.len() > UNDO_STEPS {
                steps.remove(0);
            }
        }
        ::log::info!(target: "system", "Plugin {plugin}: removed {removed} binding(s) of {command}");
        json!({
            "ok": true,
            "text": format!("Removed {removed} binding{}.", if removed == 1 { "" } else { "s" }),
            "removed": removed,
            "undo": true,
        })
    }

    /// The request read and checked, and the refusals that need no profile.
    fn check(&self, plugin: &str, request_json: &str) -> Result<BindingRequest, String> {
        let request = BindingRequest::parse(request_json)?;
        if request.link.plugin != plugin {
            return Err("A plugin can only make bindings linked to itself.".to_owned());
        }
        Ok(request)
    }

    /// What the request becomes in this profile; Err is the refusal.
    fn plan(&self, model: &ProfileModel, request: &BindingRequest) -> Result<Plan, String> {
        if model.edits_locked() {
            return Err(RUNNING.to_owned());
        }
        if model.settings_have_edits() {
            return Err(PANE_OPEN.to_owned());
        }
        let key = request_key(request, model, &self.world);
        if !model.mode_exists(&key.mode) {
            return Err(format!("The profile has no mode \"{}\".", key.mode));
        }
        let (behavior, virtual_button) = behavior_of(request)?;
        let mut will_add = Vec::new();
        let mut will_select = Vec::new();
        let mut ticks = Vec::new();
        for action in &request.actions {
            will_add.push(self.action_text(action));
            if let ActionRequest::MapToVjoy { vjoy, kind, id, .. } = action {
                let (vjoy, kind) = (u32::from(*vjoy), kind_of(*kind));
                match self.world.claims.claimed(vjoy, kind, *id) {
                    None => {
                        return Err(format!(
                        "vJoy {vjoy} is not set up as an output. Set it up first, then try again."
                    ))
                    }
                    Some(false) => {
                        will_select.push(output_text(vjoy, kind, *id));
                        ticks.push((vjoy, kind, *id));
                    }
                    Some(true) => {}
                }
            }
        }
        let now = does_now(model, &key);
        Ok(Plan {
            key,
            behavior,
            virtual_button,
            preview: PreviewAnswer {
                ok: true,
                now,
                will_add,
                will_select,
                refused: String::new(),
            },
            ticks,
        })
    }

    /// Each action's new box env (`NewBoxes::env` for its kind and the binding's Treat as); a Map
    /// to vJoy names the vJoy and output the request asks for, so its template can be made.
    fn envs(&self, request: &BindingRequest) -> Vec<CreateEnv> {
        let input = behavior_of(request).map_or(InputType::JoystickButton, |(b, _)| b);
        request
            .actions
            .iter()
            .map(|action| match action {
                ActionRequest::MapToKeyboard { .. } => {
                    self.world.boxes.env("map-to-keyboard", input)
                }
                ActionRequest::MapToVjoy { vjoy, id, .. } => CreateEnv {
                    vjoy_first: Some((i64::from(*vjoy), Some(i64::from(*id)))),
                    ..self.world.boxes.env("map-to-vjoy", input)
                },
            })
            .collect()
    }

    /// "Map to Keyboard: Left Control + L", "Map to vJoy: vJoy 1 Hat 1 North-East".
    fn action_text(&self, action: &ActionRequest) -> String {
        match action {
            ActionRequest::MapToKeyboard { keys } => {
                let names: Vec<String> = keys
                    .iter()
                    .map(|k| (self.world.key_name)(k.scan_code, k.extended))
                    .collect();
                format!("Map to Keyboard: {}", names.join(" + "))
            }
            ActionRequest::MapToVjoy {
                vjoy,
                kind,
                id,
                direction,
                button_end,
            } => {
                let mut text = format!(
                    "Map to vJoy: {}",
                    output_text(u32::from(*vjoy), kind_of(*kind), *id)
                );
                if let Some(direction) = direction {
                    text.push(' ');
                    text.push_str(&direction_text(*direction));
                }
                if let Some(end) = button_end {
                    text.push_str(match end {
                        ButtonEnd::Upper => ", upper end",
                        ButtonEnd::Lower => ", lower end",
                    });
                }
                text
            }
        }
    }
}

/// The input key of a request: its mode, else the one shown, else the profile's first.
fn request_key(request: &BindingRequest, model: &ProfileModel, world: &ApplyWorld) -> InputKey {
    let mode = request
        .mode
        .clone()
        .or_else(|| (world.current_mode)())
        .filter(|m| !m.is_empty())
        .unwrap_or_else(|| model.first_mode());
    InputKey::new(
        &request.input.device,
        input_type_of(request.input.kind),
        i64::from(request.input.id),
        &mode,
    )
}

fn input_type_of(kind: ControlKind) -> InputType {
    match kind {
        ControlKind::Button => InputType::JoystickButton,
        ControlKind::Axis => InputType::JoystickAxis,
        ControlKind::Hat => InputType::JoystickHat,
    }
}

fn kind_of(kind: ControlKind) -> Kind {
    match kind {
        ControlKind::Button => Kind::Button,
        ControlKind::Axis => Kind::Axis,
        ControlKind::Hat => Kind::Hat,
    }
}

/// "vJoy 1 Button 5".
fn output_text(vjoy: u32, kind: Kind, id: u32) -> String {
    let word = match kind {
        Kind::Button => "Button",
        Kind::Axis => "Axis",
        Kind::Hat => "Hat",
        Kind::Key => "Key",
    };
    format!("vJoy {vjoy} {word} {id}")
}

/// "North-East".
fn direction_text(direction: HatDirection) -> String {
    direction
        .name()
        .split('-')
        .map(|part| {
            let mut chars = part.chars();
            chars
                .next()
                .map(|c| c.to_uppercase().chain(chars).collect::<String>())
                .unwrap_or_default()
        })
        .collect::<Vec<_>>()
        .join("-")
}

/// True when an action needs the input to work as a button.
fn needs_button(action: &ActionRequest) -> bool {
    match action {
        ActionRequest::MapToKeyboard { .. } => true,
        ActionRequest::MapToVjoy {
            kind,
            direction,
            button_end,
            ..
        } => match kind {
            ControlKind::Button => true,
            ControlKind::Hat => direction.is_some(),
            ControlKind::Axis => button_end.is_some(),
        },
    }
}

/// The binding's behaviour and virtual button for the request's input and actions; Err when
/// the actions don't fit the input.
fn behavior_of(request: &BindingRequest) -> Result<(InputType, Option<Element>), String> {
    let as_button = request.actions.iter().any(needs_button);
    match request.input.kind {
        ControlKind::Button => {
            if request.actions.iter().any(|a| {
                matches!(
                    a,
                    ActionRequest::MapToVjoy {
                        kind: ControlKind::Hat | ControlKind::Axis,
                        ..
                    }
                ) && !needs_button(a)
            }) {
                return Err("A button can drive a vJoy hat only with a direction, and a vJoy axis only with an end.".to_owned());
            }
            Ok((InputType::JoystickButton, None))
        }
        ControlKind::Hat => match request.input.direction {
            Some(direction) => {
                let mut vb = Element::new("virtual-button");
                vb.children.push(Node::Element(Element::with_text(
                    "hat-direction",
                    direction.name(),
                )));
                if request.actions.iter().any(|a| !needs_button(a)) {
                    return Err("One direction of a hat works as a button: it can't drive a whole hat or axis.".to_owned());
                }
                Ok((InputType::JoystickButton, Some(vb)))
            }
            None => {
                let whole_hat = request.actions.iter().all(|a| {
                    matches!(
                        a,
                        ActionRequest::MapToVjoy {
                            kind: ControlKind::Hat,
                            direction: None,
                            ..
                        }
                    )
                });
                if whole_hat {
                    Ok((InputType::JoystickHat, None))
                } else {
                    Err("Pick one direction of the hat for this.".to_owned())
                }
            }
        },
        ControlKind::Axis => {
            if as_button {
                if request.actions.iter().any(|a| !needs_button(a)) {
                    return Err(
                        "An axis can't work as a button and as an axis in one binding.".to_owned(),
                    );
                }
                Ok((
                    InputType::JoystickButton,
                    default_virtual_button(InputType::JoystickAxis),
                ))
            } else {
                let whole_axis = request.actions.iter().all(|a| {
                    matches!(
                        a,
                        ActionRequest::MapToVjoy {
                            kind: ControlKind::Axis,
                            ..
                        }
                    )
                });
                if whole_axis {
                    Ok((InputType::JoystickAxis, None))
                } else {
                    Err("An axis can only drive a vJoy axis.".to_owned())
                }
            }
        }
    }
}

/// What the control does now in that mode: each binding's Note, else the names of the boxes
/// it reaches.
fn does_now(model: &ProfileModel, key: &InputKey) -> String {
    let Some(input) = model.input(key) else {
        return String::new();
    };
    let graph = FlowGraph::of(model.document());
    let parts: Vec<String> = input
        .bindings
        .iter()
        .map(|binding| {
            let note = binding_note(Some(binding));
            let names: Vec<String> = reached_boxes_in(&graph, model.document(), &binding.id)
                .iter()
                .map(|a| shown_name(a.attribute("type").unwrap_or_default()))
                .collect();
            let names = if names.is_empty() {
                "No actions".to_owned()
            } else {
                names.join(", ")
            };
            if note.is_empty() {
                names
            } else {
                format!("{note} ({names})")
            }
        })
        .collect();
    parts.join("; ")
}

/// Makes the binding in the model (the profile's lock is held by the caller, the change is
/// captured by `add`), through the one binding builder the control API's `bindings.add` uses
/// too: each box gets its own start, then the request's settings (L5).
fn make(
    model: &mut ProfileModel,
    request: &BindingRequest,
    plan: &Plan,
    envs: &[CreateEnv],
    boxes: &dyn NewBoxes,
) -> Result<(), String> {
    let mut actions = Vec::new();
    for (action, env) in request.actions.iter().zip(envs) {
        let env = env.clone();
        actions.push(match action {
            ActionRequest::MapToKeyboard { keys } => {
                let keys: Vec<(u16, bool)> =
                    keys.iter().map(|k| (k.scan_code, k.extended)).collect();
                NewAction {
                    tag: "map-to-keyboard".to_owned(),
                    env,
                    fill: Box::new(move |a: &mut Element| write_keys(a, &keys)),
                }
            }
            ActionRequest::MapToVjoy {
                vjoy,
                kind,
                id,
                direction,
                button_end,
            } => {
                let (vjoy, kind, id, direction, button_end) =
                    (*vjoy, *kind, *id, *direction, *button_end);
                NewAction {
                    tag: "map-to-vjoy".to_owned(),
                    env,
                    fill: Box::new(move |a: &mut Element| {
                        set_property(a, "vjoy-device-id", "int", &vjoy.to_string());
                        set_property(a, "vjoy-input-id", "int", &id.to_string());
                        set_property(
                            a,
                            "vjoy-input-type",
                            "input_type",
                            input_type_of(kind).name(),
                        );
                        for name in ["button-inverted", "axis-mode", "axis-scaling"] {
                            drop_property(a, name);
                        }
                        match kind {
                            ControlKind::Button => {
                                set_property(a, "button-inverted", "bool", "False");
                            }
                            ControlKind::Axis => {
                                set_property(a, "axis-mode", "axis_mode", "absolute");
                                set_property(a, "axis-scaling", "float", "1.0");
                                if let Some(end) = button_end {
                                    set_property(a, BUTTON_END_PROPERTY, "string", end.name());
                                }
                            }
                            ControlKind::Hat => {
                                if let Some(direction) = direction {
                                    set_property(
                                        a,
                                        HAT_DIRECTION_PROPERTY,
                                        "string",
                                        direction.name(),
                                    );
                                }
                            }
                        }
                    }),
                }
            }
        });
    }
    build(
        model,
        NewBinding {
            key: plan.key.clone(),
            behavior: plan.behavior,
            virtual_button: plan.virtual_button.clone(),
            replace: request.replace,
            actions,
            note: request.note.clone(),
            plugin_command: Some(request.link.property_value()),
        },
        boxes,
    )
    .map(|_| ())
    .map_err(|refusal| refusal.0)
}

/// The link a start was made from, when it is a plugin's.
fn link_of(binding: &Binding) -> Option<Link> {
    binding
        .plugin_command
        .as_deref()
        .and_then(Link::from_property)
}

/// The linked bindings of `command` taken out of the model (`remove_start`: with the boxes
/// only they reach), with the step that puts them back.
fn remove_linked(
    model: &mut ProfileModel,
    plugin: &str,
    command: &str,
) -> Result<(usize, UndoStep), String> {
    if model.edits_locked() {
        return Err(RUNNING.to_owned());
    }
    if model.settings_have_edits() {
        return Err(PANE_OPEN.to_owned());
    }
    // The starts, found first: nothing is changed while the model is read.
    let found: Vec<String> = model
        .inputs()
        .flat_map(|input| input.bindings.iter())
        .filter(|b| link_of(b).is_some_and(|l| l.plugin == plugin && l.command == command))
        .map(|b| b.id.clone())
        .collect();
    if found.is_empty() {
        return Err("Nothing in this profile is linked to that command.".to_owned());
    }
    let (removed, change) = model.capture_change(|m| {
        found
            .iter()
            .try_for_each(|start| m.remove_start(start))
            .map(|()| found.len())
    });
    match removed {
        Ok(removed) => Ok((
            removed,
            UndoStep {
                profile: model.id(),
                change,
            },
        )),
        Err(refusal) => {
            // Half a removal is never left behind.
            if let Err(not) = model.play_change(&change, true) {
                ::log::warn!(target: "system", "Plugin: a refused removal was not put back: {not}");
            }
            Err(refusal.0)
        }
    }
}

/// The bindings whose start links to `plugin`, as `linkedBindings` lists them: each with the
/// boxes its start reaches.
fn linked_bindings(model: &ProfileModel, plugin: &str) -> Vec<Value> {
    let graph = FlowGraph::of(model.document());
    let mut out = Vec::new();
    for input in model.inputs() {
        for (binding_index, binding) in input.bindings.iter().enumerate() {
            let Some(link) = link_of(binding) else {
                continue;
            };
            if link.plugin != plugin {
                continue;
            }
            let key = InputKey::of(input);
            let mut input_json = Map::new();
            input_json.insert("device".into(), json!(input.device_id));
            input_json.insert("kind".into(), json!(control_name(key.input_type)));
            input_json.insert("id".into(), json!(key.input_id));
            let direction = binding
                .virtual_button
                .as_ref()
                .and_then(|vb| vb.child("hat-direction"))
                .and_then(Element::text);
            if let (Some(direction), InputType::JoystickHat) = (direction, key.input_type) {
                input_json.insert("direction".into(), json!(direction));
            }
            let actions: Vec<Value> = reached_boxes_in(&graph, model.document(), &binding.id)
                .into_iter()
                .filter_map(action_json)
                .collect();
            out.push(json!({
                "link": {"plugin": link.plugin, "command": link.command},
                "input": Value::Object(input_json),
                "mode": input.mode,
                "bindingIndex": binding_index,
                "inputType": type_number(key.input_type),
                "inputId": key.input_id,
                "note": binding_note(Some(binding)),
                "actions": actions,
            }));
        }
    }
    out
}

fn control_name(kind: InputType) -> &'static str {
    match kind {
        InputType::JoystickAxis => "axis",
        InputType::JoystickHat => "hat",
        _ => "button",
    }
}

/// An action in the binding request's form; None for a type a plugin doesn't ask for.
fn action_json(action: &Element) -> Option<Value> {
    match action.attribute("type")? {
        "map-to-keyboard" => {
            let keys: Vec<Value> = action
                .elements()
                .filter(|e| e.tag == "input")
                .map(|input| {
                    let scan = property_text(input, "scan-code")
                        .and_then(|t| t.trim().parse::<u32>().ok())
                        .unwrap_or(0);
                    let extended = property_text(input, "is-extended")
                        .is_some_and(|t| t.trim().eq_ignore_ascii_case("true"));
                    json!({"scanCode": scan, "extended": extended})
                })
                .collect();
            Some(json!({"type": "map-to-keyboard", "keys": keys}))
        }
        "map-to-vjoy" => {
            let number = |name: &str| {
                property_text(action, name)
                    .and_then(|t| t.trim().parse::<u32>().ok())
                    .unwrap_or(0)
            };
            let mut out = Map::new();
            out.insert("type".into(), json!("map-to-vjoy"));
            out.insert("vjoy".into(), json!(number("vjoy-device-id")));
            let kind = property_text(action, "vjoy-input-type").unwrap_or_default();
            let kind = InputType::from_name(kind.trim()).map_or("button", control_name);
            out.insert("kind".into(), json!(kind));
            out.insert("id".into(), json!(number("vjoy-input-id")));
            if let Some(d) = property_text(action, HAT_DIRECTION_PROPERTY) {
                out.insert("direction".into(), json!(d));
            }
            if let Some(e) = property_text(action, BUTTON_END_PROPERTY) {
                out.insert("buttonEnd".into(), json!(e));
            }
            Some(Value::Object(out))
        }
        _ => None,
    }
}
