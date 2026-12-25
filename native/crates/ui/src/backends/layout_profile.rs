// SPDX-License-Identifier: GPL-3.0-only

//! The four layout pages' questions to the open profile, Rust implementation (J2 wave 3,
//! PG-P; 05 S142): [`RustLayoutProfile`] is [`ProfileAccess`] and [`LayoutHost`] for the
//! Device Bindings (hardware), Keyboard, Logical Device and OSC pages, over the open profile
//! ([`ProfileModel`], through [`LayoutWorld`]'s `OpenProfile`). Each method answers one
//! question of the pages and is named as the Rust side calls it.
//!
//! What the pages need from the model is the model's own rules: an input by (device, type,
//! number, mode), its bindings' starts and leaves (`core::binding_summary`), and the one Undo
//! list (`record_step`, `push_page_step`, `binding_undo`; 16 S88-S91). A page's edit is made
//! inside one step: [`ProfileAccess::edit_step`] runs it over [`ProfileEdits`] (`edits.rs`),
//! then announces the change once the profile's lock is let go (R6). The rows' small paths and
//! hover pictures come from `paths.rs`. This file only maps the page's key and answers onto
//! them, and adds `details_of` (one walk of the rows' inputs' uses).
//!
//! A keyboard key's id is the page's `key_id` (scan code, extended flag in bit 16); the
//! profile holds `extended << 8 | scan code`, so the id is converted at this edge. Scan codes
//! are 8 bits in the profile file, so a key with a scan code over 255 reads back as its low
//! byte (the page keeps the wider number in memory until the next save).

use std::collections::{BTreeMap, HashSet};
use std::sync::{Arc, Mutex};

use gremlin_core::binding_summary::{binding_leaves, item_leaves, item_note, SummaryView};
use gremlin_core::event::{InputType, UUID_LOGICAL_DEVICE};
use gremlin_core::layout_world::LayoutWorld;
use gremlin_core::modules::guid_key;
use gremlin_core::profile_model::{
    CreateEnv, InputKey as CoreKey, PagePart, PageRestore, ProfileModel, Refusal, StepKind,
    StepPlace, UndoOutcome,
};
use gremlin_core::profile_xml::Input;
use gremlin_core::references::Target;
use gremlin_core::sync::lock;
use gremlin_core::usages::{item_usages_for, AskOnce, Ref, UsageFacts};
use serde_json::Value;

use crate::action_editors::offered::{offered_kinds, OfferedKinds};
use crate::binding_pages::control_layout::{
    InputKey, InputScan, Leaf, PageError, ProfileAccess, ProfileEdits, Res, RowPicture, UndoState,
};
use crate::binding_pages::page_restore::RedrawNotice;
use crate::binding_pages::qt_base::LayoutHost;

mod edits;
mod paths;
#[cfg(test)]
pub(crate) mod test_world;
#[cfg(test)]
mod tests;

/// The pages' profile questions for the device `guid`. A clone shares the page's device: a
/// model hands one clone to its backend and keeps another as its `LayoutHost`.
#[derive(Clone)]
pub struct RustLayoutProfile {
    world: Arc<dyn LayoutWorld>,
    /// The page's device; the Device Bindings page follows its device (`set_guid`).
    guid: Arc<Mutex<String>>,
    /// The page's once-made restore (B1) and the notice it sends, kept by the backend, not the
    /// page: [`Self::keep_restore`].
    restore: Arc<Mutex<Option<KeptRestore>>>,
    /// The open models the restore is registered on (a new profile is a new model).
    registered: Arc<Mutex<HashSet<u64>>>,
}

/// Makes the place's [`PageRestore`]: it holds only `Arc`s (the saved layout's owner and the
/// notice), so it outlives every page and runs on whichever thread plays Undo (16 S88).
pub type MakeRestore = Arc<dyn Fn() -> PageRestore + Send + Sync>;

