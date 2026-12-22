// SPDX-License-Identifier: GPL-3.0-only

//! The four layout pages' questions to the open profile, Rust implementation (J2 wave 3,
//! PG-P; 05 S142): [`RustLayoutProfile`] is [`ProfileAccess`] and [`LayoutHost`] for the
//! Device Bindings (hardware), Keyboard, Logical Device and OSC pages, over the open profile
//! ([`ProfileModel`], through [`LayoutWorld`]'s `OpenProfile`). Each method answers one
//! question of the pages and is named as the Rust side calls it.
//!
//! What the pages need from the model is the model's own rules: an input by (device, type,
//! number, mode), its bindings' rows and leaves (`core::binding_summary`), the pane's draft
//! (`ProfileModel::open_draft`, `commit`, `discard`), the kept copy for Undo
//! (`input_snapshot_keeping_empty`, `put_input`) and the one removal rule (`release`). This
//! file only maps the page's key and answers onto them, and adds `input_scan` (the one walk
//! of an input's uses, the old control_layout code).
//!
//! A keyboard key's id is the page's `key_id` (scan code, extended flag in bit 16); the
//! profile holds `extended << 8 | scan code`, so the id is converted at this edge. Scan codes
//! are 8 bits in the profile file, so a key with a scan code over 255 reads back as its low
//! byte (the page keeps the wider number in memory until the next save).
//!
//! The pane's `InputItemModel` stays behind [`PaneModels`]; QML-PROFILE (fu21-qmlprof) ports
//! that model and implements the port (its `make` gets the page model's `QObject*` address and
//! the draft's id, and reads the draft's input from the open profile).

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};

use gremlin_core::binding_summary::{collect_leaves, item_leaves, item_note, sequences_for_item};
use gremlin_core::error::GremlinError;
use gremlin_core::event::{InputType, UUID_LOGICAL_DEVICE};
use gremlin_core::layout_world::LayoutWorld;
use gremlin_core::modules::guid_key;
use gremlin_core::profile_model::{
    is_draft_outdated, CommitAt, DraftId, InputKey as CoreKey, InputSnapshot, ProfileModel,
};
use gremlin_core::profile_xml::Input;
use gremlin_core::py_repr::str_repr;
use gremlin_core::references::Target;
use gremlin_core::sync::lock;
use gremlin_core::usages::{item_usages_for, Ref, UsageFacts};
use serde_json::{json, Value};

use crate::binding_pages::control_layout::{
    DraftInfo, InputKey, InputScan, Leaf, PageError, ProfileAccess, Res,
};
use crate::binding_pages::qt_base::LayoutHost;

#[cfg(test)]
pub(crate) mod test_world;
#[cfg(test)]
mod tests;

/// The pane's `InputItemModel` (`InputItemModel(draft.item, 0, model)`), made and
/// dropped by the program; the profile owner of the pane model is QML-PROFILE's port.
pub trait PaneModels: Send + Sync {
    /// A pane model over the open draft; `page_model` is the page model's `QObject*` address.
    /// Its `QObject*` address (0: none made).
    fn make(&self, page_model: usize, draft: DraftId) -> usize;
    /// `deleteLater()` on a pane model `make` made.
    fn drop_model(&self, pane: usize);
}

/// No pane models (a test, a headless page): every `make` gives 0.
pub struct NoPaneModels;

impl PaneModels for NoPaneModels {
    fn make(&self, _page_model: usize, _draft: DraftId) -> usize {
        0
    }
    fn drop_model(&self, _pane: usize) {}
}

/// The open pane's draft: which profile held it, and its id there.
#[derive(Clone, Copy)]
struct OpenDraft {
    profile: u64,
    id: DraftId,
}

/// The pages' profile questions for the device `guid`. A clone shares the page's device and
/// pane draft: a model hands one clone to its backend and keeps another as its `LayoutHost`.
#[derive(Clone)]
pub struct RustLayoutProfile {
    world: Arc<dyn LayoutWorld>,
    panes: Arc<dyn PaneModels>,
    /// The page's device; the Device Bindings page follows its device (`set_guid`).
    guid: Arc<Mutex<String>>,
    /// The pane's open draft (one at a time).
    draft: Arc<Mutex<Option<OpenDraft>>>,
}

// ---- keys ---------------------------------------------------------------------------------

/// The profile's id of a page key: a keyboard key's `key_id` (extended in bit 16) becomes
/// `extended << 8 | scan code`.
fn core_id(kind: InputType, id: i64) -> i64 {
    if kind == InputType::Keyboard {
        (id & 0xFF) | (((id >> 16) & 1) << 8)
    } else {
        id
    }
}

