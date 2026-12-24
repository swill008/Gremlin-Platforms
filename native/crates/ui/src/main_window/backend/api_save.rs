// SPDX-License-Identifier: GPL-3.0-only

//! The one save the control API makes (13 S20, S61; 04 S11): checks the question the window
//! asks first (unfinished boxes), saves, and says what the save left out, whatever the save's
//! outcome. `profile.save`, `program.exit` / `restart` {save} and `qml.debug.start` {save} all
//! make this one Backend call (`api_save`); `profile.export` asks the same question through the
//! same check ([`gremlin_core::profile_model::check_unfinished`]).

use serde_json::{json, Value};

use super::super::error::MainError;
use super::host::BackendHost;
use super::BackendRules;

/// What the profile's save wrote.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Written {
    /// The profile and every file its Save writes.
    Whole,
    /// The profile was written, another file its Save writes was not (the message naming it).
    Partial(String),
    /// Nothing was written (why).
    Failed(String),
}

/// The steps of the save, as the main window has them.
pub trait SaveSteps {
    /// The open profile's file ("" for none yet).
    fn path(&mut self) -> String;
    /// The boxes a save leaves out, "<box name> in <control> (<mode>): <first error>".
    fn unfinished(&mut self) -> Result<Vec<String>, MainError>;
    /// The open profile was read with replaced characters and not saved since (04 S110).
    fn characters_replaced(&mut self) -> bool;
    /// The window's save to `path`.
    fn write(&mut self, path: &str) -> Written;
}

/// The save's steps over a `Backend`'s rules and its host: the window's own `saveProfile` (with
/// its file-is-there check and its `saveProblem` text), told apart as the three outcomes.
pub struct BackendSave<'a> {
    pub rules: &'a BackendRules,
    pub host: &'a mut dyn BackendHost,
    /// The boxes a save leaves out (the window's list, named for the API).
    pub unfinished: &'a dyn Fn() -> Result<Vec<String>, MainError>,
}

impl SaveSteps for BackendSave<'_> {
    fn path(&mut self) -> String {
        self.rules.profile_path(&*self.host)
    }

    fn unfinished(&mut self) -> Result<Vec<String>, MainError> {
        (self.unfinished)()
    }

    fn characters_replaced(&mut self) -> bool {
        self.host.profile_characters_replaced()
    }

    fn write(&mut self, path: &str) -> Written {
        // `api_save` asked the replaced-characters question (04 S110) before this.
        if self
            .rules
            .save_profile_confirmed(&mut *self.host, Some(path))
        {
            Written::Whole
        } else if !self.rules.save_problem().is_empty() {
            Written::Partial(self.rules.save_problem())
        } else {
            Written::Failed(self.rules.last_save_problem())
        }
    }
}

fn refusal(text: String, code: &str, key: &str, boxes: &[String]) -> Value {
    json!({"error": text, "code": code, key: boxes})
}

/// The call `api_save` `[{without_unfinished?, confirm?, refused?, other?}]`: `{profile, saved: true,
/// left_out}`, or `{error, code, left_out | unfinished}` for any outcome that isn't a whole save:
/// `busy` naming the unfinished boxes (nothing saved or changed) unless `without_unfinished`;
/// `not_ready` for a profile with no file; `refused` (the replaced-characters question, nothing
/// saved) for a profile read with replaced characters unless `confirm`; `failed` with the boxes the save already took out of
/// the open profile in `left_out` (the save prunes before it writes), whether nothing was
/// written or only the profile was (the text says which).
pub fn api_save(steps: &mut dyn SaveSteps, args: Option<&Value>) -> Result<Value, MainError> {
    let word = |key: &str| {
        args.and_then(|a| a.get(key))
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_owned()
    };
    let without = args
        .and_then(|a| a.get("without_unfinished"))
        .and_then(Value::as_bool)
        == Some(true);
    let path = steps.path();
    if path.is_empty() || path == "." {
        return Ok(refusal(
            "The open profile has no file yet, so save it in the program first (File \u{203a} Save As)."
                .to_owned(),
            "not_ready",
            "left_out",
            &[],
        ));
    }
    // 04 S110: a profile read with replaced characters is written only on `confirm: true`.
    let confirm = args
        .and_then(|a| a.get("confirm"))
        .and_then(Value::as_bool)
        == Some(true);
    if !confirm && steps.characters_replaced() {
        return Ok(refusal(
            gremlin_core::error::CHARACTERS_REPLACED_SAVE_QUESTION.to_owned(),
            "refused",
            "left_out",
            &[],
        ));
    }
    let boxes = steps.unfinished()?;
    let left_out = match gremlin_core::profile_model::check_unfinished(
        boxes.clone(),
        without,
        &word("refused"),
        &word("other"),
        "save",
    ) {
        Ok(left_out) => left_out,
        Err(text) => return Ok(refusal(text, "busy", "unfinished", &boxes)),
    };
    let written = steps.write(&path);
    if written == Written::Whole {
        return Ok(json!({"profile": path, "saved": true, "left_out": left_out}));
    }
    // The save prunes before it writes: say which boxes are gone from the open profile. When the
    // second look fails, nothing is claimed.
    let removed: Vec<String> = match steps.unfinished() {
        Ok(after) => left_out
            .iter()
            .filter(|b| !after.contains(b))
            .cloned()
            .collect(),
        Err(_) => Vec::new(),
    };
    let gone = if removed.is_empty() {
        String::new()
    } else {
        format!(
            " These unfinished boxes were already taken out of the open profile: {}.",
            removed
                .iter()
                .map(|b| b.trim().trim_end_matches('.'))
                .collect::<Vec<_>>()
                .join("; ")
        )
    };
    let trimmed = |why: &str| why.trim().trim_end_matches('.').to_owned();
    let (text, shown) = match written {
        // The save's own text already says the profile was saved: don't say it twice.
        Written::Partial(problem) if problem.starts_with("The profile was saved to") => {
            (format!("{}{gone}", problem.trim()), left_out)
        }
        Written::Partial(problem) => (
            format!(
                "The profile was saved to {path}, but another file wasn't: {}.{gone}",
                trimmed(&problem)
            ),
            left_out,
        ),
        Written::Failed(why) if trimmed(&why).is_empty() => {
            (format!("The profile wasn't saved.{gone}"), removed)
        }
        // One of the save's own texts already starts with it: don't say it twice.
        Written::Failed(why) if why.starts_with("The profile wasn't saved") => {
            (format!("{}{gone}", why.trim()), removed)
        }
        Written::Failed(why) => (
            format!("The profile wasn't saved: {}.{gone}", trimmed(&why)),
            removed,
        ),
        Written::Whole => unreachable!("answered above"),
    };
    Ok(refusal(text, "failed", "left_out", &shown))
}
