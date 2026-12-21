// SPDX-License-Identifier: GPL-3.0-only

//! The open profile's editing model (Python `gremlin.profile.Profile`, `InputItem`,
//! `InputItemBinding`, `Library`, `ModeHierarchy`, `Settings`), UI-free, over the
//! [`profile_xml`](crate::profile_xml) document.
//!
//! Actions stay data ([`Element`] trees): the wiring builds runnable actions from
//! [`ProfileModel::document`]. The model adds what Python's objects add over the file:
//! inputs held per device in the order Python's `inputs` dict keeps them, typed settings,
//! the edit count and profile id (recovery copies, the title's "*"), the saved snapshot,
//! and the edit operations (bindings, behaviour, library actions, modes, swaps, snapshots).
//! The saved text is Python's `_xml_text`: only the actions an input uses are written.

mod devices;
mod inputs;
mod library;
mod load;
mod saved;
mod snapshots;

pub mod actions;
pub mod library_ops;
pub mod modes;
pub mod scripts;
pub mod settings;
pub mod validity;

#[cfg(test)]
mod tests;
#[cfg(test)]
mod tests_ops;

use std::borrow::Cow;
use std::collections::hash_map::RandomState;
use std::collections::{HashMap, HashSet};
use std::hash::{BuildHasher, Hasher};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, OnceLock};

use crate::error::{GremlinError, Result};
use crate::event::InputType;
use crate::profile_xml::{
    self, input_element, parse_element, Binding, Device, Element, Input, Node, Profile,
};

pub use library_ops::{
    is_draft_outdated, CommitAt, Draft, DraftId, ItemRef, Mark, VjoyInput, DRAFT_OUTDATED,
};
pub use modes::{DeletedMode, ModeChange, ModeEdit, RenamedMode};
pub use scripts::ScriptInfo;
pub use settings::{Settings, LAST_ACTIVE};
pub use validity::{
    ActionDefaults, ActionRules, CreateCtx, CreateEnv, NoWriteEnv, Template, WriteCtx, WriteEnv,
    WriteHook, Written,
};

/// Which input: device, type, number, mode (Python's `(device_id, input_type, input_id,
/// mode)` key; a key's id is `extended << 8 | scan code`).
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct InputKey {
    pub device_id: String,
    pub input_type: InputType,
    pub input_id: i64,
    pub mode: String,
}

impl InputKey {
    pub fn new(device_id: &str, input_type: InputType, input_id: i64, mode: &str) -> Self {
        Self {
            device_id: normalize_uuid(device_id),
            input_type,
            input_id,
            mode: mode.to_owned(),
        }
    }

    /// The key of an input of this profile.
    pub fn of(input: &Input) -> Self {
        Self {
            device_id: input.device_id.clone(),
            input_type: InputType::from_name(&input.input_type).unwrap_or(InputType::Invalid),
            input_id: input.input_id.trim().parse().unwrap_or(0),
            mode: input.mode.clone(),
        }
    }

    fn matches(&self, input: &Input) -> bool {
        // Field by field, without making a key: asked for every input of a big profile.
        input.input_id.trim().parse().unwrap_or(0) == self.input_id
            && self.mode == input.mode
            && self.device_id == input.device_id
            && self.input_type
                == InputType::from_name(&input.input_type).unwrap_or(InputType::Invalid)
    }

    /// Python `InputItem.descriptor` (keys show as their number).
    pub fn descriptor(&self) -> String {
        format!(
            "{}: {} {}",
            self.device_id,
            self.input_type.name(),
            self.input_id
        )
    }
}

/// An input and its actions as XML (Python `Library.snapshot`: `{"input", "actions"}`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InputSnapshot {
    pub input: String,
    pub actions: Vec<String>,
}

/// What a swap changed (Python `SwapDevicesResult`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct SwapResult {
    pub action_swaps: usize,
    pub input_swaps: usize,
    pub user_script_swaps: usize,
}

/// The controls a stick has, by kind (`button`, `axis`, `hat`).
pub type Controls = HashMap<String, HashSet<i64>>;