fn page_id(kind: InputType, id: i64) -> i64 {
    if kind == InputType::Keyboard {
        (id & 0xFF) | (i64::from(id >> 8 == 1) << 16)
    } else {
        id
    }
}

fn to_core(key: &InputKey) -> CoreKey {
    CoreKey::new(&key.device, key.kind, core_id(key.kind, key.id), &key.mode)
}

fn to_page(key: &CoreKey) -> InputKey {
    InputKey {
        device: key.device_id.clone(),
        kind: key.input_type,
        id: page_id(key.input_type, key.input_id),
        mode: key.mode.clone(),
    }
}

/// The old program's `repr` of the key tuple `_no_input` names, or `None`.
fn key_repr(key: Option<&InputKey>) -> String {
    match key {
        None => "None".to_owned(),
        Some(k) => format!(
            "({}, {}, {}, {})",
            str_repr(&k.device),
            str_repr(k.kind.name()),
            k.id,
            str_repr(&k.mode)
        ),
    }
}

/// A refused step made here: the error constructor logs it to the system log (no traceback:
/// the accepted difference of 2026-12-12), and the error's text is `repr(value)`.
fn gremlin_error(make: fn(String) -> PageError, text: &str) -> PageError {
    log::error!(target: "system", "{text}");
    make(str_repr(text))
}

fn no_input(key: Option<&InputKey>) -> PageError {
    gremlin_error(
        PageError::Refused,
        &format!("No input {} in the open profile", key_repr(key)),
    )
}

/// What a program error of the core owners stands for: an out-of-date action editor copy,
/// bad profile data, a failed step of the program's own code (keyboard, mouse, vJoy, plug-in
/// errors: logged, never shown) or a refused step (every other error).
fn raise(error: &GremlinError) -> PageError {
    let make = if is_draft_outdated(error) {
        PageError::Outdated
    } else if matches!(error, GremlinError::Profile(_)) {
        PageError::ProfileData
    } else if matches!(
        error,
        GremlinError::Keyboard(_)
            | GremlinError::Mouse(_)
            | GremlinError::MissingImplementation(_)
            | GremlinError::VJoy(_)
            | GremlinError::VJoyBusy(_)
            | GremlinError::VJoyConcurrency(_)
            | GremlinError::Plugin(_)
    ) {
        PageError::Failed
    } else {
        PageError::Refused
    };
    gremlin_error(make, &error.to_string())
}

fn snapshot_json(snapshot: &InputSnapshot) -> Value {
    json!({"input": snapshot.input, "actions": snapshot.actions})
}

/// The kept copy as the page held it (the JSON text parsed back to a value).
fn snapshot_of(side: &Value) -> Res<InputSnapshot> {
    let text = |v: &Value| v.as_str().map(str::to_owned);
    let input = side
        .get("input")
        .and_then(text)
        .ok_or_else(|| PageError::NotFound("'input'".into()))?;
    let actions = side
        .get("actions")
        .and_then(Value::as_array)
        .ok_or_else(|| PageError::NotFound("'actions'".into()))?
        .iter()
        .filter_map(text)
        .collect();
    Ok(InputSnapshot { input, actions })
}

/// `_output_device(ref)`: the output device a use sends to, as Group details names it.
fn output_device(found: &Ref) -> String {
    if found.usage.role != "sends-output" {
        return String::new();
    }
    match &found.target {
        Target::Vjoy(id, _, _) => format!("vJoy {id}"),
        Target::Xbox(pad, _) => {
            if *pad == 1 {
                "Xbox 360 Controller".to_owned()
            } else {
                format!("Xbox 360 {pad}")
            }
        }
        Target::OscOut(..) => "OSC".to_owned(),
        Target::Input(device, _, _) if *device == guid_key(UUID_LOGICAL_DEVICE) => {
            "Logical Device".to_owned()
        }
        _ => String::new(),
    }
}

/// `input_scan(real)`: one walk over an input's uses, each question asked of the program once
/// for it (`item_usages_for`).
fn input_scan(facts: &dyn UsageFacts, model: &ProfileModel, item: &Input) -> InputScan {
    let found = item_usages_for(model.document(), facts, &[item]);
    scan_of(found.into_iter().flatten())
}

