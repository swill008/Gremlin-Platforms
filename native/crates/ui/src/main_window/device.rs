// SPDX-License-Identifier: GPL-3.0-only

//! `gremlin/ui/device.py` as Qt-free rules (H25 part a; spec 01 S-main-window, 02 S10, S-input
//! labels): `InputIdentifier`, `DeviceListModel` and `Device` (the per-device input list and
//! its identifier cache). Each method has the same name in snake case as the old Python method; the file and
//! line of the old code is named where it is not obvious.
//!
//! No Qt. What the rules read from outside the file comes in through two small traits, so the
//! tests can drive the rules over fakes and the Qt model implements them over the
//! owners (hardware, the device database, the profile, the OSC rows, the shown-name rule):
//!
//! - [`DeviceFacts`]: names, labels and hardware counts ([`InputIdentifier`], [`Device`]).
//! - [`DeviceSource`]: the device lists ([`DeviceListRules`]).
//!
//! Signals and model resets the Python object emits come back in order from `take_emits`,
//! so the Qt model can emit the same ones in the same order. Where Python raises, the rules
//! return a [`PyError`] with the signals sent up to that point still queued (a
//! `beginResetModel` without its `endResetModel` is what Python does too).

use super::{py_index, PyError};
use gremlin_core::event::{InputType, UUID_KEYBOARD, UUID_LOGICAL_DEVICE};
use gremlin_core::modules::{guid_key, UUID_OSC};
use gremlin_core::references::IdKey;
use std::collections::HashMap;

/// What a device reports: the counts and the axis indices of its axis map (`DeviceSummary`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct DeviceInfo {
    pub axis_count: i64,
    pub button_count: i64,
    pub hat_count: i64,
    /// `device_info.axis_map[i].axis_index`, in map order.
    pub axis_indices: Vec<i64>,
    /// `str(device_info.device_guid)`, as the device library writes it ("" when the
    /// facts do not say: the id as given is shown as a uuid).
    pub guid_text: String,
}

/// What `InputIdentifier` and `Device` read from the owners.
pub trait DeviceFacts {
    /// `osc_persist.osc_label(input_type, input_id)`.
    fn osc_label(&self, input_type: InputType, input_id: i64) -> Result<String, PyError>;
    /// `device_aliases.shown_name(guid)`: alias, twin name or vJoy number.
    fn shown_name(&self, guid: &str) -> Result<String, PyError>;
    /// `references.input_label(input_type, input_id, device_guid)`: the one input naming
    /// (core `references::input_label` with the device database name applied).
    fn input_label(
        &self,
        input_type: InputType,
        input_id: &IdKey,
        guid: &str,
    ) -> Result<String, PyError>;
    /// `hardware.device_info(guid)`: `Err` of class `ValueError` is "no such device".
    fn device_info(&self, guid: &str) -> Result<DeviceInfo, PyError>;
    /// `DeviceDatabase().get_mapping(device)` (`Device` keeps the mapping for its input
    /// names); `Err` of class `ValueError` clears the device as `device_info` does.
    fn load_mapping(&self, guid: &str) -> Result<(), PyError>;
}

// ---- InputIdentifier --------------------------------------------------------------------

/// The identifier of one input item (`device.py:51`). The Qt object holds one of these and
/// emits `changed` whenever `signal.deviceNamesChanged` fires (the label carries the device's
/// shown name).
#[derive(Debug, Clone, PartialEq)]
pub struct InputIdentifier {
    /// `str(uuid)`, lower case with dashes; `None` is Python's `None`.
    device_guid: Option<String>,
    input_type: Option<InputType>,
    input_id: Option<IdKey>,
}

/// Python's `uuid.UUID` text for a device id: lower case, dashes at 8-4-4-4-12.
pub fn uuid_text(guid: &str) -> String {
    let key = guid_key(guid);
    if key.len() != 32 {
        return guid.to_owned();
    }
    format!(
        "{}-{}-{}-{}-{}",
        &key[..8],
        &key[8..12],
        &key[12..16],
        &key[16..20],
        &key[20..]
    )
}

/// `int(value)` of an input id: a tuple (a key) is a `TypeError`.
fn py_int(id: &IdKey) -> Result<i64, PyError> {
    match id {
        IdKey::Num(n) => Ok(*n),
        _ => Err(PyError::new(
            "TypeError",
            "int() argument must be a string, a bytes-like object or a real number, not 'tuple'",
        )),
    }
}

impl Default for InputIdentifier {
    /// `InputIdentifier()`: no input.
    fn default() -> Self {
        Self::new(None, None, None)
    }
}

impl InputIdentifier {
    pub fn new(
        device_guid: Option<&str>,
        input_type: Option<InputType>,
        input_id: Option<IdKey>,
    ) -> Self {
        Self {
            device_guid: device_guid.map(uuid_text),
            input_type,
            input_id,
        }
    }

    pub fn device_guid(&self) -> Option<&str> {
        self.device_guid.as_deref()
    }

    pub fn input_type(&self) -> Option<InputType> {
        self.input_type
    }

    pub fn input_id(&self) -> Option<&IdKey> {
        self.input_id.as_ref()
    }

