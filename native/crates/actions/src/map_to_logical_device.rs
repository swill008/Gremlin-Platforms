// SPDX-License-Identifier: GPL-3.0-only

//! Map to Logical Device: an input drives a Logical Device control, whose own bindings
//! then run (06 S92-S94). Absolute axes, buttons (inverted too) and hats send at once;
//! a Relative axis moves the control a little every 10 ms in a Run timer loop.

use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime};

use gremlin_core::error::{ErrorText, GremlinError, Result};
use gremlin_core::event::{
    Event, HatDirection, InputId, InputType, InputValue, Value, UUID_LOGICAL_DEVICE,
};
use gremlin_core::profile_xml::Element;
use gremlin_core::run_scope::AtStop;
use gremlin_core::sync::lock;
use gremlin_core::wiring::{
    property_text, Action, ActionContext, ActionFactory, ActionProperty, Activation,
    ActivationMode, BuildContext, LogicalDevice,
};

use crate::math::clamp;
use crate::props::{bad_value, read_bool, read_float, read_int, read_named};

/// `RelativeAxisLoop`.
const SCALING_MULTIPLIER: f64 = 1.0 / 1000.0;
const STEP: Duration = Duration::from_millis(10);
/// A released stick stops the loop after this long without a new deflection, on
/// the Run's clock.
const IDLE_STOP: Duration = Duration::from_secs(1);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum AxisMode {
    Absolute,
    Relative,
}

/// The relative loop's state, shared with its timer (`RelativeAxisLoop` fields).
#[derive(Default)]
struct Relative {
    running: bool,
    should_stop: bool,
    delta: f64,
    /// `thread_last_update`: `ctx.now()` of the last deflection.
    last_update: Option<SystemTime>,
    /// This loop's own token: a newer loop replaces it.
    token: u64,
    /// The Logical Device controls the event that last moved the loop came
    /// through; its sends continue it, however slowly (06 S94a).
    chain: Vec<(InputType, u32)>,
}

/// The action's functor.
struct MapToLogicalDevice {
    activation: Activation,
    logical: LogicalDevice,
    /// The control the uid names, by its current number; None: missing, does nothing.
    control: Option<(InputType, u32)>,
    axis_mode: AxisMode,
    axis_scaling: f64,
    button_inverted: bool,
    /// The last button update turned the control on.
    release_on_end: bool,
    relative: Arc<Mutex<Relative>>,
    /// The number this box holds by; with the start the event came through it is who holds
    /// the button ([`ActionContext::hold_source`], 06 S193).
    source: u32,
}

/// The next [`MapToLogicalDevice::source`], one count for the whole program (every profile
/// load builds new boxes): two boxes share a number only once it wraps, after 2^32 boxes.
static SOURCES: AtomicU32 = AtomicU32::new(0);

/// A value as an axis position: a bool is stored as 1 / 0 there.
fn as_axis(value: InputValue) -> Option<f64> {
    match value {
        InputValue::Axis(v) => Some(v),
        InputValue::Button(p) => Some(if p { 1.0 } else { 0.0 }),
        InputValue::Hat(_) => None,
    }
}

fn logical_event(input_type: InputType, id: u32, value: InputValue) -> Event {
    // The mode is left empty: the current mode (send_logical).
    Event::new(input_type, InputId::Index(id), UUID_LOGICAL_DEVICE, value)
}

impl MapToLogicalDevice {
    /// The control now; None when it is missing.
    fn live_control(&self) -> Option<(InputType, u32)> {
        self.control
            .filter(|(t, id)| self.logical.value(*t, *id).is_some())
    }

    /// Whether this button write holds nothing: an axis or hat value that reached a button, or
    /// a press that no release of this action ends (as Map to vJoy's).
    fn only_sets(&self, current: InputValue, pressed: bool, ctx: &ActionContext<'_>) -> bool {
        match current {
            InputValue::Axis(_) | InputValue::Hat(_) => true,
            InputValue::Button(_) => {
                pressed
                    && (self.activation.mode != ActivationMode::Both
                        || ctx.has_property(ActionProperty::OneEnd))
            }
        }
    }

