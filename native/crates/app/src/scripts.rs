// SPDX-License-Identifier: GPL-3.0-only

//! The profile's user scripts in a Run: each `<script>` of the profile is loaded through
//! `gremlin_scripting` with the values saved in its `<variable>` nodes, the callbacks it
//! registered become bindings of the Run's wiring (the right device, input and mode), and its
//! `@periodic` functions run on the Run's timers.
//!
//! How a callback reaches the wiring: the wiring is built from a profile, so each callback
//! becomes one extra `<input>` of a copy of the profile whose root action is a library action
//! of the type [`ACTION_TAG`]. That action asks the Run's [`ScriptRun`] (set before the wiring
//! is built, as builders are plain functions) to call the callback on the input thread.
//!
//! Scripts load one at a time, as the Run does; each load has its own current host
//! (thread-local in the scripting crate), so a parallel load would be safe too.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Condvar, Mutex, PoisonError};
use std::time::Duration;

use gremlin_actions::macro_action::{
    macro_handle, AxisMode, MacroHandle, RepeatMode, ScriptMacro, Step, StepValue as ActionValue,
};
use gremlin_core::clock::Clock;
use gremlin_core::event::{
    Event, HatDirection, InputId, InputType, InputValue, Value, UUID_KEYBOARD, UUID_LOGICAL_DEVICE,
};
use gremlin_core::keys::{KeyLayout, KeyTables};
use gremlin_core::mode_notice::ModeCause;
use gremlin_core::modules::{OutputModule, ScriptVJoy, VJoyFailed, UUID_OSC};
use gremlin_core::output::{Key, MouseButton};
use gremlin_core::profile_xml::{Binding, Element, Input, Profile};
use gremlin_core::run_scope::AtStop;
use gremlin_core::sync::lock;
use gremlin_core::trace::{self, Row};
use gremlin_core::wiring::{
    property_text, Action, ActionContext, ActionFactory, BuildContext, ControlId, InputState,
    LogicalDevice, Request,
};
use gremlin_core::Result;
use gremlin_scripting::{
    CallbackInfo, Control, ControlValue, InputKind, LogicalInputs, MacroDescription, MacroRepeat,
    MacroStep, OscInputs, OscOutput, ScriptApp, ScriptEvent, ScriptHost, ScriptIo, ScriptServices,
    ScriptValue, StepValue, SHORTEST_INTERVAL,
};

use crate::outputs::AppInputs;
use crate::plugin_trace;

/// The library action type of a script callback's binding.
pub const ACTION_TAG: &str = "script-callback";
/// The scripts folder below the user folder.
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
    /// Macros a callback asked for, started after it returns.
    macro_ops: Arc<Mutex<Vec<MacroOp>>>,
    /// The wiring's macro scheduler, set by the build hook when the wiring is built (shared
    /// with [`AppRequests`], which lists the macros playing).
    macros: Arc<Mutex<Option<MacroHandle>>>,
    /// This Run put its script folders on `sys.path`; its end puts the old one back
    /// (`CodeRunner._end_scripts`).
    paths_set: bool,
    /// The first script's host was made the running one (for threads scripts start).
    running_set: bool,
}

impl Drop for ScriptRun {
    fn drop(&mut self) {
        if self.running_set {
            ScriptHost::clear_running();
        }
        if self.paths_set {
            if let Err(error) = gremlin_scripting::end_run_paths() {
                log::warn!(target: "system", "Script folders left on sys.path: {error}");
            }
        }
    }
}

/// What a script asked of the macro scheduler (`MacroManager`).
enum MacroOp {
    Run(ScriptMacro),
    Toggle(ScriptMacro),
    Stop(u64),
    StopAll,
}

/// The Run's scripts, read by the builder of [`ACTION_TAG`] while the wiring is built.
static ACTIVE: Mutex<Option<Arc<ScriptRun>>> = Mutex::new(None);

/// How long a Run start waits for another Run's build; its refusal reuses `run_direct`'s words.
const BUILD_TURN_WAIT: Duration = Duration::from_secs(10);

/// One Run builds against [`ACTIVE`] at a time: engines starting together (the tests) would build
/// each other's callbacks against the wrong scripts. The program has one engine: never contended.
static BUILD_TURN: (Mutex<bool>, Condvar) = (Mutex::new(false), Condvar::new());

/// Makes `run` the one the wiring builds against until the guard drops; waits (bounded) for
/// another Run's build first, else the Run is refused.
pub fn activate(run: Arc<ScriptRun>) -> std::result::Result<ActiveRun, String> {
    let (busy, freed) = &BUILD_TURN;
    let (mut busy, waited) = freed
        .wait_timeout_while(lock(busy), BUILD_TURN_WAIT, |busy| *busy)
        .unwrap_or_else(PoisonError::into_inner);
    if waited.timed_out() {
        return Err(format!(
            "The profile didn't finish its command within {} s.",
            BUILD_TURN_WAIT.as_secs()
        ));
    }
    *busy = true;
    *lock(&ACTIVE) = Some(run);
    Ok(ActiveRun(()))
}

