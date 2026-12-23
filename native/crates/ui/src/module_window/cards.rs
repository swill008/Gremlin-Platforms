// SPDX-License-Identifier: GPL-3.0-only

//! Home's card list itself (the full reload, the in-place refresh, the "Driven by" and
//! can't-send refreshes, the names, the focus, the last-input line, the card maps and the
//! Output Configuration view text). The layout and
//! its steps are in the parent module; the devices, module files, photos and vJoy checks are
//! behind [`Cards`].

use super::*;
use gremlin_core::event;
use gremlin_core::pyjson;

/// Qt's role ids of the card list, by name (`UserRole + n`, in the order of `roles`).
pub const CARD_ROLES: [&str; 26] = [
    "slug",
    "name",
    "rawName",
    "guid",
    "direction",
    "status",
    "bus",
    "buttons",
    "axes",
    "hats",
    "photo",
    "isStub",
    "isModule",
    "tab",
    "target",
    "vid",
    "pid",
    "lastLine",
    "lastHardware",
    "focused",
    "damaged",
    "cantSendCount",
    "cantSendTip",
    "hasImage",
    "connected",
    "hasPhoto",
];

/// Qt's `UserRole`.
pub const USER_ROLE: i32 = 0x0100;

/// The upper-case ids of the built-in device rows, as module files hold them
/// (`KEYBOARD_GUID`, `OSC_GUID`, `XBOX_GUID`, `LOGICAL_GUID`).
pub fn keyboard_guid() -> String {
    event::UUID_KEYBOARD.to_uppercase()
}

pub fn osc_guid() -> String {
    modules::UUID_OSC.to_uppercase()
}

pub fn xbox_guid() -> String {
    modules::UUID_XBOX_TAB.to_uppercase()
}

pub fn logical_guid() -> String {
    event::UUID_LOGICAL_DEVICE.to_uppercase()
}

/// A plugged-in stick (`device_initialization.physical_devices()`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct PhysicalDevice {
    pub name: String,
    /// `str(dev.device_guid)`.
    pub guid: String,
    pub vendor_id: i64,
    pub product_id: i64,
    pub button_count: i64,
    pub axis_count: i64,
    pub hat_count: i64,
}

/// A vJoy device the driver lists (`device_initialization.vjoy_devices()`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct VJoyDevice {
    pub vjoy_id: i64,
    pub guid: String,
    pub button_count: i64,
    pub axis_count: i64,
    pub hat_count: i64,
}

/// A device seen before (it has a module file) that is not plugged in: what its card needs
/// (03 S96).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct DisconnectedDevice {
    /// The device's own name, as its module file holds it.
    pub name: String,
    pub guid: String,
}

/// What the card list asks of the rest of the program.
pub trait Cards {
    fn physical_devices(&self) -> Vec<PhysicalDevice>;
    fn vjoy_devices(&self) -> Vec<VJoyDevice>;
    /// Every input device with a module file that is not in [`physical_devices`](Self::physical_devices)
    /// (03 S96): the cards Home shows while Show disconnected is selected. The Keyboard, OSC,
    /// the Logical Device, vJoy and Xbox are never listed here.
    fn disconnected_devices(&self) -> Vec<DisconnectedDevice>;
    /// `store.card_key(name)`.
    fn card_key(&self, name: &str) -> String;
    /// `module_exists(name, guid)`.
    fn module_exists(&self, name: &str, guid: &str) -> bool;
    /// `_shown(key, raw)`: the user's name for the device, else its own.
    fn shown(&self, key: &str, raw: &str) -> String;
    /// `_photo(name, guid)`.
    fn photo(&self, name: &str, guid: &str) -> String;
    /// `_module_damage(name, guid)`.
    fn module_damage(&self, name: &str, guid: &str) -> String;
    /// The claimed counts of the device's module file: buttons, axes, hats.
    fn claimed_counts(&self, name: &str, guid: &str) -> (usize, usize, usize);
    /// `_has_image(row)`.
    fn has_image(&self, row: &Card) -> bool;
    /// `vjoy_in_use_elsewhere(id)`.
    fn vjoy_in_use_elsewhere(&self, id: i64) -> bool;
    /// The card key a stick's module folder was saved under (see [`renamed_cards`]).
    fn old_card_key(&self, guid: &str) -> Option<String>;
    /// `_profile_wire_maps()`.
    fn wires(&self) -> Vec<Wire>;
    /// `cant_send_bindings()`.
    fn cant_send_bindings(&self) -> Vec<CantSend>;
    /// What sends to each given vJoy (id, device id) and which of its used outputs the output
    /// module doesn't claim (03 S159; the count is `bound_unclaimed`).
    fn vjoy_uses(&self, vjoys: &[(i64, String)]) -> Vec<VJoyUse>;
    /// `core::modules::xbox_output_enabled` (03 S161): the Xbox card reads Off while false.
    fn xbox_output_on(&self) -> bool {
        true
    }
    /// [`disconnected_devices`](Self::disconnected_devices) for one build: a module file it
    /// reads is kept in `reads` for the cards that follow.
    fn disconnected_devices_in(&self, _reads: &BuildReads) -> Vec<DisconnectedDevice> {
        self.disconnected_devices()
    }
    /// Everything one card build asks of a device's module file, read once: whether it is
    /// saved, its photo, damage, claimed counts and device image. `reads` lives for one
    /// build only. The damage and counts are given whether or not the file is saved (the
    /// caller uses them as the card needs).
    fn module_reads(&self, _reads: &BuildReads, name: &str, guid: &str) -> ModuleReads {
        ModuleReads {
            saved: self.module_exists(name, guid),
            photo: self.photo(name, guid),
            damaged: self.module_damage(name, guid),
            counts: self.claimed_counts(name, guid),
            image: None,
        }
    }
    /// What Home and Module Setup need of the open profile's usages, from ONE walk of them:
    /// the wires, the can't-send list and the vJoy senders for `vjoys`.
    fn usage_report(&self, vjoys: &[(i64, String)]) -> UsageReport {
        UsageReport {
            wires: self.wires(),
            cant_send: self.cant_send_bindings(),
            vjoy_uses: self.vjoy_uses(vjoys),
        }
    }
}

