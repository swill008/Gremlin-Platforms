// SPDX-License-Identifier: GPL-3.0-only

//! The Action Library's name rules (contract A 3.6): an item name is one line of at most 40
//! characters; two names are the same after cleaning, without case; "(copy)" / "(copy 2)"
//! (16 S173) and "(2)" / "(3)" (16 S183 Keep Both, S186 Import) go after one space, the base
//! cut so the whole stays within 40; a folder file is named from its item's name (question
//! A-Q5 a), a name already in the folder getting " (2)", " (3)" before the extension.

use crate::library::{file_name, NAME_LIMIT};
use crate::naming::{clean, clean_lower};

use super::GFLOW_EXT;

/// An item name: `naming::clean` (one line, spaces closed up), cut to 40 characters.
pub fn item_name(text: &str) -> String {
    let name: String = clean(text).chars().take(NAME_LIMIT).collect();
    name.trim_end().to_owned()
}

/// True when the two names are the same item name: equal after cleaning and cutting, without
/// case.
pub fn same_name(a: &str, b: &str) -> bool {
    clean_lower(&item_name(a)) == clean_lower(&item_name(b))
}

/// `base` with ` <suffix>` after it, the base cut so the whole is at most 40 characters.
pub fn with_suffix(base: &str, suffix: &str) -> String {
    let room = NAME_LIMIT.saturating_sub(suffix.chars().count() + 1);
    let base: String = item_name(base).chars().take(room).collect();
    format!("{} {suffix}", base.trim_end())
}

/// 16 S173: "<name> (copy)", then "(copy 2)", "(copy 3)", ... the first that `taken` refuses.
pub fn copy_name(base: &str, taken: &dyn Fn(&str) -> bool) -> String {
    let first = with_suffix(base, "(copy)");
    if !taken(&first) {
        return first;
    }
    (2..)
        .map(|n| with_suffix(base, &format!("(copy {n})")))
        .find(|name| !taken(name))
        .unwrap_or(first)
}

/// 16 S183 Keep Both and S186 Import: the name itself when `taken` lets it, else "<name> (2)",
/// "(3)", ... the first free.
pub fn free_name(base: &str, taken: &dyn Fn(&str) -> bool) -> String {
    let name = item_name(base);
    if !taken(&name) {
        return name;
    }
    numbered_name(base, taken)
}

/// 16 S183 Keep Both: "<name> (2)", "(3)", ... the first that `taken` refuses (the name itself
/// is never tried).
pub fn numbered_name(base: &str, taken: &dyn Fn(&str) -> bool) -> String {
    (2..)
        .map(|n| with_suffix(base, &format!("({n})")))
        .find(|name| !taken(name))
        .unwrap_or_else(|| item_name(base))
}

/// The file name a flow called `name` is written to, or suggested as by Export (C's box, C-10):
/// `library::file_name(name)` (characters Windows refuses become spaces, cut to 80) and
/// `.gflow`.
pub fn export_file_name(name: &str) -> String {
    format!("{}.{GFLOW_EXT}", file_name(name))
}

/// The folder file name for `name` that no file of `existing` holds (compared without case):
/// [`export_file_name`], else " (2)", " (3)", ... before the extension.
pub fn free_file_name(name: &str, existing: &dyn Fn(&str) -> bool) -> String {
    let stem = file_name(name);
    let first = format!("{stem}.{GFLOW_EXT}");
    if !existing(&first) {
        return first;
    }
    (2..)
        .map(|n| format!("{stem} ({n}).{GFLOW_EXT}"))
        .find(|candidate| !existing(candidate))
        .unwrap_or(first)
}

/// True when `file` is a flow file's name (`.gflow`, without case); a write's temporary file
/// (`<name>.<suffix>.tmp`) is not.
pub fn is_gflow_name(file: &str) -> bool {
    std::path::Path::new(file)
        .extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| e.eq_ignore_ascii_case(GFLOW_EXT))
}
