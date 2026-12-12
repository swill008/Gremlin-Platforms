// SPDX-License-Identifier: GPL-3.0-only

//! Window tracing rules (01 S175-S178, D-01-WINDOW-TRACE; moved from
//! `gremlin/ui/window_trace.py`): the texts of the main window's lines, the Save Window State
//! block, the one-line-a-second gate for active changes and whether a page line is a tray
//! event. No Qt: the window's state comes in as a [`WindowRead`]; the taps are C++
//! (`src/window_plumbing.cpp`), the object is `WindowTrace` (`src/window_plumbing_python.rs`).

/// Moves settle this long before their one line.
pub const SETTLE_MS: i32 = 500;
/// At most one active line this often (seconds).
pub const ACTIVE_GAP_S: f64 = 1.0;
/// A page line is a tray event this long after the page's trayed flag changed (seconds).
pub const TRAY_PAGE_S: f64 = 3.0;
pub const MAIN: &str = "Main window";

/// Python's `round(x)` to an integer: halves to even.
pub fn py_round(x: f64) -> i64 {
    let r = x.round();
    if (x - x.trunc()).abs() == 0.5 {
        let t = x.trunc();
        // trunc toward zero; the even neighbour of the two.
        let other = t + x.signum();
        return if (t as i64) % 2 == 0 {
            t as i64
        } else {
            other as i64
        };
    }
    r as i64
}

/// `QWindow::Visibility` as the lines name it (`_VISIBILITY`); None for another value.
pub fn visibility_text(value: i32) -> Option<&'static str> {
    Some(match value {
        0 => "hidden",
        1 => "shown (automatic)",
        2 => "shown (Windowed)",
        3 => "minimized",
        4 => "maximized",
        5 => "full screen",
        _ => return None,
    })
}

/// `Qt::WindowState` flags as the lines name them (`_state_name`).
pub fn state_name(flags: i32) -> &'static str {
    if flags & 0x4 != 0 {
        "full screen"
    } else if flags & 0x1 != 0 {
        "minimized"
    } else if flags & 0x2 != 0 {
        "maximized"
    } else {
        "normal"
    }
}

/// A screen as the lines name it: "DISPLAY1 (150%)", "none" without one.
pub fn screen_text(screen: Option<(&str, f64)>) -> String {
    match screen {
        None => "none".to_owned(),
        Some((name, ratio)) => format!("{name} ({}%)", py_round(ratio * 100.0)),
    }
}

/// "DISPLAY1 2560x1440 at 0,0" (`_screen_place`).
pub fn screen_place(name: &str, w: i32, h: i32, x: i32, y: i32) -> String {
    format!("{name} {w}x{h} at {x},{y}")
}

/// `_yes`: "unknown", "yes" or "no".
pub fn yes(value: Option<bool>) -> &'static str {
    match value {
        None => "unknown",
        Some(true) => "yes",
        Some(false) => "no",
    }
}

/// What the taps read from the main window at one moment.
#[derive(Clone, Debug, PartialEq)]
pub struct WindowRead {
    pub visible: bool,
    pub visibility: i32,
    pub state: i32,
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
    /// The window's screen: (name, device pixel ratio).
    pub screen: Option<(String, f64)>,
    pub active: bool,
    /// The page's `trayed` flag; None when it has none.
    pub trayed: Option<bool>,
}

impl WindowRead {
    pub fn visibility_text(&self) -> &'static str {
        visibility_text(self.visibility).unwrap_or("?")
    }

    pub fn screen_text(&self) -> String {
        screen_text(self.screen.as_ref().map(|(n, r)| (n.as_str(), *r)))
    }

    pub fn place(&self) -> String {
        format!("{},{} {}x{}", self.x, self.y, self.w, self.h)
    }

    /// The "moved to" line.
    pub fn moved_line(&self) -> String {
        format!("moved to {} on {}", self.place(), self.screen_text())
    }
}

/// The values `_remember_all` stores (in its order), `at` excluded.
pub fn remembered(win: &WindowRead) -> Vec<(&'static str, RememberValue)> {
    vec![
        ("visible", RememberValue::Bool(Some(win.visible))),
        (
            "visibility",
            RememberValue::Text(win.visibility_text().to_owned()),
        ),
        (
            "state",
            RememberValue::Text(state_name(win.state).to_owned()),
        ),
        ("place", RememberValue::Text(win.place())),
        ("screen", RememberValue::Text(win.screen_text())),
        ("active", RememberValue::Bool(Some(win.active))),
        ("page_trayed", RememberValue::Bool(win.trayed)),
    ]
}

/// A remembered value: a bool (None for Python's None) or a text.
#[derive(Clone, Debug, PartialEq)]
pub enum RememberValue {
    Bool(Option<bool>),
    Text(String),
}

/// Whether a page's report is a tray event, kept in the recent events (`page`).
pub fn page_is_tray_event(
    what: &str,
    since_trayed_s: f64,
    window: Option<&WindowRead>,
    noted_page_trayed: Option<bool>,
) -> bool {
    what == "failed to load"
        || since_trayed_s < TRAY_PAGE_S
        || window.is_some_and(|w| !w.visible)
        || window.is_some_and(|w| w.trayed != noted_page_trayed)
}

