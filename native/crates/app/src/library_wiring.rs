// SPDX-License-Identifier: GPL-3.0-only

//! The Device Library's owners over the running program (feature `qt`), built once: the
//! module store's port set ([`LibraryStore`], over [`ProgramOutside`]: the device list, the
//! open profile, the device names, the Output module and the Logical Device / OSC files),
//! the Library's owner ([`LibraryHost`]), and the owners the Device Library window and
//! Export / Import Device read and write through ([`AppLibraryOwners`], [`AppPackOwners`]).
//! The same `LibraryHost` is what History restores a Library entry into
//! ([`crate::program_history::bind`]).

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, Weak};

use gremlin_core::action_library::FolderMove;
use gremlin_core::activity_log::{self, ActivityLog};
use gremlin_core::clock::Clock;
use gremlin_core::config::Config;
use gremlin_core::data_folder::action_library_dir;
use gremlin_core::device_aliases::DeviceAliases;
use gremlin_core::device_forget::{self, ForgetPort, Key};
use gremlin_core::device_pack::{LiveDevice, OscIdent, PackImport, PackWorld};
use gremlin_core::device_zip::{OscResolved, OscTargetInfo, WireEnv};
use gremlin_core::event::InputType;
use gremlin_core::fingerprint::plain_slug;
use gremlin_core::history::{History, HistoryHost};
use gremlin_core::library::{DiskFs, LibraryRoot, MoveError};
use gremlin_core::library_profiles::ProfileHistory;
use gremlin_core::logical_rows::{Ident, Ref as LogicalRef};
use gremlin_core::modules::{DeviceContext, Kind};
use gremlin_core::notices::{Notice, NoticeHub, Origin, Topic};
use gremlin_core::osc_rows::SETTING_KEYS;
use gremlin_core::owners::{Doc, OscFilesOwner};
use gremlin_core::store_host::StoreHost;
use gremlin_core::sync::lock;
use gremlin_ui::backends::device_pack::Changed;
use gremlin_ui::backends::hidhide::{PlacementSplits, SplitShares};
use gremlin_ui::window_placement::BackendStore;
use serde_json::{json, Map, Value};

use crate::history_host::{json_of, setting_from_json, AppHistoryHost};
use crate::library_host::{HistorySteps, LibraryHost, StoreWorld};
use crate::library_owners::{AppLibraryOwners, LibraryOs};
use crate::library_store::{EnvOf, LibraryStore, Moment, Outside, OutsideDevice};
use crate::pack_owners::{AppPackOwners, PackOs};
use crate::profile_host::{AppProfileFiles, ProfileHost};
use crate::program_history::{key_label, ProgramHistory};
use crate::program_owners::ProgramOwners;
use crate::runtime::devices::DeviceList;
use crate::test_mode::Engine;
use crate::tool_hosts::placement::AppPlacement;
use crate::xbox_wiring::{xbox_driver_problem, Desktop};
use gremlin_drivers::xbox_output::XboxOutput;

/// The packs' world (`PackWorld`): the program's one Logical Device and OSC rows, the vJoy and
/// Xbox driver checks and the key names.
pub(crate) struct ProgramWorld {
    engine: Weak<Engine>,
    bus: Arc<dyn XboxOutput>,
    driver_file: PathBuf,
    owners: Arc<ProgramOwners>,
    /// OSC's module file owner: the Send OSC targets.
    osc_files: Arc<dyn OscFilesOwner>,
}

impl ProgramWorld {
    /// Writes OSC's targets; `Err`: why not, in the words shown.
    fn write_osc_targets(&self, all: &[Doc]) -> Result<(), String> {
        match self.osc_files.write_targets(all, PACK_WHO) {
            Ok(true) => Ok(()),
            Ok(false) => Err("OSC's file couldn't be saved.".into()),
            Err(error) => Err(format!("OSC's file couldn't be saved: {error}")),
        }
    }

    pub(crate) fn new(
        engine: &Arc<Engine>,
        bus: Arc<dyn XboxOutput>,
        owners: Arc<ProgramOwners>,
        osc_files: Arc<dyn OscFilesOwner>,
    ) -> Self {
        Self {
            engine: Arc::downgrade(engine),
            bus,
            driver_file: crate::xbox_wiring::AppXboxWorld::default_driver_file(),
            owners,
            osc_files,
        }
    }
}

