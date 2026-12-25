// SPDX-License-Identifier: GPL-3.0-only

//! What the module models (Home's cards, Configure Module's list, the module file
//! watch) ask of the rest of the program, as a Qt-free trait: the Rust backend
//! (`backends/modules.rs`) implements
//! it, the models (`module_model.rs`) call it. Kept out of `module_model.rs` so the Rust
//! backend and its tests build with no feature.

use std::sync::{Arc, Mutex};

use serde_json::{Map, Value};

use crate::driver_input_window::{DeviceInfo, Key, OscItem};
use crate::module_window::{Cards, Status};

/// What the module models ask of the rest of the program.
pub trait ModulesBackend: Status + Cards + Send + Sync {
    fn status(&self) -> &dyn Status;
    fn cards(&self) -> &dyn Cards;
    /// `persist_log(line)`.
    fn plog(&self, line: &str);
    /// `signal.configChanged.emit()`.
    fn config_changed(&self);
    /// The id of the open profile.
    fn profile_id(&self) -> u64;
    fn axis_short(&self, number: i64) -> String;
    /// The module file's document for the Output Configuration view (traced; {} when missing
    /// or damaged).
    fn view_doc(&self, name: &str, guid: &str) -> Map<String, Value>;
    /// `saveViewConfig`'s write; the path written, `None` where the backend returned false.
    fn save_view(&self, name: &str, guid: &str, incoming: &str) -> Option<String>;
    /// The card's claim friendly name for an input (cached, `claim_friendly`).
    fn source_friendly(
        &self,
        model: u64,
        slug: &str,
        name: &str,
        guid: &str,
        kind: &str,
        hid: i64,
    ) -> String;
    /// `_dest_targets = {}`, `_source_claims = {}`.
    fn clear_claims(&self, model: u64);
    fn osc_address(&self, guid: &str, kind: &str, hid: i64) -> String;
    fn last_from_hid(&self, direction: &str) -> bool;
    /// The destination poll's reads: each output card whose last output changed, as (slug,
    /// kind, id, claim friendly name), in card order.
    fn dest_poll(
        &self,
        model: u64,
        rows: &[(String, String, String)],
    ) -> Vec<(String, String, i64, String)>;
    fn local_file(&self, url: &str) -> bool;
    fn set_device_image(&self, name: &str, guid: &str, url: &str) -> bool;
    fn remove_device_image(&self, name: &str, guid: &str) -> bool;
    /// The Logical Device file is damaged (reported).
    fn logical_damaged(&self) -> bool;
    fn logical_has_photo(&self) -> bool;
    fn set_logical_image(&self, url: &str) -> bool;
    fn remove_logical_image(&self) -> bool;
    fn store_call(&self, name: &str, args: &[&str]) -> Value;
    // Configure Module
    /// Loading the module file, and the "open module" line.
    fn open_module(&self, name: &str, guid: &str) -> Map<String, Value>;
    /// The device's controls (03 S151): its live list when plugged in, else the folder's.
    /// `None` for a device that is neither plugged in nor set up here.
    fn device_info(&self, guid: &str, name: &str) -> Option<DeviceInfo>;
    fn device_connected(&self, guid: &str, name: &str) -> bool;
    fn osc_items(&self) -> Vec<OscItem>;
    fn keyboard_listed(&self) -> Vec<Key>;
    fn key_from_code(&self, scan: i64, extended: bool) -> Option<Key>;
    /// The keys in the order a set of them iterates.
    fn set_order(&self, keys: &[i64]) -> Vec<i64>;
    fn typing_in_a_text_box(&self) -> bool;
    /// `Some(guid)` (the loaded device's id, or a re-plugged stick's new one).
    fn same_device(&self, event_guid: &str, guid: &str, name: &str) -> Option<String>;
    /// The module file Save writes (made with its folder); `Err` is the failure as the Persist
    /// log shows a value (its plain words in quotes).
    fn claim_path(&self, name: &str, guid: &str) -> Result<String, String>;
    /// `saveClaim`'s write and read back: the written document and its size.
    fn write_claim(&self, args: &Value) -> Option<(Value, u64)>;
    /// The one owner of a device's names (LG19): the names that wait for File > Save Profile,
    /// key by key (`""`: waiting to be removed). Configure Module shows them over its file's.
    fn waiting_names(&self, _guid: &str, _name: &str) -> Vec<(String, String)> {
        Vec::new()
    }
    /// Holds one name with the owner, as a rename on the map or on Device Bindings does.
    fn hold_name(&self, _guid: &str, _name: &str, _key: &str, _text: &str) {}
    /// A Save wrote the device's waiting names into its module file: they wait no more.
    fn names_written(&self, _guid: &str, _name: &str) {}
    // Module file watch
    /// The module file's path and (mtime_ns, size), `None` when it can't be read.
    fn module_stamp(&self, name: &str, guid: &str) -> (String, Option<(i64, i64)>);
    fn read_doc(&self, name: &str, guid: &str) -> Option<Value>;
    /// A slot's `int` result that does not fit 32 bits: the log line for the number `value`
    /// (`past_64_bits` says which size it is past).
    fn slot_overflow(&self, value: &str, past_64_bits: bool);
}

static BACKEND: Mutex<Option<Arc<dyn ModulesBackend>>> = Mutex::new(None);

/// Sets (or replaces) the backend.
pub fn set_backend(backend: Arc<dyn ModulesBackend>) {
    *BACKEND.lock().unwrap_or_else(|e| e.into_inner()) = Some(backend);
}

/// The backend, cloned out so no lock is held across a backend call.
pub fn backend() -> Option<Arc<dyn ModulesBackend>> {
    BACKEND.lock().unwrap_or_else(|e| e.into_inner()).clone()
}