/// What an input's uses say of it (`input_scan`).
fn scan_of(uses: impl Iterator<Item = Ref>) -> InputScan {
    let mut scan = InputScan::default();
    let mut texts: BTreeMap<usize, Vec<String>> = BTreeMap::new();
    for found in uses {
        if matches!(&found.target, Target::Action(tag) if tag == "condition") {
            scan.condition = true;
        }
        let device = output_device(&found);
        if !device.is_empty() && !scan.devices.contains(&device) {
            scan.devices.push(device);
        }
        let usage = &found.usage;
        if usage.role == "sends-output" && !usage.why.is_empty() {
            scan.not_found += 1;
            let lines = texts.entry(usage.binding_index).or_default();
            if !lines.contains(&usage.why) {
                lines.push(usage.why.clone());
            }
        }
    }
    scan.cant = texts
        .into_iter()
        .map(|(index, lines)| (index, lines.join("\n")))
        .collect();
    scan
}

impl RustLayoutProfile {
    pub fn new(world: Arc<dyn LayoutWorld>, panes: Arc<dyn PaneModels>, guid: &str) -> Self {
        Self {
            world,
            panes,
            guid: Arc::new(Mutex::new(guid.to_owned())),
            draft: Arc::new(Mutex::new(None)),
        }
    }

    fn guid(&self) -> String {
        lock(&self.guid).clone()
    }

    /// The page shows another device (its uuid text).
    pub fn set_guid(&self, guid: &str) {
        guid.clone_into(&mut lock(&self.guid));
    }

    /// `f` over the open profile; None when none is open.
    fn run<T>(&self, f: impl FnOnce(&mut ProfileModel) -> T) -> Option<T> {
        let mut f = Some(f);
        let mut out = None;
        self.world.with(&mut |model| {
            if let (Some(model), Some(f)) = (model, f.take()) {
                out = Some(f(model));
            }
        });
        out
    }

    /// `f` over the open profile and the input `real` names; None without either.
    fn on_item<T>(
        &self,
        real: Option<&InputKey>,
        f: impl FnOnce(&mut ProfileModel, &CoreKey) -> T,
    ) -> Option<T> {
        let key = to_core(real?);
        self.run(|model| model.input(&key).is_some().then(|| f(model, &key)))?
    }

    fn info(model: &ProfileModel, id: DraftId) -> Option<DraftInfo> {
        let draft = model.draft(id)?;
        Some(DraftInfo {
            whole: draft.whole(),
            sequences: draft.item().bindings.len(),
            fingerprint: model.draft_fingerprint(id)?,
            mode: draft.item().mode.clone(),
        })
    }

    /// Opens a draft and remembers it as the pane's.
    fn open(
        &self,
        real: Option<&InputKey>,
        index: Option<i64>,
        key: &InputKey,
        blank: bool,
    ) -> Res<DraftInfo> {
        let key_page = key.clone();
        let key = to_core(key);
        let real = real.map(to_core);
        let opened = self.run(|model| {
            let real = real.filter(|k| model.input(k).is_some());
            let id = model
                .open_draft(real.as_ref(), index, Some(&key), blank)
                .map_err(|e| raise(&e))?;
            let info = Self::info(model, id).ok_or_else(|| no_input(None))?;
            Ok((model.id(), id, info))
        });
        match opened {
            None => Err(no_input(Some(&key_page))),
            Some(Err(raised)) => Err(raised),
            Some(Ok((profile, id, info))) => {
                *lock(&self.draft) = Some(OpenDraft { profile, id });
                Ok(info)
            }
        }
    }
}

/// The notes the pages show beside the profile questions: the pages' own backends
/// (`item_note` of Keyboard and Device Bindings, `sequence_leaves` of Device Bindings) answer
/// them over this, so the four pages read one implementation.
impl RustLayoutProfile {
    /// `binding_summary.item_note(item, indices)` ("" for an input that is not there).
    pub fn item_note(&self, real: Option<&InputKey>, indices: Option<&[usize]>) -> String {
        self.on_item(real, |model, key| {
            model
                .input(key)
                .map(|item| item_note(model.document(), item, indices))
        })
        .flatten()
        .unwrap_or_default()
    }

    /// The leaves of the binding `index` of an input (`collect_leaves(root)`); the old program
    /// call raised for an input or binding that is not there, which reads as no leaves here
    /// (logged).
    pub fn sequence_leaves(&self, real: &InputKey, index: usize) -> Vec<Leaf> {
        let Some(facts) = self.world.facts() else {
            return Vec::new();
        };
        let found = self.on_item(Some(real), |model, key| {
            let item = model.input(key)?;
            let root = model
                .document()
                .action(&item.bindings.get(index)?.root_action);
            Some(root.map_or_else(Vec::new, |r| {
                collect_leaves(facts.as_ref(), model.document(), r)
            }))
        });
        found.flatten().unwrap_or_else(|| {
            log::error!(
                "Binding page: sequence_leaves raised: out of range: no binding at that place"
            );
            Vec::new()
        })
    }
}

