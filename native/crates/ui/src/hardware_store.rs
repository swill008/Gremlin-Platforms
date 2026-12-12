// SPDX-License-Identifier: GPL-3.0-only
// TEMP (TMP-21): removed at J3 (the switch); the hybrid's Python adapter, whole file

//! [`MapStore`] over Python's module store (`gremlin/modules/store.py`, through
//! `rust_install._ProfileHardwareBackend`): one Python call per store call, every one through the
//! shared GIL helper, no Rust lock held across it. `update_path` / `commit_edit` hand the
//! Rust change to Python as a callable that edits the document in place; Python calls it
//! under the store's own lock, as it called the Python function. The callable holds only
//! its own change (behind a mutex nothing else can reach), so it can't wait on a lock a
//! Qt-thread slot holds.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use pyo3::prelude::*;
use pyo3::types::{PyBytes, PyCFunction, PyDict};
use serde_json::{Map, Value};

use crate::device_map::hardware::{Change, MapStore, StageSrc, StoreError};

/// The store over one Python object.
pub struct PyMapStore {
    pub backend: Py<PyAny>,
}

fn path_of(text: String) -> PathBuf {
    PathBuf::from(text)
}

fn text_of(path: &Path) -> String {
    path.display().to_string()
}

/// Python's `json.dumps(doc)` read back as `core::pyjson` holds it.
fn doc_of(py: Python<'_>, doc: &Bound<'_, PyAny>) -> PyResult<Map<String, Value>> {
    let text: String = py
        .import("json")?
        .call_method1("dumps", (doc,))?
        .extract()?;
    match gremlin_core::pyjson::parse(&text) {
        Ok(Value::Object(map)) => Ok(map),
        _ => Ok(Map::new()),
    }
}

/// The Rust change as the Python callable `change(doc)`: edits the dict in place; False
/// when the change wrote nothing (`store.update_path` then writes nothing).
fn change_callable(py: Python<'_>, change: Change) -> PyResult<Bound<'_, PyCFunction>> {
    let cell = Mutex::new(change);
    PyCFunction::new_closure(py, None, None, move |args, _| -> PyResult<bool> {
        let py = args.py();
        let doc = args.get_item(0)?;
        let mut map = doc_of(py, &doc)?;
        let keep = {
            let mut change = cell.lock().unwrap_or_else(|e| e.into_inner());
            (*change)(&mut map)
        };
        if !keep {
            return Ok(false);
        }
        let text =
            gremlin_core::pyjson::dumps(&Value::Object(map), &gremlin_core::pyjson::Style::DEFAULT);
        let fresh = py.import("json")?.call_method1("loads", (text,))?;
        let dict = doc.cast::<PyDict>()?;
        dict.clear();
        dict.update(fresh.cast::<pyo3::types::PyMapping>()?)?;
        Ok(true)
    })
}

impl PyMapStore {
    fn call<T>(
        &self,
        name: &str,
        args: impl for<'py> pyo3::call::PyCallArgs<'py>,
        default: T,
        extract: impl for<'py> FnOnce(Bound<'py, PyAny>) -> PyResult<T>,
    ) -> T {
        crate::python::with_gil(|py| {
            self.backend
                .bind(py)
                .call_method1(name, args)
                .and_then(extract)
                .unwrap_or_else(|e| {
                    log::warn!("Device Mapping Editor store: {name} failed: {e}");
                    default
                })
        })
    }

    fn path(&self, name: &str, args: impl for<'py> pyo3::call::PyCallArgs<'py>) -> PathBuf {
        path_of(self.call(name, args, String::new(), |v| v.extract()))
    }

    fn status(
        &self,
        name: &str,
        args: impl for<'py> pyo3::call::PyCallArgs<'py>,
    ) -> Result<(), StoreError> {
        let error: String = self.call(name, args, "store call failed".to_owned(), |v| v.extract());
        if error.is_empty() {
            Ok(())
        } else {
            Err(StoreError(error))
        }
    }
}

