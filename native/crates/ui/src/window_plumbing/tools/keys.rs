// SPDX-License-Identifier: GPL-3.0-only

//! Key names for `window.key` ([`KeyPress`], `parse_keys`), the click and drag target ([`Target`])
//! and the point and button helpers.

use gremlin_core::pytext;
use serde_json::Value;

use super::{bad, MAX_KEYS};
use crate::window_plumbing::windows as cw;
use crate::window_plumbing::windows::CallError;

/// One key of `window.key`: the name as sent, Qt's key code, modifier bits and text.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct KeyPress {
    pub name: String,
    pub key: i32,
    pub modifiers: i32,
    pub text: String,
}

pub const SHIFT: i32 = 0x0200_0000;
pub const CTRL: i32 = 0x0400_0000;
pub const ALT: i32 = 0x0800_0000;
pub const META: i32 = 0x1000_0000;
const KEY_TAB: i32 = 0x0100_0001;
const KEY_BACKTAB: i32 = 0x0100_0002;

/// A named key: (Qt key code, its text, its shown name).
fn named_key(low: &str) -> Option<(i32, &'static str, &'static str)> {
    Some(match low {
        "enter" | "return" => (0x0100_0004, "\r", "Enter"),
        "esc" | "escape" => (0x0100_0000, "\u{1b}", "Esc"),
        "tab" => (KEY_TAB, "\t", "Tab"),
        "backspace" => (0x0100_0003, "\u{8}", "Backspace"),
        "delete" | "del" => (0x0100_0007, "\u{7f}", "Delete"),
        "insert" => (0x0100_0006, "", "Insert"),
        "space" => (0x20, " ", "Space"),
        "up" => (0x0100_0013, "", "Up"),
        "down" => (0x0100_0015, "", "Down"),
        "left" => (0x0100_0012, "", "Left"),
        "right" => (0x0100_0014, "", "Right"),
        "home" => (0x0100_0010, "", "Home"),
        "end" => (0x0100_0011, "", "End"),
        "pageup" => (0x0100_0016, "", "PageUp"),
        "pagedown" => (0x0100_0017, "", "PageDown"),
        "menu" => (0x0100_0055, "", "Menu"),
        _ => return None,
    })
}

fn function_key(low: &str) -> Option<i32> {
    let n: i32 = low.strip_prefix('f')?.parse().ok()?;
    (1..=12).contains(&n).then_some(0x0100_002F + n)
}

fn one_key(word: &str) -> Result<KeyPress, CallError> {
    let unknown = || bad(format!("No key called {}.", cw::q(word)));
    // "+" alone, or ending a combination ("Ctrl++"), is the plus key.
    let (mods_part, key_part) = if word == "+" {
        ("", "+")
    } else if let Some(stripped) = word.strip_suffix("++") {
        (stripped, "+")
    } else {
        match word.rsplit_once('+') {
            Some((m, k)) => (m, k),
            None => ("", word),
        }
    };
    if key_part.is_empty() {
        return Err(unknown());
    }
    let mut modifiers = 0;
    let mut shown: Vec<&str> = Vec::new();
    if !mods_part.is_empty() {
        for m in mods_part.split('+') {
            let (bit, name) = match m.to_ascii_lowercase().as_str() {
                "ctrl" | "control" => (CTRL, "Ctrl"),
                "shift" => (SHIFT, "Shift"),
                "alt" => (ALT, "Alt"),
                "meta" | "win" => (META, "Meta"),
                _ => return Err(unknown()),
            };
            modifiers |= bit;
            shown.push(name);
        }
    }
    let low = key_part.to_ascii_lowercase();
    let mut chars = key_part.chars();
    let (mut key, mut text, name) = if let (Some(c), None) = (chars.next(), chars.next()) {
        // One character: Qt's key is the upper-case letter; Shift for an upper-case one.
        let upper: Vec<char> = c.to_uppercase().collect();
        let code = if upper.len() == 1 { upper[0] } else { c };
        // A lone upper-case letter is typed with Shift ("A"); with modifiers given, the
        // letter names the key ("Ctrl+F").
        if c.is_uppercase() && mods_part.is_empty() {
            modifiers |= SHIFT;
        }
        (code as i32, c.to_string(), c.to_string())
    } else if let Some((code, text, name)) = named_key(&low) {
        (code, text.to_owned(), name.to_owned())
    } else if let Some(code) = function_key(&low) {
        (code, String::new(), key_part.to_ascii_uppercase())
    } else {
        return Err(unknown());
    };
    // Shift+Tab is Backtab, as the PC's keyboard sends it.
    if key == KEY_TAB && modifiers & SHIFT != 0 {
        key = KEY_BACKTAB;
        text.clear();
    }
    // A shortcut's character isn't typed.
    if modifiers & (CTRL | ALT | META) != 0 {
        text.clear();
    }
    shown.push(&name);
    Ok(KeyPress {
        name: shown.join("+"),
        key,
        modifiers,
        text,
    })
}

/// `keys` (S39): key names separated by spaces, each with modifiers joined by "+".
pub fn parse_keys(keys: &str) -> Result<Vec<KeyPress>, CallError> {
    let words: Vec<&str> = keys
        .split(pytext::is_space)
        .filter(|w| !w.is_empty())
        .collect();
    if words.is_empty() {
        return Err(bad("window.key needs keys.".into()));
    }
    if words.len() > MAX_KEYS {
        return Err(bad(format!("window.key takes at most {MAX_KEYS} keys.")));
    }
    words.into_iter().map(one_key).collect()
}

// ---- Points and items --------------------------------------------------------------------------

/// Where a click or drag lands: an item's name or a point in the window.
#[derive(Clone, Debug, PartialEq)]
pub enum Target {
    Point(f64, f64),
    Name(String),
}

/// `at`, `from` or `to` (S40, S41): a name or [x, y].
pub fn target_of(v: &Value, call: &str, arg: &str) -> Result<Target, CallError> {
    let wrong = || {
        bad(format!(
            "{call} {arg} is an item's name or a point [x, y] in the window."
        ))
    };
    match v {
        Value::Null => Err(bad(format!("{call} needs {arg}."))),
        Value::String(s) if !pytext::strip(s).is_empty() => Ok(Target::Name(s.clone())),
        Value::Array(a) if a.len() == 2 => match (a[0].as_f64(), a[1].as_f64()) {
            (Some(x), Some(y)) if x.is_finite() && y.is_finite() => Ok(Target::Point(x, y)),
            _ => Err(wrong()),
        },
        _ => Err(wrong()),
    }
}

pub(super) fn button_bit(v: &Value) -> Result<i32, CallError> {
    match v {
        Value::Null => Ok(1),
        Value::String(s) => match s.to_ascii_lowercase().as_str() {
            "left" => Ok(1),
            "right" => Ok(2),
            "middle" => Ok(4),
            _ => Err(bad(format!(
                "No button {}; use left, right or middle.",
                cw::q(s)
            ))),
        },
        _ => Err(bad("button is left, right or middle.".into())),
    }
}

pub(super) fn point_text(x: f64, y: f64) -> String {
    format!("{},{}", fmt_num(x), fmt_num(y))
}

pub(super) fn fmt_num(n: f64) -> String {
    if n.fract() == 0.0 && n.abs() < 1e15 {
        format!("{}", n as i64)
    } else {
        format!("{n}")
    }
}
