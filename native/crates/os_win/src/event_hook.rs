// SPDX-License-Identifier: GPL-3.0-only

//! Low-level keyboard and mouse hooks (Python `gremlin/windows_event_hook.py`).
//!
//! Each hook runs on its own thread with a message loop (WM_QUIT ends it). The hook
//! callbacks only convert the event and `try_send` it into a bounded queue: a full queue
//! drops the event and counts it, nothing blocks, and every event goes on to the next
//! hook. The hook is put back every [`REHOOK_EVERY_MS`] and after a late key, because
//! Windows removes a slow low-level hook without a word.
//!
//! The conversion functions are pure. Tests never install a hook.

use std::panic::{catch_unwind, AssertUnwindSafe};
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};
use std::sync::mpsc::{self, Receiver, SyncSender, TrySendError};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use gremlin_core::error::Result;
use gremlin_core::output::MouseButton;
use gremlin_core::sync::lock;
use gremlin_core::threads::{self, StopFn, ThreadHandle};
use windows::Win32::Foundation::{HINSTANCE, LPARAM, LRESULT, WPARAM};
use windows::Win32::System::SystemInformation::GetTickCount;
use windows::Win32::System::Threading::GetCurrentThreadId;
use windows::Win32::UI::WindowsAndMessaging::{
    CallNextHookEx, DispatchMessageW, GetMessageW, KillTimer, PeekMessageW, PostThreadMessageW,
    SetTimer, SetWindowsHookExW, TranslateMessage, UnhookWindowsHookEx, HHOOK, HOOKPROC,
    KBDLLHOOKSTRUCT, MSG, MSLLHOOKSTRUCT, PM_NOREMOVE, WH_KEYBOARD_LL, WH_MOUSE_LL,
    WINDOWS_HOOK_ID,
};

/// `dwExtraInfo` on every key the program sends itself (Python `OWN_KEY_MARK`); one
/// owner, [`crate::sendinput`].
pub use crate::sendinput::OWN_KEY_MARK;
/// A key that reaches the hook this late (ms) may have cost us the hook.
pub const SLOW_KEY_MS: u32 = 200;
/// The hooks are put back this often (ms) in any case.
pub const REHOOK_EVERY_MS: u32 = 10_000;
/// How long `stop` waits for the hook thread (Python `_STOP_WAIT_S`).
pub const STOP_WAIT: Duration = Duration::from_secs(2);
/// Default queue length for each hook.
pub const QUEUE_CAPACITY: usize = 1024;

const HC_ACTION: i32 = 0;
const WM_QUIT: u32 = 0x0012;
const WM_TIMER: u32 = 0x0113;
/// Asks a hook's thread to put its hook back (WM_APP + 1, Python `WM_REHOOK`).
const WM_REHOOK: u32 = 0x8000 + 1;
const WM_KEYDOWN: u32 = 0x0100;
const WM_SYSKEYDOWN: u32 = 0x0104;
const WM_MOUSEMOVE: u32 = 0x0200;
const WM_LBUTTONDOWN: u32 = 0x0201;
const WM_LBUTTONUP: u32 = 0x0202;
const WM_RBUTTONDOWN: u32 = 0x0204;
const WM_RBUTTONUP: u32 = 0x0205;
const WM_MBUTTONDOWN: u32 = 0x0207;
const WM_MBUTTONUP: u32 = 0x0208;
const WM_MOUSEWHEEL: u32 = 0x020A;
const WM_XBUTTONDOWN: u32 = 0x020B;
const WM_XBUTTONUP: u32 = 0x020C;
const LLKHF_EXTENDED: u32 = 0x01;
const LLKHF_INJECTED: u32 = 0x10;
/// AltGr arrives as RAlt plus a RCtrl with this scan code; the RCtrl is ignored.
const SCAN_ALTGR_CTRL: u32 = 541;

/// One key event (Python `KeyEvent`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct KeyEvent {
    pub scan_code: u32,
    pub is_extended: bool,
    pub is_pressed: bool,
    pub is_injected: bool,
    /// Injected by this program (`OWN_KEY_MARK`); the consumer skips these.
    pub is_own: bool,
}

/// One mouse button or wheel event (Python `MouseEvent`); `button` is `None` for an
/// extra button or wheel step Python does not name.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MouseEvent {
    pub button: Option<MouseButton>,
    pub is_pressed: bool,
}

