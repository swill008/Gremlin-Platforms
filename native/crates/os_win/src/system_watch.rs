// SPDX-License-Identifier: GPL-3.0-only

//! The System row's Windows side (01 S228): one hidden window on its own thread that hears
//! sleep and wake, the display state, session lock and unlock, Remote Desktop connect and
//! disconnect, display changes and clock changes, and hands each as a [`SystemEvent`] to the
//! sink. [`start`] is called only while the System row is selected; dropping the [`SystemWatch`]
//! ends the thread and removes every registration, so an cleared row listens to nothing.
//! The window class alone is registered once for the process and kept (it hears nothing by
//! itself): a watch ending while the next one starts must not take the class from it.
//!
//! The window is a hidden top-level window, not a message-only one: Windows sends the
//! broadcast messages (`WM_POWERBROADCAST` suspend and resume, `WM_DISPLAYCHANGE`,
//! `WM_TIMECHANGE`) to top-level windows only.

use std::cell::RefCell;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::Duration;

use gremlin_core::clock::{Clock, SystemClock};
use gremlin_core::sync::{lock, Event};
use gremlin_core::threads::{self, ThreadHandle};
use gremlin_core::trace_system::{clock_jump, diff_screens, Screen, SystemEvent};
use windows::core::{GUID, PCWSTR};
use windows::Win32::Foundation::{HANDLE, HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::{
    EnumDisplayMonitors, GetMonitorInfoW, HDC, HMONITOR, MONITORINFO, MONITORINFOEXW,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Power::{
    RegisterPowerSettingNotification, UnregisterPowerSettingNotification, POWERBROADCAST_SETTING,
};
use windows::Win32::System::RemoteDesktop::{
    WTSRegisterSessionNotification, WTSUnRegisterSessionNotification,
};
use windows::Win32::System::Threading::GetCurrentThreadId;
use windows::Win32::UI::HiDpi::{GetDpiForMonitor, MDT_EFFECTIVE_DPI};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, GetMessageW, KillTimer,
    PeekMessageW, PostThreadMessageW, RegisterClassExW, SetTimer, TranslateMessage, MSG,
    PM_NOREMOVE, REGISTER_NOTIFICATION_FLAGS, WINDOW_EX_STYLE, WINDOW_STYLE, WNDCLASSEXW,
};

#[cfg(test)]
mod tests;

const WM_QUIT: u32 = 0x0012;
const WM_TIMECHANGE: u32 = 0x001E;
const WM_DISPLAYCHANGE: u32 = 0x007E;
const WM_TIMER: u32 = 0x0113;
const WM_POWERBROADCAST: u32 = 0x0218;
const WM_WTSSESSION_CHANGE: u32 = 0x02B1;
const PBT_APMSUSPEND: usize = 0x0004;
/// Sent on every resume; PBT_APMRESUMESUSPEND follows only after user input, so it is not used
/// (one wake, one line).
const PBT_APMRESUMEAUTOMATIC: usize = 0x0012;
const PBT_POWERSETTINGCHANGE: usize = 0x8013;
const WTS_REMOTE_CONNECT: usize = 3;
const WTS_REMOTE_DISCONNECT: usize = 4;
const WTS_SESSION_LOCK: usize = 7;
const WTS_SESSION_UNLOCK: usize = 8;
/// Only this session's lock and remote changes.
const NOTIFY_FOR_THIS_SESSION: u32 = 0;
const ERROR_CLASS_ALREADY_EXISTS: u32 = 1410;
const CLASS_NAME: &str = "GremlinPlatformsSystemRowWatch";
const THREAD_NAME: &str = "system row watch";
/// The wall clock against the monotonic one is compared this often (and on `WM_TIMECHANGE`).
const CLOCK_TIMER_ID: usize = 1;
const CLOCK_CHECK_MS: u32 = 1000;
/// How long `start` waits for the thread's window and how long a drop waits for its end.
const START_WAIT: Duration = Duration::from_secs(2);
const STOP_WAIT: Duration = Duration::from_secs(2);
/// GUID_CONSOLE_DISPLAY_STATE: data 0 off, 1 on, 2 dimmed.
const GUID_CONSOLE_DISPLAY_STATE: GUID = GUID::from_u128(0x6fe69556_704a_47a0_8f24_c28d936fda47);

/// A running watch. Dropping it ends the thread (waits up to 2 s) and removes the
/// registrations.
pub struct SystemWatch {
    shared: Arc<Shared>,
    thread: ThreadHandle,
}

struct Shared {
    thread_id: AtomicU32,
    hwnd: AtomicUsize,
    cancel: AtomicBool,
    ready: Event,
    error: Mutex<String>,
}

impl Shared {
    fn ask_to_stop(&self) {
        self.cancel.store(true, Ordering::SeqCst);
        let id = self.thread_id.load(Ordering::SeqCst);
        if id != 0 {
            // SAFETY: plain values; a thread that has ended only makes the call fail.
            let _ = unsafe { PostThreadMessageW(id, WM_QUIT, WPARAM(0), LPARAM(0)) };
        }
    }
}

impl SystemWatch {
    /// The watch window's handle, for tests that send it messages.
    #[cfg(test)]
    fn window(&self) -> usize {
        self.shared.hwnd.load(Ordering::SeqCst)
    }

    /// True while the thread runs.
    pub fn is_running(&self) -> bool {
        self.thread.is_alive()
    }
}

impl Drop for SystemWatch {
    fn drop(&mut self) {
        self.shared.ask_to_stop();
        if !self.thread.wait(STOP_WAIT) {
            log::warn!(target: "system", "the System row's watch thread did not end in time");
        }
    }
}

/// Starts the watch. `sink` is called on the watch thread, one event at a time; it must return
/// quickly. Fails with the reason if the window or the thread could not be made.
pub fn start(sink: Arc<dyn Fn(SystemEvent) + Send + Sync>) -> Result<SystemWatch, String> {
    let shared = Arc::new(Shared {
        thread_id: AtomicU32::new(0),
        hwnd: AtomicUsize::new(0),
        cancel: AtomicBool::new(false),
        ready: Event::new(),
        error: Mutex::new(String::new()),
    });
    let on_thread = Arc::clone(&shared);
    let for_stop = Arc::clone(&shared);
    let thread = threads::start(
        THREAD_NAME,
        move || listen(&on_thread, sink),
        Some(Box::new(move || for_stop.ask_to_stop())),
    )
    .map_err(|e| e.to_string())?;
    let up = shared.ready.wait_timeout(START_WAIT);
    let error = lock(&shared.error).clone();
    if !up || !error.is_empty() || shared.hwnd.load(Ordering::SeqCst) == 0 {
        shared.ask_to_stop();
        thread.wait(STOP_WAIT);
        return Err(if error.is_empty() {
            "the System row's watch window did not start in time".to_owned()
        } else {
            error
        });
    }
    Ok(SystemWatch { shared, thread })
}

/// What the window procedure keeps: the sink and the last readings.
struct Live {
    sink: Arc<dyn Fn(SystemEvent) + Send + Sync>,
    screens: Vec<Screen>,
    wall: std::time::SystemTime,
    mono: Duration,
    /// The last console display state (0 off, 1 on); Windows reports the current one right
    /// after the registration, which is the starting value, not a change.
    display: Option<u32>,
}

thread_local! {
    static LIVE: RefCell<Option<Live>> = const { RefCell::new(None) };
}

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(std::iter::once(0)).collect()
}

