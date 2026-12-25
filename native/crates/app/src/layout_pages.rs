// SPDX-License-Identifier: GPL-3.0-only

//! WIRE-PAGES: the program's side of the four binding pages (Device Bindings, Keyboard,
//! Logical Device, OSC). The backends (`gremlin_ui::backends::{hardware_layout,
//! keyboard_layout, logical_layout, osc_layout}`) read the program through small ports; this
//! file implements them over the Rust owners. [`install::install_program`] makes the one
//! `HeldLayouts` the Device Bindings and Keyboard pages share, hands the page models their
//! makers, and routes the program's notices and key events to the live models.
//!
//! These install the hardware, keyboard, logical and OSC layout pages.

use std::cell::RefCell;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, UNIX_EPOCH};

use gremlin_core::clock::Clock;
use gremlin_core::config::{Config, Value as ConfigValue};
use gremlin_core::event::InputType;
use gremlin_core::held_layouts::{HeldLayouts, LayoutFiles};
use gremlin_core::keys::{KeyLayout as CoreKeyLayout, KeyTables};
use gremlin_core::module_pictures::module_file_in;
use gremlin_core::module_pictures::ModulePicturesOwner;
use gremlin_core::module_store::HeldParts;
use gremlin_core::modules::{
    guid_key, key_id, module_direction, Claim as ModuleClaim, Direction, GateSources, Kind,
    KnownControls, UUID_OSC,
};
use gremlin_core::notices::MainThread;
use gremlin_core::osc_device::OscDevice;
use gremlin_core::owners::ModuleStoreOwner;
use gremlin_core::profile_model::ProfileModel;
use gremlin_core::store_host::StoreHost;
use gremlin_core::usages::{reached_boxes_in, UsageFacts};
use gremlin_ui::backends::hardware_layout::{DeviceFacts, HardwareDevices};
use gremlin_ui::backends::keyboard_layout::FollowSource;
use gremlin_ui::backends::logical_layout::{LogicalPageEnv, OscRefs, ProfileModels};
use gremlin_ui::backends::osc_layout::{
    LiveState, OscInputActions, OscPageEnv, OscProfileActions, OscRuntime,
};
use gremlin_ui::binding_pages::hardware_layout::DeviceInfo as PageDevice;
use gremlin_ui::binding_pages::live_follow::FollowState;
use gremlin_ui::binding_pages::logical_layout::{AssignModule, Claim, KeyInfo, OscRow, SrcId};

use crate::known_controls::DeviceControls;
use crate::osc_host::AppOscHost;
use crate::profile_host::ProfileHost;

#[cfg(feature = "qt")]
mod install;
#[cfg(feature = "qt")]
pub(crate) use install::{install_program, LayoutPagesParts};
#[cfg(test)]
pub(crate) mod tests;

/// The device database's name of an input: (device id, kind word, hid) to the stick's own
/// name (`DeviceDatabase().get_mapping(device).input_name`). `None` answers: use the plain name.
/// DEV-DB's `AppInputNames` is the program's (batch 7x); until it is merged this is a parameter.
pub(crate) type InputNamesPort = Arc<dyn Fn(&str, &str, i64) -> Option<String> + Send + Sync>;

// ---- the held layouts' late binding -----------------------------------------------------

/// The one `HeldLayouts` (made when the pages are installed), reached by the owners that are
/// built before it: the module store's env (`held_parts_of`, `drop_replaced`), the profile's
/// env (unsaved check, Save) and the main window's Discard. Until it is set each call is an
/// owner that is not there: nothing held.
#[derive(Clone, Default)]
pub(crate) struct HeldSlot(Arc<OnceLock<Arc<HeldLayouts>>>);

impl HeldSlot {
    /// Sets the owner; false when one was set already.
    pub(crate) fn set(&self, held: Arc<HeldLayouts>) -> bool {
        self.0.set(held).is_ok()
    }

    pub(crate) fn get(&self) -> Option<&Arc<HeldLayouts>> {
        self.0.get()
    }