/// The open profile's usages as the cards need them (one walk).
#[derive(Debug, Clone, Default)]
pub struct UsageReport {
    pub wires: Vec<Wire>,
    pub cant_send: Vec<CantSend>,
    pub vjoy_uses: Vec<VJoyUse>,
}

/// A device's module file as one card build reads it (see [`Cards::module_reads`]).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ModuleReads {
    pub saved: bool,
    pub photo: String,
    pub damaged: String,
    pub counts: (usize, usize, usize),
    /// Whether the module file names a device image that is there; `None` when the owner
    /// didn't read it (the card is then asked through [`Cards::has_image`]).
    pub image: Option<bool>,
}

/// The module files one build has read, by path: dropped when the build ends, never kept
/// for the next one.
#[derive(Default)]
pub struct BuildReads {
    docs: std::cell::RefCell<std::collections::HashMap<std::path::PathBuf, FileRead>>,
}

/// A module file read once: its document and why it can't be read ("" when it can).
pub type FileRead = (std::sync::Arc<Map<String, Value>>, String);

impl BuildReads {
    /// The file at `path`, read by `load` the first time this build asks.
    pub fn file(&self, path: &std::path::Path, load: impl FnOnce() -> FileRead) -> FileRead {
        if let Some(found) = self.docs.borrow().get(path) {
            return found.clone();
        }
        let read = load();
        self.docs
            .borrow_mut()
            .insert(path.to_path_buf(), read.clone());
        read
    }

    /// How many files this build has read.
    pub fn loads(&self) -> usize {
        self.docs.borrow().len()
    }
}

/// The card's picture flag from what was read: the owner's answer for an input card, else the
/// card is asked.
fn card_image(be: &dyn Cards, row: &Card, reads: &ModuleReads) -> bool {
    match reads.image {
        Some(image) => takes_image(row) && image,
        None => be.has_image(row),
    }
}

/// The vJoy output cards: (vJoy number, device id).
fn vjoy_cards(rows: &[Card]) -> Vec<(i64, String)> {
    rows.iter()
        .filter(|r| r.direction == "dest" && r.vjoy_id != 0)
        .map(|r| (r.vjoy_id, r.guid.clone()))
        .collect()
}

fn user_roles(numbers: &[i32]) -> Vec<i32> {
    numbers.iter().map(|n| USER_ROLE + n).collect()
}

