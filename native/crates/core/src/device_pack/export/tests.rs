// SPDX-License-Identifier: GPL-3.0-only

//! The export side against the old program (`testdata/export.json`, made by `export_gen.py` from
//! the old device pack module over the device folders and the profile of
//! `device_zip/testdata`). Compared: every plan, every `.gmap`'s entry names (the pictures
//! sorted among themselves: the old program's order is a set's), each entry's text and compression
//! method, the info, the save results, the traces, the device list and the mode counts.
//! Zip timestamps are not compared.

use std::cell::RefCell;
use std::io::Read;

use base64::Engine;
use serde_json::json;

use super::super::tests::{Dir, FakeStore};
use super::*;
use crate::device_zip::tests::{
    json_of, profile, Env, BRACED, BROKEN, BROKEN_GUID, GHOST, GHOST_GUID, LEFT, LEFT_ID,
};

fn golden() -> Value {
    json_of(include_str!("../testdata/export.json"))
}

/// The device folders as the old program's run had them, under one scratch folder.
struct Fixture {
    modules: Dir,
    out: Dir,
}

impl Fixture {
    fn new() -> Fixture {
        let modules = Dir::new();
        let out = Dir::new();
        let put = |folder: &str, file: &str, data: &[u8]| {
            let path = modules.0.join(folder).join(file);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, data).unwrap();
        };
        put(
            "Left stick",
            "module.json",
            include_bytes!("../../device_zip/testdata/inputs_left/module.json"),
        );
        put(
            "Left stick",
            "device.json",
            include_bytes!("../../device_zip/testdata/inputs_left/device.json"),
        );
        for (file, data) in [
            (
                "photo.png",
                &include_bytes!("../../device_zip/testdata/inputs_left/pictures/photo.png")[..],
            ),
            (
                "chip.png",
                &include_bytes!("../../device_zip/testdata/inputs_left/pictures/chip.png")[..],
            ),
            (
                "device-image.png",
                &include_bytes!("../../device_zip/testdata/inputs_left/pictures/device-image.png")
                    [..],
            ),
            (
                "unused.png",
                &include_bytes!("../../device_zip/testdata/inputs_left/pictures/unused.png")[..],
            ),
        ] {
            put("Left stick", &format!("pictures/{file}"), data);
        }
        put(
            "Broken stick",
            "module.json",
            include_bytes!("../../device_zip/testdata/inputs_broken_module.bin"),
        );
        put(
            "Broken stick",
            "device.json",
            br#"{"id": "BBBBBBBB000011112222333344445555", "device": "Broken stick"}"#,
        );
        Fixture { modules, out }
    }

    fn store(&self) -> FakeStore {
        let mut store = FakeStore::new(&self.modules.0);
        let refusals = json_of(include_str!("../../device_zip/testdata/refusals.json"));
        store.damage_text = refusals["damaged_reason"].as_str().unwrap().to_owned();
        store
    }

    /// Temporary folders as `<MODULES>` and `<OUT>`, `/` for separators.
    fn norm(&self, text: &str) -> String {
        let mut out = text.replace('\\', "/");
        for (dir, word) in [(&self.modules.0, "<MODULES>"), (&self.out.0, "<OUT>")] {
            out = out.replace(&dir.display().to_string().replace('\\', "/"), word);
        }
        out
    }

    fn norm_value(&self, value: &Value) -> Value {
        match value {
            Value::String(s) => Value::String(self.norm(s)),
            Value::Array(items) => Value::Array(items.iter().map(|v| self.norm_value(v)).collect()),
            Value::Object(map) => Value::Object(
                map.iter()
                    .map(|(k, v)| (k.clone(), self.norm_value(v)))
                    .collect(),
            ),
            other => other.clone(),
        }
    }
}

struct World<'a> {
    fx: &'a Fixture,
    live: Vec<(String, String)>,
    rows: Vec<Doc>,
    traces: RefCell<Vec<Value>>,
}

impl ExportWorld for World<'_> {
    fn live_device_names(&self) -> Vec<(String, String)> {
        self.live.clone()
    }
    fn known_devices(&self) -> Vec<Doc> {
        self.rows.clone()
    }
    fn resolve(&self, _name: &str, _guid: &str, reference: &str) -> Option<PathBuf> {
        let path = self.fx.modules.0.join("Left stick").join(reference);
        path.is_file().then_some(path)
    }
    fn trace_save(&self, function: &str, path: &Path, result: &str) {
        self.traces.borrow_mut().push(json!([
            "SAVE",
            WHO,
            function,
            self.fx.norm(&path.display().to_string()),
            result
        ]));
    }
}

