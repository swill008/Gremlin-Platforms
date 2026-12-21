// SPDX-License-Identifier: GPL-3.0-only

//! Screen Saver Mode on Windows: device path parsing and the HID collection tests.

use super::consts::{
    GUID_CONSOLE_DISPLAY_STATE, GUID_VIDEO_IDLE, GUID_VIDEO_SUBGROUP, PBT_POWERSETTINGCHANGE,
    POWER_WINDOW, THREAD_NAME,
};
use super::registry::{timeout_seconds, RegData};
use super::window::timer_ms;
use super::*;
use crate::pipe;
use crate::sendinput::OWN_KEY_MARK;
use gremlin_core::clock::SystemClock;
use gremlin_core::screen_saver::device_disable::{DISABLED, ENABLED, NOT_PRESENT};
use gremlin_core::screen_saver::disabler::{
    ArrivalFn, DeviceWatch, DisablerSeams, HelperListener, HelperProcess, LaunchError,
};
use gremlin_core::screen_saver::{InputClock, Listener, WindowsApi, RESET_KEYBOARD, RESET_MOUSE};
use gremlin_core::sync::{lock, Event};
use gremlin_core::threads;
use std::ffi::c_void;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use windows::core::GUID;
use windows::Win32::Foundation::HANDLE;
use windows::Win32::System::Power::POWERBROADCAST_SETTING;
use windows::Win32::UI::Input::{
    RAWINPUT, RAWINPUTHEADER, RIM_TYPEHID, RIM_TYPEKEYBOARD, RIM_TYPEMOUSE,
};

#[test]
fn instance_id_from_raw_paths() {
    assert_eq!(
        instance_id_from_path(
            r"\\?\HID#VID_046D&PID_C52B&MI_00#7&2a1b3c4d&0&0000#{884b96c3-56ef-11d1-bc8c-00a0c91405dd}"
        ),
        r"HID\VID_046D&PID_C52B&MI_00\7&2a1b3c4d&0&0000"
    );
    assert_eq!(
        instance_id_from_path(r"\??\ACPI#PNP0303#4&1#{x}"),
        r"ACPI\PNP0303\4&1"
    );
    assert_eq!(instance_id_from_path("plain#a"), "plain\\a");
    assert_eq!(instance_id_from_path(""), "");
}

#[test]
fn device_part_found_in_either_case() {
    assert_eq!(
        device_part_of_path(r"\\?\HID#VID_1&PID_2&Col01#7&abc#{g}"),
        "Col01"
    );
    assert_eq!(device_part_of_path(r"\\?\HID#VID_1&PID_2&COL0a#7"), "Col0A");
    assert_eq!(device_part_of_path(r"\\?\HID#VID_1&PID_2&col02#7"), "Col02");
    assert_eq!(device_part_of_path(r"\\?\HID#VID_1&PID_2&Col0#7"), "");
    assert_eq!(device_part_of_path(r"\\?\HID#VID_1&PID_2#7&COLZZ"), "");
    assert_eq!(device_part_of_path(""), "");
}

#[test]
fn vid_pid_in_both_forms() {
    assert_eq!(
        vid_pid_text(r"\\?\HID#VID_046d&PID_c52b&MI_00#7"),
        "VID_046D PID_C52B"
    );
    assert_eq!(
        vid_pid_text(r"HID\VID_1234&xx&PID_abcd"),
        "VID_1234 PID_ABCD"
    );
    assert_eq!(
        vid_pid_text(r"BTHENUM\VID&0002054c_PID&05c4\x"),
        "VID_0002054C PID_05C4"
    );
    assert_eq!(
        vid_pid_text(r"BTHENUM\VID&00020_PID&05c4\x"),
        "VID_00020 PID_05C4"
    );
    assert_eq!(vid_pid_text(r"BTHENUM\VID&123456789_PID&05c4\x"), "");
    assert_eq!(vid_pid_text(r"HID\VID_12&PID_3456"), "");
    assert_eq!(
        vid_pid_text(r"VID_1111\VID_2222&PID_3333"),
        "VID_1111 PID_3333"
    );
    assert_eq!(vid_pid_text("ACPI\\PNP0303"), "");
}

