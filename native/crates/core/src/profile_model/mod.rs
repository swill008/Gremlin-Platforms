// SPDX-License-Identifier: GPL-3.0-only

//! The open profile's editing model (the profile, its inputs and bindings, the library, the
//! modes and the settings), UI-free, over the
//! [`profile_xml`](crate::profile_xml) document.
//!
//! Actions stay data ([`Element`] trees): the wiring builds runnable actions from
//! [`ProfileModel::document`]. The model adds what the objects add over the file:
//! inputs held per device in the order the profile keeps them, typed settings,
//! the edit count and profile id (recovery copies, the title's "*"), the saved snapshot,
//! and the edit operations (bindings, behaviour, library actions, modes, swaps, snapshots).
//! The saved text has the old program's form: only the actions an input uses are written.

mod arrival;
mod box_drafts;
mod box_mode;
mod central_boxes;
mod devices;
mod flow_edit;
mod flow_insert;
// Gate leaders (gates pass 35 a): cutting, mending, drawing and styling the leaders into the gates.
pub mod gate_leader_edit;
// GRID hook (D-16-NO-BANDS): the Flow Editor's ruler guides, the grid new items land on.
mod guides;
mod inputs;
// Leaders (to-do 272): drawing, attaching, detaching, looks and spines.
pub mod leader_edit;
mod library;
mod load;
mod load_error;
mod load_repair;
pub(crate) use load_repair::fresh_ids_report;
pub mod refusal;
mod saved;
// Sizes (gates pass 31 a): resize, Reset Size and Reset All Sizes (CORE-LAYOUT's files).
mod size_edit;
mod snapshots;
mod undo_list;
mod undo_record;
mod views; // the View pass (16 S55, D-16-VIEWS): the editor's views, kept outside the document

pub mod actions;
pub mod frames; // FRAMES (pf9/frames, D-16-FRAMES): the labelled frames' edits
pub mod library_ops;
pub mod modes;
pub mod scripts;
pub mod settings;
pub mod validity;

#[cfg(test)]
mod tests;
#[cfg(test)]
mod tests_box_mode;
#[cfg(test)]
mod tests_damaged;
#[cfg(test)]
mod tests_flow_edit;
#[cfg(test)]
mod tests_flow_insert;
#[cfg(test)]
mod tests_frames; // FRAMES (pf9/frames)
#[cfg(test)]
mod tests_gate_leader_edit;
#[cfg(test)]
mod tests_guides;
#[cfg(test)]
mod tests_items;
#[cfg(test)]
mod tests_leader_edit;
#[cfg(test)]
mod tests_load;
#[cfg(test)]
mod tests_ops;
#[cfg(test)]
mod tests_undo;
#[cfg(test)]
mod tests_views; // the View pass (D-16-VIEWS)

use std::borrow::Cow;
use std::collections::hash_map::RandomState;
use std::collections::{HashMap, HashSet};
use std::hash::{BuildHasher, Hasher};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, OnceLock};

use crate::error::{GremlinError, Result};
use crate::event::InputType;
use crate::profile_xml::{self, input_element, parse_element, Element, Input, Node, Profile};

pub use crate::profile_xml::{LoadWarning, WarningKind};
pub use flow_edit::{box_name, box_name_or, PastedBox};
pub use library_ops::{DraftId, ItemRef, VjoyInput, DRAFT_OUTDATED};
pub use load_error::ProfileLoadError;
pub use modes::{DeletedMode, ModeChange, ModeEdit, RenamedMode};
pub use refusal::Refusal;
pub use scripts::ScriptInfo;
pub use settings::{Settings, LAST_ACTIVE};
pub use undo_list::{
    DeleteJudge, OutsideSteps, PagePart, PageRestore, StepKind, StepPlace, UndoOutcome,
    BINDING_UNDO_STEPS, CANT_PUT_BACK,
};
pub use undo_record::ModelChange;
pub use validity::{
    ActionDefaults, ActionRules, CreateCtx, CreateEnv, NoWriteEnv, Template, WriteCtx, WriteEnv,
    WriteHook, Written,
};