    /// `isValid`: all three parts are set.
    pub fn is_valid(&self) -> bool {
        self.device_guid.is_some() && self.input_type.is_some() && self.input_id.is_some()
    }

    fn is_device(&self, wanted: &str) -> bool {
        self.device_guid
            .as_deref()
            .is_some_and(|g| guid_key(g) == guid_key(wanted))
    }

    /// `label`: "No input", "OSC - /fire", or "<device> - <input>".
    pub fn label(&self, facts: &dyn DeviceFacts) -> Result<String, PyError> {
        let (Some(guid), Some(input_type), Some(input_id)) =
            (&self.device_guid, self.input_type, &self.input_id)
        else {
            return Ok("No input".to_owned());
        };
        if self.is_device(UUID_OSC) {
            return facts.osc_label(input_type, py_int(input_id)?);
        }
        let device_name = if self.is_device(UUID_LOGICAL_DEVICE) {
            "Logical Device".to_owned()
        } else if self.is_device(UUID_KEYBOARD) {
            "Keyboard".to_owned()
        } else {
            facts.shown_name(guid)?
        };
        let control = facts.input_label(input_type, input_id, guid)?;
        Ok(format!("{device_name} - {control}"))
    }

    /// `linear_index`: the input's place in the device's axes, buttons and hats.
    pub fn linear_index(&self, facts: &dyn DeviceFacts) -> Result<i64, PyError> {
        let (Some(guid), Some(input_type), Some(input_id)) =
            (&self.device_guid, self.input_type, &self.input_id)
        else {
            return Err(PyError::gremlin(
                "Cannot compute linear index of invalid input",
            ));
        };
        if self.is_device(UUID_OSC) {
            // osc_persist.osc_linear_index: max(int(id) - 1, 0)
            return Ok((py_int(input_id)? - 1).max(0));
        }
        let info = facts.device_info(guid)?;
        let minus_one = || match input_id {
            IdKey::Num(n) => Ok(n - 1),
            _ => Err(PyError::new(
                "TypeError",
                "unsupported operand type(s) for -: 'tuple' and 'int'",
            )),
        };
        match input_type {
            InputType::JoystickAxis => {
                for (i, axis) in info.axis_indices.iter().enumerate() {
                    if matches!(input_id, IdKey::Num(n) if n == axis) {
                        return Ok(i as i64);
                    }
                }
                Err(PyError::gremlin("Invalid axis id for device"))
            }
            InputType::JoystickButton => Ok(info.axis_count + minus_one()?),
            InputType::JoystickHat => Ok(info.axis_count + info.button_count + minus_one()?),
            _ => Err(PyError::gremlin("Invalid input type for device")),
        }
    }
}

// ---- DeviceListModel --------------------------------------------------------------------

/// `Qt.UserRole`.
pub const USER_ROLE: i32 = 256;

/// One device row of the list (the fields `DeviceListModel.data` reads).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeviceRow {
    pub guid: String,
    pub axis_count: i64,
    pub button_count: i64,
    pub hat_count: i64,
    pub product_id: i64,
    pub vendor_id: i64,
    pub joystick_id: i64,
    pub vjoy_id: i64,
}

/// `gremlin.device_initialization`: the device lists and the shown name.
pub trait DeviceSource {
    fn input_devices(&self) -> Result<Vec<DeviceRow>, PyError>;
    fn physical_devices(&self) -> Result<Vec<DeviceRow>, PyError>;
    fn vjoy_devices(&self) -> Result<Vec<DeviceRow>, PyError>;
    fn joystick_devices(&self) -> Result<Vec<DeviceRow>, PyError>;
    /// Every device Windows reports, each with its note.
    fn information_devices(&self) -> Result<Vec<(DeviceRow, String)>, PyError>;
    fn shown_name(&self, guid: &str) -> Result<String, PyError>;
    /// The device has a module here: it can be edited while it isn't plugged in (02 S33).
    fn has_module(&self, _guid: &str) -> Result<bool, PyError> {
        Ok(false)
    }
}

/// A signal or reset the Python model sends, in order.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Emit {
    /// `beginResetModel()`.
    BeginReset,
    /// `endResetModel()`.
    EndReset,
    /// `dataChanged(index(first), index(last), roles)`; `last` is -1 for an empty list.
    DataChanged {
        first: i64,
        last: i64,
        roles: Vec<i32>,
    },
    DeviceTypeChanged,
    DeviceChanged,
    /// `LogicalDeviceSelectorModel.inputsChanged`.
    InputsChanged,
    /// `LogicalDeviceSelectorModel.selectionChanged`.
    SelectionChanged,
    /// `DeviceAxisSeries.windowSizeChanged`.
    WindowSizeChanged,
}

/// What `data()` gives back.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Cell {
    Text(String),
    Int(i64),
}

/// Python's `f"{value:04X}"`.
fn hex4(value: i64) -> String {
    if value < 0 {
        format!("-{:03X}", value.unsigned_abs())
    } else {
        format!("{value:04X}")
    }
}

/// The role names of `DeviceListModel.roles`, in role order (role = `USER_ROLE` + 1..=10).
pub const LIST_ROLES: [&str; 10] = [
    "name", "axes", "buttons", "hats", "pid", "vid", "guid", "joy_id", "vjoy_id", "note",
];

