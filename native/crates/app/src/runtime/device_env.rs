// SPDX-License-Identifier: GPL-3.0-only

//! The device list's [`DeviceEnv`] in the program: the settings (twin names, the program's
//! own Xbox pads), the module folders, the trace and the system log. The steps another
//! owner holds (the input cache's layouts, the aliases and HidHide photos to forget, the
//! folder renames, the open profile's names) are that owner's hooks, set when it is built
//! ([`OwnerHooks`]); one not set does nothing, as an owner that isn't there.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use gremlin_core::clock::Clock;
use gremlin_core::config::Value;
use gremlin_core::modules::{folder_name_for, guid_key, numbered_folder_name, read_folders};
use gremlin_core::owners::ConfigOwner;
use gremlin_core::sync::lock;
use gremlin_core::trace;
use gremlin_drivers::xbox_own_pads::{self, OwnPads};
use log::Level;
use serde_json::{Map, Value as Json};

use super::devices::{DeviceDriver, DeviceEnv, DeviceInfo};

/// `device_initialization.TWIN_SETTING`.
pub(crate) const TWIN_SETTING: (&str, &str, &str) = ("global", "internal", "twin-device-names");
/// `vigem.own_pads.SETTING`.
pub(crate) const OWN_PADS_SETTING: (&str, &str, &str) = ("global", "internal", "own-xbox-pads");
/// `store.ID_FILE`.
const ID_FILE: &str = "device.json";

