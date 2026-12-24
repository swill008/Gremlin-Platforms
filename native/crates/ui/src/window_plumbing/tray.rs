// SPDX-License-Identifier: GPL-3.0-only

//! The system tray's rules (01 S63, S73, S85, S87, S173-S176, S194): the menu's texts, order and
//! flags, which message does what, the native show filter's decision, the power records, the one
//! "in the tray" decision (D-01-TRAY-TRUTH) and the log and trace texts. Qt-free; the Win32 and Qt
//! parts are `src/system_tray.cpp`, the flow is the `SystemTray` object. The rules do not depend on
//! how the icon is drawn, so a later QSystemTrayIcon front (D-RUST-J-TRAY) keeps them.

/// The private message the tray icon reports activity with (WM_USER + 20).
pub const WM_TRAY: u32 = 0x0400 + 20;
/// Shell_NotifyIcon's NOTIFYICON_VERSION_4.
pub const NOTIFYICON_VERSION_4: u32 = 4;

/// The installer's request to quit (01 S173, installer/gremlin_platforms.iss AskToClose)
/// and the answer that says it was taken.
pub const QUIT_REQUEST_NAME: &str = "GremlinPlatformsQuitRequest";
pub const QUIT_REQUEST_HANDLED: i64 = 1;
/// The message Explorer broadcasts when the taskbar is made again.
pub const TASKBAR_CREATED_NAME: &str = "TaskbarCreated";

/// The tray window's class and title, and the icon's tip.
pub const CLASS_NAME: &str = "JoystickGremlinSystemTray";
pub const PROGRAM: &str = "Gremlin-Platforms";
/// The icon's tip while the update window waits for the main window to be opened (01 S264).
pub const UPDATE_TIP: &str = "Your files need updating.";
/// The icon files (resolved from the program's resource folder).
pub const IDLE_ICON: &str = "gfx/icon.ico";
pub const ACTIVE_ICON: &str = "gfx/icon_active.ico";

// Menu command identifiers.
pub const ID_SHOW: u32 = 1023;
pub const ID_TOGGLE: u32 = 1024;
pub const ID_QUIT: u32 = 1025;
pub const ID_SSM: u32 = 1026;
pub const ID_DISPLAYS_OFF: u32 = 1027;
pub const ID_START_WITH_WINDOWS: u32 = 1028;

// Window messages.
pub const WM_DESTROY: u32 = 0x0002;
pub const WM_SHOWWINDOW: u32 = 0x0018;
pub const WM_WINDOWPOSCHANGED: u32 = 0x0047;
pub const WM_COMMAND: u32 = 0x0111;
pub const WM_LBUTTONUP: u32 = 0x0202;
pub const WM_RBUTTONUP: u32 = 0x0205;
pub const WM_POWERBROADCAST: u32 = 0x0218;
pub const SWP_SHOWWINDOW: u32 = 0x0040;
pub const PBT_APMSUSPEND: u64 = 0x0004;
pub const PBT_APMRESUMEAUTOMATIC: u64 = 0x0012;
pub const PBT_POWERSETTINGCHANGE: u64 = 0x8013;

// Menu flags (win32con).
pub const MF_STRING: u32 = 0x0000;
pub const MF_UNCHECKED: u32 = 0x0000;
pub const MF_GRAYED: u32 = 0x0001;
pub const MF_CHECKED: u32 = 0x0008;
pub const MF_SEPARATOR: u32 = 0x0800;

// QWindow::Visibility.
pub const HIDDEN: i32 = 0;
pub const WINDOWED: i32 = 2;
pub const MINIMIZED: i32 = 3;
pub const MAXIMIZED: i32 = 4;
pub const FULL_SCREEN: i32 = 5;

/// The trace's name for the main window.
pub const MAIN_WINDOW: &str = "Main window";

/// The one-time notice after the X first hides the window.
pub const NOTICE_TITLE: &str = "Gremlin-Platforms is still running";
pub const NOTICE_TEXT: &str = "It's still in the system tray. To exit, use the tray icon's menu.";

/// Win32's LOWORD.
pub fn loword(value: i64) -> u32 {
    (value & 0xFFFF) as u32
}

/// The screen position packed into a message parameter (two signed 16-bit halves).
pub fn screen_coordinates(wparam: u64) -> (i32, i32) {
    (
        i32::from(wparam as u16 as i16),
        i32::from((wparam >> 16) as u16 as i16),
    )
}