/// The one-line-a-second gate of the active lines (`_active_changed`, `_active_line`).
#[derive(Clone, Debug, PartialEq)]
pub struct ActiveGate {
    pub line_at: f64,
    pub between: i64,
}

impl Default for ActiveGate {
    fn default() -> Self {
        Self {
            line_at: -1e9,
            between: 0,
        }
    }
}

/// What an active change asks for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ActiveStep {
    /// Write the line now.
    LineNow,
    /// Start the gap timer with this many milliseconds.
    StartTimer(i64),
    /// The timer runs already.
    Wait,
}

impl ActiveGate {
    /// One change at `now` (seconds); `timer_active`: the gap timer runs.
    pub fn changed(&mut self, now: f64, timer_active: bool) -> ActiveStep {
        let wait = self.line_at + ACTIVE_GAP_S - now;
        if wait <= 0.0 && !timer_active {
            return ActiveStep::LineNow;
        }
        self.between += 1;
        if timer_active {
            ActiveStep::Wait
        } else {
            ActiveStep::StartTimer(py_round(wait * 1000.0).max(0))
        }
    }

    /// The line at `now`: "active"/"inactive", with how many changes came between.
    pub fn line(&mut self, now: f64, active: bool) -> String {
        let between = self.between;
        self.between = 0;
        self.line_at = now;
        let mut text = if active { "active" } else { "inactive" }.to_owned();
        if between > 1 {
            text.push_str(&format!(" ({} changes between)", between - 1));
        }
        text
    }
}

/// Everything the Save Window State block shows besides the window.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct StateInputs {
    /// The tray's own flag (`window_state.tray_says`).
    pub tray_says: Option<bool>,
    /// The pages' last reports, in the order first reported.
    pub pages: Vec<(String, String)>,
    /// `uiState.currentRoom` / `currentTab` as text; "?" when unreadable.
    pub room: String,
    pub tab: String,
    pub displays: Option<String>,
    pub displays_at: String,
    pub power: Option<String>,
    pub power_at: String,
    pub screen_saver: String,
    pub recent: Vec<String>,
    pub recent_max: i64,
}

/// The Save Window State block (S178, `state_text`). `window`: None when the trace is not
/// installed.
pub fn state_text(window: Option<&WindowRead>, inputs: &StateInputs) -> String {
    let mut lines = vec!["Window state (asked for):".to_owned()];
    let page_trayed = match window {
        None => {
            lines.push("  window: not known (window trace not installed)".to_owned());
            None
        }
        Some(win) => {
            lines.push(format!(
                "  window: visible {}, visibility {}, state {}, {}, screen {}, active {}",
                yes(Some(win.visible)),
                win.visibility_text(),
                state_name(win.state),
                win.place(),
                win.screen_text(),
                yes(Some(win.active)),
            ));
            win.trayed
        }
    };
    let tray = inputs.tray_says;
    let differ = tray.is_some() && page_trayed.is_some() && tray != page_trayed;
    let page = if differ {
        yes(page_trayed).to_uppercase()
    } else {
        yes(page_trayed).to_owned()
    };
    lines.push(format!(
        "  tray: tray says hidden-to-tray {}, page says trayed {}{}",
        yes(tray),
        page,
        if differ { "  <-- differ" } else { "" }
    ));
    let join = |want_loaded: bool| {
        let names: Vec<&str> = inputs
            .pages
            .iter()
            .filter(|(_, w)| (w == "loaded") == want_loaded)
            .map(|(n, _)| n.as_str())
            .collect();
        if names.is_empty() {
            "none".to_owned()
        } else {
            names.join(", ")
        }
    };
    lines.push(format!(
        "  pages: room {}, tab {}; loaded: {}; unloaded or failed: {}",
        inputs.room,
        inputs.tab,
        join(true),
        join(false)
    ));
    let displays = match &inputs.displays {
        Some(d) if !d.is_empty() => format!("{d} (last report {})", inputs.displays_at),
        _ => "no report this session".to_owned(),
    };
    let power = match &inputs.power {
        Some(p) if !p.is_empty() => format!("{p} at {}", inputs.power_at),
        _ => "none this session".to_owned(),
    };
    lines.push(format!(
        "  displays: {displays}, last sleep/resume: {power}"
    ));
    lines.push(format!("  Screen Saver Mode: {}", inputs.screen_saver));
    push_recent(&mut lines, inputs);
    lines.join("\n")
}

/// The Save Window State block when reading the window raised (Python's
/// `except Exception as exc` around the window, tray, pages, displays and Screen Saver Mode
/// lines): the header, the error, then the recent events.
pub fn state_text_unreadable(error_class: &str, error: &str, inputs: &StateInputs) -> String {
    let mut lines = vec![
        "Window state (asked for):".to_owned(),
        format!("  (could not read all of it: {error_class}: {error})"),
    ];
    push_recent(&mut lines, inputs);
    lines.join("\n")
}

fn push_recent(lines: &mut Vec<String>, inputs: &StateInputs) {
    lines.push(format!(
        "  Recent window events (last {}):",
        inputs.recent_max
    ));
    if inputs.recent.is_empty() {
        lines.push("    (none)".to_owned());
    } else {
        lines.extend(inputs.recent.iter().map(|l| format!("    {l}")));
    }
}
