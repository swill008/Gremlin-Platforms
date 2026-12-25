// SPDX-License-Identifier: GPL-3.0-only

//! Feature `qt`: what Home's cards and Configure Module's list ask of the program
//! (`gremlin_ui::backends::modules::ModulesWorld`): the device list and its names, the open
//! profile's wires, the Output module, the OSC and keyboard tables and the program's own seams
//! (the activity log, the settings notice, the error dialog).

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, Weak};

use gremlin_core::activity_log::{self, ActivityLog};
use gremlin_core::device_aliases::DeviceAliases;
use gremlin_core::event::InputType;
use gremlin_core::health::Facts as _;
use gremlin_core::module_file_io::ModuleFileDamaged;
use gremlin_core::modules::{dest_last_change, guid_key, vjoy_id_from_name, Claim, Kind};
use gremlin_core::notices::{Notice, NoticeHub, Origin, Topic};
use gremlin_core::profile_xml::Profile;
use gremlin_core::references::Target;
use gremlin_core::sync::lock;
use gremlin_core::usages::{iter_usages, Ref};
use gremlin_ui::backends::hardware_host::RustHardwareHost;
use gremlin_ui::backends::hidhide::SplitShares;
use gremlin_ui::backends::modules::ModulesWorld;
use gremlin_ui::driver_input_names::NameOwner;
use gremlin_ui::driver_input_window::{DeviceInfo, Key, OscItem};
use gremlin_ui::module_window::{CantSend, PhysicalDevice, UsageReport, VJoyDevice, VJoyUse, Wire};
use serde_json::{json, Value};

use crate::known_controls::DeviceControls;
use crate::profile_host::ProfileHost;
use crate::program_bus::Guard;
use crate::program_owners::ProgramOwners;
use crate::runtime::devices::{DeviceInfo as ListedDevice, DeviceList};
use crate::test_mode::Engine;

/// `module_model`'s logical file, below the user folder (D-04-LD-FILE).
const LOGICAL_DEVICE_FILE: [&str; 3] = ["modules", "Logical Device", "module.json"];

/// What the world reads from the window side of the program.
pub(crate) struct Seams {
    /// The saved pane dividers (`window_placement.split_ratio` / `save_split`).
    pub(crate) splits: Arc<dyn SplitShares>,
    /// A text box of this program has the keyboard focus (`module_model._typing_in_a_text_box`).
    pub(crate) typing: Arc<dyn Fn() -> bool + Send + Sync>,
}

/// The name Home's divider is saved under (`window_placement.split_ratio("home", ..)`).
const HOME_SPLIT: &str = "home";

/// The cards' world over the program's owners.
pub(crate) struct ProgramModulesWorld {
    engine: Weak<Engine>,
    devices: Arc<DeviceList>,
    profile: Arc<ProfileHost>,
    aliases: Arc<DeviceAliases>,
    owners: Arc<ProgramOwners>,
    notices: Arc<dyn NoticeHub>,
    activity: Arc<ActivityLog>,
    /// The Device Mapping Editor's host: the cards' photos.
    hardware: Arc<RustHardwareHost>,
    /// Which controls a device has, plugged in or not (03 S151).
    controls: Arc<DeviceControls>,
    user_folder: PathBuf,
    seams: Seams,
    /// The program bus connections of the live presses (`modules_feed::follow`).
    feed: Mutex<Vec<Guard>>,
    /// What the store slots (Import from, Delete Device, Start Fresh) run over; none when the
    /// start could not install the Device Library.
    store: Option<store_calls::StoreParts>,
    /// The program's one owner of names (LG19), made when the binding pages are installed.
    held: crate::layout_pages::HeldSlot,
}

impl ProgramModulesWorld {
    #[allow(clippy::too_many_arguments, reason = "the owners the cards read")]
    pub(crate) fn new(
        engine: &Arc<Engine>,
        devices: Arc<DeviceList>,
        profile: Arc<ProfileHost>,
        aliases: Arc<DeviceAliases>,
        owners: Arc<ProgramOwners>,
        notices: Arc<dyn NoticeHub>,
        activity: Arc<ActivityLog>,
        hardware: Arc<RustHardwareHost>,
        user_folder: PathBuf,
        seams: Seams,
    ) -> Self {
        Self {
            engine: Arc::downgrade(engine),
            controls: engine.device_controls(Arc::clone(&devices)),
            devices,
            profile,
            aliases,
            owners,
            notices,
            activity,
            hardware,
            user_folder,
            seams,
            feed: Mutex::default(),
            store: None,
            held: crate::layout_pages::HeldSlot::default(),
        }
    }

