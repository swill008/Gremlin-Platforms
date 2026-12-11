// SPDX-License-Identifier: GPL-3.0-only

//! Keys and mouse through `SendInput` (Python `gremlin/sendinput.py`, the key sender of
//! `gremlin/keyboard.py`). Pure functions build the INPUT records; one `unsafe` call sends
//! them. Every record carries [`OWN_KEY_MARK`] in `dwExtraInfo` so the hooks (Screen Saver
//! Mode's idle clock, the keyboard hook) can tell the program's input from the user's.
//!
//! Keys go through [`WinKeySender`]: a queue and one sender thread, never the caller's thread
//! (`keybd_event` on the input thread stopped real keys reaching the program, gap
//! B4-KBD-INPUT-THREAD). The thread ends after [`SENDER_IDLE`] without work and the next
//! key starts it again. Mouse writes go straight out ([`WinMouse`]).

use std::collections::VecDeque;
use std::mem::size_of;
use std::sync::{Arc, Condvar, Mutex, MutexGuard};
use std::time::Duration;

use gremlin_core::keys::{KeyLayout, KeyTables};
use gremlin_core::output::{Key, KeySender, MouseButton, MouseSender};
use gremlin_core::threads;

use crate::key_layout::WinKeyLayout;

/// `dwExtraInfo` on every record the program sends (Python `OWN_KEY_MARK`).
pub const OWN_KEY_MARK: usize = 0x4752_4D4C;

const INPUT_MOUSE: u32 = 0;
const INPUT_KEYBOARD: u32 = 1;

const KEYEVENTF_EXTENDEDKEY: u32 = 0x0001;
const KEYEVENTF_KEYUP: u32 = 0x0002;

const MOUSEEVENTF_MOVE: u32 = 0x0001;
const MOUSEEVENTF_LEFTDOWN: u32 = 0x0002;
const MOUSEEVENTF_LEFTUP: u32 = 0x0004;
const MOUSEEVENTF_RIGHTDOWN: u32 = 0x0008;
const MOUSEEVENTF_RIGHTUP: u32 = 0x0010;
const MOUSEEVENTF_MIDDLEDOWN: u32 = 0x0020;
const MOUSEEVENTF_MIDDLEUP: u32 = 0x0040;
const MOUSEEVENTF_XDOWN: u32 = 0x0080;
const MOUSEEVENTF_XUP: u32 = 0x0100;
const MOUSEEVENTF_WHEEL: u32 = 0x0800;

const WHEEL_DELTA: i32 = 120;
const XBUTTON1: u32 = 1;
const XBUTTON2: u32 = 2;

/// Keys waiting for the sender thread; a key past this is dropped and logged.
pub const QUEUE_CAP: usize = 1024;
/// How long the idle sender thread waits for a key before it ends.
pub const SENDER_IDLE: Duration = Duration::from_millis(500);
/// How long [`WinKeySender::wait_sent`] waits unless told otherwise (Stop's flush).
pub const SENDER_FLUSH: Duration = Duration::from_secs(1);
const SENDER_NAME: &str = "key sender";

/// MOUSEINPUT (64-bit Windows layout, checked against `driver_abi.json`).
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MouseInput {
    pub dx: i32,
    pub dy: i32,
    pub mouse_data: u32,
    pub flags: u32,
    pub time: u32,
    pub extra_info: usize,
}

/// KEYBDINPUT.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct KeybdInput {
    pub vk: u16,
    pub scan: u16,
    pub flags: u32,
    pub time: u32,
    pub extra_info: usize,
}

#[repr(C)]
#[derive(Clone, Copy)]
union InputUnion {
    mi: MouseInput,
    ki: KeybdInput,
}

/// INPUT: a type and a mouse or keyboard record.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct Input {
    kind: u32,
    union: InputUnion,
}

impl Input {
    fn mouse(record: MouseInput) -> Self {
        // Zero first so every byte of the union is initialised (the keyboard record is shorter).
        let mut input = Self::zeroed();
        input.kind = INPUT_MOUSE;
        input.union.mi = record;
        input
    }

    fn keyboard(record: KeybdInput) -> Self {
        let mut input = Self::zeroed();
        input.kind = INPUT_KEYBOARD;
        input.union.ki = record;
        input
    }

