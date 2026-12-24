// SPDX-License-Identifier: GPL-3.0-only

//! The Logical Device page's backend on Rust: the [`LogicalBackend`] the page's rules ([`LogicalPage`]) ask, over
//! the Logical Device rows' owner ([`LogicalDeviceRows`]), the open profile ([`ProfileAccess`],
//! PG-P's `backends/layout_profile.rs` in the program), the `Map to Logical Device` links in the
//! profile's bindings ([`LogicalLinks`]) and what only the program knows ([`LogicalPageEnv`]).
//!
//! The page names a control by its identifier text (`"axis-3"`, `ident`); the Undo memento
//! carries types as `InputType` values (2, 3, 4), as `store_memento` did. A store call that
//! raised comes back as its [`PageError`] (what happened, then the detail).
//!
//! [`LogicalPage`]: crate::binding_pages::logical_layout::LogicalPage

use std::rc::Rc;
use std::sync::Arc;

use gremlin_core::event::InputType;
use gremlin_core::logical_device::LogicalDeviceRows;
use gremlin_core::logical_rows::{Ident, LogicalRow, Ref, RowsError};
use gremlin_core::notices::{Notice, NoticeHub, Origin, Topic};
use serde_json::{Map, Value};

use crate::binding_pages::control_layout::{
    Event, Item, Page, PageError, ProfileAccess, Res, RowChange,
};
use crate::binding_pages::live_follow::FollowState;
use crate::binding_pages::logical_layout::{
    AssignModule, KeyInfo, LinkSource, LogicalBackend, LogicalEvent, LogicalHooks, OscRow, SrcId,
};
use crate::binding_pages::page_restore::RedrawNotice;
use crate::binding_pages::qt_base::EventQueue;
use gremlin_core::profile_model::StepPlace;

use super::layout_profile::{MakeRestore, RustLayoutProfile};

mod links;
#[cfg(test)]
mod tests;

pub(crate) use links::{add_logical_links, detach_logical_links, remove_logical_links};
pub use links::{OscRefs, ProfileLinks, ProfileModels};

/// `dill.UUID_Keyboard`.
pub const KEYBOARD_GUID: &str = gremlin_core::event::UUID_KEYBOARD;
/// `ids.OSC` (`ui.module_model.OSC_GUID`).
pub const OSC_GUID: &str = gremlin_core::device_class::UUID_OSC;

/// The `Map to Logical Device` actions inside the profile's bindings (`links_for`,
/// `link_record`, action by id and the writers' settings; the edits themselves are the
/// free functions `add_logical_links`, `remove_logical_links` and `detach_logical_links`,
/// run inside the page's one step). The program's is over the open profile.
pub trait LogicalLinks {
    /// `links_for(kind, id)`: the writers of a logical input, profile order; each keeps its
    /// place in the answer as its handle (the last answer is what `link_record` reads).
    fn links_for(&self, kind: InputType, id: i64) -> Vec<LinkSource>;
    /// `link_record(handle, op)`.
    fn link_record(&self, handle: usize, op: &str) -> Value;
    /// True when an action with that id exists.
    fn action_exists(&self, id: &str) -> bool;
    /// `action.axis_mode = AxisMode.to_enum(mode)`; `GremlinError` for an unknown mode.
    fn set_axis_mode(&mut self, id: &str, mode: &str) -> Res<()>;
    fn set_axis_scaling(&mut self, id: &str, scale: f64);
    fn set_button_inverted(&mut self, id: &str, inverted: bool);
}

