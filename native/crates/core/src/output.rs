// SPDX-License-Identifier: GPL-3.0-only

//! What actions write through (the layer rule: actions reach outputs only here, never a
//! driver). Python `gremlin/modules/output.py` (`write_vjoy`, `write_xbox`),
//! `gremlin/keyboard.py` (`send_key_down` / `send_key_up`, the key sender),
//! `gremlin/sendinput.py` (mouse) and the held keys and buttons of `gremlin/run_scope.py`.
//!
//! Each output is a trait; the app implements them over the output module, `drivers` and
//! `os_win`. [`Recorder`] is the fake: one ordered log of every write.
//! [`Outputs`] lives on the input thread and is handed to actions in an
//! [`ActionContext`](crate::wiring::ActionContext).

use std::sync::{Arc, Mutex};

use crate::event::HatDirection;
use crate::sync::lock;

/// One vJoy write: axis -1..1, button pressed, hat direction (Python `write_vjoy` kinds).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum VJoyWrite {
    Axis(u32, f64),
    Button(u32, bool),
    Hat(u32, HatDirection),
}

/// An Xbox pad control (Python `vigem.xbox.XboxTarget`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum XboxTarget {
    LeftStickX,
    LeftStickY,
    RightStickX,
    RightStickY,
    LeftTrigger,
    RightTrigger,
    A,
    B,
    X,
    Y,
    LeftShoulder,
    RightShoulder,
    LeftThumb,
    RightThumb,
    Start,
    Back,
    Guide,
    DpadUp,
    DpadDown,
    DpadLeft,
    DpadRight,
    Dpad,
}

impl XboxTarget {
    /// The name in the profile (Python `XboxTarget.value`).
    pub fn name(self) -> &'static str {
        match self {
            Self::LeftStickX => "left_stick_x",
            Self::LeftStickY => "left_stick_y",
            Self::RightStickX => "right_stick_x",
            Self::RightStickY => "right_stick_y",
            Self::LeftTrigger => "left_trigger",
            Self::RightTrigger => "right_trigger",
            Self::A => "a",
            Self::B => "b",
            Self::X => "x",
            Self::Y => "y",
            Self::LeftShoulder => "left_shoulder",
            Self::RightShoulder => "right_shoulder",
            Self::LeftThumb => "left_thumb",
            Self::RightThumb => "right_thumb",
            Self::Start => "start",
            Self::Back => "back",
            Self::Guide => "guide",
            Self::DpadUp => "dpad_up",
            Self::DpadDown => "dpad_down",
            Self::DpadLeft => "dpad_left",
            Self::DpadRight => "dpad_right",
            Self::Dpad => "dpad",
        }
    }
}

/// A value for an Xbox control: sticks and triggers -1..1, buttons pressed, the D-pad a hat.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum XboxValue {
    Axis(f64),
    Button(bool),
    Hat(HatDirection),
}

/// A keyboard key (Python `keyboard.Key`); held keys are told apart by scan code and
/// extended flag, as `run_scope.hold` does.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Key {
    pub scan_code: u32,
    pub extended: bool,
    pub virtual_code: u32,
}

/// A mouse button (Python `gremlin.types.MouseButton`, same numbers).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum MouseButton {
    Left = 1,
    Right = 2,
    Middle = 3,
    Forward = 4,
    Back = 5,
    WheelUp = 10,
    WheelDown = 11,
}

/// vJoy through the output module (claims, keep-alive, trace). False when not written.
pub trait VJoyWriter: Send {
    fn write_vjoy(&mut self, vjoy_id: u32, write: VJoyWrite) -> bool;
}

/// Xbox pads through the output module (a pass-through to ViGEm). False when not sent.
pub trait XboxWriter: Send {
    fn write_xbox(&mut self, pad_id: u32, target: XboxTarget, value: XboxValue) -> bool;
}

/// Keys in order on the app's key sender thread (keybd_event on the input thread stopped
/// real keys reaching the program, `keyboard.py` gap B4-KBD-INPUT-THREAD). Must not block.
pub trait KeySender: Send {
    fn send_key(&mut self, key: Key, down: bool);
}

/// The mouse (Python `sendinput.mouse_press` / `mouse_release` / `mouse_wheel` /
/// `mouse_relative_motion`).
pub trait MouseSender: Send {
    fn button(&mut self, button: MouseButton, pressed: bool);
    fn wheel(&mut self, motion: i32);
    fn motion(&mut self, dx: i32, dy: i32);
}

/// One write, as the [`Recorder`] logs it.
#[derive(Clone, Debug, PartialEq)]
pub enum Write {
    VJoy(u32, VJoyWrite),
    Xbox(u32, XboxTarget, XboxValue),
    Key(Key, bool),
    MouseButton(MouseButton, bool),
    MouseWheel(i32),
    MouseMotion(i32, i32),
}

