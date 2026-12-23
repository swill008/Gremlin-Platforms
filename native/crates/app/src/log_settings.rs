//! The settings the program's logs read (Options › Logs, 01 S248, S249): handed over once
//! when the settings open, read again at each line. It sits outside `logs` (a Qt-only
//! module) so the parts built without Qt, `previous_run` and `shell::qt_log`, read the same
//! numbers from the one place.

use std::sync::{Arc, OnceLock};

use gremlin_core::config::Config;
use gremlin_core::log_file::limits::{crash_dumps_kept as dumps_kept_in, CRASH_DUMPS};
use gremlin_core::log_file::Limits;

static CONFIG: OnceLock<Arc<Config>> = OnceLock::new();

/// The program's settings from now on (a second call keeps the first).
#[cfg_attr(
    not(feature = "qt"),
    allow(dead_code, reason = "only the Qt-only `logs` hands the settings over")
)]
pub(crate) fn set(config: &Arc<Config>) {
    let _ = CONFIG.set(Arc::clone(config));
}

/// The program's settings, once they are open.
#[cfg_attr(
    not(feature = "qt"),
    allow(
        dead_code,
        reason = "only the Qt-only `logs` reads the saved level here"
    )
)]
pub(crate) fn config() -> Option<&'static Arc<Config>> {
    CONFIG.get()
}

/// The size and number of older copies the program's logs rotate at, read from the settings
/// at each line: a change applies from the next line. The first values (1 MB, one older
/// copy) before the settings are open.
pub(crate) fn limits() -> Limits {
    CONFIG
        .get()
        .map_or(Limits::DEFAULT, |config| Limits::from_config(config))
}

/// How many crash dumps the logs folder keeps (Options › Logs, **Crash dumps to keep**).
pub(crate) fn crash_dumps_kept() -> usize {
    CONFIG.get().map_or_else(
        || usize::try_from(CRASH_DUMPS.default).unwrap_or(1),
        |config| dumps_kept_in(config),
    )
}
