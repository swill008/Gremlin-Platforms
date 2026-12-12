// SPDX-License-Identifier: GPL-3.0-only
// TEMP (TMP-50): removed at J3 (the switch); the hybrid's Python adapter, whole file

//! J1-D1: `gremlin.device_aliases` over `core::device_aliases::DeviceAliases`
//! (D-RUST-J-HANDOVER). The Python module keeps its public names and hands the owner one
//! hooks object whose methods look the module's current function up on every call: `exists()`,
//! `register()`, `value()` (JSON text), `set(json)`, `input_names()` (JSON text, "null" when
//! unreadable), `shown_name(uid)`, `device_name(uid)`, `is_virtual(uid)` (True, False, None),
//! `is_fixed_id(uid)`, `joystick_uids()`, `rename_device_dir(name, uid, shown)` and
//! `sync_dir_name(name, uid)` (each `(raised, ok, text)`: `raised` true when the store raised
//! an `Exception`, `text` its message), `connect_device_change()` ("" or why not), `log(level,
//! text)` and `has_app()`. The names, the rules, the order of the calls and the notice (through
//! the Rust notice hub, to Python's `signal` by the bridge) live in the Rust owner.

use std::sync::Arc;

use gremlin_core::device_aliases::{AliasPort, DeviceAliases, Level, Snapshot};
use gremlin_core::error::Result as CoreResult;
use gremlin_core::notices::NoticeHub;
use gremlin_core::pyjson;
use pyo3::prelude::*;
use serde_json::{json, Value as Json};

use super::hooks::{args, call, call0, finish, guarded, handled, new_hooks, QtTurns};
use super::notices::hub;
use super::py_bridge::{json_text, keep, PyHooks, Raised};

struct PyAliases {
    hooks: Arc<PyHooks>,
}

fn parse_json(text: &str) -> PyResult<Json> {
    pyjson::parse(text).map_err(pyo3::exceptions::PyValueError::new_err)
}

impl AliasPort for PyAliases {
    fn exists(&self) -> CoreResult<bool> {
        call0(&self.hooks, "exists", |r| r.is_truthy())
    }

    fn register(&self) -> CoreResult<()> {
        call0(&self.hooks, "register", |_| Ok(()))
    }

    fn value(&self) -> CoreResult<Json> {
        call0(&self.hooks, "value", |r| {
            parse_json(&r.extract::<String>()?)
        })
    }

    fn set(&self, rows: &Json) -> CoreResult<()> {
        let text = json_text(rows);
        call(
            &self.hooks,
            "set",
            |py| args!(py; text.as_str()),
            |_| Ok(()),
        )
    }

    fn input_names(&self) -> Json {
        call0(&self.hooks, "input_names", |r| {
            parse_json(&r.extract::<String>()?)
        })
        .unwrap_or(Json::Null)
    }

    fn shown_name(&self, uid: &str) -> CoreResult<String> {
        call(
            &self.hooks,
            "shown_name",
            |py| args!(py; uid),
            |r| r.extract(),
        )
    }

    fn device_name(&self, uid: &str) -> CoreResult<String> {
        call(
            &self.hooks,
            "device_name",
            |py| args!(py; uid),
            |r| r.extract(),
        )
    }

    fn is_virtual(&self, uid: &str) -> CoreResult<Option<bool>> {
        call(
            &self.hooks,
            "is_virtual",
            |py| args!(py; uid),
            |r| {
                if r.is_none() {
                    Ok(None)
                } else {
                    r.is_truthy().map(Some)
                }
            },
        )
    }

    fn is_fixed_id(&self, uid: &str) -> CoreResult<bool> {
        call(
            &self.hooks,
            "is_fixed_id",
            |py| args!(py; uid),
            |r| r.is_truthy(),
        )
    }

    fn joystick_uids(&self) -> CoreResult<Vec<String>> {
        call0(&self.hooks, "joystick_uids", |r| r.extract())
    }

    fn rename_device_dir(
        &self,
        device_name: &str,
        uid: &str,
        shown: &str,
    ) -> CoreResult<std::result::Result<(bool, String), String>> {
        call(
            &self.hooks,
            "rename_device_dir",
            |py| args!(py; device_name, uid, shown),
            |r| {
                let (raised, ok, text): (bool, bool, String) = r.extract()?;
                Ok(if raised { Err(text) } else { Ok((ok, text)) })
            },
        )
    }

    fn sync_dir_name(&self, name: &str, uid: &str) -> CoreResult<std::result::Result<(), String>> {
        call(
            &self.hooks,
            "sync_dir_name",
            |py| args!(py; name, uid),
            |r| {
                let (raised, _ok, text): (bool, bool, String) = r.extract()?;
                Ok(if raised { Err(text) } else { Ok(()) })
            },
        )
    }

    fn connect_device_change(&self) -> std::result::Result<(), String> {
        let why: Option<String> = call0(&self.hooks, "connect_device_change", |r| r.extract()).ok();
        match why {
            Some(text) if text.is_empty() => Ok(()),
            Some(text) => Err(text),
            None => Err("the hook raised".to_owned()),
        }
    }

    fn log(&self, level: Level, text: &str) {
        let name = match level {
            Level::Exception => "exception",
            Level::Warning => "warning",
            Level::Debug => "debug",
        };
        let _ = call(&self.hooks, "log", |py| args!(py; name, text), |_| Ok(()));
    }

    fn handled(&self) {
        handled(&self.hooks.raised);
    }
}

