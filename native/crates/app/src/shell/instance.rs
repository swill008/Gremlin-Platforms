// SPDX-License-Identifier: GPL-3.0-only

//! The second-copy check (01 S17-S20, 13 S32; Python `_check_second_copy` and what it calls;
//! decision D-RUST-J-SECOND-COPY: ported as is).
//!
//! A clean start (lock taken, no Gremlin-Platforms window) runs no process scan and asks
//! nothing. Otherwise the process scan runs and the user is asked: Yes closes the other copies,
//! No starts anyway (without the lock), Cancel does not start. Test mode starts beside the
//! user's own copy: no lock, no scan, no question.
//!
//! [`check_second_copy`] is the flow, over [`InstanceCheck`]; [`RealInstance`] is the real
//! one (the lock file, the window and process scans and `TerminateProcess` of
//! `os_win::instance_win`). Only `gremlin_platforms.exe` counts as another copy; the retired
//! Python program is no longer looked for (01 decision 2026-12-21).

use std::collections::BTreeSet;
use std::path::PathBuf;
use std::sync::Arc;

use ::log::Level;
use gremlin_core::clock::Clock;
use gremlin_os_win::instance_win::{self, InstanceLock, LOCK_WAIT};

use super::dialogs::{confirm_second_instance, SecondChoice};
use super::ShellOs;

/// The lock file's name in the data folder.
pub(crate) const LOCK_FILE: &str = "gremlin.lock";

/// What the check asks of the system.
pub(crate) trait InstanceCheck {
    /// The lock taken.
    type Lock;
    /// `acquire_instance_lock`: None when another copy holds it.
    fn acquire_lock(&mut self) -> Option<Self::Lock>;
    /// The titles of the other copies' visible windows.
    fn window_titles(&mut self) -> Vec<String>;
    /// The process ids of the other copies, sorted.
    fn other_pids(&mut self) -> Vec<u32>;
    /// The question.
    fn confirm(
        &mut self,
        lock_held: bool,
        windows: &[String],
        pids: &[u32],
        not_closed: bool,
    ) -> SecondChoice;
    /// Closes the other copies.
    fn terminate(&mut self, pids: &[u32]);
    /// A line in the system log.
    fn log(&mut self, level: Level, text: &str);
}

/// Python `_check_second_copy`: the lock (None when this copy runs without it) and whether
/// to start.
pub(crate) fn check_second_copy<I: InstanceCheck>(
    host: &mut I,
    test_mode: bool,
) -> (Option<I::Lock>, bool) {
    if test_mode {
        host.log(
            Level::Info,
            "Test mode: second-copy check skipped (no instance lock)",
        );
        return (None, true);
    }
    let mut lock = host.acquire_lock();
    let windows = host.window_titles();
    if lock.is_none() || !windows.is_empty() {
        let mut pids = host.other_pids();
        match host.confirm(lock.is_none(), &windows, &pids, false) {
            SecondChoice::Quit => return (lock, false),
            SecondChoice::Continue => {}
            SecondChoice::CloseOthers => {
                host.terminate(&pids);
                lock = host.acquire_lock();
                // Still held: the other copy didn't close. Say so and ask again rather
                // than start without the lock (01 Q9).
                while lock.is_none() {
                    pids = host.other_pids();
                    match host.confirm(true, &[], &pids, true) {
                        SecondChoice::Quit => return (lock, false),
                        SecondChoice::Continue => break,
                        SecondChoice::CloseOthers => {
                            host.terminate(&pids);
                            lock = host.acquire_lock();
                        }
                    }
                }
            }
        }
    }
    (lock, true)
}

/// The real check: the lock file in the data folder, the Windows scan, the real box.
pub(crate) struct RealInstance<'a> {
    pub data_folder: PathBuf,
    pub clock: Arc<dyn Clock>,
    pub os: &'a dyn ShellOs,
    /// Off-screen nothing is shown or closed (01 S21).
    pub off_screen: bool,
}

impl<'a> RealInstance<'a> {
    pub(crate) fn new(
        data_folder: PathBuf,
        clock: Arc<dyn Clock>,
        os: &'a dyn ShellOs,
        off_screen: bool,
    ) -> Self {
        Self {
            data_folder,
            clock,
            os,
            off_screen,
        }
    }

    fn lock_path(&self) -> PathBuf {
        self.data_folder.join(LOCK_FILE)
    }

    /// Python `_gremlin_windows`: every window another copy has open.
    fn windows(&mut self) -> Vec<instance_win::TitledWindow> {
        let protected = instance_win::this_process_tree();
        let mut is_gremlin =
            |pid: u32| instance_win::process_image_name(pid) == instance_win::GREMLIN_EXE_NAME;
        instance_win::gremlin_windows(&protected, &mut is_gremlin)
    }
}

impl InstanceCheck for RealInstance<'_> {
    type Lock = InstanceLock;

    fn acquire_lock(&mut self) -> Option<InstanceLock> {
        InstanceLock::try_lock(&self.lock_path(), LOCK_WAIT, self.clock.as_ref())
    }

    fn window_titles(&mut self) -> Vec<String> {
        self.windows()
            .into_iter()
            .filter(|w| w.visible)
            .map(|w| w.title)
            .collect()
    }

    fn other_pids(&mut self) -> Vec<u32> {
        let protected = instance_win::this_process_tree();
        let mut pids: BTreeSet<u32> = self.windows().into_iter().map(|w| w.pid).collect();
        pids.extend(instance_win::gremlin_process_ids());
        if let Some(owner) = instance_win::lock_owner_pid(&self.lock_path()) {
            pids.insert(owner);
        }
        pids.into_iter()
            .filter(|pid| *pid > 0 && !protected.contains(pid))
            .collect()
    }

    fn confirm(
        &mut self,
        lock_held: bool,
        windows: &[String],
        pids: &[u32],
        not_closed: bool,
    ) -> SecondChoice {
        confirm_second_instance(
            self.os,
            self.off_screen,
            lock_held,
            windows,
            pids,
            not_closed,
        )
    }

    fn terminate(&mut self, pids: &[u32]) {
        if self.off_screen {
            let list = pids
                .iter()
                .map(u32::to_string)
                .collect::<Vec<_>>()
                .join(", ");
            self.os.log(
                Level::Warn,
                &format!("Other Gremlin-Platforms not closed (off-screen): [{list}]"),
            );
            return;
        }
        instance_win::terminate_processes(pids, self.clock.as_ref());
    }

    fn log(&mut self, level: Level, text: &str) {
        self.os.log(level, text);
    }
}
