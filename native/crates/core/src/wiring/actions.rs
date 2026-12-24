// SPDX-License-Identifier: GPL-3.0-only

//! The action trait (one run object per box), activation, and the requests actions make.

use std::sync::{Arc, Mutex};

use super::context::ActionContext;
use super::modes::SharedModeSequence;
use super::path_record::Reason;
use super::state::InputState;
use crate::error::{GremlinError, Result};
use crate::event::{Event, HatDirection, InputValue, ModeType, Value};
use crate::mode_notice::ModeCause;
use crate::profile_xml::Element;
use crate::sync::lock;
use crate::usages::ConditionWords;

// ---- Actions ---------------------------------------------------------------------------

/// A box's run object: one for each box, however many connections lead into it (16 S10,
/// 06 S198).
pub trait Action: Send {
    /// Runs the box for one arrival (16 S10, S12): called once for each connection that brings
    /// it something, with that connection's own copy of the value. What it passes on goes
    /// along a point with [`ActionContext::emit`] (a value changer emits its changed value along
    /// `out`, 16 S17). True when the box acted. Outputs, Run timers, requests and Logical Device
    /// sends go through `ctx`.
    fn process(&mut self, event: &Event, value: &mut Value, ctx: &mut ActionContext<'_>) -> bool;

    /// True while this box still needs the event that ends the activation, so the binding that
    /// reached it stays pending across a mode change (06 S38; `AbstractFunctor.waits_for_end`).
    fn waits_for_end(&self) -> bool {
        false
    }

    /// Stops outputs that go on without input (relative axis motion); `AbstractFunctor.reset`.
    fn reset(&mut self) {}

    /// The box works its output out from an axis of this stick (Merge Axis, Dual Axis
    /// Deadzone), so it is worked out again when the stick is unplugged (05 S105).
    fn reads_axes_of(&self, _device_guid: &str) -> bool {
        false
    }

    /// The stick was unplugged and its axes read centred: work out again, and only, what
    /// reads an axis of it, so nothing else fires (a press, a macro, a mode change). Called
    /// only on a box that [`reads_axes_of`](Self::reads_axes_of) the stick; the box passes its
    /// output on itself with [`ActionContext::emit`] (05 S105).
    fn work_out_centred(
        &mut self,
        _device_guid: &str,
        _event: &Event,
        _value: &mut Value,
        _ctx: &mut ActionContext<'_>,
    ) {
    }

    /// `binding.explain` (13 S147), running nothing: what this box would do with `value` now
    /// in `mode` (the mode the program is in, 16 S42): pass it on along every point, take only
    /// some points (a Chain step is "2", a Condition "true"), or stop it (a Condition whose
    /// test is false and that has nothing on false, 06 S196).
    fn explain(&self, _value: &Value, _inputs: &dyn InputState, _mode: &str) -> Explain {
        Explain::Pass
    }
}

/// What [`Action::explain`] says a press would do at a box.
#[derive(Clone, Debug, PartialEq)]
pub enum Explain {
    /// It goes on along every point of the box.
    Pass,
    /// It goes on along these points only.
    Points(Vec<String>),
    /// It stops here, for this reason.
    Stop(Reason),
    /// It stops here: a Condition with these tests false and nothing on false (06 S196). The
    /// record says them for the binding asked about ([`Reason::condition_false`], 16 S109): one
    /// box answers for the bindings of every device that reaches it.
    ConditionFalse(Vec<ConditionWords>),
}

/// A box of a kind this program does not know (16 S5): kept in the file with its connections,
/// it runs nothing at Run and nothing leaves it.
pub struct UnknownAction {
    pub tag: String,
}

impl Action for UnknownAction {
    fn process(&mut self, _: &Event, _: &mut Value, _: &mut ActionContext<'_>) -> bool {
        false
    }

    /// Nothing leaves it (16 S5): `binding.explain` follows none of its points.
    fn explain(&self, _: &Value, _: &dyn InputState, _: &str) -> Explain {
        Explain::Points(Vec::new())
    }
}

/// An action's activation mode.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ActivationMode {
    Deactivated,
    Press,
    Release,
    Both,
    Disallowed,
}

impl ActivationMode {
    pub fn from_name(text: &str) -> Result<Self> {
        match text.trim() {
            "deactivated" => Ok(Self::Deactivated),
            "press" => Ok(Self::Press),
            "release" => Ok(Self::Release),
            "both" => Ok(Self::Both),
            "disallowed" => Ok(Self::Disallowed),
            other => Err(GremlinError::gremlin(format!(
                "Invalid action activation mode: {other}"
            ))),
        }
    }
}

/// The value that ends an activation: a release (a press when inverted) or a hat centre;
/// never an axis.
pub fn is_end_value(current: InputValue, inverted: bool) -> bool {
    match current {
        InputValue::Hat(direction) => direction == HatDirection::Center,
        InputValue::Axis(_) => false,
        InputValue::Button(pressed) => pressed == inverted,
    }
}

