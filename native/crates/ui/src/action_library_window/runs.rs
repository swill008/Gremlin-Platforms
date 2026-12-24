// SPDX-License-Identifier: GPL-3.0-only

//! Each action's store call and its answer (contract B 3.3, 4.1; A 4): "" done, a sentence a
//! refusal (13 S121), or JSON: `{"row", "key"}` after a duplicate, `{"error", "code"}` for
//! `not_found`, `bad_args` and `failed`. The store never touches the profile, so all of it works
//! while the profile is running (16 S175). Words: B-Q9 a, the store's own (A 3.5), and D's for a
//! row that names nothing or several (D17, D18).

use std::sync::Arc;

use gremlin_core::action_library::{ActionLibrary, ItemKey, ItemOrigin, StoreError};
use serde_json::{json, Value};

use super::rows::RowKey;
use crate::backends::action_library::ActionLibraryEnv;

/// 16 S173; B-Q9 a.
pub const PLAIN_DUPLICATE: &str = "A Plain action can't be duplicated.";
/// 16 S172; B-Q9 a.
pub const PLAIN_RENAME: &str = "A Plain action can't be renamed.";
/// A Plain action on Edit Description, Delete and Show in Folder: contract B 4.1 says "as
/// rename", so Rename's sentence. A WORDS point (main's answer Q2 a, 2026-12-24): it reads oddly
/// for Delete and Show in Folder, and the lead or the user may word them; one constant to change.
/// The menus and buttons never offer these for a Plain action; only the API meets it.
pub const PLAIN_OTHER: &str = PLAIN_RENAME;
/// 16 S171 (Show in Folder of a built-in); B-Q9 a with the words table's B17.
pub const BUILT_IN_NO_FILE: &str = "A built-in flow is part of the program, so it has no file.";
/// 13 S179.
pub const READ_ONLY: &str = "Built-in items are read-only.";

/// What an action answers.
#[derive(Clone, Debug, PartialEq)]
pub enum Answer {
    Done,
    /// `{ran: false, reason}` (13 S121).
    Refused(String),
    /// `{error, code}` (13 S122, S124): `not_found`, `bad_args` or `failed`.
    Error {
        text: String,
        code: &'static str,
    },
    /// A result (`{row, key}` after a duplicate).
    Json(Value),
}

impl Answer {
    pub fn not_found(text: impl Into<String>) -> Answer {
        Answer::Error {
            text: text.into(),
            code: "not_found",
        }
    }

    pub fn bad_args(text: impl Into<String>) -> Answer {
        Answer::Error {
            text: text.into(),
            code: "bad_args",
        }
    }

    /// The text the Qt element hands QML (`flow_actions.js`'s `answer` reads it).
    pub fn text(&self) -> String {
        match self {
            Answer::Done => String::new(),
            Answer::Refused(sentence) => sentence.clone(),
            Answer::Error { text, code } => json!({"error": text, "code": code}).to_string(),
            Answer::Json(value) => value.to_string(),
        }
    }
}

/// A store error as the API answers it (A 4): read-only and a name its group already holds are
/// refusals with the store's sentence (13 S179; 16 S183, A-Q11 a); no name is `bad_args`; a file
/// that went is `not_found`; a disk fault or a broken flow is `failed`.
pub fn of_store_error(error: &StoreError) -> Answer {
    let text = error.to_string();
    match error {
        StoreError::ReadOnly | StoreError::NameTaken(_) | StoreError::NameInImported(_) => {
            Answer::Refused(text)
        }
        StoreError::NoName => Answer::bad_args(text),
        StoreError::Gone => Answer::not_found(text),
        StoreError::Broken(_) | StoreError::Disk(_) => Answer::Error {
            text,
            code: "failed",
        },
    }
}

/// The store key of a flow row; a Plain row is refused with `plain`.
fn flow_key<'a>(key: &'a RowKey, plain: &str) -> Result<&'a ItemKey, Answer> {
    match key {
        RowKey::Plain(_) => Err(Answer::Refused(plain.to_owned())),
        RowKey::Item(item) => Ok(item),
    }
}

/// 16 S173: a copy in Mine ("<name> (copy)", the store's rule); answers `{row, key}` of the copy.
pub fn duplicate(store: &ActionLibrary, key: &RowKey) -> Result<ItemKey, Answer> {
    let item = flow_key(key, PLAIN_DUPLICATE)?;
    store
        .duplicate_to_mine(item)
        .map_err(|e| of_store_error(&e))
}

/// 16 S172: one line cut to 40 (the store's rule); answers the item's key (it changes with the
/// file name).
pub fn rename(store: &ActionLibrary, key: &RowKey, name: &str) -> Result<ItemKey, Answer> {
    let item = flow_key(key, PLAIN_RENAME)?;
    store.rename(item, name).map_err(|e| of_store_error(&e))
}

/// 16 S172: any length.
pub fn describe(store: &ActionLibrary, key: &RowKey, description: &str) -> Answer {
    match flow_key(key, PLAIN_OTHER) {
        Ok(item) => store
            .describe(item, description)
            .map_or_else(|e| of_store_error(&e), |()| Answer::Done),
        Err(refused) => refused,
    }
}

/// 16 S174: removes the item's file, after the question was answered.
pub fn delete(store: &ActionLibrary, key: &RowKey) -> Answer {
    match flow_key(key, PLAIN_OTHER) {
        Ok(item) => store
            .delete(item)
            .map_or_else(|e| of_store_error(&e), |()| Answer::Done),
        Err(refused) => refused,
    }
}

/// 16 S174, 01 S140 (B-Q9 a with the words table's B22): the question asked before Delete, as
/// `{title, text, warning, yes, no}`: "Delete <name>?", "<name> will be deleted from Mine.",
/// "This can't be undone.", the red **Delete** and **Cancel** (focused).
pub fn delete_question(store: &ActionLibrary, key: &RowKey) -> Answer {
    let item = match flow_key(key, PLAIN_OTHER) {
        Ok(item) => item,
        Err(refused) => return refused,
    };
    let Some(found) = store.get(item) else {
        return of_store_error(&StoreError::Gone);
    };
    let group = match found.origin {
        ItemOrigin::BuiltIn => return Answer::Refused(READ_ONLY.to_owned()),
        ItemOrigin::Mine => "Mine",
        ItemOrigin::Imported => "Imported",
    };
    let name = &found.flow.name;
    Answer::Json(json!({
        "title": format!("Delete {name}?"),
        "text": format!("{name} will be deleted from {group}."),
        "warning": "This can't be undone.",
        "yes": "Delete",
        "no": "Cancel",
    }))
}

/// 16 S171 (B-Q5 a; detail 3.8 h): File Explorer on the Action Library folder.
pub fn show_in_folder(env: &Arc<dyn ActionLibraryEnv>, key: &RowKey) -> Answer {
    let item = match flow_key(key, PLAIN_OTHER) {
        Ok(item) => item,
        Err(refused) => return refused,
    };
    let store = env.store();
    match store.get(item).map(|i| i.origin) {
        None => of_store_error(&StoreError::Gone),
        Some(ItemOrigin::BuiltIn) => Answer::Refused(BUILT_IN_NO_FILE.to_owned()),
        Some(_) => {
            env.show_folder(&store.folder());
            Answer::Done
        }
    }
}