/// The card of a device seen before that is not plugged in (03 S96).
fn disconnected_card(
    be: &dyn Cards,
    reads: &BuildReads,
    slug: String,
    gone: &DisconnectedDevice,
) -> (Card, Option<bool>) {
    let file = be.module_reads(reads, &gone.name, &gone.guid);
    let mut row = Card {
        slug,
        raw_name: gone.name.clone(),
        name_key: gone.guid.clone(),
        name: card_name(be, &gone.guid, &gone.name),
        guid: gone.guid.clone(),
        direction: "source".into(),
        tab: "physical".into(),
        bus: "DirectInput".into(),
        photo: file.photo.clone(),
        is_stub: false,
        is_module: true,
        connected: false,
        damaged: file.damaged.clone(),
        ..Card::default()
    };
    let (b, a, h) = file.counts;
    set_claimed_counts(&mut row, b, a, h);
    row.status = card_status(&row, &|id| be.vjoy_in_use_elsewhere(id));
    (row, file.image)
}

/// A card's name: the user's name for the device, else its own; never empty (gripe 49).
fn card_name(be: &dyn Cards, key: &str, raw: &str) -> String {
    modules::or_unnamed(&be.shown(key, raw))
}

impl Home {
    fn data_changed(&mut self, first: usize, last: usize, roles: &[i32]) {
        self.fx(Effect::DataChanged {
            first,
            last,
            roles: user_roles(roles),
        });
    }

    /// `setFocus`.
    pub fn set_focus(&mut self, slug: &str) {
        if slug == self.focus {
            return;
        }
        self.focus = slug.to_string();
        if !self.rows.is_empty() {
            let last = self.rows.len() - 1;
            self.data_changed(0, last, &[20]);
        }
        self.fx(Effect::FocusChanged);
    }

    /// A card as the maps QML asks for hold it.
    pub fn row_map(&self, row: &Card) -> Map<String, Value> {
        let (last_f, last_h) = self
            .last
            .get(&row.slug)
            .cloned()
            .unwrap_or_else(|| (row.last_friendly.clone(), row.last_hardware.clone()));
        let mut map = Map::new();
        let mut put = |key: &str, value: Value| {
            map.insert(key.to_string(), value);
        };
        put("slug", json!(row.slug));
        put("name", json!(row.name));
        put("rawName", json!(row.raw_name));
        put("guid", json!(row.guid));
        put("direction", json!(row.direction));
        put("status", json!(row.status));
        put("bus", json!(row.bus));
        put("buttons", json!(row.buttons));
        put("axes", json!(row.axes));
        put("hats", json!(row.hats));
        put("photo", json!(row.photo));
        put("isStub", json!(row.is_stub));
        put("isModule", json!(row.is_module));
        put("tab", json!(row.tab));
        put("target", json!(row.target));
        put("vid", json!(row.vid));
        put("pid", json!(row.pid));
        put("lastLine", json!(last_f));
        put("lastHardware", json!(last_h));
        put("focused", json!(row.slug == self.focus));
        put("damaged", json!(row.damaged));
        put("cantSendCount", json!(row.cant_send_count));
        put("cantSendTip", json!(row.cant_send_tip));
        put("vjoyState", json!(row.vjoy_state));
        put("vjoyCount", json!(row.vjoy_count));
        put("vjoyTip", json!(row.vjoy_tip));
        put("hasPhoto", json!(!row.photo.is_empty()));
        put("hasImage", json!(row.has_image));
        put("connected", json!(row.connected));
        put("outputOff", json!(row.output_off));
        map
    }

    /// `cardMap`: {} when no card has the slug.
    pub fn card_map(&self, slug: &str) -> Map<String, Value> {
        self.rows
            .iter()
            .find(|r| r.slug == slug)
            .map(|r| self.row_map(r))
            .unwrap_or_default()
    }

    /// The card of a device, for the windows (not for Home): the one on Home, else the one a
    /// device that isn't plugged in would have while Show disconnected is off or its card is
    /// hidden, so it can be edited all the same (03 S150); {} when it has no module.
    pub fn card_for_guid(&self, be: &dyn Cards, guid: &str) -> Map<String, Value> {
        let want = gremlin_core::modules::norm_id(guid);
        if want.is_empty() {
            return Map::new();
        }
        if let Some(row) = self
            .rows
            .iter()
            .find(|r| gremlin_core::modules::norm_id(&r.guid) == want)
        {
            return self.row_map(row);
        }
        let reads = BuildReads::default();
        be.disconnected_devices_in(&reads)
            .iter()
            .find(|gone| gremlin_core::modules::norm_id(&gone.guid) == want)
            .map(|gone| {
                let (mut card, image) =
                    disconnected_card(be, &reads, be.card_key(&gone.name), gone);
                if let Some(image) = image {
                    card.has_image = takes_image(&card) && image;
                }
                self.row_map(&card)
            })
            .unwrap_or_default()
    }