/// Whether an action runs for a
/// value, and whether it is waiting for the ending event (06 S38, S38a).
#[derive(Clone, Copy, Debug)]
pub struct Activation {
    pub mode: ActivationMode,
    pub(super) awaiting_end: bool,
}

impl Activation {
    pub fn new(mode: ActivationMode) -> Self {
        Self {
            mode,
            awaiting_end: false,
        }
    }

    /// From the action's `activation-mode` property.
    pub fn from_element(element: &Element) -> Result<Self> {
        let text = property_text(element, "activation-mode").ok_or_else(|| {
            GremlinError::profile(format!(
                "Action {} has no activation-mode",
                element.attribute("id").unwrap_or("?")
            ))
        })?;
        Ok(Self::new(ActivationMode::from_name(&text)?))
    }

    /// A Foreign value runs only activation Both with the end value; a Native run that
    /// starts a press and release pair waits for the end. Disallowed is an error
    /// (raised and logged); here it does not run.
    pub fn should_execute(&mut self, value: &Value, inverted: bool) -> bool {
        if value.mode_type() == ModeType::Foreign {
            let run = self.mode == ActivationMode::Both && is_end_value(value.current, inverted);
            if run {
                self.awaiting_end = false;
            }
            return run;
        }
        let run = match self.mode {
            ActivationMode::Both => true,
            ActivationMode::Deactivated | ActivationMode::Disallowed => false,
            ActivationMode::Press => is_pressed(value.current),
            ActivationMode::Release => !is_pressed(value.current),
        };
        if run {
            self.awaiting_end = self.mode == ActivationMode::Both
                && !matches!(value.current, InputValue::Axis(_))
                && !is_end_value(value.current, inverted);
        }
        run
    }

    pub fn awaiting_end(&self) -> bool {
        self.awaiting_end
    }
}

/// Whether `value.current` is true for Press / Release: an axis is true unless 0.0,
/// a hat unless centred.
pub(super) fn is_pressed(current: InputValue) -> bool {
    match current {
        InputValue::Button(pressed) => pressed,
        InputValue::Axis(v) => v != 0.0,
        InputValue::Hat(direction) => direction != HatDirection::Center,
    }
}

/// The text of `<property><name>name</name><value>...</value></property>` of an action.
pub fn property_text(element: &Element, name: &str) -> Option<String> {
    element
        .elements()
        .filter(|e| e.tag == "property")
        .find(|p| p.child("name").and_then(Element::text).as_deref() == Some(name))
        .and_then(|p| p.child("value"))
        .map(|v| v.text().unwrap_or_default())
}

// ---- Requests from actions -------------------------------------------------------------

/// What an action asks of the wiring; applied right after the action's binding has run.
#[derive(Clone, Debug, PartialEq)]
pub enum Request {
    SwitchMode(String),
    TemporaryMode(String),
    PreviousMode,
    UnwindMode,
    /// The end of a Temporary change: unwinds only while the current mode is this one and
    /// temporary (`ChangeModeFunctor._release_temporary_mode`).
    ReleaseTemporary(String),
    /// A cycle through these modes from the current one (a one-off sequence).
    CycleModes(Vec<String>),
    /// A Cycle change through the action's own sequence (the mode history's cycle).
    Cycle(SharedModeSequence),
    Pause,
    Resume,
    ToggleActive,
    /// A script or a Condition met a failing vJoy driver (the reason): an error box shows
    /// and the profile pauses; nothing while it is paused already (06 Q10).
    VJoyFailed(String),
    /// Load Profile: Stop, open this profile file and Run it, on the main thread
    /// (`load_profile._load_on_main`, 06 S16, S105). The wiring only keeps it for the app
    /// ([`Wiring::take_profile_loads`]); a Stop before then drops it.
    LoadProfile(String),
    /// What made the next mode request (04 S101): a Change Mode action pushes its input, and
    /// a script [`ModeCause::Script`], just before its mode request. One with none has no cause.
    Cause(ModeCause),
}

impl Request {
    /// Asks for a mode change (takes the waiting [`Request::Cause`]).
    pub(super) fn is_mode(&self) -> bool {
        matches!(
            self,
            Self::SwitchMode(_)
                | Self::TemporaryMode(_)
                | Self::PreviousMode
                | Self::UnwindMode
                | Self::ReleaseTemporary(_)
                | Self::CycleModes(_)
                | Self::Cycle(_)
        )
    }
}

/// A shared queue of [`Request`]s, cloned into actions at build time.
#[derive(Clone, Debug, Default)]
pub struct Requests(Arc<Mutex<Vec<Request>>>);

impl Requests {
    pub fn push(&self, request: Request) {
        lock(&self.0).push(request);
    }

    pub(super) fn take(&self) -> Vec<Request> {
        std::mem::take(&mut *lock(&self.0))
    }
}
