// SPDX-License-Identifier: GPL-3.0-only

//! The Scripts page's Rust owner (`core::script_list`, the scripts crate's loader, the UI
//! crate's host and backend) against what the old program's ScriptsBackend over `ScriptManager` and
//! `Script` did (`test/golden_files/scripts_owner_expected.json`, saved answers, kept by hand): 202 calls over eight scripts (the fixtures of
//! `test/golden_files/scripts_owner_fixtures`), each with the answer, the scripts as the page
//! shows them while the starts are held and once they ended, and the `<scripts>` element a
//! save writes. An error is saved as the text of a `ScriptsError` (`<what>: <detail>`), not as
//! The old program's class and message.
//!
//! The fixture scripts load through the real scripting crate (their top-level code only
//! declares variables), so `python313.dll` must be on `PATH` when these run.

use std::collections::HashMap;
use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::time::Duration;

use gremlin_core::config::normalise_path;
use gremlin_core::event::InputType;
use gremlin_core::keys::{KeyLayout, KeyTables};
use gremlin_core::logical_rows::{Ident, LogicalRow, LogicalRows, Ref};
use gremlin_core::osc_rows::{OscRow, OscRows};
use gremlin_core::profile_model::{LoadContext, ProfileModel};
use gremlin_core::profile_xml::Element;
use gremlin_core::script_list::{
    Declared, LogicalRefs, OscRefs, ScriptList, ScriptLoader, ScriptProfile, TableKeys,
};
use gremlin_core::sync::lock;
use gremlin_scripting::ScriptDeclarer;
use gremlin_ui::backends::scripts::owner::{OwnerHost, PhysicalLabels};
use gremlin_ui::backends::scripts::{IdentifierObjects, RustScriptsBackend};
use gremlin_ui::scripts_window::{
    Field, JoystickEvent, Kind, Res, ScriptsBackend, ScriptsError, Val,
};
use serde_json::{json, Value};

const GOLDEN: &str = include_str!("../../../../test/golden_files/scripts_owner_expected.json");
const EMPTY_PROFILE: &str = include_str!("../../../../test/golden_files/profile/empty.xml");

fn golden() -> Value {
    serde_json::from_str(GOLDEN).expect("the golden file reads")
}

/// The fixtures folder as the owner writes paths.
fn fixtures() -> String {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .nth(3)
        .expect("the repository folder")
        .to_path_buf();
    normalise_path(
        &root
            .join("test")
            .join("golden_files")
            .join("scripts_owner_fixtures")
            .to_string_lossy(),
    )
}

// -- the fakes ----------------------------------------------------------------------------

fn counting_ids() -> gremlin_core::osc_rows::IdSource {
    let n = Arc::new(AtomicU64::new(0));
    Arc::new(move || format!("{:032x}", n.fetch_add(1, Ordering::SeqCst) + 1))
}

struct FakeLogical(Mutex<LogicalRows>);

impl LogicalRefs for FakeLogical {
    fn inputs_of_type(&self, types: &[InputType]) -> Vec<LogicalRow> {
        lock(&self.0)
            .inputs_of_type(types)
            .into_iter()
            .cloned()
            .collect()
    }
    fn create(&self, kind: InputType) -> Result<LogicalRow, String> {
        lock(&self.0)
            .create(kind, None, None, "", "", None)
            .map_err(|e| e.to_string())
    }
    fn identifier_of_uid(&self, uid: &str) -> Option<Ident> {
        lock(&self.0).identifier_of_uid(uid)
    }
    fn uid_of(&self, kind: InputType, id: i64) -> Option<String> {
        lock(&self.0).uid_of(kind, id)
    }
    fn exists(&self, ident: Ident) -> bool {
        lock(&self.0).exists(Ref::Ident(ident))
    }
    fn label_of(&self, ident: Ident) -> Result<String, String> {
        lock(&self.0)
            .get(Ref::Ident(ident))
            .map(|row| row.label.clone())
            .map_err(|e| e.to_string())
    }
    fn resolve_reference(
        &self,
        uid: Option<&str>,
        kind: InputType,
        id: i64,
    ) -> (Option<Ident>, Option<String>) {
        lock(&self.0).resolve_reference(uid, Some(kind), Some(id))
    }
}