    /// `firstCardMap`: the first card of that direction, not the Xbox output or the Logical
    /// Device (they have no Module Setup, 03 S39, Q7); {} when there is none.
    pub fn first_card_map(&self, direction: &str) -> Map<String, Value> {
        for row in &self.rows {
            if row.direction != direction {
                continue;
            }
            if row.bus == "XInput" || row.tab == "xbox" || row.tab == "logical" {
                continue;
            }
            // A card of a device that is not plugged in is no stand-in for one that is.
            if !row.connected {
                continue;
            }
            return self.row_map(row);
        }
        Map::new()
    }

    /// `focusedCardMap`.
    pub fn focused_card_map(&self) -> Map<String, Value> {
        if !self.focus.is_empty() {
            let found = self.card_map(&self.focus);
            if !found.is_empty() {
                return found;
            }
        }
        self.rows
            .first()
            .map(|r| self.row_map(r))
            .unwrap_or_default()
    }

    /// `shownName`: the name a card shows for its device, else `raw_name`; "Unnamed device" when
    /// that is blank too (gripe 49: the Device Bindings title reads this).
    pub fn shown_name(&self, guid: &str, raw_name: &str) -> String {
        let want = modules::guid_key(guid);
        let named = |row: &Card| {
            if row.name.is_empty() {
                raw_name.to_string()
            } else {
                row.name.clone()
            }
        };
        for row in &self.rows {
            if !want.is_empty() && modules::guid_key(&row.guid) == want && row.raw_name == raw_name
            {
                return modules::or_unnamed(&named(row));
            }
        }
        for row in &self.rows {
            if !raw_name.is_empty() && row.raw_name == raw_name {
                return modules::or_unnamed(&named(row));
            }
        }
        // No device asked for (no id, no name): nothing to name.
        if want.is_empty() && raw_name.trim().is_empty() {
            return raw_name.to_string();
        }
        modules::or_unnamed(raw_name)
    }

    /// `otherDestViews`: the other output cards as the JSON text QML reads.
    pub fn other_dest_views(&self, current_name: &str) -> String {
        let current = pytext::casefold(pytext::strip(current_name));
        let mut rows: Vec<Map<String, Value>> = Vec::new();
        let mut seen: BTreeSet<String> = BTreeSet::new();
        for row in &self.rows {
            if row.direction != "dest" {
                continue;
            }
            let name = pytext::strip(row.raw()).to_string();
            let folded = pytext::casefold(&name);
            if name.is_empty() || folded == current || seen.contains(&folded) {
                continue;
            }
            seen.insert(folded);
            let label = pytext::strip(if row.name.is_empty() {
                &name
            } else {
                &row.name
            });
            let mut item = Map::new();
            item.insert("name".into(), json!(name));
            item.insert("label".into(), json!(label));
            item.insert("guid".into(), json!(row.guid));
            rows.push(item);
        }
        rows.sort_by_key(|item| pytext::lower(item["name"].as_str().unwrap_or_default()));
        pyjson::dumps(
            &Value::Array(rows.into_iter().map(Value::Object).collect()),
            &Style::DEFAULT,
        )
    }

    /// Every card's "Driven by" again from the profile's actions.
    pub fn refresh_targets(&mut self, wires: &[Wire], bindings: &[CantSend]) {
        let before: Vec<String> = self.rows.iter().map(|r| r.target.clone()).collect();
        apply_bound_targets(&mut self.rows, wires);
        let mut changed = false;
        for idx in 0..self.rows.len() {
            if self.rows[idx].target != before[idx] {
                changed = true;
                self.data_changed(idx, idx, &[15]);
            }
        }
        if changed {
            self.fx(Effect::TargetsChanged);
        }
        self.refresh_cant_send(bindings);
    }

    /// The vJoy cards' states again (03 S159), after the profile, the claims or a module file
    /// changed.
    pub fn refresh_vjoy_states(&mut self, be: &dyn Cards) {
        let uses = be.usage_report(&vjoy_cards(&self.rows)).vjoy_uses;
        let changed = apply_vjoy_states(&mut self.rows, &uses);
        if !changed.is_empty() {
            // The cards are read again whole (their maps), as for a can't-send change.
            self.fx(Effect::CantSendChanged);
        }
    }

    /// Applies the can't-send list to the rows and tells the views which rows changed.
    pub fn refresh_cant_send(&mut self, bindings: &[CantSend]) {
        let changed = apply_cant_send(&mut self.rows, bindings);
        for idx in &changed {
            self.data_changed(*idx, *idx, &[22, 23]);
        }
        if !changed.is_empty() {
            self.fx(Effect::CantSendChanged);
        }
    }