/// The build's turn; clears [`ACTIVE`] and gives the turn up when dropped.
pub struct ActiveRun(());

impl Drop for ActiveRun {
    fn drop(&mut self) {
        *lock(&ACTIVE) = None;
        let (busy, freed) = &BUILD_TURN;
        *lock(busy) = false;
        freed.notify_one();
    }
}

/// Registers the callback action with the factory.
pub fn register(factory: &mut ActionFactory) {
    factory.register(ACTION_TAG, build_action);
    factory.on_build(take_macro_scheduler);
}

/// Build hook: hands the Run's scripts the wiring's macro scheduler (the one macro manager),
/// whether or not a callback is bound (a periodic-only script).
fn take_macro_scheduler(ctx: &BuildContext<'_>) {
    let run = lock(&ACTIVE).clone();
    if let Some(run) = run {
        *lock(&run.macros) = Some(macro_handle(ctx));
    }
}

// ---- Each script's load error ----------------------------------------------------------

/// How long a Run waits for a script still starting from the profile load: its top-level
/// limit plus a margin (the load error waits up to the time limit).
const PROFILE_LOAD_WAIT: Duration = Duration::from_secs(7);

/// What a Run asks of the one owner of each script's load error (its load error, retry and failed
/// state; the Scripts list in the program). Scripts are named by their id in the profile.
pub trait ScriptErrors: Send + Sync {
    /// `script.load_error`, waiting for a start still going: "" when it loaded (or the owner
    /// does not know the script).
    fn load_error(&self, id: &str) -> String;
    /// `script.retry()`: a script that failed is started again (its file may have been
    /// fixed); true when it is loaded now.
    fn retry(&self, id: &str) -> bool;
    /// `script._failed(error)`: the Run's own load of the script failed.
    fn failed(&self, id: &str, error: &str);
}

impl ScriptErrors for gremlin_core::script_list::ScriptList {
    fn load_error(&self, id: &str) -> String {
        gremlin_core::script_list::ScriptList::load_error(self, id, PROFILE_LOAD_WAIT)
            .unwrap_or_default()
    }
    fn retry(&self, id: &str) -> bool {
        gremlin_core::script_list::ScriptList::retry(self, id, PROFILE_LOAD_WAIT)
    }
    fn failed(&self, id: &str, error: &str) {
        self.mark_failed(id, error);
    }
}

/// The id a script has in the profile; none for a script the profile gave no id.
fn script_id<'a>(spec: &'a Spec<'_>) -> Option<&'a str> {
    spec.node.attribute("id").filter(|id| !id.is_empty())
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
    /// One line per script that couldn't load, "Script 'trim.py' couldn't load: <reason>": a
    /// Run with any of them doesn't start (06 S10, S12).
    pub failed: Vec<String>,
}

/// What the scripts need of the program.
pub struct LoadWith {
    pub user_folder: PathBuf,
    pub clock: Arc<dyn Clock>,
    pub logical: LogicalDevice,
    pub layout: Arc<dyn KeyLayout + Send + Sync>,
    pub inputs: AppInputs,
    pub output: OutputModule,
    /// Behind `osc.send(...)` in scripts (`script_osc::AppScriptOsc`).
    pub osc_output: Arc<dyn OscOutput>,
    /// OSC's inputs, which an `OscInputVariable` resolves its `uid` against
    /// (`script_osc::AppOscInputs`).
    pub osc_inputs: Arc<dyn OscInputs>,
    /// The Logical Device's controls, which a `LogicalDeviceVariable` looks its control up in
    /// (`script_logical::AppLogicalInputs`).
    pub logical_inputs: Arc<dyn LogicalInputs>,
    /// The one owner of each script's load error (the Scripts list).
    pub errors: Arc<dyn ScriptErrors>,
}

