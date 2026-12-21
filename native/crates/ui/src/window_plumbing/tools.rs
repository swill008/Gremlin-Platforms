// SPDX-License-Identifier: GPL-3.0-only

//! The control API's window tools for the screen tests (13 S38-S45, D-RUST-J-WINDOW-TOOLS):
//! `window.key`, `window.click`, `window.drag`, `window.resize`, `window.set`, the details of
//! `window.read` and `test.clipboard`. The rules (naming and picking items, key names,
//! points, answers, error texts and log lines) are here, Qt-free, over a [`Seam`]; the Qt
//! half is `gremlin_ui_shim::window_tools_ffi` (`ui_shim/src/window_tools.cpp`), reached by
//! [`qt::QtSeam`]. The program calls [`call`] with its windows. Names and errors follow `windows.rs` (13 S25, S27).

use std::collections::VecDeque;
use std::sync::Mutex;

use gremlin_core::pytext;
use serde_json::{json, Map, Value};

use super::windows::{self as cw, CallError, Item, Kind};

/// Class bits beyond [`cw::class`], as `ui_shim/src/window_tools.cpp` sets them.
pub mod class {
    pub const COMBO_BOX: u32 = 128; // QQuickComboBox
    pub const SLIDER: u32 = 256; // QQuickSlider
    pub const TAB_BAR: u32 = 512; // QQuickTabBar
    pub const POPUP: u32 = 1024; // QQuickPopupItem (a Popup's or Menu's item)
    pub const FLICKABLE: u32 = 2048; // QQuickFlickable (a Flickable, ListView, GridView)
    pub const RANGE_SLIDER: u32 = 4096; // QQuickRangeSlider (two handles)
}

/// At most this many keys in one `window.key`.
pub const MAX_KEYS: usize = 50;
/// The steps of a drag between its press and its release.
pub const DRAG_STEPS: u32 = 10;
/// The event clock's gap before a fresh click (over any double-click time) and between the
/// events of one click or drag.
pub const FRESH_GAP_MS: i32 = 1000;
pub const STEP_GAP_MS: i32 = 16;
pub const NOT_OFFSCREEN: &str = "The clipboard tool works only on the off-screen window system.";

fn err(text: String, code: &'static str) -> CallError {
    CallError { text, code }
}

fn bad(text: String) -> CallError {
    err(text, "bad_args")
}

// ---- The item tree with its details ------------------------------------------------------

/// What `window.read` details add to an item (S42).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Extra {
    pub x: i64,
    pub y: i64,
    pub width: i64,
    pub height: i64,
    pub focus: bool,
    pub color: String,
    /// `None` when the item cannot be the selected one (S116).
    pub selected: Option<bool>,
    /// The item's `actionId` and whether it set `noAction` (S127).
    pub action: String,
    pub exempt: bool,
    pub tooltip: String,
    /// The popup's name when this is a popup's own item.
    pub popup: Option<String>,
    pub value: Value,
    /// The item's own `visible` and `opacity` (S52).
    pub visible: bool,
    pub opacity: f64,
    /// A side panel's `open` and `panelWidth`, for an item that declares both (S52).
    pub open: Option<bool>,
    pub panel_width: Option<f64>,
    /// A popup's own item: its kind, S117 ("menu", "tooltip", "message", "list", "palette" or
    /// "popup"; "" when the item is not a popup's); its
    /// parent menu's name and its title.
    pub popup_kind: String,
    pub parent_menu: Option<String>,
    pub popup_title: String,
    /// A menu's separator, a menu item that opens a sub menu (and whether that is shown) and
    /// the shortcut a menu item shows.
    pub separator: bool,
    pub submenu: bool,
    pub sub_open: bool,
    pub shortcut: String,
}

/// A window's shown items: the tree (ids are pre-order, as the C++ walk numbers them) and
/// each item's details by id.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Tree {
    pub root: Item,
    pub extra: Vec<Extra>,
}

fn int(v: &Value) -> i64 {
    v.as_f64().map_or(0, |f| f.round() as i64)
}

fn node(v: &Value, extra: &mut Vec<Extra>) -> Item {
    let text = |k: &str| v[k].as_str().map(str::to_owned);
    let id = v["id"].as_u64().unwrap_or(0) as usize;
    if extra.len() <= id {
        extra.resize(id + 1, Extra::default());
    }
    extra[id] = Extra {
        x: int(&v["x"]),
        y: int(&v["y"]),
        width: int(&v["width"]),
        height: int(&v["height"]),
        focus: v["focus"].as_bool().unwrap_or(false),
        color: v["color"].as_str().unwrap_or("").to_owned(),
        selected: v["selected"].as_bool(),
        action: v["actionId"].as_str().unwrap_or("").to_owned(),
        exempt: v["noAction"].as_str().is_some_and(|r| !r.is_empty()),
        tooltip: v["tooltip"].as_str().unwrap_or("").to_owned(),
        popup: text("popup"),
        value: v["value"].clone(),
        visible: v["visible"].as_bool().unwrap_or(true),
        opacity: v["opacity"].as_f64().unwrap_or(1.0),
        open: v["open"].as_bool(),
        panel_width: v["panelWidth"].as_f64(),
        popup_kind: v["popupKind"].as_str().unwrap_or("").to_owned(),
        parent_menu: text("parentMenu"),
        popup_title: v["popupTitle"].as_str().unwrap_or("").to_owned(),
        separator: v["separator"].as_bool().unwrap_or(false),
        submenu: v["submenu"].as_bool().unwrap_or(false),
        sub_open: v["subOpen"].as_bool().unwrap_or(false),
        shortcut: v["shortcut"].as_str().unwrap_or("").to_owned(),
    };
    Item {
        id,
        classes: v["classes"].as_u64().unwrap_or(0) as u32,
        object_name: v["objectName"].as_str().unwrap_or("").to_owned(),
        text: text("text"),
        read_only: v["readOnly"].as_bool().unwrap_or(false),
        checkable: v["checkable"].as_bool().unwrap_or(false),
        checked: v["checked"].as_bool().unwrap_or(false),
        enabled: v["enabled"].as_bool().unwrap_or(false),
        placeholder: text("placeholder"),
        action_id: v["actionId"].as_str().unwrap_or("").to_owned(),
        no_action: v["noAction"].as_str().unwrap_or("").to_owned(),
        children: v["children"]
            .as_array()
            .map(|c| c.iter().map(|n| node(n, extra)).collect())
            .unwrap_or_default(),
    }
}

/// The C++ walk's JSON as a [`Tree`]; None for "null" (the window is gone).
pub fn parse_tree(text: &str) -> Option<Tree> {
    let v: Value = serde_json::from_str(text).ok()?;
    if !v.is_object() {
        return None;
    }
    let mut extra = Vec::new();
    let root = node(&v, &mut extra);
    Some(Tree { root, extra })
}

impl Tree {
    fn extra(&self, id: usize) -> Extra {
        self.extra.get(id).cloned().unwrap_or_default()
    }

    /// Item `id` and its ancestors (nearest last).
    fn find(&self, id: usize) -> Option<(&Item, Vec<&Item>)> {
        cw::walk(&self.root).into_iter().find(|(it, _)| it.id == id)
    }
}

/// How answers and log lines name an item: its name (objectName, or a spin box's), else its
/// shown text (a field: its placeholder).
pub fn label(item: &Item, up: &[&Item]) -> String {
    let own = cw::name(item, up);
    if !own.is_empty() {
        return own;
    }
    match cw::kind(item) {
        Some(Kind::Field) => cw::plain(item.placeholder.as_deref()),
        Some(Kind::Text) => cw::plain(item.text.as_deref()),
        _ => cw::text_inside(item),
    }
}

/// The one shown item called `wanted` (S39, S40): by its objectName (or a spin box's name)
/// first, then a button's or check's text, a field's placeholder or a text's text, any
/// case. Where several share the name, the one whose own objectName it is wins.
pub fn pick_any(tree: &Tree, wanted: &str, window_title: &str) -> Result<usize, CallError> {
    let want = pytext::strip(wanted);
    let all = cw::walk(&tree.root);
    let mut found: Vec<&Item> = all
        .iter()
        .filter(|(it, up)| !want.is_empty() && cw::name(it, up) == want)
        .map(|(it, _)| *it)
        .collect();
    if found.len() > 1 {
        let own: Vec<&Item> = found
            .iter()
            .copied()
            .filter(|it| it.object_name == want)
            .collect();
        if own.len() == 1 {
            found = own;
        }
    }
    if found.is_empty() {
        let low = pytext::casefold(want);
        found =
            all.iter()
                .filter(|(it, up)| {
                    // Text inside a button, check or field belongs to it (as window.read lists).
                    if up.iter().any(|a| {
                        matches!(cw::kind(a), Some(Kind::Button | Kind::Check | Kind::Field))
                    }) {
                        return false;
                    }
                    let shown = match cw::kind(it) {
                        Some(Kind::Button | Kind::Check) => cw::text_inside(it),
                        Some(Kind::Field) => cw::plain(it.placeholder.as_deref()),
                        Some(Kind::Text) => cw::plain(it.text.as_deref()),
                        None => return false,
                    };
                    !shown.is_empty() && pytext::casefold(&shown) == low
                })
                .map(|(it, _)| *it)
                .collect();
    }
    match found.len() {
        1 => Ok(found[0].id),
        0 => Err(err(
            format!("No item {} in {}.", cw::q(wanted), cw::q(window_title)),
            "not_found",
        )),
        n => Err(err(
            format!(
                "{n} items called {} in {}; name one by its objectName.",
                cw::q(wanted),
                cw::q(window_title)
            ),
            "not_found",
        )),
    }
}

/// The popup (its name) an item is in: its own or its nearest ancestor's popup item.
fn popup_of(tree: &Tree, item: &Item, up: &[&Item]) -> String {
    std::iter::once(item)
        .chain(up.iter().rev().copied())
        .find(|it| it.classes & class::POPUP != 0)
        .map(|it| tree.extra(it.id).popup.unwrap_or_else(|| "popup".into()))
        .unwrap_or_default()
}