/// What a load needs from the rest of the program.
#[derive(Debug, Clone)]
pub struct LoadContext {
    /// Options > Action > Macro > Default delay.
    pub options_macro_delay: f64,
    /// The action types this program has; None skips the unknown-type warning.
    pub known_action_types: Option<Vec<String>>,
    /// What makes an action unfinished (the actions crate registers it); None: every action
    /// is finished, nothing is left out or pruned at a save.
    pub rules: Option<Arc<ActionRules>>,
    /// OSC's input rows, for OSC inputs (Python `osc_persist.resolve_osc_reference`); None:
    /// OSC inputs are kept as read.
    pub osc: Option<OscLookup>,
    /// The scripts folder (Python `util.scripts_dir()`): relative script paths are under it,
    /// and a script inside it is saved with a relative path (04 S86, D-04-S86-RELATIVE);
    /// None: every script keeps its full path.
    pub scripts_dir: Option<String>,
}

impl Default for LoadContext {
    fn default() -> Self {
        Self {
            options_macro_delay: settings::FALLBACK_MACRO_DELAY,
            known_action_types: None,
            rules: None,
            osc: None,
            scripts_dir: None,
        }
    }
}

/// What OSC's rows say about a saved OSC reference: the current (type, number) and the uid
/// (Python `resolve_osc_reference` result; `(None, None)` when nothing matches).
pub type OscResolved = (Option<(InputType, i64)>, Option<String>);

/// Python `osc_persist.resolve_osc_reference(uid, input_type, input_id)`: a uid wins and
/// one OSC's file doesn't have is missing (None), never re-targeted by number; with no uid
/// the type and number find the row.
#[derive(Clone)]
pub struct OscLookup(Arc<OscFn>);

type OscFn = dyn Fn(Option<&str>, Option<InputType>, Option<i64>) -> OscResolved + Send + Sync;

impl OscLookup {
    pub fn new(
        lookup: impl Fn(Option<&str>, Option<InputType>, Option<i64>) -> OscResolved
            + Send
            + Sync
            + 'static,
    ) -> Self {
        Self(Arc::new(lookup))
    }

    fn resolve(
        &self,
        uid: Option<&str>,
        input_type: Option<InputType>,
        number: Option<i64>,
    ) -> OscResolved {
        (self.0)(uid, input_type, number)
    }
}

impl std::fmt::Debug for OscLookup {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("OscLookup")
    }
}

/// Edits to what a profile's Save also writes, or to other profiles, that Python counts in
/// its one global edit count (Logical Device, OSC rows, a scratch library). The program has
/// one ([`OutsideEdits::program`], what [`note_outside_edit`] moves and every model counts
/// unless given another); a profile owner's world may hand its models a count of their own
/// (`ProfileEnv::outside_edits`), so that owner's copies and "*" follow only its world.
#[derive(Debug, Default)]
pub struct OutsideEdits(AtomicU64);

impl OutsideEdits {
    /// The program's count.
    pub fn program() -> Arc<Self> {
        static PROGRAM: OnceLock<Arc<OutsideEdits>> = OnceLock::new();
        Arc::clone(PROGRAM.get_or_init(|| Arc::new(Self::default())))
    }

    /// One edit outside the open profile.
    pub fn note(&self) {
        self.0.fetch_add(1, Ordering::Relaxed);
    }

    pub fn count(&self) -> u64 {
        self.0.load(Ordering::Relaxed)
    }
}

/// Python `edits.note_edit()` called outside the open profile (`logical_device.py`,
/// `binding_edit.py`, user scripts finishing their start; `osc_device_model.note_edit` only
/// names an edit for the page and counts none, and OSC's rows only set their own dirty flag): Python's
/// edit count is one global one, so these also move the open profile's count (the title's
/// "*" works the answer out again and a recovery copy is written). Each model counts its own
/// edits, plus these.
pub fn note_outside_edit() {
    OutsideEdits::program().note();
}

