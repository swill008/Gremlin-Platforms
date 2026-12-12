// SPDX-License-Identifier: GPL-3.0-only

//! J3: the Device Library's owners over the running program (feature `qt`), built once: the
//! module store's port set ([`LibraryStore`], over [`ProgramOutside`]: the device list, the
//! open profile, the device names, the Output module and the Logical Device / OSC files),
//! the Library's owner ([`LibraryHost`]), and the owners the Device Library window and
//! Export / Import Device read and write through ([`AppLibraryOwners`], [`AppPackOwners`]).
//! The same `LibraryHost` is what History restores a Library entry into
//! ([`crate::program_history::bind`]).

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, Weak};

use gremlin_core::activity_log::{self, ActivityLog};
use gremlin_core::clock::Clock;
use gremlin_core::config::Config;
use gremlin_core::device_pack::{LiveDevice, NoWorld, OscIdent, PackWorld};
use gremlin_core::device_zip::{OscResolved, WireEnv};
use gremlin_core::event::InputType;
use gremlin_core::library::DiskFs;
use gremlin_core::library_profiles::ProfileHistory;
use gremlin_core::modules::{guid_key, DeviceContext, Kind};
use gremlin_core::notices::{Notice, NoticeHub, Origin, Topic};
use gremlin_core::owners::Doc;
use gremlin_core::store_host::StoreHost;
use gremlin_ui::backends::device_pack::Changed;
use serde_json::Value;

use crate::library_host::{HistorySteps, LibraryHost};
use crate::library_owners::{AppLibraryOwners, LibraryOs};
use crate::library_store::{EnvOf, LibraryStore, Moment, Outside, OutsideDevice};
use crate::pack_owners::{AppPackOwners, PackOs};
use crate::profile_host::{AppProfileFiles, ProfileHost};
use crate::program_history::{key_label, ProgramHistory};
use crate::runtime::devices::DeviceList;
use crate::test_mode::Engine;
use crate::xbox_wiring::{xbox_driver_problem, Desktop};
use gremlin_drivers::xbox_output::XboxOutput;

/// The Logical Device and OSC files' side of the packs (`PackWorld`): nothing is found and no
/// input can be made until the program owns those rows; the driver checks and the key names
/// are the program's.
// TEMP (TMP-310): removed at J3 (the Logical Device's and OSC's rows owners are built in the
// program: `logical_*` and `osc_*` then read and change them)
pub(crate) struct ProgramWorld {
    engine: Weak<Engine>,
    bus: Arc<dyn XboxOutput>,
    driver_file: PathBuf,
}

impl ProgramWorld {
    pub(crate) fn new(engine: &Arc<Engine>, bus: Arc<dyn XboxOutput>) -> Self {
        Self {
            engine: Arc::downgrade(engine),
            bus,
            driver_file: crate::xbox_wiring::AppXboxWorld::default_driver_file(),
        }
    }
}

