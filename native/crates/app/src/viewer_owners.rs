// SPDX-License-Identifier: GPL-3.0-only

//! LIB-VIEW app side: what the vJoy Viewer's and the Device Mapping Editor's Rust backend
//! (`gremlin_ui::backends::viewer`, `gremlin_core::module_pairing`, `gremlin_core::pairing`)
//! reads from the program (permanent adapter; the program's assembly builds one over the real
//! owners and calls [`install_program`]).
//!
//! [`AppViewerOwners`] implements the four ports the backend takes:
//! `ViewerOwners` over `ModulePairingPort` over `PairingPort` over `DestFacts`. The answers
//! come from the Rust owners:
//!
//! - the device list ([`DeviceList`]: the physical, joystick and vJoy devices, what each
//!   reports, whether it is plugged in);
//! - the module store (`StoreHost` for the module files, the modules folder and the
//!   [`Devices`] context for which folder a device uses);
//! - the output module ([`OutputModule`] and the vJoy driver it writes through: claims,
//!   names, held, the claimed controls' values and hats);
//! - the open profile (`ProfileHost`, a parameter: never a second one) for the inputs of a
//!   device, their refs (`gremlin_core::usages::item_usages_alone` over the program's facts)
//!   and each input's own name.
//!
//! What the app has no single owner for comes through [`ViewerWorld`]: device aliases and
//! the device list's shown names, OSC's input uids, the device database's input names, the
//! event listener's Run state and the main-thread check.

use std::cell::{OnceCell, RefCell};
use std::collections::HashMap;
use std::hash::Hash;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use gremlin_core::dest_text::DestFacts;
use gremlin_core::device_class;
use gremlin_core::error::{ErrorText, GremlinError, Result};
use gremlin_core::event::{HatDirection, InputType};
use gremlin_core::module_folders;
use gremlin_core::module_pairing::ModulePairingPort;
use gremlin_core::modules::{
    guid_key, numbered_folder_name, read_folders, read_modules, vjoy_id_from_name, Claim,
    DeviceContext, Kind, VJoyDevices, MODULE_FILE,
};
use gremlin_core::owners::ModuleStoreOwner;
use gremlin_core::pairing::{guid_text, ItemRow, PairingPort, RefRow};
use gremlin_core::profile_xml::{Element, Input, Profile};
use gremlin_core::pyfloat::python_int;
use gremlin_core::references::{self, IdKey, Target};
use gremlin_core::store_host::StoreHost;
use gremlin_core::sync::lock;
use gremlin_core::usages::{children_of, item_usages_alone, AskOnce, Ref, UsageFacts};
use gremlin_ui::backends::viewer::{install, RustViewerBackend, ViewerOwners};
use gremlin_ui::input_viewer_window::claimed::DeviceShape;
use gremlin_ui::input_viewer_window::live_state::{LiveDevice, StateEntry};
use serde_json::{json, Value as Json};

use crate::profile_host::ProfileHost;
use crate::runtime::devices::{DeviceInfo, DeviceList, NOTE_OWN_PAD};
use crate::store_env::Devices;

/// What the Viewer's lists need and the app has no single owner for: the program's assembly
/// implements it over the owners it has. Nothing here is temporary.
pub(crate) trait ViewerWorld: Send + Sync {
    /// The last position (-1..1) each axis of a device was seen at, by axis number: the input
    /// state the program keeps from every driver event.
    fn axis_positions(&self, uid: &str) -> Vec<(i64, f64)>;
    /// `device_aliases.display_name(key, default)`: the user's name for a Home card.
    fn display_name(&self, key: &str, default: &str) -> String;
    /// `device_initialization.device_name(uid) or ""`.
    fn init_device_name(&self, uid: &str) -> Result<String>;
    /// `OscDevice().rows.uid_of(type, number) or ""`: an OSC input's permanent uid.
    fn osc_uid(&self, kind: &str, number: i64) -> String;
    /// `DeviceDatabase().get_mapping(device).input_name((type, id))`: the name the device's
    /// own database gives an input.
    fn input_name(&self, guid: &str, kind: &str, id: i64) -> Option<String>;
    /// The listener's Run-active flag.
    fn gremlin_running(&self) -> bool;
    /// Whether a Run is on.
    fn runtime_active(&self) -> bool;
    /// The mode the running profile is in ("" while nothing runs): what the vJoy Viewer's
    /// rows follow (03 S154).
    fn run_mode(&self) -> String;
    /// `threads.assert_main(what)`: `Some("Type: message")` when it raised.
    fn assert_main(&self, what: &str) -> Option<String>;
}

/// Makes the program's facts for one build (`Engine::build_facts`) and calls `f` with them:
/// one snapshot that lists the joysticks and the vJoy devices at most once, gone when `f`
/// returns.
pub(crate) type FactsForBuild = Arc<dyn Fn(&mut dyn FnMut(&dyn UsageFacts)) + Send + Sync>;