/// Why a profile's text didn't load, as Python's `Profile.from_xml` raised it: the
/// exception's class and `str()`. XML that is not well formed is ElementTree's `ParseError`
/// in its own words; a `GremlinError` reads as `repr(value)` (`error.GremlinError.__str__`).
pub fn load_failure(text: &str, error: &GremlinError) -> (String, String) {
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    if let Some(reason) = crate::device_pack::xml_error::parse_error_text(text) {
        return ("ParseError".to_owned(), reason);
    }
    match error {
        GremlinError::Profile(m) => ("ProfileError".to_owned(), crate::py_repr::str_repr(m)),
        GremlinError::Gremlin(m) => ("GremlinError".to_owned(), crate::py_repr::str_repr(m)),
        other => ("Exception".to_owned(), other.to_string()),
    }
}

/// A Python exception: its class and `str()`.
pub type PyFailure = (String, String);

fn py_failure(class: &str, text: String) -> PyFailure {
    (class.to_owned(), text)
}

/// `float(element.text)` as Python reads a settings value.
fn py_float_of(text: Option<String>) -> std::result::Result<f64, PyFailure> {
    match text.filter(|t| !t.is_empty()) {
        None => Err(py_failure(
            "TypeError",
            "float() argument must be a string or a real number, not 'NoneType'".to_owned(),
        )),
        Some(t) => crate::pyfloat::python_float(&t).ok_or_else(|| {
            py_failure(
                "ValueError",
                format!(
                    "could not convert string to float: {}",
                    crate::py_repr::str_repr(&t)
                ),
            )
        }),
    }
}

/// `int(text)` as Python reads a settings value or the version.
fn py_int_of(text: Option<String>) -> std::result::Result<i64, PyFailure> {
    match text.filter(|t| !t.is_empty()) {
        None => Err(py_failure(
            "TypeError",
            "int() argument must be a string, a bytes-like object or a real number, not \
             'NoneType'"
                .to_owned(),
        )),
        Some(t) => crate::pyfloat::python_int(&t).ok_or_else(|| {
            py_failure(
                "ValueError",
                format!(
                    "invalid literal for int() with base 10: {}",
                    crate::py_repr::str_repr(&t)
                ),
            )
        }),
    }
}

fn profile_failure(text: String) -> PyFailure {
    py_failure("ProfileError", crate::py_repr::str_repr(&text))
}

/// `read_subelement_custom(node, tag, parse)`: the element is required.
fn required<'a>(node: &'a Element, tag: &str) -> std::result::Result<&'a Element, PyFailure> {
    node.child(tag).ok_or_else(|| {
        profile_failure(format!(
            "Element {} has no subelement with name {tag}",
            node.tag
        ))
    })
}

/// `Library.from_xml`'s checks over its `./library/action` entries, in its order: an entry
/// without an id or a type, then an id read twice (as UUIDs), the entries whose children
/// come later taken pass after pass. The `ProfileError` text it raises.
fn library_check(entries: &[&Element]) -> std::result::Result<(), String> {
    let mut parsed: HashSet<String> = HashSet::new();
    let parse = |entry: &Element, parsed: &mut HashSet<String>| {
        let id = normalize_uuid(entry.attribute("id").unwrap_or_default());
        if parsed.insert(id.clone()) {
            Ok(())
        } else {
            Err(format!("Duplicate library action entry with id '{id}'"))
        }
    };
    let ready = |entry: &Element, parsed: &HashSet<String>| {
        actions::child_ids(entry)
            .iter()
            .all(|c| parsed.contains(&normalize_uuid(c)))
    };
    let mut later = Vec::new();
    for entry in entries {
        if entry.attribute("id").is_none() || entry.attribute("type").is_none() {
            return Err("Incomplete library action specification".to_owned());
        }
        if ready(entry, &parsed) {
            parse(entry, &mut parsed)?;
        } else {
            later.push(*entry);
        }
    }
    while !later.is_empty() {
        let mut waiting = Vec::new();
        for entry in &later {
            if ready(entry, &parsed) {
                parse(entry, &mut parsed)?;
            } else {
                waiting.push(*entry);
            }
        }
        if waiting.len() == later.len() {
            break;
        }
        later = waiting;
    }
    Ok(())
}