/// The fake for every output: one shared, ordered log. Clones share it.
#[derive(Clone, Debug, Default)]
pub struct Recorder {
    log: Arc<Mutex<Vec<Write>>>,
}

impl Recorder {
    pub fn new() -> Self {
        Self::default()
    }

    /// The writes so far, oldest first.
    pub fn writes(&self) -> Vec<Write> {
        lock(&self.log).clone()
    }

    /// The writes so far, and forgets them.
    pub fn take(&self) -> Vec<Write> {
        std::mem::take(&mut *lock(&self.log))
    }

    fn push(&self, write: Write) {
        lock(&self.log).push(write);
    }
}

impl VJoyWriter for Recorder {
    fn write_vjoy(&mut self, vjoy_id: u32, write: VJoyWrite) -> bool {
        self.push(Write::VJoy(vjoy_id, write));
        true
    }
}

impl XboxWriter for Recorder {
    fn write_xbox(&mut self, pad_id: u32, target: XboxTarget, value: XboxValue) -> bool {
        self.push(Write::Xbox(pad_id, target, value));
        true
    }
}

impl KeySender for Recorder {
    fn send_key(&mut self, key: Key, down: bool) {
        self.push(Write::Key(key, down));
    }
}

impl MouseSender for Recorder {
    fn button(&mut self, button: MouseButton, pressed: bool) {
        self.push(Write::MouseButton(button, pressed));
    }

    fn wheel(&mut self, motion: i32) {
        self.push(Write::MouseWheel(motion));
    }

    fn motion(&mut self, dx: i32, dy: i32) {
        self.push(Write::MouseMotion(dx, dy));
    }
}

/// No output: writes are dropped and answer false.
#[derive(Clone, Copy, Debug, Default)]
pub struct NoOutput;

impl VJoyWriter for NoOutput {
    fn write_vjoy(&mut self, _: u32, _: VJoyWrite) -> bool {
        false
    }
}

impl XboxWriter for NoOutput {
    fn write_xbox(&mut self, _: u32, _: XboxTarget, _: XboxValue) -> bool {
        false
    }
}

impl KeySender for NoOutput {
    fn send_key(&mut self, _: Key, _: bool) {}
}

impl MouseSender for NoOutput {
    fn button(&mut self, _: MouseButton, _: bool) {}
    fn wheel(&mut self, _: i32) {}
    fn motion(&mut self, _: i32, _: i32) {}
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Held {
    Key(Key),
    Mouse(MouseButton),
}

impl Held {
    fn same(self, other: Held) -> bool {
        match (self, other) {
            (Held::Key(a), Held::Key(b)) => a.scan_code == b.scan_code && a.extended == b.extended,
            (Held::Mouse(a), Held::Mouse(b)) => a == b,
            _ => false,
        }
    }
}

/// Every output an action writes to, and the keys and mouse buttons a Run holds down.
pub struct Outputs {
    vjoy: Box<dyn VJoyWriter>,
    xbox: Box<dyn XboxWriter>,
    keys: Box<dyn KeySender>,
    mouse: Box<dyn MouseSender>,
    /// Pressed during the Run and not up again, in press order (`run_scope._held`).
    held: Vec<Held>,
    running: bool,
}

impl Default for Outputs {
    fn default() -> Self {
        Self::new(
            Box::new(NoOutput),
            Box::new(NoOutput),
            Box::new(NoOutput),
            Box::new(NoOutput),
        )
    }
}

impl Outputs {
    pub fn new(
        vjoy: Box<dyn VJoyWriter>,
        xbox: Box<dyn XboxWriter>,
        keys: Box<dyn KeySender>,
        mouse: Box<dyn MouseSender>,
    ) -> Self {
        Self {
            vjoy,
            xbox,
            keys,
            mouse,
            held: Vec::new(),
            running: false,
        }
    }

    /// Every output writes to one [`Recorder`] (tests).
    pub fn recording() -> (Self, Recorder) {
        let r = Recorder::new();
        let outputs = Self::new(
            Box::new(r.clone()),
            Box::new(r.clone()),
            Box::new(r.clone()),
            Box::new(r.clone()),
        );
        (outputs, r)
    }

    pub fn write_vjoy(&mut self, vjoy_id: u32, write: VJoyWrite) -> bool {
        self.vjoy.write_vjoy(vjoy_id, write)
    }

    pub fn write_xbox(&mut self, pad_id: u32, target: XboxTarget, value: XboxValue) -> bool {
        self.xbox.write_xbox(pad_id, target, value)
    }

    /// `keyboard.send_key_down`: held until it goes up or Stop releases it.
    pub fn key_down(&mut self, key: Key) {
        self.keys.send_key(key, true);
        self.hold(Held::Key(key));
    }

    pub fn key_up(&mut self, key: Key) {
        self.keys.send_key(key, false);
        self.let_go(Held::Key(key));
    }

