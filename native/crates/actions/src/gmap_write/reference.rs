// SPDX-License-Identifier: GPL-3.0-only

//! `reference`: Python's `ReferenceData.user_feedback` is always an Error, so `to_xml()`
//! is None and the action is never written (action_plugins/reference/__init__.py;
//! RUST-GMAP-DIFFS). The core drops it through the validity rule before this is called.

use gremlin_core::profile_model::WriteCtx;
use gremlin_core::profile_xml::Element;

/// Flip to true when `write` is done and its golden cases pass.
pub(super) const DONE: bool = true;

/// Never written.
pub(super) fn write(_action: &Element, _ctx: &WriteCtx<'_>) -> Option<Element> {
    None
}
