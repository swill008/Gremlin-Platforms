// SPDX-License-Identifier: GPL-3.0-only

//! The item tree the Qt side sends ([`Tree`], [`Extra`]), naming and picking items (`label`,
//! `pick_any`) and the rows `window.list` and the `window.read` details give (13 S42).

use gremlin_core::pytext;
use serde_json::{json, Map, Value};

use super::seam::Seam;
use super::{class, err};
use crate::window_plumbing::windows as cw;
use crate::window_plumbing::windows::{CallError, Item, Kind};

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
    pub(super) fn extra(&self, id: usize) -> Extra {
        self.extra.get(id).cloned().unwrap_or_default()
    }

    /// Item `id` and its ancestors (nearest last).
    pub(super) fn find(&self, id: usize) -> Option<(&Item, Vec<&Item>)> {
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
pub(super) fn popup_of(tree: &Tree, item: &Item, up: &[&Item]) -> String {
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
pub(super) fn kind_text(e: &Extra) -> String {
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
