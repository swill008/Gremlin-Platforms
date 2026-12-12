// SPDX-License-Identifier: GPL-3.0-only

//! `gremlin/ui/device.py` as Qt-free rules (H25 part a; spec 01 S-main-window, 02 S10, S-input
//! labels): `InputIdentifier`, `DeviceListModel` and `Device` (the per-device input list and
//! its identifier cache). Each Python method has the same name in snake case; the file and
//! line of the Python code is named where it is not obvious.
//!
//! No Qt. What Python reads from outside the file comes in through two small traits, so the
//! tests can drive the rules over fakes and the Qt model later implements them over the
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
            "guid" => Ok(Cell::Text(uuid_text(&device.guid))),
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

    /// `_get_guid`: "Unknown" with no device.
    pub fn guid(&self) -> String {
        match &self.device {
            None => "Unknown".to_owned(),
            Some((guid, _)) => uuid_text(guid),
        }
    }

    /// `guid` setter (`_set_guid`).
    pub fn set_guid(&mut self, facts: &dyn DeviceFacts, guid: &str) -> Result<(), PyError> {
        if let Some((current, _)) = &self.device {
            if guid == uuid_text(current) {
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
            Ok(info) => self.device = Some((uuid_text(guid), info)),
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

#[cfg(test)]
mod tests;
