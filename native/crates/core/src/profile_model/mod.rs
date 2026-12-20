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

impl ProfileModel {
    /// A new, empty profile (Python `Profile()`): unsaved until [`mark_clean`](Self::mark_clean).
    pub fn new() -> Self {
        let doc = Profile::default();
        Self {
            groups: Vec::new(),
            settings: Settings::default(),
            options_macro_delay: settings::FALLBACK_MACRO_DELAY,
            fpath: None,
            id: NEXT_PROFILE_ID.fetch_add(1, Ordering::Relaxed),
            edits: 0,
            outside: OutsideEdits::program(),
            saved_snapshot: None,
            unsaved_seen: None,
            load_warnings: Vec::new(),
            unknown_types: Vec::new(),
            bound_types: HashMap::new(),
            made_types: HashMap::new(),
            clash_logged: HashSet::new(),
            new_id: Box::new(random_uuid),
            other_unsaved: None,
            edit_lock: None,
            rules: None,
            osc: None,
            osc_missing: Vec::new(),
            scripts_dir: None,
            drafts: Vec::new(),
            next_draft: 1,
            copied_from: HashMap::new(),
            change_guards: Vec::new(),
            obj_gen: HashMap::new(),
            next_gen: 1,
            renamed: Vec::new(),
            mode_steps: modes::ModeSteps::default(),
            api_changed: Vec::new(),
            doc,
        }
    }

    /// An empty profile that knows what a load needs from the program (File > New takes the
    /// same [`LoadContext`] a load does).
    pub fn new_in(ctx: &LoadContext) -> Self {
        let mut model = Self::new();
        model.options_macro_delay = ctx.options_macro_delay;
        model.rules.clone_from(&ctx.rules);
        model.osc.clone_from(&ctx.osc);
        model.scripts_dir.clone_from(&ctx.scripts_dir);
        model
    }

    /// Reads a profile file's text (Python `Profile.from_xml`); counts as saved.
    pub fn load(text: &str, fpath: Option<PathBuf>, ctx: &LoadContext) -> Result<Self> {
        // Python `from_xml`: parsed, the version checked, then `_read_root` reads the
        // settings first (the elements it requires), then the library, then the inputs.
        let root = profile_xml::parse_element(text)?;
        let readable = root
            .attribute("version")
            .and_then(|v| v.trim().parse::<u32>().ok())
            .is_some_and(|v| profile_xml::READABLE_VERSIONS.contains(&v));
        if readable {
            let settings = root
                .elements()
                .find(|e| e.tag == "settings")
                .ok_or_else(|| profile_error("Missing settings node in profile."))?;
            Settings::check_element(settings)?;
        }
        let (mut doc, mode_warnings) = profile_xml::read_with_warnings(text)?;
        let mut model = Self::new_in(ctx);
        model.fpath = fpath;
        model.settings = Settings::from_element(&doc.settings);
        let mut ids: HashSet<&str> = HashSet::new();
        for action in &doc.library {
            let (Some(id), Some(kind)) = (action.attribute("id"), action.attribute("type")) else {
                return Err(profile_error("Incomplete library action specification"));
            };
            if !ids.insert(id) {
                return Err(profile_error(format!(
                    "Duplicate library action entry with id '{id}'"
                )));
            }
            if let Some(known) = &ctx.known_action_types {
                if !known.iter().any(|k| k == kind)
                    && !model.unknown_types.iter().any(|k| k == kind)
                {
                    model.unknown_types.push(kind.to_owned());
                }
            }
        }
        if !model.unknown_types.is_empty() {
            log::warn!(
                target: "system",
                "The profile has actions of a type this program doesn't have ({}); they are \
                 kept as they are.",
                model.unknown_types.join(", ")
            );
            model.load_warnings.push(format!(
                "This profile has actions of a type this program doesn't have: {}. They are \
                 kept as they are and saved with the profile, but do nothing.",
                model.unknown_types.join(", ")
            ));
        }
        model.load_warnings.extend(mode_warnings);
        // 05 S67 (list 25): a link to an action the file doesn't have is left out and told
        // once; the file itself changes only at Save.
        if let Some(text) = leave_out_missing_children(&mut doc) {
            model.load_warnings.push(text);
        }
        // Python `Library.from_xml`: an action is read once every action it holds is;
        // one that holds an action the file doesn't have (or one of those) is left out
        // ("action resolution chain"), and a binding to it stops the load below.
        let library_ids = resolvable_actions(&doc.library);
        if library_ids.len() < doc.library.len() {
            log::error!(target: "system", "Loading profile failed due to action resolution chain");
            doc.library.retain(|a| {
                a.attribute("id")
                    .is_some_and(|id| library_ids.contains(&normalize_uuid(id)))
            });
        }
        let inputs = doc.inputs.clone();
        // Python `InputItemBinding.from_xml`: a binding whose root action the library doesn't
        // have stops the load (a recovery copy or a Run copy of a profile with an unfinished
        // action inside another has one: `_xml_text` leaves the unfinished action out).
        for input in &inputs {
            let mut shown = input.clone();
            normalize_input(&mut shown);
            for binding in &shown.bindings {
                if !library_ids.contains(&normalize_uuid(&binding.root_action)) {
                    return Err(profile_error(format!(
                        "{} links to an invalid library item {}",
                        python_descriptor(&shown),
                        normalize_uuid(&binding.root_action)
                    )));
                }
            }
        }
        model.doc = doc;
        model.doc.version = profile_xml::CURRENT_VERSION;
        model.check_startup_mode();
        for mut input in inputs {
            normalize_input(&mut input);
            if let Some(missing) = model.read_osc_input(&mut input) {
                model.osc_missing.push(missing);
            }
            let key = InputKey::of(&input);
            for binding in &input.bindings {
                if let Ok(behavior) = InputType::from_name(&binding.behavior) {
                    let root = binding.root_action.clone();
                    model.bind_behavior(&root, behavior, &key.descriptor());
                }
            }
            model.group_mut(&input.device_id).push(input);
        }
        model.warn_unlisted_modes();
        model.warn_missing_osc();
        model.sync();
        let text = model.xml_text();
        model.set_saved(text);
        Ok(model)
    }

    /// Ids for new actions come from `source` (tests: fixed ids).
    pub fn set_id_source(&mut self, source: impl FnMut() -> String + Send + 'static) {
        self.new_id = Box::new(source);
    }

    /// Files the profile's Save also writes (Logical Device, OSC, Device Bindings layouts)
    /// have unsaved changes (Python `_logical_unsaved`).
    pub fn set_other_unsaved(&mut self, check: Option<Box<dyn Fn() -> bool + Send>>) {
        self.other_unsaved = check;
    }