/// Which input: device, type, number, mode (the key is `(device_id, input_type, input_id,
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

    /// The input's descriptor text (keys show as their number).
    pub fn descriptor(&self) -> String {
        format!(
            "{}: {} {}",
            self.device_id,
            self.input_type.name(),
            self.input_id
        )
    }
}

/// An input and its actions as XML (`{"input", "actions"}`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InputSnapshot {
    pub input: String,
    pub actions: Vec<String>,
}

/// What [`ProfileModel::add_inputs`] added: the inputs, and each incoming id the profile already
/// had with the fresh id it was given (the id as written, made canonical; in file order), so a
/// file that names those boxes can follow them (a Device Pack's Feedback rows, 09 S158).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct AddedInputs {
    pub keys: Vec<InputKey>,
    pub moved: Vec<(String, String)>,
    /// What the duplicate-id repair of every way in did inside the blocks, in the lead's line
    /// ([`crate::flow::fresh_ids_line`]), for the caller's notice (it is also logged once);
    /// None when it did nothing (post-C batch 1, F1-F3).
    pub fresh_line: Option<String>,
}

/// What a swap changed.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct SwapResult {
    pub action_swaps: usize,
    pub input_swaps: usize,
    pub user_script_swaps: usize,
}

/// The load warnings of a model, in the order they were said (H9). A warning goes in only as a
/// [`LoadWarning`], so each one is made with its [`WarningKind`]; its text is what the window
/// shows ([`ProfileModel::load_warnings`]).
#[derive(Debug, Clone, Default)]
pub(crate) struct LoadWarnings {
    texts: Vec<String>,
    kinds: Vec<WarningKind>,
}

impl LoadWarnings {
    pub(crate) fn push(&mut self, warning: LoadWarning) {
        self.texts.push(warning.text().to_owned());
        self.kinds.push(warning.kind());
    }

    pub(crate) fn extend(&mut self, warnings: impl IntoIterator<Item = LoadWarning>) {
        for warning in warnings {
            self.push(warning);
        }
    }

    pub(crate) fn texts(&self) -> &[String] {
        &self.texts
    }