/// `_keyboard_event`: the key event for a hook call, or `None` when it is not one to
/// handle (`n_code < 0`, scan code 0, or the AltGr control key).
pub fn key_event(n_code: i32, w_param: u32, msg: &KBDLLHOOKSTRUCT) -> Option<KeyEvent> {
    if n_code < 0 || msg.scanCode == 0 || msg.scanCode == SCAN_ALTGR_CTRL {
        return None;
    }
    let flags = msg.flags.0;
    let is_injected = flags & LLKHF_INJECTED != 0;
    Some(KeyEvent {
        scan_code: msg.scanCode & 0xFF,
        is_extended: flags & LLKHF_EXTENDED != 0,
        is_pressed: w_param == WM_KEYDOWN || w_param == WM_SYSKEYDOWN,
        is_injected,
        is_own: is_injected && msg.dwExtraInfo == OWN_KEY_MARK,
    })
}

/// The input side of the keyboard hook's queue (Python `EventHandler._keyboard_handler`):
/// hands every queued key event to `handle`, oldest first, and returns how many it handed
/// on. A key the program sent itself is skipped while `run_on` says a Run is on (one
/// binding's key must not fire another, D-02-Q4); with no Run on it is handed on (the
/// consumer marks it synthetic from `is_own`). Never waits.
pub fn drain_key_events(
    queue: &Receiver<KeyEvent>,
    run_on: impl Fn() -> bool,
    mut handle: impl FnMut(KeyEvent),
) -> usize {
    let mut handed = 0;
    while let Ok(event) = queue.try_recv() {
        if event.is_own && run_on() {
            continue;
        }
        handle(event);
        handed += 1;
    }
    handed
}

/// `_mouse_event`: the mouse event for a hook call, or `None` for a move or a call that
/// is not `HC_ACTION`.
pub fn mouse_event(n_code: i32, w_param: u32, msg: &MSLLHOOKSTRUCT) -> Option<MouseEvent> {
    if n_code != HC_ACTION || w_param == WM_MOUSEMOVE {
        return None;
    }
    let mut button = None;
    let mut is_pressed = true;
    match w_param {
        WM_LBUTTONDOWN | WM_LBUTTONUP => {
            button = Some(MouseButton::Left);
            is_pressed = w_param == WM_LBUTTONDOWN;
        }
        WM_RBUTTONDOWN | WM_RBUTTONUP => {
            button = Some(MouseButton::Right);
            is_pressed = w_param == WM_RBUTTONDOWN;
        }
        WM_MBUTTONDOWN | WM_MBUTTONUP => {
            button = Some(MouseButton::Middle);
            is_pressed = w_param == WM_MBUTTONDOWN;
        }
        WM_XBUTTONDOWN | WM_XBUTTONUP => {
            if msg.mouseData & (0x0001 << 16) != 0 {
                button = Some(MouseButton::Back);
            } else if msg.mouseData & (0x0002 << 16) != 0 {
                button = Some(MouseButton::Forward);
            }
            is_pressed = w_param == WM_XBUTTONDOWN;
        }
        WM_MOUSEWHEEL => match msg.mouseData >> 16 {
            120 => button = Some(MouseButton::WheelUp),
            65416 => button = Some(MouseButton::WheelDown),
            _ => {}
        },
        _ => {}
    }
    Some(MouseEvent { button, is_pressed })
}

/// What the hook callback calls after it queued an event, to wake the input thread
/// (D-HOOK-WAKE-DIRECT): a short non-blocking set, never a wait or a log line.
pub type Wake = Arc<dyn Fn() + Send + Sync>;

/// What a hook callback can reach: the bounded queue, drop count and hook thread id.
/// Nothing in here blocks.
pub struct Shared<T> {
    sink: Mutex<Option<SyncSender<T>>>,
    wake: Mutex<Option<Wake>>,
    dropped: AtomicU64,
    thread_id: AtomicU32,
    rehook_asked: AtomicBool,
}

impl<T> Shared<T> {
    pub const fn new() -> Self {
        Self {
            sink: Mutex::new(None),
            wake: Mutex::new(None),
            dropped: AtomicU64::new(0),
            thread_id: AtomicU32::new(0),
            rehook_asked: AtomicBool::new(false),
        }
    }

