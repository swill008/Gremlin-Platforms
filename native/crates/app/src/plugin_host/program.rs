// SPDX-License-Identifier: GPL-3.0-only

//! The plugin host over the running program (15 S1-S10, S16, S18): plugin DLLs through
//! `gremlin_drivers::plugin_dll::PluginDll` (refused by the real-mode guard in tests and test
//! mode, CONTRACT section 2), History, the Recycle Bin, the message line and the plugin's
//! window over the program's one QML engine, the open profile (`ProfileHost`), and the vJoy
//! output modules' claims through the Auto Mapping Tool's world (`mapper_wiring`).

use std::path::{Path, PathBuf};
use std::sync::{Arc, Weak};

use gremlin_core::auto_mapping::MapperWorld;
use gremlin_core::clock::Clock;
use gremlin_core::history::History;
use gremlin_core::keys::KeyTables;
use gremlin_core::library_profiles::OpenProfile;
use gremlin_core::modules::{Claim, Kind};
use gremlin_core::notices::{Delivery, Notice, NoticeHub, Origin, Topic};
use gremlin_core::plugins::PluginLibrary;
use gremlin_core::sync::lock;
use gremlin_ui::plugins_port::{self, PortEvent};
use gremlin_ui_shim::app_ffi::app_shim;
use serde_json::{json, Value};

use super::apply::{Applier, ApplyWorld, ClaimPort};
use super::{HostSetup, HostWorld, Loader, PluginHost, PortImpl};
use crate::mapper_wiring::{claim_world, AppMapperWorld};
use crate::profile_host::ProfileHost;
use crate::runtime::devices::DeviceList;

/// Plugin DLLs through the drivers crate's one loader for them.
struct DllLoader;

impl Loader for DllLoader {
    fn load(&self, dll: &Path) -> Result<Box<dyn PluginLibrary>, String> {
        gremlin_drivers::plugin_dll::PluginDll::open(dll)
            .map(|d| Box::new(d) as Box<dyn PluginLibrary>)
            .map_err(|e| e.to_string())
    }
}

/// The vJoy output modules' claims, read and written as the Auto Mapping Tool does
/// (`merge_claim_into_output`: the module file as it is now, plus the one output).
pub(crate) struct ProgramClaims;

impl ProgramClaims {
    fn world() -> Option<Arc<AppMapperWorld>> {
        claim_world()
    }
}

impl ClaimPort for ProgramClaims {
    fn claimed(&self, vjoy: u32, kind: Kind, id: u32) -> Option<bool> {
        let world = Self::world()?;
        let dest = world
            .output_modules()
            .into_iter()
            .find(|d| d.vjoy_id == vjoy)?;
        Some(dest.claim.ids(kind).contains(&id))
    }

    fn claim(&self, vjoy: u32, kind: Kind, id: u32) -> bool {
        let Some(world) = Self::world() else {
            return false;
        };
        let Some(dest) = world
            .output_modules()
            .into_iter()
            .find(|d| d.vjoy_id == vjoy)
        else {
            return false;
        };
        let mut merged: Claim = dest.claim.clone();
        let set = match kind {
            Kind::Button => &mut merged.buttons,
            Kind::Axis => &mut merged.axes,
            Kind::Hat => &mut merged.hats,
            Kind::Key => return false,
        };
        set.insert(id);
        merged.keys_chosen = false;
        world.write_claim(&dest, &merged)
    }
}

/// What the host does in the running program.
struct ProgramWorld {
    engine_address: usize,
    history: Option<Arc<History>>,
    notices: Arc<dyn NoticeHub>,
    profile: Arc<ProfileHost>,
    running: Arc<dyn Fn() -> bool + Send + Sync>,
    devices: Option<Arc<DeviceList>>,
}

impl HostWorld for ProgramWorld {
    fn switched(&self, id: &str, name: &str, on: bool) {
        let Some(history) = &self.history else {
            return;
        };
        let title = format!("Plugin {name} {}", if on { "enabled" } else { "disabled" });
        // Nothing to restore: the entry says what was done (01 S34).
        let _entry = history.record(
            "settings",
            &title,
            json!({"plugin": id, "name": name, "on": on}),
            Value::Null,
            Value::Null,
            "plugin",
        );
    }

    fn to_recycle_bin(&self, folder: &Path) -> Result<(), String> {
        let error = app_shim::file_move_to_trash(&folder.display().to_string());
        if error.is_empty() {
            Ok(())
        } else {
            Err(format!(
                "The plugin's folder could not go to the Recycle Bin: {error}"
            ))
        }
    }

