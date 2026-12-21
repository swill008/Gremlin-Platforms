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

use std::collections::HashMap;

use crate::event::{HatDirection, InputType, InputValue};
use crate::sync::lock;
use crate::voice::VoiceSettings;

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
    /// Sets an output directly; a button let go here forgets who held it.
    fn write_vjoy(&mut self, vjoy_id: u32, write: VJoyWrite) -> bool;
    /// Map to vJoy's button: `source` (one action on its input) holds it or lets go; the
    /// button lets go with its last holder. False when a write was needed and failed.
    fn hold_vjoy_button(&mut self, vjoy_id: u32, button: u32, _source: u64, pressed: bool) -> bool {
        self.write_vjoy(vjoy_id, VJoyWrite::Button(button, pressed))
    }
    /// Map to vJoy's hat direction or axis end from a button (05 S185, S186): `source`
    /// holds it or lets go; what the holders of that control hold together is written
    /// ([`ValueHolds`]). False when a write was needed and failed.
    fn hold_vjoy_value(
        &mut self,
        vjoy_id: u32,
        hold: VJoyHold,
        _source: u64,
        pressed: bool,
    ) -> bool {
        let write = if pressed { hold.write() } else { hold.rest() };
        self.write_vjoy(vjoy_id, write)
    }
    /// Forgets every hold; the buttons, hats and axes stay as they are.
    fn forget_vjoy_holds(&mut self) {}
}

/// What Map to vJoy holds on a vJoy control while a button is down (05 S185, S186): a hat
/// direction, or an axis at one end.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum VJoyHold {
    /// Hat number, direction (never the centre).
    Hat(u32, HatDirection),
    /// Axis number, value (+1 the upper end, -1 the lower end).
    Axis(u32, f64),
}

impl VJoyHold {
    /// The write that holds it.
    pub fn write(self) -> VJoyWrite {
        match self {
            Self::Hat(hat, direction) => VJoyWrite::Hat(hat, direction),
            Self::Axis(axis, value) => VJoyWrite::Axis(axis, value),
        }
    }

    /// The write that lets the control go: the hat centred, the axis in the middle.
    pub fn rest(self) -> VJoyWrite {
        match self {
            Self::Hat(hat, _) => VJoyWrite::Hat(hat, HatDirection::Center),
            Self::Axis(axis, _) => VJoyWrite::Axis(axis, 0.0),
        }
    }

    /// The same control: the same hat, or the same axis.
    fn same_control(self, other: VJoyHold) -> bool {
        match (self, other) {
            (Self::Hat(a, _), Self::Hat(b, _)) | (Self::Axis(a, _), Self::Axis(b, _)) => a == b,
            _ => false,
        }
    }

    /// A direct write to this control.
    fn written_by(self, write: VJoyWrite) -> bool {
        match (self, write) {
            (Self::Hat(a, _), VJoyWrite::Hat(b, _)) | (Self::Axis(a, _), VJoyWrite::Axis(b, _)) => {
                a == b
            }
            _ => false,
        }
    }
}

/// Who holds each vJoy hat direction and axis end through Map to vJoy from a button
/// (05 S185, S186), kept by the output module beside [`ButtonHolds`] and forgotten with
/// them (Run start, Stop, Pause, an unplug, 06 S195). Several buttons on one hat: the
/// last pressed wins, and two held cardinal neighbours give the diagonal between them;
/// releasing one returns to what is still held, the last one centres the hat. An axis:
/// the last pressed end wins, the last release puts it in the middle. A direct write to
/// the control (a real hat or axis, a macro) overrules the holds: their releases change
/// nothing, so the last change wins.
#[derive(Debug, Default)]
pub struct ValueHolds {
    holds: Vec<ValueHold>,
    /// Counts presses, so the newest hold is known.
    presses: u64,
}

#[derive(Debug)]
struct ValueHold {
    vjoy_id: u32,
    hold: VJoyHold,
    source: u64,
    order: u64,
    overruled: bool,
}

impl ValueHolds {
    fn remove(&mut self, vjoy_id: u32, hold: VJoyHold, source: u64) -> Option<ValueHold> {
        let at = self.holds.iter().position(|h| {
            h.vjoy_id == vjoy_id && h.source == source && h.hold.same_control(hold)
        })?;
        Some(self.holds.remove(at))
    }