/// `DeviceListModel` (`device.py:152`).
pub struct DeviceListRules {
    selected_index: i64,
    devices: Vec<DeviceRow>,
    notes: Vec<String>,
    device_types: String,
    emits: Vec<Emit>,
}

impl DeviceListRules {
    /// The constructor: the input devices are read, then the "all" list (the constructor's
    /// `_reload_devices`; the first read is dropped as in Python).
    pub fn new(source: &dyn DeviceSource) -> Result<Self, PyError> {
        let mut model = Self {
            selected_index: -1,
            devices: source.input_devices()?,
            notes: Vec::new(),
            device_types: "all".to_owned(),
            emits: Vec::new(),
        };
        model.reload_devices(source)?;
        // Nobody listens yet: the constructor's signals are not seen.
        model.emits.clear();
        Ok(model)
    }

    /// The signals sent since the last call, in order.
    pub fn take_emits(&mut self) -> Vec<Emit> {
        std::mem::take(&mut self.emits)
    }

    /// `roleNames()`: (role, name) pairs.
    pub fn role_names() -> Vec<(i32, &'static str)> {
        LIST_ROLES
            .iter()
            .enumerate()
            .map(|(i, name)| (USER_ROLE + 1 + i as i32, *name))
            .collect()
    }

    /// `rowCount()`.
    pub fn row_count(&self) -> usize {
        self.devices.len()
    }

    /// `update_model` (slot): the connected devices or the profile changed.
    pub fn update_model(&mut self, source: &dyn DeviceSource) -> Result<(), PyError> {
        self.reload_devices(source)
    }

    /// `_names_changed` (slot): a device's shown name changed; the rows' names are read
    /// again, the list stays.
    pub fn names_changed(&mut self) {
        if !self.devices.is_empty() {
            self.emits.push(Emit::DataChanged {
                first: 0,
                last: self.devices.len() as i64 - 1,
                roles: vec![USER_ROLE + 1],
            });
        }
    }

    /// `data(index, role)` with `index.row()` as `row`.
    pub fn data(&self, source: &dyn DeviceSource, row: i64, role: i32) -> Result<Cell, PyError> {
        let known = (USER_ROLE + 1..=USER_ROLE + 10).contains(&role);
        if !known {
            return Ok(Cell::Text("Unknown".to_owned()));
        }
        let at = py_index(self.devices.len(), row).ok_or_else(PyError::index)?;
        let device = &self.devices[at];
        match LIST_ROLES[(role - USER_ROLE - 1) as usize] {
            "name" => Ok(Cell::Text(source.shown_name(&device.guid)?)),
            "note" => {
                // `self._notes[row] if row < len(self._notes) else ""`
                if row < self.notes.len() as i64 {
                    let note = py_index(self.notes.len(), row).ok_or_else(PyError::index)?;
                    Ok(Cell::Text(self.notes[note].clone()))
                } else {
                    Ok(Cell::Text(String::new()))
                }
            }
            "axes" => Ok(Cell::Int(device.axis_count)),
            "buttons" => Ok(Cell::Int(device.button_count)),
            "hats" => Ok(Cell::Int(device.hat_count)),
            "pid" => Ok(Cell::Text(hex4(device.product_id))),
            "vid" => Ok(Cell::Text(hex4(device.vendor_id))),
            "guid" => Ok(Cell::Text(device.guid.clone())),
            "joy_id" => Ok(Cell::Int(device.joystick_id)),
            "vjoy_id" => Ok(Cell::Int(device.vjoy_id)),
            _ => Ok(Cell::Text("Unknown".to_owned())),
        }
    }

    fn reload_devices(&mut self, source: &dyn DeviceSource) -> Result<(), PyError> {
        self.emits.push(Emit::BeginReset);
        self.notes = Vec::new();
        match self.device_types.as_str() {
            "physical" => self.devices = source.physical_devices()?,
            "virtual" => self.devices = source.vjoy_devices()?,
            "input" => self.devices = source.input_devices()?,
            "all" => self.devices = source.joystick_devices()?,
            "information" => {
                let rows = source.information_devices()?;
                self.devices = rows.iter().map(|(dev, _)| dev.clone()).collect();
                self.notes = rows.into_iter().map(|(_, note)| note).collect();
            }
            // Any other text leaves the list as it was.
            _ => {}
        }
        self.emits.push(Emit::EndReset);
        Ok(())
    }

    /// `deviceType` setter (`_change_device_type`).
    pub fn set_device_type(
        &mut self,
        source: &dyn DeviceSource,
        types: &str,
    ) -> Result<(), PyError> {
        if types == self.device_types {
            return Ok(());
        }
        self.device_types = types.to_owned();
        self.reload_devices(source)?;
        self.emits.push(Emit::DeviceTypeChanged);
        Ok(())
    }

    /// `deviceType` getter.
    pub fn device_type(&self) -> &str {
        &self.device_types
    }

    /// `selectedIndex` getter.
    pub fn selected_index(&self) -> i64 {
        self.selected_index
    }