/// Python `from_xml`'s checks, in its order, before the model reads the file: the version
/// as `int()`, then `Settings.from_xml` (each required element, each value as `float()` /
/// `int()`), then `Library.from_xml`'s first pass and passes (an incomplete entry, an id
/// read twice, as UUIDs). What it raises is the exception's class and `str()`.
fn python_checks(root: &Element) -> std::result::Result<(), PyFailure> {
    let version = py_int_of(Some(root.attribute("version").unwrap_or("0").to_owned()))?;
    if !u32::try_from(version).is_ok_and(|v| profile_xml::READABLE_VERSIONS.contains(&v)) {
        return Ok(()); // the reader says which versions it reads
    }
    let settings = root
        .elements()
        .find(|e| e.tag == "settings")
        .ok_or_else(|| profile_failure("Missing settings node in profile.".to_owned()))?;
    required(settings, "startup-mode")?;
    py_float_of(required(settings, "macro-default-delay")?.text())?;
    for node in settings.elements().filter(|e| e.tag == "vjoy-input-id") {
        py_int_of(node.text())?;
    }
    for node in settings
        .elements()
        .filter(|e| e.tag == "vjoy-initial-value")
    {
        py_int_of(required(node, "vjoy-id")?.text())?;
        py_int_of(required(node, "axis-id")?.text())?;
        py_float_of(required(node, "value")?.text())?;
    }
    let entries: Vec<&Element> = root
        .elements()
        .filter(|e| e.tag == "library")
        .flat_map(|l| l.elements().filter(|a| a.tag == "action"))
        .collect();
    library_check(&entries).map_err(profile_failure)?;
    Ok(())
}

impl ProfileModel {
    /// [`load`](Self::load) failing as Python's `Profile.from_xml` raises: the checks in
    /// Python's order first, the exception's class and `str()` on failure.
    pub fn load_python(
        text: &str,
        fpath: Option<PathBuf>,
        ctx: &LoadContext,
    ) -> std::result::Result<Self, PyFailure> {
        let body = text.strip_prefix('\u{feff}').unwrap_or(text);
        let checked = match profile_xml::parse_element(body) {
            Ok(root) => python_checks(&root),
            Err(error) => Err(load_failure(body, &error)),
        };
        checked?;
        Self::load(body, fpath, ctx).map_err(|error| load_failure(body, &error))
    }
}

/// Undo of a change made outside the model, made by a change guard (see
/// [`ProfileModel::add_change_guard`]).
pub type ChangeUndo = Box<dyn FnOnce() + Send>;
type ChangeGuard = Box<dyn Fn() -> ChangeUndo + Send>;

/// A save's result: the text written and the snapshot before it (History records the
/// difference, Python `history_profile.record_save`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Saved {
    pub before: Option<String>,
    pub text: String,
    /// The inputs the control API changed since the last save: History marks their entries
    /// "(by API)" whoever saves (13 S7).
    pub by_api: Vec<InputKey>,
}

type IdSource = Box<dyn FnMut() -> String + Send>;
/// What a refused edit carries: the program's existing "Edit refused" line (as
/// `profile_qml::edit_refused` logs it for bindings); no new wording (MODE-LOCK, 2026-12-13).
pub const EDIT_REFUSED_TEXT: &str = "Edit refused: the profile is running";

type DirtyCheck = Box<dyn Fn() -> bool + Send>;

static NEXT_PROFILE_ID: AtomicU64 = AtomicU64::new(1);