    /// The module store, the Device Library's automatic copy and History the store slots run
    /// over.
    pub(crate) fn with_store(mut self, parts: store_calls::StoreParts) -> Self {
        self.store = Some(parts);
        self
    }

    /// The owner of names Configure Module shows and renames through (LG19).
    pub(crate) fn with_held(mut self, held: crate::layout_pages::HeldSlot) -> Self {
        self.held = held;
        self
    }

    /// Keeps the live-press connections for as long as the program.
    pub(crate) fn hold_feed(&self, guards: Vec<Guard>) {
        lock(&self.feed).extend(guards);
    }

    /// `hardware.device_info(guid)`: the connected device with this id.
    fn connected(&self, guid: &str) -> Option<ListedDevice> {
        let key = guid_key(guid);
        if key.is_empty() {
            return None;
        }
        self.devices
            .physical_devices()
            .into_iter()
            .chain(self.devices.vjoy_devices())
            .find(|d| guid_key(&d.guid) == key)
    }
}

/// The vJoy state as `[kind, id, value]` triples (the snapshot `dest_poll` keeps).
fn state_json(state: &[(Kind, u32, f64)]) -> Value {
    Value::Array(
        state
            .iter()
            .map(|(kind, id, value)| json!([kind.name(), id, value]))
            .collect(),
    )
}

/// The triples back from a snapshot; anything else (`{}`, null) is an empty state.
fn state_of(snap: &Value) -> Vec<(Kind, u32, f64)> {
    let Some(rows) = snap.as_array() else {
        return Vec::new();
    };
    rows.iter()
        .filter_map(|row| {
            let kind = match row.get(0)?.as_str()? {
                "axis" => Kind::Axis,
                "button" => Kind::Button,
                "hat" => Kind::Hat,
                _ => return None,
            };
            Some((
                kind,
                u32::try_from(row.get(1)?.as_u64()?).ok()?,
                row.get(2)?.as_f64()?,
            ))
        })
        .collect()
}

fn physical(d: &ListedDevice) -> PhysicalDevice {
    PhysicalDevice {
        name: d.name.clone(),
        guid: d.guid.clone(),
        vendor_id: i64::from(d.vendor_id),
        product_id: i64::from(d.product_id),
        button_count: i64::from(d.button_count),
        axis_count: i64::try_from(d.axes.len()).unwrap_or(0),
        hat_count: i64::from(d.hat_count),
    }
}

/// `HardwareProfile.profilePhotoUrl(name, guid)`: the photo the Device Mapping Editor's host
/// gives the device. Home's cards and the HidHide window's module pictures both read it.
pub(crate) fn device_photo(hardware: &RustHardwareHost, name: &str, guid: &str) -> String {
    device_photo_with(hardware, name, guid, None)
}

/// [`device_photo`] over a module document the caller already read (a build's own read); `None`
/// reads the file.
pub(crate) fn device_photo_with(
    hardware: &RustHardwareHost,
    name: &str,
    guid: &str,
    doc: Option<gremlin_core::owners::Doc>,
) -> String {
    use gremlin_ui::device_map::hardware::HardwareRules;
    use gremlin_ui::hardware_profile_model::HardwareHost;
    let now = || hardware.now();
    let mut rules = HardwareRules::new(hardware.store(), &now, hardware.install_root());
    rules.set_device_guid(guid);
    match doc {
        Some(doc) => rules.photo_url_from(hardware.plane(), name, true, doc),
        None => rules.photo_url(hardware.plane(), name, true),
    }
}

impl ModulesWorld for ProgramModulesWorld {
    fn physical_devices(&self) -> Vec<PhysicalDevice> {
        self.devices
            .physical_devices()
            .iter()
            .map(physical)
            .collect()
    }

    fn vjoy_devices(&self) -> Vec<VJoyDevice> {
        self.devices
            .vjoy_devices()
            .into_iter()
            .map(|d| VJoyDevice {
                vjoy_id: i64::from(d.vjoy_id),
                guid: d.guid,
                button_count: i64::from(d.button_count),
                axis_count: i64::try_from(d.axes.len()).unwrap_or(0),
                hat_count: i64::from(d.hat_count),
            })
            .collect()
    }

