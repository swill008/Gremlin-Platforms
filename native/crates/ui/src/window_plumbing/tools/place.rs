// SPDX-License-Identifier: GPL-3.0-only

//! The control API's window placement calls (13 S142; setting 40 a): `window.move`,
//! `window.state` and `screens.list`. The rules are here, Qt-free, over a [`PlaceSeam`]: they place
//! only the program's own windows, keep a moved window inside a screen's area, refuse `hidden` for
//! the main window (nothing would be left to bring it back) and answer every screen with the
//! windows on it. The Qt half is the seam's program implementation (given by the program's
//! wiring); tests give a fake with named screens. The shell side (`confirm` outside test mode, the
//! log line, the registration) is `app/src/shell/window_place_calls.rs`.

use gremlin_core::pytext;
use serde_json::{json, Value};

use super::{bad, err, Done, WinInfo};
use crate::window_plumbing::windows as cw;
use crate::window_plumbing::windows::CallError;

/// The placement calls' names.
pub const PLACE_CALLS: [&str; 3] = ["window.move", "window.state", "screens.list"];

/// The states `window.state` takes, in the order the call lists them.
pub const STATES: [&str; 4] = ["normal", "minimized", "maximized", "hidden"];

/// Why the main window cannot be hidden (the sentence of the refusal).
pub const MAIN_HIDDEN_REFUSAL: &str = "The main window can't be hidden: nothing would be left on \
screen to bring it back. Use tray.set to send it to the tray, or the state minimized.";

/// One screen: its work area in desktop pixels, device pixel ratio, refresh rate (Hz, 0 when
/// unknown) and whether it is the primary one.
#[derive(Clone, Debug, PartialEq)]
pub struct Screen {
    pub name: String,
    pub x: i64,
    pub y: i64,
    pub width: i64,
    pub height: i64,
    pub scale: f64,
    pub refresh: f64,
    pub primary: bool,
}

/// A window's state as `window.state` names it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum State {
    Normal,
    Minimized,
    Maximized,
    Hidden,
}

impl State {
    pub fn name(self) -> &'static str {
        match self {
            State::Normal => "normal",
            State::Minimized => "minimized",
            State::Maximized => "maximized",
            State::Hidden => "hidden",
        }
    }

    pub fn from_name(name: &str) -> Option<State> {
        match name {
            "normal" => Some(State::Normal),
            "minimized" => Some(State::Minimized),
            "maximized" => Some(State::Maximized),
            "hidden" => Some(State::Hidden),
            _ => None,
        }
    }

    /// The code the Qt half takes: 0 hidden, 1 normal, 2 minimized, 3 maximized.
    pub fn code(self) -> i32 {
        match self {
            State::Hidden => 0,
            State::Normal => 1,
            State::Minimized => 2,
            State::Maximized => 3,
        }
    }
}

/// What the placement calls need from Qt (main thread only).
pub trait PlaceSeam: Send + Sync {
    /// The program's windows (the same list `window.list` answers).
    fn windows(&self) -> Vec<WinInfo>;
    /// The screens, primary or not, in the window system's order.
    fn screens(&self) -> Vec<Screen>;
    /// (x, y, width, height) of the window in desktop pixels; None when it is gone.
    fn geometry(&self, window: usize) -> Option<(i64, i64, i64, i64)>;
    /// Moves the window's top-left corner; false when the window is gone.
    fn move_to(&self, window: usize, x: i64, y: i64) -> bool;
    /// Puts the window in `state` (`hidden` hides it, `normal` shows it again); false when the
    /// window is gone.
    fn set_state(&self, window: usize, state: State) -> bool;
}

/// Runs placement call `name` with `args` (a JSON object); `program` is the program's title
/// (windows may be named by their title bar text).
pub fn call(
    seam: &dyn PlaceSeam,
    name: &str,
    args: &Value,
    program: &str,
) -> Result<Done, CallError> {
    match name {
        "window.move" => move_call(seam, args, program),
        "window.state" => state_call(seam, args, program),
        "screens.list" => Ok(Done {
            result: screens_value(seam),
            log: None,
        }),
        _ => Err(err(
            format!("No call called {}.", cw::q(name)),
            "unknown_call",
        )),
    }
}