/// Loads every script of `profile` one after the other: one that
/// can't load is logged and named in `failed`. The profile returned has the callbacks bound.
pub fn load(profile: &Profile, with: &LoadWith) -> Loading {
    let requests: Arc<Mutex<Vec<Request>>> = Arc::default();
    let tables = Arc::new(Mutex::new(KeyTables::new()));
    let io: Arc<dyn ScriptIo> = Arc::new(AppIo {
        inputs: Mutex::new(AppInputs {
            table: with.inputs.table.clone(),
            modules: with.inputs.modules.clone(),
            output: with.inputs.output.clone(),
            devices: Arc::clone(&with.inputs.devices),
            osc: with.inputs.osc.clone(),
        }),
        vjoy: ScriptVJoy::new(with.output.clone(), vjoy_failed(&requests)),
        layout: Arc::clone(&with.layout),
        tables: Arc::clone(&tables),
    });
    let macro_ops: Arc<Mutex<Vec<MacroOp>>> = Arc::default();
    let macros: Arc<Mutex<Option<MacroHandle>>> = Arc::default();
    let app: Arc<dyn ScriptApp> = Arc::new(AppRequests {
        requests: Arc::clone(&requests),
        macro_ops: Arc::clone(&macro_ops),
        macros: Arc::clone(&macros),
        layout: Arc::clone(&with.layout),
        tables: Arc::clone(&tables),
        logical: with.logical.clone(),
    });

    let specs = script_specs(profile, &with.user_folder);
    // The folders of the scripts, loaded or not, put on `sys.path` for this Run once all are loaded.
    let mut folders: Vec<PathBuf> = Vec::new();

    let mut scripts: Vec<Loaded> = Vec::new();
    let mut out = profile.clone();
    let mut periodics = Vec::new();
    let mut failed = Vec::new();
    for spec in &specs {
        let mut values = HashMap::new();
        for node in spec.node.elements().filter(|e| e.tag == "variable") {
            if let Some((name, value)) = saved_value(node, with, &tables) {
                values.insert(name, value);
            }
        }
        let services = ScriptServices {
            io: Arc::clone(&io),
            osc: Arc::clone(&with.osc_output),
            osc_inputs: Arc::clone(&with.osc_inputs),
            logical_inputs: Arc::clone(&with.logical_inputs),
            app: Arc::clone(&app),
            key_layout: Arc::clone(&with.layout),
            key_tables: Arc::clone(&tables),
            clock: Arc::clone(&with.clock),
            saved_values: values,
            ..ScriptServices::default()
        };
        // A script that failed to load is tried again; one that fails again is skipped before
        // its folder is added. Any other has its folder added even
        // when its load then fails.
        let id = script_id(spec);
        if let Some(id) = id {
            let error = with.errors.load_error(id);
            if !error.is_empty() && !with.errors.retry(id) {
                let error = with.errors.load_error(id);
                log::warn!(target: "system", "Script '{}' not run: {error}", spec.name);
                failed.push(failure_line(&spec.path, &spec.name, &error));
                continue;
            }
        }
        folders.extend(spec.path.parent().map(Path::to_path_buf));
        // `script.reload()` (runs the top-level code once more): a script
        // retried above ran its top-level code in the retry too.
        let loaded = match ScriptHost::load_described(&spec.path, &[], services.clone()) {
            Ok(host) => Some(host),
            Err(failure) => {
                log::warn!(target: "system", "Script '{}' not run: {}", spec.name, failure.described);
                if let Some(id) = id {
                    with.errors.failed(id, &failure.described);
                }
                failed.push(failure_line(&spec.path, &spec.name, &failure.described));
                None
            }
        };
        let Some(host) = loaded else {
            continue;
        };
        let index = scripts.len();
        bind_callbacks(&mut out, &host, index, spec, with, &tables, &mut periodics);
        scripts.push(Loaded {
            name: spec.name.clone(),
            host,
        });
    }
    let running_set = scripts.first().is_some_and(|first| {
        first.host.set_running();
        true
    });
    let paths_set = !folders.is_empty()
        && gremlin_scripting::begin_run_paths(&folders)
            .map_err(|e| log::warn!(target: "system", "Script folders not on sys.path: {e}"))
            .is_ok();
    Loading {
        run: Arc::new(ScriptRun {
            scripts,
            requests,
            macro_ops,
            macros,
            paths_set,
            running_set,
        }),
        profile: out,
        periodics,
        failed,
    }
}

/// A script that meets a failing vJoy driver asks for the pause, handed to the wiring after
/// the callback returns; asked once while it waits (a script's own thread can write on).
fn vjoy_failed(requests: &Arc<Mutex<Vec<Request>>>) -> VJoyFailed {
    let requests = Arc::clone(requests);
    Arc::new(move |reason| {
        let mut waiting = lock(&requests);
        if !waiting.iter().any(|r| matches!(r, Request::VJoyFailed(_))) {
            waiting.push(Request::VJoyFailed(reason));
        }
    })
}

/// "Script 'trim.py' couldn't load: <reason>" (06 S12).
fn failure_line(path: &Path, name: &str, reason: &str) -> String {
    let file = path
        .file_name()
        .map_or_else(|| name.to_owned(), |n| n.to_string_lossy().into_owned());
    format!("Script '{file}' couldn't load: {reason}")
}

struct Spec<'a> {
    name: String,
    path: PathBuf,
    node: &'a Element,
}

/// The scripts of the profile in order (path, then name).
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

/// The input type for a profile's input type name.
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

/// A saved number as an integer (full-width digits, `1_0`, padding).
fn saved_int(text: &str) -> Option<i64> {
    gremlin_core::pyfloat::python_int(text)
}