    pub(crate) fn all(&self) -> Vec<LoadWarning> {
        self.kinds
            .iter()
            .zip(&self.texts)
            .map(|(kind, text)| LoadWarning::new(*kind, text.clone()))
            .collect()
    }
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
    /// OSC's input rows, for OSC inputs; None:
    /// OSC inputs are kept as read.
    pub osc: Option<OscLookup>,
    /// The scripts folder: relative script paths are under it,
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
/// (`(None, None)` when nothing matches).
pub type OscResolved = (Option<(InputType, i64)>, Option<String>);

/// Finds an OSC input in OSC's rows. A uid wins: one OSC's file doesn't have is missing (None),
/// never re-targeted by number; with no uid the type and number find the row.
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

/// Edits to what a profile's Save also writes, or to other profiles, that are counted in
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

/// An edit made outside the open profile (the Logical Device page, `binding_edit`, user scripts
/// finishing their start). OSC's device model only names an edit for the page and counts none, and OSC's
/// rows only set their own dirty flag. The edit count is one global one, so these also move the open
/// profile's count (the title's
/// "*" works the answer out again and a recovery copy is written). Each model counts its own
/// edits, plus these.
pub fn note_outside_edit() {
    OutsideEdits::program().note();
}

/// Why a profile's text didn't load. XML that is not well formed gives the parser's own
/// reason; the program's own refusals give their message.
fn load_failure(text: &str, error: &GremlinError) -> ProfileLoadError {
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    if let Some(reason) = crate::device_pack::xml_error::parse_error_text(text) {
        return ProfileLoadError::NotXml(reason);
    }
    match error {
        GremlinError::Profile(m) => ProfileLoadError::Profile(m.to_string()),
        // ONE-TIME (OT-8): the old layout is a profile the program can't use until it is updated
        // (04 S25); `ProfileLoadError::is_old_layout` tells the caller to offer Update Files.
        GremlinError::OldLayout(m) => ProfileLoadError::Profile(m.clone()),
        GremlinError::Gremlin(m) => ProfileLoadError::Refused(m.to_string()),
        other => ProfileLoadError::Other(other.to_string()),
    }
}

/// A number setting's text read as a number (`float(element.text)`).
fn number_of(text: Option<String>) -> std::result::Result<f64, ProfileLoadError> {
    match text.filter(|t| !t.is_empty()) {
        None => Err(ProfileLoadError::MissingNumber(
            "a number was expected, but the entry is empty".to_owned(),
        )),
        Some(t) => crate::pyfloat::python_float(&t)
            .ok_or_else(|| ProfileLoadError::BadNumber(format!("'{t}' is not a number"))),
    }
}

/// A whole-number setting's text, or the version, read as a whole number (`int(text)`).
fn whole_number_of(text: Option<String>) -> std::result::Result<i64, ProfileLoadError> {
    match text.filter(|t| !t.is_empty()) {
        None => Err(ProfileLoadError::MissingNumber(
            "a whole number was expected, but the entry is empty".to_owned(),
        )),
        Some(t) => crate::pyfloat::python_int(&t)
            .ok_or_else(|| ProfileLoadError::BadNumber(format!("'{t}' isn't a whole number"))),
    }
}

fn profile_failure(text: String) -> ProfileLoadError {
    ProfileLoadError::Profile(text)
}

/// `read_subelement_custom(node, tag, parse)`: the element is required.
fn required<'a>(
    node: &'a Element,
    tag: &str,
) -> std::result::Result<&'a Element, ProfileLoadError> {
    node.child(tag).ok_or_else(|| {
        profile_failure(format!(
            "Element {} has no subelement with name {tag}",
            node.tag
        ))
    })
}

/// The checks over the `./library/action` entries (the boxes), in file order: an entry without an
/// id or a type, then an id read twice (as UUIDs). The `ProfileError` text it raises.
fn library_check(entries: &[&Element]) -> std::result::Result<(), String> {
    let mut parsed: HashSet<String> = HashSet::new();
    for entry in entries {
        let (Some(id), Some(_)) = (entry.attribute("id"), entry.attribute("type")) else {
            return Err("Incomplete library action specification".to_owned());
        };
        let id = normalize_uuid(id);
        if !parsed.insert(id.clone()) {
            return Err(format!("Duplicate library action entry with id '{id}'"));
        }
    }
    Ok(())
}

