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

// ---- Host services (sound, speech, OSC, commands) ----------------------------------------
// Each is the request an action hands to the app; the app's implementation does the work
// (audio device, main-thread speech engine, UDP, process start). Nothing here opens a socket,
// plays audio or starts a process. The implementations drop requests while no Run is on
// (Python `AudioPlayer._is_ready`, `TTSManager._running`: 06 Q8).

/// How Play Sound treats a sound while another plays (option `action/play-sound/playback-mode`,
/// Python `AudioPlayer._playback_mode`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum PlaybackMode {
    /// Waits for the previous sound to finish.
    #[default]
    Sequential,
    /// Cancels the sounds playing.
    Interrupt,
    /// Plays in parallel.
    Overlap,
}

impl PlaybackMode {
    /// The option's value text.
    pub fn from_name(name: &str) -> Option<Self> {
        match name {
            "Sequential" => Some(Self::Sequential),
            "Interrupt" => Some(Self::Interrupt),
            "Overlap" => Some(Self::Overlap),
            _ => None,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::Sequential => "Sequential",
            Self::Interrupt => "Interrupt",
            Self::Overlap => "Overlap",
        }
    }
}

/// One sound to play (Python `AudioPlayer.enqueue(file_name, volume)`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SoundRequest {
    pub file: String,
    /// 0 (mute) to 100.
    pub volume: i32,
}

/// The audio player. `Err` is a file that cannot be decoded or played (the action logs it).
pub trait SoundPlayer: Send {
    /// The option changed (`AudioPlayer.refresh`).
    fn set_playback_mode(&mut self, _mode: PlaybackMode) {}
    fn play(&mut self, request: SoundRequest) -> std::result::Result<(), String>;
}

/// Where Text to Speech puts a request (Python `tts.TTSQueueMode`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SpeechQueueMode {
    QueueBack,
    QueueFront,
    Interrupt,
}

impl SpeechQueueMode {
    /// The profile's text (`TTSQueueMode` values).
    pub fn from_name(name: &str) -> Option<Self> {
        match name {
            "queue-back" => Some(Self::QueueBack),
            "queue-front" => Some(Self::QueueFront),
            "interrupt" => Some(Self::Interrupt),
            _ => None,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::QueueBack => "queue-back",
            Self::QueueFront => "queue-front",
            Self::Interrupt => "interrupt",
        }
    }
}

/// Words to say (Python `tts.TTSRequest`).
#[derive(Clone, Debug, PartialEq)]
pub struct SpeechRequest {
    pub text: String,
    pub rate: f64,
    pub volume: f64,
    pub pitch: f64,
}

/// The speech engine. The app's implementation hands the request to the main thread
/// (`TTSManager.enqueue`); the engine is a Qt object of that thread.
pub trait SpeechService: Send {
    /// The option `action/text-to-speech/voice` changed; "" is the system voice
    /// (`TTSManager.update_voice`).
    fn set_voice(&mut self, _name: &str) {}
    fn speak(&mut self, request: SpeechRequest, mode: SpeechQueueMode);
}

/// An OSC value's type (Python `osc_output.VALUE_TYPES`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OscType {
    Auto,
    Int,
    Float,
    Bool,
    Text,
}

impl OscType {
    pub fn from_name(name: &str) -> Option<Self> {
        match name {
            "auto" => Some(Self::Auto),
            "int" => Some(Self::Int),
            "float" => Some(Self::Float),
            "bool" => Some(Self::Bool),
            "text" => Some(Self::Text),
            _ => None,
        }
    }
}

/// An OSC value before conversion: a fixed value's text, or a number from the input.
#[derive(Clone, Debug, PartialEq)]
pub enum OscValue {
    Text(String),
    Number(f64),
}

/// One OSC value and the type it is converted to by the sender (`osc_output.convert`).
#[derive(Clone, Debug, PartialEq)]
pub struct OscArg {
    pub value: OscValue,
    pub kind: OscType,
}

/// One OSC message to send (Python `osc_output.send(target_id, address, values, types, source)`).
#[derive(Clone, Debug, PartialEq)]
pub struct OscRequest {
    /// A target's id, or "reply" for the last sender.
    pub target: String,
    pub address: String,
    pub args: Vec<OscArg>,
    /// Who sends, for the trace ("Send OSC").
    pub source: String,
}