fn find(
    seam: &dyn PlaceSeam,
    args: &Value,
    call: &str,
    program: &str,
) -> Result<WinInfo, CallError> {
    let wanted = match args.get("window") {
        Some(Value::String(s)) if !pytext::strip(s).is_empty() => s,
        _ => return Err(bad(format!("{call} needs window."))),
    };
    let all = seam.windows();
    let wins: Vec<cw::Win> = all
        .iter()
        .enumerate()
        .map(|(i, w)| cw::Win {
            id: i,
            title: w.title.clone(),
            visible: w.visible,
        })
        .collect();
    let i = cw::find_window(&cw::titled(wins), wanted, program)?;
    Ok(all[i].clone())
}

fn gone(win: &WinInfo) -> CallError {
    err(
        format!("{} closed before the call.", cw::q(&win.title)),
        "not_found",
    )
}

fn no_screens() -> CallError {
    err(
        "The program has no screens to place a window on.".to_owned(),
        "not_ready",
    )
}

/// The area of the overlap of two rectangles (x, y, width, height).
fn overlap(a: (i64, i64, i64, i64), b: (i64, i64, i64, i64)) -> i64 {
    let w = (a.0 + a.2).min(b.0 + b.2) - a.0.max(b.0);
    let h = (a.1 + a.3).min(b.1 + b.3) - a.1.max(b.1);
    if w > 0 && h > 0 {
        w * h
    } else {
        0
    }
}

fn area(s: &Screen) -> (i64, i64, i64, i64) {
    (s.x, s.y, s.width, s.height)
}

/// The screen a rectangle belongs to: the one it overlaps most, else the one whose centre is
/// nearest to the rectangle's centre. `screens` is not empty.
fn screen_of(screens: &[Screen], rect: (i64, i64, i64, i64)) -> usize {
    let best = screens
        .iter()
        .enumerate()
        .map(|(i, s)| (overlap(rect, area(s)), i))
        .max_by_key(|(o, i)| (*o, std::cmp::Reverse(*i)))
        .unwrap_or((0, 0));
    if best.0 > 0 {
        return best.1;
    }
    let (cx, cy) = (rect.0 + rect.2 / 2, rect.1 + rect.3 / 2);
    screens
        .iter()
        .enumerate()
        .min_by_key(|(_, s)| {
            let (dx, dy) = (s.x + s.width / 2 - cx, s.y + s.height / 2 - cy);
            (dx * dx + dy * dy, !s.primary)
        })
        .map_or(0, |(i, _)| i)
}

/// `x` moved so a window `size` wide lies inside `[low, low + room]` (at the low edge when it is
/// larger than the room).
fn keep_inside(pos: i64, size: i64, low: i64, room: i64) -> i64 {
    if size >= room {
        low
    } else {
        pos.clamp(low, low + room - size)
    }
}

fn int_arg(args: &Value, key: &str) -> Result<Option<i64>, CallError> {
    match args.get(key) {
        None | Some(Value::Null) => Ok(None),
        Some(v) => v
            .as_i64()
            .map(Some)
            .ok_or_else(|| bad(format!("window.move: {key} must be a whole number."))),
    }
}