/// The Viewer's and the editor's list owners over the app's.
pub(crate) struct AppViewerOwners {
    devices: Arc<DeviceList>,
    /// The modules folder.
    modules: PathBuf,
    /// What the connected devices are now (which folder a device's module file is in).
    context: Devices,
    store: Arc<StoreHost>,
    output: gremlin_core::modules::OutputModule,
    /// The vJoy driver the output module writes through (what a held device has and holds).
    vjoy: Arc<dyn VJoyDevices>,
    profile: Arc<ProfileHost>,
    /// What the program knows about devices, outputs and inputs (the refs' walk reads it),
    /// one snapshot per build.
    facts: FactsForBuild,
    world: Arc<dyn ViewerWorld>,
    /// The inputs the last `items` answered, for `item_refs(index)` (`_Rules._items`).
    items: Mutex<Vec<Input>>,
    /// Where **Claim** is recorded as one entry (None: not recorded).
    history: Option<Arc<gremlin_core::history::History>>,
}

impl AppViewerOwners {
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn new(
        devices: Arc<DeviceList>,
        modules: PathBuf,
        context: Devices,
        store: Arc<StoreHost>,
        output: gremlin_core::modules::OutputModule,
        vjoy: Arc<dyn VJoyDevices>,
        profile: Arc<ProfileHost>,
        facts: FactsForBuild,
        world: Arc<dyn ViewerWorld>,
    ) -> Self {
        Self {
            devices,
            modules,
            context,
            store,
            output,
            vjoy,
            profile,
            facts,
            world,
            items: Mutex::new(Vec::new()),
            history: None,
        }
    }

    /// Records **Claim** in History as one entry.
    #[cfg_attr(
        not(feature = "qt"),
        allow(dead_code, reason = "used by the Qt program (feature qt)")
    )]
    pub(crate) fn with_history(
        mut self,
        history: Option<Arc<gremlin_core::history::History>>,
    ) -> Self {
        self.history = history;
        self
    }

    fn ctx(&self) -> DeviceContext {
        (self.context)()
    }

    /// `store.module_file(name, guid)`.
    fn module_file(&self, name: &str, guid: &str) -> PathBuf {
        module_folders::device_dir(&self.modules, &self.ctx(), name, guid).join(MODULE_FILE)
    }

    /// Every device the driver lists now, the program's own Xbox pads included
    /// (`hardware.devices()`).
    fn driver_devices(&self) -> Vec<DeviceInfo> {
        self.devices
            .information_devices()
            .into_iter()
            .map(|(device, _note)| device)
            .collect()
    }

    /// The listed device with this id (`hardware.device_info`: none when it isn't connected).
    fn device_by_guid(&self, guid: &str) -> Option<DeviceInfo> {
        let key = guid_key(guid);
        if key.is_empty() {
            return None;
        }
        self.driver_devices()
            .into_iter()
            .find(|d| guid_key(&d.guid) == key)
    }

    /// `registry.resolve_vjoy_id`: the bound vJoy device, else the number in the name when
    /// that vJoy is in the list; 0 when neither.
    fn registry_resolve(&self, name: &str, guid: &str) -> i64 {
        if !guid_key(guid).is_empty() {
            if let Some(id) = self.vjoy.vjoy_of_guid(guid) {
                return i64::from(id);
            }
        }
        let guess = vjoy_id_from_name(name);
        if guess != 0 && self.vjoy.in_device_list(guess) {
            i64::from(guess)
        } else {
            0
        }
    }

    /// The claimed ids of a held vJoy device that the driver has, as the output module's
    /// `vjoy_state` reads them: (kind, number) in axes, buttons, hats order.
    fn state_controls(&self, vjoy_id: i64, with_hats: bool) -> Vec<(Kind, u32)> {
        let Ok(id) = u32::try_from(vjoy_id) else {
            return Vec::new();
        };
        if !self.output.vjoy_held(id) {
            return Vec::new();
        }
        let claim = self.output.vjoy_claim(id);
        let mut found = Vec::new();
        let mut kinds = vec![(Kind::Axis, &claim.axes), (Kind::Button, &claim.buttons)];
        if with_hats {
            kinds.push((Kind::Hat, &claim.hats));
        }
        for (kind, numbers) in kinds {
            for number in numbers {
                if self.vjoy.has(id, kind, *number) {
                    found.push((kind, *number));
                }
            }
        }
        found
    }

    /// `read`'s answer over one snapshot of the program's facts.
    fn with_facts<T: Default>(&self, read: impl FnOnce(&dyn UsageFacts) -> T) -> T {
        let mut read = Some(read);
        let mut answer = None;
        (self.facts)(&mut |facts| {
            if let Some(read) = read.take() {
                answer = Some(read(facts));
            }
        });
        answer.unwrap_or_default()
    }

    /// `item_refs(index)` with the facts the walk asks (the build's snapshot).
    fn refs_of(&self, index: usize, facts: &dyn UsageFacts) -> Result<Vec<RefRow>> {
        let item = lock(&self.items)
            .get(index)
            .cloned()
            .ok_or_else(|| out_of_range("no such item"))?;
        let refs = gremlin_core::trace_response::timed("dev.input_refs", || {
            self.profile.with_open(|model| {
                let profile = model.document();
                item_usages_alone(profile, facts, &item)
            })
        });
        Ok(refs.iter().map(ref_row).collect())
    }

    /// The output modules, in folder order, as (the vJoy each resolves to, its folder); each
    /// is resolved only when the iterator reaches it.
    fn output_modules(&self) -> impl Iterator<Item = (i64, PathBuf)> + '_ {
        read_modules(&self.modules)
            .into_iter()
            .filter(|m| m.is_output())
            .map(move |m| (self.registry_resolve(&m.name, &m.bound_guid), m.dir))
    }

    /// `registry.output_for_vjoy`: the first of `outputs` (folder order) whose own name and
    /// bound id resolve to this vJoy; its document (`None` inside when empty).
    fn output_doc(
        &self,
        mut outputs: impl Iterator<Item = (i64, PathBuf)>,
        vjoy_id: i64,
    ) -> Option<Option<Json>> {
        let (_, dir) = outputs.find(|(id, _)| *id == vjoy_id)?;
        let doc = self.store.read_path(&dir.join(MODULE_FILE));
        Some((!doc.is_empty()).then_some(Json::Object(doc)))
    }
}

