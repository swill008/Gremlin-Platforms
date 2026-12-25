// SPDX-License-Identifier: GPL-3.0-only

//! `OutputModuleDevices`: the vJoy choices the Map to
//! vJoy selector (`VJoySelector.qml`) offers, each vJoy output module's claim cut to the ids
//! the vJoy driver has (05 S118), and the binding that can't be sent (D-05-CANT-SEND). The
//! Qt object (`ui/src/output_devices_model.rs`) holds an [`OutputDevices`] and sends the
//! [`Event`]s each call answers as the object's signals. What the program knows comes
//! through the [`OutputDevicesPort`].

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use crate::event::InputType;
use crate::health::{control_label, vjoy_cant_send_words, UidOf};
use crate::modules::{kind_of, Claim, Kind};
use crate::references::{axis_long_name, IdKey};

#[cfg(test)]
mod tests;

/// One vJoy output module (`output.vjoy_modules()`: name and claim by vJoy number).
#[derive(Clone, Debug)]
pub struct OutputModuleInfo {
    pub vjoy_id: u32,
    pub name: String,
    pub claim: Claim,
}

/// What the program knows (the app's adapter over the engine's output module and the vJoy
/// driver; tests fake it).
pub trait OutputDevicesPort: Send + Sync {
    /// The vJoy output modules, one per vJoy device, by vJoy number, read fresh
    /// (`output.vjoy_modules`).
    fn vjoy_modules(&self) -> Vec<OutputModuleInfo>;
    /// What the vJoy driver gives each of `vjoy_ids` (`output.vjoy_driver_ids`), asked as
    /// one question for a whole build: the driver's device list once and each device's
    /// layout once. A device the program doesn't list is missing from the answer (or has
    /// every kind empty).
    fn vjoy_driver_snapshot(&self, vjoy_ids: &[u32]) -> BTreeMap<u32, DriverIds>;
    /// The OSC rows' `uid_of(kind, number)` (a claim's OSC names are by uid).
    fn osc_uid(&self, kind: Kind, number: u32) -> Option<String>;
    /// The same lookup for a whole build: OSC's module file is read and parsed at most once
    /// (when the first label asks), and every label of the build shares the answer. Nothing is
    /// kept after the build; the next build calls this again and reads fresh.
    fn osc_uids(&self) -> OscUids;
}

/// One build's `uid_of(kind, number)` over OSC's module file, read once.
pub type OscUids = Arc<dyn Fn(Kind, u32) -> Option<String> + Send + Sync>;

/// The ids the vJoy driver gives one device, by kind.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct DriverIds {
    pub axes: BTreeSet<u32>,
    pub buttons: BTreeSet<u32>,
    pub hats: BTreeSet<u32>,
}

impl DriverIds {
    /// The driver lists the device: it gives it ids of some kind.
    fn lists_device(&self) -> bool {
        !(self.axes.is_empty() && self.buttons.is_empty() && self.hats.is_empty())
    }
}

/// The ids of `kind` a vJoy output module's claim offers (05 S118): the claim cut to the ids
/// the vJoy driver gives the device. When the driver doesn't list the device (`None`, or no
/// ids of any kind) the module's own claim stands uncut, as the card keeps it ("available:
/// False"). A key claim is never cut.
pub fn claimed_ids(claim: &Claim, driver: Option<&DriverIds>, kind: Kind) -> BTreeSet<u32> {
    let own = claim.ids(kind);
    let Some(ids) = driver.filter(|ids| ids.lists_device()) else {
        return own;
    };
    let has = match kind {
        Kind::Axis => &ids.axes,
        Kind::Button => &ids.buttons,
        Kind::Hat => &ids.hats,
        Kind::Key => return own,
    };
    own.intersection(has).copied().collect()
}

/// What a call changed, in the order its signals are sent.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Event {
    ChoicesChanged,
    ValidTypesChanged,
    /// `currentSelectionChanged(vjoy_id, input type name, input_id)`.
    CurrentSelectionChanged(i64, String, i64),
    /// `currentValuesChanged(vjoy name, input name)`.
    CurrentValuesChanged(String, String),
}

/// `OutputModuleDevices.InputOption`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct InputOption {
    pub vjoy_id: i64,
    pub input_type: InputType,
    pub input_id: i64,
    pub module_name: String,
    pub input_label: String,
    /// A binding that can't be sent: shown "⚠ <Control>" in red; `reason` is its tooltip.
    pub unclaimed: bool,
    pub reason: String,
}