    /// Opens a new queue of `capacity` and returns its receiving end.
    pub fn open(&self, capacity: usize) -> Receiver<T> {
        let (tx, rx) = mpsc::sync_channel(capacity.max(1));
        *lock(&self.sink) = Some(tx);
        rx
    }

    /// Sets (or clears) what the callback calls after each queued event.
    pub fn set_wake(&self, wake: Option<Wake>) {
        *lock(&self.wake) = wake;
    }

    /// Closes the queue; later events are dropped and counted.
    pub fn close(&self) {
        *lock(&self.sink) = None;
    }

    /// Hook-callback side: never blocks. Returns false (and counts) when the event was dropped
    /// (queue full, closed, or the lock busy).
    pub fn push(&self, event: T) -> bool {
        let sent = match self.sink.try_lock() {
            Ok(guard) => match guard.as_ref() {
                Some(tx) => !matches!(
                    tx.try_send(event),
                    Err(TrySendError::Full(_) | TrySendError::Disconnected(_))
                ),
                None => false,
            },
            Err(_) => false,
        };
        if sent {
            // try_lock: a busy lock only skips one wake; the next event or the input
            // thread's own drain still picks the queue up. Never blocks the hook.
            if let Ok(guard) = self.wake.try_lock() {
                if let Some(wake) = guard.as_ref() {
                    wake();
                }
            }
        } else {
            self.dropped.fetch_add(1, Ordering::Relaxed);
        }
        sent
    }

    /// Events dropped since start-up.
    pub fn dropped(&self) -> u64 {
        self.dropped.load(Ordering::Relaxed)
    }
}

impl<T> Default for Shared<T> {
    fn default() -> Self {
        Self::new()
    }
}

static KEY_SHARED: Shared<KeyEvent> = Shared::new();
static MOUSE_SHARED: Shared<MouseEvent> = Shared::new();

/// Asks the hook thread to put its hook back; asked once until it has done it.
fn ask_rehook<T>(shared: &Shared<T>) {
    let id = shared.thread_id.load(Ordering::SeqCst);
    if id != 0 && !shared.rehook_asked.swap(true, Ordering::SeqCst) {
        // SAFETY: PostThreadMessageW takes plain values; a dead thread id only makes it fail.
        let _ = unsafe { PostThreadMessageW(id, WM_REHOOK, WPARAM(0), LPARAM(0)) };
    }
}

// Hook callbacks (run on the hook thread, inside Windows' input path). They only copy the
// event into the bounded queue: `try_send`, no blocking, no logging, no GIL, no Qt. A full
// queue drops the event and counts it. The input side drains the receiver.
extern "system" fn keyboard_proc(n_code: i32, w_param: WPARAM, l_param: LPARAM) -> LRESULT {
    let _ = catch_unwind(AssertUnwindSafe(|| {
        if n_code >= 0 && l_param.0 != 0 {
            // SAFETY: for WH_KEYBOARD_LL with n_code >= 0 lParam points at a KBDLLHOOKSTRUCT
            // that is valid for the duration of this call; it is only read here.
            let msg = unsafe { &*(l_param.0 as *const KBDLLHOOKSTRUCT) };
            if let Some(event) = key_event(n_code, w_param.0 as u32, msg) {
                KEY_SHARED.push(event);
            }
            // SAFETY: GetTickCount has no arguments.
            let late = unsafe { GetTickCount() }.wrapping_sub(msg.time);
            if msg.scanCode != 0 && late > SLOW_KEY_MS {
                ask_rehook(&KEY_SHARED);
            }
        }
    }));
    next_hook(n_code, w_param, l_param)
}

extern "system" fn mouse_proc(n_code: i32, w_param: WPARAM, l_param: LPARAM) -> LRESULT {
    let _ = catch_unwind(AssertUnwindSafe(|| {
        if n_code == HC_ACTION && l_param.0 != 0 {
            // SAFETY: for WH_MOUSE_LL with n_code == HC_ACTION lParam points at an
            // MSLLHOOKSTRUCT that is valid for the duration of this call; it is only read here.
            let msg = unsafe { &*(l_param.0 as *const MSLLHOOKSTRUCT) };
            if let Some(event) = mouse_event(n_code, w_param.0 as u32, msg) {
                MOUSE_SHARED.push(event);
            }
        }
    }));
    next_hook(n_code, w_param, l_param)
}

