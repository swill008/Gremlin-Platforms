// SPDX-License-Identifier: GPL-3.0-only
// TEMP (TMP-11): removed at J3 (the switch); the hybrid's Python adapter, whole file

//! H22: the Python side of the module models (`module_model.rs`): [`ModulesBackend`] over
//! `gremlin.ui.rust_install._ModulesBackend`, the notices Python's signals send, and the two
//! document rules Python's store writes call back (`module_apply_claim`, `module_apply_view`).
//! Structured values cross as JSON text (Python's `json`, read here with the Python-style
//! reader); every call goes through the shared [`with_gil`]; no Rust lock is held across one.

use std::sync::Arc;

use pyo3::prelude::*;
use serde_json::{Map, Value};

use crate::driver_input_window::{DeviceInfo, Key, OscItem};
use crate::module_model::{self, ModulesBackend};
use crate::module_window::{CantSend, Card, Cards, PhysicalDevice, Status, VJoyDevice, Wire};
use crate::python::with_gil;

/// Installs the module models' backend (replaces an earlier one).
#[pyfunction]
fn set_modules_backend(backend: Py<PyAny>) {
    module_model::set_backend(Arc::new(PyModulesBackend { backend }));
}

/// A Python notice for the module models of `cls` (0 Home cards, 1 Configure Module list, 2
/// module file watch): at once on the main thread unless `queued`, else queued.
#[pyfunction]
fn modules_notice(cls: i32, kind: &str, a: &str, b: &str, n: f64, queued: bool) {
    module_model::notice(cls, kind, a, b, n, queued);
}

fn parse(text: &str) -> Value {
    gremlin_core::pyjson::parse(text).unwrap_or(Value::Null)
}

fn dumps(value: &Value) -> String {
    gremlin_core::pyjson::dumps(value, &gremlin_core::pyjson::Style::DEFAULT)
}

/// `saveClaim`'s document rule: (document JSON, whether an output photo is still to set).
#[pyfunction]
fn module_apply_claim(doc: &str, input: &str, params: &str) -> (String, bool) {
    let (out, photo) = module_model::apply_claim_json(&parse(doc), &parse(input), &parse(params));
    (dumps(&out), photo)
}

/// `saveViewConfig`'s document rule.
#[pyfunction]
fn module_apply_view(doc: &str, incoming: &str, name: &str) -> String {
    dumps(&module_model::apply_view_json(
        &parse(doc),
        &parse(incoming),
        name,
    ))
}

/// Test seam: every module model made so far gets no more notices and its timers stop.
#[pyfunction]
fn modules_quiet() {
    module_model::quiet();
}

pub(crate) fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_function(wrap_pyfunction!(set_modules_backend, m)?)?;
    m.add_function(wrap_pyfunction!(modules_quiet, m)?)?;
    m.add_function(wrap_pyfunction!(modules_notice, m)?)?;
    m.add_function(wrap_pyfunction!(module_apply_claim, m)?)?;
    m.add_function(wrap_pyfunction!(module_apply_view, m)?)?;
    Ok(())
}

/// [`ModulesBackend`] over one Python object. A raising call is logged (with its traceback,
/// by Python's logging) and reads as nothing.
struct PyModulesBackend {
    backend: Py<PyAny>,
}

impl PyModulesBackend {
    fn call<T>(
        &self,
        name: &str,
        args: impl for<'py> pyo3::call::PyCallArgs<'py>,
        default: T,
        extract: impl for<'py> FnOnce(Bound<'py, PyAny>) -> PyResult<T>,
    ) -> T {
        with_gil(|py| {
            match self
                .backend
                .bind(py)
                .call_method1(name, args)
                .and_then(extract)
            {
                Ok(v) => v,
                Err(e) => {
                    ::log::error!(target: "system", "modules backend {name}: {e}");
                    e.print(py);
                    default
                }
            }
        })
    }

    fn text(&self, name: &str, args: impl for<'py> pyo3::call::PyCallArgs<'py>) -> String {
        self.call(name, args, String::new(), |v| v.extract())
    }

    fn flag(&self, name: &str, args: impl for<'py> pyo3::call::PyCallArgs<'py>) -> bool {
        self.call(name, args, false, |v| v.extract())
    }

    fn json(&self, name: &str, args: impl for<'py> pyo3::call::PyCallArgs<'py>) -> Value {
        parse(&self.text(name, args))
    }

    fn run(&self, name: &str, args: impl for<'py> pyo3::call::PyCallArgs<'py>) {
        self.call(name, args, (), |_| Ok(()));
    }
}

fn card_json(row: &Card) -> String {
    dumps(&serde_json::json!({
        "slug": row.slug, "name": row.name, "raw_name": row.raw_name, "guid": row.guid,
        "direction": row.direction,
    }))
}

