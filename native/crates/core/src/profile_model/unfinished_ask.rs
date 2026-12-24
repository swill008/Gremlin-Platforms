// SPDX-License-Identifier: GPL-3.0-only

//! The question a save asks first (04 S11), as the control API asks it for every call that
//! writes the open profile out: `profile.save`, `program.exit` / `restart` {save},
//! `qml.debug.start` {save} and `profile.export` (13 S20, S61, S69). One check, one sentence.

/// The unfinished boxes a write would leave out (`boxes`, "<box name> in <control> (<mode>):
/// <first error>", from [`super::ProfileModel::unfinished_boxes`]): all of them when the caller
/// said `without`, none of them left unasked otherwise: the refusal's text, naming each, and
/// nothing is written or changed. `refused` opens the sentence, `other` adds the caller's other
/// way out, `verb` is what `without_unfinished` lets it do ("save", "export").
pub fn check_unfinished(
    boxes: Vec<String>,
    without: bool,
    refused: &str,
    other: &str,
    verb: &str,
) -> Result<Vec<String>, String> {
    if boxes.is_empty() || without {
        return Ok(boxes);
    }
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
    Err(format!(
        "{refused}: {count}: {}. Finish {them} first, or give without_unfinished: true to {verb} \
         without {them}{other}.",
        list.join("; ")
    ))
}