    /// The holds of the control not overruled, newest first.
    fn live(&self, vjoy_id: u32, hold: VJoyHold) -> Vec<&ValueHold> {
        let mut live: Vec<&ValueHold> = self
            .holds
            .iter()
            .filter(|h| h.vjoy_id == vjoy_id && h.hold.same_control(hold) && !h.overruled)
            .collect();
        live.sort_by_key(|h| std::cmp::Reverse(h.order));
        live
    }

    /// What the live holds of the control write together; the rest when none.
    fn combined(&self, vjoy_id: u32, hold: VJoyHold) -> VJoyWrite {
        let live = self.live(vjoy_id, hold);
        let Some(newest) = live.first() else {
            return hold.rest();
        };
        if let VJoyHold::Hat(hat, direction) = newest.hold {
            let (x, y) = direction.xy();
            // A cardinal with a held cardinal at right angles: the diagonal between them.
            if x == 0 || y == 0 {
                for other in &live[1..] {
                    if let VJoyHold::Hat(_, d) = other.hold {
                        let (ox, oy) = d.xy();
                        let cardinal = ox == 0 || oy == 0;
                        if cardinal && x * ox + y * oy == 0 {
                            if let Some(diagonal) = HatDirection::from_xy(x + ox, y + oy) {
                                return VJoyWrite::Hat(hat, diagonal);
                            }
                        }
                    }
                }
            }
        }
        newest.hold.write()
    }

    /// `source` pressed: it holds `hold`; the write to make.
    pub fn press(&mut self, vjoy_id: u32, hold: VJoyHold, source: u64) -> VJoyWrite {
        self.remove(vjoy_id, hold, source);
        self.presses += 1;
        self.holds.push(ValueHold {
            vjoy_id,
            hold,
            source,
            order: self.presses,
            overruled: false,
        });
        self.combined(vjoy_id, hold)
    }

    /// A press whose write failed holds nothing.
    pub fn unpress(&mut self, vjoy_id: u32, hold: VJoyHold, source: u64) {
        self.remove(vjoy_id, hold, source);
    }

    /// `source` lets go; the write to make, None when its hold was overruled.
    pub fn release(&mut self, vjoy_id: u32, hold: VJoyHold, source: u64) -> Option<VJoyWrite> {
        let mine = self.remove(vjoy_id, hold, source);
        if mine.is_some_and(|h| h.overruled) {
            return None;
        }
        Some(self.combined(vjoy_id, hold))
    }

    /// A direct write to a hat or axis overrules its holds.
    pub fn overrule(&mut self, vjoy_id: u32, write: VJoyWrite) {
        self.holds
            .iter_mut()
            .filter(|h| h.vjoy_id == vjoy_id && h.hold.written_by(write))
            .for_each(|h| h.overruled = true);
    }

    pub fn clear(&mut self) {
        self.holds.clear();
    }
}

/// Who holds each vJoy button down through Map to vJoy (and each Logical Device button through
/// Map to Logical Device). A button has a handful of holders at most, so a list is searched.
#[derive(Debug, Default)]
pub struct ButtonHolds(Vec<ButtonHold>);

#[derive(Debug)]
struct ButtonHold {
    vjoy_id: u32,
    button: u32,
    source: u64,
    /// A macro or script let the button go since the press: the release changes nothing.
    overruled: bool,
}

impl ButtonHolds {
    fn of(&mut self, vjoy_id: u32, button: u32) -> impl Iterator<Item = &mut ButtonHold> {
        self.0
            .iter_mut()
            .filter(move |h| h.vjoy_id == vjoy_id && h.button == button)
    }

    fn remove(&mut self, vjoy_id: u32, button: u32, source: u64) -> Option<ButtonHold> {
        let at = self
            .0
            .iter()
            .position(|h| h.vjoy_id == vjoy_id && h.button == button && h.source == source)?;
        Some(self.0.swap_remove(at))
    }

    /// `source` pressed the button; it holds it when the press was written.
    pub fn press(&mut self, vjoy_id: u32, button: u32, source: u64, written: bool) {
        self.remove(vjoy_id, button, source);
        if written {
            self.0.push(ButtonHold {
                vjoy_id,
                button,
                source,
                overruled: false,
            });
        }
    }