impl Status for PyModulesBackend {
    fn value(&self, key: &str) -> Value {
        self.json("value", (key,))
    }
    fn write(&self, key: &str, value: Value) {
        self.run("write", (key, dumps(&value)));
    }
    fn split_ratio(&self, old: f64) -> f64 {
        self.call("split_ratio", (old,), old, |v| v.extract())
    }
    fn save_split(&self, ratio: f64) -> Result<(), String> {
        let ok = self.call("save_split", (ratio,), false, |v| v.extract());
        if ok {
            Ok(())
        } else {
            Err("save_split".into())
        }
    }
    fn logical_picture(&self) -> Value {
        self.json("logical_picture", ())
    }
    fn image_state(&self, device_name: &str, guid: &str) -> Value {
        self.json("image_state", (device_name, guid))
    }
    fn put_logical_picture(&self, saved: &Value) -> Result<(), String> {
        let error = self.text("put_logical_picture", (dumps(saved),));
        if error.is_empty() {
            Ok(())
        } else {
            Err(error)
        }
    }
    fn put_image_state(&self, saved: &Value) -> Result<(), String> {
        let error = self.text("put_image_state", (dumps(saved),));
        if error.is_empty() {
            Ok(())
        } else {
            Err(error)
        }
    }
}

impl Cards for PyModulesBackend {
    fn physical_devices(&self) -> Vec<PhysicalDevice> {
        type Row = (String, String, i64, i64, i64, i64, i64);
        let rows: Vec<Row> = self.call("physical_devices", (), Vec::new(), |v| v.extract());
        rows.into_iter()
            .map(|(name, guid, vid, pid, b, a, h)| PhysicalDevice {
                name,
                guid,
                vendor_id: vid,
                product_id: pid,
                button_count: b,
                axis_count: a,
                hat_count: h,
            })
            .collect()
    }
    fn vjoy_devices(&self) -> Vec<VJoyDevice> {
        type Row = (i64, String, i64, i64, i64);
        let rows: Vec<Row> = self.call("vjoy_devices", (), Vec::new(), |v| v.extract());
        rows.into_iter()
            .map(|(vjoy_id, guid, b, a, h)| VJoyDevice {
                vjoy_id,
                guid,
                button_count: b,
                axis_count: a,
                hat_count: h,
            })
            .collect()
    }
    fn card_key(&self, name: &str) -> String {
        self.text("card_key", (name,))
    }
    fn module_exists(&self, name: &str, guid: &str) -> bool {
        self.flag("module_exists", (name, guid))
    }
    fn shown(&self, key: &str, raw: &str) -> String {
        self.call("shown", (key, raw), raw.to_string(), |v| v.extract())
    }
    fn photo(&self, name: &str, guid: &str) -> String {
        self.text("photo", (name, guid))
    }
    fn module_damage(&self, name: &str, guid: &str) -> String {
        self.text("module_damage", (name, guid))
    }
    fn claimed_counts(&self, name: &str, guid: &str) -> (usize, usize, usize) {
        self.call("claimed_counts", (name, guid), (0, 0, 0), |v| v.extract())
    }
    fn has_image(&self, row: &Card) -> bool {
        self.flag("has_image", (card_json(row),))
    }
    fn vjoy_in_use_elsewhere(&self, id: i64) -> bool {
        self.flag("vjoy_in_use_elsewhere", (id,))
    }
    fn old_card_key(&self, guid: &str) -> Option<String> {
        self.call("old_card_key", (guid,), None, |v| v.extract())
    }
    fn wires(&self) -> Vec<Wire> {
        self.call("wires", (), Vec::new(), |v| v.extract())
    }
    fn cant_send_bindings(&self) -> Vec<CantSend> {
        let rows: Vec<(String, String, String, String)> =
            self.call("cant_send_bindings", (), Vec::new(), |v| v.extract());
        rows.into_iter()
            .map(|(device_guid, input_label, mode, text)| CantSend {
                device_guid,
                input_label,
                mode,
                text,
            })
            .collect()
    }
}

fn key_of(t: (i64, bool, String)) -> Key {
    Key {
        scan_code: t.0,
        extended: t.1,
        name: t.2,
    }
}