impl InputOption {
    fn new(vjoy_id: i64, input_type: InputType, input_id: i64) -> Self {
        Self {
            vjoy_id,
            input_type,
            input_id,
            module_name: String::new(),
            input_label: String::new(),
            unclaimed: false,
            reason: String::new(),
        }
    }

    fn nothing() -> Self {
        Self::new(0, InputType::Invalid, 0)
    }

    pub fn vjoy_str(&self) -> String {
        if self.module_name.is_empty() {
            format!("vJoy {}", self.vjoy_id)
        } else {
            self.module_name.clone()
        }
    }

    pub fn input_str(&self) -> String {
        if !self.input_label.is_empty() {
            return self.input_label.clone();
        }
        if self.input_type == InputType::Invalid || self.input_id == 0 {
            return String::new();
        }
        input_to_ui_string(self.input_type, self.input_id)
    }

    fn same_target(&self, other: &Self) -> bool {
        (self.vjoy_id, self.input_type, self.input_id)
            == (other.vjoy_id, other.input_type, other.input_id)
    }
}

/// `common.input_to_ui_string` for a number id: "X Axis", "Button 3". A keyboard key has no
/// number id (the old program asserted a tuple there): "".
fn input_to_ui_string(input_type: InputType, id: i64) -> String {
    match input_type {
        InputType::JoystickAxis => axis_long_name(&IdKey::Num(id)),
        InputType::Keyboard => String::new(),
        other => {
            let name = other.name();
            let mut chars = name.chars();
            let first = chars.next().map(|c| c.to_uppercase().collect::<String>());
            format!("{}{} {id}", first.unwrap_or_default(), chars.as_str())
        }
    }
}

/// One entry of `_dest_modules()`: a vJoy output module with its claim cut to the driver.
#[derive(Clone, Debug)]
struct DestModule {
    name: String,
    claim: Claim,
    available: bool,
}

/// What one picker build reads: every vJoy output module with its claim cut to the driver.
#[derive(Clone)]
pub struct PickerSnapshot {
    modules: Vec<(i64, DestModule)>,
    osc: OscUids,
}

impl std::fmt::Debug for PickerSnapshot {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("PickerSnapshot")
            .field("modules", &self.modules)
            .finish_non_exhaustive()
    }
}

/// `OutputModuleDevices`.
pub struct OutputDevices {
    port: Arc<dyn OutputDevicesPort>,
    valid_types: Vec<InputType>,
    current: InputOption,
    choices: BTreeMap<i64, Vec<InputOption>>,
    modules: BTreeMap<i64, DestModule>,
    /// The flagged binding that can't be sent, listed so the combos show it.
    unclaimed: Option<InputOption>,
    /// The list was read as the picker was made and no call has used it yet: the first types
    /// pass (`VJoySelector.qml` passes its types as it is made, the same build) sorts that list
    /// by the types instead of reading the modules again. Any other call ends it.
    made_unused: bool,
    /// The OSC names of the last build (the snapshot's, read once for all its labels).
    osc: OscUids,
}

impl OutputDevices {
    /// A picker over `port` with its list read (its `choicesChanged` has no
    /// listener yet).
    pub fn new(port: Arc<dyn OutputDevicesPort>) -> Self {
        let mut devices = Self {
            port,
            valid_types: Vec::new(),
            current: InputOption::nothing(),
            choices: BTreeMap::new(),
            modules: BTreeMap::new(),
            unclaimed: None,
            made_unused: false,
            osc: Arc::new(|_, _| None),
        };
        devices.update_choices();
        devices.made_unused = true;
        devices
    }

    /// The claim cut to the ids the vJoy device has; a vJoy the driver
    /// doesn't list is "available: False" and keeps its output module's own claim.
    fn dest_modules(port: &dyn OutputDevicesPort) -> Vec<(i64, DestModule)> {
        let modules = port.vjoy_modules();
        let wanted: Vec<u32> = modules.iter().map(|m| m.vjoy_id).collect();
        let mut driver = port.vjoy_driver_snapshot(&wanted);
        modules
            .into_iter()
            .map(|module| {
                let ids = driver.remove(&module.vjoy_id).unwrap_or_default();
                let available = ids.lists_device();
                let cut = |kind| claimed_ids(&module.claim, Some(&ids), kind);
                let claim = Claim {
                    axes: cut(Kind::Axis),
                    buttons: cut(Kind::Button),
                    hats: cut(Kind::Hat),
                    ..module.claim.clone()
                };
                (
                    i64::from(module.vjoy_id),
                    DestModule {
                        name: module.name,
                        claim,
                        available,
                    },
                )
            })
            .collect()
    }