    /// Cards show the user's name for their device at once (10 S7).
    pub fn follow_names(&mut self, be: &dyn Cards) {
        let mut changed = false;
        for idx in 0..self.rows.len() {
            let shown = card_name(be, &self.rows[idx].name_key, &self.rows[idx].raw_name);
            if shown != self.rows[idx].name {
                self.rows[idx].name = shown;
                changed = true;
                self.data_changed(idx, idx, &[2]);
            }
        }
        if changed {
            // Driven by lists the other cards by name.
            let report = be.usage_report(&[]);
            self.refresh_targets(&report.wires, &report.cant_send);
        }
        self.fx(Effect::NamesChanged);
    }

    /// `boundLine`: "Driven by: [..]" for a device, fresh as of now.
    pub fn bound_line(&mut self, be: &dyn Cards, device_name: &str) -> String {
        let report = be.usage_report(&[]);
        self.refresh_targets(&report.wires, &report.cant_send);
        for row in &self.rows {
            if row.raw() == device_name {
                let target = if row.target.is_empty() {
                    "nothing"
                } else {
                    &row.target
                };
                return format!("Driven by: [{target}]");
            }
        }
        "Driven by: [nothing]".to_string()
    }

    /// Every card read again without replacing the list.
    pub fn refresh_inplace(&mut self, st: &dyn Status, be: &dyn Cards) {
        self.fx(Effect::ClearClaimCaches);
        if self.rows.is_empty() {
            self.reload(st, be);
            return;
        }
        // One walk of the usages and one read of each module file for this refresh.
        let report = be.usage_report(&vjoy_cards(&self.rows));
        let reads = BuildReads::default();
        apply_bound_targets(&mut self.rows, &report.wires);
        for idx in 0..self.rows.len() {
            let name = if self.rows[idx].raw_name.is_empty() {
                self.rows[idx].name.clone()
            } else {
                self.rows[idx].raw_name.clone()
            };
            let guid = self.rows[idx].guid.clone();
            let file = be.module_reads(&reads, &name, &guid);
            self.rows[idx].photo = file.photo.clone();
            self.rows[idx].has_image = card_image(be, &self.rows[idx], &file);
            if self.rows[idx].tab == "xbox" {
                self.rows[idx].output_off = !be.xbox_output_on();
            }
            // By the card's device id: twins share a name (decision F4).
            let saved = file.saved;
            self.rows[idx].is_module = saved;
            self.rows[idx].is_stub = !saved;
            // Checked again: a file fixed elsewhere (History Restore) is no longer damaged
            // (03 S65). vJoy cards are not checked, as at a full reload.
            self.rows[idx].damaged = if saved && self.rows[idx].vjoy_id == 0 {
                file.damaged.clone()
            } else {
                String::new()
            };
            if saved {
                let (b, a, h) = file.counts;
                set_claimed_counts(&mut self.rows[idx], b, a, h);
            }
            self.rows[idx].status =
                card_status(&self.rows[idx], &|id| be.vjoy_in_use_elsewhere(id));
            self.data_changed(idx, idx, &[2, 6, 8, 9, 10, 11, 12, 13, 15, 21, 24]);
        }
        // Silent: ClaimsChanged below reads the cards again (03 S159).
        apply_vjoy_states(&mut self.rows, &report.vjoy_uses);
        self.fx(Effect::ClaimsChanged);
    }

    /// The card's last-input line. `claim_friendly` is `claim_friendly(claim,
    /// kind, hid)` ("" when none), `osc_address` is `_osc_address(guid, kind, hid)`.
    pub fn set_last(
        &mut self,
        row_index: usize,
        kind: &str,
        hid: i64,
        claim_friendly: &str,
        osc_address: &dyn Fn() -> String,
    ) {
        let hardware = format!("{kind} {hid}");
        let friendly = if !claim_friendly.is_empty() {
            claim_friendly.to_string()
        } else {
            let osc = osc_address();
            if !osc.is_empty() {
                osc
            } else {
                hardware
                    .replace("button", "Button")
                    .replace("axis", "Axis")
                    .replace("hat", "Hat")
            }
        };
        let slug = self.rows[row_index].slug.clone();
        // The same input again (an axis moving): the card already shows it.
        if self.last.get(&slug) == Some(&(friendly.clone(), hardware.clone())) {
            return;
        }
        self.last.insert(slug, (friendly, hardware));
        self.data_changed(row_index, row_index, &[18, 19]);
        self.fx(Effect::LastChanged);
    }

