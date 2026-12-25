// SPDX-License-Identifier: GPL-3.0-only

//! The one save the control API makes (13 S20, S61; 04 S11): the profile is saved as it is,
//! unfinished boxes included, as the window's Save does, and the answer says whether it was
//! written. `profile.save`, `program.exit` / `restart` {save} and `qml.debug.start` {save} all
//! make this one Backend call (`api_save`).

use serde_json::{json, Value};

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
}

impl SaveSteps for BackendSave<'_> {
    fn path(&mut self) -> String {
        self.rules.profile_path(&*self.host)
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

fn refusal(text: String, code: &str) -> Value {
    json!({"error": text, "code": code})
}

/// The call `api_save` `[{confirm?}]`: `{profile, saved: true}`, or `{error, code}` for any
/// outcome that isn't a whole save: `not_ready` for a profile with no file; `refused` (the
/// replaced-characters question, nothing saved) for a profile read with replaced characters
/// unless `confirm`; `failed` when nothing was written or only the profile was (the text says
/// which). Unfinished boxes are saved as they are (04 S11), so they never refuse a save.
pub fn api_save(steps: &mut dyn SaveSteps, args: Option<&Value>) -> Value {
    let path = steps.path();
    if path.is_empty() || path == "." {
        return refusal(
            "The open profile has no file yet, so save it in the program first (File \u{203a} Save As)."
                .to_owned(),
            "not_ready",
        );
    }
    // 04 S110: a profile read with replaced characters is written only on `confirm: true`.
    let confirm = args.and_then(|a| a.get("confirm")).and_then(Value::as_bool) == Some(true);
    if !confirm && steps.characters_replaced() {
        return refusal(
            gremlin_core::error::CHARACTERS_REPLACED_SAVE_QUESTION.to_owned(),
            "refused",
        );
    }
    let trimmed = |why: &str| why.trim().trim_end_matches('.').to_owned();
    let text = match steps.write(&path) {
        Written::Whole => return json!({"profile": path, "saved": true}),
        // The save's own text already says the profile was saved: don't say it twice.
        Written::Partial(problem) if problem.starts_with("The profile was saved to") => {
            problem.trim().to_owned()
        }
        Written::Partial(problem) => format!(
            "The profile was saved to {path}, but another file wasn't: {}.",
            trimmed(&problem)
        ),
        Written::Failed(why) if trimmed(&why).is_empty() => "The profile wasn't saved.".to_owned(),
        // One of the save's own texts already starts with it: don't say it twice.
        Written::Failed(why) if why.starts_with("The profile wasn't saved") => {
            why.trim().to_owned()
        }
        Written::Failed(why) => format!("The profile wasn't saved: {}.", trimmed(&why)),
    };
    refusal(text, "failed")
}
