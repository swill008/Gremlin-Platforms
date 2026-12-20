// SPDX-License-Identifier: GPL-3.0-only

//! The control API's profile, binding, mode and Undo calls (13, control API batch 1; PROPOSAL
//! answers 7a and 8a; study-data sections 3.1-3.4). This file owns no data: every call
//! forwards to the open profile's owner (`ProfileHost`, through `OpenProfile`), the one
//! binding builder the plugin Applier uses too (`binding_builder`), the main window's
//! `Backend` (the toolbar's mode) and the API's own Undo journal (`api_journal`), and shapes
//! the JSON.
//!
//! - Every call here reads or edits the open profile, so every one runs on the main thread
//!   (S9, S28): the API's listener never waits on the profile's lock. The one exception is
//!   `scripts.list {wait_started}`: it waits on the API's thread and reads on the main
//!   thread (M10).
//! - Writes refuse, in this order, as the pages do: no profile; the profile runs (04 S49);
//!   an action pane has edits not applied (05 S31-S34) or holds the input; an unknown
//!   binding, input or mode; a bad value. They never load, save or discard the profile:
//!   the profile is then unsaved, and History records the change at the next Save.
//! - Each binding write is one step of the API's own Undo (`undo` / `redo`, scope "api");
//!   so is a `profile.settings` change (batch 2). Mode edits are Manage Modes' own steps
//!   (scope "modes"); scope "pack" is the Device Pack import's one Undo (`pack_calls`).
//! - Batch 2's `profile.settings`, `scripts.*` and `modes.add / rename / remove` are in
//!   `data_calls/parts.rs`.
//! - A binding's id is its root action's id; actions are flat in batch 1 (answer 6a): an
//!   action type that holds other actions is refused.

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, Weak};

use gremlin_core::binding_summary::{action_name, binding_note};
use gremlin_core::control::{Arg, ArgType, CallError, CallSpec, Code, ControlApi};
use gremlin_core::event::InputType;
use gremlin_core::library_profiles::OpenProfile;
use gremlin_core::modules::Kind;
use gremlin_core::profile_model::actions::is_container;
use gremlin_core::profile_model::{
    default_virtual_button, CreateEnv, InputKey, InputSnapshot, LoadContext, ProfileModel,
};
use gremlin_core::profile_xml::{Element, Input, Node};
use gremlin_core::script_list::ScriptList;
use gremlin_core::sync::lock;
use gremlin_core::usages::walk_actions;
use serde_json::{json, Map, Value};

use super::profile_calls::{BackendObject, Window};
use crate::api_journal::{Journal, Step, Touched};
use crate::binding_builder::{
    action_title, build, property_text, set_property, write_keys, NewAction, NewBinding,
    NO_PROFILE, PANE_ON_INPUT, PANE_OPEN, RUNNING,
};
use crate::plugin_host::apply::ClaimPort;
use crate::profile_host::ProfileHost;
use crate::test_mode::Engine;

/// `profile.get` answers the text up to this size; a bigger profile is `profile.export`ed
/// (the frame limit is 1 MB, S9).
const XML_LIMIT: usize = 700_000;
/// `profile.import` reads a file; the long limit.
const IMPORT_LIMIT: std::time::Duration = std::time::Duration::from_secs(30);

/// The Device Library's Undo, as the API reaches it (set by the Library's wiring).
#[derive(Clone)]
pub(crate) struct LibraryUndo {
    /// Takes the Library's newest step back: Ok, or why not.
    pub undo: Arc<dyn Fn() -> Result<(), String> + Send + Sync>,
    /// ("Undo <title>", "Redo <title>"), "" when there is none.
    pub texts: Arc<dyn Fn() -> (String, String) + Send + Sync>,
}

/// A program query with no argument.
type Query<T> = Arc<dyn Fn() -> T + Send + Sync>;
/// A plugin's Undo by id.
type PluginUndo = Arc<dyn Fn(&str) -> Option<Value> + Send + Sync>;
/// The Device Pack import's Restore: (a Run is going, force).
type PackUndo = Arc<dyn Fn(bool, bool) -> Result<Value, CallError> + Send + Sync>;
/// What a new action of a type reads.
type EnvFor = Arc<dyn Fn(&str, InputType) -> CreateEnv + Send + Sync>;
/// Writes a file safely; the reason when it couldn't.
type WriteFile = Arc<dyn Fn(&Path, &[u8]) -> Result<(), String> + Send + Sync>;
/// Unticks an output in its vJoy output module's file; false when it couldn't be written.
type Unclaim = Arc<dyn Fn(u32, Kind, u32) -> bool + Send + Sync>;

/// An output the API ticked in a vJoy output module (`bindings.add`), in a profile: the
/// API's Undo unticks it when no binding uses it any more, its Redo ticks it again (Q10).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct ApiTick {
    pub profile: u64,
    pub vjoy: u32,
    pub kind: Kind,
    pub id: u32,
}

/// A mode edit asked of Manage Modes' own owner (batch 2): the name is already cleaned and
/// the call has checked it, so the owner has no silent refusal left to hide.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum ModeOp {
    /// A new top-level mode, then moved under `parent` (a second Manage Modes step).
    Add {
        name: String,
        parent: Option<String>,
    },
    Rename {
        old: String,
        new: String,
    },
    Remove {
        name: String,
    },
}

/// Makes a mode edit as Manage Modes does (`ModeHierarchy`): the Undo step, the running mode,
/// the editor and the pages follow. The reason when it couldn't.
type ModesEdit = Arc<dyn Fn(ModeOp) -> Result<(), String> + Send + Sync>;

/// What the calls read and ask of the program.
pub(crate) struct World {
    pub open: Arc<dyn OpenProfile>,
    pub claims: Arc<dyn ClaimPort>,
    /// Unticks an output the API ticked (Q10).
    pub unclaim: Unclaim,
    /// The outputs the API ticked (Q10).
    pub api_ticks: Mutex<Vec<ApiTick>>,
    /// Folders `profile.export` never writes into, each with its name: the program's own
    /// folder and the Gremlin Platforms user folder (S69, Q5).
    pub guarded_folders: Query<Vec<(&'static str, PathBuf)>>,
    /// What a new action of a type reads (`ProfileHost::create_env_for`).
    pub env_for: EnvFor,
    /// What a profile load needs (`ProfileHost::load_context`).
    pub load_context: Query<LoadContext>,
    /// Writes a file safely (`module_file_io::write_bytes`); the reason when it couldn't.
    pub write_file: WriteFile,
    /// The main window's `Backend` (None: no window, e.g. a headless test).
    pub window: Option<Arc<dyn Window>>,
    /// A Run is going.
    pub running: Query<bool>,
    /// The Run's mode (None while stopped).
    pub run_mode: Query<Option<String>>,
    /// An action pane has edits not applied (05 S31-S34).
    pub pane_dirty: Query<bool>,
    /// Manage Modes' Undo (true) or Redo (false): the step's label, or why not.
    pub modes_replay: Arc<dyn Fn(bool) -> Result<String, String> + Send + Sync>,
    /// Manage Modes' edits (`modes.add` / `rename` / `remove`).
    pub modes_edit: ModesEdit,
    /// Options > Action > Macro > Default delay (what a profile that follows Options uses).
    pub options_macro_delay: Query<f64>,
    /// The vJoy devices and their axes, as the vJoy output module lists them.
    pub vjoy_axes: Query<Vec<(i64, Vec<i64>)>>,
    /// The Scripts page's list (None outside the program).
    pub scripts: Query<Option<ScriptList>>,
    pub library: Query<Option<LibraryUndo>>,
    /// A plugin's Undo (`plugins_port`): `{ok, text}`; None without a plugin host.
    pub plugin_undo: PluginUndo,
    /// The Device Pack import's Restore (`pack_calls::undo_import`): (running, force).
    pub pack_undo: PackUndo,
    /// The program has a vJoy output (Map to vJoy can be made).
    pub vjoy_output: Query<bool>,
    pub journal: Arc<Journal>,
}

// ---- the program's handles -----------------------------------------------------------

static PROGRAM_PROFILE: Mutex<Option<Weak<ProfileHost>>> = Mutex::new(None);
static PROGRAM_LIBRARY: Mutex<Option<LibraryUndo>> = Mutex::new(None);
static PROGRAM_SCRIPTS: Mutex<Option<ScriptList>> = Mutex::new(None);
static PROGRAM_JOURNAL: Mutex<Option<Arc<Journal>>> = Mutex::new(None);

/// The program's one open profile's owner, as it is made (`search_health::install_program`).
pub(crate) fn set_program_profile(host: &Arc<ProfileHost>) {
    *lock(&PROGRAM_PROFILE) = Some(Arc::downgrade(host));
}

/// The Device Library's Undo, as its owners are made (`library_wiring`).
pub(crate) fn set_program_library(library: LibraryUndo) {
    *lock(&PROGRAM_LIBRARY) = Some(library);
}

/// The Scripts page's list (a clone of the handle), as `scripts_wiring::install_program`
/// makes it.
pub(crate) fn set_program_scripts(list: ScriptList) {
    *lock(&PROGRAM_SCRIPTS) = Some(list);
}

/// A change outside the API's journal (a confirmed Device Pack import) may have changed the
/// bindings and modes its steps hold: they all go, as when another profile is opened.
pub(crate) fn forget_api_steps() {
    if let Some(journal) = lock(&PROGRAM_JOURNAL).as_ref() {
        journal.forget_all();
    }
}

fn program_profile() -> Option<Arc<ProfileHost>> {
    lock(&PROGRAM_PROFILE).as_ref().and_then(Weak::upgrade)
}

/// The program's open profile, through its owner (`ProfileHost` as `OpenProfile`, as the
/// plugin Applier and the Device Library edit it).
struct ProgramOpen;

impl OpenProfile for ProgramOpen {
    fn with(&self, f: &mut dyn FnMut(Option<&mut ProfileModel>)) {
        match program_profile() {
            Some(host) => OpenProfile::with(&*host, f),
            None => f(None),
        }
    }