    /// `sendinput.mouse_press`: held until released or Stop releases it.
    pub fn mouse_press(&mut self, button: MouseButton) {
        self.hold(Held::Mouse(button));
        self.mouse.button(button, true);
    }

    pub fn mouse_release(&mut self, button: MouseButton) {
        self.let_go(Held::Mouse(button));
        self.mouse.button(button, false);
    }

    /// Positive is down (Python `mouse_wheel`).
    pub fn mouse_wheel(&mut self, motion: i32) {
        self.mouse.wheel(motion);
    }

    pub fn mouse_motion(&mut self, dx: i32, dy: i32) {
        self.mouse.motion(dx, dy);
    }

    /// Run start (true) and Stop (false): only output pressed during a Run is held (R4).
    pub fn set_running(&mut self, running: bool) {
        self.running = running;
        if running {
            self.held.clear();
        }
    }

    /// The keys and mouse buttons still down, in press order.
    pub fn held_keys(&self) -> Vec<Key> {
        self.held
            .iter()
            .filter_map(|h| match h {
                Held::Key(k) => Some(*k),
                Held::Mouse(_) => None,
            })
            .collect()
    }

    pub fn held_mouse(&self) -> Vec<MouseButton> {
        self.held
            .iter()
            .filter_map(|h| match h {
                Held::Mouse(b) => Some(*b),
                Held::Key(_) => None,
            })
            .collect()
    }

    /// Releases what is still down, last pressed first (`run_scope.release_held`).
    pub fn release_held(&mut self) {
        for held in std::mem::take(&mut self.held).into_iter().rev() {
            match held {
                Held::Key(key) => self.keys.send_key(key, false),
                Held::Mouse(button) => self.mouse.button(button, false),
            }
        }
    }

    fn hold(&mut self, held: Held) {
        if !self.running {
            return;
        }
        // Pressed again: moved to the end, so it is released first.
        self.held.retain(|h| !h.same(held));
        self.held.push(held);
    }

    fn let_go(&mut self, held: Held) {
        self.held.retain(|h| !h.same(held));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn key(scan: u32) -> Key {
        Key {
            scan_code: scan,
            extended: false,
            virtual_code: scan + 100,
        }
    }

    #[test]
    fn every_output_is_recorded_in_order() {
        let (mut o, r) = Outputs::recording();
        assert!(o.write_vjoy(1, VJoyWrite::Axis(2, -0.5)));
        assert!(o.write_xbox(1, XboxTarget::A, XboxValue::Button(true)));
        o.key_down(key(30));
        o.mouse_press(MouseButton::Left);
        o.mouse_wheel(1);
        o.mouse_motion(3, -4);
        o.mouse_release(MouseButton::Left);
        o.key_up(key(30));
        assert_eq!(
            r.take(),
            [
                Write::VJoy(1, VJoyWrite::Axis(2, -0.5)),
                Write::Xbox(1, XboxTarget::A, XboxValue::Button(true)),
                Write::Key(key(30), true),
                Write::MouseButton(MouseButton::Left, true),
                Write::MouseWheel(1),
                Write::MouseMotion(3, -4),
                Write::MouseButton(MouseButton::Left, false),
                Write::Key(key(30), false),
            ]
        );
    }

    #[test]
    fn the_key_sender_gets_keys_in_order() {
        let (mut o, r) = Outputs::recording();
        for scan in [30, 31, 32] {
            o.key_down(key(scan));
        }
        for scan in [31, 30, 32] {
            o.key_up(key(scan));
        }
        let order: Vec<(u32, bool)> = r
            .take()
            .into_iter()
            .map(|w| match w {
                Write::Key(k, down) => (k.scan_code, down),
                other => panic!("not a key: {other:?}"),
            })
            .collect();
        assert_eq!(
            order,
            [
                (30, true),
                (31, true),
                (32, true),
                (31, false),
                (30, false),
                (32, false)
            ]
        );
    }

    #[test]
    fn stop_releases_what_is_held_last_pressed_first() {
        let (mut o, r) = Outputs::recording();
        o.key_down(key(1)); // before the Run: not held (R4)
        o.set_running(true);
        o.key_down(key(2));
        o.mouse_press(MouseButton::Right);
        o.key_down(key(3));
        o.key_up(key(3));
        o.key_down(key(2)); // again: now the last pressed
        assert_eq!(o.held_keys(), [key(2)]);
        assert_eq!(o.held_mouse(), [MouseButton::Right]);
        r.take();
        o.release_held();
        assert_eq!(
            r.take(),
            [
                Write::Key(key(2), false),
                Write::MouseButton(MouseButton::Right, false)
            ]
        );
        assert!(o.held_keys().is_empty());
    }

    #[test]
    fn no_output_answers_false() {
        let mut o = Outputs::default();
        assert!(!o.write_vjoy(1, VJoyWrite::Button(1, true)));
        assert!(!o.write_xbox(1, XboxTarget::Dpad, XboxValue::Hat(HatDirection::North)));
    }
}
