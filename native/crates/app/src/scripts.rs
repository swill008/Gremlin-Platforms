// SPDX-License-Identifier: GPL-3.0-only

//! The profile's user scripts in a Run (Python `gremlin/user_script.py` + `CodeRunner.
//! _setup_user_scripts` / `_start`): each `<script>` of the profile is loaded through
//! `gremlin_scripting` with the values saved in its `<variable>` nodes, the callbacks it
//! registered become bindings of the Run's wiring (the right device, input and mode), and its
//! `@periodic` functions run on the Run's timers.
//!
//! How a callback reaches the wiring: the wiring is built from a profile, so each callback
//! becomes one extra `<input>` of a copy of the profile whose root action is a library action
//! of the type [`ACTION_TAG`]. That action asks the Run's [`ScriptRun`] (set before the wiring
//! is built, as builders are plain functions) to call the callback on the input thread.
//!
//! Scripts load one at a time (`services::CURRENT` in the scripting crate is one value per
//! process, RUST-SCRIPT-CURRENT-HOST).

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use gremlin_core::clock::Clock;
use gremlin_core::event::{
    Event, HatDirection, InputId, InputType, InputValue, Value, UUID_KEYBOARD, UUID_LOGICAL_DEVICE,
};
use gremlin_core::keys::{KeyLayout, KeyTables};
use gremlin_core::modules::{Kind, OutputModule, VJoyDevices};
use gremlin_core::output::{VJoyWrite, VJoyWriter};
use gremlin_core::profile_xml::{Binding, Element, Input, Profile};
use gremlin_core::run_scope::AtStop;
use gremlin_core::sync::lock;
use gremlin_core::wiring::{
    property_text, Action, ActionContext, ActionFactory, BuildContext, ControlId, InputState,
    LogicalDevice, Request,
};
use gremlin_core::Result;
use gremlin_scripting::{
    CallbackInfo, Control, ControlValue, InputKind, NullOsc, ScriptApp, ScriptEvent, ScriptHost,
    ScriptIo, ScriptServices, ScriptValue, SHORTEST_INTERVAL,
};

use crate::outputs::{AppInputs, VJoyOut};

/// The library action type of a script callback's binding.
pub const ACTION_TAG: &str = "script-callback";
/// The scripts folder below the user folder (Python `util.scripts_dir`).
const SCRIPTS_FOLDER: &str = "scripts";

// ---- The Run's scripts -------------------------------------------------------------------

struct Loaded {
    name: String,
    host: ScriptHost,
}

/// The scripts of one Run and what they asked of the program.
pub struct ScriptRun {
    scripts: Vec<Loaded>,
    /// Mode changes a callback asked for, handed to the wiring after the callback returns.
    requests: Arc<Mutex<Vec<Request>>>,
}

/// The Run's scripts, read by the builder of [`ACTION_TAG`] while the wiring is built.
static ACTIVE: Mutex<Option<Arc<ScriptRun>>> = Mutex::new(None);

/// Makes `run` the one the wiring builds against; `None` after Stop.
pub fn set_active(run: Option<Arc<ScriptRun>>) {
    *lock(&ACTIVE) = run;
}

/// Registers the callback action with the factory.
pub fn register(factory: &mut ActionFactory) {
    factory.register(ACTION_TAG, build_action);
}

/// One periodic callback to schedule at Run start.
pub struct PeriodicSpec {
    script: usize,
    id: usize,
    name: String,
    interval: f64,
}

/// What loading the profile's scripts gave: the Run's scripts, the profile to build the
/// wiring from (the callbacks added as bindings) and the periodic callbacks.
pub struct Loading {
    pub run: Arc<ScriptRun>,
    pub profile: Profile,
    pub periodics: Vec<PeriodicSpec>,
}

/// What the scripts need of the program.
pub struct LoadWith {
    pub user_folder: PathBuf,
    pub clock: Arc<dyn Clock>,
    pub logical: LogicalDevice,
    pub layout: Arc<dyn KeyLayout + Send + Sync>,
    pub inputs: AppInputs,
    pub output: OutputModule,
    pub vjoy: VJoyOut,
}