    fn announce(&self) {
        if let Some(host) = program_profile() {
            OpenProfile::announce(&*host);
        }
    }
}

/// Manage Modes' Undo through the pages' own mode model (`ModeHierarchy`), so the stored
/// last mode and the editor follow as they do for the window's Undo button.
fn program_modes_replay(back: bool) -> Result<String, String> {
    use gremlin_core::notices::Notice;
    use gremlin_ui::profile_qml::modes::ModeHierarchy;
    use gremlin_ui::profile_qml::Out;
    let Some(port) = gremlin_ui::profile_qml::port() else {
        return Err(NO_PROFILE.to_owned());
    };
    if port.editing_locked() {
        return Err(RUNNING.to_owned());
    }
    let mut label = None;
    port.with_profile(&mut |m| {
        label = if back {
            m.mode_undo_label()
        } else {
            m.mode_redo_label()
        }
        .map(str::to_owned);
    });
    let Some(label) = label else {
        return Err(nothing_in_modes(back));
    };
    let hierarchy = ModeHierarchy;
    let outs = if back {
        hierarchy.undo(&*port)
    } else {
        hierarchy.redo(&*port)
    };
    let mut failed = None;
    for out in outs {
        if let Out::Notice(notice) = out {
            if let Notice::ShowNotification { text, .. } = &notice {
                failed = Some(text.clone());
            }
            port.send(notice);
        }
    }
    failed.map_or(Ok(label), Err)
}

/// A mode edit through the pages' own mode model (`ModeHierarchy`), as `program_modes_replay`
/// plays Undo: the running mode, the editor and the pages follow its notices.
fn program_modes_edit(op: ModeOp) -> Result<(), String> {
    use gremlin_ui::profile_qml::modes::ModeHierarchy;
    use gremlin_ui::profile_qml::Out;
    let Some(port) = gremlin_ui::profile_qml::port() else {
        return Err(NO_PROFILE.to_owned());
    };
    if port.editing_locked() {
        return Err(RUNNING.to_owned());
    }
    let hierarchy = ModeHierarchy;
    let send = |outs: Vec<Out>| {
        for out in outs {
            if let Out::Notice(notice) = out {
                port.send(notice);
            }
        }
    };
    // The new mode's step is told before its parent is set: a parent that fails leaves a
    // mode the pages know of, which `modes.add` then takes back (one Manage Modes Undo).
    let made = match &op {
        ModeOp::Add { name, parent } => {
            send(hierarchy.new_mode(&*port, name).map_err(|e| e.text)?);
            match parent {
                Some(parent) => hierarchy.set_parent(&*port, name, parent),
                None => Ok(Vec::new()),
            }
        }
        ModeOp::Rename { old, new } => hierarchy.rename_mode(&*port, old, new),
        ModeOp::Remove { name } => hierarchy.delete_mode(&*port, name),
    };
    send(made.map_err(|e| e.text)?);
    Ok(())
}

/// Unticks an output in vJoy `vjoy`'s output module file, as `ProgramClaims::claim` ticks
/// it (the module file as it is now, less the one output).
fn program_unclaim(vjoy: u32, kind: Kind, id: u32) -> bool {
    use gremlin_core::auto_mapping::MapperWorld;
    let Some(world) = crate::mapper_wiring::claim_world() else {
        return false;
    };
    let Some(dest) = world
        .output_modules()
        .into_iter()
        .find(|d| d.vjoy_id == vjoy)
    else {
        return false;
    };
    let mut claim = dest.claim.clone();
    let set = match kind {
        Kind::Button => &mut claim.buttons,
        Kind::Axis => &mut claim.axes,
        Kind::Hat => &mut claim.hats,
        Kind::Key => return false,
    };
    if !set.remove(&id) {
        return true;
    }
    world.write_claim(&dest, &claim)
}

/// The program's own folder (where the running program file is) and
/// `%USERPROFILE%\Gremlin Platforms`.
fn program_guarded_folders() -> Vec<(&'static str, PathBuf)> {
    let mut out = Vec::new();
    if let Some(dir) = std::env::current_exe()
        .ok()
        .and_then(|exe| exe.parent().map(Path::to_path_buf))
    {
        out.push(("the program's own folder", dir));
    }
    if let Some(home) = std::env::var_os("USERPROFILE") {
        out.push((
            "the Gremlin Platforms folder",
            PathBuf::from(home).join(gremlin_core::data_folder::USER_DATA_FOLDER),
        ));
    }
    out
}

fn nothing_in_modes(back: bool) -> String {
    format!(
        "Manage Modes has nothing to {}.",
        if back { "undo" } else { "redo" }
    )
}

/// Registers the calls over the running program (C1 calls this beside `profile_calls`).
pub(crate) fn register(api: &Arc<ControlApi>, engine: Arc<Engine>, backend: usize) {
    let window: Option<Arc<dyn Window>> =
        (backend != 0).then(|| Arc::new(BackendObject(backend)) as Arc<dyn Window>);
    let journal = Arc::new(Journal::default());
    *lock(&PROGRAM_JOURNAL) = Some(Arc::clone(&journal));
    let running = Arc::clone(&engine);
    let run_mode = Arc::clone(&engine);
    let vjoy = Arc::clone(&engine);
    let world = World {
        open: Arc::new(ProgramOpen),
        claims: Arc::new(crate::plugin_host::program::ProgramClaims),
        unclaim: Arc::new(program_unclaim),
        api_ticks: Mutex::new(Vec::new()),
        guarded_folders: Arc::new(program_guarded_folders),
        env_for: Arc::new(|tag: &str, behavior: InputType| {
            program_profile().map_or_else(CreateEnv::default, |h| h.create_env_for(tag, behavior))
        }),
        load_context: Arc::new(|| {
            program_profile().map_or_else(LoadContext::default, |h| h.load_context())
        }),
        write_file: Arc::new(|path: &Path, bytes: &[u8]| {
            let clock = gremlin_core::clock::program();
            gremlin_core::module_file_io::write_bytes(path, bytes, clock.as_ref())
                .map_err(|e| e.text)
        }),
        window,
        running: Arc::new(move || running.run_active()),
        run_mode: Arc::new(move || {
            if !run_mode.run_active() {
                return None;
            }
            run_mode.state()["mode"].as_str().map(str::to_owned)
        }),
        pane_dirty: Arc::new(gremlin_ui::plugins_port::pane_has_changes),
        modes_replay: Arc::new(program_modes_replay),
        modes_edit: Arc::new(program_modes_edit),
        options_macro_delay: Arc::new(|| {
            gremlin_ui::profile_qml::port().map_or(0.05, |p| p.options_macro_delay())
        }),
        vjoy_axes: Arc::new(|| {
            gremlin_ui::profile_qml::port().map_or_else(Vec::new, |p| p.vjoy_axes())
        }),
        scripts: Arc::new(|| lock(&PROGRAM_SCRIPTS).clone()),
        library: Arc::new(|| lock(&PROGRAM_LIBRARY).clone()),
        plugin_undo: Arc::new(|plugin: &str| {
            let port = gremlin_ui::plugins_port::port()?;
            serde_json::from_str(&port.undo(plugin)).ok()
        }),
        pack_undo: Arc::new(super::pack_calls::undo_import),
        vjoy_output: Arc::new(move || !vjoy.output_vjoy_ids().is_empty()),
        journal,
    };
    register_over(api, Arc::new(world));
}

/// The calls over any world (the tests').
pub(crate) fn register_over(api: &Arc<ControlApi>, world: Arc<World>) {
    let str_arg = |help: &str| Arg::new(ArgType::Str).help(help);
    let reg = |name: &str,
               spec: CallSpec,
               f: fn(&World, &Map<String, Value>) -> Result<Value, CallError>| {
        let w = Arc::clone(&world);
        api.register(name, spec.main_thread(), Arc::new(move |args| f(&w, args)));
    };
    reg(
        "profile.state",
        CallSpec::new("The open profile: file, unsaved changes (exact and the title's *), modes, Run, edit lock.")
            .reads(),
        profile_state,
    );
    reg(
        "profile.get",
        CallSpec::new("The open profile as the pages see it: a summary, its text {part: xml}, its settings or its scripts.")
            .arg(
                "part",
                str_arg("What to give: summary (default), xml, settings or scripts.").choices(vec![
                    json!("summary"),
                    json!("xml"),
                    json!("settings"),
                    json!("scripts"),
                ]),
            )
            .arg(
                "keep_unfinished",
                Arg::new(ArgType::Bool).help("xml: keep unfinished actions (default false)."),
            )
            .reads(),
        profile_get,
    );
    reg(
        "profile.export",
        CallSpec::new("Writes a copy of the open profile to a file {path}; the open profile, its unsaved state and History stay as they are. Never into the program's own folder, the Gremlin Platforms folder or onto the open profile's own file.")
            .arg("path", str_arg("The copy's full path.").required())
            .arg("overwrite", Arg::new(ArgType::Bool).help("Replace a file that is there.")),
        profile_export,
    );
    reg(
        "profile.import",
        CallSpec::new("Adds another profile file's bindings {path} to the open profile, as one API Undo step.")
            .timeout(IMPORT_LIMIT)
            .arg("path", str_arg("The other profile's full path.").required())
            .arg(
                "mode",
                str_arg("merge (default: an input with bindings in both is left out) or replace_inputs.")
                    .choices(vec![json!("merge"), json!("replace_inputs")]),
            ),
        profile_import,
    );
    let scope = || {
        str_arg("Whose Undo: api (default, the API's own changes), modes, library, plugin, pack (the last Device Pack import), search.")
            .choices(vec![
                json!("api"),
                json!("modes"),
                json!("library"),
                json!("plugin"),
                json!("pack"),
                json!("search"),
            ])
    };
    reg(
        "undo",
        CallSpec::new("Takes back the newest change of a scope {scope}.")
            .arg("scope", scope())
            .arg("plugin", str_arg("scope plugin: the plugin's id."))
            .arg(
                "force",
                Arg::new(ArgType::Bool)
                    .help("scope pack: undo even if the device changed after the import."),
            ),
        undo,
    );
    reg(
        "redo",
        CallSpec::new("Puts back the change undone last {scope}.").arg("scope", scope()),
        redo,
    );
    reg(
        "undo.list",
        CallSpec::new("The steps Undo and Redo would take, per scope.").reads(),
        undo_list,
    );
    let filter = |spec: CallSpec| {
        spec.arg("device", str_arg("A device id."))
            .arg("mode", str_arg("A mode's name."))
            .arg(
                "input",
                Arg::new(ArgType::Object).help("{type: button|axis|hat|key, id}."),
            )
    };
    reg(
        "bindings.list",
        filter(CallSpec::new("The open profile's bindings, filtered."))
            .arg(
                "limit",
                Arg::new(ArgType::Int)
                    .min(1.0)
                    .help("At most this many (default 200)."),
            )
            .arg(
                "offset",
                Arg::new(ArgType::Int).min(0.0).help("Skip this many."),
            )
            .reads(),
        bindings_list,
    );
    reg(
        "bindings.get",
        CallSpec::new("One binding {id} (its root action's id, or any action's in it), with its actions' settings.")
            .arg("id", str_arg("The binding's or an action's id.").required())
            .reads(),
        bindings_get,
    );
    reg(
        "bindings.add",
        CallSpec::new("Adds a binding with one action {device, input, action: {type, settings}}; Undo takes it back.")
            .arg("device", str_arg("The device's id.").required())
            .arg(
                "input",
                Arg::new(ArgType::Object)
                    .required()
                    .help("{type: button|axis|hat|key, id, direction?}; a hat direction works as a button."),
            )
            .arg("mode", str_arg("The mode (default: the one shown, else the first)."))
            .arg(
                "action",
                Arg::new(ArgType::Object)
                    .required()
                    .help("{type: <tag from actions.types>, settings: {name: value}}; Map to Keyboard takes settings.keys [{scan, extended}]."),
            )
            .arg("behavior", str_arg("button: an axis works as a button."))
            .arg("note", str_arg("The binding's Note."))
            .arg("replace", Arg::new(ArgType::Bool).help("The input's other bindings go."))
            .wait_flag(),
        bindings_add,
    );
    reg(
        "bindings.set",
        CallSpec::new(
            "Changes an action's settings {id, settings}, or a binding's Note or Treat as {id, note, treat_as}; Undo takes it back.",
        )
        .arg(
            "id",
            str_arg("The action's id (a binding's id for its Note).").required(),
        )
        .arg(
            "settings",
            Arg::new(ArgType::Object).help("{name: value}, names from bindings.get."),
        )
        .arg(
            "note",
            Arg::new(ArgType::Str)
                .allow_empty()
                .help("The binding's Note."),
        )
        .arg(
            "treat_as",
            str_arg("The binding's Treat as: button, axis or hat (an axis or hat can work as a button); it removes the binding's actions, so that needs confirm: true.")
                .choices(vec![json!("button"), json!("axis"), json!("hat")]),
        )
        .arg(
            "confirm",
            Arg::new(ArgType::Bool).help("Needed by a treat_as that removes actions."),
        )
        .wait_flag(),
        bindings_set,
    );
    reg(
        "bindings.remove",
        CallSpec::new("Removes a binding {id}; Undo puts it back.")
            .arg("id", str_arg("The binding's id.").required())
            .wait_flag(),
        bindings_remove,
    );
    reg(
        "bindings.move",
        CallSpec::new("Moves a binding to place {to} in its input, or an action {id, parent} inside its parent.")
            .arg("id", str_arg("The binding's or the action's id.").required())
            .arg("to", Arg::new(ArgType::Int).required().min(0.0).help("The new place, from 0."))
            .arg("parent", str_arg("For an action: its parent action's id."))
            .arg("selector", str_arg("For an action: the parent's list (default actions)."))
            .wait_flag(),
        bindings_move,
    );
    reg(
        "actions.types",
        CallSpec::new("The action types, the inputs each works on, and (details) their settings.")
            .arg("input", str_arg("Only types for button, axis, hat or key."))
            .arg(
                "details",
                Arg::new(ArgType::Bool).help("Each type's settings."),
            )
            .reads(),
        actions_types,
    );
    reg(
        "modes.list",
        CallSpec::new("The open profile's modes, the one shown, the Run's and the Startup Mode.")
            .reads(),
        modes_list,
    );
    parts::register(api, &world);
    reg(
        "modes.switch",
        CallSpec::new("Shows (and while running, switches the Run to) a mode {mode}.")
            .arg("mode", str_arg("The mode's name.").required())
            .wait_flag(),
        modes_switch,
    );
}

// ---- small helpers ---------------------------------------------------------------------

fn not_ready(text: &str) -> CallError {
    CallError::new(text, Code::NotReady)
}

fn bad(text: impl Into<String>) -> CallError {
    CallError::new(text, Code::BadArgs)
}

fn not_found(text: impl Into<String>) -> CallError {
    CallError::new(text, Code::NotFound)
}

fn text_arg<'a>(args: &'a Map<String, Value>, name: &str) -> Option<&'a str> {
    args.get(name).and_then(Value::as_str)
}

