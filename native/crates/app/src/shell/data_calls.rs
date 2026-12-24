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
//! - Writes refuse, in this order (13 S58 (4), S187): no profile; the profile runs (04 S49);
//!   a settings dialog of the Binding Flow Editor has edits not applied (the Applier's
//!   sentence, 15 PLG-PANE-CHECK); an unknown binding, box, input or mode; a bad value; then
//!   every refusal the model gives (a loop with no Wait box, a type a box doesn't take) is
//!   `refused` with its sentence. They never load, save or discard the profile: the profile is
//!   then unsaved, and History records the change at the next Save.
//! - Each binding write is one step of the API's own Undo (`undo` / `redo`, scope "api"),
//!   the model's captured change (`capture_change` / `play_change`, 13 S188); so is a
//!   `profile.settings` change (batch 2). Mode edits are Manage Modes' own steps (scope
//!   "modes"); scope "pack" is the Device Pack import's one Undo (`pack_calls`).
//! - Batch 2's `profile.settings`, `scripts.*` and `modes.add / rename / remove` are in
//!   `data_calls/parts.rs`; `bindings.connect` and `bindings.disconnect` in
//!   `data_calls/bindings_connect.rs`.
//! - A binding's id is its start's id (16 S70); its boxes and connections are the model's
//!   (13 S71, S72).

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, Weak};

use gremlin_core::action_registry::{self, shown_name};
use gremlin_core::binding_summary::binding_note;
use gremlin_core::control::{Arg, ArgType, CallError, CallSpec, Code, ControlApi};
use gremlin_core::event::InputType;
use gremlin_core::flow::{self, BoxConnection, FlowGraph, Lane, OUT};
use gremlin_core::library_profiles::OpenProfile;
use gremlin_core::modules::Kind;
use gremlin_core::profile_model::{
    default_virtual_button, InputKey, LoadContext, ProfileModel, Refusal,
};
use gremlin_core::profile_xml::{Element, Input, Node};
use gremlin_core::script_list::ScriptList;
use gremlin_core::sync::lock;
use gremlin_core::usages::reached_boxes_in;
use serde_json::{json, Map, Value};

use super::profile_calls::{BackendObject, Window};
use crate::api_journal::{Journal, Step};
use crate::binding_builder::{
    build, fill_box, property_text, set_property, write_keys, NewAction, NewBinding, NewBoxes,
    ProgramBoxes, NO_PROFILE, PANE_OPEN, RUNNING,
};
use crate::plugin_host::apply::ClaimPort;
use crate::profile_host::ProfileHost;
use crate::test_mode::Engine;

use self::bindings_connect::*;
use self::bindings_read::*;
use self::bindings_write::*;
use self::helpers::*;
use self::modes::*;
use self::profile::*;
use self::undo::*;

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
/// A control's own title (device, type, id), as its binding page row shows it.
type InputName = Arc<dyn Fn(&str, InputType, i64) -> String + Send + Sync>;
/// A device's name from the program's known device facts (guid -> name; "" when unknown).
type KnownDeviceName = Arc<dyn Fn(&str) -> String + Send + Sync>;
/// Writes a file safely; the reason when it couldn't.
type WriteFile = Arc<dyn Fn(&Path, &[u8]) -> Result<(), String> + Send + Sync>;
/// Clears an output in its vJoy output module's file; false when it couldn't be written.
type Unclaim = Arc<dyn Fn(u32, Kind, u32) -> bool + Send + Sync>;