/// The OSC output. False when the message did not go (Output off, no Run, no such target).
pub trait OscSender: Send {
    fn send(&mut self, request: OscRequest) -> bool;
}

/// Starts programs (Python `QProcess.startDetached`).
pub trait CommandLauncher: Send {
    /// True when the program started.
    fn start_detached(&mut self, executable: &str, arguments: &[String]) -> bool;
}

/// One call to a host service, as the [`HostRecorder`] logs it.
#[derive(Clone, Debug, PartialEq)]
pub enum HostCall {
    /// The mode the player had when it was asked.
    Sound(SoundRequest, PlaybackMode),
    Voice(String),
    Speech(SpeechRequest, SpeechQueueMode),
    Osc(OscRequest),
    Command(String, Vec<String>),
}

#[derive(Debug)]
struct HostState {
    calls: Vec<HostCall>,
    mode: PlaybackMode,
    sound_error: Option<String>,
    osc_sent: bool,
    command_started: bool,
}

/// The fake for every host service: one shared, ordered log. Clones share it. By default
/// sounds play, OSC goes and commands start; the setters make them fail.
#[derive(Clone, Debug)]
pub struct HostRecorder {
    state: Arc<Mutex<HostState>>,
}

impl Default for HostRecorder {
    fn default() -> Self {
        Self {
            state: Arc::new(Mutex::new(HostState {
                calls: Vec::new(),
                mode: PlaybackMode::default(),
                sound_error: None,
                osc_sent: true,
                command_started: true,
            })),
        }
    }
}

impl HostRecorder {
    pub fn new() -> Self {
        Self::default()
    }

    /// The calls so far, oldest first.
    pub fn calls(&self) -> Vec<HostCall> {
        lock(&self.state).calls.clone()
    }

    /// The calls so far, and forgets them.
    pub fn take(&self) -> Vec<HostCall> {
        std::mem::take(&mut lock(&self.state).calls)
    }

    /// `play` answers this error (a file that cannot be decoded); None plays again.
    pub fn fail_sounds(&self, error: Option<&str>) {
        lock(&self.state).sound_error = error.map(str::to_owned);
    }

    /// What `send` answers.
    pub fn set_osc_sent(&self, sent: bool) {
        lock(&self.state).osc_sent = sent;
    }

    /// What `start_detached` answers.
    pub fn set_command_started(&self, started: bool) {
        lock(&self.state).command_started = started;
    }

    fn push(&self, call: HostCall) {
        lock(&self.state).calls.push(call);
    }
}

impl SoundPlayer for HostRecorder {
    fn set_playback_mode(&mut self, mode: PlaybackMode) {
        lock(&self.state).mode = mode;
    }

    fn play(&mut self, request: SoundRequest) -> std::result::Result<(), String> {
        let mut state = lock(&self.state);
        let mode = state.mode;
        state.calls.push(HostCall::Sound(request, mode));
        state.sound_error.clone().map_or(Ok(()), Err)
    }
}

impl SpeechService for HostRecorder {
    fn set_voice(&mut self, name: &str) {
        self.push(HostCall::Voice(name.to_owned()));
    }

    fn speak(&mut self, request: SpeechRequest, mode: SpeechQueueMode) {
        self.push(HostCall::Speech(request, mode));
    }
}

impl OscSender for HostRecorder {
    fn send(&mut self, request: OscRequest) -> bool {
        let mut state = lock(&self.state);
        state.calls.push(HostCall::Osc(request));
        state.osc_sent
    }
}

impl CommandLauncher for HostRecorder {
    fn start_detached(&mut self, executable: &str, arguments: &[String]) -> bool {
        let mut state = lock(&self.state);
        state
            .calls
            .push(HostCall::Command(executable.to_owned(), arguments.to_vec()));
        state.command_started
    }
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

impl SoundPlayer for NoOutput {
    fn play(&mut self, _: SoundRequest) -> std::result::Result<(), String> {
        Ok(())
    }
}

impl SpeechService for NoOutput {
    fn speak(&mut self, _: SpeechRequest, _: SpeechQueueMode) {}
}

impl OscSender for NoOutput {
    fn send(&mut self, _: OscRequest) -> bool {
        false
    }
}

impl CommandLauncher for NoOutput {
    fn start_detached(&mut self, _: &str, _: &[String]) -> bool {
        false
    }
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
    sound: Box<dyn SoundPlayer>,
    speech: Box<dyn SpeechService>,
    osc: Box<dyn OscSender>,
    launcher: Box<dyn CommandLauncher>,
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
            sound: Box::new(NoOutput),
            speech: Box::new(NoOutput),
            osc: Box::new(NoOutput),
            launcher: Box::new(NoOutput),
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

