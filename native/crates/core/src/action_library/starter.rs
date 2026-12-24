// SPDX-License-Identifier: GPL-3.0-only

//! The built-in flows' table (16 S208). Empty until E fills it with its nine entries, each an
//! `include_str!` of its `.gflow` file in `starter/`, in S208's order. Passes from STORE to E.

use super::built_in::BuiltInEntry;

/// 16 S208's built-ins, in its order: `ItemKey::BuiltIn(n)` is the place here, from 0.
pub const STARTER: &[BuiltInEntry] = &[];
