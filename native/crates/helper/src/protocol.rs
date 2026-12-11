// SPDX-License-Identifier: GPL-3.0-only

//! The helper's protocol is the shared owner in core (`gremlin/device_helper_protocol.py`
//! is one module for both sides); this re-export keeps `gremlin_helper::protocol::*` paths.

pub use gremlin_core::device_helper_protocol::*;