    fn say(&self, text: &str) {
        self.notices.send(
            Notice::ShowNotification {
                title: "Plugins".to_owned(),
                text: text.to_owned(),
            },
            Origin::Rust,
        );
    }

    fn open_folder(&self, folder: &Path) {
        app_shim::open_local_folder(&folder.display().to_string());
    }

    fn open_window(&self, id: &str, _name: &str, qml: &Path) -> Result<(), String> {
        let bridge = gremlin_ui::plugin_bridge::new_address(id);
        if bridge == 0 {
            return Err("The plugin's window could not be made.".to_owned());
        }
        let mut errors = String::new();
        let opened = app_shim::engine_open_plugin_window(
            self.engine_address,
            &qml.display().to_string(),
            bridge,
            &format!("plugin-{id}"),
            &mut errors,
        );
        if !errors.is_empty() {
            ::log::warn!(target: "system", "Plugin {id}: its window: {errors}");
        }
        if opened {
            Ok(())
        } else {
            let _ = app_shim::object_delete_later(bridge);
            Err(if errors.is_empty() {
                "The plugin's window could not be opened.".to_owned()
            } else {
                errors
            })
        }
    }

    fn profile_running(&self) -> bool {
        (self.running)()
    }

    fn modes(&self) -> Value {
        let all = self.profile.mode_names();
        let current = self.profile.with_open(|m| m.first_mode());
        json!({"current": current, "all": all})
    }

    fn vjoy_devices(&self) -> Value {
        let list: Vec<Value> = self
            .devices
            .as_ref()
            .map(|d| d.vjoy_devices())
            .unwrap_or_default()
            .into_iter()
            .filter(|d| d.vjoy_id > 0)
            .map(|d| {
                json!({
                    "id": d.vjoy_id,
                    "buttons": d.button_count,
                    "axes": d.axes.len(),
                    "hats": d.hat_count,
                })
            })
            .collect();
        Value::Array(list)
    }

    fn device_name(&self, guid: &str) -> String {
        self.profile.device_name(guid, "")
    }

    fn vjoy_number(&self, guid: &str) -> Option<u32> {
        let wanted = guid.trim().trim_matches(|c| c == '{' || c == '}');
        self.devices
            .as_ref()?
            .vjoy_devices()
            .into_iter()
            .find(|d| d.guid.eq_ignore_ascii_case(wanted))
            .and_then(|d| u32::try_from(d.vjoy_id).ok())
            .filter(|n| *n > 0)
    }

    fn devices(&self) -> Value {
        // Every device the driver lists is plugged in now.
        let list: Vec<Value> = self.listed().iter().map(device_row).collect();
        Value::Array(list)
    }

    fn device_ids(&self, guid: &str) -> Option<(u16, u16)> {
        let wanted = guid.trim().trim_matches(|c| c == '{' || c == '}');
        self.listed()
            .into_iter()
            .find(|d| d.guid.eq_ignore_ascii_case(wanted))
            .and_then(|d| {
                Some((
                    u16::try_from(d.vendor_id).ok()?,
                    u16::try_from(d.product_id).ok()?,
                ))
            })
    }

    fn go_to_binding(&self, json: &str) {
        self.notices
            .send(Notice::GoToBinding(json.to_owned()), Origin::Rust);
    }

    fn event(&self, topic: &str, data: Value) {
        // S62: the events feed follows the hub.
        let topic = match topic {
            "pluginEnabled" => Topic::PluginEnabled,
            "pluginDisabled" => Topic::PluginDisabled,
            "pluginNotAnswering" => Topic::PluginNotAnswering,
            "pluginNotice" => Topic::PluginNotice,
            other => {
                ::log::debug!(target: "system", "Plugin event {other}: no such topic");
                return;
            }
        };
        crate::shell::ctl_calls::send_event(&*self.notices, topic, &data);
    }
}

impl ProgramWorld {
    fn listed(&self) -> Vec<crate::runtime::devices::DeviceInfo> {
        self.devices
            .as_ref()
            .map(|d| d.joystick_devices())
            .unwrap_or_default()
    }
}

/// One device for a plugin (`HostWorld::devices`): `{guid, name, vid, pid, plugged, isVjoy,
/// vjoyId?, buttons, axes, hats}`; `vjoyId` only for a vJoy device matched to its number
/// (the plugins' move check and vJoy twin handling read the counts, gripe list 2 item 12).
pub(crate) fn device_row(d: &crate::runtime::devices::DeviceInfo) -> Value {
    let mut row = json!({
        "guid": d.guid,
        "name": d.name,
        "vid": d.vendor_id,
        "pid": d.product_id,
        "plugged": true,
        "isVjoy": d.is_virtual(),
        "buttons": d.button_count,
        "axes": d.axes.len(),
        "hats": d.hat_count,
    });
    if d.is_virtual() && d.vjoy_id > 0 {
        row["vjoyId"] = json!(d.vjoy_id);
    }
    row
}

