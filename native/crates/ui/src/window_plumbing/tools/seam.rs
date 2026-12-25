// SPDX-License-Identifier: GPL-3.0-only

//! The [`Seam`] (what the Qt side answers), [`WinInfo`], [`Done`] and the helpers every call uses
//! to find a window, read its tree and turn an item or point into a position.

use gremlin_core::pytext;
use serde_json::Value;

use super::keys::{fmt_num, point_text, KeyPress, Target};
use super::tree::{label, pick_any, Tree};
use super::{bad, err};
use crate::window_plumbing::windows as cw;
use crate::window_plumbing::windows::CallError;

/// One of the program's QQuickWindows.
#[derive(Clone, Debug, PartialEq)]
pub struct WinInfo {
    pub ptr: usize,
    pub title: String,
    pub visible: bool,
    pub main: bool,
    /// The key the window declares its actions under (`flowEditor`, `flowShortcuts`), "" when
    /// it has none; `action.list` and `action.run` already take it as the window name.
    pub key: String,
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
    /// The Binding Flow Editor's chart JSON text (13 S42): the `chartJson` property of the
    /// window's one `FlowEditor` object (the string the canvas draws from, not a copy); None
    /// when the window has no such object.
    fn flow_chart_json(&self, window: usize) -> Option<String>;
    /// Test mode: from now on a running QML animation is finished before each item walk.
    fn animations_off(&self, off: bool);
}

/// A call's answer and the system log line it writes (" by API" is the caller's).
#[derive(Clone, Debug, PartialEq)]
pub struct Done {
    pub result: Value,
    pub log: Option<String>,
}

pub(super) fn done(result: Value, log: Option<String>) -> Result<Done, CallError> {
    Ok(Done { result, log })
}

pub(super) fn text_arg<'a>(args: &'a Value, key: &str, call: &str) -> Result<&'a str, CallError> {
    match args.get(key) {
        Some(Value::String(s)) if !pytext::strip(s).is_empty() => Ok(s),
        _ => Err(bad(format!("{call} needs {key}."))),
    }
}

/// The one window whose key is `wanted` (any case; a shown one before a hidden one): a key
/// is looked at before any title, as `action.list` does. None when no window or several shown
/// ones have it (the title search then names the problem).
pub(super) fn by_key(all: &[WinInfo], wanted: &str) -> Option<usize> {
    let want = pytext::casefold(pytext::strip(wanted));
    if want.is_empty() {
        return None;
    }
    let keyed: Vec<usize> = (0..all.len())
        .filter(|&i| !all[i].key.is_empty() && pytext::casefold(&all[i].key) == want)
        .collect();
    let shown: Vec<usize> = keyed.iter().copied().filter(|&i| all[i].visible).collect();
    let pool = if shown.is_empty() { keyed } else { shown };
    (pool.len() == 1).then(|| pool[0])
}

pub(super) fn find(
    seam: &dyn Seam,
    args: &Value,
    call: &str,
    program: &str,
) -> Result<WinInfo, CallError> {
    let wanted = text_arg(args, "window", call)?;
    let all = seam.windows();
    if let Some(i) = by_key(&all, wanted) {
        return Ok(all[i].clone());
    }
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

pub(super) fn tree_of(seam: &dyn Seam, win: &WinInfo) -> Result<Tree, CallError> {
    seam.items(win.ptr).ok_or_else(|| {
        err(
            format!("{} closed before the call.", cw::q(&win.title)),
            "not_found",
        )
    })
}

/// A shown, turned-on item by name: (id, its label, its centre).
pub(super) fn item_at(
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
pub(super) fn point_of(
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