#[test]
fn maker_from_services() {
    let s = |v: &[&str]| v.iter().map(|x| (*x).to_owned()).collect::<Vec<_>>();
    assert_eq!(
        maker_of(r"ROOT\HIDCLASS\0000", &s(&["HidUsb", "VJoy"])),
        "vjoy"
    );
    assert_eq!(
        maker_of(r"HID\VID_045E&PID_028E\1", &s(&["ViGEmBus"])),
        "vigem"
    );
    assert_eq!(maker_of(r"HID\VID_045E&PID_0000\1", &s(&["ViGEmBus"])), "");
    assert_eq!(maker_of(r"HID\VID_046D&PID_C52B\1", &s(&["HidUsb"])), "");
}

#[test]
fn test_is_part_hid_collections_and_usb_interfaces() {
    assert!(is_part(r"HID\VID_28DE&PID_1142&MI_01&COL01\8&1"));
    assert!(is_part(r"USB\VID_28DE&PID_1142&MI_01\7&2"));
    assert!(!is_part(r"USB\VID_28DE&PID_1142\5&3"));
    assert_eq!(physical_device(""), "");
}

#[test]
fn part_or_physical() {
    assert!(is_part(r"HID\VID_1&PID_2\7&abc"));
    assert!(is_part(r"usb\vid_1&pid_2&mi_01\6&1"));
    assert!(!is_part(r"USB\VID_1&PID_2\6&1"));
    assert!(!is_part("noslash"));
}

#[test]
fn listing_input_devices_is_read_only_and_consistent() {
    // Real Windows read of the raw input list: opens no device, sends nothing.
    let parts = raw_input_device_list().expect("the raw input list");
    assert!(parts
        .iter()
        .all(|(h, k)| *h != 0 && (k == "keyboard" || k == "mouse")));
    let devices = WinApi::default().input_devices();
    assert!(devices
        .iter()
        .all(|d| !d.physical_id.is_empty() && !d.kinds.is_empty()));
}

#[test]
fn display_state_report() {
    assert_eq!(
        display_state_on(&GUID_CONSOLE_DISPLAY_STATE, &[0]),
        Some(false)
    );
    assert_eq!(
        display_state_on(&GUID_CONSOLE_DISPLAY_STATE, &[1]),
        Some(true)
    );
    assert_eq!(
        display_state_on(&GUID_CONSOLE_DISPLAY_STATE, &[2]),
        Some(true)
    );
    assert_eq!(display_state_on(&GUID_CONSOLE_DISPLAY_STATE, &[]), None);
    assert_eq!(display_state_on(&GUID_VIDEO_IDLE, &[1]), None);
}

#[test]
fn raw_input_classes() {
    let mark = OWN_KEY_MARK as u32;
    assert_eq!(raw_input_kind(RIM_TYPEMOUSE.0, mark), "own");
    assert_eq!(raw_input_kind(RIM_TYPEKEYBOARD.0, 0), "input");
    assert_eq!(raw_input_kind(RIM_TYPEHID.0, mark), "");
    assert!(raw_input_press(RIM_TYPEKEYBOARD.0, 0, 0));
    assert!(!raw_input_press(RIM_TYPEKEYBOARD.0, 1, 0));
    assert!(raw_input_press(RIM_TYPEMOUSE.0, 0, 0x0004));
    assert!(!raw_input_press(RIM_TYPEMOUSE.0, 0, 0x0002));
    assert!(!raw_input_press(RIM_TYPEMOUSE.0, 0, 0x0400));
    assert!(raw_input_wheel(RIM_TYPEMOUSE.0, 0x0800));
    assert!(!raw_input_wheel(RIM_TYPEKEYBOARD.0, 0x0800));
}

#[test]
fn timeouts_read_like_int() {
    assert_eq!(timeout_seconds(Some(RegData::Text(" 600 ".into()))), 600);
    assert_eq!(timeout_seconds(Some(RegData::Text("abc".into()))), 0);
    assert_eq!(timeout_seconds(Some(RegData::Text("-5".into()))), 0);
    assert_eq!(timeout_seconds(Some(RegData::Number(300))), 300);
    assert_eq!(timeout_seconds(None), 0);
}

#[test]
fn timer_delay_matches_python() {
    // max(10, int(delay_s * 1000) + 1)
    assert_eq!(timer_ms(0.1), 101);
    assert_eq!(timer_ms(0.0), 10);
    assert_eq!(timer_ms(1.0), 1001);
}