/// Loads every script of `profile` one after the other (`_setup_user_scripts`): one that
/// can't load is logged and left out. The profile returned has the callbacks bound.
pub fn load(profile: &Profile, with: &LoadWith) -> Loading {
    let requests: Arc<Mutex<Vec<Request>>> = Arc::default();
    let tables = Arc::new(Mutex::new(KeyTables::new()));
    let io: Arc<dyn ScriptIo> = Arc::new(AppIo {
        inputs: Mutex::new(AppInputs {
            table: with.inputs.table.clone(),
            modules: with.inputs.modules.clone(),
            output: with.inputs.output.clone(),
        }),
        output: with.output.clone(),
        vjoy: with.vjoy.clone(),
        layout: Arc::clone(&with.layout),
        tables: Arc::clone(&tables),
    });
    let app: Arc<dyn ScriptApp> = Arc::new(AppRequests {
        requests: Arc::clone(&requests),
    });

    let specs = script_specs(profile, &with.user_folder);
    // The first load starts Python with these folders on `sys.path` (later loads can't add
    // theirs: RUST-SCRIPT-SYS-PATH).
    let folders: Vec<PathBuf> = specs
        .iter()
        .filter_map(|s| s.path.parent().map(Path::to_path_buf))
        .collect();

    let mut scripts: Vec<Loaded> = Vec::new();
    let mut out = profile.clone();
    let mut periodics = Vec::new();
    for spec in &specs {
        let mut values = HashMap::new();
        for node in spec.node.elements().filter(|e| e.tag == "variable") {
            if let Some((name, value)) = saved_value(node, with, &tables) {
                values.insert(name, value);
            }
        }
        let services = ScriptServices {
            io: Arc::clone(&io),
            osc: Arc::new(NullOsc),
            app: Arc::clone(&app),
            key_layout: Arc::clone(&with.layout),
            key_tables: Arc::clone(&tables),
            clock: Arc::clone(&with.clock),
            saved_values: values,
            ..ScriptServices::default()
        };
        let host = match ScriptHost::load_services(&spec.path, &folders, services) {
            Ok(host) => host,
            Err(error) => {
                log::warn!(target: "system", "Script '{}' not run: {error}", spec.name);
                continue;
            }
        };
        let index = scripts.len();
        bind_callbacks(&mut out, &host, index, spec, with, &tables, &mut periodics);
        scripts.push(Loaded {
            name: spec.name.clone(),
            host,
        });
    }
    Loading {
        run: Arc::new(ScriptRun { scripts, requests }),
        profile: out,
        periodics,
    }
}

struct Spec<'a> {
    name: String,
    path: PathBuf,
    node: &'a Element,
}

/// The scripts of the profile in Python's order (path, then name).
fn script_specs<'a>(profile: &'a Profile, user_folder: &Path) -> Vec<Spec<'a>> {
    let mut specs: Vec<Spec<'a>> = profile
        .scripts
        .elements()
        .filter(|e| e.tag == "script")
        .filter_map(|node| {
            let text = property_text(node, "path")?;
            let path = Path::new(&text);
            let path = if path.is_absolute() {
                path.to_path_buf()
            } else {
                user_folder.join(SCRIPTS_FOLDER).join(path)
            };
            Some(Spec {
                name: property_text(node, "name").unwrap_or_default(),
                path,
                node,
            })
        })
        .collect();
    specs.sort_by(|a, b| (&a.path, &a.name).cmp(&(&b.path, &b.name)));
    specs
}

// ---- Saved values ------------------------------------------------------------------------