    fn zeroed() -> Self {
        Self {
            kind: 0,
            union: InputUnion {
                mi: MouseInput {
                    dx: 0,
                    dy: 0,
                    mouse_data: 0,
                    flags: 0,
                    time: 0,
                    extra_info: 0,
                },
            },
        }
    }

    /// The mouse record, if this is one.
    pub fn as_mouse(&self) -> Option<MouseInput> {
        // SAFETY: every byte of the union was initialised in `zeroed`, both records are plain
        // integers (any bit pattern is valid), and `kind` says which one was written.
        if self.kind == INPUT_MOUSE {
            Some(unsafe { self.union.mi })
        } else {
            None
        }
    }

    /// The keyboard record, if this is one.
    pub fn as_keyboard(&self) -> Option<KeybdInput> {
        // SAFETY: as in `as_mouse`.
        if self.kind == INPUT_KEYBOARD {
            Some(unsafe { self.union.ki })
        } else {
            None
        }
    }
}

impl PartialEq for Input {
    fn eq(&self, other: &Self) -> bool {
        self.as_mouse() == other.as_mouse() && self.as_keyboard() == other.as_keyboard()
    }
}

impl std::fmt::Debug for Input {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match (self.as_mouse(), self.as_keyboard()) {
            (Some(mouse), _) => write!(f, "Input::Mouse({mouse:?})"),
            (_, Some(key)) => write!(f, "Input::Keyboard({key:?})"),
            _ => write!(f, "Input(type {})", self.kind),
        }
    }
}

#[link(name = "user32")]
extern "system" {
    fn SendInput(c_inputs: u32, p_inputs: *const Input, cb_size: i32) -> u32;
}

/// Sends the records; returns how many Windows took. The one place `SendInput` is called.
pub fn send_input(inputs: &[Input]) -> u32 {
    if inputs.is_empty() {
        return 0;
    }
    let count = u32::try_from(inputs.len()).unwrap_or(u32::MAX);
    // SAFETY: `inputs` is a live slice of `count` `#[repr(C)]` INPUT records laid out as
    // Windows declares them (the layout test pins sizes and offsets), and `size_of::<Input>()`
    // is the cbSize Windows checks.
    unsafe { SendInput(count, inputs.as_ptr(), size_of::<Input>() as i32) }
}

/// What sends records: [`send_input`] in the program, a recorder in tests.
pub type SendFn = Arc<dyn Fn(&[Input]) -> u32 + Send + Sync>;

/// The real send function.
pub fn real_send() -> SendFn {
    Arc::new(send_input)
}

/// The virtual-key code of a scan code on this PC's keyboard layout (Python
/// `keyboard._scan_code_to_virtual_code`: `MapVirtualKeyExW(.., MAPVK_VSC_TO_VK_EX = 3)`,
/// with `0xE0 << 8 | scan_code` for an extended key). The layout call lives in
/// [`WinKeyLayout`]; the key tables in `gremlin_core::keys`.
pub fn virtual_code_for(scan_code: u32, extended: bool) -> u32 {
    let value = if extended {
        0xE0 << 8 | scan_code
    } else {
        scan_code
    };
    WinKeyLayout.scan_to_virtual(value)
}

// ---- Pure record builders ------------------------------------------------------------------

/// The record for a key going down or up (Python `keyboard.send_key_down` / `send_key_up`).
pub fn key_input(key: Key, down: bool) -> Input {
    let mut flags = if key.extended {
        KEYEVENTF_EXTENDEDKEY
    } else {
        0
    };
    if !down {
        flags |= KEYEVENTF_KEYUP;
    }
    Input::keyboard(KeybdInput {
        vk: key.virtual_code as u16,
        scan: key.scan_code as u16,
        flags,
        time: 0,
        extra_info: OWN_KEY_MARK,
    })
}

fn mouse_input(flags: u32, dx: i32, dy: i32, data: u32) -> Input {
    Input::mouse(MouseInput {
        dx,
        dy,
        mouse_data: data,
        flags,
        time: 0,
        extra_info: OWN_KEY_MARK,
    })
}

