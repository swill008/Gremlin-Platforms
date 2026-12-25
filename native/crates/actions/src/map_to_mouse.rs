// SPDX-License-Identifier: GPL-3.0-only

//! Map to Mouse: buttons, the wheel, and cursor motion from an axis, button or hat.
//! Motion is one manager per Run, on Run
//! timers and the Run's clock: one piece per action and input, pieces add up, a part of a
//! pixel is carried to the next tick, a late tick catches up.

use std::sync::{Arc, Mutex};
use std::time::Duration;

use gremlin_core::error::{GremlinError, Result};
use gremlin_core::event::{Event, InputType, InputValue, Value};
use gremlin_core::output::MouseButton;
use gremlin_core::profile_xml::Element;
use gremlin_core::run_scope::{ActionTimer, AtStop};
use gremlin_core::sync::lock;
use gremlin_core::wiring::{
    Action, ActionContext, ActionFactory, Activation, BuildContext, ModeWatchKey,
};

use crate::props::{read_float, read_int, read_string, truthy};

/// `TICK_INTERVAL`: motion is sent at 100 Hz.
const TICK: Duration = Duration::from_millis(10);
/// How many ticks a late tick may catch up.
const MAX_TICKS_BEHIND: u32 = 5;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Mode {
    Button,
    Motion,
}

/// A screen vector (`sendinput.Vector2`).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Vector2 {
    x: f64,
    y: f64,
}

impl Vector2 {
    /// `from_compass_direction`: 0 is up, 90 right, y grows downwards.
    fn from_compass(degree: f64) -> Self {
        let angle = (degree - 90.0).to_radians();
        Self {
            x: angle.cos(),
            y: angle.sin(),
        }
    }

    fn magnitude(self) -> f64 {
        self.x.hypot(self.y)
    }

    fn normalize(self) -> Self {
        let m = self.magnitude();
        if m < 0.00001 {
            return Self::default();
        }
        Self {
            x: self.x / m,
            y: self.y / m,
        }
    }

    fn scale(self, k: f64) -> Self {
        Self {
            x: self.x * k,
            y: self.y * k,
        }
    }

    fn same(self, other: Self) -> bool {
        (self.x - other.x).abs() < 1e-6 && (self.y - other.y).abs() < 1e-6
    }
}

/// One input's share of the motion (`MotionSource`).
enum Source {
    /// An axis sets the velocity directly (`ConstantVelocity`).
    Constant(Vector2),
    /// A button or hat ramps from min to max speed (`IncreasingVelocity`).
    Increasing {
        direction: Vector2,
        max_speed: f64,
        speed: f64,
        acceleration: f64,
    },
}

impl Source {
    fn increasing(direction: Vector2, min: f64, max: f64, time_to_max: f64) -> Self {
        let (min, max) = if max < min { (max, min) } else { (min, max) };
        Self::Increasing {
            direction,
            max_speed: max,
            speed: min,
            // A tiny ramp time would divide by almost nothing.
            acceleration: if time_to_max < 0.01 {
                1e6
            } else {
                (max - min) / time_to_max
            },
        }
    }

    /// The velocity for the next `dt` seconds; advances a ramp by `dt`.
    fn velocity(&mut self, dt: f64) -> Vector2 {
        match self {
            Self::Constant(v) => *v,
            Self::Increasing {
                direction,
                max_speed,
                speed,
                acceleration,
            } => {
                let current = direction.scale(*speed);
                *speed = max_speed.min(*speed + *acceleration * dt);
                current
            }
        }
    }
}

/// `MotionKey`: the Map to Mouse action's id and the input driving it.
type MotionKey = ModeWatchKey;

/// `MouseMotionManager`: one per Run (`RunScope::shared`), so every Map to Mouse adds into
/// the same motion, carried pixel and tick (06 S72).
#[derive(Default)]
struct Motion {
    pieces: Vec<(MotionKey, Source)>,
    residual: Vector2,
    timer: Option<ActionTimer>,
    /// The loop's last time and next tick (`ctx.monotonic()`).
    last_time: Duration,
    next_tick: Duration,
}

impl Motion {
    fn live(&self) -> bool {
        self.timer.as_ref().is_some_and(ActionTimer::is_alive)
    }