/// The event of a `WM_POWERBROADCAST`: `wParam` and, for a display state change, the state
/// (0 off, 1 on; dimmed and others say nothing).
pub(crate) fn power_event(w_param: usize, display_state: Option<u32>) -> Option<SystemEvent> {
    match w_param {
        PBT_APMSUSPEND => Some(SystemEvent::Sleep),
        PBT_APMRESUMEAUTOMATIC => Some(SystemEvent::Wake),
        PBT_POWERSETTINGCHANGE => match display_state {
            Some(0) => Some(SystemEvent::DisplayOff),
            Some(1) => Some(SystemEvent::DisplayOn),
            _ => None,
        },
        _ => None,
    }
}

/// The event of a `WM_WTSSESSION_CHANGE`.
pub(crate) fn session_event(w_param: usize) -> Option<SystemEvent> {
    match w_param {
        WTS_SESSION_LOCK => Some(SystemEvent::Locked),
        WTS_SESSION_UNLOCK => Some(SystemEvent::Unlocked),
        WTS_REMOTE_CONNECT => Some(SystemEvent::RemoteStart),
        WTS_REMOTE_DISCONNECT => Some(SystemEvent::RemoteEnd),
        _ => None,
    }
}

/// The display state in a `PBT_POWERSETTINGCHANGE`, if it is the console display state.
///
/// # Safety
/// `setting` points to the `POWERBROADCAST_SETTING` Windows passed for the message, valid
/// during the message.
unsafe fn display_state(setting: *const POWERBROADCAST_SETTING) -> Option<u32> {
    // SAFETY: the caller's promise; the data is read only within DataLength.
    unsafe {
        if (*setting).PowerSetting != GUID_CONSOLE_DISPLAY_STATE
            || ((*setting).DataLength as usize) < std::mem::size_of::<u32>()
        {
            return None;
        }
        let data = std::ptr::addr_of!((*setting).Data).cast::<u32>();
        Some(data.read_unaligned())
    }
}