/// The kind (S117) of the popup an item is in: its own or its nearest ancestor's popup item.
fn popup_kind_of(tree: &Tree, item: &Item, up: &[&Item]) -> String {
    std::iter::once(item)
        .chain(up.iter().rev().copied())
        .find(|it| it.classes & class::POPUP != 0)
        .map(|it| kind_text(&tree.extra(it.id)))
        .unwrap_or_default()
}

/// A popup item's kind, "popup" when the shim named none.
fn kind_text(e: &Extra) -> String {
    if e.popup_kind.is_empty() {
        "popup".into()
    } else {
        e.popup_kind.clone()
    }
}

/// `window.list` (S53): every titled window, then every popup open in a shown window.
pub fn list_call(seam: &dyn Seam) -> Value {
    let wins = seam.windows();
    let all = wins
        .iter()
        .enumerate()
        .map(|(id, w)| cw::Win {
            id,
            title: w.title.clone(),
            visible: w.visible,
        })
        .collect();
    let titled = cw::titled(all);
    let mut rows: Vec<Value> = titled
        .iter()
        .map(|w| json!({"title": w.title, "visible": w.visible, "popup": false}))
        .collect();
    for w in &titled {
        if !w.visible {
            continue;
        }
        let Some(tree) = seam.items(wins[w.id].ptr) else {
            continue;
        };
        for (it, _) in cw::walk(&tree.root) {
            if it.classes & class::POPUP != 0 {
                let name = tree.extra(it.id).popup.unwrap_or_else(|| "popup".into());
                rows.push(json!({
                    "title": name, "visible": true, "popup": true, "window": w.title,
                    "popupKind": kind_text(&tree.extra(it.id)),
                }));
            }
        }
    }
    Value::Array(rows)
}

fn detail_row(tree: &Tree, item: &Item, up: &[&Item], kind: &str, base: Option<cw::Row>) -> Value {
    let e = tree.extra(item.id);
    let mut row = Map::new();
    row.insert("kind".into(), json!(kind));
    match base {
        Some(r) => {
            row.insert("name".into(), json!(r.name));
            row.insert("text".into(), json!(r.text));
            row.insert("enabled".into(), json!(r.enabled));
            if let Some(c) = r.checked {
                row.insert("checked".into(), json!(c));
            }
            if let Some(p) = r.placeholder {
                row.insert("placeholder".into(), json!(p));
            }
            row.insert("action".into(), json!(r.action));
            if r.exempt {
                row.insert("exempt".into(), json!(true));
            }
        }
        None => {
            row.insert("name".into(), json!(cw::name(item, up)));
            row.insert("text".into(), json!(cw::text_inside(item)));
            row.insert("enabled".into(), json!(item.enabled));
            row.insert("action".into(), json!(item.action_id));
            if !item.no_action.is_empty() {
                row.insert("exempt".into(), json!(true));
            }
        }
    }
    row.insert("x".into(), json!(e.x));
    row.insert("y".into(), json!(e.y));
    row.insert("width".into(), json!(e.width));
    row.insert("height".into(), json!(e.height));
    row.insert("focus".into(), json!(e.focus));
    row.insert("color".into(), json!(e.color));
    if let Some(selected) = e.selected {
        row.insert("selected".into(), json!(selected));
    }
    row.insert("tooltip".into(), json!(e.tooltip));
    let popup = popup_of(tree, item, up);
    if !popup.is_empty() {
        row.insert("popupKind".into(), json!(popup_kind_of(tree, item, up)));
    }
    row.insert("popup".into(), json!(popup));
    if !e.value.is_null() {
        row.insert("value".into(), e.value);
    }
    row.insert("visible".into(), json!(e.visible));
    row.insert("opacity".into(), json!(e.opacity));
    if let (Some(open), Some(width)) = (e.open, e.panel_width) {
        row.insert("open".into(), json!(open));
        row.insert("panelWidth".into(), json!(width));
    }
    Value::Object(row)
}

/// `window.read`'s rows with the details (S42): the rows of [`cw::read_items`] in the same
/// order, plus a row of kind `choice` for every drop-down and of kind `item` for every other shown item
/// with an objectName.
pub fn detail_rows(tree: &Tree) -> Vec<Value> {
    let mut rows = Vec::new();
    let mut stack: Vec<(&Item, Vec<&Item>)> = vec![(&tree.root, Vec::new())];
    while let Some((it, up)) = stack.pop() {
        if let Some(k) = cw::kind(it) {
            let r = cw::row(it, &up, k);
            if cw::listed(it, &r) {
                rows.push(detail_row(tree, it, &up, k.as_str(), Some(r)));
            }
            if k != Kind::Text {
                continue;
            }
        } else if it.classes & class::COMBO_BOX != 0 {
            // A drop-down is a value row (13 S129): kind `choice`, its shown entry as `text`
            // (and `value`), listed with or without a name so a tool can read it back.
            let mut row = detail_row(tree, it, &up, "choice", None);
            if let Some(shown) = tree.extra(it.id).value.as_str() {
                row["text"] = json!(shown);
            }
            rows.push(row);
        } else if !it.object_name.is_empty() {
            rows.push(detail_row(tree, it, &up, "item", None));
        }
        for child in it.children.iter().rev() {
            let mut chain = up.clone();
            chain.push(it);
            stack.push((child, chain));
        }
    }
    rows
}

// ---- Keys ------------------------------------------------------------------------------------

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

fn button_bit(v: &Value) -> Result<i32, CallError> {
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

fn point_text(x: f64, y: f64) -> String {
    format!("{},{}", fmt_num(x), fmt_num(y))
}

fn fmt_num(n: f64) -> String {
    if n.fract() == 0.0 && n.abs() < 1e15 {
        format!("{}", n as i64)
    } else {
        format!("{n}")
    }
}

// ---- The seam and the calls ------------------------------------------------------------------

/// One of the program's QQuickWindows.
#[derive(Clone, Debug, PartialEq)]
pub struct WinInfo {
    pub ptr: usize,
    pub title: String,
    pub visible: bool,
    pub main: bool,
}

/// The Qt half the calls need (`qt::QtSeam` over the C++; tests use a fake).
pub trait Seam {
    fn windows(&self) -> Vec<WinInfo>;
    /// Walks the window's shown items (ids stay valid for the item calls until the next walk).
    fn items(&self, window: usize) -> Option<Tree>;
    /// (x, y, width, height).
    fn geometry(&self, window: usize) -> Option<(i64, i64, i64, i64)>;
    fn focused_id(&self, window: usize) -> Option<usize>;
    fn activate(&self, window: usize);
    fn focus_item(&self, id: usize) -> bool;
    fn key(&self, window: usize, key: &KeyPress, press: bool);
    /// kind 0 press, 1 release, 2 move.
    #[allow(clippy::too_many_arguments)]
    fn mouse(&self, window: usize, kind: i32, x: f64, y: f64, button: i32, held: i32, gap: i32);
    fn resize(&self, window: usize, width: i32, height: i32) -> Option<(i64, i64)>;
    /// kind 1 combo box, 2 spin box, 3 slider, 4 tab bar, 5 range slider (`text` is the JSON
    /// `[low, high]`; the answer's value is that pair); JSON {"value"} or {"missing": true}.
    fn set_value(
        &self,
        id: usize,
        kind: i32,
        text: &str,
        number: f64,
        by_index: bool,
    ) -> Option<Value>;
    fn platform(&self) -> String;
    fn clipboard_text(&self) -> Option<String>;
    fn clipboard_set(&self, text: &str) -> bool;
    /// Running QML Timers under the window fired once (only `name` when not empty); None
    /// when the window is gone.
    fn fire_timers(&self, window: usize, name: &str) -> Option<i64>;
    /// `window.close`: closes the window; whether it is still shown afterwards.
    fn close_window(&self, window: usize) -> bool;
    /// `window.press`: queues a click on item `id` (the answer does not wait for it).
    fn press_later(&self, id: usize);
    /// The item's text: None when the item is gone, Some(None) when it has none.
    fn field_text(&self, id: usize) -> Option<Option<String>>;
    /// Selects all and types `text` into the field as key events.
    fn type_keys(&self, id: usize, text: &str);
    /// Puts the field's text back.
    fn set_text(&self, id: usize, text: &str);
    /// Finishes the edit (a spin box also takes Enter).
    fn finish_edit(&self, id: usize, in_spin_box: bool);
    /// `QFileInfo(path).absoluteDir()`: (exists, absolute folder).
    fn folder_of(&self, path: &str) -> (bool, String);
    /// `grabWindow()` saved to `path`: "null", "nosave" or "<width>x<height>".
    fn grab(&self, window: usize, path: &str) -> String;
    /// `grabWindow()` cropped to (x, y, width, height) in window pixels, saved to `path`:
    /// "null", "nosave", "empty" (nothing left of the rectangle) or "<width>x<height>".
    fn grab_rect(&self, window: usize, path: &str, rect: (i64, i64, i64, i64)) -> String;
    /// `window.scroll` on the flickable `id` (last walk). `mode`: 0 by `amount` pixels, 1 to the
    /// top, 2 to the bottom, 3 until item `target` (last walk) shows, 4 by `amount` pages.
    /// JSON {"contentY","atStart","atEnd","visibleAfter"?}, {"refused": text} when `id`
    /// is no flickable, None when an item is gone.
    fn scroll(&self, id: usize, mode: i32, amount: f64, target: Option<usize>) -> Option<Value>;
    /// A QML Menu called `name` under the window, read as data (open or not): JSON {"name",
    /// "title","open","items":[{"text","name","enabled","checked","shortcut","separator",
    /// "submenu","submenu_items"}]}; None when there is none.
    fn read_menu(&self, window: usize, name: &str) -> Option<Value>;
    /// The QML file the window's root was made from ("WindowHistory.qml"), None when unknown.
    fn window_source(&self, window: usize) -> Option<String>;
    /// Test mode: from now on a running QML animation is finished before each item walk.
    fn animations_off(&self, off: bool);
}

/// A call's answer and the system log line it writes (" by API" is the caller's).
#[derive(Clone, Debug, PartialEq)]
pub struct Done {
    pub result: Value,
    pub log: Option<String>,
}

fn done(result: Value, log: Option<String>) -> Result<Done, CallError> {
    Ok(Done { result, log })
}

fn text_arg<'a>(args: &'a Value, key: &str, call: &str) -> Result<&'a str, CallError> {
    match args.get(key) {
        Some(Value::String(s)) if !pytext::strip(s).is_empty() => Ok(s),
        _ => Err(bad(format!("{call} needs {key}."))),
    }
}