fn flag(args: &Map<String, Value>, name: &str) -> bool {
    args.get(name).and_then(Value::as_bool).unwrap_or(false)
}

/// `f` over the open profile; `not_ready` when none is open.
fn with_model<T>(
    w: &World,
    f: impl FnOnce(&mut ProfileModel) -> Result<T, CallError>,
) -> Result<T, CallError> {
    let mut f = Some(f);
    let mut out: Result<T, CallError> = Err(not_ready(NO_PROFILE));
    w.open.with(&mut |model| {
        if let (Some(model), Some(f)) = (model, f.take()) {
            out = f(model);
        }
    });
    out
}

/// The window's answer to a call with no arguments (None without a window or an answer).
fn window_value(w: &World, name: &str) -> Option<Value> {
    w.window.as_ref()?.call(name, &json!([])).ok()
}

/// The mode the toolbar shows ("" when the window can't say).
fn shown_mode(w: &World) -> Option<String> {
    window_value(w, "current_mode")
        .and_then(|v| v.as_str().map(str::to_owned))
        .filter(|m| !m.is_empty())
}

/// The refusals of every write, before the profile is lent: an action pane with edits not
/// applied (a window read, never inside a lend).
fn pane_check(w: &World) -> Result<(), CallError> {
    if (w.pane_dirty)() {
        return Err(not_ready(PANE_OPEN));
    }
    Ok(())
}

/// The refusals of every write inside the lend: running, an open pane on one of the inputs.
fn edit_check(model: &ProfileModel, keys: &[InputKey]) -> Result<(), CallError> {
    if model.edits_locked() {
        return Err(not_ready(RUNNING));
    }
    if model
        .drafts()
        .iter()
        .any(|d| d.real().is_some_and(|real| keys.contains(real)))
    {
        return Err(not_ready(PANE_ON_INPUT));
    }
    Ok(())
}

/// The inputs as they are now (for a step's before or after).
fn snapshots(model: &ProfileModel, keys: &[InputKey]) -> Vec<Option<InputSnapshot>> {
    keys.iter()
        .map(|k| model.input_snapshot_keeping_empty(k))
        .collect()
}

/// Puts the inputs back as they were (a write that failed half way).
fn put_back(model: &mut ProfileModel, keys: &[InputKey], before: &[Option<InputSnapshot>]) {
    for (key, snapshot) in keys.iter().zip(before).rev() {
        let _ = model.put_input(key, snapshot.as_ref(), false);
    }
}

/// One journal step of a write. The inputs it changed are remembered by the model, so
/// their History entries are marked "(by API)" whoever saves (13 S7).
fn step_of(
    model: &mut ProfileModel,
    text: String,
    keys: Vec<InputKey>,
    before: Vec<Option<InputSnapshot>>,
) -> Step {
    let after = snapshots(model, &keys);
    let changed: Vec<InputKey> = keys
        .iter()
        .zip(before.iter().zip(&after))
        .filter(|(_, (b, a))| b != a)
        .map(|(k, _)| k.clone())
        .collect();
    model.mark_api_changed(&changed);
    Step {
        profile: model.id(),
        text,
        inputs: keys
            .into_iter()
            .zip(before)
            .zip(after)
            .map(|((key, before), after)| Touched { key, before, after })
            .collect(),
        settings: None,
        replay: None,
    }
}

/// The journal keeps steps of the open profile only (another one opened since drops them).
fn follow_profile(w: &World) {
    let mut current = None;
    w.open.with(&mut |model| current = model.map(|m| m.id()));
    w.journal.forget_other_profiles(current);
}

/// A step made: kept for Undo, the pages told, logged.
fn finish_step(w: &World, step: Step) -> String {
    let text = step.text.clone();
    w.journal.push(step);
    w.open.announce();
    ::log::info!(target: "system", "API: {text}");
    text
}