fn next_hook(n_code: i32, w_param: WPARAM, l_param: LPARAM) -> LRESULT {
    // SAFETY: passes the callback's own arguments on unchanged; no hook handle is needed.
    unsafe { CallNextHookEx(None, n_code, w_param, l_param) }
}

fn install(id: WINDOWS_HOOK_ID, proc: HOOKPROC) -> Option<HHOOK> {
    if gremlin_core::real_mode::refused() {
        return None;
    }
    // SAFETY: `proc` is an `extern "system"` function that lives for the whole program;
    // module handle none and thread id 0 make it a global low-level hook.
    unsafe { SetWindowsHookExW(id, proc, None::<HINSTANCE>, 0) }.ok()
}

fn post_quit(thread_id: u32) {
    if thread_id != 0 {
        // SAFETY: PostThreadMessageW takes plain values; a dead thread id only makes it fail.
        let _ = unsafe { PostThreadMessageW(thread_id, WM_QUIT, WPARAM(0), LPARAM(0)) };
    }
}

/// Installs the hook, then runs the message loop until WM_QUIT. Puts the hook back every
/// [`REHOOK_EVERY_MS`] and when a callback asks (Windows removes a slow hook silently).
fn listen<T>(
    shared: &'static Shared<T>,
    id: WINDOWS_HOOK_ID,
    proc: HOOKPROC,
    running: &AtomicBool,
) {
    let mut msg = MSG::default();
    // SAFETY: PeekMessageW only creates this thread's message queue so that
    // PostThreadMessageW from `stop` cannot be lost; `msg` is a valid MSG.
    let _ = unsafe { PeekMessageW(&mut msg, None, 0, 0, PM_NOREMOVE) };
    // SAFETY: no arguments.
    shared
        .thread_id
        .store(unsafe { GetCurrentThreadId() }, Ordering::SeqCst);
    shared.rehook_asked.store(false, Ordering::SeqCst);
    let mut hook = install(id, proc);
    // SAFETY: a thread timer (no window): its WM_TIMER comes to this thread's loop.
    let timer = unsafe { SetTimer(None, 0, REHOOK_EVERY_MS, None) };
    while running.load(Ordering::SeqCst) {
        // SAFETY: `msg` is a valid MSG owned by this thread.
        let got = unsafe { GetMessageW(&mut msg, None, 0, 0) };
        if got.0 <= 0 {
            break;
        }
        let timer_tick = msg.message == WM_TIMER && msg.hwnd.0.is_null() && msg.wParam.0 == timer;
        if msg.message == WM_REHOOK || timer_tick {
            // Install the new hook first, then remove the old one (it may already be gone).
            shared.rehook_asked.store(false, Ordering::SeqCst);
            if let Some(new) = install(id, proc) {
                if let Some(old) = hook.replace(new) {
                    // SAFETY: `old` was returned by SetWindowsHookExW and is unhooked once.
                    let _ = unsafe { UnhookWindowsHookEx(old) };
                }
            }
            continue;
        }
        // SAFETY: `msg` was filled by GetMessageW.
        unsafe {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
    if timer != 0 {
        // SAFETY: `timer` came from SetTimer on this thread.
        let _ = unsafe { KillTimer(None, timer) };
    }
    if let Some(hook) = hook {
        // SAFETY: `hook` was returned by SetWindowsHookExW and is unhooked once.
        let _ = unsafe { UnhookWindowsHookEx(hook) };
    }
    shared.thread_id.store(0, Ordering::SeqCst);
}

/// One running hook: its thread, stop flag and the receiving end of its queue.
struct Running<T: 'static> {
    shared: &'static Shared<T>,
    flag: Arc<AtomicBool>,
    handle: ThreadHandle,
}

impl<T: Send + 'static> Running<T> {
    fn start(
        name: &str,
        shared: &'static Shared<T>,
        id: WINDOWS_HOOK_ID,
        proc: HOOKPROC,
        capacity: usize,
    ) -> Result<(Self, Receiver<T>)> {
        let rx = shared.open(capacity);
        // The running flag is set before `start`, never inside the thread.
        let flag = Arc::new(AtomicBool::new(true));
        let thread_flag = Arc::clone(&flag);
        let stop_flag = Arc::clone(&flag);
        let stop: StopFn = Box::new(move || {
            stop_flag.store(false, Ordering::SeqCst);
            post_quit(shared.thread_id.load(Ordering::SeqCst));
        });
        let handle = threads::start(
            name,
            move || listen(shared, id, proc, &thread_flag),
            Some(stop),
        );
        match handle {
            Ok(handle) => Ok((
                Self {
                    shared,
                    flag,
                    handle,
                },
                rx,
            )),
            Err(err) => {
                shared.close();
                Err(err)
            }
        }
    }

    /// Stops the hook and waits (briefly) for its thread; false if it did not end in time.
    /// WM_QUIT is posted again until the thread ends: one posted before the thread had its
    /// message queue would be lost.
    fn stop(self) -> bool {
        self.flag.store(false, Ordering::SeqCst);
        let slice = Duration::from_millis(50);
        let mut waited = Duration::ZERO;
        while self.handle.is_alive() && waited < STOP_WAIT {
            post_quit(self.shared.thread_id.load(Ordering::SeqCst));
            if self.handle.wait(slice) {
                break;
            }
            waited += slice;
        }
        self.shared.close();
        !self.handle.is_alive()
    }
}

