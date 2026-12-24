// SPDX-License-Identifier: GPL-3.0-only

//! What the four layout pages (Device Bindings, Keyboard, Logical Device, OSC) ask of the
//! rest of the program, as one port (J2 wave 3, PG-P). The open profile itself comes through
//! [`OpenProfile`]; this adds what the old layout profile backend read from
//! the old shared-state module, `binding_summary` and the signals: the edit lock, the
//! program's facts, an input's own name on a stick, the notification and `actionsChanged`.
//!
//! The port lives in core so the app implements it over its profile owner (permanent
//! adapter, `app/src/layout_world.rs`) and the UI crate consumes it without either crate
//! depending on the other.

use std::sync::Arc;

use crate::event::InputType;
use crate::library_profiles::OpenProfile;
use crate::usages::UsageFacts;

pub trait LayoutWorld: OpenProfile {
    /// `binding_summary.editing_locked()`: nothing is edited while the profile runs.
    fn editing_locked(&self) -> bool;
    /// What the usage walk asks of the program; None while the program has none (the pages
    /// then read every input as having no actions).
    fn facts(&self) -> Option<Arc<dyn UsageFacts + Send + Sync>>;
    /// A stick's own name for one of its inputs (`DeviceDatabase().get_mapping_by_uuid(guid)
    /// .input_name((type, id))`); None when it has none.
    fn input_name(&self, _device: &str, _kind: InputType, _id: i64) -> Option<String> {
        None
    }
    /// `signal.showNotification.emit(title, text)`.
    fn show_notification(&self, title: &str, text: &str);
    /// `signal.actionsChanged.emit()`.
    fn actions_changed(&self);
    /// R8: the Mode gate's "active" mode (16 S70, S73): the Run's mode while the profile is
    /// running, else the main window's mode, "" when neither.
    fn active_mode(&self) -> String;
    /// R8: the profile is paused (16 S75).
    fn paused(&self) -> bool;
    /// The Logical Device's own controls with their uids, read before the profile's lock
    /// (R7): a Map to Logical Device box names its control by uid first (16 S4, S134).
    fn logical_uids(&self) -> Vec<(InputType, i64, String)>;
}