/// The vJoy driver's problem words (06 S55) for the installed version ("" = not installed).
fn vjoy_problem_of(installed_version: &str) -> (String, String) {
    if installed_version.is_empty() {
        (
            "vJoy isn't installed or isn't running.".to_owned(),
            "Install vJoy, then restart the program.".to_owned(),
        )
    } else {
        (String::new(), String::new())
    }
}

/// An OSC input's type word and number, as the packs hold them.
fn osc_ident(kind: InputType, id: i64) -> OscIdent {
    (kind.name().to_owned(), id)
}

/// OSC's Send OSC targets as its file holds them (none when it can't be read).
fn osc_targets(files: &dyn OscFilesOwner) -> Vec<Doc> {
    files.read_targets().unwrap_or_else(|error| {
        log::error!(target: "system", "OSC's targets could not be read: {error}");
        Vec::new()
    })
}

/// A target's text value, trimmed ("" when it has none).
fn target_text<'a>(target: &'a Doc, key: &str) -> &'a str {
    target
        .get(key)
        .and_then(Value::as_str)
        .unwrap_or_default()
        .trim()
}

/// `osc_persist.resolve_osc_reference(uid, kind, number)`: a uid wins (one OSC's file lacks is
/// missing, never re-targeted by number); no uid, the type and number.
fn resolve_osc(
    owners: &ProgramOwners,
    uid: Option<&str>,
    kind: InputType,
    number: i64,
) -> (Option<OscIdent>, Option<String>) {
    if let Some(uid) = uid.filter(|u| !u.is_empty()) {
        return (
            owners
                .osc
                .identifier_of_uid(uid)
                .map(|(kind, id)| osc_ident(kind, id)),
            Some(uid.to_owned()),
        );
    }
    match owners.osc.by_number(kind, number) {
        Some(row) => (
            Some(osc_ident(row.input_type, row.input_id)),
            row.uid_text().map(str::to_owned),
        ),
        None => (None, None),
    }
}