    /// A new deflection sets the step, starting the loop
    /// if it is not running.
    fn relative_input(
        &self,
        event_value: InputValue,
        current: InputValue,
        ctx: &ActionContext<'_>,
    ) {
        let Some((input_type, id)) = self.control else {
            return;
        };
        let deflection = as_axis(event_value).unwrap_or(0.0);
        let mut state = lock(&self.relative);
        state.chain = ctx.logical_chain();
        state.should_stop = deflection.abs() < 0.05;
        state.delta = as_axis(current).unwrap_or(0.0) * (self.axis_scaling * SCALING_MULTIPLIER);
        state.last_update = Some(ctx.now());
        if state.running {
            return;
        }
        // Set here, not in the loop: a second event before it starts must not start another.
        state.running = true;
        state.token += 1;
        let token = state.token;
        drop(state);
        let start = self
            .logical
            .value(input_type, id)
            .and_then(as_axis)
            .unwrap_or(0.0);
        let looped = LoopStep {
            relative: Arc::clone(&self.relative),
            logical: self.logical.clone(),
            id,
            token,
            value: start,
        };
        ctx.timer(
            "logical device relative axis",
            Duration::ZERO,
            AtStop::Cancel,
            move |ctx| looped.step(ctx),
        );
    }
}

/// One step of the relative loop.
struct LoopStep {
    relative: Arc<Mutex<Relative>>,
    logical: LogicalDevice,
    id: u32,
    token: u64,
    /// This loop's own value.
    value: f64,
}

impl LoopStep {
    fn step(mut self, ctx: &mut ActionContext<'_>) {
        let delta = {
            let mut state = lock(&self.relative);
            // Asked to stop, or a newer loop replaced this one.
            if !state.running || state.token != self.token {
                return;
            }
            let now = self
                .logical
                .value(InputType::JoystickAxis, self.id)
                .and_then(as_axis);
            let Some(now) = now else {
                state.running = false;
                return;
            };
            // Something else moved the axis since the last step: the loop ends.
            if (now - self.value).abs() > 0.0001 {
                state.running = false;
                state.should_stop = true;
                return;
            }
            state.delta
        };
        self.value = clamp(self.value + delta, -1.0, 1.0);
        let position = InputValue::Axis(self.value);
        self.logical
            .update(InputType::JoystickAxis, self.id, position);
        // Not under the lock: the send may run this action's own binding. The guard follows
        // the chain of the event that moved the loop; a send it stops ends the loop too
        // (06 S94).
        let chain = lock(&self.relative).chain.clone();
        let event = logical_event(InputType::JoystickAxis, self.id, position);
        // The core words the notice and tells it once, as for every other send.
        if !ctx.send_logical_in_chain(&chain, event) {
            lock(&self.relative).running = false;
            return;
        }
        let mut state = lock(&self.relative);
        if state.token != self.token || !state.running {
            return;
        }
        let rested = state
            .last_update
            .is_some_and(|last| last + IDLE_STOP < ctx.now());
        if state.should_stop && rested {
            state.running = false;
            return;
        }
        drop(state);
        ctx.timer(
            "logical device relative axis",
            STEP,
            AtStop::Cancel,
            move |ctx| self.step(ctx),
        );
    }
}

impl Action for MapToLogicalDevice {
    /// Runs the action for one event.
    fn process(&mut self, event: &Event, value: &mut Value, ctx: &mut ActionContext<'_>) -> bool {
        let Some((input_type, id)) = self.live_control() else {
            return false;
        };
        // An inverted button ends on a press (06 S38).
        let inverted = input_type == InputType::JoystickButton && self.button_inverted;
        if !self.activation.should_execute(value, inverted) {
            return false;
        }
        let sent = match input_type {
            InputType::JoystickAxis => {
                if self.axis_mode == AxisMode::Relative {
                    // No event in relative mode: the loop sends.
                    self.relative_input(event.value, value.current, ctx);
                    return true;
                }
                // Absolute ignores the axis scaling.
                let Some(v) = as_axis(value.current) else {
                    return false;
                };
                InputValue::Axis(v)
            }
            InputType::JoystickButton => {
                let mut pressed = crate::props::truthy(value.current);
                if self.button_inverted {
                    pressed = !pressed;
                }
                // Not when a parent holds it (DisableAutoRelease).
                self.release_on_end =
                    pressed && !ctx.has_property(ActionProperty::DisableAutoRelease);
                InputValue::Button(pressed)
            }
            InputType::JoystickHat => match value.current {
                InputValue::Hat(d) => InputValue::Hat(d),
                _ => return false,
            },
            _ => return false,
        };
        match sent {
            // Counts who holds the button: it stays pressed until the last input that holds
            // it lets go. An action that never sees its release only sets it.
            InputValue::Button(pressed) if !self.only_sets(value.current, pressed, ctx) => {
                let source = ctx.hold_source(self.source);
                if !self.logical.hold_button(id, source, pressed) {
                    return true;
                }
            }
            _ => self.logical.update(input_type, id, sent),
        }
        // The send continues the chain the event is in (06 S94a); the core drops one past
        // `MAX_HOPS` sends.
        ctx.send_logical(logical_event(input_type, id, sent));
        true
    }