    /// The profile's end of THE one edit lock (04 S49, D-04-NO-PROFILE-EDITS-RUNNING): the
    /// program's own `editing_locked` (Python `binding_summary.editing_locked`, owned by
    /// `ProfileHost`), handed over by `ProfileHost::bind`; this is the same lock, not a second
    /// one. The edit surfaces read it through [`refuse_edit`](Self::refuse_edit): a binding's
    /// edits, an action's edits and the action tree, the modes, the scripts.
    pub fn set_edit_lock(&mut self, locked: Option<Box<dyn Fn() -> bool + Send>>) {
        self.edit_lock = locked;
    }

    /// A Run is going, so profile edits are refused (see [`set_edit_lock`](Self::set_edit_lock)).
    pub fn edits_locked(&self) -> bool {
        self.edit_lock.as_ref().is_some_and(|locked| locked())
    }

    /// The guard every edit surface passes (04 S49): true while a Run is going, with the
    /// program's existing log line and nothing else (no new message text anywhere); the
    /// edit then does nothing.
    pub fn refuse_edit(&self) -> bool {
        if !self.edits_locked() {
            return false;
        }
        log::info!(target: "system", "{EDIT_REFUSED_TEXT}");
        true
    }

    /// The refusal as an error, for the edits that answer a `Result` (shown nowhere; the
    /// callers log it).
    pub(crate) fn refused_error() -> GremlinError {
        // UNLOGGED: a refused edit is silent apart from the INFO "Edit refused" line
        // `refuse_edit` writes (04 S49); Python has no error here.
        GremlinError::Profile(crate::error::ErrorText::unlogged(EDIT_REFUSED_TEXT))
    }

    /// Options > Action > Macro > Default delay, written while the profile follows it.
    pub fn set_options_macro_delay(&mut self, delay: f64) {
        self.options_macro_delay = delay;
        self.sync();
    }

    /// What makes an action unfinished (see [`ActionRules`]); None: every action is
    /// finished.
    pub fn set_rules(&mut self, rules: Option<Arc<ActionRules>>) {
        self.rules = rules;
    }

    pub fn rules(&self) -> Option<&ActionRules> {
        self.rules.as_deref()
    }

    /// OSC's rows for OSC inputs; set before [`refresh_osc_items`](Self::refresh_osc_items).
    pub fn set_osc_lookup(&mut self, osc: Option<OscLookup>) {
        self.osc = osc;
    }

    // ---- OSC inputs ----------------------------------------------------------------

    /// Python `InputItem.from_xml` + `refresh_osc` for one input read from a file: an OSC
    /// input takes the current type and number of its uid (or of its type and number when
    /// it has none); a uid OSC doesn't have leaves it as it was and returns its key (it is
    /// missing). `None`: not an OSC input, or found.
    fn read_osc_input(&self, input: &mut Input) -> Option<InputKey> {
        if !is_osc_device(&input.device_id) {
            return None;
        }
        let osc = self.osc.as_ref()?;
        let key = InputKey::of(input);
        let number = Some(key.input_id);
        let (ident, uid) = osc.resolve(input.osc_uid.as_deref(), Some(key.input_type), number);
        input.osc_uid = uid;
        match ident {
            Some((kind, id)) => {
                input.input_type = kind.name().to_owned();
                input.input_id = id.to_string();
                None
            }
            None => Some(key),
        }
    }

    /// Python `Profile.refresh_osc_items`: every OSC input takes its uid's current number
    /// (or is flagged missing); after OSC's rows change, and before a Run.
    pub fn refresh_osc_items(&mut self) {
        if self.osc.is_none() {
            return;
        }
        let mut groups = std::mem::take(&mut self.groups);
        let mut missing = Vec::new();
        let mut changed = false;
        for input in groups.iter_mut().flat_map(|(_, items)| items.iter_mut()) {
            let before = input.clone();
            if let Some(key) = self.read_osc_input(input) {
                missing.push(key);
            }
            changed |= *input != before;
        }
        self.groups = groups;
        self.osc_missing = missing;
        if changed {
            self.note_edit();
        }
        self.sync();
    }

    /// Python `InputItem.osc_missing`: OSC's file has no input with this OSC input's uid.
    pub fn is_osc_missing(&self, key: &InputKey) -> bool {
        self.osc_missing.contains(key)
    }

    /// Python `Profile._warn_missing_osc`: bindings on OSC inputs OSC's file doesn't have
    /// are kept (they point at their uid, never re-targeted) and named in a load warning
    /// (D-09-OSC-FILE decision 2).
    fn warn_missing_osc(&mut self) {
        let count = self
            .osc_missing
            .iter()
            .filter(|key| self.input(key).is_some_and(|i| !i.bindings.is_empty()))
            .count();
        if count > 0 {
            let plural = count != 1;
            self.load_warnings.push(format!(
                "{count} binding{} in this profile {} on OSC inputs that no longer exist; they are kept but do nothing.",
                if plural { "s" } else { "" },
                if plural { "are" } else { "is" },
            ));
        }
    }

    /// The document the wiring builds from.
    pub fn document(&self) -> &Profile {
        &self.doc
    }

    /// Unique per model (with [`edit_count`](Self::edit_count), says whether anything
    /// changed since a recovery tick).
    pub fn id(&self) -> u64 {
        self.id
    }

    /// This model's edits and the outside ones ([`note_outside_edit`]): Python's global
    /// count.
    pub fn edit_count(&self) -> u64 {
        self.edits + self.outside.count()
    }

    /// The outside edits this model counts (the program's unless set).
    pub fn set_outside_edits(&mut self, outside: Arc<OutsideEdits>) {
        self.outside = outside;
        self.unsaved_seen = None;
    }

    /// This model's own edits, without the program-wide outside ones (a test that
    /// counts one call's edits while other tests run).
    pub fn own_edit_count(&self) -> u64 {
        self.edits
    }

    /// Something this profile saves changed where no edit operation sees it.
    pub fn note_edit(&mut self) {
        self.edits += 1;
    }

    pub fn fpath(&self) -> Option<&Path> {
        self.fpath.as_deref()
    }

    pub fn set_fpath(&mut self, fpath: Option<PathBuf>) {
        self.fpath = fpath;
    }

    /// What to tell the user after the load.
    pub fn load_warnings(&self) -> &[String] {
        &self.load_warnings
    }

    /// Action types in the file this program doesn't have.
    pub fn unknown_types(&self) -> &[String] {
        &self.unknown_types
    }

    // ---- saved state -------------------------------------------------------------