    /// The host services start as no-ops ([`NoOutput`]); the app sets its own.
    pub fn set_sound_player(&mut self, sound: Box<dyn SoundPlayer>) {
        self.sound = sound;
    }

    pub fn set_speech_service(&mut self, speech: Box<dyn SpeechService>) {
        self.speech = speech;
    }

    pub fn set_osc_sender(&mut self, osc: Box<dyn OscSender>) {
        self.osc = osc;
    }

    pub fn set_command_launcher(&mut self, launcher: Box<dyn CommandLauncher>) {
        self.launcher = launcher;
    }

    /// [`Outputs::recording`] plus every host service writing to one [`HostRecorder`] (tests).
    pub fn recording_with_host() -> (Self, Recorder, HostRecorder) {
        let (mut outputs, recorder) = Self::recording();
        let host = HostRecorder::new();
        outputs.set_sound_player(Box::new(host.clone()));
        outputs.set_speech_service(Box::new(host.clone()));
        outputs.set_osc_sender(Box::new(host.clone()));
        outputs.set_command_launcher(Box::new(host.clone()));
        (outputs, recorder, host)
    }

    pub fn sound(&mut self) -> &mut dyn SoundPlayer {
        &mut *self.sound
    }

    pub fn speech(&mut self) -> &mut dyn SpeechService {
        &mut *self.speech
    }

    pub fn osc(&mut self) -> &mut dyn OscSender {
        &mut *self.osc
    }

    pub fn launcher(&mut self) -> &mut dyn CommandLauncher {
        &mut *self.launcher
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

    #[test]
    fn host_services_are_no_ops_until_set() {
        let mut o = Outputs::default();
        assert!(o
            .sound()
            .play(SoundRequest {
                file: "a.wav".into(),
                volume: 50
            })
            .is_ok());
        assert!(!o.launcher().start_detached("x", &[]));
    }

    #[test]
    fn host_calls_are_recorded_in_order() {
        let (mut o, _, host) = Outputs::recording_with_host();
        o.sound().set_playback_mode(PlaybackMode::Overlap);
        o.sound()
            .play(SoundRequest {
                file: "a.wav".into(),
                volume: 30,
            })
            .unwrap();
        o.speech().speak(
            SpeechRequest {
                text: "hi".into(),
                rate: 0.0,
                volume: 1.0,
                pitch: 0.0,
            },
            SpeechQueueMode::Interrupt,
        );
        assert!(o.launcher().start_detached("p.exe", &["-a".to_owned()]));
        host.set_osc_sent(false);
        let request = OscRequest {
            target: "reply".into(),
            address: "/a".into(),
            args: vec![OscArg {
                value: OscValue::Number(1.0),
                kind: OscType::Auto,
            }],
            source: "Send OSC".into(),
        };
        assert!(!o.osc().send(request.clone()));
        assert_eq!(
            host.take(),
            [
                HostCall::Sound(
                    SoundRequest {
                        file: "a.wav".into(),
                        volume: 30
                    },
                    PlaybackMode::Overlap
                ),
                HostCall::Speech(
                    SpeechRequest {
                        text: "hi".into(),
                        rate: 0.0,
                        volume: 1.0,
                        pitch: 0.0
                    },
                    SpeechQueueMode::Interrupt
                ),
                HostCall::Command("p.exe".into(), vec!["-a".into()]),
                HostCall::Osc(request),
            ]
        );
    }

    #[test]
    fn option_names_round_trip() {
        for mode in [
            PlaybackMode::Sequential,
            PlaybackMode::Interrupt,
            PlaybackMode::Overlap,
        ] {
            assert_eq!(PlaybackMode::from_name(mode.name()), Some(mode));
        }
        assert_eq!(PlaybackMode::from_name("Loop"), None);
        for mode in [
            SpeechQueueMode::QueueBack,
            SpeechQueueMode::QueueFront,
            SpeechQueueMode::Interrupt,
        ] {
            assert_eq!(SpeechQueueMode::from_name(mode.name()), Some(mode));
        }
    }
}
