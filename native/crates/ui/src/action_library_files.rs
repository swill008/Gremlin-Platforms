// SPDX-License-Identifier: GPL-3.0-only

//! Import and Export of flow files, as the Binding Flow Editor and the Action Library window
//! answer them (16 S184-S187; 13 S178, S179): the one answer shape, so the editor's
//! `flowEditor.flow.import` / `.export`, the Library window's `actionLibrary.importFlow` /
//! `.export` and the two file boxes read the same JSON. The store ([`ActionLibrary`]) does the
//! reading, the writing and every sentence of refusal; this module only turns its answers into
//! JSON. No Qt, no profile.
//!
//! - [`import_json`]: `{"added": [{"key", "name"}], "refused": [sentence], "message": text}`;
//!   `message` is "" when nothing was refused, else every refused file's sentence, one per
//!   line, the one message of S186.
//! - [`export_json`]: `{"path"}` or `{"refused": sentence}`.
//! - [`export_file_name`]: the Save box's suggested `<name>.gflow` ("" when no such item).

use std::path::{Path, PathBuf};

use gremlin_core::action_library::names;
use gremlin_core::action_library::store::ONLY_GFLOW;
use gremlin_core::action_library::{ActionLibrary, ItemKey, StoreError};
use serde_json::{json, Value};

#[cfg(test)]
mod tests;

/// Imports each path in turn (S185) and answers what was added and what was refused (S186,
/// S187). A file that is not `.gflow` is named with S187's sentence ("x.zip: Only .gflow files
/// can be added here."); every other refusal is already a whole sentence naming its file.
pub fn import_json(store: &ActionLibrary, paths: &[PathBuf]) -> Value {
    let report = store.import_files(paths);
    let added: Vec<Value> = report
        .added
        .iter()
        .map(|key| {
            let name = store
                .get(key)
                .map(|item| item.flow.name)
                .unwrap_or_default();
            json!({"key": key.text(), "name": name})
        })
        .collect();
    let refused: Vec<String> = report
        .refused
        .iter()
        .map(|e| {
            if e.sentence == ONLY_GFLOW {
                format!("{}: {}", e.file, e.sentence)
            } else {
                e.sentence.clone()
            }
        })
        .collect();
    json!({"added": added, "message": refused.join("\n"), "refused": refused})
}

/// Writes the item whose key text is `key` to `path` exactly as given (S184: the Save box
/// adds `.gflow`; a built-in works too).
pub fn export_json(store: &ActionLibrary, key: &str, path: &Path) -> Value {
    let Some(key) = ItemKey::parse(key) else {
        return json!({"refused": StoreError::Gone.to_string()});
    };
    match store.export(&key, path) {
        Ok(written) => json!({"path": written.display().to_string()}),
        Err(error) => json!({"refused": error.to_string()}),
    }
}

/// The file name the Save box suggests for the item (S184): `<name>.gflow`, the characters
/// Windows refuses made spaces; "" for a key no item has.
pub fn export_file_name(store: &ActionLibrary, key: &str) -> String {
    ItemKey::parse(key)
        .and_then(|key| store.get(&key))
        .map(|item| names::export_file_name(&item.flow.name))
        .unwrap_or_default()
}
