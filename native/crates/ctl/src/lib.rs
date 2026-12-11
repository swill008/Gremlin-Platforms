// SPDX-License-Identifier: GPL-3.0-only

//! gremlin-ctl: the command line for the Gremlin-Platforms control pipe. The
//! Rust twin of `gremlin_ctl/` (claude/program-map/13-control-api.md S11,
//! S23, S25-S31): `client` connects and makes calls, `cli` parses the command
//! line and prints, `format` is the readable text.

pub mod cli;
pub mod client;
pub mod format;
pub mod help;