/// Python's `InputType` member for a profile's input type name.
fn member_name(type_name: &str) -> Option<&'static str> {
    Some(match InputType::from_name(type_name).ok()? {
        InputType::JoystickAxis => "JoystickAxis",
        InputType::JoystickButton => "JoystickButton",
        InputType::JoystickHat => "JoystickHat",
        InputType::Keyboard => "Keyboard",
        InputType::Mouse => "Mouse",
        InputType::VirtualButton => "VirtualButton",
        InputType::Invalid => "Invalid",
    })
}

fn input_type_of_member(member: &str) -> Option<InputType> {
    Some(match member {
        "JoystickAxis" => InputType::JoystickAxis,
        "JoystickButton" => InputType::JoystickButton,
        "JoystickHat" => InputType::JoystickHat,
        _ => return None,
    })
}

fn flag(text: &str) -> bool {
    text.trim() == "True"
}

/// One `<variable>` node as the script value `Script._apply_saved` would give its variable.
fn saved_value(
    node: &Element,
    with: &LoadWith,
    tables: &Arc<Mutex<KeyTables>>,
) -> Option<(String, ScriptValue)> {
    let name = property_text(node, "name")?;
    let text = |key: &str| property_text(node, key);
    let int = |key: &str| text(key).and_then(|t| t.trim().parse::<i64>().ok());
    let kind = node.attribute("type").unwrap_or_default();
    let value = match kind {
        "bool" => ScriptValue::Bool(flag(&text("value")?)),
        "int" => ScriptValue::Int(int("value")?),
        "float" => {
            let raw = text("value")?;
            ScriptValue::Float(gremlin_core::profile_xml::parse_py_float(&raw)?)
        }
        "string" => ScriptValue::Text(text("value")?),
        "mode" => ScriptValue::Mode(text("value")?),
        "physical-input" => ScriptValue::Physical {
            device_guid: text("device-guid")?,
            input_type: member_name(&text("input-type")?)?.to_owned(),
            input_id: int("input-id")?,
        },
        "vjoy" => ScriptValue::VJoy {
            vjoy_id: int("vjoy-id")?,
            input_type: member_name(&text("input-type")?)?.to_owned(),
            input_id: int("input-id")?,
        },
        "keyboard" => {
            let (scan, extended) = (int("scan-code")?, flag(&text("is-extended")?));
            let key = lock(tables)
                .key_from_code(&*with.layout, u32::try_from(scan).ok()?, extended)
                .map_err(|e| log::warn!(target: "system", "Script variable {name}: {e}"))
                .ok()?;
            ScriptValue::Keyboard {
                name: key.name().to_owned(),
                scan_code: scan,
                is_extended: extended,
                virtual_code: i64::from(key.virtual_code()),
            }
        }
        "logical-device" => {
            let input_type = InputType::from_name(&text("input-type")?).ok()?;
            let id = u32::try_from(int("input-id")?).ok()?;
            let uid = node.attribute("uid").unwrap_or_default();
            // A saved uid the Logical Device doesn't have stays: the control is missing.
            let found = with.logical.resolve(uid, input_type, id);
            let uid = match found {
                Some((t, i)) => with
                    .logical
                    .controls()
                    .iter()
                    .find(|c| c.input_type == t && c.id == i)
                    .map(|c| c.uid.clone())
                    .unwrap_or_default(),
                None => uid.to_owned(),
            };
            ScriptValue::Uid(uid)
        }
        "osc-input" => ScriptValue::Uid(node.attribute("uid").unwrap_or_default().to_owned()),
        // A selection is saved as an index; the host takes the option's text and the options
        // are known only to the script (RUST-SCRIPT-SELECTION-INDEX).
        _ => {
            log::warn!(
                target: "system",
                "Script variable {name} ({kind}): its saved value is not applied"
            );
            return None;
        }
    };
    Some((name, value))
}

// ---- Callbacks as bindings ---------------------------------------------------------------

#[derive(Clone, Copy, PartialEq, Eq)]
enum Target {
    Input,
    Key,
}

fn action_id(script: usize, target: Target, id: usize) -> String {
    let letter = match target {
        Target::Input => 'i',
        Target::Key => 'k',
    };
    format!("script:{script}:{letter}:{id}")
}

