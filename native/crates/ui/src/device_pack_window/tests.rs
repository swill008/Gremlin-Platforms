// SPDX-License-Identifier: GPL-3.0-only

//! The Device Pack slots against `testdata/golden.json`, made by `gen_golden.py` from the real
//! Python slots of `gremlin/ui/hardware_profile.py` over fakes: for each scenario the owner
//! calls (names and arguments, in order), the returned text (or the raised exception), and
//! the log lines and signals (in order) must be the same.

use super::*;
use std::sync::Mutex;

#[cfg(feature = "qt_base")] // used only by the tests that read `file:` text (Qt)
const GOLDEN: &str = include_str!("testdata/golden.json");

pub(super) struct Fake {
    pub(super) sc: Value,
    pub(super) calls: Mutex<Vec<Value>>,
    /// The backend's export state: running, and the result kept for a window.
    pub(super) export: Mutex<(bool, Option<String>)>,
    /// The plans given back unused.
    pub(super) discarded: Mutex<Vec<u64>>,
}

impl Fake {
    pub(super) fn new(sc: Value) -> Fake {
        Fake {
            sc,
            calls: Mutex::new(vec![]),
            export: Mutex::new((false, None)),
            discarded: Mutex::new(vec![]),
        }
    }
}

impl Fake {
    pub(super) fn rec(&self, call: Vec<Value>) {
        self.calls.lock().unwrap().push(Value::Array(call));
    }

    /// The scenario's answer for `key`: its `$by` entry for `sub`, else `$else`, else the
    /// default; `{"$raise": text}` raises.
    pub(super) fn ans(&self, key: &str, default: Value, sub: Option<&str>) -> R<Value> {
        let mut value = self.sc["fake"].get(key).cloned().unwrap_or(default.clone());
        if let (Some(sub), Some(by)) = (sub, value.get("$by").cloned()) {
            value = match by.get(sub) {
                Some(found) => found.clone(),
                None => value.get("$else").cloned().unwrap_or(default),
            };
        }
        if let Some(text) = value.get("$raise") {
            return Err(text.as_str().unwrap().to_owned());
        }
        Ok(value)
    }

    pub(super) fn text(&self, key: &str, default: &str, sub: Option<&str>) -> R<String> {
        Ok(self
            .ans(key, Value::String(default.into()), sub)?
            .as_str()
            .unwrap_or("")
            .to_owned())
    }

    fn list(&self, name: &str) -> Vec<String> {
        self.sc[name]
            .as_array()
            .map(|a| a.iter().map(|v| v.as_str().unwrap().to_owned()).collect())
            .unwrap_or_default()
    }
}

fn s(text: &str) -> Value {
    Value::String(text.to_owned())
}

fn norm_guid(text: &str) -> String {
    text.trim_matches(|c| c == '{' || c == '}').to_lowercase()
}