    /// `HardwareProfile.profilePhotoUrl(name, guid)`: the photo the Device Mapping Editor's
    /// host gives the device (its own picture or the made one, with the file's time; "" when
    /// there is none).
    fn photo(&self, name: &str, guid: &str) -> String {
        device_photo(&self.hardware, name, guid)
    }

    fn photo_from(&self, name: &str, guid: &str, doc: &gremlin_core::owners::Doc) -> String {
        device_photo_with(&self.hardware, name, guid, Some(doc.clone()))
    }

    fn joystick_devices(&self) -> Vec<(String, String)> {
        self.devices
            .joystick_devices()
            .into_iter()
            .map(|d| (d.name, d.guid))
            .collect()
    }

    fn display_name(&self, key: &str, raw: &str) -> String {
        self.aliases
            .display_name(key, raw)
            .unwrap_or_else(|_| raw.to_owned())
    }

    /// The one owner of a device's controls answers (03 S151): the live list, else the folder's.
    fn device_info(&self, guid: &str, name: &str) -> Option<DeviceInfo> {
        let known = self.controls.of(guid, name)?;
        let ids = |ids: &[u32]| ids.iter().map(|id| i64::from(*id)).collect::<Vec<_>>();
        Some(DeviceInfo {
            axis_ids: ids(&known.axes),
            button_ids: ids(&known.buttons),
            hat_ids: ids(&known.hats),
            complete: known.complete,
        })
    }

    fn device_connected(&self, guid: &str, _name: &str) -> bool {
        self.connected(guid).is_some()
    }

    /// The one owner of names (LG19) answers Configure Module: [`NameOwner`] is how the window
    /// asks it, the held layouts its answer.
    fn waiting_names(&self, guid: &str, name: &str) -> Vec<(String, String)> {
        self.held
            .get()
            .map(|h| h.waiting(guid, name))
            .unwrap_or_default()
    }

    fn hold_name(&self, guid: &str, name: &str, key: &str, text: &str) {
        if let Some(held) = self.held.get() {
            held.hold(guid, name, key, text);
        }
    }

    fn names_written(&self, guid: &str, name: &str) {
        if let Some(held) = self.held.get() {
            held.written(guid, name);
        }
    }

    /// `module_model._profile_wire_maps()`: (source id key, "vjoy" | "xbox", vJoy id or pad)
    /// per Map to vJoy / Map to Xbox in the open profile.
    fn wires(&self) -> Vec<Wire> {
        self.usage_report(&[]).wires
    }

    /// `output.cant_send_bindings()`: the open profile's uses that send an output and have a
    /// reason they can't (`main_health::cant_send_bindings`).
    fn cant_send_bindings(&self) -> Vec<CantSend> {
        self.usage_report(&[]).cant_send
    }

    /// What sends to each vJoy and which of the outputs used it doesn't claim (03 S159): the
    /// senders are the open profile's Map to vJoy uses; the unclaimed list is the core's
    /// `bound_unclaimed` against the output module's claim, one tooltip line per output.
    fn vjoy_uses(&self, vjoys: &[(i64, String)]) -> Vec<VJoyUse> {
        self.usage_report(vjoys).vjoy_uses
    }

    /// The three above from ONE walk of the open profile's usages (one copy of the profile,
    /// one set of facts for the whole report).
    fn usage_report(&self, vjoys: &[(i64, String)]) -> UsageReport {
        let Some(engine) = self.engine.upgrade() else {
            return UsageReport::default();
        };
        let facts = engine.build_facts();
        // The profile is copied: the usage walk asks for names, which read the profile too.
        let document: Profile = self.profile.with_open(|model| model.document().clone());
        let refs = iter_usages(&document, &facts);
        let wires = wires_of(&refs);
        let vjoy_uses = vjoys
            .iter()
            .map(|(id, _guid)| {
                let count = wires
                    .iter()
                    .filter(|(_, word, number)| word == "vjoy" && number == id)
                    .count();
                let claim = u32::try_from(*id)
                    .map(|n| facts.vjoy_claim(n))
                    .unwrap_or_default();
                let unclaimed =
                    gremlin_core::bound_unclaimed::bound_unclaimed(&document, *id, Some(&claim))
                        .iter()
                        .map(unclaimed_line)
                        .collect();
                VJoyUse {
                    vjoy_id: *id,
                    senders: count,
                    unclaimed,
                }
            })
            .collect();
        let cant_send = crate::main_health::cant_send_of(refs)
            .iter()
            .map(crate::main_health::CantSendBinding::to_card)
            .collect();
        UsageReport {
            wires,
            cant_send,
            vjoy_uses,
        }
    }