#[test]
fn expand_vars_like_ntpath() {
    std::env::set_var("GREMLIN_SSMWIN_T", "C:\\Win");
    assert_eq!(expand_vars("%GREMLIN_SSMWIN_T%\\a.scr"), "C:\\Win\\a.scr");
    assert_eq!(expand_vars("%gremlin_ssmwin_t%"), "C:\\Win");
    assert_eq!(expand_vars("%NOPE_SSMWIN%\\a"), "%NOPE_SSMWIN%\\a");
    assert_eq!(expand_vars("$GREMLIN_SSMWIN_T\\a"), "C:\\Win\\a");
    assert_eq!(expand_vars("${GREMLIN_SSMWIN_T}x"), "C:\\Winx");
    assert_eq!(expand_vars("100%% $$ 'a%b'"), "100% $ 'a%b'");
    assert_eq!(expand_vars("a%b"), "a%b");
    assert_eq!(expand_vars("a$ b"), "a$ b");
    assert_eq!(expand_vars("${open"), "${open");
}

// The read-only Windows calls: they only read.

#[test]
fn windows_reads_are_read_only_and_answer() {
    let api = WinApi::new();
    let idle = api.windows_idle_s();
    assert!(idle.is_finite() && idle >= 0.0);
    let path = api.screen_saver_path().unwrap();
    let wait = api.screen_saver_wait_s().unwrap();
    assert!(wait >= 0);
    if path.is_empty() {
        assert_eq!(wait, 0);
    }
    assert!(api.display_off_wait_s().unwrap() >= 0);
    // Only that they answer; the values depend on the PC.
    let _ = api.display_required();
    let _ = api.screen_saver_running();
    let _ = api.fullscreen_busy();
    let _ = api.locked();
    let _ = api.foreground_is_own();
    let _ = api.foreground_program();
    assert_eq!(api.device_name(0), "");
    assert_eq!(api.device_part(0), "");
    assert_eq!(api.device_physical_id(0), "");
    assert_eq!(api.device_output(0), (String::new(), 0));
}

#[test]
fn listener_off_when_hooks_are_off() {
    let input = Arc::new(InputClock::new(Arc::new(SystemClock)));
    let l = RawListener::new(input, false);
    assert!(!l.hooks_enabled());
    assert_eq!(l.start(), Err("input hooks are off".into()));
    assert!(!l.listening());
    assert!(!l.arm_timer(0.1));
    assert!(!l.arm_poll_timer(0.1));
    assert!(!l.watch_controllers(true));
    l.stop();
}

#[test]
fn listener_starts_fires_its_timers_and_stops_in_time() {
    let input = Arc::new(InputClock::new(Arc::new(SystemClock)));
    let l = RawListener::new(input, true);
    let retry = Arc::new(Event::new());
    let poll = Arc::new(Event::new());
    let (r, p) = (Arc::clone(&retry), Arc::clone(&poll));
    l.set_handlers(
        None,
        Some(Arc::new(move || {
            r.set();
            None
        })),
        Some(Arc::new(move || {
            p.set();
            None
        })),
    );
    match l.start() {
        Ok(()) => {
            assert!(l.listening());
            assert!(l.start().is_ok(), "a second start is a no-op");
            assert!(l.arm_timer(0.05));
            assert!(l.arm_poll_timer(0.05));
            assert!(retry.wait_timeout(Duration::from_secs(5)), "retry timer");
            assert!(poll.wait_timeout(Duration::from_secs(5)), "poll timer");
            assert!(l.watch_controllers(true));
            assert!(l.watch_controllers(false));
        }
        // No desktop session (a service account): the reason is given, nothing hangs.
        Err(reason) => assert!(!reason.is_empty()),
    }
    l.stop();
    assert!(!l.listening());
    assert!(threads::running().iter().all(|n| !n.contains(THREAD_NAME)));
    assert_eq!(POWER_WINDOW.load(Ordering::SeqCst), 0);
}

// RUST-SSM-REST (GAP-SSM): the old program's names for the Screen Saver core and disable cases.

use gremlin_core::screen_saver::disabler::DeviceDisabler;
use windows::Win32::UI::Input::{RAWKEYBOARD, RAWMOUSE};

const KB_HANDLE: usize = 0x1001;