    /// `selectedIndex` setter: no signal is sent (`selectedIndexChanged` is declared but
    /// never emitted in Python).
    pub fn set_selected_index(&mut self, index: i64) {
        if 0 <= index && index < self.devices.len() as i64 && index != self.selected_index {
            self.selected_index = index;
        }
    }
}

// ---- Device -----------------------------------------------------------------------------

/// The roles of `Device.roles`: `name` is `USER_ROLE + 1`, `description` `USER_ROLE + 5`.
pub const DEVICE_ROLE_NAME: i32 = USER_ROLE + 1;
pub const DEVICE_ROLE_DESCRIPTION: i32 = USER_ROLE + 5;

/// What `Device` reads from the profile and the device database.
pub trait DeviceInputFacts: DeviceFacts {
    /// `references.input_label(type, id, mapping=self._device_mapping)`.
    fn mapped_input_label(
        &self,
        input_type: InputType,
        input_id: i64,
        guid: &str,
    ) -> Result<String, PyError>;
    /// The profile's input item for the device, input and mode: `None` when there is none;
    /// else its `action_name` text (`""` when empty), the "description" role.
    fn input_description(
        &self,
        guid: &str,
        input_type: InputType,
        input_id: i64,
        mode: &str,
    ) -> Result<Option<String>, PyError>;
}

/// `Device` (`device.py:296`): the inputs of one device as a list.
pub struct DeviceRules {
    device: Option<(String, DeviceInfo)>,
    mode: String,
    wanted: String,
    /// `(guid key, type, id)` -> how many times it was asked; the Qt model keeps one
    /// `InputIdentifier` object per key (the order is the creation order).
    identifiers: HashMap<(String, InputType, i64), usize>,
    emits: Vec<Emit>,
}

/// What `inputIdentifier(index)` gives: the identifier and whether it is new (the Qt model
/// then makes the object and keeps it for the model's life).
#[derive(Debug, Clone, PartialEq)]
pub struct IdentifierLookup {
    pub identifier: InputIdentifier,
    pub created: bool,
}

impl Default for DeviceRules {
    fn default() -> Self {
        Self::new()
    }
}

impl DeviceRules {
    pub fn new() -> Self {
        Self {
            device: None,
            mode: "Default".to_owned(),
            wanted: String::new(),
            identifiers: HashMap::new(),
            emits: Vec::new(),
        }
    }

    pub fn take_emits(&mut self) -> Vec<Emit> {
        std::mem::take(&mut self.emits)
    }

    /// `roleNames()`.
    pub fn role_names() -> Vec<(i32, &'static str)> {
        vec![
            (DEVICE_ROLE_NAME, "name"),
            (DEVICE_ROLE_DESCRIPTION, "description"),
        ]
    }

    /// `_get_guid`: "Unknown" with no device; else the device's own `str(device_guid)`.
    pub fn guid(&self) -> String {
        match &self.device {
            None => "Unknown".to_owned(),
            Some((guid, _)) => guid.clone(),
        }
    }

    /// The device asked for is not connected but was asked for (`_device_list_changed` reads it
    /// again).
    pub fn wants_device(&self) -> bool {
        self.device.is_none() && !self.wanted.is_empty()
    }

    /// `guid` would not change the device (the setter returns at once).
    pub fn guid_is_current(&self, guid: &str) -> bool {
        self.device
            .as_ref()
            .is_some_and(|(current, _)| guid == current)
    }

    /// `guid` setter (`_set_guid`).
    pub fn set_guid(&mut self, facts: &dyn DeviceFacts, guid: &str) -> Result<(), PyError> {
        if let Some((current, _)) = &self.device {
            if guid == current {
                return Ok(());
            }
        }
        self.wanted = guid.to_owned();
        self.emits.push(Emit::BeginReset);
        // QML binds "" while no device is selected or during teardown: no such device is
        // not an error.
        match facts
            .device_info(guid)
            .and_then(|info| facts.load_mapping(guid).map(|()| info))
        {
            Ok(info) => {
                let text = if info.guid_text.is_empty() {
                    uuid_text(guid)
                } else {
                    info.guid_text.clone()
                };
                self.device = Some((text, info));
            }
            Err(e) if e.class == "ValueError" => self.device = None,
            Err(e) => return Err(e),
        }
        self.emits.push(Emit::EndReset);
        self.emits.push(Emit::DeviceChanged);
        Ok(())
    }

    /// `_device_list_changed` (slot): the device asked for while its stick was unplugged is
    /// read now it is back.
    pub fn device_list_changed(&mut self, facts: &dyn DeviceFacts) -> Result<(), PyError> {
        if self.device.is_none() && !self.wanted.is_empty() {
            let wanted = self.wanted.clone();
            self.set_guid(facts, &wanted)?;
        }
        Ok(())
    }

    /// `_profile_changed_cb` (slot).
    pub fn profile_changed(&mut self) {
        self.emits.push(Emit::BeginReset);
        self.emits.push(Emit::EndReset);
        self.emits.push(Emit::DeviceChanged);
    }

    /// `refreshInput(index)` (slot).
    pub fn refresh_input(&mut self, index: i64) {
        self.emits.push(Emit::DataChanged {
            first: index,
            last: index,
            roles: Vec::new(),
        });
    }