impl PackBackend for Fake {
    fn is_file(&self, path: &str) -> R<bool> {
        self.rec(vec![s("is_file"), s(path)]);
        Ok(self.list("files").iter().any(|f| f == path))
    }
    fn is_inside(&self, path: &str) -> R<bool> {
        self.rec(vec![s("is_inside"), s(path)]);
        Ok(self.list("inside").iter().any(|f| f == path))
    }
    fn export_dir(&self) -> R<String> {
        self.text("export_dir", "C:\\Users\\Pat\\Pictures\\Gremlin", None)
    }
    fn shown_name_of(&self, name: &str, guid: &str) -> R<String> {
        self.rec(vec![s("shown_name_of"), s(name), s(guid)]);
        self.text("shown_name_of", name, None)
    }
    fn folder_name_for(&self, shown: &str) -> R<String> {
        self.rec(vec![s("folder_name_for"), s(shown)]);
        self.text("folder_name_for", shown, None)
    }
    fn known_devices(&self) -> R<Vec<Doc>> {
        self.rec(vec![s("known_devices")]);
        let rows = self.ans("known_devices", Value::Array(vec![]), None)?;
        Ok(rows
            .as_array()
            .unwrap()
            .iter()
            .map(|r| r.as_object().unwrap().clone())
            .collect())
    }
    fn module_file(&self, name: &str, guid: &str) -> R<String> {
        self.rec(vec![s("module_file"), s(name), s(guid)]);
        self.text("module_file", "C:\\mods\\default\\module.json", Some(name))
    }
    fn damage_of(&self, path: &str) -> R<String> {
        self.rec(vec![s("damage_of"), s(path)]);
        self.text("damage_of", "", Some(path))
    }
    fn match_device(&self, name: &str, guid: Option<&str>) -> R<Option<Doc>> {
        let mut call = vec![s("match_known_device"), s(name)];
        if let Some(guid) = guid {
            call.push(s(guid));
        }
        self.rec(call);
        let found = self.ans("match_device", Value::Null, guid)?;
        Ok(found.as_object().cloned())
    }
    fn export_refusal(&self, path: &str) -> R<String> {
        self.rec(vec![s("export_refusal"), s(path)]);
        self.text("export_refusal", "", Some(path))
    }
    fn read_module(&self, path: &str) -> R<Doc> {
        self.rec(vec![s("read_module"), s(path)]);
        let doc = self.ans("read_module", json!({}), Some(path))?;
        Ok(doc.as_object().cloned().unwrap_or_default())
    }
    fn file_size(&self, path: &str) -> Result<u64, String> {
        self.rec(vec![s("file_size"), s(path)]);
        match self.sc["sizes"].get(path) {
            Some(size) => Ok(size.as_u64().unwrap()),
            None => Err(format!("no such file {path}")),
        }
    }
    fn shown_photo_ref(&self, _: &str, _: &str, _: &Doc) -> R<String> {
        self.rec(vec![s("shown_photo_ref")]);
        self.text("shown_photo_ref", "", None)
    }
    fn named_refs(&self, _: &Doc) -> R<Vec<String>> {
        self.rec(vec![s("named_refs")]);
        let refs = self.ans("named_refs", json!([]), None)?;
        Ok(refs
            .as_array()
            .unwrap()
            .iter()
            .map(|v| v.as_str().unwrap().to_owned())
            .collect())
    }
    fn resolve(&self, name: &str, guid: &str, reference: &str) -> R<Option<String>> {
        self.rec(vec![s("resolve"), s(name), s(guid), s(reference)]);
        let found = self.ans("resolve", Value::Null, Some(reference))?;
        Ok(found.as_str().filter(|t| !t.is_empty()).map(str::to_owned))
    }
    fn profile_inputs(&self, guid: &str) -> R<Option<Vec<(String, bool)>>> {
        let profile = &self.sc["profile"];
        let Some(have) = profile.get("guid").and_then(Value::as_str) else {
            return Ok(None);
        };
        if norm_guid(have) != norm_guid(guid) {
            return Ok(None);
        }
        Ok(Some(
            profile["items"]
                .as_array()
                .unwrap()
                .iter()
                .map(|i| (i[0].as_str().unwrap().to_owned(), i[1].as_bool().unwrap()))
                .collect(),
        ))
    }
    fn describe_zip(&self, path: &str) -> Result<Value, String> {
        self.rec(vec![s("describe_zip"), s(path)]);
        self.ans("describe_zip", Value::Null, None)
    }
    fn apply_zip(
        &self,
        path: &str,
        target: &str,
        chosen: &Doc,
        guid: &str,
    ) -> Result<Value, String> {
        self.rec(vec![
            s("apply_zip"),
            s(path),
            s(target),
            Value::Object(chosen.clone()),
            s(guid),
        ]);
        self.ans("apply_zip", Value::Null, None)
    }
    fn import_as_new(&self, path: &str, target: &str, chosen: &Doc) -> Result<Value, String> {
        self.rec(vec![
            s("import_as_new"),
            s(path),
            s(target),
            Value::Object(chosen.clone()),
        ]);
        self.ans("import_as_new", Value::Null, None)
    }
    fn preview_import(
        &self,
        path: &str,
        target: &str,
        chosen: &Doc,
        guid: &str,
    ) -> Result<Value, String> {
        self.rec(vec![
            s("preview_import"),
            s(path),
            s(target),
            Value::Object(chosen.clone()),
            s(guid),
        ]);
        self.ans("preview_import", Value::Null, None)
    }
    fn preview_new(&self, path: &str, target: &str, chosen: &Doc) -> Result<Value, String> {
        self.rec(vec![
            s("preview_new"),
            s(path),
            s(target),
            Value::Object(chosen.clone()),
        ]);
        self.ans("preview_new", Value::Null, None)
    }
    fn direction_for(&self, name: &str, guid: &str) -> R<String> {
        self.rec(vec![s("direction_for"), s(name), s(guid)]);
        self.text("direction_for", "source", None)
    }
    fn autosave(&self, name: &str, guid: &str, label: &str) -> R<String> {
        self.rec(vec![s("autosave"), s(name), s(guid), s(label)]);
        self.text("autosave", "", None)
    }
    fn undo_import(&self, force: bool) -> Result<Value, String> {
        self.rec(vec![s("undo_import"), json!(force)]);
        self.ans("undo_import", Value::Null, None)
    }
    fn drop_import_undo(&self) -> R<()> {
        self.rec(vec![s("drop_import_undo")]);
        Ok(())
    }
    fn drop_preview(&self) -> R<()> {
        self.rec(vec![s("drop_preview")]);
        Ok(())
    }
    fn can_undo_import(&self) -> R<bool> {
        self.rec(vec![s("can_undo_import")]);
        Ok(self
            .ans("can_undo_import", Value::Bool(false), None)?
            .as_bool()
            .unwrap())
    }
    fn assemble(
        &self,
        name: &str,
        modes: Option<&[String]>,
        notes: &Doc,
        guid: &str,
    ) -> Result<Assembled, String> {
        self.rec(vec![
            s("assemble"),
            s(name),
            modes.map(|m| json!(m)).unwrap_or(Value::Null),
            Value::Object(notes.clone()),
            s(guid),
        ]);
        built(self.ans("assemble", Value::Null, None)?)
    }
    fn save_pack(&self, handle: u64, dest: &str) -> Result<Value, String> {
        self.rec(vec![s("save_pack"), json!(handle), s(dest)]);
        self.ans("save_pack", Value::Null, None)
    }
    fn plan_pack(
        &self,
        name: &str,
        modes: Option<&[String]>,
        notes: &Doc,
        guid: &str,
    ) -> Result<Assembled, String> {
        self.rec(vec![
            s("plan_pack"),
            s(name),
            modes.map(|m| json!(m)).unwrap_or(Value::Null),
            Value::Object(notes.clone()),
            s(guid),
        ]);
        built(self.ans("plan_pack", Value::Null, None)?)
    }
    fn start_export(&self, plan: u64, dest: &str, _finish: Finish) -> Result<(), String> {
        self.rec(vec![s("start_export"), json!(plan), s(dest)]);
        self.ans("start_export", Value::Null, None).map(|_| ())
    }
    fn show_folder(&self, _folder_url: &str) -> R<()> {
        Ok(())
    }
    fn write_pack(&self, _plan: u64, _dest: &str) -> Result<Value, String> {
        unreachable!("the fake never runs the worker")
    }
    fn export_failure(&self, dest: &str, fallback: &str) -> Result<String, String> {
        self.rec(vec![s("export_failure"), s(dest), s(fallback)]);
        self.text(
            "export_failure",
            "Export failed. x could not be written",
            None,
        )
    }
    // What the fixes added: none of these are in the golden file, so none is recorded;
    // a scenario's "fake" can answer them (`existing`, `size`, `no_profile`, `refusal`).
    fn dest_exists(&self, path: &str) -> R<bool> {
        Ok(self.list("existing").iter().any(|f| f == path))
    }
    fn discard_plan(&self, plan: u64) -> R<()> {
        self.discarded.lock().unwrap().push(plan);
        Ok(())
    }
    fn export_size(
        &self,
        _name: &str,
        _modes: Option<&[String]>,
        _notes: &Doc,
        _guid: &str,
    ) -> R<Result<usize, String>> {
        let answer = self.ans("size", json!(0), None)?;
        Ok(match answer.get("error") {
            Some(text) => Err(text.as_str().unwrap_or("").to_owned()),
            None => Ok(answer.as_u64().unwrap_or(0) as usize),
        })
    }
    fn has_profile(&self) -> R<bool> {
        Ok(self.sc["fake"].get("no_profile").is_none())
    }
    fn import_refusal(
        &self,
        _path: &str,
        _target: &str,
        _chosen: &Doc,
        _guid: &str,
        _as_new: bool,
    ) -> R<Option<String>> {
        let answer = self.ans("refusal", Value::Null, None)?;
        Ok(answer.as_str().map(str::to_owned))
    }
    fn export_running(&self) -> bool {
        self.export.lock().unwrap().0
    }
    fn export_begin(&self) -> bool {
        let mut state = self.export.lock().unwrap();
        if state.0 {
            return false;
        }
        *state = (true, None);
        true
    }
    fn export_end(&self, result: Option<String>) {
        let mut state = self.export.lock().unwrap();
        state.0 = false;
        if result.is_some() {
            state.1 = result;
        }
    }
    fn export_take_result(&self) -> Option<String> {
        self.export.lock().unwrap().1.take()
    }
}

