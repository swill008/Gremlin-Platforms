// SPDX-License-Identifier: GPL-3.0-only

//! The callbacks of a binding and the input monitor's view of them.

use std::sync::Arc;

use super::actions::{action_ids, Action};
use super::runtime::LdPath;
use super::virtual_buttons::VirtualButton;
use crate::event::{Event, InputType, ModeType};
use crate::input_monitor::{callback_text, ActionLabel, Callback as MonitorCallback};
use crate::profile_xml::{Element, Profile};

// ---- The wiring ------------------------------------------------------------------------

pub(super) enum CallbackKind {
    /// A binding's root action (`CallbackObject._physical_event_setup`).
    Actions(Box<dyn Action>),
    /// An axis or hat used as a button: sends button events to the virtual input that
    /// carries the actions (`VirtualButtonFunctor`).
    Virtual {
        button: VirtualButton,
        template: Event,
    },
}

/// One binding at run time (`CallbackObject`).
pub(super) struct Callback {
    /// Taken out while the binding runs, so a Logical Device send can dispatch meanwhile.
    pub(super) kind: Option<CallbackKind>,
    pub(super) always_execute: bool,
    /// What the Input Monitor shows for it.
    pub(super) monitor: MonitorBinding,
}

/// One action of a binding as the Input Monitor names it (`input_monitor.callback_text`:
/// the action's tag, and for Map to vJoy / Map to Xbox where it sends, read when recorded).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MonitorAction {
    pub tag: String,
    /// Map to vJoy: (device, `InputType` value, input id).
    pub vjoy: Option<(i64, i64, i64)>,
    /// Map to Xbox: (pad, target as the data holds it).
    pub xbox: Option<(i64, String)>,
}

/// What the Input Monitor shows for a binding: a profile binding's own actions (its root's
/// children, `root_action.get_actions()[0]`), or nothing of its own (an axis or hat used as a
/// button, Python's `VirtualButtonFunctor`, has no `_binding`: it reads as a script).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum MonitorBinding {
    Script,
    Actions(Vec<MonitorAction>),
}

/// The Input Monitor's tap in the event handler (Python `EventHandler.process_event`: the
/// matching callbacks, then `input_monitor.record(event, callbacks, paused)` while it is on).
pub trait MonitorTap: Send + Sync {
    /// `input_monitor.enabled()`: one check per event while off.
    fn enabled(&self) -> bool;
    /// One processed event, the bindings that matched it, whether the Run is paused.
    fn record(&self, event: &Event, callbacks: &[MonitorBinding], paused: bool);
    /// `input_monitor.callback_text` of each binding, for the Trace tab's WIRING line (01
    /// S147); "" for a script. The default has no output module to say where Map to vJoy /
    /// Xbox send, so the program's tap overrides it.
    fn callback_texts(&self, callbacks: &[MonitorBinding]) -> Vec<String> {
        plain_texts(callbacks)
    }
}

/// [`MonitorTap::callback_texts`] without where the actions send.
pub(super) fn plain_texts(callbacks: &[MonitorBinding]) -> Vec<String> {
    callbacks
        .iter()
        .map(|cb| {
            callback_text(&match cb {
                MonitorBinding::Script => MonitorCallback::Script,
                MonitorBinding::Actions(actions) => MonitorCallback::Binding(
                    actions
                        .iter()
                        .map(|a| ActionLabel {
                            name: crate::health::action_name(&a.tag),
                            dest: String::new(),
                        })
                        .collect(),
                ),
            })
        })
        .collect()
}

/// Python's `InputType` value (1 Keyboard ... 7 Invalid).
pub(super) fn input_type_value(t: InputType) -> i64 {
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

/// A library action's `<property>` value (`<name>`, `<value>`).
pub(super) fn action_property(element: &Element, name: &str) -> Option<String> {
    element
        .elements()
        .filter(|e| e.tag == "property")
        .find(|p| p.child("name").and_then(Element::text).as_deref() == Some(name))
        .map(|p| p.child("value").and_then(Element::text).unwrap_or_default())
}

/// The binding's root's actions as the Input Monitor names them.
pub(super) fn monitor_binding(profile: &Profile, root_id: &str) -> MonitorBinding {
    let ids = profile
        .action(root_id)
        .and_then(|root| root.child("actions"))
        .map(action_ids)
        .unwrap_or_default();
    let int = |e: &Element, name: &str| -> Option<i64> {
        action_property(e, name).and_then(|t| t.trim().parse().ok())
    };
    let actions = ids
        .iter()
        .filter_map(|id| profile.action(id))
        .map(|element| {
            let tag = element.attribute("type").unwrap_or_default().to_owned();
            let vjoy = (tag == "map-to-vjoy").then(|| {
                let input_type = action_property(element, "vjoy-input-type")
                    .and_then(|t| InputType::from_name(&t).ok())
                    .unwrap_or(InputType::JoystickButton);
                (
                    int(element, "vjoy-device-id").unwrap_or(0),
                    input_type_value(input_type),
                    int(element, "vjoy-input-id").unwrap_or(1),
                )
            });
            let xbox = (tag == "map-to-xbox").then(|| {
                let target = action_property(element, "xbox-target")
                    .unwrap_or_default()
                    .trim()
                    .to_lowercase()
                    .replace('-', "_");
                (
                    int(element, "xbox-device-id").unwrap_or(1).clamp(1, 4),
                    target,
                )
            });
            MonitorAction { tag, vjoy, xbox }
        })
        .collect();
    MonitorBinding::Actions(actions)
}

impl Callback {
    pub(super) fn waits_for_end(&self) -> bool {
        match &self.kind {
            Some(CallbackKind::Actions(root)) => root.waits_for_end(),
            Some(CallbackKind::Virtual { button, .. }) => button.is_down(),
            None => false,
        }
    }
}

/// A binding reached by a Logical Device send while it is still running (a loop back to
/// itself). Python runs it again inside itself; here it runs right after it returns.
pub(super) struct Reentry {
    pub(super) cb: usize,
    pub(super) event: Event,
    pub(super) mode_type: ModeType,
    pub(super) mode: String,
    pub(super) path: LdPath,
}

/// Shows a notice: title, text.
pub type NoticeFn = Arc<dyn Fn(&str, &str) + Send + Sync>;