impl PackWorld for ProgramWorld {
    fn logical_by_uid(&self, uid: &str) -> bool {
        NoWorld.logical_by_uid(uid)
    }
    fn logical_exists(&self, kind: InputType, number: i64) -> bool {
        NoWorld.logical_exists(kind, number)
    }
    fn logical_create(
        &self,
        kind: InputType,
        number: i64,
        uid: Option<&str>,
    ) -> Result<(String, i64), String> {
        NoWorld.logical_create(kind, number, uid)
    }
    fn logical_remove(&self, uid: &str) {
        NoWorld.logical_remove(uid);
    }
    fn logical_save(&self) -> Result<(), String> {
        NoWorld.logical_save()
    }
    fn osc_resolve(
        &self,
        uid: Option<&str>,
        kind: InputType,
        number: i64,
    ) -> (Option<OscIdent>, Option<String>) {
        NoWorld.osc_resolve(uid, kind, number)
    }
    fn osc_create(&self, row: &Doc) -> Option<String> {
        NoWorld.osc_create(row)
    }
    fn osc_save(&self) -> Result<(), String> {
        NoWorld.osc_save()
    }
    fn logical_ident_of_uid(&self, uid: &str) -> Option<(InputType, i64)> {
        NoWorld.logical_ident_of_uid(uid)
    }
    fn logical_delete(&self, kind: InputType, number: i64) {
        NoWorld.logical_delete(kind, number);
    }
    fn osc_row_of_uid(&self, uid: &str) -> Option<(OscIdent, String)> {
        NoWorld.osc_row_of_uid(uid)
    }
    fn osc_delete(&self, uid: &str) {
        NoWorld.osc_delete(uid);
    }
    fn vjoy_driver_problem(&self) -> (String, String) {
        (String::new(), String::new())
    }
    /// `output.vjoy_exists(n)`: the vJoy device is set up in the driver.
    fn vjoy_exists(&self, number: i64) -> bool {
        self.engine
            .upgrade()
            .is_some_and(|engine| engine.vjoy_device_ids().contains(&number))
    }
    fn xbox_driver_problem(&self) -> (String, String) {
        xbox_driver_problem(&*self.bus, &self.driver_file)
    }
    fn key_label(&self, ident: &str) -> String {
        key_label(ident)
    }
}

/// What the wires read outside the profile: the vJoy output modules' claims are the
/// program's; the Logical Device and OSC rows have no owner yet (TMP-310).
// TEMP (TMP-310): removed at J3 (see `ProgramWorld`)
struct ProgramWires {
    engine: Weak<Engine>,
}

impl WireEnv for ProgramWires {
    fn vjoy_module_name(&self, vjoy: i64) -> String {
        let Some(engine) = self.engine.upgrade() else {
            return String::new();
        };
        u32::try_from(vjoy)
            .map(|id| engine.output_module().vjoy_module_name(id))
            .unwrap_or_default()
    }
    fn vjoy_allows(&self, vjoy: i64, kind: &str, number: i64) -> bool {
        let Some(engine) = self.engine.upgrade() else {
            return false;
        };
        let kind = match kind {
            "axis" => Kind::Axis,
            "button" => Kind::Button,
            "hat" => Kind::Hat,
            _ => return false,
        };
        match (u32::try_from(vjoy), u32::try_from(number)) {
            (Ok(vjoy), Ok(number)) => engine.output_module().vjoy_allows(vjoy, kind, number),
            _ => false,
        }
    }
    fn logical_uid_of(&self, _kind: &str, _number: i64) -> Option<String> {
        None
    }
    fn osc_resolve(&self, _uid: Option<&str>, _kind: &str, _number: i64) -> OscResolved {
        OscResolved {
            ident: None,
            uid: None,
        }
    }
    fn osc_rows(&self) -> Vec<Value> {
        Vec::new()
    }
}

/// What the module store reads from the rest of the program.
pub(crate) struct ProgramOutside {
    engine: Weak<Engine>,
    devices: Arc<DeviceList>,
    profile: Arc<ProfileHost>,
    version: String,
    clock: Arc<dyn Clock>,
    world: ProgramWorld,
    wires: ProgramWires,
}

impl ProgramOutside {
    pub(crate) fn new(
        engine: &Arc<Engine>,
        devices: Arc<DeviceList>,
        profile: Arc<ProfileHost>,
        version: String,
        clock: Arc<dyn Clock>,
    ) -> Self {
        Self {
            engine: Arc::downgrade(engine),
            devices,
            profile,
            version,
            clock,
            world: ProgramWorld::new(engine, engine.xbox_bus()),
            wires: ProgramWires {
                engine: Arc::downgrade(engine),
            },
        }
    }

    fn live_of(info: &crate::runtime::devices::DeviceInfo) -> OutsideDevice {
        OutsideDevice {
            name: info.name.clone(),
            live: LiveDevice {
                guid: info.guid.clone(),
                button_count: i64::from(info.button_count),
                hat_count: i64::from(info.hat_count),
                axis_count: i64::try_from(info.axes.len()).unwrap_or(0),
                axis_indices: info.axes.iter().map(|a| i64::from(*a)).collect(),
                is_virtual: info.is_virtual(),
                vjoy_id: i64::from(info.vjoy_id),
            },
        }
    }
}

