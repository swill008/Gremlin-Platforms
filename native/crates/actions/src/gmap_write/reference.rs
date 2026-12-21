// SPDX-License-Identifier: GPL-3.0-only

//! `reference`: its feedback is always an Error, so it has no written form and is
//! never written (RUST-GMAP-DIFFS). The core drops it through the validity rule before this is called.

use gremlin_core::profile_model::WriteCtx;
use gremlin_core::profile_xml::Element;

/// Flip to true when `write` is done and its golden cases pass.
pub(super) const DONE: bool = true;

/// Never written.
pub(super) fn write(_action: &Element, _ctx: &WriteCtx<'_>) -> Option<Element> {
    None
}