impl MapStore for PyMapStore {
    fn folder(&self) -> PathBuf {
        self.path("folder", ())
    }
    fn device_dir(&self, name: &str, guid: &str) -> PathBuf {
        self.path("device_dir", (name, guid))
    }
    fn module_file(&self, name: &str, guid: &str) -> PathBuf {
        self.path("module_file", (name, guid))
    }
    fn module_file_in(&self, dir: &Path) -> PathBuf {
        self.path("module_file_in", (text_of(dir),))
    }
    fn templates_dir(&self) -> PathBuf {
        self.path("templates_dir", ())
    }
    fn template_dir(&self, name: &str) -> PathBuf {
        self.path("template_dir", (name,))
    }
    fn recovery_path(&self, name: &str, guid: &str) -> PathBuf {
        self.path("recovery_path", (name, guid))
    }
    fn ensure_device_dir(&self, name: &str, guid: &str) -> Result<(), StoreError> {
        self.status("ensure_device_dir", (name, guid))
    }
    fn module_files(&self) -> Vec<PathBuf> {
        let files: Vec<String> = self.call("module_files", (), Vec::new(), |v| v.extract());
        files.into_iter().map(path_of).collect()
    }
    fn read_path(&self, path: &Path) -> Map<String, Value> {
        let text: String = self.call("read_path", (text_of(path),), "{}".into(), |v| v.extract());
        match gremlin_core::pyjson::parse(&text) {
            Ok(Value::Object(map)) => map,
            _ => Map::new(),
        }
    }
    fn staged_dir(&self, name: &str, guid: &str, owner: &str) -> PathBuf {
        self.path("staged_dir", (name, guid, owner))
    }
    fn stage_picture(
        &self,
        name: &str,
        guid: &str,
        src: StageSrc<'_>,
        as_name: &str,
        owner: &str,
    ) -> Result<String, StoreError> {
        let (ok, text): (bool, String) = crate::python::with_gil(|py| {
            let source: Bound<'_, PyAny> = match src {
                StageSrc::File(p) => text_of(p).into_pyobject(py)?.into_any(),
                StageSrc::Bytes(b) => PyBytes::new(py, b).into_any(),
            };
            self.backend
                .bind(py)
                .call_method1("stage_picture", (name, guid, source, as_name, owner))?
                .extract()
        })
        .unwrap_or_else(|e: PyErr| (false, e.to_string()));
        if ok {
            Ok(text)
        } else {
            Err(StoreError(text))
        }
    }
    fn stage_copied(
        &self,
        name: &str,
        guid: &str,
        src_dir: &Path,
        refs: &BTreeSet<String>,
        owner: &str,
    ) -> Result<BTreeMap<String, String>, StoreError> {
        let refs: Vec<String> = refs.iter().cloned().collect();
        crate::python::with_gil(|py| {
            let got = self
                .backend
                .bind(py)
                .call_method1("stage_copied", (name, guid, text_of(src_dir), refs, owner))?;
            let (ok, value): (bool, Bound<'_, PyAny>) = got.extract()?;
            if ok {
                Ok(Ok(value.extract::<BTreeMap<String, String>>()?))
            } else {
                Ok(Err(StoreError(value.extract::<String>()?)))
            }
        })
        .unwrap_or_else(|e: PyErr| Err(StoreError(e.to_string())))
    }
    fn put_picture_at(&self, dest: &Path, src: &Path) -> Result<(), StoreError> {
        self.status("put_picture_at", (text_of(dest), text_of(src)))
    }
    fn write_bytes(&self, path: &Path, data: &[u8]) -> Result<(), StoreError> {
        let error: String = crate::python::with_gil(|py| {
            self.backend
                .bind(py)
                .call_method1("write_bytes", (text_of(path), PyBytes::new(py, data)))?
                .extract()
        })
        .unwrap_or_else(|e: PyErr| e.to_string());
        if error.is_empty() {
            Ok(())
        } else {
            Err(StoreError(error))
        }
    }
    fn damage_of(&self, path: &Path) -> String {
        self.call("damage_of", (text_of(path),), String::new(), |v| {
            v.extract()
        })
    }
    fn named_refs(&self, doc: &Value) -> BTreeSet<String> {
        let text = gremlin_core::pyjson::dumps(doc, &gremlin_core::pyjson::Style::DEFAULT);
        let refs: Vec<String> = self.call("named_refs", (text,), Vec::new(), |v| v.extract());
        refs.into_iter().collect()
    }
    fn device_image_name(&self, src: &Path) -> String {
        self.call("device_image_name", (text_of(src),), String::new(), |v| {
            v.extract()
        })
    }
    fn trace(&self, action: &str, who: &str, function: &str, target: &str, result: &str) {
        self.call("trace", (action, who, function, target, result), (), |_| {
            Ok(())
        });
    }
    fn warn(&self, text: &str) {
        self.call("warn", (text,), (), |_| Ok(()));
    }
    fn report_refused(&self, path: &Path, reason: &str) {
        self.call("report_refused", (text_of(path), reason), (), |_| Ok(()));
    }
    fn read_text(&self, path: &Path) -> Option<String> {
        self.call("read_text", (text_of(path),), None, |v| v.extract())
    }
    fn update_path(&self, path: &Path, change: Change, who: &str) -> Result<bool, StoreError> {
        crate::python::with_gil(|py| {
            let callable = change_callable(py, change)?;
            let got = self
                .backend
                .bind(py)
                .call_method1("update_path", (text_of(path), callable, who))?;
            let (ok, value): (bool, Bound<'_, PyAny>) = got.extract()?;
            if ok {
                Ok(Ok(value.extract::<bool>()?))
            } else {
                Ok(Err(StoreError(value.extract::<String>()?)))
            }
        })
        .unwrap_or_else(|e: PyErr| Err(StoreError(e.to_string())))
    }
    fn commit_edit(
        &self,
        name: &str,
        guid: &str,
        change: Change,
        owner: &str,
        who: &str,
    ) -> String {
        crate::python::with_gil(|py| {
            let callable = change_callable(py, change)?;
            self.backend
                .bind(py)
                .call_method1("commit_edit", (name, guid, callable, owner, who))?
                .extract::<String>()
        })
        .unwrap_or_else(|e: PyErr| e.to_string())
    }
    fn edit_temp_dir(&self, name: &str, guid: &str, owner: &str) -> PathBuf {
        self.path("edit_temp_dir", (name, guid, owner))
    }
    fn begin_edit(&self, name: &str, guid: &str, owner: &str) -> Result<(), StoreError> {
        self.status("begin_edit", (name, guid, owner))
    }
    fn cancel_edit(&self, name: &str, guid: &str, owner: &str) {
        self.call("cancel_edit", (name, guid, owner), (), |_| Ok(()));
    }
    fn recover_edit(&self, name: &str, guid: &str, owner: &str) -> String {
        self.call("recover_edit", (name, guid, owner), String::new(), |v| {
            v.extract()
        })
    }
    fn remove_unused_pictures(&self, name: &str, guid: &str) {
        self.call("remove_unused_pictures", (name, guid), (), |_| Ok(()));
    }
    fn picture_size(&self, folder: &Path, reference: &str) -> (i64, i64) {
        self.call("picture_size", (text_of(folder), reference), (0, 0), |v| {
            v.extract()
        })
    }
}