fn find(seam: &dyn Seam, args: &Value, call: &str, program: &str) -> Result<WinInfo, CallError> {
    let wanted = text_arg(args, "window", call)?;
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

fn tree_of(seam: &dyn Seam, win: &WinInfo) -> Result<Tree, CallError> {
    seam.items(win.ptr).ok_or_else(|| {
        err(
            format!("{} closed before the call.", cw::q(&win.title)),
            "not_found",
        )
    })
}

/// A shown, turned-on item by name: (id, its label, its centre).
fn item_at(
    seam: &dyn Seam,
    win: &WinInfo,
    name: &str,
) -> Result<(usize, String, (f64, f64)), CallError> {
    let tree = tree_of(seam, win)?;
    let id = pick_any(&tree, name, &win.title)?;
    let (item, up) = tree.find(id).ok_or_else(|| {
        err(
            format!("No item {} in {}.", cw::q(name), cw::q(&win.title)),
            "not_found",
        )
    })?;
    let shown = label(item, &up);
    let shown = if shown.is_empty() {
        name.to_owned()
    } else {
        shown
    };
    if !item.enabled {
        return Err(err(
            format!("{} is turned off in {}.", cw::q(&shown), cw::q(&win.title)),
            "refused",
        ));
    }
    let e = tree.extra(id);
    let centre = (
        e.x as f64 + e.width as f64 / 2.0,
        e.y as f64 + e.height as f64 / 2.0,
    );
    Ok((id, shown, centre))
}

/// A target as a point inside the window, and how answers name it.
fn point_of(
    seam: &dyn Seam,
    win: &WinInfo,
    target: &Target,
) -> Result<((f64, f64), String), CallError> {
    match target {
        Target::Name(n) => {
            let (_, shown, at) = item_at(seam, win, n)?;
            Ok((at, shown))
        }
        Target::Point(x, y) => {
            let (_, _, w, h) = seam.geometry(win.ptr).unwrap_or((0, 0, 0, 0));
            if *x < 0.0 || *y < 0.0 || *x >= w as f64 || *y >= h as f64 {
                return Err(bad(format!(
                    "The point [{}, {}] is outside {} ({w}x{h}).",
                    fmt_num(*x),
                    fmt_num(*y),
                    cw::q(&win.title)
                )));
            }
            Ok(((*x, *y), point_text(*x, *y)))
        }
    }
}

fn key_call(seam: &dyn Seam, args: &Value, program: &str) -> Result<Done, CallError> {
    let win = find(seam, args, "window.key", program)?;
    let keys = parse_keys(args.get("keys").and_then(Value::as_str).unwrap_or(""))?;
    if let Some(name) = args.get("item").and_then(Value::as_str) {
        if !pytext::strip(name).is_empty() {
            let (id, _, _) = item_at(seam, &win, name)?;
            seam.activate(win.ptr);
            seam.focus_item(id);
        }
    }
    seam.activate(win.ptr);
    for k in &keys {
        seam.key(win.ptr, k, true);
        seam.key(win.ptr, k, false);
    }
    let focused = match seam.items(win.ptr) {
        Some(tree) => seam
            .focused_id(win.ptr)
            .and_then(|id| tree.find(id).map(|(it, up)| label(it, &up)))
            .unwrap_or_default(),
        None => String::new(),
    };
    let names: Vec<String> = keys.into_iter().map(|k| k.name).collect();
    let log = format!(
        "Pressed keys {} in {}",
        cw::q(&names.join(" ")),
        cw::q(&win.title)
    );
    done(json!({"keys": names, "focused": focused}), Some(log))
}

fn click_call(seam: &dyn Seam, args: &Value, program: &str) -> Result<Done, CallError> {
    let win = find(seam, args, "window.click", program)?;
    let target = target_of(args.get("at").unwrap_or(&Value::Null), "window.click", "at")?;
    let button = button_bit(args.get("button").unwrap_or(&Value::Null))?;
    let count = match args.get("count") {
        None | Some(Value::Null) => 1,
        Some(v) => match v.as_i64() {
            Some(n @ 1..=2) => n,
            _ => return Err(bad("window.click count is 1 or 2.".into())),
        },
    };
    let ((x, y), shown) = point_of(seam, &win, &target)?;
    for n in 0..count {
        let gap = if n == 0 { FRESH_GAP_MS } else { STEP_GAP_MS };
        seam.mouse(win.ptr, 0, x, y, button, button, gap);
        seam.mouse(win.ptr, 1, x, y, button, 0, STEP_GAP_MS);
    }
    let log = format!("Clicked {} in {}", cw::q(&shown), cw::q(&win.title));
    done(
        json!({"clicked": shown, "at": [fmt_json(x), fmt_json(y)]}),
        Some(log),
    )
}

fn fmt_json(n: f64) -> Value {
    if n.fract() == 0.0 && n.abs() < 1e15 {
        json!(n as i64)
    } else {
        json!(n)
    }
}

fn drag_call(seam: &dyn Seam, args: &Value, program: &str) -> Result<Done, CallError> {
    let win = find(seam, args, "window.drag", program)?;
    let from = target_of(
        args.get("from").unwrap_or(&Value::Null),
        "window.drag",
        "from",
    )?;
    let to = target_of(args.get("to").unwrap_or(&Value::Null), "window.drag", "to")?;
    let button = button_bit(args.get("button").unwrap_or(&Value::Null))?;
    let ((x0, y0), from_text) = point_of(seam, &win, &from)?;
    let ((x1, y1), to_text) = point_of(seam, &win, &to)?;
    seam.mouse(win.ptr, 0, x0, y0, button, button, FRESH_GAP_MS);
    for i in 1..=DRAG_STEPS {
        let f = f64::from(i) / f64::from(DRAG_STEPS);
        let (x, y) = (x0 + (x1 - x0) * f, y0 + (y1 - y0) * f);
        seam.mouse(win.ptr, 2, x, y, button, button, STEP_GAP_MS);
    }
    seam.mouse(win.ptr, 1, x1, y1, button, 0, STEP_GAP_MS);
    let log = format!(
        "Dragged from {} to {} in {}",
        cw::q(&from_text),
        cw::q(&to_text),
        cw::q(&win.title)
    );
    done(
        json!({"from": [fmt_json(x0), fmt_json(y0)], "to": [fmt_json(x1), fmt_json(y1)]}),
        Some(log),
    )
}

fn size_arg(args: &Value, key: &str) -> Result<i32, CallError> {
    match args.get(key).and_then(Value::as_i64) {
        Some(n @ 1..=10000) => Ok(n as i32),
        Some(_) => Err(bad(format!("window.resize {key} is 1-10000."))),
        None => Err(bad(format!("window.resize needs {key}."))),
    }
}

fn resize_call(seam: &dyn Seam, args: &Value, program: &str) -> Result<Done, CallError> {
    let win = find(seam, args, "window.resize", program)?;
    let (w, h) = (size_arg(args, "width")?, size_arg(args, "height")?);
    let (width, height) = seam.resize(win.ptr, w, h).ok_or_else(|| {
        err(
            format!("{} closed before the call.", cw::q(&win.title)),
            "not_found",
        )
    })?;
    let log = format!("Resized {} to {width}x{height}", cw::q(&win.title));
    done(json!({"width": width, "height": height}), Some(log))
}

/// The `window.set` kind of an item (1 combo box, 2 spin box, 3 slider, 4 tab bar, 5 range slider).
pub fn set_kind(item: &Item) -> Option<i32> {
    [
        (class::COMBO_BOX, 1),
        (cw::class::SPIN_BOX, 2),
        (class::SLIDER, 3),
        (class::TAB_BAR, 4),
        (class::RANGE_SLIDER, 5),
    ]
    .into_iter()
    .find(|(bit, _)| item.classes & bit != 0)
    .map(|(_, k)| k)
}

/// Python's truth of a `details` flag.
fn truthy(v: &Value) -> bool {
    match v {
        Value::Null => false,
        Value::Bool(b) => *b,
        Value::Number(n) => n.as_f64().is_some_and(|f| f != 0.0),
        Value::String(s) => !s.is_empty(),
        Value::Array(a) => !a.is_empty(),
        Value::Object(o) => !o.is_empty(),
    }
}

fn value_text(v: &Value) -> String {
    match v {
        Value::String(s) => s.clone(),
        Value::Number(n) => n.as_f64().map_or_else(|| n.to_string(), fmt_num),
        other => other.to_string(),
    }
}

/// A range slider's value: `[low, high]` or the text `low..high`; finite numbers.
fn range_pair(v: &Value) -> Option<(f64, f64)> {
    let ok = |f: f64| f.is_finite().then_some(f);
    match v {
        Value::Array(a) if a.len() == 2 => Some((ok(a[0].as_f64()?)?, ok(a[1].as_f64()?)?)),
        Value::String(s) => {
            let (l, h) = s.split_once("..")?;
            Some((ok(cw::py_float(l.trim())?)?, ok(cw::py_float(h.trim())?)?))
        }
        _ => None,
    }
}

fn set_call(seam: &dyn Seam, args: &Value, program: &str) -> Result<Done, CallError> {
    let win = find(seam, args, "window.set", program)?;
    let name = text_arg(args, "item", "window.set")?;
    let value = match args.get("value") {
        None | Some(Value::Null) => return Err(bad("window.set needs value.".into())),
        Some(v) => v.clone(),
    };
    let (id, shown, _) = item_at(seam, &win, name)?;
    let tree = tree_of(seam, &win)?;
    let kind = tree
        .find(id)
        .and_then(|(it, _)| set_kind(it))
        .ok_or_else(|| {
            err(
                format!(
                    "{} isn't a combo box, spin box, slider or tab bar.",
                    cw::q(&shown)
                ),
                "refused",
            )
        })?;
    let (text, number, by_index) = match (kind, &value) {
        (5, v) => match range_pair(v) {
            Some((low, high)) if low <= high => (json!([low, high]).to_string(), low, false),
            _ => {
                return Err(bad(format!(
                    "{} takes a low and a high number: [low, high] or \"low..high\" (low not above high).",
                    cw::q(&shown)
                )))
            }
        },
        (1 | 4, Value::Number(n)) => match n.as_u64() {
            Some(i) => (String::new(), i as f64, true),
            None => {
                return Err(bad(format!(
                    "{} takes an entry's text or its index (0 up).",
                    cw::q(&shown)
                )))
            }
        },
        (1 | 4, Value::String(s)) => (s.clone(), 0.0, false),
        (2 | 3, Value::Number(n)) => (String::new(), n.as_f64().unwrap_or(0.0), false),
        (2 | 3, Value::String(s)) => match cw::py_float(s) {
            Some(f) if f.is_finite() => (String::new(), f, false),
            _ => return Err(bad(format!("{} takes a number.", cw::q(&shown)))),
        },
        _ => return Err(bad(format!("{} takes a text or a number.", cw::q(&shown)))),
    };
    let answer = seam
        .set_value(id, kind, &text, number, by_index)
        .ok_or_else(|| {
            err(
                format!("{} closed before the call.", cw::q(&shown)),
                "not_found",
            )
        })?;
    if answer.get("missing").and_then(Value::as_bool) == Some(true) {
        return Err(err(
            format!(
                "{} isn't in {} in {}.",
                cw::q(&value_text(&value)),
                cw::q(&shown),
                cw::q(&win.title)
            ),
            "not_found",
        ));
    }
    let now = answer.get("value").cloned().unwrap_or(Value::Null);
    let log = format!(
        "Set {} to {} in {}",
        cw::q(&shown),
        cw::q(&value_text(&now)),
        cw::q(&win.title)
    );
    done(json!({"value": now}), Some(log))
}

fn read_call(seam: &dyn Seam, args: &Value, program: &str) -> Result<Done, CallError> {
    let win = find(seam, args, "window.read", program)?;
    let tree = tree_of(seam, &win)?;
    let focused = seam
        .focused_id(win.ptr)
        .and_then(|id| tree.find(id).map(|(it, up)| label(it, &up)))
        .unwrap_or_default();
    let (x, y, width, height) = seam.geometry(win.ptr).unwrap_or((0, 0, 0, 0));
    done(
        json!({
            "title": win.title,
            "items": detail_rows(&tree),
            "geometry": {"x": x, "y": y, "width": width, "height": height},
            "focused": focused,
        }),
        None,
    )
}

// ---- window.open, close, press, type, screenshot and the plain read (13 S18, S25-S29) ---------

/// A main window menu command as `window.open` needs it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Command {
    pub id: String,
    /// The command opens a window (`"window": true` in the list).
    pub window: bool,
}

