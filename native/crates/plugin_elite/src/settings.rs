// SPDX-License-Identifier: GPL-3.0-only
//! The plugin's settings: Elite's Bindings folder and the Game folder (S14, S16), kept in `<data folder>/settings.json`.
//!
//! In test mode a folder is accepted only under `GREMLIN_TEST_PLUGINS_DIR`; the real standard
//! folder is refused there, so a test never reads the user's own Elite files.

use crate::game_folder::{self, EmptyMachine, Machine};
use crate::util::{read_text_limited, write_atomic};
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

const FILE_NAME: &str = "settings.json";
/// The settings key of "Allow writing to this folder" (named by the manifest's `writesTyped`).
const ALLOW_WRITE_KEY: &str = "allowWriteBindingsFolder";
/// The file Elite writes in its Bindings folder.
pub const START_PRESET_FILE: &str = "StartPreset.4.start";

/// The stored settings.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Settings {
    /// Elite's Bindings folder (`Options\Bindings`); None = the standard folder.
    pub bindings_folder: Option<PathBuf>,
    /// The user allowed Gremlin to write files into the typed Bindings folder (33b; the manifest's
    /// `writesTyped` names this key and `bindingsFolder`, and the host checks them). Off for the
    /// standard folder (the manifest lists it) and cleared whenever the folder changes.
    pub allow_write: bool,
    /// The Game folder typed by the user (holds `Products`); None = found automatically.
    pub game_folder: Option<PathBuf>,
    /// Watch Elite's keybinds in the background while the plugin is enabled (gripe 2 item 9);
    /// ON unless the user switches it off.
    pub watch: bool,
    /// The commands tab the window last used ("general", "ship", ...); "" = none yet.
    pub last_tab: String,
    /// The commands list's name, keyboard and controller column widths in dp (0 = the column's own width).
    pub columns: [u32; 3],
    /// The commands list's height in dp (0 = the usual height).
    pub list_height: u32,
    /// Conflict pairs the user chose to keep (Keep Both, S34), each as the window's pair key.
    pub accepted: Vec<String>,
    /// Friendly names (S50) of imported keybinds, by their store id. Only Gremlin shows them.
    pub friendly_names: BTreeMap<String, String>,
    /// Commands the user accepted as unbound (S53), by command id.
    pub accepted_unbound: Vec<String>,
    /// The signature of the Elite load report the user dismissed (S52); "" = none.
    pub seen_report: String,
}

impl Default for Settings {
    fn default() -> Settings {
        Settings {
            bindings_folder: None,
            allow_write: false,
            game_folder: None,
            watch: true,
            last_tab: String::new(),
            columns: [0; 3],
            list_height: 0,
            accepted: Vec::new(),
            friendly_names: BTreeMap::new(),
            accepted_unbound: Vec::new(),
            seen_report: String::new(),
        }
    }
}

/// Most friendly names kept (one per imported keybinds, `store::MAX_ITEMS`).
const MAX_NAMES: usize = crate::store::MAX_ITEMS;

/// Friendly names from a JSON object; empty or non-text values are dropped.
fn names_of(v: Option<&Value>) -> BTreeMap<String, String> {
    let mut out = BTreeMap::new();
    if let Some(map) = v.and_then(Value::as_object) {
        for (id, name) in map.iter().take(MAX_NAMES) {
            let name = name
                .as_str()
                .map(crate::store::clean_text)
                .unwrap_or_default();
            if !name.is_empty() && crate::store::safe_id(id) {
                out.insert(id.clone(), name);
            }
        }
    }
    out
}

/// The widest column or tallest list kept, in dp.
const MAX_DP: u64 = 4000;

/// Three column widths from a JSON list; anything else is 0 (the column's own width).
fn columns_of(v: Option<&Value>) -> [u32; 3] {
    let mut out = [0u32; 3];
    if let Some(list) = v.and_then(Value::as_array) {
        for (slot, item) in out.iter_mut().zip(list) {
            *slot = item.as_u64().map_or(0, |n| n.min(MAX_DP) as u32);
        }
    }
    out
}

/// Most accepted conflict pairs kept, and the longest key.
const MAX_ACCEPTED: usize = 1000;
const MAX_ACCEPTED_LEN: usize = 400;