fn input_type_of(name: &str) -> Result<InputType, CallError> {
    match name {
        "button" => Ok(InputType::JoystickButton),
        "axis" => Ok(InputType::JoystickAxis),
        "hat" => Ok(InputType::JoystickHat),
        "key" => Ok(InputType::Keyboard),
        other => Err(bad(format!(
            "The input type '{other}' is not one of button, axis, hat, key."
        ))),
    }
}

/// The input of `args` (device, input, mode): its key and the hat direction asked for.
fn key_of(w: &World, args: &Map<String, Value>) -> Result<(InputKey, Option<String>), CallError> {
    let device = text_arg(args, "device").unwrap_or_default();
    let input = args.get("input").cloned().unwrap_or(Value::Null);
    let kind = input_type_of(input["type"].as_str().unwrap_or_default())?;
    let id = input["id"]
        .as_i64()
        .ok_or_else(|| bad("The input needs a whole-number id."))?;
    let direction = input["direction"].as_str().map(str::to_owned);
    if direction.is_some() && kind != InputType::JoystickHat {
        return Err(bad("Only a hat has directions."));
    }
    if let Some(d) = &direction {
        gremlin_core::event::HatDirection::from_name(d)
            .map_err(|_| bad(format!("'{d}' is not a hat direction.")))?;
    }
    let mode = text_arg(args, "mode")
        .map(str::to_owned)
        .or_else(|| shown_mode(w))
        .unwrap_or_default();
    Ok((InputKey::new(device, kind, id, &mode), direction))
}

/// The mode of a key: given, else the profile's first.
fn with_mode(model: &ProfileModel, mut key: InputKey) -> Result<InputKey, CallError> {
    if key.mode.is_empty() {
        key.mode = model.first_mode();
    }
    if !model.mode_exists(&key.mode) {
        return Err(not_found(format!(
            "The profile has no mode '{}'.",
            key.mode
        )));
    }
    Ok(key)
}

/// Where a binding is: its input and place, by its root action's id.
fn find_binding(model: &ProfileModel, root: &str) -> Option<(InputKey, usize)> {
    model.inputs().find_map(|input| {
        input
            .bindings
            .iter()
            .position(|b| b.root_action == root)
            .map(|index| (InputKey::of(input), index))
    })
}

/// The binding holding an action anywhere in its tree.
fn find_binding_holding(model: &ProfileModel, id: &str) -> Option<(InputKey, usize)> {
    if let Some(found) = find_binding(model, id) {
        return Some(found);
    }
    model.inputs().find_map(|input| {
        input
            .bindings
            .iter()
            .position(|b| {
                model.action(&b.root_action).is_some_and(|root| {
                    walk_actions(model.document(), root)
                        .iter()
                        .any(|a| a.attribute("id") == Some(id))
                })
            })
            .map(|index| (InputKey::of(input), index))
    })
}

fn unknown_binding(id: &str) -> CallError {
    not_found(format!("No binding or action '{id}' in the open profile."))
}

/// The device's name as the open profile stored it.
fn device_name(model: &ProfileModel, device: &str) -> String {
    model
        .document()
        .devices
        .iter()
        .find(|d| d.device_id.eq_ignore_ascii_case(device))
        .map(|d| d.device_name.clone())
        .unwrap_or_default()
}

/// An action's settings: {name: value text}.
fn properties_of(action: &Element) -> Map<String, Value> {
    let mut out = Map::new();
    for p in action.elements().filter(|e| e.tag == "property") {
        let Some(name) = p.child("name").and_then(Element::text) else {
            continue;
        };
        let value = p.child("value").and_then(Element::text).unwrap_or_default();
        out.insert(name, json!(value));
    }
    out
}

/// Map to Keyboard's keys: [{scan, extended}].
fn keys_of(action: &Element) -> Vec<Value> {
    action
        .elements()
        .filter(|e| e.tag == "input")
        .map(|input| {
            let scan = property_text(input, "scan-code")
                .and_then(|t| t.trim().parse::<u32>().ok())
                .unwrap_or(0);
            let extended = property_text(input, "is-extended")
                .is_some_and(|t| t.trim().eq_ignore_ascii_case("true"));
            json!({"scan": scan, "extended": extended})
        })
        .collect()
}

fn unfinished(model: &ProfileModel, action: &Element) -> bool {
    model.rules().is_some_and(|r| !r.is_valid(action))
}

/// One action of a binding as the API shows it.
fn action_json(model: &ProfileModel, action: &Element, details: bool) -> Value {
    let tag = action.attribute("type").unwrap_or_default();
    let mut out = json!({
        "id": action.attribute("id").unwrap_or_default(),
        "type": tag,
        "name": action_name(tag),
        "unfinished": unfinished(model, action),
    });
    if details {
        out["settings"] = Value::Object(properties_of(action));
        if tag == "map-to-keyboard" {
            out["keys"] = Value::Array(keys_of(action));
        }
        let id = action.attribute("id").unwrap_or_default();
        if let Some(children) = model.container(id, "actions") {
            out["actions"] = json!(children);
        }
    }
    out
}

/// One binding as `bindings.list` gives it.
fn binding_row(model: &ProfileModel, input: &Input, index: usize) -> Value {
    let key = InputKey::of(input);
    let binding = &input.bindings[index];
    let root = model.action(&binding.root_action);
    let actions: Vec<Value> = model
        .container(&binding.root_action, "actions")
        .unwrap_or_default()
        .iter()
        .filter_map(|id| model.action(id))
        .map(|a| action_json(model, a, false))
        .collect();
    let direction = binding
        .virtual_button
        .as_ref()
        .and_then(|vb| vb.child("hat-direction"))
        .and_then(Element::text);
    let mut input_json = json!({"type": key.input_type.name(), "id": key.input_id});
    if let Some(direction) = direction {
        input_json["direction"] = json!(direction);
    }
    json!({
        "id": binding.root_action,
        "device": input.device_id,
        "device_name": device_name(model, &input.device_id),
        "mode": input.mode,
        "input": input_json,
        "index": index,
        "behavior": binding.behavior,
        "note": binding_note(root),
        "actions": actions,
    })
}

// ---- profile ---------------------------------------------------------------------------

/// `profile.state`.
fn profile_state(w: &World, _args: &Map<String, Value>) -> Result<Value, CallError> {
    let mut state = with_model(w, |model| {
        let path = model
            .fpath()
            .map(|p| p.display().to_string())
            .unwrap_or_default();
        let name = model.fpath().and_then(|p| p.file_stem()).map_or_else(
            || "Untitled".to_owned(),
            |s| s.to_string_lossy().into_owned(),
        );
        Ok(json!({
            "path": path,
            "name": name,
            "unsaved": model.has_unsaved_changes(),
            "title_star": model.looks_unsaved(),
            "modes": model.mode_names(),
            "edit_locked": model.edits_locked(),
            "unfinished": model.unfinished_actions().len(),
            "load_warnings": model.load_warnings(),
        }))
    })?;
    // The window and the Run are asked with the profile let go.
    let window = window_value(w, "state").unwrap_or(Value::Null);
    let starting = window["starting"].as_bool().unwrap_or(false);
    let run = if starting {
        "starting"
    } else if (w.running)() {
        "running"
    } else {
        "stopped"
    };
    state["run"] = json!(run);
    state["mode"] = json!(shown_mode(w));
    state["run_mode"] = json!((w.run_mode)());
    state["paused"] = window_value(w, "gremlin_paused").unwrap_or(Value::Null);
    state["pane_open"] = json!((w.pane_dirty)());
    for field in ["load_problem", "last_save_problem", "recovery_offer"] {
        state[field] = window.get(field).cloned().unwrap_or(Value::Null);
    }
    Ok(state)
}

/// `profile.get`.
fn profile_get(w: &World, args: &Map<String, Value>) -> Result<Value, CallError> {
    let part = text_arg(args, "part").unwrap_or("summary");
    let keep = flag(args, "keep_unfinished");
    // These two are read through their owners, which lend the profile themselves (S68).
    match part {
        "settings" => return parts::settings_now(w),
        "scripts" => return parts::scripts_now(w),
        _ => {}
    }
    with_model(w, |model| {
        if part == "xml" {
            let xml = if keep {
                model.xml_text_keeping_unfinished()
            } else {
                model.xml_text()
            };
            if xml.len() > XML_LIMIT {
                return Err(CallError::new(
                    format!(
                        "The profile's text is {} bytes, too big for one answer; use profile.export.",
                        xml.len()
                    ),
                    Code::TooLarge,
                ));
            }
            return Ok(json!({"bytes": xml.len(), "xml": xml}));
        }
        let devices: Vec<Value> = model
            .document()
            .devices
            .iter()
            .map(|d| {
                let inputs: Vec<&Input> = model
                    .inputs()
                    .filter(|i| i.device_id == d.device_id)
                    .collect();
                json!({
                    "id": d.device_id,
                    "name": d.device_name,
                    "inputs": inputs.len(),
                    "bindings": inputs.iter().map(|i| i.bindings.len()).sum::<usize>(),
                })
            })
            .collect();
        let modes: Vec<Value> = model
            .mode_list()
            .iter()
            .map(|m| json!({"name": m.name, "parent": m.parent}))
            .collect();
        Ok(json!({
            "path": model.fpath().map(|p| p.display().to_string()),
            "devices": devices,
            "modes": modes,
            "actions": model.library().len(),
            "unfinished": model.unfinished_actions(),
            "load_warnings": model.load_warnings(),
        }))
    })
}