/// What only the program knows (devices, the keyboard table, OSC's rows, the claims, the
/// options and run state).
pub trait LogicalPageEnv {
    /// `device_name(guid)`: the device's name from the one naming rule (02 S151), or "Keyboard".
    fn device_name(&self, guid: &str) -> String;
    /// `keyboard.key_from_code(scan, extended).name`; `None` where the code is not a key.
    fn key_name(&self, scan: i64, extended: bool) -> Option<String>;
    /// `assign_modules()`: the saved source input modules with their claims.
    fn assign_modules(&self) -> Vec<AssignModule>;
    /// `keyboard.g_name_to_key.values()`.
    fn keyboard_keys(&self) -> Vec<KeyInfo>;
    /// `osc_rows().rows()`.
    fn osc_rows(&self) -> Vec<OscRow>;
    /// `osc_rows().uid_of(kind, id)`; `None` for a key id.
    fn osc_uid_of(&self, kind: InputType, id: &SrcId) -> Option<String>;
    /// (`input-highlighting` option, highlighting suspended, the Run active).
    fn follow_state(&self) -> FollowState;
}

/// `guid_key(guid) == guid_key(OSC_GUID)`.
pub fn is_osc(guid: &str) -> bool {
    gremlin_core::modules::guid_key(guid) == gremlin_core::modules::guid_key(OSC_GUID)
}

/// `InputType.value` of a Logical Device control (the memento's type).
fn type_value(kind: InputType) -> i64 {
    match kind {
        InputType::JoystickAxis => 2,
        InputType::JoystickButton => 3,
        _ => 4,
    }
}

fn type_of_value(value: i64) -> Option<InputType> {
    match value {
        2 => Some(InputType::JoystickAxis),
        3 => Some(InputType::JoystickButton),
        4 => Some(InputType::JoystickHat),
        _ => None,
    }
}

/// `store_restore(text)` over the rows' owner: the memento's types are `InputType` values.
fn restore_rows(rows: &LogicalDeviceRows, memento: &Value) -> Res<()> {
    let mut memo: Map<String, Value> = memento.as_object().cloned().unwrap_or_default();
    let Some(Value::Array(inputs)) = memo.get_mut("inputs") else {
        return Err(PageError::NotFound("'inputs'".into()));
    };
    for entry in inputs {
        let kind = entry["type"].as_i64().and_then(type_of_value);
        match kind {
            Some(kind) => entry["type"] = Value::from(kind.name()),
            None => {
                return Err(PageError::BadValue(format!(
                    "{} is not an input type",
                    entry["type"]
                )))
            }
        }
    }
    rows.restore_checked(&memo).map_err(|e| raise(&e))
}

/// B1: what the Logical Device page's Undo and Redo put back, kept by the backend (not by a page
/// that may be unloaded): the memento goes into the rows' owner, which the program holds for
/// good, then the notice tells a loaded page to rebuild. The restore holds only `Arc`s.
pub fn restore_maker(rows: Arc<LogicalDeviceRows>, notice: RedrawNotice) -> MakeRestore {
    Arc::new(move || {
        let (rows, notice) = (Arc::clone(&rows), notice.clone());
        Box::new(move |memo: &Value| {
            if let Err(error) = restore_rows(&rows, memo) {
                log::error!("Logical Device page: restore raised: {error}");
            }
            notice.notify();
        })
    })
}

/// The Logical Device place's restore, registered once on the profile questions of the page
/// being made (they put it on every model they edit, B1).
pub fn keep_restore(profile: &RustLayoutProfile, parts: &LogicalPageParts) {
    profile.keep_restore(
        StepPlace::LogicalDevice,
        parts.redraw.clone(),
        restore_maker(Arc::clone(&parts.rows), parts.redraw.clone()),
    );
}

/// A store error as the slot sees it: an identifier that isn't there, or a refused step.
fn raise(error: &RowsError) -> PageError {
    match error {
        RowsError::Key(_) => PageError::NotFound(error.to_string()),
        RowsError::Gremlin(_) => PageError::Refused(error.to_string()),
    }
}