struct FakeOsc(Mutex<OscRows>);

impl OscRefs for FakeOsc {
    fn rows(&self) -> Vec<OscRow> {
        lock(&self.0).rows()
    }
    fn by_uid(&self, uid: &str) -> Option<OscRow> {
        lock(&self.0).by_uid(uid).cloned()
    }
}

struct FakeProfile(Mutex<ProfileModel>);

impl ScriptProfile for FakeProfile {
    fn with_profile(&self, f: &mut dyn FnMut(Option<&mut ProfileModel>)) {
        f(Some(&mut lock(&self.0)));
    }
}

/// The key layout of the golden's table (a virtual key for a scan code, a text for a virtual
/// key).
struct FakeLayout {
    vk: HashMap<u32, u32>,
    text: HashMap<u32, String>,
}

impl FakeLayout {
    fn from_golden(table: &Value) -> Self {
        let num = |v: &Value| -> HashMap<u32, Value> {
            v.as_object()
                .unwrap()
                .iter()
                .map(|(k, v)| (k.parse().unwrap(), v.clone()))
                .collect()
        };
        Self {
            vk: num(&table["vk"])
                .into_iter()
                .map(|(k, v)| (k, u32::try_from(v.as_u64().unwrap()).unwrap()))
                .collect(),
            text: num(&table["text"])
                .into_iter()
                .map(|(k, v)| (k, v.as_str().unwrap().to_owned()))
                .collect(),
        }
    }
}

impl KeyLayout for FakeLayout {
    fn scan_to_virtual(&self, value: u32) -> u32 {
        self.vk.get(&value).copied().unwrap_or(0xFF)
    }
    fn virtual_to_scan(&self, _: u32) -> u32 {
        0
    }
    fn vk_key_scan(&self, _: char) -> i16 {
        -1
    }
    fn to_unicode(&self, virtual_code: u32) -> Option<String> {
        self.text.get(&virtual_code).cloned()
    }
}

/// Holds every start until the test lets it go, so the page can be read while scripts start.
struct Gate {
    inner: Arc<dyn ScriptLoader>,
    open: Mutex<bool>,
    changed: Condvar,
}

impl Gate {
    fn set(&self, open: bool) {
        *lock(&self.open) = open;
        self.changed.notify_all();
    }
}

impl ScriptLoader for Gate {
    fn declare(&self, path: &Path) -> Result<Vec<Declared>, String> {
        let mut open = lock(&self.open);
        let mut waited = 0;
        while !*open && waited < 600 {
            open = self
                .changed
                .wait_timeout(open, Duration::from_millis(100))
                .map(|(guard, _)| guard)
                .unwrap_or_else(|e| e.into_inner().0);
            waited += 1;
        }
        drop(open);
        self.inner.declare(path)
    }
}

struct NoIdentifiers;

impl IdentifierObjects for NoIdentifiers {
    fn create(&self, _: usize, _: InputType, _: i64) -> Res<usize> {
        Err(ScriptsError::Internal("no Qt here".to_owned()))
    }
    fn fields(&self, _: usize) -> Res<(InputType, i64)> {
        Err(ScriptsError::Internal("no Qt here".to_owned()))
    }
}

struct NoLabels;

impl PhysicalLabels for NoLabels {
    fn label(&self, _: Option<&str>, _: InputType, _: i64) -> Res<String> {
        Ok(String::new())
    }
}

struct Rig {
    list: ScriptList,
    model: Arc<FakeProfile>,
    backend: Arc<RustScriptsBackend>,
    gate: Arc<Gate>,
}