/// An output the API selected in a vJoy output module (`bindings.add`), in a profile: the
/// API's Undo clears it when no binding uses it any more, its Redo selects it again (Q10).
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
    /// Clears an output the API selected (Q10).
    pub unclaim: Unclaim,
    /// The outputs the API selected (Q10).
    pub api_ticks: Mutex<Vec<ApiTick>>,
    /// Folders `profile.export` never writes into, each with its name: the program's own
    /// folder and the Gremlin Platforms user folder (S69, Q5).
    pub guarded_folders: Query<Vec<(&'static str, PathBuf)>>,
    /// What a new box reads and its own start (L5; the editor backend's in the program).
    pub boxes: Arc<dyn NewBoxes>,
    /// A control's own title, for `bindings.list`'s `input.name` (13 S71): the stick's name for
    /// it, else the default label. Asked with the profile let go (R7).
    pub input_name: InputName,
    /// A device's name from the known device facts, for a binding whose device the open
    /// profile has not named yet (a device list gets its names at save; 13 S71).
    pub known_device_name: KnownDeviceName,
    /// The program's devices a `device` argument can name (id with shown name and label), for
    /// the one device match (13 S124).
    pub devices: Query<Vec<gremlin_core::device_match::Candidate>>,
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

/// The Scripts page's list, once `scripts_wiring::install_program` made it (the doctor's
/// scripts check, 01 S237).
pub(crate) fn program_scripts() -> Option<ScriptList> {
    lock(&PROGRAM_SCRIPTS).clone()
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
            send(
                hierarchy
                    .new_mode(&*port, name)
                    .map_err(|e| e.detail().to_owned())?,
            );
            match parent {
                Some(parent) => hierarchy.set_parent(&*port, name, parent),
                None => Ok(Vec::new()),
            }
        }
        ModeOp::Rename { old, new } => hierarchy.rename_mode(&*port, old, new),
        ModeOp::Remove { name } => hierarchy.delete_mode(&*port, name),
    };
    send(made.map_err(|e| e.detail().to_owned())?);
    Ok(())
}

/// Clears an output in vJoy `vjoy`'s output module file, as `ProgramClaims::claim` selects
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

/// A control's own title as its binding page row shows it with no custom name (13 S71): the
/// stick's name for it (`AppInputNames`), else the forms' default label (`input_label`).
fn program_input_name(device: &str, kind: InputType, id: i64) -> String {
    if let Some(name) = crate::device_names::program().and_then(|n| n.input_name(device, kind, id))
    {
        return name;
    }
    match program_profile().and_then(|h| h.facts()) {
        Some(facts) => gremlin_core::references::input_label(
            facts.as_ref(),
            kind,
            &gremlin_core::references::IdKey::Num(id),
        ),
        None => String::new(),
    }
}

/// A device's name by the known device facts (the rule the Binding Flow Editor's device
/// names use); "" when the program has no facts or no name for it.
fn program_known_device_name(guid: &str) -> String {
    program_profile()
        .and_then(|h| h.facts())
        .map(|facts| facts.device_name(guid, ""))
        .unwrap_or_default()
}

fn nothing_in_modes(back: bool) -> String {
    format!(
        "Manage Modes has nothing to {}.",
        if back { "undo" } else { "redo" }
    )
}