/// `output.vjoy_claim`'s dict (`read_claim`): empty ids stay as empty lists.
fn claim_json(claim: &Claim) -> Json {
    let mut doc = json!({
        "buttons": claim.buttons,
        "axes": claim.axes,
        "hats": claim.hats,
        "keys": claim.keys,
        "friendly": claim.friendly,
    });
    if claim.keys_chosen {
        doc["keysChosen"] = Json::Bool(true);
    }
    doc
}

fn out_of_range(text: &str) -> GremlinError {
    // UNLOGGED: a step asked for a row that isn't there; the caller logs it as its slot's error.
    GremlinError::Gremlin(ErrorText::unlogged(format!("out of range: {text}")))
}

/// `_Rules.items`: an input as the port reads it: its `InputType` value and `int(input_id)`
/// (a keyboard key's id is a tuple, so it has no number).
fn item_row(item: &Input) -> ItemRow {
    let input_type = InputType::from_name(&item.input_type).ok();
    let number = match input_type {
        Some(InputType::Keyboard) | None => None,
        Some(_) => python_int(&item.input_id),
    };
    ItemRow {
        input_type: input_type.map(references::type_number),
        input_id: number.map_or(Json::Null, Json::from),
    }
}

/// One use as the port reads it. Only the sends of Map actions have their target
/// read. An Xbox target is text in the refs too,
/// so `labelled` is false there as well.
fn ref_row(r: &Ref) -> RefRow {
    const MAP_TAGS: [&str; 2] = ["map-to-vjoy", "map-to-xbox"];
    let usage = &r.usage;
    let reads_target =
        usage.role == "sends-output" && usage.own && MAP_TAGS.contains(&usage.action_tag.as_str());
    let target = if !reads_target {
        Vec::new()
    } else {
        match &r.target {
            Target::Vjoy(id, kind, control) => {
                vec![json!("vjoy"), json!(id), json!(kind), json!(control)]
            }
            Target::Xbox(pad, control) => vec![json!("xbox"), json!(pad), json!(control)],
            _ => Vec::new(),
        }
    };
    RefRow {
        role: usage.role.to_owned(),
        own: usage.own,
        action_tag: usage.action_tag.clone(),
        target,
    }
}

fn input_type_of(kind: &str) -> InputType {
    match kind {
        "axis" => InputType::JoystickAxis,
        "hat" => InputType::JoystickHat,
        _ => InputType::JoystickButton,
    }
}

fn pair(device: &DeviceInfo) -> (String, String) {
    (device.guid.clone(), device.name.clone())
}

/// A `<property>`'s value of an action element.
fn action_prop(action: &Element, name: &str) -> Option<String> {
    action
        .elements()
        .filter(|e| e.tag == "property")
        .find(|p| p.child("name").and_then(Element::text).as_deref() == Some(name))
        .map(|p| p.child("value").and_then(Element::text).unwrap_or_default())
}

/// The first `<target-mode>`'s name inside a Change Mode.
fn first_target_mode(action: &Element) -> Option<String> {
    for child in action.elements() {
        if child.tag == "target-mode" {
            return action_prop(child, "name").filter(|n| !n.is_empty());
        }
        if let Some(found) = first_target_mode(child) {
            return Some(found);
        }
    }
    None
}