#[derive(Clone)]
struct KeptRestore {
    place: StepPlace,
    notice: RedrawNotice,
    make: MakeRestore,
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

/// A refusal of the model as the page shows it: its sentence (D2).
fn refused(refusal: &Refusal) -> PageError {
    PageError::Refused(refusal.0.clone())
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

/// What an input's uses say of it (`details_of`; the uses come from `item_usages_for`).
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
    pub fn new(world: Arc<dyn LayoutWorld>, guid: &str) -> Self {
        Self {
            world,
            guid: Arc::new(Mutex::new(guid.to_owned())),
            restore: Arc::new(Mutex::new(None)),
            registered: Arc::new(Mutex::new(HashSet::new())),
        }
    }

    /// B1: the backend's restore for `place`, with the notice it sends after it has written the
    /// saved layout. It is registered on the open model before the first page step the model
    /// gets (and again on every new model), whether or not a page is loaded when Undo plays it.
    pub fn keep_restore(&self, place: StepPlace, notice: RedrawNotice, make: MakeRestore) {
        *lock(&self.restore) = Some(KeptRestore {
            place,
            notice,
            make,
        });
        lock(&self.registered).clear();
    }

    /// Registers the kept restore on `model` once.
    fn ensure_restore(&self, model: &mut ProfileModel) {
        let Some(kept) = lock(&self.restore).clone() else {
            return;
        };
        if lock(&self.registered).insert(model.id()) {
            model.set_page_restore(kept.place, Some((kept.make)()));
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

    /// The leaves of the binding `index` of an input; the old program call raised for an input
    /// or binding that is not there, which reads as no leaves here (logged).
    pub fn sequence_leaves(&self, real: &InputKey, index: usize) -> Vec<Leaf> {
        let Some(facts) = self.world.facts() else {
            return Vec::new();
        };
        let found = self.on_item(Some(real), |model, key| {
            let item = model.input(key)?;
            binding_leaves(facts.as_ref(), model.document(), item, index)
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

    /// The program's facts, for a build of the rows to ask through one `AskOnce`.
    fn build_facts(&self) -> Option<Arc<dyn UsageFacts + Send + Sync>> {
        self.world.facts()
    }

    /// Every row's leaves under one lock, over one [`SummaryView`] of the profile and the build's
    /// one set of answers `facts` (or one of its own, made only when the build passes none): a
    /// build of the rows makes the profile's graph once, not per row, and one snapshot of the
    /// program, not one per ask.
    fn leaves_of(
        &self,
        reals: &[Option<InputKey>],
        facts: Option<&dyn UsageFacts>,
    ) -> Vec<Vec<Leaf>> {
        let none = || reals.iter().map(|_| Vec::new()).collect::<Vec<_>>();
        let Some(program) = self.world.facts() else {
            return none();
        };
        let own;
        let facts: &dyn UsageFacts = match facts {
            Some(facts) => facts,
            None => {
                own = AskOnce::new(program.as_ref());
                &own
            }
        };
        self.run(|model| {
            let model = &*model;
            let view = SummaryView::of(model.document());
            reals
                .iter()
                .map(|real| {
                    real.as_ref()
                        .and_then(|real| model.input(&to_core(real)))
                        .map(|item| view.item_leaves(facts, item))
                        .unwrap_or_default()
                })
                .collect::<Vec<_>>()
        })
        .unwrap_or_else(none)
    }

    /// Every row's scan (what its bindings use and lack) and leaves under one lock: one walk of
    /// the profile's uses (`item_usages_for` over all the rows' inputs at once) and one
    /// [`SummaryView`] for the leaves, so a build of the rows makes the profile's graph twice,
    /// not twice per row.
    fn details_of(
        &self,
        guid: &str,
        rows: &[(InputType, i64)],
        mode: &str,
        facts: Option<&dyn UsageFacts>,
    ) -> Vec<(InputScan, Vec<Leaf>)> {
        let none = || {
            rows.iter()
                .map(|_| (InputScan::default(), Vec::new()))
                .collect::<Vec<_>>()
        };
        let Some(program) = self.world.facts() else {
            return none();
        };
        // The scans and the leaves ask the build's one set of answers (or one of their own,
        // made only when the build passes none).
        let own;
        let facts: &dyn UsageFacts = match facts {
            Some(facts) => facts,
            None => {
                own = AskOnce::new(program.as_ref());
                &own
            }
        };
        self.run(|model| {
            let model = &*model;
            let items: Vec<Option<&Input>> = rows
                .iter()
                .map(|(kind, id)| {
                    model.input(&CoreKey::new(guid, *kind, core_id(*kind, *id), mode))
                })
                .collect();
            let found: Vec<&Input> = items.iter().flatten().copied().collect();
            let mut uses = item_usages_for(model.document(), facts, &found).into_iter();
            let view = SummaryView::of(model.document());
            items
                .iter()
                .map(|item| match item {
                    Some(item) => (
                        scan_of(uses.next().unwrap_or_default().into_iter()),
                        view.item_leaves(facts, item),
                    ),
                    None => (InputScan::default(), Vec::new()),
                })
                .collect::<Vec<_>>()
        })
        .unwrap_or_else(none)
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

    /// The input's bindings: its starts in its mode (3.1).
    fn start_count(&self, real: &InputKey) -> usize {
        self.on_item(Some(real), |model, key| model.starts_of(key).len())
            .unwrap_or(0)
    }

    /// R5: `"<InputType::name()> <profile file id>"`, a key's id `extended << 8 | scan code`.
    fn control_text(&self, kind: InputType, id: i64) -> String {
        format!("{} {}", kind.name(), core_id(kind, id))
    }

    fn paths_of(&self, guid: &str, rows: &[(InputType, i64)], mode: &str) -> Vec<RowPicture> {
        self.pictures_of(guid, rows, mode)
    }

    fn offered(&self, guid: &str, kind: InputType, id: i64, mode: &str) -> OfferedKinds {
        let passed = self.passed_type(guid, kind, id, mode);
        match crate::action_editor_backend::installed() {
            Some(backend) => backend.offered(Some(passed)),
            None => offered_kinds(Some(passed), false, &Value::Null),
        }
    }

    fn new_box_env(
        &self,
        guid: &str,
        kind: InputType,
        id: i64,
        mode: &str,
        tag: &str,
    ) -> CreateEnv {
        let passed = self.passed_type(guid, kind, id, mode);
        crate::action_editor_backend::installed().map_or_else(CreateEnv::default, |backend| {
            backend.new_box_env(tag, passed)
        })
    }

    /// The input type what reaches the control's first binding is (its Treat as), else the
    /// control's own type: what an Insert on the row offers and makes boxes for (16 S134).
    fn passed_type(&self, guid: &str, kind: InputType, id: i64, mode: &str) -> InputType {
        let key = CoreKey::new(guid, kind, core_id(kind, id), mode);
        self.run(|model| {
            model
                .input(&key)
                .and_then(|i| i.bindings.first())
                .and_then(|b| InputType::from_name(&b.behavior).ok())
        })
        .flatten()
        .unwrap_or(kind)
    }

    fn edit_step(
        &mut self,
        place: StepPlace,
        kind: StepKind,
        label: &str,
        page: Option<PagePart>,
        edit: &mut dyn FnMut(&mut dyn ProfileEdits) -> Result<(), Refusal>,
    ) -> Res<()> {
        // R7: the program is asked before the profile's lock.
        let uids = self.world.logical_uids();
        let body = |model: &mut ProfileModel| edit(&mut edits::ModelEdits { model, uids: &uids });
        let done = self.run(|model| {
            self.ensure_restore(model);
            match page {
                Some(part) => model.record_step_with_page(place, kind, label, part, body),
                None => model.record_step(place, kind, label, body),
            }
        });
        match done {
            // The step is made and the profile's lock is let go: the pages and the editor
            // follow (R6).
            Some(Ok(())) => {
                self.world.announce();
                Ok(())
            }
            Some(Err(refusal)) => Err(refused(&refusal)),
            None => Ok(()),
        }
    }

    fn push_page_step(&mut self, place: StepPlace, label: &str, part: PagePart, passes_lock: bool) {
        self.run(|model| {
            self.ensure_restore(model);
            // S1: the stick's guid goes with a Device Bindings step (W2-CORE 6703d0f87).
            model.push_page_step(
                place,
                part.device,
                label,
                part.modes,
                part.before,
                part.after,
                passes_lock,
            );
        });
    }

    fn redraw_notice(&self) -> Option<RedrawNotice> {
        lock(&self.restore).as_ref().map(|kept| kept.notice.clone())
    }

    fn undo(&mut self) -> Res<Option<UndoOutcome>> {
        self.play(|model| model.binding_undo())
    }

    fn redo(&mut self) -> Res<Option<UndoOutcome>> {
        self.play(|model| model.binding_redo())
    }

    fn take_note(&self) -> Option<String> {
        super::flow_insert::installed().and_then(|world| world.take_note())
    }

    fn undo_state(&self, shown_in: StepPlace) -> UndoState {
        self.run(|model| UndoState {
            can_undo: model.can_binding_undo(),
            can_redo: model.can_binding_redo(),
            undo_label: model.binding_undo_label_in(shown_in),
            redo_label: model.binding_redo_label_in(shown_in),
            last_change: model.last_change_in(shown_in),
            settings_open: model.settings_open(),
        })
        .unwrap_or(UndoState {
            can_undo: false,
            can_redo: false,
            undo_label: None,
            redo_label: None,
            last_change: None,
            settings_open: false,
        })
    }

    fn forget_page_steps(&mut self, place: StepPlace, device: Option<&str>) {
        self.run(|model| model.forget_page_steps(place, device));
    }
}

impl RustLayoutProfile {
    /// An Undo or Redo of the one list; the profile's lock is let go before it is announced (R6).
    fn play(
        &self,
        f: impl FnOnce(&mut ProfileModel) -> Result<Option<UndoOutcome>, Refusal>,
    ) -> Res<Option<UndoOutcome>> {
        match self.run(f) {
            Some(Ok(outcome)) => {
                if outcome.is_some() {
                    self.world.announce();
                }
                Ok(outcome)
            }
            Some(Err(refusal)) => Err(refused(&refusal)),
            None => Ok(None),
        }
    }
}

impl LayoutHost for RustLayoutProfile {
    fn notify(&self, title: &str, text: &str) {
        self.world.show_notification(title, text);
    }
}