/// Registers the calls over the running program (C1 calls this beside `profile_calls`).
pub(crate) fn register(
    api: &Arc<ControlApi>,
    engine: Arc<Engine>,
    backend: usize,
    devices: Option<Arc<dyn super::ctl_calls::DeviceSource>>,
) {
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
        boxes: Arc::new(ProgramBoxes),
        input_name: Arc::new(program_input_name),
        known_device_name: Arc::new(program_known_device_name),
        devices: Arc::new(move || {
            devices.as_ref().map_or_else(Vec::new, |d| {
                super::window_calls::candidates_of(&super::ctl_calls::device_rows(d.as_ref()))
            })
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
        modes_replay: Arc::new(program_modes_replay),
        modes_edit: Arc::new(program_modes_edit),
        options_macro_delay: Arc::new(|| {
            gremlin_ui::profile_qml::port().map_or(0.05, |p| p.options_macro_delay())
        }),
        vjoy_axes: Arc::new(|| {
            gremlin_ui::profile_qml::port().map_or_else(Vec::new, |p| p.vjoy_axes())
        }),
        scripts: Arc::new(program_scripts),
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
        CallSpec::new("The open profile: file, unsaved changes (exact and the title's *), modes, whether it is running, edit lock.")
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
        CallSpec::new("Writes a copy of the open profile to a file {path, overwrite?, without_unfinished?}; busy, naming them, while the profile has unfinished boxes the copy would leave out, unless without_unfinished; refused with the replaced-characters question unless confirm: true when the open profile was read from a file with replaced characters (04 S110); the open profile, its unsaved state and History stay as they are. Never into the program's own folder, the Gremlin Platforms folder or onto the open profile's own file.")
            .arg("path", str_arg("The copy's full path.").required())
            .arg("overwrite", Arg::new(ArgType::Bool).help("Replace a file that is there."))
            .arg(
                "without_unfinished",
                Arg::new(ArgType::Bool).help(
                    "true: write the copy without the unfinished boxes, as a Save does (the answer's left_out names them); otherwise unfinished boxes make the call busy and nothing is written.",
                ),
            )
            .arg(crate::shell::ctl_calls::CONFIRM, crate::shell::ctl_calls::confirm_arg()),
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
        spec.arg("device", str_arg("A device id or shown name."))
            .arg("mode", str_arg("A mode's name."))
            .arg(
                "input",
                Arg::new(ArgType::Object).help("{type: button|axis|hat|key, id}."),
            )
    };
    reg(
        "bindings.list",
        filter(CallSpec::new("The open profile's bindings, filtered: one row per binding (its start), with the names of the boxes it reaches; with a mode, also the bindings it runs from a parent mode (inherited_from)."))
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
        CallSpec::new("One binding {id} (its start's id): its row, its boxes {id, kind, name, properties, place?} and its connections {id, from {box, point}, to {box}, order}.")
            .arg("id", str_arg("The binding's id.").required())
            .reads(),
        bindings_get,
    );
    reg(
        "bindings.add",
        CallSpec::new("Adds a binding with one box connected from its start {device, input, action: {type, settings}}; answers the binding's id and the box's; Undo takes it back.")
            .arg("device", str_arg("The device's id or shown name.").required())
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
                    .help("{type: <tag from actions.types>, settings: {name: value}}; Map to Keyboard takes settings.keys [{scan, extended}]; more boxes come with bindings.connect."),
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
            "Changes a box's settings {id, settings}, or a binding's Note or Treat as {id, note, treat_as}; Undo takes it back.",
        )
        .arg(
            "id",
            str_arg("The box's id (the binding's id for its Note and Treat as).").required(),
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
            str_arg("The binding's Treat as: button, axis or hat (an axis or hat can work as a button); it removes the binding's connections, so that needs confirm: true.")
                .choices(vec![json!("button"), json!("axis"), json!("hat")]),
        )
        .arg(
            "confirm",
            Arg::new(ArgType::Bool).help("Needed by a treat_as that removes connections."),
        )
        .wait_flag(),
        bindings_set,
    );
    reg(
        "bindings.remove",
        CallSpec::new("Removes a binding {id} with the boxes only it reaches, or one box with its connections (the boxes after it stay); Undo puts it back.")
            .arg("id", str_arg("The binding's or the box's id.").required())
            .wait_flag(),
        bindings_remove,
    );
    reg(
        "bindings.move",
        CallSpec::new(
            "Moves a binding to place {to} among the bindings of its input; nothing else.",
        )
        .arg("id", str_arg("The binding's id.").required())
        .arg(
            "to",
            Arg::new(ArgType::Int)
                .required()
                .min(0.0)
                .help("The new place, from 0."),
        )
        .wait_flag(),
        bindings_move,
    );
    reg(
        "bindings.connect",
        CallSpec::new("Draws one connection {from, point?, to | action, order?} as the editor does: from a box (or a binding's id for its start) to a box, or to a new box {type, settings} made in the same step; Undo takes it back.")
            .arg("from", str_arg("The box's id, or the binding's id for its start.").required())
            .arg("point", str_arg("The out point's name (left out only for a box with one)."))
            .arg("to", str_arg("The box it goes to."))
            .arg(
                "action",
                Arg::new(ArgType::Object)
                    .help("A new box at the end: {type: <tag from actions.types>, settings: {name: value}}."),
            )
            .arg(
                "order",
                Arg::new(ArgType::Int)
                    .min(1.0)
                    .help("Its place among the point's connections, from 1 (default last)."),
            )
            .wait_flag(),
        bindings_connect,
    );
    reg(
        "bindings.disconnect",
        CallSpec::new("Removes one connection {id}; the boxes it joined stay, also one nothing reaches any more; Undo puts it back.")
            .arg("id", str_arg("The connection's id (from bindings.get).").required())
            .wait_flag(),
        bindings_disconnect,
    );
    reg(
        "actions.types",
        CallSpec::new("The action kinds: the inputs each works on, its points, whether it changes the value, and (details) its settings.")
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
        CallSpec::new(
            "The open profile's modes, the one shown, the running profile's and the Startup Mode.",
        )
        .reads(),
        modes_list,
    );
    parts::register(api, &world);
    reg(
        "modes.switch",
        CallSpec::new("Shows (and while running, switches the running profile to) a mode {mode}.")
            .arg("mode", str_arg("The mode's name.").required())
            .wait_flag(),
        modes_switch,
    );
}

mod bindings_connect;
mod bindings_read;
mod bindings_write;
mod helpers;
mod modes;
mod parts;
mod profile;
mod undo;

#[cfg(test)]
mod parts_tests;
#[cfg(test)]
mod profile_tests;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod tests_connections;