/// The old program's `_raw(dw_type, extra)`: a key down or a mouse move.
fn raw(dw_type: u32, extra: u32) -> RAWINPUT {
    // SAFETY: an all-zero RAWINPUT is a valid record.
    let mut r: RAWINPUT = unsafe { std::mem::zeroed() };
    r.header.dwType = dw_type;
    if dw_type == RIM_TYPEMOUSE.0 {
        r.data.mouse.ulExtraInformation = extra;
    } else if dw_type == RIM_TYPEKEYBOARD.0 {
        r.data.keyboard.ExtraInformation = extra;
    }
    r
}

fn set_buttons(r: &mut RAWINPUT, flags: u16) {
    r.data.mouse.Anonymous.Anonymous.usButtonFlags = flags;
}

fn set_key_flags(r: &mut RAWINPUT, flags: u16) {
    r.data.keyboard.Flags = flags;
}

fn press(r: &RAWINPUT) -> bool {
    // SAFETY: the record was built by the test; both members are plain integers.
    let (k, b) = unsafe {
        (
            r.data.keyboard.Flags,
            r.data.mouse.Anonymous.Anonymous.usButtonFlags,
        )
    };
    let k = if r.header.dwType == RIM_TYPEKEYBOARD.0 {
        k
    } else {
        0
    };
    let b = if r.header.dwType == RIM_TYPEMOUSE.0 {
        b
    } else {
        0
    };
    raw_input_press(r.header.dwType, k, b)
}

#[test]
fn test_raw_input_kind() {
    let own = OWN_KEY_MARK as u32;
    let kind = |r: RAWINPUT| match raw_input_note(&r, false) {
        RawNote::Input { own: true, .. } => "own",
        RawNote::Input { .. } => "input",
        _ => "",
    };
    assert_eq!(kind(raw(0, 0)), "input");
    assert_eq!(kind(raw(1, 0)), "input");
    assert_eq!(kind(raw(1, 12345)), "input");
    assert_eq!(kind(raw(0, own)), "own");
    assert_eq!(kind(raw(1, own)), "own");
    assert_eq!(kind(raw(2, 0)), ""); // HID: never counts
}

#[test]
fn test_raw_structs_match_windows_layout() {
    // x64 sizes from the Windows SDK (winuser.h).
    if std::mem::size_of::<usize>() == 8 {
        assert_eq!(std::mem::size_of::<RAWINPUTHEADER>(), 24);
    }
    assert_eq!(std::mem::size_of::<RAWMOUSE>(), 24);
    assert_eq!(std::mem::size_of::<RAWKEYBOARD>(), 16);
    assert_eq!(std::mem::offset_of!(RAWMOUSE, ulExtraInformation), 20);
}

#[test]
fn test_input_clock_never_registers_in_tests() {
    let l = RawListener::new(Arc::new(InputClock::new(Arc::new(SystemClock))), false);
    assert!(l.start().is_err());
    assert!(!l.listening());
}

#[test]
fn test_input_clock_never_registers_power_notifications_in_tests() {
    // The power notification is registered on the listener's thread only: with the
    // hooks off no thread starts, so nothing is registered.
    let l = RawListener::new(Arc::new(InputClock::new(Arc::new(SystemClock))), false);
    assert_eq!(l.start(), Err("input hooks are off".into()));
    assert!(!l.listening());
    assert_eq!(l.notify_error(), "");
}

#[test]
fn test_own_mouse_input_is_marked() {
    let inp = crate::sendinput::button_input(gremlin_core::output::MouseButton::Left, true)
        .and_then(|i| i.as_mouse())
        .expect("a mouse record");
    assert_eq!(inp.extra_info, OWN_KEY_MARK);
}

#[test]
fn test_window_proc_passes_device_and_kind() {
    let mut frames = [raw(1, 0), raw(0, 0), raw(0, OWN_KEY_MARK as u32)];
    frames[0].header.hDevice = HANDLE(KB_HANDLE as *mut c_void);
    frames[1].header.hDevice = HANDLE(std::ptr::null_mut()); // sent by a program
    let got: Vec<RawNote> = frames.iter().map(|f| raw_input_note(f, false)).collect();
    // The keyboard frame is a key down; the mouse frames only move.
    assert_eq!(
        got,
        vec![
            RawNote::Input {
                own: false,
                source: Some(KB_HANDLE as u64),
                kind: RESET_KEYBOARD,
                press: true,
                wheel: false
            },
            RawNote::Input {
                own: false,
                source: None,
                kind: RESET_MOUSE,
                press: false,
                wheel: false
            },
            RawNote::Input {
                own: true,
                source: None,
                kind: RESET_MOUSE,
                press: false,
                wheel: false
            },
        ]
    );
    // A game controller report is only remembered, and only while watched.
    let mut hid = raw(2, 0);
    hid.header.hDevice = HANDLE(7 as *mut c_void);
    assert_eq!(raw_input_note(&hid, true), RawNote::Controller(7));
    assert_eq!(raw_input_note(&hid, false), RawNote::Nothing);
}

