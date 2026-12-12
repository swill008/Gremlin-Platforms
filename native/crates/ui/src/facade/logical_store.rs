// SPDX-License-Identifier: GPL-3.0-only
// TEMP (TMP-35): removed at J3 (the switch); the hybrid's Python adapter, whole file

//! J1-E: `gremlin.logical_device_file` over `core::logical_store::LogicalFile`
//! (D-RUST-J-HANDOVER). The Python module keeps its public names and the seams the program
//! and the tests replace (`path`, `_rows`, `store`, `gremlin.signal.signal`); the cleaning
//! rules, the file edit, the controls put back and the reload notices live in the Rust
//! owner. Hooks and error rules are the ones of `facade/osc_files.rs` (`py_bridge`).

use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use gremlin_core::logical_store::{self, LogicalFile, LogicalFileHooks};
use gremlin_core::osc_files::OscResult;
use pyo3::prelude::*;
use serde_json::Value as Json;

use super::py_bridge::{finish, guarded, json_text, parse, PyHooks, PySignals, PyStore, Raised};

impl LogicalFileHooks for PyHooks {
    fn path(&self) -> OscResult<PathBuf> {
        self.path_of("path")
    }

    fn write_path(&self) -> OscResult<PathBuf> {
        self.path_of("write_path")
    }
}

/// The Logical Device's module file.
#[pyclass(name = "RustLogicalFile", module = "gremlin_ui")]
pub struct RustLogicalFile {
    file: Arc<LogicalFile>,
    raised: Raised,
}

#[pymethods]
impl RustLogicalFile {
    /// The owner over the module's hooks: `path()`, `write_path()`, `read_path(path)` (the
    /// document as JSON text) and `update_path(path, change, who, report)`.
    #[new]
    fn new(hooks: Py<PyAny>) -> Self {
        let raised: Raised = Arc::new(Mutex::new(None));
        let py_hooks = Arc::new(PyHooks {
            hooks,
            raised: Arc::clone(&raised),
        });
        let file = LogicalFile::new(
            Arc::new(PyStore {
                hooks: Arc::clone(&py_hooks),
            }),
            Arc::new(PySignals {
                raised: Arc::clone(&raised),
            }),
            py_hooks,
        );
        Self {
            file: Arc::new(file),
            raised,
        }
    }

    /// `save(rows, who)`'s file edit: `to_dict` is JSON of `rows.to_dict()`, `unreadable`
    /// JSON of `[[index, entry], ...]`.
    fn save(&self, to_dict: &str, unreadable: &str, who: &str) -> PyResult<bool> {
        guarded(|| {
            let to_dict = parse(to_dict)?;
            let kept = match parse(unreadable)? {
                Json::Array(items) => items
                    .into_iter()
                    .filter_map(|pair| match pair {
                        Json::Array(mut p) if p.len() == 2 => {
                            let entry = p.pop()?;
                            let index = p.pop()?.as_u64()?;
                            Some((usize::try_from(index).ok()?, entry))
                        }
                        _ => None,
                    })
                    .collect::<Vec<_>>(),
                _ => Vec::new(),
            };
            finish(&self.raised, self.file.save_rows(&to_dict, &kept, who))
        })
    }

    /// `store._reload_logical_device` after the file was read again.
    fn reloaded(&self, warnings: Vec<String>) -> PyResult<()> {
        guarded(|| {
            self.file.reloaded(&warnings);
            finish(&self.raised, Ok(()))
        })
    }
}

/// `_clean(layout, every_control=...)`.
#[pyfunction]
fn logical_file_clean(layout: &str, every_control: bool) -> PyResult<String> {
    guarded(|| {
        let layout = parse(layout)?;
        Ok(json_text(&Json::Object(logical_store::clean_layout(
            Some(&layout),
            every_control,
        ))))
    })
}

/// The facade's names in the `gremlin_ui` module (one line in `python.rs`).
pub fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_class::<RustLogicalFile>()?;
    m.add_function(wrap_pyfunction!(logical_file_clean, m)?)?;
    Ok(())
}