impl PackWorld for ProgramWorld {
    fn logical_by_uid(&self, uid: &str) -> bool {
        self.owners.logical.by_uid(uid).is_some()
    }
    fn logical_exists(&self, kind: InputType, number: i64) -> bool {
        self.owners
            .logical
            .exists(LogicalRef::Ident(Ident::new(kind, number)))
    }
    /// `LogicalDevice().create(kind, input_id=number, uid=uid)`: (its uid, its number).
    fn logical_create(
        &self,
        kind: InputType,
        number: i64,
        uid: Option<&str>,
    ) -> Result<(String, i64), String> {
        self.owners
            .logical
            .edit(|rows| rows.create(kind, Some(number), None, "", "", uid))
            .map(|row| (row.uid, row.id))
            .map_err(|error| format!("{error:?}"))
    }
    fn logical_remove(&self, uid: &str) {
        self.owners.logical.edit(|rows| {
            if let Some(row) = rows.by_uid(uid).cloned() {
                let _ = rows.delete(LogicalRef::Ident(row.ident()));
            }
        });
    }
    fn logical_save(&self) -> Result<(), String> {
        self.owners.logical.save(PACK_WHO).map(|_| ()).map_err(|error| {
            // The exact cause goes to the log; the Device Pack's note gets the plain sentence.
            log::error!(target: "system", "Device Pack: the Logical Device file could not be saved: {error}");
            gremlin_core::stores::last_write_failure_notice_closed()
        })
    }
    /// `osc_persist.resolve_osc_reference(uid, kind, number)`: a uid wins (one the file lacks
    /// is missing, never re-targeted by number); no uid, the type and number.
    fn osc_resolve(
        &self,
        uid: Option<&str>,
        kind: InputType,
        number: i64,
    ) -> (Option<OscIdent>, Option<String>) {
        resolve_osc(&self.owners, uid, kind, number)
    }
    /// `_create_osc_row(row)`: the new row's uid; `None` when it can't be made (no address,
    /// or the address is taken).
    fn osc_create(&self, row: &Doc) -> Option<String> {
        let text = |key: &str| match row.get(key) {
            Some(Value::String(s)) => s.clone(),
            Some(Value::Null) | None => String::new(),
            Some(other) => other.to_string(),
        };
        let kind = match text("type").as_str() {
            "" => InputType::JoystickButton,
            word => InputType::from_name(word).ok()?,
        };
        let settings: Doc = SETTING_KEYS
            .iter()
            .filter_map(|key| Some(((*key).to_owned(), row.get(*key)?.clone())))
            .collect();
        let uid = text("uid");
        let id = row.get("id").and_then(Value::as_i64);
        self.owners
            .osc
            .with_rows(|rows| {
                rows.create(
                    kind,
                    &text("label"),
                    (!uid.is_empty()).then_some(uid.as_str()),
                    id,
                    &settings,
                )
            })
            .ok()
            .and_then(|made| made.uid_text().map(str::to_owned))
    }
    /// OSC's file after an import or a Restore Import changed its rows. The rows changed
    /// whether or not the file took them, so OSC's page, the listening and the open profile's
    /// OSC inputs are told either way.
    fn osc_save(&self) -> Result<(), String> {
        let saved = self.owners.osc.save(PACK_WHO).map(|_| ()).map_err(|error| {
            // The exact cause goes to the log; the Device Pack's note gets the plain sentence.
            log::error!(target: "system", "Device Pack: the OSC file could not be saved: {error}");
            gremlin_core::stores::last_write_failure_notice_closed()
        });
        self.owners.osc.emit_modified();
        saved
    }
    fn logical_ident_of_uid(&self, uid: &str) -> Option<(InputType, i64)> {
        self.owners
            .logical
            .identifier_of_uid(uid)
            .map(|ident| (ident.kind, ident.id))
    }
    fn logical_delete(&self, kind: InputType, number: i64) {
        self.owners.logical.edit(|rows| {
            let _ = rows.delete(LogicalRef::Ident(Ident::new(kind, number)));
        });
    }
    fn osc_row_of_uid(&self, uid: &str) -> Option<(OscIdent, String)> {
        self.owners
            .osc
            .by_uid(uid)
            .map(|row| (osc_ident(row.input_type, row.input_id), row.label))
    }
    fn osc_delete(&self, uid: &str) {
        let _ = self.owners.osc.delete(uid);
    }
    fn osc_targets(&self) -> Vec<Doc> {
        osc_targets(&*self.osc_files)
    }
    /// Adds a Send OSC target (`id`, `name`, `host`, `port`) after the ones here and saves
    /// OSC's file.
    fn osc_target_add(&self, target: &Doc) -> Result<(), String> {
        let mut all = self.osc_files.read_targets().map_err(|e| e.to_string())?;
        all.push(
            ["id", "name", "host", "port"]
                .into_iter()
                .filter_map(|key| Some((key.to_owned(), target.get(key)?.clone())))
                .collect(),
        );
        self.write_osc_targets(&all)
    }
    fn osc_target_remove(&self, id: &str) {
        let mut all = osc_targets(&*self.osc_files);
        let before = all.len();
        all.retain(|t| target_text(t, "id") != id.trim());
        if all.len() != before {
            if let Err(error) = self.write_osc_targets(&all) {
                log::error!(target: "system", "{error}");
            }
        }
    }
    /// `output.vjoy_driver_problem` (06 S55): nothing when vJoy is installed; else what is
    /// wrong and what to do. Read from the same driver version the Drivers window reads.
    fn vjoy_driver_problem(&self) -> (String, String) {
        let installed = gremlin_helper::drivers::installed_version(
            "vjoy",
            &gremlin_helper::drivers::WindowsRegistry,
            "",
        );
        vjoy_problem_of(&installed)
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

/// What the wires read outside the profile: the vJoy output modules' claims and the program's
/// Logical Device and OSC rows.
pub(crate) struct ProgramWires {
    engine: Weak<Engine>,
    owners: Arc<ProgramOwners>,
    /// OSC's module file owner (`osc_device_file.read_targets()`), for the Send OSC names.
    osc_files: Arc<dyn OscFilesOwner>,
}

impl ProgramWires {
    pub(crate) fn new(
        engine: &Arc<Engine>,
        owners: Arc<ProgramOwners>,
        osc_files: Arc<dyn OscFilesOwner>,
    ) -> Self {
        Self {
            engine: Arc::downgrade(engine),
            owners,
            osc_files,
        }
    }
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
    fn logical_uid_of(&self, kind: &str, number: i64) -> Option<String> {
        self.owners
            .logical
            .uid_of(InputType::from_name(kind).ok()?, number)
    }
    fn osc_resolve(&self, uid: Option<&str>, kind: &str, number: i64) -> OscResolved {
        let (ident, uid) = match InputType::from_name(kind) {
            Ok(kind) => resolve_osc(&self.owners, uid, kind, number),
            Err(_) => (None, None),
        };
        OscResolved { ident, uid }
    }
    /// `osc_rows().to_dict()["inputs"]`.
    fn osc_rows(&self) -> Vec<Value> {
        match self.owners.osc.to_dict().get("inputs") {
            Some(Value::Array(rows)) => rows.clone(),
            _ => Vec::new(),
        }
    }
    fn logical_identifier_of_uid(&self, uid: &str) -> Option<(String, i64)> {
        self.owners
            .logical
            .identifier_of_uid(uid)
            .map(|ident| (ident.kind.name().to_owned(), ident.id))
    }
    /// The name of the OSC target with this id, from OSC's file (none when unreadable or
    /// not listed).
    fn osc_target_name(&self, id: &str) -> Option<String> {
        self.osc_target(id).map(|target| target.name)
    }
    /// The OSC target with this id, whole: what an export writes of it.
    fn osc_target(&self, id: &str) -> Option<OscTargetInfo> {
        let found = osc_targets(&*self.osc_files)
            .into_iter()
            .find(|target| target_text(target, "id") == id)?;
        Some(OscTargetInfo {
            id: id.to_owned(),
            name: target_text(&found, "name").to_owned(),
            host: target_text(&found, "host").to_owned(),
            port: found
                .get("port")
                .and_then(Value::as_i64)
                .unwrap_or_default(),
        })
    }
    /// The program's one keyboard layout (macro key steps, keyboard conditions).
    fn key_layout(&self) -> Option<&dyn gremlin_core::keys::KeyLayout> {
        Some(&*self.owners.key_layout)
    }
}

/// What the module store reads from the rest of the program.
pub(crate) struct ProgramOutside {
    engine: Weak<Engine>,
    devices: Arc<DeviceList>,
    profile: Arc<ProfileHost>,
    version: String,
    clock: Arc<dyn Clock>,
    aliases: Arc<DeviceAliases>,
    /// Which controls a device has, plugged in or not (03 S151).
    controls: Arc<crate::known_controls::DeviceControls>,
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
        aliases: Arc<DeviceAliases>,
        wires: ProgramWires,
    ) -> Self {
        Self {
            engine: Arc::downgrade(engine),
            controls: engine.device_controls(Arc::clone(&devices)),
            devices,
            profile,
            version,
            clock,
            aliases,
            world: ProgramWorld::new(
                engine,
                engine.xbox_bus(),
                Arc::clone(&wires.owners),
                Arc::clone(&wires.osc_files),
            ),
            wires,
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

    fn known_controls(
        &self,
        guid: &str,
        name: &str,
    ) -> Option<gremlin_core::modules::KnownControls> {
        self.controls.of(guid, name)
    }

    /// `current_profile.device_database.devices`: (name, id). Asked from inside a lend of the
    /// open profile too (Export Device's plan, Import's target match), so it goes through the
    /// owner's lend-aware read, never a second lock (F-EXPORTHANG).
    fn profile_devices(&self) -> Vec<(String, String)> {
        self.profile.profile_devices()
    }

    /// The one naming rule over the open profile's owner ([`ProfileHost::device_name`]): asked
    /// from inside a lend of the open profile too, it reads that lend, never a second lock.
    fn device_name(&self, guid: &str, held: &str) -> String {
        self.profile.device_name(guid, held)
    }

    /// `device_aliases.display_name(guid, default)`.
    fn alias(&self, guid: &str, default: &str) -> String {
        if guid.trim().is_empty() {
            return default.to_owned();
        }
        self.aliases
            .display_name(guid, default)
            .unwrap_or_else(|_| default.to_owned())
    }

    /// `device_aliases.set_alias(guid, name)`: "" when done, else why it was refused.
    fn set_alias(&self, guid: &str, name: &str) -> String {
        self.aliases
            .set_alias(guid, name)
            .unwrap_or_else(|error| error.to_string())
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

/// `device_forget`'s port over the program's owners: the settings, the device names, History
/// and the "settings changed" notice.
struct ProgramForget {
    config: Arc<Config>,
    aliases: Arc<DeviceAliases>,
    history: Arc<History>,
    host: Arc<AppHistoryHost>,
    notices: Arc<dyn NoticeHub>,
}

impl ForgetPort for ProgramForget {
    /// `store.card_key(name)`: the device's own name's slug, "device" when it has none.
    fn card_key(&self, name: &str) -> gremlin_core::error::Result<String> {
        let slug = plain_slug(name);
        Ok(if slug.is_empty() {
            "device".to_owned()
        } else {
            slug
        })
    }

    fn exists(&self, key: &Key) -> gremlin_core::error::Result<bool> {
        Ok(self.config.exists(&key.0, &key.1, &key.2))
    }

    fn value(&self, key: &Key) -> gremlin_core::error::Result<Value> {
        self.config
            .value(&key.0, &key.1, &key.2)
            .map(|value| json_of(&value))
    }

    fn entries(&self, section: &str, group: &str) -> gremlin_core::error::Result<Vec<String>> {
        Ok(self.config.entries(section, group, false))
    }

    fn set(&self, key: &Key, value: &Value) -> gremlin_core::error::Result<()> {
        let kind = self.config.data_type(&key.0, &key.1, &key.2)?;
        self.config
            .set(&key.0, &key.1, &key.2, setting_from_json(kind, value))
    }

    fn alias_rows(&self) -> gremlin_core::error::Result<Value> {
        self.aliases.stored_raw()
    }

    fn alias_forget(&self, device_id: &str) -> gremlin_core::error::Result<bool> {
        self.aliases.forget(&|uid| Ok(uid == device_id))
    }

    fn history_title(&self, keys: &[String]) -> gremlin_core::error::Result<String> {
        Ok(HistoryHost::settings_history_title(&*self.host, keys))
    }

    fn history_record(
        &self,
        title: &str,
        keys: &[String],
        before: &Map<String, Value>,
        after: &Map<String, Value>,
    ) -> gremlin_core::error::Result<()> {
        // These settings aren't shown in Options, so a save leaves them out of History
        // (`config._view_entry`): recorded here.
        let _entry = self.history.record(
            "settings",
            title,
            json!({ "keys": keys }),
            Value::Object(before.clone()),
            Value::Object(after.clone()),
            "save",
        );
        Ok(())
    }

    fn config_changed(&self) -> gremlin_core::error::Result<()> {
        self.notices
            .send(Notice::Plain(Topic::ConfigChanged), Origin::Rust);
        Ok(())
    }
}

/// What only the running program does for the Device Library window.
pub(crate) struct ProgramLibraryOs {
    engine: Weak<Engine>,
    /// The divider positions, in the window placement settings (`pane-splits`).
    splits: Arc<dyn SplitShares>,
    host: Arc<LibraryHost>,
    /// The Library's folder, shared with its files (Move… switches it).
    root: LibraryRoot,
    config: Arc<Config>,
    forget: ProgramForget,
    /// The Action Library's store: its folder follows the Device Library's on Move... (10 S84).
    action_library: Arc<gremlin_core::action_library::ActionLibrary>,
    /// The data folder, where the Action Library goes when the Device Library is at a drive's root.
    data_folder: PathBuf,
}

impl LibraryOs for ProgramLibraryOs {
    fn logical_changed(&self) {
        self.forget
            .notices
            .send(Notice::Plain(Topic::LogicalDeviceModified), Origin::Rust);
    }

    /// `device_forget.forget_device(name, guid)`.
    fn forget(&self, name: &str, guid: &str) {
        if let Err(error) = device_forget::forget_device(&self.forget, name, guid) {
            log::error!(target: "system", "Forget {name} ({guid}) failed: {error}");
        }
    }

    fn vjoy_ids(&self) -> Vec<i64> {
        self.engine
            .upgrade()
            .map(|e| e.vjoy_device_ids())
            .unwrap_or_default()
    }

    fn split_ratio(&self, name: &str, default: f64) -> f64 {
        self.splits.ratio(name, default)
    }

    fn save_split(&self, name: &str, value: f64) {
        self.splits.save(name, value);
    }

    /// `device_library._move_to(target)`: the Library's owner copies its files, then the
    /// folder setting and the files' root switch. The Action Library's files go with them
    /// (10 S36, S84; contract A 3.7): copied and switched before the folder setting is kept,
    /// taken back when it is not, and the old copies removed once the whole move is kept.
    fn move_folder(&self, target: &str) -> Result<(), MoveError> {
        let config = Arc::clone(&self.config);
        let action = &self.action_library;
        // What step 1 copied leaves the `remember` closure here, for `finish_move`.
        let copied: Mutex<Option<FolderMove>> = Mutex::new(None);
        let answer =
            self.host
                .library()
                .move_to(&self.root, Path::new(target), &|folder: &Path| {
                    let new_folder = action_library_dir(folder, &self.data_folder);
                    let moved = action
                        .follow_move(&new_folder)
                        .map_err(|error| match error {
                            MoveError::FolderRefused(text) | MoveError::Disk(text) => text,
                        })?;
                    let kept = config
                        .set(
                            "global",
                            "files",
                            "device-library-folder",
                            gremlin_core::config::Value::path(&folder.display().to_string()),
                        )
                        .map_err(|error| error.to_string());
                    match kept {
                        Ok(()) => {
                            *lock(&copied) = Some(moved);
                            Ok(())
                        }
                        Err(text) => {
                            action.undo_move(moved);
                            Err(text)
                        }
                    }
                });
        if answer.is_ok() {
            let moved = lock(&copied).take();
            if let Some(moved) = moved {
                action.finish_move(moved);
            }
        }
        answer
    }
}

/// What only the running program does for Export / Import Device.
pub(crate) struct ProgramPackOs {
    host: Arc<LibraryHost>,
    store: Arc<LibraryStore>,
    notices: Arc<dyn NoticeHub>,
    activity: Arc<ActivityLog>,
    desktop: Arc<dyn Desktop>,
}

/// The activity log's window name for a pack's writes (`device_pack.WHO`).
const PACK_WHO: &str = "Export / Import Device";

impl PackOs for ProgramPackOs {
    /// `hardware_profile._autosave(name, guid, "pack", label, _open_profile_paths())`: why it
    /// was not kept, or "".
    fn autosave(&self, name: &str, guid: &str, label: &str) -> String {
        let profile = self.host.profile();
        // The open profile's file, an empty path (the Library's mark
        // for the open profile) when it has never been saved.
        let paths = vec![profile
            .profile_path()
            .map(|path| path.display().to_string())
            .unwrap_or_default()];
        let packs = PackImport::new(&*self.store, &*self.store);
        let world = StoreWorld {
            packs: &packs,
            sticks: &*self.store,
            swap: &*self.store,
            gmap: &*self.store,
        };
        let answer = self
            .host
            .autosave(&world, name, guid, "pack", label, &paths);
        gremlin_ui::device_map::delete::kept_note(
            &json!({"ok": answer.ok, "error": answer.error, "paths": answer.paths}),
            name,
            &mut |target, result| {
                self.activity.push(activity_log::line(
                    "SAVE",
                    "Device Library",
                    "pack",
                    target,
                    result,
                ));
            },
        )
    }

    fn show_folder(&self, folder_url: &str) {
        self.desktop.open_url(folder_url);
    }

    /// `configChanged` and `profileChanged` after an import; a Restore Import adds the
    /// Logical Device's when rows went. OSC's rows are told where they are saved
    /// ([`ProgramWorld`]'s `osc_save`), for an import and a Restore Import alike.
    fn announce(&self, changed: Changed) {
        if let Changed::Undone { logical: true, .. } = changed {
            self.notices
                .send(Notice::Plain(Topic::LogicalDeviceModified), Origin::Rust);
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
    pub(crate) owners: Arc<ProgramOwners>,
    #[cfg_attr(not(test), allow(dead_code, reason = "the tests read it"))]
    pub(crate) store: Arc<LibraryStore>,
    pub(crate) host: Arc<LibraryHost>,
    /// The Device Library window's owners (each window's model is made over them).
    pub(crate) library_owners: Arc<AppLibraryOwners>,
    /// Export / Import Device's owners.
    pub(crate) pack_owners: Arc<AppPackOwners>,
    /// The Action Library's store (16 S170): B's and C's installs read it from here.
    #[cfg_attr(not(test), allow(dead_code, reason = "B's and C's installs read it"))]
    pub(crate) action_library: Arc<gremlin_core::action_library::ActionLibrary>,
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
    /// The device names' owner.
    pub(crate) aliases: Arc<DeviceAliases>,
    /// The program's Logical Device and OSC rows.
    pub(crate) owners: Arc<ProgramOwners>,
    /// OSC's module file owner (Send OSC target names on export).
    pub(crate) osc_files: Arc<dyn OscFilesOwner>,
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
    let parts_owners = Arc::clone(&parts.owners);
    let outside = Arc::new(ProgramOutside::new(
        parts.engine,
        parts.devices,
        Arc::clone(&parts.profile),
        parts.version.clone(),
        Arc::clone(&parts.clock),
        Arc::clone(&parts.aliases),
        ProgramWires::new(
            parts.engine,
            Arc::clone(&parts.owners),
            Arc::clone(&parts.osc_files),
        ),
    ));
    // Pack preview folders a killed or crashed program left in the temp folder (08).
    crate::library_store::remove_stale_pack_folders(
        &std::env::temp_dir(),
        &gremlin_os_win::process::process_alive,
    );
    let store = Arc::new(LibraryStore::new(
        parts.modules.clone(),
        parts.store_host,
        outside,
    ));
    let library_dir = parts.folders.library_dir();
    let disk = DiskFs::new(library_dir.clone());
    let root = disk.root().clone();
    let history = Arc::clone(&parts.history.history);
    let host = Arc::new(LibraryHost::new(
        Box::new(disk),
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
    // What a device file must not name: the user's folder and the profiles folder (08 S138).
    let data_root = parts.folders.userprofile_path();
    let user = data_root.parent().unwrap_or(&data_root);
    let places = gremlin_core::file_refs::Places::new(
        &user.to_string_lossy(),
        &parts.folders.profiles_dir().to_string_lossy(),
    );
    // The Action Library's store (S2 A): beside the Device Library's folder, over the same places.
    let action_library = crate::action_library_host::install_action_library(
        parts.folders,
        &parts.version,
        places.clone(),
        Arc::clone(&parts.notices),
        Arc::clone(&parts.clock),
    );
    let library_owners = Arc::new(
        AppLibraryOwners::new(
            Arc::clone(&host),
            Arc::clone(&store),
            history,
            Arc::clone(&parts.clock),
            parts.modules.clone(),
            library_dir,
            photo_cache,
            Arc::new(ProgramLibraryOs {
                action_library: Arc::clone(&action_library),
                data_folder: PathBuf::from(parts.folders.data_folder()),
                engine: Arc::downgrade(parts.engine),
                splits: Arc::new(PlacementSplits(Arc::new(BackendStore(Arc::new(
                    AppPlacement::new(Arc::clone(parts.config)),
                ))))),
                host: Arc::clone(&host),
                root: root.clone(),
                config: Arc::clone(parts.config),
                forget: ProgramForget {
                    config: Arc::clone(parts.config),
                    aliases: parts.aliases,
                    history: Arc::clone(&parts.history.history),
                    host: Arc::clone(&parts.history.host),
                    notices: Arc::clone(&parts.notices),
                },
            }),
        )
        .sharing_root(root)
        .places(places.clone()),
    );
    store.set_install_root(parts.install_root.clone());
    // The control API's `undo scope: library` takes the Library's newest step back through
    // the same owner as the window's Undo (control API batch 1).
    {
        use gremlin_ui::backends::device_library::LibraryOwners;
        let owners = Arc::clone(&library_owners);
        let library_host = Arc::clone(&host);
        crate::shell::data_calls::set_program_library(crate::shell::data_calls::LibraryUndo {
            undo: Arc::new(move || {
                let done = owners.undo_last();
                if done.ok {
                    Ok(())
                } else {
                    Err(done.error)
                }
            }),
            texts: Arc::new(move || {
                let steps = library_host.steps();
                (steps.undo_text(), steps.redo_text())
            }),
        });
    }
    let pack_owners = Arc::new(
        AppPackOwners::new(
            Arc::clone(&store),
            parts.profile,
            parts.modules,
            parts.folders.export_dir(),
            parts.install_root,
            Arc::new(ProgramPackOs {
                host: Arc::clone(&host),
                store: Arc::clone(&store),
                notices: parts.notices,
                activity: parts.activity,
                desktop: parts.desktop,
            }),
        )
        .places(places),
    );
    ProgramLibrary {
        owners: parts_owners,
        store,
        host,
        library_owners,
        pack_owners,
        action_library,
    }
}

#[cfg(test)]
mod tests;