/// The main window's menu commands (Python: `Backend.command_list` / `run_command_id`).
pub trait Commands {
    fn list(&self) -> Result<Vec<Command>, CallError>;
    /// Runs a command by id; false when it can't be used now.
    fn run(&self, id: &str) -> Result<bool, CallError>;
}

/// `window.open`: runs a main window command whose row says it opens a window.
pub fn open_call(commands: &dyn Commands, args: &Value) -> Result<Done, CallError> {
    let id = text_arg(args, "id", "window.open")?;
    let rows = commands.list()?;
    if rows.is_empty() {
        return Err(err(
            "The menu commands aren't ready yet.".into(),
            "not_ready",
        ));
    }
    let Some(row) = rows.iter().find(|r| r.id == id) else {
        return Err(err(
            format!("No command called {}.", cw::q(id)),
            "not_found",
        ));
    };
    if !row.window {
        return Err(err(
            format!(
                "{} opens no window; run it with command.run (gremlin-ctl run-command).",
                cw::q(id)
            ),
            "refused",
        ));
    }
    if !commands.run(id)? {
        return Err(err(
            format!("{} can't be used now.", cw::q(id)),
            "not_ready",
        ));
    }
    done(
        json!({"ran": true}),
        Some(format!("Ran menu command {}", cw::q(id))),
    )
}

fn close_call(seam: &dyn Seam, args: &Value, program: &str) -> Result<Done, CallError> {
    let win = find(seam, args, "window.close", program)?;
    if win.main {
        return Err(err(
            "The API doesn't close the main window.".into(),
            "refused",
        ));
    }
    if seam.close_window(win.ptr) {
        return Err(err(
            format!(
                "{} stayed open; it may be asking about unsaved changes in the program.",
                cw::q(&win.title)
            ),
            "refused",
        ));
    }
    done(
        json!({"closed": win.title}),
        Some(format!("Closed window {}", cw::q(&win.title))),
    )
}

/// The tree's item `id`: its ancestors, whether it sits in a spin box.
fn in_spin_box(up: &[&Item]) -> bool {
    up.last()
        .is_some_and(|p| p.classes & cw::class::SPIN_BOX != 0)
}

fn press_call(seam: &dyn Seam, args: &Value, program: &str) -> Result<Done, CallError> {
    let win = find(seam, args, "window.press", program)?;
    let tree = tree_of(seam, &win)?;
    let wanted = text_arg(args, "button", "window.press")?;
    let id = cw::pick(
        &tree.root,
        wanted,
        &[Kind::Button, Kind::Check],
        "button",
        &win.title,
    )?;
    let (item, _) = tree.find(id).ok_or_else(|| {
        err(
            format!("No button {} in {}.", cw::q(wanted), cw::q(&win.title)),
            "not_found",
        )
    })?;
    let inside = cw::text_inside(item);
    let text = if inside.is_empty() {
        item.object_name.clone()
    } else {
        inside
    };
    if !item.enabled {
        return Err(err(
            format!("{} is turned off in {}.", cw::q(&text), cw::q(&win.title)),
            "refused",
        ));
    }
    // Queued: a button that opens a dialog or runs long doesn't hold the reply.
    seam.press_later(id);
    done(
        json!({"pressed": text}),
        Some(format!("Pressed {} in {}", cw::q(&text), cw::q(&win.title))),
    )
}

fn type_call(seam: &dyn Seam, args: &Value, program: &str) -> Result<Done, CallError> {
    let win = find(seam, args, "window.type", program)?;
    let tree = tree_of(seam, &win)?;
    let wanted = text_arg(args, "field", "window.type")?;
    let id = cw::pick(&tree.root, wanted, &[Kind::Field], "field", &win.title)?;
    let text = match args.get("text") {
        None | Some(Value::Null) => return Err(bad("window.type needs text.".into())),
        Some(v) => value_text(v),
    };
    let (item, up) = tree.find(id).ok_or_else(|| {
        err(
            format!("No field {} in {}.", cw::q(wanted), cw::q(&win.title)),
            "not_found",
        )
    })?;
    let own = cw::name(item, &up);
    let name = if own.is_empty() {
        cw::plain(item.placeholder.as_deref())
    } else {
        own
    };
    if !item.enabled {
        return Err(err(
            format!("{} is turned off in {}.", cw::q(&name), cw::q(&win.title)),
            "refused",
        ));
    }
    let spin = in_spin_box(&up);
    let shown = |seam: &dyn Seam| seam.field_text(id).flatten();
    let old = shown(seam);
    seam.type_keys(id, &text);
    let kept = cw::kept(shown(seam).as_deref(), &text, spin);
    let ok = kept && {
        seam.finish_edit(id, spin);
        cw::kept(shown(seam).as_deref(), &text, spin)
    };
    if !kept {
        seam.set_text(id, old.as_deref().unwrap_or(""));
    }
    if !ok {
        return Err(err(
            format!(
                "{} in {} doesn't take {}.",
                cw::q(&name),
                cw::q(&win.title),
                cw::q(&text)
            ),
            "refused",
        ));
    }
    done(
        json!({"text": cw::plain(shown(seam).as_deref())}),
        Some(format!(
            "Typed into {} in {}",
            cw::q(&name),
            cw::q(&win.title)
        )),
    )
}

fn screenshot_call(seam: &dyn Seam, args: &Value, program: &str) -> Result<Done, CallError> {
    let win = find(seam, args, "window.screenshot", program)?;
    let path = text_arg(args, "path", "window.screenshot")?;
    if !std::path::Path::new(path).is_absolute() {
        return Err(bad("Give the full path.".into()));
    }
    if !path.to_lowercase().ends_with(".png") {
        return Err(bad("The picture path must end in .png.".into()));
    }
    let (exists, folder) = seam.folder_of(path);
    if !exists {
        return Err(err(format!("No folder {}.", cw::q(&folder)), "not_found"));
    }
    if !win.visible {
        return Err(err(
            format!("{} isn't shown.", cw::q(&win.title)),
            "not_ready",
        ));
    }
    let mut shown_item: Option<(String, [i64; 4])> = None;
    let grabbed = if let Some(name) = opt_text(args, "item") {
        let margin = match args.get("margin") {
            None | Some(Value::Null) => 0,
            Some(v) => match v.as_i64() {
                Some(n @ 0..=200) => n,
                _ => return Err(bad("window.screenshot margin is 0-200.".into())),
            },
        };
        let tree = tree_of(seam, &win)?;
        let id = pick_any(&tree, name, &win.title)?;
        let e = tree.extra(id);
        let shown = tree
            .find(id)
            .map(|(it, up)| label(it, &up))
            .filter(|l| !l.is_empty())
            .unwrap_or_else(|| name.to_owned());
        let (_, _, gw, gh) = seam.geometry(win.ptr).unwrap_or((0, 0, 0, 0));
        let (x0, y0) = ((e.x - margin).max(0), (e.y - margin).max(0));
        let (x1, y1) = (
            (e.x + e.width + margin).min(gw),
            (e.y + e.height + margin).min(gh),
        );
        if e.width <= 0 || e.height <= 0 || x1 <= x0 || y1 <= y0 {
            return Err(err(
                format!("{} isn't shown in {}.", cw::q(&shown), cw::q(&win.title)),
                "not_ready",
            ));
        }
        shown_item = Some((shown, [x0, y0, x1 - x0, y1 - y0]));
        seam.grab_rect(win.ptr, path, (x0, y0, x1 - x0, y1 - y0))
    } else {
        seam.grab(win.ptr, path)
    };
    match grabbed.as_str() {
        "empty" => Err(err(
            format!("Nothing of the item is shown in {}.", cw::q(&win.title)),
            "not_ready",
        )),
        "null" => Err(err(
            format!("Couldn't take a picture of {}.", cw::q(&win.title)),
            "failed",
        )),
        "nosave" => Err(err(format!("Couldn't write {}.", cw::q(path)), "failed")),
        size => {
            let (w, h) = size
                .split_once('x')
                .and_then(|(w, h)| Some((w.parse::<i64>().ok()?, h.parse::<i64>().ok()?)))
                .unwrap_or((0, 0));
            let mut result = json!({"path": path, "width": w, "height": h});
            if let Some((label, rect)) = shown_item {
                result["item"] = json!(label);
                result["rect"] = json!(rect);
            }
            done(result, None)
        }
    }
}