unsafe extern "system" fn collect_screen(
    monitor: HMONITOR,
    _dc: HDC,
    _rect: *mut RECT,
    data: LPARAM,
) -> windows::core::BOOL {
    // SAFETY: `data` is the `Vec<Screen>` `read_screens` passed, alive during the enumeration.
    let out = unsafe { &mut *(data.0 as *mut Vec<Screen>) };
    let mut info = MONITORINFOEXW::default();
    info.monitorInfo.cbSize = std::mem::size_of::<MONITORINFOEXW>() as u32;
    // SAFETY: MONITORINFOEXW starts with a MONITORINFO and cbSize says the larger size.
    let got = unsafe {
        GetMonitorInfoW(
            monitor,
            (&mut info as *mut MONITORINFOEXW).cast::<MONITORINFO>(),
        )
    };
    if got.as_bool() {
        let (mut dpi_x, mut dpi_y) = (0u32, 0u32);
        // SAFETY: two valid out values; a failure leaves the 96 dpi default below.
        let dpi = unsafe { GetDpiForMonitor(monitor, MDT_EFFECTIVE_DPI, &mut dpi_x, &mut dpi_y) }
            .map_or(96, |()| dpi_x.max(1));
        let rect = info.monitorInfo.rcMonitor;
        let end = info
            .szDevice
            .iter()
            .position(|u| *u == 0)
            .unwrap_or(info.szDevice.len());
        out.push(Screen {
            name: String::from_utf16_lossy(&info.szDevice[..end]),
            size: [
                (rect.right - rect.left).max(0) as u32,
                (rect.bottom - rect.top).max(0) as u32,
            ],
            scale: (dpi * 100 + 48) / 96,
        });
    }
    true.into()
}

/// Every screen now, sorted by name.
pub fn read_screens() -> Vec<Screen> {
    let mut out: Vec<Screen> = Vec::new();
    // SAFETY: the callback only uses the vector passed as data, which outlives the call.
    let _ = unsafe {
        EnumDisplayMonitors(
            None,
            None,
            Some(collect_screen),
            LPARAM((&mut out as *mut Vec<Screen>) as isize),
        )
    };
    out.sort_by(|a, b| a.name.cmp(&b.name));
    out
}

fn now_readings() -> (std::time::SystemTime, Duration) {
    (SystemClock.now(), SystemClock.monotonic())
}