    /// True while the control is held: a button this action turned on, a hat off centre
    /// (06 S38).
    fn waits_for_end(&self) -> bool {
        let Some((input_type, id)) = self.live_control() else {
            return false;
        };
        match self.logical.value(input_type, id) {
            Some(InputValue::Button(pressed)) => self.release_on_end && pressed,
            Some(InputValue::Hat(d)) => d != HatDirection::Center,
            _ => false,
        }
    }

    /// A Condition's axis branch changed away from this action: the loop stops
    /// (05 S145).
    fn reset(&mut self) {
        lock(&self.relative).running = false;
    }
}

/// The data read from XML: "logical-input-id", "logical-input-type",
/// the optional "logical-input-uid" (a uid wins, `resolve_logical_reference`), for an
/// axis "axis-mode" and "axis-scaling", for a button "button-inverted".
fn build(element: &Element, ctx: &BuildContext<'_>) -> Result<Option<Box<dyn Action>>> {
    let activation = Activation::from_element(element)?;
    let saved_id = read_int(element, "logical-input-id")?;
    let saved_type =
        InputType::from_name(&read_named(element, "logical-input-type", "input_type")?).map_err(
            |e| {
                // UNLOGGED: the unknown input type was already logged when made.
                GremlinError::Profile(ErrorText::unlogged(e.to_string()))
            },
        )?;
    let uid = match property_text(element, "logical-input-uid") {
        Some(_) => crate::props::read_string(element, "logical-input-uid")?,
        None => String::new(),
    };
    let saved_id = u32::try_from(saved_id).map_err(|_| {
        // UNLOGGED: Rust-only range check.
        GremlinError::Profile(ErrorText::unlogged(format!(
            "Bad logical-input-id {saved_id}"
        )))
    })?;
    let logical = ctx.logical_device().clone();
    let control = logical.resolve(&uid, saved_type, saved_id);
    let input_type = control.map_or(saved_type, |(t, _)| t);
    let mut axis_mode = AxisMode::Absolute;
    let mut axis_scaling = 1.0;
    let mut button_inverted = false;
    if input_type == InputType::JoystickAxis {
        let mode = read_named(element, "axis-mode", "axis_mode")?;
        axis_mode = match mode.to_lowercase().as_str() {
            "absolute" => AxisMode::Absolute,
            "relative" => AxisMode::Relative,
            _ => {
                // An unknown axis mode is a GremlinError, logged when it is made, and the
                // property read then fails with the ProfileError.
                drop(GremlinError::gremlin("Invalid AxisMode in lookup"));
                return Err(bad_value("axis-mode", Some(&mode), "axis_mode"));
            }
        };
        axis_scaling = read_float(element, "axis-scaling")?;
    }
    if input_type == InputType::JoystickButton {
        button_inverted = read_bool(element, "button-inverted")?;
    }
    Ok(Some(Box::new(MapToLogicalDevice {
        activation,
        logical,
        control,
        axis_mode,
        axis_scaling,
        button_inverted,
        release_on_end: false,
        relative: Arc::default(),
        source: SOURCES.fetch_add(1, Ordering::Relaxed),
    })))
}

pub fn register(factory: &mut ActionFactory) {
    factory.register("map-to-logical-device", build);
}