    /// The card of the event's device shows the input. `kind` is
    /// `kind_of(event_type)` ("" for none: a button), `identifier` is
    /// `int(identifier or 0)` or `None` where the call raised; `last_from_hid(direction)` is
    /// `gate.status_last_from_hid`; `source_claim_friendly(row, kind, hid)` is the claim's
    /// friendly name for it (the claim is the backend's cached read).
    pub fn apply_joy(
        &mut self,
        device_guid: &str,
        kind: &str,
        identifier: Option<i64>,
        last_from_hid: &dyn Fn(&str) -> bool,
        source_claim_friendly: &dyn Fn(&Card, &str, i64) -> String,
        osc_address: &dyn Fn(&str, &str, i64) -> String,
    ) {
        let guid = modules::guid_key(device_guid);
        let Some(idx) = self
            .rows
            .iter()
            .position(|r| modules::guid_key(&r.guid) == guid)
        else {
            return;
        };
        if !last_from_hid(&self.rows[idx].direction) {
            return;
        }
        let kind = if kind.is_empty() { "button" } else { kind };
        let Some(hid) = identifier else {
            return;
        };
        let friendly = source_claim_friendly(&self.rows[idx], kind, hid);
        let row_guid = self.rows[idx].guid.clone();
        self.set_last(idx, kind, hid, &friendly, &|| {
            osc_address(&row_guid, kind, hid)
        });
    }

    /// The card list read from the devices, in the saved order. The kept-stub
    /// release, the saved order and a renamed stick's layout are written after the read.
    pub fn reload(&mut self, st: &dyn Status, be: &dyn Cards) {
        gremlin_core::trace_response::timed("list.home_cards", || self.reload_cards(st, be));
    }