/// The partner text of the first Change Mode in `action` or the actions inside it (03
/// S155): its target mode for a Switch or Temporary, else its word.
fn change_mode_word(profile: &Profile, action: &Element, depth: usize) -> Option<String> {
    if depth > 32 {
        return None;
    }
    if action.attribute("type") == Some("change-mode") {
        let kind = action_prop(action, "change-type").unwrap_or_default();
        return match kind.as_str() {
            "Previous" | "Unwind" | "Cycle" => Some(kind),
            _ => Some(first_target_mode(action).unwrap_or_else(|| "Mode".to_owned())),
        };
    }
    children_of(profile, action)
        .into_iter()
        .find_map(|child| change_mode_word(profile, child, depth + 1))
}

impl DestFacts for AppViewerOwners {
    fn vjoy_module_name(&self, vjoy_id: i64) -> String {
        u32::try_from(vjoy_id)
            .map(|id| self.output.vjoy_module_name(id))
            .unwrap_or_default()
    }

    fn vjoy_claim(&self, vjoy_id: i64) -> Json {
        let Ok(id) = u32::try_from(vjoy_id) else {
            return json!({});
        };
        // No output module drives it: an empty map.
        if self.output.vjoy_module_name(id).is_empty() {
            return json!({});
        }
        claim_json(&self.output.vjoy_claim(id))
    }
}

impl PairingPort for AppViewerOwners {
    fn items(&self, guid: &str) -> Result<Vec<ItemRow>> {
        let found: Vec<Input> = match guid_text(guid) {
            None => Vec::new(),
            Some(uid) => self.profile.with_open(|model| {
                model
                    .inputs()
                    .filter(|i| guid_text(&i.device_id).as_deref() == Some(uid.as_str()))
                    .cloned()
                    .collect()
            }),
        };
        let rows = found.iter().map(item_row).collect();
        *lock(&self.items) = found;
        Ok(rows)
    }

    fn item_refs(&self, index: usize) -> Result<Vec<RefRow>> {
        let refs = self.with_facts(|facts| Some(self.refs_of(index, facts)));
        refs.unwrap_or_else(|| Ok(Vec::new()))
    }

    fn vjoy_guid(&self, vjoy_id: i64) -> String {
        self.devices
            .vjoy_devices()
            .into_iter()
            .find(|d| i64::from(d.vjoy_id) == vjoy_id)
            .map(|d| d.guid)
            .unwrap_or_default()
    }

    fn init_device_name(&self, uid: &str) -> Result<String> {
        self.world.init_device_name(uid)
    }

    /// The one naming rule (02 S151) for the open profile ([`ProfileHost::device_name`]; it
    /// takes the open profile's lock only briefly, or this thread's lend).
    fn device_name(&self, guid: &str) -> String {
        self.profile.device_name(guid, "")
    }
}

impl ModulePairingPort for AppViewerOwners {
    fn physical_devices(&self) -> Vec<(String, String)> {
        self.devices.physical_devices().iter().map(pair).collect()
    }

    /// `device_initialization.input_devices`: every listed device but the vJoy ones the open
    /// profile doesn't read as inputs.
    fn input_devices(&self) -> Vec<(String, String)> {
        let as_input = |vjoy_id: i32| {
            self.profile
                .with_open(|model| model.settings().is_vjoy_input(i64::from(vjoy_id)))
        };
        self.devices
            .information_devices()
            .into_iter()
            .filter(|(_, note)| *note != NOTE_OWN_PAD)
            .map(|(device, _)| device)
            .filter(|d| !d.is_virtual() || as_input(d.vjoy_id))
            .map(|d| pair(&d))
            .collect()
    }

    fn joystick_devices(&self) -> Vec<(String, String)> {
        self.devices.joystick_devices().iter().map(pair).collect()
    }

    fn profile_devices(&self) -> Option<Vec<String>> {
        Some(self.profile.with_open(|model| {
            model
                .device_order()
                .into_iter()
                .map(str::to_owned)
                .collect()
        }))
    }

    fn device_kind(&self, guid: &str, name: &str) -> String {
        self.ctx().device_kind(guid, name).to_owned()
    }

    fn home_key(&self, kind: &str) -> String {
        device_class::home_key(kind).to_owned()
    }

    fn is_internal_kind(&self, kind: &str) -> bool {
        device_class::is_input_kind(kind)
    }

    fn kind_display_name(&self, kind: &str) -> String {
        device_class::display_name(kind).to_owned()
    }