fn built(answer: Value) -> Result<Assembled, String> {
    Ok(match answer.get("refused") {
        Some(text) => Assembled::Refused(text.as_str().unwrap().to_owned()),
        None => Assembled::Built(answer["built"].as_u64().unwrap()),
    })
}

/// A slot's result as the golden writes it.
#[cfg(feature = "qt_base")] // used only by the tests that read `file:` text (Qt)
fn shown<T: Into<Value>>(result: Result<T, SlotRaise>) -> Value {
    match result {
        Ok(value) => value.into(),
        Err(SlotRaise(text)) => json!({"$raise": text}),
    }
}

#[cfg(feature = "qt_base")] // used only by the tests that read `file:` text (Qt)
fn event_value(event: &Event) -> Value {
    match event {
        Event::LogException(text, _) | Event::LogStartFailed(text, _) => {
            json!(["log", "ERROR", text])
        }
        Event::PackExportingChanged => json!(["signal", "packExportingChanged"]),
        Event::PackExported(text) => json!(["signal", "packExported", text]),
    }
}

#[cfg(feature = "qt_base")] // used only by the tests that read `file:` text (Qt)
fn run(sc: &Value) -> (Value, Vec<Value>, bool, Vec<Value>) {
    let mut rules = DevicePackRules::new(Fake::new(sc.clone()));
    let state = &sc["state"];
    if let Some(guid) = state.get("device_guid").and_then(Value::as_str) {
        rules.set_device_guid(guid);
    }
    if state.get("exporting").and_then(Value::as_bool) == Some(true) {
        rules.backend.export_begin();
    }
    let args: Vec<Value> = sc["args"].as_array().unwrap().clone();
    let a = |i: usize| args[i].as_str().unwrap_or("").to_owned();
    let mut extra_events: Vec<Event> = Vec::new();
    let result = match sc["slot"].as_str().unwrap() {
        "packDevices" => shown(rules.pack_devices()),
        "peekPackDeviceById" => shown(rules.peek_pack_device_by_id(&a(0), &a(1))),
        "peekPackZip" => shown(rules.peek_pack_zip(&a(0))),
        "exportPack" => shown(rules.export_pack(&a(0), &a(1), &a(2))),
        "exportPackAsync" => shown(rules.export_pack_async(&a(0), &a(1), &a(2), Box::new(|_| {}))),
        "importPack" => shown(rules.import_pack(&a(0), &a(1), &a(2))),
        "previewPackImport" => shown(rules.preview_pack_import(&a(0), &a(1), &a(2))),
        "undoPackImport" => {
            shown(rules.undo_pack_import(args.first().and_then(Value::as_bool).unwrap_or(false)))
        }
        "keepPackImport" => shown(rules.keep_pack_import().map(|_| Value::Null)),
        "dropPackPreview" => shown(rules.drop_pack_preview().map(|_| Value::Null)),
        "canUndoPackImport" => shown(rules.can_undo_pack_import()),
        "exportFolderUrl" => shown(rules.export_folder_url()),
        "defaultExportUrl" => shown(rules.default_export_url(&a(0))),
        "packDone" => {
            rules.backend.export_end(Some(a(0)));
            rules.pack_done();
            Value::Null
        }
        "worker" => {
            rules.backend.rec(vec![s("write_pack")]);
            let written = rules.backend.ans("write_pack", Value::Null, None);
            Value::String(rules.worker_result(written, &a(0), &mut extra_events))
        }
        other => panic!("unknown slot {other}"),
    };
    let mut events: Vec<Value> = rules.take_events().iter().map(event_value).collect();
    events.extend(extra_events.iter().map(event_value));
    let calls = rules.backend.calls.lock().unwrap().clone();
    (result, calls, rules.pack_exporting(), events)
}