impl Outside for ProgramOutside {
    fn devices(&self) -> DeviceContext {
        self.engine
            .upgrade()
            .map(|e| e.device_context())
            .unwrap_or_default()
    }

    /// `physical_devices()` then `vjoy_devices()`.
    fn live(&self) -> Vec<OutsideDevice> {
        self.devices
            .physical_devices()
            .iter()
            .chain(self.devices.vjoy_devices().iter())
            .map(Self::live_of)
            .collect()
    }

    /// `current_profile.device_database.devices`: (name, id).
    fn profile_devices(&self) -> Vec<(String, String)> {
        self.profile.with_open(|model| {
            model
                .document()
                .devices
                .iter()
                .map(|d| (d.device_name.clone(), d.device_id.clone()))
                .collect()
        })
    }

    /// `device_aliases.display_name(guid, default)`.
    fn alias(&self, guid: &str, default: &str) -> String {
        if guid.trim().is_empty() {
            return default.to_owned();
        }
        let key = guid_key(guid);
        self.devices_context()
            .aliases
            .iter()
            .find(|(k, _)| guid_key(k) == key)
            .map(|(_, alias)| alias.trim().to_owned())
            .filter(|alias| !alias.is_empty())
            .unwrap_or_else(|| default.to_owned())
    }

    // TEMP (TMP-311): removed at J3 (the device names' owner, `DeviceAliases` over an
    // `AliasPort`, is built in the program)
    fn set_alias(&self, _guid: &str, _name: &str) -> String {
        "A device's name cannot be changed here yet.".to_owned()
    }

    /// `output.vjoy_allows`.
    fn vjoy_allows(&self, vjoy: i64, kind: &str, number: i64) -> bool {
        WireEnv::vjoy_allows(&self.wires, vjoy, kind, number)
    }

    fn world(&self) -> &dyn PackWorld {
        &self.world
    }

    fn wire(&self) -> &dyn WireEnv {
        &self.wires
    }

    /// `_reload_internal(path)`: the Logical Device and OSC read their file again.
    // TEMP (TMP-310): removed at J3 (the Logical Device's and OSC's rows owners)
    fn reload_internal(&self, _path: &Path) {}

    fn code_version(&self) -> String {
        self.version.clone()
    }

    fn now_iso(&self) -> String {
        let m = self.moment();
        format!(
            "{:04}-{:02}-{:02}T{:02}:{:02}:{:02}",
            m.year, m.month, m.day, m.hour, m.minute, m.second
        )
    }

    /// `datetime.now()`, local time.
    fn moment(&self) -> Moment {
        let now = self
            .clock
            .now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| i64::try_from(d.as_secs()).unwrap_or(0));
        let offset = gremlin_os_win::process_paths::local_offset(now).map_or(0, i64::from);
        let local = now + offset;
        let (year, month, day) = civil_from_days(local.div_euclid(86_400));
        let secs = local.rem_euclid(86_400);
        Moment {
            year,
            month,
            day,
            hour: u32::try_from(secs / 3600).unwrap_or(0),
            minute: u32::try_from(secs % 3600 / 60).unwrap_or(0),
            second: u32::try_from(secs % 60).unwrap_or(0),
        }
    }
}

impl ProgramOutside {
    fn devices_context(&self) -> DeviceContext {
        Outside::devices(self)
    }
}

/// The calendar date of a day number counted from 1970-01-01 (Howard Hinnant's
/// `civil_from_days`).
fn civil_from_days(days: i64) -> (i32, u32, u32) {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let year = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = if month <= 2 { year + 1 } else { year };
    (
        i32::try_from(year).unwrap_or(0),
        u32::try_from(month).unwrap_or(1),
        u32::try_from(day).unwrap_or(1),
    )
}

