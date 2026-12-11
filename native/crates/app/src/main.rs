// SPDX-License-Identifier: GPL-3.0-only

//! The program binary: main, start-up and thread wiring.

use ::log::LevelFilter;
use gremlin_core::log::{self, SystemLog};
use gremlin_core::Result;

/// Lines the system log keeps in memory.
const LOG_CAPACITY: usize = 10_000;

/// First start-up steps: the panic hook, then the system log.
fn start() -> Result<&'static SystemLog> {
    log::install_panic_hook(None);
    log::init(SystemLog::new(None, LOG_CAPACITY, LevelFilter::Info)?)
}

fn main() {
    // A log that cannot start has nowhere to report it; nothing else runs yet.
    let _ = start();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn main_installs_hook_and_log_then_returns() {
        main();
        // The log is the process's logger now: a second init is refused.
        let again = SystemLog::new(None, 1, LevelFilter::Info).unwrap();
        assert!(log::init(again).is_err());
    }
}