/// The clock check: a jump event if wall time moved from monotonic time by more than 2 s since
/// the last reading; the reading is renewed either way.
fn check_clock(live: &mut Live) -> Option<SystemEvent> {
    let (wall, mono) = now_readings();
    let wall_s = match wall.duration_since(live.wall) {
        Ok(d) => d.as_secs_f64(),
        Err(e) => -e.duration().as_secs_f64(),
    };
    let mono_s = mono.saturating_sub(live.mono).as_secs_f64();
    live.wall = wall;
    live.mono = mono;
    clock_jump(wall_s, mono_s).map(|seconds| SystemEvent::ClockJump { seconds })
}

/// One message to the events it means (the sink runs after the state is released).
fn events_for(msg: u32, w_param: WPARAM, l_param: LPARAM) -> Vec<SystemEvent> {
    LIVE.with(|cell| {
        let mut slot = cell.borrow_mut();
        let Some(live) = slot.as_mut() else {
            return Vec::new();
        };
        match msg {
            WM_POWERBROADCAST => {
                let state = if w_param.0 == PBT_POWERSETTINGCHANGE && l_param.0 != 0 {
                    // SAFETY: Windows passes a POWERBROADCAST_SETTING for this message.
                    unsafe { display_state(l_param.0 as *const POWERBROADCAST_SETTING) }
                } else {
                    None
                };
                let mut event = power_event(w_param.0, state);
                if let Some(now @ (0 | 1)) = state {
                    let before = live.display.replace(now);
                    if before.is_none() || before == Some(now) {
                        event = None;
                    }
                }
                if event == Some(SystemEvent::Wake) {
                    // Time kept by the monotonic clock during sleep varies; start afresh.
                    let (wall, mono) = now_readings();
                    live.wall = wall;
                    live.mono = mono;
                }
                event.into_iter().collect()
            }
            WM_WTSSESSION_CHANGE => session_event(w_param.0).into_iter().collect(),
            WM_DISPLAYCHANGE => {
                let now = read_screens();
                let events = diff_screens(&live.screens, &now);
                live.screens = now;
                events
            }
            WM_TIMECHANGE => check_clock(live).into_iter().collect(),
            WM_TIMER if w_param.0 == CLOCK_TIMER_ID => check_clock(live).into_iter().collect(),
            _ => Vec::new(),
        }
    })
}

unsafe extern "system" fn window_proc(
    hwnd: HWND,
    msg: u32,
    w_param: WPARAM,
    l_param: LPARAM,
) -> LRESULT {
    let handled = catch_unwind(AssertUnwindSafe(|| {
        let events = events_for(msg, w_param, l_param);
        let sink = LIVE.with(|c| c.borrow().as_ref().map(|l| Arc::clone(&l.sink)));
        if let Some(sink) = sink {
            for event in events {
                sink(event);
            }
        }
    }));
    if handled.is_err() {
        log::error!(target: "system", "the System row's watch failed on window message {msg:#x}");
    }
    // SAFETY: the window procedure's own arguments, passed on unchanged.
    unsafe { DefWindowProcW(hwnd, msg, w_param, l_param) }
}