/// A `LogicalDeviceVariable`'s saved value: the control the Logical Device found for the
/// saved reference (its uid, type and number now), else the saved uid and number as they are,
/// so a control the Logical Device doesn't have stays missing and its last known number is
/// kept (the XML reader's identifier and uid).
fn saved_logical(
    saved_uid: &str,
    saved_type: InputType,
    saved_id: u32,
    found: Option<(String, InputType, u32)>,
) -> Option<ScriptValue> {
    let (uid, input_type, id) =
        found.unwrap_or_else(|| (saved_uid.to_owned(), saved_type, saved_id));
    Some(ScriptValue::Logical {
        uid,
        input_type: member_name(input_type.name())?.to_owned(),
        input_id: i64::from(id),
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
    let int = |key: &str| text(key).and_then(|t| saved_int(&t));
    let kind = node.attribute("type").unwrap_or_default();
    let value = match kind {
        "bool" => ScriptValue::Bool(flag(&text("value")?)),
        "int" => ScriptValue::Int(int("value")?),
        "float" => {
            let raw = text("value")?;
            ScriptValue::Float(gremlin_core::pyfloat::python_float(&raw)?)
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
            let found = with.logical.resolve(uid, input_type, id).map(|(t, i)| {
                let found_uid = with
                    .logical
                    .controls()
                    .iter()
                    .find(|c| c.input_type == t && c.id == i)
                    .map(|c| c.uid.clone())
                    .unwrap_or_default();
                (found_uid, t, i)
            });
            saved_logical(uid, input_type, id, found)?
        }
        "osc-input" => ScriptValue::Uid(node.attribute("uid").unwrap_or_default().to_owned()),
        // A selection is saved as an index into the script's own options; the variable
        // applies it when the script builds it (`SelectionVariable._from_xml`).
        "selection" => ScriptValue::Selection(int("index")?),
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

/// Adds one binding of `profile` that runs the callback `id` of script `script`: a start
/// connected to the callback's box (16 S4).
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
            connections: vec![gremlin_core::flow::BoxConnection {
                id: format!("{action_id}:link"),
                from: format!("{action_id}:start"),
                point: gremlin_core::flow::OUT.to_owned(),
                to: action_id.clone(),
                order: 1,
                look: gremlin_core::flow::LeaderLook::default(),
            }],
            id: format!("{action_id}:start"),
            behavior: input_type.name().to_owned(),
            virtual_button: None,
            note: String::new(),
            plugin_command: None,
            place: None,
            gate_places: gremlin_core::flow::GatePlaces::default(),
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
        // An OSC variable names its input by uid; the number comes from OSC's file now
        // (`OscInputVariable.decorator`: a missing or wrong-typed input binds nothing).
        InputKind::Osc => {
            let row = with
                .inputs
                .osc
                .as_ref()?
                .rows()
                .by_uid(info.uid.as_deref()?)
                .cloned()?;
            Some((UUID_OSC.to_owned(), row.input_type, row.id))
        }
    }
}

// ---- The action --------------------------------------------------------------------------

struct CallbackAction {
    run: Arc<ScriptRun>,
    script: usize,
    target: Target,
    id: usize,
    /// The input is held (the last press had no release yet): the binding stays pending
    /// across a mode change, so the release after it reaches the script, once (06 S38b).
    held: bool,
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
            held: false,
        })),
        _ => None,
    })
}

/// The event as the script sees it (the script event type); a hat's value is its direction.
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
    let (value, hat, is_pressed) = match event.value {
        InputValue::Axis(v) => (Some(v), None, None),
        InputValue::Button(b) => (None, None, Some(b)),
        InputValue::Hat(d) => {
            let (x, y) = d.xy();
            (None, Some((i32::from(x), i32::from(y))), None)
        }
    };
    ScriptEvent {
        input_type: input_type.to_owned(),
        identifier,
        mode: event.mode.clone(),
        value,
        hat,
        is_pressed,
    }
}

impl ScriptRun {
    /// Hands what the callbacks asked for to the wiring.
    fn flush(&self, ctx: &mut ActionContext<'_>) {
        let requests = std::mem::take(&mut *lock(&self.requests));
        for request in requests {
            ctx.request(request);
        }
        let ops = std::mem::take(&mut *lock(&self.macro_ops));
        if ops.is_empty() {
            return;
        }
        let Some(handle) = lock(&self.macros).clone() else {
            return;
        };
        for op in ops {
            match op {
                MacroOp::Run(m) => handle.run(&m, ctx),
                MacroOp::Toggle(m) => handle.toggle(&m, ctx),
                MacroOp::Stop(id) => handle.stop(id, ctx),
                MacroOp::StopAll => handle.stop_all(),
            }
        }
    }

    fn name(&self, script: usize) -> &str {
        self.scripts.get(script).map_or("", |s| s.name.as_str())
    }
}