    /// `store.has_pending()`.
    pub(crate) fn has_pending(&self) -> bool {
        self.get().is_some_and(|h| h.has_pending())
    }

    /// `store.save_pending()` (File > Save Profile); the first failed write's error.
    pub(crate) fn save_pending(&self) -> gremlin_core::error::Result<usize> {
        match self.get() {
            Some(held) => held.save_pending("Device Bindings"),
            None => Ok(0),
        }
    }

    /// `store.discard_pending()`: every device's unsaved layout.
    pub(crate) fn discard_all(&self) {
        if let Some(held) = self.get() {
            held.discard_pending("");
        }
    }

    pub(crate) fn held_parts_of(&self, path: &Path) -> HeldParts {
        self.get()
            .map(|h| h.held_parts_of(path))
            .unwrap_or_default()
    }

    pub(crate) fn drop_replaced(&self, held: &HeldParts, text: Option<&str>) {
        if let Some(h) = self.get() {
            h.drop_replaced(held, text);
        }
    }
}

/// The program's one owner of a joystick control's own name, as the map's Rename reaches it
/// (LG19): made with the held layouts when the binding pages are installed.
static CONTROL_NAMES: Mutex<Option<Arc<gremlin_ui::backends::hardware_layout::ControlNames>>> =
    Mutex::new(None);

#[cfg(feature = "qt")]
fn set_control_names(names: Arc<gremlin_ui::backends::hardware_layout::ControlNames>) {
    *CONTROL_NAMES.lock().unwrap_or_else(|e| e.into_inner()) = Some(names);
}

/// The owner of names; None before the binding pages are installed.
pub(crate) fn control_names() -> Option<Arc<gremlin_ui::backends::hardware_layout::ControlNames>> {
    CONTROL_NAMES
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .clone()
}

// ---- the module files ------------------------------------------------------------------

/// The module files the held layouts read (the store's layout path, its read path and file check).
pub(crate) struct AppLayoutFiles {
    store: Arc<StoreHost>,
    modules: PathBuf,
}

impl AppLayoutFiles {
    pub(crate) fn new(store: Arc<StoreHost>, modules: PathBuf) -> Self {
        Self { store, modules }
    }
}

impl LayoutFiles for AppLayoutFiles {
    /// By its name and id when named, else by its id alone (never by name: twins share one).
    fn path(&self, guid: &str, device_name: &str) -> Option<PathBuf> {
        if !device_name.is_empty() {
            return Some(self.store.module_file(device_name, guid));
        }
        let folders = gremlin_core::modules::read_folders(&self.modules);
        gremlin_core::modules::dir_of_id(&folders, guid).map(|f| module_file_in(&f.path))
    }

    fn doc(
        &self,
        guid: &str,
        device_name: &str,
    ) -> Option<serde_json::Map<String, serde_json::Value>> {
        let path = self.path(guid, device_name)?;
        Some(self.store.read_path(&path))
    }

    fn file_exists(&self, guid: &str, device_name: &str) -> bool {
        self.path(guid, device_name).is_some_and(|p| p.is_file())
    }
}

// ---- Device Bindings: the connected devices --------------------------------------------

/// `hardware.device_info(guid)` over the device list, and the device database's names. A device
/// that isn't plugged in is answered from the one owner of its controls (03 S151).
pub(crate) struct AppHardwareDevices {
    controls: Arc<DeviceControls>,
    names: Option<InputNamesPort>,
}

impl AppHardwareDevices {
    pub(crate) fn new(controls: Arc<DeviceControls>, names: Option<InputNamesPort>) -> Self {
        Self { controls, names }
    }
}

