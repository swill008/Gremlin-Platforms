// SPDX-License-Identifier: GPL-3.0-only

//! The Device Bindings page's backend on Rust (PG-H; Python `gremlin/ui/rust_install.py`
//! `_HardwareBackend`): the [`HardwareBackend`] the page's rules ([`HardwarePage`]) ask, over
//! the held layouts ([`HeldLayouts`], the module store's unsaved layout changes), the module
//! files' claims ([`LayoutFiles`]), the open profile ([`ProfileAccess`], PG-P's
//! `backends/layout_profile.rs` in the program) and what only the program knows
//! ([`HardwareDevices`]: the connected device and the device database's names).
//!
//! The page names a control by its key text (`"axis:1"`). A store call that raised in Python is
//! logged by the caller as before; a question about an input the profile has not answers as
//! Python's `_item(key)` of `None` did. The page's signals go into the model's
//! [`EventQueue`]; the announcement `signal.inputItemChanged.emit(index)` waits in
//! [`AnnouncedInputs`] until the model sends it (its own listener ignores it then).

use std::cell::RefCell;
use std::collections::VecDeque;
use std::rc::Rc;
use std::sync::Arc;

use gremlin_core::held_layouts::{HeldLayouts, LayoutFiles};
use gremlin_core::modules::Kind;
use gremlin_core::notices::{Delivery, Handler, Notice, NoticeHub, Origin, SubscriptionId, Topic};
use gremlin_core::pytext;
use gremlin_core::references::{axis_long_name, IdKey};
use serde_json::Value;

use crate::binding_pages::control_layout::{Event, InputKey, Leaf, ProfileAccess, Res, RowChange};
use crate::binding_pages::hardware_layout::{
    DeviceInfo, HardwareBackend, HardwareEnv, HardwareEvent,
};
use crate::binding_pages::keyboard_layout::KeyLayout;
use crate::binding_pages::logical_layout::Claim;
use crate::binding_pages::qt_base::EventQueue;

mod notes;
#[cfg(test)]
mod tests;

pub use notes::ProfileNotes;

/// The inputs the page announced, in the order their `_emitInputItemChanged` page signals were
/// queued (the page signal has no arguments; the model reads its index here).
pub type AnnouncedInputs = Rc<RefCell<VecDeque<i64>>>;

/// The device database's name of an input (`kind` word, id); `None`: use the plain name.
pub type InputNames = Rc<dyn Fn(&str, i64) -> Option<String>>;

/// What the program knows of one connected device (`hardware.device_info(guid)`, the device
/// database's mapping read once for it).
#[derive(Clone)]
pub struct DeviceFacts {
    pub info: DeviceInfo,
    /// `device.device_guid.uuid` when the device has one.
    pub uuid: Option<String>,
    /// The device database's name of an input (`kind` word, id); `None`: use the plain name
    /// (no mapping for the device, or it raised).
    pub names: InputNames,
}

/// The device list and the device database.
pub trait HardwareDevices {
    /// `hardware.device_info(guid)`; `None` where it raises (not connected).
    fn device(&self, guid: &str) -> Option<DeviceFacts>;
}

/// The page's notes over the open profile (`binding_summary.item_note`, `collect_leaves`,
/// `sequence_is_simple`); [`ProfileNotes`] is the program's.
pub trait HardwareNotes {
    /// `item_note(item, indices)`; "" with no input.
    fn item_note(&self, real: Option<&InputKey>, indices: Option<&[usize]>) -> String;
    /// `collect_leaves(sequences[index].root_action)`; `[]` when there is none or Python
    /// raised (`IndexError`, logged).
    fn sequence_leaves(&self, real: &InputKey, index: usize) -> Vec<Leaf>;
    /// `sequence_is_simple(item, index)`; simple for no input.
    fn sequence_is_simple(&self, real: Option<&InputKey>, index: usize) -> bool;
}

/// The profile follows the page's device (`PyLayoutProfile.set_guid`): the questions the page
/// asks without a device (`device_bound_modes`, `device_inputs`) are about it. PG-P's
/// `LayoutProfile` implements it with its `set_guid`.
pub trait FollowsDevice {
    fn set_guid(&self, uuid: &str);
}

impl FollowsDevice for super::layout_profile::RustLayoutProfile {
    fn set_guid(&self, uuid: &str) {
        super::layout_profile::RustLayoutProfile::set_guid(self, uuid);
    }
}

/// The edit the Sensitivity window set for `applyEdit` (it changes the input's bindings in the
/// profile); a raise is the edit's.
pub type PendingEdit = Rc<dyn Fn() -> Res<()>>;

/// Sets the pending edit of one page's backend.
type PendingSetter = Box<dyn Fn(Option<PendingEdit>)>;