/// `window.read` without details: the shown text, buttons, checks and fields.
fn read_plain_call(seam: &dyn Seam, args: &Value, program: &str) -> Result<Done, CallError> {
    let win = find(seam, args, "window.read", program)?;
    let rows: Vec<Value> = seam
        .items(win.ptr)
        .map(|tree| cw::read_items(&tree.root))
        .unwrap_or_default()
        .into_iter()
        .map(|r| {
            let mut row = Map::new();
            row.insert("kind".into(), json!(r.kind.as_str()));
            row.insert("name".into(), json!(r.name));
            row.insert("text".into(), json!(r.text));
            row.insert("enabled".into(), json!(r.enabled));
            if let Some(checked) = r.checked {
                row.insert("checked".into(), json!(checked));
            }
            if let Some(placeholder) = r.placeholder {
                row.insert("placeholder".into(), json!(placeholder));
            }
            row.insert("action".into(), json!(r.action));
            if r.exempt {
                row.insert("exempt".into(), json!(true));
            }
            Value::Object(row)
        })
        .collect();
    done(json!({"title": win.title, "items": rows}), None)
}

fn clipboard_call(seam: &dyn Seam, args: &Value) -> Result<Done, CallError> {
    // QT TEST PLATFORM rule: the platform first, before any clipboard step.
    if seam.platform() != "offscreen" {
        return Err(err(NOT_OFFSCREEN.into(), "refused"));
    }
    match args.get("text") {
        None | Some(Value::Null) => {}
        Some(Value::String(s)) => {
            if !seam.clipboard_set(s) {
                return Err(err(NOT_OFFSCREEN.into(), "refused"));
            }
        }
        Some(_) => return Err(bad("test.clipboard text is a text.".into())),
    }
    let text = seam
        .clipboard_text()
        .ok_or_else(|| err(NOT_OFFSCREEN.into(), "refused"))?;
    done(json!({"text": text}), None)
}

fn fire_timers_call(seam: &dyn Seam, args: &Value, program: &str) -> Result<Done, CallError> {
    let win = find(seam, args, "test.fire_timers", program)?;
    let name = args.get("timer").and_then(Value::as_str).unwrap_or("");
    let fired = seam
        .fire_timers(win.ptr, pytext::strip(name))
        .ok_or_else(|| {
            err(
                format!("{} closed before the call.", cw::q(&win.title)),
                "not_found",
            )
        })?;
    if fired == 0 && !pytext::strip(name).is_empty() {
        return Err(err(
            format!("No running timer {} in {}.", cw::q(name), cw::q(&win.title)),
            "not_found",
        ));
    }
    done(json!({"fired": fired}), None)
}

// ---- window.popups, menu.read, window.find, window.scroll, window.close_all (batch 1) ---------

fn opt_text<'a>(args: &'a Value, key: &str) -> Option<&'a str> {
    match args.get(key) {
        Some(Value::String(s)) if !pytext::strip(s).is_empty() => Some(s),
        _ => None,
    }
}

/// An item's rectangle in the window: [x, y, width, height].
fn rect_of(e: &Extra) -> Value {
    json!([e.x, e.y, e.width, e.height])
}

/// A menu entry's text without the "▸" (closed) or "▾" (open) mark of a custom menu's sub menu
/// head: the clean text and, when there was a mark, whether it says open.
fn head_mark(text: &str) -> (String, Option<bool>) {
    let mut chars = text.trim_start().chars();
    match chars.next() {
        Some('\u{25b8}') => (chars.as_str().trim().to_owned(), Some(false)),
        Some('\u{25be}') => (chars.as_str().trim().to_owned(), Some(true)),
        _ => (text.to_owned(), None),
    }
}

/// The entries of one popup: its buttons, checks and texts (and separators) in item order; the
/// items of another popup inside it are that popup's own.
fn popup_entries(tree: &Tree, popup: &Item) -> Vec<Value> {
    let mut out = Vec::new();
    let mut stack: Vec<(&Item, Vec<&Item>)> = popup
        .children
        .iter()
        .rev()
        .map(|c| (c, vec![popup]))
        .collect();
    while let Some((it, up)) = stack.pop() {
        if it.classes & class::POPUP != 0 {
            continue;
        }
        let e = tree.extra(it.id);
        let mut entry = Map::new();
        if e.separator {
            entry.insert("text".into(), json!(""));
            entry.insert("name".into(), json!(""));
            entry.insert("enabled".into(), json!(false));
            entry.insert("separator".into(), json!(true));
            entry.insert("submenu".into(), json!(false));
            entry.insert("open".into(), json!(false));
            entry.insert("rect".into(), rect_of(&e));
            out.push(Value::Object(entry));
            continue;
        }
        if let Some(k) = cw::kind(it) {
            let r = cw::row(it, &up, k);
            if k != Kind::Text || !r.text.is_empty() {
                let (text, mark) = head_mark(&r.text);
                entry.insert("text".into(), json!(text));
                entry.insert("name".into(), json!(r.name));
                entry.insert("enabled".into(), json!(r.enabled));
                if let Some(c) = r.checked {
                    entry.insert("checked".into(), json!(c));
                }
                entry.insert("separator".into(), json!(false));
                entry.insert("submenu".into(), json!(e.submenu || mark.is_some()));
                entry.insert(
                    "open".into(),
                    json!(mark.unwrap_or(e.submenu && e.sub_open)),
                );
                if !e.shortcut.is_empty() {
                    entry.insert("shortcut".into(), json!(e.shortcut));
                }
                entry.insert("rect".into(), rect_of(&e));
                out.push(Value::Object(entry));
            }
            if k != Kind::Text {
                continue;
            }
        }
        for child in it.children.iter().rev() {
            let mut chain = up.clone();
            chain.push(it);
            stack.push((child, chain));
        }
    }
    out
}

/// The shown popups of the windows (`only`: just that one): `window.popups` and `menu.read`.
fn popup_list(seam: &dyn Seam, only: Option<&WinInfo>) -> Vec<Value> {
    let wins = seam.windows();
    let shown: Vec<WinInfo> = match only {
        Some(w) => vec![w.clone()],
        None => {
            let titled = cw::titled(
                wins.iter()
                    .enumerate()
                    .map(|(id, w)| cw::Win {
                        id,
                        title: w.title.clone(),
                        visible: w.visible,
                    })
                    .collect(),
            );
            titled.iter().map(|w| wins[w.id].clone()).collect()
        }
    };
    let mut out = Vec::new();
    for w in shown.iter().filter(|w| w.visible) {
        let Some(tree) = seam.items(w.ptr) else {
            continue;
        };
        for (it, _) in cw::walk(&tree.root) {
            if it.classes & class::POPUP == 0 {
                continue;
            }
            let e = tree.extra(it.id);
            out.push(json!({
                "name": e.popup.clone().unwrap_or_else(|| "popup".into()),
                "window": w.title,
                "popupKind": kind_text(&e),
                "title": e.popup_title,
                "parent": e.parent_menu,
                "rect": rect_of(&e),
                "items": popup_entries(&tree, it),
            }));
        }
    }
    out
}

fn optional_window(
    seam: &dyn Seam,
    args: &Value,
    call: &str,
    program: &str,
) -> Result<Option<WinInfo>, CallError> {
    match opt_text(args, "window") {
        Some(_) => find(seam, args, call, program).map(Some),
        None => Ok(None),
    }
}

/// `window.popups`: every popup, menu and dialog open now, with its entries.
fn popups_call(seam: &dyn Seam, args: &Value, program: &str) -> Result<Done, CallError> {
    let only = optional_window(seam, args, "window.popups", program)?;
    done(json!({"popups": popup_list(seam, only.as_ref())}), None)
}

/// A custom QML menu has no `QQuickMenu`: a popup named like a menu counts as one.
fn is_menu(popup: &Value) -> bool {
    popup["popupKind"] == "menu"
        || popup["name"]
            .as_str()
            .is_some_and(|n| n.to_lowercase().contains("menu"))
}

/// `menu.read`: the open menus; or the QML Menu called `menu`, open or not.
fn menu_call(seam: &dyn Seam, args: &Value, program: &str) -> Result<Done, CallError> {
    let only = optional_window(seam, args, "menu.read", program)?;
    let Some(name) = opt_text(args, "menu") else {
        let menus: Vec<Value> = popup_list(seam, only.as_ref())
            .into_iter()
            .filter(is_menu)
            .map(|mut p| {
                p["open"] = json!(true);
                p
            })
            .collect();
        return done(json!({"menus": menus}), None);
    };
    let wins = seam.windows();
    let searched: Vec<&WinInfo> = match &only {
        Some(w) => vec![w],
        None => wins.iter().filter(|w| w.visible).collect(),
    };
    for w in searched {
        if let Some(mut menu) = seam.read_menu(w.ptr, pytext::strip(name)) {
            menu["window"] = json!(w.title);
            return done(json!({"menus": [menu]}), None);
        }
    }
    Err(err(
        format!("No menu {} in the windows.", cw::q(name)),
        "not_found",
    ))
}

/// The most items one `window.find` returns.
pub const FIND_LIMIT_MAX: i64 = 500;