    /// `output.vjoy_in_use_elsewhere(id)`: the driver says another program holds it.
    fn vjoy_in_use_elsewhere(&self, id: i64) -> bool {
        let (Some(engine), Ok(id)) = (self.engine.upgrade(), u32::try_from(id)) else {
            return false;
        };
        engine.output_module().vjoy_in_use_elsewhere(id)
    }

    /// The open profile's serial.
    fn profile_id(&self) -> u64 {
        self.profile.serial()
    }

    fn runtime_active(&self) -> bool {
        self.engine.upgrade().is_some_and(|e| e.run_active())
    }

    /// `registry.resolve_vjoy_id(name, guid)`: the bound vJoy device, else the number in the
    /// name when that vJoy is listed; 0 when neither.
    fn resolve_vjoy_id(&self, name: &str, guid: &str) -> i64 {
        let listed = self.devices.vjoy_devices();
        if !guid_key(guid).is_empty() {
            let key = guid_key(guid);
            if let Some(d) = listed.iter().find(|d| guid_key(&d.guid) == key) {
                return i64::from(d.vjoy_id);
            }
        }
        let guess = vjoy_id_from_name(name);
        if guess != 0
            && listed
                .iter()
                .any(|d| d.vjoy_id == i32::try_from(guess).unwrap_or(-1))
        {
            i64::from(guess)
        } else {
            0
        }
    }

    /// `output.vjoy_state(vjoy_id, claim)`: the claimed values of a vJoy the program holds, as
    /// `[kind, id, value]` triples, axes then buttons (`[]` when it holds none).
    fn vjoy_state(&self, vjoy_id: i64, claim: &Claim) -> Value {
        let (Some(engine), Ok(id)) = (self.engine.upgrade(), u32::try_from(vjoy_id)) else {
            return json!([]);
        };
        state_json(&engine.output_module().vjoy_state(id, claim))
    }

    /// `gate.dest_last_change(prev, snap)`: the (kind, id) that changed.
    fn dest_last_change(&self, prev: &Value, snap: &Value) -> Option<(String, i64)> {
        let (kind, id) = dest_last_change(&state_of(prev), &state_of(snap))?;
        Some((kind.name().to_owned(), i64::from(id)))
    }

    /// `gate.status_last_from_hid(direction)`: an input card may use module events; an output
    /// ("dest", "target", "output") never reads the hardware.
    fn last_from_hid(&self, direction: &str) -> bool {
        let direction = if direction.is_empty() {
            "source"
        } else {
            direction
        };
        !matches!(
            direction.trim().to_lowercase().as_str(),
            "dest" | "target" | "output"
        )
    }

    fn axis_short(&self, number: i64) -> String {
        gremlin_core::dest_text::axis_short(number)
    }

    /// `osc_persist.osc_address(type, hid)`: the OSC input's address; "" for none.
    fn osc_address(&self, kind: &str, hid: i64) -> String {
        InputType::from_name(kind)
            .ok()
            .and_then(|kind| self.owners.osc.by_number(kind, hid))
            .map(|row| row.label)
            .unwrap_or_default()
    }

    fn osc_uid_of(&self, kind: Kind, number: u32) -> Option<String> {
        let input_type = match kind {
            Kind::Axis => InputType::JoystickAxis,
            Kind::Hat => InputType::JoystickHat,
            Kind::Button | Kind::Key => InputType::JoystickButton,
        };
        self.owners.osc.uid_of(input_type, i64::from(number))
    }

    fn osc_items(&self) -> Vec<OscItem> {
        self.owners
            .osc
            .rows()
            .into_iter()
            .map(|row| OscItem {
                axis: row.input_type == InputType::JoystickAxis,
                input_id: row.input_id,
                uid: row.uid_text().map(str::to_owned).unwrap_or_default(),
                label: row.label,
            })
            .collect()
    }

    /// The keys the keyboard load walks: the named keys the program's table holds.
    fn keyboard_listed(&self) -> Vec<Key> {
        lock(&self.owners.keys)
            .static_keys()
            .filter(|(name, _)| !matches!(*name, "noname" | "eraseeof" | "zoom"))
            .map(|(_, key)| Key {
                scan_code: i64::from(key.scan_code()),
                extended: key.is_extended(),
                name: key.name().to_owned(),
            })
            .collect()
    }

