// SPDX-License-Identifier: GPL-3.0-only

//! `profile.save` and the save's question the exit calls share (13 S20, S61; 04 S11).

use gremlin_core::control::{Arg, ArgType, CallError, Code};
use serde_json::{json, Map, Value};

use super::{backend_call, Parts};

/// The argument that saves without the unfinished boxes (13 S61; 04 S11 "Save without them").
pub(crate) const WITHOUT_UNFINISHED: &str = "without_unfinished";

/// `without_unfinished`'s declaration (`profile.save`, `program.exit`, `program.restart`,
/// `qml.debug.start`).
pub(crate) fn without_unfinished_arg() -> Arg {
    Arg::new(ArgType::Bool).help(
        "true: save without the unfinished boxes, as the window's \"Save without them\" does \
         (the answer's left_out names them). On program.exit, and on program.restart and \
         qml.debug.start without now, only with save: true (not with discard), else bad_args; \
         qml.debug.start with now: true takes none of save, discard, without_unfinished.",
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

/// Saves the open profile as `profile.save` does, through the main window's one `api_save`
/// call (04 S11): while the save would leave unfinished boxes out it is `busy`, naming each
/// ("<box name> in <control> (<mode>): <first error>", the window's list), and nothing is saved
/// or changed, unless `without` (the window's "Save without them"). The answer's `left_out` names
/// what the save left out; a save that failed or wrote only the profile is an error that still
/// carries `left_out` (the save takes the boxes out before it writes). `refused` opens the busy
/// text and `other` adds the caller's other way out.
pub(crate) fn save_checked(
    p: &Parts,
    without: bool,
    refused: &str,
    other: &str,
) -> Result<Value, CallError> {
    let asked = json!([{WITHOUT_UNFINISHED: without, "refused": refused, "other": other}]);
    // Not grouped in History: a profile save is several entries; each is marked "(by API)".
    let answer = gremlin_core::history::made_by("api", || backend_call(p, "api_save", &asked))?;
    let Some(text) = answer["error"].as_str() else {
        return Ok(answer);
    };
    let mut error = CallError::new(text, Code::from_text(answer["code"].as_str().unwrap_or("")));
    for key in ["left_out", "unfinished"] {
        if let Some(boxes) = answer.get(key) {
            error = error.with(key, boxes.clone());
        }
    }
    Err(error)
}