/// Whether this event leaves its input held: a button or key down, a hat off centre; none
/// for an axis.
fn held_after(value: InputValue) -> Option<bool> {
    match value {
        InputValue::Axis(_) => None,
        InputValue::Button(down) => Some(down),
        InputValue::Hat(direction) => Some(direction != HatDirection::Center),
    }
}

impl Action for CallbackAction {
    /// A held input keeps the binding pending across a mode change; its release (once) ends it.
    fn waits_for_end(&self) -> bool {
        self.held
    }

    fn process(&mut self, event: &Event, _: &mut Value, ctx: &mut ActionContext<'_>) -> bool {
        let Some(loaded) = self.run.scripts.get(self.script) else {
            return false;
        };
        if let Some(held) = held_after(event.value) {
            self.held = held;
        }
        let script_event = script_event(event);
        // One check while the Plugin activity row is cleared (15 S55).
        let traced = trace::global().row_on(Row::PluginActivity);
        let began = traced.then(|| ctx.monotonic());
        let outcome = match self.target {
            Target::Input => loaded.host.call(self.id, &script_event),
            Target::Key => loaded.host.call_key(self.id, &script_event),
        };
        if let Some(began) = began {
            let what = format!(
                "event {} {}",
                script_event.input_type, script_event.identifier
            );
            let error = outcome.as_ref().err().map(ToString::to_string);
            plugin_trace::script(
                trace::global(),
                &loaded.name,
                &what,
                ctx.monotonic().saturating_sub(began),
                error.as_deref(),
            );
        }
        if let Err(error) = outcome {
            log::error!(target: "system", "Script '{}': {error}", loaded.name);
        }
        self.run.flush(ctx);
        true
    }
}

// ---- Periodic callbacks ------------------------------------------------------------------