/// What only the running program does for the Device Library window.
pub(crate) struct ProgramLibraryOs {
    engine: Weak<Engine>,
    splits: Mutex<std::collections::HashMap<String, f64>>,
}

impl LibraryOs for ProgramLibraryOs {
    // TEMP (TMP-311): removed at J3 (`device_forget::forget_device` over a `ForgetPort`)
    fn forget(&self, name: &str, guid: &str) {
        log::error!(
            target: "system",
            "TODO (TMP-311): Forget {name} ({guid}) has no owner in the program yet"
        );
    }

    fn vjoy_ids(&self) -> Vec<i64> {
        self.engine
            .upgrade()
            .map(|e| e.vjoy_device_ids())
            .unwrap_or_default()
    }

    // TEMP (TMP-311): removed at J3 (the window placement store, MAIN-HOSTS' `AppPlacement`)
    fn split_ratio(&self, name: &str, default: f64) -> f64 {
        self.splits
            .lock()
            .ok()
            .and_then(|splits| splits.get(name).copied())
            .unwrap_or(default)
    }

    fn save_split(&self, name: &str, value: f64) {
        if let Ok(mut splits) = self.splits.lock() {
            splits.insert(name.to_owned(), value);
        }
    }

    // TEMP (TMP-311): removed at J3 (J2W8-LIB-MOVE: the Library's owner moves its folder)
    fn move_folder(&self, _target: &str) -> Result<(), (String, String)> {
        Err((
            "OSError".to_owned(),
            "The Device Library's folder cannot be moved here yet.".to_owned(),
        ))
    }
}

/// What only the running program does for Export / Import Device.
pub(crate) struct ProgramPackOs {
    notices: Arc<dyn NoticeHub>,
    activity: Arc<ActivityLog>,
    desktop: Arc<dyn Desktop>,
}

/// The activity log's window name for a pack's writes (`device_pack.WHO`).
const PACK_WHO: &str = "Export / Import Device";

impl PackOs for ProgramPackOs {
    // TEMP (TMP-312): removed at J3 (`hardware_profile._autosave`'s owner)
    fn autosave(&self, _name: &str, _guid: &str, _label: &str) -> String {
        "The automatic copy cannot be made here yet.".to_owned()
    }

    fn show_folder(&self, folder_url: &str) {
        self.desktop.open_url(folder_url);
    }

    /// `configChanged` and `profileChanged` after an import; a Restore Import adds the
    /// Logical Device's and OSC's when rows went.
    fn announce(&self, changed: Changed) {
        if let Changed::Undone { logical, osc } = changed {
            if logical {
                self.notices
                    .send(Notice::Plain(Topic::LogicalDeviceModified), Origin::Rust);
            }
            if osc {
                self.notices
                    .send(Notice::Plain(Topic::OscDeviceModified), Origin::Rust);
            }
        }
        for topic in [Topic::ConfigChanged, Topic::ProfileChanged] {
            self.notices.send(Notice::Plain(topic), Origin::Rust);
        }
    }

    fn trace_save(&self, function: &str, path: &Path, result: &str) {
        self.activity.push(activity_log::line(
            "SAVE",
            PACK_WHO,
            function,
            &activity_log::shown_path(path),
            result,
        ));
    }
}

/// The owners the Device Library window and Export / Import Device read through.
pub(crate) struct ProgramLibrary {
    #[cfg_attr(not(test), allow(dead_code, reason = "the tests read it"))]
    pub(crate) store: Arc<LibraryStore>,
    pub(crate) host: Arc<LibraryHost>,
    /// The Device Library window's owners (each window's model is made over them).
    pub(crate) library_owners: Arc<AppLibraryOwners>,
    /// Export / Import Device's owners.
    pub(crate) pack_owners: Arc<AppPackOwners>,
}