/// `profile.export` (answer 8a): a copy, the open profile untouched (no new path, still
/// unsaved, no History entry, Search doesn't re-read it).
fn profile_export(w: &World, args: &Map<String, Value>) -> Result<Value, CallError> {
    let path = Path::new(text_arg(args, "path").unwrap_or_default());
    if !path.is_absolute() {
        return Err(bad("Give the full path."));
    }
    // S69, Q5: never into the program's own files.
    let target = folded(path);
    if let Some((what, _)) = (w.guarded_folders)()
        .into_iter()
        .find(|(_, dir)| target.starts_with(folded(dir)))
    {
        return Err(CallError::new(
            format!(
                "'{}' is inside {what}; profile.export writes copies elsewhere.",
                path.display()
            ),
            Code::Refused,
        ));
    }
    if path.exists() && !flag(args, "overwrite") {
        return Err(CallError::new(
            format!(
                "The file '{}' is there already; give overwrite: true to replace it.",
                path.display()
            ),
            Code::Refused,
        ));
    }
    let (text, devices) = with_model(w, |model| {
        // Writing over the open profile's own file would be a Save without History.
        if model.fpath().is_some_and(|own| folded(own) == target) {
            return Err(CallError::new(
                "That is the open profile's own file; profile.save saves it.",
                Code::Refused,
            ));
        }
        Ok((model.xml_text(), model.document().devices.len()))
    })?;
    // As a Save writes it: UTF-8 with a byte order mark.
    let mut bytes = "\u{feff}".as_bytes().to_vec();
    bytes.extend_from_slice(text.as_bytes());
    (w.write_file)(path, &bytes).map_err(|reason| {
        CallError::failed(format!(
            "The copy couldn't be written to '{}': {reason}",
            path.display()
        ))
    })?;
    ::log::info!(target: "system", "API: the open profile was copied to {}", path.display());
    Ok(json!({"path": path.display().to_string(), "bytes": bytes.len(), "devices": devices}))
}

/// A path as one spelling: full, backslashes, lower case (Windows paths ignore case).
fn folded(path: &Path) -> PathBuf {
    let full = std::path::absolute(path).unwrap_or_else(|_| path.to_path_buf());
    PathBuf::from(full.display().to_string().replace('/', "\\").to_lowercase())
}

/// `profile.import` (answer 8a, S69): another profile's bindings added to the open one, as
/// one API Undo step. An input with bindings in both is left out (merge) or replaced
/// (replace_inputs); a mode or a device the open profile lacks is left out, never made. Each
/// one left out says why.
fn profile_import(w: &World, args: &Map<String, Value>) -> Result<Value, CallError> {
    let path = Path::new(text_arg(args, "path").unwrap_or_default());
    if !path.is_absolute() {
        return Err(bad("Give the full path."));
    }
    if !path.is_file() {
        return Err(not_found(format!("No profile file '{}'.", path.display())));
    }
    let replace = text_arg(args, "mode") == Some("replace_inputs");
    let raw = std::fs::read(path).map_err(|e| {
        CallError::failed(format!(
            "The profile '{}' couldn't be read: {e}.",
            path.display()
        ))
    })?;
    let text = String::from_utf8_lossy(&raw);
    let text = text.trim_start_matches('\u{feff}');
    let other =
        ProfileModel::load(text, Some(path.to_path_buf()), &(w.load_context)()).map_err(|e| {
            CallError::failed(format!(
                "The profile '{}' couldn't be read: {e}",
                path.display()
            ))
        })?;
    // (key, the input and its actions, the device's name in the file)
    let incoming: Vec<(InputKey, InputSnapshot, String)> = other
        .inputs()
        .filter(|i| !i.bindings.is_empty())
        .filter_map(|i| {
            let key = InputKey::of(i);
            let snap = other.input_snapshot(&key)?;
            let name = device_name(&other, &key.device_id);
            Some((key, snap, name))
        })
        .collect();
    pane_check(w)?;
    follow_profile(w);
    let file = path.display().to_string();
    let (answer, step) = with_model(w, |model| {
        let mut left_out = Vec::new();
        let mut replaced = 0;
        let mut take: Vec<&(InputKey, InputSnapshot, String)> = Vec::new();
        for item in &incoming {
            let (key, _, name) = item;
            let why = if !model.mode_exists(&key.mode) {
                Some(format!("The mode '{}' isn't in the profile.", key.mode))
            } else if !has_device(model, &key.device_id) {
                let shown = if name.is_empty() {
                    &key.device_id
                } else {
                    name
                };
                Some(format!("The device '{shown}' isn't in the profile."))
            } else if model.input(key).is_some_and(|i| !i.bindings.is_empty()) {
                if replace {
                    replaced += 1;
                    None
                } else {
                    Some(
                        "It has bindings in the open profile too; mode: replace_inputs replaces them."
                            .to_owned(),
                    )
                }
            } else {
                None
            };
            match why {
                Some(why) => left_out.push(json!({
                    "input": key.descriptor(),
                    "device": key.device_id,
                    "mode": key.mode,
                    "why": why,
                })),
                None => take.push(item),
            }
        }
        let keys: Vec<InputKey> = take.iter().map(|t| t.0.clone()).collect();
        edit_check(model, &keys)?;
        let before = snapshots(model, &keys);
        let library_before: std::collections::HashSet<String> = model
            .library()
            .iter()
            .filter_map(|a| a.attribute("id").map(str::to_owned))
            .collect();
        for (key, snap, _) in &take {
            // The device's name is filled in at the next Save (as for any new input), so
            // Undo puts the profile back exactly.
            let done = (|| {
                if model.input(key).is_some() {
                    model.put_input(key, None, false)?;
                }
                model.add_inputs(
                    &key.device_id,
                    std::slice::from_ref(&snap.input),
                    &snap.actions,
                    true,
                )
            })();
            if let Err(e) = done {
                put_back(model, &keys, &before);
                // Library actions the failed import added go too (none is used now).
                let added: Vec<String> = model
                    .library()
                    .iter()
                    .filter_map(|a| a.attribute("id"))
                    .filter(|id| !library_before.contains(*id))
                    .map(str::to_owned)
                    .collect();
                model.release(&added);
                return Err(CallError::failed(format!(
                    "The bindings of '{file}' couldn't be added: {e}"
                )));
            }
        }
        let added = keys.len() - replaced;
        let text = format!("Import the bindings of {file}");
        let step = step_of(model, text, keys, before);
        Ok((
            json!({
                "added": added,
                "replaced": replaced,
                "left_out": left_out,
                "undo": !step.inputs.is_empty(),
            }),
            step,
        ))
    })?;
    if !step.inputs.is_empty() {
        finish_step(w, step);
    }
    Ok(answer)
}

/// The open profile has the device: inputs of it, or its name in the device list.
fn has_device(model: &ProfileModel, device: &str) -> bool {
    model
        .device_order()
        .iter()
        .any(|d| d.eq_ignore_ascii_case(device))
        || model
            .document()
            .devices
            .iter()
            .any(|d| d.device_id.eq_ignore_ascii_case(device))
}

// ---- Undo ------------------------------------------------------------------------------

fn undo(w: &World, args: &Map<String, Value>) -> Result<Value, CallError> {
    replay(w, args, true)
}

fn redo(w: &World, args: &Map<String, Value>) -> Result<Value, CallError> {
    replay(w, args, false)
}

/// `undo` / `redo` with a scope (answer 7a). A bare call is the API's own changes: it never
/// reaches a window's Undo the user is looking at.
fn replay(w: &World, args: &Map<String, Value>, back: bool) -> Result<Value, CallError> {
    let word = if back { "Undid" } else { "Redid" };
    let refused = |text: String| {
        let code = if text == RUNNING || text == NO_PROFILE {
            Code::NotReady
        } else {
            Code::Refused
        };
        CallError::new(text, code)
    };
    match text_arg(args, "scope").unwrap_or("api") {
        "modes" => {
            let label = (w.modes_replay)(back).map_err(refused)?;
            Ok(json!({"ok": true, "scope": "modes", "text": format!("{word}: {label}")}))
        }
        "library" => {
            if !back {
                return Err(CallError::new(
                    "The Device Library's Redo is in its window only.",
                    Code::Refused,
                ));
            }
            let library =
                (w.library)().ok_or_else(|| not_ready("The Device Library isn't available."))?;
            let (title, _) = (library.texts)();
            if title.is_empty() {
                return Err(refused(
                    "The Device Library has nothing to undo.".to_owned(),
                ));
            }
            (library.undo)().map_err(refused)?;
            Ok(
                json!({"ok": true, "scope": "library", "text": format!("{word}: {}", title.trim_start_matches("Undo "))}),
            )
        }
        "plugin" => {
            if !back {
                return Err(CallError::new(
                    "A plugin's changes have Undo only, no Redo.",
                    Code::Refused,
                ));
            }
            let plugin = text_arg(args, "plugin")
                .filter(|p| !p.is_empty())
                .ok_or_else(|| bad("Name the plugin: plugin: <id>."))?;
            let answer = (w.plugin_undo)(plugin)
                .ok_or_else(|| not_ready("The plugins aren't available."))?;
            let text = answer["text"].as_str().unwrap_or_default().to_owned();
            if answer["ok"].as_bool() != Some(true) {
                return Err(refused(text));
            }
            Ok(json!({"ok": true, "scope": "plugin", "text": text}))
        }
        "pack" => {
            if !back {
                return Err(CallError::new(
                    "A device import has Undo only, no Redo.",
                    Code::Refused,
                ));
            }
            let undone = (w.pack_undo)((w.running)(), flag(args, "force"))?;
            // Restore Import changed bindings and modes the API's steps hold: they all go,
            // as after the import itself.
            w.journal.forget_all();
            Ok(undone)
        }
        "search" => Err(CallError::new(
            "Search's Undo belongs to its window.",
            Code::Refused,
        )),
        _ => {
            follow_profile(w);
            let text = if back {
                w.journal.undo(w.open.as_ref())
            } else {
                w.journal.redo(w.open.as_ref())
            }
            .map_err(refused)?;
            ::log::info!(target: "system", "API: {word}: {text}");
            let (unticked, ticked) = follow_ticks(w);
            let (undo, redo) = w.journal.texts();
            Ok(json!({
                "ok": true,
                "scope": "api",
                "text": format!("{word}: {text}"),
                "remaining_undo": undo.len(),
                "remaining_redo": redo.len(),
                "unticked": unticked,
                "ticked": ticked,
            }))
        }
    }
}