    fn reload_cards(&mut self, st: &dyn Status, be: &dyn Cards) {
        self.fx(Effect::ClearClaimCaches);
        // The module files this build has read, dropped when it ends.
        let reads = BuildReads::default();
        // Each card's image answer, by (device id, name): its module file was read already.
        let mut images: BTreeMap<(String, String), Option<bool>> = BTreeMap::new();
        let hidden = hidden_slugs(st);
        // The names of the hidden cards (Home menu, Hidden Cards).
        let mut hidden_names: BTreeMap<String, String> = BTreeMap::new();
        let show = show_stubs(st);
        let kept = kept_stubs(st);
        // Settings to change, written once the cards are built (GL-250).
        let mut released: BTreeSet<String> = BTreeSet::new();
        let mut rows: Vec<Card> = Vec::new();

        for dev in be.physical_devices() {
            let slug = be.card_key(&dev.name);
            if hidden.contains(&slug) {
                hidden_names.insert(slug, dev.name.clone());
                continue;
            }
            let file = be.module_reads(&reads, &dev.name, &dev.guid);
            images.insert((dev.guid.clone(), dev.name.clone()), file.image);
            let saved = file.saved;
            if !show_unconfigured(&slug, saved, show, &kept, &mut released) {
                continue;
            }
            let mut row = Card {
                slug,
                raw_name: dev.name.clone(),
                name_key: dev.guid.clone(),
                name: card_name(be, &dev.guid, &dev.name),
                guid: dev.guid.clone(),
                direction: "source".into(),
                tab: "physical".into(),
                bus: "DirectInput".into(),
                vid: format!("{:04X}", dev.vendor_id),
                pid: format!("{:04X}", dev.product_id),
                photo: file.photo.clone(),
                ..Card::default()
            };
            if saved {
                row.is_stub = false;
                row.is_module = true;
                row.damaged = file.damaged.clone();
                let (b, a, h) = file.counts;
                set_claimed_counts(&mut row, b, a, h);
                row.status = card_status(&row, &|id| be.vjoy_in_use_elsewhere(id));
            } else {
                row.is_stub = true;
                row.is_module = false;
                row.status = "Stub".into();
                row.buttons = dev.button_count;
                row.axes = dev.axis_count;
                row.hats = dev.hat_count;
            }
            rows.push(row);
        }

        // Devices seen before that are not plugged in (03 S96): a greyed card each, in the
        // saved order like the others, while Show disconnected is selected. A hidden one stays
        // hidden; its name is listed with the other hidden cards.
        if show_disconnected(st) {
            for gone in be.disconnected_devices_in(&reads) {
                let slug = be.card_key(&gone.name);
                if hidden.contains(&slug) {
                    hidden_names.insert(slug, gone.name.clone());
                    continue;
                }
                if rows.iter().any(|r| r.slug == slug) {
                    continue;
                }
                let (card, image) = disconnected_card(be, &reads, slug, &gone);
                images.insert((gone.guid.clone(), gone.name.clone()), image);
                rows.push(card);
            }
        }

        // Keyboard, OSC and the Logical Device always have a card, with or without a module
        // file (D-03-S71-ALWAYS); `show_unconfigured` here only releases a kept card.
        let extra = |rows: &mut Vec<Card>,
                     images: &mut BTreeMap<(String, String), Option<bool>>,
                     hidden_names: &mut BTreeMap<String, String>,
                     released: &mut BTreeSet<String>,
                     (slug, name, guid, tab, bus, direction): (
            &str,
            &str,
            String,
            &str,
            &str,
            &str,
        )| {
            if hidden.contains(slug) {
                hidden_names.insert(slug.to_string(), name.to_string());
                return;
            }
            let file = be.module_reads(&reads, name, &guid);
            images.insert((guid.clone(), name.to_string()), file.image);
            let saved = file.saved;
            show_unconfigured(slug, saved, show, &kept, released);
            let mut row = Card {
                slug: slug.to_string(),
                raw_name: name.to_string(),
                name_key: slug.to_string(),
                name: card_name(be, slug, name),
                guid: guid.clone(),
                direction: direction.to_string(),
                tab: tab.to_string(),
                bus: bus.to_string(),
                is_module: saved,
                is_stub: !saved,
                photo: file.photo.clone(),
                ..Card::default()
            };
            if saved {
                row.damaged = file.damaged.clone();
                let (b, a, h) = file.counts;
                set_claimed_counts(&mut row, b, a, h);
            }
            row.status = card_status(&row, &|id| be.vjoy_in_use_elsewhere(id));
            rows.push(row);
        };
        extra(
            &mut rows,
            &mut images,
            &mut hidden_names,
            &mut released,
            (
                "keyboard",
                "Keyboard",
                keyboard_guid(),
                "keyboard",
                "HID",
                "source",
            ),
        );
        extra(
            &mut rows,
            &mut images,
            &mut hidden_names,
            &mut released,
            ("osc", "OSC", osc_guid(), "osc", "OSC", "source"),
        );

        for vdev in be.vjoy_devices() {
            let name = format!("vJoy {}", vdev.vjoy_id);
            let slug = be.card_key(&name);
            if hidden.contains(&slug) {
                hidden_names.insert(slug, name);
                continue;
            }
            let file = be.module_reads(&reads, &name, &vdev.guid);
            images.insert((vdev.guid.clone(), name.clone()), file.image);
            let stub = !file.saved;
            let mut row = Card {
                slug,
                raw_name: name.clone(),
                name_key: vdev.guid.clone(),
                name: card_name(be, &vdev.guid, &name),
                guid: vdev.guid.clone(),
                direction: "dest".into(),
                tab: "physical".into(),
                bus: "DirectInput".into(),
                vjoy_id: vdev.vjoy_id,
                is_stub: stub,
                is_module: !stub,
                ..Card::default()
            };
            row.status = card_status(&row, &|id| be.vjoy_in_use_elsewhere(id));
            row.photo = file.photo.clone();
            if row.photo.is_empty() {
                row.photo = be.photo("vJoy", "");
            }
            if row.is_module {
                let (b, a, h) = file.counts;
                set_claimed_counts(&mut row, b, a, h);
            } else {
                row.buttons = vdev.button_count;
                row.axes = vdev.axis_count;
                row.hats = vdev.hat_count;
            }
            rows.push(row);
        }

        extra(
            &mut rows,
            &mut images,
            &mut hidden_names,
            &mut released,
            (
                "xbox",
                "Xbox 360 Controller",
                xbox_guid(),
                "xbox",
                "XInput",
                "dest",
            ),
        );
        // Always a card, as Keyboard and OSC (03 S71, D-04-LD-FILE).
        extra(
            &mut rows,
            &mut images,
            &mut hidden_names,
            &mut released,
            (
                "logical",
                "Logical Device",
                logical_guid(),
                "logical",
                "Logical",
                "source",
            ),
        );

        for row in rows.iter_mut() {
            let hint = images
                .get(&(row.guid.clone(), row.raw_name.clone()))
                .copied()
                .flatten();
            row.has_image = match hint {
                Some(image) => takes_image(row) && image,
                None => be.has_image(row),
            };
        }
        let output_on = be.xbox_output_on();
        for row in rows.iter_mut().filter(|r| r.tab == "xbox") {
            row.output_off = !output_on;
        }

        if self.focus.is_empty() && !rows.is_empty() {
            let src = rows
                .iter()
                .find(|r| r.direction == "source" && r.connected && r.status != "Stub")
                .or_else(|| rows.iter().find(|r| r.direction == "source" && r.connected))
                .or_else(|| rows.iter().find(|r| r.direction == "source"))
                .unwrap_or(&rows[0]);
            self.focus = src.slug.clone();
        }

        let saved_order = order_slugs(st);
        let renamed = renamed_cards(&saved_order, &rows, &hidden, &|g| be.old_card_key(g));
        let order = renamed_into_order(&saved_order, &renamed);
        if !order.is_empty() {
            // `{slug: index}`: a repeated slug keeps its last index.
            let mut rank: BTreeMap<&str, usize> = BTreeMap::new();
            for (index, slug) in order.iter().enumerate() {
                rank.insert(slug.as_str(), index);
            }
            let unknown = 1000 + rank.len();
            let keys: Vec<usize> = rows
                .iter()
                .map(|r| rank.get(r.slug.as_str()).copied().unwrap_or(unknown))
                .collect();
            let mut at: Vec<usize> = (0..rows.len()).collect();
            at.sort_by_key(|i| keys[*i]);
            rows = at.into_iter().map(|i| rows[i].clone()).collect();
        }
        let visible: Vec<String> = rows.iter().map(|r| r.slug.clone()).collect();
        let merged = merged_order(&order, &visible);

        // One walk of the usages gives the wires, the can't-send list and the vJoy senders.
        let report = be.usage_report(&vjoy_cards(&rows));
        apply_bound_targets(&mut rows, &report.wires);
        apply_cant_send(&mut rows, &report.cant_send);
        apply_vjoy_states(&mut rows, &report.vjoy_uses);

        self.fx(Effect::BeginReset);
        self.rows = rows;
        self.hidden_names = hidden_names;
        self.fx(Effect::EndReset);
        // Writes after the read, and only for values that changed.
        if !released.is_empty() {
            let left: BTreeSet<String> = kept.difference(&released).cloned().collect();
            set_kept_stubs(st, &left);
        }
        if !visible.is_empty() && merged != saved_order {
            set_order(st, &merged);
        }
        carry_renamed(st, &renamed);
        self.fx(Effect::FocusChanged);
        self.fx(Effect::PanesChanged);
        // Pages that ask the list (the Output View header, the Device Bindings page title)
        // read afresh after a full reload.
        self.fx(Effect::TargetsChanged);
        self.fx(Effect::NamesChanged);
    }
}