fn setting(guid: GUID, value: u8) -> POWERBROADCAST_SETTING {
    POWERBROADCAST_SETTING {
        PowerSetting: guid,
        DataLength: 4,
        Data: [value],
    }
}

#[test]
fn test_window_proc_hands_the_display_state_on() {
    let mut got = Vec::new();
    for value in [1u8, 0, 2] {
        got.extend(power_broadcast_display(
            PBT_POWERSETTINGCHANGE,
            &setting(GUID_CONSOLE_DISPLAY_STATE, value),
        ));
    }
    got.extend(power_broadcast_display(
        PBT_POWERSETTINGCHANGE,
        &setting(GUID_VIDEO_SUBGROUP, 1),
    ));
    got.extend(power_broadcast_display(
        0x000A,
        &setting(GUID_CONSOLE_DISPLAY_STATE, 1),
    ));
    assert_eq!(got, vec![true, false, true]); // dimmed counts as on
}

#[test]
fn test_device_path_helpers() {
    let path = r"\\?\HID#VID_046d&PID_C08B&MI_00#d&24e7354&0&0000#{378de44c}";
    assert_eq!(
        instance_id_from_path(path),
        r"HID\VID_046d&PID_C08B&MI_00\d&24e7354&0&0000"
    );
    assert_eq!(vid_pid_text(path), "VID_046D PID_C08B");
    assert_eq!(vid_pid_text("ROOT#RDP_KBD#0000"), "");
}

#[test]
fn test_power_off_goes_to_the_listener_window_not_every_window() {
    let message = power_off_message(4242).expect("one message");
    assert_eq!(message, (4242, 0x0112, 0xF170, 2));
    assert_ne!(message.0, 0xFFFF); // HWND_BROADCAST
}

#[test]
fn test_power_off_with_no_listener_window_sends_nothing() {
    assert!(power_off_message(0).is_err());
}

#[test]
fn test_raw_input_press_flags() {
    let mut key = raw(1, 0);
    assert!(press(&key));
    set_key_flags(&mut key, 0x01); // RI_KEY_BREAK: key up
    assert!(!press(&key));
    set_key_flags(&mut key, 0x02); // RI_KEY_E0, down
    assert!(press(&key));
    let mut mouse = raw(0, 0);
    assert!(!press(&mouse)); // movement
    for down in [0x0001, 0x0004, 0x0010, 0x0040, 0x0100] {
        set_buttons(&mut mouse, down);
        assert!(press(&mouse));
    }
    for other in [0x0002, 0x0008, 0x0020, 0x0080, 0x0200, 0x0400, 0x0800] {
        set_buttons(&mut mouse, other); // ups, wheels
        assert!(!press(&mouse));
    }
    assert!(!press(&raw(2, 0)));
}

#[test]
fn test_raw_input_wheel_flags() {
    let mut r = raw(0, 0);
    for (flags, want) in [(0x0400, true), (0x0800, true), (0x0001, false), (0, false)] {
        set_buttons(&mut r, flags);
        let RawNote::Input { press, wheel, .. } = raw_input_note(&r, false) else {
            panic!("mouse input")
        };
        assert_eq!(wheel, want);
        assert_eq!(press, flags == 0x0001);
    }
    let k = raw(1, 0);
    assert!(matches!(
        raw_input_note(&k, false),
        RawNote::Input { wheel: false, .. }
    ));
}

#[test]
fn test_device_physical_id_from_the_path() {
    let mut seen = Vec::new();
    let got = physical_id_of_path(r"\\?\HID#A&Col01#1#{g}", |id| {
        seen.push(id.to_owned());
        r"USB\A".to_owned()
    });
    assert_eq!(got, r"USB\A");
    assert_eq!(seen, vec![r"HID\A&Col01\1".to_owned()]);
    // No path (Windows could not read it): "" and no lookup.
    assert_eq!(physical_id_of_path("", |_| unreachable!()), "");
}

