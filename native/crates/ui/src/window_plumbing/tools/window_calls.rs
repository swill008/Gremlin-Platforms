// SPDX-License-Identifier: GPL-3.0-only

//! `window.open` ([`Command`], [`Commands`]), `window.close`, `window.press`, `window.type`,
//! `window.screenshot`, the plain `window.read`, `test.clipboard` and `test.fire_timers` (13 S18,
//! S25-S29, S45).

use gremlin_core::device_match::{self, Candidate};
use gremlin_core::pytext;
use serde_json::{json, Map, Value};

use super::input_calls::value_text;
use super::popup_calls::opt_text;
use super::seam::{done, find, text_arg, tree_of, Done, Seam};
use super::tree::{label, pick_any};
use super::{bad, err, NOT_OFFSCREEN};
use crate::window_plumbing::windows as cw;
use crate::window_plumbing::windows::{CallError, Item, Kind};

/// A main window menu command, or a page or editor open id, as `window.open` needs it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Command {
    pub id: String,
    /// The command opens a window (`"window": true` in the list).
    pub window: bool,
    /// "" for a menu command; "page" or "editor" for an open id (13 S143).
    pub kind: String,
    /// The arguments an open id needs, all required (device, binding); none for a menu command.
    pub args: Vec<String>,
    /// The arguments the command may be given and does not need (a menu command that can show
    /// one thing: the Binding Flow Editor's device, control and mode, 13 S162).
    pub optional: Vec<String>,
}

/// The main window's menu commands (`Backend.command_list` / `run_command_id`) and its page and
/// editor open ids (`Backend.open_id_list` / `run_open_id`, 13 S143).
pub trait Commands {
    /// The menu commands (`kind` empty) and the open ids (`kind` "page" or "editor").
    fn list(&self) -> Result<Vec<Command>, CallError>;
    /// Runs a command, or opens a page or editor with its arguments; false when it can't be
    /// used or shown now.
    fn run(&self, row: &Command, args: &Map<String, Value>) -> Result<bool, CallError>;
    /// The devices a `device` argument can name: each id with its shown name and label, the
    /// built-in Keyboard and Logical Device too.
    fn devices(&self) -> Result<Vec<Candidate>, CallError>;
}

/// The two lists `window.open`'s unknown-id error names (13 S143).
fn lists_text(rows: &[Command]) -> String {
    let windows: Vec<String> = rows
        .iter()
        .filter(|r| r.kind.is_empty() && r.window)
        .map(shown_with_args)
        .collect();
    let opens: Vec<String> = rows
        .iter()
        .filter(|r| !r.kind.is_empty())
        .map(shown_with_args)
        .collect();
    format!(
        "Menu windows: {}. Pages and editors: {}.",
        windows.join(", "),
        opens.join(", ")
    )
}

/// A row as the unknown-id error names it: its id, then its arguments in brackets, the ones
/// it may do without marked with a question mark.
fn shown_with_args(row: &Command) -> String {
    let names: Vec<String> = row
        .args
        .iter()
        .cloned()
        .chain(row.optional.iter().map(|o| format!("{o}?")))
        .collect();
    if names.is_empty() {
        row.id.clone()
    } else {
        format!("{} ({})", row.id, names.join(", "))
    }
}

