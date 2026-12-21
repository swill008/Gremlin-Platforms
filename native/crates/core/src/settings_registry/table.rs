// SPDX-License-Identifier: GPL-3.0-only

//! Generated from test/golden_files/settings_registry_expected.json (saved answers,
//! kept by hand); the Rust test `table_equals_python_golden`
//! keeps it equal. Registration order is the old program's.
//!
//! The table is kept in three parts, each a run of the settings in that order; [`TABLE`] joins
//! them at compile time, so the order and contents are the same as one table.

use super::Spec;

mod actions_global;
mod device_mapping_editor;
mod display_debug;

use actions_global::ACTIONS_GLOBAL;
use device_mapping_editor::DEVICE_MAPPING_EDITOR;
use display_debug::DISPLAY_DEBUG;

const COUNT: usize = ACTIONS_GLOBAL.len() + DISPLAY_DEBUG.len() + DEVICE_MAPPING_EDITOR.len();

/// The parts, one after the other.
const fn join(parts: &[&[Spec]]) -> [Spec; COUNT] {
    let mut all = [parts[0][0]; COUNT];
    let mut at = 0;
    let mut p = 0;
    while p < parts.len() {
        let part = parts[p];
        let mut i = 0;
        while i < part.len() {
            all[at] = part[i];
            at += 1;
            i += 1;
        }
        p += 1;
    }
    assert!(at == COUNT);
    all
}

static JOINED: [Spec; COUNT] = join(&[ACTIONS_GLOBAL, DISPLAY_DEBUG, DEVICE_MAPPING_EDITOR]);

pub(super) static TABLE: &[Spec] = &JOINED;