    /// The piece of `key` goes; no pieces left, the loop idles.
    fn clear(&mut self, key: &MotionKey) {
        self.pieces.retain(|(k, _)| k != key);
        if self.pieces.is_empty() {
            self.residual = Vector2::default();
            if let Some(timer) = self.timer.take() {
                timer.cancel();
            }
        }
    }

    /// `set_velocity`: zero removes the piece; the same velocity keeps it.
    fn set_velocity(&mut self, key: MotionKey, velocity: Vector2) {
        if velocity.magnitude() < 1e-6 {
            self.clear(&key);
            return;
        }
        match self.pieces.iter_mut().find(|(k, _)| *k == key) {
            Some((_, Source::Constant(old))) if old.same(velocity) => {}
            Some((_, source)) => *source = Source::Constant(velocity),
            None => self.pieces.push((key, Source::Constant(velocity))),
        }
    }

    /// `set_accelerated_motion`: a ramp that exists keeps its speed and only turns.
    fn set_accelerated(&mut self, key: MotionKey, direction: Vector2, speeds: (f64, f64, f64)) {
        match self.pieces.iter_mut().find(|(k, _)| *k == key) {
            Some((
                _,
                Source::Increasing {
                    direction: current, ..
                },
            )) => {
                if !current.same(direction) {
                    *current = direction;
                }
            }
            Some((_, source)) => {
                *source = Source::increasing(direction, speeds.0, speeds.1, speeds.2);
            }
            None => self.pieces.push((
                key,
                Source::increasing(direction, speeds.0, speeds.1, speeds.2),
            )),
        }
    }

    /// Whole pixels to move for `dt` seconds of every piece.
    fn step(&mut self, dt: f64) -> (i32, i32) {
        let mut total = Vector2::default();
        for (_, source) in &mut self.pieces {
            let v = source.velocity(dt);
            total.x += v.x;
            total.y += v.y;
        }
        self.residual.x += total.x * dt;
        self.residual.y += total.y * dt;
        let (px, py) = (whole(self.residual.x), whole(self.residual.y));
        self.residual.x -= f64::from(px);
        self.residual.y -= f64::from(py);
        (px, py)
    }
}

/// Whole pixels towards zero; 2.9999999 (a float sum's error) counts as 3.
fn whole(value: f64) -> i32 {
    let nudged = value + 1e-9_f64.copysign(value);
    #[allow(
        clippy::cast_possible_truncation,
        reason = "a tick's pixels are far inside i32"
    )]
    {
        nudged.trunc() as i32
    }
}

/// The time to move for this tick and when the
/// next is due; a late tick catches up on at most [`MAX_TICKS_BEHIND`] ticks, and the next
/// is never in the past.
fn integration_step(
    now: Duration,
    last_time: Duration,
    next_tick: Duration,
) -> (Duration, Duration) {
    let delta = now.saturating_sub(last_time).min(TICK * MAX_TICKS_BEHIND);
    (delta, (next_tick + TICK).max(now))
}

/// Wakes an idle loop (a source is set): the clock starts now, the first tick is one
/// interval on.
fn wake(motion: &Arc<Mutex<Motion>>, ctx: &mut ActionContext<'_>) {
    let now = ctx.monotonic();
    {
        let mut m = lock(motion);
        if m.live() {
            return;
        }
        m.last_time = now;
        m.next_tick = now + TICK;
    }
    schedule(motion, ctx, TICK);
}

/// One pass of the control loop on the Run's clock: moves, then the next tick while pieces
/// remain.
fn tick(motion: &Arc<Mutex<Motion>>, ctx: &mut ActionContext<'_>) {
    let now = ctx.monotonic();
    let (dx, dy, wait) = {
        let mut m = lock(motion);
        if m.pieces.is_empty() {
            m.timer = None;
            return;
        }
        let (delta, next_tick) = integration_step(now, m.last_time, m.next_tick);
        m.last_time = now;
        m.next_tick = next_tick;
        let (dx, dy) = m.step(delta.as_secs_f64());
        (dx, dy, next_tick.saturating_sub(now))
    };
    if dx != 0 || dy != 0 {
        ctx.outputs.mouse_motion(dx, dy);
    }
    schedule(motion, ctx, wait);
}

fn schedule(motion: &Arc<Mutex<Motion>>, ctx: &mut ActionContext<'_>, delay: Duration) {
    let next = Arc::clone(motion);
    let timer = ctx.timer("mouse motion", delay, AtStop::Cancel, move |ctx| {
        tick(&next, ctx);
    });
    lock(motion).timer = Some(timer);
}