    /// Each input module's folder id with the one naming rule's name for it (02 S151, the
    /// folder's own name when the profile has none), so a device that isn't plugged in is
    /// listed and found by its own id (03 S150).
    fn module_devices(&self) -> Vec<(String, String)> {
        // The name its own folder gives, as its Home card has it: the profile's may be an old
        // one that a connected stick has now, and a save goes by the name too (03 S150).
        let folders = read_folders(&self.modules);
        read_modules(&self.modules)
            .into_iter()
            .filter(|m| !m.is_output() && !m.folder_id.is_empty())
            .map(|m| {
                let id = m.folder_id.to_lowercase();
                let name = numbered_folder_name(&folders, &id, &m.name).unwrap_or(m.name);
                (id, name)
            })
            .collect()
    }

    fn internal_inputs(&self) -> Vec<(String, String)> {
        device_class::INTERNAL_INPUTS
            .into_iter()
            .map(|k| {
                let guid = k.fixed_id().unwrap_or_default();
                (guid.to_owned(), k.display_name().to_owned())
            })
            .collect()
    }

    fn store_exists(&self, name: &str, guid: &str) -> bool {
        self.module_file(name, guid).is_file()
    }

    fn store_read(&self, name: &str, guid: &str) -> Option<Json> {
        let doc = self.store.read_path(&self.module_file(name, guid));
        (!doc.is_empty()).then_some(Json::Object(doc))
    }

    fn output_module(&self, vjoy_id: i64) -> Option<Option<Json>> {
        self.output_doc(self.output_modules(), vjoy_id)
    }

    fn display_name(&self, key: &str, default: &str) -> String {
        self.world.display_name(key, default)
    }

    fn builtin_label(&self, kind: &str, input_type: i64, hid: i64) -> String {
        self.with_facts(|facts| builtin_label(facts, kind, input_type, hid))
    }

    fn osc_uid(&self, kind: &str, number: i64) -> String {
        self.world.osc_uid(kind, number)
    }

    fn item_mode(&self, index: usize) -> String {
        lock(&self.items)
            .get(index)
            .map(|i| i.mode.clone())
            .unwrap_or_default()
    }

    /// The running mode; while nothing runs, the profile's top mode (the first one).
    fn active_mode(&self) -> String {
        let running = self.world.run_mode();
        if !running.is_empty() {
            return running;
        }
        self.profile.with_open(|model| {
            model
                .document()
                .modes
                .first()
                .map(|m| m.name.clone())
                .unwrap_or_default()
        })
    }

    fn mode_chain(&self, mode: &str) -> Vec<String> {
        self.profile.with_open(|model| {
            model
                .document()
                .mode_chain(mode)
                .into_iter()
                .map(str::to_owned)
                .collect()
        })
    }

    fn item_has_actions(&self, index: usize) -> bool {
        lock(&self.items)
            .get(index)
            .is_some_and(|item| !item.bindings.is_empty())
    }

    fn item_change_mode(&self, index: usize) -> Option<String> {
        let item = lock(&self.items).get(index).cloned()?;
        self.profile.with_open(|model| {
            let profile = model.document();
            item.bindings.iter().find_map(|binding| {
                let root = profile.action(&binding.root_action)?;
                change_mode_word(profile, root, 0)
            })
        })
    }
}

/// `module_pairing._builtin_label(kind, input_type, hid)`: OSC's and the Logical Device's own
/// names for an input, "" for others.
fn builtin_label(facts: &dyn UsageFacts, kind: &str, input_type: i64, hid: i64) -> String {
    let axis = input_type == 2;
    let word = if axis { "Axis" } else { "Button" };
    match kind {
        "osc" => format!("OSC {word} {hid}"),
        "logical_device" => {
            let kind = if axis {
                InputType::JoystickAxis
            } else {
                InputType::JoystickButton
            };
            match u32::try_from(hid) {
                Ok(id) => facts.logical().choice_label(kind, id),
                Err(_) => format!("{word} {hid}"),
            }
        }
        _ => String::new(),
    }
}

impl ViewerOwners for AppViewerOwners {
    /// 03 S158: `bound_unclaimed` over the open profile and this vJoy's output module claim
    /// (no module: nothing claimed).
    fn not_claimed(&self, vjoy_id: i64) -> Vec<gremlin_core::bound_unclaimed::Unclaimed> {
        let Ok(id) = u32::try_from(vjoy_id) else {
            return Vec::new();
        };
        let document: Profile = self.profile.with_open(|model| model.document().clone());
        let claim =
            (!self.output.vjoy_module_name(id).is_empty()).then(|| self.output.vjoy_claim(id));
        gremlin_core::bound_unclaimed::bound_unclaimed(&document, vjoy_id, claim.as_ref())
    }