fn parse_action_id(text: &str) -> Option<(usize, Target, usize)> {
    let mut parts = text.strip_prefix("script:")?.split(':');
    let script = parts.next()?.parse().ok()?;
    let target = match parts.next()? {
        "i" => Target::Input,
        "k" => Target::Key,
        _ => return None,
    };
    Some((script, target, parts.next()?.parse().ok()?))
}

/// Adds one binding of `profile` that runs the callback `id` of script `script`.
fn push_binding(
    profile: &mut Profile,
    action_id: String,
    device_id: &str,
    input_type: InputType,
    input_id: String,
    mode: &str,
) {
    let mut action = Element::new("action");
    action.set_attribute("id", &action_id);
    action.set_attribute("type", ACTION_TAG);
    profile.library.push(action);
    profile.inputs.push(Input {
        device_id: device_id.to_owned(),
        input_type: input_type.name().to_owned(),
        mode: mode.to_owned(),
        input_id,
        osc_uid: None,
        bindings: vec![Binding {
            root_action: action_id,
            behavior: input_type.name().to_owned(),
            virtual_button: None,
        }],
        action_name: String::new(),
    });
}

fn bind_callbacks(
    profile: &mut Profile,
    host: &ScriptHost,
    script: usize,
    spec: &Spec<'_>,
    with: &LoadWith,
    tables: &Arc<Mutex<KeyTables>>,
    periodics: &mut Vec<PeriodicSpec>,
) {
    for (id, info) in host.callbacks().iter().enumerate() {
        let Some((device, input_type, input_id)) = resolve_input(info, with) else {
            log::info!(
                target: "system",
                "Script '{}': callback on {} is not bound (no input chosen)",
                spec.name,
                info.variable
            );
            continue;
        };
        push_binding(
            profile,
            action_id(script, Target::Input, id),
            &device,
            input_type,
            input_id.to_string(),
            &info.mode,
        );
    }
    for (id, info) in host.key_callbacks().iter().enumerate() {
        let key = match info.scan_code {
            Some(scan) => u32::try_from(scan)
                .map_err(|e| e.to_string())
                .and_then(|scan| {
                    lock(tables)
                        .key_from_code(&*with.layout, scan, info.is_extended)
                        .map_err(|e| e.to_string())
                }),
            None => lock(tables)
                .key_from_name(&*with.layout, &info.key)
                .map_err(|e| e.to_string()),
        };
        let key = match key {
            Ok(key) => key,
            Err(error) => {
                log::warn!(
                    target: "system",
                    "Script '{}': key '{}' not bound: {error}",
                    spec.name,
                    info.key
                );
                continue;
            }
        };
        let number = key.scan_code() | if key.is_extended() { 0x100 } else { 0 };
        push_binding(
            profile,
            action_id(script, Target::Key, id),
            UUID_KEYBOARD,
            InputType::Keyboard,
            number.to_string(),
            &info.mode,
        );
    }
    for (id, info) in host.periodic_callbacks().iter().enumerate() {
        periodics.push(PeriodicSpec {
            script,
            id,
            name: info.name.clone(),
            interval: info.interval,
        });
    }
}

/// The device, input type and number a callback is bound to; `None` when it names none.
fn resolve_input(info: &CallbackInfo, with: &LoadWith) -> Option<(String, InputType, u32)> {
    match info.kind {
        InputKind::Physical => Some((
            info.device_guid.clone()?,
            input_type_of_member(&info.input_type)?,
            u32::try_from(info.input_id).ok()?,
        )),
        InputKind::LogicalDevice => {
            let uid = info.uid.as_deref()?;
            let (input_type, id) = with.logical.resolve(
                uid,
                input_type_of_member(&info.input_type)?,
                u32::try_from(info.input_id).ok()?,
            )?;
            Some((UUID_LOGICAL_DEVICE.to_owned(), input_type, id))
        }
        // OSC inputs come from OSC files, which test mode doesn't have: never bound.
        InputKind::Osc => None,
    }
}