fn rig(golden: &Value) -> Rig {
    crate::test_registry::ensure_registry();
    let layout: Arc<dyn KeyLayout + Send + Sync> =
        Arc::new(FakeLayout::from_golden(&golden["layout"]));
    let tables = Arc::new(Mutex::new(KeyTables::new()));
    let logical = Arc::new(FakeLogical(Mutex::new(LogicalRows::new(
        counting_ids(),
        Default::default(),
    ))));
    for control in golden["controls"].as_array().unwrap() {
        let kind = InputType::from_name(control[0].as_str().unwrap()).unwrap();
        logical.create(kind).unwrap();
    }
    let mut osc_rows = OscRows::new(counting_ids());
    osc_rows.load_dict(&json!({"inputs": golden["osc_inputs"]}), false);
    let osc = Arc::new(FakeOsc(Mutex::new(osc_rows)));

    let folder = fixtures();
    let scripts = golden["profile_scripts"]
        .as_str()
        .unwrap()
        .replace("$F", &folder)
        .replace("<profile><scripts>", "<scripts>")
        .replace("</scripts></profile>", "</scripts>");
    let xml = EMPTY_PROFILE.replace("<scripts/>", &scripts).replace(
        "<mode>Default</mode>",
        "<mode>Default</mode>\n        <mode>Second</mode>",
    );
    let mut model = ProfileModel::load(&xml, None, &LoadContext::default()).unwrap();
    let next = Arc::new(AtomicU64::new(100));
    model.set_id_source(move || {
        format!(
            "00000000-0000-4000-8000-{:012}",
            next.fetch_add(1, Ordering::SeqCst)
        )
    });
    let model = Arc::new(FakeProfile(Mutex::new(model)));

    let keys = Arc::new(TableKeys::new(tables.clone(), layout.clone()));
    let gate = Arc::new(Gate {
        inner: Arc::new(ScriptDeclarer::new(layout, tables)),
        open: Mutex::new(false),
        changed: Condvar::new(),
    });
    let list = ScriptList::new(model.clone(), gate.clone(), logical, osc, keys.clone());
    let host = Arc::new(OwnerHost::new(list.clone(), Arc::new(NoLabels)));
    let backend = Arc::new(RustScriptsBackend::new(host, keys, Arc::new(NoIdentifiers)));
    Rig {
        list,
        model,
        backend,
        gate,
    }
}

// -- reading the page ---------------------------------------------------------------------

fn kind_index(kind: Kind) -> usize {
    [
        Kind::Bool,
        Kind::Float,
        Kind::Int,
        Kind::Keyboard,
        Kind::LogicalDevice,
        Kind::OscInput,
        Kind::Mode,
        Kind::Selection,
        Kind::String,
        Kind::PhysicalInput,
        Kind::VirtualInput,
    ]
    .iter()
    .position(|k| *k == kind)
    .unwrap()
}

fn element_json(e: &Element) -> Value {
    let children: Vec<Value> = e.elements().map(element_json).collect();
    let attrs: Vec<Value> = e.attributes.iter().map(|(k, v)| json!([k, v])).collect();
    let body = if children.is_empty() {
        Value::String(e.text().unwrap_or_default())
    } else {
        Value::Array(children)
    };
    json!([e.tag, attrs, body])
}

/// Script ids (UUID 4 text) named by their first appearance, paths by `$F`.
struct Names {
    folder: String,
    ids: Vec<String>,
}

impl Names {
    fn text(&mut self, text: &str) -> String {
        let text = text.replace(&self.folder, "$F");
        let b = text.as_bytes();
        let is_id = b.len() == 36
            && [8, 13, 18, 23].iter().all(|i| b[*i] == b'-')
            && b[14] == b'4'
            && text
                .chars()
                .enumerate()
                .all(|(i, c)| [8, 13, 18, 23].contains(&i) || c.is_ascii_hexdigit());
        if !is_id {
            return text;
        }
        let at = match self.ids.iter().position(|i| *i == text) {
            Some(at) => at,
            None => {
                self.ids.push(text);
                self.ids.len() - 1
            }
        };
        format!("SID{}", at + 1)
    }

    fn json(&mut self, value: &Value) -> Value {
        match value {
            Value::String(s) => Value::String(self.text(s)),
            Value::Array(a) => Value::Array(a.iter().map(|v| self.json(v)).collect()),
            Value::Object(o) => {
                Value::Object(o.iter().map(|(k, v)| (k.clone(), self.json(v))).collect())
            }
            other => other.clone(),
        }
    }
}

