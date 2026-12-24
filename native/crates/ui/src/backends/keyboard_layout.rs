// SPDX-License-Identifier: GPL-3.0-only

//! The Keyboard page's backend on Rust (PG-K): the [`KeyboardBackend`] the page's rules ([`KeyboardPage`]) ask, over
//! the held layouts ([`HeldLayouts`], the module store's unsaved layouts and names, the same
//! owner the Device Bindings page uses), the key tables ([`KeyTables`] over the program's
//! [`CoreKeyLayout`], never the real Windows layout in a test), the open profile
//! ([`ProfileAccess`], PG-P's `backends/layout_profile.rs` in the program, made with the
//! Keyboard's id) and the page's notes.
//!
//! The page's signals go into the model's [`EventQueue`]. The key events and the unsaved-layout
//! notices reach the model through [`RustKeyHooks`] and [`follow`]: a key event never needs the
//! engine, and a "discarded" or "replaced" notice for the Keyboard's file (or for no device in
//! particular) is the model's cue to read the layout again.

use std::rc::Rc;
use std::sync::{Arc, Mutex};

use gremlin_core::held_layouts::{normalize_layout, HeldLayouts, Layout, ListenerId};
use gremlin_core::keys::{KeyLayout as CoreKeyLayout, KeyTables};
use gremlin_core::modules::guid_key;
use gremlin_core::profile_model::StepPlace;
use serde_json::Value;

use super::hardware_layout::{dedupe_pairs, HardwareNotes};
use super::layout_profile::{MakeRestore, RustLayoutProfile};
use super::logical_layout::KEYBOARD_GUID;
use crate::binding_pages::control_layout::{Event, InputKey, ProfileAccess, RowChange};
use crate::binding_pages::keyboard_layout::{
    key_code, keyboard_held_of_memento, Code, KeyHooks, KeyLayout, KeyboardBackend, KeyboardEnv,
    KeyboardEvent, DEVICE_NAME,
};
use crate::binding_pages::live_follow::FollowState;
use crate::binding_pages::page_restore::RedrawNotice;
use crate::binding_pages::qt_base::EventQueue;

#[cfg(test)]
mod tests;

/// The notes over the open profile (`binding_summary.item_note(item)`, "" for no input);
/// [`super::hardware_layout::ProfileNotes`] is the program's.
pub trait KeyboardNotes {
    fn item_note(&self, real: Option<&InputKey>) -> String;
}

impl<T: HardwareNotes + ?Sized> KeyboardNotes for T {
    fn item_note(&self, real: Option<&InputKey>) -> String {
        HardwareNotes::item_note(self, real, None)
    }
}

/// What the options and the run say now (Options "Input highlighting", the hold on
/// highlighting, a Run active); `follows` reads it for each key.
pub type FollowSource = Arc<dyn Fn() -> FollowState + Send + Sync>;

/// What a key event needs besides the page: its signals and the follow state. The model keeps
/// this handle so a key event never waits for the engine.
pub struct RustKeyHooks {
    queue: EventQueue,
    follow: FollowSource,
}

impl KeyHooks for RustKeyHooks {
    fn keyboard_event(&self, event: &KeyboardEvent) {
        match event {
            KeyboardEvent::StampChanged => self.queue.page_signal("stampChanged"),
            KeyboardEvent::FollowInput(key) => self.queue.page_signal_text("followInput", key),
        }
    }

    fn follow_state(&self) -> FollowState {
        (self.follow)()
    }
}

/// The Keyboard's held layout set to `layout` and `names` (`set_pending`, and the restore of an
/// Undo or Redo of a page step).
fn write_held(held: &HeldLayouts, layout: &KeyLayout, names: &[(String, String)]) {
    // `store.normalize_layout({"groups", "order", "group_of": dict(group_of)})`.
    let raw = Layout {
        groups: layout.groups.clone(),
        order: layout.order.clone(),
        group_of: dedupe_pairs(&layout.group_of),
    };
    let normal = normalize_layout(&raw.to_value());
    held.set_pending_layout(
        KEYBOARD_GUID,
        Some(&normal.to_value()),
        &dedupe_pairs(names),
        DEVICE_NAME,
    );
}