    /// `source` lets go; true when the button has to be let go now. A source without a hold
    /// (a release-only action) lets go of a button nobody holds.
    pub fn release(&mut self, vjoy_id: u32, button: u32, source: u64) -> bool {
        let mine = self.remove(vjoy_id, button, source);
        mine.is_none_or(|h| !h.overruled) && self.of(vjoy_id, button).all(|h| h.overruled)
    }

    /// A macro or script let the button go.
    pub fn overrule(&mut self, vjoy_id: u32, button: u32) {
        self.of(vjoy_id, button).for_each(|h| h.overruled = true);
    }

    pub fn clear(&mut self) {
        self.0.clear();
    }
}

/// What the output module reads back from a vJoy device (`output.vjoy_value`): neutral
/// when unclaimed, missing or not held. Shared, so an action can ask at any time (for
/// `waits_for_end`, which has no context).
pub trait VJoyReader: Send + Sync {
    fn vjoy_value(&self, vjoy_id: u32, input_type: InputType, id: u32) -> InputValue;
    /// The program opened this device and no longer owns it (`output.vjoy_lost`).
    fn vjoy_lost(&self, _vjoy_id: u32) -> bool {
        false
    }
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
    /// The file a sound's path text names on this PC (03 S152): a kept sound is in its
    /// device's folder, found by the device's id; any other path is the file itself. None:
    /// no folder of that device here. The default knows no device folders.
    fn resolve(&self, path: &str) -> Option<std::path::PathBuf> {
        crate::device_sounds::sound_file(path, &|_| None)
    }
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
    /// Voice Settings changed (engine, voice, Speed or Volume; 09 S58, S187): used from the
    /// next phrase, also while a Run is on.
    fn set_voice_settings(&mut self, _settings: VoiceSettings) {}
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

    /// Why the last `send` was refused, in the trace's words (`osc_output.refusal`); None
    /// when it went, failed on the wire, or the sender doesn't say.
    fn refusal(&self) -> Option<String> {
        None
    }
}

/// The OSC runtime's rows and macro playback, which actions reach (Python
/// `osc_persist.osc_rows()` and `OscRuntime().play`): the macro OSC step plays an input,
/// a Condition resolves its OSC input by the input's permanent id (09 S159).
pub trait OscRuntime: Send + Sync {
    /// `osc_rows().identifier_of_uid(uid)`: the input's current type and number; None when
    /// OSC's file no longer has it.
    fn identifier_of_uid(&self, uid: &str) -> Option<(InputType, u32)>;
    /// `osc_rows().by_number(type, id)`: the uid of the input with that number.
    fn uid_of_number(&self, input_type: InputType, id: u32) -> Option<String>;
    /// `OscAction.__call__` (gremlin/macro.py:1010): plays input `uid` as if it had received
    /// a message (an axis step as -1..1, a button step pressed when `value` is not 0). A
    /// missing input (or none chosen) is traced and not played. False when not played.
    fn play_step(&self, uid: Option<&str>, value: f64) -> bool;
    /// A Condition's OSC input is gone: the trace line (`trace.osc`, key `condition <uid>`).
    fn condition_missing(&self, uid: Option<&str>);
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
    /// Voice Settings handed to the speech service.
    Voice(VoiceSettings),
    Speech(SpeechRequest, SpeechQueueMode),
    Osc(OscRequest),
    Command(String, Vec<String>),
}

#[derive(Debug)]
struct HostState {
    calls: Vec<HostCall>,
    mode: PlaybackMode,
    sound_error: Option<String>,
    /// Device folders by id, for the kept sounds of a test.
    device_folders: std::collections::BTreeMap<String, std::path::PathBuf>,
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
                device_folders: std::collections::BTreeMap::new(),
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

    /// The folder a device (by id) keeps its sounds in, for [`SoundPlayer::resolve`].
    pub fn set_device_folder(&self, id: &str, folder: &std::path::Path) {
        lock(&self.state)
            .device_folders
            .insert(id.to_lowercase(), folder.to_path_buf());
    }

    /// What `send` answers.
    #[cfg(test)]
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

    fn resolve(&self, path: &str) -> Option<std::path::PathBuf> {
        let folders = lock(&self.state).device_folders.clone();
        crate::device_sounds::sound_file(path, &|id| folders.get(id).cloned())
    }