/// `window.find`'s matches of `wanted`: by objectName, by shown text, or (default) the names and,
/// when none has that name, the texts (as `pick_any` does). Indexes into `all`.
fn match_indexes(all: &[(&Item, Vec<&Item>)], wanted: &str, by: &str) -> Vec<usize> {
    let want = pytext::strip(wanted);
    let named = || -> Vec<usize> {
        all.iter()
            .enumerate()
            .filter(|(_, (it, up))| !want.is_empty() && cw::name(it, up) == want)
            .map(|(i, _)| i)
            .collect()
    };
    let texted = || -> Vec<usize> {
        let low = pytext::casefold(want);
        all.iter()
            .enumerate()
            .filter(|(_, (it, up))| {
                if up
                    .iter()
                    .any(|a| matches!(cw::kind(a), Some(Kind::Button | Kind::Check | Kind::Field)))
                {
                    return false;
                }
                let shown = match cw::kind(it) {
                    Some(Kind::Button | Kind::Check) => cw::text_inside(it),
                    Some(Kind::Field) => cw::plain(it.placeholder.as_deref()),
                    Some(Kind::Text) => cw::plain(it.text.as_deref()),
                    None => return false,
                };
                !shown.is_empty() && pytext::casefold(&shown) == low
            })
            .map(|(i, _)| i)
            .collect()
    };
    match by {
        "name" => named(),
        "text" => texted(),
        _ => {
            let by_name = named();
            if by_name.is_empty() {
                texted()
            } else {
                by_name
            }
        }
    }
}

fn match_row(tree: &Tree, it: &Item, up: &[&Item]) -> Value {
    let e = tree.extra(it.id);
    json!({
        "name": cw::name(it, up),
        "text": cw::text_inside(it),
        "kind": cw::kind(it).map_or("item", Kind::as_str),
        "x": e.x, "y": e.y, "width": e.width, "height": e.height,
        "centre": [
            fmt_json(e.x as f64 + e.width as f64 / 2.0),
            fmt_json(e.y as f64 + e.height as f64 / 2.0),
        ],
        "enabled": it.enabled, "visible": e.visible, "focus": e.focus,
        "popup": popup_of(tree, it, up),
    })
}

/// `window.find {window, item, by?, limit?}`: every shown item called `item`, with its geometry.
fn find_call(seam: &dyn Seam, args: &Value, program: &str) -> Result<Done, CallError> {
    let win = find(seam, args, "window.find", program)?;
    let wanted = text_arg(args, "item", "window.find")?;
    let by = match args.get("by") {
        None | Some(Value::Null) => "both",
        Some(Value::String(s)) if s == "name" || s == "text" => s.as_str(),
        _ => return Err(bad("window.find by is name or text.".into())),
    };
    let limit = match args.get("limit") {
        None | Some(Value::Null) => 50,
        Some(v) => match v.as_i64() {
            Some(n @ 1..=FIND_LIMIT_MAX) => n,
            _ => return Err(bad(format!("window.find limit is 1-{FIND_LIMIT_MAX}."))),
        },
    } as usize;
    let tree = tree_of(seam, &win)?;
    let all = cw::walk(&tree.root);
    let rows: Vec<Value> = match_indexes(&all, wanted, by)
        .into_iter()
        .take(limit)
        .map(|i| match_row(&tree, all[i].0, &all[i].1))
        .collect();
    done(json!({"matches": rows}), None)
}

/// The nearest scrolling list at or above item `id` (`own`: the item itself counts).
fn flickable_for(tree: &Tree, id: usize, own: bool) -> Option<usize> {
    let (item, up) = tree.find(id)?;
    let first = own.then_some(item);
    first
        .into_iter()
        .chain(up.iter().rev().copied())
        .find(|it| it.classes & class::FLICKABLE != 0)
        .map(|it| it.id)
}

/// `window.scroll {window, item?, to?, by?, target?}`.
fn scroll_call(seam: &dyn Seam, args: &Value, program: &str) -> Result<Done, CallError> {
    let win = find(seam, args, "window.scroll", program)?;
    let tree = tree_of(seam, &win)?;
    let to = opt_text(args, "to").map(str::to_ascii_lowercase);
    let by = args.get("by").filter(|v| !v.is_null());
    let target_name = opt_text(args, "target");
    if to.is_some() && by.is_some() {
        return Err(bad("window.scroll takes to or by, not both.".into()));
    }
    let (mode, amount) = match (&to, by) {
        (Some(t), None) => match t.as_str() {
            "top" => (1, 0.0),
            "bottom" => (2, 0.0),
            "item" => (3, 0.0),
            _ => return Err(bad("window.scroll to is top, bottom or item.".into())),
        },
        (None, Some(Value::Number(n))) => (0, n.as_f64().unwrap_or(0.0)),
        (None, Some(Value::String(s))) if s == "page" => (4, 1.0),
        (None, Some(Value::String(s))) if s == "-page" => (4, -1.0),
        (None, Some(_)) => {
            return Err(bad(
                "window.scroll by is a number of pixels, \"page\" or \"-page\".".into(),
            ))
        }
        (None, None) if target_name.is_some() => (3, 0.0),
        _ => return Err(bad("window.scroll needs to or by.".into())),
    };
    if mode == 3 && target_name.is_none() {
        return Err(bad("window.scroll to item needs target.".into()));
    }
    let target = target_name
        .map(|n| pick_any(&tree, n, &win.title))
        .transpose()?;
    let named = opt_text(args, "item");
    let shown = named.or(target_name).unwrap_or(&win.title).to_owned();
    let flick = if let Some(n) = named {
        flickable_for(&tree, pick_any(&tree, n, &win.title)?, true)
    } else if let Some(t) = target {
        flickable_for(&tree, t, false)
    } else {
        let lists: Vec<usize> = cw::walk(&tree.root)
            .into_iter()
            .filter(|(it, _)| it.classes & class::FLICKABLE != 0)
            .map(|(it, _)| it.id)
            .collect();
        match lists.len() {
            0 => None,
            1 => Some(lists[0]),
            n => {
                return Err(err(
                    format!(
                        "{n} scrolling lists in {}; name one with item.",
                        cw::q(&win.title)
                    ),
                    "refused",
                ))
            }
        }
    };
    let Some(flick) = flick else {
        return Err(err(
            format!("{} is not in a scrolling list.", cw::q(&shown)),
            "refused",
        ));
    };
    let answer = seam.scroll(flick, mode, amount, target).ok_or_else(|| {
        err(
            format!("{} closed before the call.", cw::q(&shown)),
            "not_found",
        )
    })?;
    if let Some(why) = answer.get("refused").and_then(Value::as_str) {
        return Err(err(why.to_owned(), "refused"));
    }
    let mut result = answer.as_object().cloned().unwrap_or_default();
    result.insert("scrolled".into(), json!(true));
    done(
        Value::Object(result),
        Some(format!(
            "Scrolled {} in {}",
            cw::q(&shown),
            cw::q(&win.title)
        )),
    )
}

/// `window.close_all` (test mode): closes every shown window but the main one, newest first;
/// the ones that stayed (asking about unsaved changes) are listed.
fn close_all_call(seam: &dyn Seam) -> Result<Done, CallError> {
    let wins = seam.windows();
    let titled = cw::titled(
        wins.iter()
            .enumerate()
            .map(|(id, w)| cw::Win {
                id,
                title: w.title.clone(),
                visible: w.visible,
            })
            .collect(),
    );
    let (mut closed, mut stayed) = (Vec::new(), Vec::new());
    for w in titled.iter().rev() {
        let info = &wins[w.id];
        if info.main || !info.visible {
            continue;
        }
        if seam.close_window(info.ptr) {
            stayed.push(info.title.clone());
        } else {
            closed.push(info.title.clone());
        }
    }
    let popups_open = list_call(seam)
        .as_array()
        .map_or(0, |rows| rows.iter().filter(|r| r["popup"] == true).count());
    let log = (!closed.is_empty()).then(|| {
        let names: Vec<String> = closed.iter().map(|t| cw::q(t)).collect();
        format!("Closed windows {}", names.join(", "))
    });
    done(
        json!({"closed": closed, "stayed": stayed, "popups_open": popups_open}),
        log,
    )
}

/// `test.animations {off?}`: from now on (default) a running QML animation is finished before
/// each walk of a window's items.
fn animations_call(seam: &dyn Seam, args: &Value) -> Result<Done, CallError> {
    let off = match args.get("off") {
        None | Some(Value::Null) => true,
        Some(Value::Bool(b)) => *b,
        Some(_) => return Err(bad("test.animations off is true or false.".into())),
    };
    seam.animations_off(off);
    done(json!({"animations": !off}), None)
}

// ---- window.wait: what one look at the window decides ------------------------------------------

/// The longest `window.wait` and its default.
pub const WAIT_MAX_MS: i64 = 30_000;
pub const WAIT_DEFAULT_MS: i64 = 10_000;
/// The gap between two looks.
pub const WAIT_POLL_MS: u64 = 40;
/// How many shown texts a time-out answer lists.
const WAIT_LAST_TEXTS: usize = 40;

/// `timeout_ms` of a `window.wait`, in range.
pub fn wait_timeout_ms(args: &Value) -> Result<u64, CallError> {
    match args.get("timeout_ms") {
        None | Some(Value::Null) => Ok(WAIT_DEFAULT_MS as u64),
        Some(v) => match v.as_i64() {
            Some(n @ 1..=WAIT_MAX_MS) => Ok(n as u64),
            _ => Err(bad(format!("window.wait timeout_ms is 1-{WAIT_MAX_MS}."))),
        },
    }
}

/// One `window.wait`'s condition and what it has seen; [`Waiter::poll`] is one look. The loop
/// around it (real-time sleeps between looks, one main-thread hop per look) is the app's.
#[derive(Debug)]
pub struct Waiter {
    window: String,
    program: String,
    item: Option<String>,
    text: Option<String>,
    popup: Option<String>,
    enabled: Option<bool>,
    gone: bool,
    stable: bool,
    seen: bool,
    prev: Option<Tree>,
    last: Vec<String>,
}