/// The low-level keyboard hook (Python `KeyboardHook`).
#[derive(Default)]
pub struct KeyboardHook {
    running: Option<Running<KeyEvent>>,
}

impl KeyboardHook {
    pub fn new() -> Self {
        Self::default()
    }

    /// Starts the hook if it is not running; returns the queue's receiver when it started.
    pub fn start(&mut self, capacity: usize) -> Result<Option<Receiver<KeyEvent>>> {
        if self.running.is_some() {
            return Ok(None);
        }
        let (running, rx) = Running::start(
            "keyboard hook",
            &KEY_SHARED,
            WH_KEYBOARD_LL,
            Some(keyboard_proc),
            capacity,
        )?;
        self.running = Some(running);
        Ok(Some(rx))
    }

    /// Stops the hook; false if its thread did not end within [`STOP_WAIT`].
    pub fn stop(&mut self) -> bool {
        self.running.take().is_none_or(Running::stop)
    }

    pub fn is_running(&self) -> bool {
        self.running.is_some()
    }

    /// What the hook callback calls after it queued a key (set before `start`).
    pub fn set_wake(&self, wake: Option<Wake>) {
        KEY_SHARED.set_wake(wake);
    }

    pub fn dropped(&self) -> u64 {
        KEY_SHARED.dropped()
    }
}

/// The low-level mouse hook (Python `MouseHook`). Listen and macro Record share it:
/// `acquire` and `release` count users and the last one out stops it.
#[derive(Default)]
pub struct MouseHook {
    running: Option<Running<MouseEvent>>,
    users: u32,
}

impl MouseHook {
    pub fn new() -> Self {
        Self::default()
    }

    /// One more user wants mouse events. The first one starts the hook and gets the
    /// receiver; later users get `None` and read the same queue.
    pub fn acquire(&mut self, capacity: usize) -> Result<Option<Receiver<MouseEvent>>> {
        let first = self.users == 0;
        let mut rx = None;
        if first {
            let (running, receiver) = Running::start(
                "mouse hook",
                &MOUSE_SHARED,
                WH_MOUSE_LL,
                Some(mouse_proc),
                capacity,
            )?;
            self.running = Some(running);
            rx = Some(receiver);
        }
        self.users += 1;
        Ok(rx)
    }

    /// A user no longer wants mouse events; the last one out stops the hook. A release
    /// without an acquire does nothing. False if the hook's thread did not end in time.
    pub fn release(&mut self) -> bool {
        if self.users == 0 {
            return true;
        }
        self.users -= 1;
        if self.users == 0 {
            return self.running.take().is_none_or(Running::stop);
        }
        true
    }

    pub fn users(&self) -> u32 {
        self.users
    }

    /// What the hook callback calls after it queued a mouse event (set before `acquire`).
    pub fn set_wake(&self, wake: Option<Wake>) {
        MOUSE_SHARED.set_wake(wake);
    }

    pub fn dropped(&self) -> u64 {
        MOUSE_SHARED.dropped()
    }
}

#[cfg(test)]
mod parity_tests;

#[cfg(test)]
mod tests {
    use super::*;
    use windows::Win32::UI::WindowsAndMessaging::KBDLLHOOKSTRUCT_FLAGS;