/// `"axis-3"` as the control's type and number.
fn ident(text: &str) -> Res<Ident> {
    let (kind, number) = text.rsplit_once('-').unwrap_or(("", text));
    // `InputType.to_enum` lower-cases but doesn't trim.
    let kind = InputType::from_name(kind)
        .ok()
        .filter(|_| kind.trim() == kind)
        .ok_or_else(|| {
            // Made, the GremlinError logs.
            let made = gremlin_core::osc_rows::RowError::new("Invalid type in lookup".to_owned());
            PageError::Refused(made.to_string())
        })?;
    let id = gremlin_core::pyfloat::python_int(number).ok_or_else(|| {
        PageError::BadValue(format!(
            "not a whole number: {}",
            gremlin_core::py_repr::str_repr(number)
        ))
    })?;
    Ok(Ident::new(kind, id))
}

/// The row as the engine's [`Item`].
fn item_of(row: &LogicalRow) -> Item {
    Item {
        kind: row.kind,
        id: row.id,
        identifier: format!("{}-{}", row.kind.name(), row.id),
        group: (!row.group.is_empty()).then(|| row.group.clone()),
        system_name: row.system_name(),
        second_name: row.second_name(),
        label: row.label.clone(),
        row_title: row.row_title(),
        choice_label: row.choice_label(),
        hide_system: Some(row.hide_system),
        code: None,
    }
}

/// The page's backend.
pub struct RustLogicalBackend<P: ProfileAccess> {
    rows: Arc<LogicalDeviceRows>,
    profile: P,
    links: Box<dyn LogicalLinks>,
    env: Rc<dyn LogicalPageEnv>,
    hub: Arc<dyn NoticeHub>,
    queue: EventQueue,
}

impl<P: ProfileAccess> RustLogicalBackend<P> {
    pub fn new(
        rows: Arc<LogicalDeviceRows>,
        profile: P,
        links: Box<dyn LogicalLinks>,
        env: Rc<dyn LogicalPageEnv>,
        hub: Arc<dyn NoticeHub>,
        queue: EventQueue,
    ) -> Self {
        Self {
            rows,
            profile,
            links,
            env,
            hub,
            queue,
        }
    }

    /// The Logical Device rows' owner.
    pub fn rows(&self) -> &Arc<LogicalDeviceRows> {
        &self.rows
    }

    /// The open profile's questions.
    pub fn profile(&self) -> &P {
        &self.profile
    }

    #[cfg(test)]
    pub fn profile_mut(&mut self) -> &mut P {
        &mut self.profile
    }

    /// One store edit by identifier.
    fn edit_at(
        &self,
        identifier: &str,
        f: impl FnOnce(&mut gremlin_core::logical_rows::LogicalRows, Ident) -> Result<(), RowsError>,
    ) -> Res<()> {
        let at = ident(identifier)?;
        self.rows.edit(|rows| f(rows, at)).map_err(|e| raise(&e))
    }
}

impl<P: ProfileAccess> ProfileAccess for RustLogicalBackend<P> {
    crate::binding_pages::forward_profile!(profile);
}