/// After the API's Undo or Redo (Q10): an output the API ticked is unticked when no binding
/// of the open profile maps to it any more, and ticked again when one does (a Redo). The
/// outputs (un)ticked, as "vJoy 1 Button 5". The module files are written with the profile
/// let go.
fn follow_ticks(w: &World) -> (Vec<String>, Vec<String>) {
    let mut current = None;
    w.open.with(&mut |model| current = model.map(|m| m.id()));
    let ticks: Vec<ApiTick> = {
        let mut held = lock(&w.api_ticks);
        held.retain(|t| Some(t.profile) == current);
        held.clone()
    };
    if ticks.is_empty() {
        return (Vec::new(), Vec::new());
    }
    let used: Vec<bool> = with_model(w, |model| {
        Ok(ticks
            .iter()
            .map(|t| maps_to(model, t.vjoy, t.kind, t.id))
            .collect())
    })
    .unwrap_or_default();
    let (mut unticked, mut ticked) = (Vec::new(), Vec::new());
    for (t, used) in ticks.iter().zip(used) {
        let name = format!("vJoy {} {} {}", t.vjoy, output_word(t.kind), t.id);
        match (used, w.claims.claimed(t.vjoy, t.kind, t.id)) {
            (false, Some(true)) => {
                if (w.unclaim)(t.vjoy, t.kind, t.id) {
                    unticked.push(name);
                } else {
                    ::log::warn!(target: "system", "API: {name} could not be unticked in its output module");
                }
            }
            (true, Some(false)) => {
                if w.claims.claim(t.vjoy, t.kind, t.id) {
                    ticked.push(name);
                } else {
                    ::log::warn!(target: "system", "API: {name} could not be ticked in its output module");
                }
            }
            _ => {}
        }
    }
    (unticked, ticked)
}

/// A binding of the profile maps to this vJoy output.
fn maps_to(model: &ProfileModel, vjoy: u32, kind: Kind, id: u32) -> bool {
    model.library().iter().any(|action| {
        vjoy_output_of(action) == Some((vjoy, kind, id))
            && action
                .attribute("id")
                .is_some_and(|a| !model.users_of(a).is_empty())
    })
}

/// `undo.list`.
fn undo_list(w: &World, _args: &Map<String, Value>) -> Result<Value, CallError> {
    follow_profile(w);
    let (undo, redo) = w.journal.texts();
    let modes = with_model(w, |m| {
        Ok(json!({
            "undo": m.mode_undo_label(),
            "redo": m.mode_redo_label(),
        }))
    })
    .unwrap_or(Value::Null);
    let library = (w.library)().map_or(Value::Null, |l| {
        let (undo, redo) = (l.texts)();
        json!({"undo": undo, "redo": redo})
    });
    Ok(json!({
        "api": {"undo": undo, "redo": redo},
        "modes": modes,
        "library": library,
        "pack": super::pack_calls::undo_state(),
    }))
}

// ---- bindings: read ----------------------------------------------------------------------

/// `bindings.list`.
fn bindings_list(w: &World, args: &Map<String, Value>) -> Result<Value, CallError> {
    let device = text_arg(args, "device").map(gremlin_core::profile_model::normalize_uuid);
    let mode = text_arg(args, "mode").map(str::to_owned);
    let input = match args.get("input") {
        Some(i) => Some((
            input_type_of(i["type"].as_str().unwrap_or_default())?,
            i["id"].as_i64(),
        )),
        None => None,
    };
    let limit = args.get("limit").and_then(Value::as_u64).unwrap_or(200) as usize;
    let offset = args.get("offset").and_then(Value::as_u64).unwrap_or(0) as usize;
    with_model(w, |model| {
        if let Some(mode) = &mode {
            if !model.mode_exists(mode) {
                return Err(not_found(format!("The profile has no mode '{mode}'.")));
            }
        }
        let mut rows = Vec::new();
        for i in model.inputs() {
            let key = InputKey::of(i);
            if device.as_ref().is_some_and(|d| *d != key.device_id)
                || mode.as_ref().is_some_and(|m| *m != key.mode)
                || input.is_some_and(|(t, id)| {
                    t != key.input_type || id.is_some_and(|id| id != key.input_id)
                })
            {
                continue;
            }
            for index in 0..i.bindings.len() {
                rows.push((i, index));
            }
        }
        let count = rows.len();
        let page: Vec<Value> = rows
            .into_iter()
            .skip(offset)
            .take(limit)
            .map(|(i, index)| binding_row(model, i, index))
            .collect();
        Ok(json!({
            "count": count,
            "truncated": offset + page.len() < count,
            "bindings": page,
        }))
    })
}

/// `bindings.get`.
fn bindings_get(w: &World, args: &Map<String, Value>) -> Result<Value, CallError> {
    let id = text_arg(args, "id").unwrap_or_default().to_owned();
    with_model(w, |model| {
        let (key, index) = find_binding_holding(model, &id).ok_or_else(|| unknown_binding(&id))?;
        let input = model.input(&key).ok_or_else(|| unknown_binding(&id))?;
        let mut row = binding_row(model, input, index);
        let root = &input.bindings[index].root_action;
        let tree: Vec<Value> = model
            .action(root)
            .map(|r| walk_actions(model.document(), r))
            .unwrap_or_default()
            .into_iter()
            .map(|a| action_json(model, a, true))
            .collect();
        row["tree"] = Value::Array(tree);
        Ok(row)
    })
}

/// `actions.types`: the plugin table, and each type's settings from one made in a scratch
/// profile (never the open one).
fn actions_types(w: &World, args: &Map<String, Value>) -> Result<Value, CallError> {
    let only = match text_arg(args, "input") {
        Some(name) => Some(input_type_of(name)?),
        None => None,
    };
    let details = flag(args, "details");
    let vjoy = (w.vjoy_output)();
    let mut scratch = details.then(|| ProfileModel::new_in(&(w.load_context)()));
    let mut types = Vec::new();
    for (tag, name, kinds) in gremlin_actions::plugin_table::PLUGINS {
        if only.is_some_and(|k| !kinds.contains(&k)) {
            continue;
        }
        let can_create = vjoy || *tag != "map-to-vjoy";
        let mut row = json!({
            "type": tag,
            "name": name,
            "inputs": kinds.iter().map(|k| k.name()).collect::<Vec<_>>(),
            "can_create": can_create,
            "why_not": if can_create { "" } else { "No vJoy device is set up as an output." },
        });
        if let Some(scratch) = scratch.as_mut() {
            let behavior = kinds.first().copied().unwrap_or(InputType::JoystickButton);
            let made = scratch
                .create_action(tag, behavior, None, false, &(w.env_for)(tag, behavior))
                .and_then(|id| scratch.action(&id).cloned());
            if let Some(action) = made {
                let fields: Vec<Value> = action
                    .elements()
                    .filter(|e| e.tag == "property")
                    .map(|p| {
                        json!({
                            "name": p.child("name").and_then(Element::text),
                            "type": p.attribute("type"),
                            "default": p.child("value").and_then(Element::text),
                        })
                    })
                    .collect();
                row["settings"] = Value::Array(fields);
                row["settable"] = json!(!holds_actions(&action));
            }
        }
        types.push(row);
    }
    Ok(json!({"types": types}))
}

/// The type holds other actions (Chain, Condition, Tempo...): not made by `bindings.add`
/// in batch 1 (answer 6a). Read from a made action's containers, not a list of tags.
fn holds_actions(action: &Element) -> bool {
    action
        .elements()
        .any(|e| e.tag != "input" && is_container(e))
        || action.attribute("type") == Some("root")
}

// ---- bindings: write ---------------------------------------------------------------------

/// The text of a setting's value for its property type; None when it doesn't fit.
fn value_text(kind: &str, value: &Value) -> Option<String> {
    match kind {
        "int" => value
            .as_i64()
            .or_else(|| value.as_str().and_then(|t| t.trim().parse().ok()))
            .map(|n| n.to_string()),
        "float" => value
            .as_f64()
            .or_else(|| value.as_str().and_then(|t| t.trim().parse().ok()))
            .map(|n| {
                let text = n.to_string();
                if text.contains('.') || text.contains('e') {
                    text
                } else {
                    format!("{text}.0")
                }
            }),
        "bool" => value
            .as_bool()
            .map(|b| crate::binding_builder::py_bool(b).to_owned()),
        _ => match value {
            Value::String(s) => Some(s.clone()),
            Value::Number(n) => Some(n.to_string()),
            Value::Bool(b) => Some(crate::binding_builder::py_bool(*b).to_owned()),
            _ => None,
        },
    }
}

/// Map to Keyboard's `keys` setting: [(scan code, extended)].
fn keys_setting(value: &Value) -> Result<Vec<(u16, bool)>, CallError> {
    let list = value
        .as_array()
        .ok_or_else(|| bad("keys is a list of {scan, extended}."))?;
    list.iter()
        .map(|k| {
            let scan = k["scan"]
                .as_u64()
                .and_then(|s| u16::try_from(s).ok())
                .ok_or_else(|| bad("Each key needs its scan code: {scan, extended}."))?;
            Ok((scan, k["extended"].as_bool().unwrap_or(false)))
        })
        .collect()
}