thread_local! {
    /// The Device Bindings page models of this thread by their `QObject*` address, each with
    /// the way to set its backend's pending edit. The Sensitivity window's backend only holds
    /// the page's address (`set_layout`), and the backend is inside the model's driver, so it
    /// reaches it here. Main thread only.
    static PAGE_EDITS: RefCell<std::collections::HashMap<usize, PendingSetter>> =
        RefCell::new(std::collections::HashMap::new());
}

/// The page model at `address` is made: `setter` sets its backend's pending edit.
pub fn register_page_edit(address: usize, setter: PendingSetter) {
    PAGE_EDITS.with(|pages| {
        pages.borrow_mut().insert(address, setter);
    });
}

/// The page model at `address` is gone.
pub fn forget_page_edit(address: usize) {
    // The thread's storage can already be gone when the program ends.
    let _ = PAGE_EDITS.try_with(|pages| {
        pages.borrow_mut().remove(&address);
    });
}

/// Python's `backend.pending_edit = edit` for the page model at `address` (`_hardware_backend_of`
/// of the layout the window holds). False: no such page model.
pub fn set_page_pending_edit(address: usize, edit: Option<PendingEdit>) -> bool {
    PAGE_EDITS.with(|pages| match pages.borrow().get(&address) {
        Some(setter) => {
            setter(edit);
            true
        }
        None => false,
    })
}

/// The page's backend.
pub struct RustHardwareBackend<P: ProfileAccess + FollowsDevice> {
    held: Arc<HeldLayouts>,
    files: Arc<dyn LayoutFiles>,
    devices: Rc<dyn HardwareDevices>,
    notes: Box<dyn HardwareNotes>,
    profile: P,
    hub: Arc<dyn NoticeHub>,
    queue: EventQueue,
    inputs: AnnouncedInputs,
    /// `self._device` and its mapping: what the last `device_info` found.
    device: RefCell<Option<DeviceFacts>>,
    pending_edit: RefCell<Option<PendingEdit>>,
}

impl<P: ProfileAccess + FollowsDevice> RustHardwareBackend<P> {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        held: Arc<HeldLayouts>,
        files: Arc<dyn LayoutFiles>,
        devices: Rc<dyn HardwareDevices>,
        notes: Box<dyn HardwareNotes>,
        profile: P,
        hub: Arc<dyn NoticeHub>,
        queue: EventQueue,
        inputs: AnnouncedInputs,
    ) -> Self {
        Self {
            held,
            files,
            devices,
            notes,
            profile,
            hub,
            queue,
            inputs,
            device: RefCell::new(None),
            pending_edit: RefCell::new(None),
        }
    }

    /// The open profile's questions.
    pub fn profile(&self) -> &P {
        &self.profile
    }

    #[cfg(test)]
    pub fn profile_mut(&mut self) -> &mut P {
        &mut self.profile
    }

    /// The held layouts' owner.
    pub fn held(&self) -> &Arc<HeldLayouts> {
        &self.held
    }

    /// The Sensitivity window's edit for the next `applyEdit` (Python's `pending_edit`; it
    /// stays set, as there).
    pub fn set_pending_edit(&self, edit: Option<PendingEdit>) {
        *self.pending_edit.borrow_mut() = edit;
    }

    /// Sends the next announced input to the program (`signal.inputItemChanged.emit(index)`),
    /// on the model's `_emitInputItemChanged` page signal; the model holds its `announcing`
    /// flag around the call so its own listener ignores the notice.
    pub fn emit_next_announced(&self) -> Option<i64> {
        let index = self.inputs.borrow_mut().pop_front()?;
        self.hub.send(
            Notice::InputItemChanged(i32::try_from(index).unwrap_or(i32::MAX)),
            Origin::Rust,
        );
        Some(index)
    }
}

/// `claim_ids` and `claim_friendly` of a module file's document, as the page's [`Claim`].
fn claim_of(doc: &serde_json::Map<String, Value>) -> Claim {
    let claim = gremlin_core::modules::Claim::read(doc);
    let mut ids: Vec<(String, Vec<i64>)> = Vec::new();
    let mut friendly: Vec<(String, i64, String)> = Vec::new();
    for (word, kind) in [
        ("axis", Kind::Axis),
        ("button", Kind::Button),
        ("hat", Kind::Hat),
    ] {
        let claimed: Vec<i64> = claim.ids(kind).into_iter().map(i64::from).collect();
        friendly.extend(
            claimed
                .iter()
                .map(|hid| (word.to_owned(), *hid, friendly_of(&claim, word, *hid))),
        );
        ids.push((word.to_owned(), claimed));
    }
    Claim { ids, friendly }
}