/// The messages the tray window answers itself; every other goes to DefWindowProc.
pub fn handles(message: u32, taskbar_created: u32, quit_request: u32) -> bool {
    message == WM_TRAY
        || message == WM_COMMAND
        || message == WM_DESTROY
        || message == WM_POWERBROADCAST
        || (taskbar_created != 0 && message == taskbar_created)
        || (quit_request != 0 && message == quit_request)
}

/// What a tray icon report asks for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IconEvent {
    /// A left click: show the window as it was ("tray click").
    Restore,
    /// A right click: the menu at the packed position.
    Menu,
    None,
}

pub fn icon_event(lparam: i64) -> IconEvent {
    match loword(lparam) {
        WM_LBUTTONUP => IconEvent::Restore,
        WM_RBUTTONUP => IconEvent::Menu,
        _ => IconEvent::None,
    }
}

/// A menu command.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Command {
    ShowHide,
    RunStop,
    ScreenSaverMode,
    DisplaysOff,
    StartWithWindows,
    Quit,
}

pub fn command(wparam: u64) -> Option<Command> {
    match loword(wparam as i64) {
        ID_SHOW => Some(Command::ShowHide),
        ID_TOGGLE => Some(Command::RunStop),
        ID_SSM => Some(Command::ScreenSaverMode),
        ID_DISPLAYS_OFF => Some(Command::DisplaysOff),
        ID_START_WITH_WINDOWS => Some(Command::StartWithWindows),
        ID_QUIT => Some(Command::Quit),
        _ => None,
    }
}

/// One menu entry: flags, command id, text (separators: 0, "").
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MenuItem {
    pub flags: u32,
    pub id: u32,
    pub text: &'static str,
}

/// What the menu shows. `ssm`: None when the Screen Saver Mode model is missing (both of
/// its items greyed), else whether it is on (false when reading it failed).
#[derive(Debug, Clone, Copy)]
pub struct MenuState {
    pub window_visible: bool,
    pub ssm: Option<bool>,
    pub gremlin_active: bool,
    pub start_with_windows_on: bool,
}

fn checked(on: bool) -> u32 {
    if on {
        MF_CHECKED
    } else {
        MF_UNCHECKED
    }
}

/// The first entry, read before the others (it is added before anything is asked).
pub fn show_hide_text(window_visible: bool) -> &'static str {
    if window_visible {
        "Hide Gremlin-Platforms"
    } else {
        "Show Gremlin-Platforms"
    }
}

pub fn run_stop_text(gremlin_active: bool) -> &'static str {
    if gremlin_active {
        "Stop Profile"
    } else {
        "Run Profile"
    }
}

/// The tray menu, top to bottom.
pub fn menu(s: &MenuState) -> Vec<MenuItem> {
    let mut ssm_flags = MF_STRING | checked(s.ssm == Some(true));
    let mut off_flags = MF_STRING;
    if s.ssm.is_none() {
        ssm_flags |= MF_GRAYED;
        off_flags |= MF_GRAYED;
    }
    let separator = MenuItem {
        flags: MF_SEPARATOR,
        id: 0,
        text: "",
    };
    vec![
        MenuItem {
            flags: MF_STRING,
            id: ID_SHOW,
            text: show_hide_text(s.window_visible),
        },
        MenuItem {
            flags: ssm_flags,
            id: ID_SSM,
            text: "Screen Saver Mode",
        },
        MenuItem {
            flags: off_flags,
            id: ID_DISPLAYS_OFF,
            text: "Turn displays off now",
        },
        separator.clone(),
        MenuItem {
            flags: MF_STRING,
            id: ID_TOGGLE,
            text: run_stop_text(s.gremlin_active),
        },
        MenuItem {
            flags: MF_STRING | checked(s.start_with_windows_on),
            id: ID_START_WITH_WINDOWS,
            text: "Start with Windows",
        },
        separator,
        MenuItem {
            flags: MF_STRING,
            id: ID_QUIT,
            text: "Exit Gremlin-Platforms",
        },
    ]
}

/// What the native show filter saw in one message (01 S174). It never takes a message:
/// Qt always gets it (the filter answers (false, 0) for every one).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FilterSeen {
    /// Not the main window's, not a show message, no main window, or no message.
    Ignored,
    /// The main window's WM_SHOWWINDOW or WM_WINDOWPOSCHANGED, not a show.
    NotShown,
    /// Windows showed the main window: queue the check.
    Shown,
}

/// Whether the WINDOWPOS behind a WM_WINDOWPOSCHANGED is read (it is read only then).
pub fn reads_window_pos(message: u32, lparam: i64) -> bool {
    message == WM_WINDOWPOSCHANGED && lparam != 0
}

