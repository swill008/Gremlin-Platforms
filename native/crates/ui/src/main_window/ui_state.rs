// SPDX-License-Identifier: GPL-3.0-only

//! `UIState` (the old backend code, the context property `uiState`) as Qt-free rules
//! (H25 part a; spec 02 S33, S-current-input). The current device, input per device, mode,
//! tab and room, the "selection no longer valid" move (`_device_change`) and the text form.
//!
//! Identifiers the pages hand in are QObjects; the rules keep a [`Handle`] (the model's
//! number for the object) next to the three fields they compare, and give the handle back
//! from `current_input`, so the getter returns the very object that was set. With no input
//! set for the device the getter returns a new empty `InputIdentifier()` on every read
//! ([`CurrentInput::Fresh`]; the model makes it).
//!
//! Signals come back in order from [`UiStateRules::take_emits`]. Where the old UIState raises the
//! rules return a [`MainError`].

use super::device::{uuid_text, InputIdentifier};
use super::{py_uuid_text, MainError};
use gremlin_core::event::UUID_KEYBOARD;
use gremlin_core::modules::guid_key;
use gremlin_core::references::IdKey;

/// The model's number for an `InputIdentifier` object.
pub type Handle = u64;

/// `dill.UUID_Invalid`.
pub const UUID_INVALID: &str = "00000000-0000-0000-0000-000000000000";

/// The signals `UIState` has.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UiEmit {
    DeviceChanged,
    InputChanged,
    ModeChanged,
    TabChanged,
    RoomChanged,
}

/// What `currentInput` gives.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CurrentInput {
    /// The object that was handed to `setCurrentInput`.
    Set(Handle),
    /// None set for the device: a new `InputIdentifier()` (not valid) per read.
    Fresh,
}

/// What `UIState` reads from outside.
pub trait UiFacts {
    /// `device_initialization.physical_devices()`: their `str(device_guid)`.
    fn physical_devices(&self) -> Result<Vec<String>, MainError>;
    /// The device has a module here, so it can be edited while it isn't plugged in (02 S33,
    /// 03 S150).
    fn has_module(&self, guid: &str) -> Result<bool, MainError>;
}

#[derive(Debug, Clone)]
struct Entry {
    /// `input.device_guid` of the object (the dictionary's key); `None` when the input has no
    /// device.
    key: Option<String>,
    handle: Handle,
    identifier: InputIdentifier,
    index: i64,
}

/// `UIState`.
pub struct UiStateRules {
    current_device: String,
    current_input: Vec<Entry>,
    mode: String,
    tab: String,
    room: String,
    emits: Vec<UiEmit>,
}

impl Default for UiStateRules {
    fn default() -> Self {
        Self::new()
    }
}

fn same_key(a: &Option<String>, b: &Option<String>) -> bool {
    match (a, b) {
        (None, None) => true,
        (Some(a), Some(b)) => guid_key(a) == guid_key(b),
        _ => false,
    }
}

/// What follows the main window's shown mode (`UiEmit::ModeChanged`): the program's notice
/// `ModeShown` (app's `main_window`). Called on the thread that flushed the signal.
type ModeFollower = std::sync::Arc<dyn Fn() + Send + Sync>;

static MODE_FOLLOWERS: std::sync::Mutex<Vec<ModeFollower>> = std::sync::Mutex::new(Vec::new());

/// `follower` is called each time the mode the main window shows changed, after the window's
/// own `modeChanged` went out (both ways it is sent: the UIState object's, and the Backend's),
/// for the program's life.
pub fn follow_mode(follower: ModeFollower) {
    MODE_FOLLOWERS
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .push(follower);
}

/// Tells the followers the shown mode changed (copied first: a follower may add another).
pub fn tell_mode_followers() {
    let followers: Vec<ModeFollower> = MODE_FOLLOWERS
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .clone();
    for follower in followers {
        follower();
    }
}

impl UiStateRules {
    pub fn new() -> Self {
        Self {
            current_device: UUID_INVALID.to_owned(),
            current_input: Vec::new(),
            mode: "Default".to_owned(),
            tab: "physical".to_owned(),
            room: "status".to_owned(),
            emits: Vec::new(),
        }
    }

    pub fn take_emits(&mut self) -> Vec<UiEmit> {
        std::mem::take(&mut self.emits)
    }

    /// `_device_change`: the device list or the profile changed. On a device page showing
    /// a physical device that is gone, the page stays on it while the device has a module;
    /// a device with none moves the page to the first physical device, or to the Logical tab
    /// when there is none (02 S33).
    pub fn device_change(&mut self, facts: &dyn UiFacts) -> Result<(), MainError> {
        if self.room == "status" {
            return Ok(());
        }
        if self.tab != "physical" {
            return Ok(());
        }
        let devices = facts.physical_devices()?;
        let selection_valid = devices
            .iter()
            .any(|guid| guid_key(guid) == guid_key(&self.current_device));
        if !selection_valid && !facts.has_module(&self.current_device)? {
            match devices.first() {
                Some(first) => self.set_current_device(first),
                None => {
                    self.set_current_device(UUID_INVALID);
                    self.set_current_tab("logical");
                }
            }
        }
        Ok(())
    }