/// Writes named settings onto an action by each property's own type. The names changed,
/// or why not (an unknown name lists the known ones).
fn write_settings(
    action: &mut Element,
    settings: &Map<String, Value>,
) -> Result<Vec<String>, String> {
    let known: Vec<String> = properties_of(action).keys().cloned().collect();
    let title = action_title(action.attribute("type").unwrap_or_default());
    let mut changed = Vec::new();
    for (name, value) in settings {
        if name == "keys" && action.attribute("type") == Some("map-to-keyboard") {
            let keys = keys_setting(value).map_err(|e| e.text)?;
            action
                .children
                .retain(|n| !matches!(n, Node::Element(e) if e.tag == "input"));
            write_keys(action, &keys);
            changed.push(name.clone());
            continue;
        }
        let Some(kind) = gremlin_core::action_write::first_property(action, name)
            .map(|p| p.attribute("type").unwrap_or("string").to_owned())
        else {
            return Err(format!(
                "{title} has no setting '{name}'; it has: {}.",
                known.join(", ")
            ));
        };
        let text = value_text(&kind, value)
            .ok_or_else(|| format!("The setting '{name}' takes a {kind} value."))?;
        set_property(action, name, &kind, &text);
        changed.push(name.clone());
    }
    Ok(changed)
}

/// A Map to vJoy's output: (vjoy, kind, id).
fn vjoy_output_of(action: &Element) -> Option<(u32, Kind, u32)> {
    if action.attribute("type") != Some("map-to-vjoy") {
        return None;
    }
    let number =
        |name: &str| property_text(action, name).and_then(|t| t.trim().parse::<u32>().ok());
    let kind = match property_text(action, "vjoy-input-type")?.trim() {
        "axis" => Kind::Axis,
        "hat" => Kind::Hat,
        _ => Kind::Button,
    };
    Some((number("vjoy-device-id")?, kind, number("vjoy-input-id")?))
}

/// "Button" in "vJoy 1 Button 5" (the plugin window's words).
fn output_word(kind: Kind) -> &'static str {
    match kind {
        Kind::Button => "Button",
        Kind::Axis => "Axis",
        Kind::Hat => "Hat",
        Kind::Key => "Key",
    }
}

fn vjoy_not_set_up(vjoy: u32) -> CallError {
    not_ready(&format!(
        "vJoy {vjoy} is not set up as an output. Set it up first, then try again."
    ))
}

/// The binding's behaviour and virtual button for an input and the `behavior` asked for.
fn behavior_for(
    key: &InputKey,
    direction: Option<&str>,
    behavior: Option<&str>,
) -> Result<(InputType, Option<Element>), CallError> {
    if let Some(direction) = direction {
        let mut vb = Element::new("virtual-button");
        vb.children.push(Node::Element(Element::with_text(
            "hat-direction",
            direction,
        )));
        return Ok((InputType::JoystickButton, Some(vb)));
    }
    match behavior {
        None => Ok((key.input_type, None)),
        Some("button") if key.input_type == InputType::JoystickAxis => Ok((
            InputType::JoystickButton,
            default_virtual_button(InputType::JoystickAxis),
        )),
        Some(b) if b == key.input_type.name() => Ok((key.input_type, None)),
        Some(b) => Err(bad(format!(
            "A {} can't work as '{b}' (an axis can work as a button; a hat direction is given in input.direction).",
            key.input_type.name()
        ))),
    }
}

/// `bindings.add`.
fn bindings_add(w: &World, args: &Map<String, Value>) -> Result<Value, CallError> {
    let (key, direction) = key_of(w, args)?;
    let action = args.get("action").cloned().unwrap_or(Value::Null);
    let tag = action["type"].as_str().unwrap_or_default().to_owned();
    let Some((_, _, kinds)) = gremlin_actions::plugin_table::PLUGINS
        .iter()
        .find(|(t, _, _)| *t == tag)
    else {
        return Err(bad(format!(
            "No action type '{tag}' (actions.types lists them)."
        )));
    };
    let settings = match &action["settings"] {
        Value::Object(map) => map.clone(),
        Value::Null => Map::new(),
        _ => return Err(bad("action.settings is an object {name: value}.")),
    };
    let (behavior, virtual_button) =
        behavior_for(&key, direction.as_deref(), text_arg(args, "behavior"))?;
    if !kinds.contains(&behavior) {
        return Err(bad(format!(
            "{} doesn't work on a {}.",
            action_title(&tag),
            behavior.name()
        )));
    }
    if tag == "map-to-vjoy" && !(w.vjoy_output)() {
        return Err(not_ready("No vJoy device is set up as an output."));
    }
    let env = (w.env_for)(&tag, behavior);
    let note = text_arg(args, "note").unwrap_or_default().to_owned();
    let replace = flag(args, "replace");
    pane_check(w)?;
    follow_profile(w);
    let claims = Arc::clone(&w.claims);
    let (answer, step, tick) = with_model(w, |model| {
        let key = with_mode(model, key)?;
        edit_check(model, std::slice::from_ref(&key))?;
        let keys = vec![key.clone()];
        let before = snapshots(model, &keys);
        // A scratch action of the type: nested types are refused before anything changes.
        let made = build(
            model,
            NewBinding {
                key: key.clone(),
                behavior,
                virtual_button,
                replace,
                actions: vec![NewAction {
                    tag: tag.clone(),
                    env,
                    fill: Box::new(|_: &mut Element| {}),
                }],
                note,
                root_properties: Vec::new(),
            },
        );
        let fail = |model: &mut ProfileModel, error: CallError| {
            put_back(model, &keys, &before);
            Err(error)
        };
        let built = match made {
            Ok(built) => built,
            Err(text) if text == RUNNING => return fail(model, not_ready(RUNNING)),
            Err(text) => return fail(model, CallError::failed(text)),
        };
        let action_id = built.actions[0].clone();
        if model.action(&action_id).is_some_and(holds_actions) {
            return fail(
                model,
                bad(format!(
                    "{} holds other actions; bindings.add makes flat actions only for now.",
                    action_title(&tag)
                )),
            );
        }
        let written = model.edit_action_unnoted(&action_id, |a| write_settings(a, &settings));
        match written {
            Some(Ok(_)) => {}
            Some(Err(text)) => return fail(model, bad(text)),
            None => return fail(model, not_ready(RUNNING)),
        }
        let Some(action) = model.action(&action_id).cloned() else {
            return fail(model, CallError::failed("The action wasn't made."));
        };
        if unfinished(model, &action) {
            let why = model
                .rules()
                .map(|r| r.errors(&action).join(" "))
                .unwrap_or_default();
            return fail(
                model,
                bad(format!(
                    "{} isn't complete with these settings: {why}",
                    action_title(&tag)
                )),
            );
        }
        let mut tick = None;
        if let Some((vjoy, kind, id)) = vjoy_output_of(&action) {
            match claims.claimed(vjoy, kind, id) {
                None => return fail(model, vjoy_not_set_up(vjoy)),
                Some(false) => tick = Some((vjoy, kind, id)),
                Some(true) => {}
            }
        }
        let text = format!(
            "Add {} to {} {} in {}",
            action_title(&tag),
            key.input_type.name(),
            key.input_id,
            key.mode
        );
        let step = step_of(model, text, keys, before);
        Ok((
            json!({
                "id": built.root,
                "action_id": action_id,
                "index": built.index,
                "mode": key.mode,
                "undo": true,
            }),
            step,
            tick,
        ))
    })?;
    let mut answer = answer;
    // The module file is written with the profile let go, as the Applier does.
    let mut ticked = Vec::new();
    if let Some((vjoy, kind, id)) = tick {
        if claims.claim(vjoy, kind, id) {
            ticked.push(format!("vJoy {vjoy} {} {id}", output_word(kind)));
            let tick = ApiTick {
                profile: step.profile,
                vjoy,
                kind,
                id,
            };
            let mut held = lock(&w.api_ticks);
            if !held.contains(&tick) {
                held.push(tick);
            }
        } else {
            ::log::warn!(target: "system", "API: vJoy {vjoy} {} {id} could not be ticked in its output module", kind.name());
        }
    }
    answer["ticked"] = json!(ticked);
    answer["text"] = json!(finish_step(w, step));
    Ok(answer)
}

/// The behaviour a binding of `key`'s input may be treated as (`treat_as`): the input's own
/// type, or a button for an axis or a hat (04 S69); a key's binding has no Treat as.
fn treat_as_for(key: &InputKey, name: &str) -> Result<InputType, CallError> {
    let wanted = input_type_of(name)?;
    let own = key.input_type;
    let fits = match own {
        InputType::JoystickAxis | InputType::JoystickHat => {
            wanted == own || wanted == InputType::JoystickButton
        }
        InputType::JoystickButton => wanted == own,
        _ => false,
    };
    if !fits {
        return Err(bad(format!(
            "A binding of a {} can't be treated as '{name}' (an axis or a hat can be treated as a button).",
            own.name()
        )));
    }
    Ok(wanted)
}