/// The filter's decision. `pos_flags` is the WINDOWPOS flags when
/// [`reads_window_pos`] says it was read, else ignored.
pub fn filter(
    main_hwnd: u64,
    message_address: u64,
    hwnd: u64,
    message: u32,
    wparam: u64,
    lparam: i64,
    pos_flags: u32,
) -> FilterSeen {
    if main_hwnd == 0 || message_address == 0 || hwnd != main_hwnd {
        return FilterSeen::Ignored;
    }
    let shown = if message == WM_SHOWWINDOW {
        wparam != 0
    } else if reads_window_pos(message, lparam) {
        pos_flags & SWP_SHOWWINDOW != 0
    } else {
        return FilterSeen::Ignored;
    };
    if shown {
        FilterSeen::Shown
    } else {
        FilterSeen::NotShown
    }
}

/// "off", "on" or "dimmed" from a GUID_CONSOLE_DISPLAY_STATE report's first data byte;
/// `None` for another setting (or no setting).
pub fn display_state(data: Option<u8>) -> Option<&'static str> {
    match data? {
        0 => Some("off"),
        2 => Some("dimmed"),
        _ => Some("on"),
    }
}

/// The trace record of a WM_POWERBROADCAST (records only, 01 S176); `display` is the
/// display report's first data byte when the message carries one.
pub fn power_note(wparam: u64, display: Option<u8>) -> Option<String> {
    match wparam {
        PBT_POWERSETTINGCHANGE => display_state(display).map(|s| format!("displays {s}")),
        PBT_APMSUSPEND => Some("sleeping".to_owned()),
        PBT_APMRESUMEAUTOMATIC => Some("resumed".to_owned()),
        _ => None,
    }
}

/// The warning when Windows refuses the display power reports (once per program start).
pub fn display_notify_warning(error: u32) -> String {
    format!(
        "display power report registration failed (Windows error {error}); the displays \
         off/on lines are missing until the next start"
    )
}

/// Whether a visibility is remembered as the one to show again.
pub fn remembered(mode: i32) -> bool {
    matches!(mode, WINDOWED | MAXIMIZED | FULL_SCREEN)
}

/// What the one tray decision sees (D-01-TRAY-TRUTH).
#[derive(Debug, Clone)]
pub struct SyncState {
    /// Windows shows the window (Qt's own state off Windows).
    pub shown: bool,
    /// Qt does not have it hidden.
    pub qt_shown: bool,
    pub icon_present: bool,
    pub trayed: bool,
    pub hide_asked: bool,
    /// Why it is about to change ("" when nothing said), and the caller's reason.
    pub cause: String,
    pub reason: String,
}

/// The decision; the flow clears the cause and the hide request except for `NativeShown`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SyncStep {
    /// Windows shows it while Qt has it hidden: the adoption check, nothing cleared.
    NativeShown,
    Enter(String),
    Leave(String),
    /// Gremlin asked for a hide, but the window is shown again.
    Skipped,
    Nothing,
}

pub fn sync(s: &SyncState) -> SyncStep {
    if s.shown && !s.qt_shown {
        return SyncStep::NativeShown;
    }
    let cause = if s.cause.is_empty() {
        s.reason.clone()
    } else {
        s.cause.clone()
    };
    let want = s.icon_present && !s.shown;
    if want && !s.trayed {
        SyncStep::Enter(cause)
    } else if !want && s.trayed {
        SyncStep::Leave(cause)
    } else if s.hide_asked && s.shown && !s.trayed {
        SyncStep::Skipped
    } else {
        SyncStep::Nothing
    }
}

pub fn entered_note(cause: &str) -> String {
    format!("tray: entered ({cause})")
}

pub fn enter_failed_warning(cause: &str) -> String {
    format!("hiding to the tray failed ({cause}): its pages stay loaded")
}

pub fn left_note(cause: &str) -> String {
    format!("tray: left ({cause})")
}

pub fn leave_failed_warning(cause: &str) -> String {
    format!("leaving the tray failed ({cause}): its pages did not load")
}

pub const SKIPPED_NOTE: &str = "tray: enter skipped (window visible)";

/// Whether the queued adoption brings Qt in line (Windows shows it, Qt has it hidden).
#[cfg(test)]
pub fn adopts(shown: bool, qt_shown: bool) -> bool {
    shown && !qt_shown
}

pub const ADOPT_WARNING: &str =
    "shown by Windows while hidden to the tray; showing it and loading its pages";
pub const ADOPT_CAUSE: &str = "Windows showed it";