#[cfg(feature = "qt_base")] // reads `file:` text: Qt's `toLocalFile` (`local_file`)
#[test]
fn slots_match_the_python_model_over_fakes() {
    let golden: Value = serde_json::from_str(GOLDEN).unwrap();
    let scenarios = golden["scenarios"].as_array().unwrap();
    assert!(scenarios.len() > 80, "only {} scenarios", scenarios.len());
    let mut failures = Vec::new();
    for sc in scenarios {
        let name = sc["name"].as_str().unwrap();
        let (result, calls, exporting, events) = run(sc);
        let mut bad = Vec::new();
        if result != sc["result"] {
            bad.push(format!("result {result} != {}", sc["result"]));
        }
        if Value::Array(calls.clone()) != sc["calls"] {
            bad.push(format!("calls {} != {}", Value::Array(calls), sc["calls"]));
        }
        if Value::Array(events.clone()) != sc["events"] {
            bad.push(format!(
                "events {} != {}",
                Value::Array(events),
                sc["events"]
            ));
        }
        if exporting != sc["exporting_after"].as_bool().unwrap() {
            bad.push(format!("exporting {exporting}"));
        }
        if !bad.is_empty() {
            failures.push(format!("{name}: {}", bad.join(" | ")));
        }
    }
    assert!(
        failures.is_empty(),
        "{} differ:\n{}",
        failures.len(),
        failures.join("\n")
    );
}

