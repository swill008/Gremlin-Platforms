// SPDX-License-Identifier: GPL-3.0-only

//! The Sensitivity window's Rust backend (J3 PACK-SENS; contract
//! `claude/plans/rust-port-sensitivity-backend.md`). This file holds piece C's part (SENS-WC);
//! the backend struct and dispatch (pieces B and D) are added by their branch.

pub mod write;