impl HardwareDevices for AppHardwareDevices {
    fn device(&self, guid: &str) -> Option<DeviceFacts> {
        let (info, uuid, device_id) = match self.controls.connected(guid) {
            Some(found) => (
                PageDevice {
                    axis_indices: found.axes.iter().map(|a| i64::from(*a)).collect(),
                    axis_count: i64::try_from(found.axes.len()).unwrap_or(0),
                    button_count: i64::from(found.button_count),
                    hat_count: i64::from(found.hat_count),
                },
                // `str(device.device_guid.uuid)`: lower case.
                found.guid.to_lowercase(),
                found.guid,
            ),
            None => {
                let known = self.controls.of(guid, "")?;
                (
                    page_device_of(&known),
                    guid.trim_matches(|c| c == '{' || c == '}').to_lowercase(),
                    guid.trim_matches(|c| c == '{' || c == '}').to_uppercase(),
                )
            }
        };
        let port = self.names.clone();
        Some(DeviceFacts {
            info,
            uuid: Some(uuid),
            names: Rc::new(move |kind, hid| port.as_ref().and_then(|p| p(&device_id, kind, hid))),
        })
    }
}

/// What the page reads of a device that isn't plugged in (03 S150): the known axis ids, and
/// buttons and hats counted up to their highest id, so every selected control has an index even
/// where the ids have gaps (the page makes rows only for the selected ones).
fn page_device_of(known: &KnownControls) -> PageDevice {
    let top = |ids: &[u32]| i64::from(ids.iter().copied().max().unwrap_or(0));
    PageDevice {
        axis_indices: known.axes.iter().map(|a| i64::from(*a)).collect(),
        axis_count: i64::try_from(known.axes.len()).unwrap_or(0),
        button_count: top(&known.buttons),
        hat_count: top(&known.hats),
    }
}

// ---- the open profile ------------------------------------------------------------------

/// The open profile for the pages' notes and links (`ProfileHost::with_open`).
pub(crate) struct HostModels(pub(crate) Arc<ProfileHost>);

impl ProfileModels for HostModels {
    fn with_profile(&self, f: &mut dyn FnMut(Option<&mut ProfileModel>)) {
        self.0.with_open(|model| f(Some(model)));
    }
}

/// The program's usage facts as the notes take them (`Rc<dyn UsageFacts>`).
pub(crate) struct SharedFacts(pub(crate) Arc<dyn UsageFacts + Send + Sync>);

impl gremlin_core::health::Facts for SharedFacts {
    fn plugged(&self, guid: &str, name: &str) -> bool {
        self.0.plugged(guid, name)
    }
    fn device_name(&self, guid: &str, held: &str) -> String {
        self.0.device_name(guid, held)
    }
    fn vjoy_off(&self, vjoy_id: u32) -> bool {
        self.0.vjoy_off(vjoy_id)
    }
    fn vjoy_claim(&self, vjoy_id: u32) -> ModuleClaim {
        self.0.vjoy_claim(vjoy_id)
    }
    fn vjoy_driver_ids(&self, vjoy_id: u32, kind: Kind) -> std::collections::BTreeSet<u32> {
        self.0.vjoy_driver_ids(vjoy_id, kind)
    }
    fn xbox_pad_count(&self) -> u32 {
        self.0.xbox_pad_count()
    }
    fn xbox_pad_label(&self, pad: u32) -> String {
        self.0.xbox_pad_label(pad)
    }
    fn xbox_available(&self) -> bool {
        self.0.xbox_available()
    }
    fn xbox_output_on(&self) -> bool {
        self.0.xbox_output_on()
    }
    fn osc_target_ids(&self) -> Vec<String> {
        self.0.osc_target_ids()
    }
    fn osc_output_enabled(&self) -> bool {
        self.0.osc_output_enabled()
    }
    fn osc_input(&self, uid: &str) -> Option<(InputType, i64)> {
        self.0.osc_input(uid)
    }
    fn file_accessible(&self, path: &str) -> bool {
        self.0.file_accessible(path)
    }
    fn logical(&self) -> gremlin_core::wiring::LogicalDevice {
        self.0.logical()
    }
    fn key_name(&self, scan_code: u32, extended: bool) -> String {
        self.0.key_name(scan_code, extended)
    }
}