    fn key_from_code(&self, scan: i64, extended: bool) -> Option<Key> {
        let scan = u32::try_from(scan).ok()?;
        let mut keys = lock(&self.owners.keys);
        keys.key_from_code(&*self.owners.key_layout, scan, extended)
            .ok()
            .map(|key| Key {
                scan_code: i64::from(key.scan_code()),
                extended: key.is_extended(),
                name: key.name().to_owned(),
            })
    }

    /// `module_model._typing_in_a_text_box()`: a text box of this program has the focus.
    fn typing_in_a_text_box(&self) -> bool {
        (self.seams.typing)()
    }

    fn persist_log(&self, line: &str) {
        // `hardware_profile._persist_log` is False in the program: nothing is printed.
        let _ = line;
    }

    fn config_changed(&self) {
        self.notices
            .send(Notice::Plain(Topic::ConfigChanged), Origin::Rust);
    }

    fn trace(&self, action: &str, who: &str, function: &str, path: &Path, result: &str) {
        self.activity.push(activity_log::line(
            action,
            who,
            function,
            &activity_log::shown_path(path),
            result,
        ));
    }

    /// `module_file.report_refused(error)`: the refused-save message for the error dialog.
    fn report_refused(&self, error: &ModuleFileDamaged) {
        let (message, details) = gremlin_core::module_file_io::refused_report(error);
        ::log::error!(target: "system", "{message}\n{details}");
        // `signal.display_error(message, path)`: the main window's error box.
        self.notices
            .send(Notice::ShowError { message, details }, Origin::Rust);
    }

    fn slot_overflow(&self, value: &str, past_64_bits: bool) {
        ::log::error!(
            target: "system",
            "A card's number {value} is too big for its slot ({})",
            if past_64_bits { "past 64 bits" } else { "past 32 bits" }
        );
    }

    /// `window_placement.split_ratio("home", old)`: the divider's saved share.
    fn split_ratio(&self, old: f64) -> f64 {
        self.seams.splits.ratio(HOME_SPLIT, old)
    }

    /// `window_placement.save_split("home", ratio)`: kept in the program's settings.
    fn save_split(&self, ratio: f64) -> Result<(), String> {
        self.seams.splits.save(HOME_SPLIT, ratio);
        Ok(())
    }

    fn logical_file(&self) -> PathBuf {
        LOGICAL_DEVICE_FILE
            .iter()
            .fold(self.user_folder.clone(), |p, part| p.join(part))
    }

    /// The store's import and undo half (`module_file_names`, `import_module_file`,
    /// `import_can_undo`, `drop_import_undo`, `import_undo_question`, `undo_last_import`,
    /// `undo_last_import_anyway`, `delete_preview`,
    /// `delete_device`, `start_fresh`, `delete_module_file`): `core::module_import` and the
    /// deletes over the program's owners (`store_calls`).
    fn store_call(&self, name: &str, args: &[&str]) -> Value {
        self.home_store_call(name, args)
    }
}

pub(crate) mod store_calls;

#[cfg(test)]
mod tests;

/// The wires of the walked usages: (source id key, "vjoy" | "xbox", vJoy id or pad) per Map to
/// vJoy / Map to Xbox.
fn wires_of(refs: &[Ref]) -> Vec<Wire> {
    refs.iter()
        .filter(|r| {
            r.usage.role == "sends-output"
                && r.usage.own
                && matches!(r.usage.action_tag.as_str(), "map-to-vjoy" | "map-to-xbox")
        })
        .filter_map(|r| {
            let (word, number) = match r.target {
                Target::Vjoy(id, _, _) => ("vjoy", id),
                Target::Xbox(pad, _) => ("xbox", pad),
                _ => return None,
            };
            Some((guid_key(&r.usage.device_guid), word.to_owned(), number))
        })
        .collect()
}

/// One tooltip line of an output that is used but not claimed: "Button 5 (sent by A, B)".
fn unclaimed_line(item: &gremlin_core::bound_unclaimed::Unclaimed) -> String {
    let name = item.kind.name();
    let mut chars = name.chars();
    let kind: String = chars
        .next()
        .map(|c| c.to_uppercase().chain(chars).collect())
        .unwrap_or_default();
    format!(
        "{kind} {} (sent by {})",
        item.index,
        item.sent_by.join(", ")
    )
}