fn snapshot_json(s: &Snapshot) -> Json {
    let pairs = |p: &Vec<(String, String)>| -> Json {
        Json::Array(p.iter().map(|(k, v)| json!([k, v])).collect())
    };
    json!({
        "cache": s.cache.as_ref().map(pairs),
        "cache_raw": s.cache_raw,
        "announced_raw": s.announced_raw,
        "scan_names": pairs(&s.scan_names),
    })
}

fn snapshot_of(value: &Json) -> Snapshot {
    let pairs = |v: &Json| -> Vec<(String, String)> {
        v.as_array()
            .map(|a| {
                a.iter()
                    .map(|p| {
                        (
                            p[0].as_str().unwrap_or_default().to_owned(),
                            p[1].as_str().unwrap_or_default().to_owned(),
                        )
                    })
                    .collect()
            })
            .unwrap_or_default()
    };
    let held = |v: &Json| (!v.is_null()).then(|| v.clone());
    Snapshot {
        cache: (!value["cache"].is_null()).then(|| pairs(&value["cache"])),
        cache_raw: held(&value["cache_raw"]),
        announced_raw: held(&value["announced_raw"]),
        scan_names: pairs(&value["scan_names"]),
    }
}

/// The device names.
#[pyclass(name = "RustDeviceAliases", module = "gremlin_ui")]
pub struct RustDeviceAliases {
    owner: Arc<DeviceAliases>,
    raised: Raised,
}

#[pymethods]
impl RustDeviceAliases {
    /// The owner over the module's hooks (see the module text).
    #[new]
    fn new(hooks: Py<PyAny>) -> Self {
        let (hooks, raised) = new_hooks(hooks);
        let port = Arc::new(PyAliases {
            hooks: Arc::clone(&hooks),
        });
        let hub: Arc<dyn NoticeHub> = hub();
        Self {
            owner: DeviceAliases::new(port, hub, Arc::new(QtTurns { hooks })),
            raised,
        }
    }

    /// `_ensure()`'s registering.
    fn ensure(&self) -> PyResult<()> {
        guarded("device_aliases", || {
            finish(&self.raised, self.owner.ensure())
        })
    }

    /// `_load()`: the names as (key, name) pairs, in order.
    fn load(&self) -> PyResult<Vec<(String, String)>> {
        guarded("device_aliases", || finish(&self.raised, self.owner.load()))
    }

    /// `_save(names)`.
    fn save(&self, names: Vec<(String, String)>) -> PyResult<()> {
        guarded("device_aliases", || {
            finish(&self.raised, self.owner.save(&names))
        })
    }

    fn display_name(&self, key: &str, default: &str) -> PyResult<String> {
        guarded("device_aliases", || {
            finish(&self.raised, self.owner.display_name(key, default))
        })
    }

    /// `_stored_raw()` as JSON text.
    fn stored_raw(&self) -> PyResult<String> {
        guarded("device_aliases", || {
            finish(&self.raised, self.owner.stored_raw().map(|v| json_text(&v)))
        })
    }

    fn settings_changed(&self) -> PyResult<()> {
        guarded("device_aliases", || {
            finish(&self.raised, self.owner.settings_changed())
        })
    }

    fn scanned(&self) -> PyResult<()> {
        guarded("device_aliases", || {
            finish(&self.raised, self.owner.scanned())
        })
    }

    /// `watch_names()`: true when the notice has started.
    fn watch(&self) -> PyResult<bool> {
        guarded("device_aliases", || {
            finish(&self.raised, self.owner.watch())
        })
    }

    fn notify(&self) -> PyResult<()> {
        guarded("device_aliases", || {
            finish(&self.raised, self.owner.notify())
        })
    }

    fn set_alias(&self, key: &str, value: &str) -> PyResult<String> {
        guarded("device_aliases", || {
            finish(&self.raised, self.owner.set_alias(key, value))
        })
    }

    /// `forget(gone)`: `gone(id)` is the Python callable.
    fn forget(&self, gone: Py<PyAny>) -> PyResult<bool> {
        guarded("device_aliases", || {
            let raised = Arc::clone(&self.raised);
            let ask = move |uid: &str| -> CoreResult<bool> {
                crate::python::with_gil(|py| match gone.bind(py).call1((uid,)) {
                    Ok(answer) => answer.is_truthy().map_err(|e| {
                        keep(&raised, e);
                        super::hooks::failed()
                    }),
                    Err(e) => {
                        keep(&raised, e);
                        Err(super::hooks::failed())
                    }
                })
            };
            finish(&self.raised, self.owner.forget(&ask))
        })
    }

    /// The cached state as JSON text (for a test that keeps and restores it).
    fn snapshot(&self) -> String {
        json_text(&snapshot_json(&self.owner.snapshot()))
    }

    fn restore(&self, text: &str) -> PyResult<()> {
        self.owner.restore(snapshot_of(&parse_json(text)?));
        Ok(())
    }

    /// `_CACHE = None`.
    fn drop_cache(&self) {
        self.owner.drop_cache();
    }
}

/// `_same_key(key)`: device ids match without braces or case; other keys as they are.
#[pyfunction]
fn device_aliases_same_key(key: &str) -> String {
    gremlin_core::device_aliases::same_key(key)
}

/// `_stored_key(names, key)`: the first of `keys` that is the same device or name.
#[pyfunction]
fn device_aliases_stored_key(keys: Vec<String>, key: &str) -> Option<String> {
    gremlin_core::device_aliases::stored_key_of(&keys, key)
}

/// The facade's names in the `gremlin_ui` module (one line in `python.rs`).
pub fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_class::<RustDeviceAliases>()?;
    m.add_function(wrap_pyfunction!(device_aliases_same_key, m)?)?;
    m.add_function(wrap_pyfunction!(device_aliases_stored_key, m)?)?;
    Ok(())
}