impl ModulesBackend for PyModulesBackend {
    fn status(&self) -> &dyn Status {
        self
    }
    fn cards(&self) -> &dyn Cards {
        self
    }
    fn plog(&self, line: &str) {
        self.run("plog", (line,));
    }
    fn config_changed(&self) {
        self.run("config_changed", ());
    }
    fn profile_id(&self) -> u64 {
        self.call("profile_id", (), 0, |v| v.extract())
    }
    fn axis_short(&self, number: i64) -> String {
        self.text("axis_short", (number,))
    }
    fn view_doc(&self, name: &str, guid: &str) -> Map<String, Value> {
        match self.json("view_doc", (name, guid)) {
            Value::Object(map) => map,
            _ => Map::new(),
        }
    }
    fn save_view(&self, name: &str, guid: &str, incoming: &str) -> Option<String> {
        self.call("save_view", (name, guid, incoming), None, |v| v.extract())
    }
    fn source_friendly(
        &self,
        model: u64,
        slug: &str,
        name: &str,
        guid: &str,
        kind: &str,
        hid: i64,
    ) -> String {
        self.text("source_friendly", (model, slug, name, guid, kind, hid))
    }
    fn clear_claims(&self, model: u64) {
        self.run("clear_claims", (model,));
    }
    fn osc_address(&self, guid: &str, kind: &str, hid: i64) -> String {
        self.text("osc_address", (guid, kind, hid))
    }
    fn last_from_hid(&self, direction: &str) -> bool {
        self.flag("last_from_hid", (direction,))
    }
    fn dest_poll(
        &self,
        model: u64,
        rows: &[(String, String, String)],
    ) -> Vec<(String, String, i64, String)> {
        self.call("dest_poll", (model, rows.to_vec()), Vec::new(), |v| {
            v.extract()
        })
    }
    fn local_file(&self, url: &str) -> bool {
        self.flag("local_file", (url,))
    }
    fn set_device_image(&self, name: &str, guid: &str, url: &str) -> bool {
        self.flag("set_device_image", (name, guid, url))
    }
    fn remove_device_image(&self, name: &str, guid: &str) -> bool {
        self.flag("remove_device_image", (name, guid))
    }
    fn logical_damaged(&self) -> bool {
        self.flag("logical_damaged", ())
    }
    fn logical_has_photo(&self) -> bool {
        self.flag("logical_has_photo", ())
    }
    fn set_logical_image(&self, url: &str) -> bool {
        self.flag("set_logical_image", (url,))
    }
    fn remove_logical_image(&self) -> bool {
        self.flag("remove_logical_image", ())
    }
    fn store_call(&self, name: &str, args: &[&str]) -> Value {
        let args: Vec<String> = args.iter().map(|s| s.to_string()).collect();
        self.json("store_call", (name, args))
    }
    fn open_module(&self, name: &str, guid: &str) -> Map<String, Value> {
        match self.json("open_module", (name, guid)) {
            Value::Object(map) => map,
            _ => Map::new(),
        }
    }
    fn device_info(&self, guid: &str) -> Option<DeviceInfo> {
        let got: Option<(Vec<i64>, i64, i64)> =
            self.call("device_info", (guid,), None, |v| v.extract());
        got.map(|(axis_ids, button_count, hat_count)| DeviceInfo {
            axis_ids,
            button_count,
            hat_count,
        })
    }
    fn device_connected(&self, guid: &str, name: &str) -> bool {
        self.flag("device_connected", (guid, name))
    }
    fn osc_items(&self) -> Vec<OscItem> {
        let rows: Vec<(bool, i64, String, String)> =
            self.call("osc_items", (), Vec::new(), |v| v.extract());
        rows.into_iter()
            .map(|(axis, input_id, uid, label)| OscItem {
                axis,
                input_id,
                uid,
                label,
            })
            .collect()
    }
    fn keyboard_listed(&self) -> Vec<Key> {
        let rows: Vec<(i64, bool, String)> =
            self.call("keyboard_listed", (), Vec::new(), |v| v.extract());
        rows.into_iter().map(key_of).collect()
    }
    fn key_from_code(&self, scan: i64, extended: bool) -> Option<Key> {
        let got: Option<(i64, bool, String)> =
            self.call("key_from_code", (scan, extended), None, |v| v.extract());
        got.map(key_of)
    }
    fn set_order(&self, keys: &[i64]) -> Vec<i64> {
        self.call("set_order", (keys.to_vec(),), keys.to_vec(), |v| {
            v.extract()
        })
    }
    fn typing_in_a_text_box(&self) -> bool {
        self.flag("typing_in_a_text_box", ())
    }
    fn same_device(&self, event_guid: &str, guid: &str, name: &str) -> Option<String> {
        self.call("same_device", (event_guid, guid, name), None, |v| {
            v.extract()
        })
    }
    fn claim_path(&self, name: &str, guid: &str) -> Result<String, String> {
        let (path, error): (Option<String>, String) = self.call(
            "claim_path",
            (name, guid),
            (None, "None".to_string()),
            |v| v.extract(),
        );
        path.ok_or(error)
    }
    fn write_claim(&self, args: &Value) -> Option<(Value, u64)> {
        let got: Option<(String, u64)> =
            self.call("write_claim", (dumps(args),), None, |v| v.extract());
        got.map(|(doc, size)| (parse(&doc), size))
    }
    fn module_stamp(&self, name: &str, guid: &str) -> (String, Option<(i64, i64)>) {
        self.call("module_stamp", (name, guid), (String::new(), None), |v| {
            v.extract()
        })
    }
    fn slot_overflow(&self, value: &str, past_64_bits: bool) {
        self.run("slot_overflow", (value, past_64_bits));
    }
    fn read_doc(&self, name: &str, guid: &str) -> Option<Value> {
        match self.json("read_doc", (name, guid)) {
            Value::Null => None,
            other => Some(other),
        }
    }
}