/// The action's functor.
struct MapToMouse {
    /// The action's id: its pieces are its own.
    id: String,
    mode: Mode,
    button: MouseButton,
    direction: f64,
    min_speed: f64,
    max_speed: f64,
    time_to_max_speed: f64,
    activation: Activation,
}

impl MapToMouse {
    /// The wheel gives one notch per press.
    fn button_action(&self, value: &Value, ctx: &mut ActionContext<'_>) {
        let pressed = truthy(value.current);
        match self.button {
            MouseButton::WheelDown | MouseButton::WheelUp => {
                if pressed {
                    ctx.outputs
                        .mouse_wheel(if self.button == MouseButton::WheelDown {
                            1
                        } else {
                            -1
                        });
                }
            }
            button => {
                if pressed {
                    ctx.outputs.mouse_press(button);
                } else {
                    ctx.outputs.mouse_release(button);
                }
            }
        }
    }

    fn speeds(&self) -> (f64, f64, f64) {
        (self.min_speed, self.max_speed, self.time_to_max_speed)
    }

    /// The key of a motion piece.
    fn key(&self, event: &Event) -> MotionKey {
        (self.id.clone(), event.key())
    }

    /// The loop runs, and the piece is watched for mode changes: one that
    /// the new mode doesn't route to the same binding as the mode it started in stops it
    /// (06 S88).
    fn start_piece(&self, key: MotionKey, event: &Event, ctx: &mut ActionContext<'_>) {
        let motion = ctx.run_scope().shared::<Motion>();
        wake(&motion, ctx);
        let started_in = event.mode.clone();
        let watched = key.clone();
        ctx.watch_mode_change(key, move |change| {
            if change.is_same_binding(&watched.1, &started_in, change.new_mode) {
                return false;
            }
            lock(&motion).clear(&watched);
            true
        });
    }

    /// Stops one piece.
    fn stop_piece(&self, key: &MotionKey, ctx: &mut ActionContext<'_>) {
        lock(&ctx.run_scope().shared::<Motion>()).clear(key);
        ctx.unwatch_mode_change(key);
    }

    /// An axis moves the cursor.
    fn axis_motion(&self, event: &Event, value: &Value, ctx: &mut ActionContext<'_>) {
        let current = match value.current {
            InputValue::Axis(v) => v,
            InputValue::Button(true) => 1.0,
            _ => 0.0,
        };
        let mut speed = self.min_speed + current.abs() * (self.max_speed - self.min_speed);
        speed = speed.copysign(current);
        if current.abs() < 1e-3 {
            speed = 0.0;
        }
        let key = self.key(event);
        if speed == 0.0 {
            self.stop_piece(&key, ctx);
            return;
        }
        // Direction 0 is up/down (positive moves down), 90 left/right (positive right).
        let heading = if self.direction == 0.0 {
            180.0
        } else {
            self.direction
        };
        lock(&ctx.run_scope().shared::<Motion>())
            .set_velocity(key.clone(), Vector2::from_compass(heading).scale(speed));
        self.start_piece(key, event, ctx);
    }

    /// A button moves the cursor.
    fn button_motion(&self, event: &Event, ctx: &mut ActionContext<'_>) {
        let key = self.key(event);
        if event.is_pressed() == Some(true) {
            lock(&ctx.run_scope().shared::<Motion>()).set_accelerated(
                key.clone(),
                Vector2::from_compass(self.direction),
                self.speeds(),
            );
            self.start_piece(key, event, ctx);
        } else {
            self.stop_piece(&key, ctx);
        }
    }

    /// Only the hat's own piece stops at the centre.
    fn hat_motion(&self, event: &Event, value: &Value, ctx: &mut ActionContext<'_>) {
        let key = self.key(event);
        let InputValue::Hat(direction) = value.current else {
            return;
        };
        let (x, y) = direction.xy();
        if x == 0 && y == 0 {
            self.stop_piece(&key, ctx);
            return;
        }
        // Hat directions are cartesian with y up; the screen's y grows down.
        let heading = Vector2 {
            x: f64::from(x),
            y: -f64::from(y),
        }
        .normalize();
        lock(&ctx.run_scope().shared::<Motion>()).set_accelerated(
            key.clone(),
            heading,
            self.speeds(),
        );
        self.start_piece(key, event, ctx);
    }
}