    /// **Claim** (03 S158, S159), the one step the Output View and the Home card share: the
    /// claim merge of the Auto Mapping Tool (`mapper_wiring`'s world: the module file read
    /// fresh, a damaged file refused, the module made when there is none), as one History entry.
    fn claim_unclaimed(&self, vjoy_id: i64) -> bool {
        let Ok(id) = u32::try_from(vjoy_id) else {
            return false;
        };
        let list = self.not_claimed(vjoy_id);
        let Some(world) = crate::mapper_wiring::claim_world() else {
            return false;
        };
        let token = self.history.as_ref().map(|h| {
            h.begin_group(
                &format!("Claimed {} outputs on vJoy {vjoy_id}", list.len()),
                "modules",
                None,
            )
        });
        let written = gremlin_core::bound_unclaimed::claim_unclaimed(world.as_ref(), id, &list);
        if let (Some(h), Some(t)) = (&self.history, &token) {
            h.end_group(t);
        }
        written
    }

    /// A map by the comparison id, so a repeated id keeps its first
    /// place and its last number.
    fn vjoy_ids_by_guid(&self) -> Vec<(String, i64)> {
        let mut found: Vec<(String, i64)> = Vec::new();
        for device in self.devices.vjoy_devices() {
            if device.vjoy_id <= 0 || device.guid.is_empty() {
                continue;
            }
            let key = guid_key(&device.guid);
            let id = i64::from(device.vjoy_id);
            match found.iter_mut().find(|(k, _)| *k == key) {
                Some(entry) => entry.1 = id,
                None => found.push((key, id)),
            }
        }
        found
    }

    fn gremlin_running(&self) -> bool {
        self.world.gremlin_running()
    }

    fn vjoy_state(&self, vjoy_id: i64) -> Vec<(String, i64, f64)> {
        let Ok(id) = u32::try_from(vjoy_id) else {
            return Vec::new();
        };
        self.state_controls(vjoy_id, false)
            .into_iter()
            .map(|(kind, number)| {
                let value = match kind {
                    Kind::Axis => match self.output.vjoy_value(id, InputType::JoystickAxis, number)
                    {
                        gremlin_core::event::InputValue::Axis(v) => v,
                        _ => 0.0,
                    },
                    _ => match self
                        .output
                        .vjoy_value(id, InputType::JoystickButton, number)
                    {
                        gremlin_core::event::InputValue::Button(true) => 1.0,
                        _ => 0.0,
                    },
                };
                (kind.name().to_owned(), i64::from(number), value)
            })
            .collect()
    }

    fn vjoy_hat_state(&self, vjoy_id: i64) -> Vec<StateEntry> {
        let Ok(id) = u32::try_from(vjoy_id) else {
            return Vec::new();
        };
        self.state_controls(vjoy_id, true)
            .into_iter()
            .map(|(kind, number)| {
                let mut entry = StateEntry {
                    kind: kind.name().to_owned(),
                    id: i64::from(number),
                    value: 0.0,
                    hat: (0, 0),
                    present: true,
                };
                match kind {
                    Kind::Hat => {
                        let direction =
                            match self.output.vjoy_value(id, InputType::JoystickHat, number) {
                                gremlin_core::event::InputValue::Hat(d) => d,
                                _ => HatDirection::Center,
                            };
                        let (x, y) = direction.xy();
                        entry.hat = (i64::from(x), i64::from(y));
                    }
                    Kind::Axis => {
                        if let gremlin_core::event::InputValue::Axis(v) =
                            self.output.vjoy_value(id, InputType::JoystickAxis, number)
                        {
                            entry.value = v;
                        }
                    }
                    _ => {
                        if let gremlin_core::event::InputValue::Button(true) = self
                            .output
                            .vjoy_value(id, InputType::JoystickButton, number)
                        {
                            entry.value = 1.0;
                        }
                    }
                }
                entry
            })
            .collect()
    }

    fn vjoy_held(&self, vjoy_id: i64) -> bool {
        u32::try_from(vjoy_id).is_ok_and(|id| self.output.vjoy_held(id))
    }

    /// The output module's quick taps since the last poll (03 S153): ("button", n) or
    /// ("hat", n), so a press shorter than the poll still lights its chip.
    fn vjoy_taps(&self, vjoy_id: i64) -> Vec<(String, i64)> {
        let Ok(id) = u32::try_from(vjoy_id) else {
            return Vec::new();
        };
        self.output
            .vjoy_taps(id)
            .into_iter()
            .map(|(kind, number)| (kind.name().to_owned(), i64::from(number)))
            .collect()
    }

    /// `hardware.plugged_in`: a built-in (Keyboard, OSC, the Logical Device, vJoy, the Xbox
    /// pad) is always there; any other device only while its id is in the driver's list.
    fn plugged_in(&self, guid: &str, name: &str) -> bool {
        if !self.ctx().device_kind(guid, name).is_empty() {
            return true;
        }
        self.device_by_guid(guid).is_some()
    }