/// The watch thread: the window and its registrations, the message loop, then the clean-up.
fn listen(shared: &Shared, sink: Arc<dyn Fn(SystemEvent) + Send + Sync>) {
    let mut msg = MSG::default();
    // SAFETY: only makes this thread's message queue so a quit posted by `ask_to_stop` is kept.
    let _ = unsafe { PeekMessageW(&mut msg, None, 0, 0, PM_NOREMOVE) };
    // SAFETY: no arguments.
    shared
        .thread_id
        .store(unsafe { GetCurrentThreadId() }, Ordering::SeqCst);
    // SAFETY: no arguments; this program's module handle.
    let instance = unsafe { GetModuleHandleW(PCWSTR::null()) }
        .ok()
        .map(|m| windows::Win32::Foundation::HINSTANCE(m.0));
    let name = wide(CLASS_NAME);
    let made = if let Err(text) = register_class(instance) {
        Err(text)
    } else {
        // SAFETY: a hidden top-level window of the class above, owned by this thread.
        unsafe {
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
        }
        .map_err(|e| format!("the System row's watch window was not made ({e})"))
    };
    let hwnd = match made {
        Ok(hwnd) => hwnd,
        Err(text) => {
            *lock(&shared.error) = text;
            shared.ready.set();
            return;
        }
    };
    let (wall, mono) = now_readings();
    LIVE.with(|c| {
        *c.borrow_mut() = Some(Live {
            sink,
            screens: read_screens(),
            wall,
            mono,
            display: None,
        })
    });
    // SAFETY: the window is this thread's; the GUID lives for the call.
    let display = unsafe {
        RegisterPowerSettingNotification(
            HANDLE(hwnd.0),
            &GUID_CONSOLE_DISPLAY_STATE,
            REGISTER_NOTIFICATION_FLAGS(0),
        )
    };
    if let Err(e) = &display {
        log::warn!(target: "system", "the System row cannot hear display on and off ({e})");
    }
    // SAFETY: the window is this thread's.
    let session = unsafe { WTSRegisterSessionNotification(hwnd, NOTIFY_FOR_THIS_SESSION) };
    if let Err(e) = &session {
        log::warn!(target: "system", "the System row cannot hear lock and Remote Desktop ({e})");
    }
    // SAFETY: this thread's own window.
    let _ = unsafe { SetTimer(Some(hwnd), CLOCK_TIMER_ID, CLOCK_CHECK_MS, None) };
    shared.hwnd.store(hwnd.0 as usize, Ordering::SeqCst);
    shared.ready.set();
    while !shared.cancel.load(Ordering::SeqCst) {
        // SAFETY: `msg` is a valid MSG owned by this thread.
        if unsafe { GetMessageW(&mut msg, None, 0, 0) }.0 <= 0 {
            break;
        }
        // SAFETY: `msg` was filled by GetMessageW.
        unsafe {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
    shared.hwnd.store(0, Ordering::SeqCst);
    // SAFETY: each undone once, on the thread that made it.
    unsafe {
        let _ = KillTimer(Some(hwnd), CLOCK_TIMER_ID);
        if session.is_ok() {
            let _ = WTSUnRegisterSessionNotification(hwnd);
        }
        if let Ok(n) = display {
            let _ = UnregisterPowerSettingNotification(n);
        }
        let _ = DestroyWindow(hwnd);
    }
    LIVE.with(|c| *c.borrow_mut() = None);
}

/// Set once the watch's window class is registered for this process; it is never taken away
/// (Windows drops it at exit). Unregistering it at each watch's end let a watch ending while
/// another started take the class between the other's register and its CreateWindowExW
/// ("Cannot find window class").
static CLASS_REGISTERED: OnceLock<()> = OnceLock::new();

/// Registers the watch's window class the first time; a class already there (another thread
/// won the race) is the same class. A failure is not remembered, so the next start tries again.
fn register_class(instance: Option<windows::Win32::Foundation::HINSTANCE>) -> Result<(), String> {
    if CLASS_REGISTERED.get().is_some() {
        return Ok(());
    }
    let name = wide(CLASS_NAME);
    let class = WNDCLASSEXW {
        cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
        lpfnWndProc: Some(window_proc),
        hInstance: instance.unwrap_or_default(),
        lpszClassName: PCWSTR(name.as_ptr()),
        ..Default::default()
    };
    // SAFETY: a valid class record; the name outlives the call (Windows copies it).
    let made = unsafe { RegisterClassExW(&class) } != 0;
    if made
        || windows::core::Error::from_thread().code().0 as u32 & 0xFFFF
            == ERROR_CLASS_ALREADY_EXISTS
    {
        let _ = CLASS_REGISTERED.set(());
        Ok(())
    } else {
        Err("the System row's window class was not registered".to_owned())
    }
}