impl ProfileAccess for RustLayoutProfile {
    fn has_profile(&self) -> bool {
        self.run(|_| ()).is_some()
    }

    fn editing_locked(&self) -> bool {
        self.world.editing_locked()
    }

    fn mode_names(&self) -> Vec<String> {
        self.run(|model| model.mode_names()).unwrap_or_default()
    }

    fn device_bound_modes(&self) -> Vec<String> {
        let device = gremlin_core::profile_model::normalize_uuid(&self.guid());
        self.run(|model| {
            let mut modes: Vec<String> = Vec::new();
            for input in model
                .inputs()
                .filter(|i| i.device_id == device && !i.bindings.is_empty())
            {
                if !modes.contains(&input.mode) {
                    modes.push(input.mode.clone());
                }
            }
            modes
        })
        .unwrap_or_default()
    }

    fn find_input(&self, guid: &str, kind: InputType, id: i64, mode: &str) -> Option<InputKey> {
        let key = CoreKey::new(guid, kind, core_id(kind, id), mode);
        self.run(|model| model.input(&key).map(|_| to_page(&key)))?
    }

    fn create_input(
        &mut self,
        guid: &str,
        kind: InputType,
        id: i64,
        mode: &str,
    ) -> Option<InputKey> {
        let key = CoreKey::new(guid, kind, core_id(kind, id), mode);
        self.run(|model| {
            model.get_or_create_input(&key);
            to_page(&key)
        })
    }

    fn sequences(&self, real: Option<&InputKey>) -> Vec<(usize, String, String)> {
        let Some(facts) = self.world.facts() else {
            return Vec::new();
        };
        let names =
            |device: &str, kind: InputType, id: i64| self.world.input_name(device, kind, id);
        let item = |model: &mut ProfileModel, key: &CoreKey| {
            model
                .input(key)
                .map(|item| sequences_for_item(facts.as_ref(), model.document(), item, &names))
        };
        self.on_item(real, item).flatten().unwrap_or_default()
    }

    fn leaves(&self, real: Option<&InputKey>) -> Vec<Leaf> {
        let Some(facts) = self.world.facts() else {
            return Vec::new();
        };
        self.on_item(real, |model, key| {
            model
                .input(key)
                .map(|item| item_leaves(facts.as_ref(), model.document(), item))
        })
        .flatten()
        .unwrap_or_default()
    }

    fn scan(&self, real: Option<&InputKey>) -> InputScan {
        let Some(facts) = self.world.facts() else {
            return InputScan::default();
        };
        self.on_item(real, |model, key| {
            model
                .input(key)
                .map(|item| input_scan(facts.as_ref(), model, item))
        })
        .flatten()
        .unwrap_or_default()
    }

    /// The scans of a whole build over one answer-once snapshot of the program's facts
    /// (`item_usages_for`), so a question is asked once for all the rows, not once per row.
    fn scans(&self, reals: &[Option<InputKey>]) -> Vec<InputScan> {
        let Some(facts) = self.world.facts() else {
            return vec![InputScan::default(); reals.len()];
        };
        self.run(|model| {
            let items: Vec<Option<&Input>> = reals
                .iter()
                .map(|r| r.as_ref().and_then(|k| model.input(&to_core(k))))
                .collect();
            let present: Vec<&Input> = items.iter().flatten().copied().collect();
            let mut found = item_usages_for(model.document(), facts.as_ref(), &present).into_iter();
            items
                .iter()
                .map(|item| match item {
                    Some(_) => scan_of(found.next().into_iter().flatten()),
                    None => InputScan::default(),
                })
                .collect()
        })
        .unwrap_or_else(|| vec![InputScan::default(); reals.len()])
    }

    fn sequence_count(&self, real: &InputKey) -> usize {
        self.on_item(Some(real), |model, key| {
            model.input(key).map_or(0, |i| i.bindings.len())
        })
        .unwrap_or(0)
    }

    fn snapshot(&self, real: &InputKey) -> Option<Value> {
        let key = to_core(real);
        self.run(|model| {
            model
                .input_snapshot_keeping_empty(&key)
                .map(|s| snapshot_json(&s))
        })?
    }

    fn restore_input(&mut self, key: &InputKey, side: &Option<Value>, check_only: bool) -> Res<()> {
        let key = to_core(key);
        let snapshot = match side {
            None => None,
            Some(value) => Some(snapshot_of(value)?),
        };
        match self.run(|model| model.put_input(&key, snapshot.as_ref(), check_only)) {
            Some(result) => result.map_err(|e| raise(&e)),
            None => Ok(()),
        }
    }