/// `bindings.set`: an action's settings, or a binding's Note or Treat as.
fn bindings_set(w: &World, args: &Map<String, Value>) -> Result<Value, CallError> {
    let id = text_arg(args, "id").unwrap_or_default().to_owned();
    let settings = args
        .get("settings")
        .and_then(Value::as_object)
        .cloned()
        .unwrap_or_default();
    let note = text_arg(args, "note").map(str::to_owned);
    let treat_as = text_arg(args, "treat_as").map(str::to_owned);
    let confirm = flag(args, "confirm");
    if settings.is_empty() && note.is_none() && treat_as.is_none() {
        return Err(bad("Give settings, a note or treat_as."));
    }
    pane_check(w)?;
    follow_profile(w);
    let (answer, step) = with_model(w, |model| {
        let action = model
            .action(&id)
            .cloned()
            .ok_or_else(|| unknown_binding(&id))?;
        let keys = model.users_of(&id);
        if keys.is_empty() {
            return Err(unknown_binding(&id));
        }
        let is_root = action.attribute("type") == Some("root");
        if (note.is_some() || treat_as.is_some()) && !is_root {
            return Err(bad(
                "A Note and Treat as belong to a binding: give the binding's id.",
            ));
        }
        if is_root && !settings.is_empty() {
            return Err(bad(
                "A binding has no settings; give one of its actions' ids.",
            ));
        }
        edit_check(model, &keys)?;
        // Treat as (04 S69-S70): checked, and confirmed when it removes actions, before
        // anything changes.
        let behavior = match &treat_as {
            None => None,
            Some(name) => {
                let (key, index) = find_binding(model, &id).ok_or_else(|| unknown_binding(&id))?;
                let wanted = treat_as_for(&key, name)?;
                let now = model
                    .input(&key)
                    .and_then(|i| i.bindings.get(index))
                    .and_then(|b| InputType::from_name(&b.behavior).ok());
                if now == Some(wanted) {
                    None
                } else {
                    let actions = model.container(&id, "actions").map_or(0, |c| c.len());
                    if actions > 0 && !confirm {
                        return Err(CallError::new(
                            format!(
                                "Treating the binding as '{name}' removes its {actions} action(s); it needs confirm: true."
                            ),
                            Code::Refused,
                        ));
                    }
                    Some((key, index, wanted))
                }
            }
        };
        let before = snapshots(model, &keys);
        let was_valid = !unfinished(model, &action);
        let mut changed = Vec::new();
        if let Some((key, index, wanted)) = &behavior {
            if let Err(e) = model.set_behavior(key, *index, *wanted) {
                put_back(model, &keys, &before);
                return Err(CallError::failed(e.to_string()));
            }
            changed.push("treat_as".to_owned());
        }
        if let Some(note) = &note {
            model.edit_action(&id, |a| set_property(a, "action-label", "string", note));
            changed.push("note".to_owned());
        }
        if !settings.is_empty() {
            match model.edit_action(&id, |a| write_settings(a, &settings)) {
                Some(Ok(names)) => changed.extend(names),
                Some(Err(text)) => {
                    put_back(model, &keys, &before);
                    return Err(bad(text));
                }
                None => {
                    put_back(model, &keys, &before);
                    return Err(not_ready(RUNNING));
                }
            }
        }
        let now = model.action(&id).cloned();
        if let Some(now) = &now {
            if was_valid && unfinished(model, now) {
                let why = model
                    .rules()
                    .map(|r| r.errors(now).join(" "))
                    .unwrap_or_default();
                put_back(model, &keys, &before);
                return Err(bad(format!(
                    "That would leave the action incomplete: {why}"
                )));
            }
        }
        let used_by = keys.len();
        let text = format!(
            "Change {} ({})",
            action_title(action.attribute("type").unwrap_or_default()),
            changed.join(", ")
        );
        let step = step_of(model, text, keys, before);
        Ok((
            json!({"id": id, "changed": changed, "used_by": used_by, "undo": true}),
            step,
        ))
    })?;
    let mut answer = answer;
    answer["text"] = json!(finish_step(w, step));
    Ok(answer)
}

/// `bindings.remove`: shared actions stay with their other users (04 S71).
fn bindings_remove(w: &World, args: &Map<String, Value>) -> Result<Value, CallError> {
    let id = text_arg(args, "id").unwrap_or_default().to_owned();
    pane_check(w)?;
    follow_profile(w);
    let step = with_model(w, |model| {
        let (key, index) = find_binding(model, &id).ok_or_else(|| {
            not_found(format!(
                "No binding '{id}' in the open profile (give the binding's id)."
            ))
        })?;
        let keys = vec![key.clone()];
        edit_check(model, &keys)?;
        let before = snapshots(model, &keys);
        if let Err(e) = model.remove_binding(&key, index) {
            put_back(model, &keys, &before);
            return Err(CallError::failed(e.to_string()));
        }
        model.release(std::slice::from_ref(&id));
        let text = format!(
            "Remove a binding of {} {} in {}",
            key.input_type.name(),
            key.input_id,
            key.mode
        );
        Ok(step_of(model, text, keys, before))
    })?;
    let text = finish_step(w, step);
    Ok(json!({"removed": 1, "undo": true, "text": text}))
}

/// `bindings.move`: a binding's place in its input, or an action's place in its parent.
fn bindings_move(w: &World, args: &Map<String, Value>) -> Result<Value, CallError> {
    let id = text_arg(args, "id").unwrap_or_default().to_owned();
    let to = args.get("to").and_then(Value::as_u64).unwrap_or(0) as usize;
    let parent = text_arg(args, "parent").map(str::to_owned);
    let selector = text_arg(args, "selector").unwrap_or("actions").to_owned();
    pane_check(w)?;
    follow_profile(w);
    let step = with_model(w, |model| match &parent {
        None => {
            let (key, from) = find_binding(model, &id).ok_or_else(|| {
                not_found(format!(
                    "No binding '{id}' in the open profile (an action needs its parent)."
                ))
            })?;
            let count = model.input(&key).map_or(0, |i| i.bindings.len());
            if to >= count {
                return Err(bad(format!(
                    "The input has {count} bindings: 'to' is 0 to {}.",
                    count - 1
                )));
            }
            let keys = vec![key.clone()];
            edit_check(model, &keys)?;
            let before = snapshots(model, &keys);
            let binding = model.input(&key).map(|i| i.bindings[from].clone());
            let moved = binding.ok_or_else(|| unknown_binding(&id)).and_then(|b| {
                model
                    .remove_binding(&key, from)
                    .and_then(|()| model.insert_binding(&key, to, b))
                    .map_err(|e| CallError::failed(e.to_string()))
            });
            if let Err(e) = moved {
                put_back(model, &keys, &before);
                return Err(e);
            }
            let text = format!(
                "Move a binding of {} {} in {} to place {to}",
                key.input_type.name(),
                key.input_id,
                key.mode
            );
            Ok(step_of(model, text, keys, before))
        }
        Some(parent) => {
            let list = model.container(parent, &selector).ok_or_else(|| {
                not_found(format!("No action '{parent}' with a list '{selector}'."))
            })?;
            let from = list.iter().position(|x| *x == id).ok_or_else(|| {
                not_found(format!("The action '{id}' isn't in '{parent}' {selector}."))
            })?;
            if to >= list.len() {
                return Err(bad(format!(
                    "The list has {} actions: 'to' is 0 to {}.",
                    list.len(),
                    list.len() - 1
                )));
            }
            let keys = model.users_of(parent);
            edit_check(model, &keys)?;
            let before = snapshots(model, &keys);
            if let Err(e) = model.move_action(parent, &selector, from, to) {
                put_back(model, &keys, &before);
                return Err(CallError::failed(e.to_string()));
            }
            let text = format!("Move an action to place {to}");
            Ok(step_of(model, text, keys, before))
        }
    })?;
    let text = finish_step(w, step);
    Ok(json!({"index": to, "undo": true, "text": text}))
}

// ---- modes -------------------------------------------------------------------------------

/// `modes.list`.
fn modes_list(w: &World, _args: &Map<String, Value>) -> Result<Value, CallError> {
    let (modes, first, startup, undo, redo) = with_model(w, |m| {
        let modes: Vec<Value> = m
            .mode_list()
            .iter()
            .map(|mode| {
                json!({
                    "name": mode.name,
                    "parent": mode.parent,
                    "bindings": m.bindings_in_mode(&mode.name),
                })
            })
            .collect();
        Ok((
            modes,
            m.first_mode(),
            m.settings().startup_mode.clone(),
            m.mode_undo_label().map(str::to_owned),
            m.mode_redo_label().map(str::to_owned),
        ))
    })?;
    Ok(json!({
        "modes": modes,
        "current": shown_mode(w).unwrap_or(first),
        "run_mode": (w.run_mode)(),
        "startup": startup,
        "undo": undo,
        "redo": redo,
    }))
}

/// `modes.switch`: the toolbar's pick (`Backend.selectMode`), allowed while running (04 S49).
/// `selectMode` ignores a name the profile lacks, so the name is checked here.
fn modes_switch(w: &World, args: &Map<String, Value>) -> Result<Value, CallError> {
    let mode = text_arg(args, "mode").unwrap_or_default().to_owned();
    let names = with_model(w, |m| Ok(m.mode_names()))?;
    if !names.contains(&mode) {
        return Err(not_found(format!(
            "The profile has no mode '{mode}'; it has: {}.",
            names.join(", ")
        )));
    }
    let window = w
        .window
        .as_ref()
        .ok_or_else(|| not_ready("The main window isn't there."))?;
    window.call("select_mode", &json!([mode]))?;
    let now = shown_mode(w).unwrap_or_default();
    if now != mode {
        return Err(CallError::failed(format!(
            "The mode stayed '{now}'; '{mode}' wasn't taken."
        )));
    }
    ::log::info!(target: "system", "API: mode '{mode}' shown");
    Ok(json!({
        "mode": now,
        "run": if (w.running)() { "running" } else { "stopped" },
    }))
}

mod parts;

#[cfg(test)]
mod parts_tests;
#[cfg(test)]
mod tests;