// ---- The action --------------------------------------------------------------------------

struct CallbackAction {
    run: Arc<ScriptRun>,
    script: usize,
    target: Target,
    id: usize,
}

fn build_action(element: &Element, _: &BuildContext<'_>) -> Result<Option<Box<dyn Action>>> {
    let parsed = element.attribute("id").and_then(parse_action_id);
    let run = lock(&ACTIVE).clone();
    Ok(match (parsed, run) {
        (Some((script, target, id)), Some(run)) => Some(Box::new(CallbackAction {
            run,
            script,
            target,
            id,
        })),
        _ => None,
    })
}

/// The event as the script sees it (`gremlin.types.Event`); a hat's direction has no field
/// yet (RUST-SCRIPT-HAT-VALUE).
fn script_event(event: &Event) -> ScriptEvent {
    let (input_type, identifier) = match (event.event_type, event.identifier) {
        (InputType::JoystickAxis, InputId::Index(n)) => ("JoystickAxis", i64::from(n)),
        (InputType::JoystickButton, InputId::Index(n)) => ("JoystickButton", i64::from(n)),
        (InputType::JoystickHat, InputId::Index(n)) => ("JoystickHat", i64::from(n)),
        (
            _,
            InputId::Key {
                scan_code,
                extended,
            },
        ) => (
            "Keyboard",
            i64::from(scan_code | if extended { 0x100 } else { 0 }),
        ),
        (_, InputId::Index(n)) => ("JoystickButton", i64::from(n)),
    };
    let (value, is_pressed) = match event.value {
        InputValue::Axis(v) => (Some(v), None),
        InputValue::Button(b) => (None, Some(b)),
        InputValue::Hat(_) => (None, None),
    };
    ScriptEvent {
        input_type: input_type.to_owned(),
        identifier,
        mode: event.mode.clone(),
        value,
        is_pressed,
    }
}

impl ScriptRun {
    /// Hands what the callbacks asked for to the wiring.
    fn flush(&self, ctx: &ActionContext<'_>) {
        for request in std::mem::take(&mut *lock(&self.requests)) {
            ctx.request(request);
        }
    }

    fn name(&self, script: usize) -> &str {
        self.scripts.get(script).map_or("", |s| s.name.as_str())
    }
}

impl Action for CallbackAction {
    fn process(&mut self, event: &Event, _: &mut Value, ctx: &mut ActionContext<'_>) -> bool {
        let Some(loaded) = self.run.scripts.get(self.script) else {
            return false;
        };
        let script_event = script_event(event);
        let outcome = match self.target {
            Target::Input => loaded.host.call(self.id, &script_event),
            Target::Key => loaded.host.call_key(self.id, &script_event),
        };
        if let Err(error) = outcome {
            log::error!(target: "system", "Script '{}': {error}", loaded.name);
        }
        self.run.flush(ctx);
        true
    }
}

// ---- Periodic callbacks ------------------------------------------------------------------

/// Python's loop runs a callback only when its deadline is strictly before now
/// (`queue[0][0] < now`, user_script.py `_thread_loop`); the timers here fire at or after their
/// time, so each is set this much past the deadline.
const STRICTLY_AFTER: Duration = Duration::from_nanos(1);

/// Starts the periodic callbacks on the Run's timers (`periodic_registry.start`): each first
/// runs just after one interval from the start, and again one interval after it was due (not
/// sooner than now: a slow one is not caught up).
pub fn start_periodics(
    run: &Arc<ScriptRun>,
    periodics: &[PeriodicSpec],
    scope: &gremlin_core::run_scope::RunScope,
) {
    let now = scope.clock().monotonic();
    for spec in periodics {
        let interval = Duration::from_secs_f64(spec.interval.max(SHORTEST_INTERVAL));
        let (run, script, id) = (Arc::clone(run), spec.script, spec.id);
        let name = format!("script periodic {}", spec.name);
        let timer_name = name.clone();
        let deadline = now + interval;
        scope.timer(
            &name,
            interval + STRICTLY_AFTER,
            AtStop::Cancel,
            move |ctx| {
                fire(&run, script, id, &timer_name, interval, deadline, ctx);
            },
        );
    }
}

