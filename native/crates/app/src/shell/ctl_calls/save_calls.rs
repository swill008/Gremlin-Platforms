// SPDX-License-Identifier: GPL-3.0-only

//! `profile.save` and the save's question the exit calls share (13 S20, S61; 04 S11).

use gremlin_core::control::{Arg, ArgType, CallError, Code};
use serde_json::{json, Map, Value};

use super::{backend_call, failed, Parts};

/// The argument that saves without the unfinished boxes (13 S61; 04 S11 "Save without them").
pub(crate) const WITHOUT_UNFINISHED: &str = "without_unfinished";

/// `without_unfinished`'s declaration (`profile.save`, `program.exit`, `program.restart`,
/// `qml.debug.start`).
pub(crate) fn without_unfinished_arg() -> Arg {
    Arg::new(ArgType::Bool).help(
        "true: save without the unfinished boxes, as the window's \"Save without them\" does \
         (the answer's left_out names them).",
    )
}

/// `profile.save {without_unfinished?}` (13 S20, S61; 04 S11).
pub(super) fn profile_save(p: &Parts, args: &Map<String, Value>) -> Result<Value, CallError> {
    save_checked(
        p,
        args.get(WITHOUT_UNFINISHED) == Some(&Value::Bool(true)),
        "The profile wasn't saved",
        "",
    )
}

/// Saves the open profile as `profile.save` does, after the window's question (04 S11): while
/// the save would leave unfinished boxes out it is `busy`, naming each ("<box name> in <control>
/// (<mode>): <first error>", the window's list, `unfinished_boxes`), and nothing is saved or
/// changed, unless `without` (the window's "Save without them"); the answer's `left_out` names
/// what was left out. `refused` opens the busy text and `other` adds the caller's other way out.
pub(crate) fn save_checked(
    p: &Parts,
    without: bool,
    refused: &str,
    other: &str,
) -> Result<Value, CallError> {
    let path = backend_call(p, "profile_path", &json!([]))?
        .as_str()
        .unwrap_or_default()
        .to_owned();
    if path.is_empty() {
        return Err(CallError::new(
            "The open profile has no file yet, so save it in the program first (File \u{203a} Save As).",
            Code::NotReady,
        ));
    }
    let left_out: Vec<String> = backend_call(p, "unfinished_boxes", &json!([]))?
        .as_array()
        .map(|rows| {
            rows.iter()
                .filter_map(Value::as_str)
                .map(str::to_owned)
                .collect()
        })
        .unwrap_or_default();
    if !left_out.is_empty() && !without {
        return Err(CallError::new(
            unfinished_text(&left_out, refused, other, "save"),
            Code::Busy,
        ));
    }
    // Not grouped in History: a profile save is several entries; each is marked "(by API)".
    let saved =
        gremlin_core::history::made_by("api", || backend_call(p, "save_profile", &json!([path])))?;
    if saved.as_bool() != Some(true) {
        let state = backend_call(p, "state", &json!([]))?;
        let problem = |key: &str| {
            state[key]
                .as_str()
                .unwrap_or_default()
                .trim()
                .trim_end_matches('.')
                .to_owned()
        };
        let mut reason = problem("last_save_problem");
        if reason.is_empty() {
            reason = problem("save_problem");
        }
        return Err(failed(if reason.is_empty() {
            "The profile wasn't saved.".to_owned()
        } else {
            format!("The profile wasn't saved: {reason}")
        }));
    }
    Ok(json!({"profile": path, "saved": true, "left_out": left_out}))
}

/// The busy answer naming the unfinished boxes a save would leave out (13 S61).
pub(crate) fn unfinished_text(boxes: &[String], refused: &str, other: &str, verb: &str) -> String {
    let (count, them) = if boxes.len() == 1 {
        (
            "1 box isn't finished and would be left out".to_owned(),
            "it",
        )
    } else {
        (
            format!(
                "{} boxes aren't finished and would be left out",
                boxes.len()
            ),
            "them",
        )
    };
    let list: Vec<&str> = boxes
        .iter()
        .map(|b| b.trim().trim_end_matches('.'))
        .collect();
    format!(
        "{refused}: {count}: {}. Finish {them} first, or give without_unfinished: true to {verb} \
         without {them}{other}.",
        list.join("; ")
    )
}