fn state(rig: &Rig, names: &mut Names) -> Value {
    let be = &rig.backend;
    let mut rows = Vec::new();
    for row in 0..be.script_count() {
        let vars: Vec<String> = be
            .script_variables(row)
            .unwrap()
            .into_iter()
            .map(|h| be.info(h).unwrap().name)
            .collect();
        rows.push(json!({
            "path": names.text(&be.script_text(row, Field::Path).unwrap()),
            "name": be.script_text(row, Field::Name).unwrap(),
            "load_error": names.text(&be.script_text(row, Field::LoadError).unwrap()),
            "starting": be.script_starting(row).unwrap(),
            "vars": vars,
        }));
    }
    let xml = {
        let model = lock(&rig.model.0);
        element_json(&model.document().scripts)
    };
    json!({"rows": rows, "xml": names.json(&xml)})
}

// -- one call ---------------------------------------------------------------------------

fn handle(be: &RustScriptsBackend, spec: &Value) -> u64 {
    let row = usize::try_from(spec[1].as_i64().unwrap()).unwrap();
    let name = spec[2].as_str().unwrap();
    if let Ok(handles) = be.script_variables(row) {
        for h in handles {
            if be.info(h).map(|i| i.name).as_deref() == Ok(name) {
                return h;
            }
        }
    }
    1_000_000
}

fn val_of(arg: &Value) -> Val {
    let v = &arg["v"];
    match arg["t"].as_str().unwrap() {
        "bool" => Val::Bool(v.as_bool().unwrap()),
        "int" => Val::Int(v.as_i64().unwrap()),
        "float" => Val::Float(v.as_f64().unwrap()),
        _ => Val::Text(v.as_str().unwrap().to_owned()),
    }
}

fn val_json(v: &Val) -> Value {
    match v {
        Val::Bool(b) => json!({"t": "bool", "v": b}),
        Val::Int(i) => json!({"t": "int", "v": i}),
        Val::Float(f) => json!({"t": "float", "v": f}),
        Val::Text(t) => json!({"t": "str", "v": t}),
    }
}

fn answer<T>(result: Res<T>, to_json: impl FnOnce(T) -> Value) -> Value {
    match result {
        Ok(v) => json!({"ok": to_json(v)}),
        Err(e) => json!({"error": e.to_string()}),
    }
}

fn call(be: &RustScriptsBackend, step: &[Value], folder: &str) -> Value {
    let method = step[0].as_str().unwrap();
    let args = &step[1..];
    let var = |i: usize| -> u64 { handle(be, &args[i]) };
    let text = |i: usize| -> String { args[i].as_str().unwrap().replace("$F", folder) };
    let num = |i: usize| -> i64 { args[i].as_i64().unwrap() };
    let unit = |_: ()| Value::Null;
    match method {
        "script_count" => json!({"ok": be.script_count()}),
        "script_text" => {
            let field = match args[1].as_str().unwrap() {
                "path" => Field::Path,
                "name" => Field::Name,
                _ => Field::LoadError,
            };
            answer(be.script_text(num(0) as usize, field), Value::String)
        }
        "script_starting" => answer(be.script_starting(num(0) as usize), Value::Bool),
        "script_variables" => answer(be.script_variables(num(0) as usize), |hs| {
            json!(hs
                .into_iter()
                .map(|h| be.info(h).unwrap().name)
                .collect::<Vec<_>>())
        }),
        "kind" => answer(be.kind(var(0)), |k| json!(kind_index(k))),
        "add_script" => answer(be.add_script(&text(0)), unit),
        "index_of" => answer(be.index_of(&text(0), &text(1)), |i| json!(i)),
        "remove_script" => answer(be.remove_script(&text(0), &text(1)), unit),
        "rename_script" => answer(be.rename_script(&text(0), &text(1), &text(2)), unit),
        "info" => answer(be.info(var(0)), |i| {
            json!([i.description, i.name, i.tag, i.is_optional])
        }),
        "is_valid" => answer(be.is_valid(var(0)), Value::Bool),
        "value" => answer(be.value(var(0)), |v| val_json(&v)),
        "set_value" => answer(be.set_value(var(0), val_of(&args[1])), unit),
        "range" => answer(be.range(var(0)), |(lo, hi)| json!([lo, hi])),
        "options" => answer(be.options(var(0)), |o| json!(o)),
        "valid_types" => answer(be.valid_types(var(0)), |t| json!(t)),
        "key_name" => answer(be.key_name(var(0)), |n| json!(n)),
        "set_key" => {
            let identifier: Vec<i64> = args[1]
                .as_array()
                .unwrap()
                .iter()
                .map(|v| v.as_i64().unwrap())
                .collect();
            answer(be.set_key(var(0), &identifier), unit)
        }
        "ld_label" => answer(be.ld_label(var(0)), Value::String),
        "ld_shown" => answer(be.ld_shown(var(0)), |(t, i)| json!([t, i])),
        "ld_choose" => answer(
            be.ld_choose(var(0), args[1].as_str().unwrap(), num(2)),
            Value::Bool,
        ),
        "osc_choices" => answer(be.osc_choices(var(0)), |c| json!(c)),
        "osc_is_missing" => answer(be.osc_is_missing(var(0)), Value::Bool),
        "osc_uid" => answer(be.osc_uid(var(0)), |u| json!(u)),
        "set_osc_uid" => answer(be.set_osc_uid(var(0), args[1].as_str().unwrap()), unit),
        "set_physical" => answer(
            be.set_physical(
                var(0),
                &JoystickEvent {
                    device_guid: args[1].as_str().unwrap().to_owned(),
                    event_type: args[2].as_str().unwrap().to_owned(),
                    identifier: num(3),
                },
            ),
            unit,
        ),
        "canonical_input_type" => answer(
            be.canonical_input_type(args[0].as_str().unwrap()),
            Value::String,
        ),
        "virtual_type" => answer(be.virtual_type(var(0)), Value::String),
        "set_virtual_type" => answer(be.set_virtual_type(var(0), args[1].as_str().unwrap()), unit),
        "virtual_input_id" => answer(be.virtual_input_id(var(0)), |i| json!(i)),
        "set_virtual_input_id" => answer(be.set_virtual_input_id(var(0), num(1)), unit),
        "vjoy_id" => answer(be.vjoy_id(var(0)), |i| json!(i)),
        "set_vjoy_id" => answer(be.set_vjoy_id(var(0), num(1)), unit),
        other => panic!("the golden calls {other}, which this test does not know"),
    }
}