/// The open profile (Python `Profile`).
pub struct ProfileModel {
    doc: Profile,
    /// Inputs per device in Python's `inputs` dict order; `doc.inputs` is these, flattened.
    groups: Vec<(String, Vec<Input>)>,
    settings: Settings,
    options_macro_delay: f64,
    fpath: Option<PathBuf>,
    id: u64,
    edits: u64,
    /// The outside edits this model counts as its own ([`OutsideEdits`]).
    outside: Arc<OutsideEdits>,
    saved_snapshot: Option<String>,
    unsaved_seen: Option<(u64, bool)>,
    load_warnings: Vec<String>,
    unknown_types: Vec<String>,
    bound_types: HashMap<String, InputType>,
    /// The input type an action was made with (`Library.create`) or a copy took from its
    /// original (`clone_action`); a binding read from a file sets `bound_types` over it.
    made_types: HashMap<String, InputType>,
    clash_logged: HashSet<String>,
    new_id: IdSource,
    other_unsaved: Option<DirtyCheck>,
    /// A Run is going: the profile is not edited (04 S49, D-04-NO-PROFILE-EDITS-RUNNING).
    edit_lock: Option<DirtyCheck>,
    rules: Option<Arc<ActionRules>>,
    osc: Option<OscLookup>,
    osc_missing: Vec<InputKey>,
    scripts_dir: Option<String>,
    drafts: Vec<Draft>,
    next_draft: u64,
    /// Python `Library._copied_from`: legacy copy -> original marks of
    /// `clone_action(draft=True)`.
    copied_from: HashMap<String, String>,
    change_guards: Vec<ChangeGuard>,
    /// Which "object" each library action is: Python's `_actions` holds objects, and an
    /// in-place edit keeps the object while a replacement is a new one. `change` puts back
    /// the old object of a replaced action and keeps an edited one.
    obj_gen: HashMap<String, u64>,
    next_gen: u64,
    /// Modes renamed in this session, as (name it had, name it has now): what Restore Import
    /// needs to put an input back under the mode's new name (04 S44). A mode made again under an
    /// old name ends that name's entry.
    renamed: Vec<(String, String)>,
    mode_steps: modes::ModeSteps,
    /// The inputs the control API changed since the last save (13 S7); a save hands them
    /// to History and starts again. A profile opened or made new starts with none.
    api_changed: Vec<InputKey>,
}

impl Default for ProfileModel {
    fn default() -> Self {
        Self::new()
    }
}

impl std::fmt::Debug for ProfileModel {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ProfileModel")
            .field("id", &self.id)
            .field("edits", &self.edits)
            .field("fpath", &self.fpath)
            .finish_non_exhaustive()
    }
}

/// A new random id in UUID 4 form (Python `uuid.uuid4()`).
pub fn random_uuid() -> String {
    static SEQ: AtomicU64 = AtomicU64::new(0);
    let n = SEQ.fetch_add(1, Ordering::Relaxed);
    let mut bytes = [0u8; 16];
    for (i, chunk) in bytes.chunks_mut(8).enumerate() {
        let mut h = RandomState::new().build_hasher();
        h.write_u64(n);
        h.write_usize(i);
        chunk.copy_from_slice(&h.finish().to_le_bytes());
    }
    bytes[6] = (bytes[6] & 0x0f) | 0x40;
    bytes[8] = (bytes[8] & 0x3f) | 0x80;
    let hex = hex::encode(bytes);
    format!(
        "{}-{}-{}-{}-{}",
        &hex[0..8],
        &hex[8..12],
        &hex[12..16],
        &hex[16..20],
        &hex[20..32]
    )
}

/// A UUID in Python's `str(uuid.UUID(text))` form (lower case, hyphens); other text as is.
pub fn normalize_uuid(text: &str) -> String {
    let t = text.trim();
    let t = t.strip_prefix("urn:uuid:").unwrap_or(t);
    let t = t.trim_start_matches('{').trim_end_matches('}');
    let hex: String = t.chars().filter(|c| *c != '-').collect();
    if hex.len() == 32 && hex.chars().all(|c| c.is_ascii_hexdigit()) {
        let h = hex.to_ascii_lowercase();
        return format!(
            "{}-{}-{}-{}-{}",
            &h[0..8],
            &h[8..12],
            &h[12..16],
            &h[16..20],
            &h[20..32]
        );
    }
    text.to_owned()
}