    fn kbd(scan: u32, flags: u32, extra: usize) -> KBDLLHOOKSTRUCT {
        KBDLLHOOKSTRUCT {
            vkCode: 0,
            scanCode: scan,
            flags: KBDLLHOOKSTRUCT_FLAGS(flags),
            time: 0,
            dwExtraInfo: extra,
        }
    }

    fn mouse(data: u32) -> MSLLHOOKSTRUCT {
        MSLLHOOKSTRUCT {
            mouseData: data,
            ..Default::default()
        }
    }

    #[test]
    fn key_down_up_extended_injected_own() {
        let down = key_event(0, WM_KEYDOWN, &kbd(0x1E, 0, 0)).unwrap();
        assert_eq!(
            down,
            KeyEvent {
                scan_code: 0x1E,
                is_extended: false,
                is_pressed: true,
                is_injected: false,
                is_own: false
            }
        );
        let sys = key_event(0, WM_SYSKEYDOWN, &kbd(0x38, 0x01, 0)).unwrap();
        assert!(sys.is_pressed && sys.is_extended);
        let up = key_event(0, 0x0101, &kbd(0x1E, 0, 0)).unwrap();
        assert!(!up.is_pressed);
        // Injected by someone else: injected, not own.
        let other = key_event(0, WM_KEYDOWN, &kbd(0x1E, 0x10, 5)).unwrap();
        assert!(other.is_injected && !other.is_own);
        // Own mark counts only on an injected key.
        let own = key_event(0, WM_KEYDOWN, &kbd(0x1E, 0x10, OWN_KEY_MARK)).unwrap();
        assert!(own.is_injected && own.is_own);
        let real = key_event(0, WM_KEYDOWN, &kbd(0x1E, 0, OWN_KEY_MARK)).unwrap();
        assert!(!real.is_own);
    }

    #[test]
    fn a_queued_event_calls_the_wake_and_a_dropped_one_does_not() {
        let shared = Shared::<MouseEvent>::new();
        let calls = Arc::new(AtomicU32::new(0));
        let counter = Arc::clone(&calls);
        shared.set_wake(Some(Arc::new(move || {
            counter.fetch_add(1, Ordering::SeqCst);
        })));
        let click = MouseEvent {
            button: Some(MouseButton::Left),
            is_pressed: true,
        };
        assert!(!shared.push(click), "no queue open: dropped");
        assert_eq!(calls.load(Ordering::SeqCst), 0);
        let queue = shared.open(1);
        assert!(shared.push(click));
        assert_eq!(calls.load(Ordering::SeqCst), 1);
        assert!(!shared.push(click), "queue full: dropped, no wake");
        assert_eq!(calls.load(Ordering::SeqCst), 1);
        assert_eq!(queue.try_recv().unwrap(), click);
        shared.set_wake(None);
        assert!(shared.push(click));
        assert_eq!(calls.load(Ordering::SeqCst), 1);
    }

    #[test]
    fn the_drain_skips_own_keys_while_a_run_is_on() {
        let shared = Shared::<KeyEvent>::new();
        let queue = shared.open(8);
        let key = |scan_code, is_own| KeyEvent {
            scan_code,
            is_extended: false,
            is_pressed: true,
            is_injected: is_own,
            is_own,
        };
        for event in [key(1, false), key(2, true), key(3, false)] {
            assert!(shared.push(event));
        }
        let mut seen = Vec::new();
        assert_eq!(
            drain_key_events(&queue, || true, |e| seen.push(e.scan_code)),
            2
        );
        assert_eq!(seen, [1, 3], "the program's own key is not input in a Run");
        // No Run on: the own key is handed on, in order (the consumer marks it synthetic).
        for event in [key(4, true), key(5, false)] {
            assert!(shared.push(event));
        }
        seen.clear();
        assert_eq!(
            drain_key_events(&queue, || false, |e| seen.push(e.scan_code)),
            2
        );
        assert_eq!(seen, [4, 5]);
        assert_eq!(
            drain_key_events(&queue, || false, |_| ()),
            0,
            "empty: no wait"
        );
    }