/// The registry's facts about this kind (16 S47-S50).
pub fn declaration() -> gremlin_core::action_registry::ActionDeclaration {
    use gremlin_core::action_registry::{
        ActionDeclaration, BoxValue, Heading, Points, SharedItem, ValueEditor,
    };
    use gremlin_core::event::InputType;
    ActionDeclaration {
        tag: "map-to-logical-device",
        name: "Map to Logical Device",
        short_name: "Logical",
        heading: Heading::MapTo,
        inputs: &[
            InputType::JoystickAxis,
            InputType::JoystickButton,
            InputType::JoystickHat,
            InputType::Keyboard,
        ],
        points: Points::None,
        point_type: None,
        changes_value: false,
        runs_while_paused: false,
        keeps_memory: false,
        has_feedback_state: false,
        is_timing_box: false,
        what_it_does: "Sends the input to a Logical Device control.",
        form: "action_plugins/map_to_logical_device/MapToLogicalDeviceAction.qml",
        icon: "\u{f6e7}",
        modes: None,
        box_values: &[
            BoxValue {
                key: "input",
                label: "Input",
                line: 1,
                editor: ValueEditor::List,
                shared: None,
            },
            BoxValue {
                key: "name",
                label: "Name",
                line: 1,
                editor: ValueEditor::Text,
                shared: Some(SharedItem::LogicalInput),
            },
        ],
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testkit::*;
    use gremlin_core::clock::VirtualClock;
    use gremlin_core::output::{Recorder, VJoyWrite};
    use gremlin_core::sync::lock;
    use gremlin_core::wiring::{LogicalControl, Request, Wiring};

    const LD: &str = UUID_LOGICAL_DEVICE;

    /// The harness's Logical Device: axes 1-2, buttons 1-3, hat 1.
    fn logical() -> LogicalDevice {
        let mut controls = Vec::new();
        for (t, n) in [
            (InputType::JoystickAxis, 2),
            (InputType::JoystickButton, 3),
            (InputType::JoystickHat, 1),
        ] {
            for id in 1..=n {
                controls.push(LogicalControl {
                    input_type: t,
                    id,
                    uid: format!("{}{id}", t.name()),
                });
            }
        }
        LogicalDevice::new(controls)
    }

    fn to_ld(id: &str, kind: &str, n: u32, extra: &str) -> String {
        action(
            id,
            "map-to-logical-device",
            &format!(
                "{}{}{extra}{}",
                prop("int", "logical-input-id", &n.to_string()),
                prop("input_type", "logical-input-type", kind),
                prop("activation-mode", "activation-mode", "both")
            ),
        )
    }

    fn inverted(v: bool) -> String {
        prop("bool", "button-inverted", if v { "True" } else { "False" })
    }

    fn axis_props(mode: &str, scaling: &str) -> String {
        format!(
            "{}{}",
            prop("axis_mode", "axis-mode", mode),
            prop("float", "axis-scaling", scaling)
        )
    }

    /// test/behaviour/profiles/amore_map_to_logical_device.xml: stick button 1, inverted
    /// button 2, axis 1, hat 1 and axis 2 (scaling 0.5) drive the Logical Device's same
    /// controls, each of which maps to vJoy 1; stick button 3 drives Logical button 3,
    /// which has no binding.
    fn setup() -> (Wiring, Recorder) {
        let p = profile(
            &[
                (STICK, "button", "1", "s1"),
                (LD, "button", "1", "l1"),
                (STICK, "button", "2", "s2"),
                (LD, "button", "2", "l2"),
                (STICK, "axis", "1", "s3"),
                (LD, "axis", "1", "l3"),
                (STICK, "hat", "1", "s4"),
                (LD, "hat", "1", "l4"),
                (STICK, "axis", "2", "s5"),
                (LD, "axis", "2", "l5"),
                (STICK, "button", "3", "s6"),
            ],
            &[
                to_ld("a1", "button", 1, &inverted(false)),
                to_ld("a2", "button", 2, &inverted(true)),
                to_ld("a3", "axis", 1, &axis_props("absolute", "1.0")),
                to_ld("a4", "hat", 1, ""),
                to_ld("a5", "axis", 2, &axis_props("absolute", "0.5")),
                to_ld("a6", "button", 3, &inverted(false)),
                probe("v1", 1, "both"),
                probe("v2", 2, "both"),
                probe("v3", 1, "both"),
                probe("v4", 1, "both"),
                probe("v5", 2, "both"),
                root("s1", &["a1"]),
                root("s2", &["a2"]),
                root("s3", &["a3"]),
                root("s4", &["a4"]),
                root("s5", &["a5"]),
                root("s6", &["a6"]),
                root("l1", &["v1"]),
                root("l2", &["v2"]),
                root("l3", &["v3"]),
                root("l4", &["v4"]),
                root("l5", &["v5"]),
            ],
        );
        wiring(&p, &factory(&[register]), logical())
    }

    /// An unknown axis mode names the saved value (it used to say the value was empty).
    #[test]
    fn an_unknown_axis_mode_names_the_saved_value() {
        let p = profile(
            &[(STICK, "axis", "1", "s1")],
            &[
                to_ld("a1", "axis", 1, &axis_props("sideways", "1.0")),
                root("s1", &["a1"]),
            ],
        );
        let error = crate::testkit::strict(Wiring::build_with_logical_device(
            &p,
            &factory(&[register]),
            logical(),
        ))
        .err()
        .expect("the build fails")
        .to_string();
        assert!(
            error.contains("The saved value 'sideways' of 'axis-mode' isn't a known axis mode."),
            "{error}"
        );
    }

    #[test]
    fn button_reaches_vjoy_through_the_logical_device() {
        let (mut w, rec) = setup();
        w.process_event(button(STICK, 1, true));
        assert_eq!(writes(&rec), [VJoyWrite::Button(1, true)]);
        assert_eq!(
            w.logical_device().value(InputType::JoystickButton, 1),
            Some(InputValue::Button(true))
        );
        w.process_event(button(STICK, 1, false));
        assert_eq!(writes(&rec), [VJoyWrite::Button(1, false)]);
    }

    /// Stick buttons 1 and 2 press Logical button 1 (`first` and "a2"), which maps to vJoy 1
    /// Button 1.
    fn two_inputs(first: &str, library: &[String]) -> (Wiring, Recorder) {
        let mut all = vec![
            to_ld("a2", "button", 1, &inverted(false)),
            probe("v1", 1, "both"),
            root("s1", &[first]),
            root("s2", &["a2"]),
            root("l1", &["v1"]),
        ];
        all.extend_from_slice(library);
        let p = profile(
            &[
                (STICK, "button", "1", "s1"),
                (STICK, "button", "2", "s2"),
                (LD, "button", "1", "l1"),
            ],
            &all,
        );
        wiring(&p, &factory(&[register]), logical())
    }

    fn ld_on(w: &Wiring) -> bool {
        w.logical_device().value(InputType::JoystickButton, 1) == Some(InputValue::Button(true))
    }

    /// The Logical Device button stays pressed until the last input lets go, whichever was
    /// first, also when both inputs share one library action: what it drives sees one release.
    #[test]
    fn a_button_held_by_two_inputs_lets_go_with_the_last() {
        for (first, library) in [
            ("a1", vec![to_ld("a1", "button", 1, &inverted(false))]),
            ("a2", Vec::new()),
        ] {
            let (mut w, rec) = two_inputs(first, &library);
            for (one, two) in [(1, 2), (2, 1)] {
                w.process_event(button(STICK, one, true));
                w.process_event(button(STICK, two, true));
                writes(&rec);
                w.process_event(button(STICK, one, false));
                assert!(ld_on(&w), "{first}: {two} still holds it");
                assert!(writes(&rec).is_empty(), "nothing is sent on");
                w.process_event(button(STICK, two, false));
                assert!(!ld_on(&w), "{first}: nobody holds it");
                assert_eq!(writes(&rec), [VJoyWrite::Button(1, false)]);
            }
        }
    }

    /// Two controls feed one Smart Toggle (16 S11) that holds Logical button 1: either control's
    /// switch-off lets go (06 S193, D-06-HOLDER). Fails on the old code: the hold was by the start
    /// of the control that switched it on, so the other control's release found no hold and the
    /// Logical button stayed pressed.
    #[test]
    fn two_controls_on_one_smart_toggle_let_go_of_the_logical_button() {
        let toggle = action(
            "t",
            "smart-toggle",
            &format!(
                "{}{}{}",
                prop("float", "delay", "5.0"),
                prop("activation-mode", "activation-mode", "disallowed"),
                connects("t", "out", &["a1"])
            ),
        );
        let all = vec![
            to_ld("a1", "button", 1, &inverted(false)),
            probe("v1", 1, "both"),
            root("s1", &["t"]),
            root("s2", &["t"]),
            root("l1", &["v1"]),
            toggle,
        ];
        let p = profile(
            &[
                (STICK, "button", "1", "s1"),
                (STICK, "button", "2", "s2"),
                (LD, "button", "1", "l1"),
            ],
            &all,
        );
        for (on_with, off_with) in [(1, 2), (2, 1)] {
            let (mut w, rec) = wiring(
                &p,
                &factory(&[register, crate::smart_toggle::register]),
                logical(),
            );
            w.process_event(button(STICK, on_with, true));
            w.process_event(button(STICK, on_with, false));
            assert!(ld_on(&w), "{on_with} switched it on");
            writes(&rec);
            w.process_event(button(STICK, off_with, true));
            w.process_event(button(STICK, off_with, false));
            assert!(!ld_on(&w), "{off_with} switched it off: nobody holds it");
            assert_eq!(writes(&rec), [VJoyWrite::Button(1, false)]);
        }
    }

    /// The releases after a mode change still end their own hold (06 S38): none gets stuck.
    #[test]
    fn a_hold_ends_with_its_release_after_a_mode_change() {
        let (mut w, rec) = two_inputs("a2", &[]);
        w.process_event(button(STICK, 1, true));
        w.process_event(button(STICK, 2, true));
        w.apply(Request::SwitchMode("Other".to_owned()));
        writes(&rec);
        w.process_event(button(STICK, 1, false));
        assert!(ld_on(&w));
        w.process_event(button(STICK, 2, false));
        assert!(!ld_on(&w));
        assert_eq!(writes(&rec), [VJoyWrite::Button(1, false)]);
    }

    /// A macro's release lets go at once; a Pause forgets the holds, so a release that was
    /// lost in it leaves no button that can't be let go; Stop puts everything at rest.
    #[test]
    fn a_direct_release_a_pause_and_stop_end_the_holds() {
        let (mut w, rec) = two_inputs("a2", &[]);
        w.process_event(button(STICK, 1, true));
        w.logical_device()
            .update(InputType::JoystickButton, 1, InputValue::Button(false));
        assert!(!ld_on(&w));
        w.process_event(button(STICK, 2, true));
        w.process_event(button(STICK, 2, false));
        assert!(!ld_on(&w), "the overruled hold of button 1 keeps nothing");

        w.process_event(button(STICK, 1, true));
        w.set_active(false);
        w.process_event(button(STICK, 1, false)); // lost
        w.set_active(true);
        w.process_event(button(STICK, 2, true));
        w.process_event(button(STICK, 2, false));
        assert!(!ld_on(&w), "the lost release leaves no hold behind");

        w.process_event(button(STICK, 1, true));
        w.stop();
        w.start("Default");
        w.process_event(button(STICK, 2, true));
        writes(&rec);
        w.process_event(button(STICK, 2, false));
        assert!(!ld_on(&w));
        assert_eq!(writes(&rec), [VJoyWrite::Button(1, false)]);
    }

    /// An action that acts on the press only sets the button and holds nothing.
    #[test]
    fn a_press_only_action_holds_nothing() {
        let press = to_ld("a1", "button", 1, &inverted(false)).replace(
            &prop("activation-mode", "activation-mode", "both"),
            &prop("activation-mode", "activation-mode", "press"),
        );
        let (mut w, _rec) = two_inputs("a1", &[press]);
        w.process_event(button(STICK, 1, true));
        assert!(ld_on(&w));
        w.process_event(button(STICK, 2, true));
        w.process_event(button(STICK, 2, false));
        assert!(!ld_on(&w));
    }

    #[test]
    fn axis_reaches_vjoy_through_the_logical_device() {
        let (mut w, rec) = setup();
        w.process_event(axis(STICK, 1, 0.6));
        w.process_event(axis(STICK, 1, -0.4));
        assert_eq!(
            writes(&rec),
            [VJoyWrite::Axis(1, 0.6), VJoyWrite::Axis(1, -0.4)]
        );
    }

    #[test]
    fn absolute_mode_ignores_the_axis_scaling() {
        let (mut w, rec) = setup();
        w.process_event(axis(STICK, 2, 0.8));
        assert_eq!(writes(&rec), [VJoyWrite::Axis(2, 0.8)]);
    }

    #[test]
    fn hat_reaches_vjoy_through_the_logical_device() {
        let (mut w, rec) = setup();
        w.process_event(hat(STICK, 1, HatDirection::NorthEast));
        w.process_event(hat(STICK, 1, HatDirection::North));
        assert_eq!(
            writes(&rec),
            [
                VJoyWrite::Hat(1, HatDirection::NorthEast),
                VJoyWrite::Hat(1, HatDirection::North)
            ]
        );
    }

    #[test]
    fn inverted_button_is_on_when_the_input_is_up() {
        let (mut w, rec) = setup();
        w.process_event(button(STICK, 2, true));
        assert_eq!(writes(&rec), [VJoyWrite::Button(2, false)]);
        w.process_event(button(STICK, 2, false));
        assert_eq!(writes(&rec), [VJoyWrite::Button(2, true)]);
        w.process_event(button(STICK, 2, true));
        assert_eq!(writes(&rec), [VJoyWrite::Button(2, false)]);
    }

    #[test]
    fn a_logical_control_with_no_binding_sends_nothing() {
        let (mut w, rec) = setup();
        w.process_event(button(STICK, 3, true));
        assert!(writes(&rec).is_empty());
        w.process_event(button(STICK, 3, false));
    }

    #[test]
    fn a_held_button_is_let_go_after_a_mode_change_and_stop_resets_the_device() {
        // 06 S38: the control is held, so the press mode's binding gets the release.
        let (mut w, rec) = setup();
        w.process_event(button(STICK, 1, true));
        w.apply(Request::SwitchMode("Other".into()));
        w.process_event(button(STICK, 1, false));
        assert_eq!(
            w.logical_device().value(InputType::JoystickButton, 1),
            Some(InputValue::Button(false))
        );
        rec.take();
        w.process_event(button(STICK, 1, true));
        w.stop();
        assert_eq!(
            w.logical_device().value(InputType::JoystickButton, 1),
            Some(InputValue::Button(false))
        );
    }

    /// Release-on-end is off under a parent that passes DisableAutoRelease:
    /// the held control does not keep the binding pending, so a release in another mode
    /// does not reach it.
    #[test]
    fn disable_auto_release_from_a_parent_keeps_the_binding_from_waiting() {
        let p = profile(
            &[(STICK, "button", "3", "s")],
            &[
                to_ld("a", "button", 3, &inverted(false)),
                crate::props::testkit::holder("h", &["a"]),
                root("s", &["h"]),
            ],
        );
        let f = factory(&[register, crate::props::testkit::register_holder]);
        let (mut w, _rec) = wiring(&p, &f, logical());
        w.process_event(button(STICK, 3, true));
        w.apply(Request::SwitchMode("Other".into()));
        w.process_event(button(STICK, 3, false));
        assert_eq!(
            w.logical_device().value(InputType::JoystickButton, 3),
            Some(InputValue::Button(true))
        );
    }

    #[test]
    fn a_missing_control_does_nothing_and_a_uid_wins_over_the_number() {
        let uid = |u: &str| prop("string", "logical-input-uid", u);
        let p = profile(
            &[
                (STICK, "button", "1", "s1"),
                (STICK, "button", "2", "s2"),
                (LD, "button", "3", "l3"),
            ],
            &[
                // Number 1, but the uid names button 3.
                to_ld(
                    "a1",
                    "button",
                    1,
                    &format!("{}{}", inverted(false), uid("button3")),
                ),
                // A uid the device lacks is missing, never re-targeted by number.
                to_ld(
                    "a2",
                    "button",
                    3,
                    &format!("{}{}", inverted(false), uid("gone")),
                ),
                probe("v3", 3, "both"),
                root("s1", &["a1"]),
                root("s2", &["a2"]),
                root("l3", &["v3"]),
            ],
        );
        let (mut w, rec) = wiring(&p, &factory(&[register]), logical());
        w.process_event(button(STICK, 1, true));
        assert_eq!(writes(&rec), [VJoyWrite::Button(3, true)]);
        w.process_event(button(STICK, 2, true));
        assert!(writes(&rec).is_empty());
    }

    #[test]
    fn relative_mode_moves_the_control_every_step_until_released() {
        use gremlin_core::input_thread::InputThread;
        use std::time::SystemTime;

        let p = profile(
            &[(STICK, "axis", "1", "s"), (LD, "axis", "1", "l")],
            &[
                to_ld("a", "axis", 1, &axis_props("relative", "10.0")),
                probe("v", 1, "both"),
                root("s", &["a"]),
                root("l", &["v"]),
            ],
        );
        let (w, rec) = wiring(&p, &factory(&[register]), logical());
        let clock = VirtualClock::new(SystemTime::UNIX_EPOCH, Duration::from_secs(100));
        let t: InputThread<u32> = InputThread::new(Arc::new(clock.clone()));
        t.start().unwrap();
        let scope = w.run_scope().clone();
        let w = Arc::new(Mutex::new(w));
        scope.set_host(Arc::new(t.clone()));
        let weak = Arc::downgrade(&w);
        scope.set_runner(Arc::new(move || {
            if let Some(w) = weak.upgrade() {
                lock(&w).run_due_timers();
            }
        }));
        // Full deflection: 10 * 1/1000 per 10 ms step, the first step at once.
        lock(&w).process_event(axis(STICK, 1, 1.0));
        assert!(t.wait_idle(Duration::from_secs(5)));
        clock.step(Duration::from_millis(45));
        let axes: Vec<f64> = writes(&rec)
            .into_iter()
            .map(|v| match v {
                VJoyWrite::Axis(1, x) => x,
                other => panic!("{other:?}"),
            })
            .collect();
        assert_eq!(axes.len(), 5, "{axes:?}");
        for (i, x) in axes.iter().enumerate() {
            assert!((x - 0.01 * (i + 1) as f64).abs() < 1e-9, "{axes:?}");
        }
        // Released: the steps go on with the last speed for a second, then stop.
        lock(&w).process_event(axis(STICK, 1, 0.0));
        clock.step(Duration::from_millis(1100));
        rec.take();
        clock.step(Duration::from_millis(100));
        assert!(writes(&rec).is_empty());
        assert!(lock(&w).run_scope().pending() == 0);
        lock(&w).stop();
        assert!(t.stop(Duration::from_secs(5)).unwrap());
    }

    /// A relative loop between controls is ended by the loop guard (06 S94, S94a;
    /// `logical_loop.guarded`): axis 1's binding moves axis 2 relatively and axis 2's moves
    /// axis 1 back. Each step's send continues the chain of the event that moved the loop,
    /// so after `MAX_HOPS` sends the next is dropped and its loop ends (and the other
    /// with it), the loop reported once.
    #[test]
    fn a_relative_loop_between_controls_is_ended_by_the_guard() {
        use gremlin_core::input_thread::InputThread;
        use std::time::SystemTime;

        let p = profile(
            &[(LD, "axis", "1", "l1"), (LD, "axis", "2", "l2")],
            &[
                to_ld("to2", "axis", 2, &axis_props("relative", "10.0")),
                to_ld("to1", "axis", 1, &axis_props("relative", "10.0")),
                root("l1", &["to2"]),
                root("l2", &["to1"]),
            ],
        );
        let (w, _rec) = wiring(&p, &factory(&[register]), logical());
        let clock = VirtualClock::new(SystemTime::UNIX_EPOCH, Duration::from_secs(100));
        let t: InputThread<u32> = InputThread::new(Arc::new(clock.clone()));
        t.start().unwrap();
        let scope = w.run_scope().clone();
        let w = Arc::new(Mutex::new(w));
        scope.set_host(Arc::new(t.clone()));
        let weak = Arc::downgrade(&w);
        scope.set_runner(Arc::new(move || {
            if let Some(w) = weak.upgrade() {
                lock(&w).run_due_timers();
            }
        }));
        lock(&w).process_event(Event::new(
            InputType::JoystickAxis,
            InputId::Index(1),
            LD,
            InputValue::Axis(1.0),
        ));
        for _ in 0..160 {
            assert!(t.wait_idle(Duration::from_secs(5)));
            clock.step(Duration::from_millis(10));
        }
        assert!(t.wait_idle(Duration::from_secs(5)));
        assert_eq!(
            lock(&w).run_scope().pending(),
            0,
            "the loop between the two controls is still running"
        );
        lock(&w).stop();
        assert!(t.stop(Duration::from_secs(5)).unwrap());
    }
}