    /// One read of the output modules and the driver, for a picker build; several pickers
    /// rebuilding for one notice share it (it is thrown away after, never kept).
    pub fn snapshot(port: &dyn OutputDevicesPort) -> PickerSnapshot {
        PickerSnapshot {
            modules: crate::trace_response::timed("list.vjoy_picker", || Self::dest_modules(port)),
            osc: port.osc_uids(),
        }
    }

    fn uid_of(&self) -> impl Fn(Kind, u32) -> Option<String> + '_ {
        |kind, number| self.port.osc_uid(kind, number)
    }

    fn label_of(osc: &OscUids, claim: &Claim, input_type: InputType, input_id: i64) -> String {
        let uid = |kind, number| osc(kind, number);
        let uid: UidOf<'_> = &uid;
        control_label(claim, kind_of(input_type), input_id, uid)
    }

    /// Why this binding can't be sent; "" when it can. Judged on this picker's
    /// own list, so the flag and the list agree.
    fn reason(&self, selection: &InputOption) -> String {
        let module = self.modules.get(&selection.vjoy_id);
        let available = module.is_some_and(|m| m.available);
        let empty = Claim::default();
        let claim = module.map_or(&empty, |m| &m.claim);
        let kind = kind_of(selection.input_type);
        let ids: Vec<u32> = match kind {
            Some(kind) if available => claim.ids(kind).into_iter().collect(),
            _ => Vec::new(),
        };
        let off = module.is_some() && !available;
        let uid = self.uid_of();
        vjoy_cant_send_words(
            selection.vjoy_id,
            kind,
            selection.input_id,
            claim,
            &ids,
            off,
            &uid,
        )
        .unwrap_or_default()
    }

    /// Updates the choices (the slot behind the can't-send notice).
    pub fn update_choices(&mut self) -> Vec<Event> {
        let snapshot = Self::snapshot(self.port.as_ref());
        self.update_choices_from(&snapshot)
    }

    /// [`Self::update_choices`] over a snapshot already read (the notice builds one for all
    /// the live pickers).
    pub fn update_choices_from(&mut self, snapshot: &PickerSnapshot) -> Vec<Event> {
        self.made_unused = false;
        self.modules.clear();
        self.choices.clear();
        self.osc = Arc::clone(&snapshot.osc);
        for (vjoy_id, module) in snapshot.modules.iter().cloned() {
            let mut options = Vec::new();
            for &input_type in &self.valid_types {
                let ids = kind_of(input_type)
                    .map(|kind| module.claim.ids(kind))
                    .unwrap_or_default();
                for id in ids {
                    let mut option = InputOption::new(vjoy_id, input_type, i64::from(id));
                    option.module_name = module.name.clone();
                    option.input_label =
                        Self::label_of(&snapshot.osc, &module.claim, input_type, i64::from(id));
                    options.push(option);
                }
            }
            self.choices.insert(vjoy_id, options);
            self.modules.insert(vjoy_id, module);
        }
        if self.current.input_type == InputType::Invalid {
            vec![Event::ChoicesChanged]
        } else {
            let current = self.current.clone();
            self.transfer(&current, true)
        }
    }

    /// `setState(vjoy_name, input_name)`: the combos' text.
    pub fn set_state(&mut self, vjoy_name: &str, input_name: &str) -> Vec<Event> {
        self.made_unused = false;
        let new = self.parse_state(vjoy_name, input_name);
        if new.vjoy_id == 0 {
            return Vec::new();
        }
        if !new.unclaimed {
            // The user moved off the flagged saved wire (D-05-VJOY-SWITCH).
            self.unclaimed = None;
        }
        self.transfer(&new, true)
    }

    /// `setInitialState(vjoy_id, input_type, input_id)`: the saved binding. An input type
    /// name `InputType.to_enum` refuses is an `Err` (the old program raised; the flagged
    /// binding was already dropped). Device -1 is "no output chosen" (a damaged vJoy condition,
    /// 05 S107): the boxes stay empty and nothing is picked for the user.
    pub fn set_initial_state(
        &mut self,
        vjoy_id: i64,
        input_type: &str,
        input_id: i64,
    ) -> Result<Vec<Event>, String> {
        self.made_unused = false;
        self.unclaimed = None;
        let input_type = input_type_of(input_type)?;
        if vjoy_id < 0 {
            self.current = InputOption::nothing();
            return Ok(vec![
                Event::ChoicesChanged,
                Event::CurrentValuesChanged(String::new(), String::new()),
            ]);
        }
        Ok(self.transfer(&InputOption::new(vjoy_id, input_type, input_id), false))
    }

    fn parse_state(&self, vjoy_name: &str, input_name: &str) -> InputOption {
        if let Some(flagged) = &self.unclaimed {
            if flagged.vjoy_str() == vjoy_name && flagged.input_str() == input_name {
                return flagged.clone();
            }
        }
        for options in self.choices.values() {
            if let Some(option) = options
                .iter()
                .find(|o| o.vjoy_str() == vjoy_name && o.input_str() == input_name)
            {
                return option.clone();
            }
        }
        // Another vJoy picked while the input box still shows the old one's output: the same
        // control there (its label can differ), else that vJoy, same type, id 0 so the
        // transfer picks for it (S136).
        let current = &self.current;
        for (vjoy_id, module) in &self.modules {
            let name = module.name.as_str();
            let shown = if name.is_empty() {
                format!("vJoy {vjoy_id}")
            } else {
                name.to_owned()
            };
            if shown != vjoy_name {
                continue;
            }
            let same = self.choices.get(vjoy_id).and_then(|options| {
                options
                    .iter()
                    .find(|o| o.input_type == current.input_type && o.input_id == current.input_id)
            });
            if let Some(same) = same {
                return same.clone();
            }
            let mut option = InputOption::new(*vjoy_id, current.input_type, 0);
            option.module_name = name.to_owned();
            return option;
        }
        InputOption::nothing()
    }

    fn transfer(&mut self, selection: &InputOption, allow_invalid: bool) -> Vec<Event> {
        let mut new = InputOption::nothing();
        let options: Vec<InputOption> = self
            .choices
            .get(&selection.vjoy_id)
            .cloned()
            .unwrap_or_default();
        let found = options
            .iter()
            .find(|o| o.input_type == selection.input_type && o.input_id == selection.input_id)
            .cloned();
        let previous = self.current.clone();
        if let Some(found) = found {
            new = found;
        } else if self.keeps_unclaimed(selection) {
            // Never re-point a saved wire: keep it and flag it.
            new = self.flag_unclaimed(selection);
        } else if !options.is_empty() {
            // Same control type first (D-05-VJOY-SWITCH).
            new = options
                .iter()
                .find(|o| o.input_type == selection.input_type)
                .unwrap_or(&options[0])
                .clone();
        } else if allow_invalid {
            let name = self
                .modules
                .get(&selection.vjoy_id)
                .map(|m| m.name.clone())
                .unwrap_or_default();
            new = InputOption::new(selection.vjoy_id, InputType::Invalid, 0);
            new.module_name = name;
        } else if let Some(first) = self.choices.values().find_map(|options| options.first()) {
            new = first.clone();
        }
        if !new.unclaimed && self.keeps_unclaimed(&new) && !self.reason(&new).is_empty() {
            // Listed, but its vJoy is turned off.
            new = self.flag_unclaimed(&new);
        }
        self.unclaimed = new.unclaimed.then(|| new.clone());
        self.current = new.clone();
        let mut events = vec![
            Event::ChoicesChanged,
            Event::CurrentValuesChanged(new.vjoy_str(), new.input_str()),
        ];
        if new.unclaimed && (!allow_invalid || previous.same_target(&new)) {
            // The saved binding as it is: nothing to write back.
            return events;
        }
        if new.vjoy_id != 0 && new.input_id != 0 {
            events.push(Event::CurrentSelectionChanged(
                new.vjoy_id,
                new.input_type.name().to_owned(),
                new.input_id,
            ));
        }
        events
    }

    /// A complete saved output of a type this action uses.
    fn keeps_unclaimed(&self, selection: &InputOption) -> bool {
        selection.vjoy_id != 0
            && selection.input_id != 0
            && self.valid_types.contains(&selection.input_type)
    }

    fn flag_unclaimed(&mut self, selection: &InputOption) -> InputOption {
        let (name, label) = match self.modules.get(&selection.vjoy_id) {
            None => (
                format!("vJoy {} (no output module)", selection.vjoy_id),
                input_to_ui_string(selection.input_type, selection.input_id),
            ),
            Some(module) => {
                let name = if module.name.is_empty() {
                    format!("vJoy {}", selection.vjoy_id)
                } else {
                    module.name.clone()
                };
                (
                    name,
                    Self::label_of(
                        &self.port.osc_uids(),
                        &module.claim,
                        selection.input_type,
                        selection.input_id,
                    ),
                )
            }
        };
        let mut flagged =
            InputOption::new(selection.vjoy_id, selection.input_type, selection.input_id);
        flagged.module_name = name;
        flagged.input_label = format!("⚠ {label}");
        flagged.unclaimed = true;
        flagged.reason = self.reason(selection);
        self.unclaimed = Some(flagged.clone());
        flagged
    }

    // ---- the properties ---------------------------------------------------------------

    /// `vjoyDevices`.
    pub fn vjoy_devices(&self) -> Vec<String> {
        let mut names: Vec<String> = Vec::new();
        for (vjoy_id, options) in &self.choices {
            let name = options.first().map_or_else(
                || {
                    let module = self.modules.get(vjoy_id).map(|m| m.name.as_str());
                    match module {
                        Some(name) if !name.is_empty() => name.to_owned(),
                        _ => format!("vJoy {vjoy_id}"),
                    }
                },
                InputOption::vjoy_str,
            );
            if !names.contains(&name) {
                names.push(name);
            }
        }
        if let Some(flagged) = &self.unclaimed {
            let name = flagged.vjoy_str();
            if !names.contains(&name) {
                names.push(name);
            }
        }
        names
    }

    /// `inputChoices`.
    pub fn input_choices(&self) -> Vec<String> {
        let options: &[InputOption] = self
            .choices
            .get(&self.current.vjoy_id)
            .map_or(&[], Vec::as_slice);
        let flagged = self.unclaimed.as_ref().filter(|f| {
            f.vjoy_id == self.current.vjoy_id && self.valid_types.contains(&f.input_type)
        });
        let Some(flagged) = flagged else {
            return options
                .iter()
                .map(InputOption::input_str)
                .filter(|s| !s.is_empty())
                .collect();
        };
        // The flagged binding once, in place of its plain entry.
        let mut labels: Vec<String> = options
            .iter()
            .filter(|o| !o.same_target(flagged))
            .map(InputOption::input_str)
            .filter(|s| !s.is_empty())
            .collect();
        labels.push(flagged.input_str());
        labels
    }

    /// `currentUnclaimed`.
    pub fn current_unclaimed(&self) -> bool {
        self.current.unclaimed
    }

    /// `currentReason`: the tooltip of a binding that can't be sent ("" when it can).
    pub fn current_reason(&self) -> String {
        if self.current.unclaimed {
            self.current.reason.clone()
        } else {
            String::new()
        }
    }

    /// `validTypes`.
    pub fn valid_types(&self) -> Vec<String> {
        self.valid_types
            .iter()
            .map(|t| t.name().to_owned())
            .collect()
    }

    /// `validTypes = [...]`: an unknown name is an `Err` (the old program raised before changing
    /// anything). The first pass after the picker is made sorts the list read as it was made
    /// (one read for the whole build); every later change reads the modules again.
    pub fn set_valid_types(&mut self, names: &[String]) -> Result<Vec<Event>, String> {
        let made_unused = std::mem::take(&mut self.made_unused);
        let types = names
            .iter()
            .map(|name| input_type_of(name))
            .collect::<Result<Vec<_>, _>>()?;
        if types == self.valid_types {
            return Ok(Vec::new());
        }
        self.valid_types = types;
        let mut events = vec![Event::ValidTypesChanged];
        if made_unused {
            let made = PickerSnapshot {
                modules: std::mem::take(&mut self.modules).into_iter().collect(),
                osc: Arc::clone(&self.osc),
            };
            events.extend(self.update_choices_from(&made));
        } else {
            events.extend(self.update_choices());
        }
        Ok(events)
    }

    /// `hasValidVJoyDevices`.
    pub fn has_valid(&self) -> bool {
        !self.modules.is_empty()
    }
}

/// `InputType.to_enum`: the name as it is (it is lower-cased, not trimmed).
fn input_type_of(name: &str) -> Result<InputType, String> {
    if name.trim() != name {
        return Err("Invalid type in lookup".to_owned());
    }
    InputType::from_name(name).map_err(|e| e.to_string())
}