/// The accepted pair keys from a JSON list; anything else is dropped.
fn accepted_of(v: Option<&Value>) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for item in v.and_then(Value::as_array).into_iter().flatten() {
        if let Some(s) = item
            .as_str()
            .filter(|s| !s.is_empty() && s.len() <= MAX_ACCEPTED_LEN)
        {
            if out.len() < MAX_ACCEPTED && !out.iter().any(|o| o == s) {
                out.push(s.to_string());
            }
        }
    }
    out
}

/// A command id the settings may keep: letters, digits and '_', at most 80 characters.
pub fn command_id_ok(id: &str) -> bool {
    !id.is_empty() && id.len() <= 80 && id.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
}

/// The accepted-unbound command ids from a JSON list; odd or repeated entries are dropped.
fn unbound_of(v: Option<&Value>) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for s in v
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
    {
        if command_id_ok(s) && out.len() < MAX_ACCEPTED && !out.iter().any(|o| o == s) {
            out.push(s.to_string());
        }
    }
    out
}

/// The longest report signature kept.
const MAX_SIGNATURE_LEN: usize = 100;

/// A report signature the settings may keep: letters, digits, '-' and '_'.
fn signature_ok(s: &str) -> bool {
    s.len() <= MAX_SIGNATURE_LEN
        && s.chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
}

/// The longest `lastTab` kept.
const MAX_TAB_LEN: usize = 40;

/// `%LOCALAPPDATA%\Frontier Developments\Elite Dangerous\Options\Bindings`.
pub fn standard_folder() -> PathBuf {
    let base = std::env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .unwrap_or_default();
    base.join("Frontier Developments")
        .join("Elite Dangerous")
        .join("Options")
        .join("Bindings")
}

impl Settings {
    /// Reads the settings file; none or a damaged one is the default.
    pub fn load(data: &Path) -> Settings {
        let Ok(text) = read_text_limited(&data.join(FILE_NAME), 64 * 1024) else {
            return Settings::default();
        };
        let Ok(root) = serde_json::from_str::<Value>(&text) else {
            return Settings::default();
        };
        let path_of = |k: &str| {
            root.get(k)
                .and_then(Value::as_str)
                .filter(|s| !s.is_empty())
                .map(PathBuf::from)
        };
        Settings {
            bindings_folder: path_of("bindingsFolder"),
            allow_write: root
                .get(ALLOW_WRITE_KEY)
                .and_then(Value::as_bool)
                .unwrap_or(false),
            game_folder: path_of("gameFolder"),
            watch: root.get("watch").and_then(Value::as_bool).unwrap_or(true),
            last_tab: root
                .get("lastTab")
                .and_then(Value::as_str)
                .filter(|t| tab_ok(t))
                .unwrap_or("")
                .to_string(),
            columns: columns_of(root.get("columns")),
            list_height: root
                .get("listHeight")
                .and_then(Value::as_u64)
                .map_or(0, |v| v.min(MAX_DP) as u32),
            accepted: accepted_of(root.get("acceptedConflicts")),
            friendly_names: names_of(root.get("friendlyNames")),
            accepted_unbound: unbound_of(root.get("acceptedUnbound")),
            seen_report: root
                .get("seenReport")
                .and_then(Value::as_str)
                .filter(|s| signature_ok(s))
                .unwrap_or("")
                .to_string(),
        }
    }

    /// Keeps the settings.
    pub fn save(&self, data: &Path) -> Result<(), String> {
        let text = serde_json::to_string_pretty(&json!({
            "bindingsFolder": self.bindings_folder.as_ref().map(|p| p.to_string_lossy().to_string()),
            ALLOW_WRITE_KEY: self.allow_write,
            "gameFolder": self.game_folder.as_ref().map(|p| p.to_string_lossy().to_string()),
            "watch": self.watch,
            "lastTab": self.last_tab,
            "columns": self.columns,
            "listHeight": self.list_height,
            "acceptedConflicts": self.accepted,
            "friendlyNames": self.friendly_names,
            "acceptedUnbound": self.accepted_unbound,
            "seenReport": self.seen_report,
        }))
        .map_err(|e| e.to_string())?;
        write_atomic(&data.join(FILE_NAME), &text)
    }
}