/// The record for a button press or release; none for the wheel pseudo-buttons (Python
/// `mouse_press` / `mouse_release` do nothing for them).
pub fn button_input(button: MouseButton, pressed: bool) -> Option<Input> {
    let (down, up, data) = match button {
        MouseButton::Left => (MOUSEEVENTF_LEFTDOWN, MOUSEEVENTF_LEFTUP, 0),
        MouseButton::Right => (MOUSEEVENTF_RIGHTDOWN, MOUSEEVENTF_RIGHTUP, 0),
        MouseButton::Middle => (MOUSEEVENTF_MIDDLEDOWN, MOUSEEVENTF_MIDDLEUP, 0),
        MouseButton::Back => (MOUSEEVENTF_XDOWN, MOUSEEVENTF_XUP, XBUTTON1),
        MouseButton::Forward => (MOUSEEVENTF_XDOWN, MOUSEEVENTF_XUP, XBUTTON2),
        MouseButton::WheelUp | MouseButton::WheelDown => return None,
    };
    Some(mouse_input(if pressed { down } else { up }, 0, 0, data))
}

/// The record for a wheel step; positive `motion` is down (Python `mouse_wheel`).
pub fn wheel_input(motion: i32) -> Input {
    let data = motion.wrapping_neg().wrapping_mul(WHEEL_DELTA);
    mouse_input(MOUSEEVENTF_WHEEL, 0, 0, data as u32)
}

/// The record for relative cursor motion.
pub fn motion_input(dx: i32, dy: i32) -> Input {
    mouse_input(MOUSEEVENTF_MOVE, dx, dy, 0)
}

// ---- Mouse ---------------------------------------------------------------------------------

/// The mouse through `SendInput`, called on the caller's thread.
pub struct WinMouse {
    send: SendFn,
}

impl WinMouse {
    pub fn new(send: SendFn) -> Self {
        Self { send }
    }

    /// The real mouse.
    pub fn real() -> Self {
        Self::new(real_send())
    }
}

impl MouseSender for WinMouse {
    fn button(&mut self, button: MouseButton, pressed: bool) {
        if let Some(input) = button_input(button, pressed) {
            (self.send)(&[input]);
        }
    }

    fn wheel(&mut self, motion: i32) {
        (self.send)(&[wheel_input(motion)]);
    }

    fn motion(&mut self, dx: i32, dy: i32) {
        (self.send)(&[motion_input(dx, dy)]);
    }
}

// ---- Key sender ----------------------------------------------------------------------------

#[derive(Default)]
struct State {
    queue: VecDeque<Input>,
    /// A key taken off the queue and not sent yet.
    busy: bool,
    /// The sender thread is running (set before it starts, cleared under the lock as it ends).
    running: bool,
    quit: bool,
}

struct Shared {
    state: Mutex<State>,
    changed: Condvar,
    send: SendFn,
}

impl Shared {
    fn lock(&self) -> MutexGuard<'_, State> {
        // A panic in the send function must not wedge the queue.
        self.state
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }
}

/// Sends keys in order on its own thread. `send_key` queues and returns at once.
pub struct WinKeySender {
    shared: Arc<Shared>,
    /// Gives a key that has no virtual code yet (Map to Keyboard and Macro build keys from
    /// the scan code only) the one Python's `key_from_code` gives it at load.
    resolver: Mutex<Resolver>,
}

struct Resolver {
    tables: KeyTables,
    layout: Arc<dyn KeyLayout + Send + Sync>,
}

/// A layout with no keys: what `WinKeySender::new` uses so tests never read this PC's layout.
struct NoLayout;

impl KeyLayout for NoLayout {
    fn scan_to_virtual(&self, _: u32) -> u32 {
        0xFF
    }
    fn virtual_to_scan(&self, _: u32) -> u32 {
        0
    }
    fn vk_key_scan(&self, _: char) -> i16 {
        -1
    }
    fn to_unicode(&self, _: u32) -> Option<String> {
        None
    }
}

impl WinKeySender {
    /// A sender that leaves keys as they are (tests, with a fake `send`).
    pub fn new(send: SendFn) -> Self {
        Self::with_layout(send, Arc::new(NoLayout))
    }