impl Waiter {
    pub fn new(args: &Value, program: &str) -> Result<Self, CallError> {
        let window = text_arg(args, "window", "window.wait")?.to_owned();
        let flag = |key: &str| -> Result<bool, CallError> {
            match args.get(key) {
                None | Some(Value::Null) => Ok(false),
                Some(Value::Bool(b)) => Ok(*b),
                Some(_) => Err(bad(format!("window.wait {key} is true or false."))),
            }
        };
        let enabled = match args.get("enabled") {
            None | Some(Value::Null) => None,
            Some(Value::Bool(b)) => Some(*b),
            Some(_) => return Err(bad("window.wait enabled is true or false.".into())),
        };
        let (gone, stable) = (flag("gone")?, flag("stable")?);
        let item = opt_text(args, "item").map(str::to_owned);
        if enabled.is_some() && item.is_none() {
            return Err(bad("window.wait enabled needs item.".into()));
        }
        if enabled.is_some() && gone {
            return Err(bad("window.wait takes enabled or gone, not both.".into()));
        }
        wait_timeout_ms(args)?;
        Ok(Self {
            window,
            program: program.to_owned(),
            item,
            text: opt_text(args, "text").map(str::to_owned),
            popup: opt_text(args, "popup").map(str::to_owned),
            enabled,
            gone,
            stable,
            seen: false,
            prev: None,
            last: Vec::new(),
        })
    }

    /// What the call waited for, in words.
    fn describe(&self) -> String {
        let mut parts = Vec::new();
        if let Some(i) = &self.item {
            parts.push(format!("item {}", cw::q(i)));
        }
        if let Some(t) = &self.text {
            parts.push(format!("text {}", cw::q(t)));
        }
        if let Some(p) = &self.popup {
            parts.push(format!("popup {}", cw::q(p)));
        }
        if let Some(e) = self.enabled {
            parts.push(if e { "turned on" } else { "turned off" }.to_owned());
        }
        if parts.is_empty() {
            parts.push("the window".into());
        }
        let what = parts.join(" and ");
        let what = if self.gone {
            format!("{what} to go")
        } else {
            format!("{what} to show")
        };
        if self.stable {
            format!("{what} and stay still")
        } else {
            what
        }
    }

    /// The time-out answer: what was waited for and what the window showed last.
    pub fn timeout_error(&self, waited_ms: u64) -> CallError {
        let seen = if self.last.is_empty() {
            "nothing shown".to_owned()
        } else {
            self.last.join(" | ")
        };
        err(
            format!(
                "Waited {waited_ms} ms in {} for {}; last seen: {seen}.",
                cw::q(&self.window),
                self.describe()
            ),
            "timeout",
        )
    }

    /// One look: Ok(Some(answer)) when the condition holds, Ok(None) to look again, an error
    /// when the window closed under the wait.
    pub fn poll(&mut self, seam: &dyn Seam) -> Result<Option<Value>, CallError> {
        let found = find(
            seam,
            &json!({"window": self.window}),
            "window.wait",
            &self.program,
        );
        let tree = found
            .as_ref()
            .ok()
            .filter(|w| w.visible)
            .and_then(|w| seam.items(w.ptr));
        let Some(tree) = tree else {
            // Not shown (yet, or any more).
            if self.gone {
                // The window is gone, so is everything in it.
                return Ok(Some(json!({"matched": true, "items": []})));
            }
            if self.seen {
                return Err(err(
                    format!("{} closed while waiting.", cw::q(&self.window)),
                    "not_found",
                ));
            }
            self.last = vec![format!("{} isn't shown", cw::q(&self.window))];
            return Ok(None);
        };
        self.seen = true;
        let all = cw::walk(&tree.root);
        let mut rows = Vec::new();
        let mut holds = Vec::new();
        if let Some(name) = &self.item {
            let hits = match_indexes(&all, name, "both");
            let on = match self.enabled {
                Some(want) => hits.iter().any(|&i| all[i].0.enabled == want),
                None => !hits.is_empty(),
            };
            holds.push(on);
            if on {
                rows = hits
                    .iter()
                    .take(WAIT_LAST_TEXTS)
                    .map(|&i| match_row(&tree, all[i].0, &all[i].1))
                    .collect();
            }
        }
        let shown: Vec<cw::Row> = cw::read_items(&tree.root);
        if let Some(text) = &self.text {
            let low = pytext::casefold(text);
            holds.push(shown.iter().any(|r| {
                pytext::casefold(&r.text).contains(&low)
                    || r.placeholder
                        .as_deref()
                        .is_some_and(|p| pytext::casefold(p).contains(&low))
            }));
        }
        if let Some(name) = &self.popup {
            let low = pytext::casefold(name);
            // The popup's name or its kind (S117) matches.
            holds.push(all.iter().any(|(it, _)| {
                it.classes & class::POPUP != 0 && {
                    let e = tree.extra(it.id);
                    pytext::casefold(&e.popup.clone().unwrap_or_else(|| "popup".into())) == low
                        || pytext::casefold(&kind_text(&e)) == low
                }
            }));
        }
        self.last = shown
            .iter()
            .map(|r| r.text.clone())
            .filter(|t| !t.is_empty())
            .take(WAIT_LAST_TEXTS)
            .collect();
        let met = if self.gone {
            // Nothing named: the window itself must go, and it is still shown here (the
            // not-shown case returned above), so an empty list is never vacuously met.
            !holds.is_empty() && holds.iter().all(|h| !h)
        } else {
            holds.iter().all(|h| *h)
        };
        let still = self.prev.as_ref() == Some(&tree);
        self.prev = Some(tree);
        if met && (!self.stable || still) {
            return Ok(Some(json!({"matched": true, "items": rows})));
        }
        Ok(None)
    }
}

// ---- window.errors: Qt's warnings and QML's errors -------------------------------------------

/// How many messages the ring keeps.
pub const ERROR_RING_MAX: usize = 500;

/// Messages known to be harmless (a part of the line, any case); listed only with `all`.
/// The off-screen platform's notes; more are added as the first full run shows them.
pub const BENIGN: [&str; 2] = [
    "This plugin does not support propagateSizeHints",
    "This plugin does not support grabbing the keyboard",
];

/// One recorded Qt message.
#[derive(Clone, Debug, PartialEq)]
pub struct ErrorEntry {
    pub seq: u64,
    /// "warning", "critical" or "fatal".
    pub level: &'static str,
    /// The QML file the line names ("WindowHistory.qml"), "" for none.
    pub component: String,
    pub line: u32,
    pub text: String,
}

/// The last [`ERROR_RING_MAX`] warnings, criticals and fatals Qt wrote.
#[derive(Debug, Default)]
pub struct ErrorRing {
    last: u64,
    entries: VecDeque<ErrorEntry>,
}

/// The QML file and line a message names (`file:///x/Foo.qml:12:5: TypeError ...`).
fn split_location(line: &str) -> (String, u32) {
    let Some(at) = line.find(".qml:") else {
        return (String::new(), 0);
    };
    let head = &line[..at + 4];
    let start = head
        .char_indices()
        .rev()
        .find(|(_, c)| c.is_whitespace())
        .map_or(0, |(i, c)| i + c.len_utf8());
    let path = &head[start..];
    let file = path.rsplit(['/', '\\']).next().unwrap_or(path);
    let digits: String = line[at + 5..]
        .chars()
        .take_while(char::is_ascii_digit)
        .collect();
    (file.to_owned(), digits.parse().unwrap_or(0))
}

impl ErrorRing {
    pub const fn new() -> Self {
        Self {
            last: 0,
            entries: VecDeque::new(),
        }
    }

    /// Notes a Qt message: `level` is Qt's `QtMsgType` (1 warning, 2 critical, 3 fatal; debug
    /// and info lines are not kept).
    pub fn record(&mut self, level: i32, line: &str) {
        let level = match level {
            1 => "warning",
            2 => "critical",
            3 => "fatal",
            _ => return,
        };
        self.last += 1;
        let (component, at) = split_location(line);
        if self.entries.len() >= ERROR_RING_MAX {
            self.entries.pop_front();
        }
        self.entries.push_back(ErrorEntry {
            seq: self.last,
            level,
            component,
            line: at,
            text: line.to_owned(),
        });
    }

    /// The highest number given so far (0: none yet).
    pub fn last(&self) -> u64 {
        self.last
    }

    /// The entries after `since`.
    pub fn after(&self, since: u64) -> Vec<ErrorEntry> {
        self.entries
            .iter()
            .filter(|e| e.seq > since)
            .cloned()
            .collect()
    }

    pub fn clear(&mut self) {
        self.entries.clear();
    }
}

/// Qt's messages since the program started.
static ERRORS: Mutex<ErrorRing> = Mutex::new(ErrorRing::new());

fn ring() -> std::sync::MutexGuard<'static, ErrorRing> {
    ERRORS
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// Qt's message handler calls this with every message (any thread).
pub fn record_message(level: i32, line: &str) {
    ring().record(level, line);
}

fn is_benign(text: &str, allow: &[String]) -> bool {
    let low = pytext::casefold(text);
    BENIGN
        .iter()
        .map(|b| pytext::casefold(b))
        .chain(allow.iter().map(|a| pytext::casefold(a)))
        .any(|b| !b.is_empty() && low.contains(&b))
}