/// The load checks, in order, before the model reads the file: the version
/// as `int()`, then `Settings.from_xml` (each required element, each value as `float()` /
/// `int()`), then the library's entries (an incomplete entry, an id read twice, as UUIDs).
/// What it fails with is a [`ProfileLoadError`].
fn python_checks(root: &Element) -> std::result::Result<(), ProfileLoadError> {
    let version = whole_number_of(Some(root.attribute("version").unwrap_or("0").to_owned()))?;
    // ONE-TIME (OT-8): an old-layout file is the reader's to name, whatever else is wrong in it.
    if !u32::try_from(version).is_ok_and(|v| profile_xml::READABLE_VERSIONS.contains(&v))
        || profile_xml::is_old_layout(root)
    {
        return Ok(()); // the reader says which versions it reads
    }
    let settings = root
        .elements()
        .find(|e| e.tag == "settings")
        .ok_or_else(|| profile_failure("Missing settings node in profile.".to_owned()))?;
    required(settings, "startup-mode")?;
    number_of(required(settings, "macro-default-delay")?.text())?;
    for node in settings.elements().filter(|e| e.tag == "vjoy-input-id") {
        whole_number_of(node.text())?;
    }
    for node in settings
        .elements()
        .filter(|e| e.tag == "vjoy-initial-value")
    {
        whole_number_of(required(node, "vjoy-id")?.text())?;
        whole_number_of(required(node, "axis-id")?.text())?;
        number_of(required(node, "value")?.text())?;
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
    /// [`load`](Self::load) failing as the old program's loader does: the checks in
    /// its order first, a [`ProfileLoadError`] on failure.
    pub fn load_python(
        text: &str,
        fpath: Option<PathBuf>,
        ctx: &LoadContext,
    ) -> std::result::Result<Self, ProfileLoadError> {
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
/// difference).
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

/// The open profile.
pub struct ProfileModel {
    doc: Profile,
    /// The one binding Undo list both windows and the pages share (16 S88-S93).
    binding_undo: undo_list::BindingUndo,
    /// The modes `make_modes_for_insert` made in the step being captured (16 S196, S198): the
    /// outermost capture takes them into its change (the lead's D-3).
    insert_made_modes: Vec<crate::profile_xml::Mode>,
    /// An insert's outside part (place FlowEditor) made in the step being captured (16 S198; the lead's Q4 b): the
    /// outermost capture takes it into its change.
    insert_outside: Option<PagePart>,
    /// A box's or control's settings dialog has edits open: Undo and Redo wait (16 S84).
    settings_open: bool,
    /// Inputs per device in the order the profile keeps them; `doc.inputs` is these, flattened.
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
    load_warnings: LoadWarnings,
    /// The file's read replaced characters it couldn't read ([`crate::file_text`]): a closed
    /// profile read that way is never written back.
    characters_replaced: bool,
    unknown_types: Vec<String>,
    bound_types: HashMap<String, InputType>,
    /// The input type a box was made with (`Library.create`) or a copy took from its
    /// original (`duplicate_box`); a binding read from a file sets `bound_types` over it.
    made_types: HashMap<String, InputType>,
    new_id: IdSource,
    other_unsaved: Option<DirtyCheck>,
    /// A Run is going: the profile is not edited (04 S49, D-04-NO-PROFILE-EDITS-RUNNING).
    edit_lock: Option<DirtyCheck>,
    rules: Option<Arc<ActionRules>>,
    osc: Option<OscLookup>,
    osc_missing: Vec<InputKey>,
    scripts_dir: Option<String>,
    /// The settings dialogs' drafts of single boxes (16 S53, S87).
    box_drafts: box_drafts::BoxDrafts,
    change_guards: Vec<ChangeGuard>,
    /// Which "object" each library action is: the library holds objects, and an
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
    /// The places the Binding Flow Editor's chart first laid out boxes and starts with no saved
    /// place at (16 S99: laid out once, then they stay), by id: every layout keeps them, the
    /// saved text holds them for the items still without a place of their own, and they never
    /// mark the profile changed by themselves. Kept outside the document, so no Undo step and
    /// no comparison sees them.
    first_places: HashMap<String, crate::flow::Place>,
    /// The Binding Flow Editor's views (16 S55, D-16-VIEWS, 94 a): read from the file's
    /// `<views>` and written to it at a Save ([`ProfileModel::file_text`]), but kept outside the
    /// document, so the compared text, History, a recovery copy, the Run's copy and a Device Pack
    /// never hold them, and a change to them alone never marks the profile changed.
    views: crate::flow::Views,
    /// GRID hook (D-16-NO-BANDS, 16 S340): the grid new items land on (the Flow Editor's
    /// program-wide Snap to Grid and Size, told by the editor); None: off. Not saved.
    new_item_grid: Option<i32>,
    /// The height the Binding Flow Editor's chart last drew each box and control box at (16
    /// S324: value lines), by id, told by the chart as it is made: items that come from another
    /// profile land below the boxes as tall as they are drawn (`place_arrivals`). Not saved.
    drawn_heights: HashMap<String, i32>,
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

/// A new random id in UUID 4 form.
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

/// A UUID in the standard text form (lower case, hyphens); other text as is.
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

/// True when the device id is OSC's.
fn is_osc_device(device_id: &str) -> bool {
    normalize_uuid(device_id) == crate::modules::UUID_OSC
}

fn profile_error(text: impl Into<String>) -> GremlinError {
    GremlinError::profile(text)
}

pub fn needs_virtual_button(input_type: InputType, behavior: InputType) -> bool {
    behavior == InputType::JoystickButton
        && matches!(input_type, InputType::JoystickAxis | InputType::JoystickHat)
}

/// A new virtual button as the old program wrote it.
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

/// The reading of an input: values normalised to the form the file keeps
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

/// Takes out of the profile every connection (a start's or a box's) whose box the library doesn't
/// have (05 S67, 04 S26): it is left out in memory, the file changes only at Save. The message
/// counts the connections left out and names the inputs whose bindings held them ("Button 3
/// (Default)"), a box no input reaches by its label; with how many were left out; None when
/// nothing was missing.
fn leave_out_missing_connections(doc: &mut Profile) -> Option<(usize, String)> {
    let known: HashSet<String> = doc
        .library
        .iter()
        .filter_map(|a| a.attribute("id").map(str::to_owned))
        .collect();
    let mut total = 0;
    let mut names: Vec<String> = Vec::new();
    for input in &mut doc.inputs {
        let mut gone = 0;
        for binding in &mut input.bindings {
            let before = binding.connections.len();
            binding.connections.retain(|c| known.contains(&c.to));
            gone += before - binding.connections.len();
            for (at, connection) in binding.connections.iter_mut().enumerate() {
                connection.order = u32::try_from(at + 1).unwrap_or(u32::MAX);
            }
        }
        if gone > 0 {
            total += gone;
            let name = missing_input_name(input);
            if !names.contains(&name) {
                names.push(name);
            }
        }
    }
    let mut holders: Vec<String> = Vec::new();
    for action in &mut doc.library {
        let missing: Vec<String> = crate::flow::xml::connections_of(action)
            .into_iter()
            .filter(|c| !known.contains(&c.to))
            .map(|c| c.id)
            .collect();
        for id in &missing {
            crate::flow::xml::remove_connection(action, id);
        }
        if !missing.is_empty() {
            total += missing.len();
            holders.push(action.attribute("id").unwrap_or_default().to_owned());
        }
    }
    if total == 0 {
        return None;
    }
    // The boxes are named by the controls whose bindings reach them (the box's own label when
    // none does).
    load_repair::name_boxes(doc, &holders, &mut names);
    let (count, verb) = if total == 1 {
        (
            "1 connection to a box this profile doesn't have".to_owned(),
            "was",
        )
    } else {
        (
            format!("{total} connections to boxes this profile doesn't have"),
            "were",
        )
    };
    Some((
        total,
        format!("{count} {verb} left out: {}.", names.join(", ")),
    ))
}

/// "Button 3 (Default)": an input as the message names it.
fn missing_input_name(input: &Input) -> String {
    missing_control_name(
        &input.device_id,
        &input.input_type,
        &input.input_id,
        &input.mode,
    )
}

fn missing_control_name(device_id: &str, input_type: &str, input_id: &str, mode: &str) -> String {
    let control = crate::references::control_word(device_id, input_type, input_id);
    format!("{control} ({mode})")
}

/// Reads one `<input>` element (its binding starts, `profile_xml`'s reader); `has_box` says
/// whether a connection's box is among the ones the caller has: a kept copy that names a box it
/// doesn't hold can't be read (the load leaves such a connection out instead,
/// [`leave_out_missing_connections`]).
fn parse_input(node: &Element, has_box: impl Fn(&str) -> bool) -> Result<Input> {
    // The four required entries, in the old program's order and words.
    for tag in ["device-id", "input-type", "input-id", "mode"] {
        if node.child(tag).and_then(Element::text).is_none() {
            return Err(profile_error(format!(
                "Element input has no subelement with name {tag}"
            )));
        }
    }
    let mut input = profile_xml::read_input(node)?;
    let kind = InputType::from_name(&input.input_type)?;
    for binding in &input.bindings {
        InputType::from_name(&binding.behavior)?;
        if let Some(connection) = binding.connections.iter().find(|c| !has_box(&c.to)) {
            return Err(profile_error(format!(
                "{}: {} {} links to an invalid library item {}",
                input.device_id,
                kind.name(),
                input.input_id,
                connection.to
            )));
        }
    }
    normalize_input(&mut input);
    Ok(input)
}

/// The snapshot's actions and input read back on their own (the duplicate-id repair's report
/// is not wanted: a check).
fn check_snapshot(snapshot: &InputSnapshot) -> Result<(Vec<Element>, Input)> {
    check_snapshot_mended(snapshot, &|_| HashSet::new()).map(|(library, input, _)| (library, input))
}

/// C5 (post-C batch 2, the lead): "Restore puts the copy back on ITS row. If the kept copy names
/// another control, Restore refuses, saying which control. It never empties a row." The copy's
/// input must be the key's control, as [`InputKey::matches`] finds a row; the key names the
/// device and the mode ([`ProfileModel::put_input`]).
fn check_same_control(key: &InputKey, input: &Input) -> Result<()> {
    let mut on_the_row = input.clone();
    on_the_row.device_id.clone_from(&key.device_id);
    on_the_row.mode.clone_from(&key.mode);
    if key.matches(&on_the_row) {
        return Ok(());
    }
    let copy = crate::references::control_word(&key.device_id, &input.input_type, &input.input_id);
    let row = crate::references::control_word(
        &key.device_id,
        key.input_type.name(),
        &key.input_id.to_string(),
    );
    Err(profile_error(format!(
        "The kept copy is of {copy}, not {row}."
    )))
}

/// [`check_snapshot`], with the duplicate-id repair of every way in
/// ([`crate::flow::fresh_duplicate_ids`], post-C batch 1 F1-F3; the same copy gives the same
/// ids), and what it did. `taken` gives, for the copy's boxes, the ids of the profile the copy
/// doesn't put back ([`crate::flow::fresh_ids_against`]; V3b, rv4-S3): a start or connection id
/// of the copy that one of them has gets a fresh id too, so another input's id is never reused.
fn check_snapshot_mended(
    snapshot: &InputSnapshot,
    taken: &dyn Fn(&[Element]) -> HashSet<String>,
) -> Result<(Vec<Element>, Input, crate::flow::FreshIds)> {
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
    let mut library: Vec<Element> = blocks.into_iter().filter(|b| b.tag == "action").collect();
    library.iter_mut().for_each(profile_xml::canonical_ids);
    let entries: Vec<&Element> = library.iter().collect();
    library_check(&entries).map_err(profile_error)?;
    let node = parse_element(&snapshot.input).map_err(|e| unreadable(&snapshot.input, &e))?;
    // ONE-TIME (OT-8): a kept copy made before the Binding Flow Editor (04 S25) is told by its
    // shape, not read as a copy with no bindings.
    if profile_xml::is_old_layout(&node) || library.iter().any(profile_xml::is_old_layout) {
        return Err(GremlinError::old_layout());
    }
    let mut node = node;
    profile_xml::canonical_ids(&mut node);
    let mut fresh = crate::flow::fresh_duplicate_ids(std::slice::from_mut(&mut node), &mut library);
    let held = taken(&library);
    let against =
        crate::flow::fresh_ids_against(std::slice::from_mut(&mut node), &mut library, &held);
    fresh.count += against.count;
    fresh.starts.extend(against.starts);
    fresh.boxes.extend(against.boxes);
    let input = parse_input(&node, |id| {
        library.iter().any(|a| a.attribute("id") == Some(id))
    })
    .map_err(wrap)?;
    Ok((library, input, fresh))
}