impl UsageFacts for SharedFacts {
    fn vjoy_module_name(&self, vjoy_id: u32) -> String {
        self.0.vjoy_module_name(vjoy_id)
    }
    fn device_ids(&self, guid: &str) -> Option<(u16, u16)> {
        self.0.device_ids(guid)
    }
    // The wrapped facts' one-build snapshot (D-WINDOW-SPEED-OWNER): without it an AskOnce over
    // these pages' facts would list the joysticks per question again.
    fn snapshot_for_build(&self) -> Option<Box<dyn UsageFacts + '_>> {
        self.0.snapshot_for_build()
    }
}

// ---- the state the pages follow ----------------------------------------------------------

/// Options "Input highlighting", the hold on highlighting and a Run active
/// (the highlighting suspend, and whether a Run is on).
pub(crate) fn follow_source(
    config: Arc<Config>,
    suspended: Arc<dyn Fn() -> bool + Send + Sync>,
    running: Arc<dyn Fn() -> bool + Send + Sync>,
) -> FollowSource {
    Arc::new(move || follow_state(&config, suspended(), running()))
}

/// The state the pages follow by, read now: Options "Input highlighting" from `config`, and
/// whether highlighting is held (`suspended`) and a Run is on (`running`). The pages and the
/// Binding Flow Editor read it here (05 S131, 16 S106).
pub(crate) fn follow_state(config: &Config, suspended: bool, running: bool) -> FollowState {
    FollowState {
        input_highlighting: matches!(
            config.value("ui", "general", "input-highlighting"),
            Ok(ConfigValue::Bool(true))
        ),
        suspended,
        runtime_active: running,
    }
}

// ---- Logical Device ----------------------------------------------------------------------

/// OSC's rows for an Assign Hardware link from an OSC input.
pub(crate) struct AppOscRefs(pub(crate) Arc<OscDevice>);

impl OscRefs for AppOscRefs {
    fn uid_of(&self, kind: InputType, id: i64) -> Option<String> {
        self.0.uid_of(kind, id)
    }
}

/// What the Logical Device page asks of the program besides its rows and links.
pub(crate) struct AppLogicalEnv {
    /// The open profile's owner: a device is named by the one naming rule (02 S151).
    pub(crate) profile: Arc<ProfileHost>,
    pub(crate) store: Arc<StoreHost>,
    pub(crate) sources: Arc<dyn Fn() -> GateSources + Send + Sync>,
    pub(crate) keys: Arc<Mutex<KeyTables>>,
    pub(crate) layout: Arc<dyn CoreKeyLayout + Send + Sync>,
    pub(crate) osc: Arc<OscDevice>,
    pub(crate) follow: FollowSource,
}

fn page_claim(claim: &ModuleClaim, keyboard_keys: Option<&[KeyInfo]>, osc: bool) -> Claim {
    let mut ids: Vec<(String, Vec<i64>)> = Vec::new();
    let mut friendly: Vec<(String, i64, String)> = Vec::new();
    for kind in [Kind::Button, Kind::Axis, Kind::Hat, Kind::Key] {
        let claimed: Vec<i64> = claim.ids(kind).into_iter().map(i64::from).collect();
        if !osc && kind != Kind::Key {
            for id in &claimed {
                let text = claim.friendly(kind, u32::try_from(*id).unwrap_or(0));
                if !text.is_empty() {
                    friendly.push((kind.name().to_owned(), *id, text));
                }
            }
        }
        ids.push((kind.name().to_owned(), claimed));
    }
    if let Some(keys) = keyboard_keys {
        for key in keys {
            let hid = key_id(u32::try_from(key.scan_code).unwrap_or(0), key.is_extended);
            let text = claim.friendly(Kind::Key, hid);
            if !text.is_empty() {
                friendly.push(("key".to_owned(), i64::from(hid), text));
            }
        }
    }
    Claim { ids, friendly }
}