struct Port {
    fail_write: bool,
    junk_read: bool,
}

impl ExportPort for Port {
    fn is_inside_modules(&self, _dest: &Path) -> bool {
        false
    }
    fn write_checked(
        &self,
        dest: &Path,
        data: &[u8],
        check: &dyn Fn(&[u8]) -> Result<(), String>,
    ) -> Result<(), SaveFailure> {
        if self.fail_write {
            return Err(SaveFailure::NotWritten(io::Error::other("disk says no")));
        }
        // The temporary file reads back as junk, or as it was written.
        let back: &[u8] = if self.junk_read { b"junk" } else { data };
        check(back).map_err(SaveFailure::Unreadable)?;
        std::fs::write(dest, data).map_err(SaveFailure::NotWritten)
    }
    fn write_problem(&self, _dest: &Path, fallback: &str) -> String {
        format!("fixed why: {fallback}")
    }
    fn places(&self) -> crate::file_refs::Places {
        crate::file_refs::Places::default()
    }
}

/// `info` against the old program's, exactly: the bytes (the zlib backend gives the old program's deflate
/// output) and the size text.
fn check_info(what: &str, got: Value, want: &Value) {
    if what == "left_profile_names" {
        return;
    }
    // What Export now says it left out (an image outside the folder that can't be read) and
    // that no profile was open are not in the old program's info.
    let mut got = got;
    if let Some(info) = got.as_object_mut() {
        info.remove("leftOut");
        info.remove("noProfile");
    }
    assert_eq!(got, *want, "{what}: info");
}

fn is_picture(name: &str) -> bool {
    name.contains("pictures/")
}

/// The entries of a built `.gmap` against the old program's: names, order, texts, compression.
fn check_gmap(what: &str, data: &[u8], want: &Value) {
    let mut zip = zip::ZipArchive::new(std::io::Cursor::new(data)).unwrap();
    let mut order: Vec<String> = Vec::new();
    for i in 0..zip.len() {
        let mut entry = zip.by_index(i).unwrap();
        let name = entry.name().unwrap().to_string();
        let method = match entry.compression() {
            zip::CompressionMethod::Stored => 0,
            zip::CompressionMethod::Deflated => 8,
            other => panic!("{what}: unexpected method {other:?}"),
        };
        assert_eq!(
            Some(method),
            want["compress"][&name].as_i64(),
            "{what}: compression of {name}"
        );
        let mut text = String::new();
        entry.read_to_string(&mut text).unwrap();
        // The test environment's id key is by device, not by (name, ""): this one case
        // (an export by name alone) has the old program's `name:left_stick` there.
        if what == "left_profile_names" && name == "gmap.json" {
            order.push(name);
            continue;
        }
        assert_eq!(
            Some(entry.compressed_size()),
            want["csize"][&name].as_u64(),
            "{what}: compressed size of {name}"
        );
        assert_eq!(
            Some(text.as_str()),
            want["files"][&name].as_str(),
            "{what}: {name}"
        );
        order.push(name);
    }
    let want_order: Vec<String> = want["order"]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v.as_str().unwrap().to_owned())
        .collect();
    // The compressed bytes of every member, as the old program's zlib made them.
    for i in 0..zip.len() {
        let mut raw = zip.by_index_raw(i).unwrap();
        let name = raw.name().unwrap().to_string();
        if what == "left_profile_names" && name == "gmap.json" {
            continue;
        }
        let mut bytes = Vec::new();
        raw.read_to_end(&mut bytes).unwrap();
        let want_raw = base64::engine::general_purpose::STANDARD
            .decode(want["raw"][&name].as_str().unwrap())
            .unwrap();
        assert_eq!(bytes, want_raw, "{what}: compressed bytes of {name}");
    }
    let (mut a, mut b) = (order.clone(), want_order.clone());
    a.sort();
    b.sort();
    assert_eq!(a, b, "{what}: entry names");
    let plain =
        |v: &[String]| -> Vec<String> { v.iter().filter(|n| !is_picture(n)).cloned().collect() };
    assert_eq!(plain(&order), plain(&want_order), "{what}: entry order");
}

