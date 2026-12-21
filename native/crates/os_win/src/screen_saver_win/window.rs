// SPDX-License-Identifier: GPL-3.0-only

//! The listener's hidden window: its message loop, the window procedure and the timers.

use super::consts::{
    CLASS_NAME, ERROR_CLASS_ALREADY_EXISTS, GUID_CONSOLE_DISPLAY_STATE, PBT_POWERSETTINGCHANGE,
    POLL_TIMER_ID, POWER_WINDOW, RETRY_TIMER_ID, USAGES_CONTROLLER, USAGE_KEYBOARD, USAGE_MOUSE,
    USAGE_PAGE_GENERIC, WM_ARM_POLL, WM_ARM_RETRY, WM_INPUT, WM_POWERBROADCAST, WM_QUIT, WM_TIMER,
    WM_WATCH_CONTROLLERS,
};
use super::raw_input::{raw_input_note, RawNote};
use super::session::power_broadcast_display;
use super::text::wide;
use gremlin_core::screen_saver::InputClock;
use gremlin_core::sync::{lock, Event};
use std::cell::RefCell;
use std::ffi::c_void;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use windows::core::PCWSTR;
use windows::Win32::Foundation::{HANDLE, HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Power::{
    RegisterPowerSettingNotification, UnregisterPowerSettingNotification, HPOWERNOTIFY,
    POWERBROADCAST_SETTING,
};
use windows::Win32::System::Threading::GetCurrentThreadId;
use windows::Win32::UI::Input::{
    GetRawInputData, RegisterRawInputDevices, HRAWINPUT, RAWINPUT, RAWINPUTDEVICE,
    RAWINPUTDEVICE_FLAGS, RAWINPUTHEADER, RIDEV_INPUTSINK, RIDEV_REMOVE, RID_HEADER, RID_INPUT,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, GetMessageW, KillTimer,
    PeekMessageW, PostThreadMessageW, RegisterClassExW, SetTimer, TranslateMessage,
    UnregisterClassW, MSG, PM_NOREMOVE, REGISTER_NOTIFICATION_FLAGS, WINDOW_EX_STYLE, WINDOW_STYLE,
    WNDCLASSEXW,
};

/// Called on the listener thread with each display state (true on).
pub type DisplayStateHandler = Arc<dyn Fn(bool) + Send + Sync>;
/// Called on the listener thread when a timer fires; seconds still to wait, None when done.
pub type TimerHandler = Arc<dyn Fn() -> Option<f64> + Send + Sync>;

#[derive(Default)]
pub(super) struct Handlers {
    pub(super) display_state: Option<DisplayStateHandler>,
    pub(super) retry: Option<TimerHandler>,
    pub(super) poll: Option<TimerHandler>,
}

pub(super) struct Shared {
    pub(super) input: Arc<InputClock>,
    pub(super) running: AtomicBool,
    pub(super) registered: AtomicBool,
    /// The window handle while it exists, 0 = none.
    pub(super) hwnd: AtomicUsize,
    pub(super) thread_id: AtomicU32,
    pub(super) controllers: AtomicBool,
    pub(super) ready: Event,
    pub(super) error: Mutex<String>,
    pub(super) notify_error: Mutex<String>,
    pub(super) handlers: Mutex<Handlers>,
}

thread_local! {
    /// The listener thread's own state, read by the window procedure (it runs on this thread).
    static CURRENT: RefCell<Option<Arc<Shared>>> = const { RefCell::new(None) };
}

impl Shared {
    pub(super) fn hwnd(&self) -> Option<HWND> {
        match self.hwnd.load(Ordering::SeqCst) {
            0 => None,
            h => Some(HWND(h as *mut c_void)),
        }
    }

    pub(super) fn on_listener_thread(&self) -> bool {
        // SAFETY: no arguments.
        self.thread_id.load(Ordering::SeqCst) == unsafe { GetCurrentThreadId() }
    }

    pub(super) fn set_error(&self, text: String) {
        *lock(&self.error) = text;
    }
}

pub(super) fn post_quit(thread_id: u32) {
    if thread_id != 0 {
        // SAFETY: PostThreadMessageW takes plain values; a dead thread id only makes it fail.
        let _ = unsafe { PostThreadMessageW(thread_id, WM_QUIT, WPARAM(0), LPARAM(0)) };
    }
}

pub(super) fn timer_ms(delay_s: f64) -> u32 {
    ((delay_s * 1000.0) as i64 + 1).clamp(10, i64::from(u32::MAX)) as u32
}

fn device(usage: u16, flags: RAWINPUTDEVICE_FLAGS, target: Option<HWND>) -> RAWINPUTDEVICE {
    RAWINPUTDEVICE {
        usUsagePage: USAGE_PAGE_GENERIC,
        usUsage: usage,
        dwFlags: flags,
        hwndTarget: target.unwrap_or_default(),
    }
}

/// Listener thread: registers or removes the game controller usages.
pub(super) fn set_controllers(shared: &Shared, on: bool) {
    if on == shared.controllers.load(Ordering::SeqCst) {
        return;
    }
    let hwnd = if on { shared.hwnd() } else { None };
    let flags = if on { RIDEV_INPUTSINK } else { RIDEV_REMOVE };
    let devices: Vec<RAWINPUTDEVICE> = USAGES_CONTROLLER
        .iter()
        .map(|u| device(*u, flags, hwnd))
        .collect();
    // SAFETY: `devices` is a valid array and the size passed is one element's.
    let done =
        unsafe { RegisterRawInputDevices(&devices, std::mem::size_of::<RAWINPUTDEVICE>() as u32) };
    match done {
        Ok(()) => {
            shared.controllers.store(on, Ordering::SeqCst);
            if !on {
                shared.input.controllers_off();
            }
        }
        Err(e) => log::warn!(
            target: "system",
            "Screen Saver Mode: game controller input not {} ({e})",
            if on { "registered" } else { "removed" }
        ),
    }
}

fn raw_input(shared: &Shared, l_param: LPARAM) {
    // SAFETY: zeroed RAWINPUT is a valid all-zero record.
    let mut raw: RAWINPUT = unsafe { std::mem::zeroed() };
    let header = std::mem::size_of::<RAWINPUTHEADER>() as u32;
    let mut size = std::mem::size_of::<RAWINPUT>() as u32;
    let handle = HRAWINPUT(l_param.0 as *mut c_void);
    // SAFETY: `raw` holds `size` bytes, which the call is told; `handle` is the message's.
    let mut got = unsafe {
        GetRawInputData(
            handle,
            RID_INPUT,
            Some((&mut raw as *mut RAWINPUT).cast::<c_void>()),
            &mut size,
            header,
        )
    };
    if got == u32::MAX && shared.controllers.load(Ordering::SeqCst) {
        // A game controller report is larger than RAWINPUT: its header is enough.
        size = header;
        // SAFETY: as above, with the header's size.
        got = unsafe {
            GetRawInputData(
                handle,
                RID_HEADER,
                Some((&mut raw.header as *mut RAWINPUTHEADER).cast::<c_void>()),
                &mut size,
                header,
            )
        };
    }
    if got == u32::MAX || got == 0 {
        return;
    }
    match raw_input_note(&raw, shared.controllers.load(Ordering::SeqCst)) {
        RawNote::Nothing => {}
        // Only remembered, never counted (no per-report trace).
        RawNote::Controller(source) => shared.input.note_controller(source),
        RawNote::Input {
            own,
            source,
            kind,
            press,
            wheel,
        } => shared.input.note_input(own, source, kind, press, wheel),
    }
}

fn run_timer(shared: &Shared, hwnd: HWND, id: usize, which: fn(&Handlers) -> Option<TimerHandler>) {
    // The timer is one-shot: killed here (this thread owns the window), armed again only
    // when the handler wants more time.
    // SAFETY: `hwnd` is this thread's window; a timer that is not there only fails.
    let _ = unsafe { KillTimer(Some(hwnd), id) };
    let handler = which(&lock(&shared.handlers));
    let again = handler.and_then(|h| h());
    if let Some(delay) = again {
        // SAFETY: as above.
        let _ = unsafe { SetTimer(Some(hwnd), id, timer_ms(delay), None) };
    }
}

fn dispatch(
    shared: &Shared,
    hwnd: HWND,
    msg: u32,
    w_param: WPARAM,
    l_param: LPARAM,
) -> Option<LRESULT> {
    match msg {
        WM_INPUT => {
            raw_input(shared, l_param);
            None
        }
        WM_TIMER if w_param.0 == RETRY_TIMER_ID => {
            run_timer(shared, hwnd, RETRY_TIMER_ID, |h| h.retry.clone());
            Some(LRESULT(0))
        }
        WM_TIMER if w_param.0 == POLL_TIMER_ID => {
            run_timer(shared, hwnd, POLL_TIMER_ID, |h| h.poll.clone());
            Some(LRESULT(0))
        }
        WM_WATCH_CONTROLLERS => {
            set_controllers(shared, w_param.0 != 0);
            Some(LRESULT(0))
        }
        WM_ARM_POLL => {
            // SAFETY: this thread's own window.
            let _ = unsafe { SetTimer(Some(hwnd), POLL_TIMER_ID, w_param.0.max(10) as u32, None) };
            Some(LRESULT(0))
        }
        WM_ARM_RETRY => {
            // SAFETY: this thread's own window.
            let _ = unsafe { SetTimer(Some(hwnd), RETRY_TIMER_ID, w_param.0.max(10) as u32, None) };
            Some(LRESULT(0))
        }
        WM_POWERBROADCAST if w_param.0 == PBT_POWERSETTINGCHANGE => {
            if l_param.0 != 0 {
                // SAFETY: for PBT_POWERSETTINGCHANGE Windows passes a POWERBROADCAST_SETTING
                // that stays valid during the message; its data is read within DataLength.
                let on = unsafe {
                    power_broadcast_display(
                        w_param.0,
                        &*(l_param.0 as *const POWERBROADCAST_SETTING),
                    )
                };
                let handler = lock(&shared.handlers).display_state.clone();
                if let (Some(on), Some(handler)) = (on, handler) {
                    handler(on);
                }
            }
            None
        }
        _ => None,
    }
}

unsafe extern "system" fn window_proc(
    hwnd: HWND,
    msg: u32,
    w_param: WPARAM,
    l_param: LPARAM,
) -> LRESULT {
    let shared = CURRENT.with(|c| c.borrow().clone());
    if let Some(shared) = shared {
        let handled = catch_unwind(AssertUnwindSafe(|| {
            dispatch(&shared, hwnd, msg, w_param, l_param)
        }));
        match handled {
            Ok(Some(result)) => return result,
            Ok(None) => {}
            Err(_) => {
                log::error!(target: "system", "Screen Saver Mode: window message {msg:#x} failed")
            }
        }
    }
    // SAFETY: the window procedure's own arguments, passed on unchanged.
    unsafe { DefWindowProcW(hwnd, msg, w_param, l_param) }
}

/// The listener thread: a hidden top-level window (RIDEV_INPUTSINK needs one, not a
/// message-only window), raw input for keyboard and mouse, the display-state notification,
/// then the message loop until WM_QUIT.
pub(super) fn listen(shared: Arc<Shared>) {
    CURRENT.with(|c| *c.borrow_mut() = Some(Arc::clone(&shared)));
    let mut msg = MSG::default();
    // SAFETY: PeekMessageW only creates this thread's message queue so that
    // PostThreadMessageW from `stop` cannot be lost; `msg` is a valid MSG.
    let _ = unsafe { PeekMessageW(&mut msg, None, 0, 0, PM_NOREMOVE) };
    // SAFETY: no arguments.
    shared
        .thread_id
        .store(unsafe { GetCurrentThreadId() }, Ordering::SeqCst);
    let (hwnd, notify, class_made, instance) = open_window(&shared);
    if let Some(hwnd) = hwnd {
        if shared.registered.load(Ordering::SeqCst) {
            while shared.running.load(Ordering::SeqCst) {
                // SAFETY: `msg` is a valid MSG owned by this thread.
                let got = unsafe { GetMessageW(&mut msg, None, 0, 0) };
                if got.0 <= 0 {
                    break;
                }
                // SAFETY: `msg` was filled by GetMessageW.
                unsafe {
                    let _ = TranslateMessage(&msg);
                    DispatchMessageW(&msg);
                }
            }
        }
        close_window(&shared, hwnd, notify, class_made, instance);
    } else if class_made {
        let name = wide(CLASS_NAME);
        // SAFETY: the class this thread registered above.
        let _ = unsafe { UnregisterClassW(PCWSTR(name.as_ptr()), instance) };
    }
    shared.registered.store(false, Ordering::SeqCst);
    shared.thread_id.store(0, Ordering::SeqCst);
    shared.ready.set();
    CURRENT.with(|c| *c.borrow_mut() = None);
}

type Opened = (
    Option<HWND>,
    Option<HPOWERNOTIFY>,
    bool,
    Option<windows::Win32::Foundation::HINSTANCE>,
);

/// Registers the class, makes the window and raw input; on success sets `registered`.
fn open_window(shared: &Shared) -> Opened {
    // SAFETY: no arguments; the module handle of this program.
    let instance = unsafe { GetModuleHandleW(PCWSTR::null()) }
        .ok()
        .map(|m| windows::Win32::Foundation::HINSTANCE(m.0));
    let name = wide(CLASS_NAME);
    let class = WNDCLASSEXW {
        cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
        lpfnWndProc: Some(window_proc),
        hInstance: instance.unwrap_or_default(),
        lpszClassName: PCWSTR(name.as_ptr()),
        ..Default::default()
    };
    // SAFETY: `class` is a valid WNDCLASSEXW; the name outlives the call.
    let class_made = unsafe { RegisterClassExW(&class) } != 0;
    if !class_made {
        let code = windows::core::Error::from_thread().code().0 as u32 & 0xFFFF;
        if code != ERROR_CLASS_ALREADY_EXISTS {
            shared.set_error(format!(
                "window class not registered (Windows error {code})"
            ));
            return (None, None, false, instance);
        }
    }
    // SAFETY: a hidden top-level window of the class above, owned by this thread.
    let made = unsafe {
        CreateWindowExW(
            WINDOW_EX_STYLE(0),
            PCWSTR(name.as_ptr()),
            PCWSTR(wide("").as_ptr()),
            WINDOW_STYLE(0),
            0,
            0,
            0,
            0,
            None,
            None,
            instance,
            None,
        )
    };
    let hwnd = match made {
        Ok(h) => h,
        Err(e) => {
            shared.set_error(format!("input window not made ({e})"));
            return (None, None, class_made, instance);
        }
    };
    let devices = [
        device(USAGE_MOUSE, RIDEV_INPUTSINK, Some(hwnd)),
        device(USAGE_KEYBOARD, RIDEV_INPUTSINK, Some(hwnd)),
    ];
    // SAFETY: `devices` is a valid array and the size passed is one element's.
    let registered =
        unsafe { RegisterRawInputDevices(&devices, std::mem::size_of::<RAWINPUTDEVICE>() as u32) };
    if let Err(e) = registered {
        shared.set_error(format!("raw input not registered ({e})"));
        return (Some(hwnd), None, class_made, instance);
    }
    // Windows' display state, for keeping the displays off (S6). Without it the timers still
    // work; the reason is reported.
    *lock(&shared.notify_error) = String::new();
    // SAFETY: the window is this thread's; the GUID lives for the call.
    let notify = unsafe {
        RegisterPowerSettingNotification(
            HANDLE(hwnd.0),
            &GUID_CONSOLE_DISPLAY_STATE,
            REGISTER_NOTIFICATION_FLAGS(0),
        )
    };
    let notify = match notify {
        Ok(n) => Some(n),
        Err(e) => {
            *lock(&shared.notify_error) =
                format!("display state notification not registered ({e})");
            None
        }
    };
    POWER_WINDOW.store(hwnd.0 as usize, Ordering::SeqCst);
    shared.hwnd.store(hwnd.0 as usize, Ordering::SeqCst);
    shared.registered.store(true, Ordering::SeqCst);
    shared.ready.set();
    (Some(hwnd), notify, class_made, instance)
}

fn close_window(
    shared: &Shared,
    hwnd: HWND,
    notify: Option<HPOWERNOTIFY>,
    class_made: bool,
    instance: Option<windows::Win32::Foundation::HINSTANCE>,
) {
    let _ = POWER_WINDOW.compare_exchange(hwnd.0 as usize, 0, Ordering::SeqCst, Ordering::SeqCst);
    set_controllers(shared, false);
    shared.controllers.store(false, Ordering::SeqCst);
    shared.hwnd.store(0, Ordering::SeqCst);
    shared.registered.store(false, Ordering::SeqCst);
    shared.ready.set();
    if let Some(n) = notify {
        // SAFETY: `n` was returned by RegisterPowerSettingNotification and is released once.
        let _ = unsafe { UnregisterPowerSettingNotification(n) };
    }
    let remove = [
        device(USAGE_MOUSE, RIDEV_REMOVE, None),
        device(USAGE_KEYBOARD, RIDEV_REMOVE, None),
    ];
    // SAFETY: a valid array; the size passed is one element's.
    let _ =
        unsafe { RegisterRawInputDevices(&remove, std::mem::size_of::<RAWINPUTDEVICE>() as u32) };
    // SAFETY: the window this thread made, destroyed once on its own thread.
    let _ = unsafe { DestroyWindow(hwnd) };
    if class_made {
        let name = wide(CLASS_NAME);
        // SAFETY: the class this thread registered.
        let _ = unsafe { UnregisterClassW(PCWSTR(name.as_ptr()), instance) };
    }
}