/// B1: what the Keyboard page's Undo and Redo put back, kept by the backend (not by a page that
/// may be unloaded): the Keyboard's held layout is written from the step's memento (a name that
/// went is reset to the file's friendly name), then the notice tells a loaded page to read it.
/// The restore holds only `Arc`s: the held layouts and the notice.
pub fn restore_maker(held: Arc<HeldLayouts>, notice: RedrawNotice) -> MakeRestore {
    Arc::new(move || {
        let (held, notice) = (Arc::clone(&held), notice.clone());
        Box::new(move |memo: &Value| {
            let now = held
                .pending_layout(KEYBOARD_GUID)
                .map(|p| p.names)
                .unwrap_or_default();
            let file_name =
                |id: i64| held.friendly_name(KEYBOARD_GUID, &format!("key:{id}"), DEVICE_NAME);
            let (layout, names) = keyboard_held_of_memento(memo, &now, &file_name);
            write_held(&held, &layout, &names);
            notice.notify();
        })
    })
}

/// The Keyboard place's restore, registered once on the profile questions of the page being
/// made (they put it on every model they edit, B1).
pub fn keep_restore(profile: &RustLayoutProfile, parts: &KeyboardPageParts) {
    profile.keep_restore(
        StepPlace::Keyboard,
        parts.redraw.clone(),
        restore_maker(Arc::clone(&parts.held), parts.redraw.clone()),
    );
}

/// The page's backend.
pub struct RustKeyboardBackend<P: ProfileAccess> {
    held: Arc<HeldLayouts>,
    keys: Arc<Mutex<KeyTables>>,
    layout: Arc<dyn CoreKeyLayout + Send + Sync>,
    notes: Box<dyn KeyboardNotes>,
    profile: P,
    queue: EventQueue,
    hooks: Rc<RustKeyHooks>,
}

impl<P: ProfileAccess> RustKeyboardBackend<P> {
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

    /// The model's handle for key events (`KeyboardCore::new`'s `hooks`).
    pub fn hooks(&self) -> Rc<dyn KeyHooks> {
        self.hooks.clone()
    }
}

fn key_layout(layout: Layout) -> KeyLayout {
    KeyLayout {
        groups: layout.groups,
        order: layout.order,
        group_of: layout.group_of,
    }
}

impl<P: ProfileAccess> KeyboardEnv for RustKeyboardBackend<P> {
    fn layout(&self) -> KeyLayout {
        key_layout(self.held.layout_for(KEYBOARD_GUID, DEVICE_NAME))
    }

    fn friendly_name_for(&self, ident: i64) -> String {
        self.held
            .friendly_name_for(KEYBOARD_GUID, &format!("key:{ident}"), DEVICE_NAME)
    }

    fn friendly_name(&self, ident: i64) -> String {
        self.held
            .friendly_name(KEYBOARD_GUID, &format!("key:{ident}"), DEVICE_NAME)
    }

    fn held_names(&self) -> Vec<(String, String)> {
        self.held
            .pending_layout(KEYBOARD_GUID)
            .map(|p| p.names)
            .unwrap_or_default()
    }

    fn set_pending(&mut self, layout: &KeyLayout, names: &[(String, String)]) {
        write_held(&self.held, layout, names);
    }

    fn profile_codes(&self) -> Vec<Code> {
        if !self.profile.has_profile() {
            return Vec::new();
        }
        self.profile
            .device_inputs()
            .into_iter()
            .map(|k| key_code(k.id))
            .collect()
    }

    /// `key_name(code)`: the key's name, "Key <scan code>" for a code the layout has no key for.
    fn key_name(&self, code: Code) -> String {
        self.key(code, |k| k.name().to_owned())
            .unwrap_or_else(|| format!("Key {}", code.0))
    }

    /// `keyboard.key_from_code(*code).virtual_code`; `None` where the code is not a key.
    fn virtual_code(&self, code: Code) -> Option<i64> {
        self.key(code, |k| i64::from(k.virtual_code()))
    }
}

