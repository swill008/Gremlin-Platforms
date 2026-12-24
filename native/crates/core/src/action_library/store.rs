// SPDX-License-Identifier: GPL-3.0-only

//! The Action Library store (16 S154, S169-S176, S178, S183-S187, S205; 10 S84): the built-in
//! flows, and Mine and Imported as one `.gflow` file each in the Action Library folder. The one
//! owner of that folder: every read and write of a flow file goes through here.
//!
//! The store has no handle on the profile, the profile model, its edit lock, Undo or History, so
//! it works while the profile is running (S175), Save as Flow changes nothing in the profile
//! (S179) and nothing it does is written to Tools › History (S174). Every call holds the store's
//! own lock only; the files are a few kilobytes, so calls run on the caller's thread.

use std::time::{SystemTime, UNIX_EPOCH};

/// Which group a row is in (16 S154, S162). Built-in rows come from the program; the others from
/// the folder.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub enum ItemOrigin {
    BuiltIn,
    Mine,
    Imported,
}

impl ItemOrigin {
    /// The word a folder file's `<origin>` holds (`mine`, `imported`); a built-in has no file.
    pub fn word(self) -> &'static str {
        match self {
            ItemOrigin::BuiltIn => "builtIn",
            ItemOrigin::Mine => "mine",
            ItemOrigin::Imported => "imported",
        }
    }

    /// The origin a folder file's word names: `mine` or `imported` only.
    pub fn of_word(word: &str) -> Option<ItemOrigin> {
        match word {
            "mine" => Some(ItemOrigin::Mine),
            "imported" => Some(ItemOrigin::Imported),
            _ => None,
        }
    }
}

/// When an item was first saved, duplicated or imported (16 S154's "newest first"): whole
/// seconds since 1970 UTC.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct SavedAt(pub u64);

impl SavedAt {
    /// The time `at`, in whole seconds (before 1970: 0).
    pub fn of(at: SystemTime) -> SavedAt {
        SavedAt(at.duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs()))
    }
}
