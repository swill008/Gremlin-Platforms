// SPDX-License-Identifier: GPL-3.0-only

//! Tools > Device Library (10 Device Library): the window's rules. Moved from
//! `gremlin/ui/device_library_model.py` (`DeviceLibraryModel` and its helpers): everything in
//! it that has no Qt, thread or file work. No Qt.
//!
//! What is here ("rules"): the text helpers (`size_text`, `count_text`, `inputs_text`,
//! `also_move_text`, ...), the list rows ([`Library::rebuild`]: filters, search matches,
//! twins, open and closed devices), the selection ([`Library::pick`]), the device and saved
//! setup details QML reads ([`Library::details`]), the status line, the lookups (find a device,
//! newest setup, the owners' target, Home card key), the Result map ([`result`]) and the
//! cleaning of what QML hands in (`setSettings`, `_moves`, the ticked guids).
//!
//! What is not here ("model/async", parts 2-3): the ticketed worker operations (`_start`,
//! `_now`, `_finish`, `_emit_done`), the replan timers and plans, the History group of Remove
//! from Library, Undo and Redo steps, the size measure thread, the signals and the owner calls
//! behind [`Reads`].
//!
//! Library dicts (`devices()`) are `serde_json::Value` objects, exactly the shapes Python has;
//! every map QML reads keeps Python's key names, key order and value forms (a `str` is a JSON
//! string, an `int` a JSON integer). Python's `dict.get(k, default)` is [`get_or`], `or` is
//! [`truthy`], `str(x)` is [`py_str`], `int(x)` is [`py_int`].

pub use gremlin_core::json_value::truthy_opt as truthy;
pub use gremlin_core::py_repr::value_str as py_str;

mod consts;
mod library;
mod paths;
mod reads;
mod slots;
mod text;
mod values;

pub use consts::*;
pub use library::Library;
pub use paths::*;
pub use reads::Reads;
pub use slots::*;
pub use text::*;
pub use values::*;

#[cfg(test)]
mod tests;