/// A tab name the window may keep: letters, digits, '-' and '_', at most 40 characters.
fn tab_ok(tab: &str) -> bool {
    tab.len() <= MAX_TAB_LEN
        && tab
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
}

/// An error with its code and shown text (the dispatcher turns it into a reply error).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SettingsError {
    pub code: &'static str,
    pub text: String,
}

fn serr(code: &'static str, text: impl Into<String>) -> SettingsError {
    SettingsError {
        code,
        text: text.into(),
    }
}

/// What the settings functions need to know about the running plugin.
#[derive(Debug, Clone, Copy)]
pub struct Ctx<'a> {
    /// The plugin's data folder (holds `settings.json`).
    pub data: &'a Path,
    pub test_mode: bool,
    pub test_dir: Option<&'a Path>,
}

impl Ctx<'_> {
    /// May the plugin read this folder (see [`folder_allowed`])?
    pub fn allowed(&self, folder: &Path) -> bool {
        folder_allowed(folder, self.test_mode, self.test_dir)
    }

    /// Is watching Elite's keybinds in the background on (the `watch` setting, default true)?
    pub fn watch_on(&self) -> bool {
        self.stored().watch
    }

    fn stored(&self) -> Settings {
        Settings::load(self.data)
    }
}

/// Elite's Bindings folder in use: the setting, else the standard folder (never in test mode).
pub fn bindings_folder(ctx: &Ctx) -> Option<PathBuf> {
    match ctx.stored().bindings_folder {
        Some(p) => ctx.allowed(&p).then_some(p),
        None if ctx.test_mode => None,
        None => Some(standard_folder()),
    }
}

/// The Bindings folder if it can be read, else why not: `no_folder` (test mode, nothing set),
/// `bindings_folder_missing` (not a folder), `no_start_preset` (no `StartPreset.4.start`).
pub fn bindings_check(folder: Option<&Path>) -> Result<PathBuf, SettingsError> {
    let Some(folder) = folder else {
        return Err(serr(
            "no_folder",
            "Elite's Bindings folder is not set. Choose it in the plugin's settings.",
        ));
    };
    if !folder.is_dir() {
        return Err(serr(
            "bindings_folder_missing",
            format!(
                "Elite's Bindings folder was not found: {}. Choose the folder named Bindings inside Elite's Options folder, normally %LOCALAPPDATA%\\Frontier Developments\\Elite Dangerous\\Options\\Bindings.",
                folder.display()
            ),
        ));
    }
    if !folder.join(START_PRESET_FILE).is_file() {
        return Err(serr(
            "no_start_preset",
            format!(
                "{START_PRESET_FILE} is not in {}. Start Elite Dangerous once so it writes its keybinds, or choose the correct Bindings folder.",
                folder.display()
            ),
        ));
    }
    Ok(folder.to_path_buf())
}

/// The game folder in use.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GameState {
    /// The typed Game folder, valid.
    Typed {
        folder: PathBuf,
        schemes: Vec<PathBuf>,
    },
    /// A Game folder is typed but has no `Products\*\ControlSchemes` (moved or uninstalled).
    TypedInvalid(PathBuf),
    /// Found automatically.
    Detected {
        folder: PathBuf,
        from: &'static str,
        schemes: Vec<PathBuf>,
    },
    /// Nothing typed, nothing found.
    NotFound,
}

/// The machine to read: nothing at all in test mode, so a test never reads the real registry.
fn effective<'a>(ctx: &Ctx, machine: &'a dyn Machine) -> &'a dyn Machine {
    if ctx.test_mode {
        &EmptyMachine
    } else {
        machine
    }
}

/// The typed Game folder wins; else the first detected install; else not found.
pub fn game_state(ctx: &Ctx, machine: &dyn Machine) -> GameState {
    if let Some(folder) = ctx.stored().game_folder {
        if !ctx.allowed(&folder) {
            return GameState::NotFound;
        }
        let schemes = game_folder::schemes_dirs(&folder);
        return if schemes.is_empty() {
            GameState::TypedInvalid(folder)
        } else {
            GameState::Typed { folder, schemes }
        };
    }
    match game_folder::find(effective(ctx, machine)) {
        Some((folder, from)) => {
            let schemes = game_folder::schemes_dirs(&folder);
            GameState::Detected {
                folder,
                from,
                schemes,
            }
        }
        None => GameState::NotFound,
    }
}

