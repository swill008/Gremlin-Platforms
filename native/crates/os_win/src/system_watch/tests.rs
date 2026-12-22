// SPDX-License-Identifier: GPL-3.0-only

//! The System row's Windows watch (01 S228). The module is new, so every test fails to compile
//! on today's code. The real-window tests send the watch window the messages Windows would
//! send; they start no device and no network.

#![allow(clippy::disallowed_methods, reason = "tests measure real elapsed time")]

use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use gremlin_core::trace_system::SystemEvent;
use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::UI::WindowsAndMessaging::SendMessageW;

use super::*;

type SeenEvents = Arc<Mutex<Vec<SystemEvent>>>;
type EventSink = Arc<dyn Fn(SystemEvent) + Send + Sync>;

fn collector() -> (SeenEvents, EventSink) {
    let seen = Arc::new(Mutex::new(Vec::new()));
    let sink = Arc::clone(&seen);
    (seen, Arc::new(move |e| lock(&sink).push(e)))
}

fn send(watch: &SystemWatch, msg: u32, w: usize) {
    let hwnd = HWND(watch.window() as *mut std::ffi::c_void);
    // SAFETY: the watch window belongs to a thread in its message loop; the call returns when
    // that thread has handled the message.
    let _ = unsafe { SendMessageW(hwnd, msg, Some(WPARAM(w)), Some(LPARAM(0))) };
}

#[test]
fn power_messages_name_sleep_wake_and_the_display() {
    assert_eq!(power_event(PBT_APMSUSPEND, None), Some(SystemEvent::Sleep));
    assert_eq!(
        power_event(PBT_APMRESUMEAUTOMATIC, None),
        Some(SystemEvent::Wake)
    );
    assert_eq!(
        power_event(PBT_POWERSETTINGCHANGE, Some(0)),
        Some(SystemEvent::DisplayOff)
    );
    assert_eq!(
        power_event(PBT_POWERSETTINGCHANGE, Some(1)),
        Some(SystemEvent::DisplayOn)
    );
    // Dimmed, an unknown state, a resume after input and other messages say nothing.
    assert_eq!(power_event(PBT_POWERSETTINGCHANGE, Some(2)), None);
    assert_eq!(power_event(PBT_POWERSETTINGCHANGE, None), None);
    assert_eq!(power_event(0x0007, None), None);
}

#[test]
fn session_messages_name_lock_unlock_and_remote_desktop() {
    assert_eq!(session_event(WTS_SESSION_LOCK), Some(SystemEvent::Locked));
    assert_eq!(
        session_event(WTS_SESSION_UNLOCK),
        Some(SystemEvent::Unlocked)
    );
    assert_eq!(
        session_event(WTS_REMOTE_CONNECT),
        Some(SystemEvent::RemoteStart)
    );
    assert_eq!(
        session_event(WTS_REMOTE_DISCONNECT),
        Some(SystemEvent::RemoteEnd)
    );
    assert_eq!(session_event(1), None);
}

#[test]
fn the_watch_window_turns_windows_messages_into_events_and_stops_on_drop() {
    let (seen, sink) = collector();
    let watch = start(sink).expect("the watch starts");
    assert!(watch.is_running());
    let thread = watch.thread.clone();
    send(&watch, WM_POWERBROADCAST, PBT_APMSUSPEND);
    send(&watch, WM_WTSSESSION_CHANGE, WTS_SESSION_LOCK);
    assert_eq!(*lock(&seen), vec![SystemEvent::Sleep, SystemEvent::Locked]);
    let began = Instant::now();
    drop(watch);
    assert!(!thread.is_alive(), "the thread ended with the drop");
    assert!(began.elapsed() < Duration::from_secs(3));
}

#[test]
fn a_display_change_message_reads_the_screens_again_and_says_nothing_when_they_match() {
    let (seen, sink) = collector();
    let watch = start(sink).expect("the watch starts");
    send(&watch, WM_DISPLAYCHANGE, 0);
    assert!(lock(&seen).is_empty(), "the same screens are not a change");
    // Every screen has a name and a size.
    for screen in read_screens() {
        assert!(!screen.name.is_empty());
        assert!(screen.size[0] > 0 && screen.size[1] > 0);
        assert!(screen.scale > 0);
    }
}