/// `str(claim_friendly(claim, kind, hid) or "")` with no OSC rows (the page's devices are
/// not OSC; a claim that names by uid reads as "").
fn friendly_of(claim: &gremlin_core::modules::Claim, kind: &str, hid: i64) -> String {
    let names = &claim.friendly;
    if names.keys().any(|k| k.starts_with("osc:")) {
        return String::new();
    }
    match names.get(&format!("{kind}:{hid}")) {
        Some(v) if py_truthy(v) => pytext::strip(&gremlin_core::py_repr::value_str(v)).to_owned(),
        _ => String::new(),
    }
}

/// Python truth of a JSON value.
fn py_truthy(v: &Value) -> bool {
    match v {
        Value::Null => false,
        Value::Bool(b) => *b,
        Value::Number(n) => n.as_f64().is_some_and(|f| f != 0.0),
        Value::String(s) => !s.is_empty(),
        Value::Array(a) => !a.is_empty(),
        Value::Object(o) => !o.is_empty(),
    }
}

/// `dict(pairs)`: a key given twice keeps its first place and its last value.
pub(crate) fn dedupe_pairs(pairs: &[(String, String)]) -> Vec<(String, String)> {
    let mut out: Vec<(String, String)> = Vec::new();
    for (k, v) in pairs {
        match out.iter_mut().find(|(n, _)| n == k) {
            Some(e) => e.1.clone_from(v),
            None => out.push((k.clone(), v.clone())),
        }
    }
    out
}

fn key_layout(layout: gremlin_core::held_layouts::Layout) -> KeyLayout {
    KeyLayout {
        groups: layout.groups,
        order: layout.order,
        group_of: layout.group_of,
    }
}

impl<P: ProfileAccess + FollowsDevice> HardwareEnv for RustHardwareBackend<P> {
    fn device_info(&self, guid: &str) -> Option<DeviceInfo> {
        let found = self.devices.device(guid);
        let info = found.as_ref().map(|d| d.info.clone());
        *self.device.borrow_mut() = found;
        info
    }

    fn device_uuid(&self, _guid: &str) -> Option<String> {
        self.device.borrow().as_ref().and_then(|d| d.uuid.clone())
    }

    fn claim(&self, guid: &str, device_name: &str) -> Claim {
        // No id, no file or a damaged one: the claim of nothing, every kind listed.
        let doc = if guid.is_empty() {
            None
        } else {
            self.files.doc(guid, device_name)
        };
        claim_of(&doc.unwrap_or_default())
    }

    fn mapping_name(&self, _device_guid: &str, kind: &str, hid: i64) -> Option<String> {
        let device = self.device.borrow().clone()?;
        (device.names)(kind, hid)
    }

    /// `common.input_to_ui_string(type_of(kind), hid)`.
    fn plain_name(&self, kind: &str, hid: i64) -> String {
        match kind {
            "axis" => axis_long_name(&IdKey::Num(hid)),
            "hat" => format!("Hat {hid}"),
            _ => format!("Button {hid}"),
        }
    }

    fn layout_for(&self, guid: &str, device_name: &str) -> KeyLayout {
        if guid.is_empty() {
            return KeyLayout::default();
        }
        key_layout(self.held.layout_for(guid, device_name))
    }

    fn pending_names(&self, guid: &str) -> Option<Vec<(String, String)>> {
        if guid.is_empty() {
            return None;
        }
        self.held.pending_layout(guid).map(|p| p.names)
    }

    fn set_pending(
        &mut self,
        guid: &str,
        layout: &KeyLayout,
        names: &[(String, String)],
        device_name: &str,
    ) {
        let doc = gremlin_core::held_layouts::Layout {
            groups: layout.groups.clone(),
            order: layout.order.clone(),
            group_of: layout.group_of.clone(),
        };
        let named = dedupe_pairs(names);
        self.held
            .set_pending_layout(guid, Some(&doc.to_value()), &named, device_name);
    }

    fn follow_device(&self, uuid: &str) {
        self.profile.set_guid(uuid);
    }
}

impl<P: ProfileAccess + FollowsDevice> ProfileAccess for RustHardwareBackend<P> {
    crate::binding_pages::forward_profile!(profile);
}

impl<P: ProfileAccess + FollowsDevice> HardwareBackend for RustHardwareBackend<P> {
    fn event(&self, event: &Event) {
        self.queue.event(event);
    }

    fn rows_changed(&self, change: RowChange) {
        self.queue.rows(change);
    }

    fn hardware_event(&self, event: &HardwareEvent) {
        match event {
            HardwareEvent::PaneChanged => self.queue.page_signal("paneChanged"),
            HardwareEvent::FiltersChanged => self.queue.page_signal("filtersChanged"),
            HardwareEvent::DeviceChanged => self.queue.page_signal("deviceChanged"),
            HardwareEvent::InputItemChanged(index) => {
                self.inputs.borrow_mut().push_back(*index);
                self.queue.page_signal("_emitInputItemChanged");
            }
        }
    }

