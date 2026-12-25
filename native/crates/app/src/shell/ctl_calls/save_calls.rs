// SPDX-License-Identifier: GPL-3.0-only

//! `profile.save` and the save the exit calls share (13 S20, S61; 04 S11).

use gremlin_core::control::{Arg, ArgType, CallError, Code};
use serde_json::{json, Map, Value};

use super::{backend_call, Parts};

/// The argument that says yes to the replaced-characters question (04 S110, D-04-ENCODING-SAVE).
pub(crate) const CONFIRM: &str = "confirm";

/// `confirm`'s declaration (`profile.save`, `profile.export`).
pub(crate) fn confirm_arg() -> Arg {
    Arg::new(ArgType::Bool).help(
        "true: write it although the file this profile was read from had characters that \
         couldn't be read and were replaced, so the written file holds a placeholder there \
         (04 S110); without it the call is refused with that question. One confirmed save \
         clears it. program.exit/restart and qml.debug.start with save: true are refused the \
         same way; run profile.save {confirm: true} first.",
    )
}

/// `profile.save {confirm?}` (13 S20, S61; 04 S11, S110).
pub(super) fn profile_save(p: &Parts, args: &Map<String, Value>) -> Result<Value, CallError> {
    save_checked(p, args.get(CONFIRM) == Some(&Value::Bool(true)))
}

/// Saves the open profile as `profile.save` does, through the main window's one `api_save`
/// call: as it is, unfinished boxes included (04 S11, to-do 271); `refused` with the
/// replaced-characters question (04 S110) unless `confirm`. A save that failed or wrote only
/// the profile is an error.
pub(crate) fn save_checked(p: &Parts, confirm: bool) -> Result<Value, CallError> {
    let asked = json!([{ CONFIRM: confirm }]);
    // Not grouped in History: a profile save is several entries; each is marked "(by API)".
    let answer = gremlin_core::history::made_by("api", || backend_call(p, "api_save", &asked))?;
    let Some(text) = answer["error"].as_str() else {
        return Ok(answer);
    };
    Err(CallError::new(
        text,
        Code::from_text(answer["code"].as_str().unwrap_or("")),
    ))
}