impl Action for MapToMouse {
    fn process(&mut self, event: &Event, value: &mut Value, ctx: &mut ActionContext<'_>) -> bool {
        if !self.activation.should_execute(value, false) {
            return false;
        }
        if self.mode == Mode::Motion {
            match event.event_type {
                InputType::JoystickAxis => self.axis_motion(event, value, ctx),
                InputType::JoystickHat => self.hat_motion(event, value, ctx),
                _ => self.button_motion(event, ctx),
            }
        } else {
            self.button_action(value, ctx);
        }
        true
    }

    fn waits_for_end(&self) -> bool {
        self.activation.awaiting_end()
    }
}

/// The mouse button of its name.
fn button_lookup(text: &str) -> Result<MouseButton> {
    Ok(match text {
        "Left" => MouseButton::Left,
        "Right" => MouseButton::Right,
        "Middle" => MouseButton::Middle,
        "Forward" => MouseButton::Forward,
        "Back" => MouseButton::Back,
        "Wheel Up" => MouseButton::WheelUp,
        "Wheel Down" => MouseButton::WheelDown,
        _ => return Err(GremlinError::gremlin("Invalid type in lookup".to_owned())),
    })
}

/// The data read from XML: "mode" Button or Motion; Button reads "button",
/// Motion "direction", "min-speed", "max-speed" (ints) and "time-to-max-speed" (float).
fn build(element: &Element, _ctx: &BuildContext<'_>) -> Result<Option<Box<dyn Action>>> {
    let activation = Activation::from_element(element)?;
    let mode = match read_string(element, "mode")?.as_str() {
        "Button" => Mode::Button,
        "Motion" => Mode::Motion,
        other => {
            return Err(GremlinError::gremlin(format!(
                "Unknown MapToMouseMode: {other}"
            )));
        }
    };
    let (mut button, mut direction, mut min_speed, mut max_speed, mut time_to_max_speed) =
        (MouseButton::Left, 0, 50, 250, 1.0);
    if mode == Mode::Button {
        button = button_lookup(&read_string(element, "button")?)?;
    } else {
        direction = read_int(element, "direction")?;
        min_speed = read_int(element, "min-speed")?;
        max_speed = read_int(element, "max-speed")?;
        time_to_max_speed = read_float(element, "time-to-max-speed")?;
    }
    #[allow(
        clippy::cast_precision_loss,
        reason = "speeds and headings are small integers"
    )]
    let (direction, min_speed, max_speed) = (direction as f64, min_speed as f64, max_speed as f64);
    Ok(Some(Box::new(MapToMouse {
        id: element.attribute("id").unwrap_or_default().to_owned(),
        mode,
        button,
        direction,
        min_speed,
        max_speed,
        time_to_max_speed,
        activation,
    })))
}

pub fn register(factory: &mut ActionFactory) {
    factory.register("map-to-mouse", build);
}