    fn play(&mut self, request: SoundRequest) -> std::result::Result<(), String> {
        let mut state = lock(&self.state);
        let mode = state.mode;
        state.calls.push(HostCall::Sound(request, mode));
        state.sound_error.clone().map_or(Ok(()), Err)
    }
}

impl SpeechService for HostRecorder {
    fn set_voice_settings(&mut self, settings: VoiceSettings) {
        self.push(HostCall::Voice(settings));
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

/// The vJoy values the recorder read back, by device, type and input.
type VJoyValues = HashMap<(u32, InputType, u32), InputValue>;

/// The fake for every output: one shared, ordered log. Clones share it.
#[derive(Clone, Debug, Default)]
pub struct Recorder {
    log: Arc<Mutex<Vec<Write>>>,
    /// The vJoy values written, as `output.vjoy_value` reads them back.
    vjoy: Arc<Mutex<VJoyValues>>,
    /// vJoy devices reported lost (tests).
    lost: Arc<Mutex<Vec<u32>>>,
    holds: Arc<Mutex<ButtonHolds>>,
    values: Arc<Mutex<ValueHolds>>,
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

    /// Marks a vJoy device as taken by another program (tests).
    pub fn set_vjoy_lost(&self, vjoy_id: u32, lost: bool) {
        let mut all = lock(&self.lost);
        all.retain(|id| *id != vjoy_id);
        if lost {
            all.push(vjoy_id);
        }
    }

    /// Sets a vJoy output without a write, as if the driver took the value back or
    /// another program set it (tests).
    pub fn set_vjoy_value(&self, vjoy_id: u32, input_type: InputType, id: u32, v: InputValue) {
        lock(&self.vjoy).insert((vjoy_id, input_type, id), v);
    }

    fn record_vjoy(&self, vjoy_id: u32, write: VJoyWrite) -> bool {
        let (input_type, id, value) = match write {
            VJoyWrite::Axis(i, v) => (InputType::JoystickAxis, i, InputValue::Axis(v)),
            VJoyWrite::Button(i, b) => (InputType::JoystickButton, i, InputValue::Button(b)),
            VJoyWrite::Hat(i, d) => (InputType::JoystickHat, i, InputValue::Hat(d)),
        };
        self.set_vjoy_value(vjoy_id, input_type, id, value);
        self.push(Write::VJoy(vjoy_id, write));
        true
    }
}

impl VJoyReader for Recorder {
    fn vjoy_lost(&self, vjoy_id: u32) -> bool {
        lock(&self.lost).contains(&vjoy_id)
    }

    fn vjoy_value(&self, vjoy_id: u32, input_type: InputType, id: u32) -> InputValue {
        lock(&self.vjoy)
            .get(&(vjoy_id, input_type, id))
            .copied()
            .unwrap_or(match input_type {
                InputType::JoystickAxis => InputValue::Axis(0.0),
                InputType::JoystickHat => InputValue::Hat(HatDirection::Center),
                _ => InputValue::Button(false),
            })
    }
}

impl VJoyWriter for Recorder {
    fn write_vjoy(&mut self, vjoy_id: u32, write: VJoyWrite) -> bool {
        if let VJoyWrite::Button(button, false) = write {
            lock(&self.holds).overrule(vjoy_id, button);
        }
        lock(&self.values).overrule(vjoy_id, write);
        self.record_vjoy(vjoy_id, write)
    }

    fn hold_vjoy_value(
        &mut self,
        vjoy_id: u32,
        hold: VJoyHold,
        source: u64,
        pressed: bool,
    ) -> bool {
        let write = {
            let mut values = lock(&self.values);
            if pressed {
                Some(values.press(vjoy_id, hold, source))
            } else {
                values.release(vjoy_id, hold, source)
            }
        };
        match write {
            Some(write) => self.record_vjoy(vjoy_id, write),
            None => true,
        }
    }

    fn hold_vjoy_button(&mut self, vjoy_id: u32, button: u32, source: u64, pressed: bool) -> bool {
        let mut holds = lock(&self.holds);
        if pressed {
            holds.press(vjoy_id, button, source, true);
        } else if !holds.release(vjoy_id, button, source) {
            return true;
        }
        self.record_vjoy(vjoy_id, VJoyWrite::Button(button, pressed))
    }

    fn forget_vjoy_holds(&mut self) {
        lock(&self.holds).clear();
        lock(&self.values).clear();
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

/// One OUTPUT line for a mouse write (Map to Mouse and a macro's mouse steps both come
/// through [`Outputs`]): "Mouse Left button = pressed · written", for a ticked current input.
///
/// `line` builds the (what, value) pair only when Tracing is on: nothing is built or formatted
/// with it off.
fn trace_mouse(line: impl FnOnce() -> (String, String)) {
    let tracer = crate::trace::global();
    if !tracer.enabled() {
        return;
    }
    let (what, value) = line();
    tracer.output_text(
        &format!("mouse {what}"),
        &format!("Mouse {what} = {value} · written"),
        || match crate::trace::current_input() {
            Some((device, kind, index)) => {
                crate::modules::global_control_label(device, kind, index)
            }
            None => String::new(),
        },
    );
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
    osc_runtime: Option<Arc<dyn OscRuntime>>,
    launcher: Box<dyn CommandLauncher>,
    /// Pressed during the Run and not up again, in press order (`run_scope._held`).
    held: Vec<(Held, Option<u64>)>,
    /// Who holds what the current step presses (`run_scope.owning`); None: no one in
    /// particular.
    owner: Option<u64>,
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
            osc_runtime: None,
            launcher: Box::new(NoOutput),
            held: Vec::new(),
            owner: None,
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

    /// The OSC runtime the macro OSC step plays through (none: the step is not played).
    pub fn set_osc_runtime(&mut self, runtime: Arc<dyn OscRuntime>) {
        self.osc_runtime = Some(runtime);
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

    pub fn osc_runtime(&self) -> Option<Arc<dyn OscRuntime>> {
        self.osc_runtime.clone()
    }

    pub fn launcher(&mut self) -> &mut dyn CommandLauncher {
        &mut *self.launcher
    }

    pub fn write_vjoy(&mut self, vjoy_id: u32, write: VJoyWrite) -> bool {
        self.vjoy.write_vjoy(vjoy_id, write)
    }

    /// [`VJoyWriter::hold_vjoy_button`].
    pub fn hold_vjoy_button(
        &mut self,
        vjoy_id: u32,
        button: u32,
        source: u64,
        pressed: bool,
    ) -> bool {
        self.vjoy.hold_vjoy_button(vjoy_id, button, source, pressed)
    }

    /// [`VJoyWriter::hold_vjoy_value`].
    pub fn hold_vjoy_value(
        &mut self,
        vjoy_id: u32,
        hold: VJoyHold,
        source: u64,
        pressed: bool,
    ) -> bool {
        self.vjoy.hold_vjoy_value(vjoy_id, hold, source, pressed)
    }

    /// Pause: a release while paused reaches no binding, so no hold outlives it.
    pub fn forget_vjoy_holds(&mut self) {
        self.vjoy.forget_vjoy_holds();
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
        self.mouse.button(button, true);
        trace_mouse(|| (format!("{button:?} button"), "pressed".to_owned()));
        self.hold(Held::Mouse(button));
    }

    pub fn mouse_release(&mut self, button: MouseButton) {
        self.let_go(Held::Mouse(button));
        self.mouse.button(button, false);
        trace_mouse(|| (format!("{button:?} button"), "released".to_owned()));
    }

    /// Positive is down (Python `mouse_wheel`).
    pub fn mouse_wheel(&mut self, motion: i32) {
        self.mouse.wheel(motion);
        trace_mouse(|| ("wheel".to_owned(), motion.to_string()));
    }

    pub fn mouse_motion(&mut self, dx: i32, dy: i32) {
        self.mouse.motion(dx, dy);
        trace_mouse(|| ("motion".to_owned(), format!("({dx}, {dy})")));
    }

    /// Run start (true) and Stop (false): only output pressed during a Run is held (R4),
    /// and no vJoy button hold crosses either.
    pub fn set_running(&mut self, running: bool) {
        self.running = running;
        self.vjoy.forget_vjoy_holds();
        if running {
            self.held.clear();
        }
    }

    /// The keys and mouse buttons still down, in press order.
    pub fn held_keys(&self) -> Vec<Key> {
        self.held
            .iter()
            .filter_map(|(h, _)| match h {
                Held::Key(k) => Some(*k),
                Held::Mouse(_) => None,
            })
            .collect()
    }

    pub fn held_mouse(&self) -> Vec<MouseButton> {
        self.held
            .iter()
            .filter_map(|(h, _)| match h {
                Held::Mouse(b) => Some(*b),
                Held::Key(_) => None,
            })
            .collect()
    }

    #[cfg(any(test, feature = "test-rules"))]
    /// TEST-RULES: what is still held: (keys, mouse buttons), as text.
    pub fn rules_held(&self) -> (Vec<String>, Vec<String>) {
        let mut keys = Vec::new();
        let mut buttons = Vec::new();
        for (held, _) in &self.held {
            match held {
                Held::Key(key) => keys.push(format!("{key:?}")),
                Held::Mouse(button) => buttons.push(format!("{button:?}")),
            }
        }
        (keys, buttons)
    }

    /// Releases what is still down, last pressed first (`run_scope.release_held`).
    pub fn release_held(&mut self) {
        for (held, _) in std::mem::take(&mut self.held).into_iter().rev() {
            self.send_release(held);
        }
    }

    /// Output the current step presses belongs to `owner` meanwhile (`run_scope.owning`);
    /// None ends it. Set around a macro's step; returns the one before, to put back
    /// (`owning` nests).
    pub fn set_owner(&mut self, owner: Option<u64>) -> Option<u64> {
        std::mem::replace(&mut self.owner, owner)
    }

    /// Lets go of what `owner` still holds, last pressed first (`run_scope.release_owner`:
    /// a macro that ended early while its Run goes on).
    pub fn release_owner(&mut self, owner: u64) {
        let mine: Vec<Held> = self
            .held
            .iter()
            .filter(|(_, o)| *o == Some(owner))
            .map(|(h, _)| *h)
            .collect();
        self.held.retain(|(_, o)| *o != Some(owner));
        for held in mine.into_iter().rev() {
            self.send_release(held);
        }
    }

    fn send_release(&mut self, held: Held) {
        match held {
            Held::Key(key) => self.keys.send_key(key, false),
            Held::Mouse(button) => self.mouse.button(button, false),
        }
    }

    fn hold(&mut self, held: Held) {
        if !self.running {
            // An owner's press after the Run stopped (a step stuck through Stop) is let go
            // of at once instead of staying down (`run_scope.hold`).
            if self.owner.is_some() {
                self.send_release(held);
            }
            return;
        }
        // Pressed again: moved to the end, so it is released first.
        self.held.retain(|(h, _)| !h.same(held));
        self.held.push((held, self.owner));
    }

    fn let_go(&mut self, held: Held) {
        self.held.retain(|(h, _)| !h.same(held));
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

    /// `test_audit3_run_stop.py::test_a_macro_ending_early_lets_go_of_its_own_keys`: what
    /// one owner holds goes up, last pressed first; the rest stays down.
    #[test]
    fn release_owner_lets_go_of_what_that_owner_holds() {
        let (mut o, r) = Outputs::recording();
        o.set_running(true);
        o.set_owner(Some(1));
        o.key_down(key(30));
        o.set_owner(Some(2));
        o.key_down(key(31));
        o.set_owner(Some(1));
        o.mouse_press(MouseButton::Left);
        o.set_owner(None);
        r.take();
        o.release_owner(1);
        assert_eq!(
            r.take(),
            [
                Write::MouseButton(MouseButton::Left, false),
                Write::Key(key(30), false)
            ]
        );
        assert_eq!(o.held_keys(), [key(31)]);
        assert!(o.held_mouse().is_empty());
    }

    /// `run_scope.hold`: an owner's press after the Run stopped is let go of at once.
    #[test]
    fn an_owners_press_after_stop_is_let_go_at_once() {
        let (mut o, r) = Outputs::recording();
        o.set_owner(Some(7));
        o.key_down(key(30));
        assert_eq!(
            r.take(),
            [Write::Key(key(30), true), Write::Key(key(30), false)]
        );
        o.set_owner(None);
        o.key_down(key(31));
        assert_eq!(r.take(), [Write::Key(key(31), true)]);
    }
}