impl<P: ProfileAccess> RustKeyboardBackend<P> {
    /// `f` of the key at `code` in the program's tables (the layout is asked for a new one);
    /// `None` for a code with no key.
    fn key<R>(&self, code: Code, f: impl FnOnce(&gremlin_core::keys::Key) -> R) -> Option<R> {
        let scan = u32::try_from(code.0).ok()?;
        let mut keys = self.keys.lock().unwrap_or_else(|e| e.into_inner());
        keys.key_from_code(&*self.layout, scan, code.1)
            .ok()
            .map(|k| f(&k))
    }
}

impl<P: ProfileAccess> ProfileAccess for RustKeyboardBackend<P> {
    crate::binding_pages::forward_profile!(profile);
}

impl<P: ProfileAccess> KeyboardBackend for RustKeyboardBackend<P> {
    fn event(&self, event: &Event) {
        self.queue.event(event);
        // `groupsChanged.connect(keyGroupsChanged)`: it follows at once.
        if *event == Event::GroupsChanged {
            self.queue.page_signal("keyGroupsChanged");
        }
    }

    fn rows_changed(&self, change: RowChange) {
        self.queue.rows(change);
    }

    fn keyboard_event(&self, event: &KeyboardEvent) {
        self.hooks.keyboard_event(event);
    }

    fn guid_text(&self) -> String {
        KEYBOARD_GUID.to_owned()
    }

    fn item_note(&self, real: Option<&InputKey>) -> String {
        self.notes.item_note(real)
    }

    fn follow_state(&self) -> FollowState {
        self.hooks.follow_state()
    }
}

/// What the program gives the Keyboard page (made once at start).
pub struct KeyboardPageParts {
    /// The held layouts' owner (one per program, the Device Bindings page's too).
    pub held: Arc<HeldLayouts>,
    /// The key tables (the program's one set: scripts and the page read the same keys).
    pub keys: Arc<Mutex<KeyTables>>,
    /// The current Windows keyboard layout (`os_win`'s; a fake in tests).
    pub layout: Arc<dyn CoreKeyLayout + Send + Sync>,
    /// The options and the run state `follows` reads.
    pub follow: FollowSource,
    /// The place's "the saved layout changed" notice, one for the program (B1).
    pub redraw: RedrawNotice,
}

/// The backend of one new `KeyboardLayoutModel` (`keyboard_python::new_parts` over
/// the page): `profile` is the page's `ProfileAccess` (PG-P's `backends/layout_profile.rs`, made
/// for the Keyboard's id), `notes` its notes over the open profile
/// ([`super::hardware_layout::ProfileNotes`]), `queue` the model's event queue. The model
/// builds `KeyboardCore::new(backend, queue, backend.hooks(), live)` over it.
pub fn install<P: ProfileAccess>(
    parts: &KeyboardPageParts,
    profile: P,
    notes: Box<dyn KeyboardNotes>,
    queue: EventQueue,
) -> RustKeyboardBackend<P> {
    RustKeyboardBackend {
        held: Arc::clone(&parts.held),
        keys: Arc::clone(&parts.keys),
        layout: Arc::clone(&parts.layout),
        notes,
        profile,
        hooks: Rc::new(RustKeyHooks {
            queue: queue.clone(),
            follow: Arc::clone(&parts.follow),
        }),
        queue,
    }
}

/// What the page's model hears (the Qt side: `keyboard_layout_model`'s `on_pending`).
pub trait KeyboardSink: Send + Sync {
    /// The unsaved Keyboard layout was discarded or replaced (`pending_changed`): every live
    /// model reads the layout again and drops its Undo steps (`KeyboardCore::pending_reloaded`).
    fn layout_reloaded(&self);
}

/// Connects the held layouts' notices as `install_keyboard` did (`store.add_pending_listener`):
/// "discarded" and "replaced" for the Keyboard's file, or for no device in particular (`""`),
/// reach the sink; "changed" and "saved" and another device's notices do not.
pub fn follow(held: &HeldLayouts, sink: Arc<dyn KeyboardSink>) -> ListenerId {
    held.add_listener(Arc::new(move |what, guid| {
        if !matches!(what, "discarded" | "replaced") {
            return;
        }
        if !guid.is_empty() && guid_key(guid) != guid_key(KEYBOARD_GUID) {
            return;
        }
        sink.layout_reloaded();
    }))
}

/// Takes the listener of [`follow`] back.
pub fn unfollow(held: &HeldLayouts, id: ListenerId) {
    held.remove_listener(id);
}
