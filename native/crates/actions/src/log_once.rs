// SPDX-License-Identifier: GPL-3.0-only

//! Log a repeating problem once instead of on every input. Python `gremlin/log_once.py`:
//! one set of keys for the whole program, cleared when a profile starts (Python's only
//! `reset()` call is `code_runner` at Run start), so an action that exists twice still says
//! it once. Here the set is `RunScope::kept_until_next_run`: Run start drops it, Stop keeps it.

use std::collections::HashSet;

use gremlin_core::wiring::ActionContext;

/// The keys already logged since the last Run start: `(logger, kind, detail)` as Python keys them
/// (`("user", ("run-command-failed", executable))`).
#[derive(Default)]
pub(crate) struct Seen(HashSet<(String, String, String)>);

/// `log_once(logger, key, level, message)`: logs `message` on `logger` (the log target,
/// "user" or "event") at `level` the first time the key is seen; the key is `kind` and
/// `detail` together.
pub(crate) fn log_once(
    ctx: &ActionContext<'_>,
    logger: &str,
    kind: &str,
    detail: &str,
    level: log::Level,
    message: &str,
) {
    let seen = ctx.run_scope().kept_until_next_run::<Seen>();
    let first = gremlin_core::sync::lock(&seen).0.insert((
        logger.to_owned(),
        kind.to_owned(),
        detail.to_owned(),
    ));
    if first {
        log::log!(target: logger, level, "{message} (shown once; it may keep happening)");
    }
}