/// Python `device_id == OSC_DEVICE_UUID`.
fn is_osc_device(device_id: &str) -> bool {
    normalize_uuid(device_id) == crate::modules::UUID_OSC
}

fn profile_error(text: impl Into<String>) -> GremlinError {
    GremlinError::profile(text)
}

fn needs_virtual_button(input_type: InputType, behavior: InputType) -> bool {
    behavior == InputType::JoystickButton
        && matches!(input_type, InputType::JoystickAxis | InputType::JoystickHat)
}

/// A new virtual button as Python's `VirtualAxisButton()` / `VirtualHatButton()` write it.
pub fn default_virtual_button(input_type: InputType) -> Option<Element> {
    let mut vb = Element::new("virtual-button");
    match input_type {
        InputType::JoystickAxis => {
            for (tag, text) in [
                ("lower-limit", "-0.1"),
                ("upper-limit", "0.1"),
                ("axis-button-direction", "anywhere"),
            ] {
                vb.children
                    .push(Node::Element(Element::with_text(tag, text)));
            }
            Some(vb)
        }
        InputType::JoystickHat => Some(vb),
        _ => None,
    }
}

/// Python's reading of an input: values normalised as Python's types write them back
/// (device id as a UUID, input type and behaviour names, numbers).
fn normalize_input(input: &mut Input) {
    input.device_id = normalize_uuid(&input.device_id);
    if let Ok(kind) = InputType::from_name(&input.input_type) {
        input.input_type = kind.name().to_owned();
    }
    if let Some(number) = crate::pyfloat::python_int(&input.input_id) {
        input.input_id = number.to_string();
    }
    for binding in &mut input.bindings {
        if let Ok(kind) = InputType::from_name(&binding.behavior) {
            binding.behavior = kind.name().to_owned();
        }
    }
}

/// Takes every `<action-id>` out of the library's actions that names an action the library
/// doesn't have (05 S67, list 25). The message counts the links left out and names the inputs
/// whose actions held them ("Button 3 (Default)"), an action no input reaches by its label;
/// None when nothing was missing.
fn leave_out_missing_children(doc: &mut Profile) -> Option<String> {
    fn prune(element: &mut Element, known: &HashSet<String>) -> usize {
        let before = element.children.len();
        element.children.retain(|node| match node {
            Node::Element(e) if e.tag == "action-id" => e
                .text()
                .is_some_and(|t| known.contains(&normalize_uuid(&t))),
            _ => true,
        });
        let mut gone = before - element.children.len();
        for node in &mut element.children {
            if let Node::Element(e) = node {
                gone += prune(e, known);
            }
        }
        gone
    }
    let known: HashSet<String> = doc
        .library
        .iter()
        .filter_map(|a| a.attribute("id").map(normalize_uuid))
        .collect();
    let mut holders: Vec<(String, usize)> = Vec::new();
    for action in &mut doc.library {
        let gone = prune(action, &known);
        if gone > 0 {
            holders.push((action.attribute("id").unwrap_or_default().to_owned(), gone));
        }
    }
    let total: usize = holders.iter().map(|(_, n)| n).sum();
    if total == 0 {
        return None;
    }
    let mut names: Vec<String> = Vec::new();
    for (id, _) in &holders {
        let mut found = false;
        for input in &doc.inputs {
            let reaches = input.bindings.iter().any(|b| {
                actions::reachable(&doc.library, std::slice::from_ref(&b.root_action))
                    .iter()
                    .any(|r| normalize_uuid(r) == normalize_uuid(id))
            });
            if reaches {
                found = true;
                let name = missing_input_name(input);
                if !names.contains(&name) {
                    names.push(name);
                }
            }
        }
        if !found {
            let label = doc
                .library
                .iter()
                .find(|a| a.attribute("id") == Some(id.as_str()))
                .map(action_label)
                .unwrap_or_default();
            if !names.contains(&label) {
                names.push(label);
            }
        }
    }
    let (count, verb) = if total == 1 {
        ("1 action is".to_owned(), "was")
    } else {
        (format!("{total} actions are"), "were")
    };
    Some(format!(
        "{count} missing from this profile and {verb} left out: {}.",
        names.join(", ")
    ))
}