impl AppLogicalEnv {
    fn module_claim(&self, name: &str, guid: &str) -> Option<(ModuleClaim, Direction)> {
        let path = self.store.module_file(name, guid);
        if !path.is_file() {
            return None;
        }
        let doc = self.store.read_path(&path);
        let direction = module_direction(&doc, "", name);
        Some((ModuleClaim::read(&doc), direction))
    }
}

impl LogicalPageEnv for AppLogicalEnv {
    /// The one naming rule's answer for the open profile (02 S151): no "Device" of its own.
    fn device_name(&self, guid: &str) -> String {
        self.profile.device_name(guid, "")
    }

    fn key_name(&self, scan: i64, extended: bool) -> Option<String> {
        let scan = u32::try_from(scan).ok()?;
        let mut keys = self.keys.lock().unwrap_or_else(|e| e.into_inner());
        keys.key_from_code(&*self.layout, scan, extended)
            .ok()
            .map(|k| k.name().to_owned())
    }

    /// The saved source modules (never the Logical Device), sorted by
    /// name.
    fn assign_modules(&self) -> Vec<AssignModule> {
        let sources = (self.sources)();
        let logical = guid_key(gremlin_core::event::UUID_LOGICAL_DEVICE);
        let keyboard = self.keyboard_keys();
        let mut seen: Vec<String> = Vec::new();
        let mut rows: Vec<AssignModule> = Vec::new();
        let mut add = |name: &str, guid: &str, bus: &str, this: &Self| {
            let key = {
                let k = guid_key(guid);
                if k.is_empty() {
                    name.to_lowercase()
                } else {
                    k
                }
            };
            if seen.contains(&key) || key == logical {
                return;
            }
            if bus == "osc" {
                seen.push(key);
                rows.push(AssignModule {
                    name: name.to_owned(),
                    guid: guid.to_owned(),
                    bus: bus.to_owned(),
                    claim: page_claim(&ModuleClaim::default(), None, true),
                });
                return;
            }
            let Some((claim, direction)) = this.module_claim(name, guid) else {
                return;
            };
            if direction == Direction::Dest && bus != "vjoy-input" {
                return;
            }
            seen.push(key);
            let keys = (bus == "keyboard").then_some(keyboard.as_slice());
            rows.push(AssignModule {
                name: name.to_owned(),
                guid: guid.to_owned(),
                bus: bus.to_owned(),
                claim: page_claim(&claim, keys, false),
            });
        };
        for stick in &sources.sticks {
            add(&stick.name, &stick.guid, "hid", self);
        }
        add(
            "Keyboard",
            gremlin_core::event::UUID_KEYBOARD,
            "keyboard",
            self,
        );
        add("OSC", UUID_OSC, "osc", self);
        for (id, guid) in &sources.vjoys {
            if sources.vjoy_as_input.contains(id) {
                add(&format!("vJoy {id}"), guid, "vjoy-input", self);
            }
        }
        rows.sort_by_key(|r| r.name.to_lowercase());
        rows
    }

    fn keyboard_keys(&self) -> Vec<KeyInfo> {
        let keys = self.keys.lock().unwrap_or_else(|e| e.into_inner());
        keys.static_keys()
            .map(|(_, k)| KeyInfo {
                scan_code: i64::from(k.scan_code()),
                is_extended: k.is_extended(),
                name: k.name().to_owned(),
            })
            .collect()
    }

    fn osc_rows(&self) -> Vec<OscRow> {
        self.osc
            .rows()
            .into_iter()
            .map(|r| OscRow {
                input_type: r.input_type,
                input_id: r.input_id,
                label: r.label.clone(),
            })
            .collect()
    }

    fn osc_uid_of(&self, kind: InputType, id: &SrcId) -> Option<String> {
        match id {
            SrcId::Num(n) => self.osc.uid_of(kind, *n),
            SrcId::Key(..) => None,
        }
    }

    fn follow_state(&self) -> FollowState {
        (self.follow)()
    }
}

// ---- OSC ---------------------------------------------------------------------------------

