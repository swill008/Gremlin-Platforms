//! The settings the program's logs read (Options › Logs, 01 S248, S249): handed over once
//! when the settings open, read again at each line. It sits outside `logs` (a Qt-only
//! module) so the parts built without Qt, `previous_run` and `shell::qt_log`, read the same
//! numbers from the one place.

use std::sync::{Arc, Mutex, PoisonError};

use gremlin_core::config::Config;
use gremlin_core::log_file::limits::{crash_dumps_kept as dumps_kept_in, CRASH_DUMPS};
use gremlin_core::log_file::Limits;

static CONFIG: Mutex<Option<Arc<Config>>> = Mutex::new(None);

fn current() -> Option<Arc<Config>> {
    CONFIG
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .clone()
}

/// The program's settings from now on (a second call keeps the first).
#[cfg_attr(
    not(feature = "qt"),
    allow(dead_code, reason = "only the Qt-only `logs` hands the settings over")
)]
pub(crate) fn set(config: &Arc<Config>) {
    CONFIG
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .get_or_insert_with(|| Arc::clone(config));
}

/// Test only: what the settings are now, to put back with [`restore`] so a test that opens
/// the logs leaves the process-wide settings as it found them.
#[cfg(all(test, feature = "qt"))] // only the Qt-only `logs` test uses it
pub(crate) fn take() -> Option<Arc<Config>> {
    CONFIG.lock().unwrap_or_else(PoisonError::into_inner).take()
}

/// Test only: puts back what [`take`] returned.
#[cfg(all(test, feature = "qt"))] // only the Qt-only `logs` test uses it
pub(crate) fn restore(config: Option<Arc<Config>>) {
    *CONFIG.lock().unwrap_or_else(PoisonError::into_inner) = config;
}

/// The program's settings, once they are open.
#[cfg_attr(
    not(feature = "qt"),
    allow(
        dead_code,
        reason = "only the Qt-only `logs` reads the saved level here"
    )
)]
pub(crate) fn config() -> Option<Arc<Config>> {
    current()
}

/// The size and number of older copies the program's logs rotate at, read from the settings
/// at each line: a change applies from the next line. The first values (1 MB, one older
/// copy) before the settings are open.
pub(crate) fn limits() -> Limits {
    current().map_or(Limits::DEFAULT, |config| Limits::from_config(&config))
}

/// How many crash dumps the logs folder keeps (Options › Logs, **Crash dumps to keep**).
pub(crate) fn crash_dumps_kept() -> usize {
    current().map_or_else(
        || usize::try_from(CRASH_DUMPS.default).unwrap_or(1),
        |config| dumps_kept_in(&config),
    )
}