/// `window.move {window, x, y | screen}`.
fn move_call(seam: &dyn PlaceSeam, args: &Value, program: &str) -> Result<Done, CallError> {
    let (x, y) = (int_arg(args, "x")?, int_arg(args, "y")?);
    let named = match args.get("screen") {
        None | Some(Value::Null) => None,
        Some(Value::String(s)) if !pytext::strip(s).is_empty() => Some(s.as_str()),
        Some(_) => {
            return Err(bad(
                "window.move: screen must be a screen's name.".to_owned()
            ))
        }
    };
    if x.is_some() != y.is_some() {
        return Err(bad("window.move needs both x and y.".to_owned()));
    }
    if x.is_some() == named.is_some() {
        return Err(bad(
            "window.move needs x and y, or screen: one form, not both and not neither.".to_owned(),
        ));
    }
    let win = find(seam, args, "window.move", program)?;
    let screens = seam.screens();
    if screens.is_empty() {
        return Err(no_screens());
    }
    let (_, _, w, h) = seam.geometry(win.ptr).ok_or_else(|| gone(&win))?;
    let (want_x, want_y, on) = match (x, y, named) {
        (Some(x), Some(y), _) => (x, y, screen_of(&screens, (x, y, w, h))),
        (_, _, Some(name)) => {
            let want = pytext::casefold(pytext::strip(name));
            let Some(i) = screens
                .iter()
                .position(|s| pytext::casefold(pytext::strip(&s.name)) == want)
            else {
                let names: Vec<&str> = screens.iter().map(|s| s.name.as_str()).collect();
                return Err(err(
                    format!(
                        "No screen called {}; the screens are {}.",
                        cw::q(name),
                        names.join(", ")
                    ),
                    "not_found",
                ));
            };
            let s = &screens[i];
            (s.x + (s.width - w) / 2, s.y + (s.height - h) / 2, i)
        }
        _ => return Err(bad("window.move needs x and y, or screen.".to_owned())),
    };
    let s = &screens[on];
    let (to_x, to_y) = (
        keep_inside(want_x, w, s.x, s.width),
        keep_inside(want_y, h, s.y, s.height),
    );
    if !seam.move_to(win.ptr, to_x, to_y) {
        return Err(gone(&win));
    }
    // Where it is now (the window system may adjust the frame).
    let (now_x, now_y, nw, nh) = seam.geometry(win.ptr).unwrap_or((to_x, to_y, w, h));
    let shown = &screens[screen_of(&screens, (now_x, now_y, nw, nh))].name;
    let log = format!("Moved {} to {now_x}, {now_y} on {shown}", cw::q(&win.title));
    Ok(Done {
        result: json!({"window": win.title, "x": now_x, "y": now_y, "screen": shown}),
        log: Some(log),
    })
}

/// `window.state {window, state}`.
fn state_call(seam: &dyn PlaceSeam, args: &Value, program: &str) -> Result<Done, CallError> {
    let state = args
        .get("state")
        .and_then(Value::as_str)
        .and_then(State::from_name)
        .ok_or_else(|| {
            bad(format!(
                "window.state needs state: one of {}.",
                STATES.join(", ")
            ))
        })?;
    let win = find(seam, args, "window.state", program)?;
    if state == State::Hidden && win.main {
        return Err(err(MAIN_HIDDEN_REFUSAL.to_owned(), "refused"));
    }
    if !seam.set_state(win.ptr, state) {
        return Err(gone(&win));
    }
    let log = format!("Set {} to {}", cw::q(&win.title), state.name());
    Ok(Done {
        result: json!({"window": win.title, "state": state.name()}),
        log: Some(log),
    })
}

/// `screens.list`'s answer, which is also the facts owner's `screens` section: every screen
/// with the titles of the shown windows whose largest part lies on it.
pub fn screens_value(seam: &dyn PlaceSeam) -> Value {
    let screens = seam.screens();
    let mut on: Vec<Vec<String>> = vec![Vec::new(); screens.len()];
    if !screens.is_empty() {
        for win in seam.windows().iter().filter(|w| w.visible) {
            if pytext::strip(&win.title).is_empty() {
                continue;
            }
            if let Some(rect) = seam.geometry(win.ptr) {
                on[screen_of(&screens, rect)].push(win.title.clone());
            }
        }
    }
    let rows: Vec<Value> = screens
        .iter()
        .zip(on)
        .map(|(s, windows)| {
            json!({
                "name": s.name, "x": s.x, "y": s.y, "width": s.width, "height": s.height,
                "scale": s.scale, "refresh": s.refresh, "primary": s.primary,
                "windows": windows,
            })
        })
        .collect();
    json!({ "screens": rows })
}

#[cfg(test)]
mod tests;