    /// A sender that fills in a missing virtual code through `layout`.
    pub fn with_layout(send: SendFn, layout: Arc<dyn KeyLayout + Send + Sync>) -> Self {
        Self {
            resolver: Mutex::new(Resolver {
                tables: KeyTables::new(),
                layout,
            }),
            shared: Arc::new(Shared {
                state: Mutex::new(State::default()),
                changed: Condvar::new(),
                send,
            }),
        }
    }

    /// The real key sender.
    pub fn real() -> Self {
        Self::with_layout(real_send(), Arc::new(WinKeyLayout))
    }

    /// `key` with its virtual code filled in when it has none: `key_from_code` on the
    /// layout (the built-in table first, as Python). A scan code Windows has no key for
    /// stays 0 (Python refuses such a key when it loads the profile; core logged it).
    fn resolved(&self, mut key: Key) -> Key {
        if key.virtual_code == 0 {
            let mut resolver = self
                .resolver
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            let Resolver { tables, layout } = &mut *resolver;
            if let Ok(found) = tables.key_from_code(layout.as_ref(), key.scan_code, key.extended) {
                key.virtual_code = found.virtual_code();
            }
        }
        key
    }

    /// Waits up to `timeout` until every queued key was sent; false (and logged) if some
    /// were still waiting.
    pub fn wait_sent(&self, timeout: Duration) -> bool {
        let guard = self.shared.lock();
        let (guard, result) = self
            .shared
            .changed
            .wait_timeout_while(guard, timeout, |s| !s.queue.is_empty() || s.busy)
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        drop(guard);
        if result.timed_out() {
            log::warn!(
                target: "system",
                "Keys still waiting to be sent after {:.1} s",
                timeout.as_secs_f64()
            );
            return false;
        }
        true
    }

    /// Asks the thread to end once the queue is empty; returns at once.
    pub fn stop(&self) {
        self.shared.lock().quit = true;
        self.shared.changed.notify_all();
    }

    /// Keys queued or being sent.
    pub fn pending(&self) -> usize {
        let state = self.shared.lock();
        state.queue.len() + usize::from(state.busy)
    }

    fn queue(&self, input: Input) {
        let start = {
            let mut state = self.shared.lock();
            if state.queue.len() >= QUEUE_CAP {
                log::warn!(target: "system", "Key queue full, a key was dropped");
                return;
            }
            state.queue.push_back(input);
            state.quit = false;
            !std::mem::replace(&mut state.running, true)
        };
        if start && self.start_thread().is_err() {
            let mut state = self.shared.lock();
            state.running = false;
            state.queue.clear();
        }
        self.shared.changed.notify_all();
    }

    fn start_thread(&self) -> gremlin_core::error::Result<()> {
        let shared = Arc::clone(&self.shared);
        let stopper = Arc::clone(&self.shared);
        threads::start(
            SENDER_NAME,
            move || sender_loop(&shared),
            Some(Box::new(move || {
                stopper.lock().quit = true;
                stopper.changed.notify_all();
            })),
        )
        .map(|_| ())
    }
}

impl KeySender for WinKeySender {
    fn send_key(&mut self, key: Key, down: bool) {
        let key = self.resolved(key);
        self.queue(key_input(key, down));
    }
}

fn sender_loop(shared: &Shared) {
    loop {
        let input = {
            let mut state = shared.lock();
            if state.queue.is_empty() && !state.quit {
                state = shared
                    .changed
                    .wait_timeout(state, SENDER_IDLE)
                    .unwrap_or_else(std::sync::PoisonError::into_inner)
                    .0;
            }
            match state.queue.pop_front() {
                Some(input) => {
                    state.busy = true;
                    input
                }
                None if state.quit || state.queue.is_empty() => {
                    // Idle or asked to end: the next key starts the thread again.
                    state.running = false;
                    state.quit = false;
                    drop(state);
                    shared.changed.notify_all();
                    return;
                }
                None => continue,
            }
        };
        (shared.send)(&[input]);
        shared.lock().busy = false;
        shared.changed.notify_all();
    }
}

#[cfg(test)]
mod tests {
    use std::mem::offset_of;
    use std::path::Path;

    use super::*;