    /// `setMode(mode)` (slot).
    pub fn set_mode(&mut self, mode: &str) {
        self.mode = mode.to_owned();
        self.emits.push(Emit::DataChanged {
            first: 0,
            last: self.row_count() as i64 - 1,
            roles: Vec::new(),
        });
    }

    pub fn mode(&self) -> &str {
        &self.mode
    }

    /// `rowCount()`: axes + buttons + hats; 0 with no device.
    pub fn row_count(&self) -> usize {
        match &self.device {
            None => 0,
            Some((_, info)) => {
                (info.axis_count + info.button_count + info.hat_count).max(0) as usize
            }
        }
    }

    /// `_convert_index`: the input type and number of a linear index.
    pub fn convert_index(&self, index: i64) -> Result<(InputType, i64), PyError> {
        let Some((_, info)) = &self.device else {
            return Err(PyError::new("AssertionError", ""));
        };
        if index < info.axis_count {
            let at = py_index(info.axis_indices.len(), index).ok_or_else(PyError::index)?;
            Ok((InputType::JoystickAxis, info.axis_indices[at]))
        } else if index < info.axis_count + info.button_count {
            Ok((InputType::JoystickButton, index + 1 - info.axis_count))
        } else {
            Ok((
                InputType::JoystickHat,
                index + 1 - info.axis_count - info.button_count,
            ))
        }
    }

    /// `data(index, role)` with `index.row()` as `row`.
    pub fn data(&self, facts: &dyn DeviceInputFacts, row: i64, role: i32) -> Result<Cell, PyError> {
        if role != DEVICE_ROLE_NAME && role != DEVICE_ROLE_DESCRIPTION {
            return Ok(Cell::Text("Unknown".to_owned()));
        }
        let (input_type, input_id) = self.convert_index(row)?;
        let guid = self.device.as_ref().map(|(g, _)| g.as_str()).unwrap_or("");
        if role == DEVICE_ROLE_NAME {
            Ok(Cell::Text(
                facts.mapped_input_label(input_type, input_id, guid)?,
            ))
        } else {
            let text = facts.input_description(guid, input_type, input_id, &self.mode)?;
            Ok(Cell::Text(text.unwrap_or_default()))
        }
    }

    /// `kindAt(index)` (slot): "axis", "hat" or "button"; "" with no device or a negative
    /// index.
    pub fn kind_at(&self, index: i64) -> Result<String, PyError> {
        if self.device.is_none() || index < 0 {
            return Ok(String::new());
        }
        Ok(match self.convert_index(index)?.0 {
            InputType::JoystickAxis => "axis",
            InputType::JoystickHat => "hat",
            _ => "button",
        }
        .to_owned())
    }

    /// `hwIdAt(index)` (slot): the input's number on the device; 0 with no device or a
    /// negative index.
    pub fn hw_id_at(&self, index: i64) -> Result<i64, PyError> {
        if self.device.is_none() || index < 0 {
            return Ok(0);
        }
        Ok(self.convert_index(index)?.1)
    }

    /// `inputIdentifier(index)` (slot). One identifier per input, kept for the model's
    /// life: the pane asks on every open, and the backend holds the current one per device,
    /// so one from an earlier device must stay valid after a switch.
    pub fn input_identifier(&mut self, index: i64) -> Result<IdentifierLookup, PyError> {
        let Some((guid, _)) = &self.device else {
            return Err(PyError::new(
                "AttributeError",
                "'NoneType' object has no attribute 'device_guid'",
            ));
        };
        let guid = guid.clone();
        let (input_type, input_id) = self.convert_index(index)?;
        let count = self
            .identifiers
            .entry((guid_key(&guid), input_type, input_id))
            .or_insert(0);
        let created = *count == 0;
        *count += 1;
        Ok(IdentifierLookup {
            identifier: InputIdentifier::new(
                Some(&guid),
                Some(input_type),
                Some(IdKey::Num(input_id)),
            ),
            created,
        })
    }
}

// ---- the signals each model listens to (the constructors' `connect` calls) ---------------

/// What `DeviceListModel` is connected to: `EventListener().device_change_event`,
/// `signal.profileChanged` (both `update_model`) and `signal.deviceNamesChanged`
/// (`_names_changed`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ListTrigger {
    DeviceChangeEvent,
    ProfileChanged,
    DeviceNamesChanged,
}

impl DeviceListRules {
    /// The slot a signal calls.
    pub fn trigger(&mut self, source: &dyn DeviceSource, what: ListTrigger) -> Result<(), PyError> {
        match what {
            ListTrigger::DeviceChangeEvent | ListTrigger::ProfileChanged => {
                self.update_model(source)
            }
            ListTrigger::DeviceNamesChanged => {
                self.names_changed();
                Ok(())
            }
        }
    }
}

/// What `Device` is connected to: `signal.profileChanged` (`_profile_changed_cb`),
/// `signal.inputItemChanged(int)` (`refreshInput`) and the event listener's
/// `device_change_event` (`_device_list_changed`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DeviceTrigger {
    ProfileChanged,
    InputItemChanged(i64),
    DeviceChangeEvent,
}