    /// `setCurrentDevice(device_name)`: braces and spaces are dropped; text that is no
    /// uuid is ignored.
    pub fn set_current_device(&mut self, device_name: &str) {
        let raw = gremlin_core::pytext::strip(&device_name.replace(['{', '}'], "")).to_owned();
        if raw.is_empty() {
            return;
        }
        let Some(device) = py_uuid_text(&raw) else {
            return;
        };
        if device != self.current_device {
            self.current_device = device;
            self.emits.push(UiEmit::DeviceChanged);
            self.emits.push(UiEmit::InputChanged);
        }
    }

    /// `setCurrentInput(input, index)`; `None` is ignored.
    pub fn set_current_input(&mut self, input: Option<(Handle, InputIdentifier)>, index: i64) {
        let Some((handle, identifier)) = input else {
            return;
        };
        let key = identifier.device_guid().map(str::to_owned);
        let existing = self
            .current_input
            .iter()
            .position(|e| same_key(&e.key, &key));
        // `value != current_input.get(key, None)`: the tuple compares the identifier
        // by its three fields, then the index.
        let differs = match existing {
            Some(at) => {
                let old = &self.current_input[at];
                old.identifier != identifier || old.index != index
            }
            None => true,
        };
        if differs {
            let entry = Entry {
                key,
                handle,
                identifier,
                index,
            };
            match existing {
                Some(at) => self.current_input[at] = entry,
                None => self.current_input.push(entry),
            }
            self.emits.push(UiEmit::InputChanged);
        }
    }

    /// `clearKeyboardInput()`: no key is selected any more.
    pub fn clear_keyboard_input(&mut self) {
        let key = Some(UUID_KEYBOARD.to_owned());
        if let Some(at) = self
            .current_input
            .iter()
            .position(|e| same_key(&e.key, &key))
        {
            self.current_input.remove(at);
            self.emits.push(UiEmit::InputChanged);
        }
    }

    /// `setCurrentMode(mode_name)`.
    pub fn set_current_mode(&mut self, mode_name: &str) {
        if mode_name != self.mode {
            self.mode = mode_name.to_owned();
            self.emits.push(UiEmit::ModeChanged);
            self.emits.push(UiEmit::InputChanged);
        }
    }

    /// `setCurrentTab(tab)`.
    pub fn set_current_tab(&mut self, tab: &str) {
        if tab != self.tab {
            self.tab = tab.to_owned();
            self.emits.push(UiEmit::TabChanged);
        }
    }

    /// `setCurrentRoom(room)`: "" is "status".
    pub fn set_current_room(&mut self, room: &str) {
        let name = if room.is_empty() { "status" } else { room };
        if name != self.room {
            self.room = name.to_owned();
            self.emits.push(UiEmit::RoomChanged);
        }
    }

    fn current_entry(&self) -> Option<&Entry> {
        let key = Some(self.current_device.clone());
        self.current_input.iter().find(|e| same_key(&e.key, &key))
    }

    /// `currentDevice`: the uuid in upper case.
    pub fn current_device(&self) -> String {
        self.current_device.to_uppercase()
    }

    /// `currentInput`.
    pub fn current_input(&self) -> CurrentInput {
        self.current_entry()
            .map_or(CurrentInput::Fresh, |e| CurrentInput::Set(e.handle))
    }

    /// `currentInput.device_guid`: the device the current input names (`None` for a new empty
    /// identifier, or one that names no device).
    pub fn current_input_guid(&self) -> Option<&str> {
        self.current_entry()
            .and_then(|e| e.identifier.device_guid())
    }

    /// `currentInputIndex`.
    pub fn current_input_index(&self) -> i64 {
        self.current_entry().map_or(0, |e| e.index)
    }

    pub fn current_mode(&self) -> &str {
        &self.mode
    }

    pub fn current_tab(&self) -> &str {
        &self.tab
    }

    pub fn current_room(&self) -> &str {
        &self.room
    }

    /// `__str__`: "<device> <input id> <index>  <tab>".
    pub fn to_text(&self) -> String {
        let (id, index) = self.current_entry().map_or(("None".to_owned(), 0), |e| {
            let id = match e.identifier.input_id() {
                None => "None".to_owned(),
                Some(IdKey::Num(n)) => n.to_string(),
                Some(IdKey::Key(scan, ext)) => {
                    format!("({scan}, {})", if *ext { "True" } else { "False" })
                }
                Some(other) => other.to_string(),
            };
            (id, e.index)
        });
        format!(
            "{} {id} {index}  {}",
            uuid_text(&self.current_device),
            self.tab
        )
    }
}

#[cfg(test)]
mod tests;