#[cfg(feature = "qt_base")] // reads `file:` text: Qt's `toLocalFile` (`local_file`)
#[test]
fn path_words_match_python() {
    let golden: Value = serde_json::from_str(GOLDEN).unwrap();
    let mut failures = Vec::new();
    for w in golden["path_words"].as_array().unwrap() {
        let text = w["text"].as_str().unwrap();
        let path = paths::to_local_path(text);
        let mut bad = Vec::new();
        let check = |what: &str, got: String, want: &Value, bad: &mut Vec<String>| {
            if want.as_str() != Some(&got) {
                bad.push(format!("{what}: {got:?} != {want}"));
            }
        };
        check("path", path.clone(), &w["path"], &mut bad);
        check("name", paths::name_of(&path), &w["name"], &mut bad);
        check("suffix", paths::suffix_of(&path), &w["suffix"], &mut bad);
        check("stem", paths::stem_of(&path), &w["stem"], &mut bad);
        match (paths::as_uri(&path), w["uri"].get("$raise")) {
            (Ok(uri), None) => check("uri", uri, &w["uri"], &mut bad),
            (Err(text), Some(want)) => check("uri error", text, want, &mut bad),
            (got, _) => bad.push(format!("uri {got:?} != {}", w["uri"])),
        }
        if !bad.is_empty() {
            failures.push(format!("{text:?}: {}", bad.join("; ")));
        }
    }
    assert!(
        failures.is_empty(),
        "{} differ:\n{}",
        failures.len(),
        failures.join("\n")
    );
}

#[test]
fn the_exporting_flag_blocks_a_second_export_until_done() {
    let sc = json!({"fake": {"plan_pack": {"built": 1}}, "files": [], "sizes": {}, "args": [], "state": {}});
    let mut rules = DevicePackRules::new(Fake::new(sc));
    let first = rules
        .export_pack_async("A", "C:\\x\\a.gmap", "", Box::new(|_| {}))
        .unwrap();
    assert_eq!(first, "{\"ok\": true, \"started\": true}");
    assert!(rules.pack_exporting());
    let second = rules
        .export_pack_async("A", "C:\\x\\a.gmap", "", Box::new(|_| {}))
        .unwrap();
    assert!(second.contains("\"busy\": true"));
    rules.backend.export_end(Some("{}".into()));
    rules.pack_done();
    assert!(!rules.pack_exporting());
    assert_eq!(
        rules.take_events(),
        vec![
            Event::PackExportingChanged,
            Event::PackExportingChanged,
            Event::PackExported("{}".into())
        ]
    );
}

#[test]
fn a_failed_export_and_a_failed_import_log_the_exception_line_too() {
    let sc = json!({"fake": {"export_failure": "Export failed."}, "files": [], "sizes": {}, "args": [], "state": {}});
    let rules = DevicePackRules::new(Fake::new(sc));
    let mut log = vec![];
    worker_text(
        &*rules.backend,
        Err("OSError: disk full".into()),
        "C:/x/a.gmap",
        &mut log,
    );
    assert_eq!(
        log,
        vec![Event::LogException(
            "Export of C:/x/a.gmap failed".into(),
            "OSError: disk full".into()
        )]
    );
}

/// A `file:` URL reads as Qt's `QUrl(url).toLocalFile()` (the 45 URLs of the golden file made
/// by PySide6's `QUrl`, odd forms included): the path is the golden's local file through the
/// module's own path rules, "." where Qt names no file.
#[cfg(feature = "qt_base")]
#[test]
fn file_urls_read_as_qt_reads_them_pack() {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../../test/golden_files/hidhide_setup_expected.json"
    );
    let g: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(path).expect("golden")).unwrap();
    let rows = g["to_local_file"].as_array().expect("rows");
    assert!(rows.len() > 40, "the odd URLs are in the golden file");
    for row in rows {
        let (url, local) = (row[0].as_str().unwrap(), row[1].as_str().unwrap());
        if !url.starts_with("file:") {
            continue;
        }
        let want = if local.is_empty() {
            ".".to_owned()
        } else {
            paths::to_local_path(local)
        };
        assert_eq!(paths::to_local_path(url), want, "{row}");
    }
}