    /// The profile as Python's `_xml_text` writes it: only the actions inputs use.
    pub fn xml_text(&self) -> String {
        // `write_filtered` leaves out the actions no input uses (doc.inputs is kept in
        // step) and the ones that are not valid (`Library.to_xml`).
        let invalid = |a: &Element| self.rules.as_ref().is_some_and(|r| !r.is_valid(a));
        profile_xml::write_filtered(&self.writable(), &|a| !invalid(a))
    }

    /// Python `_xml_text(keep_unfinished=True)`: with the unfinished actions inputs use,
    /// so the text reads back whole (a recovery copy, the Run's copy;
    /// J1D2-RECOVERY-UNFINISHED).
    pub fn xml_text_keeping_unfinished(&self) -> String {
        profile_xml::write_filtered(&self.writable(), &|_| true)
    }

    /// The document as Python's `_xml_text` writes it: an OSC input's uid worked out from
    /// its type and number (`InputItem.to_xml`) is applied on a copy.
    fn writable(&self) -> Cow<'_, Profile> {
        let osc_fill = self.osc.is_some()
            && self.doc.inputs.iter().any(|i| {
                i.osc_uid.is_none() && is_osc_device(&i.device_id) && !i.bindings.is_empty()
            });
        if !osc_fill {
            return Cow::Borrowed(&self.doc);
        }
        let mut doc = self.doc.clone();
        if let Some(osc) = &self.osc {
            for input in &mut doc.inputs {
                if input.osc_uid.is_none() && is_osc_device(&input.device_id) {
                    let key = InputKey::of(input);
                    input.osc_uid = osc
                        .resolve(None, Some(key.input_type), Some(key.input_id))
                        .1
                        .filter(|u| !u.is_empty());
                }
            }
        }
        Cow::Owned(doc)
    }

    /// The text as saved or opened (None: never saved, a new profile).
    pub fn saved_snapshot(&self) -> Option<&str> {
        self.saved_snapshot.as_deref()
    }

    fn set_saved(&mut self, text: String) {
        self.saved_snapshot = Some(text);
        self.unsaved_seen = Some((self.edit_count(), false));
    }

    /// A new, untouched profile has nothing to lose: only later edits count.
    pub fn mark_clean(&mut self) {
        let text = self.xml_text();
        self.set_saved(text);
    }

    /// A profile restored from a recovery copy (Python `ProfileRecovery.restore`:
    /// `_set_saved(base or "")`, then `_saved_snapshot = base`): unsaved against `base`, the
    /// open profile's saved text when it is the same profile, else against nothing.
    pub fn set_saved_base(&mut self, base: Option<String>) {
        self.unsaved_seen = Some((self.edit_count(), false));
        self.saved_snapshot = base;
    }

    fn other_files_unsaved(&self) -> bool {
        self.other_unsaved.as_ref().is_some_and(|check| check())
    }

    /// Compares the profile with its saved snapshot (always; the Save, Discard and quit
    /// questions use this).
    pub fn has_unsaved_changes(&mut self) -> bool {
        let result = match &self.saved_snapshot {
            None => true,
            Some(_) if self.other_files_unsaved() => true,
            Some(saved) => self.xml_text() != *saved,
        };
        self.unsaved_seen = Some((self.edit_count(), result));
        result
    }

    /// The title's "*": the last answer again while no edit was noted since (04 Q19).
    pub fn looks_unsaved(&mut self) -> bool {
        if self.other_files_unsaved() {
            return true;
        }
        match self.unsaved_seen {
            Some((count, answer)) if count == self.edit_count() => answer,
            _ => self.has_unsaved_changes(),
        }
    }

    /// Writes the profile (Python `Profile.to_xml`): device names of the profile's inputs
    /// are filled in first (`name_of` gives a connected device's name), then `write` gets
    /// the file's bytes (UTF-8 with a byte order mark), then the profile counts as saved.
    pub fn save(
        &mut self,
        path: &Path,
        name_of: impl Fn(&str) -> Option<String>,
        write: impl FnOnce(&Path, &[u8]) -> Result<()>,
    ) -> Result<Saved> {
        self.save_with(path, true, name_of, write)
    }

    /// [`save`](Self::save) with Python's `to_xml(prune=...)`: `prune` takes the unfinished
    /// actions out of the open profile first ([`prune_for_save`](Self::prune_for_save)).
    pub fn save_with(
        &mut self,
        path: &Path,
        prune: bool,
        name_of: impl Fn(&str) -> Option<String>,
        write: impl FnOnce(&Path, &[u8]) -> Result<()>,
    ) -> Result<Saved> {
        if prune {
            self.prune_for_save();
        }
        self.update_device_names(name_of);
        let text = self.xml_text();
        let mut bytes = "\u{feff}".as_bytes().to_vec();
        bytes.extend_from_slice(text.as_bytes());
        write(path, &bytes)?;
        let before = self.saved_snapshot.clone();
        self.fpath = Some(path.to_path_buf());
        self.set_saved(text.clone());
        let by_api = std::mem::take(&mut self.api_changed);
        Ok(Saved {
            before,
            text,
            by_api,
        })
    }

    /// The control API changed these inputs: their History entries at the next save are
    /// marked "(by API)", whoever saves (13 S7). An Undo through the API leaves them marked.
    pub fn mark_api_changed(&mut self, keys: &[InputKey]) {
        for key in keys {
            if !self.api_changed.contains(key) {
                self.api_changed.push(key.clone());
            }
        }
    }

    // ---- settings ----------------------------------------------------------------

    pub fn settings(&self) -> &Settings {
        &self.settings
    }

    /// Changes the settings; counted as an edit. Does nothing while a Run goes: the Startup
    /// Mode, the macro delay, the vJoy Behavior and the initial vJoy axis values are saved in
    /// the profile (04 S49, D-04-NO-PROFILE-EDITS-RUNNING-VJOY).
    pub fn edit_settings(&mut self, change: impl FnOnce(&mut Settings)) {
        if self.refuse_edit() {
            return;
        }
        change(&mut self.settings);
        self.note_edit();
        self.sync();
    }

    /// A Startup Mode that is neither a mode nor Last Active is Last Active (GL-039).
    fn check_startup_mode(&mut self) {
        let name = self.settings.startup_mode.clone();
        if name == LAST_ACTIVE || self.mode_exists(&name) {
            return;
        }
        let said = format!(
            "Startup Mode '{name}' isn't a mode of this profile; Last Active is used instead."
        );
        log::warn!(target: "system", "{said}");
        // Said on screen too (gripe 87).
        self.load_warnings.push(said);
        self.settings.startup_mode = LAST_ACTIVE.to_owned();
    }

    fn warn_unlisted_modes(&mut self) {
        let mut counts: std::collections::BTreeMap<String, usize> = Default::default();
        for input in self.groups.iter().flat_map(|(_, items)| items) {
            if !input.bindings.is_empty() && !self.mode_exists(&input.mode) {
                *counts.entry(input.mode.clone()).or_default() += 1;
            }
        }
        if counts.is_empty() {
            return;
        }
        let listed: Vec<String> = counts
            .iter()
            .map(|(mode, n)| format!("{mode} ({n} input{})", if *n == 1 { "" } else { "s" }))
            .collect();
        self.load_warnings.push(format!(
            "Some bindings are in modes this profile doesn't list, so they don't show or run: \
             {}.",
            listed.join(", ")
        ));
    }

    // ---- keeping the document in step --------------------------------------------

    fn sync(&mut self) {
        self.doc.inputs = self
            .groups
            .iter()
            .flat_map(|(_, items)| items.iter().cloned())
            .collect();
        self.doc.settings = self.settings.to_element(self.options_macro_delay);
    }

    fn group_mut(&mut self, device: &str) -> &mut Vec<Input> {
        let at = match self.groups.iter().position(|(d, _)| d == device) {
            Some(i) => i,
            None => {
                self.groups.push((device.to_owned(), Vec::new()));
                self.groups.len() - 1
            }
        };
        &mut self.groups[at].1
    }

    // ---- inputs and bindings -----------------------------------------------------

    /// Every input, per device in Python's order.
    pub fn inputs(&self) -> impl Iterator<Item = &Input> {
        self.groups.iter().flat_map(|(_, items)| items)
    }

    /// The device ids in Python's `inputs` order (a device whose inputs all left stays).
    pub fn device_order(&self) -> Vec<&str> {
        self.groups.iter().map(|(d, _)| d.as_str()).collect()
    }

    /// Python `get_input_item` without creating.
    pub fn input(&self, key: &InputKey) -> Option<&Input> {
        self.inputs().find(|i| key.matches(i))
    }

    fn input_mut(&mut self, key: &InputKey) -> Option<&mut Input> {
        self.groups
            .iter_mut()
            .flat_map(|(_, items)| items.iter_mut())
            .find(|i| key.matches(i))
    }

    /// Python `get_input_item(..., create_if_missing=True)`: an empty input is added at
    /// the end of its device's inputs.
    pub fn get_or_create_input(&mut self, key: &InputKey) -> &Input {
        if self.input(key).is_none() {
            let input = Input {
                device_id: key.device_id.clone(),
                input_type: key.input_type.name().to_owned(),
                mode: key.mode.clone(),
                input_id: key.input_id.to_string(),
                osc_uid: None,
                bindings: Vec::new(),
                action_name: String::new(),
            };
            self.group_mut(&key.device_id).push(input);
            self.sync();
        }
        self.inputs()
            .find(|i| key.matches(i))
            .unwrap_or_else(|| unreachable!("the input was just added"))
    }

    /// Python `item.osc_uid = uid` on an input that is there: no edit is noted (the field is
    /// set on the item, as the Logical Device page does when it links an OSC input).
    pub fn set_input_osc_uid(&mut self, key: &InputKey, uid: &str) {
        if let Some(input) = self.input_mut(key) {
            input.osc_uid = Some(uid.to_owned());
        }
    }

    /// The user's name for an input (05 Q15).
    pub fn set_action_name(&mut self, key: &InputKey, name: &str) -> Result<()> {
        if self.refuse_edit() {
            return Err(Self::refused_error());
        }
        let input = self
            .input_mut(key)
            .ok_or_else(|| profile_error(format!("No input {}", key.descriptor())))?;
        input.action_name = name.to_owned();
        self.note_edit();
        self.sync();
        Ok(())
    }

    /// Python `InputItem.add_item_binding`: a new binding with a new Root, the input's own
    /// type as behaviour. Returns the root's id.
    pub fn add_binding(&mut self, key: &InputKey) -> String {
        if self.refuse_edit() {
            return String::new();
        }
        self.get_or_create_input(key);
        let id = (self.new_id)();
        self.doc.library.push(actions::new_root(&id));
        let behavior = key.input_type.name().to_owned();
        if let Some(input) = self.input_mut(key) {
            input.bindings.push(Binding {
                root_action: id.clone(),
                behavior,
                virtual_button: None,
            });
        }
        self.note_edit();
        self.sync();
        id
    }

    /// Python `InputItem.remove_item_binding`. Its actions stay in the library (Undo) but
    /// are no longer saved.
    pub fn remove_binding(&mut self, key: &InputKey, index: usize) -> Result<()> {
        if self.refuse_edit() {
            return Err(Self::refused_error());
        }
        let input = self
            .input_mut(key)
            .ok_or_else(|| profile_error(format!("No input {}", key.descriptor())))?;
        if index >= input.bindings.len() {
            return Err(profile_error(format!(
                "{} has no binding {index}",
                key.descriptor()
            )));
        }
        input.bindings.remove(index);
        self.note_edit();
        self.sync();
        Ok(())
    }

    /// Puts a binding back at `index` (clamped to the end; Python `sequences.insert(min(index,
    /// len), binding)`, the undo of [`remove_binding`](Self::remove_binding), `binding_edit`).
    pub fn insert_binding(&mut self, key: &InputKey, index: usize, binding: Binding) -> Result<()> {
        if self.refuse_edit() {
            return Err(Self::refused_error());
        }
        let input = self
            .input_mut(key)
            .ok_or_else(|| profile_error(format!("No input {}", key.descriptor())))?;
        let at = index.min(input.bindings.len());
        input.bindings.insert(at, binding);
        self.note_edit();
        self.sync();
        Ok(())
    }

    /// The binding header's behaviour change (Python `InputItemBindingModel._set_behavior`):
    /// a new virtual button when one is needed, and the root's actions removed.
    pub fn set_behavior(
        &mut self,
        key: &InputKey,
        index: usize,
        behavior: InputType,
    ) -> Result<()> {
        if self.refuse_edit() {
            return Err(Self::refused_error());
        }
        let input = self
            .input_mut(key)
            .ok_or_else(|| profile_error(format!("No input {}", key.descriptor())))?;
        let binding = input
            .bindings
            .get_mut(index)
            .ok_or_else(|| profile_error(format!("{} has no binding {index}", key.descriptor())))?;
        if InputType::from_name(&binding.behavior).ok() == Some(behavior) {
            return Ok(());
        }
        binding.behavior = behavior.name().to_owned();
        binding.virtual_button = if needs_virtual_button(key.input_type, behavior) {
            default_virtual_button(key.input_type)
        } else {
            None
        };
        let root = binding.root_action.clone();
        let removed = self
            .doc
            .library
            .iter_mut()
            .find(|a| a.attribute("id") == Some(root.as_str()))
            .map(actions::clear_containers)
            .unwrap_or_default();
        self.release(&removed);
        self.note_edit();
        self.sync();
        Ok(())
    }

    /// Replaces a binding's virtual button (the Virtual Button editor).
    pub fn set_virtual_button(
        &mut self,
        key: &InputKey,
        index: usize,
        button: Element,
    ) -> Result<()> {
        if self.refuse_edit() {
            return Err(Self::refused_error());
        }
        let binding = self
            .input_mut(key)
            .and_then(|i| i.bindings.get_mut(index))
            .ok_or_else(|| profile_error(format!("{} has no binding {index}", key.descriptor())))?;
        binding.virtual_button = Some(button);
        self.note_edit();
        self.sync();
        Ok(())
    }

    /// The root actions of every binding of these inputs (Python `roots_of`).
    fn roots_of<'a>(inputs: impl IntoIterator<Item = &'a Input>) -> Vec<String> {
        inputs
            .into_iter()
            .flat_map(|i| i.bindings.iter().map(|b| b.root_action.clone()))
            .collect()
    }

    /// Ids of every action an input uses, with every action inside them.
    pub fn in_use(&self) -> HashSet<String> {
        let roots = Self::roots_of(self.inputs());
        actions::reachable(&self.doc.library, &roots)
            .into_iter()
            .map(str::to_owned)
            .collect()
    }

    /// The inputs that use this action (directly or inside another).
    pub fn users_of(&self, id: &str) -> Vec<InputKey> {
        self.inputs()
            .filter(|i| actions::reachable(&self.doc.library, &Self::roots_of([*i])).contains(&id))
            .map(InputKey::of)
            .collect()
    }

    /// The one removal rule (Python `Library.release`): these actions and everything in
    /// them leave the library unless an input uses them.
    pub fn release(&mut self, roots: &[String]) {
        let mut keep = self.in_use();
        keep.extend(self.draft_held());
        let gone: HashSet<String> = actions::reachable(&self.doc.library, roots)
            .into_iter()
            .filter(|id| !keep.contains(*id))
            .map(str::to_owned)
            .collect();
        self.doc
            .library
            .retain(|a| a.attribute("id").is_none_or(|id| !gone.contains(id)));
        for id in &gone {
            self.copied_from.remove(id);
        }
        self.note_edit();
    }

    /// Removes these inputs of a device and the actions only they used.
    pub fn drop_inputs(&mut self, device_id: &str, doomed: &[InputKey]) {
        let device_id = normalize_uuid(device_id);
        let mut removed = Vec::new();
        if let Some((_, items)) = self.groups.iter_mut().find(|(d, _)| *d == device_id) {
            let doomed: HashSet<&InputKey> = doomed.iter().collect();
            let (gone, kept): (Vec<Input>, Vec<Input>) = std::mem::take(items)
                .into_iter()
                .partition(|i| doomed.contains(&InputKey::of(i)));
            *items = kept;
            removed = gone;
        }
        let roots = Self::roots_of(&removed);
        self.sync();
        self.release(&roots);
    }

    /// Python `inputs.pop(key)` for every device with no inputs left (`_drop_inputs` and
    /// `_prune_empty_inputs` in `hardware_profile.py`): the empty groups leave the profile.
    pub fn drop_empty_devices(&mut self) {
        self.groups.retain(|(_, items)| !items.is_empty());
        self.sync();
    }

    /// Records a device's name in the profile's device list.
    pub fn remember_device(&mut self, device_id: &str, name: &str) {
        let device_id = normalize_uuid(device_id);
        match self
            .doc
            .devices
            .iter_mut()
            .find(|d| d.device_id == device_id)
        {
            Some(d) => d.device_name = name.to_owned(),
            None => self.doc.devices.push(Device {
                device_id,
                device_name: name.to_owned(),
            }),
        }
        self.note_edit();
    }

    /// Python `DeviceDatabase.update_for_uuids(self.inputs)`, at a save only (GL-153).
    pub fn update_device_names(&mut self, name_of: impl Fn(&str) -> Option<String>) {
        let order: Vec<String> = self.groups.iter().map(|(d, _)| d.clone()).collect();
        for device in order {
            if let Some(name) = name_of(&device) {
                match self.doc.devices.iter_mut().find(|d| d.device_id == device) {
                    Some(d) => d.device_name = name,
                    None => self.doc.devices.push(Device {
                        device_id: device,
                        device_name: name,
                    }),
                }
            }
        }
    }

    /// Moves these inputs of `source` to `target` (Python `move_inputs`). Returns how many
    /// of them have actions.
    pub fn move_inputs(&mut self, keys: &[InputKey], source: &str, target: &str) -> usize {
        let (source, target) = (normalize_uuid(source), normalize_uuid(target));
        let items = std::mem::take(self.group_mut(&source));
        let (mut moving, kept): (Vec<Input>, Vec<Input>) = items
            .into_iter()
            .partition(|i| keys.iter().any(|k| k.matches(i)));
        *self.group_mut(&source) = kept;
        for item in &mut moving {
            item.device_id = target.clone();
        }
        let with_actions = moving.iter().filter(|i| !i.bindings.is_empty()).count();
        self.group_mut(&target).extend(moving);
        self.note_edit();
        self.sync();
        with_actions
    }

    /// Every input of one device moves to the other and back (Swap Devices, 04 S77, S78).
    /// Returns how many moved inputs have actions.
    pub fn swap_device_inputs(&mut self, first: &str, second: &str) -> Result<usize> {
        let (first, second) = (normalize_uuid(first), normalize_uuid(second));
        self.note_edit();
        if first == second {
            return Err(GremlinError::gremlin(
                "A device can't be swapped with itself.",
            ));
        }
        let take = |groups: &mut Vec<(String, Vec<Input>)>, d: &str| {
            groups
                .iter_mut()
                .find(|(g, _)| g == d)
                .map(|(_, items)| std::mem::take(items))
                .unwrap_or_default()
        };
        let mut first_items = take(&mut self.groups, &first);
        let mut second_items = take(&mut self.groups, &second);
        let mut moved = 0;
        for item in &mut first_items {
            item.device_id = second.clone();
            moved += usize::from(!item.bindings.is_empty());
        }
        for item in &mut second_items {
            item.device_id = first.clone();
            moved += usize::from(!item.bindings.is_empty());
        }
        *self.group_mut(&second) = first_items;
        *self.group_mut(&first) = second_items;
        self.sync();
        Ok(moved)
    }

    /// Everything of device `source` becomes `target`'s, called `name` (03 S153): its inputs,
    /// what the actions name (`rewrite` gives an action's text with the id moved), the script
    /// variables and its entry in the device list. Of an input both have bindings for, the
    /// moved one stays.
    pub fn move_device(
        &mut self,
        source: &str,
        target: &str,
        name: &str,
        rewrite: &dyn Fn(&str) -> String,
    ) {
        let (source, target) = (normalize_uuid(source), normalize_uuid(target));
        let mut keys: Vec<InputKey> = Vec::new();
        let (mut emptied, mut replaced) = (Vec::new(), Vec::new());
        for input in self.inputs().filter(|i| i.device_id == source) {
            let key = InputKey::of(input);
            let same = InputKey {
                device_id: target.clone(),
                ..key.clone()
            };
            if self.input(&same).is_some() {
                if input.bindings.is_empty() {
                    emptied.push(key);
                    continue;
                }
                replaced.push(same);
            }
            keys.push(key);
        }
        self.drop_inputs(&source, &emptied);
        self.drop_inputs(&target, &replaced);
        self.move_inputs(&keys, &source, &target);
        self.groups.retain(|(device, _)| *device != source);
        for action in &mut self.doc.library {
            let before = actions::et_tostring(action);
            let after = rewrite(&before);
            if after != before {
                if let Ok(moved) = parse_element(&after) {
                    *action = moved;
                }
            }
        }
        for node in &mut self.doc.scripts.children {
            if let Node::Element(script) = node {
                actions::swap_uuid_values(script, &source, &target);
            }
        }
        if self.doc.devices.iter().any(|d| d.device_id == source) {
            self.doc.devices.retain(|d| d.device_id != source);
            self.remember_device(&target, name);
        }
        self.note_edit();
        self.sync();
    }

    /// Python `swap_devices.swap_devices`: actions, inputs and script variables of one
    /// stick move to the other and back. `limits` (each stick's controls): an input for a
    /// control one of them lacks stays (10 S27). The caller checks both are sticks.
    pub fn swap_devices(
        &mut self,
        source: &str,
        target: &str,
        limits: Option<(&Controls, &Controls)>,
    ) -> Result<SwapResult> {
        let (source, target) = (normalize_uuid(source), normalize_uuid(target));
        if source == target {
            return Err(GremlinError::gremlin(format!(
                "Device {source} can't be swapped with itself"
            )));
        }
        let middle = (self.new_id)();
        let swap_all = |elements: &mut [Element], old: &str, new: &str| {
            elements
                .iter_mut()
                .map(|e| actions::swap_uuid_values(e, old, new))
                .filter(|changed| *changed)
                .count()
        };
        let mut action_swaps = swap_all(&mut self.doc.library, &source, &middle);
        action_swaps += swap_all(&mut self.doc.library, &target, &source);
        swap_all(&mut self.doc.library, &middle, &target);

        let input_swaps = match limits {
            None => self.swap_device_inputs(&source, &target)?,
            Some((first_has, second_has)) => {
                let stays = |i: &Input| {
                    let key = InputKey::of(i);
                    let kind = match key.input_type {
                        InputType::JoystickButton => "button",
                        InputType::JoystickAxis => "axis",
                        InputType::JoystickHat => "hat",
                        _ => return false,
                    };
                    let has = |c: &Controls| c.get(kind).is_some_and(|s| s.contains(&key.input_id));
                    !has(first_has) || !has(second_has)
                };
                let keys_of = |groups: &Vec<(String, Vec<Input>)>, d: &str| -> Vec<InputKey> {
                    groups
                        .iter()
                        .filter(|(g, _)| g == d)
                        .flat_map(|(_, items)| items.iter().filter(|i| stays(i)).map(InputKey::of))
                        .collect()
                };
                let first_stay = keys_of(&self.groups, &source);
                let second_stay = keys_of(&self.groups, &target);
                let mut moved = self.swap_device_inputs(&source, &target)?;
                for (stay, home, away) in [
                    (first_stay, &source, &target),
                    (second_stay, &target, &source),
                ] {
                    if stay.is_empty() {
                        continue;
                    }
                    let moved_keys: Vec<InputKey> = stay
                        .into_iter()
                        .map(|mut k| {
                            k.device_id = away.clone();
                            k
                        })
                        .collect();
                    moved -= self.move_inputs(&moved_keys, away, home);
                }
                moved
            }
        };

        let middle = (self.new_id)();
        let scripts: &mut Vec<Node> = &mut self.doc.scripts.children;
        let mut user_script_swaps = 0;
        for pass in [(&source, &middle), (&target, &source)] {
            for node in scripts.iter_mut() {
                if let Node::Element(script) = node {
                    user_script_swaps +=
                        usize::from(actions::swap_uuid_values(script, pass.0, pass.1));
                }
            }
        }
        for node in scripts.iter_mut() {
            if let Node::Element(script) = node {
                actions::swap_uuid_values(script, &middle, &target);
            }
        }
        self.note_edit();
        self.sync();
        Ok(SwapResult {
            action_swaps,
            input_swaps,
            user_script_swaps,
        })
    }

    // ---- library -----------------------------------------------------------------

    /// The library action with this id (used or not).
    pub fn action(&self, id: &str) -> Option<&Element> {
        self.doc.action(id)
    }

    /// Every library action, in the saved file's order.
    pub fn library(&self) -> &[Element] {
        &self.doc.library
    }

    /// Changes one action in place; counted as an edit.
    pub fn edit_action<T>(
        &mut self,
        id: &str,
        change: impl FnOnce(&mut Element) -> T,
    ) -> Option<T> {
        let out = self.edit_action_unnoted(id, change)?;
        self.note_edit();
        Some(out)
    }

    /// Changes one action in place and notes no edit: Python's list changes of a Macro's
    /// steps (`macro_insert` / `macro_remove` / `macro_move`) noted none; the editor's own
    /// `note_edit` follows.
    pub fn edit_action_unnoted<T>(
        &mut self,
        id: &str,
        change: impl FnOnce(&mut Element) -> T,
    ) -> Option<T> {
        if self.refuse_edit() {
            return None;
        }
        let action = self
            .doc
            .library
            .iter_mut()
            .find(|a| a.attribute("id") == Some(id))?;
        Some(change(action))
    }

    /// [`edit_action`](Self::edit_action) noting `edits` edits instead of one (the
    /// Condition editor notes the counted edits its rule listed, none for an uncounted
    /// change).
    pub fn edit_action_counted<T>(
        &mut self,
        id: &str,
        edits: u64,
        change: impl FnOnce(&mut Element) -> T,
    ) -> Option<T> {
        if self.refuse_edit() {
            return None;
        }
        let action = self
            .doc
            .library
            .iter_mut()
            .find(|a| a.attribute("id") == Some(id))?;
        let out = change(action);
        self.edits += edits;
        Some(out)
    }

    /// Stores an action made elsewhere (Python `Library.add_action`): one with the same id
    /// is replaced in its place, with a warning.
    pub fn add_action(&mut self, action: Element) {
        let id = action.attribute("id").unwrap_or_default().to_owned();
        self.new_object(&id);
        match self
            .doc
            .library
            .iter_mut()
            .find(|a| a.attribute("id") == Some(id.as_str()))
        {
            Some(slot) => {
                log::warn!(target: "system", "Action with id {id} already exists, skipping.");
                *slot = action;
            }
            None => self.doc.library.push(action),
        }
        self.note_edit();
    }

    /// The library holds a new object under this id (a replacement or a new action).
    fn new_object(&mut self, id: &str) {
        self.obj_gen.insert(id.to_owned(), self.next_gen);
        self.next_gen += 1;
    }

    /// Which "object" the library action `id` is: it changes when the action is replaced by
    /// another (`add_action`, `add_inputs`, a `put_input` of another type), not when it is
    /// edited in place (Python's object identity; 0 for an action never replaced).
    pub fn object_generation(&self, id: &str) -> u64 {
        self.object_of(id)
    }

    fn object_of(&self, id: &str) -> u64 {
        self.obj_gen.get(id).copied().unwrap_or(0)
    }

    /// A new empty Root action (Python `Library.create("Root", ...)`); returns its id.
    pub fn create_root(&mut self) -> String {
        let id = (self.new_id)();
        self.add_action(actions::new_root(&id));
        id
    }

    /// Deletes an action, used or not (Python `Library.delete_action`).
    pub fn delete_action(&mut self, id: &str) {
        let before = self.doc.library.len();
        self.doc.library.retain(|a| a.attribute("id") != Some(id));
        if before == self.doc.library.len() {
            log::warn!(target: "system", "Attempting to remove non-existent action with id {id}.");
        }
        self.copied_from.remove(id);
        self.note_edit();
    }

    /// Puts `child` into `parent`'s container `selector` (its XML tag, e.g. `actions`,
    /// `true-actions`) at `index` (None: the end; Python `insert_action`).
    pub fn insert_action(
        &mut self,
        parent: &str,
        selector: &str,
        index: Option<usize>,
        child: &str,
    ) -> Result<()> {
        if self.action(child).is_none() {
            return Err(profile_error(format!(
                "Invalid key for library action: {child}"
            )));
        }
        let entry = Element::with_text("action-id", child);
        self.with_container(parent, selector, |container| {
            let ids: Vec<usize> = container
                .children
                .iter()
                .enumerate()
                .filter(|(_, n)| matches!(n, Node::Element(_)))
                .map(|(i, _)| i)
                .collect();
            let at = match index {
                Some(i) if i < ids.len() => ids[i],
                _ => container.children.len(),
            };
            container.children.insert(at, Node::Element(entry));
            container.children.retain(|n| matches!(n, Node::Element(_)));
            Ok(())
        })
    }

    /// Takes the action at `index` out of `parent`'s container (Python `remove_action`);
    /// returns its id. The action stays in the library ([`release`](Self::release) removes).
    pub fn remove_action(&mut self, parent: &str, selector: &str, index: usize) -> Result<String> {
        self.with_container(parent, selector, |container| {
            container.children.retain(|n| matches!(n, Node::Element(_)));
            if index >= container.children.len() {
                return Err(profile_error(format!(
                    "{parent}: attempting to remove action with invalid index ({index}) from \
                     container '{selector}'"
                )));
            }
            match container.children.remove(index) {
                Node::Element(e) => Ok(e.text().unwrap_or_default().trim().to_owned()),
                Node::Text(t) => Ok(t),
            }
        })
    }

    /// Moves an action inside one container (a drag in the action tree).
    pub fn move_action(
        &mut self,
        parent: &str,
        selector: &str,
        from: usize,
        to: usize,
    ) -> Result<()> {
        let id = self.remove_action(parent, selector, from)?;
        self.insert_action(parent, selector, Some(to), &id)
    }

    /// The ids in one container of an action.
    pub fn container(&self, parent: &str, selector: &str) -> Option<Vec<String>> {
        self.action(parent)
            .and_then(|a| actions::container_ids(a, selector))
    }

    fn with_container<T>(
        &mut self,
        parent: &str,
        selector: &str,
        change: impl FnOnce(&mut Element) -> Result<T>,
    ) -> Result<T> {
        if self.refuse_edit() {
            return Err(Self::refused_error());
        }
        let action = self
            .doc
            .library
            .iter_mut()
            .find(|a| a.attribute("id") == Some(parent))
            .ok_or_else(|| profile_error(format!("Invalid key for library action: {parent}")))?;
        let container = actions::container_mut(action, selector)
            .ok_or_else(|| profile_error(format!("{parent}: no container '{selector}'")))?;
        let out = change(container)?;
        self.note_edit();
        Ok(out)
    }

    /// Python `Library.bind_behavior` (05 S164): the root and its actions take the
    /// binding's behaviour, a container's actions the type it declares; an action two
    /// bindings of different types share keeps the first and is logged once.
    pub fn bind_behavior(&mut self, root: &str, behavior: InputType, place: &str) {
        let Some(root_el) = self.doc.action(root) else {
            return;
        };
        let root_type = root_el.attribute("type").unwrap_or_default().to_owned();
        self.bound_types.insert(root.to_owned(), behavior);
        let mut seen: HashSet<String> = HashSet::from([root.to_owned()]);
        let inner = actions::child_behavior(&root_type, behavior);
        let mut todo: Vec<(String, InputType)> = actions::child_ids(root_el)
            .into_iter()
            .map(|c| (c, inner))
            .collect();
        while let Some((id, mut wanted)) = todo.pop() {
            if !seen.insert(id.clone()) {
                continue;
            }
            let Some(action) = self.doc.action(&id) else {
                continue;
            };
            let first = *self.bound_types.entry(id.clone()).or_insert(wanted);
            if first != wanted {
                if self.clash_logged.insert(id.clone()) {
                    let label = action_label(action);
                    log::warn!(
                        target: "system",
                        "Action '{label}' is used by inputs of different types; at {place} it \
                         keeps working as {}.",
                        first.name()
                    );
                }
                wanted = first;
            }
            let inner =
                actions::child_behavior(action.attribute("type").unwrap_or_default(), wanted);
            todo.extend(actions::child_ids(action).into_iter().map(|c| (c, inner)));
        }
    }

    /// The input type an action works as (Python `behavior_type`): the binding it was read
    /// under, else the type it was made with or a copy took from its original (None: loaded
    /// and not under a binding read so far).
    pub fn behavior_of(&self, id: &str) -> Option<InputType> {
        self.bound_types
            .get(id)
            .or_else(|| self.made_types.get(id))
            .copied()
    }

    // ---- snapshots, Device Pack and History --------------------------------------

    /// An input and its actions as XML (Python `input_snapshot`); None without actions.
    pub fn input_snapshot(&self, key: &InputKey) -> Option<InputSnapshot> {
        self.snapshot_of(key, false)
    }

    /// Python `Library.snapshot(item, keep_empty=True)`: None only for an input that is not in
    /// the profile; an input with no actions gives a snapshot with none, so a restore of it
    /// keeps the input (the pages' Undo steps, KBD-REDO-LAST-ACTION).
    pub fn input_snapshot_keeping_empty(&self, key: &InputKey) -> Option<InputSnapshot> {
        self.snapshot_of(key, true)
    }

    fn snapshot_of(&self, key: &InputKey, keep_empty: bool) -> Option<InputSnapshot> {
        let input = self.input(key)?;
        if input.bindings.is_empty() && !keep_empty {
            return None;
        }
        let tree = actions::reachable(&self.doc.library, &Self::roots_of([input]));
        Some(InputSnapshot {
            input: actions::et_tostring(&input_element(input)),
            actions: tree
                .iter()
                .filter_map(|id| self.doc.action(id))
                .map(actions::et_tostring)
                .collect(),
        })
    }

    /// Replaces an input's actions with a snapshot (None: no actions; Python
    /// `put_input` / `Library.restore`). A snapshot that can't be read changes nothing.
    /// An action still in the library keeps its place and takes the kept settings, so a
    /// shared action is restored for every input using it (decision A2).
    pub fn put_input(
        &mut self,
        key: &InputKey,
        snapshot: Option<&InputSnapshot>,
        check_only: bool,
    ) -> Result<()> {
        self.note_edit();
        let parsed = match snapshot {
            Some(snap) => {
                if !self.mode_exists(&key.mode) {
                    return Err(profile_error(format!(
                        "The mode '{}' isn't in the profile.",
                        key.mode
                    )));
                }
                Some(check_snapshot(snap)?)
            }
            None => None,
        };
        if check_only {
            return Ok(());
        }
        let device = key.device_id.clone();
        let mut old_roots = Vec::new();
        if let Some((_, items)) = self.groups.iter_mut().find(|(d, _)| *d == device) {
            items.retain(|i| {
                let same = key.matches(i);
                if same {
                    old_roots.extend(i.bindings.iter().map(|b| b.root_action.clone()));
                }
                !same
            });
        }
        let old_actions: Vec<String> = actions::reachable(&self.doc.library, &old_roots)
            .into_iter()
            .map(str::to_owned)
            .collect();
        if let Some((library, mut input)) = parsed {
            for fresh in library {
                let id = fresh.attribute("id").unwrap_or_default().to_owned();
                let same_type = self
                    .doc
                    .action(&id)
                    .is_some_and(|e| e.attribute("type") == fresh.attribute("type"));
                if !same_type {
                    // Python updates an action of the same type in place; another type is
                    // a new object.
                    self.new_object(&id);
                }
                match self
                    .doc
                    .library
                    .iter_mut()
                    .find(|a| a.attribute("id") == Some(id.as_str()))
                {
                    Some(slot) => *slot = fresh,
                    None => self.doc.library.push(fresh),
                }
            }
            input.device_id = device.clone();
            // The key names the mode now; the copy may hold the name it had when it was
            // taken (04 S44: a step follows a renamed mode, so Undo puts it under the new name).
            input.mode.clone_from(&key.mode);
            self.group_mut(&device).push(input);
        }
        self.sync();
        self.release(&old_actions);
        Ok(())
    }

    /// Adds inputs, and the actions they use, given as XML (a Device Pack, a History
    /// entry; Python `add_inputs`). All or nothing. `remap`: ids the library already has
    /// get new ones (the same actions added twice must not clash).
    pub fn add_inputs(
        &mut self,
        device_id: &str,
        input_xml: &[String],
        action_xml: &[String],
        remap: bool,
    ) -> Result<Vec<InputKey>> {
        self.note_edit();
        let device = normalize_uuid(device_id);
        let (action_xml, input_xml) = if remap {
            self.remap_action_ids(action_xml, input_xml)
        } else {
            (action_xml.to_vec(), input_xml.to_vec())
        };
        let mut library = self.doc.library.clone();
        let mut added_ids: HashSet<String> = HashSet::new();
        let mut new_actions = Vec::new();
        for block in &action_xml {
            let action = parse_element(block)?;
            let (Some(id), Some(_)) = (action.attribute("id"), action.attribute("type")) else {
                return Err(profile_error("Incomplete library action specification"));
            };
            if !added_ids.insert(id.to_owned()) {
                return Err(profile_error(format!(
                    "Duplicate library action entry with id '{id}'"
                )));
            }
            new_actions.push(action);
        }
        // Python `Library.from_xml`: actions already here stay first, the file's in order.
        library.retain(|a| a.attribute("id").is_none_or(|id| !added_ids.contains(id)));
        library.extend(new_actions);
        let known: HashSet<&str> = library.iter().filter_map(|a| a.attribute("id")).collect();
        let mut items = Vec::new();
        for block in &input_xml {
            let node = parse_element(block)?;
            let mut input = parse_input(&node, |id| known.contains(id))?;
            input.device_id = device.clone();
            if input.mode.is_empty() {
                input.mode = "Default".into();
            }
            items.push(input);
        }
        self.doc.library = library;
        for id in &added_ids {
            self.new_object(id);
        }
        let keys = items.iter().map(InputKey::of).collect();
        self.group_mut(&device).extend(items);
        self.sync();
        Ok(keys)
    }

    fn remap_action_ids(
        &mut self,
        action_xml: &[String],
        input_xml: &[String],
    ) -> (Vec<String>, Vec<String>) {
        let library = self.doc.library.iter();
        let taken: HashSet<String> = library
            .filter_map(|a| a.attribute("id").map(str::to_ascii_lowercase))
            .collect();
        let mut mapping: HashMap<String, String> = HashMap::new();
        for block in action_xml {
            for (_, found) in uuids_in(block) {
                if taken.contains(&found) && !mapping.contains_key(&found) {
                    let new = (self.new_id)();
                    mapping.insert(found, new);
                }
            }
        }
        let swap = |text: &String| swap_uuids(text, &mapping);
        (
            action_xml.iter().map(swap).collect(),
            input_xml.iter().map(swap).collect(),
        )
    }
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
