// SPDX-License-Identifier: GPL-3.0-only

//! `crash.list {limit?}` (13 S140): the crash dumps (`crash-*.dmp` in the logs folder), the
//! entry lines of `crash.log`, the panic lines in system.log and the on-request dumps in the
//! diagnostics folder (13 S156), each newest first and cut to `limit` (20 if not given).

use std::path::{Path, PathBuf};
use std::sync::Arc;

use gremlin_core::control::{Arg, ArgType, CallSpec, ControlApi};
use serde_json::{json, Map, Value};

use crate::previous_run::{self, FileInfo};

/// How many entries each list has when `limit` is not given.
pub(crate) const DEFAULT_LIMIT: usize = 20;
/// The most `limit` may be.
pub(crate) const MAX_LIMIT: usize = 100;

/// Registers `crash.list` over the logs folder and the diagnostics folder (where
/// `program.dump` writes; may be the same folder).
pub(crate) fn register(api: &ControlApi, logs: PathBuf, diagnostics: PathBuf) {
    api.register(
        "crash.list",
        CallSpec::new(
            "The crash dumps (crash-*.dmp in the logs folder), the lines of crash.log, the panic \
             lines in system.log and the on-request dumps in the diagnostics folder, each newest \
             first (13 S140).",
        )
        .reads()
        .arg(
            "limit",
            Arg::new(ArgType::Int)
                .help("How many entries of each list (20 if not given).")
                .min(1.0)
                .max(MAX_LIMIT as f64),
        ),
        Arc::new(move |args: &Map<String, Value>| {
            let limit = args
                .get("limit")
                .and_then(Value::as_u64)
                .map_or(DEFAULT_LIMIT, |n| {
                    usize::try_from(n).unwrap_or(MAX_LIMIT).min(MAX_LIMIT)
                });
            Ok(answer(&logs, &diagnostics, limit))
        }),
    );
}

/// The answer, read from the files now.
pub(crate) fn answer(logs: &Path, diagnostics: &Path, limit: usize) -> Value {
    let files = |found: Vec<FileInfo>| -> Vec<Value> {
        found.iter().take(limit).map(FileInfo::json).collect()
    };
    let texts = |lines: Vec<String>| -> Vec<String> { lines.into_iter().take(limit).collect() };
    json!({
        "dumps": files(previous_run::files_matching(logs, previous_run::is_crash_dump)),
        "crash_log": texts(previous_run::crash_log_lines(logs)),
        "panics": texts(previous_run::panic_lines(logs)),
        // A dump `program.dump` wrote; the crash filter's own dumps are the first list.
        "on_request": files(previous_run::files_matching(diagnostics, |name| {
            name.ends_with(".dmp") && !previous_run::is_crash_dump(name)
        })),
    })
}

#[cfg(test)]
mod tests;