/// OSC's live state and Send Test over the OSC host.
pub(crate) struct AppOscRuntime {
    pub(crate) host: Arc<AppOscHost>,
    pub(crate) clock: Arc<dyn Clock>,
}

impl OscRuntime for AppOscRuntime {
    /// `last_seen` is the host's monotonic stamp; the page wants `clock.now()` seconds.
    fn live(&self, uid: &str) -> Option<LiveState> {
        let l = self.host.live(uid)?;
        let wall = self
            .clock
            .now()
            .duration_since(UNIX_EPOCH)
            .map_or(0.0, |d| d.as_secs_f64());
        // The host stamped it on its clock, so the age is read on that clock (in test mode the
        // program's clock is real time and the host's is the stepped test clock).
        let age = self.host.age_of(l.last_seen);
        Some(LiveState {
            value: l.value,
            axis: l.axis,
            pressed: l.pressed,
            last_seen: wall - age.as_secs_f64(),
            synthetic: l.synthetic,
        })
    }

    fn take_press(&self, uid: &str) -> bool {
        self.host.take_press(uid)
    }

    fn send_test(&self, uid: &str, kind: &str, value: Option<f64>) -> bool {
        self.host.send_test(uid, kind, value.unwrap_or(0.0))
    }
}

/// The open profile's OSC inputs with the id of every box each start reaches
/// (`osc_feedback_model.action_inputs`' walk).
pub(crate) struct AppOscActions(pub(crate) Arc<ProfileHost>);

impl OscProfileActions for AppOscActions {
    fn osc_inputs(&self) -> Vec<OscInputActions> {
        let osc = guid_key(UUID_OSC);
        self.0.with_open(|model| {
            let profile = model.document();
            let graph = gremlin_core::flow::FlowGraph::of(profile);
            let mut out = Vec::new();
            for item in &profile.inputs {
                if guid_key(&item.device_id) != osc {
                    continue;
                }
                let (Ok(kind), Ok(id)) = (
                    InputType::from_name(&item.input_type),
                    item.input_id.parse::<i64>(),
                ) else {
                    continue;
                };
                // The id of every box each start of the input reaches (16 S4).
                let actions: Vec<String> = item
                    .bindings
                    .iter()
                    .flat_map(|b| reached_boxes_in(&graph, profile, &b.id))
                    .map(|action| action.attribute("id").unwrap_or("").to_owned())
                    .collect();
                out.push(OscInputActions { kind, id, actions });
            }
            out
        })
    }
}

thread_local! {
    /// Jobs waiting for their time on the main thread (a single-shot timer).
    static AFTER_JOBS: RefCell<HashMap<u64, Box<dyn FnOnce()>>> = RefCell::new(HashMap::new());
}
static AFTER_ID: AtomicU64 = AtomicU64::new(0);

/// What the OSC page asks of the program on the main thread.
pub(crate) struct AppOscEnv {
    pub(crate) follow: FollowSource,
    pub(crate) main: Arc<dyn MainThread>,
}

impl OscPageEnv for AppOscEnv {
    fn follow_state(&self) -> FollowState {
        (self.follow)()
    }

    /// `QTimer.singleShot(ms, job)`: the job waits on this thread; a timer thread asks the main
    /// thread to run it when the time is up.
    fn after(&self, ms: u64, job: Box<dyn FnOnce()>) {
        let id = AFTER_ID.fetch_add(1, Ordering::SeqCst);
        AFTER_JOBS.with(|jobs| jobs.borrow_mut().insert(id, job));
        let main = Arc::clone(&self.main);
        let started = gremlin_core::threads::timer(
            "OSC page release",
            Duration::from_millis(ms),
            move || {
                main.post(Box::new(move || {
                    let job = AFTER_JOBS.with(|jobs| jobs.borrow_mut().remove(&id));
                    if let Some(job) = job {
                        job();
                    }
                }));
            },
        );
        if let Err(error) = started {
            log::error!("OSC page: the release timer did not start: {error}");
            AFTER_JOBS.with(|jobs| jobs.borrow_mut().remove(&id));
        }
    }
}