/// The folders that may hold the game's own keybinds (every `Products\*\ControlSchemes`).
pub fn game_schemes_dirs(ctx: &Ctx, machine: &dyn Machine) -> Vec<PathBuf> {
    match game_state(ctx, machine) {
        GameState::Typed { schemes, .. } | GameState::Detected { schemes, .. } => schemes,
        GameState::TypedInvalid(_) | GameState::NotFound => Vec::new(),
    }
}

/// The error for a preset that is in neither the Bindings folder nor the game's folders.
pub fn missing_preset_error(
    preset: &str,
    area_name: &str,
    ctx: &Ctx,
    machine: &dyn Machine,
) -> SettingsError {
    match game_state(ctx, machine) {
        GameState::Typed { folder, .. } | GameState::Detected { folder, .. } => serr(
            "preset_missing_in_game",
            format!(
                "The keybinds \"{preset}\" for {area_name} were not found in your Bindings folder or in the game at {}. The game may need verifying (Steam: Verify integrity of game files), or the keybinds are custom ones that were deleted.",
                folder.display()
            ),
        ),
        GameState::TypedInvalid(folder) => serr(
            "game_folder_invalid",
            format!(
                "The Game folder {} has no Products\\<product>\\ControlSchemes folder. Choose the folder that holds Elite's Products folder.",
                folder.display()
            ),
        ),
        GameState::NotFound => serr(
            "game_not_found",
            format!(
                "The keybinds \"{preset}\" for {area_name} are Elite's own and are not in your Bindings folder, and the game was not found. Gremlin looked in Steam (every library), Epic and the Frontier launcher. Set the Game folder in the plugin's settings."
            ),
        ),
    }
}

fn path_text(p: &Path) -> String {
    p.to_string_lossy().to_string()
}

/// The `settings` reply: `bindingsFolder`, `standardFolder`, `found` (the folder exists),
/// `bindingsFound` (and `StartPreset.4.start` is in it), `bindingsProblem` (why not, or ""),
/// `gameFolder` (typed, or ""), `detectedGame`, `detectedFrom`, `gameFound`, `watch` (default
/// true), `lastTab` ("" until the window keeps one).
pub fn settings_reply(ctx: &Ctx, machine: &dyn Machine) -> Value {
    let folder = bindings_folder(ctx);
    let check = bindings_check(folder.as_deref());
    let stored = ctx.stored();
    let (watch, last_tab) = (stored.watch, stored.last_tab);
    let (columns, list_height) = (stored.columns, stored.list_height);
    let accepted = stored.accepted.clone();
    let typed = stored.game_folder;
    let (detected, from) = match game_folder::find(effective(ctx, machine)) {
        Some((p, from)) => (path_text(&p), from),
        None => (String::new(), ""),
    };
    let game_found = !game_schemes_dirs(ctx, machine).is_empty();
    json!({
        "bindingsFolder": folder.as_deref().map(path_text).unwrap_or_default(),
        "standardFolder": path_text(&standard_folder()),
        "found": folder.as_deref().is_some_and(Path::is_dir),
        "bindingsFound": check.is_ok(),
        "bindingsProblem": check.err().map(|e| e.text).unwrap_or_default(),
        "gameFolder": typed.as_deref().map(path_text).unwrap_or_default(),
        ALLOW_WRITE_KEY: stored.allow_write,
        "detectedGame": detected,
        "detectedFrom": from,
        "gameFound": game_found,
        "watch": watch,
        "lastTab": last_tab,
        "columns": columns,
        "listHeight": list_height,
        "acceptedConflicts": accepted,
        "acceptedUnbound": stored.accepted_unbound,
    })
}