fn fire(
    run: &Arc<ScriptRun>,
    script: usize,
    id: usize,
    name: &str,
    interval: Duration,
    deadline: Duration,
    ctx: &mut ActionContext<'_>,
) {
    if let Some(loaded) = run.scripts.get(script) {
        if let Err(error) = loaded.host.call_periodic(id) {
            log::error!(
                target: "system",
                "Periodic callback of script '{}' raised an exception: {error}",
                run.name(script)
            );
        }
    }
    run.flush(ctx);
    let now = ctx.monotonic();
    let next = (deadline + interval).max(now);
    let (run, name_owned) = (Arc::clone(run), name.to_owned());
    ctx.timer(
        name,
        next.saturating_sub(now) + STRICTLY_AFTER,
        AtStop::Cancel,
        move |ctx| {
            fire(&run, script, id, &name_owned, interval, next, ctx);
        },
    );
}

// ---- What scripts reach ------------------------------------------------------------------

/// Mode changes from scripts (Python hands them to `mode_manager.on_input_thread`): queued,
/// and the wiring applies them once the callback returns.
struct AppRequests {
    requests: Arc<Mutex<Vec<Request>>>,
}

impl AppRequests {
    fn push(&self, request: Request) {
        lock(&self.requests).push(request);
    }
}

impl ScriptApp for AppRequests {
    fn switch_mode(&self, name: &str) {
        self.push(Request::SwitchMode(name.to_owned()));
    }
    fn previous_mode(&self) {
        self.push(Request::PreviousMode);
    }
    fn cycle_modes(&self, names: &[String]) {
        self.push(Request::CycleModes(names.to_vec()));
    }
    // Macro runs from scripts: not built (RUST-SCRIPT-MACRO-RUN); the trait's defaults drop
    // them.
}

/// vJoy writes through the output module, device reads from the input table.
struct AppIo {
    inputs: Mutex<AppInputs>,
    output: OutputModule,
    vjoy: VJoyOut,
    layout: Arc<dyn KeyLayout + Send + Sync>,
    tables: Arc<Mutex<KeyTables>>,
}

fn hat_of(x: i32, y: i32) -> HatDirection {
    i8::try_from(x)
        .ok()
        .zip(i8::try_from(y).ok())
        .and_then(|(x, y)| HatDirection::from_xy(x, y))
        .unwrap_or(HatDirection::Center)
}

fn control_value(value: InputValue) -> ControlValue {
    match value {
        InputValue::Axis(v) => ControlValue::Axis(v),
        InputValue::Button(b) => ControlValue::Button(b),
        InputValue::Hat(d) => {
            let (x, y) = d.xy();
            ControlValue::Hat(i32::from(x), i32::from(y))
        }
    }
}

impl ScriptIo for AppIo {
    fn vjoy_write(
        &self,
        vjoy_id: i64,
        control: Control,
        index: i64,
        value: ControlValue,
    ) -> std::result::Result<(), String> {
        let (Ok(device), Ok(index)) = (u32::try_from(vjoy_id), u32::try_from(index)) else {
            return Err(format!("vJoy {vjoy_id} control {index} is not valid"));
        };
        let write = match (control, value) {
            (Control::Axis, ControlValue::Axis(v)) => VJoyWrite::Axis(index, v),
            (Control::Button, ControlValue::Button(b)) => VJoyWrite::Button(index, b),
            (Control::Hat, ControlValue::Hat(x, y)) => VJoyWrite::Hat(index, hat_of(x, y)),
            _ => return Err("the value does not fit the control".to_owned()),
        };
        if self.output.clone().write_vjoy(device, write) {
            Ok(())
        } else {
            Err(format!("vJoy {vjoy_id} could not be written"))
        }
    }

