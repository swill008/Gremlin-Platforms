// SPDX-License-Identifier: GPL-3.0-only

//! The insert's pure parts (16 S188-S199). The model's insert and its Undo step are tested in
//! `profile_model/tests_flow_insert.rs`.

mod copy;
mod outside;
mod plan;
mod shared_edit;