impl<P: ProfileAccess> Page for RustLogicalBackend<P> {
    fn step_place(&self) -> StepPlace {
        StepPlace::LogicalDevice
    }
    fn event(&self, event: &Event) {
        self.queue.event(event);
    }
    fn rows_changed(&self, change: RowChange) {
        self.queue.rows(change);
    }
    fn device_guid(&self) -> String {
        gremlin_core::event::UUID_LOGICAL_DEVICE.to_owned()
    }
    fn identifier(&self, kind: InputType, input_id: i64) -> String {
        format!("{}-{input_id}", kind.name())
    }
    /// `signal.logicalDeviceModified.emit()`, at once (the rows' pending burst notice is
    /// dropped: it was said by hand).
    fn emit_store_changed(&mut self) {
        self.hub
            .send(Notice::Plain(Topic::LogicalDeviceModified), Origin::Rust);
    }
    /// `store_memento()`: types as `InputType` values.
    fn memento(&self) -> Value {
        let mut memo = self.rows.memento_doc();
        if let Some(Value::Array(inputs)) = memo.get_mut("inputs") {
            for entry in inputs {
                let kind = entry["type"]
                    .as_str()
                    .and_then(gremlin_core::logical_rows::kind_of);
                if let Some(kind) = kind {
                    entry["type"] = Value::from(type_value(kind));
                }
            }
        }
        Value::Object(memo)
    }
    /// `store_restore(text)`.
    fn restore_memento(&mut self, memento: &Value) -> Res<()> {
        restore_rows(&self.rows, memento)
    }
    fn group_names(&self) -> Vec<String> {
        self.rows.group_names()
    }
    fn ordered(&self) -> Vec<Item> {
        self.rows.ordered().iter().map(item_of).collect()
    }
    fn exists(&self, identifier: &str) -> bool {
        match ident(identifier) {
            Ok(at) => self.rows.exists(Ref::Ident(at)),
            Err(e) => {
                log::error!("Logical Device page: store_exists raised: {e}");
                false
            }
        }
    }
    fn item(&self, identifier: &str) -> Option<Item> {
        let at = ident(identifier).ok()?;
        self.rows.get(Ref::Ident(at)).ok().as_ref().map(item_of)
    }
    fn ensure_group(&mut self, name: &str) -> Res<()> {
        self.rows.edit(|rows| rows.ensure_group(name));
        Ok(())
    }
    fn rename_group(&mut self, old: &str, new: &str) -> Res<()> {
        self.rows
            .edit(|rows| rows.rename_group(old, new))
            .map_err(|e| raise(&e))
    }
    fn delete_group(&mut self, name: &str) -> Res<()> {
        self.rows.edit(|rows| rows.delete_group(name));
        Ok(())
    }
    fn place(&mut self, identifier: &str, group: Option<&str>, before: Option<&str>) -> Res<()> {
        let before = before.map(ident).transpose()?;
        self.edit_at(identifier, |rows, at| {
            rows.place(Ref::Ident(at), group.unwrap_or(""), before)
        })
    }
    fn move_group_before(&mut self, name: &str, before: Option<&str>) -> Res<()> {
        self.rows.edit(|rows| rows.move_group_before(name, before));
        Ok(())
    }
    fn sort_within(&mut self, how: &str) -> Res<()> {
        self.rows.edit(|rows| rows.sort_within(how));
        Ok(())
    }
    fn sort_groups(&mut self) -> Res<()> {
        self.rows
            .edit(gremlin_core::logical_rows::LogicalRows::sort_groups);
        Ok(())
    }
    fn set_user_label(&mut self, identifier: &str, text: &str) -> Res<()> {
        self.edit_at(identifier, |rows, at| {
            rows.set_user_label(Ref::Ident(at), text)
        })
    }
    fn delete(&mut self, identifier: &str) -> Res<()> {
        self.edit_at(identifier, |rows, at| rows.delete(Ref::Ident(at)))
    }
    fn set_hide_system(&mut self, identifier: &str, hide: bool) {
        if let Err(e) = self.edit_at(identifier, |rows, at| {
            rows.set_hide_system(Ref::Ident(at), hide)
        }) {
            log::error!("Logical Device page: store_set_hide_system raised: {e}");
        }
    }
}

