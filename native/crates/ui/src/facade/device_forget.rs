// SPDX-License-Identifier: GPL-3.0-only
// TEMP (TMP-37): removed at J3 (the switch); the hybrid's Python adapter, whole file

//! J1-D1: `gremlin.device_forget.forget_device` over `core::device_forget`
//! (D-RUST-J-HANDOVER). The Python module keeps its public name and hands the owner one
//! hooks object: `card_key(name)`, `exists(section, group, name)`, `value(...)` (JSON text),
//! `entries(section, group)`, `set(section, group, name, json)`, `alias_rows()` (JSON text),
//! `alias_forget(id)`, `history_title(keys)`, `history_record(title, keys, before, after)`
//! (JSON texts) and `config_changed()`. Each looks the module's current function up on every
//! call. The rules, their order and the History entry live in the Rust owner.

use gremlin_core::device_forget::{self, ForgetPort, Key};
use gremlin_core::error::Result as CoreResult;
use gremlin_core::pyjson;
use pyo3::prelude::*;
use serde_json::{Map, Value as Json};

use super::hooks::{args, call, finish, guarded, new_hooks};
use super::py_bridge::{json_text, PyHooks, Raised};

struct PyForget {
    hooks: std::sync::Arc<PyHooks>,
}

fn parse_json(text: &str) -> PyResult<Json> {
    pyjson::parse(text).map_err(pyo3::exceptions::PyValueError::new_err)
}

impl ForgetPort for PyForget {
    fn card_key(&self, name: &str) -> CoreResult<String> {
        call(
            &self.hooks,
            "card_key",
            |py| args!(py; name),
            |r| r.extract(),
        )
    }

    fn exists(&self, key: &Key) -> CoreResult<bool> {
        call(
            &self.hooks,
            "exists",
            |py| args!(py; key.0.as_str(), key.1.as_str(), key.2.as_str()),
            |r| r.is_truthy(),
        )
    }

    fn value(&self, key: &Key) -> CoreResult<Json> {
        call(
            &self.hooks,
            "value",
            |py| args!(py; key.0.as_str(), key.1.as_str(), key.2.as_str()),
            |r| parse_json(&r.extract::<String>()?),
        )
    }

    fn entries(&self, section: &str, group: &str) -> CoreResult<Vec<String>> {
        call(
            &self.hooks,
            "entries",
            |py| args!(py; section, group),
            |r| r.extract(),
        )
    }

    fn set(&self, key: &Key, value: &Json) -> CoreResult<()> {
        let text = json_text(value);
        call(
            &self.hooks,
            "set",
            |py| args!(py; key.0.as_str(), key.1.as_str(), key.2.as_str(), text.as_str()),
            |_| Ok(()),
        )
    }

    fn alias_rows(&self) -> CoreResult<Json> {
        call(
            &self.hooks,
            "alias_rows",
            |py| args!(py;),
            |r| parse_json(&r.extract::<String>()?),
        )
    }

    fn alias_forget(&self, device_id: &str) -> CoreResult<bool> {
        call(
            &self.hooks,
            "alias_forget",
            |py| args!(py; device_id),
            |r| r.is_truthy(),
        )
    }

    fn history_title(&self, keys: &[String]) -> CoreResult<String> {
        call(
            &self.hooks,
            "history_title",
            |py| args!(py; keys.to_vec()),
            |r| r.extract(),
        )
    }

    fn history_record(
        &self,
        title: &str,
        keys: &[String],
        before: &Map<String, Json>,
        after: &Map<String, Json>,
    ) -> CoreResult<()> {
        let before = json_text(&Json::Object(before.clone()));
        let after = json_text(&Json::Object(after.clone()));
        call(
            &self.hooks,
            "history_record",
            |py| args!(py; title, keys.to_vec(), before.as_str(), after.as_str()),
            |_| Ok(()),
        )
    }

    fn config_changed(&self) -> CoreResult<()> {
        call(&self.hooks, "config_changed", |py| args!(py;), |_| Ok(()))
    }
}

/// `forget_device(name, guid)` over the module's hooks.
#[pyfunction]
fn device_forget_run(hooks: Py<PyAny>, name: &str, guid: &str) -> PyResult<()> {
    guarded("device_forget", || {
        let (hooks, raised): (_, Raised) = new_hooks(hooks);
        let result = device_forget::forget_device(&PyForget { hooks }, name, guid);
        finish(&raised, result)
    })
}

/// The facade's names in the `gremlin_ui` module (one line in `python.rs`).
pub fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_function(wrap_pyfunction!(device_forget_run, m)?)?;
    Ok(())
}