/// The loop runs a callback only when its deadline is strictly before now; the timers here fire at
/// or after their time, so each is set this much past the deadline.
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
        let began = trace::global()
            .row_on(Row::PluginActivity)
            .then(|| ctx.monotonic());
        let outcome = loaded.host.call_periodic(id);
        if let Some(began) = began {
            let error = outcome.as_ref().err().map(ToString::to_string);
            plugin_trace::script(
                trace::global(),
                &loaded.name,
                "periodic",
                ctx.monotonic().saturating_sub(began),
                error.as_deref(),
            );
        }
        if let Err(error) = outcome {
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

/// Mode changes from scripts (they go to the mode manager on the input thread): queued,
/// and the wiring applies them once the callback returns.
struct AppRequests {
    requests: Arc<Mutex<Vec<Request>>>,
    macro_ops: Arc<Mutex<Vec<MacroOp>>>,
    /// The wiring's macro scheduler, once the wiring is built (see [`ScriptRun::macros`]).
    macros: Arc<Mutex<Option<MacroHandle>>>,
    layout: Arc<dyn KeyLayout + Send + Sync>,
    tables: Arc<Mutex<KeyTables>>,
    logical: LogicalDevice,
}

impl AppRequests {
    /// A mode request from a script, named as the script's for the mode pill (04 S101).
    fn push_mode(&self, request: Request) {
        let mut waiting = lock(&self.requests);
        waiting.push(Request::Cause(ModeCause::Script));
        waiting.push(request);
    }
}

impl ScriptApp for AppRequests {
    fn switch_mode(&self, name: &str) {
        self.push_mode(Request::SwitchMode(name.to_owned()));
    }
    fn previous_mode(&self) {
        self.push_mode(Request::PreviousMode);
    }
    fn cycle_modes(&self, names: &[String]) {
        self.push_mode(Request::CycleModes(names.to_vec()));
    }
    fn run_macro(&self, description: MacroDescription, _default_delay: f64) {
        self.queue(&description, MacroOp::Run);
    }
    fn toggle_macro(&self, description: MacroDescription, _default_delay: f64) {
        self.queue(&description, MacroOp::Toggle);
    }
    fn stop_macro(&self, id: i64) {
        lock(&self.macro_ops).push(MacroOp::Stop(script_macro_id(id)));
    }
    // `MacroManager.start()` is a new Run: the scheduler notices that by itself.
    fn stop_all_macros(&self) {
        lock(&self.macro_ops).push(MacroOp::StopAll);
    }
    /// `playing_threads`: the runs of every macro of the wiring, not only the script's.
    fn playing_macros(&self) -> Vec<u64> {
        lock(&self.macros)
            .as_ref()
            .map_or_else(Vec::new, MacroHandle::playing)
    }
}

/// Script macro ids are kept apart from the Macro actions' (both count up from 1).
fn script_macro_id(id: i64) -> u64 {
    (1 << 62) | u64::try_from(id).unwrap_or(0)
}

impl AppRequests {
    fn queue(&self, description: &MacroDescription, op: fn(ScriptMacro) -> MacroOp) {
        let steps = description
            .steps
            .iter()
            .filter_map(|step| self.step(step))
            .collect();
        let (repeat, count, delay) = match description.repeat {
            None => (RepeatMode::Single, 0, 0.0),
            Some(MacroRepeat::Count { count, delay }) => (RepeatMode::Count, count, delay),
            Some(MacroRepeat::Toggle { delay }) => (RepeatMode::Toggle, 0, delay),
            Some(MacroRepeat::Hold { delay }) => (RepeatMode::Hold, 0, delay),
        };
        lock(&self.macro_ops).push(op(ScriptMacro::new(
            script_macro_id(description.id),
            steps,
            repeat,
            count,
            delay,
            description.is_exclusive,
            description.is_preempting,
            self.logical.clone(),
        )));
    }

    /// One step as the Macro action plays it; a step that can't be read is logged and
    /// left out (as a profile's unreadable step is).
    fn step(&self, step: &MacroStep) -> Option<Step> {
        let read = || -> std::result::Result<Step, String> {
            Ok(match step {
                MacroStep::Key { key, is_pressed } => {
                    let key = lock(&self.tables)
                        .key_from_name(&*self.layout, key)
                        .map_err(|e| e.to_string())?;
                    Step::Key {
                        key: Key {
                            scan_code: key.scan_code(),
                            extended: key.is_extended(),
                            virtual_code: key.virtual_code(),
                        },
                        pressed: *is_pressed,
                    }
                }
                MacroStep::Pause { seconds } => Step::Pause(*seconds),
                MacroStep::Joystick {
                    device_guid,
                    input_type,
                    input_id,
                    value,
                } => {
                    let input_type = macro_input_type(input_type)?;
                    Step::Joystick {
                        device_guid: gremlin_core::event::normalize_guid(device_guid),
                        input_type,
                        input_id: macro_id(*input_id)?,
                        value: macro_value(value, "Absolute"),
                    }
                }
                MacroStep::VJoy {
                    vjoy_id,
                    input_type,
                    input_id,
                    value,
                    axis_mode,
                } => Step::VJoy {
                    vjoy_id: macro_id(*vjoy_id)?,
                    input_type: macro_input_type(input_type)?,
                    input_id: macro_id(*input_id)?,
                    value: macro_value(value, axis_mode),
                },
                MacroStep::MouseMotion { dx, dy } => Step::MouseMotion {
                    dx: i32::try_from(*dx).map_err(|e| e.to_string())?,
                    dy: i32::try_from(*dy).map_err(|e| e.to_string())?,
                },
                MacroStep::MouseButton { button, is_pressed } => Step::MouseButton {
                    button: match button.replace(' ', "").as_str() {
                        "Left" => MouseButton::Left,
                        "Right" => MouseButton::Right,
                        "Middle" => MouseButton::Middle,
                        "Forward" => MouseButton::Forward,
                        "Back" => MouseButton::Back,
                        "WheelUp" => MouseButton::WheelUp,
                        "WheelDown" => MouseButton::WheelDown,
                        other => return Err(format!("unknown mouse button '{other}'")),
                    },
                    pressed: *is_pressed,
                },
                MacroStep::LogicalDevice {
                    uid,
                    input_type,
                    input_id,
                    value,
                    axis_mode,
                } => Step::LogicalDevice {
                    uid: uid.clone().filter(|u| !u.is_empty()),
                    input_type: macro_input_type(input_type)?,
                    input_id: macro_id(input_id.ok_or("no control chosen")?)?,
                    value: macro_value(value, axis_mode),
                },
                MacroStep::Osc {
                    uid,
                    input_type,
                    value,
                } => Step::Osc {
                    uid: uid.clone().filter(|u| !u.is_empty()),
                    input_type: macro_input_type(input_type)?,
                    value: macro_value(value, "Absolute"),
                },
            })
        };
        read()
            .map_err(|error| log::warn!(target: "system", "Script macro step left out: {error}"))
            .ok()
    }
}

fn macro_id(id: i64) -> std::result::Result<u32, String> {
    u32::try_from(id).map_err(|_| format!("{id} is not a valid number"))
}

fn macro_input_type(name: &str) -> std::result::Result<InputType, String> {
    input_type_of_member(name).ok_or_else(|| format!("input type '{name}' is not usable"))
}

fn macro_value(value: &StepValue, axis_mode: &str) -> ActionValue {
    match value {
        StepValue::Button(b) => ActionValue::Button(*b),
        StepValue::Axis(v) => ActionValue::Axis(
            *v,
            if axis_mode == "Relative" {
                AxisMode::Relative
            } else {
                AxisMode::Absolute
            },
        ),
        StepValue::Hat(x, y) => ActionValue::Hat(hat_of(*x, *y)),
    }
}

/// vJoy writes through the output module, device reads from the input table.
struct AppIo {
    inputs: Mutex<AppInputs>,
    vjoy: ScriptVJoy,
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

impl ScriptIo for AppIo {
    /// `output._ScriptAxis.value = v` and the like: every write goes through the output
    /// module, which blocks what no module claims; a blocked write is not an error in the
    /// script (`write_vjoy`'s result is not looked at).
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
        let device = self.vjoy.device(device);
        match (control, value) {
            (Control::Axis, ControlValue::Axis(v)) => device.axis(Some(index), None).set_value(v),
            (Control::Button, ControlValue::Button(b)) => device.button(index).set_pressed(b),
            (Control::Hat, ControlValue::Hat(x, y)) => {
                device.hat(index).set_direction(hat_of(x, y))
            }
            _ => return Err("the value does not fit the control".to_owned()),
        }
        Ok(())
    }

    fn vjoy_read(&self, vjoy_id: i64, control: Control, index: i64) -> ControlValue {
        let (Ok(device), Ok(index)) = (u32::try_from(vjoy_id), u32::try_from(index)) else {
            return ControlValue::rest(control);
        };
        let device = self.vjoy.device(device);
        match control {
            Control::Axis => ControlValue::Axis(device.axis(Some(index), None).value()),
            Control::Button => ControlValue::Button(device.button(index).is_pressed()),
            Control::Hat => {
                let (x, y) = device.hat(index).direction().xy();
                ControlValue::Hat(i32::from(x), i32::from(y))
            }
        }
    }

    /// `output._linear_axis_id`: the axis at this place in the device's axis list; the device
    /// is opened only for a claimed axis.
    fn vjoy_linear_axis(&self, vjoy_id: i64, linear_index: i64) -> Option<i64> {
        let device = u32::try_from(vjoy_id).ok()?;
        let place = u32::try_from(linear_index).ok()?;
        self.vjoy.linear_axis_id(device, place).map(i64::from)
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_held_button_or_hat_waits_for_its_release() {
        assert_eq!(held_after(InputValue::Button(true)), Some(true));
        assert_eq!(held_after(InputValue::Button(false)), Some(false));
        assert_eq!(held_after(InputValue::Hat(HatDirection::North)), Some(true));
        assert_eq!(
            held_after(InputValue::Hat(HatDirection::Center)),
            Some(false)
        );
        assert_eq!(held_after(InputValue::Axis(0.5)), None);
    }

    #[test]
    fn a_script_that_cant_load_is_named_by_its_file() {
        let line = failure_line(Path::new("C:/s/trim.py"), "Trim", "File not found");
        assert_eq!(line, "Script 'trim.py' couldn't load: File not found");
    }

    /// 16 S4: a script callback is a start connected to its box, not a root. Old code: the
    /// binding was built with `root_action`, so it had no id and no connection.
    #[test]
    fn a_script_callback_is_a_start_connected_to_its_box() {
        let mut profile = Profile::default();
        push_binding(
            &mut profile,
            "script:0:i:1".to_owned(),
            "dev",
            InputType::JoystickButton,
            "3".to_owned(),
            "Default",
        );
        let binding = &profile.inputs[0].bindings[0];
        assert_eq!(binding.id, "script:0:i:1:start");
        assert_eq!(binding.connections.len(), 1);
        let link = &binding.connections[0];
        assert_eq!(
            (link.from.as_str(), link.point.as_str(), link.to.as_str()),
            (
                "script:0:i:1:start",
                gremlin_core::flow::OUT,
                "script:0:i:1"
            )
        );
        let reached = gremlin_core::usages::reached_boxes(&profile, &binding.id);
        assert_eq!(reached.len(), 1);
        assert_eq!(reached[0].attribute("type"), Some(ACTION_TAG));
    }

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

    #[test]
    fn stopping_a_script_macro_queues_its_own_id() {
        let (app, ops) = requests();
        app.stop_macro(7);
        app.stop_macro(8);
        let ops = lock(&ops);
        assert!(matches!(ops[0], MacroOp::Stop(id) if id == script_macro_id(7)));
        assert!(matches!(ops[1], MacroOp::Stop(id) if id == script_macro_id(8)));
    }

    #[test]
    fn a_hat_event_reaches_the_script_as_its_direction() {
        let event = Event::new(
            InputType::JoystickHat,
            InputId::Index(1),
            "7e570001-0001-7e57-7e57-000000000001",
            InputValue::Hat(HatDirection::NorthEast),
        );
        let seen = script_event(&event);
        assert_eq!(seen.input_type, "JoystickHat");
        assert_eq!(seen.hat, Some((1, 1)));
        assert_eq!(seen.value, None);
        assert_eq!(seen.is_pressed, None);
    }

    fn requests() -> (AppRequests, Arc<Mutex<Vec<MacroOp>>>) {
        let ops: Arc<Mutex<Vec<MacroOp>>> = Arc::default();
        let app = AppRequests {
            requests: Arc::default(),
            macro_ops: Arc::clone(&ops),
            macros: Arc::default(),
            layout: ScriptServices::default().key_layout,
            tables: Arc::new(Mutex::new(KeyTables::new())),
            logical: LogicalDevice::default(),
        };
        (app, ops)
    }

    fn description(repeat: Option<MacroRepeat>, steps: Vec<MacroStep>) -> MacroDescription {
        MacroDescription {
            id: 5,
            is_exclusive: true,
            is_preempting: false,
            repeat,
            steps,
        }
    }

    #[test]
    fn a_script_macro_is_queued_for_the_scheduler() {
        let (app, ops) = requests();
        app.run_macro(
            description(
                Some(MacroRepeat::Count {
                    count: 3,
                    delay: 0.2,
                }),
                vec![
                    MacroStep::VJoy {
                        vjoy_id: 1,
                        input_type: "JoystickAxis".into(),
                        input_id: 2,
                        value: StepValue::Axis(0.5),
                        axis_mode: "Relative".into(),
                    },
                    MacroStep::Pause { seconds: 0.1 },
                    MacroStep::MouseButton {
                        button: "WheelUp".into(),
                        is_pressed: true,
                    },
                    // An unusable step is left out, the rest stays.
                    MacroStep::Joystick {
                        device_guid: "x".into(),
                        input_type: "Nonsense".into(),
                        input_id: 1,
                        value: StepValue::Button(true),
                    },
                ],
            ),
            0.1,
        );
        app.toggle_macro(description(None, Vec::new()), 0.1);
        app.stop_macro(5);
        app.stop_all_macros();
        assert_eq!(lock(&ops).len(), 4);
        let ops = lock(&ops);
        assert!(matches!(ops[0], MacroOp::Run(_)));
        assert!(matches!(ops[1], MacroOp::Toggle(_)));
        assert!(matches!(ops[2], MacroOp::Stop(id) if id == script_macro_id(5)));
        assert!(matches!(ops[3], MacroOp::StopAll));
        assert_ne!(
            script_macro_id(5),
            5,
            "kept apart from the Macro actions' ids"
        );
    }

    #[test]
    fn script_macro_steps_become_the_actions_steps() {
        let (app, _) = requests();
        let step = |s| app.step(&s);
        assert_eq!(
            step(MacroStep::VJoy {
                vjoy_id: 1,
                input_type: "JoystickAxis".into(),
                input_id: 2,
                value: StepValue::Axis(0.5),
                axis_mode: "Relative".into(),
            }),
            Some(Step::VJoy {
                vjoy_id: 1,
                input_type: InputType::JoystickAxis,
                input_id: 2,
                value: ActionValue::Axis(0.5, AxisMode::Relative),
            })
        );
        assert_eq!(
            step(MacroStep::VJoy {
                vjoy_id: 1,
                input_type: "JoystickHat".into(),
                input_id: 1,
                value: StepValue::Hat(0, 1),
                axis_mode: "Absolute".into(),
            }),
            Some(Step::VJoy {
                vjoy_id: 1,
                input_type: InputType::JoystickHat,
                input_id: 1,
                value: ActionValue::Hat(HatDirection::North),
            })
        );
        assert_eq!(
            step(MacroStep::MouseButton {
                button: "WheelUp".into(),
                is_pressed: true
            }),
            Some(Step::MouseButton {
                button: MouseButton::WheelUp,
                pressed: true
            })
        );
        assert_eq!(
            step(MacroStep::Pause { seconds: 0.25 }),
            Some(Step::Pause(0.25))
        );
        assert_eq!(
            step(MacroStep::MouseButton {
                button: "Nope".into(),
                is_pressed: true
            }),
            None
        );
    }
}

#[cfg(test)]
mod py_text_tests {
    use super::*;

    #[test]
    fn saved_numbers_are_read_as_python_int() {
        assert_eq!(saved_int("\u{ff14}\u{ff12}"), Some(42));
        assert_eq!(saved_int(" 1_0 "), Some(10));
        assert_eq!(saved_int("1.5"), None);
    }

    #[test]
    fn a_missing_control_keeps_its_saved_number() {
        let saved = |value: Option<ScriptValue>| value.unwrap();
        // Found: the uid and number it has now.
        assert_eq!(
            saved(saved_logical(
                "u1",
                InputType::JoystickButton,
                3,
                Some(("u1".into(), InputType::JoystickButton, 5))
            )),
            ScriptValue::Logical {
                uid: "u1".into(),
                input_type: "JoystickButton".into(),
                input_id: 5
            }
        );
        // Not found: the saved uid and number stay (D105's missing control).
        assert_eq!(
            saved(saved_logical("gone", InputType::JoystickHat, 9, None)),
            ScriptValue::Logical {
                uid: "gone".into(),
                input_type: "JoystickHat".into(),
                input_id: 9
            }
        );
    }
}