#[test]
fn test_started_screen_saver_counts_as_running_while_windows_says_no() {
    assert!(!screen_saver_runs(false, || false));
    assert!(screen_saver_runs(true, || false));
}

#[test]
fn test_windows_flag_still_counts_without_a_started_screen_saver() {
    assert!(screen_saver_runs(false, || true));
}

#[test]
fn test_ssm2_foreground_is_own_compares_the_process_id() {
    let me = std::process::id();
    assert!(foreground_is_own_pid(me, me));
    assert!(!foreground_is_own_pid(me + 1, me));
    assert!(!foreground_is_own_pid(0, me));
}

#[test]
fn test_device_status_reads_the_disabled_flag() {
    // A present device, running with no problem (DN_DRIVER_LOADED | DN_STARTED).
    let running = Some((0x0000_000A, 0));
    for (flags, expected) in [
        (Some(0x1), DISABLED),
        (Some(0x401), DISABLED),
        (Some(0x400), ENABLED),
        (None, ENABLED),
    ] {
        assert_eq!(status_of_devnode(running, flags), expected);
    }
    assert_eq!(status_of_devnode(Some((0x400, 22)), None), DISABLED);
    assert_eq!(status_of_devnode(None, None), NOT_PRESENT);
    assert_eq!(
        STATUS_FLAGS_PROPERTY,
        windows::Win32::Devices::DeviceAndDriverInstallation::CM_DRP_CONFIGFLAGS,
        "the ConfigFlags property (12 S34)"
    );
}

#[test]
fn device_status_of_an_absent_device_is_not_present() {
    // Read-only configuration manager lookups.
    assert_eq!(
        device_status(r"HID\VID_FFFF&PID_FFFE\9&9999&0&0000"),
        NOT_PRESENT
    );
}

#[test]
fn real_seams_command_is_the_helper_exe() {
    let seams = RealDisablerSeams::with_helper_dir(r"C:\Program".into());
    let (file, params) =
        seams.helper_command("ab", std::path::Path::new("J"), std::path::Path::new("K"));
    assert_eq!(file, r"C:\Program\Gremlin Device Helper.exe");
    assert_eq!(
        params,
        format!(
            r#"--pipe "ab" --journal "J" --key "K" --parent {}"#,
            std::process::id()
        )
    );
    assert_eq!(seams.random_bytes(32).len(), 32);
    assert!(seams.watch(Arc::new(|_: &str| {})).is_ok());
}

/// The real seams, except that "launch" starts an in-process helper that connects over
/// the real (loopback) pipe and answers every request with ok.
struct LoopSeams {
    real: RealDisablerSeams,
    quits: Arc<AtomicUsize>,
    pings: Arc<AtomicUsize>,
}

struct InProcess(Arc<AtomicBool>);

impl HelperProcess for InProcess {
    fn pid(&self) -> Option<u32> {
        Some(std::process::id())
    }
    fn running(&self) -> bool {
        !self.0.load(Ordering::SeqCst)
    }
    fn close(&self) {}
}

fn arg(params: &str, name: &str) -> String {
    params
        .split(&format!("--{name} \""))
        .nth(1)
        .and_then(|t| t.split('"').next())
        .unwrap_or("")
        .to_owned()
}