    fn abi() -> serde_json::Value {
        let path = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../../test/golden_files/driver_abi.json");
        let text = std::fs::read_to_string(path).unwrap();
        serde_json::from_str(&text).unwrap()
    }

    fn field(structure: &serde_json::Value, name: &str) -> (usize, usize) {
        let f = structure["fields"]
            .as_array()
            .unwrap()
            .iter()
            .find(|f| f["name"] == name)
            .unwrap();
        (
            f["offset"].as_u64().unwrap() as usize,
            f["size"].as_u64().unwrap() as usize,
        )
    }

    #[test]
    fn layout_matches_driver_abi() {
        let abi = abi();
        let s = &abi["windows"]["structures"];
        if abi["pointer_size"].as_u64() != Some(8) || size_of::<usize>() != 8 {
            return;
        }
        let size = |name: &str| s[name]["size"].as_u64().unwrap() as usize;
        assert_eq!(size_of::<MouseInput>(), size("_MOUSEINPUT"));
        assert_eq!(size_of::<KeybdInput>(), size("_KEYBDINPUT"));
        assert_eq!(size_of::<InputUnion>(), size("_INPUTunion"));
        assert_eq!(size_of::<Input>(), size("_INPUT"));
        assert_eq!(std::mem::align_of::<Input>(), 8);

        let m = &s["_MOUSEINPUT"];
        assert_eq!(field(m, "dx").0, offset_of!(MouseInput, dx));
        assert_eq!(field(m, "dy").0, offset_of!(MouseInput, dy));
        assert_eq!(field(m, "mouseData").0, offset_of!(MouseInput, mouse_data));
        assert_eq!(field(m, "dwFlags").0, offset_of!(MouseInput, flags));
        assert_eq!(field(m, "time").0, offset_of!(MouseInput, time));
        assert_eq!(
            field(m, "dwExtraInfo").0,
            offset_of!(MouseInput, extra_info)
        );
        assert_eq!(field(m, "dwExtraInfo").1, size_of::<usize>());

        let k = &s["_KEYBDINPUT"];
        assert_eq!(field(k, "wVk").0, offset_of!(KeybdInput, vk));
        assert_eq!(field(k, "wScan").0, offset_of!(KeybdInput, scan));
        assert_eq!(field(k, "dwFlags").0, offset_of!(KeybdInput, flags));
        assert_eq!(field(k, "time").0, offset_of!(KeybdInput, time));
        assert_eq!(field(k, "wExtraInfo").0, offset_of!(KeybdInput, extra_info));

        let i = &s["_INPUT"];
        assert_eq!(field(i, "type").0, offset_of!(Input, kind));
        assert_eq!(field(i, "union").0, offset_of!(Input, union));
        let u = &s["_INPUTunion"];
        assert_eq!(field(u, "mi").0, 0);
        assert_eq!(field(u, "ki").0, 0);
    }

    fn key(scan: u32, extended: bool, vk: u32) -> Key {
        Key {
            scan_code: scan,
            extended,
            virtual_code: vk,
        }
    }

    #[test]
    fn key_records() {
        let down = key_input(key(0x1E, false, 0x41), true)
            .as_keyboard()
            .unwrap();
        assert_eq!(
            down,
            KeybdInput {
                vk: 0x41,
                scan: 0x1E,
                flags: 0,
                time: 0,
                extra_info: OWN_KEY_MARK
            }
        );
        let up = key_input(key(0x4B, true, 0x25), false)
            .as_keyboard()
            .unwrap();
        assert_eq!(up.flags, KEYEVENTF_EXTENDEDKEY | KEYEVENTF_KEYUP);
        let ext_down = key_input(key(0x4B, true, 0x25), true)
            .as_keyboard()
            .unwrap();
        assert_eq!(ext_down.flags, KEYEVENTF_EXTENDEDKEY);
        let plain_up = key_input(key(0x1E, false, 0x41), false)
            .as_keyboard()
            .unwrap();
        assert_eq!(plain_up.flags, KEYEVENTF_KEYUP);
        assert!(key_input(key(1, false, 1), true).as_mouse().is_none());
    }

