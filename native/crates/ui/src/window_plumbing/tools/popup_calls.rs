// SPDX-License-Identifier: GPL-3.0-only

//! `window.popups` and `menu.read`: the shown popups, their entries and the menu lookup.

use gremlin_core::pytext;
use serde_json::{json, Map, Value};

use super::seam::{done, find, Done, Seam, WinInfo};
use super::tree::{kind_text, Extra, Tree};
use super::{class, err};
use crate::window_plumbing::windows as cw;
use crate::window_plumbing::windows::{CallError, Item, Kind};

pub(super) fn opt_text<'a>(args: &'a Value, key: &str) -> Option<&'a str> {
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
pub(super) fn popups_call(seam: &dyn Seam, args: &Value, program: &str) -> Result<Done, CallError> {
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
pub(super) fn menu_call(seam: &dyn Seam, args: &Value, program: &str) -> Result<Done, CallError> {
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