fn plan_of(
    fx: &Fixture,
    args: &Value,
) -> (Result<ExportPlan, String>, Vec<u8>, Option<ExportInfo>) {
    let store = fx.store();
    let env = Env::new();
    let live: Vec<(String, String)> = args["live"]
        .as_array()
        .unwrap()
        .iter()
        .map(|p| (p[0].as_str().unwrap().into(), p[1].as_str().unwrap().into()))
        .collect();
    let world = World {
        fx,
        live,
        rows: Vec::new(),
        traces: RefCell::new(Vec::new()),
    };
    let port = Port {
        fail_write: false,
        junk_read: false,
    };
    let export = PackExport {
        store: &store,
        env: &env,
        world: &world,
        port: &port,
    };
    let model = profile();
    let modes: Option<Vec<String>> = args["modes"]
        .as_array()
        .map(|a| a.iter().map(|v| v.as_str().unwrap().to_owned()).collect());
    let notes: Doc = args["notes"].as_object().cloned().unwrap_or_default();
    let open = args["profile"].as_bool().unwrap().then_some(&model);
    let plan = export.plan_pack(
        args["name"].as_str().unwrap(),
        modes.as_deref(),
        &notes,
        open,
        args["guid"].as_str().unwrap(),
        &env,
    );
    let (data, info) = match &plan {
        Ok(plan) => match export.build_pack(plan) {
            Ok((data, info)) => (data, Some(info)),
            Err(_) => (Vec::new(), None),
        },
        Err(_) => (Vec::new(), None),
    };
    (plan, data, info)
}

#[test]
fn plans_and_their_gmaps_match_the_saved_answers() {
    let golden = golden();
    for key in [
        "left",
        "left_modes",
        "left_byname",
        "left_profile_names",
        "left_noprofile",
        "twins",
        "twins_same_id",
        "empty_name",
        "ghost",
        "broken",
        "odd_notes",
    ] {
        let fx = Fixture::new();
        let case = &golden[key];
        let (plan, data, info) = plan_of(&fx, &case["args"]);
        match (&plan, &case["plan"]) {
            (Ok(plan), want @ Value::Object(_)) => {
                assert_eq!(fx.norm_value(&plan.to_value()), *want, "{key}: plan");
                let built = &case["built"];
                check_gmap(key, &data, &built["gmap"]);
                check_info(
                    key,
                    fx.norm_value(&info.unwrap().to_value()),
                    &built["info"],
                );
            }
            (Err(text), Value::String(want)) => {
                assert_eq!(fx.norm(text), *want, "{key}: refusal");
            }
            (got, want) => panic!("{key}: {got:?} != {want}"),
        }
    }
}

#[test]
fn assemble_gives_the_gmap_or_the_reason() {
    let golden = golden();
    let fx = Fixture::new();
    let store = fx.store();
    let env = Env::new();
    let world = World {
        fx: &fx,
        live: Vec::new(),
        rows: Vec::new(),
        traces: RefCell::new(Vec::new()),
    };
    let port = Port {
        fail_write: false,
        junk_read: false,
    };
    let export = PackExport {
        store: &store,
        env: &env,
        world: &world,
        port: &port,
    };
    let model = profile();
    let notes: Doc = json!({"author": "  Stacie  W ", "note": "For the A-10.\n"})
        .as_object()
        .cloned()
        .unwrap();
    let (data, info) = export
        .assemble(LEFT, None, &notes, Some(&model), BRACED, &env)
        .unwrap();
    check_gmap("assemble", &data, &golden["assemble_ok"]["gmap"]);
    check_info(
        "assemble",
        fx.norm_value(&info.to_value()),
        &golden["assemble_ok"]["info"],
    );
    let none = Doc::new();
    assert_eq!(
        export
            .assemble(GHOST, None, &none, Some(&model), GHOST_GUID, &env)
            .unwrap_err(),
        golden["assemble_ghost"]["error"].as_str().unwrap()
    );
    assert_eq!(
        export
            .assemble("", None, &none, Some(&model), "", &env)
            .unwrap_err(),
        golden["assemble_empty"]["error"].as_str().unwrap()
    );
}

fn written(fx: &Fixture, port: &Port, plan: &ExportPlan, dest: &str) -> (Value, Vec<Value>) {
    let store = fx.store();
    let env = Env::new();
    let world = World {
        fx,
        live: Vec::new(),
        rows: Vec::new(),
        traces: RefCell::new(Vec::new()),
    };
    let export = PackExport {
        store: &store,
        env: &env,
        world: &world,
        port,
    };
    let result = export.write_pack(plan, &fx.out.0.join(dest));
    (fx.norm_value(&result), world.traces.into_inner())
}