/// The visibility the adoption sets.
pub fn adopt_visibility(minimized: bool, last_mode: i32) -> i32 {
    if minimized {
        MINIMIZED
    } else {
        last_mode
    }
}

/// The visibility to show again for a main window the tray is given hidden (made hidden and
/// placed at the start, 01 S79; `--start-minimized` with Minimize to tray leaves it hidden, S194):
/// maximized when it was placed maximized.
pub fn placed_mode(maximized: bool) -> i32 {
    if maximized {
        MAXIMIZED
    } else {
        WINDOWED
    }
}

/// The Start with Windows click, from the entry's state ("on", "off", "off_in_windows").
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StartAction {
    OpenSettings,
    Set(bool),
}

pub fn start_action(state: &str) -> StartAction {
    if state == "off_in_windows" {
        StartAction::OpenSettings
    } else {
        StartAction::Set(state != "on")
    }
}

pub const START_READ_FAILED: &str = "Tray: reading the start-with-Windows entry failed";
pub const START_OPENING_SETTINGS: &str =
    "Tray: Start with Windows is off in Windows, opening settings";
pub const START_SETTINGS_FAILED: &str = "Tray: could not open Windows Startup Apps settings";
pub const START_NOT_APPLIED: &str = "Tray: Start with Windows change was not applied";
pub const START_TOGGLE_FAILED: &str = "Tray: Start with Windows toggle failed";

pub fn start_set_line(on: bool) -> String {
    format!("Tray: Start with Windows {}", if on { "on" } else { "off" })
}

pub fn ssm_trace_line(on: bool) -> String {
    format!("Tray: Screen Saver Mode {}", if on { "on" } else { "off" })
}

pub const SSM_TOGGLE_FAILED: &str = "Tray: Screen Saver Mode toggle failed";
pub const DISPLAYS_OFF_LINE: &str = "Tray: turn displays off now";
pub const DISPLAYS_OFF_FAILED: &str = "Tray: turn displays off now failed";

pub fn create_failed_warning(strerror: &str) -> String {
    format!("Failed to create the system tray icon: {strerror}")
}

pub const ADD_FAILED_WARNING: &str = "Failed to add the system tray icon";

/// The causes the flow names.
pub const CAUSE_X: &str = "X";
pub const CAUSE_MINIMIZE: &str = "minimize";
pub const CAUSE_TRAY_MENU: &str = "tray menu";
pub const CAUSE_TRAY_CLICK: &str = "tray click";
pub const CAUSE_QUIT: &str = "quit";
pub const REASON_VISIBILITY: &str = "visibility";
pub const REASON_EXPOSE: &str = "expose";
/// The tool tip the icon shows: the program's name, or while the update window waits "Your files
/// need updating." (01 S264).
pub fn tip(update_waiting: bool) -> &'static str {
    if update_waiting {
        UPDATE_TIP
    } else {
        PROGRAM
    }
}

/// Shell_NotifyIcon's NIF_TIP: the notify call sets the icon's tool tip.
pub const NIF_TIP: u64 = 0x0004;

/// `test.read_tray` (13 S46): the tray icon's state from what a tray made without its
/// Windows icon recorded (`system_tray_calls`): shown (`icon_present`), the tool tip of the
/// last add or modify that set one (NIF_TIP), and the menu last shown (separators left out), each entry's text,
/// enabled and checked.
pub fn read_state(calls: &serde_json::Value, shown: bool, trayed: bool) -> serde_json::Value {
    use serde_json::{json, Value};
    let list = calls.as_array().cloned().unwrap_or_default();
    let tooltip = list
        .iter()
        .rev()
        .find(|c| {
            c["call"] == "notify"
                && (c["op"] == "add" || c["op"] == "modify")
                && c["flags"].as_u64().is_some_and(|f| f & NIF_TIP != 0)
        })
        .and_then(|c| c["tip"].as_str())
        .unwrap_or("")
        .to_owned();
    let menu: Vec<Value> = list
        .iter()
        .rev()
        .find(|c| c["call"] == "menu")
        .and_then(|c| c["items"].as_array().cloned())
        .unwrap_or_default()
        .iter()
        .filter_map(|entry| {
            let flags = entry.get(0)?.as_u64()? as u32;
            if flags & MF_SEPARATOR != 0 {
                return None;
            }
            Some(json!({
                "text": entry.get(2)?.as_str()?,
                "enabled": flags & MF_GRAYED == 0,
                "checked": flags & MF_CHECKED != 0,
            }))
        })
        .collect();
    json!({"shown": shown, "trayed": trayed, "tooltip": tooltip, "menu": menu})
}