    fn axis_positions(&self, guid: &str) -> Vec<(i64, f64)> {
        guid_text(guid).map_or_else(Vec::new, |uid| self.world.axis_positions(&uid))
    }

    fn device_shape(&self, guid: &str) -> Option<DeviceShape> {
        let device = self.device_by_guid(guid)?;
        Some(DeviceShape {
            axis_ids: device.axes.iter().map(|a| i64::from(*a)).collect(),
            axis_count: i64::try_from(device.axes.len()).unwrap_or(0),
            button_count: i64::from(device.button_count),
            hat_count: i64::from(device.hat_count),
        })
    }

    fn input_name(&self, guid: &str, kind: &str, id: i64) -> Option<String> {
        self.world.input_name(guid, kind, id)
    }

    /// `common.input_to_ui_string(type, id)`.
    fn input_ui_string(&self, kind: &str, id: i64) -> String {
        self.with_facts(|facts| {
            references::input_to_ui_string(facts, input_type_of(kind), &IdKey::Num(id))
                .unwrap_or_default()
        })
    }

    /// `_description_from_item(profile.get_input_item(device, type, id, mode))`: the input's
    /// own name, "" for none.
    fn input_description(&self, guid: &str, kind: &str, id: i64, mode: &str) -> String {
        let key = gremlin_core::profile_model::InputKey::new(guid, input_type_of(kind), id, mode);
        self.profile.with_open(|model| {
            model
                .input(&key)
                .map(|input| input.action_name.clone())
                .unwrap_or_default()
        })
    }

    fn live_device(&self, guid: &str, incoming: &str) -> Option<LiveDevice> {
        let device = self.device_by_guid(guid)?;
        let uuid = guid_text(incoming)?;
        let axis_ids: Vec<i64> = device.axes.iter().map(|a| i64::from(*a)).collect();
        // `axis_lookup`: the driver's whole axis map, axis number -> linear index.
        let lookup = device
            .axis_lookup
            .iter()
            .map(|(axis, linear)| (i64::from(*axis), i64::from(*linear)))
            .collect();
        Some(LiveDevice {
            axis_count: i64::try_from(axis_ids.len()).unwrap_or(0),
            axis_ids,
            lookup,
            button_count: i64::from(device.button_count),
            hat_count: i64::from(device.hat_count),
            uuid,
        })
    }

    /// `registry.resolve_vjoy_id`, then the name's number when it says vJoy, then the vJoy
    /// device with this id (`_ViewerBackend.resolve_vjoy`).
    fn resolve_vjoy(&self, device_name: &str, guid: &str) -> i64 {
        let found = self.registry_resolve(device_name, guid);
        if found != 0 {
            return found;
        }
        if device_name.to_lowercase().contains("vjoy") {
            return i64::from(vjoy_id_from_name(device_name));
        }
        let target = guid_key(guid);
        if target.is_empty() {
            return 0;
        }
        self.devices
            .vjoy_devices()
            .into_iter()
            .find(|d| guid_key(&d.guid) == target)
            .map_or(0, |d| i64::from(d.vjoy_id))
    }

    fn runtime_active(&self) -> bool {
        self.world.runtime_active()
    }

    fn assert_main(&self, what: &str) -> Option<String> {
        self.world.assert_main(what)
    }

    /// One snapshot of the program's facts at the top of the build, asked once per question
    /// for it, passed down to every row.
    fn build(&self, f: &mut dyn FnMut(&dyn ModulePairingPort)) {
        (self.facts)(&mut |facts| {
            let snapshot = AskOnce::new(facts);
            f(&ViewerBuild::new(self, &snapshot));
        });
    }
}

// ---- one list build ------------------------------------------------------------------------

/// What one build was told, by question.
type Told<K, V> = RefCell<HashMap<K, V>>;

/// The kept answer for `key`, else `ask`'s, kept. Nothing is borrowed while `ask` runs.
fn once<K: Eq + Hash, V: Clone>(told: &Told<K, V>, key: K, ask: impl FnOnce() -> V) -> V {
    let known = told.borrow().get(&key).cloned();
    if let Some(known) = known {
        return known;
    }
    let answer = ask();
    told.borrow_mut().insert(key, answer.clone());
    answer
}

/// One list build of the vJoy Viewer or the Device Mapping Editor (a card's rows, the card
/// list, the vJoy devices a source sends to, the editor's device list): the port the rules
/// read through for that build. The program's facts are the build's one snapshot (`AskOnce`
/// over the program's facts for the build); the output modules, the vJoy each drives and the
/// module files are read once for the build. Nothing outlives the build: the next one reads
/// again. The rest is the owners'.
struct ViewerBuild<'a> {
    owners: &'a AppViewerOwners,
    facts: &'a dyn UsageFacts,
    /// The output modules as (the vJoy each resolves to, its folder), read at the first need.
    outputs: OnceCell<Vec<(i64, PathBuf)>>,
    /// Each vJoy's output module and its document.
    docs: Told<i64, Option<Option<Json>>>,
    /// Each module file read, by (name, guid).
    files: Told<(String, String), Option<Json>>,
}