#[test]
fn write_pack_saves_reads_back_and_traces_as_saved() {
    let golden = golden();
    let fx = Fixture::new();
    let good = Port {
        fail_write: false,
        junk_read: false,
    };
    let plan_ok = plan_of(&fx, &golden["left"]["args"]).0.unwrap();
    let (mut result, traces) = written(&fx, &good, &plan_ok, "left.gmap");
    // Not in the old program: an image that can't be read is said (D-XI-FIXES 9).
    let left_out = result.as_object_mut().unwrap().remove("leftOut").unwrap();
    assert!(
        left_out[0].as_str().unwrap().contains("skip.png"),
        "{left_out}"
    );
    assert_eq!(result, golden["write_ok"]["result"]);
    assert_eq!(
        Value::Array(traces),
        fx.norm_value(&golden["write_ok"]["trace"])
    );
    check_gmap(
        "write_ok",
        &std::fs::read(fx.out.0.join("left.gmap")).unwrap(),
        &golden["write_ok"]["gmap"],
    );
    // A build that fails.
    let bad = ExportPlan {
        device: GHOST.into(),
        guid: GHOST_GUID.into(),
        wires: json!({"modes": [], "actions": [], "outputs": [], "tree": {}}),
        modes: None,
        made_by: String::new(),
        note: String::new(),
        photo_path: String::new(),
        no_profile: false,
        left_out: Vec::new(),
    };
    let (result, traces) = written(&fx, &good, &bad, "x.gmap");
    assert_eq!(result, golden["write_build_error"]["result"]);
    assert_eq!(
        traces.len(),
        golden["write_build_error"]["trace"]
            .as_array()
            .unwrap()
            .len()
    );
    // A write that fails, and a file that can't be read back.
    let failing = Port {
        fail_write: true,
        junk_read: false,
    };
    let (result, traces) = written(&fx, &failing, &plan_ok, "fail.gmap");
    assert_eq!(result, golden["write_fails"]["result"]);
    assert_eq!(
        Value::Array(traces),
        fx.norm_value(&golden["write_fails"]["trace"])
    );
    let junk = Port {
        fail_write: false,
        junk_read: true,
    };
    let (result, traces) = written(&fx, &junk, &plan_ok, "junk.gmap");
    // The new file is read back before it is saved, and the words say so (D-XI-FIXES 3).
    let mut want = golden["write_unreadable"]["result"].clone();
    want["error"] = json!(want["error"].as_str().unwrap().replace(
        "it was written but couldn't be read back.",
        "the new file couldn't be read back, so nothing was saved."
    ));
    assert_eq!(result, want);
    assert_eq!(
        Value::Array(traces),
        fx.norm_value(&golden["write_unreadable"]["trace"])
    );
}

#[test]
fn pack_devices_marks_damaged_files_and_labels() {
    let golden = golden();
    let fx = Fixture::new();
    let store = fx.store();
    let env = Env::new();
    let rows: Vec<Doc> = golden["pack_devices"]["rows"]
        .as_array()
        .unwrap()
        .iter()
        .map(|r| r.as_object().unwrap().clone())
        .collect();
    let world = World {
        fx: &fx,
        live: Vec::new(),
        rows,
        traces: RefCell::new(Vec::new()),
    };
    let port = Port {
        fail_write: false,
        junk_read: false,
    };
    let export = PackExport {
        store: &store,
        env: &env,
        world: &world,
        port: &port,
    };
    let got = Value::Array(
        export
            .pack_devices()
            .into_iter()
            .map(Value::Object)
            .collect(),
    );
    assert_eq!(got, golden["pack_devices"]["result"]);
    // The old program's key order is the same too.
    assert_eq!(
        serde_json::to_string(&got).unwrap(),
        serde_json::to_string(&golden["pack_devices"]["result"]).unwrap()
    );
    let _ = (BROKEN, BROKEN_GUID);
}

#[test]
fn pack_modes_counts_the_modes_with_actions() {
    let golden = golden();
    let model = profile();
    let modes = golden["pack_modes"].as_object().unwrap();
    for (guid, want) in modes {
        if guid == "no profile" {
            assert_eq!(pack_modes(None, LEFT_ID), *want);
        } else {
            assert_eq!(pack_modes(Some(&model), guid), *want, "{guid:?}");
        }
    }
}

mod export_fixes;