impl DeviceRules {
    /// The slot a signal calls.
    pub fn trigger(&mut self, facts: &dyn DeviceFacts, what: DeviceTrigger) -> Result<(), PyError> {
        match what {
            DeviceTrigger::ProfileChanged => self.profile_changed(),
            DeviceTrigger::InputItemChanged(index) => self.refresh_input(index),
            DeviceTrigger::DeviceChangeEvent => return self.device_list_changed(facts),
        }
        Ok(())
    }
}

// ---- LogicalDeviceSelectorModel ---------------------------------------------------------

/// One Logical Device input as the selector lists it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LogicalInput {
    pub choice_label: String,
    pub id: i64,
    pub input_type: InputType,
}

/// What `LogicalDeviceSelectorModel` reads from the Logical Device.
pub trait LogicalFacts {
    /// `len(LogicalDevice().labels_of_type(types))`.
    fn label_count(&self, types: &[InputType]) -> usize;
    /// `LogicalDevice().inputs_of_type(types)`.
    fn inputs_of_type(&self, types: &[InputType]) -> Vec<LogicalInput>;
    /// `LogicalDevice().device_guid`.
    fn device_guid(&self) -> String;
}

/// `LogicalDeviceSelectorModel.roles`: label, id, type (`USER_ROLE` + 1..=3).
pub const LOGICAL_ROLES: [&str; 3] = ["label", "id", "type"];

/// `InputType.to_string`: the type text of the Python enum.
fn type_text(t: InputType) -> &'static str {
    t.name()
}

/// `InputType.to_enum(text)`: case-insensitive; a `GremlinError` for anything else.
pub(crate) fn type_from_text(text: &str) -> Result<InputType, PyError> {
    let lower = gremlin_core::pytext::lower(text);
    for t in [
        InputType::JoystickAxis,
        InputType::JoystickButton,
        InputType::JoystickHat,
        InputType::Keyboard,
        InputType::Mouse,
        InputType::VirtualButton,
        InputType::Invalid,
    ] {
        if t.name() == lower {
            return Ok(t);
        }
    }
    Err(PyError::gremlin("Invalid type in lookup"))
}

/// `InputType.to_string` for the facts that need the names.
pub fn type_name_of(t: InputType) -> &'static str {
    type_text(t)
}

/// `InputType.value` (the enum's number, used to sort the filter).
fn type_value(t: InputType) -> i32 {
    match t {
        InputType::Keyboard => 1,
        InputType::JoystickAxis => 2,
        InputType::JoystickButton => 3,
        InputType::JoystickHat => 4,
        InputType::Mouse => 5,
        InputType::VirtualButton => 6,
        InputType::Invalid => 7,
    }
}

/// What `data()` of the selector gives.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SelectorCell {
    Text(String),
    Int(i64),
}

/// `LogicalDeviceSelectorModel` (`device.py:470`).
pub struct LogicalSelectorRules {
    valid_types: Vec<InputType>,
    current_index: i64,
    current_identifier: InputIdentifier,
    /// How many identifier objects have been made (the model makes a new object each time).
    generation: u64,
    emits: Vec<Emit>,
}

impl LogicalSelectorRules {
    /// The constructor: no filter, nothing selected, an empty identifier.
    pub fn new() -> Self {
        Self {
            valid_types: Vec::new(),
            current_index: -1,
            current_identifier: InputIdentifier::default(),
            generation: 0,
            emits: Vec::new(),
        }
    }

    pub fn take_emits(&mut self) -> Vec<Emit> {
        std::mem::take(&mut self.emits)
    }

    /// `roleNames()`.
    pub fn role_names() -> Vec<(i32, &'static str)> {
        LOGICAL_ROLES
            .iter()
            .enumerate()
            .map(|(i, n)| (USER_ROLE + 1 + i as i32, *n))
            .collect()
    }

    /// `rowCount()`.
    pub fn row_count(&self, logical: &dyn LogicalFacts) -> usize {
        logical.label_count(&self.valid_types)
    }

    /// `data(index, role)`.
    pub fn data(
        &self,
        logical: &dyn LogicalFacts,
        row: i64,
        role: i32,
    ) -> Result<Option<SelectorCell>, PyError> {
        if !(USER_ROLE + 1..=USER_ROLE + 3).contains(&role) {
            return Err(PyError::gremlin(&format!(
                "Invalid role {role} in LogicalDeviceSelectorModel"
            )));
        }
        let inputs = logical.inputs_of_type(&self.valid_types);
        let at = py_index(inputs.len(), row).ok_or_else(PyError::index)?;
        let input = &inputs[at];
        Ok(match LOGICAL_ROLES[(role - USER_ROLE - 1) as usize] {
            "label" => Some(SelectorCell::Text(input.choice_label.clone())),
            "id" => Some(SelectorCell::Int(input.id)),
            _ => Some(SelectorCell::Text(type_text(input.input_type).to_owned())),
        })
    }

    /// `_refresh_model` (slot, on `logicalDeviceModified`): the whole model is read again.
    pub fn refresh_model(&mut self) {
        self.emits.push(Emit::BeginReset);
        self.emits.push(Emit::EndReset);
    }