    fn remove_binding(&mut self, real: &InputKey, index: usize) -> Res<()> {
        let outcome = self.on_item(Some(real), |model, key| {
            let root = model
                .input(key)
                .and_then(|i| i.bindings.get(index))
                .map(|b| b.root_action.clone())
                .ok_or_else(|| PageError::OutOfRange("no binding at that place".into()))?;
            model.remove_binding(key, index).map_err(|e| raise(&e))?;
            model.release(&[root]);
            Ok(())
        });
        outcome.unwrap_or(Ok(()))
    }

    fn device_inputs(&self) -> Vec<InputKey> {
        let device = gremlin_core::profile_model::normalize_uuid(&self.guid());
        self.run(|model| {
            model
                .inputs()
                .filter(|i| i.device_id == device)
                .map(|i| to_page(&CoreKey::of(i)))
                .collect()
        })
        .unwrap_or_default()
    }

    fn drop_inputs(&mut self, keys: &[InputKey]) {
        let device = self.guid();
        let wanted: Vec<CoreKey> = keys.iter().map(to_core).collect();
        self.run(|model| {
            let there: Vec<CoreKey> = wanted
                .into_iter()
                .filter(|k| model.input(k).is_some())
                .collect();
            if !there.is_empty() {
                model.drop_inputs(&device, &there);
            }
        });
    }

    fn draft_open(
        &mut self,
        real: Option<&InputKey>,
        seq: Option<usize>,
        key: &InputKey,
        blank: bool,
    ) -> Res<DraftInfo> {
        let index = seq.and_then(|s| i64::try_from(s).ok());
        self.open(real, index, key, blank)
    }

    fn draft_reopen(&mut self, real: &InputKey, only: Option<usize>) -> Res<DraftInfo> {
        let exists = self.on_item(Some(real), |_, _| ()).is_some();
        if !exists {
            return Err(no_input(Some(real)));
        }
        let index = only.and_then(|s| i64::try_from(s).ok());
        self.open(Some(real), index, real, false)
    }

    fn draft_state(&self) -> Option<(usize, String)> {
        let open = (*lock(&self.draft))?;
        self.run(|model| {
            if model.id() != open.profile {
                return None;
            }
            let draft = model.draft(open.id)?;
            Some((
                draft.item().bindings.len(),
                model.draft_fingerprint(open.id)?,
            ))
        })?
    }

    fn draft_commit(&mut self, real: &InputKey, place: Option<i64>) -> Res<i64> {
        let open = *lock(&self.draft);
        let (Some(open), true) = (open, self.on_item(Some(real), |_, _| ()).is_some()) else {
            return Err(no_input(Some(real)));
        };
        let key = to_core(real);
        let done = self.run(|model| {
            if model.id() != open.profile {
                return Err(gremlin_error(
                    PageError::Refused,
                    "That action editor copy is closed.",
                ));
            }
            model
                .commit(open.id, &key, CommitAt::At(place))
                .map_err(|e| raise(&e))
        });
        match done {
            None => Err(no_input(Some(real))),
            // DraftOutdated leaves the draft open, as the old model's did.
            Some(Err(raised)) => Err(raised),
            Some(Ok(index)) => {
                *lock(&self.draft) = None;
                Ok(i64::try_from(index).unwrap_or(i64::MAX))
            }
        }
    }

    fn draft_discard(&mut self) {
        let Some(open) = lock(&self.draft).take() else {
            return;
        };
        self.run(|model| {
            // A draft of a profile that was replaced went with it.
            if model.id() == open.profile {
                model.discard(Some(open.id));
            }
        });
    }
}

impl LayoutHost for RustLayoutProfile {
    fn make_pane_model(&self, model: usize) -> usize {
        let Some(open) = *lock(&self.draft) else {
            return 0;
        };
        let live = self
            .run(|m| m.id() == open.profile && m.draft(open.id).is_some())
            .unwrap_or(false);
        if live {
            self.panes.make(model, open.id)
        } else {
            0
        }
    }

    fn drop_pane_model(&self, pane: usize) {
        self.panes.drop_model(pane);
    }

    fn notify(&self, title: &str, text: &str) {
        self.world.show_notification(title, text);
    }

    fn actions_changed(&self) {
        self.world.actions_changed();
    }

    fn mode_renamed(&self, old: &str, new: &str) {
        let Some(open) = *lock(&self.draft) else {
            return;
        };
        self.run(|model| {
            if model.id() == open.profile
                && model.draft(open.id).is_some_and(|d| d.item().mode == old)
            {
                model.draft_set_mode(open.id, new);
            }
        });
    }
}