/// `window.errors {since?, clear?, all?, window?, component?, allow?}`.
fn errors_call(seam: &dyn Seam, args: &Value, program: &str) -> Result<Done, CallError> {
    let since = match args.get("since") {
        None | Some(Value::Null) => 0,
        Some(v) => v
            .as_u64()
            .ok_or_else(|| bad("window.errors since is a number from 0 up.".into()))?,
    };
    let flag = |key: &str| -> Result<bool, CallError> {
        match args.get(key) {
            None | Some(Value::Null) => Ok(false),
            Some(Value::Bool(b)) => Ok(*b),
            Some(_) => Err(bad(format!("window.errors {key} is true or false."))),
        }
    };
    let (clear, all) = (flag("clear")?, flag("all")?);
    let allow: Vec<String> = match args.get("allow") {
        None | Some(Value::Null) => Vec::new(),
        Some(Value::Array(a)) => a
            .iter()
            .map(|v| {
                v.as_str()
                    .map(str::to_owned)
                    .ok_or_else(|| bad("window.errors allow is a list of texts.".into()))
            })
            .collect::<Result<_, _>>()?,
        Some(_) => return Err(bad("window.errors allow is a list of texts.".into())),
    };
    let component = opt_text(args, "component").map(pytext::casefold);
    // A window's errors: lines naming the QML file it was made from, or its title.
    let window = match opt_text(args, "window") {
        Some(_) => {
            let w = find(seam, args, "window.errors", program)?;
            Some((
                seam.window_source(w.ptr).map(|s| pytext::casefold(&s)),
                pytext::casefold(&w.title),
            ))
        }
        None => None,
    };
    let (entries, last) = {
        let mut ring = ring();
        let entries = ring.after(since);
        let last = ring.last();
        if clear {
            ring.clear();
        }
        (entries, last)
    };
    let mut hidden = 0;
    let mut rows = Vec::new();
    for e in entries {
        if let Some(c) = &component {
            if !pytext::casefold(&e.component).contains(c.as_str()) {
                continue;
            }
        }
        if let Some((source, title)) = &window {
            let by_file = source
                .as_ref()
                .is_some_and(|s| !e.component.is_empty() && pytext::casefold(&e.component) == *s);
            let by_title = !title.is_empty() && pytext::casefold(&e.text).contains(title.as_str());
            if !by_file && !by_title {
                continue;
            }
        }
        let benign = is_benign(&e.text, &allow);
        if benign && !all {
            hidden += 1;
            continue;
        }
        rows.push(json!({
            "seq": e.seq, "level": e.level, "component": e.component, "line": e.line,
            "text": e.text, "benign": benign,
        }));
    }
    done(
        json!({"errors": rows, "next": last, "hidden_benign": hidden}),
        None,
    )
}

/// The window tools' names (S39-S44) and the test-mode one (S45).
pub const WINDOW_CALLS: [&str; 9] = [
    "window.close",
    "window.press",
    "window.type",
    "window.screenshot",
    "window.key",
    "window.click",
    "window.drag",
    "window.resize",
    "window.set",
];
pub const TEST_CALLS: [&str; 4] = [
    "test.clipboard",
    "test.fire_timers",
    "test.animations",
    "window.close_all",
];
/// Batch 1 window calls open in every mode (`window.wait` has its own loop in the app).
pub const READ_CALLS: [&str; 6] = [
    "window.popups",
    "menu.read",
    "window.errors",
    "window.find",
    "window.scroll",
    "window.wait",
];

/// Runs tool `name` (or `window.read` with details) with `args` (a JSON object); `program`
/// is the program's title (windows may be named by their title bar text).
pub fn call(seam: &dyn Seam, name: &str, args: &Value, program: &str) -> Result<Done, CallError> {
    match name {
        "window.list" => done(list_call(seam), None),
        "window.key" => key_call(seam, args, program),
        "window.click" => click_call(seam, args, program),
        "window.drag" => drag_call(seam, args, program),
        "window.resize" => resize_call(seam, args, program),
        "window.set" => set_call(seam, args, program),
        "window.close" => close_call(seam, args, program),
        "window.press" => press_call(seam, args, program),
        "window.type" => type_call(seam, args, program),
        "window.screenshot" => screenshot_call(seam, args, program),
        "window.read" if args.get("details").is_some_and(truthy) => read_call(seam, args, program),
        "window.read" => read_plain_call(seam, args, program),
        "window.popups" => popups_call(seam, args, program),
        "menu.read" => menu_call(seam, args, program),
        "window.errors" => errors_call(seam, args, program),
        "window.find" => find_call(seam, args, program),
        "window.scroll" => scroll_call(seam, args, program),
        "window.close_all" => close_all_call(seam),
        "test.animations" => animations_call(seam, args),
        "test.clipboard" => clipboard_call(seam, args),
        "test.fire_timers" => fire_timers_call(seam, args, program),
        _ => Err(err(
            format!("No call called {}.", cw::q(name)),
            "unknown_call",
        )),
    }
}

#[cfg(feature = "qt_base")]
pub mod qt {
    //! [`Seam`] over the Qt shim (`gremlin_ui_shim::window_tools_ffi`).

    use gremlin_core::notices::MainThread;
    use gremlin_ui_shim::window_tools_ffi as ffi;
    use serde_json::Value;

    use super::{parse_tree, KeyPress, Seam, Tree, WinInfo};

    pub struct QtSeam;

    /// The titles of the shown windows with unsaved edits (`program.exit`); main thread.
    pub fn unsaved_windows() -> Vec<String> {
        parse(&ffi::unsaved_windows_json())
            .and_then(|v| v.as_array().cloned())
            .unwrap_or_default()
            .iter()
            .filter_map(|t| t.as_str().map(str::to_owned))
            .collect()
    }

    fn parse(text: &str) -> Option<Value> {
        serde_json::from_str::<Value>(text)
            .ok()
            .filter(|v| !v.is_null())
    }

    impl Seam for QtSeam {
        fn windows(&self) -> Vec<WinInfo> {
            parse(&ffi::windows_json())
                .and_then(|v| v.as_array().cloned())
                .unwrap_or_default()
                .iter()
                .map(|w| WinInfo {
                    ptr: w["ptr"].as_str().and_then(|p| p.parse().ok()).unwrap_or(0),
                    title: w["title"].as_str().unwrap_or("").to_owned(),
                    visible: w["visible"].as_bool().unwrap_or(false),
                    main: w["main"].as_bool().unwrap_or(false),
                })
                .collect()
        }

        fn items(&self, window: usize) -> Option<Tree> {
            parse_tree(&ffi::items_json(window))
        }

        fn geometry(&self, window: usize) -> Option<(i64, i64, i64, i64)> {
            let v = parse(&ffi::window_geometry(window))?;
            let n = |k: &str| v[k].as_i64().unwrap_or(0);
            Some((n("x"), n("y"), n("width"), n("height")))
        }

        fn focused_id(&self, window: usize) -> Option<usize> {
            usize::try_from(ffi::focused_id(window)).ok()
        }

        fn activate(&self, window: usize) {
            ffi::activate(window);
        }

        fn focus_item(&self, id: usize) -> bool {
            i32::try_from(id).is_ok_and(ffi::focus_item)
        }

        fn key(&self, window: usize, key: &KeyPress, press: bool) {
            ffi::key(window, key.key, key.modifiers, &key.text, press);
        }

        fn mouse(
            &self,
            window: usize,
            kind: i32,
            x: f64,
            y: f64,
            button: i32,
            held: i32,
            gap: i32,
        ) {
            ffi::mouse(window, kind, x, y, button, held, gap);
        }

        fn resize(&self, window: usize, width: i32, height: i32) -> Option<(i64, i64)> {
            let text = ffi::resize(window, width, height);
            let (w, h) = text.split_once('x')?;
            Some((w.parse().ok()?, h.parse().ok()?))
        }

        fn set_value(
            &self,
            id: usize,
            kind: i32,
            text: &str,
            number: f64,
            by_index: bool,
        ) -> Option<Value> {
            parse(&ffi::set_value(
                i32::try_from(id).ok()?,
                kind,
                text,
                number,
                by_index,
            ))
        }

        fn platform(&self) -> String {
            ffi::platform_name()
        }

        fn clipboard_text(&self) -> Option<String> {
            let mut out = String::new();
            ffi::clipboard_text(&mut out).then_some(out)
        }

        fn close_window(&self, window: usize) -> bool {
            ffi::close_window(window)
        }

        fn press_later(&self, id: usize) {
            let Ok(id) = i32::try_from(id) else { return };
            let held = ffi::hold_item(id);
            // The reply goes first; the click runs on Qt's main thread once it is back there.
            crate::main_thread_qt::QtMainThread.post(Box::new(move || {
                if !ffi::click_held(held) {
                    // Python's wrapper raised a shiboken warning here (no traceback, 2026-12-12).
                    ::log::warn!(target: "system", "API press: the item was gone before the click.");
                }
            }));
        }

        fn field_text(&self, id: usize) -> Option<Option<String>> {
            let v = parse(&ffi::field_text(i32::try_from(id).ok()?))?;
            Some(v.get(0)?.as_str().map(str::to_owned))
        }

        fn type_keys(&self, id: usize, text: &str) {
            if let Ok(id) = i32::try_from(id) {
                ffi::type_keys(id, text);
            }
        }

        fn set_text(&self, id: usize, text: &str) {
            if let Ok(id) = i32::try_from(id) {
                ffi::set_text(id, text);
            }
        }

        fn finish_edit(&self, id: usize, in_spin_box: bool) {
            if let Ok(id) = i32::try_from(id) {
                ffi::finish_edit(id, in_spin_box);
            }
        }

        fn folder_of(&self, path: &str) -> (bool, String) {
            let text = ffi::folder_of(path);
            let (flag, rest) = text.split_at(1.min(text.len()));
            (flag == "1", rest.to_owned())
        }

        fn grab(&self, window: usize, path: &str) -> String {
            ffi::grab_window(window, path)
        }

        fn clipboard_set(&self, text: &str) -> bool {
            ffi::clipboard_set_text(text)
        }

        fn grab_rect(&self, window: usize, path: &str, rect: (i64, i64, i64, i64)) -> String {
            let n = |v: i64| i32::try_from(v).unwrap_or(0);
            ffi::grab_window_rect(window, path, n(rect.0), n(rect.1), n(rect.2), n(rect.3))
        }

        fn scroll(
            &self,
            id: usize,
            mode: i32,
            amount: f64,
            target: Option<usize>,
        ) -> Option<Value> {
            let target = target.and_then(|t| i32::try_from(t).ok()).unwrap_or(-1);
            parse(&ffi::scroll_item(
                i32::try_from(id).ok()?,
                mode,
                amount,
                target,
            ))
        }

        fn read_menu(&self, window: usize, name: &str) -> Option<Value> {
            parse(&ffi::menu_read(window, name))
        }

        fn window_source(&self, window: usize) -> Option<String> {
            let text = ffi::window_source(window);
            (!text.is_empty()).then_some(text)
        }

        fn animations_off(&self, off: bool) {
            ffi::animations_set(off);
        }

        fn fire_timers(&self, window: usize, name: &str) -> Option<i64> {
            let fired = ffi::fire_timers(window, name);
            (fired >= 0).then_some(i64::from(fired))
        }
    }
}

#[cfg(test)]
#[path = "tools_tests.rs"]
mod tests;