    /// `validTypes` getter.
    pub fn valid_types(&self) -> Vec<String> {
        self.valid_types
            .iter()
            .map(|t| type_text(*t).to_owned())
            .collect()
    }

    /// Whether `validTypes = valid_types` changes the filter (and so resets the list); a type
    /// that does not exist raises first, before anything is reset, as in Python.
    pub fn types_change(&self, valid_types: &[String]) -> Result<bool, PyError> {
        let mut list = Vec::new();
        for entry in valid_types {
            list.push(type_from_text(entry)?);
        }
        list.sort_by_key(|t| type_value(*t));
        Ok(list != self.valid_types)
    }

    /// `validTypes` setter: a new filter is a new list.
    pub fn set_valid_types(
        &mut self,
        logical: &dyn LogicalFacts,
        valid_types: &[String],
    ) -> Result<(), PyError> {
        let mut list = Vec::new();
        for entry in valid_types {
            list.push(type_from_text(entry)?);
        }
        list.sort_by_key(|t| type_value(*t));
        if list != self.valid_types {
            let is_initialized = !self.valid_types.is_empty();
            self.emits.push(Emit::BeginReset);
            self.valid_types = list;
            self.emits.push(Emit::EndReset);
            self.emits.push(Emit::InputsChanged);
            if is_initialized && self.row_count(logical) > 0 {
                self.set_current_index(logical, 0)?;
            }
        }
        Ok(())
    }

    /// `currentIdentifier` getter.
    pub fn current_identifier(&self) -> &InputIdentifier {
        &self.current_identifier
    }

    /// How many identifier objects were made; the model makes a new one when it changes.
    pub fn identifier_generation(&self) -> u64 {
        self.generation
    }

    /// `currentIdentifier` setter: selects the entry with that type and number.
    pub fn set_current_identifier(
        &mut self,
        logical: &dyn LogicalFacts,
        identifier: &InputIdentifier,
    ) -> Result<(), PyError> {
        if *identifier != self.current_identifier {
            for (i, input) in logical.inputs_of_type(&self.valid_types).iter().enumerate() {
                if identifier.input_type() == Some(input.input_type)
                    && identifier.input_id() == Some(&IdKey::Num(input.id))
                {
                    self.set_current_index(logical, i as i64)?;
                }
            }
        }
        Ok(())
    }

    /// `currentIndex` getter.
    pub fn current_index(&self) -> i64 {
        self.current_index
    }

    /// `currentIndex` setter.
    pub fn set_current_index(
        &mut self,
        logical: &dyn LogicalFacts,
        index: i64,
    ) -> Result<(), PyError> {
        if index != self.current_index {
            let inputs = logical.inputs_of_type(&self.valid_types);
            let at = py_index(inputs.len(), index).ok_or_else(PyError::index)?;
            let guid = logical.device_guid();
            self.current_identifier = InputIdentifier::new(
                Some(&guid),
                Some(inputs[at].input_type),
                Some(IdKey::Num(inputs[at].id)),
            );
            self.generation += 1;
            self.current_index = index;
            self.emits.push(Emit::SelectionChanged);
        }
        Ok(())
    }
}

impl Default for LogicalSelectorRules {
    fn default() -> Self {
        Self::new()
    }
}

// ---- DeviceAxisSeries -------------------------------------------------------------------

/// A joystick event as `DeviceAxisSeries._event_callback` reads it.
#[derive(Debug, Clone, PartialEq)]
pub struct AxisEvent {
    pub device_guid: String,
    pub event_type: InputType,
    pub identifier: IdKey,
    pub value: f64,
    pub synthetic: bool,
}

/// What `updateSeries` gives the chart.
#[derive(Debug, Clone, PartialEq)]
pub enum SeriesUpdate {
    /// `series.replace(points)`: (x, y) pairs.
    Replace(Vec<(f64, f64)>),
    /// The time series was empty while old points were dropped: Python logs this text
    /// as a warning on the system log and leaves the series alone.
    Warning(String),
}

/// `DeviceAxisSeries` (`device.py:579`): the last seconds of each axis of one device.
pub struct AxisSeriesRules {
    device: Option<(String, DeviceInfo)>,
    device_uuid: Option<String>,
    /// One entry per axis: (axis index, time series of (time, value)).
    state: Vec<(i64, Vec<(f64, f64)>)>,
    identifier_map: Vec<(i64, usize)>,
    window_size: i64,
    wanted: String,
    emits: Vec<Emit>,
}

impl Default for AxisSeriesRules {
    fn default() -> Self {
        Self::new()
    }
}

impl AxisSeriesRules {
    pub fn new() -> Self {
        Self {
            device: None,
            device_uuid: None,
            state: Vec::new(),
            identifier_map: Vec::new(),
            window_size: 20,
            wanted: String::new(),
            emits: Vec::new(),
        }
    }

    pub fn take_emits(&mut self) -> Vec<Emit> {
        std::mem::take(&mut self.emits)
    }

    /// `guid` getter: "" with no device.
    pub fn guid(&self) -> String {
        self.device
            .as_ref()
            .map_or_else(String::new, |(g, _)| g.clone())
    }

