// SPDX-License-Identifier: GPL-3.0-only

//! The control API's window tools for the screen tests (13 S38-S45, D-RUST-J-WINDOW-TOOLS):
//! `window.key`, `window.click`, `window.drag`, `window.resize`, `window.set`, the details of
//! `window.read` and `test.clipboard`. The rules (naming and picking items, key names,
//! points, answers, error texts and log lines) are here, Qt-free, over a [`Seam`]; the Qt
//! half is `gremlin_ui_shim::window_tools_ffi` (`ui_shim/src/window_tools.cpp`), reached by
//! [`qt::QtSeam`]. The program calls [`call`] with its windows. Names and errors follow `windows.rs` (13 S25, S27).

use gremlin_core::pytext;
use serde_json::{json, Map, Value};

use super::windows::{self as cw, CallError, Item, Kind};

/// Class bits beyond [`cw::class`], as `ui_shim/src/window_tools.cpp` sets them.
pub mod class {
    pub const COMBO_BOX: u32 = 128; // QQuickComboBox
    pub const SLIDER: u32 = 256; // QQuickSlider
    pub const TAB_BAR: u32 = 512; // QQuickTabBar
    pub const POPUP: u32 = 1024; // QQuickPopupItem (a Popup's or Menu's item)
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
    pub selected: bool,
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
        selected: v["selected"].as_bool().unwrap_or(false),
        tooltip: v["tooltip"].as_str().unwrap_or("").to_owned(),
        popup: text("popup"),
        value: v["value"].clone(),
        visible: v["visible"].as_bool().unwrap_or(true),
        opacity: v["opacity"].as_f64().unwrap_or(1.0),
        open: v["open"].as_bool(),
        panel_width: v["panelWidth"].as_f64(),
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
        }
        None => {
            row.insert("name".into(), json!(cw::name(item, up)));
            row.insert("text".into(), json!(cw::text_inside(item)));
            row.insert("enabled".into(), json!(item.enabled));
        }
    }
    row.insert("x".into(), json!(e.x));
    row.insert("y".into(), json!(e.y));
    row.insert("width".into(), json!(e.width));
    row.insert("height".into(), json!(e.height));
    row.insert("focus".into(), json!(e.focus));
    row.insert("color".into(), json!(e.color));
    row.insert("selected".into(), json!(e.selected));
    row.insert("tooltip".into(), json!(e.tooltip));
    row.insert("popup".into(), json!(popup_of(tree, item, up)));
    row.insert("value".into(), e.value);
    row.insert("visible".into(), json!(e.visible));
    row.insert("opacity".into(), json!(e.opacity));
    if let (Some(open), Some(width)) = (e.open, e.panel_width) {
        row.insert("open".into(), json!(open));
        row.insert("panelWidth".into(), json!(width));
    }
    Value::Object(row)
}

/// `window.read`'s rows with the details (S42): the rows of [`cw::read_items`] in the same
/// order, plus a row of kind `item` for every other shown item with an objectName.
pub fn detail_rows(tree: &Tree) -> Vec<Value> {
    let mut rows = Vec::new();
    let mut stack: Vec<(&Item, Vec<&Item>)> = vec![(&tree.root, Vec::new())];
    while let Some((it, up)) = stack.pop() {
        if let Some(k) = cw::kind(it) {
            let r = cw::row(it, &up, k);
            if k != Kind::Text || !r.text.is_empty() {
                rows.push(detail_row(tree, it, &up, k.as_str(), Some(r)));
            }
            if k != Kind::Text {
                continue;
            }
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
    /// kind 1 combo box, 2 spin box, 3 slider, 4 tab bar; JSON {"value"} or {"missing": true}.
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

/// The `window.set` kind of an item (1 combo box, 2 spin box, 3 slider, 4 tab bar).
pub fn set_kind(item: &Item) -> Option<i32> {
    [
        (class::COMBO_BOX, 1),
        (cw::class::SPIN_BOX, 2),
        (class::SLIDER, 3),
        (class::TAB_BAR, 4),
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
    let grabbed = seam.grab(win.ptr, path);
    match grabbed.as_str() {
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
            done(json!({"path": path, "width": w, "height": h}), None)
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
pub const TEST_CALLS: [&str; 2] = ["test.clipboard", "test.fire_timers"];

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

        fn fire_timers(&self, window: usize, name: &str) -> Option<i64> {
            let fired = ffi::fire_timers(window, name);
            (fired >= 0).then_some(i64::from(fired))
        }
    }
}

#[cfg(test)]
#[path = "tools_tests.rs"]
mod tests;
