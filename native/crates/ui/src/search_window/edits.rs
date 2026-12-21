// SPDX-License-Identifier: GPL-3.0-only

//! The Search window's fixing calls (01 S195): Remove binding, Change target, Undo and the box
//! shown when an edit is refused.

use serde_json::{json, Value};

use super::{
    input_type_name, Arm, Changes, EditFailure, SearchBackend, SearchWindow, UndoOutcome,
    REFUSED_GENERIC, REFUSED_TITLE, VJOY_TAG,
};

/// An edit or Undo that was refused: the box's title and text, and a log line.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Refused {
    pub title: &'static str,
    pub text: String,
}

impl SearchWindow {
    /// `fixes`: `{remove, changeTarget}`.
    pub fn fixes(&self, row: i64) -> Value {
        let found = self.editable(row);
        json!({
            "remove": found.is_some(),
            "changeTarget": found.is_some_and(|f| f.action_tag == VJOY_TAG),
        })
    }

    /// `removeQuestion`: Remove binding...'s question ("" for a row that can't be removed).
    pub fn remove_question(&self, be: &dyn SearchBackend, row: i64) -> String {
        match self.editable(row) {
            Some(found) => format!("Remove {}?", be.describe(&found)),
            None => String::new(),
        }
    }

    /// `removeBinding`: (done, signals, the box to show when refused).
    pub fn remove_binding(
        &mut self,
        be: &dyn SearchBackend,
        row: i64,
    ) -> (bool, Changes, Option<Refused>) {
        let Some(found) = self.editable(row) else {
            return (false, Changes::default(), None);
        };
        let result = be.remove_binding(&found);
        self.edited(be, result)
    }

    /// `changeTargetOf`: `{vjoyId, inputType, inputId}` of the row's vJoy target (`{}` when
    /// it has none).
    pub fn change_target_of(&self, row: i64) -> Value {
        let Some(found) = self.editable(row) else {
            return json!({});
        };
        if found.action_tag != VJOY_TAG {
            return json!({});
        }
        for key in &found.target_keys {
            if key.len() == 4 && key[0].as_str() == Some("vjoy") {
                let Some(kind) = key[2].as_i64().and_then(input_type_name) else {
                    continue;
                };
                return json!({
                    "vjoyId": key[1].as_i64().unwrap_or(0),
                    "inputType": kind,
                    "inputId": key[3].as_i64().unwrap_or(0),
                });
            }
        }
        json!({})
    }

    /// `changeTarget`.
    pub fn change_target(
        &mut self,
        be: &dyn SearchBackend,
        row: i64,
        vjoy_id: i64,
        kind: &str,
        control: i64,
    ) -> (bool, Changes, Option<Refused>) {
        let Some(found) = self.editable(row) else {
            return (false, Changes::default(), None);
        };
        if found.action_tag != VJOY_TAG || vjoy_id <= 0 {
            return (false, Changes::default(), None);
        }
        let result = be.change_vjoy_target(&found, vjoy_id, kind, control);
        self.edited(be, result)
    }

    /// `_edited`: after an edit, show the results again; a failure says why.
    fn edited(
        &mut self,
        be: &dyn SearchBackend,
        result: Result<(), EditFailure>,
    ) -> (bool, Changes, Option<Refused>) {
        match result {
            Ok(()) => (true, self.refresh_now(be), None),
            Err(why) => (false, Changes::default(), Some(refused(why))),
        }
    }

    /// `_refresh_now`: index the open profile again and search (results and counts).
    fn refresh_now(&mut self, be: &dyn SearchBackend) -> Changes {
        be.rebuild_open();
        let mut changes = Changes {
            rebuild_timer: Arm::Stop,
            undo: true,
            ..Changes::default()
        };
        changes.merge(self.run(be));
        changes
    }

    /// The index changed (`_on_index_changed`): search again; a save or another profile ends
    /// Undo.
    pub fn on_index_changed(&mut self, be: &dyn SearchBackend) -> Changes {
        let mut changes = self.run(be);
        changes.undo = true;
        changes
    }

    /// `undo`: (done, signals, the box to show when refused).
    pub fn undo(&mut self, be: &dyn SearchBackend) -> (bool, Changes, Option<Refused>) {
        match be.undo() {
            UndoOutcome::Done => (true, self.refresh_now(be), None),
            UndoOutcome::Nothing { ended } => (
                false,
                Changes {
                    undo: ended,
                    ..Changes::default()
                },
                None,
            ),
            UndoOutcome::Refused(why) => (
                false,
                Changes {
                    undo: true,
                    ..Changes::default()
                },
                Some(refused(why)),
            ),
        }
    }
}

/// `_refused`: an edit or Undo that can't be made; the box says why (01 S195). The log line
/// (a warning with the traceback) is the Python backend's, which has the exception.
pub fn refused(why: EditFailure) -> Refused {
    let text = match why {
        Some(text) if !text.is_empty() => text,
        _ => REFUSED_GENERIC.to_owned(),
    };
    Refused {
        title: REFUSED_TITLE,
        text,
    }
}