/// A check of one name or id.
pub(crate) type Gone<'a> = &'a dyn Fn(&str) -> bool;
type Follow = Arc<dyn Fn(&[DeviceInfo]) + Send + Sync>;
type Forget = Arc<dyn Fn(Gone<'_>) + Send + Sync>;
type ByNameAndId = Arc<dyn Fn(&str, &str) + Send + Sync>;
type NameAndIdCheck = Arc<dyn Fn(&str, &str) -> bool + Send + Sync>;
type Names = Arc<dyn Fn() -> BTreeMap<String, String> + Send + Sync>;

/// The other owners' steps, set by each owner when it is built.
#[derive(Default)]
pub(crate) struct OwnerHooks {
    /// `input_cache.Joystick().follow_layouts`.
    pub follow_layouts: Option<Follow>,
    /// `device_aliases.forget(device_gone)`.
    pub forget_aliases: Option<Forget>,
    /// `hidhide_setup.forget_devices(label_gone)`.
    pub forget_hidhide: Option<Forget>,
    /// `store.sync_dir_name(name, guid)`.
    pub sync_dir_name: Option<ByNameAndId>,
    /// `_profile_names`: the open profile's device names by id (upper case).
    pub profile_names: Option<Names>,
    /// `store.module_file(name, guid).is_file()` by the store's folder rules.
    pub has_module_file: Option<NameAndIdCheck>,
}

/// The program's device environment.
pub(crate) struct AppDeviceEnv {
    config: Arc<dyn ConfigOwner>,
    own_pads: Arc<OwnPads>,
    modules_folder: PathBuf,
    hooks: Mutex<OwnerHooks>,
}

impl AppDeviceEnv {
    pub(crate) fn new(
        config: Arc<dyn ConfigOwner>,
        clock: Arc<dyn Clock>,
        driver: Arc<dyn DeviceDriver>,
        modules_folder: PathBuf,
        shared_pads: Option<Arc<OwnPads>>,
    ) -> Arc<Self> {
        // The Xbox bus's own list when the real one keeps it (one list per program).
        let own_pads =
            shared_pads.unwrap_or_else(|| Arc::new(own_pads(Arc::clone(&config), clock, driver)));
        Arc::new(Self {
            config,
            own_pads,
            modules_folder,
            hooks: Mutex::default(),
        })
    }

    /// Sets the other owners' steps (each owner sets its own when it is built).
    pub(crate) fn set_hooks(&self, change: impl FnOnce(&mut OwnerHooks)) {
        change(&mut lock(&self.hooks));
    }

    fn hook<T: Clone>(&self, pick: impl Fn(&OwnerHooks) -> Option<T>) -> Option<T> {
        pick(&lock(&self.hooks))
    }
}

/// `vigem.own_pads` over the settings: known pads from `own-xbox-pads`, the devices with the
/// Xbox ID from the driver's list, the known list saved back sorted (failures ignored, as
/// Python's `except: pass`).
pub(crate) fn own_pads(
    config: Arc<dyn ConfigOwner>,
    clock: Arc<dyn Clock>,
    driver: Arc<dyn DeviceDriver>,
) -> OwnPads {
    let (s, g, n) = OWN_PADS_SETTING;
    let known: Vec<String> = match config.value(s, g, n) {
        Ok(Value::Json(Json::Array(items))) => items
            .iter()
            .map(|v| match v {
                Json::String(text) => text.to_uppercase(),
                other => other.to_string().to_uppercase(),
            })
            .collect(),
        _ => Vec::new(),
    };
    let present = Box::new(move || -> BTreeSet<String> {
        driver
            .devices()
            .iter()
            .filter(|d| xbox_own_pads::has_xbox_id(d.vendor_id, d.product_id))
            .map(|d| xbox_own_pads::key(&d.guid))
            .collect()
    });
    let save = Box::new(move |keys: &[String]| {
        let list = Json::Array(keys.iter().cloned().map(Json::String).collect());
        let _ = config.set(s, g, n, Value::Json(list));
    });
    OwnPads::new(clock, known, present, save)
}

/// `_file_bound_guid`: the id kept in the folder named after `name` (`ids.guid_key`); "".
fn file_bound_guid(modules_folder: &Path, name: &str) -> String {
    let path = modules_folder.join(folder_name_for(name)).join(ID_FILE);
    let Ok(text) = std::fs::read_to_string(path) else {
        return String::new();
    };
    match serde_json::from_str::<Map<String, Json>>(&text) {
        Ok(doc) => guid_key(doc.get("id").and_then(Json::as_str).unwrap_or_default()),
        Err(_) => String::new(),
    }
}

impl DeviceEnv for AppDeviceEnv {
    fn is_own_pad(&self, device: &DeviceInfo) -> bool {
        self.own_pads
            .note_device(device.vendor_id, device.product_id, &device.guid)
    }

    fn saved_twins(&self) -> BTreeMap<String, String> {
        let (s, g, n) = TWIN_SETTING;
        match self.config.value(s, g, n) {
            Ok(Value::Json(Json::Object(map))) => map
                .into_iter()
                .map(|(k, v)| {
                    let name = match v {
                        Json::String(text) => text,
                        other => other.to_string(),
                    };
                    (k, name)
                })
                .collect(),
            _ => BTreeMap::new(),
        }
    }

    fn save_twins(&self, twins: &BTreeMap<String, String>) {
        let (s, g, n) = TWIN_SETTING;
        let doc: Map<String, Json> = twins
            .iter()
            .map(|(k, v)| (k.clone(), Json::String(v.clone())))
            .collect();
        if let Err(error) = self.config.set(s, g, n, Value::Json(Json::Object(doc))) {
            ::log::error!(target: "system", "Twin device names not saved\n{error}");
        }
    }

    fn file_bound_guid(&self, name: &str) -> String {
        file_bound_guid(&self.modules_folder, name)
    }

    fn numbered_name(&self, name: &str, guid: &str) -> Option<String> {
        numbered_folder_name(&read_folders(&self.modules_folder), guid, name)
    }

    fn has_module_file(&self, name: &str, guid: &str) -> bool {
        match self.hook(|h| h.has_module_file.clone()) {
            Some(check) => check(name, guid),
            // Without the store's rules it can't be told: true, so nothing is forgotten
            // by mistake (`_has_module_file`'s fallback).
            None => true,
        }
    }

    fn profile_names(&self) -> BTreeMap<String, String> {
        self.hook(|h| h.profile_names.clone())
            .map(|names| names())
            .unwrap_or_default()
    }

    fn forget_aliases(&self, device_gone: &dyn Fn(&str) -> bool) {
        if let Some(forget) = self.hook(|h| h.forget_aliases.clone()) {
            forget(device_gone);
        }
    }

    fn forget_hidhide(&self, label_gone: &dyn Fn(&str) -> bool) {
        if let Some(forget) = self.hook(|h| h.forget_hidhide.clone()) {
            forget(label_gone);
        }
    }

    fn follow_layouts(&self, devices: &[DeviceInfo]) {
        if let Some(follow) = self.hook(|h| h.follow_layouts.clone()) {
            follow(devices);
        }
    }

    fn sync_dir_name(&self, name: &str, guid: &str) {
        if let Some(sync) = self.hook(|h| h.sync_dir_name.clone()) {
            sync(name, guid);
        }
    }

    fn trace_event(&self, text: &str) {
        let tracer = trace::global();
        if tracer.enabled() {
            tracer.event(text);
        }
    }

    fn log(&self, level: Level, text: &str) {
        ::log::log!(target: "system", level, "{text}");
    }
}

/// The HidHide setup's log (`hidhide_driver._hh_log`: `HidHide <text>` in the system log).
/// Forgetting devices tells the Input Tester nothing, so it has no link here.
#[derive(Default)]
pub(crate) struct HidHideLog {
    /// The Input Tester's link, when the setup tells it of changes.
    link: Option<gremlin_os_win::input_tester_link::TesterLink>,
}

impl HidHideLog {
    /// A log with no Input Tester link (the setup tells the tester nothing).
    pub(crate) fn plain() -> Self {
        Self::default()
    }

    /// A log whose setup tells the Input Tester's link what it changed.
    #[cfg_attr(
        not(feature = "qt"),
        allow(dead_code, reason = "the Qt program's HidHide window (feature qt)")
    )]
    pub(crate) fn with_link(link: gremlin_os_win::input_tester_link::TesterLink) -> Self {
        Self { link: Some(link) }
    }
}

impl gremlin_drivers::hidhide_setup::SetupEnv for HidHideLog {
    fn hh_log(&self, text: &str, level: gremlin_drivers::hidhide_setup::Level) {
        use gremlin_drivers::hidhide_setup::Level as L;
        let level = match level {
            L::Debug => Level::Debug,
            L::Info => Level::Info,
            L::Warning => Level::Warn,
        };
        ::log::log!(target: "system", level, "HidHide {text}");
    }

    fn log_exception(&self, text: &str) {
        ::log::error!(target: "system", "{text}");
    }

    fn tester_link(&self) -> bool {
        self.link.is_some()
    }

    fn tester_hidhide_changed(&self, what: &str) -> Result<(), String> {
        if let Some(link) = &self.link {
            link.hidhide_changed(what);
        }
        Ok(())
    }

    fn tester_record_change(&self, what: &str) -> Result<(), String> {
        if let Some(link) = &self.link {
            link.record_hidhide_change(what, None);
        }
        Ok(())
    }
}