/// The registry's facts about this kind (16 S47-S50).
pub fn declaration() -> gremlin_core::action_registry::ActionDeclaration {
    use gremlin_core::action_registry::{
        ActionDeclaration, BoxValue, Heading, Points, ValueEditor,
    };
    use gremlin_core::event::InputType;
    ActionDeclaration {
        tag: "map-to-mouse",
        name: "Map to Mouse",
        short_name: "Mouse",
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
        keeps_memory: true,
        has_feedback_state: false,
        is_timing_box: false,
        what_it_does: "Moves the mouse or presses its buttons.",
        form: "action_plugins/map_to_mouse/MapToMouseAction.qml",
        icon: "\u{f49b}",
        modes: None,
        box_values: &[
            BoxValue {
                key: "mode",
                label: "Mode",
                line: 1,
                editor: ValueEditor::List,
                shared: None,
            },
            BoxValue {
                key: "button",
                label: "Mouse Button",
                line: 1,
                editor: ValueEditor::List,
                shared: None,
            },
            BoxValue {
                key: "direction",
                label: "Direction",
                line: 1,
                editor: ValueEditor::Number {
                    step: 15.0,
                    min: 0.0,
                    max: 360.0,
                    decimals: 0,
                    scale: 1.0,
                    unit: "\u{b0}",
                },
                shared: None,
            },
            BoxValue {
                key: "speeds",
                label: "Speeds",
                line: 2,
                editor: ValueEditor::Card,
                shared: None,
            },
        ],
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::props::testkit::{
        action, axis, button, hat, profile, profile_with_modes, recorded, root, single, Live,
    };
    use gremlin_core::event::HatDirection;
    use gremlin_core::output::{Recorder, Write};
    use gremlin_core::wiring::Request;

    fn buttons_profile(button: &str) -> gremlin_core::profile_xml::Profile {
        single(
            "button",
            "1",
            "map-to-mouse",
            &[("mode", "string", "Button"), ("button", "string", button)],
        )
    }

    fn motion_props<'a>(
        direction: &'a str,
        min: &'a str,
        max: &'a str,
        ramp: &'a str,
    ) -> Vec<(&'a str, &'a str, &'a str)> {
        vec![
            ("mode", "string", "Motion"),
            ("direction", "int", direction),
            ("min-speed", "int", min),
            ("max-speed", "int", max),
            ("time-to-max-speed", "float", ramp),
        ]
    }

    fn moved(rec: &Recorder) -> (i32, i32) {
        rec.writes().into_iter().fold((0, 0), |(x, y), w| match w {
            Write::MouseMotion(dx, dy) => (x + dx, y + dy),
            _ => (x, y),
        })
    }

    /// Left, right and middle, and a held button that is down until released.
    #[test]
    fn left_right_middle() {
        for (name, b) in [
            ("Left", MouseButton::Left),
            ("Right", MouseButton::Right),
            ("Middle", MouseButton::Middle),
        ] {
            let (mut w, rec) = recorded(&buttons_profile(name), register);
            w.process_event(button(1, true));
            assert_eq!(rec.take(), [Write::MouseButton(b, true)]);
            w.process_event(button(1, false));
            assert_eq!(rec.take(), [Write::MouseButton(b, false)]);
        }
    }

    /// The two side buttons.
    #[test]
    fn the_two_side_buttons() {
        for (name, b) in [
            ("Forward", MouseButton::Forward),
            ("Back", MouseButton::Back),
        ] {
            let (mut w, rec) = recorded(&buttons_profile(name), register);
            w.process_event(button(1, true));
            w.process_event(button(1, false));
            assert_eq!(
                rec.take(),
                [Write::MouseButton(b, true), Write::MouseButton(b, false)]
            );
        }
    }

    /// Wheel sends once per press (05 S86): up is -1, down +1; the release
    /// sends nothing.
    #[test]
    fn wheel_sends_once_per_press() {
        let (mut w, rec) = recorded(&buttons_profile("Wheel Up"), register);
        w.process_event(button(1, true));
        w.process_event(button(1, false));
        assert_eq!(rec.take(), [Write::MouseWheel(-1)]);
        let (mut w, rec) = recorded(&buttons_profile("Wheel Down"), register);
        w.process_event(button(1, true));
        w.process_event(button(1, false));
        assert_eq!(rec.take(), [Write::MouseWheel(1)]);
    }

    /// A button held at Stop is let go (R4).
    #[test]
    fn stop_releases_a_held_button() {
        let (mut w, rec) = recorded(&buttons_profile("Left"), register);
        w.process_event(button(1, true));
        rec.take();
        w.stop();
        assert_eq!(rec.take(), [Write::MouseButton(MouseButton::Left, false)]);
    }

    fn axis_live(direction: &str, min: &str, max: &str) -> Live {
        Live::new(
            &single(
                "axis",
                "1",
                "map-to-mouse",
                &motion_props(direction, min, max, "1.0"),
            ),
            register,
        )
    }

    /// Axis moves the cursor while deflected: 200 px/s at full deflection.
    #[test]
    fn axis_moves_the_cursor_while_deflected() {
        let live = axis_live("90", "100", "200");
        live.send(axis(1, 1.0));
        live.advance(100);
        let (dx, dy) = moved(&live.rec);
        assert!((10..=22).contains(&dx) && dy == 0, "{dx} {dy}");
        live.advance(1000);
        let (dx, dy) = moved(&live.rec);
        assert!((190..=240).contains(&dx) && dy == 0, "{dx} {dy}");
    }

    /// Axis stops the motion at centre.
    #[test]
    fn axis_stops_at_centre() {
        let live = axis_live("90", "100", "200");
        live.send(axis(1, 1.0));
        live.advance(200);
        live.send(axis(1, 0.0));
        let after = moved(&live.rec);
        assert!(after.0 > 0);
        live.advance(500);
        assert_eq!(moved(&live.rec), after);
    }

    /// Axis negative moves the other way.
    #[test]
    fn axis_negative_moves_the_other_way() {
        let live = axis_live("90", "100", "200");
        live.send(axis(1, -1.0));
        live.advance(200);
        let (dx, dy) = moved(&live.rec);
        assert!(dx < 0 && dy == 0);
    }

    /// Axis speed follows the deflection: half is 100 + 0.5 * 100 = 150 px/s.
    #[test]
    fn axis_speed_follows_the_deflection() {
        let live = axis_live("90", "100", "200");
        live.send(axis(1, 1.0));
        live.advance(1000);
        let full = moved(&live.rec).0;
        let live = axis_live("90", "100", "200");
        live.send(axis(1, 0.5));
        live.advance(1000);
        let half = moved(&live.rec).0;
        assert!((130..=170).contains(&half), "{half}");
        assert!(half < full);
    }

    /// Axis direction zero moves up and down: positive moves down.
    #[test]
    fn axis_direction_zero_moves_up_and_down() {
        let live = axis_live("0", "100", "200");
        live.send(axis(1, 1.0));
        live.advance(200);
        let (dx, dy) = moved(&live.rec);
        assert!(dx == 0 && dy > 0, "{dx} {dy}");
        live.send(axis(1, 0.0));
        live.send(axis(1, -1.0));
        let before = moved(&live.rec).1;
        live.advance(400);
        assert!(moved(&live.rec).1 < before);
    }

    /// Button moves at its speed until released: 100 px/s to the right.
    #[test]
    fn button_moves_until_released() {
        let live = Live::new(
            &single(
                "button",
                "1",
                "map-to-mouse",
                &motion_props("90", "100", "100", "1.0"),
            ),
            register,
        );
        live.send(button(1, true));
        live.advance(1000);
        let (dx, dy) = moved(&live.rec);
        assert!((90..=110).contains(&dx) && dy == 0, "{dx} {dy}");
        live.send(button(1, false));
        let stopped = moved(&live.rec);
        live.advance(300);
        assert_eq!(moved(&live.rec), stopped);
    }

    /// A button ramps from min to max over the time to max speed (`IncreasingVelocity`).
    #[test]
    fn button_ramps_to_max_speed() {
        let live = Live::new(
            &single(
                "button",
                "1",
                "map-to-mouse",
                &motion_props("90", "100", "200", "1.0"),
            ),
            register,
        );
        live.send(button(1, true));
        live.advance(2000);
        // 1 s ramping 100 -> 200 (150 px) and 1 s at 200.
        let (dx, _) = moved(&live.rec);
        assert!((340..=360).contains(&dx), "{dx}");
    }

    /// Hat moves in its direction: north is up on the screen.
    #[test]
    fn hat_moves_in_its_direction() {
        let live = Live::new(
            &single(
                "hat",
                "1",
                "map-to-mouse",
                &motion_props("0", "100", "100", "1.0"),
            ),
            register,
        );
        live.send(hat(1, HatDirection::North));
        live.advance(500);
        let (dx, dy) = moved(&live.rec);
        assert!(dx == 0 && dy < 0, "{dx} {dy}");
        live.send(hat(1, HatDirection::Center));
        let stopped = moved(&live.rec);
        live.advance(300);
        assert_eq!(moved(&live.rec), stopped);
    }

    /// Two inputs add up (06 S72): an axis (200 px/s) and a button (100
    /// px/s) on the same action add up.
    #[test]
    fn two_inputs_add_up() {
        let p = profile(
            &[("axis", "1", "r1"), ("button", "8", "r2")],
            &[
                root("r1", "a1"),
                root("r2", "a2"),
                action(
                    "a1",
                    "map-to-mouse",
                    &motion_props("90", "100", "200", "1.0"),
                ),
                action(
                    "a2",
                    "map-to-mouse",
                    &motion_props("90", "100", "100", "1.0"),
                ),
            ],
        );
        let live = Live::new(&p, register);
        live.send(axis(1, 1.0));
        live.send(button(8, true));
        live.advance(1000);
        let (dx, dy) = moved(&live.rec);
        assert!((270..=330).contains(&dx) && dy == 0, "{dx} {dy}");
    }

    /// Stop ends the motion with its Run, and a new Run moves again.
    #[test]
    fn stop_ends_the_motion_and_a_new_run_moves_again() {
        let live = axis_live("90", "100", "200");
        live.send(axis(1, 1.0));
        live.advance(100);
        live.stop();
        live.rec.take();
        live.advance(200);
        assert_eq!(moved(&live.rec), (0, 0));
        live.wiring.lock().unwrap().start("Default");
        live.send(axis(1, 1.0));
        live.advance(100);
        assert!(moved(&live.rec).0 > 0);
    }

    #[test]
    fn an_unknown_mode_fails_the_build() {
        let p = single("button", "1", "map-to-mouse", &[("mode", "string", "Spin")]);
        assert!(crate::testkit::strict(gremlin_core::wiring::Wiring::build(
            &p,
            &crate::props::testkit::factory(register)
        ))
        .is_err());
    }

    #[test]
    fn a_whole_pixel_nudge_counts_2_9999999_as_3() {
        assert_eq!(whole(2.999_999_999_9), 3);
        assert_eq!(whole(-2.999_999_999_9), -3);
        assert_eq!(whole(0.9), 0);
    }

    /// A late tick moves for the time that passed, at most
    /// `MAX_TICKS_BEHIND` ticks, and the next tick is never in the past.
    #[test]
    fn a_late_tick_catches_up_at_most_five_ticks() {
        let ms = Duration::from_millis;
        assert_eq!(
            integration_step(ms(110), ms(100), ms(110)),
            (ms(10), ms(120))
        );
        assert_eq!(
            integration_step(ms(135), ms(100), ms(110)),
            (ms(35), ms(135))
        );
        assert_eq!(
            integration_step(ms(400), ms(100), ms(110)),
            (ms(50), ms(400))
        );
    }

    /// One `MouseMotionManager` for the Run: two actions' pieces share one tick and one
    /// carried pixel (two 50 px/s pieces move 1 px in the first 10 ms tick; each on its own
    /// would carry half a pixel).
    #[test]
    fn every_action_shares_one_motion() {
        let p = profile(
            &[("axis", "1", "r1"), ("axis", "2", "r2")],
            &[
                root("r1", "a1"),
                root("r2", "a2"),
                action("a1", "map-to-mouse", &motion_props("90", "50", "50", "1.0")),
                action("a2", "map-to-mouse", &motion_props("90", "50", "50", "1.0")),
            ],
        );
        let live = Live::new(&p, register);
        live.send(axis(1, 1.0));
        live.send(axis(2, 1.0));
        assert_eq!(live.wiring.lock().unwrap().run_scope().pending(), 1);
        live.advance(10);
        assert_eq!(moved(&live.rec), (1, 0));
    }

    fn mode_live(modes: &str) -> Live {
        let p = profile_with_modes(
            &[("axis", "1", "r")],
            &[
                root("r", "a"),
                action(
                    "a",
                    "map-to-mouse",
                    &motion_props("90", "100", "200", "1.0"),
                ),
            ],
            modes,
        );
        Live::new(&p, register)
    }

    /// 06 S88: a mode that doesn't route the axis to the same binding stops its motion.
    #[test]
    fn a_mode_change_away_from_the_binding_stops_the_motion() {
        let live = mode_live(crate::props::testkit::MODES);
        live.send(axis(1, 1.0));
        live.advance(100);
        live.wiring
            .lock()
            .unwrap()
            .apply(Request::SwitchMode("Other".into()));
        assert!(moved(&live.rec).0 > 0);
        live.rec.take();
        live.advance(300);
        assert_eq!(moved(&live.rec), (0, 0));
    }

    /// An inherited child mode routes to the same binding: the motion goes on.
    #[test]
    fn a_child_mode_that_inherits_the_binding_keeps_the_motion() {
        let live = mode_live("<mode>Default</mode><mode parent=\"Default\">Child</mode>");
        live.send(axis(1, 1.0));
        live.advance(100);
        live.wiring
            .lock()
            .unwrap()
            .apply(Request::SwitchMode("Child".into()));
        live.rec.take();
        live.advance(300);
        assert!(moved(&live.rec).0 > 0);
    }
}