    #[test]
    fn mouse_button_records() {
        let flags = |b, p| button_input(b, p).unwrap().as_mouse().unwrap();
        assert_eq!(flags(MouseButton::Left, true).flags, MOUSEEVENTF_LEFTDOWN);
        assert_eq!(flags(MouseButton::Left, false).flags, MOUSEEVENTF_LEFTUP);
        assert_eq!(flags(MouseButton::Right, true).flags, MOUSEEVENTF_RIGHTDOWN);
        assert_eq!(flags(MouseButton::Right, false).flags, MOUSEEVENTF_RIGHTUP);
        assert_eq!(
            flags(MouseButton::Middle, true).flags,
            MOUSEEVENTF_MIDDLEDOWN
        );
        assert_eq!(
            flags(MouseButton::Middle, false).flags,
            MOUSEEVENTF_MIDDLEUP
        );
        let back = flags(MouseButton::Back, true);
        assert_eq!((back.flags, back.mouse_data), (MOUSEEVENTF_XDOWN, XBUTTON1));
        let fwd = flags(MouseButton::Forward, false);
        assert_eq!((fwd.flags, fwd.mouse_data), (MOUSEEVENTF_XUP, XBUTTON2));
        assert_eq!(flags(MouseButton::Left, true).extra_info, OWN_KEY_MARK);
        assert!(button_input(MouseButton::WheelUp, true).is_none());
        assert!(button_input(MouseButton::WheelDown, false).is_none());
    }

    #[test]
    fn wheel_and_motion_records() {
        let down = wheel_input(1).as_mouse().unwrap();
        assert_eq!(down.flags, MOUSEEVENTF_WHEEL);
        assert_eq!(down.mouse_data as i32, -120);
        let up = wheel_input(-2).as_mouse().unwrap();
        assert_eq!(up.mouse_data as i32, 240);
        let m = motion_input(-3, 7).as_mouse().unwrap();
        assert_eq!((m.dx, m.dy, m.flags), (-3, 7, MOUSEEVENTF_MOVE));
        assert_eq!(m.extra_info, OWN_KEY_MARK);
    }

    fn recorder() -> (SendFn, Arc<Mutex<Vec<Input>>>) {
        let log = Arc::new(Mutex::new(Vec::new()));
        let sink = Arc::clone(&log);
        let send: SendFn = Arc::new(move |inputs: &[Input]| {
            sink.lock().unwrap().extend_from_slice(inputs);
            inputs.len() as u32
        });
        (send, log)
    }

    #[test]
    fn mouse_sender_sends_records() {
        let (send, log) = recorder();
        let mut mouse = WinMouse::new(send);
        mouse.button(MouseButton::Left, true);
        mouse.button(MouseButton::WheelUp, true);
        mouse.wheel(1);
        mouse.motion(2, -2);
        let log = log.lock().unwrap();
        assert_eq!(
            *log,
            vec![
                button_input(MouseButton::Left, true).unwrap(),
                wheel_input(1),
                motion_input(2, -2)
            ]
        );
    }

    /// A layout with a few keys; counts nothing, reads nothing from this PC.
    struct FakeLayout;

    impl KeyLayout for FakeLayout {
        fn scan_to_virtual(&self, value: u32) -> u32 {
            match value {
                0x1E => 0x41,
                0x10 => 0x51,
                _ => 0xFF,
            }
        }
        fn virtual_to_scan(&self, _: u32) -> u32 {
            0
        }
        fn vk_key_scan(&self, _: char) -> i16 {
            -1
        }
        fn to_unicode(&self, vk: u32) -> Option<String> {
            (vk == 0x41 || vk == 0x51).then(|| "a".to_string())
        }
    }

    #[test]
    fn key_sender_fills_in_a_missing_virtual_code() {
        let (send, log) = recorder();
        let mut sender = WinKeySender::with_layout(send, Arc::new(FakeLayout));
        // From the layout; from the built-in table (F1: 0x70 whatever the layout says); and
        // a scan code with no key, which is sent as it is.
        sender.send_key(key(0x1E, false, 0), true);
        sender.send_key(key(0x3B, false, 0), true);
        sender.send_key(key(0x7F, false, 0), true);
        // A code already there is not touched.
        sender.send_key(key(0x1E, false, 0x99), true);
        assert!(sender.wait_sent(Duration::from_secs(5)));
        assert_eq!(
            *log.lock().unwrap(),
            vec![
                key_input(key(0x1E, false, 0x41), true),
                key_input(key(0x3B, false, 0x70), true),
                key_input(key(0x7F, false, 0), true),
                key_input(key(0x1E, false, 0x99), true),
            ]
        );
    }

