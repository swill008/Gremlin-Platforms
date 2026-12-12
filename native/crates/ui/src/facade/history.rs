// SPDX-License-Identifier: GPL-3.0-only

//! J1-F2: `gremlin.history` over `core::history` (D-RUST-J-HANDOVER,
//! claude/plans/rust-port-j0-contract.md section 4). What History's files hold is decided
//! here, by the Rust owner's rules: which lines of a file are entries (`_parse`), what the
//! clean-up leaves of each area file and which kept copies its entries still need
//! (`prune`), what Clear History leaves (`clear_all`), whether a kept copy is whole
//! (`_whole`), which names are History's own copies (`_KEPT_NAME`) and the restore titles.
//!
//! Every function is pure: no owner state, no lock, no call back into Python, so the
//! thread that calls (the Python writer, the UI thread, quit) keeps the GIL it holds and
//! nothing can wait on it. The writer thread, its queue, the groups and the file system
//! calls stay in `gremlin/history.py` during the hybrid: the queue holds Python callables
//! (`later()`) that only a Python thread may run, and the tests replace those seams
//! (`folder`, `_limits`, `_kept_now`, `_pruned`, `module_file`, `Path.unlink`).
//!
//! Values cross as JSON text written by `gremlin_core::pyjson` (Python's `json.dumps`
//! words: held NaN, big ints and lone surrogates come back as Python had them).

use gremlin_core::history::{self, Limit, PruneStep, Unwritable};
use gremlin_core::pyjson::{self, Style};
use pyo3::exceptions::{PyRuntimeError, PyValueError};
use pyo3::prelude::*;
use serde_json::Value;

/// Runs `f`; a panic is a `RuntimeError`, never an unwind into Python.
fn guarded<T>(name: &str, f: impl FnOnce() -> PyResult<T>) -> PyResult<T> {
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(f)).unwrap_or_else(|_| {
        Err(PyRuntimeError::new_err(format!(
            "gremlin_ui.{name} failed inside the Rust owner"
        )))
    })
}

/// (line, start, end, units): what `history.py` raises `UnicodeEncodeError` from.
type Fail = (String, usize, usize, Vec<u32>);

/// One area file's clean-up as Python reads it: (step, new text, needed, failure).
type PruneResult = (&'static str, Option<String>, Vec<String>, Option<Fail>);

fn fail_of(e: Unwritable) -> Fail {
    (e.line, e.start, e.end, e.units)
}

fn sorted(names: std::collections::HashSet<String>) -> Vec<String> {
    let mut names: Vec<String> = names.into_iter().collect();
    names.sort();
    names
}

/// `_parse(text)`: the entries of a History file's text, oldest first, as a JSON list.
#[pyfunction]
fn history_parse(text: &str) -> PyResult<String> {
    guarded("history_parse", || {
        let entries = gremlin_core::stores::history_parse(text);
        Ok(pyjson::dumps(
            &Value::Array(entries.into_iter().map(Value::Object).collect()),
            &Style::DEFAULT,
        ))
    })
}

/// One area file's clean-up: ("same" | "write" | "fail", new text, kept copies needed,
/// the failure). `oldest` and `limit` are Python's `clock.now() - days * 86400` and
/// `megabytes * 1024 * 1024` (an int, or a float when the limit came as one).
#[pyfunction]
fn history_prune_area(text: &str, oldest: f64, limit: &Bound<'_, PyAny>) -> PyResult<PruneResult> {
    let limit = match limit.extract::<i128>() {
        Ok(n) if !limit.is_instance_of::<pyo3::types::PyFloat>() => Limit::Int(n),
        _ => Limit::Float(limit.extract::<f64>()?),
    };
    guarded("history_prune_area", || {
        Ok(match history::prune_area(text, oldest, limit) {
            PruneStep::Same(needed) => ("same", None, sorted(needed), None),
            PruneStep::Write(new, needed) => ("write", Some(new), sorted(needed), None),
            PruneStep::Fail(e) => ("fail", None, Vec::new(), Some(fail_of(e))),
        })
    })
}

/// What Clear History leaves of one area file: (its "History cleared" lines, or None to
/// delete it; the failure).
#[pyfunction]
fn history_clear_area(text: &str) -> PyResult<(Option<String>, Option<Fail>)> {
    guarded("history_clear_area", || {
        Ok(match history::clear_area(text) {
            Ok(kept) => (kept, None),
            Err(e) => (None, Some(fail_of(e))),
        })
    })
}

/// `_whole` for a kept copy's name and bytes.
#[pyfunction]
fn history_whole(name: &str, data: &[u8]) -> PyResult<bool> {
    guarded("history_whole", || Ok(history::kept_copy_whole(name, data)))
}

/// The name is a content hash (`_HASH_NAME`): only such a copy is checked by `_whole`.
#[pyfunction]
fn history_named_by_content(name: &str) -> PyResult<bool> {
    guarded("history_named_by_content", || {
        Ok(history::named_by_content(name))
    })
}

/// `_KEPT_NAME.match(name)`: one of History's own kept copies.
#[pyfunction]
fn history_kept_name(name: &str) -> PyResult<bool> {
    guarded("history_kept_name", || Ok(history::is_kept_copy_name(name)))
}

/// `original_title(entry)`; `entry` is `{"title", "by"}` as JSON.
#[pyfunction]
fn history_original_title(entry: &str) -> PyResult<String> {
    guarded("history_original_title", || {
        match pyjson::parse(entry).map_err(PyValueError::new_err)? {
            Value::Object(m) => Ok(history::History::original_title(&m)),
            _ => Err(PyValueError::new_err("an entry is a JSON object")),
        }
    })
}

/// `restore_word(which)`.
#[pyfunction]
fn history_restore_word(which: &str) -> PyResult<&'static str> {
    guarded("history_restore_word", || {
        Ok(history::History::restore_word(which))
    })
}

pub fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_function(wrap_pyfunction!(history_parse, m)?)?;
    m.add_function(wrap_pyfunction!(history_prune_area, m)?)?;
    m.add_function(wrap_pyfunction!(history_clear_area, m)?)?;
    m.add_function(wrap_pyfunction!(history_whole, m)?)?;
    m.add_function(wrap_pyfunction!(history_named_by_content, m)?)?;
    m.add_function(wrap_pyfunction!(history_kept_name, m)?)?;
    m.add_function(wrap_pyfunction!(history_original_title, m)?)?;
    m.add_function(wrap_pyfunction!(history_restore_word, m)?)?;
    Ok(())
}