    fn item_note(&self, real: Option<&InputKey>, indices: Option<&[usize]>) -> String {
        self.notes.item_note(real, indices)
    }

    fn sequence_leaves(&self, real: &InputKey, index: usize) -> Vec<Leaf> {
        self.notes.sequence_leaves(real, index)
    }

    fn sequence_is_simple(&self, real: Option<&InputKey>, index: usize) -> bool {
        self.notes.sequence_is_simple(real, index)
    }

    fn type_filter_names(&self) -> Vec<String> {
        gremlin_core::binding_summary::type_filter_names()
    }

    fn run_edit(&self) -> Res<()> {
        let edit = self.pending_edit.borrow().clone();
        match edit {
            Some(edit) => edit(),
            None => Ok(()),
        }
    }
}

/// What the program gives the Device Bindings page (made once at start, J3).
pub struct HardwarePageParts {
    /// The held layouts' owner (one per program).
    pub held: Arc<HeldLayouts>,
    /// The module files' documents.
    pub files: Arc<dyn LayoutFiles>,
    /// The connected devices and the device database.
    pub devices: Rc<dyn HardwareDevices>,
    pub hub: Arc<dyn NoticeHub>,
}

/// The backend of one new `HardwareLayoutModel` (what `hardware_python::make_backend` did over
/// Python): `profile` is the page's `ProfileAccess` (PG-P's `backends/layout_profile.rs`),
/// `notes` its notes over the open profile ([`ProfileNotes`]), `queue` the model's event queue,
/// `inputs` the model's announced indices. At J3 `hardware_layout_model.rs` builds its page as
/// `HardwarePage::new(install(..))`, calls [`RustHardwareBackend::emit_next_announced`] on the
/// `_emitInputItemChanged` page signal (with its `announcing` flag set) and follows the hub
/// with [`follow`].
pub fn install<P: ProfileAccess + FollowsDevice>(
    parts: &HardwarePageParts,
    profile: P,
    notes: Box<dyn HardwareNotes>,
    queue: EventQueue,
    inputs: AnnouncedInputs,
) -> RustHardwareBackend<P> {
    RustHardwareBackend::new(
        Arc::clone(&parts.held),
        Arc::clone(&parts.files),
        Rc::clone(&parts.devices),
        notes,
        profile,
        Arc::clone(&parts.hub),
        queue,
        inputs,
    )
}

/// What the page's model hears (the Qt side: `hardware_layout_model`'s `_onNotice`).
pub trait HardwareSink: Send + Sync {
    /// `_on_pending(what, guid)`: the module store held, discarded or replaced a change.
    fn pending(&self, what: &str, guid: &str);
    /// `_on_input_changed`: `signal.inputItemChanged` (the model's own is ignored by it).
    fn input_changed(&self, index: i64);
    /// `_on_config_changed`: `signal.configChanged` (the page reloads).
    fn config_changed(&self);
}

/// Where [`follow`] subscribed, for [`unfollow`].
pub struct Followed {
    subscriptions: Vec<SubscriptionId>,
    listener: gremlin_core::held_layouts::ListenerId,
}

/// Connects the page's own notices as `install_hardware_layout` did: `inputItemChanged` and
/// `configChanged` from the hub, the held layouts' "changed" / "saved" / "discarded" /
/// "replaced". The device change event is not a hub topic: the app's event handler calls the
/// model's `on_devices_changed` itself.
pub fn follow(hub: &dyn NoticeHub, held: &HeldLayouts, sink: Arc<dyn HardwareSink>) -> Followed {
    let on_input: Handler = {
        let sink = Arc::clone(&sink);
        Arc::new(move |notice| {
            if let Notice::InputItemChanged(index) = notice {
                sink.input_changed(i64::from(*index));
            }
        })
    };
    let on_config: Handler = {
        let sink = Arc::clone(&sink);
        Arc::new(move |_| sink.config_changed())
    };
    let subscriptions = vec![
        hub.subscribe(Topic::InputItemChanged, Delivery::Auto, on_input),
        hub.subscribe(Topic::ConfigChanged, Delivery::Auto, on_config),
    ];
    let listener = held.add_listener(Arc::new(move |what, guid| sink.pending(what, guid)));
    Followed {
        subscriptions,
        listener,
    }
}

/// Takes the subscriptions of [`follow`] back.
pub fn unfollow(hub: &dyn NoticeHub, held: &HeldLayouts, followed: Followed) {
    for id in followed.subscriptions {
        hub.unsubscribe(id);
    }
    held.remove_listener(followed.listener);
}