    #[test]
    fn key_skips_and_masks() {
        assert_eq!(key_event(-1, WM_KEYDOWN, &kbd(0x1E, 0, 0)), None);
        assert_eq!(key_event(0, WM_KEYDOWN, &kbd(0, 0, 0)), None);
        assert_eq!(key_event(0, WM_KEYDOWN, &kbd(541, 0, 0)), None);
        assert_eq!(
            key_event(3, WM_KEYDOWN, &kbd(0x1E, 0, 0))
                .unwrap()
                .scan_code,
            0x1E
        );
        assert_eq!(
            key_event(0, WM_KEYDOWN, &kbd(0x1E1, 0, 0))
                .unwrap()
                .scan_code,
            0xE1
        );
    }

    #[test]
    fn mouse_buttons() {
        let m = mouse(0);
        let cases = [
            (WM_LBUTTONDOWN, MouseButton::Left, true),
            (WM_LBUTTONUP, MouseButton::Left, false),
            (WM_RBUTTONDOWN, MouseButton::Right, true),
            (WM_RBUTTONUP, MouseButton::Right, false),
            (WM_MBUTTONDOWN, MouseButton::Middle, true),
            (WM_MBUTTONUP, MouseButton::Middle, false),
        ];
        for (wm, button, pressed) in cases {
            let e = mouse_event(0, wm, &m).unwrap();
            assert_eq!((e.button, e.is_pressed), (Some(button), pressed));
        }
    }

    #[test]
    fn mouse_extra_buttons_and_wheel() {
        let back = mouse_event(0, WM_XBUTTONDOWN, &mouse(1 << 16)).unwrap();
        assert_eq!(
            (back.button, back.is_pressed),
            (Some(MouseButton::Back), true)
        );
        let fwd = mouse_event(0, WM_XBUTTONUP, &mouse(2 << 16)).unwrap();
        assert_eq!(
            (fwd.button, fwd.is_pressed),
            (Some(MouseButton::Forward), false)
        );
        let unknown = mouse_event(0, WM_XBUTTONDOWN, &mouse(4 << 16)).unwrap();
        assert_eq!(unknown.button, None);
        let up = mouse_event(0, WM_MOUSEWHEEL, &mouse(120 << 16)).unwrap();
        assert_eq!(
            (up.button, up.is_pressed),
            (Some(MouseButton::WheelUp), true)
        );
        let down = mouse_event(0, WM_MOUSEWHEEL, &mouse(65416 << 16)).unwrap();
        assert_eq!(down.button, Some(MouseButton::WheelDown));
        assert_eq!(
            mouse_event(0, WM_MOUSEWHEEL, &mouse(240 << 16))
                .unwrap()
                .button,
            None
        );
    }

    #[test]
    fn mouse_skips_moves_and_other_codes() {
        assert_eq!(mouse_event(0, WM_MOUSEMOVE, &mouse(0)), None);
        assert_eq!(mouse_event(-1, WM_LBUTTONDOWN, &mouse(0)), None);
        assert_eq!(mouse_event(1, WM_LBUTTONDOWN, &mouse(0)), None);
    }

    #[test]
    fn queue_drops_and_counts_when_full_or_closed() {
        let shared: Shared<u32> = Shared::new();
        assert!(!shared.push(0), "closed queue drops");
        assert_eq!(shared.dropped(), 1);
        let rx = shared.open(2);
        assert!(shared.push(1));
        assert!(shared.push(2));
        assert!(!shared.push(3), "full queue drops, never blocks");
        assert_eq!(shared.dropped(), 2);
        assert_eq!(rx.recv_timeout(Duration::from_millis(10)).unwrap(), 1);
        assert!(shared.push(4), "room again after a read");
        assert_eq!(rx.recv_timeout(Duration::from_millis(10)).unwrap(), 2);
        assert_eq!(rx.recv_timeout(Duration::from_millis(10)).unwrap(), 4);
        shared.close();
        assert!(!shared.push(5));
        assert_eq!(shared.dropped(), 3);
    }

    #[test]
    fn queue_drops_when_receiver_gone() {
        let shared: Shared<u32> = Shared::new();
        drop(shared.open(4));
        assert!(!shared.push(1));
        assert_eq!(shared.dropped(), 1);
    }

    #[test]
    fn mouse_users_count_without_hook() {
        let mut hook = MouseHook::new();
        assert!(hook.release(), "release without acquire does nothing");
        assert_eq!(hook.users(), 0);
    }
}