    #[test]
    fn key_sender_sends_in_order_on_its_own_thread() {
        let thread_names = Arc::new(Mutex::new(Vec::new()));
        let names = Arc::clone(&thread_names);
        let log = Arc::new(Mutex::new(Vec::new()));
        let sink = Arc::clone(&log);
        let send: SendFn = Arc::new(move |inputs: &[Input]| {
            names
                .lock()
                .unwrap()
                .push(std::thread::current().name().map(str::to_owned));
            sink.lock().unwrap().extend_from_slice(inputs);
            1
        });
        let mut sender = WinKeySender::new(send);
        let a = key(0x1E, false, 0x41);
        let b = key(0x4B, true, 0x25);
        sender.send_key(a, true);
        sender.send_key(b, true);
        sender.send_key(b, false);
        sender.send_key(a, false);
        assert!(sender.wait_sent(Duration::from_secs(5)));
        assert_eq!(
            *log.lock().unwrap(),
            vec![
                key_input(a, true),
                key_input(b, true),
                key_input(b, false),
                key_input(a, false)
            ]
        );
        assert_eq!(sender.pending(), 0);
        let names = thread_names.lock().unwrap();
        assert_eq!(names.len(), 4);
        for name in names.iter() {
            assert_eq!(
                name.as_deref(),
                Some("Gremlin-Platforms: key sender"),
                "keys must not be sent on the caller's thread"
            );
        }
        sender.stop();
    }

    #[test]
    fn key_sender_restarts_after_idle_and_stop() {
        let (send, log) = recorder();
        let mut sender = WinKeySender::new(send);
        let a = key(0x1E, false, 0x41);
        sender.send_key(a, true);
        assert!(sender.wait_sent(Duration::from_secs(5)));
        sender.stop();
        // Stop ends the thread once idle; the next key starts a new one.
        {
            let guard = sender.shared.lock();
            let (guard, _) = sender
                .shared
                .changed
                .wait_timeout_while(guard, Duration::from_secs(2), |s| s.running)
                .unwrap();
            drop(guard);
        }
        sender.send_key(a, false);
        assert!(sender.wait_sent(Duration::from_secs(5)));
        assert_eq!(log.lock().unwrap().len(), 2);
    }

    #[test]
    fn key_sender_wait_times_out_while_blocked() {
        let gate = Arc::new((Mutex::new(false), Condvar::new()));
        let held = Arc::clone(&gate);
        let send: SendFn = Arc::new(move |_| {
            let (open, cond) = &*held;
            let guard = open.lock().unwrap();
            let _ = cond
                .wait_timeout_while(guard, Duration::from_secs(5), |o| !*o)
                .unwrap();
            1
        });
        let mut sender = WinKeySender::new(send);
        sender.send_key(key(1, false, 1), true);
        assert!(!sender.wait_sent(Duration::from_millis(50)));
        *gate.0.lock().unwrap() = true;
        gate.1.notify_all();
        assert!(sender.wait_sent(Duration::from_secs(5)));
    }

    #[test]
    fn key_sender_drops_past_the_cap() {
        let gate = Arc::new((Mutex::new(false), Condvar::new()));
        let held = Arc::clone(&gate);
        let send: SendFn = Arc::new(move |_| {
            let (open, cond) = &*held;
            let guard = open.lock().unwrap();
            let _ = cond
                .wait_timeout_while(guard, Duration::from_secs(5), |o| !*o)
                .unwrap();
            1
        });
        let mut sender = WinKeySender::new(send);
        for _ in 0..(QUEUE_CAP + 50) {
            sender.send_key(key(1, false, 1), true);
        }
        assert!(sender.pending() <= QUEUE_CAP + 1);
        *gate.0.lock().unwrap() = true;
        gate.1.notify_all();
        assert!(sender.wait_sent(Duration::from_secs(10)));
    }
}
