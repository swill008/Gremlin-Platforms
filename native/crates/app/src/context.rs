// SPDX-License-Identifier: GPL-3.0-only

//! Stage J0 contract: the app context, the owners the program holds and the thread each
//! one lives on (claude/plans/rust-port-j0-contract.md section 3). The lead owns this file;
//! J1 groups fill the slots from their own files. Nothing builds it yet: `main` still runs
//! test mode only (`test_mode.rs`), and group C's `runtime::Runtime::build` is the first
//! user (D-RUST-J-TESTMODE: test mode builds the same context over fakes).
#![allow(dead_code, reason = "J0 skeleton: J1 groups A and C build and use it")]

use std::sync::Arc;

use gremlin_core::clock::Clock;
use gremlin_core::notices::NoticeHub;
use gremlin_core::owners::{
    ConfigOwner, HistoryOwner, LogicalStoreOwner, ModuleStoreOwner, OscFilesOwner,
};

/// Real drivers and hosts, or the fakes test mode uses (13 S32-S37).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Mode {
    /// The shipped program.
    Normal,
    /// `--test-api` / `GREMLIN_TEST_API=1`: the same context over fake drivers, the test
    /// clock and no hooks.
    Test,
}

/// The program's owners. Each is made once, on the main thread, in the order of the
/// fields below (start-up order, plan section 2a), and dropped in reverse after
/// `runtime::Runtime::shutdown` (plan section 2b). Every owner is `Send + Sync`; the thread
/// named per field is where its work runs, not where it may be called from.
pub(crate) struct AppContext {
    /// Normal or test mode.
    pub mode: Mode,
    /// The clock: `SystemClock` or, in test mode, `VirtualClock`.
    pub clock: Arc<dyn Clock>,
    /// `configuration.json` (group F wires hooks, deferred saves and flush). Main thread;
    /// deferred saves on a `core::threads` timer.
    pub config: Arc<dyn ConfigOwner>,
    /// Tools › History (group F, `History::shared`). Its writer thread.
    pub history: Arc<dyn HistoryOwner>,
    /// The notice hub (group B). Delivers on the sender's thread or the main thread.
    pub notices: Arc<dyn NoticeHub>,
    /// Module files (group E, `store_host.rs`). Main thread.
    pub module_store: Arc<dyn ModuleStoreOwner>,
    /// The Logical Device file (group E). Main thread.
    pub logical_store: Arc<dyn LogicalStoreOwner>,
    /// OSC's own file (group E). Main thread; writers tell the engine.
    pub osc_files: Arc<dyn OscFilesOwner>,
}