impl<'a> ViewerBuild<'a> {
    fn new(owners: &'a AppViewerOwners, facts: &'a dyn UsageFacts) -> Self {
        Self {
            owners,
            facts,
            outputs: OnceCell::new(),
            docs: Told::default(),
            files: Told::default(),
        }
    }
}

impl DestFacts for ViewerBuild<'_> {
    fn vjoy_module_name(&self, vjoy_id: i64) -> String {
        DestFacts::vjoy_module_name(self.owners, vjoy_id)
    }

    fn vjoy_claim(&self, vjoy_id: i64) -> Json {
        DestFacts::vjoy_claim(self.owners, vjoy_id)
    }
}

impl PairingPort for ViewerBuild<'_> {
    fn items(&self, guid: &str) -> Result<Vec<ItemRow>> {
        self.owners.items(guid)
    }

    fn item_refs(&self, index: usize) -> Result<Vec<RefRow>> {
        self.owners.refs_of(index, self.facts)
    }

    fn vjoy_guid(&self, vjoy_id: i64) -> String {
        self.owners.vjoy_guid(vjoy_id)
    }

    fn init_device_name(&self, uid: &str) -> Result<String> {
        self.owners.init_device_name(uid)
    }

    fn device_name(&self, guid: &str) -> String {
        PairingPort::device_name(self.owners, guid)
    }

    fn handled(&self) {
        self.owners.handled();
    }
}

impl ModulePairingPort for ViewerBuild<'_> {
    fn physical_devices(&self) -> Vec<(String, String)> {
        self.owners.physical_devices()
    }

    fn input_devices(&self) -> Vec<(String, String)> {
        self.owners.input_devices()
    }

    fn joystick_devices(&self) -> Vec<(String, String)> {
        self.owners.joystick_devices()
    }

    fn profile_devices(&self) -> Option<Vec<String>> {
        self.owners.profile_devices()
    }

    fn device_kind(&self, guid: &str, name: &str) -> String {
        self.owners.device_kind(guid, name)
    }

    fn home_key(&self, kind: &str) -> String {
        self.owners.home_key(kind)
    }

    fn is_internal_kind(&self, kind: &str) -> bool {
        self.owners.is_internal_kind(kind)
    }

    fn kind_display_name(&self, kind: &str) -> String {
        self.owners.kind_display_name(kind)
    }

    fn module_devices(&self) -> Vec<(String, String)> {
        self.owners.module_devices()
    }

    fn internal_inputs(&self) -> Vec<(String, String)> {
        self.owners.internal_inputs()
    }

    fn store_exists(&self, name: &str, guid: &str) -> bool {
        self.owners.store_exists(name, guid)
    }

    fn store_read(&self, name: &str, guid: &str) -> Option<Json> {
        once(&self.files, (name.to_owned(), guid.to_owned()), || {
            self.owners.store_read(name, guid)
        })
    }

    /// The output modules are read and resolved once for the build.
    fn output_module(&self, vjoy_id: i64) -> Option<Option<Json>> {
        once(&self.docs, vjoy_id, || {
            let outputs = self.outputs.get_or_init(|| {
                gremlin_core::trace_response::timed("dev.output_modules", || {
                    self.owners.output_modules().collect()
                })
            });
            self.owners.output_doc(outputs.iter().cloned(), vjoy_id)
        })
    }

    fn display_name(&self, key: &str, default: &str) -> String {
        ModulePairingPort::display_name(self.owners, key, default)
    }

    fn builtin_label(&self, kind: &str, input_type: i64, hid: i64) -> String {
        builtin_label(self.facts, kind, input_type, hid)
    }

    fn osc_uid(&self, kind: &str, number: i64) -> String {
        ModulePairingPort::osc_uid(self.owners, kind, number)
    }

    fn item_mode(&self, index: usize) -> String {
        self.owners.item_mode(index)
    }

    fn active_mode(&self) -> String {
        self.owners.active_mode()
    }

    fn mode_chain(&self, mode: &str) -> Vec<String> {
        self.owners.mode_chain(mode)
    }

    fn item_change_mode(&self, index: usize) -> Option<String> {
        self.owners.item_change_mode(index)
    }

    fn item_has_actions(&self, index: usize) -> bool {
        self.owners.item_has_actions(index)
    }
}

/// What the program's start calls once, before any QML loads: the Viewer and the Device Mapping
/// Editor's lists read the program through `owners`.
pub(crate) fn install_program(owners: Arc<AppViewerOwners>) -> Arc<RustViewerBackend> {
    install(owners)
}

#[cfg(test)]
mod tests;