impl<P: ProfileAccess> LogicalBackend for RustLogicalBackend<P> {
    fn hooks(&self) -> Rc<dyn LogicalHooks> {
        Rc::new(Hooks {
            env: Rc::clone(&self.env),
            queue: self.queue.clone(),
        })
    }
    fn links_for(&self, kind: InputType, id: i64) -> Vec<LinkSource> {
        self.links.links_for(kind, id)
    }
    fn link_record(&self, source: &LinkSource, op: &str) -> Value {
        self.links.link_record(source.handle, op)
    }
    fn device_name(&self, guid: &str) -> String {
        self.env.device_name(guid)
    }
    fn key_name(&self, scan: i64, extended: bool) -> Option<String> {
        self.env.key_name(scan, extended)
    }
    fn action_exists(&self, id: &str) -> bool {
        self.links.action_exists(id)
    }
    fn set_axis_mode(&mut self, id: &str, mode: &str) -> Res<()> {
        self.links.set_axis_mode(id, mode)
    }
    fn set_axis_scaling(&mut self, id: &str, scale: f64) {
        self.links.set_axis_scaling(id, scale);
    }
    fn set_button_inverted(&mut self, id: &str, inverted: bool) {
        self.links.set_button_inverted(id, inverted);
    }
    /// `LogicalDevice.create_many(kind, count, group, user_name)`.
    fn create_many(
        &mut self,
        kind: InputType,
        count: i64,
        group: &str,
        user_name: &str,
    ) -> Res<()> {
        self.rows
            .edit(|rows| rows.create_many(kind, count, group, user_name))
            .map(|_| ())
            .map_err(|e| raise(&e))
    }
    fn assign_modules(&self) -> Vec<AssignModule> {
        self.env.assign_modules()
    }
    fn keyboard_keys(&self) -> Vec<KeyInfo> {
        self.env.keyboard_keys()
    }
    fn osc_rows(&self) -> Vec<OscRow> {
        self.env.osc_rows()
    }
    fn osc_uid_of(&self, kind: InputType, id: &SrcId) -> Option<String> {
        self.env.osc_uid_of(kind, id)
    }
    fn is_osc(&self, guid: &str) -> bool {
        is_osc(guid)
    }
    fn keyboard_guid(&self) -> String {
        KEYBOARD_GUID.to_owned()
    }
}

/// What the program gives the Logical Device page (made once at start).
pub struct LogicalPageParts {
    /// The Logical Device rows' owner (the program's one, `app::program_owners`).
    pub rows: Arc<LogicalDeviceRows>,
    /// The open profile for the links (`ProfileHost::with_open`).
    pub profile: Rc<dyn ProfileModels>,
    /// OSC's rows for an Assign Hardware link from OSC (`core::osc_device::OscDevice`).
    pub osc: Rc<dyn OscRefs>,
    /// Devices, the keyboard table, the claims, OSC's rows, the options and run state.
    pub env: Rc<dyn LogicalPageEnv>,
    pub hub: Arc<dyn NoticeHub>,
    /// The place's "the saved layout changed" notice, one for the program (B1).
    pub redraw: RedrawNotice,
}

/// The backend of one new `LogicalLayoutModel` (`logical_python::make` over
/// the page): `profile` is the page's `ProfileAccess` (PG-P's `backends/layout_profile.rs`),
/// `queue` the model's event queue. `logical_layout_model.rs` builds its page as
/// `LogicalPage::new(install(..))` and feeds it the hub's `logicalDeviceModified` /
/// `logicalDeviceReloaded` and the input events, forwarded to the page's rules.
pub fn install<P: ProfileAccess>(
    parts: &LogicalPageParts,
    profile: P,
    queue: EventQueue,
) -> RustLogicalBackend<P> {
    let links = ProfileLinks::new(
        Rc::clone(&parts.profile),
        Arc::clone(&parts.rows),
        Rc::clone(&parts.osc),
    );
    RustLogicalBackend::new(
        Arc::clone(&parts.rows),
        profile,
        Box::new(links),
        Rc::clone(&parts.env),
        Arc::clone(&parts.hub),
        queue,
    )
}

/// What an input event's handling asks, off the engine: the page's signals into its queue
/// and the follow state.
struct Hooks {
    env: Rc<dyn LogicalPageEnv>,
    queue: EventQueue,
}

impl LogicalHooks for Hooks {
    fn logical_event(&self, event: &LogicalEvent) {
        match event {
            LogicalEvent::StampChanged => self.queue.page_signal("stampChanged"),
            LogicalEvent::FollowInput(key) => {
                self.queue.page_signal(&format!("followInput|{key}"));
            }
            LogicalEvent::AxisTimerStarted => self.queue.page_signal("axisTimerStarted"),
        }
    }
    fn follow_state(&self) -> FollowState {
        self.env.follow_state()
    }
}