/// The Device Library window's owners, kept for the window's model factory: each window's
/// `DeviceLibraryModel` is made over them (`device_library::new_model`).
static LIBRARY_OWNERS: std::sync::OnceLock<Arc<AppLibraryOwners>> = std::sync::OnceLock::new();

/// Keeps the program's Library owners (once).
pub(crate) fn publish(library: &ProgramLibrary) {
    let _ = LIBRARY_OWNERS.set(Arc::clone(&library.library_owners));
}

/// The owners a new `DeviceLibraryModel` is made over; None before the program installed them.
// TEMP (TMP-314): removed at J3 (the model factory's DeviceLibraryModel maker calls it)
#[allow(dead_code, reason = "the model factory calls it (TMP-314)")]
pub(crate) fn library_owners() -> Option<Arc<AppLibraryOwners>> {
    LIBRARY_OWNERS.get().cloned()
}

/// What the Library is built over.
pub(crate) struct LibraryParts<'a> {
    pub(crate) engine: &'a Arc<Engine>,
    pub(crate) devices: Arc<DeviceList>,
    pub(crate) profile: Arc<ProfileHost>,
    pub(crate) store_host: Arc<StoreHost>,
    pub(crate) history: &'a ProgramHistory,
    pub(crate) notices: Arc<dyn NoticeHub>,
    pub(crate) activity: Arc<ActivityLog>,
    pub(crate) record: Arc<dyn ProfileHistory>,
    pub(crate) desktop: Arc<dyn Desktop>,
    pub(crate) clock: Arc<dyn Clock>,
    pub(crate) config: &'a Arc<Config>,
    pub(crate) folders: &'a gremlin_core::data_folder::DataFolders,
    /// The program's own folder (pictures it ships).
    pub(crate) install_root: PathBuf,
    pub(crate) version: String,
    /// The modules folder (the module store's).
    pub(crate) modules: PathBuf,
}

/// Builds the Device Library's owners over the program's.
pub(crate) fn build(parts: LibraryParts<'_>) -> ProgramLibrary {
    let outside = Arc::new(ProgramOutside::new(
        parts.engine,
        parts.devices,
        Arc::clone(&parts.profile),
        parts.version,
        Arc::clone(&parts.clock),
    ));
    let store = Arc::new(LibraryStore::new(
        parts.modules.clone(),
        parts.store_host,
        outside,
    ));
    let library_dir = parts.folders.library_dir();
    let history = Arc::clone(&parts.history.history);
    let host = Arc::new(LibraryHost::new(
        Box::new(DiskFs::new(library_dir.clone())),
        Box::new(EnvOf(Arc::clone(&store))),
        Arc::clone(&parts.clock),
        Arc::clone(&parts.profile),
        Arc::new(AppProfileFiles::new(
            parts.folders.profiles_dir(),
            Vec::new(),
            Arc::clone(&parts.clock),
        )),
        parts.record,
        Arc::new(HistorySteps::new(Arc::clone(&history))),
        Some(&history),
    ));
    // `device_library._photo_cache()`.
    let photo_cache = std::env::temp_dir()
        .join("Gremlin Platforms")
        .join("device library photos");
    let library_owners = Arc::new(AppLibraryOwners::new(
        Arc::clone(&host),
        Arc::clone(&store),
        history,
        Arc::clone(&parts.clock),
        parts.modules.clone(),
        library_dir,
        photo_cache,
        Arc::new(ProgramLibraryOs {
            engine: Arc::downgrade(parts.engine),
            splits: Mutex::default(),
        }),
    ));
    let pack_owners = Arc::new(AppPackOwners::new(
        Arc::clone(&store),
        parts.profile,
        parts.modules,
        parts.folders.export_dir(),
        parts.install_root,
        Arc::new(ProgramPackOs {
            notices: parts.notices,
            activity: parts.activity,
            desktop: parts.desktop,
        }),
    ));
    let _ = parts.config;
    ProgramLibrary {
        store,
        host,
        library_owners,
        pack_owners,
    }
}

#[cfg(test)]
mod tests;