    fn vjoy_read(&self, vjoy_id: i64, control: Control, index: i64) -> ControlValue {
        let (Ok(device), Ok(index)) = (u32::try_from(vjoy_id), u32::try_from(index)) else {
            return ControlValue::rest(control);
        };
        let input_type = match control {
            Control::Axis => InputType::JoystickAxis,
            Control::Button => InputType::JoystickButton,
            Control::Hat => InputType::JoystickHat,
        };
        control_value(self.output.vjoy_value(device, input_type, index))
    }

    fn vjoy_linear_axis(&self, vjoy_id: i64, linear_index: i64) -> Option<i64> {
        let device = u32::try_from(vjoy_id).ok()?;
        let wanted = usize::try_from(linear_index).ok()?.checked_sub(1)?;
        // The vJoy driver's axes in order (the fake offers the same eight).
        (1..=8u32)
            .filter(|&axis| self.output_has(device, axis))
            .nth(wanted)
            .map(i64::from)
    }

    fn joy_read(&self, guid: &str, control: Control, index: i64) -> ControlValue {
        let Ok(index) = u32::try_from(index) else {
            return ControlValue::rest(control);
        };
        let id = ControlId::Index(index);
        let inputs = lock(&self.inputs);
        match control {
            Control::Axis => ControlValue::Axis(inputs.axis_value(guid, &id)),
            Control::Button => ControlValue::Button(inputs.button_pressed(guid, &id)),
            Control::Hat => {
                let (x, y) = inputs.hat_direction(guid, &id).xy();
                ControlValue::Hat(i32::from(x), i32::from(y))
            }
        }
    }

    fn key_pressed(&self, key: &str) -> bool {
        let Ok(key) = lock(&self.tables).key_from_name(&*self.layout, key) else {
            return false;
        };
        lock(&self.inputs).key_pressed(key.scan_code(), key.is_extended())
    }
}

impl AppIo {
    fn output_has(&self, vjoy_id: u32, axis: u32) -> bool {
        self.vjoy.has(vjoy_id, Kind::Axis, axis)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn action_ids_round_trip() {
        let text = action_id(2, Target::Key, 7);
        assert_eq!(text, "script:2:k:7");
        assert!(matches!(parse_action_id(&text), Some((2, Target::Key, 7))));
        assert!(parse_action_id("script:x").is_none());
        assert!(parse_action_id("other:1:i:1").is_none());
    }

    #[test]
    fn member_names_follow_the_profile_names() {
        assert_eq!(member_name("button"), Some("JoystickButton"));
        assert_eq!(member_name("axis"), Some("JoystickAxis"));
        assert_eq!(member_name("hat"), Some("JoystickHat"));
        assert_eq!(member_name("nonsense"), None);
        assert_eq!(
            input_type_of_member("JoystickHat"),
            Some(InputType::JoystickHat)
        );
    }

    #[test]
    fn a_button_event_reaches_the_script_as_pressed() {
        let mut event = Event::new(
            InputType::JoystickButton,
            InputId::Index(3),
            "7e570001-0001-7e57-7e57-000000000001",
            InputValue::Button(true),
        );
        event.mode = "Default".to_owned();
        let seen = script_event(&event);
        assert_eq!(seen.input_type, "JoystickButton");
        assert_eq!(seen.identifier, 3);
        assert_eq!(seen.is_pressed, Some(true));
        assert_eq!(seen.mode, "Default");
    }

    #[test]
    fn a_key_event_carries_the_extended_flag_in_its_number() {
        let event = Event::new(
            InputType::Keyboard,
            InputId::Key {
                scan_code: 0x1D,
                extended: true,
            },
            UUID_KEYBOARD,
            InputValue::Button(false),
        );
        assert_eq!(script_event(&event).identifier, 0x11D);
    }
}
