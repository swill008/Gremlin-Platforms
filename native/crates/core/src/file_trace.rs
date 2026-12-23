// SPDX-License-Identifier: GPL-3.0-only

//! The Trace tab's **Files** row (01 S242): while it is selected, every write through the shared
//! safe save ([`crate::module_file_io`]) gives one FILE line: the file, the part that saved it,
//! the process id, test mode or not, the size and the result. Writes only (setting 20).
//! Cleared, a write does one check.

use std::io;
use std::panic::Location;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};

use crate::trace::{self, Row, Tracer};
use crate::trace_timing::thousands;

/// Whether the program runs in test mode, as the FILE lines say it.
static TEST_MODE: AtomicBool = AtomicBool::new(false);

/// The program says once at start whether it runs in test mode.
pub fn set_test_mode(on: bool) {
    TEST_MODE.store(on, Ordering::Relaxed);
}

/// The part that saved: the caller's file stem (`module_store` for `core/src/module_store.rs`).
pub fn part(at: &Location<'_>) -> String {
    // The compiler's path, separated by `\` or `/` as the build host gives it.
    let file = at.file();
    let name = file.rsplit(['/', '\\']).next().unwrap_or(file);
    name.strip_suffix(".rs").unwrap_or(name).to_owned()
}

/// The file as a FILE line names it: its folder and its name (`Library\index.json`), so the
/// line holds no user name.
fn shown(path: &Path) -> String {
    let name = path
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    match path.parent().and_then(Path::file_name) {
        Some(folder) => format!("{}\\{name}", folder.to_string_lossy()),
        None => name,
    }
}

/// The line's detail: `Library\index.json · 12,345 bytes · pid 4120 · normal · ok`, or
/// `... · failed (PermissionError)`.
pub fn detail(
    path: &Path,
    bytes: usize,
    pid: u32,
    test_mode: bool,
    failed: Option<&io::Error>,
) -> String {
    let mode = if test_mode { "test mode" } else { "normal" };
    let result = match failed {
        None => "ok".to_owned(),
        Some(error) => format!("failed ({})", crate::module_file_io::error_class(error)),
    };
    format!(
        "{} · {} bytes · pid {pid} · {mode} · {result}",
        shown(path),
        thousands(bytes as u64)
    )
}

/// One FILE line for a write through the shared save that ended (`failed`: its error), on the
/// program's tracer.
pub(crate) fn written(at: &Location<'_>, path: &Path, bytes: usize, failed: Option<&io::Error>) {
    written_to(trace::global(), at, path, bytes, failed);
}

/// [`written`] on `tracer`: nothing but the one check unless the Files row is on.
pub(crate) fn written_to(
    tracer: &Tracer,
    at: &Location<'_>,
    path: &Path,
    bytes: usize,
    failed: Option<&io::Error>,
) {
    if !tracer.row_on(Row::Files) {
        return;
    }
    let test_mode = TEST_MODE.load(Ordering::Relaxed);
    let text = detail(path, bytes, std::process::id(), test_mode, failed);
    tracer.row_line(Row::Files, &part(at), &text, failed.is_some());
}

#[cfg(test)]
mod tests;