    /// `guid` setter.
    pub fn set_guid(&mut self, facts: &dyn DeviceFacts, guid: &str) -> Result<(), PyError> {
        if let Some((current, _)) = &self.device {
            if guid == current {
                return Ok(());
            }
        }
        self.wanted = guid.to_owned();
        self.state = Vec::new();
        self.identifier_map = Vec::new();
        // hardware.device_info(guid), then uuid.UUID(guid): either ValueError means no device.
        let found = match facts.device_info(guid) {
            Ok(info) => match super::py_uuid(guid) {
                Ok(text) => Ok((text, info)),
                Err(e) => Err(e),
            },
            Err(e) => Err(e),
        };
        let info = match found {
            Err(e) if e.class == "ValueError" => {
                self.device = None;
                self.device_uuid = None;
                self.emits.push(Emit::DeviceChanged);
                return Ok(());
            }
            Err(e) => return Err(e),
            Ok((text, info)) => {
                // `str(device_info.device_guid)`, as the device library writes it.
                let shown = if info.guid_text.is_empty() {
                    text.clone()
                } else {
                    info.guid_text.clone()
                };
                self.device = Some((shown, info.clone()));
                self.device_uuid = Some(text);
                info
            }
        };
        for i in 0..info.axis_count.max(0) {
            let at = py_index(info.axis_indices.len(), i).ok_or_else(PyError::index)?;
            let axis = info.axis_indices[at];
            self.identifier_map.retain(|(k, _)| *k != axis);
            self.identifier_map.push((axis, i as usize));
            self.state.push((axis, Vec::new()));
        }
        self.emits.push(Emit::DeviceChanged);
        Ok(())
    }

    /// `_device_list_changed` (slot): the device asked for while its stick was unplugged is
    /// read now it is back.
    pub fn device_list_changed(&mut self, facts: &dyn DeviceFacts) -> Result<(), PyError> {
        if self.device.is_none() && !self.wanted.is_empty() {
            let wanted = self.wanted.clone();
            self.set_guid(facts, &wanted)?;
        }
        Ok(())
    }

    /// `windowSize` getter.
    pub fn window_size(&self) -> i64 {
        self.window_size
    }

    /// `windowSize` setter.
    pub fn set_window_size(&mut self, value: i64) {
        if value != self.window_size {
            self.window_size = value;
            self.emits.push(Emit::WindowSizeChanged);
        }
    }

    /// `_event_callback(event)`, reading `clock.monotonic()` only when it stores a point: hardware
    /// only (program-made events are no movement of the stick, GL-244).
    pub fn event_callback(&mut self, event: &AxisEvent, now: &mut dyn FnMut() -> f64) {
        if event.synthetic {
            return;
        }
        if self.device_uuid.as_deref().map(guid_key) != Some(guid_key(&event.device_guid)) {
            return;
        }
        if event.event_type == InputType::JoystickAxis {
            let IdKey::Num(identifier) = event.identifier else {
                return;
            };
            let Some((_, index)) = self.identifier_map.iter().find(|(k, _)| *k == identifier)
            else {
                return;
            };
            let index = *index;
            self.state[index].1.push((now(), event.value));
        }
    }

    /// `axisCount` getter; raises on no device as Python does.
    pub fn axis_count(&self) -> Result<i64, PyError> {
        match &self.device {
            Some((_, info)) => Ok(info.axis_count),
            None => Err(PyError::new(
                "AttributeError",
                "'NoneType' object has no attribute 'axis_count'",
            )),
        }
    }

    /// `axisIdentifier(index)` (slot).
    pub fn axis_identifier(&self, index: i64) -> Result<i64, PyError> {
        let at = py_index(self.state.len(), index).ok_or_else(PyError::index)?;
        Ok(self.state[at].0)
    }

    /// `updateSeries(series, identifier)` (slot) with `now = clock.monotonic()` read after the
    /// short-list check, as Python does (pass the clock as a closure).
    pub fn update_series(
        &mut self,
        identifier: i64,
        now: &mut dyn FnMut() -> f64,
    ) -> Result<SeriesUpdate, PyError> {
        let at = py_index(self.state.len(), identifier).ok_or_else(PyError::index)?;
        let window = self.window_size as f64;
        let data = &mut self.state[at].1;
        if data.len() < 2 {
            return Ok(SeriesUpdate::Replace(vec![(0.0, 0.0), (window, 0.0)]));
        }
        let now = now();
        while now - data.first().map_or(f64::NAN, |p| p.0) > window {
            if data.is_empty() {
                return Ok(SeriesUpdate::Warning(
                    "Unexpected exception: list index out of range".to_owned(),
                ));
            }
            data.remove(0);
            if data.is_empty() {
                return Ok(SeriesUpdate::Warning(
                    "Unexpected exception: list index out of range".to_owned(),
                ));
            }
        }
        let mut points = Vec::new();
        for pair in data.windows(2) {
            let (p0, p1) = (pair[0], pair[1]);
            points.push((p0.0 - now, p0.1));
            points.push((p1.0 - now, p0.1));
        }
        let last = data[data.len() - 1];
        points.push((last.0 - now, last.1));
        points.push((0.0, last.1));
        Ok(SeriesUpdate::Replace(points))
    }
}

#[cfg(test)]
mod tests;