/// Applies `set_settings {bindingsFolder?, gameFolder?}` and saves. An empty text clears a
/// setting. Errors: `not_found` (not a folder), `refused` (test mode, outside the test folder),
/// `not_a_game_folder` (a Game folder with no `Products\*\ControlSchemes`), `save_failed`.
pub fn apply_settings(ctx: &Ctx, args: &Value) -> Result<(), SettingsError> {
    let mut stored = ctx.stored();
    apply_window_keys(&mut stored, args)?;
    let folder_before = stored.bindings_folder.clone();
    for key in ["bindingsFolder", "gameFolder"] {
        let Some(text) = args.get(key).and_then(Value::as_str) else {
            continue;
        };
        let slot = if key == "gameFolder" {
            &mut stored.game_folder
        } else {
            &mut stored.bindings_folder
        };
        if text.is_empty() {
            *slot = None;
            continue;
        }
        let path = PathBuf::from(text);
        if !path.is_dir() {
            return Err(serr("not_found", "That folder does not exist."));
        }
        if !ctx.allowed(&path) {
            return Err(serr(
                "refused",
                "In test mode the plugin reads only folders inside the test folder.",
            ));
        }
        if key == "gameFolder" && game_folder::schemes_dirs(&path).is_empty() {
            return Err(serr(
                "not_a_game_folder",
                "That folder has no Products\\<product>\\ControlSchemes folder inside it. Choose the folder that holds Elite's Products folder (the game's install folder).",
            ));
        }
        *slot = Some(path);
    }
    // The permission belongs to the folder it was given for (33b): choosing another folder
    // clears it, then an allow key in the same call applies to the new folder.
    if stored.bindings_folder != folder_before {
        stored.allow_write = false;
    }
    apply_allow_write(&mut stored, args)?;
    stored.save(ctx.data).map_err(|e| {
        serr(
            "save_failed",
            format!("The settings could not be saved ({e})."),
        )
    })
}

/// Applies `allowWriteBindingsFolder` (a boolean) when given; turning it on needs a typed folder.
fn apply_allow_write(stored: &mut Settings, args: &Value) -> Result<(), SettingsError> {
    if let Some(v) = args.get(ALLOW_WRITE_KEY) {
        let on = v.as_bool().ok_or_else(|| {
            serr(
                "bad_value",
                "allowWriteBindingsFolder must be true or false.",
            )
        })?;
        if on && stored.bindings_folder.is_none() {
            return Err(serr(
                "no_folder",
                "Type a Bindings folder and use it first; the standard folder needs no permission.",
            ));
        }
        stored.allow_write = on;
    }
    Ok(())
}

/// Applies `watch` (a boolean) and `lastTab` (see [`tab_ok`]; empty clears) when given.
/// Error `bad_value` for any other kind of value.
fn apply_window_keys(stored: &mut Settings, args: &Value) -> Result<(), SettingsError> {
    if let Some(v) = args.get("watch") {
        stored.watch = v
            .as_bool()
            .ok_or_else(|| serr("bad_value", "watch must be true or false."))?;
    }
    if let Some(v) = args.get("lastTab") {
        let tab = v
            .as_str()
            .filter(|t| tab_ok(t))
            .ok_or_else(|| serr("bad_value", "lastTab must be a short tab name."))?;
        stored.last_tab = tab.to_string();
    }
    if let Some(v) = args.get("columns") {
        let list = v
            .as_array()
            .filter(|a| a.len() == 3 && a.iter().all(|n| n.as_u64().is_some_and(|n| n <= MAX_DP)))
            .ok_or_else(|| serr("bad_value", "columns must be three widths."))?;
        for (slot, n) in stored.columns.iter_mut().zip(list) {
            *slot = n.as_u64().unwrap_or(0) as u32;
        }
    }
    if let Some(v) = args.get("listHeight") {
        let h = v
            .as_u64()
            .filter(|n| *n <= MAX_DP)
            .ok_or_else(|| serr("bad_value", "listHeight must be a height."))?;
        stored.list_height = h as u32;
    }
    if let Some(v) = args.get("acceptedConflicts") {
        let list = v
            .as_array()
            .filter(|a| {
                a.len() <= MAX_ACCEPTED
                    && a.iter()
                        .all(|s| s.as_str().is_some_and(|s| s.len() <= MAX_ACCEPTED_LEN))
            })
            .ok_or_else(|| {
                serr(
                    "bad_value",
                    "acceptedConflicts must be a list of pair keys.",
                )
            })?;
        stored.accepted = accepted_of(Some(&Value::Array(list.clone())));
    }
    if let Some(v) = args.get("seenReport") {
        stored.seen_report = v
            .as_str()
            .filter(|s| signature_ok(s))
            .ok_or_else(|| serr("bad_value", "seenReport must be a report signature."))?
            .to_string();
    }
    Ok(())
}