/// "Button 3 (Default)": an input as the message names it.
fn missing_input_name(input: &Input) -> String {
    let control =
        crate::references::control_word(&input.device_id, &input.input_type, &input.input_id);
    format!("{control} ({})", input.mode)
}

/// Python `Library.from_xml`'s passes: the ids (normalized) of the actions that can be
/// read, each once every `<action-id>` it holds was read.
fn resolvable_actions(library: &[Element]) -> HashSet<String> {
    let mut done: HashSet<String> = HashSet::new();
    let mut waiting: Vec<&Element> = library.iter().collect();
    loop {
        let before = waiting.len();
        waiting.retain(|action| {
            let ready = actions::child_ids(action)
                .iter()
                .all(|child| done.contains(&normalize_uuid(child)));
            if ready {
                if let Some(id) = action.attribute("id") {
                    done.insert(normalize_uuid(id));
                }
            }
            !ready
        });
        if waiting.is_empty() || waiting.len() == before {
            return done;
        }
    }
}

/// Python `InputItem.descriptor()` of an input read from a file: the device as
/// `str(UUID)`, the type's name, a key's id as the `(scan code, extended)` pair `from_xml`
/// makes of it.
pub(crate) fn python_descriptor_of(device_id: &str, input_type: &str, input_id: &str) -> String {
    let kind = InputType::from_name(input_type).ok();
    let number = crate::pyfloat::python_int(input_id);
    let id = match (kind, &number) {
        (Some(InputType::Keyboard), Some(number)) => {
            let n = number.to_string().parse::<i64>().unwrap_or_default();
            format!(
                "({}, {})",
                n & 0xFF,
                if n >> 8 == 1 { "True" } else { "False" }
            )
        }
        (_, Some(number)) => number.to_string(),
        _ => input_id.to_owned(),
    };
    let name = kind.map_or_else(|| input_type.to_owned(), |k| k.name().to_owned());
    format!("{}: {name} {id}", normalize_uuid(device_id))
}

fn python_descriptor(input: &Input) -> String {
    python_descriptor_of(&input.device_id, &input.input_type, &input.input_id)
}

/// Reads one `<input>` element (Python `InputItem.from_xml`); `has_action` checks the
/// bindings' root actions.
fn parse_input(node: &Element, has_action: impl Fn(&str) -> bool) -> Result<Input> {
    let text = |tag: &str| node.child(tag).and_then(Element::text);
    let required = |tag: &str| {
        text(tag).ok_or_else(|| {
            profile_error(format!("Element input has no subelement with name {tag}"))
        })
    };
    let device_id = required("device-id")?;
    let input_type = required("input-type")?;
    let input_id = required("input-id")?;
    let mode = required("mode")?;
    let kind = InputType::from_name(&input_type)?;
    let mut bindings = Vec::new();
    for entry in node.elements().filter(|e| e.tag == "action-configuration") {
        let root_action = entry
            .child("root-action")
            .and_then(Element::text)
            .ok_or_else(|| {
                profile_error(
                    "Element action-configuration has no subelement with name root-action",
                )
            })?;
        if !has_action(&root_action) {
            return Err(profile_error(format!(
                "{device_id}: {} {input_id} links to an invalid library item {root_action}",
                kind.name()
            )));
        }
        let behavior = entry
            .child("behavior")
            .and_then(Element::text)
            .ok_or_else(|| {
                profile_error("Element action-configuration has no subelement with name behavior")
            })?;
        let behavior_type = InputType::from_name(&behavior)?;
        let virtual_button = if needs_virtual_button(kind, behavior_type) {
            Some(entry.child("virtual-button").cloned().ok_or_else(|| {
                profile_error(format!(
                    "Missing virtual-button entry for input {input_id} of device {device_id}"
                ))
            })?)
        } else {
            None
        };
        bindings.push(Binding {
            root_action: root_action.trim().to_owned(),
            behavior,
            virtual_button,
        });
    }
    let osc_uid = text("osc-uid")
        .map(|u| u.trim().to_owned())
        .filter(|u| !u.is_empty());
    let mut input = Input {
        device_id,
        input_type,
        mode,
        input_id,
        osc_uid,
        bindings,
        action_name: text("action-name").unwrap_or_default(),
    };
    normalize_input(&mut input);
    Ok(input)
}