/// The arguments `window.open` was given: exactly the ones the id declares, every required one
/// present.
fn open_args(row: &Command, args: &Value) -> Result<Map<String, Value>, CallError> {
    let given = match args.get("args") {
        None | Some(Value::Null) => Map::new(),
        Some(Value::Object(m)) => m.clone(),
        Some(_) => return Err(bad("window.open args must be an object.".into())),
    };
    let takes: Vec<&String> = row.args.iter().chain(row.optional.iter()).collect();
    if row.kind.is_empty() && takes.is_empty() {
        if !given.is_empty() {
            return Err(bad(format!("{} takes no args.", cw::q(&row.id))));
        }
        return Ok(given);
    }
    if let Some(extra) = given.keys().find(|k| !takes.contains(k)) {
        let takes = if takes.is_empty() {
            "no args".to_owned()
        } else {
            takes
                .iter()
                .map(|t| t.as_str())
                .collect::<Vec<_>>()
                .join(", ")
        };
        return Err(bad(format!(
            "{} takes {takes}, not {}.",
            cw::q(&row.id),
            cw::q(extra)
        )));
    }
    for name in &row.args {
        let ok = matches!(given.get(name), Some(Value::String(s)) if !pytext::strip(s).is_empty());
        if !ok {
            return Err(bad(format!("{} needs args.{name}.", cw::q(&row.id))));
        }
    }
    Ok(given)
}

/// `window.open`: runs a main window command whose row says it opens a window, or opens a
/// page or editor by its open id (13 S143); it answers when the page shows.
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
            format!(
                "No window, page or editor called {}. {}",
                cw::q(id),
                lists_text(&rows)
            ),
            "not_found",
        ));
    };
    if row.kind.is_empty() && !row.window {
        return Err(err(
            format!(
                "{} opens no window; run it with command.run (gremlin-ctl run-command).",
                cw::q(id)
            ),
            "refused",
        ));
    }
    let mut given = open_args(row, args)?;
    // 13 S124, S143, S162: a `device` is its id or its shown name, found by the one device
    // match before any page or editor looks; a device that isn't there is `not_found`, never
    // "can't be shown now".
    if let Some(Value::String(asked)) = given.get("device") {
        let found = device_match::find(&commands.devices()?, asked);
        match found {
            device_match::Found::One(id) => {
                given.insert("device".into(), Value::String(id));
            }
            // An id the list doesn't have (a stick only the profile binds) goes on as it is:
            // the editor knows it, a page without a card says it can't be shown.
            device_match::Found::Missing if device_match::is_id(asked) => {}
            other => {
                let (text, code) =
                    device_match::refusal(&other, pytext::strip(asked)).unwrap_or_default();
                return Err(err(text, code));
            }
        }
    }
    if !commands.run(row, &given)? {
        let why = if row.kind.is_empty() {
            "can't be used now"
        } else {
            "isn't showing; it can't be shown now"
        };
        return Err(err(format!("{} {why}.", cw::q(id)), "not_ready"));
    }
    if row.kind.is_empty() {
        return done(
            json!({"ran": true}),
            Some(format!("Ran menu command {}", cw::q(id))),
        );
    }
    done(
        json!({"opened": id, "kind": row.kind}),
        Some(format!("Opened {} {}", row.kind, cw::q(id))),
    )
}

pub(super) fn close_call(seam: &dyn Seam, args: &Value, program: &str) -> Result<Done, CallError> {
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
pub(super) fn in_spin_box(up: &[&Item]) -> bool {
    up.last()
        .is_some_and(|p| p.classes & cw::class::SPIN_BOX != 0)
}

pub(super) fn press_call(seam: &dyn Seam, args: &Value, program: &str) -> Result<Done, CallError> {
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

pub(super) fn type_call(seam: &dyn Seam, args: &Value, program: &str) -> Result<Done, CallError> {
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

pub(super) fn screenshot_call(
    seam: &dyn Seam,
    args: &Value,
    program: &str,
) -> Result<Done, CallError> {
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
pub(super) fn read_plain_call(
    seam: &dyn Seam,
    args: &Value,
    program: &str,
) -> Result<Done, CallError> {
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
    let mut result = json!({"title": win.title, "items": rows});
    super::input_calls::add_flow_chart(seam, &win, &mut result)?;
    done(result, None)
}

pub(super) fn clipboard_call(seam: &dyn Seam, args: &Value) -> Result<Done, CallError> {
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

pub(super) fn fire_timers_call(
    seam: &dyn Seam,
    args: &Value,
    program: &str,
) -> Result<Done, CallError> {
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

#[cfg(test)]
mod tests;