/// Adds (`add` true) or removes command ids in the accepted-unbound list and saves; returns the
/// stored ids. Error `bad_value` for an empty list or an odd id, `save_failed`.
pub fn change_accepted_unbound(
    ctx: &Ctx,
    args: &Value,
    add: bool,
) -> Result<Vec<String>, SettingsError> {
    let ids: Vec<&str> = args
        .get("commands")
        .and_then(Value::as_array)
        .map(|a| a.iter().filter_map(Value::as_str).collect())
        .unwrap_or_default();
    let all_ok = args
        .get("commands")
        .and_then(Value::as_array)
        .is_some_and(|a| a.len() == ids.len());
    if ids.is_empty() || !all_ok || !ids.iter().all(|i| command_id_ok(i)) {
        return Err(serr("bad_value", "commands must be a list of command ids."));
    }
    let mut stored = ctx.stored();
    for id in ids {
        if add {
            if stored.accepted_unbound.len() < MAX_ACCEPTED
                && !stored.accepted_unbound.iter().any(|o| o == id)
            {
                stored.accepted_unbound.push(id.to_string());
            }
        } else {
            stored.accepted_unbound.retain(|o| o != id);
        }
    }
    stored.save(ctx.data).map_err(|e| {
        serr(
            "save_failed",
            format!("The settings could not be saved ({e})."),
        )
    })?;
    Ok(stored.accepted_unbound)
}

/// `dismiss_report {signature}`: remembers that the user has seen Elite's load report with that
/// signature (S52). Replies `{seenReport}`. Errors: `bad_value` (empty or odd signature),
/// `save_failed`.
pub fn dismiss_report(ctx: &Ctx, args: &Value) -> Result<Value, SettingsError> {
    let sig = args.get("signature").and_then(Value::as_str).unwrap_or("");
    if sig.is_empty() {
        return Err(serr(
            "bad_value",
            "dismiss_report needs the report's signature.",
        ));
    }
    save_settings(ctx, &json!({"seenReport": sig}))?;
    Ok(json!({"seenReport": sig}))
}

/// `save_settings {watch?, lastTab?, columns?, listHeight?}`: keeps only those two keys, touching no folder and
/// reading nothing again (the window calls it on every tab change). Replies with the kept
/// `{watch, lastTab}`. Errors: `bad_value`, `save_failed`.
pub fn save_settings(ctx: &Ctx, args: &Value) -> Result<Value, SettingsError> {
    let mut stored = ctx.stored();
    apply_window_keys(&mut stored, args)?;
    apply_allow_write(&mut stored, args)?;
    stored.save(ctx.data).map_err(|e| {
        serr(
            "save_failed",
            format!("The settings could not be saved ({e})."),
        )
    })?;
    Ok(json!({"watch": stored.watch, "lastTab": stored.last_tab,
        ALLOW_WRITE_KEY: stored.allow_write,
        "columns": stored.columns, "listHeight": stored.list_height,
        "acceptedConflicts": stored.accepted, "acceptedUnbound": stored.accepted_unbound,
        "seenReport": stored.seen_report}))
}

/// True when `path` is inside `root` (both resolved, so `..` and links don't fool it).
pub fn is_under(root: &Path, path: &Path) -> bool {
    match (root.canonicalize(), path.canonicalize()) {
        (Ok(r), Ok(p)) => p.starts_with(r),
        _ => false,
    }
}

/// May the plugin read this folder? Outside test mode always. In test mode only a folder under the
/// test folder, never the real standard folder.
pub fn folder_allowed(path: &Path, test_mode: bool, test_dir: Option<&Path>) -> bool {
    if !test_mode {
        return true;
    }
    let Some(root) = test_dir else {
        return false;
    };
    if let (Ok(a), Ok(b)) = (path.canonicalize(), standard_folder().canonicalize()) {
        if a == b {
            return false;
        }
    }
    is_under(root, path)
}
