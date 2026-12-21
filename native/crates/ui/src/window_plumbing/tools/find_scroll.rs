// SPDX-License-Identifier: GPL-3.0-only

//! `window.find` and `window.scroll`, and the two test calls `window.close_all` and
//! `test.animations`.

use gremlin_core::pytext;
use serde_json::{json, Value};

use super::input_calls::fmt_json;
use super::popup_calls::opt_text;
use super::seam::{done, find, text_arg, tree_of, Done, Seam};
use super::tree::{list_call, pick_any, popup_of, Tree};
use super::{bad, class, err};
use crate::window_plumbing::windows as cw;
use crate::window_plumbing::windows::{CallError, Item, Kind};

/// The most items one `window.find` returns.
pub const FIND_LIMIT_MAX: i64 = 500;

/// `window.find`'s matches of `wanted`: by objectName, by shown text, or (default) the names and,
/// when none has that name, the texts (as `pick_any` does). Indexes into `all`.
pub(super) fn match_indexes(all: &[(&Item, Vec<&Item>)], wanted: &str, by: &str) -> Vec<usize> {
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

pub(super) fn match_row(tree: &Tree, it: &Item, up: &[&Item]) -> Value {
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
pub(super) fn find_call(seam: &dyn Seam, args: &Value, program: &str) -> Result<Done, CallError> {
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
pub(super) fn scroll_call(seam: &dyn Seam, args: &Value, program: &str) -> Result<Done, CallError> {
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
pub(super) fn close_all_call(seam: &dyn Seam) -> Result<Done, CallError> {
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
pub(super) fn animations_call(seam: &dyn Seam, args: &Value) -> Result<Done, CallError> {
    let off = match args.get("off") {
        None | Some(Value::Null) => true,
        Some(Value::Bool(b)) => *b,
        Some(_) => return Err(bad("test.animations off is true or false.".into())),
    };
    seam.animations_off(off);
    done(json!({"animations": !off}), None)
}