/// UUID-shaped text in `text` (Python `_ACTION_ID`), lower case, in order.
fn uuids_in(text: &str) -> Vec<(usize, String)> {
    let bytes = text.as_bytes();
    let shape = [8usize, 4, 4, 4, 12];
    let mut out = Vec::new();
    let mut i = 0;
    while i + 36 <= bytes.len() {
        let mut pos = i;
        let mut ok = true;
        for (g, len) in shape.iter().enumerate() {
            if !bytes[pos..pos + len].iter().all(u8::is_ascii_hexdigit) {
                ok = false;
                break;
            }
            pos += len;
            if g < 4 {
                if bytes[pos] != b'-' {
                    ok = false;
                    break;
                }
                pos += 1;
            }
        }
        if ok {
            out.push((i, text[i..i + 36].to_ascii_lowercase()));
            i += 36;
        } else {
            i += 1;
        }
    }
    out
}

/// `text` with each id of `new_ids` (lower case) replaced, in one pass.
fn swap_uuids(text: &str, new_ids: &HashMap<String, String>) -> String {
    let mut out = String::with_capacity(text.len());
    let mut last = 0;
    for (at, old) in uuids_in(text) {
        if let Some(new) = new_ids.get(&old) {
            out.push_str(&text[last..at]);
            out.push_str(new);
            last = at + old.len();
        }
    }
    out.push_str(&text[last..]);
    out
}

fn action_label(action: &Element) -> String {
    action
        .elements()
        .find(|p| {
            p.tag == "property"
                && p.child("name").and_then(Element::text).as_deref() == Some("action-label")
        })
        .and_then(|p| p.child("value"))
        .and_then(Element::text)
        .filter(|t| !t.is_empty())
        .unwrap_or_else(|| action.attribute("type").unwrap_or_default().to_owned())
}

/// Python `_check_snapshot`: the snapshot's actions and input read back on their own.
fn check_snapshot(snapshot: &InputSnapshot) -> Result<(Vec<Element>, Input)> {
    let wrap = |e: GremlinError| match e {
        GremlinError::Profile(_) => e,
        other => {
            // Gripe 92: the exact cause goes to the log, not into the window.
            log::warn!(target: "system", "The kept copy of the input can't be read: {other}");
            profile_error("The kept copy of the input can't be read.".to_owned())
        }
    };
    // `ElementTree.fromstring`'s own words for XML that is not well formed.
    let unreadable = |text: &str, e: &GremlinError| {
        let why =
            crate::device_pack::xml_error::parse_error_text(text).unwrap_or_else(|| e.to_string());
        log::warn!(target: "system", "The kept copy of the input can't be read: {why}");
        profile_error("The kept copy of the input can't be read.".to_owned())
    };
    // Every block is parsed first (a bad one is named before `Library.from_xml` looks at
    // any); that reads the `<action>` entries of `./library/action`, a block of another
    // name is skipped.
    let mut blocks: Vec<Element> = Vec::new();
    for block in &snapshot.actions {
        blocks.push(parse_element(block).map_err(|e| unreadable(block, &e))?);
    }
    let library: Vec<Element> = blocks.into_iter().filter(|b| b.tag == "action").collect();
    let entries: Vec<&Element> = library.iter().collect();
    library_check(&entries).map_err(profile_error)?;
    let node = parse_element(&snapshot.input).map_err(|e| unreadable(&snapshot.input, &e))?;
    let input = parse_input(&node, |id| {
        library.iter().any(|a| a.attribute("id") == Some(id))
    })
    .map_err(wrap)?;
    Ok((library, input))
}