impl DisablerSeams for LoopSeams {
    fn helper_command(
        &self,
        p: &str,
        j: &std::path::Path,
        k: &std::path::Path,
    ) -> (String, String) {
        self.real.helper_command(p, j, k)
    }
    fn launch(&self, _f: &str, params: &str) -> Result<Arc<dyn HelperProcess>, LaunchError> {
        let pipe_name = format!(
            "{}{}",
            gremlin_core::device_helper_protocol::PIPE_PREFIX,
            arg(params, "pipe")
        );
        let key =
            std::fs::read(arg(params, "key")).map_err(|e| LaunchError::Failed(e.to_string()))?;
        let ended = Arc::new(AtomicBool::new(false));
        let (done, quits, pings) = (ended.clone(), self.quits.clone(), self.pings.clone());
        threads::start(
            "test device helper",
            move || {
                let conn = pipe::connect(
                    &pipe_name,
                    &key,
                    "helper",
                    Duration::from_secs(5),
                    Some(std::process::id()),
                );
                if let Ok(conn) = conn {
                    while let Ok(req) = conn.recv(Some(Duration::from_secs(5)), 1 << 20) {
                        let op = req.get("op").and_then(|v| v.as_str()).unwrap_or("");
                        if op == "quit" {
                            quits.fetch_add(1, Ordering::SeqCst);
                            break;
                        }
                        if op == "ping" {
                            pings.fetch_add(1, Ordering::SeqCst);
                        }
                        let answer = serde_json::json!({"ok": true, "results": {}});
                        if let Some(frame) = answer.as_object() {
                            let _ = conn.send(frame, Duration::from_secs(5));
                        }
                    }
                    conn.close();
                }
                done.store(true, Ordering::SeqCst);
            },
            None,
        )
        .map_err(|e| LaunchError::Failed(e.to_string()))?;
        Ok(Arc::new(InProcess(ended)))
    }
    fn listen(&self, a: &str, k: &[u8]) -> Result<Arc<dyn HelperListener>, String> {
        self.real.listen(a, k)
    }
    fn write_key(&self, p: &std::path::Path, k: &[u8]) -> Result<(), String> {
        self.real.write_key(p, k)
    }
    fn status(&self, _id: &str) -> Result<String, String> {
        Ok(NOT_PRESENT.into())
    }
    fn watch(&self, a: ArrivalFn) -> Result<Arc<dyn DeviceWatch>, String> {
        self.real.watch(a)
    }
    fn random_bytes(&self, n: usize) -> Vec<u8> {
        self.real.random_bytes(n)
    }
}

#[test]
fn helper_starts_pings_and_quits_over_a_real_loopback_pipe() {
    let dir = std::env::temp_dir().join(format!("gremlin_ssm_pipe_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let seams = Arc::new(LoopSeams {
        real: RealDisablerSeams::with_helper_dir(dir.clone()),
        quits: Arc::default(),
        pings: Arc::default(),
    });
    let d = DeviceDisabler::new(
        gremlin_core::screen_saver::disabler::journal_path(&dir),
        gremlin_core::screen_saver::disabler::key_path(&dir),
        seams.clone(),
        Arc::new(SystemClock),
        10.0,
        Arc::new(|_| {}),
    );
    let got: Arc<Mutex<Option<(bool, String)>>> = Arc::default();
    let done = Arc::new(Event::new());
    let (g, dn) = (got.clone(), done.clone());
    d.start_helper(Box::new(move |ok, e| {
        *lock(&g) = Some((ok, e.to_owned()));
        dn.set();
    }));
    assert!(done.wait_timeout(Duration::from_secs(15)), "start finished");
    assert_eq!(lock(&got).clone(), Some((true, String::new())));
    assert!(d.helper_running());
    assert_eq!(seams.pings.load(Ordering::SeqCst), 1);
    d.stop_helper();
    assert!(!d.helper_running());
    let quit = Event::new();
    for _ in 0..200 {
        if seams.quits.load(Ordering::SeqCst) == 1 {
            break;
        }
        quit.wait_timeout(Duration::from_millis(10));
    }
    assert_eq!(seams.quits.load(Ordering::SeqCst), 1);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn uac_prompt_while_unlocked_does_not_hold() {
    // The secure desktop cannot be opened (or is named Winlogon) for a UAC prompt too;
    // the session says it is not locked, so nothing is held.
    assert!(!desktop_means_locked(None, || Some(false)));
    assert!(!desktop_means_locked(Some("Winlogon"), || Some(false)));
}

#[test]
fn lock_screen_holds_and_default_desktop_never_does() {
    assert!(desktop_means_locked(Some("Winlogon"), || Some(true)));
    assert!(desktop_means_locked(None, || Some(true)));
    // The ordinary desktop does not even ask the session.
    assert!(!desktop_means_locked(Some("Default"), || panic!(
        "not asked"
    )));
    assert!(!desktop_means_locked(Some("default"), || Some(true)));
    // Unreadable session state on a secure desktop: treated as locked, as before.
    assert!(desktop_means_locked(Some("Winlogon"), || None));
    assert!(desktop_means_locked(None, || None));
}
