// SPDX-License-Identifier: GPL-3.0-only

//! What the import window shows before it applies a pack (`gremlin/device_pack.py`:
//! `describe_zip` / `_describe`, `_module_items` and the line builders, `_zip_pictures`,
//! `_split_sections`, `_place_pictures`, `preview_import`, `preview_new`, `_titles`,
//! `driver_notes`, `_needs`, `_pack_drivers`).
//!
//! The answers are the Python dicts as JSON ([`Doc`]), so the window and the golden tests
//! read the same keys.
//!
//! Parts: `control_text` (control and settings lines), `wire_text` (wire, groups, logical and
//! OSC lines), `item_rows` (rows and pictures), `module_text` (History's module text),
//! `sections` (module rows into sections), `driver_text` (needed drivers), `import_doc`
//! (`PackImport`'s describe and preview).

mod control_text;
mod driver_text;
mod import_doc;
mod item_rows;
mod module_text;
mod sections;
mod wire_text;

pub(crate) use control_text::{base_name, calibration_text, mouse_word, view_lines};
#[cfg(test)]
pub(super) use control_text::{control_lines, zoom_text};
pub(super) use driver_text::moved_actions;
pub use driver_text::{driver_notes, needs};
pub use module_text::history_module_text;
pub(super) use wire_text::control_label;
#[cfg(test)]
pub(super) use wire_text::wire_lines;
pub(crate) use wire_text::{groups_lines, logical_lines, osc_lines};