/// What the program gives the plugin host.
pub(crate) struct PluginParts {
    pub engine_address: usize,
    /// `<program folder>\plugins`.
    pub shipped: PathBuf,
    /// `<data folder>\plugins`.
    pub user: PathBuf,
    pub test_mode: bool,
    pub program_version: String,
    pub clock: Arc<dyn Clock>,
    pub history: Option<Arc<History>>,
    pub notices: Arc<dyn NoticeHub>,
    pub profile: Arc<ProfileHost>,
    pub running: Arc<dyn Fn() -> bool + Send + Sync>,
    pub devices: Option<Arc<DeviceList>>,
}

/// Makes the plugin host, installs its port for the QML types (before any QML loads), finds
/// the plugins and starts those that are on.
pub(crate) fn install(parts: PluginParts) -> Arc<PluginHost> {
    let history = parts.history.clone();
    let world = Arc::new(ProgramWorld {
        engine_address: parts.engine_address,
        history: parts.history,
        notices: Arc::clone(&parts.notices),
        profile: Arc::clone(&parts.profile),
        running: parts.running,
        devices: parts.devices,
    });
    let host = PluginHost::new(HostSetup {
        shipped: parts.shipped,
        user: parts.user,
        test_mode: parts.test_mode,
        program_version: parts.program_version,
        loader: Arc::new(DllLoader),
        clock: parts.clock,
        world,
    });
    // The writer for files outside our folders records into History (15 S27).
    super::files::install(&host, history);
    let layout = crate::program_key_layout::key_layout();
    let tables = Arc::new(std::sync::Mutex::new(KeyTables::new()));
    let applier = Arc::new(Applier::new(ApplyWorld {
        open: Arc::clone(&parts.profile) as Arc<dyn OpenProfile>,
        claims: Arc::new(ProgramClaims),
        key_name: Arc::new(move |scan, extended| {
            lock(&tables)
                .key_from_code(&*layout, u32::from(scan), extended)
                .map(|k| k.name().to_owned())
                .unwrap_or_else(|_| format!("Scan code {scan}"))
        }),
        current_mode: Arc::new(|| None),
        pane_dirty: Arc::new(plugins_port::pane_has_changes),
    }));
    plugins_port::install(Arc::new(PortImpl {
        host: Arc::clone(&host),
        applier: Arc::clone(&applier),
    }));
    // A plugin's window follows the open profile; another profile drops the old Undo steps.
    // Queued: the handler asks for the open profile, so it never runs inside a lend of it.
    let weak: Weak<Applier> = Arc::downgrade(&applier);
    let _subscription = parts.notices.subscribe(
        Topic::ProfileChanged,
        Delivery::Queued,
        Arc::new(move |_| {
            if let Some(applier) = weak.upgrade() {
                applier.forget_other_profiles();
            }
            plugins_port::tell(PortEvent::ProfileChanged);
        }),
    );
    host.start();
    host
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::runtime::devices::DeviceInfo;

    fn info(vid: u32, pid: u32, vjoy_id: i32) -> DeviceInfo {
        DeviceInfo {
            guid: "G".to_owned(),
            name: "Dev".to_owned(),
            vendor_id: vid,
            product_id: pid,
            axes: vec![1, 2, 3],
            axis_lookup: Vec::new(),
            button_count: 32,
            hat_count: 1,
            vjoy_id,
        }
    }

    /// Gripe list 2 item 12: a plugin's device list says which device is vJoy, its vJoy
    /// number and its counts. Fails on the old code: the rows had only guid, name, vid, pid
    /// and plugged.
    #[test]
    fn a_device_row_has_vjoy_and_its_counts() {
        let vjoy = device_row(&info(0x1234, 0xBEAD, 2));
        assert_eq!(vjoy["isVjoy"], true);
        assert_eq!(vjoy["vjoyId"], 2);
        assert_eq!(
            (
                vjoy["buttons"].clone(),
                vjoy["axes"].clone(),
                vjoy["hats"].clone()
            ),
            (json!(32), json!(3), json!(1))
        );
        let unmatched = device_row(&info(0x1234, 0xBEAD, -1));
        assert!(unmatched.get("vjoyId").is_none());
        let stick = device_row(&info(0x231D, 0x0136, -1));
        assert_eq!(stick["isVjoy"], false);
        assert!(stick.get("vjoyId").is_none());
        assert_eq!(stick["vid"], 0x231D);
        assert_eq!(stick["plugged"], true);
    }
}