// The module-level pieces of the Output Configuration view (`viewConfigJson`,
// `saveViewConfig`).

/// `viewConfigJson`: the stored view over the defaults, as JSON text. `doc` is the module
/// file's document (`None` or `{}` when it is missing or damaged).
pub fn view_config_json(doc: Option<&Map<String, Value>>) -> String {
    let mut view = default_view_map();
    if let Some(Value::Object(raw)) = doc.and_then(|d| d.get("view")) {
        for (k, v) in raw {
            view.insert(k.clone(), v.clone());
        }
    }
    pyjson::dumps(&Value::Object(view), &Style::DEFAULT)
}

fn default_view_map() -> Map<String, Value> {
    match default_view() {
        Value::Object(map) => map,
        _ => Map::new(),
    }
}

/// `saveViewConfig`'s first checks: the text must be a JSON object. `None` where the save answers false.
pub fn parse_view_incoming(json_text: &str) -> Option<Map<String, Value>> {
    let text = if json_text.is_empty() {
        "{}"
    } else {
        json_text
    };
    match pyjson::parse(text) {
        Ok(Value::Object(map)) => Some(map),
        _ => None,
    }
}

/// `saveViewConfig`'s `change(doc)`: the stored view with the incoming keys over it.
pub fn apply_view(doc: &mut Map<String, Value>, incoming: &Map<String, Value>, name: &str) {
    let mut view = default_view_map();
    if let Some(Value::Object(raw)) = doc.get("view") {
        for (k, v) in raw {
            view.insert(k.clone(), v.clone());
        }
    }
    for (k, v) in incoming {
        view.insert(k.clone(), v.clone());
    }
    doc.insert("view".into(), Value::Object(view));
    if !doc.contains_key("kind") {
        doc.insert("kind".into(), json!("control.hardware"));
    }
    if !doc.contains_key("device") {
        doc.insert("device".into(), json!(name));
    }
}