// -- the tests ----------------------------------------------------------------------------

/// The old program's answers and pages for the golden's calls.
#[test]
fn every_call_gives_python_s_answer_pages_and_saved_scripts() {
    let golden = golden();
    let rig = rig(&golden);
    let mut names = Names {
        folder: fixtures(),
        ids: Vec::new(),
    };
    let folder = names.folder.clone();

    // The profile's scripts start (the gate holds them), then every start ends.
    rig.list.reload();
    let now = state(&rig, &mut names);
    assert_eq!(
        now, golden["initial_now"],
        "the page while the scripts start"
    );
    rig.gate.set(true);
    assert!(rig.list.wait_started(Duration::from_secs(60)));
    let after = state(&rig, &mut names);
    assert_eq!(after, golden["initial"], "the page once they started");

    let mut expected_after = golden["initial"].clone();
    for (n, entry) in golden["steps"].as_array().unwrap().iter().enumerate() {
        rig.gate.set(false);
        let step = entry["step"].as_array().unwrap();
        let result = call(&rig.backend, step, &folder);
        let result = names.json(&result);
        // The one answer that differs from the frozen Python on purpose: renaming a script
        // that is not there (PY-RENAME-SCRIPT-NOT-FOUND, Python: an `AttributeError` out of
        // `None.name = ..`).
        let expected = if step[0] == "rename_script" && step[2] == "Nobody" {
            json!({"error": "refused: Unable to find script $F\\second.py with name 'Nobody'"})
        } else {
            entry["result"].clone()
        };
        assert_eq!(result, expected, "step {n}: {step:?}");
        if let Some(after) = entry.get("after") {
            expected_after = after.clone();
        }
        let expected_now = entry.get("now").unwrap_or(&expected_after);
        let now = state(&rig, &mut names);
        assert_eq!(
            &now, expected_now,
            "step {n} {step:?}: the page while it starts"
        );
        rig.gate.set(true);
        assert!(rig.list.wait_started(Duration::from_secs(60)), "step {n}");
        let after = state(&rig, &mut names);
        assert_eq!(
            after, expected_after,
            "step {n} {step:?}: the page once started"
        );
    }
}
